//! Lấy nội dung một trang PDF. Mọi tọa độ trả về tính bằng điểm (1/72 inch) trên trang hiển thị.
use anyhow::Result;
use qcf_ocr::{chu, KetQuaTrang, MayDoc, Tu};
use qcf_pdf::{LopChu, TaiLieu, TuPdf};

pub const DPI: f32 = 300.0;

/// Trang phải OCR, hoặc đã có sẵn chữ dùng được.
pub fn can_ocr(t: &TaiLieu, i: usize) -> Result<bool> {
    Ok(t.lop_chu(i)? != LopChu::Tot)
}

/// Lấy chữ trực tiếp từ PDF, chưa có bảng.
pub fn lay_chu(t: &TaiLieu, i: usize, td: &chu::TuDien) -> Result<KetQuaTrang> {
    let mut k = KetQuaTrang::default();
    for (dong, d) in t.dong_tu(i)?.into_iter().enumerate() {
        k.tu.extend(d.into_iter().map(|w| Tu { c: w.c, hop: w.hop, dong, ..Default::default() }));
    }
    for w in &mut k.tu {
        w.so_lieu = chu::la_so_lieu(&w.c);
        w.goi_y = td.goi_y(&w.c).map(String::from);
    }
    Ok(k)
}

/// Dựng bảng từ đường kẻ trên trang và gắn chữ vào ô. Phải vẽ và phân tích ảnh trang nên chỉ gọi khi xuất.
pub fn them_bang(t: &TaiLieu, i: usize, k: &mut KetQuaTrang) -> Result<()> {
    const D: f32 = 150.0;
    let s = qcf_image::lam_sach(&t.ve_trang(i, D)?, D);
    // PDF tạo từ máy tính không nghiêng; góc đo được khác 0 chỉ là do nội dung trang
    if s.goc.abs() < 0.04 {
        k.bang = s.bang();
        let mut b = KetQuaTrang { bang: std::mem::take(&mut k.bang), ..Default::default() };
        b.doi_ti_le(72.0 / 300.0);
        k.bang = b.bang;
        k.gan_o();
    }
    Ok(())
}

pub fn ocr(may: &mut MayDoc, anh: &image::RgbImage) -> Result<KetQuaTrang> {
    let mut k = may.doc_trang(anh, DPI)?;
    k.doi_ti_le(72.0 / DPI);
    Ok(k)
}

/// Kết quả OCR kèm cỡ và chiều trang lúc lưu.
#[derive(serde::Serialize, serde::Deserialize)]
struct Kem {
    co: (f32, f32),
    xoay: i32,
    kq: KetQuaTrang,
}

/// Ghi lớp chữ ẩn, kèm kết quả OCR để mở lại vẫn còn các chỗ cần soát.
pub fn ghi_lop_chu(t: &mut TaiLieu, i: usize, k: &KetQuaTrang) -> Result<()> {
    let mut kq = k.clone();
    // Làm tròn 0,01 điểm in và bỏ ô bảng (tính lại được) cho file nhẹ
    let tron = |v: f32| (v * 100.0).round() / 100.0;
    for h in kq.tu.iter_mut().map(|w| &mut w.hop).chain(&mut kq.canh_bao) {
        *h = h.map(tron);
    }
    for w in &mut kq.tu {
        w.o = None;
        w.tin = w.tin.map(|t| (tron(t.0), tron(t.1)));
    }
    let kem = serde_json::to_vec(&Kem { co: t.co_trang(i)?, xoay: t.goc_xoay(i)?, kq })?;
    t.dat_lop_chu(i, &lop_chu(k), &kem)
}

/// Kết quả OCR app đã lưu trong trang. Trang đã bị phần mềm khác đổi cỡ hoặc xoay thì bỏ qua, vì vị trí chữ không còn đúng.
pub fn kq_da_luu(t: &TaiLieu, i: usize) -> Option<KetQuaTrang> {
    let Kem { co, xoay, mut kq } = serde_json::from_slice(&t.du_lieu_kem(i).ok()??).ok()?;
    let nay = t.co_trang(i).ok()?;
    if (co.0 - nay.0).abs() > 1.0 || (co.1 - nay.1).abs() > 1.0 || t.goc_xoay(i).ok()? != xoay {
        return None;
    }
    kq.gan_o();
    Some(kq)
}

/// Các từ cho lớp chữ ẩn của PDF tìm kiếm được.
pub fn lop_chu(k: &KetQuaTrang) -> Vec<TuPdf> {
    k.tu.iter().filter(|w| !w.c.is_empty()).map(|w| TuPdf { c: w.c.clone(), hop: w.hop }).collect()
}
