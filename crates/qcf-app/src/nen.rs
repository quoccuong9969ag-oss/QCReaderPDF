//! Luồng vẽ trang và lấy chữ, để cửa sổ không phải chờ PDFium.
//!
//! PDFium chỉ chạy một việc một lúc nên chỉ cần một luồng. Luồng luôn chọn việc gấp nhất còn trong danh sách:
//! ảnh cho khung xem, ảnh cột trang, chữ để tìm, rồi mới phân loại trang. Việc không còn cần thì cửa sổ rút ra.
use qcf_export::trang as doc_trang;
use qcf_ocr::{chu::TuDien, KetQuaTrang};
use qcf_pdf::BanDoc;
use std::{cell::Cell, collections::VecDeque, sync::{mpsc, Arc, Condvar, Mutex, MutexGuard}, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Loai {
    /// Cả trang, cho khung xem.
    Trang,
    /// Ảnh nhỏ trong cột trang.
    Nho,
    /// Một vùng phóng to trong khung soát.
    Soat,
}

/// Ảnh cần vẽ: trang `i` ở cỡ `rong` x `cao`, chỉ lấy khung w x h bắt đầu từ (x, y).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anh {
    pub loai: Loai,
    pub ma: u32,
    pub i: usize,
    pub rong: u32,
    pub cao: u32,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    /// Số lần xoay phải 90 độ, chỉ dùng khi vẽ cả trang; cỡ ở trên là cỡ sau khi xoay.
    pub xoay: u8,
}

impl Anh {
    pub fn trang(loai: Loai, ma: u32, i: usize, w: u32, h: u32) -> Self {
        Self { loai, ma, i, rong: w, cao: h, x: 0, y: 0, w, h, xoay: 0 }
    }
}

pub enum Tin {
    /// Điểm ảnh BGRA; rỗng nếu không vẽ được.
    Ve(Anh, Vec<u8>),
    /// Trang có cần OCR không, và chữ lấy được từ PDF (kể cả lớp chữ ẩn).
    Chu(u32, bool, KetQuaTrang),
    /// Trang có cần OCR không, và độ phân giải ảnh quét nếu cần.
    Loai(u32, bool, Option<f32>),
}

#[derive(Default)]
struct Viec {
    tl: Option<Arc<BanDoc>>,
    td: Arc<TuDien>,
    /// Tăng mỗi khi tài liệu đổi; tin của lần trước bị bỏ.
    phien: u64,
    ve: Vec<Anh>,
    nho: Vec<Anh>,
    chu: VecDeque<(u32, usize)>,
    loai: VecDeque<(u32, usize)>,
    dang: Option<Anh>,
    nghi: bool,
}

enum Lam {
    Ve(Anh),
    Chu(u32, usize),
    Loai(u32, usize),
}

impl Viec {
    fn lay(&mut self) -> Option<Lam> {
        if !self.ve.is_empty() {
            return Some(Lam::Ve(self.ve.remove(0)));
        }
        if !self.nho.is_empty() {
            return Some(Lam::Ve(self.nho.remove(0)));
        }
        if let Some((ma, i)) = self.chu.pop_front() {
            return Some(Lam::Chu(ma, i));
        }
        self.loai.pop_front().map(|(ma, i)| Lam::Loai(ma, i))
    }
}

type Chung = (Mutex<Viec>, Condvar);

pub struct Nen {
    chung: Arc<Chung>,
    nhan: mpsc::Receiver<(u64, Tin)>,
    phien: Cell<u64>,
}

fn khoa(c: &Chung) -> MutexGuard<'_, Viec> {
    c.0.lock().unwrap_or_else(|e| e.into_inner())
}

/// Số ảnh nhỏ chờ vẽ nhiều nhất: đủ cho mọi ô đang thấy, bỏ các ô đã cuộn qua.
const NHO_CHO: usize = 24;

impl Nen {
    /// `bao` được gọi ở luồng nền mỗi khi có tin mới.
    pub fn moi(bao: impl Fn() + Send + 'static) -> Self {
        let chung = Arc::new(Chung::default());
        let (gui, nhan) = mpsc::channel();
        let c = chung.clone();
        std::thread::spawn(move || loop {
            let (viec, tl, td, phien) = {
                let mut v = khoa(&c);
                loop {
                    if v.nghi {
                        return;
                    }
                    if let (Some(tl), Some(l)) = (v.tl.clone(), v.lay()) {
                        v.dang = if let Lam::Ve(a) = &l { Some(*a) } else { None };
                        break (l, tl, v.td.clone(), v.phien);
                    }
                    v = c.1.wait(v).unwrap_or_else(|e| e.into_inner());
                }
            };
            let tin = lam(&viec, &tl, &td);
            drop(tl);
            {
                // Gửi rồi mới bỏ dấu "đang vẽ", trong cùng một khóa: cửa sổ không bao giờ xin lại ảnh vừa vẽ xong
                let mut v = khoa(&c);
                v.dang = None;
                if v.phien != phien {
                    continue;
                }
                if gui.send((phien, tin)).is_err() {
                    return;
                }
            }
            bao();
            // Nhường khóa PDFium cho cửa sổ và luồng OCR
            std::thread::yield_now();
        });
        Self { chung, nhan, phien: Cell::new(0) }
    }

    /// Tài liệu vừa đổi: bỏ mọi việc và mọi kết quả của bản trước.
    pub fn doi(&self, tl: Option<BanDoc>) {
        self.phien.set(self.phien.get() + 1);
        let cu = {
            let mut v = khoa(&self.chung);
            v.ve.clear();
            v.nho.clear();
            v.chu.clear();
            v.loai.clear();
            v.phien = self.phien.get();
            std::mem::replace(&mut v.tl, tl.map(Arc::new))
        };
        // Đóng tài liệu cũ phải chờ khóa PDFium, nên làm sau khi thả khóa của danh sách việc
        drop(cu);
        while self.nhan.try_recv().is_ok() {}
    }

    /// Thay danh sách ảnh cho khung xem, việc gấp đứng trước. `can` nhận các tin vừa tới và trả về ảnh còn thiếu.
    pub fn ve(&self, can: impl FnOnce(Vec<Tin>) -> Vec<Anh>) {
        let mut v = khoa(&self.chung);
        let tin = self.tin_moi();
        let mut ds = can(tin);
        ds.retain(|a| Some(*a) != v.dang);
        v.ve = ds;
        if !v.ve.is_empty() {
            self.chung.1.notify_one();
        }
    }

    pub fn ve_nho(&self, a: Anh) {
        let mut v = khoa(&self.chung);
        if v.dang == Some(a) || v.nho.contains(&a) {
            return;
        }
        if v.nho.len() >= NHO_CHO {
            v.nho.remove(0);
        }
        v.nho.push(a);
        self.chung.1.notify_one();
    }

    /// Lấy chữ các trang `ds` (mã, số thứ tự) theo đúng thứ tự.
    pub fn chu(&self, ds: Vec<(u32, usize)>, td: &TuDien) {
        let mut v = khoa(&self.chung);
        v.td = Arc::new(td.clone());
        v.chu = ds.into();
        self.chung.1.notify_one();
    }

    pub fn phan_loai(&self, ds: Vec<(u32, usize)>) {
        khoa(&self.chung).loai = ds.into();
        self.chung.1.notify_one();
    }

    pub fn tin_moi(&self) -> Vec<Tin> {
        self.nhan.try_iter().filter(|t| t.0 == self.phien.get()).map(|t| t.1).collect()
    }

    /// Chờ tin kế tiếp, tối đa `lau`.
    pub fn cho(&self, lau: Duration) -> Option<Tin> {
        self.nhan.recv_timeout(lau).ok().filter(|t| t.0 == self.phien.get()).map(|t| t.1)
    }
}

impl Drop for Nen {
    fn drop(&mut self) {
        khoa(&self.chung).nghi = true;
        self.chung.1.notify_one();
    }
}

/// Xoay mảng điểm ảnh BGRA cỡ w x h sang phải `k` lần 90 độ.
pub fn xoay_anh(d: Vec<u8>, w: usize, h: usize, k: u8) -> Vec<u8> {
    if k == 0 || d.len() != w * h * 4 {
        return d;
    }
    let (rw, rh) = if k % 2 == 1 { (h, w) } else { (w, h) };
    let mut ra = Vec::with_capacity(d.len());
    for y in 0..rh {
        for x in 0..rw {
            let (gx, gy) = match k {
                1 => (y, h - 1 - x),
                2 => (w - 1 - x, h - 1 - y),
                _ => (w - 1 - y, x),
            };
            let o = (gy * w + gx) * 4;
            ra.extend_from_slice(&d[o..o + 4]);
        }
    }
    ra
}

fn lam(v: &Lam, t: &BanDoc, td: &TuDien) -> Tin {
    match *v {
        Lam::Ve(a) if a.xoay != 0 => {
            let (w, h) = if a.xoay % 2 == 1 { (a.h, a.w) } else { (a.w, a.h) };
            Tin::Ve(a, xoay_anh(t.ve_vung(a.i, w, h, 0, 0, w, h).unwrap_or_default(), w as usize, h as usize, a.xoay))
        }
        Lam::Ve(a) => Tin::Ve(a, t.ve_vung(a.i, a.rong, a.cao, a.x, a.y, a.w, a.h).unwrap_or_default()),
        Lam::Chu(ma, i) => Tin::Chu(ma, doc_trang::can_ocr(t, i).unwrap_or(true), doc_trang::lay_chu(t, i, td).unwrap_or_default()),
        Lam::Loai(ma, i) => {
            let can = doc_trang::can_ocr(t, i).unwrap_or(true);
            Tin::Loai(ma, can, if can { t.dpi_anh(i).ok().flatten() } else { None })
        }
    }
}
