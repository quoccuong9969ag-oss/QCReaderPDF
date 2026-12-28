//! Thanh thứ hai, chỉ hiện khi đang sửa chữ, tô sáng hoặc vẽ: chọn font, cỡ, màu, công cụ vẽ.
use super::*;

/// Chiều cao của thanh ở 96 dpi.
pub(super) const CAO_THANH: i32 = 38;
use qcf_pdf::{cat_font, sua::{DoiKieu, Kieu}};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Thanh {
    An,
    Chu,
    To,
    Ve,
    /// Chỉ có lời hướng dẫn và nút Xong.
    Khac,
}

/// Ba font đi kèm app, đứng đầu danh sách.
const KEM: [&str; 3] = ["Không chân (đi kèm)", "Có chân (đi kèm)", "Đều nét (đi kèm)"];
const CO: [&str; 15] = ["8", "9", "10", "11", "12", "13", "14", "16", "18", "20", "24", "28", "36", "48", "72"];
const DAY: [f32; 6] = [0.75, 1.0, 2.0, 3.0, 5.0, 8.0];
/// Màu cho chữ và nét vẽ.
const MAU: [[u8; 3]; 8] = [[0, 0, 0], [220, 38, 38], [29, 78, 200], [22, 130, 70], [234, 110, 20], [130, 60, 180], [110, 118, 130], [255, 255, 255]];
/// Màu nhạt cho tô sáng.
const MAU_TO: [[u8; 3]; 6] = [[255, 236, 92], [168, 236, 150], [150, 224, 250], [255, 180, 210], [255, 208, 130], [216, 192, 250]];

pub(super) const BUT: [(usize, But, &str, crate::nut::BieuTuong); 6] = [
    (F_BUT, But::TuDo, "Bút vẽ tự do", hinh::BUT),
    (F_BUT + 1, But::Duong, "Đường thẳng (giữ Shift để thẳng góc)", hinh::DUONG),
    (F_BUT + 2, But::MuiTen, "Mũi tên (giữ Shift để thẳng góc)", hinh::MUI_TEN),
    (F_BUT + 3, But::Khung, "Khung chữ nhật (giữ Shift để vuông)", hinh::HINH_KHUNG),
    (F_BUT + 4, But::Elip, "Hình elip (giữ Shift để tròn)", hinh::ELIP),
    (F_BUT + 5, But::Tay, "Tẩy nét vẽ và chỗ highlight", hinh::TAY),
];

/// Các control trên thanh.
#[derive(Default)]
pub(super) struct ThanhKieu {
    pub font: HWNDn,
    pub co: HWNDn,
    pub dam: HWNDn,
    pub nghieng: HWNDn,
    pub mau: Vec<HWND>,
    pub khac: HWNDn,
    pub but: Vec<HWND>,
    pub day: HWNDn,
    pub nhac: HWNDn,
    pub xong: HWNDn,
    /// Mục đầu danh sách font: tên font gốc của dòng đang sửa.
    goc: Option<String>,
    /// Font của máy viết được tiếng Việt.
    may: Vec<String>,
    /// Tên font của máy đã được cấp số `ho`, bắt đầu từ 3.
    da_cap: Vec<String>,
}

/// HWND có giá trị mặc định.
#[derive(Clone, Copy)]
pub(super) struct HWNDn(pub HWND);
impl Default for HWNDn {
    fn default() -> Self {
        Self(null_mut())
    }
}

/// Kiểu chữ đang chọn; None là chưa biết (chữ trên bản quét, đo được khi ghi).
struct Dang {
    ho: Option<u8>,
    co: Option<f32>,
    dam: bool,
    nghieng: bool,
    mau: Option<[u8; 3]>,
}

fn rut_ten(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Font của máy ứng với tên font trong PDF, ví dụ TimesNewRomanPS-BoldMT là Times New Roman.
pub(super) fn font_giong<'a>(may: &'a [String], ten: &str) -> Option<&'a String> {
    let t = rut_ten(ten);
    may.iter().filter(|m| t.starts_with(&rut_ten(m))).max_by_key(|m| m.len())
}

/// Đọc cỡ chữ người dùng gõ, nhận cả dấu phẩy.
pub(super) fn doc_co(s: &str) -> Option<f32> {
    s.trim().replace(',', ".").parse::<f32>().ok().filter(|c| (4.0..=200.0).contains(c))
}
fn viet_co(c: f32) -> String {
    let c = (c * 10.0).round() / 10.0;
    if c.fract() == 0.0 { format!("{c:.0}") } else { format!("{c:.1}").replace('.', ",") }
}

unsafe extern "system" fn gom_font(f: *const LOGFONTW, _: *const TEXTMETRICW, loai: u32, ra: LPARAM) -> i32 {
    let ten = chuoi(&(*f).lfFaceName).to_string_lossy().to_string();
    let ra = &mut *(ra as *mut Vec<String>);
    // Bỏ font chữ dọc và font không phải TrueType
    if loai & 4 != 0 && !ten.starts_with('@') && !ra.contains(&ten) {
        ra.push(ten);
    }
    1
}

/// Font của máy có đủ chữ tiếng Việt.
fn liet_ke_font() -> Vec<String> {
    let mut ra: Vec<String> = vec![];
    unsafe {
        let dc = GetDC(null_mut());
        let f = LOGFONTW { lfCharSet: VIETNAMESE_CHARSET, ..std::mem::zeroed() };
        EnumFontFamiliesExW(dc, &f, Some(gom_font), &mut ra as *mut _ as LPARAM, 0);
        ReleaseDC(null_mut(), dc);
    }
    ra.sort_by_key(|t| t.to_lowercase());
    ra
}

/// Lấy file font từ Windows rồi rút gọn để nhúng.
fn lay_font(ten: &str, dam: bool, nghieng: bool) -> anyhow::Result<cat_font::FontGon> {
    unsafe {
        let dc = GetDC(null_mut());
        let f = CreateFontW(-100, 0, 0, 0, if dam { 700 } else { 400 }, nghieng as u32, 0, 0, VIETNAMESE_CHARSET as u32, OUT_TT_ONLY_PRECIS as u32, 0, 0, 0, w(ten).as_ptr());
        let cu = SelectObject(dc, f);
        let r = cat_font::cat(|t| {
            let t = u32::from_le_bytes(*t);
            let n = GetFontData(dc, t, 0, null_mut(), 0);
            if n == GDI_ERROR as u32 || n == 0 {
                return None;
            }
            let mut d = vec![0u8; n as usize];
            (GetFontData(dc, t, 0, d.as_mut_ptr() as _, n) == n).then_some(d)
        });
        SelectObject(dc, cu);
        DeleteObject(f);
        ReleaseDC(null_mut(), dc);
        r
    }
}

/// Mã thông báo riêng: danh sách đã khép, lấy mục đang chọn.
const CHON_XONG: u32 = 0x7F01;

impl App {
    pub(super) fn loai_thanh(&self) -> Thanh {
        match self.l.che_do {
            CheDo::Xem => Thanh::An,
            CheDo::SuaDong | CheDo::SuaDoan | CheDo::ThemChu => Thanh::Chu,
            CheDo::To => Thanh::To,
            CheDo::Ve(_) => Thanh::Ve,
            _ => Thanh::Khac,
        }
    }

    pub(super) fn dung_thanh(&mut self) {
        let t = self.thanh;
        let combo = WS_TABSTOP | WS_VSCROLL;
        let mut k = ThanhKieu {
            font: HWNDn(self.tao("COMBOBOX", "", combo | (CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32, 0, t, F_FONT)),
            co: HWNDn(self.tao("COMBOBOX", "", combo | (CBS_DROPDOWN | CBS_AUTOHSCROLL) as u32, 0, t, F_CO)),
            dam: HWNDn(self.nut_nho(t, F_DAM, hinh::DAM, "Chữ đậm")),
            nghieng: HWNDn(self.nut_nho(t, F_NGHIENG, hinh::NGHIENG, "Chữ nghiêng")),
            khac: HWNDn(self.nut_nho(t, F_MAU_KHAC, hinh::MAU_KHAC, "Chọn màu khác")),
            day: HWNDn(self.tao("COMBOBOX", "", combo | (CBS_DROPDOWNLIST | CBS_HASSTRINGS) as u32, 0, t, F_DAY)),
            nhac: HWNDn(self.tao("STATIC", "", SS_NOPREFIX | SS_LEFTNOWORDWRAP | SS_CENTERIMAGE, 0, t, 0)),
            xong: HWNDn(self.nut_chu(t, F_XONG, "Xong", 0, Dang2::Chinh, Some(hinh::XONG))),
            ..Default::default()
        };
        self.chi_dan(k.xong.0, "Thôi sửa hoặc vẽ, quay về xem trang (Esc)");
        self.chi_dan(k.font.0, "Font chữ");
        self.chi_dan(k.co.0, "Cỡ chữ");
        self.chi_dan(k.day.0, "Độ dày nét");
        for i in 0..MAU.len() {
            let h = self.tao("BUTTON", "Màu", WS_TABSTOP | BS_OWNERDRAW as u32, 0, t, F_MAU + i);
            crate::nut::gan(h, Dang2::OMau(MAU[i]), None);
            k.mau.push(h);
        }
        for (id, _, ten, b) in BUT {
            k.but.push(self.nut_nho(t, id, b, ten));
        }
        unsafe {
            for s in CO {
                SendMessageW(k.co.0, CB_ADDSTRING, 0, w(s).as_ptr() as LPARAM);
            }
            for d in DAY {
                SendMessageW(k.day.0, CB_ADDSTRING, 0, w(format!("{} pt", d.to_string().replace('.', ","))).as_ptr() as LPARAM);
            }
            for h in [k.font.0, k.co.0, k.day.0] {
                SendMessageW(h, CB_SETMINVISIBLE, 14, 0);
            }
        }
        self.k = k;
    }

    pub(super) fn cac_o_thanh(&self) -> Vec<HWND> {
        let k = &self.k;
        [k.font.0, k.co.0, k.dam.0, k.nghieng.0].into_iter().chain(k.but.iter().copied()).chain([k.day.0]).chain(k.mau.iter().copied()).chain([k.khac.0, k.nhac.0, k.xong.0]).collect()
    }

    pub(super) fn xep_thanh(&mut self, rong: i32) {
        let loai = self.loai_thanh();
        let p = |n| self.px(n);
        let k = &self.k;
        let cao = p(CAO_THANH);
        let mut x = p(10);
        // Dời nút khi thanh đang ngừng vẽ, không thì ô màu lướt qua chỗ cũ thành vệt
        sap_yen(self.thanh, || {
        let mut dat = |h: HWND, co: bool, w: i32, c: i32, sau: i32| {
            hien(h, co);
            if co {
                // Ô chọn: chiều cao ở đây là của danh sách thả xuống
                unsafe { MoveWindow(h, x, (cao - c.min(p(30))) / 2 + if c > p(100) { p(3) } else { 0 }, w, c, 0) };
                x += w + sau;
            }
        };
        let (chu, ve) = (loai == Thanh::Chu, loai == Thanh::Ve);
        // Cửa sổ hẹp thì ô font ngắn lại
        dat(k.font.0, chu, p(200).min((rong - p(525)).max(p(100))), p(320), p(6));
        dat(k.co.0, chu, p(62), p(320), p(8));
        dat(k.dam.0, chu, p(30), p(30), p(2));
        dat(k.nghieng.0, chu, p(30), p(30), p(12));
        for (i, h) in k.but.iter().enumerate() {
            dat(*h, ve && (self.r.thu || self.r.dang != TAB_VE), p(32), p(30), if i == 4 { p(10) } else if i == 5 { p(14) } else { p(2) });
        }
        dat(k.day.0, ve, p(76), p(320), p(12));
        for (i, h) in k.mau.iter().enumerate() {
            dat(*h, chu || ve || loai == Thanh::To && i < MAU_TO.len(), p(26), p(26), p(2));
        }
        dat(k.khac.0, chu || ve || loai == Thanh::To, p(30), p(30), p(14));
        let nut = p(82);
        unsafe {
            MoveWindow(k.xong.0, rong - nut - p(10), (cao - p(28)) / 2, nut, p(28), 0);
            MoveWindow(k.nhac.0, x, (cao - p(20)) / 2, (rong - nut - p(20) - x).max(0), p(20), 0);
        }
        hien(k.xong.0, loai != Thanh::An);
        hien(k.nhac.0, loai != Thanh::An);
        });
    }

    /// Kiểu chữ hiện tại của chỗ đang sửa hoặc sẽ thêm; None nếu chưa bấm vào chữ nào.
    fn kieu_dang(&self) -> Option<Dang> {
        let tu = |k: Kieu, ho: Option<u8>| Dang { ho, co: Some(k.co), dam: k.dam, nghieng: k.nghieng, mau: Some(k.mau) };
        if self.l.che_do == CheDo::ThemChu {
            return Some(tu(self.l.kieu_them, Some(self.l.kieu_them.ho)));
        }
        let d = self.l.doi_kieu;
        match &self.l.sua.as_ref()?.1 {
            DangSua::Chu(c, _) => Some(tu(d.ap(c.dong[0].kieu), d.ho)),
            DangSua::Quet(_) => Some(Dang { ho: d.ho, co: d.co, dam: d.dam.unwrap_or(false), nghieng: d.nghieng.unwrap_or(false), mau: d.mau }),
            DangSua::Them(..) => None,
        }
    }

    /// Đưa trạng thái hiện tại lên thanh.
    pub(super) fn dong_bo_thanh(&mut self) {
        let loai = self.loai_thanh();
        self.dong_bo_nut();
        for ((_, b, ..), h) in BUT.iter().zip(&self.k.but) {
            crate::nut::bat(*h, self.l.che_do == CheDo::Ve(*b));
        }
        let bang: &[[u8; 3]] = if loai == Thanh::To { &MAU_TO } else { &MAU };
        let mau = match loai {
            Thanh::To => Some(self.l.mau_to),
            Thanh::Ve => Some(self.l.mau_ve),
            _ => self.kieu_dang().and_then(|k| k.mau),
        };
        for (h, m) in self.k.mau.iter().zip(bang) {
            crate::nut::doi_mau(*h, *m);
            crate::nut::bat(*h, mau == Some(*m));
        }
        crate::nut::bat(self.k.khac.0, mau.is_some_and(|m| !bang.contains(&m)));
        unsafe {
            if loai == Thanh::Ve {
                let n = DAY.iter().position(|d| *d == self.l.day_ve).unwrap_or(2);
                SendMessageW(self.k.day.0, CB_SETCURSEL, n, 0);
            }
            if loai != Thanh::Chu {
                // Màu có thể còn đang tắt từ lúc sửa chữ mà chưa bấm vào dòng nào
                for h in self.k.mau.iter().chain([&self.k.khac.0]) {
                    EnableWindow(*h, 1);
                }
                return;
            }
            let k = self.kieu_dang();
            for h in [self.k.font.0, self.k.co.0, self.k.dam.0, self.k.nghieng.0, self.k.khac.0].iter().chain(&self.k.mau) {
                EnableWindow(*h, k.is_some() as i32);
            }
            self.nap_ds_font();
            let Some(k) = k else {
                dat_chu(self.k.co.0, "");
                SendMessageW(self.k.font.0, CB_SETCURSEL, 0, 0);
                crate::nut::bat(self.k.dam.0, false);
                crate::nut::bat(self.k.nghieng.0, false);
                return;
            };
            crate::nut::bat(self.k.dam.0, k.dam);
            crate::nut::bat(self.k.nghieng.0, k.nghieng);
            let co = k.co.map(viet_co).unwrap_or_default();
            if doc_chu(self.k.co.0) != co {
                dat_chu(self.k.co.0, &co);
            }
            let le = self.k.goc.is_some() as usize;
            let vt = match k.ho {
                None => 0,
                Some(h @ 0..=2) => le + h as usize,
                Some(h) => le + 3 + self.k.da_cap.get(h as usize - 3).and_then(|t| self.k.may.iter().position(|m| m == t)).unwrap_or(0),
            };
            SendMessageW(self.k.font.0, CB_SETCURSEL, vt, 0);
        }
    }

    /// Danh sách font; mục đầu là font gốc khi đang sửa chữ có sẵn.
    fn nap_ds_font(&mut self) {
        let goc = match self.l.sua.as_ref().map(|s| &s.1) {
            _ if self.l.che_do == CheDo::ThemChu => None,
            Some(DangSua::Chu(d, _)) => Some(format!("Giữ font gốc ({})", d.dong[0].ten_font)),
            _ => Some("Giữ font gốc".into()),
        };
        if self.k.may.is_empty() {
            self.k.may = liet_ke_font();
        } else if self.k.goc == goc {
            return;
        }
        self.k.goc = goc;
        unsafe {
            let h = self.k.font.0;
            SendMessageW(h, WM_SETREDRAW, 0, 0);
            SendMessageW(h, CB_RESETCONTENT, 0, 0);
            for s in self.k.goc.iter().map(String::as_str).chain(KEM).chain(self.k.may.iter().map(String::as_str)) {
                SendMessageW(h, CB_ADDSTRING, 0, w(s).as_ptr() as LPARAM);
            }
            SendMessageW(h, CB_SETDROPPEDWIDTH, self.px(280) as usize, 0);
            SendMessageW(h, WM_SETREDRAW, 1, 0);
        }
        ve_lai(self.k.font.0);
    }

    fn cap_ho(&mut self, ten: &str) -> u8 {
        let n = self.k.da_cap.iter().position(|t| t == ten).unwrap_or_else(|| {
            // Số `ho` chỉ tới 255; quá nhiều font trong một lần mở app thì dùng lại số cuối
            self.k.da_cap.truncate(250);
            self.k.da_cap.push(ten.into());
            self.k.da_cap.len() - 1
        });
        n as u8 + 3
    }

    /// Nạp font của máy cho kiểu `k` nếu chưa có.
    fn nap_font(&self, k: &Kieu) -> anyhow::Result<()> {
        if k.ho < 3 || self.l.pdf.font_ngoai(k).is_some() {
            return Ok(());
        }
        self.l.pdf.dat_font(k, lay_font(&self.k.da_cap[k.ho as usize - 3], k.dam, k.nghieng)?);
        Ok(())
    }

    /// Đổi kiểu chữ theo `f`, cho chữ sẽ thêm hoặc chỗ đang sửa. Font không dùng được thì báo và giữ kiểu cũ.
    fn dat_kieu(&mut self, f: impl FnOnce(&mut DoiKieu)) {
        let them = self.l.che_do == CheDo::ThemChu;
        let mut d = if them { DoiKieu::default() } else { self.l.doi_kieu };
        f(&mut d);
        let goc = match self.l.sua.as_ref().map(|s| &s.1) {
            _ if them => Some((self.l.kieu_them, None)),
            Some(DangSua::Chu(c, _)) => Some((c.dong[0].kieu, Some(c.dong[0].ten_font.clone()))),
            Some(DangSua::Quet(_)) => None,
            _ => return,
        };
        if let Some((k, ten)) = &goc {
            // Chọn lại đúng như cũ thì coi như không đổi
            d.dam = d.dam.filter(|v| *v != k.dam || d.ho.is_some());
            d.nghieng = d.nghieng.filter(|v| *v != k.nghieng || d.ho.is_some());
            d.co = d.co.filter(|v| viet_co(*v) != viet_co(k.co));
            d.mau = d.mau.filter(|v| *v != k.mau);
            // Đậm hay nghiêng thì phải có font khác: ưu tiên đúng font đó trên máy
            if let (Some(ten), None, true) = (ten, d.ho, d.doi_font()) {
                d.ho = Some(match font_giong(&self.k.may, ten).cloned() {
                    Some(t) => self.cap_ho(&t),
                    None => k.ho,
                });
            }
        } else {
            d.dam = d.dam.filter(|v| *v || d.ho.is_some());
            d.nghieng = d.nghieng.filter(|v| *v || d.ho.is_some());
        }
        let k = d.ap(goc.map_or_else(Kieu::default, |g| g.0));
        // Chữ quét: đậm nghiêng chỉ biết sau khi đo, nên nạp sẵn đủ bốn kiểu
        let bon = [(false, false), (true, false), (false, true), (true, true)].map(|(dam, nghieng)| Kieu { dam, nghieng, ..k });
        let r = if matches!(self.l.sua, Some((_, DangSua::Quet(_)))) { bon.iter().try_for_each(|k| self.nap_font(k)) } else { self.nap_font(&k) };
        if let Err(e) = r {
            bao_loi(format!("{e:#}"));
        } else if them {
            self.l.kieu_them = k;
        } else {
            self.l.doi_kieu = d;
        }
        self.dong_bo_thanh();
        self.dat_o_sua();
        self.ve_cho_sua();
    }

    /// Trả con trỏ gõ về ô chữ đang sửa, hoặc về trang.
    pub(super) fn ve_cho_sua(&self) {
        unsafe { SetFocus(if self.sua.is_null() { self.xem } else { self.sua }) };
    }

    /// Font, màu và vị trí của ô nhập trên trang, giống chữ sẽ ghi ra nhất có thể.
    pub(super) fn dat_o_sua(&mut self) {
        let (false, Some((i, hop))) = (self.sua.is_null(), self.o_sua) else { return };
        let m = self.l.hop_man(i, hop);
        let nhieu = self.l.che_do == CheDo::SuaDoan;
        let Some(k) = self.kieu_dang() else { return };
        // Chữ quét chưa đo cỡ: lấy theo chiều cao dòng
        let co = k.co.unwrap_or((hop[3] - hop[1]) * 0.8) * self.l.zoom;
        let co = co.clamp(self.px(11) as f32, self.px(90) as f32) as i32;
        let goc = match &self.l.sua {
            Some((_, DangSua::Chu(d, _))) => Some(&d.dong[0]),
            _ => None,
        };
        let kem = |h: u8| ["Arial", "Times New Roman", "Courier New"][h.min(2) as usize].to_string();
        let ten = match k.ho {
            Some(h) if h > 2 => self.k.da_cap[h as usize - 3].clone(),
            Some(h) => kem(h),
            None => goc.map_or("Segoe UI".into(), |d| font_giong(&self.k.may, &d.ten_font).cloned().unwrap_or_else(|| kem(d.kieu.ho))),
        };
        let (w0, h0) = (m[2] - m[0], m[3] - m[1]);
        unsafe {
            let f = CreateFontW(-co, 0, 0, 0, if k.dam { 700 } else { 400 }, k.nghieng as u32, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w(ten).as_ptr());
            let cu = SendMessageW(self.sua, WM_GETFONT, 0, 0) as HFONT;
            SendMessageW(self.sua, WM_SETFONT, f as WPARAM, 1);
            if !cu.is_null() && cu != self.font {
                DeleteObject(cu);
            }
            let rong = if nhieu { w0 + self.px(40) } else { w0 + self.px(80) }.max(self.px(160));
            let c = if nhieu { h0 + self.px(50) } else { co * 4 / 3 + self.px(8) };
            MoveWindow(self.sua, m[0] - self.px(3), m[1] - self.px(4), rong, c, 1);
        }
        self.co_o_sua();
        ve_lai(self.sua);
    }

    /// Ô sửa một dòng: chữ dài thì xuống hàng trong ô và ô cao thêm, để luôn thấy đủ cả dòng.
    pub(super) fn co_o_sua(&self) {
        let (false, Some((i, hop))) = (self.sua.is_null() || self.l.che_do == CheDo::SuaDoan, self.o_sua) else { return };
        let m = self.l.hop_man(i, hop);
        unsafe {
            let f = SendMessageW(self.sua, WM_GETFONT, 0, 0) as HFONT;
            let mut t: LOGFONTW = std::mem::zeroed();
            GetObjectW(f, std::mem::size_of::<LOGFONTW>() as i32, &mut t as *mut _ as _);
            let cao = t.lfHeight.abs() * 4 / 3;
            let (x, y) = (m[0] - self.px(3), m[1] - self.px(4));
            let cho = (self.l.vw - x.max(0) - self.px(6)).max(self.px(160));
            let rong = (self.rong_chu(&doc_chu(self.sua), f) + self.px(40)).max(m[2] - m[0] + self.px(80)).clamp(self.px(160).min(cho), cho);
            let dat = |c: i32| SetWindowPos(self.sua, null_mut(), x, y, rong, c, SWP_NOZORDER | SWP_NOACTIVATE);
            // Đặt bề ngang trước thì Windows mới đếm đúng số hàng
            dat(cao + self.px(8));
            let n = SendMessageW(self.sua, EM_GETLINECOUNT, 0, 0).clamp(1, 8) as i32;
            if n > 1 {
                dat(cao * n + self.px(8));
                SendMessageW(self.sua, EM_LINESCROLL, 0, -100);
            }
        }
    }

    /// Màu chữ và màu nền của ô nhập.
    pub(super) fn mau_o_sua(&self) -> ([u8; 3], [u8; 3]) {
        let m = self.kieu_dang().and_then(|k| k.mau).unwrap_or([0; 3]);
        // Chữ gần trắng thì nền ô phải tối mới thấy
        (m, if m.iter().map(|v| *v as u32).sum::<u32>() > 600 { [98, 106, 119] } else { hinh::TRANG })
    }

    fn dat_mau(&mut self, m: [u8; 3]) {
        match self.loai_thanh() {
            Thanh::To => self.l.mau_to = m,
            Thanh::Ve => self.l.mau_ve = m,
            _ => return self.dat_kieu(|d| d.mau = Some(m)),
        }
        // Đang cầm tẩy mà chọn màu thì muốn vẽ tiếp
        if self.l.che_do == CheDo::Ve(But::Tay) {
            self.cam_but(But::TuDo);
        }
        self.dong_bo_thanh();
        self.ve_cho_sua();
    }

    pub(super) fn cam_but(&mut self, b: But) {
        if b != But::Tay {
            self.but = b;
        }
        self.l.che_do = CheDo::Ve(b);
        self.loi_che_do();
        self.dong_bo_thanh();
        self.ve_cho_sua();
    }

    /// Xử lý cú bấm trên thanh. Trả về false nếu lệnh không thuộc thanh.
    pub(super) fn lenh_thanh(&mut self, id: usize, ma: u32) -> bool {
        // Danh sách còn đang thả thì mũi tên lên xuống mới chỉ là dò. Đợi danh sách khép lại mới nhận
        if matches!(id, F_FONT | F_CO | F_DAY) && matches!(ma, CBN_SELCHANGE | CBN_CLOSEUP) {
            unsafe { PostMessageW(self.chinh, WM_COMMAND, id | (CHON_XONG as usize) << 16, 0) };
            return true;
        }
        let tha = |h: HWND| unsafe { SendMessageW(h, CB_GETDROPPEDSTATE, 0, 0) } != 0;
        match id {
            F_FONT => {
                if ma == CHON_XONG && !tha(self.k.font.0) {
                    let vt = unsafe { SendMessageW(self.k.font.0, CB_GETCURSEL, 0, 0) };
                    let le = self.k.goc.is_some() as isize;
                    if vt < le {
                        self.dat_kieu(|d| (d.ho, d.dam, d.nghieng) = (None, None, None));
                    } else {
                        let n = (vt - le) as usize;
                        let ho = if n < 3 { n as u8 } else { self.k.may.get(n - 3).cloned().map_or(0, |t| self.cap_ho(&t)) };
                        self.dat_kieu(|d| d.ho = Some(ho));
                    }
                }
            }
            F_CO => {
                if ma == CHON_XONG && !tha(self.k.co.0) {
                    let vt = unsafe { SendMessageW(self.k.co.0, CB_GETCURSEL, 0, 0) };
                    if let Some(c) = CO.get(vt as usize).and_then(|c| doc_co(c)) {
                        self.dat_kieu(|d| d.co = Some(c));
                    }
                } else if ma == CBN_KILLFOCUS {
                    self.nhan_co(false);
                }
            }
            F_DAY => {
                if ma == CHON_XONG && !tha(self.k.day.0) {
                    let vt = unsafe { SendMessageW(self.k.day.0, CB_GETCURSEL, 0, 0) };
                    self.l.day_ve = DAY.get(vt as usize).copied().unwrap_or(2.0);
                    self.ve_cho_sua();
                }
            }
            F_DAM => {
                let co = self.kieu_dang().is_some_and(|k| k.dam);
                self.dat_kieu(|d| d.dam = Some(!co));
            }
            F_NGHIENG => {
                let co = self.kieu_dang().is_some_and(|k| k.nghieng);
                self.dat_kieu(|d| d.nghieng = Some(!co));
            }
            F_XONG => {
                self.xong_o_sua();
                if self.sua.is_null() {
                    self.dat_che_do(CheDo::Xem);
                }
            }
            F_MAU_KHAC => chon_mau(),
            _ if (F_MAU..F_MAU + MAU.len()).contains(&id) => {
                let bang: &[[u8; 3]] = if self.loai_thanh() == Thanh::To { &MAU_TO } else { &MAU };
                if let Some(m) = bang.get(id - F_MAU) {
                    self.dat_mau(*m);
                }
            }
            _ if (F_BUT..F_BUT + BUT.len()).contains(&id) => self.cam_but(BUT[id - F_BUT].1),
            _ => return false,
        }
        true
    }

    /// Lấy cỡ chữ vừa gõ. `ve`: gõ xong thì quay về ô chữ.
    pub(super) fn nhan_co(&mut self, ve: bool) {
        let dang = self.kieu_dang().and_then(|k| k.co);
        match doc_co(&doc_chu(self.k.co.0)) {
            Some(c) if dang.map(viet_co) != Some(viet_co(c)) => {
                let co = unsafe { GetFocus() };
                self.dat_kieu(|d| d.co = Some(c));
                // Người dùng đã bấm sang chỗ khác thì không giật con trỏ về
                if !ve {
                    unsafe { SetFocus(co) };
                }
            }
            _ => {
                self.dong_bo_thanh();
                if ve {
                    self.ve_cho_sua();
                }
            }
        }
    }
}

fn chon_mau() {
    thread_local!(static RIENG: Cell<[COLORREF; 16]> = const { Cell::new([0xFFFFFF; 16]) });
    let Some(a) = app() else { return };
    let dau = match a.loai_thanh() {
        Thanh::To => a.l.mau_to,
        Thanh::Ve => a.l.mau_ve,
        _ => a.kieu_dang().and_then(|k| k.mau).unwrap_or([0; 3]),
    };
    let mut rieng = RIENG.get();
    let mut c: CHOOSECOLORW = unsafe { std::mem::zeroed() };
    c.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
    c.hwndOwner = a.chinh;
    c.rgbResult = crate::nut::mau_gdi(dau);
    c.lpCustColors = rieng.as_mut_ptr();
    c.Flags = CC_RGBINIT | CC_FULLOPEN;
    let co = unsafe { ChooseColorW(&mut c) } != 0;
    RIENG.set(rieng);
    let Some(a) = app() else { return };
    if co {
        let m = c.rgbResult;
        a.dat_mau([m as u8, (m >> 8) as u8, (m >> 16) as u8]);
    } else {
        a.ve_cho_sua();
    }
}

pub(super) unsafe extern "system" fn tt_thanh(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(a) = app() else { return DefWindowProcW(h, m, wp, lp) };
    match m {
        WM_COMMAND | WM_DRAWITEM => SendMessageW(a.chinh, m, wp, lp),
        WM_CTLCOLORSTATIC => {
            SetBkMode(wp as HDC, TRANSPARENT as _);
            SetTextColor(wp as HDC, crate::nut::mau_gdi(hinh::mau().mo));
            a.co_khung as LRESULT
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => a.mau_o(wp as HDC),
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut p);
            let (r, c) = vung(h);
            FillRect(dc, &RECT { left: 0, top: 0, right: r, bottom: c }, a.co_khung);
            FillRect(dc, &RECT { left: 0, top: c - 1, right: r, bottom: c }, a.co_vien);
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
    fn nhan_font_theo_ten_trong_pdf() {
        let m: Vec<String> = ["Arial", "Arial Narrow", "Times New Roman", "Calibri"].map(String::from).to_vec();
        let f = |t| font_giong(&m, t).map(String::as_str);
        assert_eq!(f("TimesNewRomanPS-BoldMT"), Some("Times New Roman"));
        assert_eq!(f("ArialNarrow-Bold"), Some("Arial Narrow"));
        assert_eq!(f("Arial,Bold"), Some("Arial"));
        assert_eq!(f("Helvetica"), None);
        assert_eq!((doc_co(" 12,5 "), doc_co("abc"), doc_co("900")), (Some(12.5), None, None));
        assert_eq!((viet_co(12.0), viet_co(12.46)), ("12".into(), "12,5".into()));
    }
}
