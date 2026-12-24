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

/// Các từ cho lớp chữ ẩn của PDF tìm kiếm được.
pub fn lop_chu(k: &KetQuaTrang) -> Vec<TuPdf> {
    k.tu.iter().filter(|w| !w.c.is_empty()).map(|w| TuPdf { c: w.c.clone(), hop: w.hop }).collect()
}
