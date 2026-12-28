//! Trạng thái tài liệu đang mở và mọi thao tác, không dính tới cửa sổ. Tọa độ trang tính bằng điểm (1/72 inch).
use crate::{hinh::{mau, to_net}, nen::{Anh, Loai, Nen, Tin}};
use anyhow::{anyhow, bail, Context, Result};
use image::RgbImage;
use qcf_export::{bo_cuc, qc, so_sanh::Ben, tim::Kim, trang as doc_trang, Khoi};
use qcf_image::tep::cac_trang;
use qcf_ocr::{chu::TuDien, Hop, KetQuaTrang, Tu};
use qcf_pdf::{sua::{DoanSua, DoiKieu, Kieu}, ve::{Hinh, NetVe}, BaoCao, CanMatKhau, Pdf, TaiLieu};
use std::{cell::Cell, collections::HashMap, path::{Path, PathBuf}, rc::Rc, sync::atomic::{AtomicU32, Ordering::Relaxed}, time::{Duration, Instant}};

pub const KHE: i32 = 12;
const SO_HOAN_TAC: usize = 10;
/// Bước vẽ chỉ nhớ số của nét vẽ nên giữ được nhiều hơn.
const SO_NET_NHO: usize = 100;
/// Mỗi bước hoàn tác giữ nguyên một bản của file. File lớn thì giữ ít bước hơn để máy 8 GB không bị chiếm RAM.
const RAM_HOAN_TAC: usize = 200 << 20;
const HOAN_TAC_IT_NHAT: usize = 3;
/// Trang chưa có hình nào thì chờ chừng này trước khi hiện trang trắng: trang chữ vẽ kịp nên không bị nháy.
const CHO_VE: Duration = Duration::from_millis(20);
/// Trang to hơn (điểm ảnh) thì không vẽ sẵn và không giữ lại khi đã cuộn qua, mỗi trang tốn hơn 32 MB.
const KE_TOI_DA: u64 = 8_000_000;
/// Ghép ảnh vào PDF: cứ chừng này trang thì nén một lần cho đỡ RAM.
const SO_ANH_GIU: usize = 4;
const SO_ANH_NHO: usize = 200;

/// Mã trang cấp chung cho mọi tài liệu đang mở, để kết quả OCR không lạc sang tài liệu khác.
static MA: AtomicU32 = AtomicU32::new(0);

#[derive(Clone)]
pub struct TrangMo {
    /// Mã không đổi khi trang bị chuyển chỗ, để kết quả OCR về đúng trang.
    pub ma: u32,
    pub rong: f32,
    pub cao: f32,
    pub kq: Option<KetQuaTrang>,
    /// `kq` là kết quả OCR; ngược lại là chữ có sẵn trong file.
    pub ocr: bool,
    /// Đã dựng bảng cho trang có sẵn chữ.
    co_bang: bool,
    /// Trang phải OCR không, nếu đã xem.
    can: Cell<Option<bool>>,
    /// Chữ trong lớp chữ ẩn của trang quét chưa OCR, chỉ dùng để tìm.
    an: Option<KetQuaTrang>,
}

impl TrangMo {
    fn moi(ma: u32, rong: f32, cao: f32, kq: Option<KetQuaTrang>) -> Self {
        Self { ma, rong, cao, ocr: kq.is_some(), kq, co_bang: false, can: Cell::new(None), an: None }
    }
}

struct AnhTrang {
    ma: u32,
    w: u32,
    h: u32,
    /// Rỗng: trang này không vẽ được.
    d: Vec<u8>,
    /// Trang đã sửa sau khi vẽ: tạm hiện cho tới khi có hình mới.
    cu: bool,
    xoay: u8,
}

/// Lượt tìm đang chạy: đã xét `k` trang, tính vòng từ trang `tu`.
struct DoTim {
    kim: Kim,
    tu: usize,
    k: usize,
    da_nhay: bool,
}

/// Những gì luồng nền vừa làm xong mà cửa sổ phải hiện.
#[derive(Default)]
pub struct Moi {
    pub trang: bool,
    pub soat: bool,
    pub nho: Vec<u32>,
    pub tim: bool,
    /// Đã xem hết các trang có cần OCR không.
    pub loai: bool,
}

struct Luu {
    d: Vec<u8>,
    trang: Vec<TrangMo>,
    /// Bước này chỉ thêm một nét vẽ: (mã trang, số của nét). Hoàn tác là bỏ nét đó, không cần bản sao của file.
    net: Option<(u32, i32)>,
}

/// Mục đang soát.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Muc {
    Tu(usize),
    CanhBao(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CheDo {
    Xem,
    SuaDong,
    SuaDoan,
    ThemChu,
    ThemAnh,
    Che,
    XoaVung,
    /// Tô sáng chữ hoặc một vùng.
    To,
    Ve(But),
}

/// Công cụ vẽ đang cầm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum But {
    TuDo,
    Duong,
    MuiTen,
    Khung,
    Elip,
    Tay,
}

/// Chỗ đang sửa, để ô nhập liệu trên màn hình biết đặt ở đâu.
#[derive(Debug, Clone)]
pub enum DangSua {
    /// Dòng hoặc đoạn chữ có sẵn trong PDF.
    Chu(DoanSua, bool),
    /// Dòng trên trang quét: các từ OCR thuộc dòng.
    Quet(Vec<usize>),
    Them(f32, f32),
}

/// Dòng ngăn trước mỗi trang khi xem dạng chữ.
pub fn dau_trang(i: usize) -> String {
    format!("──────── Trang {} ────────", i + 1)
}

/// Hai đường dẫn chỉ cùng một file.
pub fn cung_tep(a: &Path, b: &Path) -> bool {
    a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

pub struct Loi {
    /// Số riêng của tài liệu trong lần chạy app này, khác 0.
    pub so: u32,
    pub pdf: Pdf,
    pub td: TuDien,
    pub td_tep: PathBuf,
    pub tl: Option<TaiLieu>,
    /// Mọi file đã mở hoặc ghép vào: không bao giờ được ghi đè.
    pub nguon: Vec<PathBuf>,
    pub trang: Vec<TrangMo>,
    pub zoom: f32,
    /// Số lần xoay phải 90 độ khi hiện lên màn hình. File không đổi.
    pub xoay_xem: u8,
    /// Đang để vừa bề ngang: đổi cỡ khung thì tự khớp lại.
    pub vua: bool,
    pub cx: i32,
    pub cy: i32,
    pub vw: i32,
    pub vh: i32,
    kho: Vec<AnhTrang>,
    nho: Vec<AnhTrang>,
    /// Ảnh vùng đang soát, và ảnh khung soát đang cần.
    anh_soat: Option<(Anh, Vec<u8>)>,
    soat_can: Option<Anh>,
    nen: Rc<Nen>,
    moi: Moi,
    /// Số trang còn chờ xem có cần OCR không.
    loai_con: usize,
    /// Trang quét đầu tiên dưới 200 dpi.
    dpi_thap: Option<(usize, u32)>,
    do_tim: Option<DoTim>,
    /// Vùng nhớ của khung nhìn, dùng lại cho lần vẽ sau.
    dem: Vec<u8>,
    /// Lần cuộn gần nhất đi xuống, để vẽ sẵn trang kế đúng hướng.
    xuong: bool,
    cy_cu: i32,
    hoan_tac: Vec<Luu>,
    ma_moi: u32,
    pub soat: Option<(usize, Muc)>,
    pub tim_chu: String,
    pub tim: Vec<(usize, Vec<Hop>)>,
    pub tim_vt: usize,
    pub da_doi: bool,
    pub che_do: CheDo,
    pub sua: Option<(usize, DangSua)>,
    /// Kiểu chữ người dùng muốn đổi cho chỗ đang sửa.
    pub doi_kieu: DoiKieu,
    /// Kiểu chữ của chữ thêm mới.
    pub kieu_them: Kieu,
    pub mau_ve: [u8; 3],
    pub day_ve: f32,
    pub mau_to: [u8; 3],
    /// Nét đang vẽ dở: trang, điểm bấm xuống, hình hiện tại.
    net: Option<(usize, (f32, f32), NetVe)>,
    /// Nét đã ghi vào trang nhưng hình trang mới chưa vẽ xong: tạm vẽ đè lên hình cũ.
    net_cho: Vec<(u32, NetVe)>,
    so_net: i32,
    /// Khung đang kéo chuột để chọn vùng.
    pub keo: Option<(usize, Hop)>,
    /// Điều người dùng cần biết về file vừa mở hoặc ghép.
    nhac: Vec<String>,
    /// Mật khẩu người dùng đã gõ, chỉ giữ trong RAM tới khi đóng app.
    mat_khau: HashMap<PathBuf, String>,
}

pub fn la_anh(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "tif", "tiff", "bmp"].contains(&e.to_lowercase().as_str()))
}

fn doc_tep(p: &Path) -> Result<Vec<u8>> {
    std::fs::read(p).with_context(|| format!("Không đọc được {}", p.display()))
}

/// Ảnh đầu tiên trong file.
fn mo_anh(p: &Path) -> Result<RgbImage> {
    let mut a = None;
    // Đã có ảnh đầu thì không giải mã tiếp
    let r = cac_trang(doc_tep(p)?, &mut |x| {
        a = Some(x);
        bail!("đủ")
    });
    match a {
        Some(a) => Ok(a),
        None => Err(r.err().unwrap_or_else(|| anyhow!("File không có ảnh nào")).context(format!("Không mở được ảnh {}", p.display()))),
    }
}

/// Nói rõ file hỏng ra sao và còn lại được gì.
fn ke_hong(p: &Path, b: &BaoCao) -> String {
    let mut s = format!("{}: file bị hỏng, cứu được {} trang.", ten_tep(p), b.so_trang);
    if b.mat > 0 {
        s += &format!(" Mất ít nhất {} trang.", b.mat);
    }
    if !b.thieu.is_empty() {
        let mut ds = b.thieu.iter().take(20).map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(", ");
        if b.thieu.len() > 20 {
            ds += "…";
        }
        s += &format!(" Trang thiếu một phần nội dung: {ds}.");
    }
    if b.doan_thu_tu {
        s += " Danh sách trang bị mất nên thứ tự trang là phỏng đoán, và không biết file gốc có bao nhiêu trang.";
    }
    if b.tu_anh > 0 {
        s += &format!(" {} trang cuối được dựng lại từ ảnh quét còn sót trong file.", b.tu_anh);
    }
    s + " Hãy đối chiếu với bản gốc rồi bấm Lưu để ghi ra file mới."
}

fn ten_tep(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into()
}

/// Từ điển riêng nằm trong hồ sơ của người dùng, vì thư mục app có thể chỉ đọc (Program Files).
/// Lần đầu chạy tên mới thì chép từ điển của bản cũ sang: bản tên QCFineReaderPDF, rồi bản để cạnh file .exe.
pub fn noi_tu_dien(ho_so: Option<PathBuf>, canh: &Path) -> PathBuf {
    let canh = canh.join("tu_dien.txt");
    let Some(ho_so) = ho_so else { return canh };
    let moi = ho_so.join("QCReaderPDF").join("tu_dien.txt");
    if moi.exists() {
        return moi;
    }
    let cu = [ho_so.join("QCFineReaderPDF").join("tu_dien.txt"), canh].into_iter().find(|p| p.exists());
    let duoc = std::fs::create_dir_all(moi.parent().unwrap()).is_ok() && cu.as_ref().is_none_or(|c| std::fs::copy(c, &moi).is_ok());
    if duoc { moi } else { cu.unwrap_or(moi) }
}

impl Loi {
    /// `bao` được gọi ở luồng nền khi có tin cho `nhan_nen`.
    pub fn moi(pdf: Pdf, td_tep: PathBuf, bao: impl Fn() + Send + 'static) -> Self {
        Self {
            so: MA.fetch_add(1, Relaxed) + 1, pdf, td: TuDien::doc(&td_tep), td_tep, tl: None, nguon: vec![], trang: vec![], zoom: 1.0, xoay_xem: 0, vua: true, cx: 0, cy: 0, vw: 800, vh: 600, kho: vec![], nho: vec![], anh_soat: None, soat_can: None, nen: Rc::new(Nen::moi(bao)), moi: Moi::default(), loai_con: 0, dpi_thap: None, do_tim: None, dem: vec![], xuong: true, cy_cu: 0, hoan_tac: vec![],
            ma_moi: 0, soat: None, tim_chu: String::new(), tim: vec![], tim_vt: 0, da_doi: false, che_do: CheDo::Xem, sua: None, doi_kieu: DoiKieu::default(), kieu_them: Kieu::default(), mau_ve: [220, 38, 38], day_ve: 2.0, mau_to: [255, 236, 92], net: None, net_cho: vec![], so_net: 0, keo: None, nhac: vec![], mat_khau: HashMap::new(),
        }
    }

    /// Tài liệu trống cho tab mới, dùng chung từ điển, mật khẩu đã gõ và lựa chọn màu, nét với tab này.
    pub fn tab_moi(&self, bao: impl Fn() + Send + 'static) -> Self {
        let mut m = Self::moi(self.pdf.clone(), self.td_tep.clone(), bao);
        m.theo(self);
        (m.vw, m.vh) = (self.vw, self.vh);
        m
    }

    /// Lấy những thứ dùng chung từ tab vừa rời.
    pub fn theo(&mut self, c: &Self) {
        self.td = c.td.clone();
        self.mat_khau.extend(c.mat_khau.iter().map(|(p, m)| (p.clone(), m.clone())));
        (self.kieu_them, self.mau_ve, self.day_ve, self.mau_to) = (c.kieu_them, c.mau_ve, c.day_ve, c.mau_to);
    }

    /// Tab bị che: nhả ảnh trang khỏi RAM, khi xem lại sẽ vẽ lại.
    pub fn nghi(&mut self) {
        self.kho = vec![];
        self.dem = vec![];
        (self.anh_soat, self.net, self.keo) = (None, None, None);
    }

    fn cap_ma(&mut self) {
        self.ma_moi = MA.fetch_add(1, Relaxed) + 1;
    }

    // ---- Mở và lưu ----

    /// Nhớ mật khẩu của một file để lần nạp sau dùng.
    pub fn dat_mat_khau(&mut self, p: &Path, mk: &str) {
        self.mat_khau.insert(p.into(), mk.into());
    }

    pub fn quen_mat_khau(&mut self, p: &Path) {
        self.mat_khau.remove(p);
    }

    /// Nạp PDF. Trả kèm true nếu file hỏng và bản đang mở là bản cứu được. Thiếu mật khẩu thì lỗi là `CanMatKhau`.
    fn nap_pdf(&mut self, p: &Path, kiem: bool) -> Result<(TaiLieu, bool)> {
        let d = doc_tep(p)?;
        let mk = self.mat_khau.get(p).cloned();
        let r = if kiem { self.pdf.mo_va_kiem(d, mk.as_deref()) } else { self.pdf.mo_byte(d, mk.as_deref()) };
        let (t, b) = match r {
            Ok(v) => v,
            Err(e) => {
                return Err(match e.downcast_ref::<CanMatKhau>() {
                    Some(c) => CanMatKhau { tep: p.into(), sai: c.sai }.into(),
                    None => e.context(format!("Không mở được {}", p.display())),
                })
            }
        };
        if let Some(b) = &b {
            self.nhac.push(ke_hong(p, b));
        }
        Ok((t, b.is_some()))
    }

    fn nap(&mut self, p: &Path) -> Result<TaiLieu> {
        if !la_anh(p) {
            return Ok(self.nap_pdf(p, false)?.0);
        }
        let mut t = self.pdf.moi();
        let hong = cac_trang(doc_tep(p)?, &mut |a| {
            let dpi = (a.width().min(a.height()) as f32 / 8.27 / 10.0).round().max(7.0) * 10.0;
            t.them_trang_anh(&a, dpi)?;
            // PDFium giữ ảnh vừa thêm ở dạng chưa nén: ghi ra rồi đọc lại để file nhiều trang không chiếm hết RAM
            if t.so_trang() % SO_ANH_GIU == 0 {
                t = self.pdf.tu_byte(t.thanh_byte()?)?;
            }
            Ok(())
        })
        .with_context(|| format!("Không mở được ảnh {}", p.display()))?;
        if !hong.is_empty() {
            let ds: Vec<String> = hong.iter().map(|i| format!("trang {}", i + 1)).collect();
            self.nhac.push(format!("{}: không đọc được {}, đã bỏ qua. Hãy đối chiếu với bản gốc.", ten_tep(p), ds.join(", ")));
        }
        Ok(t)
    }

    /// Lấy các lời nhắc về file vừa mở, mỗi lời chỉ trả về một lần.
    pub fn lay_nhac(&mut self) -> Vec<String> {
        std::mem::take(&mut self.nhac)
    }

    fn trang_moi(&mut self, t: &TaiLieu) -> Result<Vec<TrangMo>> {
        (0..t.so_trang())
            .map(|i| {
                let (rong, cao) = t.co_trang(i)?;
                self.cap_ma();
                let kq = doc_trang::kq_da_luu(t, i);
                Ok(TrangMo::moi(self.ma_moi, rong, cao, kq))
            })
            .collect()
    }

    pub fn mo(&mut self, p: &Path) -> Result<()> {
        self.nhac.clear();
        let (t, hong) = if la_anh(p) { (self.nap(p)?, false) } else { self.nap_pdf(p, false)? };
        self.dat_tai_lieu(p, t, hong)
    }

    /// Mở và kiểm kỹ từng trang của một PDF nghi hỏng. Không có lời nhắc nào nghĩa là không thấy chỗ hỏng.
    pub fn mo_va_kiem(&mut self, p: &Path) -> Result<()> {
        self.nhac.clear();
        let (t, hong) = self.nap_pdf(p, true)?;
        self.dat_tai_lieu(p, t, hong)
    }

    /// `doi`: nội dung đang mở đã khác file trên đĩa.
    fn dat_tai_lieu(&mut self, p: &Path, t: TaiLieu, doi: bool) -> Result<()> {
        let trang = self.trang_moi(&t)?;
        if trang.is_empty() {
            bail!("File không có trang nào");
        }
        self.nen.doi(Some(t.ban_doc()));
        (self.tl, self.trang, self.nguon) = (Some(t), trang, vec![p.to_path_buf()]);
        self.kho.clear();
        self.nho.clear();
        (self.anh_soat, self.moi, self.dpi_thap, self.do_tim) = (None, Moi::default(), None, None);
        // Xem từng trang có cần OCR không mất cả giây với file dài, nên làm sau khi đã hiện trang đầu
        let ds: Vec<(u32, usize)> = self.trang.iter().enumerate().filter(|t| t.1.kq.is_none()).map(|(i, t)| (t.ma, i)).collect();
        self.loai_con = ds.len();
        self.moi.loai = ds.is_empty();
        self.nen.phan_loai(ds);
        self.hoan_tac.clear();
        self.xoay_xem = 0;
        (self.cx, self.cy, self.soat, self.da_doi, self.che_do, self.sua) = (0, 0, None, doi, CheDo::Xem, None);
        self.tim.clear();
        (self.net, self.net_cho) = (None, vec![]);
        self.vua_ngang();
        Ok(())
    }

    pub fn ten(&self) -> String {
        self.nguon.first().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    }

    /// Lưu ra file mới, kèm lớp chữ ẩn cho các trang đã OCR.
    pub fn luu(&mut self, dich: &Path) -> Result<()> {
        let t = self.tl.as_ref().context("Chưa mở file nào")?;
        let mut b = self.pdf.tu_byte(t.thanh_byte()?)?;
        for (i, tr) in self.trang.iter().enumerate().filter(|(_, t)| t.ocr) {
            if let Some(k) = &tr.kq {
                doc_trang::ghi_lop_chu(&mut b, i, k)?;
            }
        }
        let cam: Vec<&Path> = self.nguon.iter().map(PathBuf::as_path).collect();
        b.luu(dich, &cam)?;
        self.da_doi = false;
        Ok(())
    }

    // ---- Hoàn tác ----

    fn ghi_nho(&mut self) -> Result<()> {
        let d = self.tl.as_ref().context("Chưa mở file nào")?.thanh_byte()?;
        self.hoan_tac.push(Luu { d, trang: self.trang.clone(), net: None });
        self.bo_buoc_cu();
        Ok(())
    }

    fn bo_buoc_cu(&mut self) {
        let mut tong: usize = self.hoan_tac.iter().map(|l| l.d.len()).sum();
        let mut ban = self.hoan_tac.iter().filter(|l| l.net.is_none()).count();
        while ban > SO_HOAN_TAC || (tong > RAM_HOAN_TAC && ban > HOAN_TAC_IT_NHAT) || self.hoan_tac.len() - ban > SO_NET_NHO {
            let b = self.hoan_tac.remove(0);
            tong -= b.d.len();
            ban -= b.net.is_none() as usize;
        }
    }

    /// Chạy một thao tác sửa; lỗi giữa chừng thì trả lại nguyên trạng.
    pub(crate) fn lam<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.ghi_nho()?;
        // Luồng nền không được dùng kết quả của tài liệu đang sửa dở
        self.nen.doi(None);
        let r = f(self);
        match &r {
            Ok(_) => {
                self.doi_ban();
                self.da_doi = true;
                self.sua = None;
                self.tim.clear();
            }
            Err(_) => {
                self.hoan_tac()?;
            }
        }
        r
    }

    /// Tài liệu vừa đổi: đưa bản mới cho luồng nền, bỏ các việc đang chờ của bản cũ.
    fn doi_ban(&mut self) {
        self.nen.doi(self.tl.as_ref().map(TaiLieu::ban_doc));
        (self.do_tim, self.anh_soat) = (None, None);
        self.loai_con = 0;
    }

    pub fn co_hoan_tac(&self) -> bool {
        !self.hoan_tac.is_empty()
    }

    pub fn hoan_tac(&mut self) -> Result<bool> {
        let Some(l) = self.hoan_tac.pop() else { return Ok(false) };
        if let Some((ma, so)) = l.net {
            self.net_cho.retain(|n| n.0 != ma);
            if let Some(i) = self.trang.iter().position(|t| t.ma == ma) {
                self.nen.doi(None);
                let r = self.tl_mut().and_then(|t| t.bo_net(i, so));
                self.doi_ban();
                self.hinh_cu(i);
                r?;
            }
            return Ok(true);
        }
        self.net_cho.clear();
        self.tl = Some(self.pdf.tu_byte(l.d)?);
        self.trang = l.trang;
        self.doi_ban();
        self.kho.iter_mut().chain(&mut self.nho).for_each(|k| k.cu = true);
        (self.soat, self.sua) = (None, None);
        self.tim.clear();
        self.chan_cuon();
        Ok(true)
    }

    // ---- Khung nhìn ----

    /// Bề rộng, bề cao của trang như đang hiện, tính bằng điểm.
    fn co_xem(&self, t: &TrangMo) -> (f32, f32) {
        if self.xoay_xem % 2 == 1 { (t.cao, t.rong) } else { (t.rong, t.cao) }
    }

    /// Điểm trên trang thành điểm trên trang đang hiện.
    fn ra_xem(&self, i: usize, (x, y): (f32, f32)) -> (f32, f32) {
        let t = &self.trang[i];
        match self.xoay_xem {
            1 => (t.cao - y, x),
            2 => (t.rong - x, t.cao - y),
            3 => (y, t.rong - x),
            _ => (x, y),
        }
    }

    /// Ngược lại của `ra_xem`.
    fn tu_xem(&self, i: usize, (x, y): (f32, f32)) -> (f32, f32) {
        let t = &self.trang[i];
        match self.xoay_xem {
            1 => (y, t.cao - x),
            2 => (t.rong - x, t.cao - y),
            3 => (t.rong - y, x),
            _ => (x, y),
        }
    }

    /// Xoay cách hiện mọi trang, không đổi file. Giữ trang đang xem.
    pub fn xoay_hien(&mut self, phan_tu: i32) {
        let i = self.trang_dang_xem();
        self.xoay_xem = (self.xoay_xem as i32 + phan_tu).rem_euclid(4) as u8;
        if self.trang.is_empty() {
            return;
        }
        if self.vua {
            self.vua_ngang();
        }
        self.toi_trang(i);
    }

    pub fn khung(&self, i: usize) -> (i32, i32, i32, i32) {
        // (x, y, rộng, cao) theo điểm ảnh, gốc ở đầu tài liệu
        let y: i32 = self.trang[..i].iter().map(|t| (self.co_xem(t).1 * self.zoom) as i32 + KHE).sum::<i32>() + KHE;
        let (w, h) = self.co_xem(&self.trang[i]);
        let (w, h) = ((w * self.zoom) as i32, (h * self.zoom) as i32);
        (((self.rong_tong().max(self.vw) - w) / 2).max(KHE), y, w, h)
    }

    pub fn rong_tong(&self) -> i32 {
        self.trang.iter().map(|t| (self.co_xem(t).0 * self.zoom) as i32).max().unwrap_or(0) + KHE * 2
    }

    pub fn cao_tong(&self) -> i32 {
        self.trang.iter().map(|t| (self.co_xem(t).1 * self.zoom) as i32 + KHE).sum::<i32>() + KHE
    }

    pub fn chan_cuon(&mut self) {
        self.cy = self.cy.clamp(0, (self.cao_tong() - self.vh).max(0));
        self.cx = self.cx.clamp(0, (self.rong_tong() - self.vw).max(0));
    }

    pub fn trang_dang_xem(&self) -> usize {
        self.trang_o(self.cy + self.vh / 3)
    }

    /// Trang cuối cùng có mép trên không quá `y` điểm ảnh tính từ đầu tài liệu.
    fn trang_o(&self, y: i32) -> usize {
        let mut mep = KHE;
        let mut n = 0;
        for t in &self.trang {
            if mep > y {
                break;
            }
            n += 1;
            mep += (self.co_xem(t).1 * self.zoom) as i32 + KHE;
        }
        n.max(1) - 1
    }

    pub fn toi_trang(&mut self, i: usize) {
        if i < self.trang.len() {
            self.cy = self.khung(i).1 - KHE;
            self.chan_cuon();
        }
    }

    /// Phóng to quanh điểm (x, y) trên khung nhìn.
    pub fn phong(&mut self, z: f32, x: i32, y: i32) {
        if self.trang.is_empty() {
            return;
        }
        let (i, px, py) = self.diem_gan(x, y);
        self.zoom = z.clamp(0.2, 6.0);
        self.vua = false;
        let k = self.khung(i);
        self.cx = k.0 + (px * self.zoom) as i32 - x;
        self.cy = k.1 + (py * self.zoom) as i32 - y;
        self.chan_cuon();
    }

    pub fn vua_ngang(&mut self) {
        self.vua = true;
        if let Some(r) = self.trang.iter().map(|t| self.co_xem(t).0).reduce(f32::max) {
            // Giữ chỗ đang đọc ở mép trên khung nhìn
            let (i, _, y) = self.diem_gan(0, 0);
            self.zoom = ((self.vw - KHE * 2) as f32 / r).clamp(0.2, 6.0);
            self.cx = 0;
            self.cy = self.khung(i).1 + (y * self.zoom) as i32;
            self.chan_cuon();
        }
    }

    /// Trang gần điểm (x, y) nhất và vị trí trên trang đang hiện.
    fn diem_gan(&self, x: i32, y: i32) -> (usize, f32, f32) {
        let (x, y) = (x + self.cx, y + self.cy);
        let i = self.trang_o(y + KHE);
        let k = self.khung(i);
        (i, (x - k.0) as f32 / self.zoom, (y - k.1) as f32 / self.zoom)
    }

    /// Điểm trên khung nhìn thành (trang, x, y) tính bằng điểm in.
    pub fn diem(&self, x: i32, y: i32) -> Option<(usize, f32, f32)> {
        if self.trang.is_empty() {
            return None;
        }
        let (i, px, py) = self.diem_gan(x, y);
        let (px, py) = self.tu_xem(i, (px, py));
        let t = &self.trang[i];
        (px >= 0.0 && py >= 0.0 && px < t.rong && py < t.cao).then_some((i, px, py))
    }

    /// Hộp trên trang thành hộp trên khung nhìn.
    pub fn hop_man(&self, i: usize, h: Hop) -> [i32; 4] {
        let k = self.khung(i);
        let f = |v: f32| (v * self.zoom).round() as i32;
        let (a, b) = (self.ra_xem(i, (h[0], h[1])), self.ra_xem(i, (h[2], h[3])));
        [f(a.0.min(b.0)) + k.0 - self.cx, f(a.1.min(b.1)) + k.1 - self.cy, f(a.0.max(b.0)) + k.0 - self.cx, f(a.1.max(b.1)) + k.1 - self.cy]
    }

    pub fn hien_hop(&mut self, i: usize, h: Hop) {
        let m = self.hop_man(i, h);
        if m[1] < 40 || m[3] > self.vh - 40 {
            self.cy += (m[1] + m[3]) / 2 - self.vh / 2;
        }
        if m[0] < 10 || m[2] > self.vw - 10 {
            self.cx += (m[0] + m[2]) / 2 - self.vw / 2;
        }
        self.chan_cuon();
    }

    /// Ảnh nhỏ của trang, rộng `w`. Chưa có thì nhờ luồng nền vẽ; trang vừa sửa thì tạm trả về ảnh cũ.
    pub fn anh_nho(&self, i: usize, w: u32) -> Option<(u32, u32, &[u8])> {
        let t = self.trang.get(i)?;
        let h = ((w as f32 * t.cao / t.rong) as u32).max(1);
        let co = self.nho.iter().find(|k| k.ma == t.ma);
        if !co.is_some_and(|k| !k.cu && (k.w, k.h) == (w, h)) {
            self.nen.ve_nho(Anh::trang(Loai::Nho, t.ma, i, w, h));
        }
        co.filter(|k| !k.d.is_empty()).map(|k| (k.w, k.h, k.d.as_slice()))
    }

    /// Ảnh gốc quanh mục đang soát, vừa khung rw x rh. Chưa vẽ kịp thì phóng tạm từ hình trang đang có.
    pub fn anh_soat(&mut self, rw: i32, rh: i32) -> Option<(i32, i32, Vec<u8>)> {
        self.soat_can = None;
        let (i, m) = self.soat?;
        let h = self.hop_muc(i, m)?;
        let t = &self.trang[i];
        let (w, c) = (h[2] - h[0], h[3] - h[1]);
        let z = (rh as f32 / (c * 1.7).max(1.0)).min(rw as f32 / (w * 1.15).max(1.0)).clamp(0.5, 8.0);
        let (x, y) = (((h[0] + h[2]) / 2.0 * z - rw as f32 / 2.0) as i32, ((h[1] + h[3]) / 2.0 * z - rh as f32 / 2.0) as i32);
        let (rw, rh) = (rw.max(1), rh.max(1));
        let a = Anh { loai: Loai::Soat, ma: t.ma, i, rong: ((t.rong * z) as u32).max(1), cao: ((t.cao * z) as u32).max(1), x, y, w: rw as u32, h: rh as u32, xoay: 0 };
        if let Some((k, d)) = &self.anh_soat {
            if *k == a {
                return (!d.is_empty()).then(|| (rw, rh, d.clone()));
            }
        }
        self.soat_can = Some(a);
        self.xin_ve();
        let mut d = vec![255u8; (rw * rh * 4) as usize];
        if let Some(k) = self.kho.iter().find(|k| k.ma == a.ma && !k.cu && k.xoay == 0) {
            dan(&mut d, rw, rh, k, (-x, -y, a.rong as i32, a.cao as i32));
        }
        Some((rw, rh, d))
    }

    /// Độ phân giải của ảnh quét đầu tiên nếu dưới 200 dpi. Chỉ biết sau khi `Moi::loai` báo xong.
    pub fn dpi_thap(&self) -> Option<u32> {
        self.dpi_thap.map(|d| d.1)
    }

    fn trang_hien(&self) -> Vec<usize> {
        let day = self.cy + self.vh.max(1);
        (self.trang_o(self.cy)..self.trang.len()).map(|i| (i, self.khung(i))).take_while(|(_, k)| k.1 < day).filter(|(_, k)| k.1 + k.3 > self.cy).map(|k| k.0).collect()
    }

    /// Giao luồng nền các ảnh còn thiếu: trang đang thấy, ảnh khung soát, rồi trang kế theo hướng cuộn.
    fn xin_ve(&mut self) {
        let nen = self.nen.clone();
        nen.ve(|tin| {
            tin.into_iter().for_each(|t| self.nhan(t));
            let hien = self.trang_hien();
            let anh = |i: usize| {
                let k = self.khung(i);
                Anh { xoay: self.xoay_xem, ..Anh::trang(Loai::Trang, self.trang[i].ma, i, k.2.max(1) as u32, k.3.max(1) as u32) }
            };
            let nhe = |a: &Anh| a.w as u64 * a.h as u64 <= KE_TOI_DA;
            // Chỉ giữ ảnh của trang đang thấy và trang kề, để RAM không tăng theo số trang
            let gan: Vec<Anh> = hien.iter().flat_map(|&i| [i.saturating_sub(1), i + 1]).filter(|&i| i < self.trang.len()).map(anh).filter(nhe).collect();
            let mut ds: Vec<Anh> = hien.iter().map(|&i| anh(i)).collect();
            let giu: Vec<u32> = ds.iter().chain(&gan).map(|a| a.ma).collect();
            let ke = if self.xuong { hien.last().map(|i| i + 1) } else { hien.first().and_then(|i| i.checked_sub(1)) };
            let ke = ke.filter(|&i| i < self.trang.len()).map(anh).filter(nhe);
            ds.extend(self.soat_can);
            ds.extend(ke);
            self.kho.retain(|k| giu.contains(&k.ma));
            ds.retain(|a| a.loai != Loai::Trang || !self.kho.iter().any(|k| k.ma == a.ma && !k.cu && (k.w, k.h, k.xoay) == (a.w, a.h, a.xoay)));
            ds
        });
    }

    /// Cất một tin của luồng nền và ghi lại thứ cửa sổ phải hiện lại.
    fn nhan(&mut self, t: Tin) {
        match t {
            Tin::Ve(a, d) => match a.loai {
                Loai::Trang => {
                    self.net_cho.retain(|n| n.0 != a.ma);
                    self.kho.retain(|k| k.ma != a.ma);
                    self.kho.push(AnhTrang { ma: a.ma, w: a.w, h: a.h, d, cu: false, xoay: a.xoay });
                    self.moi.trang |= self.trang_hien().iter().any(|&i| self.trang[i].ma == a.ma);
                }
                Loai::Nho => {
                    self.nho.retain(|k| k.ma != a.ma);
                    if self.nho.len() >= SO_ANH_NHO {
                        self.nho.remove(0);
                    }
                    self.nho.push(AnhTrang { ma: a.ma, w: a.w, h: a.h, d, cu: false, xoay: a.xoay });
                    self.moi.nho.push(a.ma);
                }
                Loai::Soat => {
                    if self.soat_can == Some(a) {
                        self.soat_can = None;
                    }
                    self.anh_soat = Some((a, d));
                    self.moi.soat = true;
                }
            },
            Tin::Chu(ma, can, k) => {
                if let Some(t) = self.trang.iter_mut().find(|t| t.ma == ma && t.kq.is_none()) {
                    t.can.set(Some(can));
                    if can {
                        t.an = Some(k);
                    } else {
                        t.kq = Some(k);
                    }
                }
                self.tiep_tim();
                self.moi.tim = true;
            }
            Tin::Loai(ma, can, dpi) => {
                if let Some(i) = self.trang.iter().position(|t| t.ma == ma) {
                    self.trang[i].can.set(Some(can));
                    if let Some(d) = dpi.filter(|d| *d < 195.0) {
                        self.dpi_thap.get_or_insert((i, d.round() as u32));
                    }
                }
                self.loai_con = self.loai_con.saturating_sub(1);
                self.moi.loai |= self.loai_con == 0;
            }
        }
    }

    /// Nhận mọi tin đang chờ của luồng nền.
    pub fn nhan_nen(&mut self) -> Moi {
        for t in self.nen.tin_moi() {
            self.nhan(t);
        }
        std::mem::take(&mut self.moi)
    }

    /// Dựng khung nhìn thành điểm ảnh BGRA cỡ vw x vh. Trang chưa vẽ kịp thì hiện tạm hình cũ kéo giãn, hoặc trang trắng.
    pub fn ve(&mut self) -> &[u8] {
        let (vw, vh) = (self.vw.max(1), self.vh.max(1));
        let mut a = std::mem::take(&mut self.dem);
        a.clear();
        a.resize((vw * vh * 4) as usize, 255);
        let (nen, vien) = (mau().xem, mau().vien_o);
        for p in a.chunks_exact_mut(4) {
            p[..3].copy_from_slice(&[nen[2], nen[1], nen[0]]);
        }
        if self.tl.is_none() {
            self.dem = a;
            return &self.dem;
        }
        if self.cy != self.cy_cu {
            (self.xuong, self.cy_cu) = (self.cy > self.cy_cu, self.cy);
        }
        self.xin_ve();
        let hien = self.trang_hien();
        let het = Instant::now() + CHO_VE;
        while hien.iter().any(|&i| !self.kho.iter().any(|k| k.ma == self.trang[i].ma && k.xoay == self.xoay_xem)) {
            let con = het.saturating_duration_since(Instant::now());
            let Some(t) = (!con.is_zero()).then(|| self.nen.cho(con)).flatten() else { break };
            self.nhan(t);
        }
        // Mọi hình đã tới đều có mặt trong lần vẽ này
        self.moi.trang = false;
        for &i in &hien {
            let (kx, ky, w, h) = self.khung(i);
            let o = (kx - self.cx, ky - self.cy, w.max(1), h.max(1));
            match self.kho.iter().find(|k| k.ma == self.trang[i].ma && k.xoay == self.xoay_xem) {
                Some(k) => dan(&mut a, vw, vh, k, o),
                None => {
                    let (x0, x1) = (o.0.clamp(0, vw), (o.0 + o.2).clamp(0, vw));
                    for y in o.1.max(0)..(o.1 + o.3).min(vh) {
                        a[((y * vw + x0) * 4) as usize..((y * vw + x1) * 4) as usize].fill(255);
                    }
                }
            }
        }
        let mut b = Buc { a: &mut a, w: vw, h: vh };
        for &i in &hien {
            let k = self.khung(i);
            let (x, y) = (k.0 - self.cx, k.1 - self.cy);
            b.vien([x - 1, y - 1, x + k.2 + 1, y + k.3 + 1], [vien[2], vien[1], vien[0]], 1);
        }
        for &i in &hien {
            if let Some(k) = self.trang[i].kq.as_ref().filter(|_| self.trang[i].ocr) {
                for w in &k.tu {
                    if w.nghi {
                        b.nhuom(self.hop_man(i, w.hop), [120, 225, 255]);
                    } else if w.so_lieu {
                        b.nhuom(self.hop_man(i, w.hop), [255, 235, 205]);
                    }
                }
                for c in &k.canh_bao {
                    b.vien(self.hop_man(i, *c), [30, 30, 220], 2);
                }
            }
        }
        for (n, (i, hs)) in self.tim.iter().enumerate().filter(|(_, t)| hien.contains(&t.0)) {
            for h in hs {
                b.nhuom(self.hop_man(*i, *h), if n == self.tim_vt { [60, 160, 255] } else { [150, 230, 150] });
            }
        }
        if let Some((i, m)) = self.soat {
            if let Some(h) = self.hop_muc(i, m) {
                b.vien(noi_ra(self.hop_man(i, h), 3), [215, 120, 0], 3);
            }
        }
        if let Some((i, h)) = self.keo {
            b.vien(self.hop_man(i, h), [215, 120, 0], 1);
        }
        let dang = self.net.as_ref().map(|n| (n.0, &n.2));
        for (i, n) in self.net_cho.iter().filter_map(|n| Some((self.trang.iter().position(|t| t.ma == n.0)?, &n.1))).chain(dang) {
            if !hien.contains(&i) {
                continue;
            }
            let [r, g, l] = n.mau;
            if let Hinh::To(ds) = &n.hinh {
                for h in ds {
                    b.nhuom(self.hop_man(i, *h), [l as u32, g as u32, r as u32]);
                }
                continue;
            }
            let k = self.khung(i);
            let man = |p: (f32, f32)| {
                let p = self.ra_xem(i, p);
                (p.0 * self.zoom + (k.0 - self.cx) as f32, p.1 * self.zoom + (k.1 - self.cy) as f32)
            };
            let ds: Vec<Vec<(f32, f32)>> = n.gap().into_iter().map(|v| v.into_iter().map(man).collect()).collect();
            to_net(b.a, vw, vh, &ds, n.day * self.zoom / 2.0, [l, g, r]);
        }
        self.dem = a;
        &self.dem
    }

    // ---- Nội dung chữ ----

    pub fn can_ocr(&self, i: usize) -> bool {
        let (t, Some(tl)) = (&self.trang[i], &self.tl) else { return false };
        t.kq.is_none() && t.can.get().unwrap_or_else(|| {
            let c = doc_trang::can_ocr(tl, i).unwrap_or(true);
            t.can.set(Some(c));
            c
        })
    }

    /// Các trang cần OCR, bắt đầu từ trang đang xem.
    pub fn ds_can_ocr(&self) -> Vec<(usize, u32)> {
        let (n, d) = (self.trang.len(), self.trang_dang_xem());
        (0..n).map(|k| (k + d) % n).filter(|&i| self.can_ocr(i)).map(|i| (i, self.trang[i].ma)).collect()
    }

    /// Nhận kết quả OCR. Trang quét ngược hoặc nằm ngang được xoay lại cho khớp; trả về số thứ tự trang vừa xoay.
    pub fn nhan_kq(&mut self, ma: u32, kq: KetQuaTrang) -> Option<usize> {
        let i = self.trang.iter().position(|t| t.ma == ma)?;
        let xoay = kq.xoay;
        if xoay != 0 {
            // Luồng nền không được dùng kết quả của chiều cũ
            self.nen.doi(None);
            let co = self.tl.as_mut().and_then(|t| t.xoay_trang(&[i], xoay).and_then(|_| t.co_trang(i)).ok());
            self.doi_ban();
            let (rong, cao) = co?;
            // Mã mới: ảnh trang và việc OCR của chiều cũ không còn dùng được
            self.cap_ma();
            // Các nét vẽ sau bản lưu gần nhất phải theo mã mới của trang thì mới hoàn tác được
            for l in self.hoan_tac.iter_mut().rev().take_while(|l| l.net.is_some()) {
                l.net = l.net.map(|(m, so)| (if m == ma { self.ma_moi } else { m }, so));
            }
            let c = &mut self.trang[i];
            (c.ma, c.rong, c.cao) = (self.ma_moi, rong, cao);
            self.tim.clear();
            self.chan_cuon();
        }
        let t = &mut self.trang[i];
        (t.kq, t.ocr, t.an) = (Some(kq), true, None);
        self.da_doi = true;
        (xoay != 0).then_some(i)
    }

    /// Nạp chữ có sẵn cho trang chưa có nội dung. Trang quét chưa OCR thì để nguyên.
    fn nap_chu(&mut self, i: usize) -> Result<()> {
        if self.trang[i].kq.is_none() && !self.can_ocr(i) {
            self.trang[i].kq = Some(doc_trang::lay_chu(self.tl.as_ref().unwrap(), i, &self.td)?);
        }
        Ok(())
    }

    fn nap_bang(&mut self, i: usize) -> Result<()> {
        self.nap_chu(i)?;
        let t = &mut self.trang[i];
        if let (Some(k), false, false) = (&mut t.kq, t.ocr, t.co_bang) {
            doc_trang::them_bang(self.tl.as_ref().unwrap(), i, k)?;
            t.co_bang = true;
        }
        Ok(())
    }

    /// Nội dung mọi trang, hoặc lỗi nếu còn trang quét chưa OCR.
    pub fn noi_dung(&mut self) -> Result<Vec<KetQuaTrang>> {
        if self.tl.is_none() {
            bail!("Chưa mở file nào");
        }
        for i in 0..self.trang.len() {
            self.nap_bang(i)?;
        }
        let thieu: Vec<String> = self.trang.iter().enumerate().filter(|t| t.1.kq.is_none()).map(|t| (t.0 + 1).to_string()).collect();
        if !thieu.is_empty() {
            bail!("Trang {} là bản quét chưa đọc chữ. Hãy bấm OCR trước.", thieu.join(", "));
        }
        Ok(self.trang.iter().map(|t| t.kq.clone().unwrap()).collect())
    }

    pub fn bo_cuc(&mut self) -> Result<Vec<Vec<Khoi>>> {
        Ok(self.noi_dung()?.iter().map(bo_cuc).collect())
    }

    pub fn chu_trang(&mut self, i: usize) -> Result<String> {
        self.nap_bang(i)?;
        let k = self.trang[i].kq.as_ref().context("Trang này là bản quét chưa đọc chữ. Hãy bấm OCR trước.")?;
        Ok(qcf_export::thanh_txt(&[bo_cuc(k)]))
    }

    /// Cả tài liệu dưới dạng chữ thuần, để xem chứ không sửa. Trang quét chưa OCR thì ghi rõ.
    pub fn toan_van(&mut self) -> Result<String> {
        let mut s = String::new();
        for i in 0..self.trang.len() {
            self.nap_bang(i)?;
            s += &format!("{}{}\n\n", if i > 0 { "\n\n" } else { "" }, dau_trang(i));
            match &self.trang[i].kq {
                Some(k) if !k.tu.is_empty() => s += qcf_export::thanh_txt(&[bo_cuc(k)]).trim_end(),
                Some(_) => s += "(Trang không có chữ)",
                None => s += "(Trang quét chưa đọc chữ. Bấm OCR để đọc.)",
            }
        }
        Ok(s)
    }

    // ---- Tìm ----

    /// Tìm `s` từ trang `tu` (mặc định là trang đang xem) và nhảy tới kết quả đầu tiên. Đang có kết quả của `s` thì sang kết quả kế.
    /// Trang chưa có chữ được luồng nền lấy dần; kết quả tới sau qua `nhan_nen`.
    pub fn tim_nen(&mut self, s: &str, tu: Option<usize>) {
        let Some(kim) = Kim::moi(s).filter(|_| !self.trang.is_empty()) else {
            self.tim.clear();
            self.tim_chu.clear();
            self.do_tim = None;
            return;
        };
        if tu.is_none() && self.tim_chu == s && (!self.tim.is_empty() || self.do_tim.is_some()) {
            if !self.tim.is_empty() {
                self.tim_vt = (self.tim_vt + 1) % self.tim.len();
                self.hien_tim();
            }
            return;
        }
        self.tim_chu = s.into();
        self.tim.clear();
        self.tim_vt = 0;
        let (n, tu) = (self.trang.len(), tu.unwrap_or_else(|| self.trang_dang_xem()));
        let thieu = (0..n).map(|k| (tu + k) % n).filter(|&i| self.trang[i].kq.is_none() && self.trang[i].an.is_none()).map(|i| (self.trang[i].ma, i)).collect();
        self.nen.chu(thieu, &self.td);
        self.do_tim = Some(DoTim { kim, tu, k: 0, da_nhay: false });
        self.tiep_tim();
    }

    /// Xét tiếp các trang đã có chữ, theo thứ tự vòng từ trang bắt đầu, để kết quả đầu tiên luôn là chỗ gần nhất.
    fn tiep_tim(&mut self) {
        let Some(mut d) = self.do_tim.take() else { return };
        let n = self.trang.len();
        while d.k < n {
            let i = (d.tu + d.k) % n;
            let Some(k) = self.trang[i].kq.as_ref().or(self.trang[i].an.as_ref()) else {
                self.do_tim = Some(d);
                return;
            };
            let thay: Vec<(usize, Vec<Hop>)> = d.kim.tim(k.tu.iter().map(|w| w.c.as_str())).into_iter().map(|c| (i, k.tu[c].iter().map(|w| w.hop).collect())).collect();
            d.k += 1;
            if thay.is_empty() {
                continue;
            }
            let (vt, so) = (self.tim.partition_point(|t| t.0 < i), thay.len());
            self.tim.splice(vt..vt, thay);
            if !d.da_nhay {
                d.da_nhay = true;
                self.tim_vt = vt;
                self.hien_tim();
            } else if vt <= self.tim_vt {
                self.tim_vt += so;
            }
        }
    }

    fn hien_tim(&mut self) {
        if let Some((i, h)) = self.tim.get(self.tim_vt).cloned() {
            self.hien_hop(i, h[0]);
        }
    }

    /// Số trang đã xét của lượt tìm đang chạy; None nếu đã tìm xong.
    pub fn dang_tim(&self) -> Option<usize> {
        self.do_tim.as_ref().map(|d| d.k)
    }

    /// (thứ tự, tổng số) kết quả, (0, 0) nếu không có.
    pub fn so_tim(&self) -> (usize, usize) {
        if self.tim.is_empty() { (0, 0) } else { (self.tim_vt + 1, self.tim.len()) }
    }

    /// Tìm và chờ tới khi xong.
    #[cfg(test)]
    pub fn tim(&mut self, s: &str) -> Result<(usize, usize)> {
        self.tim_nen(s, None);
        while self.do_tim.is_some() {
            let t = self.nen.cho(Duration::from_secs(20)).context("Luồng nền không trả lời")?;
            self.nhan(t);
        }
        Ok(self.so_tim())
    }

    // ---- So sánh ----

    /// Hai bên để so: tài liệu đang mở (kể cả phần vừa sửa, vừa OCR) và file `p`.
    pub fn hai_ben(&mut self, p: &Path) -> Result<(Ben, Ben)> {
        self.nhac.clear();
        for i in 0..self.trang.len() {
            self.nap_chu(i)?;
        }
        let ten = self.nguon.first().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy().to_string();
        let a = Ben { tl: self.pdf.tu_byte(self.tl.as_ref().context("Chưa mở file nào")?.thanh_byte()?)?, kq: self.trang.iter().map(|t| t.kq.clone()).collect(), ten };
        let b = Ben::moi(self.nap(p)?, p.file_name().unwrap_or_default().to_string_lossy().into())?;
        Ok((a, b))
    }

    // ---- Soát ----

    /// Số mục cần soát, bằng `ds_soat().len()` nhưng không phải sắp xếp: thanh trạng thái gọi mỗi lần cuộn.
    pub fn so_soat(&self) -> usize {
        self.trang.iter().filter(|t| t.ocr).filter_map(|t| t.kq.as_ref()).map(|k| k.tu.iter().filter(|w| w.nghi || w.so_lieu).count() + k.canh_bao.len()).sum()
    }

    pub fn ds_soat(&self) -> Vec<(usize, Muc)> {
        let mut ra = vec![];
        for (i, t) in self.trang.iter().enumerate().filter(|t| t.1.ocr) {
            let Some(k) = &t.kq else { continue };
            let mut v: Vec<(Hop, Muc)> = k.tu.iter().enumerate().filter(|w| w.1.nghi || w.1.so_lieu).map(|(j, w)| (w.hop, Muc::Tu(j))).collect();
            v.extend(k.canh_bao.iter().enumerate().map(|(j, h)| (*h, Muc::CanhBao(j))));
            v.sort_by(|a, b| {
                let (ya, yb) = ((a.0[1] + a.0[3]) / 2.0, (b.0[1] + b.0[3]) / 2.0);
                if (ya - yb).abs() < 5.0 { a.0[0].total_cmp(&b.0[0]) } else { ya.total_cmp(&yb) }
            });
            ra.extend(v.into_iter().map(|m| (i, m.1)));
        }
        ra
    }

    pub fn hop_muc(&self, i: usize, m: Muc) -> Option<Hop> {
        let k = self.trang.get(i)?.kq.as_ref()?;
        match m {
            Muc::Tu(j) => k.tu.get(j).map(|w| w.hop),
            Muc::CanhBao(j) => k.canh_bao.get(j).copied(),
        }
    }

    pub fn tu_soat(&self) -> Option<&Tu> {
        match self.soat? {
            (i, Muc::Tu(j)) => self.trang.get(i)?.kq.as_ref()?.tu.get(j),
            _ => None,
        }
    }

    pub fn ly_do(&self) -> String {
        match (self.soat, self.tu_soat()) {
            (Some((_, Muc::CanhBao(_))), _) => "Có mực nhưng không đọc được chữ. Gõ chữ nếu cần, để trống nếu bỏ qua.".into(),
            (_, Some(w)) => {
                if let Some(g) = &w.goi_y {
                    format!("Gần giống \"{g}\" trong từ điển riêng")
                } else if w.doc.as_ref().is_some_and(|d| d.0 == d.1) {
                    "Dấu trên hình khác với chữ hai bộ đọc trả về".into()
                } else if w.doc.is_some() {
                    "Hai cách đọc khác nhau".into()
                } else if w.nghi {
                    "Chữ khó đọc, cần xem lại".into()
                } else {
                    "Số liệu, cần xác nhận".into()
                }
            }
            _ => String::new(),
        }
    }

    /// Các cách đọc để bấm chọn: (nhãn, chữ).
    pub fn cach_doc(&self) -> Vec<(&'static str, String)> {
        let mut ra: Vec<(&'static str, String)> = vec![];
        if let Some(w) = self.tu_soat() {
            if let Some((t, v)) = &w.doc {
                if t == v {
                    ra.push(("Hai bộ đọc", v.clone()));
                } else {
                    ra.push(("VietOCR", v.clone()));
                    ra.push(("Tesseract", t.clone()));
                }
            }
            if let Some(g) = &w.goi_y {
                ra.push(("Từ điển", g.clone()));
            }
        }
        ra.retain(|r| !r.1.is_empty());
        ra
    }

    /// Chuyển tới mục kế tiếp theo thứ tự trên trang; hết thì quay lại đầu.
    pub fn soat_ke(&mut self) -> bool {
        let ds = self.ds_soat();
        let vt = match self.soat {
            Some(s) => ds.iter().position(|d| *d == s).map(|p| p + 1).unwrap_or(0),
            None => {
                let d = self.trang_dang_xem();
                ds.iter().position(|x| x.0 >= d).unwrap_or(0)
            }
        };
        self.dat_soat(ds.get(vt).or(ds.first()).copied())
    }

    pub fn dat_soat(&mut self, m: Option<(usize, Muc)>) -> bool {
        self.soat = m;
        if let Some((i, h)) = m.and_then(|(i, m)| Some((i, self.hop_muc(i, m)?))) {
            self.hien_hop(i, h);
        }
        m.is_some()
    }

    /// Xác nhận mục đang soát với chữ người dùng chọn hoặc gõ, rồi sang mục kế.
    pub fn xac_nhan(&mut self, chu: &str) {
        let Some((i, m)) = self.soat else { return };
        // Tìm mục kế trước khi danh sách thay đổi
        let ds = self.ds_soat();
        let vt = ds.iter().position(|d| *d == (i, m)).unwrap_or(0);
        let Some(k) = self.trang[i].kq.as_mut() else { return };
        let chu = chu.split_whitespace().collect::<Vec<_>>().join(" ");
        match m {
            Muc::Tu(j) if chu.is_empty() => {
                k.tu.remove(j);
            }
            Muc::Tu(j) => {
                let w = &mut k.tu[j];
                (w.c, w.nghi, w.so_lieu, w.doc, w.goi_y) = (chu, false, false, None, None);
            }
            Muc::CanhBao(j) => {
                let hop = k.canh_bao.remove(j);
                if !chu.is_empty() {
                    let dong = k.tu.iter().map(|w| w.dong + 1).max().unwrap_or(0);
                    k.tu.push(Tu { c: chu, hop, dong, ..Default::default() });
                    k.gan_o();
                }
            }
        }
        self.da_doi = true;
        self.tim.clear();
        let ds = self.ds_soat();
        self.dat_soat(ds.get(vt).or(ds.first()).copied());
    }

    /// Mục cần soát nằm dưới con trỏ.
    pub fn muc_tai(&self, i: usize, x: f32, y: f32) -> Option<Muc> {
        self.ds_soat().into_iter().filter(|m| m.0 == i).map(|m| m.1).find(|m| self.hop_muc(i, *m).is_some_and(|h| trong(h, x, y)))
    }

    pub fn them_tu_dien(&mut self, m: &str) -> Result<()> {
        self.td.them(m);
        self.td.ghi(&self.td_tep).with_context(|| format!("Không ghi được {}", self.td_tep.display()))?;
        // Từ vừa thêm không còn là nghi vấn từ điển
        for w in self.trang.iter_mut().filter_map(|t| t.kq.as_mut()).flat_map(|k| &mut k.tu) {
            if w.goi_y.is_some() && self.td.co(&w.c) {
                w.goi_y = None;
                w.nghi = w.doc.is_some();
            }
        }
        Ok(())
    }

    // ---- Trang ----

    fn tl_mut(&mut self) -> Result<&mut TaiLieu> {
        self.tl.as_mut().context("Chưa mở file nào")
    }

    pub fn ghep(&mut self, ds: &[PathBuf]) -> Result<()> {
        self.nhac.clear();
        let mut nap = vec![];
        for p in ds {
            nap.push(self.nap(p)?);
        }
        self.lam(|s| {
            for t in &nap {
                let n = s.trang.len();
                s.tl_mut()?.chen_trang(t, &[], n)?;
                let m = s.trang_moi(t)?;
                s.trang.extend(m);
            }
            Ok(())
        })?;
        self.nguon.extend(ds.iter().cloned());
        Ok(())
    }

    pub fn tach(&self, ds: &[usize], dich: &Path) -> Result<()> {
        let t = self.tl.as_ref().context("Chưa mở file nào")?;
        let mut m = t.tach(ds)?;
        for (n, &i) in ds.iter().enumerate() {
            if let Some(k) = self.trang[i].kq.as_ref().filter(|_| self.trang[i].ocr) {
                doc_trang::ghi_lop_chu(&mut m, n, k)?;
            }
        }
        let cam: Vec<&Path> = self.nguon.iter().map(PathBuf::as_path).collect();
        m.luu(dich, &cam)
    }

    pub fn xoa(&mut self, ds: &[usize]) -> Result<()> {
        self.lam(|s| {
            s.tl_mut()?.xoa_trang(ds)?;
            let mut n = 0;
            s.trang.retain(|_| {
                n += 1;
                !ds.contains(&(n - 1))
            });
            s.soat = None;
            s.chan_cuon();
            Ok(())
        })
    }

    pub fn xoay(&mut self, ds: &[usize], phan_tu: i32) -> Result<()> {
        self.lam(|s| {
            s.tl_mut()?.xoay_trang(ds, phan_tu)?;
            for &i in ds {
                // Vị trí chữ không còn đúng sau khi xoay: trang quét phải OCR lại
                let (rong, cao) = s.tl.as_ref().unwrap().co_trang(i)?;
                s.cap_ma();
                s.trang[i] = TrangMo::moi(s.ma_moi, rong, cao, None);
            }
            s.soat = None;
            s.chan_cuon();
            Ok(())
        })
    }

    /// Dời các trang đã chọn lên hoặc xuống một vị trí. Trả về vị trí mới của chúng.
    pub fn doi_cho(&mut self, ds: &[usize], xuong: bool) -> Result<Vec<usize>> {
        let mut ds = ds.to_vec();
        ds.sort_unstable();
        let (Some(&dau), Some(&cuoi)) = (ds.first(), ds.last()) else { return Ok(vec![]) };
        if (!xuong && dau == 0) || (xuong && cuoi + 1 >= self.trang.len()) {
            return Ok(ds);
        }
        let toi = if xuong { cuoi + 2 - ds.len() } else { dau - 1 };
        self.lam(|s| {
            s.tl_mut()?.chuyen_trang(&ds, toi)?;
            let lay: Vec<TrangMo> = ds.iter().map(|&i| s.trang[i].clone()).collect();
            for &i in ds.iter().rev() {
                s.trang.remove(i);
            }
            s.trang.splice(toi..toi, lay);
            s.soat = None;
            Ok((toi..toi + ds.len()).collect())
        })
    }

    // ---- Sửa nội dung ----

    /// Hình trang đang có không còn đúng, phải vẽ lại.
    fn hinh_cu(&mut self, i: usize) {
        let ma = self.trang[i].ma;
        self.kho.iter_mut().chain(&mut self.nho).filter(|k| k.ma == ma).for_each(|k| k.cu = true);
    }

    pub(crate) fn doi_trang(&mut self, i: usize) {
        self.hinh_cu(i);
        self.trang[i].can.set(None);
        self.trang[i].an = None;
        if !self.trang[i].ocr {
            self.trang[i].kq = None;
            self.trang[i].co_bang = false;
        }
    }

    /// Bấm vào trang khi đang ở chế độ sửa: trả về chữ hiện tại và hộp để đặt ô nhập.
    pub fn bat_dau_sua(&mut self, i: usize, x: f32, y: f32) -> Result<Option<(String, Hop)>> {
        let t = self.tl.as_ref().context("Chưa mở file nào")?;
        self.doi_kieu = DoiKieu::default();
        match self.che_do {
            CheDo::ThemChu => {
                self.sua = Some((i, DangSua::Them(x, y)));
                let co = self.kieu_them.co;
                return Ok(Some((String::new(), [x, y - co * 0.82, (x + 260.0).min(self.trang[i].rong), y + co * 0.45])));
            }
            CheDo::SuaDong | CheDo::SuaDoan => {}
            _ => return Ok(None),
        }
        let gan = |h: Hop| trong([h[0] - 2.0, h[1] - 2.0, h[2] + 2.0, h[3] + 2.0], x, y);
        let ca_doan = self.che_do == CheDo::SuaDoan;
        let doan = if ca_doan { t.doan_sua(i)? } else { t.dong_sua(i)?.into_iter().map(|d| DoanSua { dong: vec![d] }).collect() };
        if let Some(d) = doan.into_iter().find(|d| gan(d.hop())) {
            let r = (d.chu(), d.hop());
            self.sua = Some((i, DangSua::Chu(d, ca_doan)));
            return Ok(Some(r));
        }
        if let Some(k) = self.trang[i].kq.as_ref().filter(|_| self.trang[i].ocr) {
            if let Some(w) = k.tu.iter().find(|w| gan(w.hop)) {
                if ca_doan {
                    bail!("Trang quét chỉ sửa được từng dòng.");
                }
                let mut ds: Vec<usize> = (0..k.tu.len()).filter(|&j| k.tu[j].dong == w.dong && !k.tu[j].c.is_empty()).collect();
                ds.sort_by(|&a, &b| k.tu[a].hop[0].total_cmp(&k.tu[b].hop[0]));
                let hop = ds.iter().map(|&j| k.tu[j].hop).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap();
                let c = ds.iter().map(|&j| k.tu[j].c.as_str()).collect::<Vec<_>>().join(" ");
                self.sua = Some((i, DangSua::Quet(ds)));
                return Ok(Some((c, hop)));
            }
        } else if self.can_ocr(i) {
            bail!("Trang này là bản quét. Hãy bấm OCR trước rồi mới sửa chữ.");
        }
        Ok(None)
    }

    /// Ghi chữ mới vào chỗ đang sửa. Trả về lời nhắn cho người dùng, nếu có.
    pub fn xong_sua(&mut self, chu: &str) -> Result<Option<String>> {
        let Some((i, s)) = self.sua.take() else { return Ok(None) };
        match s {
            DangSua::Chu(d, ca_doan) => {
                let doi = self.doi_kieu;
                if doi.khong() && d.chu().split_whitespace().eq(chu.split_whitespace()) {
                    return Ok(None);
                }
                let truoc = self.tl.as_ref().unwrap().ve_trang(i, 72.0)?;
                let r = self.lam(|s| {
                    let r = if ca_doan && !chu.trim().is_empty() {
                        s.tl_mut()?.sua_doan_kieu(i, &d, chu, &doi)?
                    } else {
                        let t = s.tl_mut()?;
                        // Xóa cả đoạn: xóa từng dòng, từ dòng có đối tượng nằm sau cùng
                        let mut r = None;
                        if ca_doan {
                            for _ in 0..d.dong.len() {
                                let dang = t.dong_sua(i)?;
                                if let Some(x) = dang.iter().find(|x| d.dong.iter().any(|y| y.chu == x.chu && (y.chan - x.chan).abs() < 0.5)) {
                                    r = Some(t.sua_dong(i, x, "")?);
                                }
                            }
                        } else {
                            r = Some(t.sua_dong_kieu(i, &d.dong[0], chu, &doi)?);
                        }
                        r.context("Không tìm thấy dòng cần xóa")?
                    };
                    s.doi_trang(i);
                    Ok(r)
                })?;
                let mut n = vec![];
                // PDFium ghi lại cả trang: kiểm phần ngoài chỗ sửa có bị đổi hình không
                let sau = self.tl.as_ref().unwrap().ve_trang(i, 72.0)?;
                let h = noi_hop(d.hop(), 6.0);
                let hop = [h[0], h[1], h[0] + (h[2] - h[0]).max(r.rong_moi + 12.0), h[3] + if ca_doan { 1e4 } else { 0.0 }];
                let khac = truoc.enumerate_pixels().zip(sau.pixels()).filter(|((x, y, a), b)| !trong(hop, *x as f32, *y as f32) && a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 90)).count();
                if khac > 40 {
                    n.push("Có chỗ khác trên trang đổi theo, hãy kiểm tra lại; Ctrl+Z để hoàn tác.");
                }
                if r.thay_font {
                    n.push("Font gốc thiếu chữ, đã dùng font gần giống.");
                }
                if !ca_doan && r.rong_moi > r.rong_cu * 1.05 && d.hop()[0] + r.rong_moi > self.trang[i].rong - 20.0 {
                    n.push("Dòng mới dài sát mép trang, hãy kiểm tra lại.");
                }
                Ok((!n.is_empty()).then(|| n.join(" ")))
            }
            DangSua::Them(x, y) => {
                if chu.trim().is_empty() {
                    return Ok(None);
                }
                self.lam(|s| {
                    let k = s.kieu_them;
                    let rong = s.tl_mut()?.them_chu(i, x, y, chu.trim(), &k)?;
                    s.ghi_ocr(i, chu.trim(), [x, y - k.co * 0.82, x + rong, y + k.co * 0.27]);
                    s.doi_trang(i);
                    Ok(None)
                })
            }
            DangSua::Quet(ds) => self.sua_quet(i, ds, chu),
        }
    }

    // ---- Vẽ và tô sáng ----

    /// Hình ứng với việc kéo chuột từ `a` tới `b`. `deu`: đường theo góc chẵn, khung vuông, elip tròn.
    fn hinh_keo(&self, i: usize, a: (f32, f32), b: (f32, f32), deu: bool) -> Hinh {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let hop = |b: (f32, f32)| [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        let hop_deu = || {
            let c = dx.abs().max(dy.abs());
            hop(if deu { (a.0 + c.copysign(dx), a.1 + c.copysign(dy)) } else { b })
        };
        let cuoi = || {
            if !deu {
                return b;
            }
            let goc = (dy.atan2(dx) / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
            let l = dx.hypot(dy);
            (a.0 + l * goc.cos(), a.1 + l * goc.sin())
        };
        match self.che_do {
            CheDo::Ve(But::Duong) => Hinh::Duong(a, cuoi()),
            CheDo::Ve(But::MuiTen) => Hinh::MuiTen(a, cuoi()),
            CheDo::Ve(But::Khung) => Hinh::Khung(hop_deu()),
            CheDo::Ve(But::Elip) => Hinh::Elip(hop_deu()),
            _ => Hinh::To(self.vung_to(i, hop(b))),
        }
    }

    /// Chỗ sẽ tô khi kéo khung `h`: ôm sát các từ bị khung chạm vào; không có chữ thì tô cả khung.
    fn vung_to(&self, i: usize, h: Hop) -> Vec<Hop> {
        let t = &self.trang[i];
        let mut ra: Vec<(usize, Hop)> = vec![];
        for w in t.kq.as_ref().or(t.an.as_ref()).map_or(&[][..], |k| &k.tu) {
            let (giua, cao) = ((w.hop[1] + w.hop[3]) / 2.0, w.hop[3] - w.hop[1]);
            // Kéo ngang qua một dòng gần như không có chiều cao: chạm vào chữ là được. Khung cao thì phải lấn hẳn vào
            // dòng, để không tô nhầm dòng kề bên
            let cao = if h[3] - h[1] < cao * 0.8 { cao * 0.6 } else { cao * 0.25 };
            if w.c.is_empty() || h[0] > w.hop[2] || h[2] < w.hop[0] || h[1] > giua + cao || h[3] < giua - cao {
                continue;
            }
            match ra.last_mut() {
                // Từ liền sau trên cùng dòng: nối thành một dải
                Some((d, v)) if *d == w.dong && w.hop[0] >= v[0] && w.hop[0] - v[2] < (w.hop[3] - w.hop[1]) * 1.5 => *v = [v[0], v[1].min(w.hop[1]), w.hop[2].max(v[2]), v[3].max(w.hop[3])],
                _ => ra.push((w.dong, w.hop)),
            }
        }
        if ra.is_empty() { vec![h] } else { ra.into_iter().map(|r| noi_hop(r.1, 0.8)).collect() }
    }

    /// Đặt bút xuống trang.
    pub fn bat_ve(&mut self, i: usize, x: f32, y: f32) -> Result<()> {
        if self.che_do == CheDo::To {
            self.nap_chu(i)?;
        }
        let p = (x, y);
        let hinh = if self.che_do == CheDo::Ve(But::TuDo) { Hinh::But(vec![p]) } else { self.hinh_keo(i, p, p, false) };
        self.net = Some((i, p, NetVe { hinh, mau: if self.che_do == CheDo::To { self.mau_to } else { self.mau_ve }, day: self.day_ve }));
        Ok(())
    }

    /// Điểm (x, y) của khung nhìn thành tọa độ trên trang `i`, kéo ra ngoài thì lấy ở mép trang.
    pub fn diem_trong(&self, i: usize, x: i32, y: i32) -> (f32, f32) {
        let k = self.khung(i);
        let (x, y) = self.tu_xem(i, ((x + self.cx - k.0) as f32 / self.zoom, (y + self.cy - k.1) as f32 / self.zoom));
        (x.clamp(0.0, self.trang[i].rong), y.clamp(0.0, self.trang[i].cao))
    }

    pub fn dang_ve(&self) -> bool {
        self.net.is_some()
    }

    /// Kéo tới điểm (x, y) của khung nhìn.
    pub fn keo_ve(&mut self, x: i32, y: i32, deu: bool) {
        let Some((i, dau, mut n)) = self.net.take() else { return };
        let (x, y) = self.diem_trong(i, x, y);
        if let Hinh::But(p) = &mut n.hinh {
            if p.last().is_none_or(|c| (c.0 - x).hypot(c.1 - y) > 0.4) {
                p.push((x, y));
            }
        } else {
            n.hinh = self.hinh_keo(i, dau, (x, y), deu);
        }
        self.net = Some((i, dau, n));
    }

    pub fn bo_ve(&mut self) {
        self.net = None;
    }

    /// Nhấc bút: ghi nét vào trang. Trả về false nếu nét quá nhỏ nên bỏ qua.
    pub fn xong_ve(&mut self) -> Result<bool> {
        let Some((i, _, n)) = self.net.take() else { return Ok(false) };
        // Bấm một cái khi tô sáng thì tô đúng từ đó; bấm chỗ trống thì hình không có cỡ nên bị bỏ
        if n.qua_nho() {
            return Ok(false);
        }
        self.so_net += 1;
        let (ma, so) = (self.trang[i].ma, self.so_net);
        // Luồng nền không được dùng hình của trang trước khi vẽ
        self.nen.doi(None);
        let r = self.tl_mut().and_then(|t| t.them_net(i, &n, so));
        self.doi_ban();
        r?;
        self.hoan_tac.push(Luu { d: vec![], trang: vec![], net: Some((ma, so)) });
        self.bo_buoc_cu();
        self.hinh_cu(i);
        self.net_cho.push((ma, n));
        self.da_doi = true;
        Ok(true)
    }

    /// Tẩy nét vẽ của app nằm dưới con trỏ. Trả về true nếu có nét bị tẩy.
    pub fn tay(&mut self, i: usize, x: f32, y: f32) -> Result<bool> {
        let gan = (6.0 / self.zoom).max(1.5);
        let Some(k) = self.tl.as_ref().context("Chưa mở file nào")?.net_tai(i, x, y, gan)? else { return Ok(false) };
        self.lam(|s| {
            s.tl_mut()?.tay_net(i, k)?;
            s.net_cho.clear();
            s.hinh_cu(i);
            Ok(true)
        })
    }

    /// Thêm chữ vào kết quả OCR của trang quét, để tìm và xuất vẫn thấy.
    fn ghi_ocr(&mut self, i: usize, chu: &str, hop: Hop) {
        if !self.trang[i].ocr {
            return;
        }
        let Some(k) = self.trang[i].kq.as_mut() else { return };
        let dong = k.tu.iter().map(|w| w.dong + 1).max().unwrap_or(0);
        let n = chu.chars().count().max(1) as f32;
        let mut vt = 0;
        for w in chu.split_whitespace() {
            let l = w.chars().count();
            let x = |c: usize| hop[0] + (hop[2] - hop[0]) * c as f32 / n;
            k.tu.push(Tu { c: w.into(), hop: [x(vt), hop[1], x(vt + l), hop[3]], dong, ..Default::default() });
            vt += l + 1;
        }
        k.gan_o();
    }

    /// Màu nền phổ biến nhất quanh một vùng.
    fn mau_nen(&self, i: usize, h: Hop) -> Result<[u8; 3]> {
        const D: f32 = 100.0;
        let a = self.tl.as_ref().context("Chưa mở file nào")?.ve_trang(i, D)?;
        let v = noi_hop(h, 3.0).map(|v| (v * D / 72.0) as i32);
        let mut m: Vec<[u8; 3]> = vec![];
        for y in v[1].max(0)..v[3].min(a.height() as i32) {
            for x in v[0].max(0)..v[2].min(a.width() as i32) {
                m.push(a.get_pixel(x as u32, y as u32).0);
            }
        }
        if m.is_empty() {
            return Ok([255, 255, 255]);
        }
        // Nền sáng hơn mực: lấy trung vị của nửa sáng
        m.sort_unstable_by_key(|p| p.iter().map(|v| *v as u32).sum::<u32>());
        Ok(m[m.len() * 3 / 4])
    }

    /// Trả về true nếu còn chữ chỉ bị che một phần.
    pub fn che(&mut self, i: usize, h: Hop) -> Result<bool> {
        let nen = self.mau_nen(i, h)?;
        self.lam(|s| {
            let con = s.tl_mut()?.che_vung(i, h, nen)?;
            if let Some(k) = s.trang[i].kq.as_mut() {
                k.tu.retain(|w| !trong(h, (w.hop[0] + w.hop[2]) / 2.0, (w.hop[1] + w.hop[3]) / 2.0));
            }
            s.soat = None;
            s.doi_trang(i);
            Ok(con)
        })
    }

    /// Xóa hẳn mọi thứ trong vùng: điểm ảnh, chữ, chữ OCR. Trang trở thành ảnh, chữ ngoài vùng vẫn tìm được.
    /// Trả về chữ vừa xóa mà vẫn còn ở chỗ khác trong tài liệu, kèm số chỗ.
    pub fn xoa_vung(&mut self, i: usize, h: Hop) -> Result<Vec<(String, usize)>> {
        let mut mat: Vec<String> = vec![];
        self.lam(|s| {
            let t = s.tl.as_ref().unwrap();
            let kq = if s.trang[i].ocr {
                s.trang[i].kq.clone()
            } else if doc_trang::can_ocr(t, i)? {
                None
            } else {
                // Trang chữ thật sắp thành ảnh: giữ lại chữ và bảng dưới dạng kết quả đã đọc
                let mut k = doc_trang::lay_chu(t, i, &s.td)?;
                doc_trang::them_bang(t, i, &mut k)?;
                k.tu.iter_mut().for_each(|w| (w.so_lieu, w.goi_y) = (false, None));
                Some(k)
            };
            let m = t.xoa_vung(i, h)?;
            s.tl = Some(m);
            let kq = kq.map(|mut k| {
                mat = k.tu.iter().filter(|w| cham(h, w.hop)).map(|w| w.c.clone()).collect();
                k.tu.retain(|w| !cham(h, w.hop));
                k.canh_bao.retain(|c| !cham(h, *c));
                k
            });
            // Mã mới: kết quả OCR đang chạy dở của trang cũ không được đưa chữ đã xóa trở lại
            s.cap_ma();
            s.trang[i] = TrangMo::moi(s.ma_moi, s.trang[i].rong, s.trang[i].cao, kq);
            s.soat = None;
            Ok(())
        })?;
        // Cả cụm vừa xóa, và từng mã số trong đó: từ thường lặp lại khắp nơi nên không báo
        let mut hoi: Vec<String> = mat.iter().map(|c| c.trim_matches(|c: char| !c.is_alphanumeric()).to_string()).filter(|c| c.chars().count() >= 4 && c.chars().any(|c| c.is_ascii_digit())).collect();
        if mat.len() > 1 {
            hoi.push(mat.join(" "));
        }
        hoi.sort();
        hoi.dedup();
        for k in 0..self.trang.len() {
            self.nap_chu(k)?;
        }
        let dem = |c: &str| Kim::moi(c).map_or(0, |kim| self.trang.iter().filter_map(|t| t.kq.as_ref()).map(|k| kim.tim(k.tu.iter().map(|w| w.c.as_str())).len()).sum());
        Ok(hoi.into_iter().map(|c| (dem(&c), c)).filter(|c| c.0 > 0).map(|(n, c)| (c, n)).collect())
    }

    pub fn them_anh(&mut self, i: usize, p: &Path, mut h: Hop) -> Result<()> {
        let a = mo_anh(p)?;
        // Giữ đúng tỉ lệ ảnh trong khung đã kéo
        let (w, c) = (h[2] - h[0], h[3] - h[1]);
        let k = (w / a.width() as f32).min(c / a.height() as f32);
        h = [h[0], h[1], h[0] + a.width() as f32 * k, h[1] + a.height() as f32 * k];
        self.lam(|s| {
            s.tl_mut()?.them_anh(i, &a, h)?;
            s.doi_trang(i);
            Ok(())
        })
    }

    pub fn trich_lo(&mut self) -> Result<qc::ThongTinLo> {
        Ok(qc::trich_lo(&self.noi_dung()?))
    }

    pub fn kiem_gioi_han(&mut self) -> Result<Vec<qc::DongKiem>> {
        Ok(qc::kiem_gioi_han(&self.noi_dung()?))
    }
}

pub fn trong(h: Hop, x: f32, y: f32) -> bool {
    x >= h[0] && x <= h[2] && y >= h[1] && y <= h[3]
}
/// Từ có phần đáng kể nằm trong vùng. Lấn nhẹ theo chiều đứng là dòng kề bên, không tính.
fn cham(v: Hop, w: Hop) -> bool {
    let phu = |a: usize| w[a + 2].min(v[a + 2]) - w[a].max(v[a]);
    phu(0) > 0.3 && phu(1) > (w[3] - w[1]) * 0.15
}
fn noi_hop(h: Hop, n: f32) -> Hop {
    [h[0] - n, h[1] - n, h[2] + n, h[3] + n]
}
fn noi_ra(h: [i32; 4], n: i32) -> [i32; 4] {
    [h[0] - n, h[1] - n, h[2] + n, h[3] + n]
}

/// Dán hình trang vào ảnh `a` cỡ w x h, tại khung (x, y, rộng, cao). Hình khác cỡ khung thì kéo giãn, chỉ để xem tạm.
fn dan(a: &mut [u8], w: i32, h: i32, k: &AnhTrang, (x0, y0, rong, cao): (i32, i32, i32, i32)) {
    let (a0, a1) = (x0.max(0), (x0 + rong).min(w));
    if a1 <= a0 || k.d.is_empty() {
        return;
    }
    let (kw, kh) = (k.w as usize, k.h as i64);
    let khop = (k.w as i32, k.h as i32) == (rong, cao);
    let cot: Vec<usize> = if khop { vec![] } else { (a0..a1).map(|x| ((x - x0) as i64 * k.w as i64 / rong as i64) as usize * 4).collect() };
    for y in y0.max(0)..(y0 + cao).min(h) {
        let hang = ((y - y0) as i64 * kh / cao as i64) as usize * kw * 4;
        let ra = &mut a[((y * w + a0) * 4) as usize..((y * w + a1) * 4) as usize];
        if khop {
            let n = hang + (a0 - x0) as usize * 4;
            ra.copy_from_slice(&k.d[n..n + ra.len()]);
        } else {
            for (p, c) in ra.chunks_exact_mut(4).zip(&cot) {
                p.copy_from_slice(&k.d[hang + c..hang + c + 4]);
            }
        }
    }
}

/// Vùng điểm ảnh BGRA để vẽ đè.
struct Buc<'a> {
    a: &'a mut [u8],
    w: i32,
    h: i32,
}

impl Buc<'_> {
    /// Nhân màu lên nền, chữ đen vẫn đen.
    fn nhuom(&mut self, h: [i32; 4], m: [u32; 3]) {
        for y in h[1].max(0)..h[3].min(self.h) {
            for x in h[0].max(0)..h[2].min(self.w) {
                let p = ((y * self.w + x) * 4) as usize;
                for (k, v) in m.iter().enumerate() {
                    self.a[p + k] = (self.a[p + k] as u32 * v / 255) as u8;
                }
            }
        }
    }
    fn vien(&mut self, h: [i32; 4], m: [u8; 3], day: i32) {
        for y in h[1].max(0)..h[3].min(self.h) {
            for x in h[0].max(0)..h[2].min(self.w) {
                if x - h[0] < day || h[2] - x <= day || y - h[1] < day || h[3] - y <= day {
                    let p = ((y * self.w + x) * 4) as usize;
                    self.a[p..p + 3].copy_from_slice(&m);
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod kiem {
    use super::*;
    use std::sync::OnceLock;

    /// Dùng chung cho mọi bài thử: mở thư viện hai lần thì có hai khóa, và PDFium bị gọi cùng lúc từ hai luồng.
    pub(crate) fn pdf() -> Pdf {
        static P: OnceLock<Pdf> = OnceLock::new();
        P.get_or_init(|| Pdf::mo(&qcf_ocr::CongCu::tim().pdfium).unwrap()).clone()
    }
    fn thu_muc(ten: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("qcf_app_{}_{ten}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    /// Một file có hai trang chữ thật và một ảnh quét giả.
    fn mo_mau(ten: &str) -> (Loi, PathBuf) {
        let d = thu_muc(ten);
        let mut t = pdf().moi();
        let a = RgbImage::from_pixel(595, 842, image::Rgb([255, 255, 255]));
        for k in 0..2 {
            t.them_trang_anh(&a, 72.0).unwrap();
            for (n, s) in ["Kết quả kiểm nghiệm lô nguyên liệu", "Độ ẩm 0,9 đạt yêu cầu"].iter().enumerate() {
                t.them_chu(k, 72.0, 100.0 + 20.0 * n as f32, &format!("{s} {k}"), &Kieu::default()).unwrap();
            }
        }
        let p = d.join("Tài liệu mẫu.pdf");
        // Ảnh nền trắng phủ cả trang làm trang bị coi là bản quét, nên che bằng cách chỉ giữ chữ
        t.luu(&p, &[]).unwrap();
        let mut l = Loi::moi(pdf(), d.join("tu_dien.txt"), || {});
        l.mo(&p).unwrap();
        (l, p)
    }
    fn kq(ds: &[(&str, bool)]) -> KetQuaTrang {
        let mut k = KetQuaTrang::default();
        for (n, &(c, nghi)) in ds.iter().enumerate() {
            let x = 72.0 + n as f32 * 60.0;
            k.tu.push(Tu { c: c.into(), hop: [x, 90.0, x + 50.0, 103.0], nghi, doc: nghi.then(|| ("thai".into(), "thái".into())), ..Default::default() });
        }
        k.canh_bao.push([72.0, 200.0, 100.0, 215.0]);
        k
    }

    #[test]
    fn giu_tu_dien_cua_ban_ten_cu() {
        let d = thu_muc("ten_cu");
        let (hs, canh) = (d.join("hs"), d.join("app"));
        let ghi = |p: PathBuf, s: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        ghi(hs.join("QCFineReaderPDF/tu_dien.txt"), "Centrient");
        ghi(canh.join("tu_dien.txt"), "bản cũ hơn");
        let p = noi_tu_dien(Some(hs.clone()), &canh);
        assert_eq!((p.clone(), std::fs::read_to_string(&p).unwrap().as_str()), (hs.join("QCReaderPDF/tu_dien.txt"), "Centrient"));
        // Từ điển mới đã có thì không bị bản cũ ghi đè; bản cũ vẫn còn nguyên
        ghi(p.clone(), "đã sửa");
        assert_eq!(std::fs::read_to_string(noi_tu_dien(Some(hs.clone()), &canh)).unwrap(), "đã sửa");
        assert!(hs.join("QCFineReaderPDF/tu_dien.txt").exists());
        assert_eq!(noi_tu_dien(None, &canh), canh.join("tu_dien.txt"));
    }

    #[test]
    fn xoa_vung_bo_ca_ket_qua_ocr() {
        let (mut l, p) = mo_mau("xoavung");
        let ma = l.trang[1].ma;
        l.nhan_kq(ma, kq(&[("Mã", false), ("BIMAT7,", false)]));
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, kq(&[("Lương", false), ("BIMAT7", true), ("tháng", false)]));
        // Từ thứ hai ở x 132 đến 182; vùng chỉ chạm một phần từ
        let con = l.xoa_vung(0, [150.0, 85.0, 181.0, 108.0]).unwrap();
        assert_eq!(con, [("BIMAT7".to_string(), 1)], "phải báo trang khác còn chữ này");
        let c = |l: &Loi| l.trang[0].kq.as_ref().unwrap().tu.iter().map(|w| w.c.clone()).collect::<Vec<_>>();
        assert_eq!(c(&l), ["Lương", "tháng"]);
        // OCR đang chạy dở trả kết quả của trang cũ: phải bỏ qua
        l.nhan_kq(ma, kq(&[("BIMAT", false)]));
        assert_eq!(c(&l), ["Lương", "tháng"]);
        let q = p.with_file_name("Đã xóa.pdf");
        l.luu(&q).unwrap();
        let mut m = Loi::moi(pdf(), p.with_file_name("tu_dien.txt"), || {});
        m.mo(&q).unwrap();
        assert_eq!(c(&m), ["Lương", "tháng"]);
        assert_eq!((m.tim("bimat").unwrap().1, m.tim("luong").unwrap().1), (1, 1));
        assert!(l.hoan_tac().unwrap());
        assert_eq!(c(&l).len(), 3);
    }

    #[test]
    fn so_voi_file_khac() {
        let (mut l, p) = mo_mau("sosanh");
        for (i, s) in [(0, "0,9"), (1, "đạt")] {
            let ma = l.trang[i].ma;
            l.nhan_kq(ma, kq(&[("Độ", false), ("ẩm", false), (s, false)]));
        }
        let q = p.with_file_name("Bản hai.pdf");
        l.luu(&q).unwrap();
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, kq(&[("Độ", false), ("ẩm", false), ("0,8", false)]));
        let (a, b) = l.hai_ben(&q).unwrap();
        let k = qcf_export::so_sanh::so_sanh(&a, &b, &|| false, &|_, _| {}).unwrap();
        assert_eq!(k.muc.iter().map(|m| (m.chu_a.as_str(), m.chu_b.as_str())).collect::<Vec<_>>(), [("0,8", "0,9")]);
        // File gốc chưa OCR: so theo hình
        let (_, b) = l.hai_ben(&p).unwrap();
        assert_eq!(b.chua_ocr(), 2);
    }

    #[test]
    fn soat_het_bang_phim_roi_luu_tim_duoc() {
        let (mut l, p) = mo_mau("soat");
        assert!(l.can_ocr(0));
        assert!(l.noi_dung().unwrap_err().to_string().contains("OCR"));
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, kq(&[("Chế", false), ("thái", true), ("nghỉ", false)]));
        assert_eq!((l.ds_soat().len(), l.so_soat()), (2, 2));
        assert!(l.soat_ke());
        assert_eq!(l.cach_doc(), [("VietOCR", "thái".to_string()), ("Tesseract", "thai".into())]);
        l.xac_nhan("thai sản");
        assert_eq!(l.soat, Some((0, Muc::CanhBao(0))));
        l.xac_nhan("");
        assert!(l.ds_soat().is_empty() && l.soat.is_none());
        let q = p.with_file_name("Đã đọc.pdf");
        l.luu(&q).unwrap();
        assert!(l.luu(&p).is_err(), "không được ghi đè file gốc");
        // Mở lại bằng PDFium: tìm được từ có dấu
        let t = pdf().mo_tep(&q).unwrap();
        let c: Vec<String> = t.dong_tu(0).unwrap().into_iter().flatten().map(|w| w.c).collect();
        assert!(c.contains(&"sản".to_string()) && c.contains(&"nghỉ".to_string()), "{c:?}");
    }

    #[test]
    fn mo_lai_file_da_luu_con_nguyen_ket_qua() {
        let (mut l, p) = mo_mau("molai");
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, kq(&[("Chế", false), ("thái", true), ("nghỉ", false)]));
        l.trang[0].kq.as_mut().unwrap().tu[2].so_lieu = true;
        let truoc = l.ds_soat();
        assert_eq!(truoc.len(), 3);
        let (q, r) = (p.with_file_name("lan1.pdf"), p.with_file_name("lan2.pdf"));
        l.luu(&q).unwrap();
        l.mo(&q).unwrap();
        // Trang đã OCR: tìm được chữ, còn đủ chỗ cần soát; trang kia vẫn là bản quét
        assert!(l.trang[0].ocr && !l.can_ocr(0) && l.can_ocr(1));
        assert_eq!(l.ds_soat(), truoc);
        assert_eq!(l.tim("chế thái").unwrap(), (1, 1));
        // Soát tiếp rồi lưu: lần mở sau thấy chữ đã sửa, không thấy chữ cũ
        assert!(l.soat_ke());
        l.xac_nhan("thai");
        l.luu(&r).unwrap();
        l.mo(&r).unwrap();
        assert_eq!((l.ds_soat().len(), l.tim("chế thai").unwrap(), l.tim("thái").unwrap()), (2, (1, 1), (0, 0)));
        // File do bản app cũ lưu chỉ có lớp chữ ẩn: tìm được nhưng vẫn phải OCR
        let mut t = pdf().mo_tep(&p).unwrap();
        t.dat_lop_chu(0, &doc_trang::lop_chu(&kq(&[("chữ", false), ("cũ", false)])), b"").unwrap();
        let cu = p.with_file_name("cu.pdf");
        t.luu(&cu, &[]).unwrap();
        l.mo(&cu).unwrap();
        assert!(l.can_ocr(0) && l.tim("chữ cũ").unwrap() == (1, 1));
        l.mo(&r).unwrap();
        // Xoay nửa vòng: cỡ trang giữ nguyên nhưng vị trí chữ cũ đã sai, phải OCR lại
        l.xoay(&[0], 2).unwrap();
        l.luu(&q.with_file_name("xoay.pdf")).unwrap();
        l.mo(&q.with_file_name("xoay.pdf")).unwrap();
        assert!(!l.trang[0].ocr && l.can_ocr(0));
    }

    #[test]
    fn trang_va_hoan_tac() {
        let (mut l, p) = mo_mau("trang");
        let goc = std::fs::read(&p).unwrap();
        let (a, b) = (l.trang[0].ma, l.trang[1].ma);
        l.nhan_kq(b, kq(&[("hai", false)]));
        assert_eq!(l.doi_cho(&[0], true).unwrap(), [1]);
        assert_eq!((l.trang[0].ma, l.trang[1].ma, l.trang[0].ocr), (b, a, true));
        assert_eq!(l.doi_cho(&[1], true).unwrap(), [1], "trang cuối không xuống được nữa");
        l.ghep(&[p.clone()]).unwrap();
        assert_eq!(l.trang.len(), 4);
        l.xoa(&[1, 2]).unwrap();
        assert_eq!((l.trang.len(), l.trang[0].ma), (2, b));
        l.xoay(&[1], 1).unwrap();
        assert_eq!(l.trang[1].rong.round(), 842.0);
        for _ in 0..4 {
            assert!(l.hoan_tac().unwrap());
        }
        assert!(!l.hoan_tac().unwrap());
        assert_eq!((l.trang[0].ma, l.trang.len()), (a, 2));
        assert!(l.xoa(&[0, 1]).is_err());
        assert!(!l.co_hoan_tac(), "thao tác lỗi không để lại bước hoàn tác");
        assert_eq!(std::fs::read(&p).unwrap(), goc);
    }

    #[test]
    fn sua_dong_that_va_dong_quet() {
        let (mut l, _) = mo_mau("sua");
        l.che_do = CheDo::SuaDong;
        let (c, h) = l.bat_dau_sua(0, 80.0, 97.0).unwrap().unwrap();
        assert_eq!(c, "Kết quả kiểm nghiệm lô nguyên liệu 0");
        l.xong_sua("Đã sửa").unwrap();
        let (c, _) = l.bat_dau_sua(0, h[0] + 5.0, 97.0).unwrap().unwrap();
        assert_eq!(c, "Đã sửa");
        l.sua = None;
        // Trang quét đã OCR: sửa cả dòng, chữ cũ không còn trong kết quả
        let ma = l.trang[1].ma;
        let mut k = kq(&[("Số", false), ("lô:", false), ("A1", false)]);
        for w in &mut k.tu {
            w.hop[1] += 300.0;
            w.hop[3] += 300.0;
        }
        l.nhan_kq(ma, k);
        let (c, _) = l.bat_dau_sua(1, 80.0, 395.0).unwrap().unwrap();
        assert_eq!(c, "Số lô: A1");
        assert!(l.xong_sua("Số lô: B2").unwrap().is_some());
        let ds: Vec<&str> = l.trang[1].kq.as_ref().unwrap().tu.iter().map(|w| w.c.as_str()).collect();
        assert_eq!(ds, ["Số", "lô:", "B2"]);
        assert_eq!(l.tim("lô: b2").unwrap(), (1, 1));
        assert_eq!(l.tim("a1").unwrap(), (0, 0));
        l.che(1, [60.0, 380.0, 400.0, 410.0]).unwrap();
        assert_eq!(l.tim("b2").unwrap(), (0, 0));
    }

    #[test]
    fn mo_du_trang_tiff() {
        let d = thu_muc("tiff");
        let p = d.join("Ba trang.tif");
        std::fs::write(&p, include_bytes!("../../qcf-image/tests/ba_trang_g4.tif")).unwrap();
        let mut l = Loi::moi(pdf(), d.join("tu_dien.txt"), || {});
        l.mo(&p).unwrap();
        assert_eq!(l.trang.len(), 3);
        let den = |l: &Loi, i: usize| {
            let a = l.tl.as_ref().unwrap().ve_trang(i, 72.0).unwrap();
            (0..3).find(|&k| a.get_pixel((10 + k * 20) * a.width() / 64, 10 * a.height() / 40)[0] < 100)
        };
        assert_eq!((0..3).map(|i| den(&l, i)).collect::<Vec<_>>(), [Some(0), Some(1), Some(2)]);
        l.ghep(&[p.clone()]).unwrap();
        assert_eq!((l.trang.len(), den(&l, 5)), (6, Some(2)));
        assert!(l.lay_nhac().is_empty());
        // Trang cuối trỏ ra ngoài file: mở phần còn lại và nói rõ trang bị thiếu
        let mut t = std::fs::read(&p).unwrap();
        let vt = |t: &[u8], o: usize| u32::from_le_bytes(t[o..o + 4].try_into().unwrap()) as usize;
        let sau = |t: &[u8], i: usize| i + 2 + u16::from_le_bytes([t[i], t[i + 1]]) as usize * 12;
        let hai = vt(&t, sau(&t, vt(&t, 4)));
        let o = sau(&t, hai);
        t[o..o + 4].copy_from_slice(&9_000_000u32.to_le_bytes());
        let q = d.join("Hỏng một trang.tif");
        std::fs::write(&q, t).unwrap();
        l.mo(&q).unwrap();
        assert_eq!(l.trang.len(), 2);
        let n = l.lay_nhac();
        assert!(n.len() == 1 && n[0].contains("Hỏng một trang.tif") && n[0].contains("trang 3"), "{n:?}");
        assert!(l.lay_nhac().is_empty());
    }

    #[test]
    fn trang_quet_nguoc_duoc_xoay_theo_ket_qua_ocr() {
        let (mut l, p) = mo_mau("xoayocr");
        let (a, b) = (l.trang[0].ma, l.trang[1].ma);
        l.che_do = CheDo::SuaDong;
        let mut k = kq(&[("Chế", false), ("thái", true)]);
        k.xoay = 1;
        assert_eq!(l.nhan_kq(a, k), Some(0));
        assert_eq!((l.trang[0].rong.round(), l.trang[0].cao.round(), l.trang[0].ocr), (842.0, 595.0, true));
        assert_ne!(l.trang[0].ma, a, "ảnh trang cũ còn nhớ theo mã phải bị bỏ");
        assert_eq!(l.nhan_kq(b, kq(&[("nghỉ", false)])), None);
        assert_eq!(l.trang[1].ma, b);
        // Lưu rồi mở lại: vẫn đúng chiều và còn kết quả
        let q = p.with_file_name("Đã xoay.pdf");
        l.luu(&q).unwrap();
        l.mo(&q).unwrap();
        assert!(l.trang[0].ocr && l.trang[0].rong > l.trang[0].cao);
        assert_eq!((l.tl.as_ref().unwrap().goc_xoay(0).unwrap(), l.tim("chế thái").unwrap()), (1, (1, 1)));
    }

    fn khoa_file(p: &Path, q: &Path, mk: &str) {
        use lopdf::{Document, EncryptionState, EncryptionVersion, Object, Permissions};
        let mut d = Document::load(p).unwrap();
        let id = Object::string_literal("0123456789abcdef");
        d.trailer.set("ID", vec![id.clone(), id]);
        let e = EncryptionState::try_from(EncryptionVersion::V2 { document: &d, owner_password: "chu", user_password: mk, key_length: 128, permissions: Permissions::all() }).unwrap();
        d.encrypt(&e).unwrap();
        d.save(q).unwrap();
    }

    #[test]
    fn file_co_mat_khau_hoi_mot_lan_roi_nho() {
        let (mut l, p) = mo_mau("matkhau");
        let q = p.with_file_name("Bảng lương.pdf");
        khoa_file(&p, &q, "bi mat");
        let hoi = |r: Result<()>| r.unwrap_err().downcast_ref::<CanMatKhau>().map(|c| (c.tep.clone(), c.sai));
        assert_eq!(hoi(l.ghep(&[p.clone(), q.clone()])), Some((q.clone(), false)));
        assert_eq!(l.trang.len(), 2, "chưa có mật khẩu thì không ghép dở dang");
        l.dat_mat_khau(&q, "sai");
        assert_eq!(hoi(l.mo(&q)), Some((q.clone(), true)));
        l.dat_mat_khau(&q, "bi mat");
        l.ghep(&[q.clone()]).unwrap();
        assert_eq!(l.trang.len(), 4);
        assert!(l.hai_ben(&q).is_ok());
        l.mo(&q).unwrap();
        assert!(!l.da_doi);
        assert!(l.lay_nhac().is_empty());
        // Bản lưu mở được không cần mật khẩu; file gốc còn nguyên khóa và không bị ghi đè
        let r = q.with_file_name("mới.pdf");
        l.luu(&r).unwrap();
        assert!(l.luu(&q).is_err());
        assert_eq!(pdf().mo_tep(&r).unwrap().so_trang(), 2);
        assert!(pdf().mo_tep(&q).is_err());
        l.quen_mat_khau(&q);
        assert_eq!(hoi(l.mo(&q)), Some((q.clone(), false)));
        assert_eq!(l.nguon, [r.with_file_name("Bảng lương.pdf")], "không mở được thì file đang mở còn nguyên");
    }

    #[test]
    fn file_hong_duoc_cuu_va_noi_ro() {
        let (mut l, p) = mo_mau("hong");
        let d = std::fs::read(&p).unwrap();
        let vt = d.windows(9).rposition(|w| w == b"startxref").unwrap();
        let q = p.with_file_name("Tải dở.pdf");
        std::fs::write(&q, &d[..vt - 60]).unwrap();
        l.mo(&q).unwrap();
        assert_eq!(l.trang.len(), 2);
        // Lệnh kiểm chủ động: file lành thì nói là lành và không đòi lưu
        l.mo_va_kiem(&p).unwrap();
        assert!(!l.da_doi && l.lay_nhac().is_empty());
        // Mất cả cây trang
        let mut h = d.clone();
        let k = h.windows(5).position(|w| w == b"/Kids").unwrap();
        h[k..k + 5].fill(b'?');
        std::fs::write(&q, &h).unwrap();
        l.mo_va_kiem(&q).unwrap();
        let n = l.lay_nhac();
        assert!(l.da_doi && l.trang.len() == 2, "phải nhắc lưu bản đã cứu");
        assert!(n.len() == 1 && n[0].contains("Tải dở.pdf") && n[0].contains("2 trang") && n[0].contains("thứ tự"), "{n:?}");
        assert_eq!(std::fs::read(&q).unwrap(), h);
    }

    #[test]
    fn xoay_cach_xem_khong_doi_file() {
        let (mut l, _) = mo_mau("xoay_xem");
        let co = (l.trang[0].rong, l.trang[0].cao);
        let hop = [50.0, 80.0, 200.0, 100.0];
        for k in 1..=4u8 {
            l.xoay_hien(1);
            assert_eq!(l.xoay_xem, k % 4);
            let f = l.khung(0);
            assert_eq!(f.2 > f.3, k % 2 == 1);
            let m = l.hop_man(0, hop);
            assert!(m[0] < m[2] && m[1] < m[3]);
            // Từ màn hình về trang phải ra đúng chỗ cũ
            let (_, x, y) = l.diem((m[0] + m[2]) / 2, (m[1] + m[3]) / 2).unwrap();
            assert!((x - 125.0).abs() < 2.0 && (y - 90.0).abs() < 2.0, "xoay {k}: {x} {y}");
        }
        l.xoay_hien(-1);
        assert_eq!(l.xoay_xem, 3);
        assert_eq!((l.trang[0].rong, l.trang[0].cao), co);
        assert!(!l.da_doi);
    }

    #[test]
    fn hinh_xoay_dung_chieu() {
        // Ảnh 2 x 3: ô (x, y) mang số y * 2 + x
        let d: Vec<u8> = (0..6u8).flat_map(|v| [v; 4]).collect();
        let so = |d: Vec<u8>| d.chunks(4).map(|c| c[0]).collect::<Vec<_>>();
        assert_eq!(so(crate::nen::xoay_anh(d.clone(), 2, 3, 1)), [4, 2, 0, 5, 3, 1]);
        assert_eq!(so(crate::nen::xoay_anh(d.clone(), 2, 3, 2)), [5, 4, 3, 2, 1, 0]);
        assert_eq!(so(crate::nen::xoay_anh(d, 2, 3, 3)), [1, 3, 5, 0, 2, 4]);
    }

    #[test]
    fn hai_tab_khong_trung_ma_trang() {
        let (mut a, _) = mo_mau("tab_a");
        a.day_ve = 5.0;
        let p = a.nguon[0].clone();
        let mut b = a.tab_moi(|| {});
        b.mo(&p).unwrap();
        assert_eq!(b.day_ve, 5.0);
        assert!(a.trang.iter().all(|x| b.trang.iter().all(|y| x.ma != y.ma)));
    }

    #[test]
    fn toan_van_ghi_ro_trang_chua_ocr() {
        let (mut l, _) = mo_mau("toan_van");
        let s = l.toan_van().unwrap();
        assert_eq!(s.matches("──── Trang").count(), l.trang.len());
        assert!(s.contains("chưa đọc chữ"), "{s}");
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, kq(&[("xin", false), ("chào", false)]));
        assert!(l.toan_van().unwrap().contains("xin chào"));
    }

    #[test]
    fn khung_nhin() {
        let (mut l, _) = mo_mau("nhin");
        (l.vw, l.vh) = (700, 500);
        l.vua_ngang();
        let a = l.ve();
        assert_eq!(a.len(), 700 * 500 * 4);
        assert_eq!(&a[(250 * 700 + 350) * 4..][..3], [255, 255, 255]);
        let truoc = l.diem(350, 250).unwrap();
        l.phong(2.5, 350, 250);
        let sau = l.diem(350, 250).unwrap();
        assert!(truoc.0 == sau.0 && (truoc.1 - sau.1).abs() < 1.0 && (truoc.2 - sau.2).abs() < 1.0, "{truoc:?} {sau:?}");
        l.toi_trang(1);
        assert_eq!(l.trang_dang_xem(), 1);
        l.ve();
    }

    fn tep_chu(ten: &str, n: usize) -> PathBuf {
        let mut t = pdf().moi();
        for i in 0..n {
            t.trang_moi(i, 595.0, 842.0).unwrap();
            let s = format!("Phiếu số {i} kho nguyên liệu {}", if i % 7 == 3 { "LoĐặcBiệt LoĐặcBiệt" } else { "thường" });
            t.them_chu(i, 72.0, 100.0, &s, &Kieu::default()).unwrap();
        }
        let p = thu_muc(ten).join("nhieu.pdf");
        t.luu(&p, &[]).unwrap();
        p
    }
    fn cho_xong(l: &mut Loi, xong: impl Fn(&Loi) -> bool) {
        let het = Instant::now() + Duration::from_secs(20);
        while !xong(l) {
            assert!(Instant::now() < het, "luồng nền không làm xong");
            l.nhan_nen();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn ve_nen_ra_dung_hinh() {
        let p = tep_chu("venen", 12);
        let mut l = Loi::moi(pdf(), p.with_file_name("tu_dien.txt"), || {});
        l.mo(&p).unwrap();
        (l.vw, l.vh) = (500, 600);
        l.vua_ngang();
        let dung = |l: &Loi, i: usize| {
            let k = l.khung(i);
            let co = l.kho.iter().find(|k| k.ma == l.trang[i].ma && !k.cu);
            co.is_some_and(|a| (a.w as i32, a.h as i32) == (k.2, k.3) && a.d == l.tl.as_ref().unwrap().ve_bgra(i, a.w, a.h).unwrap())
        };
        l.ve();
        // Trang đang thấy và trang kế được vẽ sẵn, đúng từng điểm ảnh như vẽ trực tiếp
        cho_xong(&mut l, |l| dung(l, 0) && dung(l, 1));
        l.toi_trang(6);
        l.ve();
        cho_xong(&mut l, |l| dung(l, 6) && dung(l, 7));
        assert!(!l.kho.iter().any(|k| k.ma == l.trang[0].ma), "ảnh trang ở xa phải được bỏ");
        // Phóng to liên tục: luôn có hình, và cuối cùng là hình nét đúng cỡ
        for _ in 0..6 {
            // Phóng quanh dòng chữ để chữ luôn nằm trong khung nhìn
            let m = l.hop_man(6, [72.0, 90.0, 200.0, 103.0]);
            l.phong(l.zoom * 1.15, m[0] + 20, m[1]);
            assert!(l.ve().chunks_exact(4).any(|p| p[0] < 80), "phóng to không được mất hình");
        }
        let i = l.trang_dang_xem();
        cho_xong(&mut l, |l| dung(l, i));
        // Sửa trang: hình cũ chỉ là tạm, sau đó phải là hình mới
        l.che(i, [60.0, 80.0, 400.0, 110.0]).unwrap();
        assert!(!dung(&l, i));
        l.ve();
        cho_xong(&mut l, |l| dung(l, i));
        l.hoan_tac().unwrap();
        l.ve();
        cho_xong(&mut l, |l| dung(l, i));
        // Ảnh nhỏ và khung soát
        assert!(l.anh_nho(9, 84).is_none());
        cho_xong(&mut l, |l| l.anh_nho(9, 84).is_some());
        let ma = l.trang[i].ma;
        l.nhan_kq(ma, kq(&[("nghi", true)]));
        l.soat_ke();
        assert!(l.anh_soat(260, 88).is_some());
        cho_xong(&mut l, |l| l.anh_soat.is_some());
        let (a, d) = l.anh_soat.clone().unwrap();
        assert_eq!(d, l.tl.as_ref().unwrap().ve_vung(i, a.rong, a.cao, a.x, a.y, a.w, a.h).unwrap());
        assert_eq!(l.anh_soat(260, 88).unwrap().2, d);
    }

    #[test]
    fn sua_lien_tuc_khi_dang_ve() {
        let p = tep_chu("duavanh", 8);
        let mut l = Loi::moi(pdf(), p.with_file_name("tu_dien.txt"), || {});
        l.mo(&p).unwrap();
        (l.vw, l.vh) = (700, 900);
        for n in 0..60 {
            l.toi_trang(n % l.trang.len());
            l.phong(0.6 + (n % 5) as f32 * 0.4, 100, 100);
            l.ve();
            for i in 0..l.trang.len() {
                l.anh_nho(i, 60);
            }
            l.tim_nen("phieu", Some(n % l.trang.len()));
            match n % 6 {
                0 => drop(l.doi_cho(&[0], true).unwrap()),
                1 => l.xoay(&[1], 1).unwrap(),
                2 => drop(l.che(0, [60.0, 80.0, 200.0, 110.0]).unwrap()),
                3 => l.xoa(&[2]).unwrap(),
                4 => assert!(l.hoan_tac().unwrap()),
                _ => l.mo(&p).unwrap(),
            }
            l.nhan_nen();
        }
        l.toi_trang(0);
        l.ve();
        cho_xong(&mut l, |l| l.kho.iter().any(|k| k.ma == l.trang[0].ma && !k.cu));
        let k = l.kho.iter().find(|k| k.ma == l.trang[0].ma).unwrap();
        assert_eq!(k.d, l.tl.as_ref().unwrap().ve_bgra(0, k.w, k.h).unwrap());
    }

    #[test]
    fn tim_nen_dung_thu_tu() {
        let p = tep_chu("timnen", 40);
        let mut l = Loi::moi(pdf(), p.with_file_name("tu_dien.txt"), || {});
        l.mo(&p).unwrap();
        // Trang 3, 10, 17, 24, 31, 38 có hai chỗ mỗi trang
        l.toi_trang(20);
        l.tim_nen("lodacbiet", None);
        let mut lan_dau = None;
        while l.do_tim.is_some() {
            l.nhan_nen();
            if lan_dau.is_none() && !l.tim.is_empty() {
                lan_dau = Some(l.tim[l.tim_vt].0);
            }
        }
        assert_eq!(lan_dau, Some(24), "phải nhảy tới chỗ gần nhất phía sau trang đang xem");
        assert_eq!(l.tim.iter().map(|t| t.0).collect::<Vec<_>>(), [3, 3, 10, 10, 17, 17, 24, 24, 31, 31, 38, 38]);
        assert_eq!((l.so_tim(), l.tim[l.tim_vt].0), ((7, 12), 24));
        assert_eq!(l.tim("lodacbiet").unwrap(), (8, 12));
        for _ in 0..5 {
            l.tim("lodacbiet").unwrap();
        }
        assert_eq!(l.so_tim(), (1, 12), "hết thì quay lại đầu");
        // Sửa giữa lúc tìm: lượt tìm bị bỏ, tìm lại ra kết quả mới
        l.tim_nen("phieu", Some(0));
        l.xoa(&[3]).unwrap();
        assert!(l.do_tim.is_none() && l.tim.is_empty());
        assert_eq!(l.tim("lodacbiet").unwrap().1, 10);
        assert_eq!(l.tim("khongco").unwrap(), (0, 0));
    }

    fn keo_chuot(l: &mut Loi, c: CheDo, a: (f32, f32), b: (f32, f32)) -> bool {
        l.che_do = c;
        l.bat_ve(0, a.0, a.1).unwrap();
        // Phóng to để tọa độ màn hình khớp tọa độ trang
        (l.zoom, l.cx, l.cy) = (1.0, 0, 0);
        let k = l.khung(0);
        l.keo_ve(((a.0 + b.0) / 2.0) as i32 + k.0, ((a.1 + b.1) / 2.0) as i32 + k.1, false);
        l.keo_ve(b.0 as i32 + k.0, b.1 as i32 + k.1, false);
        l.xong_ve().unwrap()
    }

    #[test]
    fn ve_hoan_tac_va_tay() {
        let p = tep_chu("ve", 2);
        let mut l = Loi::moi(pdf(), p.with_extension("td"), || {});
        l.mo(&p).unwrap();
        (l.vw, l.vh) = (700, 900);
        l.vua_ngang();
        let trang = |l: &Loi| l.tl.as_ref().unwrap().ve_trang(0, 72.0).unwrap();
        let goc = trang(&l);
        assert!(!keo_chuot(&mut l, CheDo::Ve(But::Khung), (100.0, 300.0), (101.0, 301.0)), "bấm nhầm thì không vẽ");
        assert!(!l.co_hoan_tac() && !l.da_doi);
        let ds = [But::TuDo, But::Duong, But::MuiTen, But::Khung, But::Elip];
        for (k, b) in ds.into_iter().enumerate() {
            let y = 300.0 + 60.0 * k as f32;
            assert!(keo_chuot(&mut l, CheDo::Ve(b), (100.0, y), (220.0, y + 40.0)));
        }
        assert!(l.da_doi && l.net_cho.len() == 5);
        // Nét hiện ngay cả khi hình trang mới chưa vẽ xong, và vẫn còn sau khi vẽ xong
        let do_ = |d: &[u8]| d.chunks_exact(4).filter(|p| p[2] > 180 && p[0] < 90 && p[1] < 90).count();
        assert!(do_(l.ve()) > 200);
        cho_xong(&mut l, |l| l.net_cho.is_empty());
        assert!(do_(l.ve()) > 200);
        for _ in ds {
            assert!(l.hoan_tac().unwrap());
        }
        assert!(!l.hoan_tac().unwrap());
        assert_eq!(trang(&l), goc);
        // Tẩy rồi hoàn tác thì nét trở lại, hoàn tác tiếp thì mất
        assert!(keo_chuot(&mut l, CheDo::Ve(But::Duong), (100.0, 300.0), (300.0, 300.0)));
        assert!(!l.tay(0, 200.0, 400.0).unwrap() && l.tay(0, 200.0, 301.0).unwrap());
        assert_eq!(trang(&l), goc);
        assert!(l.hoan_tac().unwrap());
        assert_ne!(trang(&l), goc);
        assert!(l.hoan_tac().unwrap());
        assert_eq!(trang(&l), goc);
    }

    #[test]
    fn to_sang_om_sat_chu() {
        let (mut l, _) = mo_mau("to_sang");
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, kq(&[("Độ", false), ("ẩm", false), ("đạt", false)]));
        // Kéo một vệt mỏng qua hai từ đầu
        assert!(keo_chuot(&mut l, CheDo::To, (80.0, 97.0), (140.0, 97.0)));
        assert_eq!(l.net_cho[0].1.hinh, Hinh::To(vec![[71.2, 89.2, 182.8, 103.8]]));
        // Không chạm chữ thì tô cả khung; bấm một cái vào chỗ trống thì thôi
        assert!(keo_chuot(&mut l, CheDo::To, (80.0, 400.0), (140.0, 420.0)));
        assert_eq!(l.net_cho[1].1.hinh, Hinh::To(vec![[80.0, 400.0, 140.0, 420.0]]));
        assert!(!keo_chuot(&mut l, CheDo::To, (80.0, 500.0), (80.0, 500.0)));
        assert_eq!(l.trang[0].kq.as_ref().unwrap().tu.len(), 3, "tô sáng không đụng tới kết quả OCR");
        // OCR làm trang bị xoay: nét vẽ vẫn hoàn tác được
        l.nhan_kq(ma, KetQuaTrang { xoay: 1, ..kq(&[("Độ", false)]) });
        let t = |l: &Loi| l.tl.as_ref().unwrap().ve_trang(0, 72.0).unwrap();
        let co = t(&l);
        assert!(l.hoan_tac().unwrap());
        assert_ne!(t(&l), co);
    }

    #[test]
    fn them_chu_va_doi_kieu() {
        let p = tep_chu("kieu", 1);
        let mut l = Loi::moi(pdf(), p.with_extension("td"), || {});
        l.mo(&p).unwrap();
        l.che_do = CheDo::ThemChu;
        l.kieu_them = Kieu { ho: 1, co: 20.0, mau: [0, 0, 200], ..Default::default() };
        l.bat_dau_sua(0, 100.0, 500.0).unwrap().unwrap();
        l.xong_sua("Đã kiểm tra").unwrap();
        l.che_do = CheDo::SuaDong;
        let (c, _) = l.bat_dau_sua(0, 110.0, 495.0).unwrap().unwrap();
        assert_eq!(c, "Đã kiểm tra");
        // Chữ không đổi nhưng kiểu đổi thì vẫn phải ghi
        l.doi_kieu = DoiKieu { mau: Some([200, 0, 0]), dam: Some(true), ..Default::default() };
        l.xong_sua(&c).unwrap();
        let d = l.tl.as_ref().unwrap().dong_sua(0).unwrap().into_iter().find(|d| d.chu == c).unwrap();
        assert_eq!((d.kieu.ho, d.kieu.dam, d.kieu.mau), (1, true, [200, 0, 0]));
        assert!((d.kieu.co - 20.0).abs() < 0.1);
        // Lần bấm sau không dùng lại kiểu đã chọn cho dòng trước
        l.bat_dau_sua(0, 110.0, 495.0).unwrap().unwrap();
        assert!(l.doi_kieu.khong());
    }

    #[test]
    fn hoan_tac_khong_giu_qua_nhieu_ram() {
        let (mut l, _) = mo_mau("ram");
        for _ in 0..14 {
            l.xoay(&[0], 1).unwrap();
        }
        assert_eq!(l.hoan_tac.len(), SO_HOAN_TAC);
        for b in &mut l.hoan_tac {
            b.d.resize(RAM_HOAN_TAC / 4, 0);
        }
        l.ghi_nho().unwrap();
        assert_eq!(l.hoan_tac.len(), 4, "ba bản lớn và bản nhỏ mới nhất");
        for b in &mut l.hoan_tac {
            b.d.resize(RAM_HOAN_TAC, 0);
        }
        l.ghi_nho().unwrap();
        assert_eq!(l.hoan_tac.len(), HOAN_TAC_IT_NHAT);
    }

    #[test]
    #[ignore = "đo thời gian cửa sổ phải chờ; cần QCF_DO=đường dẫn PDF"]
    fn do_cho() {
        let p = PathBuf::from(std::env::var("QCF_DO").unwrap());
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
        let mut l = Loi::moi(pdf(), thu_muc("do").join("tu_dien.txt"), || {});
        let t = Instant::now();
        l.mo(&p).unwrap();
        println!("mo: {:.0} ms", ms(t));
        (l.vw, l.vh) = (1900, 980);
        l.vua_ngang();
        let mut v = vec![];
        // Đọc với tốc độ 60 ms mỗi nấc cuộn
        for _ in 0..120 {
            l.cy += 100;
            l.chan_cuon();
            l.nhan_nen();
            let t = Instant::now();
            l.ve();
            v.push(ms(t));
            std::thread::sleep(Duration::from_millis(30));
        }
        let in_ra = |ten: &str, v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            println!("{ten}: giua {:.1} ms, p95 {:.1} ms, lau nhat {:.1} ms, tren 50 ms: {}", v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1], v.iter().filter(|x| **x > 50.0).count());
        };
        in_ra("cuon", &mut v);
        v.clear();
        for n in 0..16 {
            l.phong(l.zoom * if n < 8 { 1.15 } else { 1.0 / 1.15 }, 900, 500);
            l.nhan_nen();
            let t = Instant::now();
            l.ve();
            v.push(ms(t));
            std::thread::sleep(Duration::from_millis(30));
        }
        in_ra("phong", &mut v);
        let t = Instant::now();
        l.tim_nen("khongcochunay", None);
        let mut lau = ms(t);
        while l.do_tim.is_some() {
            let t = Instant::now();
            l.nhan_nen();
            lau = lau.max(ms(t));
            std::thread::sleep(Duration::from_millis(1));
        }
        println!("tim: xong sau {:.0} ms, moi lan cua so cho lau nhat {lau:.1} ms", ms(t));
    }
}
