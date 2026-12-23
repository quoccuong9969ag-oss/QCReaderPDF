//! Chạy chức năng bằng lệnh và đo độ chính xác.
mod cham;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::{fs, path::{Path, PathBuf}};

#[derive(Parser)]
#[command(name = "qcf", version, author, about = "QCFineReaderPDF bằng dòng lệnh")]
struct Lenh {
    #[command(subcommand)]
    viec: Viec,
}

#[derive(Subcommand)]
enum Viec {
    /// Chấm các file kết quả OCR (*.json) theo bản chữ chuẩn trùng tên
    Bench {
        /// Thư mục bản chữ chuẩn
        #[arg(long, default_value = "mau_tong_hop")]
        chuan: PathBuf,
        /// Thư mục kết quả OCR
        #[arg(long)]
        ket_qua: PathBuf,
    },
}

fn doc<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    serde_json::from_str(&fs::read_to_string(p).with_context(|| format!("Không đọc được {}", p.display()))?)
        .with_context(|| format!("Sai định dạng {}", p.display()))
}

fn main() -> Result<()> {
    let Viec::Bench { chuan, ket_qua } = Lenh::parse().viec;
    let mut ten: Vec<PathBuf> = fs::read_dir(&ket_qua)?.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    ten.sort();
    if ten.is_empty() {
        bail!("Không có file kết quả nào trong {}", ket_qua.display());
    }
    let mut tong = cham::Diem::default();
    for p in &ten {
        let d = cham::cham(&doc(&chuan.join(p.file_name().unwrap()))?, &doc(p)?);
        println!("{}: {} lỗi ({} dấu), {} từ sai, {} lọt", p.file_stem().unwrap().to_string_lossy(), d.loi, d.loi_dau, d.tu_sai, d.tu_sai_lot);
        tong.cong(d);
    }
    println!("\nTổng {} trang, {} từ, {} ký tự", ten.len(), tong.tu, tong.ky_tu);
    println!("Lỗi ký tự: {}, trong đó lỗi dấu: {}", tong.loi, tong.loi_dau);
    println!("Từ sai: {}, không được đánh dấu: {} ({:.2}/1.000 từ)", tong.tu_sai, tong.tu_sai_lot, tong.tu_sai_lot as f64 * 1000.0 / tong.tu.max(1) as f64);
    println!("Từ bị đánh dấu: {}; ô bảng sót không cảnh báo: {}", tong.danh_dau, tong.o_sot);
    for (a, b) in &tong.lot {
        println!("  lọt: \"{a}\" -> \"{b}\"");
    }
    Ok(())
}
