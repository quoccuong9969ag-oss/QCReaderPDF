//! Phần trên cửa sổ: thanh tiêu đề tự vẽ (nút nhanh, tên file, ô tìm), hàng tab và các nhóm nút; đổi màu sáng, tối.
//! Mỗi lệnh chỉ có một nút, tab nào cần thì đặt nút đó vào chỗ của mình.
use super::*;
use crate::hinh::{dang_toi, mau};
use crate::nut::{mau_gdi, BieuTuong};
use windows_sys::Win32::{Foundation::{FARPROC, HMODULE}, System::LibraryLoader::{GetProcAddress, LoadLibraryW}};

/// Chiều cao từng hàng ở 96 dpi.
pub(super) const CAO_TIEU_DE: i32 = 34;
pub(super) const CAO_TAB: i32 = 27;
const CAO_NHOM: i32 = 66;
const CAO_NHOM_GON: i32 = 38;

/// Lệnh, chữ trên nút, biểu tượng, chú thích.
type Lenh = (usize, &'static str, BieuTuong, &'static str);

const LENH: &[Lenh] = &[
    (XEM, "Xem\ntrang", hinh::XEM, "Thôi sửa hoặc vẽ, quay về xem trang (Esc)"),
    (CHEP, "Chép\nchữ", hinh::CHEP, "Chép toàn bộ chữ của trang đang xem (Ctrl+C)"),
    (VUA_NGANG, "Vừa\nbề ngang", hinh::VUA_NGANG, "Trang vừa khít bề ngang cửa sổ (Ctrl+0)"),
    (PHONG_TO, "Phóng\nto", hinh::PHONG, "Phóng to (Ctrl++)"),
    (THU_NHO, "Thu\nnhỏ", hinh::THU, "Thu nhỏ (Ctrl+-)"),
    (SUA_DONG, "Sửa\nmột dòng", hinh::SUA, "Bấm vào một dòng chữ để sửa, đổi được font, cỡ, màu"),
    (SUA_DOAN, "Sửa\ncả đoạn", hinh::SUA_DOAN, "Sửa cả đoạn văn, chữ tự xuống dòng"),
    (THEM_CHU, "Thêm\nchữ", hinh::THEM_CHU, "Gõ thêm chữ vào trang, chọn được font, cỡ, màu"),
    (THEM_ANH, "Thêm\nảnh", hinh::THEM_ANH, "Kéo một khung rồi chọn ảnh để đặt vào"),
    (CHE, "Che\nvùng", hinh::CHE, "Che một vùng. Ảnh gốc bên dưới vẫn còn, không dùng cho thông tin mật"),
    (XOA_VUNG, "Xóa hẳn\nvùng", hinh::XOA_VUNG, "Xóa hẳn chữ và hình trong một vùng, dùng cho thông tin mật"),
    (TO_SANG, "Highlight", hinh::TO_SANG, "Kéo chuột qua chữ để tô sáng (Alt+H)"),
    (V_BUT, "Bút", hinh::BUT, "Bút vẽ tự do (Alt+V)"),
    (V_BUT + 1, "Đường\nthẳng", hinh::DUONG, "Vẽ đường thẳng (giữ Shift để thẳng góc)"),
    (V_BUT + 2, "Mũi tên", hinh::MUI_TEN, "Vẽ mũi tên (giữ Shift để thẳng góc)"),
    (V_BUT + 3, "Khung", hinh::HINH_KHUNG, "Vẽ khung chữ nhật (giữ Shift để vuông)"),
    (V_BUT + 4, "Elip", hinh::ELIP, "Vẽ hình elip (giữ Shift để tròn)"),
    (V_BUT + 5, "Tẩy", hinh::TAY, "Tẩy nét vẽ và chỗ highlight"),
    (COT, "Cột ảnh\ntrang", hinh::COT, "Hiện cột ảnh trang để chọn nhiều trang (F4)"),
    (GHEP, "Ghép\nthêm file", hinh::GHEP, "Thêm trang của file khác vào cuối"),
    (TACH, "Tách ra\nfile mới", hinh::TACH, "Lưu các trang đã chọn thành file riêng"),
    (XOAY_T, "Xoay\ntrái", hinh::XOAY_T, "Xoay các trang đã chọn sang trái"),
    (XOAY_P, "Xoay\nphải", hinh::XOAY_P, "Xoay các trang đã chọn sang phải"),
    (LEN, "Chuyển\nlên", hinh::LEN, "Chuyển các trang đã chọn lên trước"),
    (XUONG, "Chuyển\nxuống", hinh::XUONG, "Chuyển các trang đã chọn ra sau"),
    (XOA, "Xóa\ntrang", hinh::THUNG_RAC, "Xóa các trang đã chọn, hoàn tác được"),
    (OCR, "OCR", hinh::OCR, "Đọc chữ trên các trang quét (Alt+O)"),
    (HANG_LOAT, "Xử lý\nhàng loạt", hinh::LOAT, "Chọn nhiều file quét, app tự đọc chữ và lưu từng file"),
    (XOAY_XEM, "Xoay\ncách xem", hinh::XOAY_XEM, "Xoay trang trên màn hình để đọc, file không đổi"),
    (XEM_CHU, "Xem\ndạng chữ", hinh::XEM_CHU, "Xem cả tài liệu dưới dạng chữ, để đọc và chép (Ctrl+6)"),
    (OCR_LAI, "OCR lại\ntrang này", hinh::OCR_LAI, "Đọc lại trang đang xem"),
    (KHUNG, "Khung\nsoát", hinh::KHUNG, "Hiện hoặc đóng khung soát chữ (F9)"),
    (R_KE, "Chỗ cần\nsoát kế", hinh::KE, "Tới từ kế tiếp cần soát (F8)"),
    (TU_DIEN, "Từ điển\nriêng", hinh::TU_DIEN, "Mở danh sách tên nguyên liệu, nhà cung cấp"),
    (X_EXCEL, "Excel", hinh::EXCEL, "Xuất ra Excel"),
    (X_WORD, "Word", hinh::WORD, "Xuất ra Word"),
    (X_TXT, "Văn bản\nTXT", hinh::VAN_BAN, "Xuất ra văn bản TXT"),
    (X_LO, "Thông tin\nlô", hinh::NHAN, "Lấy tên hàng, số lô, ngày, nhà sản xuất ra Excel"),
    (X_KIEM, "So với\ngiới hạn", hinh::KIEM, "Báo dòng có kết quả nằm ngoài giới hạn"),
    (TIM_NHIEU, "Tìm trong\nnhiều file", hinh::TIM_NHIEU, "Tìm chữ trong mọi file PDF của một thư mục"),
    (SO_SANH, "So sánh\nhai file", hinh::SO_SANH, "Đặt hai bản PDF cạnh nhau, tô chỗ khác"),
    (SUA_HONG, "Sửa file\nhỏng", hinh::SUA_HONG, "Cứu file PDF bị hỏng"),
    (SANG_TOI, "Sáng/tối", hinh::TRANG_TOI, "Đổi màu giao diện sáng hoặc tối. Trang PDF giữ nguyên màu"),
    (GIOI_THIEU, "Giới\nthiệu", hinh::GIOI_THIEU, "Phiên bản và giấy phép"),
];

/// Tab và các nhóm lệnh của nó. Tab đầu là menu Tệp nên không có nhóm.
pub(super) const TAB: [(&str, &[&[usize]]); 5] = [
    ("Tệp", &[]),
    ("Trang chủ", &[&[XEM, CHEP], &[VUA_NGANG, PHONG_TO, THU_NHO], &[COT, KHUNG], &[SUA_DONG, THEM_CHU, THEM_ANH], &[TO_SANG, V_BUT], &[OCR, R_KE], &[X_EXCEL, X_WORD]]),
    ("Chỉnh sửa", &[&[XEM], &[SUA_DONG, SUA_DOAN, THEM_CHU, THEM_ANH], &[CHE, XOA_VUNG], &[TO_SANG], &[V_BUT, V_BUT + 1, V_BUT + 2, V_BUT + 3, V_BUT + 4], &[V_BUT + 5]]),
    ("Xem và trang", &[&[XEM, XEM_CHU], &[VUA_NGANG, PHONG_TO, THU_NHO, XOAY_XEM], &[COT, KHUNG], &[GHEP, TACH], &[XOAY_T, XOAY_P], &[LEN, XUONG], &[XOA], &[SANG_TOI]]),
    ("OCR và công cụ", &[&[OCR, OCR_LAI, HANG_LOAT], &[KHUNG, R_KE, TU_DIEN], &[X_EXCEL, X_WORD, X_TXT], &[X_LO, X_KIEM], &[TIM_NHIEU, SO_SANH, SUA_HONG], &[GIOI_THIEU]]),
];

/// Tab có các nút vẽ.
pub(super) const TAB_VE: usize = 2;

/// Các phần của ribbon.
pub(super) struct Ruy {
    /// Nút của `LENH`, cùng thứ tự.
    pub nut: Vec<HWND>,
    pub tab: Vec<HWND>,
    /// Nút trên thanh tiêu đề: mở, lưu, hoàn tác; sáng/tối; thu, phóng, đóng cửa sổ.
    pub nhanh: Vec<HWND>,
    pub cua: Vec<HWND>,
    pub gap: HWND,
    pub dang: usize,
    /// Đang thu gọn, chỉ còn hàng tab.
    pub thu: bool,
    vach: Vec<i32>,
    /// Chỗ ghi tên file trên thanh tiêu đề.
    ten: RECT,
}
impl Default for Ruy {
    fn default() -> Self {
        Self { nut: vec![], tab: vec![], nhanh: vec![], cua: vec![], gap: null_mut(), dang: 1, thu: false, vach: vec![], ten: unsafe { std::mem::zeroed() } }
    }
}

/// Ngừng vẽ `h` trong lúc sắp lại các nút con, rồi vẽ một lần. Không có bước này thì nút đang dời chỗ để lại vệt màu.
pub(super) fn sap_yen(h: HWND, f: impl FnOnce()) {
    unsafe {
        let hien = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0;
        if hien {
            SendMessageW(h, WM_SETREDRAW, 0, 0);
        }
        f();
        if hien {
            SendMessageW(h, WM_SETREDRAW, 1, 0);
            RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        }
    }
}

// ---- Màu tối cho phần của Windows ----

/// Gọi hàm của uxtheme theo số thứ tự. Windows 10 chưa có hàm công khai để thanh cuộn và menu có màu tối.
unsafe fn ham(so: usize) -> FARPROC {
    static UX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let m = *UX.get_or_init(|| LoadLibraryW(w("uxtheme.dll").as_ptr()) as usize) as HMODULE;
    // Số thứ tự này chỉ đúng từ Windows 10 bản 1903
    static MOI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let moi = *MOI.get_or_init(|| so_ban_windows() >= 18362);
    if m.is_null() || !moi { None } else { GetProcAddress(m, so as *const u8) }
}

/// Số bản dựng của Windows, lấy từ ntdll vì GetVersionEx trả số cũ.
unsafe fn so_ban_windows() -> u32 {
    #[repr(C)]
    struct Ban { co: u32, chinh: u32, phu: u32, dung: u32, nen: u32, goi: [u16; 128] }
    let m = GetModuleHandleW(w("ntdll.dll").as_ptr());
    let Some(f) = GetProcAddress(m, c"RtlGetVersion".as_ptr() as _) else { return 0 };
    let f: unsafe extern "system" fn(*mut Ban) -> i32 = std::mem::transmute(f);
    let mut b: Ban = std::mem::zeroed();
    b.co = std::mem::size_of::<Ban>() as u32;
    f(&mut b);
    b.dung
}

/// Cho cả app dùng menu, thanh cuộn sáng hoặc tối.
unsafe fn dat_app_toi(toi: bool) {
    if let Some(f) = ham(135) {
        let f: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
        f(if toi { 2 } else { 3 });
    }
    if let Some(f) = ham(136) {
        let f: unsafe extern "system" fn() = std::mem::transmute(f);
        f();
    }
}

pub(super) unsafe fn dat_toi_cho(h: HWND, lop: &str) {
    if let Some(f) = ham(133) {
        let f: unsafe extern "system" fn(HWND, i32) -> i32 = std::mem::transmute(f);
        f(h, dang_toi() as i32);
    }
    let t = if dang_toi() { format!("DarkMode_{lop}") } else { lop.into() };
    SetWindowTheme(h, w(t).as_ptr(), null());
}

/// Vẽ đầu cột của danh sách, vì Windows không đổi màu chữ ở đó.
pub(super) unsafe extern "system" fn tt_ds(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if m == WM_NOTIFY && (*(lp as *const NMHDR)).code == NM_CUSTOMDRAW {
        let d = &*(lp as *const NMCUSTOMDRAW);
        match d.dwDrawStage {
            CDDS_PREPAINT => {
                // Phần trống bên phải cột cuối
                let mut r: RECT = std::mem::zeroed();
                GetClientRect(d.hdr.hwndFrom, &mut r);
                to_o(d.hdc, r, mau().khung);
                return CDRF_NOTIFYITEMDRAW as LRESULT;
            }
            CDDS_ITEMPREPAINT => {
                let mut b = [0u16; 100];
                let mut i = HDITEMW { mask: HDI_TEXT, pszText: b.as_mut_ptr(), cchTextMax: 100, ..std::mem::zeroed() };
                SendMessageW(d.hdr.hwndFrom, HDM_GETITEMW, d.dwItemSpec, &mut i as *mut _ as LPARAM);
                let mut r = d.rc;
                to_o(d.hdc, r, mau().khung);
                to_o(d.hdc, RECT { left: r.right - 1, ..r }, mau().vien);
                to_o(d.hdc, RECT { top: r.bottom - 1, ..r }, mau().vien);
                r.left += 6;
                r.right -= 4;
                SetBkMode(d.hdc, TRANSPARENT as _);
                SetTextColor(d.hdc, mau_gdi(mau().mo));
                DrawTextW(d.hdc, b.as_ptr(), -1, &mut r, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            _ => {}
        }
    }
    DefSubclassProc(h, m, wp, lp)
}

pub(super) unsafe fn to_o(dc: HDC, r: RECT, m: hinh::Mau) {
    SetDCBrushColor(dc, mau_gdi(m));
    FillRect(dc, &r, GetStockObject(DC_BRUSH) as HBRUSH);
}

/// Chỗ nhớ lựa chọn sáng/tối và ribbon thu gọn, cạnh từ điển riêng.
fn tep_cai_dat(td: &Path) -> PathBuf {
    td.with_file_name("cai_dat.txt")
}

impl App {
    pub(super) fn dung_ruy(&mut self) {
        let c = self.chinh;
        let mut r = Ruy::default();
        for (id, b, t) in [(MO, hinh::MO, "Mở file PDF hoặc ảnh quét (Ctrl+O)"), (LUU, hinh::LUU, "Lưu ra file mới, không ghi đè file gốc (Ctrl+S)"), (HOAN_TAC, hinh::HOAN_TAC, "Hoàn tác thao tác vừa làm (Ctrl+Z)")] {
            r.nhanh.push(self.nut_nho(c, id, b, t));
        }
        r.nhanh.push(self.nut_nho(c, SANG_TOI, hinh::TRANG_TOI, "Đổi giao diện sáng hoặc tối"));
        for (id, b, t) in [(CS_THU, hinh::CS_THU, "Thu nhỏ cửa sổ"), (CS_PHONG, hinh::CS_PHONG, "Phóng to cửa sổ"), (CS_DONG, hinh::DONG, "Đóng")] {
            // Phím Tab bỏ qua ba nút này, như mọi cửa sổ Windows
            let h = self.tao("BUTTON", t, BS_OWNERDRAW as u32, 0, c, id);
            crate::nut::gan(h, Dang2::CuaSo(id == CS_DONG), Some(b));
            r.cua.push(h);
        }
        for (i, (t, _)) in TAB.iter().enumerate() {
            r.tab.push(self.nut_chu(c, R_TAB + i, t, 0, Dang2::Tab, None));
        }
        r.gap = self.nut_nho(c, R_GAP, hinh::GAP_LEN, "Thu gọn hoặc mở lại hàng nút (Ctrl+F1)");
        for h in r.nhanh.iter().chain(&r.cua).chain(&r.tab).chain([&r.gap]) {
            hien(*h, true);
        }
        self.ruy = self.tao("QCFRuy", "", WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, c, 0);
        for (id, t, b, chi) in LENH {
            let h = self.nut_chu(self.ruy, *id, t, 0, Dang2::Lon, Some(b));
            self.chi_dan(h, chi);
            r.nut.push(h);
        }
        self.r = r;
    }

    pub(super) fn cac_o_ruy(&self) -> impl Iterator<Item = &HWND> {
        self.r.nut.iter().chain(&self.r.nhanh)
    }

    pub(super) fn cao_nhom(&self) -> i32 {
        self.px(if self.r.thu { 0 } else if self.gon { CAO_NHOM_GON } else { CAO_NHOM })
    }

    /// Bề rộng nút của lệnh thứ `i` khi có chữ.
    fn rong_nut(&self, i: usize) -> i32 {
        (self.rong_chu(&doc_chu(self.r.nut[i]), self.font) + self.px(14)).max(self.px(54))
    }

    /// Xếp thanh tiêu đề và hàng tab. `r`: bề ngang cửa sổ.
    pub(super) fn xep_ruy(&mut self, r: i32) {
        let p = |n| self.px(n);
        let dat = |h: HWND, x: i32, y: i32, w: i32, c: i32| unsafe { SetWindowPos(h, null_mut(), x, y, w.max(0), c.max(0), SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
        let cao = p(CAO_TIEU_DE);
        let mut x = p(40);
        for h in &self.r.nhanh[..3] {
            dat(*h, x, p(3), p(32), p(28));
            x += p(34);
        }
        let mut xp = r;
        for h in self.r.cua.iter().rev() {
            xp -= p(46);
            dat(*h, xp, 1, p(46), cao - 1);
        }
        xp -= p(40);
        dat(self.r.nhanh[3], xp, p(3), p(32), p(28));
        // Ô tìm ở giữa cửa sổ; hẹp thì nhường chỗ cho tên file
        let trai = x + p(130);
        let rt = (r * 27 / 100).clamp(p(180), p(370)).min(xp - p(12) - trai);
        let t = ((r - rt) / 2).max(trai).min(xp - p(12) - rt);
        let o_tim = RECT { left: t, top: p(4), right: t + rt, bottom: p(30) };
        dat(self.tim, t + p(32), p(9), rt - p(40), p(17));
        let ten = RECT { left: x + p(10), top: 0, right: t - p(12), bottom: cao };
        // Hàng tab: chỗ cho mỗi tab đủ để chữ đậm không đẩy tab khác
        let mut x = p(4);
        for h in &self.r.tab {
            let w = self.rong_chu(&doc_chu(*h), self.font_dam) + p(22);
            dat(*h, x, cao, w, p(CAO_TAB));
            x += w;
        }
        dat(self.r.gap, r - p(38), cao + p(1), p(30), p(24));
        // Mọi tab cùng một chiều cao, để đổi tab không làm trang nhảy
        let rong = |g: &[&[usize]]| g.iter().map(|n| n.iter().map(|id| self.rong_nut(self.vt_lenh(*id)) + p(2)).sum::<i32>() + p(13)).sum::<i32>();
        let gon = TAB.iter().map(|(_, g)| rong(g)).max().unwrap_or(0) + p(6) > r;
        self.o_tim = o_tim;
        self.r.ten = ten;
        self.gon = gon;
    }

    fn vt_lenh(&self, id: usize) -> usize {
        LENH.iter().position(|l| l.0 == id).unwrap_or(0)
    }

    /// Xếp nút của tab đang mở.
    pub(super) fn xep_nhom(&mut self) {
        let mut vach = vec![];
        sap_yen(self.ruy, || {
            let p = |n| self.px(n);
            let c = self.cao_nhom();
            // Còn chỗ trống bên phải thì giãn đều các nút ra cho kín, nhưng không quá thưa
            let rong = |i: usize| if self.gon { p(38) } else { self.rong_nut(i) };
            let g = TAB[self.r.dang].1;
            let can: i32 = g.iter().map(|n| n.iter().map(|id| rong(self.vt_lenh(*id)) + p(2)).sum::<i32>()).sum::<i32>() + p(13) * (g.len() as i32 - 1).max(0);
            let gian = ((vung(self.chinh).0 - p(10)) as f32 / can.max(1) as f32).clamp(1.0, 2.0);
            let k = |v: i32| (v as f32 * gian) as i32;
            let mut x = p(6);
            let mut co = vec![false; LENH.len()];
            for (n, g) in g.iter().enumerate() {
                if n > 0 {
                    vach.push(x + k(p(12)) / 2 - p(1));
                    x += k(p(13));
                }
                for id in *g {
                    let i = self.vt_lenh(*id);
                    let (h, w) = (self.r.nut[i], k(rong(i)));
                    crate::nut::thu_gon(h, self.gon);
                    unsafe { SetWindowPos(h, null_mut(), x, p(1), w, c - p(4), SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
                    co[i] = true;
                    x += w + k(p(2));
                }
            }
            for (h, co) in self.r.nut.iter().zip(co) {
                hien(*h, co && !self.r.thu);
            }
        });
        self.r.vach = vach;
        for (i, h) in self.r.tab.iter().enumerate() {
            crate::nut::bat(*h, i == self.r.dang);
        }
        crate::nut::doi_hinh(self.r.gap, if self.r.thu { hinh::GAP_XUONG } else { hinh::GAP_LEN });
    }

    /// Mở tab `i`. Ribbon đang thu gọn thì mở ra.
    pub(super) fn mo_tab(&mut self, i: usize) {
        if self.r.thu {
            self.doi_cao(|a| (a.r.thu, a.r.dang) = (false, i));
            self.ghi_cai_dat();
        } else if i != self.r.dang {
            self.r.dang = i;
            self.xep_nhom();
            // Các nút vẽ nằm ở tab Chỉnh sửa; sang tab khác thì hiện trên thanh thứ hai
            self.xep_thanh(vung(self.chinh).0);
        }
    }

    pub(super) fn gap_ruy(&mut self) {
        let thu = !self.r.thu;
        self.doi_cao(|a| a.r.thu = thu);
        self.ghi_cai_dat();
    }

    /// Đổi chiều cao phần trên mà trang vẫn đứng yên trước mắt.
    pub(super) fn doi_cao(&mut self, f: impl FnOnce(&mut Self)) {
        let (y0, cy) = (self.y_xem, self.l.cy);
        f(self);
        self.xep();
        self.l.cy = cy + self.y_xem - y0;
        self.thanh_cuon();
        ve_lai(self.xem);
    }

    /// Chế độ `c` được bật từ phím tắt hay menu: mở tab có nút của nó.
    pub(super) fn tab_cho(&mut self, id: usize) {
        let co = |i: usize| TAB[i].1.iter().any(|g| g.contains(&id));
        if !self.r.thu && !co(self.r.dang) {
            if let Some(i) = (2..TAB.len()).find(|i| co(*i)) {
                self.mo_tab(i);
            }
        }
    }

    /// Lệnh ứng với chế độ đang bật; None khi chỉ xem.
    pub(super) fn lenh_che_do(&self) -> Option<usize> {
        Some(match self.l.che_do {
            CheDo::Xem => return None,
            CheDo::SuaDong => SUA_DONG,
            CheDo::SuaDoan => SUA_DOAN,
            CheDo::ThemChu => THEM_CHU,
            CheDo::ThemAnh => THEM_ANH,
            CheDo::Che => CHE,
            CheDo::XoaVung => XOA_VUNG,
            CheDo::To => TO_SANG,
            CheDo::Ve(b) => V_BUT + thanh::BUT.iter().position(|x| x.1 == b).unwrap_or(0),
        })
    }

    /// Nút nào đang bật.
    pub(super) fn dong_bo_nut(&self) {
        let chon = self.lenh_che_do().unwrap_or(if self.l.tl.is_some() && !self.xem_chu { XEM } else { 0 });
        for ((id, ..), h) in LENH.iter().zip(&self.r.nut) {
            crate::nut::bat(*h, *id == chon || (*id == COT && self.hien_cot) || (*id == KHUNG && self.kieu_khung == Khung::Soat) || (*id == XEM_CHU && self.xem_chu) || (*id == XOAY_XEM && self.l.xoay_xem != 0) || (*id == HANG_LOAT && self.kieu_khung == Khung::Hang));
        }
    }

    /// Nút nào bấm được.
    pub(super) fn mo_nut(&self) {
        let (co, ban) = (self.l.tl.is_some(), self.ocr.ban);
        let duoc = |id: usize| match id {
            MO | HANG_LOAT | TIM_NHIEU | SUA_HONG | TU_DIEN | GIOI_THIEU | SANG_TOI => true,
            OCR => co || ban,
            OCR_LAI => co && !ban,
            HOAN_TAC => self.l.co_hoan_tac(),
            _ => co,
        };
        for h in self.r.nut.iter().chain(&self.r.nhanh).chain(&self.nut_phong) {
            unsafe {
                let mo = duoc(GetDlgCtrlID(*h) as usize);
                // Nút vừa tắt mà đang giữ con trỏ phím thì trả về trang, không thì phím tắt mất tác dụng
                if !mo && GetFocus() == *h {
                    SetFocus(self.xem);
                }
                if (IsWindowEnabled(*h) != 0) != mo {
                    EnableWindow(*h, mo as i32);
                }
            }
        }
        let ocr = self.r.nut[self.vt_lenh(OCR)];
        let chu = if ban { "Hủy" } else { "OCR" };
        if doc_chu(ocr) != chu {
            dat_chu(ocr, chu);
            crate::nut::doi_hinh(ocr, if ban { hinh::DUNG } else { hinh::OCR });
            ve_lai(ocr);
        }
    }

    // ---- Sáng, tối ----

    pub(super) fn doc_cai_dat(&mut self) {
        let s = std::fs::read_to_string(tep_cai_dat(&self.l.td_tep)).unwrap_or_default();
        hinh::dat_toi(s.lines().any(|d| d.trim() == "giao_dien=toi"));
        self.r.thu = s.lines().any(|d| d.trim() == "hang_nut=thu_gon");
    }

    /// Không ghi được thì thôi: lần sau mở app chỉ về mặc định.
    fn ghi_cai_dat(&self) {
        let s = format!("giao_dien={}\r\nhang_nut={}\r\n", if dang_toi() { "toi" } else { "sang" }, if self.r.thu { "thu_gon" } else { "mo" });
        let _ = std::fs::write(tep_cai_dat(&self.l.td_tep), s);
    }

    pub(super) fn doi_sang_toi(&mut self) {
        hinh::dat_toi(!dang_toi());
        self.ghi_cai_dat();
        self.ap_mau();
    }

    /// Đưa bộ màu đang dùng lên mọi phần của cửa sổ.
    pub(super) fn ap_mau(&mut self) {
        let m = mau();
        unsafe {
            dat_app_toi(dang_toi());
            dat_toi_cho(self.chinh, "Explorer");
            for (b, m) in [(&mut self.co_nen, m.nen), (&mut self.co_khung, m.khung), (&mut self.co_vien, m.vien), (&mut self.co_o, m.o)] {
                let cu = std::mem::replace(b, CreateSolidBrush(mau_gdi(m)));
                if !cu.is_null() {
                    DeleteObject(cu);
                }
            }
            for h in [self.xem, self.van, self.ds, self.kiem, self.tn[5], self.h.o[5], self.chu_thich] {
                dat_toi_cho(h, "Explorer");
            }
            for h in [self.k.font.0, self.k.co.0, self.k.day.0] {
                dat_toi_cho(h, "CFD");
                // Danh sách thả xuống là cửa sổ riêng
                let mut i = COMBOBOXINFO { cbSize: std::mem::size_of::<COMBOBOXINFO>() as u32, ..std::mem::zeroed() };
                if GetComboBoxInfo(h, &mut i) != 0 {
                    dat_toi_cho(i.hwndList, "Explorer");
                }
            }
            for h in [self.kiem, self.tn[5], self.h.o[5]] {
                SendMessageW(h, LVM_SETBKCOLOR, 0, mau_gdi(m.o) as LPARAM);
                SendMessageW(h, LVM_SETTEXTBKCOLOR, 0, mau_gdi(m.o) as LPARAM);
                SendMessageW(h, LVM_SETTEXTCOLOR, 0, mau_gdi(m.chu) as LPARAM);
            }
        }
        let b = if dang_toi() { hinh::TRANG_SANG } else { hinh::TRANG_TOI };
        crate::nut::doi_hinh(self.r.nhanh[3], b);
        crate::nut::doi_hinh(self.r.nut[self.vt_lenh(SANG_TOI)], b);
        unsafe { RedrawWindow(self.chinh, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN) };
    }

    // ---- Thanh tiêu đề ----

    pub(super) unsafe fn ve_tieu_de(&self, dc: HDC, r: i32) {
        let p = |n| self.px(n);
        let m = mau();
        // Windows bỏ viền trên khi app tự vẽ tiêu đề
        to_o(dc, RECT { left: 0, top: 0, right: r, bottom: 1 }, m.vien);
        DrawIconEx(dc, p(11), p(7), GetClassLongPtrW(self.chinh, GCLP_HICON) as HICON, p(20), p(20), 0, null_mut(), DI_NORMAL);
        let ten = doc_chu(self.chinh);
        let mut o = self.r.ten;
        let cu = SelectObject(dc, self.font);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, mau_gdi(if GetActiveWindow() == self.chinh { m.chu } else { m.mo }));
        DrawTextW(dc, w(ten).as_ptr(), -1, &mut o, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
        SelectObject(dc, cu);
        let t = &self.o_tim;
        let mut b = hinh::Bang::moi(t.right - t.left, t.bottom - t.top, m.nen);
        b.khung([0.5, 0.5, b.w as f32 - 0.5, b.h as f32 - 0.5], p(4) as f32, Some(m.o), Some((if GetFocus() == self.tim { m.nhan } else { m.vien_o }, self.dpi as f32 / 96.0)));
        b.bieu_tuong(hinh::KINH, p(9) as f32, p(4) as f32, p(18) as f32, false);
        crate::nut::dan_bang(dc, t.left, t.top, &b);
    }

    pub(super) fn ve_lai_tieu_de(&self) {
        let r = RECT { left: 0, top: 0, right: vung(self.chinh).0, bottom: self.px(CAO_TIEU_DE) };
        unsafe { InvalidateRect(self.chinh, &r, 1) };
    }

    /// Bề dày viền kéo giãn cửa sổ ở cạnh trên.
    unsafe fn day_vien(&self) -> i32 {
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, self.dpi as u32) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, self.dpi as u32)
    }

    /// Bỏ thanh tiêu đề của Windows, giữ viền ba cạnh còn lại để vẫn kéo giãn được.
    pub(super) unsafe fn tinh_khung(&self, h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let r = lp as *mut RECT;
        let tren = (*r).top;
        let kq = DefWindowProcW(h, WM_NCCALCSIZE, wp, lp);
        (*r).top = tren + if IsZoomed(h) != 0 { self.day_vien() } else { 0 };
        kq
    }

    /// Con trỏ đang ở phần nào của cửa sổ.
    pub(super) unsafe fn cham(&self, h: HWND, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let kq = DefWindowProcW(h, WM_NCHITTEST, wp, lp);
        if kq != HTCLIENT as LRESULT {
            return kq;
        }
        let mut p = POINT { x: vi_tri(lp).0, y: vi_tri(lp).1 };
        ScreenToClient(h, &mut p);
        let rong = vung(h).0;
        let (goc, day) = (self.px(12), self.day_vien());
        (if IsZoomed(h) == 0 && p.y < day {
            if p.x < goc { HTTOPLEFT } else if p.x >= rong - goc { HTTOPRIGHT } else { HTTOP }
        } else if p.y < self.px(CAO_TIEU_DE) && PtInRect(&self.o_tim, p) == 0 {
            HTCAPTION
        } else {
            HTCLIENT
        }) as LRESULT
    }
}

pub(super) unsafe extern "system" fn tt_ruy(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_COMMAND | WM_DRAWITEM => SendMessageW(a.chinh, m, wp, lp),
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let (r, c) = vung(h);
            FillRect(dc, &RECT { left: 0, top: 0, right: r, bottom: c - 1 }, a.co_nen);
            FillRect(dc, &RECT { left: 0, top: c - 1, right: r, bottom: c }, a.co_vien);
            for v in &a.r.vach {
                FillRect(dc, &RECT { left: *v, top: a.px(5), right: v + 1, bottom: c - a.px(6) }, a.co_vien);
            }
            EndPaint(h, &p);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn moi_lenh_deu_co_trong_mot_tab() {
        for (id, ..) in LENH {
            assert!(TAB.iter().any(|t| t.1.iter().any(|g| g.contains(id))), "lệnh {id} không nằm ở tab nào");
        }
        for id in TAB.iter().flat_map(|t| t.1).flat_map(|g| g.iter()) {
            assert_eq!(LENH.iter().filter(|l| l.0 == *id).count(), 1, "lệnh {id}");
        }
    }
}
