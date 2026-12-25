//! Tìm một cụm từ trong nhiều file PDF.
use anyhow::Result;
use qcf_pdf::{Pdf, TaiLieu};
use std::{ops::Range, path::{Path, PathBuf}};

/// Bỏ dấu tiếng Việt; chữ khác giữ nguyên.
pub fn bo_dau(s: &str) -> String {
    const BANG: [(&str, char); 7] = [
        ("àáảãạăằắẳẵặâầấẩẫậ", 'a'), ("èéẻẽẹêềếểễệ", 'e'), ("ìíỉĩị", 'i'), ("òóỏõọôồốổỗộơờớởỡợ", 'o'), ("ùúủũụưừứửữự", 'u'), ("ỳýỷỹỵ", 'y'), ("đ", 'd'),
    ];
    s.chars()
        .filter(|c| !('\u{300}'..='\u{36F}').contains(c))
        .map(|c| if c.is_ascii() { c } else { BANG.iter().find(|b| b.0.contains(c)).map_or(c, |b| b.1) })
        .collect()
}

/// Cụm từ cần tìm. Không phân biệt hoa thường; gõ không dấu thì tìm cả chữ có dấu.
#[derive(Debug, Clone)]
pub struct Kim {
    chu: String,
    khong_dau: bool,
}

impl Kim {
    pub fn moi(s: &str) -> Option<Self> {
        let chu = s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        (!chu.is_empty()).then(|| Self { khong_dau: bo_dau(&chu) == chu, chu })
    }

    /// Các chỗ khớp, mỗi chỗ là một khoảng từ liền nhau. Tìm trong chuỗi nối mọi từ nên cụm vắt qua hai dòng vẫn thấy.
    pub fn tim<'a>(&self, tu: impl Iterator<Item = &'a str>) -> Vec<Range<usize>> {
        let (mut ca, mut dau) = (String::new(), vec![]);
        for t in tu {
            dau.push(ca.len());
            let t = t.to_lowercase();
            ca.push_str(&if self.khong_dau { bo_dau(&t) } else { t });
            ca.push(' ');
        }
        let mut ra = vec![];
        let mut vt = 0;
        while let Some(p) = ca[vt..].find(&self.chu) {
            let (a, b) = (vt + p, vt + p + self.chu.len());
            ra.push(dau.partition_point(|&d| d <= a) - 1..dau.partition_point(|&d| d < b));
            vt = b;
        }
        ra
    }
}

/// Một trang có cụm cần tìm.
#[derive(Debug, Clone, PartialEq)]
pub struct Thay {
    pub tep: PathBuf,
    pub trang: usize,
    pub so_cho: usize,
    /// Chỗ khớp đầu tiên kèm vài từ hai bên.
    pub doan: String,
}

/// Trả về các trang khớp và số trang không có chữ (bản quét chưa OCR).
pub fn tim_trong(t: &TaiLieu, tep: &Path, kim: &Kim, dung: &dyn Fn() -> bool) -> Result<(Vec<Thay>, usize)> {
    let (mut ra, mut trong) = (vec![], 0);
    for i in 0..t.so_trang() {
        if dung() {
            break;
        }
        let tu: Vec<String> = t.dong_tu(i)?.into_iter().flatten().map(|w| w.c).collect();
        trong += tu.is_empty() as usize;
        let cho = kim.tim(tu.iter().map(String::as_str));
        if let Some(c) = cho.first() {
            let (a, b) = (c.start.saturating_sub(5), (c.end + 7).min(tu.len()));
            let doan = format!("{}{}{}", if a > 0 { "… " } else { "" }, tu[a..b].join(" "), if b < tu.len() { " …" } else { "" });
            ra.push(Thay { tep: tep.into(), trang: i, so_cho: cho.len(), doan });
        }
    }
    Ok((ra, trong))
}

/// Mọi file PDF trong thư mục và thư mục con, xếp theo tên. Thư mục không đọc được thì bỏ qua và ghi vào `loi`.
pub fn ds_pdf(goc: &Path, loi: &mut Vec<PathBuf>, dung: &dyn Fn() -> bool) -> Vec<PathBuf> {
    let (mut ra, mut cho) = (vec![], vec![goc.to_path_buf()]);
    while let Some(d) = cho.pop() {
        if dung() {
            break;
        }
        let Ok(ds) = std::fs::read_dir(&d) else {
            loi.push(d);
            continue;
        };
        for m in ds.flatten() {
            // `file_type` không đi theo liên kết, nên không lặp vô hạn
            let Ok(k) = m.file_type() else { continue };
            let p = m.path();
            if k.is_dir() {
                cho.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                ra.push(p);
            }
        }
    }
    ra.sort();
    ra
}

#[derive(Debug, Default)]
pub struct TongKet {
    pub so_tep: usize,
    /// File còn trang không có chữ: có thể sót kết quả.
    pub chua_ocr: Vec<PathBuf>,
    /// File hoặc thư mục không đọc được.
    pub loi: Vec<PathBuf>,
    pub huy: bool,
}

/// Tìm trong cả thư mục. `bao` nhận (số file xong, tổng số file, kết quả mới).
pub fn tim_thu_muc(pdf: &Pdf, goc: &Path, kim: &Kim, dung: &dyn Fn() -> bool, bao: &dyn Fn(usize, usize, Vec<Thay>)) -> TongKet {
    let mut k = TongKet::default();
    let ds = ds_pdf(goc, &mut k.loi, dung);
    for (n, p) in ds.iter().enumerate() {
        if dung() {
            break;
        }
        match pdf.mo_tep(p).and_then(|t| tim_trong(&t, p, kim, dung)) {
            Ok((v, trong)) => {
                if trong > 0 {
                    k.chua_ocr.push(p.clone());
                }
                k.so_tep += 1;
                bao(n + 1, ds.len(), v);
            }
            Err(_) => k.loi.push(p.clone()),
        }
    }
    k.huy = dung();
    k
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn khop_tu() {
        let tu = ["Mã", "nguyên", "liệu:", "AB123456", "Độ", "ẩm", "0,9", "Đạt"];
        let t = |s: &str| Kim::moi(s).unwrap().tim(tu.into_iter());
        assert_eq!(t("nguyên liệu"), [1..3]);
        assert_eq!(t("NGUYEN lieu"), [1..3]);
        assert_eq!(t("ab1234"), [3..4]);
        assert_eq!(t("dat"), [7..8]);
        assert_eq!(t("độ ẩm 0,9"), [4..7]);
        // Đã gõ dấu thì phải đúng dấu
        assert!(t("nguyền").is_empty() && t("0.9").is_empty());
        assert!(Kim::moi("  ").is_none());
    }
}
