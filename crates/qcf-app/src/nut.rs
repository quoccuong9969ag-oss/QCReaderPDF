//! Nút phẳng có biểu tượng. Vẫn là nút BUTTON của Windows nên bấm bằng phím và trình đọc màn hình vẫn dùng được; app chỉ tự vẽ mặt nút.
use crate::hinh::{Bang, Mau, Net, CHINH, CHINH_NHAT, CHU, CHU_MO, NEN, RE_CHUOT, TRANG, VIEN};
use std::{cell::{Cell, RefCell}, collections::HashMap, mem::zeroed, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::*, Input::KeyboardAndMouse::*, Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::*},
};

pub type BieuTuong = &'static [Net];

#[derive(Clone, Copy, PartialEq)]
pub enum Dang {
    /// Biểu tượng to, chữ bên dưới. `true`: bấm thì mở menu.
    Lon(bool),
    /// Chỉ có biểu tượng nhỏ.
    Nho,
    /// Nút viền có chữ.
    Thuong,
    /// Nút nổi bật nhất trong khung.
    Chinh,
    /// Ô màu.
    OMau(Mau),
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
pub unsafe fn ve(d: &DRAWITEMSTRUCT, nen: Mau, dpi: i32, font: HFONT) -> bool {
    let Some(n) = NUT.with(|n| n.borrow().get(&(d.hwndItem as usize)).copied()) else { return false };
    let k = dpi as f32 / 96.0;
    let (w, h) = (d.rcItem.right, d.rcItem.bottom);
    let (fw, fh) = (w as f32, h as f32);
    let (mo, nhan, re) = (d.itemState & ODS_DISABLED != 0, d.itemState & ODS_SELECTED != 0, RE.get() == d.hwndItem as usize);
    let mut b = Bang::moi(w, h, nen);
    let mut khung = RECT { left: 0, top: 0, right: w, bottom: h };
    let mut mau_chu = if mo { [165, 175, 188] } else { CHU };
    let mut can = DT_CENTER;
    let mut co_chu = true;
    let vien_o = |le: f32| [le, le, fw - le, fh - le];
    match n.dang {
        Dang::Lon(_) | Dang::Nho => {
            let to = if n.bat { Some(CHINH_NHAT) } else if mo { None } else if nhan { Some(VIEN) } else if re { Some(RE_CHUOT) } else { None };
            if to.is_some() {
                b.khung(vien_o(k), 6.0 * k, to, n.bat.then_some(([164, 199, 243], k)));
            }
            let lon = matches!(n.dang, Dang::Lon(_)) && !n.gon;
            let co = if matches!(n.dang, Dang::Nho) { 18.0 * k } else { 24.0 * k };
            let co_menu = n.dang == Dang::Lon(true);
            let x = (fw - co) / 2.0 - if co_menu { 4.0 * k } else { 0.0 };
            let y = if lon { 6.0 * k } else { (fh - co) / 2.0 };
            if let Some(i) = n.hinh {
                b.bieu_tuong(i, x, y, co, mo);
            }
            if co_menu {
                let (cx, cy, r) = (x + co + 6.5 * k, y + co / 2.0 + k, 2.6 * k);
                let m = if mo { [178, 187, 199] } else { CHU_MO };
                crate::hinh::to_net(&mut b.d, w, h, &[vec![(cx - r, cy - r / 2.0), (cx, cy + r / 2.0), (cx + r, cy - r / 2.0)]], 0.7 * k, [m[2], m[1], m[0]]);
            }
            co_chu = lon;
            khung.top = (32.0 * k) as i32;
            khung.bottom = h - (3.0 * k) as i32;
            if n.bat {
                mau_chu = CHINH;
            }
        }
        Dang::Thuong | Dang::Chinh => {
            let chinh = n.dang == Dang::Chinh;
            let to = match (chinh, mo) {
                (true, false) => if nhan { [18, 78, 163] } else if re { [45, 121, 225] } else { CHINH },
                (true, true) => [190, 205, 226],
                _ => if nhan { VIEN } else if re && !mo { RE_CHUOT } else { TRANG },
            };
            b.khung(vien_o(0.5), 5.0 * k, Some(to), (!chinh).then_some(([196, 205, 217], k)));
            if chinh {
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
                can = DT_LEFT;
            }
        }
        Dang::OMau(m) => {
            let le = 4.0 * k;
            if n.bat || re && !mo {
                b.khung(vien_o(0.5), 5.0 * k, Some(TRANG), Some((if n.bat { CHINH } else { VIEN }, 1.6 * k)));
            }
            b.khung(vien_o(le), 3.0 * k, Some(if mo { [226, 231, 237] } else { m }), Some(([190, 198, 209], k)));
            co_chu = false;
        }
    }
    // Khung báo nút đang được chọn bằng phím
    if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
        b.khung(vien_o(k), 5.0 * k, None, Some((CHINH, 1.4 * k)));
    }
    dan_bang(d.hDC, 0, 0, &b);
    if co_chu {
        let mut t = [0u16; 200];
        let dai = GetWindowTextW(d.hwndItem, t.as_mut_ptr(), 200);
        let cu = SelectObject(d.hDC, font);
        SetBkMode(d.hDC, TRANSPARENT as _);
        SetTextColor(d.hDC, mau_gdi(mau_chu));
        DrawTextW(d.hDC, t.as_ptr(), dai, &mut khung, can | DT_SINGLELINE | DT_VCENTER | DT_HIDEPREFIX | DT_END_ELLIPSIS);
        SelectObject(d.hDC, cu);
    }
    true
}

/// Ảnh nhỏ cho mục menu, nền trong suốt. Người gọi phải xóa sau khi đóng menu.
pub unsafe fn anh_menu(i: BieuTuong, co: i32, mo: bool) -> HBITMAP {
    // Vẽ trên nền trắng và nền đen rồi suy ra độ trong suốt
    let [t, d] = [TRANG, [0; 3]].map(|n| {
        let mut b = Bang::moi(co, co, n);
        b.bieu_tuong(i, 0.0, 0.0, co as f32, mo);
        b.d
    });
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: 40, biWidth: co, biHeight: -co, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
    let mut p = null_mut();
    let h = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut p, null_mut(), 0);
    if h.is_null() || p.is_null() {
        return null_mut();
    }
    let ra = std::slice::from_raw_parts_mut(p as *mut u8, t.len());
    for ((o, t), d) in ra.chunks_exact_mut(4).zip(t.chunks_exact(4)).zip(d.chunks_exact(4)) {
        let phu = (0..3).map(|c| 255 - t[c].saturating_sub(d[c])).max().unwrap_or(0);
        for c in 0..3 {
            o[c] = d[c].min(phu);
        }
        o[3] = phu;
    }
    h
}

/// Màn hình khi chưa mở file nào.
pub unsafe fn ve_trang_dau(dc: HDC, w: i32, h: i32, dpi: i32, font: HFONT, font_dam: HFONT) {
    let k = dpi as f32 / 96.0;
    let mut b = Bang::moi(w, h, NEN);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (rw, rh) = ((230.0 * k).min(cx - 12.0 * k), (125.0 * k).min(cy - 12.0 * k));
    if rw > 60.0 && rh > 60.0 {
        b.khung([cx - rw, cy - rh, cx + rw, cy + rh], 14.0 * k, Some(TRANG), Some((VIEN, 1.5 * k)));
        b.bieu_tuong(crate::hinh::MO, cx - 32.0 * k, cy - 92.0 * k, 64.0 * k, false);
    }
    dan_bang(dc, 0, 0, &b);
    SetBkMode(dc, TRANSPARENT as _);
    let dong = |s: &str, y: f32, f: HFONT, m: Mau| {
        let t: Vec<u16> = s.encode_utf16().collect();
        let mut r = RECT { left: 0, top: (cy + y * k) as i32, right: w, bottom: (cy + (y + 26.0) * k) as i32 };
        let cu = SelectObject(dc, f);
        SetTextColor(dc, mau_gdi(m));
        DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut r, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, cu);
    };
    dong("Kéo file PDF hoặc ảnh quét vào đây", -10.0, font_dam, CHU);
    dong("hoặc bấm vào đây để chọn file (Ctrl+O)", 16.0, font, CHU_MO);
    dong("App chạy trên máy, không gửi dữ liệu ra mạng", 74.0, font, CHU_MO);
}
