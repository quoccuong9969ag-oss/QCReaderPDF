//! Sửa nội dung trang: sửa và thêm chữ, thêm ảnh, che vùng, lớp chữ ẩn sau OCR.
use crate::{ffi::{DocTep, MaTran, P}, rong16, Hop, TaiLieu, Trang, TuPdf};
use anyhow::{bail, Context, Result};
use image::RgbImage;
use std::os::raw::{c_char, c_int, c_uint, c_ulong, c_void};

const FONT: [&[u8]; 12] = [
    include_bytes!("../../../tai_nguyen/font/QCFSans-Regular.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSans-Bold.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSans-Italic.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSans-BoldItalic.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSerif-Regular.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSerif-Bold.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSerif-Italic.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFSerif-BoldItalic.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFMono-Regular.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFMono-Bold.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFMono-Italic.ttf"),
    include_bytes!("../../../tai_nguyen/font/QCFMono-BoldItalic.ttf"),
];

extern "C" fn doc_khuc(nguon: *mut c_void, vt: c_ulong, ra: *mut u8, n: c_ulong) -> c_int {
    let d = unsafe { &*(nguon as *const Vec<u8>) };
    let Some(k) = d.get(vt as usize..vt as usize + n as usize) else { return 0 };
    unsafe { std::ptr::copy_nonoverlapping(k.as_ptr(), ra, k.len()) };
    1
}

/// Kiểu chữ của phần thêm vào hoặc thay thế.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kieu {
    /// 0 không chân, 1 có chân, 2 đều cột; từ 3 là font của máy đã nạp bằng `Pdf::dat_font`.
    pub ho: u8,
    pub dam: bool,
    pub nghieng: bool,
    pub co: f32,
    pub mau: [u8; 3],
}
impl Default for Kieu {
    fn default() -> Self {
        Self { ho: 0, dam: false, nghieng: false, co: 11.0, mau: [0, 0, 0] }
    }
}
impl Kieu {
    pub(crate) fn so(&self) -> usize {
        self.ho as usize * 4 + self.dam as usize + self.nghieng as usize * 2
    }
}

/// Những điểm người dùng muốn đổi ở kiểu chữ; None là giữ như cũ.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DoiKieu {
    pub ho: Option<u8>,
    pub dam: Option<bool>,
    pub nghieng: Option<bool>,
    pub co: Option<f32>,
    pub mau: Option<[u8; 3]>,
}
impl DoiKieu {
    pub fn khong(&self) -> bool {
        *self == Self::default()
    }
    /// Phải viết lại bằng font khác, không chỉ đổi cỡ hay màu.
    pub fn doi_font(&self) -> bool {
        self.ho.is_some() || self.dam.is_some() || self.nghieng.is_some()
    }
    pub fn ap(&self, k: Kieu) -> Kieu {
        Kieu { ho: self.ho.unwrap_or(k.ho), dam: self.dam.unwrap_or(k.dam), nghieng: self.nghieng.unwrap_or(k.nghieng), co: self.co.unwrap_or(k.co), mau: self.mau.unwrap_or(k.mau) }
    }
}

/// Chữ thuộc bộ chữ mà app hỗ trợ khi viết lên trang.
pub(crate) fn trong_bo_chu(c: char) -> bool {
    matches!(c as u32, 0x20..=0x7E | 0xA0..=0x24F | 0x300..=0x309 | 0x323 | 0x1E00..=0x1EFF | 0x2010..=0x205F | 0x20AB | 0x2122 | 0x2264 | 0x2265 | 0x2212 | 0x25A0 | 0x25CF)
}

/// Một dòng chữ sửa được.
#[derive(Debug, Clone)]
pub struct DongSua {
    pub chu: String,
    pub hop: Hop,
    pub kieu: Kieu,
    /// Tên font trong file, bỏ phần đầu do phần mềm tạo PDF thêm vào.
    pub ten_font: String,
    /// Chân chữ của dòng trên màn hình.
    pub chan: f32,
    /// Số thứ tự các đối tượng chữ trên trang.
    pub(crate) dt: Vec<c_int>,
    /// Chữ của từng đối tượng; true nếu trước nó có dấu cách do khoảng trống chứ không phải ký tự.
    pub(crate) manh: Vec<(String, bool)>,
}

/// Một đoạn văn gồm các dòng liền nhau.
#[derive(Debug, Clone)]
pub struct DoanSua {
    pub dong: Vec<DongSua>,
}
impl DoanSua {
    pub fn chu(&self) -> String {
        self.dong.iter().map(|d| d.chu.as_str()).collect::<Vec<_>>().join(" ")
    }
    pub fn hop(&self) -> Hop {
        self.dong.iter().map(|d| d.hop).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KetQuaSua {
    /// Đã phải đổi sang font đi kèm vì font gốc thiếu chữ.
    pub thay_font: bool,
    pub rong_cu: f32,
    pub rong_moi: f32,
}

/// So chữ mới với các đối tượng của dòng: (số đối tượng đầu giữ nguyên, số đối tượng cuối giữ nguyên, chữ ở giữa).
/// Khi có chữ mới, luôn còn ít nhất một đối tượng ở giữa để lấy font và vị trí.
fn phan_doi(manh: &[(String, bool)], moi: &str) -> (usize, usize, String) {
    // Chữ của từng đối tượng sau khi gộp khoảng trắng, nối lại đúng bằng chữ của dòng
    let mut v: Vec<String> = vec![];
    let mut cach = true;
    for (c, truoc) in manh {
        let mut s = String::new();
        for k in truoc.then_some(' ').into_iter().chain(c.chars()) {
            if k.is_whitespace() {
                if !cach {
                    s.push(' ');
                }
                cach = true;
            } else {
                s.push(k);
                cach = false;
            }
        }
        v.push(s);
    }
    if let Some(c) = v.last_mut() {
        *c = c.trim_end().into();
    }
    let n = v.len();
    let (mut p, mut dau) = (0, 0);
    while p < n && moi[dau..].starts_with(&v[p]) {
        dau += v[p].len();
        p += 1;
    }
    let (mut s, mut cuoi) = (0, moi.len());
    while s < n - p && cuoi >= dau + v[n - 1 - s].len() && moi[dau..cuoi].ends_with(&v[n - 1 - s]) {
        cuoi -= v[n - 1 - s].len();
        s += 1;
    }
    if p + s == n && !moi[dau..cuoi].is_empty() {
        // Chỉ chèn thêm: viết lại luôn đối tượng đứng trước
        if p > 0 {
            p -= 1;
            dau -= v[p].len();
        } else if s > 0 {
            s -= 1;
            cuoi += v[n - 1 - s].len();
        }
    }
    let mut g = &moi[dau..cuoi];
    // Dấu cách đầu do khoảng trống tạo ra thì vị trí đối tượng đã tính sẵn
    if p < n && manh[p].1 {
        g = g.strip_prefix(' ').unwrap_or(g);
    }
    (p, s, g.to_string())
}

impl TaiLieu {
    unsafe fn chu_doi_tuong(&self, o: P, tp: P) -> String {
        let f = self.h();
        let n = (f.FPDFTextObj_GetText)(o, tp, std::ptr::null_mut(), 0);
        let mut b = vec![0u16; n as usize / 2 + 1];
        (f.FPDFTextObj_GetText)(o, tp, b.as_mut_ptr(), n);
        String::from_utf16_lossy(&b).trim_end_matches('\0').to_string()
    }

    pub(crate) fn hop_dt(&self, t: &Trang, o: P) -> Hop {
        let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
        unsafe { (self.h().FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u) };
        t.hop_ra(l, b, r, u)
    }

    unsafe fn ten_font(&self, fo: P) -> String {
        let mut ten = [0u8; 200];
        (self.h().FPDFFont_GetBaseFontName)(fo, ten.as_mut_ptr() as *mut c_char, ten.len());
        let ten = String::from_utf8_lossy(&ten).trim_end_matches('\0').to_string();
        match ten.split_once('+') {
            Some((a, b)) if a.len() == 6 => b.into(),
            _ => ten,
        }
    }

    unsafe fn kieu_dt(&self, o: P) -> Kieu {
        let f = self.h();
        let fo = (f.FPDFTextObj_GetFont)(o);
        let ten = self.ten_font(fo).to_lowercase();
        let co = (f.FPDFFont_GetFlags)(fo).max(0);
        let (mut r, mut g, mut b, mut a) = (0, 0, 0, 0);
        (f.FPDFPageObj_GetFillColor)(o, &mut r, &mut g, &mut b, &mut a);
        let (mut c, mut m) = (0f32, MaTran::default());
        (f.FPDFTextObj_GetFontSize)(o, &mut c);
        (f.FPDFPageObj_GetMatrix)(o, &mut m);
        let co_that = |ds: &[&str]| ds.iter().any(|s| ten.contains(s));
        let ho = if co & 1 != 0 || co_that(&["courier", "mono", "consol"]) {
            2
        } else if co_that(&["times", "serif", "roman", "cambria", "georgia", "garamond"]) && !co_that(&["sansserif", "sans-serif"]) || (co & 2 != 0 && !co_that(&["arial", "helvet", "calibri", "tahoma", "verdana", "segoe", "sans"])) {
            1
        } else {
            0
        };
        Kieu {
            ho,
            dam: co_that(&["bold", "black", "heavy", "semibold"]) || co & (1 << 18) != 0 || (f.FPDFFont_GetWeight)(fo) >= 600,
            nghieng: co_that(&["italic", "oblique"]) || co & 64 != 0,
            co: c * (m.c * m.c + m.d * m.d).sqrt(),
            mau: [r as u8, g as u8, b as u8],
        }
    }

    /// Các dòng chữ nhìn thấy được và nằm trực tiếp trên trang.
    pub fn dong_sua(&self, i: usize) -> Result<Vec<DongSua>> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        Ok(self.dong_sua_trong(&t))
    }

    fn dong_sua_trong(&self, t: &Trang) -> Vec<DongSua> {
        struct M {
            k: c_int,
            hop: Hop,
            chu: String,
            kieu: Kieu,
            chan: f32,
        }
        let f = self.h();
        let mut ds: Vec<M> = vec![];
        unsafe {
            let tp = (f.FPDFText_LoadPage)(t.p);
            for k in 0..(f.FPDFPage_CountObjects)(t.p) {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) != 1 || (f.FPDFTextObj_GetTextRenderMode)(o) == 3 {
                    continue;
                }
                let chu = self.chu_doi_tuong(o, tp);
                if chu.trim().is_empty() {
                    continue;
                }
                let mut m = MaTran::default();
                (f.FPDFPageObj_GetMatrix)(o, &mut m);
                ds.push(M { k, hop: self.hop_dt(t, o), chu, kieu: self.kieu_dt(o), chan: t.ra(m.e, m.f).1 });
            }
            (f.FPDFText_ClosePage)(tp);
        }
        ds.sort_by(|a, b| a.hop[0].total_cmp(&b.hop[0]));
        let mut dong: Vec<(DongSua, f32)> = vec![];
        for m in ds {
            let co = m.kieu.co.max(1.0);
            let khop = dong
                .iter_mut()
                .filter(|(d, _)| {
                    // Cùng chân chữ, hoặc chữ nhỏ viết cao, viết thấp như ® và chỉ số
                    let nho = co < d.kieu.co * 0.8 && m.hop[1] > d.hop[1] - d.kieu.co * 0.35 && m.hop[3] < d.hop[3] + d.kieu.co * 0.35;
                    (d.chan - m.chan).abs() < co * 0.25 || nho
                })
                .filter(|(d, _)| m.hop[0] - d.hop[2] < co * 1.2 && m.hop[0] > d.hop[0] - 0.1)
                .max_by(|a, b| a.0.hop[2].total_cmp(&b.0.hop[2]));
            if let Some((d, _)) = khop {
                let khe = m.hop[0] - d.hop[2];
                let cach = khe > co * 0.14 && !d.chu.ends_with(' ') && !m.chu.starts_with(' ');
                if cach {
                    d.chu.push(' ');
                }
                d.chu.push_str(&m.chu);
                d.manh.push((m.chu, cach));
                d.hop = [d.hop[0].min(m.hop[0]), d.hop[1].min(m.hop[1]), d.hop[2].max(m.hop[2]), d.hop[3].max(m.hop[3])];
                d.dt.push(m.k);
            } else {
                let ten_font = unsafe { self.ten_font((f.FPDFTextObj_GetFont)((f.FPDFPage_GetObject)(t.p, m.k))) };
                dong.push((DongSua { chu: m.chu.clone(), hop: m.hop, kieu: m.kieu, ten_font, chan: m.chan, dt: vec![m.k], manh: vec![(m.chu, false)] }, 0.0));
            }
        }
        let mut ra: Vec<DongSua> = dong.into_iter().map(|d| d.0).collect();
        for d in &mut ra {
            d.chu = d.chu.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        ra.sort_by(|a, b| a.chan.total_cmp(&b.chan).then(a.hop[0].total_cmp(&b.hop[0])));
        ra
    }

    fn font_kem(&mut self, k: &Kieu) -> Result<P> {
        let so = k.so();
        if let Some(f) = self.font.get(&so) {
            return Ok(*f);
        }
        let ngoai = self.pdf.font_ngoai(k);
        let d = match &ngoai {
            Some(f) => &f.d,
            None => *FONT.get(so).context("Chưa nạp font đã chọn")?,
        };
        let f = unsafe { (self.h().FPDFText_LoadFont)(self.doc, d.as_ptr(), d.len() as c_uint, 2, 1) };
        if f.is_null() {
            bail!("Không nạp được font đi kèm");
        }
        self.font.insert(so, f);
        Ok(f)
    }

    /// Mọi chữ có trong font đi kèm hay không.
    pub fn font_du_chu(s: &str) -> bool {
        s.chars().all(trong_bo_chu)
    }

    /// Font của kiểu `k` viết được mọi chữ trong `s`. Lỗi thì nói rõ chữ nào thiếu.
    fn xet_chu(&self, k: &Kieu, s: &str) -> Result<()> {
        let ngoai = self.pdf.font_ngoai(k);
        match s.chars().find(|c| !ngoai.as_ref().map_or_else(|| trong_bo_chu(*c), |f| f.chu.contains(c))) {
            Some(c) => bail!("Font đang chọn không có chữ \"{c}\". Hãy chọn font khác hoặc bỏ chữ này."),
            None => Ok(()),
        }
    }

    unsafe fn dat_mau(&self, o: P, m: [u8; 3]) {
        (self.h().FPDFPageObj_SetFillColor)(o, m[0] as c_uint, m[1] as c_uint, m[2] as c_uint, 255);
    }

    /// Font có sẵn trong file viết được `chu` hay không. Font nhúng thường chỉ còn những chữ đã dùng,
    /// nên chỉ tin các chữ mà trang này đang viết bằng font đó, rồi viết thử và đọc lại.
    unsafe fn font_goc_du(&self, t: &Trang, goc: P, chu: &str) -> bool {
        let f = self.h();
        let tp = (f.FPDFText_LoadPage)(t.p);
        let mut co_san = std::collections::HashSet::new();
        let mut khoang_trang = false;
        for k in 0..(f.FPDFPage_CountObjects)(t.p) {
            let o = (f.FPDFPage_GetObject)(t.p, k);
            if (f.FPDFPageObj_GetType)(o) == 1 && (f.FPDFTextObj_GetFont)(o) == goc {
                let s = self.chu_doi_tuong(o, tp);
                khoang_trang |= s.trim().contains(' ');
                co_san.extend(s.chars());
            }
        }
        (f.FPDFText_ClosePage)(tp);
        if !chu.chars().all(|c| co_san.contains(&c)) || (!khoang_trang && chu.contains(' ')) {
            return false;
        }
        let o = (f.FPDFPageObj_CreateTextObj)(self.doc, goc, 10.0);
        if o.is_null() {
            return false;
        }
        (f.FPDFText_SetText)(o, rong16(chu).as_ptr());
        (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_chu(20.0, 20.0, 1.0));
        (f.FPDFPage_InsertObject)(t.p, o);
        let tp = (f.FPDFText_LoadPage)(t.p);
        let s = self.chu_doi_tuong(o, tp);
        (f.FPDFText_ClosePage)(tp);
        (f.FPDFPage_RemoveObject)(t.p, o);
        (f.FPDFPageObj_Destroy)(o);
        s.split_whitespace().eq(chu.split_whitespace())
    }

    /// Thay chữ của một dòng. `cu` là dòng lấy từ `dong_sua` ngay trước đó. Chữ rỗng nghĩa là xóa dòng.
    pub fn sua_dong(&mut self, i: usize, cu: &DongSua, chu: &str) -> Result<KetQuaSua> {
        let chu = &chu.split_whitespace().collect::<Vec<_>>().join(" ")[..];
        let kem = if chu.is_empty() { crate::rong() } else { let _g = self.pdf.clone(); let _g = _g.giu(); self.font_kem(&cu.kieu)? };
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            let ds: Vec<P> = cu.dt.iter().map(|&k| (f.FPDFPage_GetObject)(t.p, k)).collect();
            if ds.iter().any(|o| o.is_null() || (f.FPDFPageObj_GetType)(*o) != 1) {
                bail!("Trang đã thay đổi, hãy chọn lại dòng");
            }
            // Chỉ thay những đối tượng có chữ đổi, để phần còn lại của dòng giữ nguyên font và kiểu
            let (p, s, giua) = phan_doi(&cu.manh, chu);
            let (doi, sau) = (&ds[p..ds.len() - s], &ds[ds.len() - s..]);
            let bien = |ds: &[P]| ds.iter().map(|o| self.hop_dt(&t, *o)).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap_or_default();
            let cu_doi = bien(doi);
            let mut thay_font = false;
            let mut lech = 0.0;
            if !giua.trim().is_empty() {
                let goc = (f.FPDFTextObj_GetFont)(doi[0]);
                let kieu = self.kieu_dt(doi[0]);
                let (mut co, mut m) = (0f32, MaTran::default());
                (f.FPDFTextObj_GetFontSize)(doi[0], &mut co);
                (f.FPDFPageObj_GetMatrix)(doi[0], &mut m);
                let tao = |fo: P| -> Option<P> {
                    let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, co);
                    if o.is_null() {
                        return None;
                    }
                    (f.FPDFText_SetText)(o, rong16(&giua).as_ptr());
                    (f.FPDFPageObj_SetMatrix)(o, &m);
                    self.dat_mau(o, kieu.mau);
                    // Đặt đúng chỗ của chữ cũ để thứ tự đọc không đổi
                    if (f.FPDFPage_InsertObjectAtIndex)(t.p, o, cu.dt[p] as usize) == 0 {
                        (f.FPDFPage_InsertObject)(t.p, o);
                    }
                    Some(o)
                };
                let moi = match self.font_goc_du(&t, goc, &giua).then(|| tao(goc)).flatten() {
                    Some(o) => o,
                    None => {
                        self.xet_chu(&cu.kieu, &giua)?;
                        thay_font = true;
                        tao(kem).ok_or_else(|| anyhow::anyhow!("Không tạo được chữ"))?
                    }
                };
                lech = self.hop_dt(&t, moi)[2] - cu_doi[2];
            } else if let (Some(o), false) = (sau.first(), doi.is_empty()) {
                lech = cu_doi[0] - self.hop_dt(&t, *o)[0];
            }
            // Phần đứng sau dịch theo
            let (a, b) = (t.vao(0.0, 0.0), t.vao(lech, 0.0));
            for o in sau {
                (f.FPDFPageObj_Transform)(*o, 1.0, 0.0, 0.0, 1.0, (b.0 - a.0) as f64, (b.1 - a.1) as f64);
            }
            let rong_moi = if chu.is_empty() { 0.0 } else { cu.hop[2] - cu.hop[0] + if sau.is_empty() && !doi.is_empty() { cu_doi[2] - cu.hop[2] + lech } else { lech } };
            for o in doi {
                (f.FPDFPage_RemoveObject)(t.p, *o);
                (f.FPDFPageObj_Destroy)(*o);
            }
            self.sinh_noi_dung(&t)?;
            Ok(KetQuaSua { thay_font, rong_cu: cu.hop[2] - cu.hop[0], rong_moi })
        }
    }

    /// Như `sua_dong`, đổi luôn kiểu chữ của cả dòng. Chỉ đổi cỡ và màu thì font gốc được giữ nguyên.
    pub fn sua_dong_kieu(&mut self, i: usize, cu: &DongSua, chu: &str, doi: &DoiKieu) -> Result<KetQuaSua> {
        let chu = chu.split_whitespace().collect::<Vec<_>>().join(" ");
        if doi.khong() || chu.is_empty() {
            return self.sua_dong(i, cu, &chu);
        }
        let k = doi.ap(cu.kieu);
        if doi.doi_font() {
            let pdf = self.pdf.clone();
            let _g = pdf.giu();
            self.xet_chu(&k, &chu)?;
            let fo = self.font_kem(&k)?;
            let t = self.trang(i)?;
            let f = self.h();
            unsafe {
                let ds: Vec<P> = cu.dt.iter().map(|&k| (f.FPDFPage_GetObject)(t.p, k)).collect();
                if ds.iter().any(|o| o.is_null() || (f.FPDFPageObj_GetType)(*o) != 1) {
                    bail!("Trang đã thay đổi, hãy chọn lại dòng");
                }
                let mut m = MaTran::default();
                (f.FPDFPageObj_GetMatrix)(ds[0], &mut m);
                let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, k.co);
                (f.FPDFText_SetText)(o, rong16(&chu).as_ptr());
                (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_chu(t.ra(m.e, m.f).0, cu.chan, 1.0));
                self.dat_mau(o, k.mau);
                if (f.FPDFPage_InsertObjectAtIndex)(t.p, o, cu.dt[0] as usize) == 0 {
                    (f.FPDFPage_InsertObject)(t.p, o);
                }
                let h = self.hop_dt(&t, o);
                for o in ds {
                    (f.FPDFPage_RemoveObject)(t.p, o);
                    (f.FPDFPageObj_Destroy)(o);
                }
                self.sinh_noi_dung(&t)?;
                return Ok(KetQuaSua { thay_font: false, rong_cu: cu.hop[2] - cu.hop[0], rong_moi: h[2] - h[0] });
            }
        }
        // Đổi chữ trước, rồi tô màu và phóng to thu nhỏ ngay trên các đối tượng của dòng
        let mut r = if chu == cu.chu { KetQuaSua { thay_font: false, rong_cu: cu.hop[2] - cu.hop[0], rong_moi: cu.hop[2] - cu.hop[0] } } else { self.sua_dong(i, cu, &chu)? };
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        let d = self.dong_sua_trong(&t).into_iter().filter(|d| (d.chan - cu.chan).abs() < 1.0 && d.hop[0] < cu.hop[2] && d.hop[2] > cu.hop[0]).min_by(|a, b| (a.hop[0] - cu.hop[0]).abs().total_cmp(&(b.hop[0] - cu.hop[0]).abs())).context("Không tìm lại được dòng vừa sửa")?;
        let phong = k.co / cu.kieu.co.max(1.0);
        unsafe {
            let ds: Vec<P> = d.dt.iter().map(|&k| (f.FPDFPage_GetObject)(t.p, k)).collect();
            let mut m = MaTran::default();
            (f.FPDFPageObj_GetMatrix)(ds[0], &mut m);
            let s = phong as f64;
            for o in ds {
                if let Some(m) = doi.mau {
                    self.dat_mau(o, m);
                }
                if doi.co.is_some() {
                    (f.FPDFPageObj_Transform)(o, s, 0.0, 0.0, s, m.e as f64 * (1.0 - s), m.f as f64 * (1.0 - s));
                }
            }
        }
        self.sinh_noi_dung(&t)?;
        if doi.co.is_some() {
            r.rong_moi *= phong;
        }
        Ok(r)
    }

    /// Thêm một dòng chữ, chân chữ trái ở (x, y). Trả về độ rộng.
    pub fn them_chu(&mut self, i: usize, x: f32, y: f32, chu: &str, kieu: &Kieu) -> Result<f32> {
        self.them_nhieu_chu(i, &[(x, y, chu, *kieu)])
    }

    /// Thêm nhiều dòng chữ trong một lần ghi trang. Trả về độ rộng của dòng cuối.
    pub fn them_nhieu_chu(&mut self, i: usize, ds: &[(f32, f32, &str, Kieu)]) -> Result<f32> {
        let ds: Vec<_> = ds.iter().map(|d| (*d, 1.0)).collect();
        self.viet(i, &ds, 0.0)
    }

    /// Thêm chữ khớp với bản quét: kéo ngang `keo` lần, dòng dốc `doc` (y tăng bao nhiêu khi x tăng 1).
    #[allow(clippy::too_many_arguments)]
    pub fn them_chu_khop(&mut self, i: usize, x: f32, y: f32, chu: &str, kieu: &Kieu, keo: f32, doc: f32) -> Result<f32> {
        self.viet(i, &[((x, y, chu, *kieu), keo)], doc)
    }

    fn viet(&mut self, i: usize, ds: &[((f32, f32, &str, Kieu), f32)], doc: f32) -> Result<f32> {
        ds.iter().try_for_each(|d| self.xet_chu(&d.0 .3, d.0 .2))?;
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let fo = ds.iter().map(|d| self.font_kem(&d.0 .3)).collect::<Result<Vec<P>>>()?;
        let t = self.trang(i)?;
        let f = self.h();
        let mut rong = 0.0;
        unsafe {
            for (((x, y, chu, kieu), keo), fo) in ds.iter().zip(fo) {
                let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, kieu.co);
                (f.FPDFText_SetText)(o, rong16(chu).as_ptr());
                (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_doc(*x, *y, *keo, doc));
                self.dat_mau(o, kieu.mau);
                (f.FPDFPage_InsertObject)(t.p, o);
                let h = self.hop_dt(&t, o);
                rong = h[2] - h[0];
            }
        }
        self.sinh_noi_dung(&t)?;
        Ok(rong)
    }

    /// Tô các mảng màu trong suốt lên trang, chữ bên dưới vẫn đọc được.
    pub fn to_vung(&mut self, i: usize, ds: &[Hop], mau: [u8; 3]) -> Result<()> {
        if ds.is_empty() {
            return Ok(());
        }
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            for h in ds {
                let (a, b) = (t.vao(h[0], h[1]), t.vao(h[2], h[3]));
                let o = (f.FPDFPageObj_CreateNewRect)(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
                (f.FPDFPageObj_SetFillColor)(o, mau[0] as c_uint, mau[1] as c_uint, mau[2] as c_uint, 80);
                (f.FPDFPath_SetDrawMode)(o, 2, 0);
                (f.FPDFPage_InsertObject)(t.p, o);
            }
        }
        self.sinh_noi_dung(&t)
    }

    /// Độ rộng của một chuỗi khi viết bằng font đi kèm, tính bằng điểm.
    pub fn do_rong(&mut self, chu: &str, kieu: &Kieu) -> Result<f32> {
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let fo = self.font_kem(kieu)?;
        Ok(unsafe { self.do_rong_font(fo, chu, kieu.co) })
    }

    unsafe fn do_rong_font(&self, fo: P, chu: &str, co: f32) -> f32 {
        let f = self.h();
        // Lấy chữ đầu làm mốc hai đầu để khoảng trắng đầu cuối cũng được tính
        let m = chu.chars().find(|c| !c.is_whitespace()).unwrap_or('n');
        let do_ = |s: &str| {
            let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, 100.0);
            (f.FPDFText_SetText)(o, rong16(s).as_ptr());
            let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
            (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u);
            (f.FPDFPageObj_Destroy)(o);
            r - l
        };
        (do_(&format!("{m}{chu}{m}")) - do_(&format!("{m}{m}"))) * co / 100.0
    }

    /// Gom các dòng liền nhau, cùng kiểu chữ, cùng lề thành đoạn văn.
    pub fn doan_sua(&self, i: usize) -> Result<Vec<DoanSua>> {
        let mut ra: Vec<DoanSua> = vec![];
        for d in self.dong_sua(i)? {
            let co = d.kieu.co;
            let khop = ra.iter_mut().rev().take(12).find(|p| {
                let c = p.dong.last().unwrap();
                let buoc = d.chan - c.chan;
                let deu = p.dong.len() < 2 || (buoc - (c.chan - p.dong[p.dong.len() - 2].chan)).abs() < co * 0.25;
                let trai = p.dong[1..].iter().map(|x| x.hop[0]).fold(f32::MAX, f32::min);
                // Dòng thứ hai được phép lùi ra so với dòng đầu thụt vào
                let cung_le = if p.dong.len() == 1 { d.hop[0] <= c.hop[0] + co * 0.5 && d.hop[0] > c.hop[0] - co * 5.0 } else { (d.hop[0] - trai).abs() < co * 0.5 };
                // Dòng trước phải chạy gần hết bề ngang, không thì đoạn đã kết thúc
                let phai = p.dong.iter().map(|x| x.hop[2]).fold(d.hop[2], f32::max);
                let het = phai - c.hop[2] < (phai - c.hop[0]) * 0.2;
                (c.kieu.co - co).abs() < 0.6 && c.kieu.ho == d.kieu.ho && buoc > co * 0.8 && buoc < co * 2.2 && deu && cung_le && het
            });
            match khop {
                Some(p) => p.dong.push(d),
                None => ra.push(DoanSua { dong: vec![d] }),
            }
        }
        Ok(ra)
    }

    /// Thay chữ của cả đoạn, tự xuống dòng trong bề ngang cũ. Xuống dòng trong `chu` được giữ.
    /// Không đủ chỗ thì trả về lỗi và không thay đổi gì trên trang.
    pub fn sua_doan(&mut self, i: usize, cu: &DoanSua, chu: &str) -> Result<KetQuaSua> {
        self.sua_doan_kieu(i, cu, chu, &DoiKieu::default())
    }

    /// Như `sua_doan`, đổi luôn kiểu chữ của cả đoạn.
    pub fn sua_doan_kieu(&mut self, i: usize, cu: &DoanSua, chu: &str, doi: &DoiKieu) -> Result<KetQuaSua> {
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let (dau, k) = (&cu.dong[0], doi.ap(cu.dong[0].kieu));
        let phong = k.co / dau.kieu.co.max(1.0);
        let kem = self.font_kem(&k)?;
        let t = self.trang(i)?;
        let f = self.h();
        let hop = cu.hop();
        unsafe {
            let ds: Vec<P> = cu.dong.iter().flat_map(|d| &d.dt).map(|&k| (f.FPDFPage_GetObject)(t.p, k)).collect();
            if ds.iter().any(|o| o.is_null() || (f.FPDFPageObj_GetType)(*o) != 1) {
                bail!("Trang đã thay đổi, hãy chọn lại đoạn");
            }
            let goc = (f.FPDFTextObj_GetFont)(ds[0]);
            let phang = chu.split_whitespace().collect::<Vec<_>>().join(" ");
            let thieu = !phang.is_empty() && !self.font_goc_du(&t, goc, &phang);
            let viet_kem = thieu || doi.doi_font();
            if viet_kem {
                self.xet_chu(&k, &phang)?;
            }
            // Người dùng tự chọn font thì không cần báo là đã thay
            let thay_font = thieu && !doi.doi_font();
            let fo = if viet_kem { kem } else { goc };
            // Xuống dòng
            let le = cu.dong[1..].iter().map(|d| d.hop[0]).fold(f32::MAX, f32::min).min(dau.hop[0]);
            let thut = if cu.dong.len() > 1 { dau.hop[0] - le } else { 0.0 };
            // Chữ đo hơi dài hơn hộp vì tính cả khoảng trống hai bên chữ
            let rong = hop[2] - le + k.co * 0.15;
            let mut dong: Vec<(f32, String)> = vec![];
            for (n, p) in chu.split('\n').filter(|p| !p.trim().is_empty()).enumerate() {
                let mut x = if n == 0 { thut } else { 0.0 };
                let mut d = String::new();
                for w in p.split_whitespace() {
                    let thu = if d.is_empty() { w.to_string() } else { format!("{d} {w}") };
                    if self.do_rong_font(fo, &thu, k.co) + x > rong {
                        if d.is_empty() {
                            bail!("Từ \"{w}\" dài hơn bề ngang của đoạn");
                        }
                        dong.push((x, std::mem::replace(&mut d, w.to_string())));
                        x = 0.0;
                    } else {
                        d = thu;
                    }
                }
                dong.push((x, d));
            }
            // Khoảng cách dòng theo đoạn cũ
            let buoc = if cu.dong.len() > 1 { (cu.dong[cu.dong.len() - 1].chan - dau.chan) / (cu.dong.len() - 1) as f32 * phong } else { k.co * 1.2 };
            if !dong.is_empty() {
                let day = dau.chan + buoc * (dong.len() - 1) as f32 + k.co * 0.25;
                let cho = self.cho_trong(&t, &ds, hop);
                if day > cho.max(hop[3]) {
                    bail!("Thiếu chỗ: đoạn mới cần {} dòng, chỗ trống bên dưới chỉ đủ {} dòng. Hãy rút ngắn chữ.", dong.len(), ((cho.max(hop[3]) - k.co * 0.25 - dau.chan) / buoc) as i32 + 1);
                }
            }
            let mut rong_moi = 0f32;
            for (n, (x, s)) in dong.iter().enumerate() {
                let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, k.co);
                (f.FPDFText_SetText)(o, rong16(s).as_ptr());
                (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_chu(le + x, dau.chan + buoc * n as f32, 1.0));
                self.dat_mau(o, k.mau);
                if (f.FPDFPage_InsertObjectAtIndex)(t.p, o, dau.dt[0] as usize + n) == 0 {
                    (f.FPDFPage_InsertObject)(t.p, o);
                }
                rong_moi = rong_moi.max(self.do_rong_font(fo, s, k.co));
            }
            for o in ds {
                (f.FPDFPage_RemoveObject)(t.p, o);
                (f.FPDFPageObj_Destroy)(o);
            }
            self.sinh_noi_dung(&t)?;
            Ok(KetQuaSua { thay_font, rong_cu: hop[2] - hop[0], rong_moi })
        }
    }

    /// Mép trên của nội dung gần nhất nằm dưới `hop`, không tính các đối tượng trong `tru`.
    unsafe fn cho_trong(&self, t: &Trang, tru: &[P], hop: Hop) -> f32 {
        let f = self.h();
        let mut cho = t.cao - 20.0;
        for k in 0..(f.FPDFPage_CountObjects)(t.p) {
            let o = (f.FPDFPage_GetObject)(t.p, k);
            if tru.contains(&o) {
                continue;
            }
            let h = self.hop_dt(t, o);
            // Nền, khung bao quanh đoạn: chỉ giới hạn ở mép dưới của khung
            if h[1] <= hop[1] + 1.0 && h[3] >= hop[3] - 1.0 && h[0] <= hop[0] + 1.0 && h[2] >= hop[2] - 1.0 {
                cho = cho.min(h[3]);
                continue;
            }
            if h[0] < hop[2] && h[2] > hop[0] && h[3] > hop[3] {
                cho = cho.min(h[1]);
            }
        }
        cho
    }

    /// Phủ một mảng màu lên vùng `hop` và xóa hẳn chữ nằm gọn trong đó, kể cả lớp chữ ẩn (chữ OCR).
    /// Trả về true nếu còn chữ bị che một phần, vẫn tìm và chép ra được.
    /// Ảnh quét bên dưới vẫn còn trong file: đây là che, không phải xóa dữ liệu ảnh.
    pub fn che_vung(&mut self, i: usize, hop: Hop, mau: [u8; 3]) -> Result<bool> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        let mut con = false;
        unsafe {
            for k in (0..(f.FPDFPage_CountObjects)(t.p)).rev() {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) == 1 {
                    let h = self.hop_dt(&t, o);
                    let phan = |a: usize| (h[a + 2].min(hop[a + 2]) - h[a].max(hop[a])) / (h[a + 2] - h[a]).max(0.01);
                    let (nx, ny) = (phan(0), phan(1));
                    // Chữ ẩn chỉ cần tâm nằm trong vùng; chữ nhìn thấy phải được phủ gần hết
                    let nguong = if (f.FPDFTextObj_GetTextRenderMode)(o) == 3 { 0.5 } else { 0.85 };
                    if nx < nguong || ny < 0.5 {
                        con |= nx > 0.0 && ny > 0.3;
                    } else {
                        (f.FPDFPage_RemoveObject)(t.p, o);
                        (f.FPDFPageObj_Destroy)(o);
                    }
                }
            }
            let (a, b) = (t.vao(hop[0], hop[1]), t.vao(hop[2], hop[3]));
            let o = (f.FPDFPageObj_CreateNewRect)(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
            self.dat_mau(o, mau);
            (f.FPDFPath_SetDrawMode)(o, 2, 0);
            (f.FPDFPage_InsertObject)(t.p, o);
        }
        self.sinh_noi_dung(&t)?;
        Ok(con)
    }

    /// Xóa hẳn vùng `hop`: vẽ trang ra ảnh, tô đen vùng đó rồi thay cả trang bằng tấm ảnh.
    /// Cách này không phụ thuộc trang được dựng ra sao, nên không sót chữ hay điểm ảnh nào bên dưới.
    pub fn xoa_vung(&self, i: usize, hop: Hop) -> Result<TaiLieu> {
        // Trang quét: vẽ đúng độ phân giải gốc để ảnh không bị nhòe thêm
        let dpi = self.dpi_anh(i)?.map_or(300.0, |d| d.clamp(150.0, 400.0));
        let mut a = self.ve_trang(i, dpi)?;
        let k = dpi / 72.0;
        let (w, h) = a.dimensions();
        let v = |x: f32, le: f32, toi: u32| (x * k + le).clamp(0.0, toi as f32) as u32;
        for y in v(hop[1].floor(), 0.0, h)..v(hop[3].ceil(), 1.0, h) {
            for x in v(hop[0].floor(), 0.0, w)..v(hop[2].ceil(), 1.0, w) {
                a.put_pixel(x, y, image::Rgb([0, 0, 0]));
            }
        }
        self.thay_bang_anh(i, &a)
    }

    pub fn them_anh(&mut self, i: usize, anh: &RgbImage, hop: Hop) -> Result<()> {
        let _g = self.pdf.giu();
        let mut t = self.trang(i)?;
        let f = self.h();
        let (w, h) = anh.dimensions();
        // Ảnh xám ghi một kênh, nhẹ bằng một phần ba (1: xám, 3: màu trong cách đánh số của PDFium)
        let xam = anh.pixels().all(|p| p[0] == p[1] && p[1] == p[2]);
        let mut d: Vec<u8> = if xam { anh.pixels().map(|p| p[0]).collect() } else { anh.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect() };
        let (loai, kenh) = if xam { (1, 1) } else { (3, 4) };
        unsafe {
            let b = (f.FPDFBitmap_CreateEx)(w as c_int, h as c_int, loai, d.as_mut_ptr() as P, w as c_int * kenh);
            let o = (f.FPDFPageObj_NewImageObj)(self.doc);
            let ok = (f.FPDFImageObj_SetBitmap)(&mut t.p, 1, o, b);
            (f.FPDFBitmap_Destroy)(b);
            if ok == 0 {
                (f.FPDFPageObj_Destroy)(o);
                bail!("Không thêm được ảnh");
            }
            self.dat_khung_anh(&t, o, hop);
        }
        self.sinh_noi_dung(&t)
    }

    /// Như `them_anh` nhưng nén cho file nhẹ: ảnh chỉ có đen và trắng giữ nguyên từng điểm, ảnh khác nén JPEG.
    pub(crate) fn them_anh_nen(&mut self, i: usize, anh: &RgbImage, hop: Hop) -> Result<()> {
        let xam = anh.pixels().all(|p| p[0] == p[1] && p[1] == p[2]);
        if xam && anh.pixels().all(|p| p[0] == 0 || p[0] == 255) {
            return self.them_anh(i, anh, hop);
        }
        let mut d: Vec<u8> = vec![];
        let nen = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut d, 90);
        if xam {
            image::DynamicImage::ImageRgb8(anh.clone()).to_luma8().write_with_encoder(nen)?;
        } else {
            anh.write_with_encoder(nen)?;
        }
        let _g = self.pdf.giu();
        let mut t = self.trang(i)?;
        let f = self.h();
        let mut n = DocTep { dai: d.len() as c_ulong, doc: doc_khuc, nguon: &d };
        unsafe {
            let o = (f.FPDFPageObj_NewImageObj)(self.doc);
            if (f.FPDFImageObj_LoadJpegFileInline)(&mut t.p, 1, o, &mut n) == 0 {
                (f.FPDFPageObj_Destroy)(o);
                bail!("Không thêm được ảnh");
            }
            self.dat_khung_anh(&t, o, hop);
        }
        self.sinh_noi_dung(&t)
    }

    unsafe fn dat_khung_anh(&self, t: &Trang, o: P, hop: Hop) {
        let m = t.ma_tran_chu(hop[0], hop[3], 1.0);
        let (rw, rh) = (hop[2] - hop[0], hop[3] - hop[1]);
        (self.h().FPDFPageObj_SetMatrix)(o, &MaTran { a: m.a * rw, b: m.b * rw, c: m.c * rh, d: m.d * rh, ..m });
        (self.h().FPDFPage_InsertObject)(t.p, o);
    }

    /// Trang mới chỉ chứa một ảnh, dùng khi mở file ảnh.
    pub fn them_trang_anh(&mut self, anh: &RgbImage, dpi: f32) -> Result<()> {
        let (w, h) = (anh.width() as f32 * 72.0 / dpi, anh.height() as f32 * 72.0 / dpi);
        let n = self.so_trang();
        self.trang_moi(n, w, h)?;
        self.them_anh(n, anh, [0.0, 0.0, w, h])
    }

    /// Ghi lớp chữ ẩn lên trang quét để tìm và chép được chữ. Lớp chữ ẩn cũ bị thay.
    /// `kem` là dữ liệu riêng của app đi theo lớp chữ, đọc lại bằng `du_lieu_kem`.
    pub fn dat_lop_chu(&mut self, i: usize, tu: &[TuPdf], kem: &[u8]) -> Result<()> {
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let fo = self.font_kem(&Kieu::default())?;
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            let mut co_chu = false;
            for k in (0..(f.FPDFPage_CountObjects)(t.p)).rev() {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) != 1 {
                    continue;
                }
                if (f.FPDFTextObj_GetTextRenderMode)(o) == 3 {
                    (f.FPDFPage_RemoveObject)(t.p, o);
                    (f.FPDFPageObj_Destroy)(o);
                } else {
                    co_chu = true;
                }
            }
            // Từ đã có chữ thật ngay tại đó (dòng vừa sửa) thì không ghi thêm chữ ẩn, kẻo chép ra bị lặp
            let that = if co_chu { self.ky_tu_trang(&t) } else { vec![] };
            let lap = |w: &TuPdf| {
                let trong = that.iter().filter(|k| !k.c.is_whitespace() && {
                    let (x, y) = ((k.hop[0] + k.hop[2]) / 2.0, (k.hop[1] + k.hop[3]) / 2.0);
                    x > w.hop[0] && x < w.hop[2] && y > w.hop[1] - 1.0 && y < w.hop[3] + 1.0
                });
                trong.map(|k| k.c).eq(w.c.chars())
            };
            let mut giu: Vec<&TuPdf> = tu.iter().filter(|w| !lap(w)).collect();
            // Dữ liệu kèm bám vào từ cuối nên phải còn ít nhất một từ
            if giu.is_empty() && !kem.is_empty() {
                giu.extend(tu.last());
            }
            for (n, w) in giu.iter().enumerate() {
                let cao = (w.hop[3] - w.hop[1]).max(2.0);
                let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, cao * 0.9);
                (f.FPDFText_SetText)(o, rong16(&w.c).as_ptr());
                let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
                (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u);
                let sx = ((w.hop[2] - w.hop[0]) / (r - l).max(0.1)).clamp(0.05, 20.0);
                (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_chu(w.hop[0], w.hop[3] - cao * 0.2, sx));
                (f.FPDFTextObj_SetTextRenderMode)(o, 3);
                if n + 1 == giu.len() && !kem.is_empty() {
                    let m = (f.FPDFPageObj_AddMark)(o, c"QCFineReader".as_ptr());
                    for (n, d) in kem.chunks(KHUC_KEM).enumerate() {
                        (f.FPDFPageObjMark_SetBlobParam)(self.doc, o, m, khoa_kem(n).as_ptr(), d.as_ptr(), d.len() as c_ulong);
                    }
                }
                (f.FPDFPage_InsertObject)(t.p, o);
            }
        }
        self.sinh_noi_dung(&t)
    }

    /// Dữ liệu app đã gửi kèm lớp chữ ẩn của trang, nếu có.
    pub fn du_lieu_kem(&self, i: usize) -> Result<Option<Vec<u8>>> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            for k in (0..(f.FPDFPage_CountObjects)(t.p)).rev() {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) != 1 || (f.FPDFTextObj_GetTextRenderMode)(o) != 3 {
                    continue;
                }
                for m in 0..(f.FPDFPageObj_CountMarks)(o).max(0) {
                    let m = (f.FPDFPageObj_GetMark)(o, m as c_ulong);
                    let mut ra = vec![];
                    for k in 0.. {
                        let mut n = 0;
                        let mut d = vec![0u8; KHUC_KEM];
                        if (f.FPDFPageObjMark_GetParamBlobValue)(m, khoa_kem(k).as_ptr(), d.as_mut_ptr(), KHUC_KEM as c_ulong, &mut n) == 0 || n == 0 {
                            break;
                        }
                        ra.extend_from_slice(&d[..(n as usize).min(KHUC_KEM)]);
                    }
                    if !ra.is_empty() {
                        return Ok(Some(ra));
                    }
                }
            }
        }
        Ok(None)
    }
}

/// PDFium cắt cụt chuỗi dài hơn 32767 ký tự khi đọc lại trang, nên dữ liệu kèm phải chia khúc.
const KHUC_KEM: usize = 12_000;

/// Tên mục giữ khúc thứ `n` của dữ liệu app trong dấu nội dung của lớp chữ ẩn.
fn khoa_kem(n: usize) -> std::ffi::CString {
    std::ffi::CString::new(format!("QCFKetQua{n}")).unwrap()
}

#[cfg(test)]
mod kiem {
    use super::phan_doi;

    #[test]
    fn chi_doi_phan_khac() {
        let m = |ds: &[(&str, bool)]| ds.iter().map(|d| (d.0.to_string(), d.1)).collect::<Vec<_>>();
        let d = m(&[("SAMPLE 1500", false), ("®", false), ("COMPLETED ", true), ("9001-25", false)]);
        assert_eq!(phan_doi(&d, "SAMPLE 1500® COMPLETED 9001-26"), (3, 0, "9001-26".into()));
        assert_eq!(phan_doi(&d, "SAMPLE 1500® FULLY 9001-25"), (2, 1, "FULLY ".into()));
        assert_eq!(phan_doi(&d, "SAMPLE 1500 COMPLETED 9001-25"), (1, 2, "".into()));
        assert_eq!(phan_doi(&d, "SAMPLE 1500® COMPLETED 9001-25 A"), (3, 0, "9001-25 A".into()));
        assert_eq!(phan_doi(&d, "X SAMPLE 1500® COMPLETED 9001-25"), (0, 3, "X SAMPLE 1500".into()));
        assert_eq!(phan_doi(&d, ""), (0, 0, "".into()));
    }
}
