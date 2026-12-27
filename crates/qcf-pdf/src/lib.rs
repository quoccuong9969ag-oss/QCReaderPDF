//! Đọc, vẽ và sửa PDF bằng PDFium.
//!
//! Tọa độ dùng ngoài module này là điểm (1/72 inch) trên trang đang hiển thị: gốc ở góc trên trái, y đi xuống,
//! đã tính cả góc xoay của trang.
use anyhow::{anyhow, bail, Context, Result};
use image::RgbImage;
use std::{collections::HashMap, ffi::CString, os::raw::{c_int, c_ulong, c_void}, path::{Path, PathBuf}, ptr::null_mut, sync::{Arc, Mutex, MutexGuard}};

pub mod cat_font;
mod cuu;
mod ffi;
pub mod sua;
mod tia;
pub mod ve;
pub use cuu::BaoCao;
use ffi::{GhiTep, Ham, MaTran, P};

pub type Hop = [f32; 4];

/// PDFium không chạy được trên nhiều luồng cùng lúc: mọi lời gọi đi qua một khóa.
struct Khoa(Mutex<()>, Ham, Mutex<HashMap<usize, Arc<cat_font::FontGon>>>);
unsafe impl Send for Khoa {}
unsafe impl Sync for Khoa {}

/// File PDF đòi mật khẩu để mở.
#[derive(Debug, Clone)]
pub struct CanMatKhau {
    pub tep: PathBuf,
    /// Đã đưa mật khẩu nhưng không đúng.
    pub sai: bool,
}
impl std::fmt::Display for CanMatKhau {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(if self.sai { "Mật khẩu không đúng" } else { "File PDF có đặt mật khẩu" })
    }
}
impl std::error::Error for CanMatKhau {}

#[derive(Clone)]
pub struct Pdf(Arc<Khoa>);

impl Pdf {
    /// `thu_vien`: đường dẫn tới pdfium.dll hoặc libpdfium.so. Mỗi tiến trình chỉ nên gọi một lần.
    pub fn mo(thu_vien: &Path) -> Result<Self> {
        let h = Ham::nap(thu_vien).with_context(|| format!("Không nạp được {}", thu_vien.display()))?;
        unsafe { (h.FPDF_InitLibrary)() };
        Ok(Self(Arc::new(Khoa(Mutex::new(()), h, Mutex::default()))))
    }

    fn giu(&self) -> MutexGuard<'_, ()> {
        self.0 .0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn h(&self) -> &Ham {
        &self.0 .1
    }

    /// Font lấy từ máy, dùng cho các kiểu chữ có `ho` từ 3 trở lên.
    pub fn dat_font(&self, k: &sua::Kieu, f: cat_font::FontGon) {
        self.0 .2.lock().unwrap_or_else(|e| e.into_inner()).insert(k.so(), Arc::new(f));
    }

    pub fn font_ngoai(&self, k: &sua::Kieu) -> Option<Arc<cat_font::FontGon>> {
        self.0 .2.lock().unwrap_or_else(|e| e.into_inner()).get(&k.so()).cloned()
    }

    pub fn mo_tep(&self, tep: &Path) -> Result<TaiLieu> {
        // Đọc bằng Rust để đường dẫn có dấu luôn mở được, và để không giữ khóa trên file gốc
        let d = std::fs::read(tep).with_context(|| format!("Không đọc được {}", tep.display()))?;
        self.tu_byte(d).with_context(|| format!("Không mở được {}", tep.display()))
    }

    pub fn tu_byte(&self, d: Vec<u8>) -> Result<TaiLieu> {
        self.tu_byte_mk(d, None)
    }

    pub(crate) fn tu_byte_mk(&self, d: Vec<u8>, mk: Option<&str>) -> Result<TaiLieu> {
        let mk = mk.map(CString::new).transpose().context("Mật khẩu có ký tự không dùng được")?;
        let _g = self.giu();
        let d = Arc::new(d);
        let doc = unsafe { (self.h().FPDF_LoadMemDocument64)(d.as_ptr() as *const c_void, d.len(), mk.as_ref().map_or(std::ptr::null(), |m| m.as_ptr())) };
        if doc.is_null() {
            let ma = unsafe { (self.h().FPDF_GetLastError)() };
            if ma == 4 {
                return Err(CanMatKhau { tep: PathBuf::new(), sai: mk.is_some() }.into());
            }
            bail!(match ma {
                3 => "File hỏng hoặc không phải PDF",
                _ => "PDFium không mở được file",
            });
        }
        Ok(TaiLieu::boc(self, doc, Some(d)))
    }

    pub fn moi(&self) -> TaiLieu {
        let _g = self.giu();
        TaiLieu::boc(self, unsafe { (self.h().FPDF_CreateNewDocument)() }, None)
    }
}

/// Một chữ trong lớp chữ của PDF.
#[derive(Debug, Clone)]
pub struct KyTu {
    pub c: char,
    pub hop: Hop,
}

/// Một từ kèm vị trí, dùng để tìm kiếm và để ghi lớp chữ.
#[derive(Debug, Clone)]
pub struct TuPdf {
    pub c: String,
    pub hop: Hop,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LopChu {
    /// Chữ thật, lấy trực tiếp được.
    Tot,
    /// Không có chữ, hoặc trang là ảnh quét.
    Khong,
    /// Có chữ nhưng bảng mã hỏng hoặc là lớp chữ ẩn do phần mềm khác tạo.
    Hong,
}

/// Tài liệu PDFium đang mở; đóng khi không còn ai dùng.
struct Doc {
    pdf: Pdf,
    doc: P,
    /// PDFium đọc thẳng từ vùng nhớ này nên phải giữ tới khi đóng.
    _du_lieu: Option<Arc<Vec<u8>>>,
}
unsafe impl Send for Doc {}
unsafe impl Sync for Doc {}

impl Drop for Doc {
    fn drop(&mut self) {
        let _g = self.pdf.giu();
        unsafe { (self.pdf.h().FPDF_CloseDocument)(self.doc) };
    }
}

pub struct TaiLieu {
    pub(crate) pdf: Pdf,
    pub(crate) doc: P,
    pub(crate) font: HashMap<usize, P>,
    /// Bỏ sau cùng: tài liệu phải còn mở khi đóng font.
    giu: Arc<Doc>,
}
unsafe impl Send for TaiLieu {}

impl Drop for TaiLieu {
    fn drop(&mut self) {
        let _g = self.pdf.giu();
        for f in self.font.values() {
            unsafe { (self.pdf.h().FPDFFont_Close)(*f) };
        }
    }
}

/// Cùng một tài liệu đang mở nhưng chỉ đọc, để luồng khác vẽ trang và lấy chữ.
/// An toàn khi bản chính đang bị sửa: mỗi lời gọi giữ khóa PDFium từ đầu tới cuối và không giữ trang nào giữa hai lần gọi.
/// Người gọi phải tự bỏ kết quả nếu tài liệu đã đổi trong lúc đó.
pub struct BanDoc(TaiLieu);
// An toàn: mọi hàm nhận &TaiLieu đều giữ khóa PDFium trước khi chạm vào con trỏ
unsafe impl Sync for BanDoc {}

impl std::ops::Deref for BanDoc {
    type Target = TaiLieu;
    fn deref(&self) -> &TaiLieu {
        &self.0
    }
}

/// Trang đang mở; tự đóng khi ra khỏi phạm vi. Người gọi phải đang giữ khóa.
pub(crate) struct Trang<'a> {
    pub h: &'a Ham,
    pub p: P,
    pub i: usize,
    pub rong: f32,
    pub cao: f32,
}
impl Drop for Trang<'_> {
    fn drop(&mut self) {
        unsafe { (self.h.FPDF_ClosePage)(self.p) }
    }
}
/// PDFium đổi tọa độ bằng số nguyên: phóng to để giữ độ chính xác.
const PHONG: f32 = 200.0;

impl Trang<'_> {
    fn co(&self) -> (c_int, c_int) {
        ((self.rong * PHONG) as c_int, (self.cao * PHONG) as c_int)
    }
    /// Từ tọa độ hiển thị sang tọa độ trong PDF.
    pub fn vao(&self, x: f32, y: f32) -> (f32, f32) {
        let ((w, h), mut a, mut b) = (self.co(), 0f64, 0f64);
        unsafe { (self.h.FPDF_DeviceToPage)(self.p, 0, 0, w, h, 0, (x * PHONG).round() as c_int, (y * PHONG).round() as c_int, &mut a, &mut b) };
        (a as f32, b as f32)
    }
    pub fn ra(&self, x: f32, y: f32) -> (f32, f32) {
        let ((w, h), mut a, mut b) = (self.co(), 0, 0);
        unsafe { (self.h.FPDF_PageToDevice)(self.p, 0, 0, w, h, 0, x as f64, y as f64, &mut a, &mut b) };
        (a as f32 / PHONG, b as f32 / PHONG)
    }
    /// Đổi hộp trong PDF (trái, dưới, phải, trên) sang hộp hiển thị.
    pub fn hop_ra(&self, l: f32, b: f32, r: f32, t: f32) -> Hop {
        let (p, q) = (self.ra(l, b), self.ra(r, t));
        [p.0.min(q.0), p.1.min(q.1), p.0.max(q.0), p.1.max(q.1)]
    }
    /// Ma trận đặt chữ nằm ngang trên màn hình, chân chữ trái ở (x, y), kéo ngang `sx` lần.
    pub fn ma_tran_chu(&self, x: f32, y: f32, sx: f32) -> MaTran {
        self.ma_tran_doc(x, y, sx, 0.0)
    }
    /// Như `ma_tran_chu` nhưng cả dòng xoay theo độ dốc `doc`.
    pub fn ma_tran_doc(&self, x: f32, y: f32, sx: f32, doc: f32) -> MaTran {
        let d = 10.0 / (1.0 + doc * doc).sqrt();
        let (o, ph, tr) = (self.vao(x, y), self.vao(x + d, y + doc * d), self.vao(x + doc * d, y - d));
        MaTran { a: (ph.0 - o.0) / 10.0 * sx, b: (ph.1 - o.1) / 10.0 * sx, c: (tr.0 - o.0) / 10.0, d: (tr.1 - o.1) / 10.0, e: o.0, f: o.1 }
    }
}

extern "C" fn ghi_khoi(t: *mut GhiTep, d: *const c_void, n: c_ulong) -> c_int {
    unsafe { (*(*t).ra).extend_from_slice(std::slice::from_raw_parts(d as *const u8, n as usize)) };
    1
}

impl TaiLieu {
    fn boc(pdf: &Pdf, doc: P, du_lieu: Option<Arc<Vec<u8>>>) -> Self {
        Self { pdf: pdf.clone(), doc, font: HashMap::new(), giu: Arc::new(Doc { pdf: pdf.clone(), doc, _du_lieu: du_lieu }) }
    }

    pub fn ban_doc(&self) -> BanDoc {
        BanDoc(Self { pdf: self.pdf.clone(), doc: self.doc, font: HashMap::new(), giu: self.giu.clone() })
    }

    pub(crate) fn h(&self) -> &Ham {
        self.pdf.h()
    }

    pub(crate) fn trang(&self, i: usize) -> Result<Trang<'_>> {
        let h = self.h();
        let p = unsafe { (h.FPDF_LoadPage)(self.doc, i as c_int) };
        if p.is_null() {
            bail!("Không mở được trang {}", i + 1);
        }
        Ok(unsafe { Trang { h, p, i, rong: (h.FPDF_GetPageWidthF)(p), cao: (h.FPDF_GetPageHeightF)(p) } })
    }

    pub fn so_trang(&self) -> usize {
        let _g = self.pdf.giu();
        unsafe { (self.h().FPDF_GetPageCount)(self.doc) as usize }
    }

    /// Cỡ trang hiển thị (rộng, cao), tính bằng điểm.
    pub fn co_trang(&self, i: usize) -> Result<(f32, f32)> {
        let _g = self.pdf.giu();
        // Không nạp nội dung trang, nên mở tài liệu nhiều trang nhanh hơn
        let mut c = [0f32; 2];
        if unsafe { (self.h().FPDF_GetPageSizeByIndexF)(self.doc, i as c_int, &mut c) } == 0 {
            bail!("Không mở được trang {}", i + 1);
        }
        Ok((c[0], c[1]))
    }

    /// Trang không có gì trên đó.
    pub(crate) fn trong(&self, i: usize) -> Result<bool> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        Ok(unsafe { (self.h().FPDFPage_CountObjects)(t.p) } == 0)
    }

    /// Số phần tư vòng trang đang được xoay.
    pub fn goc_xoay(&self, i: usize) -> Result<i32> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        Ok(unsafe { (self.h().FPDFPage_GetRotation)(t.p) })
    }

    pub fn so_chu_ky(&self) -> usize {
        let _g = self.pdf.giu();
        unsafe { (self.h().FPDF_GetSignatureCount)(self.doc).max(0) as usize }
    }

    /// Vẽ trang ra điểm ảnh BGRA (32 bit, không khoảng đệm).
    pub fn ve_bgra(&self, i: usize, w: u32, h: u32) -> Result<Vec<u8>> {
        self.ve_vung(i, w, h, 0, 0, w, h)
    }

    /// Vẽ trang ở cỡ `rong` x `cao` nhưng chỉ lấy khung w x h bắt đầu từ (x, y).
    #[allow(clippy::too_many_arguments)]
    pub fn ve_vung(&self, i: usize, rong: u32, cao: u32, x: i32, y: i32, w: u32, h: u32) -> Result<Vec<u8>> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let (w, h) = (w.max(1), h.max(1));
        let mut d = vec![255u8; w as usize * h as usize * 4];
        unsafe {
            let f = self.h();
            let b = (f.FPDFBitmap_CreateEx)(w as c_int, h as c_int, 3, d.as_mut_ptr() as P, w as c_int * 4);
            if b.is_null() {
                bail!("Không đủ bộ nhớ để vẽ trang");
            }
            // FPDF_ANNOT: vẽ cả ghi chú và ô nhập liệu có sẵn
            (f.FPDF_RenderPageBitmap)(b, t.p, -x, -y, rong.max(1) as c_int, cao.max(1) as c_int, 0, 1);
            (f.FPDFBitmap_Destroy)(b);
        }
        Ok(d)
    }

    pub fn ve_trang(&self, i: usize, dpi: f32) -> Result<RgbImage> {
        let (w, h) = self.co_trang(i)?;
        let (w, h) = ((w * dpi / 72.0).round() as u32, (h * dpi / 72.0).round() as u32);
        let d = self.ve_bgra(i, w, h)?;
        let r = d.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        RgbImage::from_raw(w.max(1), h.max(1), r).ok_or_else(|| anyhow!("Sai cỡ ảnh"))
    }

    /// Mọi chữ trên trang theo thứ tự trong file. Khoảng trắng do PDFium suy ra cũng có mặt.
    pub fn ky_tu(&self, i: usize) -> Result<Vec<KyTu>> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        Ok(unsafe { self.ky_tu_trang(&t) })
    }

    /// Như `ky_tu` nhưng dùng trang đang mở, kể cả các đối tượng vừa thêm bớt.
    unsafe fn ky_tu_trang(&self, t: &Trang) -> Vec<KyTu> {
        let f = self.h();
        let mut ra = vec![];
        unsafe {
            let tp = (f.FPDFText_LoadPage)(t.p);
            if tp.is_null() {
                return ra;
            }
            let n = (f.FPDFText_CountChars)(tp);
            let mut truoc = 0u32;
            for k in 0..n {
                let mut u = (f.FPDFText_GetUnicode)(tp, k);
                // Ghép cặp UTF-16
                if (0xD800..0xDC00).contains(&u) {
                    truoc = u;
                    continue;
                }
                if (0xDC00..0xE000).contains(&u) && truoc != 0 {
                    u = 0x10000 + ((truoc - 0xD800) << 10) + (u - 0xDC00);
                }
                truoc = 0;
                let mut b = [0f32; 4]; // trái, trên, phải, dưới
                (f.FPDFText_GetLooseCharBox)(tp, k, &mut b);
                if let Some(c) = char::from_u32(u) {
                    ra.push(KyTu { c, hop: t.hop_ra(b[0], b[3], b[2], b[1]) });
                }
            }
            (f.FPDFText_ClosePage)(tp);
        }
        ra
    }

    /// Các dòng, mỗi dòng gồm các từ.
    pub fn dong_tu(&self, i: usize) -> Result<Vec<Vec<TuPdf>>> {
        let mut dong: Vec<Vec<TuPdf>> = vec![vec![]];
        let mut tu: Option<TuPdf> = None;
        for k in self.ky_tu(i)? {
            let trang = k.c.is_whitespace() || k.c == '\0';
            let xuong = matches!(k.c, '\n' | '\r');
            if !trang {
                match &mut tu {
                    // Cùng hàng và liền nhau
                    Some(t) if k.hop[1] < t.hop[3] && k.hop[3] > t.hop[1] && k.hop[0] - t.hop[2] < (t.hop[3] - t.hop[1]) => {
                        t.c.push(k.c);
                        t.hop = [t.hop[0].min(k.hop[0]), t.hop[1].min(k.hop[1]), t.hop[2].max(k.hop[2]), t.hop[3].max(k.hop[3])];
                    }
                    _ => {
                        if let Some(t) = tu.take() {
                            dong.last_mut().unwrap().push(t);
                        }
                        tu = Some(TuPdf { c: k.c.to_string(), hop: k.hop });
                    }
                }
                continue;
            }
            if let Some(t) = tu.take() {
                dong.last_mut().unwrap().push(t);
            }
            if xuong && !dong.last().unwrap().is_empty() {
                dong.push(vec![]);
            }
        }
        if let Some(t) = tu {
            dong.last_mut().unwrap().push(t);
        }
        dong.retain(|d| !d.is_empty());
        Ok(dong)
    }

    /// Trang có lớp chữ dùng thẳng được không.
    pub fn lop_chu(&self, i: usize) -> Result<LopChu> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        let (mut chu, mut an, mut anh) = (0, 0, 0f32);
        unsafe {
            for k in 0..(f.FPDFPage_CountObjects)(t.p) {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                match (f.FPDFPageObj_GetType)(o) {
                    1 => {
                        chu += 1;
                        an += ((f.FPDFTextObj_GetTextRenderMode)(o) == 3) as i32;
                    }
                    3 => {
                        let mut b = [0f32; 4];
                        let [l, d, r, u] = &mut b;
                        (f.FPDFPageObj_GetBounds)(o, l, d, r, u);
                        anh += (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0) / (t.rong * t.cao).max(1.0);
                    }
                    5 => chu += (f.FPDFFormObj_CountObjects)(o).min(1),
                    _ => {}
                }
            }
            if anh > 0.5 {
                return Ok(if an > 0 { LopChu::Hong } else { LopChu::Khong });
            }
            if chu == 0 {
                return Ok(LopChu::Khong);
            }
            if an * 2 > chu {
                return Ok(LopChu::Hong);
            }
            let tp = (f.FPDFText_LoadPage)(t.p);
            let n = (f.FPDFText_CountChars)(tp);
            let (mut co, mut hong) = (0, 0);
            for k in 0..n {
                if (f.FPDFText_IsGenerated)(tp, k) == 1 {
                    continue;
                }
                co += 1;
                let u = (f.FPDFText_GetUnicode)(tp, k);
                hong += ((f.FPDFText_HasUnicodeMapError)(tp, k) == 1 || u == 0xFFFD || (0xE000..0xF900).contains(&u) || (u < 32 && !matches!(u, 9 | 10 | 13))) as i32;
            }
            (f.FPDFText_ClosePage)(tp);
            Ok(if co < 5 {
                LopChu::Khong
            } else if hong * 50 > co {
                LopChu::Hong
            } else {
                LopChu::Tot
            })
        }
    }

    /// Độ phân giải của ảnh phủ gần kín trang, nếu có.
    pub fn dpi_anh(&self, i: usize) -> Result<Option<f32>> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            for k in 0..(f.FPDFPage_CountObjects)(t.p) {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if (f.FPDFPageObj_GetType)(o) != 3 {
                    continue;
                }
                let (mut l, mut b, mut r, mut u, mut w, mut h) = (0f32, 0f32, 0f32, 0f32, 0, 0);
                (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u);
                (f.FPDFImageObj_GetImagePixelSize)(o, &mut w, &mut h);
                if (r - l) * (u - b) > 0.5 * t.rong * t.cao && w > 0 && h > 0 {
                    return Ok(Some((w as f32 / (r - l)).max(h as f32 / (u - b)) * 72.0));
                }
            }
        }
        Ok(None)
    }

    /// Ghi ra PDF. Luôn ghi lại toàn bộ, không nối thêm vào bản cũ.
    pub fn thanh_byte(&self) -> Result<Vec<u8>> {
        self.ghi(2)
    }

    /// Ghi ra PDF không còn khóa mật khẩu.
    pub(crate) fn byte_bo_khoa(&self) -> Result<Vec<u8>> {
        self.ghi(3)
    }

    fn ghi(&self, cach: c_ulong) -> Result<Vec<u8>> {
        let _g = self.pdf.giu();
        let mut ra: Vec<u8> = vec![];
        let mut g = GhiTep { version: 1, ghi: ghi_khoi, ra: &mut ra };
        if unsafe { (self.h().FPDF_SaveAsCopy)(self.doc, &mut g, cach) } == 0 {
            bail!("PDFium không ghi được file");
        }
        Ok(ra)
    }

    /// Lưu ra `dich`. Từ chối ghi đè lên bất kỳ đường dẫn nào trong `cam`.
    pub fn luu(&self, dich: &Path, cam: &[&Path]) -> Result<()> {
        let that = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if cam.iter().any(|c| that(c) == that(dich)) {
            bail!("Không ghi đè file gốc. Hãy chọn tên khác.");
        }
        let d = self.thanh_byte()?;
        // Ghi ra file tạm rồi đổi tên, để mất điện giữa chừng không hỏng file đang có
        let tam = dich.with_extension("pdf.tam");
        std::fs::write(&tam, d).with_context(|| format!("Không ghi được vào {}", dich.display()))?;
        std::fs::rename(&tam, dich).inspect_err(|_| {
            let _ = std::fs::remove_file(&tam);
        })?;
        Ok(())
    }

    // ---- Quản lý trang ----

    pub fn xoa_trang(&mut self, ds: &[usize]) -> Result<()> {
        if ds.len() >= self.so_trang() {
            bail!("Phải giữ lại ít nhất một trang");
        }
        let _g = self.pdf.giu();
        let mut v = ds.to_vec();
        v.sort_unstable();
        v.dedup();
        for i in v.into_iter().rev() {
            unsafe { (self.h().FPDFPage_Delete)(self.doc, i as c_int) };
        }
        Ok(())
    }

    /// Xoay thêm `phan_tu` phần tư vòng theo chiều kim đồng hồ.
    pub fn xoay_trang(&mut self, ds: &[usize], phan_tu: i32) -> Result<()> {
        let _g = self.pdf.giu();
        for &i in ds {
            let t = self.trang(i)?;
            unsafe { (self.h().FPDFPage_SetRotation)(t.p, ((self.h().FPDFPage_GetRotation)(t.p) + phan_tu).rem_euclid(4)) };
        }
        Ok(())
    }

    /// Đưa các trang `ds` tới trước vị trí `toi` (tính sau khi đã nhấc chúng ra).
    pub fn chuyen_trang(&mut self, ds: &[usize], toi: usize) -> Result<()> {
        let _g = self.pdf.giu();
        let v: Vec<c_int> = ds.iter().map(|&i| i as c_int).collect();
        if unsafe { (self.h().FPDF_MovePages)(self.doc, v.as_ptr(), v.len() as c_ulong, toi as c_int) } == 0 {
            bail!("Không chuyển được trang");
        }
        Ok(())
    }

    /// Chèn các trang của tài liệu khác vào vị trí `tai`. `ds` rỗng nghĩa là mọi trang.
    pub fn chen_trang(&mut self, nguon: &TaiLieu, ds: &[usize], tai: usize) -> Result<()> {
        let _g = self.pdf.giu();
        let v: Vec<c_int> = ds.iter().map(|&i| i as c_int).collect();
        let p = if v.is_empty() { std::ptr::null() } else { v.as_ptr() };
        if unsafe { (self.h().FPDF_ImportPagesByIndex)(self.doc, nguon.doc, p, v.len() as c_ulong, tai as c_int) } == 0 {
            bail!("Không ghép được trang");
        }
        Ok(())
    }

    /// Tài liệu mới chỉ gồm các trang đã chọn.
    pub fn tach(&self, ds: &[usize]) -> Result<TaiLieu> {
        let mut m = self.pdf.moi();
        m.chen_trang(self, ds, 0)?;
        Ok(m)
    }

    /// Vẽ ghi chú và ô nhập liệu thẳng vào nội dung trang rồi bỏ chúng. `chi_o_nhap`: chỉ làm ở trang có ô nhập liệu.
    fn lam_phang(&self, chi_o_nhap: bool) -> Result<()> {
        for i in 0..self.so_trang() {
            let _g = self.pdf.giu();
            let t = self.trang(i)?;
            let f = self.h();
            unsafe {
                let co = (0..(f.FPDFPage_GetAnnotCount)(t.p)).any(|k| {
                    let a = (f.FPDFPage_GetAnnot)(t.p, k);
                    let o = !chi_o_nhap || (f.FPDFAnnot_GetSubtype)(a) == 20;
                    (f.FPDFPage_CloseAnnot)(a);
                    o
                });
                if co && (f.FPDFPage_Flatten)(t.p, 0) == 0 {
                    bail!("Không gộp được ghi chú vào trang {}", i + 1);
                }
            }
        }
        Ok(())
    }

    /// Tài liệu mới, trong đó trang `i` chỉ còn là tấm ảnh `anh`. Không phần nào của trang cũ được chép sang:
    /// chữ, ảnh gốc, ghi chú, và cả mục lục, thuộc tính, file đính kèm của tài liệu, vì chúng có thể lặp lại chữ trên trang.
    pub fn thay_bang_anh(&self, i: usize, anh: &RgbImage) -> Result<TaiLieu> {
        let (rong, cao) = self.co_trang(i)?;
        let n = self.so_trang();
        // Các ô nhập liệu cùng biểu mẫu trỏ tới nhau, chép một ô có thể kéo theo ô trên trang bị xóa
        let nguon = self.pdf.tu_byte(self.thanh_byte()?)?;
        nguon.lam_phang(true)?;
        let nguon = self.pdf.tu_byte(nguon.thanh_byte()?)?;
        let mut m = self.pdf.moi();
        let (truoc, sau): (Vec<usize>, Vec<usize>) = ((0..i).collect(), (i + 1..n).collect());
        if !truoc.is_empty() {
            m.chen_trang(&nguon, &truoc, 0)?;
        }
        m.trang_moi(i, rong, cao)?;
        m.them_anh_nen(i, anh, [0.0, 0.0, rong, cao])?;
        if !sau.is_empty() {
            m.chen_trang(&nguon, &sau, i + 1)?;
        }
        self.pdf.tu_byte(tia::tia(&m.thanh_byte()?)?)
    }

    /// Đặt trang của hai tài liệu cạnh nhau, mỗi cặp một trang cỡ `rong` x `cao`. Trang thiếu ở một bên để trống.
    pub fn ghep_doi(a: &TaiLieu, b: &TaiLieu, rong: f32, cao: f32) -> Result<TaiLieu> {
        let pdf = a.pdf.clone();
        let phang = |t: &TaiLieu| -> Result<TaiLieu> {
            let m = pdf.tu_byte(t.thanh_byte()?)?;
            m.lam_phang(false)?;
            pdf.tu_byte(m.thanh_byte()?)
        };
        let ben = [phang(a)?, phang(b)?];
        let mut xen = pdf.moi();
        for i in 0..a.so_trang().max(b.so_trang()) {
            for (k, t) in ben.iter().enumerate() {
                let vt = i * 2 + k;
                if i < t.so_trang() {
                    xen.chen_trang(t, &[i], vt)?;
                } else {
                    let (w, h) = ben[1 - k].co_trang(i)?;
                    xen.trang_moi(vt, w, h)?;
                }
            }
        }
        let _g = pdf.giu();
        let doc = unsafe { (pdf.h().FPDF_ImportNPagesToOne)(xen.doc, rong, cao, 2, 1) };
        if doc.is_null() {
            bail!("Không ghép được trang của hai file");
        }
        drop(_g);
        Ok(TaiLieu::boc(&pdf, doc, None))
    }

    /// Thêm một trang trống vào vị trí `i`.
    pub fn trang_moi(&mut self, i: usize, rong: f32, cao: f32) -> Result<()> {
        let _g = self.pdf.giu();
        unsafe {
            let p = (self.h().FPDFPage_New)(self.doc, i as c_int, rong as f64, cao as f64);
            if p.is_null() {
                bail!("Không tạo được trang");
            }
            (self.h().FPDF_ClosePage)(p);
        }
        Ok(())
    }

    pub(crate) fn sinh_noi_dung(&self, t: &Trang) -> Result<()> {
        let ghi = || {
            if unsafe { (self.h().FPDFPage_GenerateContent)(t.p) } == 0 {
                bail!("PDFium không ghi được nội dung trang");
            }
            Ok(())
        };
        ghi()?;
        if unsafe { self.giu_gian_chu(t)? } {
            ghi()?;
        }
        Ok(())
    }

    /// PDFium ghi lại cả luồng nội dung mà bỏ khoảng giãn chữ (Tc, Tw), làm các dòng không sửa bị co lại.
    /// So với bản vừa ghi; đối tượng nào đổi bề ngang thì tách thành từng chữ đặt đúng chỗ cũ.
    unsafe fn giu_gian_chu(&self, t: &Trang) -> Result<bool> {
        let f = self.h();
        let moi = self.trang(t.i)?;
        let n = (f.FPDFPage_CountObjects)(t.p);
        if (f.FPDFPage_CountObjects)(moi.p) != n {
            return Ok(false);
        }
        let hop = |o: P| {
            let (mut l, mut b, mut r, mut u) = (0f32, 0f32, 0f32, 0f32);
            (f.FPDFPageObj_GetBounds)(o, &mut l, &mut b, &mut r, &mut u);
            [l, b, r, u]
        };
        let lech: Vec<(c_int, P)> = (0..n)
            .map(|k| (k, (f.FPDFPage_GetObject)(t.p, k)))
            .filter(|&(k, o)| {
                let m = (f.FPDFPage_GetObject)(moi.p, k);
                (f.FPDFPageObj_GetType)(o) == 1 && (f.FPDFPageObj_GetType)(m) == 1 && hop(o).iter().zip(hop(m)).any(|(a, b)| (a - b).abs() > 0.4)
            })
            .collect();
        if lech.is_empty() {
            return Ok(false);
        }
        // Chữ và gốc tọa độ từng chữ, lấy trước khi thay đổi trang
        let tp = (f.FPDFText_LoadPage)(t.p);
        let mut chu: HashMap<usize, Vec<(u32, f64, f64)>> = HashMap::new();
        for k in 0..(f.FPDFText_CountChars)(tp) {
            let (mut x, mut y) = (0f64, 0f64);
            if (f.FPDFText_IsGenerated)(tp, k) == 1 || (f.FPDFText_GetCharOrigin)(tp, k, &mut x, &mut y) == 0 {
                continue;
            }
            chu.entry((f.FPDFText_GetTextObject)(tp, k) as usize).or_default().push(((f.FPDFText_GetUnicode)(tp, k), x, y));
        }
        (f.FPDFText_ClosePage)(tp);
        let mut doi = false;
        for (k, o) in lech.into_iter().rev() {
            let Some(ds) = chu.get(&(o as usize)) else { continue };
            let fo = (f.FPDFTextObj_GetFont)(o);
            let (mut co, mut m, mut r, mut g, mut b, mut a) = (0f32, MaTran::default(), 0, 0, 0, 0);
            (f.FPDFTextObj_GetFontSize)(o, &mut co);
            (f.FPDFPageObj_GetMatrix)(o, &mut m);
            (f.FPDFPageObj_GetFillColor)(o, &mut r, &mut g, &mut b, &mut a);
            let che_do = (f.FPDFTextObj_GetTextRenderMode)(o);
            let mut tao: Vec<P> = vec![];
            for &(u, x, y) in ds.iter().filter(|d| d.0 != 32) {
                let c = (f.FPDFPageObj_CreateTextObj)(self.doc, fo, co);
                (f.FPDFText_SetText)(c, rong16(&char::from_u32(u).unwrap_or(' ').to_string()).as_ptr());
                (f.FPDFPageObj_SetMatrix)(c, &MaTran { e: x as f32, f: y as f32, ..m });
                (f.FPDFPageObj_SetFillColor)(c, r, g, b, a);
                (f.FPDFTextObj_SetTextRenderMode)(c, che_do);
                tao.push(c);
            }
            // Các chữ ghép lại phải phủ đúng chỗ cũ; font không viết lại được thì giữ nguyên
            let cu = hop(o);
            let ph = tao.iter().map(|c| hop(*c)).filter(|h| h[2] > h[0]).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
            if (ph[0] - cu[0]).abs() > 1.0 || (ph[1] - cu[1]).abs() > 1.0 || (ph[3] - cu[3]).abs() > 1.0 {
                tao.iter().for_each(|c| (f.FPDFPageObj_Destroy)(*c));
                continue;
            }
            (f.FPDFPage_RemoveObject)(t.p, o);
            (f.FPDFPageObj_Destroy)(o);
            for (j, c) in tao.into_iter().enumerate() {
                (f.FPDFPage_InsertObjectAtIndex)(t.p, c, k as usize + j);
            }
            doi = true;
        }
        Ok(doi)
    }
}

/// Chuỗi UTF-16 kết thúc bằng 0 cho PDFium.
pub(crate) fn rong16(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub(crate) fn rong() -> P {
    null_mut()
}
