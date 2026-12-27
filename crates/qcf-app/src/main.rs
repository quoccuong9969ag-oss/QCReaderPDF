//! QCReaderPDF: đọc bản quét tiếng Việt và sửa PDF, chạy hoàn toàn trên máy.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod doc_nen;
mod hinh;
mod loi;
mod nen;
mod sua_quet;
mod viec_phu;

#[cfg(windows)]
mod cua_so;
#[cfg(windows)]
mod nut;

#[cfg(windows)]
fn main() {
    cua_so::chay();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Cửa sổ app chỉ chạy trên Windows. Trên hệ khác, dùng lệnh qcf.");
}
