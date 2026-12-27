//! Nhận ra trang quét ngược hoặc nằm ngang bằng chính Tesseract tiếng Việt, không cần thêm model.
//!
//! Đo trên 40 trang mẫu và 15 trang quét thật: đúng chiều thì độ tin trung bình từ 79 trở lên, sai chiều cao nhất 76
//! nhưng khi đó chỉ được vài ký tự và không có từ nào đọc rõ. Trang đọc được bình thường không tốn thêm thời gian.
use crate::{tesseract, tesseract::TuT, CongCu};
use anyhow::Result;
use image::{imageops, RgbImage};
use std::cmp::Reverse;

/// Dưới mức này thì cả trang coi như đọc không ra chữ.
const KEM: f32 = 65.0;
const RO: f32 = 75.0;
/// Số dòng đọc thử cho mỗi chiều.
const SO_DONG: usize = 8;

/// Độ tin trung bình theo số ký tự, và số từ đọc rõ (từ ba ký tự trở lên).
fn diem(v: &[Vec<TuT>]) -> (f32, usize) {
    let (mut tong, mut so, mut ro) = (0.0, 0, 0);
    for w in v.iter().flatten() {
        let n = w.c.chars().filter(|c| c.is_alphanumeric()).count();
        tong += w.tin * n as f32;
        so += n;
        ro += (n >= 3 && w.tin >= 80.0) as usize;
    }
    (if so > 0 { tong / so as f32 } else { 0.0 }, ro)
}

pub fn dang_ngo(v: &[Vec<TuT>]) -> bool {
    !v.is_empty() && diem(v).0 < KEM
}

/// Chọn chiều có chữ đọc được rõ. None nếu không chiều nào hơn hẳn mọi chiều khác, kể cả chiều đang có.
fn chon(d: &[(f32, usize)]) -> Option<usize> {
    let k = (1..d.len()).max_by(|&a, &b| (d[a].1, d[a].0).partial_cmp(&(d[b].1, d[b].0)).unwrap())?;
    let (tin, ro) = d[k];
    let hon = |cach: f32| (0..d.len()).all(|i| i == k || (tin > d[i].0 + cach && ro >= 3 * d[i].1.max(1)));
    // Nhiều từ rõ thì đủ chắc; trang ít chữ thì phải hơn hẳn cả về độ tin
    ((ro >= 8 && tin >= 60.0 && hon(8.0)) || (ro >= 3 && tin >= RO && hon(20.0))).then_some(k)
}

/// Trả về số phần tư vòng phải xoay thêm theo chiều kim đồng hồ, kèm ảnh đã xoay.
pub fn tim(cc: &CongCu, anh: &RgbImage, dpi: f32, luong: usize) -> Result<Option<(i32, RgbImage)>> {
    let xoay = |k: usize| match k {
        1 => imageops::rotate90(anh),
        2 => imageops::rotate180(anh),
        3 => imageops::rotate270(anh),
        _ => anh.clone(),
    };
    let mut d = vec![];
    for k in 0..4 {
        let dong = qcf_image::cat_dong(&qcf_image::lam_sach(&xoay(k), dpi));
        let mut v: Vec<_> = dong.iter().map(|x| &x.anh).collect();
        // Dòng dài cho kết luận chắc hơn, lấy rải đều để không rơi hết vào một đoạn lạ
        v.sort_by_key(|a| Reverse(a.width().min(1500)));
        let buoc = (v.len() / SO_DONG).max(1);
        let v: Vec<_> = v.into_iter().step_by(buoc).take(SO_DONG).collect();
        d.push(diem(&tesseract::doc(cc, &v, luong)?));
    }
    Ok(chon(&d).map(|k| (k as i32, xoay(k))))
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn chi_xoay_khi_chac() {
        assert_eq!(chon(&[(41.0, 2), (31.0, 0), (91.0, 16), (40.0, 0)]), Some(2));
        assert_eq!(chon(&[(26.0, 0), (90.0, 20), (45.0, 1), (30.0, 0)]), Some(1));
        // Trang đang đúng chiều, trang mờ chiều nào cũng kém, trang chỉ có vài ký tự
        assert_eq!(chon(&[(95.0, 24), (43.0, 0), (39.0, 3), (33.0, 0)]), None);
        assert_eq!(chon(&[(50.0, 4), (40.0, 0), (62.0, 5), (30.0, 0)]), None);
        assert_eq!(chon(&[(30.0, 0), (76.0, 0), (40.0, 0), (30.0, 0)]), None);
        // Hai chiều cùng đọc được: không đoán
        assert_eq!(chon(&[(64.0, 6), (80.0, 7), (30.0, 0), (20.0, 0)]), None);
        // Bản quét có nhiều dòng quá nhỏ: điểm chung thấp nhưng số từ rõ vẫn nói chắc chiều nào đúng
        assert_eq!(chon(&[(72.9, 0), (83.3, 23), (52.1, 0), (31.5, 0)]), Some(1));
        assert_eq!(chon(&[(38.9, 4), (11.7, 0), (69.1, 12), (32.3, 0)]), Some(2));
        assert_eq!(chon(&[(38.9, 4), (11.7, 0), (46.0, 14), (32.3, 0)]), None);
        assert!(!dang_ngo(&[]));
    }
}
