//! Luồng OCR riêng. Cửa sổ gửi việc qua kênh và nhận tin về qua `bao`. Việc là vài trang của tài liệu đang mở,
//! hoặc cả danh sách file cần OCR rồi lưu lần lượt.
use crate::loi::Loi;
use qcf_export::trang;
use qcf_ocr::{chu::TuDien, CongCu, KetQuaTrang, MayDoc, DA_HUY, HUY};
use qcf_pdf::{CanMatKhau, Pdf};
use std::path::{Path, PathBuf};
use std::sync::{atomic::Ordering, mpsc, Arc};
use std::time::Duration;

pub enum Tin {
    TienDo(String),
    Xong(u32, KetQuaTrang),
    Loi(String),
    /// Trạng thái mới của file thứ `n` trong danh sách; có đường dẫn khi đã lưu xong.
    Hang(usize, String, Option<PathBuf>),
    /// Hết việc: số trang đã đọc, có bị hủy không.
    Het(usize, bool),
}

pub struct Viec {
    pub tai_lieu: Vec<u8>,
    /// (số thứ tự trang trong `tai_lieu`, mã trang)
    pub ds: Vec<(usize, u32)>,
    pub tu_dien: TuDien,
}

/// Danh sách file cần OCR. `ra`: thư mục lưu, None là cạnh file gốc.
pub struct ViecHang {
    pub ds: Vec<PathBuf>,
    pub ra: Option<PathBuf>,
    pub td_tep: PathBuf,
}

enum Gui {
    Trang(Viec),
    Hang(ViecHang),
}

pub struct DocNen {
    gui: mpsc::Sender<Gui>,
    pub nhan: mpsc::Receiver<Tin>,
    pub ban: bool,
}

/// Sau chừng này không có việc thì nhả model khỏi RAM.
const CHO_NHA: Duration = Duration::from_secs(90);

impl DocNen {
    /// `bao` được gọi ở luồng OCR mỗi khi có tin mới.
    pub fn moi(pdf: Pdf, cc: CongCu, bao: impl Fn() + Send + 'static) -> Self {
        let (gui, viec) = mpsc::channel::<Gui>();
        let (tin, nhan) = mpsc::channel();
        std::thread::spawn(move || {
            // Theo số nhân thật: hai luồng trên một nhân làm Tesseract và VietOCR tranh nhau, chậm hơn
            let luong = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(2));
            let mut may: Option<MayDoc> = None;
            let bao = Arc::new(bao);
            let gui_tin = move |t: Tin| {
                let _ = tin.send(t);
                bao();
            };
            loop {
                let v = match viec.recv_timeout(CHO_NHA) {
                    Ok(v) => v,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        may = None;
                        continue;
                    }
                    Err(_) => return,
                };
                let mut xong = 0;
                let r = match v {
                    Gui::Trang(v) => lam(&pdf, &cc, luong, &mut may, v, &mut xong, &gui_tin),
                    Gui::Hang(v) => lam_hang(&pdf, &cc, luong, &mut may, v, &mut xong, &gui_tin),
                };
                if let Err(e) = r {
                    if e.to_string() != DA_HUY {
                        gui_tin(Tin::Loi(format!("{e:#}")));
                    }
                }
                gui_tin(Tin::Het(xong, HUY.load(Ordering::Relaxed)));
            }
        });
        Self { gui, nhan, ban: false }
    }

    pub fn chay(&mut self, v: Viec) {
        self.giao(Gui::Trang(v));
    }

    pub fn chay_hang(&mut self, v: ViecHang) {
        self.giao(Gui::Hang(v));
    }

    fn giao(&mut self, v: Gui) {
        HUY.store(false, Ordering::Relaxed);
        self.ban = self.gui.send(v).is_ok();
    }

    pub fn huy(&self) {
        HUY.store(true, Ordering::Relaxed);
    }
}

fn nap_may<'a>(cc: &CongCu, luong: usize, may: &'a mut Option<MayDoc>, gui: &impl Fn(Tin)) -> anyhow::Result<&'a mut MayDoc> {
    if may.is_none() {
        gui(Tin::TienDo("Đang nạp bộ đọc chữ… Bấm Esc để hủy".into()));
        *may = Some(MayDoc::moi(cc.clone(), luong)?);
    }
    Ok(may.as_mut().unwrap())
}

/// Tên file kết quả chưa có ai dùng: a_ocr.pdf, a_ocr (2).pdf, …
pub fn ten_ra(p: &Path, ra: Option<&Path>) -> PathBuf {
    let goc = ra.or(p.parent()).unwrap_or(Path::new(""));
    let ten = p.file_stem().unwrap_or_default().to_string_lossy();
    (1..).map(|n| goc.join(if n == 1 { format!("{ten}_ocr.pdf") } else { format!("{ten}_ocr ({n}).pdf") })).find(|p| !p.exists()).unwrap()
}

/// OCR rồi lưu từng file. Một file lỗi thì ghi lại và làm tiếp file sau; bị hủy thì không lưu file đang dở.
fn lam_hang(pdf: &Pdf, cc: &CongCu, luong: usize, may: &mut Option<MayDoc>, v: ViecHang, xong: &mut usize, gui: &impl Fn(Tin)) -> anyhow::Result<()> {
    let m = nap_may(cc, luong, may, gui)?;
    let tong = v.ds.len();
    for (n, p) in v.ds.iter().enumerate() {
        if HUY.load(Ordering::Relaxed) {
            break;
        }
        gui(Tin::Hang(n, "Đang mở…".into(), None));
        // Mỗi file một tài liệu mới, để RAM không tăng theo số file
        let mut l = Loi::moi(pdf.clone(), v.td_tep.clone(), || {});
        m.tu_dien = l.td.clone();
        let r = mot_file(m, &mut l, p, v.ra.as_deref(), &mut |k, het| {
            gui(Tin::Hang(n, format!("Đang đọc trang {k}/{het}"), None));
            gui(Tin::TienDo(format!("File {}/{tong}: đang đọc trang {k}/{het}. Bấm Esc để dừng", n + 1)));
        });
        match r {
            Ok((s, ra)) => {
                *xong += ra.is_some() as usize;
                gui(Tin::Hang(n, s, ra));
            }
            Err(e) if e.to_string() == DA_HUY => gui(Tin::Hang(n, "Đã dừng, chưa lưu".into(), None)),
            Err(e) if e.downcast_ref::<CanMatKhau>().is_some() => gui(Tin::Hang(n, "Có mật khẩu, hãy mở riêng file này".into(), None)),
            // Bỏ đường dẫn trong câu báo lỗi, vì tên file đã nằm ở cột bên
            Err(e) => gui(Tin::Hang(n, format!("Lỗi: {e:#}").replace(&format!(" {}", p.display()), ""), None)),
        }
    }
    Ok(())
}

fn mot_file(m: &mut MayDoc, l: &mut Loi, p: &Path, ra: Option<&Path>, bao: &mut dyn FnMut(usize, usize)) -> anyhow::Result<(String, Option<PathBuf>)> {
    l.mo(p)?;
    let ds = l.ds_can_ocr();
    if ds.is_empty() {
        return Ok(("Đã có sẵn chữ, không cần OCR".into(), None));
    }
    for (k, (i, ma)) in ds.iter().enumerate() {
        if HUY.load(Ordering::Relaxed) {
            anyhow::bail!(DA_HUY);
        }
        bao(k + 1, ds.len());
        let anh = l.tl.as_ref().unwrap().ve_trang(*i, trang::DPI)?;
        l.nhan_kq(*ma, trang::ocr(m, &anh)?);
    }
    let dich = ten_ra(p, ra);
    l.luu(&dich)?;
    let mut s = match l.so_soat() {
        0 => "Xong".to_string(),
        n => format!("Xong, {n} chỗ cần soát"),
    };
    if !l.lay_nhac().is_empty() {
        s += ". File gốc bị hỏng, có thể thiếu trang";
    }
    Ok((s, Some(dich)))
}

fn lam(pdf: &Pdf, cc: &CongCu, luong: usize, may: &mut Option<MayDoc>, v: Viec, xong: &mut usize, gui: &impl Fn(Tin)) -> anyhow::Result<()> {
    let m = nap_may(cc, luong, may, gui)?;
    m.tu_dien = v.tu_dien;
    let t = pdf.tu_byte(v.tai_lieu)?;
    for (n, (i, ma)) in v.ds.iter().enumerate() {
        if HUY.load(Ordering::Relaxed) {
            break;
        }
        gui(Tin::TienDo(format!("Đang OCR trang {} ({}/{}). Bấm Esc để hủy", i + 1, n + 1, v.ds.len())));
        let anh = t.ve_trang(*i, trang::DPI)?;
        gui(Tin::Xong(*ma, trang::ocr(m, &anh)?));
        *xong += 1;
    }
    Ok(())
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn ten_ket_qua_khong_de_len_file_co_san() {
        let g = std::env::temp_dir().join(format!("qcf_ten_ra_{}", std::process::id()));
        std::fs::create_dir_all(&g).unwrap();
        let p = g.join("phieu.tif");
        assert_eq!(ten_ra(&p, None), g.join("phieu_ocr.pdf"));
        std::fs::write(g.join("phieu_ocr.pdf"), "x").unwrap();
        assert_eq!(ten_ra(&p, None), g.join("phieu_ocr (2).pdf"));
        assert_eq!(ten_ra(&p, Some(&g.join("ra"))), g.join("ra").join("phieu_ocr.pdf"));
        std::fs::remove_dir_all(&g).unwrap();
    }
}
