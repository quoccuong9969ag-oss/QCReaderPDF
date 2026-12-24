//! Sửa nội dung trang: sửa và thêm chữ, thêm ảnh, che vùng, lớp chữ ẩn sau OCR.
use crate::{ffi::MaTran, ffi::P, rong16, Hop, TaiLieu, Trang, TuPdf};
use anyhow::{bail, Result};
use image::RgbImage;
use std::os::raw::{c_char, c_int, c_uint};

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

/// Kiểu chữ của phần thêm vào hoặc thay thế.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kieu {
    /// 0 không chân, 1 có chân, 2 đều cột.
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
    fn so(&self) -> usize {
        self.ho.min(2) as usize * 4 + self.dam as usize + self.nghieng as usize * 2
    }
}

/// Một dòng chữ sửa được.
#[derive(Debug, Clone)]
pub struct DongSua {
    pub chu: String,
    pub hop: Hop,
    pub kieu: Kieu,
    /// Chân chữ của dòng trên màn hình.
    pub chan: f32,
    /// Số thứ tự các đối tượng chữ trên trang.
    pub(crate) dt: Vec<c_int>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KetQuaSua {
    /// Đã phải đổi sang font đi kèm vì font gốc thiếu chữ.
    pub thay_font: bool,
    pub rong_cu: f32,
    pub rong_moi: f32,
}

impl TaiLieu {
    unsafe fn chu_doi_tuong(&self, o: P, tp: P) -> String {
        let f = self.h();
        let n = (f.FPDFTextObj_GetText)(o, tp, std::ptr::null_mut(), 0);
        let mut b = vec![0u16; n as usize / 2 + 1];
        (f.FPDFTextObj_GetText)(o, tp, b.as_mut_ptr(), n);
        String::from_utf16_lossy(&b).trim_end_matches('\0').to_string()
    }

    fn hop_dt(&self, t: &Trang, o: P) -> Hop {
        let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
        unsafe { (self.h().FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u) };
        t.hop_ra(l, b, r, u)
    }

    unsafe fn kieu_dt(&self, o: P) -> Kieu {
        let f = self.h();
        let fo = (f.FPDFTextObj_GetFont)(o);
        let mut ten = [0u8; 200];
        (f.FPDFFont_GetBaseFontName)(fo, ten.as_mut_ptr() as *mut c_char, ten.len());
        let ten = String::from_utf8_lossy(&ten).trim_end_matches('\0').to_lowercase();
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
                .filter(|(d, _)| (d.chan - m.chan).abs() < co * 0.25 && m.hop[0] - d.hop[2] < co * 1.2 && m.hop[0] > d.hop[0] - 0.1)
                .max_by(|a, b| a.0.hop[2].total_cmp(&b.0.hop[2]));
            if let Some((d, _)) = khop {
                let khe = m.hop[0] - d.hop[2];
                if khe > co * 0.14 && !d.chu.ends_with(' ') && !m.chu.starts_with(' ') {
                    d.chu.push(' ');
                }
                d.chu.push_str(&m.chu);
                d.hop = [d.hop[0].min(m.hop[0]), d.hop[1].min(m.hop[1]), d.hop[2].max(m.hop[2]), d.hop[3].max(m.hop[3])];
                d.dt.push(m.k);
            } else {
                dong.push((DongSua { chu: m.chu, hop: m.hop, kieu: m.kieu, chan: m.chan, dt: vec![m.k] }, 0.0));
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
        let d = FONT[so];
        let f = unsafe { (self.h().FPDFText_LoadFont)(self.doc, d.as_ptr(), d.len() as c_uint, 2, 1) };
        if f.is_null() {
            bail!("Không nạp được font đi kèm");
        }
        self.font.insert(so, f);
        Ok(f)
    }

    /// Mọi chữ có trong font đi kèm hay không.
    pub fn font_du_chu(s: &str) -> bool {
        s.chars().all(|c| matches!(c as u32, 0x20..=0x7E | 0xA0..=0x24F | 0x300..=0x309 | 0x323 | 0x1E00..=0x1EFF | 0x2010..=0x205F | 0x20AB | 0x2122 | 0x2264 | 0x2265 | 0x2212 | 0x25A0 | 0x25CF))
    }

    unsafe fn dat_mau(&self, o: P, m: [u8; 3]) {
        (self.h().FPDFPageObj_SetFillColor)(o, m[0] as c_uint, m[1] as c_uint, m[2] as c_uint, 255);
    }

    /// Thay chữ của một dòng. `cu` là dòng lấy từ `dong_sua` ngay trước đó. Chữ rỗng nghĩa là xóa dòng.
    pub fn sua_dong(&mut self, i: usize, cu: &DongSua, chu: &str) -> Result<KetQuaSua> {
        let chu = chu.trim();
        let kem = if chu.is_empty() { crate::rong() } else { let _g = self.pdf.clone(); let _g = _g.giu(); self.font_kem(&cu.kieu)? };
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            let ds: Vec<P> = cu.dt.iter().map(|&k| (f.FPDFPage_GetObject)(t.p, k)).collect();
            if ds.iter().any(|o| o.is_null() || (f.FPDFPageObj_GetType)(*o) != 1) {
                bail!("Trang đã thay đổi, hãy chọn lại dòng");
            }
            let mut thay_font = false;
            let mut rong_moi = 0.0;
            if !chu.is_empty() {
                let goc = (f.FPDFTextObj_GetFont)(ds[0]);
                let (mut co, mut m) = (0f32, MaTran::default());
                (f.FPDFTextObj_GetFontSize)(ds[0], &mut co);
                (f.FPDFPageObj_GetMatrix)(ds[0], &mut m);
                // Font gốc chỉ chắc chắn có những chữ mà trang đã dùng với font đó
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
                let du = chu.chars().all(|c| co_san.contains(&c)) && (khoang_trang || !chu.contains(' '));
                let tao = |fo: P| -> Option<P> {
                    let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, co);
                    if o.is_null() {
                        return None;
                    }
                    (f.FPDFText_SetText)(o, rong16(chu).as_ptr());
                    (f.FPDFPageObj_SetMatrix)(o, &m);
                    self.dat_mau(o, cu.kieu.mau);
                    // Đặt đúng chỗ của dòng cũ để thứ tự đọc không đổi
                    if (f.FPDFPage_InsertObjectAtIndex)(t.p, o, cu.dt[0] as usize) == 0 {
                        (f.FPDFPage_InsertObject)(t.p, o);
                    }
                    Some(o)
                };
                let doc_lai = |o: P| {
                    let tp = (f.FPDFText_LoadPage)(t.p);
                    let s = self.chu_doi_tuong(o, tp);
                    (f.FPDFText_ClosePage)(tp);
                    s
                };
                let mut moi = None;
                if du {
                    if let Some(o) = tao(goc) {
                        if doc_lai(o).split_whitespace().eq(chu.split_whitespace()) {
                            moi = Some(o);
                        } else {
                            (f.FPDFPage_RemoveObject)(t.p, o);
                            (f.FPDFPageObj_Destroy)(o);
                        }
                    }
                }
                let moi = match moi {
                    Some(o) => o,
                    None => {
                        if !Self::font_du_chu(chu) {
                            bail!("Có ký tự mà font đi kèm không hỗ trợ");
                        }
                        thay_font = true;
                        tao(kem).ok_or_else(|| anyhow::anyhow!("Không tạo được chữ"))?
                    }
                };
                let h = self.hop_dt(&t, moi);
                rong_moi = h[2] - h[0];
            }
            for o in ds {
                (f.FPDFPage_RemoveObject)(t.p, o);
                (f.FPDFPageObj_Destroy)(o);
            }
            self.sinh_noi_dung(&t)?;
            Ok(KetQuaSua { thay_font, rong_cu: cu.hop[2] - cu.hop[0], rong_moi })
        }
    }

    /// Thêm một dòng chữ, chân chữ trái ở (x, y). Trả về độ rộng.
    pub fn them_chu(&mut self, i: usize, x: f32, y: f32, chu: &str, kieu: &Kieu) -> Result<f32> {
        if !Self::font_du_chu(chu) {
            bail!("Có ký tự mà font đi kèm không hỗ trợ");
        }
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let fo = self.font_kem(kieu)?;
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, kieu.co);
            (f.FPDFText_SetText)(o, rong16(chu).as_ptr());
            (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_chu(x, y, 1.0));
            self.dat_mau(o, kieu.mau);
            (f.FPDFPage_InsertObject)(t.p, o);
            let h = self.hop_dt(&t, o);
            self.sinh_noi_dung(&t)?;
            Ok(h[2] - h[0])
        }
    }

    /// Độ rộng của một chuỗi khi viết bằng font đi kèm, tính bằng điểm.
    pub fn do_rong(&mut self, chu: &str, kieu: &Kieu) -> Result<f32> {
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let fo = self.font_kem(kieu)?;
        let f = self.h();
        unsafe {
            // Thêm hai chữ "n" làm mốc để khoảng trắng đầu cuối cũng được tính
            let do_ = |s: &str| {
                let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, 100.0);
                (f.FPDFText_SetText)(o, rong16(s).as_ptr());
                let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
                (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u);
                (f.FPDFPageObj_Destroy)(o);
                r - l
            };
            Ok((do_(&format!("n{chu}n")) - do_("nn")) * kieu.co / 100.0)
        }
    }

    /// Phủ một mảng màu lên vùng `hop` và xóa lớp chữ ẩn (chữ OCR) nằm trong đó.
    /// Ảnh quét bên dưới vẫn còn trong file: đây là che, không phải xóa dữ liệu ảnh.
    pub fn che_vung(&mut self, i: usize, hop: Hop, mau: [u8; 3]) -> Result<()> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            for k in (0..(f.FPDFPage_CountObjects)(t.p)).rev() {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) == 1 && (f.FPDFTextObj_GetTextRenderMode)(o) == 3 {
                    let h = self.hop_dt(&t, o);
                    let (x, y) = ((h[0] + h[2]) / 2.0, (h[1] + h[3]) / 2.0);
                    if x > hop[0] && x < hop[2] && y > hop[1] && y < hop[3] {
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
        self.sinh_noi_dung(&t)
    }

    pub fn them_anh(&mut self, i: usize, anh: &RgbImage, hop: Hop) -> Result<()> {
        let _g = self.pdf.giu();
        let mut t = self.trang(i)?;
        let f = self.h();
        let (w, h) = anh.dimensions();
        let mut d: Vec<u8> = anh.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        unsafe {
            let b = (f.FPDFBitmap_CreateEx)(w as c_int, h as c_int, 3, d.as_mut_ptr() as P, w as c_int * 4);
            let o = (f.FPDFPageObj_NewImageObj)(self.doc);
            let ok = (f.FPDFImageObj_SetBitmap)(&mut t.p, 1, o, b);
            (f.FPDFBitmap_Destroy)(b);
            if ok == 0 {
                (f.FPDFPageObj_Destroy)(o);
                bail!("Không thêm được ảnh");
            }
            let m = t.ma_tran_chu(hop[0], hop[3], 1.0);
            let (rw, rh) = (hop[2] - hop[0], hop[3] - hop[1]);
            (f.FPDFPageObj_SetMatrix)(o, &MaTran { a: m.a * rw, b: m.b * rw, c: m.c * rh, d: m.d * rh, ..m });
            (f.FPDFPage_InsertObject)(t.p, o);
        }
        self.sinh_noi_dung(&t)
    }

    /// Trang mới chỉ chứa một ảnh, dùng khi mở file ảnh.
    pub fn them_trang_anh(&mut self, anh: &RgbImage, dpi: f32) -> Result<()> {
        let (w, h) = (anh.width() as f32 * 72.0 / dpi, anh.height() as f32 * 72.0 / dpi);
        let n = self.so_trang();
        {
            let _g = self.pdf.giu();
            unsafe {
                let p = (self.h().FPDFPage_New)(self.doc, n as c_int, w as f64, h as f64);
                if p.is_null() {
                    bail!("Không tạo được trang");
                }
                (self.h().FPDF_ClosePage)(p);
            }
        }
        self.them_anh(n, anh, [0.0, 0.0, w, h])
    }

    /// Ghi lớp chữ ẩn lên trang quét để tìm và chép được chữ. Lớp chữ ẩn cũ bị thay.
    pub fn dat_lop_chu(&mut self, i: usize, tu: &[TuPdf]) -> Result<()> {
        let pdf = self.pdf.clone();
        let _g = pdf.giu();
        let fo = self.font_kem(&Kieu::default())?;
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            for k in (0..(f.FPDFPage_CountObjects)(t.p)).rev() {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) == 1 && (f.FPDFTextObj_GetTextRenderMode)(o) == 3 {
                    (f.FPDFPage_RemoveObject)(t.p, o);
                    (f.FPDFPageObj_Destroy)(o);
                }
            }
            for w in tu {
                let cao = (w.hop[3] - w.hop[1]).max(2.0);
                let o = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, cao * 0.9);
                (f.FPDFText_SetText)(o, rong16(&w.c).as_ptr());
                let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
                (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u);
                let sx = ((w.hop[2] - w.hop[0]) / (r - l).max(0.1)).clamp(0.05, 20.0);
                (f.FPDFPageObj_SetMatrix)(o, &t.ma_tran_chu(w.hop[0], w.hop[3] - cao * 0.2, sx));
                (f.FPDFTextObj_SetTextRenderMode)(o, 3);
                (f.FPDFPage_InsertObject)(t.p, o);
            }
        }
        self.sinh_noi_dung(&t)
    }
}

