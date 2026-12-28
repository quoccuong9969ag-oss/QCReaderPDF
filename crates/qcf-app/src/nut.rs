//! Nút phẳng có biểu tượng. Vẫn là nút BUTTON của Windows nên bấm bằng phím và trình đọc màn hình vẫn dùng được; app chỉ tự vẽ mặt nút.
use crate::hinh::{mau, Bang, Mau, Net, TRANG};
use std::{cell::{Cell, RefCell}, collections::HashMap, mem::zeroed, ptr::null};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*},
};

pub type BieuTuong = &'static [Net];

#[derive(Clone, Copy, PartialEq)]
pub enum Dang {
    /// Biểu tượng to, một hoặc hai dòng chữ bên dưới.
    Lon,
    /// Chỉ có biểu tượng nhỏ.
    Nho,
    /// Nút viền có chữ.
    Thuong,
    /// Nút nổi bật nhất trong khung.
    Chinh,
    /// Ô màu.
    OMau(Mau),
    /// Tên tab, gạch chân khi đang mở.
    Tab,
    /// Nút của cửa sổ. `true`: nút đóng, rê chuột thì đỏ.
    CuaSo(bool),
    /// Ô đánh dấu có chữ bên phải.
    DanhDau,
}

#[derive(Clone, Copy)]
struct Nut {
    dang: Dang,
    hinh: Option<BieuTuong>,
    bat: bool,
    /// Nút to thu lại chỉ còn biểu tượng khi cửa sổ hẹp.
    gon: bool,
}

thread_local! {
    static NUT: RefCell<HashMap<usize, Nut>> = RefCell::default();
    /// Nút đang có con trỏ chuột ở trên.
    static RE: Cell<usize> = const { Cell::new(0) };
}

fn doi(h: HWND, f: impl FnOnce(&mut Nut) -> bool) {
    let khac = NUT.with(|n| n.borrow_mut().get_mut(&(h as usize)).is_some_and(f));
    if khac {
        unsafe { InvalidateRect(h, null(), 0) };
    }
}

/// Biến một nút BS_OWNERDRAW thành nút của app.
pub fn gan(h: HWND, dang: Dang, hinh: Option<BieuTuong>) {
    NUT.with(|n| n.borrow_mut().insert(h as usize, Nut { dang, hinh, bat: false, gon: false }));
    unsafe { SetWindowSubclass(h, Some(tt_nut), 1, 0) };
}
pub fn la_nut(h: HWND) -> bool {
    NUT.with(|n| n.borrow().contains_key(&(h as usize)))
}
pub fn bat(h: HWND, co: bool) {
    doi(h, |n| std::mem::replace(&mut n.bat, co) != co);
}
pub fn dang_bat(h: HWND) -> bool {
    NUT.with(|n| n.borrow().get(&(h as usize)).is_some_and(|n| n.bat))
}
pub fn thu_gon(h: HWND, co: bool) {
    doi(h, |n| std::mem::replace(&mut n.gon, co) != co);
}
pub fn doi_hinh(h: HWND, b: BieuTuong) {
    doi(h, |n| n.hinh.replace(b).is_none_or(|c| !std::ptr::eq(c, b)));
}
pub fn doi_mau(h: HWND, m: Mau) {
    doi(h, |n| std::mem::replace(&mut n.dang, Dang::OMau(m)) != Dang::OMau(m));
}

unsafe extern "system" fn tt_nut(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match m {
        WM_MOUSEMOVE if RE.get() != h as usize => {
            RE.set(h as usize);
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            InvalidateRect(h, null(), 0);
        }
        WM_MOUSELEAVE => {
            if RE.get() == h as usize {
                RE.set(0);
            }
            InvalidateRect(h, null(), 0);
        }
        WM_ERASEBKGND => return 1,
        // Bấm nhanh hai lần là hai lần bấm
        WM_LBUTTONDBLCLK => return DefSubclassProc(h, WM_LBUTTONDOWN, wp, lp),
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

pub fn mau_gdi(m: Mau) -> COLORREF {
    m[0] as u32 | (m[1] as u32) << 8 | (m[2] as u32) << 16
}

/// Đưa mảng điểm ảnh lên màn hình đúng cỡ.
pub unsafe fn dan_bang(dc: HDC, x: i32, y: i32, b: &Bang) {
    let mut i: BITMAPINFO = zeroed();
    i.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: b.w, biHeight: -b.h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
    SetDIBitsToDevice(dc, x, y, b.w as u32, b.h as u32, 0, 0, 0, b.h as u32, b.d.as_ptr() as _, &i, DIB_RGB_COLORS);
}

/// Vẽ nút khi Windows gửi WM_DRAWITEM. `nen`: màu nền quanh nút. Trả về false nếu không phải nút của app.
pub unsafe fn ve(d: &DRAWITEMSTRUCT, nen: Mau, dpi: i32, font: HFONT, font_dam: HFONT) -> bool {
    let Some(n) = NUT.with(|n| n.borrow().get(&(d.hwndItem as usize)).copied()) else { return false };
    let k = dpi as f32 / 96.0;
    let m = mau();
    let (w, h) = (d.rcItem.right, d.rcItem.bottom);
    let (fw, fh) = (w as f32, h as f32);
    let (mo, nhan, re) = (d.itemState & ODS_DISABLED != 0, d.itemState & ODS_SELECTED != 0, RE.get() == d.hwndItem as usize);
    let mut b = Bang::moi(w, h, nen);
    let mut khung = RECT { left: 0, top: 0, right: w, bottom: h };
    let mut mau_chu = if mo { m.tat } else { m.chu };
    let mut can = DT_CENTER | DT_SINGLELINE | DT_VCENTER;
    let mut phong = font;
    let mut co_chu = true;
    let vien_o = |le: f32| [le, le, fw - le, fh - le];
    match n.dang {
        Dang::Lon | Dang::Nho => {
            let to = if n.bat { Some(m.bat) } else if mo { None } else if nhan { Some(m.bat) } else if re { Some(m.re) } else { None };
            if to.is_some() {
                b.khung(vien_o(0.5), 4.0 * k, to, None);
            }
            let lon = n.dang == Dang::Lon && !n.gon;
            let co = if n.dang == Dang::Nho { 18.0 * k } else { 25.0 * k };
            if let Some(i) = n.hinh {
                b.bieu_tuong(i, ((fw - co) / 2.0).round(), if lon { 3.0 * k } else { (fh - co) / 2.0 }.round(), co, mo);
            }
            co_chu = lon;
            can = DT_CENTER;
            khung.top = (30.0 * k) as i32;
        }
        Dang::Tab => {
            if n.bat {
                (mau_chu, phong) = (m.nhan, font_dam);
                let (y, le) = (fh - 2.5 * k, 9.0 * k);
                b.khung([le, y, fw - le, fh], 1.2 * k, Some(m.nhan), None);
            } else if re || nhan {
                b.khung([k, 3.0 * k, fw - k, fh - 4.0 * k], 4.0 * k, Some(m.re), None);
            }
        }
        Dang::CuaSo(dong) => {
            if re || nhan {
                b = Bang::moi(w, h, if dong { [196, 43, 28] } else { m.bat });
            }
            let co = 17.0 * k;
            if let Some(i) = n.hinh {
                b.bieu_tuong(i, ((fw - co) / 2.0).round(), ((fh - co) / 2.0).round(), co, false);
            }
            co_chu = false;
        }
        Dang::DanhDau => {
            let (co, y) = (16.0 * k, (fh - 16.0 * k) / 2.0);
            b.khung([0.5, y, co, y + co], 3.0 * k, Some(if n.bat { m.chinh[0] } else { m.o }), (!n.bat).then_some((if re { m.nhan } else { m.vien_o }, k)));
            if n.bat {
                b.bieu_tuong(crate::hinh::XONG, 2.0 * k, y + 2.0 * k, 12.0 * k, false);
            }
            khung.left = (23.0 * k) as i32;
            can = DT_LEFT | DT_SINGLELINE | DT_VCENTER;
        }
        Dang::Thuong | Dang::Chinh => {
            let chinh = n.dang == Dang::Chinh;
            let to = match (chinh, mo) {
                (true, false) => m.chinh[if nhan { 2 } else { re as usize }],
                (true, true) => m.bat,
                _ => if nhan { m.bat } else if re && !mo { m.re } else { m.o },
            };
            b.khung(vien_o(0.5), 4.0 * k, Some(to), (!chinh).then_some((m.vien_o, k)));
            if chinh && !mo {
                mau_chu = TRANG;
            }
            let trai = GetWindowLongPtrW(d.hwndItem, GWL_STYLE) as u32 & BS_LEFT as u32 != 0;
            khung.left = (10.0 * k) as i32;
            khung.right -= (8.0 * k) as i32;
            if let Some(i) = n.hinh {
                b.bieu_tuong(i, 9.0 * k, (fh - 16.0 * k) / 2.0, 16.0 * k, mo);
                khung.left = (30.0 * k) as i32;
            }
            if trai || n.hinh.is_some() {
                can = DT_LEFT | DT_SINGLELINE | DT_VCENTER;
            }
        }
        Dang::OMau(o) => {
            let le = 4.0 * k;
            if n.bat || re && !mo {
                b.khung(vien_o(0.5), 5.0 * k, None, Some((if n.bat { m.nhan } else { m.vien_o }, 1.6 * k)));
            }
            b.khung(vien_o(le), 3.0 * k, Some(if mo { m.bat } else { o }), Some((m.vien_o, k)));
            co_chu = false;
        }
    }
    // Khung báo nút đang được chọn bằng phím
    if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
        b.khung(vien_o(k), 5.0 * k, None, Some((m.nhan, 1.4 * k)));
    }
    dan_bang(d.hDC, 0, 0, &b);
    if co_chu {
        let mut t = [0u16; 200];
        let dai = GetWindowTextW(d.hwndItem, t.as_mut_ptr(), 200);
        let cu = SelectObject(d.hDC, phong);
        if n.dang == Dang::Lon {
            // Hai dòng chữ phải nằm trọn trong nút, dù font cao hơn ở tỉ lệ màn hình lớn
            let mut t: TEXTMETRICW = std::mem::zeroed();
            GetTextMetricsW(d.hDC, &mut t);
            khung.top = khung.top.min(h - 2 * t.tmHeight - 1).max(0);
        }
        SetBkMode(d.hDC, TRANSPARENT as _);
        SetTextColor(d.hDC, mau_gdi(mau_chu));
        DrawTextW(d.hDC, t.as_ptr(), dai, &mut khung, can | DT_HIDEPREFIX | DT_END_ELLIPSIS);
        SelectObject(d.hDC, cu);
    }
    true
}

/// Màn hình khi chưa mở file nào.
pub unsafe fn ve_trang_dau(dc: HDC, w: i32, h: i32, dpi: i32, font: HFONT, font_dam: HFONT) {
    let k = dpi as f32 / 96.0;
    let m = mau();
    let mut b = Bang::moi(w, h, m.xem);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (rw, rh) = ((230.0 * k).min(cx - 12.0 * k), (125.0 * k).min(cy - 12.0 * k));
    if rw > 60.0 && rh > 60.0 {
        b.khung([cx - rw, cy - rh, cx + rw, cy + rh], 14.0 * k, Some(m.nen), Some((m.vien, 1.5 * k)));
        b.bieu_tuong(crate::hinh::MO, cx - 28.0 * k, cy - 88.0 * k, 56.0 * k, false);
    }
    dan_bang(dc, 0, 0, &b);
    SetBkMode(dc, TRANSPARENT as _);
    let dong = |s: &str, y: f32, f: HFONT, c: Mau| {
        let t: Vec<u16> = s.encode_utf16().collect();
        let mut r = RECT { left: 0, top: (cy + y * k) as i32, right: w, bottom: (cy + (y + 26.0) * k) as i32 };
        let cu = SelectObject(dc, f);
        SetTextColor(dc, mau_gdi(c));
        DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, cu);
    };
    dong("Kéo file PDF hoặc ảnh quét vào đây", -10.0, font_dam, m.chu);
    dong("hoặc bấm vào đây để chọn file (Ctrl+O)", 16.0, font, m.mo);
    dong("App chạy trên máy, không gửi dữ liệu ra mạng", 74.0, font, m.mo);
}
