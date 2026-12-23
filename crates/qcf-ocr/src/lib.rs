//! Kết quả OCR một trang. Hai engine và luật ghép làm ở giai đoạn 1.
use serde::{Deserialize, Serialize};

/// [x0, y0, x1, y1] theo điểm ảnh của ảnh trang gốc.
pub type Hop = [f32; 4];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tu {
    pub c: String,
    pub hop: Hop,
    /// Từ cần người soát.
    #[serde(default)]
    pub nghi: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KetQuaTrang {
    pub tu: Vec<Tu>,
    /// Vùng có mực mà không đọc được, hoặc chỗ đã bỏ từ.
    #[serde(default)]
    pub canh_bao: Vec<Hop>,
}
