//! Việc chạy nền ngoài OCR: tìm trong nhiều file và so sánh hai file. Mỗi lúc chỉ một việc.
use qcf_export::{so_sanh::{so_sanh, Ben, KetQuaSo}, tim::{tim_thu_muc, Kim, Thay, TongKet}};
use qcf_pdf::Pdf;
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc}};

pub enum TinPhu {
    /// Số file xong, tổng số file, kết quả mới.
    DangTim(usize, usize, Vec<Thay>),
    TimXong(TongKet),
    DangSo(usize, usize),
    SoXong(Box<KetQuaSo>),
    Loi(String),
}

pub struct ViecPhu {
    gui: mpsc::Sender<(u32, TinPhu)>,
    nhan: mpsc::Receiver<(u32, TinPhu)>,
    bao: Arc<dyn Fn() + Send + Sync>,
    so: u32,
    dung: Arc<AtomicBool>,
    pub ban: bool,
}

impl ViecPhu {
    pub fn moi(bao: impl Fn() + Send + Sync + 'static) -> Self {
        let (gui, nhan) = mpsc::channel();
        Self { gui, nhan, bao: Arc::new(bao), so: 0, dung: Default::default(), ban: false }
    }

    fn chay(&mut self, viec: impl FnOnce(&dyn Fn() -> bool, &dyn Fn(TinPhu)) + Send + 'static) {
        self.huy();
        self.so += 1;
        self.ban = true;
        self.dung = Default::default();
        let (so, dung, gui, bao) = (self.so, self.dung.clone(), self.gui.clone(), self.bao.clone());
        std::thread::spawn(move || {
            viec(&|| dung.load(Ordering::Relaxed), &|t| {
                let _ = gui.send((so, t));
                bao();
            })
        });
    }

    pub fn tim(&mut self, pdf: Pdf, goc: PathBuf, kim: Kim) {
        self.chay(move |dung, gui| {
            let k = tim_thu_muc(&pdf, &goc, &kim, dung, &|n, tong, v| gui(TinPhu::DangTim(n, tong, v)));
            gui(TinPhu::TimXong(k));
        });
    }

    pub fn so(&mut self, a: Ben, b: Ben) {
        self.chay(move |dung, gui| {
            gui(match so_sanh(&a, &b, dung, &|n, tong| gui(TinPhu::DangSo(n, tong))) {
                Ok(k) => TinPhu::SoXong(Box::new(k)),
                Err(e) => TinPhu::Loi(format!("{e:#}")),
            });
        });
    }

    pub fn huy(&self) {
        self.dung.store(true, Ordering::Relaxed);
    }

    /// Tin kế tiếp của việc đang chạy; tin của việc cũ bị bỏ.
    pub fn tin(&mut self) -> Option<TinPhu> {
        loop {
            let (so, t) = self.nhan.try_recv().ok()?;
            if so == self.so {
                if !matches!(t, TinPhu::DangTim(..) | TinPhu::DangSo(..)) {
                    self.ban = false;
                }
                return Some(t);
            }
        }
    }
}
