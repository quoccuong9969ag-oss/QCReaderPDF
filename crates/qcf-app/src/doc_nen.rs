//! Luồng OCR riêng. Cửa sổ gửi việc qua kênh và nhận tin về qua `bao`.
use qcf_export::trang;
use qcf_ocr::{chu::TuDien, CongCu, KetQuaTrang, MayDoc, DA_HUY, HUY};
use qcf_pdf::Pdf;
use std::sync::{atomic::Ordering, mpsc, Arc};
use std::time::Duration;

pub enum Tin {
    TienDo(String),
    Xong(u32, KetQuaTrang),
    Loi(String),
    /// Hết việc: số trang đã đọc, có bị hủy không.
    Het(usize, bool),
}

pub struct Viec {
    pub tai_lieu: Vec<u8>,
    /// (số thứ tự trang trong `tai_lieu`, mã trang)
    pub ds: Vec<(usize, u32)>,
    pub tu_dien: TuDien,
}

pub struct DocNen {
    gui: mpsc::Sender<Viec>,
    pub nhan: mpsc::Receiver<Tin>,
    pub ban: bool,
}

/// Sau chừng này không có việc thì nhả model khỏi RAM.
const CHO_NHA: Duration = Duration::from_secs(90);

impl DocNen {
    /// `bao` được gọi ở luồng OCR mỗi khi có tin mới.
    pub fn moi(pdf: Pdf, cc: CongCu, bao: impl Fn() + Send + 'static) -> Self {
        let (gui, viec) = mpsc::channel::<Viec>();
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
                if let Err(e) = lam(&pdf, &cc, luong, &mut may, v, &mut xong, &gui_tin) {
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
        HUY.store(false, Ordering::Relaxed);
        self.ban = self.gui.send(v).is_ok();
    }

    pub fn huy(&self) {
        HUY.store(true, Ordering::Relaxed);
    }
}

fn lam(pdf: &Pdf, cc: &CongCu, luong: usize, may: &mut Option<MayDoc>, v: Viec, xong: &mut usize, gui: &impl Fn(Tin)) -> anyhow::Result<()> {
    if may.is_none() {
        gui(Tin::TienDo("Đang nạp bộ đọc chữ… Bấm Esc để hủy".into()));
        *may = Some(MayDoc::moi(cc.clone(), luong)?);
    }
    let m = may.as_mut().unwrap();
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
