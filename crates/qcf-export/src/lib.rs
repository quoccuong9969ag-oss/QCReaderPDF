//! Đọc một trang (lấy chữ có sẵn hoặc OCR), dựng bố cục và xuất ra TXT, Excel, Word.
pub mod bo_cuc;
pub mod trang;
pub mod qc;
mod xuat;
pub use bo_cuc::{bo_cuc, Doan, Khoi, KhoiBang, OChu};
pub use xuat::{ghi_txt, ghi_word, ghi_xlsx, thanh_txt};
