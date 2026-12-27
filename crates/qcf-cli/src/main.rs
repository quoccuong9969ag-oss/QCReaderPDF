//! Chạy chức năng bằng lệnh và đo độ chính xác.
mod cham;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use std::{fs, path::{Path, PathBuf}};

#[derive(Parser)]
#[command(name = "qcf", version, author, about = "QCReaderPDF bằng dòng lệnh")]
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
    /// Chấm một kết quả OCR nhiều trang theo bản chữ chuẩn không có tọa độ, mỗi dòng một dòng chuẩn
    BenchDong {
        /// File chữ chuẩn
        chuan: PathBuf,
        /// Các file kết quả, theo thứ tự trang
        ket_qua: Vec<PathBuf>,
    },
    /// Xuất tài liệu ra file: đuôi .xlsx, .docx hoặc .txt. Trang quét được OCR trước
    Xuat { tep: PathBuf, ra: PathBuf },
    /// Trích thông tin lô và so kết quả với giới hạn
    Qc { tep: PathBuf },
    /// Xóa hẳn một vùng trên trang: mọi điểm ảnh và chữ trong vùng
    XoaVung {
        tep: PathBuf,
        trang: usize,
        /// x0,y0,x1,y1 tính bằng điểm, gốc ở góc trên trái
        vung: String,
        ra: PathBuf,
    },
    /// Tìm một cụm từ trong mọi file PDF của thư mục
    Tim { thu_muc: PathBuf, chu: String },
    /// So sánh hai file, ghi bản đối chiếu ra PDF
    SoSanh { a: PathBuf, b: PathBuf, ra: PathBuf },
    /// Mở file PDF hỏng hoặc có mật khẩu, kiểm từng trang và ghi ra file mới
    Cuu {
        tep: PathBuf,
        #[arg(long)]
        ra: Option<PathBuf>,
        #[arg(long)]
        mat_khau: Option<String>,
    },
    /// Đọc file PDF, PNG hoặc JPG; ghi kết quả JSON và TXT
    Ocr {
        tep: Vec<PathBuf>,
        /// Thư mục ghi kết quả
        #[arg(long, default_value = "ket_qua")]
        ra: PathBuf,
        /// Độ phân giải của ảnh; bỏ trống thì suy từ khổ A4
        #[arg(long)]
        dpi: Option<f32>,
        #[arg(long, default_value_t = 4)]
        luong: usize,
        /// Ghi thêm ảnh trang có khung dòng, từ nghi ngờ và cảnh báo
        #[arg(long)]
        anh: bool,
    },
}

fn doc<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    serde_json::from_str(&fs::read_to_string(p).with_context(|| format!("Không đọc được {}", p.display()))?)
        .with_context(|| format!("Sai định dạng {}", p.display()))
}

fn main() -> Result<()> {
    match Lenh::parse().viec {
        Viec::Bench { chuan, ket_qua } => bench(chuan, ket_qua),
        Viec::BenchDong { chuan, ket_qua } => bench_dong(chuan, ket_qua),
        Viec::Xuat { tep, ra } => {
            let b: Vec<_> = noi_dung(&tep)?.iter().map(qcf_export::bo_cuc).collect();
            match ra.extension().and_then(|e| e.to_str()) {
                Some("xlsx") => qcf_export::ghi_xlsx(&ra, &b),
                Some("docx") => qcf_export::ghi_word(&ra, &b),
                Some("txt") => qcf_export::ghi_txt(&ra, &b),
                _ => bail!("Chỉ xuất được .xlsx, .docx, .txt"),
            }
        }
        Viec::Qc { tep } => {
            let k = noi_dung(&tep)?;
            let l = qcf_export::qc::trich_lo(&k);
            for (n, t) in qcf_export::qc::TEN_TRUONG.iter().zip(&l.truong) {
                println!("{n}: {} [gốc: {}]{}", t.gia_tri, t.goc, if t.mo_ho { " (ngày/tháng?)" } else { "" });
            }
            for d in qcf_export::qc::kiem_gioi_han(&k) {
                println!("tr.{} {} | {} | {} | {:?}{}", d.trang + 1, d.chi_tieu, d.gioi_han, d.ket_qua, d.ket_luan, if d.nghi { " (chưa soát)" } else { "" });
            }
            Ok(())
        }
        Viec::XoaVung { tep, trang, vung, ra } => {
            let t = qcf_pdf::Pdf::mo(&qcf_ocr::CongCu::tim().pdfium)?.mo_tep(&tep)?;
            let v: Vec<f32> = vung.split(',').map(|s| s.trim().parse()).collect::<Result<_, _>>()?;
            let Ok(v) = <[f32; 4]>::try_from(v) else { bail!("Vùng cần đúng 4 số") };
            t.xoa_vung(trang.checked_sub(1).context("Trang đếm từ 1")?, v)?.luu(&ra, &[&tep])
        }
        Viec::Tim { thu_muc, chu } => {
            let pdf = qcf_pdf::Pdf::mo(&qcf_ocr::CongCu::tim().pdfium)?;
            let kim = qcf_export::tim::Kim::moi(&chu).context("Chưa có chữ cần tìm")?;
            let k = qcf_export::tim::tim_thu_muc(&pdf, &thu_muc, &kim, &|| false, &|_, _, v| {
                for t in v {
                    println!("{} | trang {} | {} chỗ | {}", t.tep.display(), t.trang + 1, t.so_cho, t.doan);
                }
            });
            println!("Đã tìm {} file; {} file còn trang chưa có chữ; {} không đọc được", k.so_tep, k.chua_ocr.len(), k.loi.len());
            Ok(())
        }
        Viec::SoSanh { a, b, ra } => {
            use qcf_export::so_sanh::{so_sanh, Ben};
            let pdf = qcf_pdf::Pdf::mo(&qcf_ocr::CongCu::tim().pdfium)?;
            let bd = std::time::Instant::now();
            let k = so_sanh(&Ben::mo(&pdf, &a)?, &Ben::mo(&pdf, &b)?, &|| false, &|_, _| {})?;
            for m in &k.muc {
                println!("{} | {} | {}", m.nhan_trang(), m.chu_a, m.chu_b);
            }
            println!("{} chỗ khác, {} cặp trang so theo hình, {:.1} giây", k.muc.len(), k.theo_hinh, bd.elapsed().as_secs_f32());
            k.ban_doi_chieu.luu(&ra, &[&a, &b])
        }
        Viec::Cuu { tep, ra, mat_khau } => {
            let (t, b) = qcf_pdf::Pdf::mo(&qcf_ocr::CongCu::tim().pdfium)?.mo_va_kiem(fs::read(&tep)?, mat_khau.as_deref())?;
            match b {
                Some(b) => println!("Hỏng: còn {} trang, mất ít nhất {}, thiếu nội dung ở trang {:?}, đoán thứ tự: {}, dựng từ ảnh: {}", b.so_trang, b.mat, b.thieu.iter().map(|i| i + 1).collect::<Vec<_>>(), b.doan_thu_tu, b.tu_anh),
                None => println!("Không thấy chỗ hỏng: {} trang", t.so_trang()),
            }
            ra.map_or(Ok(()), |r| t.luu(&r, &[&tep]))
        }
        Viec::Ocr { tep, ra, dpi, luong, anh } => ocr(tep, ra, dpi, luong, anh),
    }
}

/// Nội dung mọi trang của một file PDF: lấy chữ có sẵn, hoặc OCR. File .json là kết quả OCR đã lưu.
fn noi_dung(tep: &Path) -> Result<Vec<qcf_ocr::KetQuaTrang>> {
    let ds: Vec<PathBuf> = if tep.is_dir() { let mut v: Vec<_> = fs::read_dir(tep)?.filter_map(|e| Some(e.ok()?.path())).collect(); v.sort(); v } else { vec![tep.into()] };
    if ds.iter().any(|p| p.extension().is_some_and(|e| e == "json")) {
        return ds.iter().filter(|p| p.extension().is_some_and(|e| e == "json")).map(|p| { let mut k: qcf_ocr::KetQuaTrang = doc(p)?; k.doi_ti_le(0.24); Ok(k) }).collect();
    }
    let cc = qcf_ocr::CongCu::tim();
    let t = qcf_pdf::Pdf::mo(&cc.pdfium)?.mo_tep(tep)?;
    let mut may = None;
    (0..t.so_trang())
        .map(|i| {
            if !qcf_export::trang::can_ocr(&t, i)? {
                let mut k = qcf_export::trang::lay_chu(&t, i, &Default::default())?;
                qcf_export::trang::them_bang(&t, i, &mut k)?;
                return Ok(k);
            }
            if may.is_none() {
                may = Some(qcf_ocr::MayDoc::moi(cc.clone(), 4)?);
            }
            qcf_export::trang::ocr(may.as_mut().unwrap(), &t.ve_trang(i, qcf_export::trang::DPI)?)
        })
        .collect()
}

fn bench_dong(chuan: PathBuf, ket_qua: Vec<PathBuf>) -> Result<()> {
    let c = fs::read_to_string(&chuan)?;
    let c: Vec<&str> = c.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let trang: Vec<qcf_ocr::KetQuaTrang> = ket_qua.iter().map(|p| doc(p)).collect::<Result<_>>()?;
    let (d, cap) = cham::cham_dong(&c, &trang);
    for (a, b, l) in cap.iter().filter(|c| c.2 > 0) {
        println!("[{l}] {a}\n    {b}");
    }
    println!("{} dòng, {} từ, {} ký tự", c.len(), d.tu, d.ky_tu);
    println!("Lỗi ký tự: {}, trong đó lỗi dấu: {}", d.loi, d.loi_dau);
    println!("Từ sai: {}, không được đánh dấu: {}", d.tu_sai, d.tu_sai_lot);
    println!("Từ bị đánh dấu trên cả tài liệu: {} / {}", d.danh_dau, trang.iter().map(|t| t.tu.len()).sum::<usize>());
    for (a, b) in &d.lot {
        println!("  lọt: \"{a}\" -> \"{b}\"");
    }
    Ok(())
}

fn ocr(tep: Vec<PathBuf>, ra: PathBuf, dpi: Option<f32>, luong: usize, co_anh: bool) -> Result<()> {
    let cc = qcf_ocr::CongCu::tim();
    fs::create_dir_all(&ra)?;
    let mut may = qcf_ocr::MayDoc::moi(cc.clone(), luong)?;
    let mut pdf = None;
    for t in &tep {
        let ten = t.file_stem().context("Tên file trống")?.to_string_lossy().to_string();
        let la_pdf = t.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        let (mut tl, mut im_tep) = (None, vec![]);
        let so = if la_pdf {
            if pdf.is_none() {
                pdf = Some(qcf_pdf::Pdf::mo(&cc.pdfium)?);
            }
            tl = Some(pdf.as_ref().unwrap().mo_tep(t)?);
            tl.as_ref().unwrap().so_trang()
        } else {
            for i in qcf_image::tep::cac_trang(fs::read(t)?, &mut |a| {
                im_tep.push(a);
                Ok(())
            })? {
                println!("{ten}: không đọc được trang {}", i + 1);
            }
            im_tep.len()
        };
        for i in 0..so {
            let bd = std::time::Instant::now();
            let (im, d) = if la_pdf {
                (tl.as_ref().unwrap().ve_trang(i, 300.0)?, 300.0)
            } else {
                let im = std::mem::take(&mut im_tep[i]);
                let d = dpi.unwrap_or_else(|| (im.width().min(im.height()) as f32 / 8.27 / 10.0).round() * 10.0);
                (im, d)
            };
            let k = may.doc_trang(&im, d)?;
            if k.xoay != 0 {
                println!("  đã xoay {}° theo chiều kim đồng hồ", k.xoay * 90);
            }
            let ten = if la_pdf || so > 1 { format!("{ten}_{}", i + 1) } else { ten.clone() };
            fs::write(ra.join(format!("{ten}.json")), serde_json::to_string(&k)?)?;
            fs::write(ra.join(format!("{ten}.txt")), qcf_export::thanh_txt(&[qcf_export::bo_cuc(&k)]))?;
            if co_anh {
                let im = match k.xoay {
                    1 => image::imageops::rotate90(&im),
                    2 => image::imageops::rotate180(&im),
                    3 => image::imageops::rotate270(&im),
                    _ => im,
                };
                ve_ket_qua(im, &k).save(ra.join(format!("{ten}_xem.png")))?;
            }
            println!("{ten}: {} từ, {} đánh dấu, {} cảnh báo, {:.1} giây", k.tu.len(), k.tu.iter().filter(|t| t.nghi).count(), k.canh_bao.len(), bd.elapsed().as_secs_f32());
        }
    }
    Ok(())
}

fn ve_ket_qua(mut im: image::RgbImage, k: &qcf_ocr::KetQuaTrang) -> image::RgbImage {
    let mut khung = |h: &qcf_ocr::Hop, m: [u8; 3]| {
        let (w, c) = (im.width() as i32, im.height() as i32);
        let [x0, y0, x1, y1] = h.map(|v| v as i32);
        for x in x0..=x1 {
            for y in y0..=y1 {
                if (x - x0 < 3 || x1 - x < 3 || y - y0 < 3 || y1 - y < 3) && x >= 0 && y >= 0 && x < w && y < c {
                    im.put_pixel(x as u32, y as u32, image::Rgb(m));
                }
            }
        }
    };
    for t in &k.tu {
        khung(&t.hop, if t.nghi { [240, 170, 0] } else { [150, 220, 150] });
    }
    for c in &k.canh_bao {
        khung(c, [230, 0, 0]);
    }
    im
}

fn bench(chuan: PathBuf, ket_qua: PathBuf) -> Result<()> {
    let mut ten: Vec<PathBuf> = fs::read_dir(&ket_qua)?.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    ten.sort();
    if ten.is_empty() {
        bail!("Không có file kết quả nào trong {}", ket_qua.display());
    }
    let mut tong = cham::Diem::default();
    for p in &ten {
        let k: qcf_ocr::KetQuaTrang = doc(p)?;
        let d = cham::cham(&doc(&chuan.join(p.file_name().unwrap()))?, &k);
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
