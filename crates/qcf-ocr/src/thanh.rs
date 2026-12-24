//! Bộ kiểm dấu thanh: mạng nhỏ tự huấn luyện, chỉ nhìn hình một từ rồi cho biết dấu thanh.
//! Hai engine đều đoán theo ngôn ngữ nên có thể cùng đọc "cẩn" thành "cần"; bộ này học trên âm tiết ngẫu nhiên nên không đoán.
use crate::{vietocr::loi, CongCu};
use anyhow::Result;
use image::{imageops, GrayImage, Luma};
use qcf_image::phong;
use ndarray::Array4;
use ort::{environment::Environment, session::Session, value::Tensor};

pub const CAO: u32 = 40;
pub const RONG: u32 = 160;

/// 0 không dấu, 1 sắc, 2 huyền, 3 hỏi, 4 ngã, 5 nặng.
const BANG: [&str; 5] = [
    "áắấéếíóốớúứýÁẮẤÉẾÍÓỐỚÚỨÝ",
    "àằầèềìòồờùừỳÀẰẦÈỀÌÒỒỜÙỪỲ",
    "ảẳẩẻểỉỏổởủửỷẢẲẨẺỂỈỎỔỞỦỬỶ",
    "ãẵẫẽễĩõỗỡũữỹÃẴẪẼỄĨÕỖỠŨỮỸ",
    "ạặậẹệịọộợụựỵẠẶẬẸỆỊỌỘỢỤỰỴ",
];

fn thanh_chu(c: char) -> usize {
    BANG.iter().position(|b| b.contains(c)).map_or(0, |i| i + 1)
}

/// Dấu thanh của từ. None nếu không phải một âm tiết: có số, có ký hiệu ở giữa, quá dài, hoặc có hai dấu.
pub fn thanh(s: &str) -> Option<usize> {
    let s = s.trim_matches(|c: char| !c.is_alphanumeric());
    let n = s.chars().count();
    if !(1..=7).contains(&n) || !s.chars().all(char::is_alphabetic) {
        return None;
    }
    let mut d = s.chars().map(thanh_chu).filter(|&t| t > 0);
    let t = d.next().unwrap_or(0);
    d.next().is_none().then_some(t)
}

/// Đưa ảnh cắt sát một từ về khung cố định, nền trắng bên phải.
pub fn khung(a: &GrayImage) -> GrayImage {
    let w = ((a.width() as f32 * CAO as f32 / a.height() as f32).round() as u32).clamp(8, RONG);
    let mut k = GrayImage::from_pixel(RONG, CAO, Luma([255]));
    imageops::replace(&mut k, &phong::doi_co(a, w, CAO, phong::Loc::Tuyen), 0, 0);
    k
}

/// Đổi dấu thanh tại đúng chữ cái đang mang dấu. None nếu từ chưa có dấu, vì không biết đặt vào đâu.
pub fn doi_thanh(s: &str, moi: usize) -> Option<String> {
    let i = s.chars().position(|c| thanh_chu(c) > 0)?;
    let c = s.chars().nth(i)?;
    let hang = BANG[thanh_chu(c) - 1].chars().position(|x| x == c)?;
    let c2 = if moi == 0 { "aăâeêioôơuưyAĂÂEÊIOÔƠUƯY" } else { BANG[moi - 1] }.chars().nth(hang)?;
    Some(s.chars().enumerate().map(|(j, x)| if j == i { c2 } else { x }).collect())
}

/// Hai từ chỉ khác nhau dấu thanh.
pub fn cung_goc(a: &str, b: &str) -> bool {
    let g = |s: &str| doi_thanh(s, 0).unwrap_or_else(|| s.to_string());
    g(a) == g(b)
}

/// Dưới mức này thì hình không ủng hộ dấu đã đọc.
const NGO: f32 = 0.5;
/// Trên mức này thì tin dấu mà hình cho thấy, khi hai engine đã lệch nhau.
const CHAC: f32 = 0.8;
/// Đổi chữ mà cả hai engine cùng đọc thì hình phải chắc hơn; chưa tới mức này chỉ đánh dấu.
const RAT_CHAC: f32 = 0.95;
/// Trên mức này thì coi như hình đã xác nhận dấu.
pub const RO: f32 = 0.9;

/// Hai engine đọc giống nhau nhưng một bên không chắc: thường là cùng nhầm dấu (ẩ thành ầ, ẳ thành ắ).
/// Chỉ cần đánh dấu khi hình không xác nhận được dấu.
pub fn kem_tin(tin: (f32, f32)) -> bool {
    tin.0 < 0.9 || tin.1 < 0.6
}

pub enum Xet {
    /// Hình khớp với dấu đã đọc.
    Khop,
    /// Hình không khớp nhưng chưa đủ chắc để đổi.
    Ngo,
    /// Hình cho thấy một dấu khác.
    Doi(String),
}

/// So dấu của từ đã chọn với xác suất từ hình. `khac` là hai cách đọc của hai engine khi lệch nhau, rỗng khi khớp.
pub fn xet(c: &str, khac: &[&str], p: &[f32; 6]) -> Option<Xet> {
    let t = thanh(c)?;
    if p[t] >= NGO {
        return (p[t] >= RO).then_some(Xet::Khop);
    }
    let m = (0..6).max_by(|&a, &b| p[a].total_cmp(&p[b]))?;
    if p[m] < if khac.is_empty() { RAT_CHAC } else { CHAC } {
        return Some(Xet::Ngo);
    }
    // Dấu mà một engine đã đọc thì chọn được ngay. Dấu không bên nào đọc phải rất chắc,
    // và không áp dụng cho chữ in hoa: dấu trên chữ hoa đậm bị dẹt, hình dễ nhầm hỏi với ngã
    let co = khac.iter().find(|k| thanh(k) == Some(m) && cung_goc(k, c)).map(|k| k.to_string());
    let hoa = c.chars().filter(|x| x.is_uppercase()).count() > 1;
    let moi = co.or_else(|| (p[m] >= RAT_CHAC && !hoa).then(|| doi_thanh(c, m)).flatten());
    Some(moi.map_or(Xet::Ngo, Xet::Doi))
}

pub struct KiemThanh(Session);

impl KiemThanh {
    pub(crate) fn nap(mt: &Environment, cc: &CongCu, luong: usize) -> Result<Self> {
        crate::vietocr::mo(mt, cc, "dau_thanh.onnx", luong).map(Self)
    }

    /// Xác suất sáu dấu cho từng ảnh cắt sát một từ.
    pub fn doc(&mut self, anh: &[GrayImage]) -> Result<Vec<[f32; 6]>> {
        let mut ra = Vec::with_capacity(anh.len());
        for lo in anh.chunks(32) {
            let x: Vec<f32> = lo.iter().flat_map(|a| khung(a).into_raw()).map(|v| 1.0 - v as f32 / 255.0).collect();
            let x = Array4::from_shape_vec((lo.len(), 1, CAO as usize, RONG as usize), x)?;
            let r = self.0.run(ort::inputs!["anh" => Tensor::from_array(x).map_err(loi)?]).map_err(loi)?;
            let p = r["thanh"].try_extract_array::<f32>().map_err(loi)?;
            ra.extend(p.rows().into_iter().map(|h| std::array::from_fn(|i| h[i])));
        }
        Ok(ra)
    }
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn nhan_thanh() {
        assert_eq!(["Quyển,", "cần", "binh", "NGHĨA", "lợn"].map(thanh), [Some(3), Some(2), Some(0), Some(4), Some(5)]);
        assert_eq!(["12", "A1", "Hòa-Bình", "hoàphí", ""].map(thanh), [None; 5]);
        assert_eq!(doi_thanh("cần", 3).as_deref(), Some("cẩn"));
        assert_eq!(doi_thanh("ĐỒ.", 0).as_deref(), Some("ĐÔ."));
        assert_eq!(doi_thanh("binh", 3), None);
    }

    #[test]
    fn mot_ben_khong_chac() {
        assert_eq!([(0.96, 0.92), (0.878, 0.93), (0.95, 0.38)].map(kem_tin), [false, true, true]);
    }

    #[test]
    fn xet_theo_hinh() {
        let p = |t: usize, v: f32| {
            let mut a = [(1.0 - v) / 5.0; 6];
            a[t] = v;
            a
        };
        let la = |x: Option<Xet>| match x {
            Some(Xet::Khop) => "khớp".to_string(),
            Some(Xet::Ngo) => "ngờ".into(),
            Some(Xet::Doi(s)) => s,
            None => "bỏ qua".into(),
        };
        assert_eq!(la(xet("cần", &[], &p(2, 0.97))), "khớp");
        assert_eq!(la(xet("cần", &[], &p(2, 0.7))), "bỏ qua");
        assert_eq!(la(xet("cần", &[], &p(3, 0.97))), "cẩn");
        assert_eq!(la(xet("cần", &[], &p(3, 0.9))), "ngờ");
        assert_eq!(la(xet("cần", &["cẩn", "cần"], &p(3, 0.9))), "cẩn");
        assert_eq!(la(xet("KIỂM", &["KIỀM", "KIỂM"], &p(4, 0.99))), "ngờ");
        assert_eq!(la(xet("hến", &["hến", "hền"], &p(3, 0.99))), "hển");
        assert_eq!(la(xet("hến", &["hến", "hền"], &p(3, 0.9))), "ngờ");
        // Từ không dấu: chỉ đổi khi một engine đã đọc ra chữ có dấu
        assert_eq!(la(xet("binh", &[], &p(3, 0.97))), "ngờ");
        assert_eq!(la(xet("binh", &["bỉnh"], &p(3, 0.97))), "bỉnh");
        assert_eq!(la(xet("AB128", &[], &p(3, 0.97))), "bỏ qua");
    }

    #[test]
    fn nap_lai_sau_khi_bo() {
        // App bỏ bộ đọc khi nghỉ để nhả RAM, lần OCR sau phải nạp lại được
        let cc = CongCu::tim();
        for _ in 0..2 {
            let mt = crate::vietocr::moi_truong(&cc).unwrap();
            KiemThanh::nap(&mt, &cc, 1).unwrap();
        }
    }
}
