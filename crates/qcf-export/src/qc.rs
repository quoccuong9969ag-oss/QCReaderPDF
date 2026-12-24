//! Tính năng QC: hiểu nhiều kiểu ngày, trích thông tin lô, so kết quả với giới hạn.
//! Kết quả luôn kèm chữ gốc và luôn chờ người dùng xác nhận.
use crate::bo_cuc::{bo_cuc, noi, Khoi, KhoiBang};
use anyhow::{Context, Result};
use qcf_ocr::KetQuaTrang;
use std::path::Path;

// ---- Ngày ----

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ngay {
    Du { nam: i32, thang: u32, ngay: u32 },
    Thang { nam: i32, thang: u32 },
    Tuan { nam: i32, tuan: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NgayDoc {
    pub ngay: Ngay,
    pub goc: String,
    /// Ngày và tháng đổi chỗ cho nhau vẫn hợp lệ, như 08/07/2026. App đọc theo kiểu ngày trước.
    pub mo_ho: bool,
}

impl Ngay {
    pub fn chu(&self) -> String {
        match *self {
            Ngay::Du { nam, thang, ngay } => format!("{ngay:02}/{thang:02}/{nam}"),
            Ngay::Thang { nam, thang } => format!("tháng {thang:02}/{nam}"),
            Ngay::Tuan { nam, tuan } => format!("tuần {tuan} năm {nam}"),
        }
    }
    fn dung(self) -> Option<Self> {
        let ok = match self {
            Ngay::Du { nam, thang, ngay } => {
                let nhuan = nam % 4 == 0 && (nam % 100 != 0 || nam % 400 == 0);
                let cuoi = match thang {
                    2 => 28 + nhuan as u32,
                    4 | 6 | 9 | 11 => 30,
                    1..=12 => 31,
                    _ => 0,
                };
                (1990..2100).contains(&nam) && ngay >= 1 && ngay <= cuoi
            }
            Ngay::Thang { nam, thang } => (1990..2100).contains(&nam) && (1..=12).contains(&thang),
            Ngay::Tuan { nam, tuan } => (1990..2100).contains(&nam) && (1..=53).contains(&tuan),
        };
        ok.then_some(self)
    }
}

fn ten_thang(s: &str) -> Option<u32> {
    const T: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    let s = s.to_lowercase();
    if s == "sept" {
        return Some(9);
    }
    (s.len() >= 3).then(|| T.iter().position(|t| t.starts_with(&s)).map(|i| i as u32 + 1))?
}

/// Tìm ngày đầu tiên trong chuỗi.
pub fn tim_ngay(s: &str) -> Option<NgayDoc> {
    // Tách thành cụm số và cụm chữ, nhớ vị trí và phần ngăn cách ngay trước
    let mut cum: Vec<(String, usize, usize, String)> = vec![];
    let mut ngan = String::new();
    let mut loai = 0;
    for (i, c) in s.char_indices() {
        let l = if c.is_ascii_digit() { 1 } else if c.is_alphabetic() { 2 } else { 0 };
        if l == 0 {
            ngan.push(c);
        } else if l == loai {
            let m = cum.last_mut().unwrap();
            m.0.push(c);
            m.2 = i + c.len_utf8();
        } else {
            cum.push((c.to_string(), i, i + c.len_utf8(), std::mem::take(&mut ngan)));
        }
        loai = l;
    }
    let so = |k: usize| cum.get(k).and_then(|c| c.0.parse::<u32>().ok().filter(|_| c.0.is_ascii()));
    let dai = |k: usize| cum.get(k).map_or(0, |c| c.0.len());
    let nam = |k: usize| match (so(k), dai(k)) {
        (Some(n), 4) => Some(n as i32),
        (Some(n), 2) => Some(2000 + n as i32),
        _ => None,
    };
    let chu = |k: usize| cum.get(k).map(|c| c.0.to_lowercase()).unwrap_or_default();
    // Dấu ngăn giữa các phần của một ngày
    let gan = |k: usize| cum.get(k).is_some_and(|c| c.3.trim().chars().count() <= 1 && c.3.chars().count() <= 3 && c.3.trim().chars().all(|c| "/-.,".contains(c)));
    let ra = |n: Ngay, a: usize, b: usize, mo_ho: bool| Some(NgayDoc { ngay: n.dung()?, goc: s[cum[a].1..cum[b].2].to_string(), mo_ho });
    for k in 0..cum.len() {
        // Cụm số phải đứng riêng, không phải khúc giữa của "1.234.567" hay mã lô
        let rieng = |b: usize| {
            (k == 0 || !cum[k].3.is_empty()) && !matches!(cum[k].3.as_str(), "." | "," | "-" | "/") && cum.get(b + 1).is_none_or(|c| !matches!(c.3.as_str(), "" | "-" | "/") && !(matches!(c.3.as_str(), "." | ",") && c.0.is_ascii()))
        };
        // W26Y2026
        if chu(k) == "w" && chu(k + 2) == "y" {
            if let (Some(t), Some(n)) = (so(k + 1), nam(k + 3)) {
                if let Some(r) = ra(Ngay::Tuan { nam: n, tuan: t }, k, k + 3, false) {
                    return Some(r);
                }
            }
        }
        // ngày 08 tháng 07 năm 2026
        if chu(k + 1) == "tháng" && chu(k + 3) == "năm" {
            if let (Some(d), Some(t), Some(n)) = (so(k), so(k + 2), nam(k + 4)) {
                if let Some(r) = ra(Ngay::Du { nam: n, thang: t, ngay: d }, k, k + 4, false) {
                    return Some(r);
                }
            }
        }
        // 08-JUL-2026
        if let (Some(d), Some(t), Some(n)) = (so(k), ten_thang(&chu(k + 1)), nam(k + 2)) {
            if dai(k) <= 2 && gan(k + 1) && gan(k + 2) {
                if let Some(r) = ra(Ngay::Du { nam: n, thang: t, ngay: d }, k, k + 2, false) {
                    return Some(r);
                }
            }
        }
        if let Some(t) = ten_thang(&chu(k)) {
            // JUL 08, 2026
            if let (Some(d), Some(n)) = (so(k + 1), nam(k + 2)) {
                if dai(k + 1) <= 2 && dai(k + 2) == 4 && gan(k + 1) && gan(k + 2) {
                    if let Some(r) = ra(Ngay::Du { nam: n, thang: t, ngay: d }, k, k + 2, false) {
                        return Some(r);
                    }
                }
            }
            // 2026-JUL-08
            if k > 0 && dai(k - 1) == 4 && gan(k) && gan(k + 1) {
                if let (Some(n), Some(d)) = (nam(k - 1), so(k + 1)) {
                    if let Some(r) = ra(Ngay::Du { nam: n, thang: t, ngay: d }, k - 1, k + 1, false) {
                        return Some(r);
                    }
                }
            }
            // JUL 2026
            if let (Some(n), 4, true) = (nam(k + 1), dai(k + 1), gan(k + 1)) {
                if let Some(r) = ra(Ngay::Thang { nam: n, thang: t }, k, k + 1, false) {
                    return Some(r);
                }
            }
        }
        let cung = |a: usize, b: usize| {
            let g = |k: usize| cum.get(k).map(|c| c.3.trim().to_string()).unwrap_or_default();
            g(a) == g(b) && matches!(g(a).as_str(), "/" | "-" | ".") && gan(a) && gan(b)
        };
        if let (Some(a), Some(b), Some(c)) = (so(k), so(k + 1), so(k + 2)) {
            if cung(k + 1, k + 2) && rieng(k + 2) {
                // 2025/08/30
                if dai(k) == 4 && dai(k + 1) <= 2 && dai(k + 2) <= 2 {
                    if let Some(r) = ra(Ngay::Du { nam: a as i32, thang: b, ngay: c }, k, k + 2, false) {
                        return Some(r);
                    }
                }
                // 30/08/2025, hoặc 08/30/2025 khi chỉ có một cách hiểu
                if dai(k) <= 2 && dai(k + 1) <= 2 && dai(k + 2) == 4 {
                    let n = c as i32;
                    let xuoi = Ngay::Du { nam: n, thang: b, ngay: a }.dung();
                    let nguoc = Ngay::Du { nam: n, thang: a, ngay: b }.dung();
                    if let Some(x) = xuoi.or(nguoc) {
                        return ra(x, k, k + 2, xuoi.is_some() && nguoc.is_some() && a != b);
                    }
                }
            }
        }
        // 08/2026
        if let (Some(a), Some(b)) = (so(k), so(k + 1)) {
            if dai(k) <= 2 && dai(k + 1) == 4 && cum[k + 1].3 == "/" && rieng(k + 1) {
                if let Some(r) = ra(Ngay::Thang { nam: b as i32, thang: a }, k, k + 1, false) {
                    return Some(r);
                }
            }
        }
        // 20260708
        if let (Some(a), 8) = (so(k), dai(k)) {
            if rieng(k) {
                if let Some(r) = ra(Ngay::Du { nam: (a / 10000) as i32, thang: a / 100 % 100, ngay: a % 100 }, k, k, false) {
                    return Some(r);
                }
            }
        }
    }
    None
}

// ---- Trích thông tin lô ----

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Truong {
    /// Giá trị đưa ra Excel; người dùng sửa được.
    pub gia_tri: String,
    /// Chữ đúng như trên giấy.
    pub goc: String,
    pub trang: usize,
    pub mo_ho: bool,
    pub xac_nhan: bool,
}

pub const TEN_TRUONG: [&str; 5] = ["Tên hàng", "Số lô", "Ngày sản xuất", "Hạn dùng / ngày kiểm lại", "Nhà sản xuất"];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThongTinLo {
    pub truong: [Truong; 5],
}

const NHAN: [&[&str]; 5] = [
    &["name of product", "name of material", "product name", "material name", "item name", "tên nguyên liệu", "tên sản phẩm", "tên hàng", "tên mẫu", "commodity", "product description", "description of goods", "product", "material"],
    &["lot/batch number", "lot/batch no", "batch/lot no", "batch number", "lot number", "batch no", "lot no", "số lô sản xuất", "số lô sx", "số lô", "lô sx", "batch", "lot"],
    &["date of manufacturing", "date of manufacture", "manufacturing date", "manufactured date", "manufacture date", "manufactured on", "production date", "date of production", "mfg. date", "mfg date", "manufact. date", "manuf. date", "mfd", "ngày sản xuất", "nsx"],
    &["date of expiry", "expiration date", "expiry date", "exp. date", "exp date", "exp.", "retest date", "re-test date", "date of retest", "retest", "re-test", "re-evaluation date", "best before", "hạn sử dụng", "hạn dùng", "ngày kiểm lại", "ngày kiểm tra lại", "hd"],
    &["name of manufacturer", "manufacturer name", "manufactured by", "manufacturing site", "production and release site", "production site", "manufacturer", "nhà sản xuất", "cơ sở sản xuất", "produced by", "made by"],
];

fn chuan(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Nếu `s` mở đầu bằng nhãn thì trả về (độ dài nhãn, phần còn lại).
fn sau_nhan(s: &str, nhan: &[&str]) -> Option<(usize, String)> {
    let t = chuan(s);
    let g: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    nhan.iter()
        .filter(|n| t.starts_with(**n))
        .filter_map(|n| {
            let k = n.chars().count();
            let sau: String = g.chars().skip(k).collect();
            // Nhãn phải hết từ: "lot" không khớp "lotion"
            if sau.chars().next().is_some_and(char::is_alphanumeric) {
                return None;
            }
            Some((k, sau))
        })
        .max_by_key(|r| r.0)
}

/// Bỏ dấu hai chấm, chú thích song ngữ trong ngoặc hoặc sau gạch chéo ở đầu giá trị.
fn gia_tri(s: &str) -> String {
    let s = s.trim();
    let s = s.strip_prefix('.').unwrap_or(s).trim_start();
    // "Batch No. / Số lô: X", "Số lô (Batch No.): X"
    if s.starts_with(['/', '(', '-', '|']) || !s.starts_with(':') {
        if let Some((a, b)) = s.split_once(':') {
            if a.chars().count() < 40 {
                return b.trim().to_string();
            }
        }
    }
    let s = s.trim_start_matches([':', '.', ' ']);
    let s = if s.starts_with('/') || (s.starts_with('(') && s.ends_with(')')) { "" } else { s };
    s.trim().to_string()
}

pub fn trich_lo(trang: &[KetQuaTrang]) -> ThongTinLo {
    let mut ra = ThongTinLo::default();
    let mut diem = [0usize; 5];
    let mut dat = |i: usize, d: usize, v: &str, tr: usize| {
        let v = v.trim().trim_matches(|c| ":;,".contains(c)).trim();
        if v.is_empty() || d <= diem[i] || !v.chars().any(char::is_alphanumeric) {
            return;
        }
        // Giá trị lại là một nhãn khác thì không phải giá trị
        if NHAN.iter().any(|n| sau_nhan(v, n).is_some_and(|(k, sau)| k >= 5 && (sau.trim().is_empty() || sau.trim_start().starts_with([':', '.', '/', '('])))) {
            return;
        }
        let mut t = Truong { gia_tri: v.into(), goc: v.into(), trang: tr, ..Default::default() };
        match i {
            // Số lô phải có chữ số
            1 if !v.chars().any(|c| c.is_ascii_digit()) => return,
            // Nhiều lô cách nhau bằng dấu phẩy thì giữ cả danh sách
            1 if v.contains(',') && v.split(',').all(|p| p.trim().split(' ').count() == 1 && p.chars().any(|c| c.is_ascii_digit())) => {}
            1 => t.gia_tri = v.split_whitespace().next().unwrap().trim_end_matches([',', ';', '.']).into(),
            2 | 3 => match tim_ngay(v) {
                Some(n) => {
                    t.gia_tri = n.ngay.chu();
                    t.mo_ho = n.mo_ho;
                    t.goc = n.goc;
                }
                // Đúng nhãn nhưng không hiểu ngày: để trống cho người dùng gõ, vẫn giữ chữ gốc
                None if v.chars().any(|c| c.is_ascii_digit()) => t.gia_tri = String::new(),
                None => return,
            },
            _ => {}
        }
        diem[i] = d;
        ra.truong[i] = t;
    };
    for (tr, k) in trang.iter().enumerate() {
        // Nhãn đứng một mình ở dòng trên, giá trị ở khối ngay dưới, như "Manufacturing site"
        let mut cho: Option<(usize, usize)> = None;
        for b in bo_cuc(k) {
            if let (Some((i, k)), Khoi::Doan(d)) = (cho.take(), &b) {
                dat(i, k, &d.dong[0].iter().map(|m| noi(m)).collect::<Vec<_>>().join(" "), tr);
            }
            match b {
                Khoi::Doan(d) => {
                    if let [h] = &d.dong[..] {
                        if let [m] = &h[..] {
                            cho = NHAN.iter().enumerate().find_map(|(i, n)| sau_nhan(&noi(m), n).filter(|r| r.0 >= 8 && r.1.trim_matches([':', ' ']).is_empty()).map(|r| (i, r.0)));
                        }
                    }
                    for h in &d.dong {
                        let m: Vec<String> = h.iter().map(|m| noi(m)).collect();
                        hang(&m, tr, &mut dat);
                        // Nhãn nằm giữa một dòng dài: "Batch No.: A1 Mfg. Date: ..."
                        for s in &m {
                            giua_dong(s, tr, &mut dat);
                        }
                    }
                }
                Khoi::Bang(b) => {
                    let o = |h: usize, c: usize| b.o.iter().find(|o| o.h0 == h && o.c0 == c).map(|o| o.dong.iter().map(|d| noi(d)).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                    for h in 0..b.hang {
                        let m: Vec<String> = (0..b.cot).map(|c| o(h, c)).filter(|s| !s.is_empty()).collect();
                        hang(&m, tr, &mut dat);
                        // Nhãn là tiêu đề cột, giá trị nằm ngay dưới
                        if h + 1 < b.hang {
                            for c in 0..b.cot {
                                for (i, n) in NHAN.iter().enumerate() {
                                    if let Some((k, sau)) = sau_nhan(&o(h, c), n) {
                                        if gia_tri(&sau).is_empty() {
                                            dat(i, k, &o(h + 1, c), tr);
                                        }
                                    }
                                }
                            }
                        }
                        for s in &m {
                            giua_dong(s, tr, &mut dat);
                        }
                    }
                }
            }
        }
    }
    ra
}

/// Điểm cao hơn thắng: có dấu hai chấm hoặc nằm ô bên phải thì đáng tin hơn, nhãn dài đáng tin hơn nhãn ngắn.
fn hang(m: &[String], tr: usize, dat: &mut impl FnMut(usize, usize, &str, usize)) {
    for (j, s) in m.iter().enumerate() {
        for (i, n) in NHAN.iter().enumerate() {
            let Some((k, sau)) = sau_nhan(s, n) else { continue };
            let v = gia_tri(&sau);
            if !v.is_empty() {
                // Nhãn ngắn như "Product" mà không có dấu hai chấm thường là câu văn
                if sau.contains(':') || k >= 8 {
                    dat(i, k + 30 * sau.contains(':') as usize, &v, tr);
                }
            } else if let Some(p) = m[j + 1..].iter().find(|p| i != 0 || p.chars().any(char::is_alphabetic)) {
                // Tên hàng có thể đứng sau mã hàng chỉ gồm chữ số
                dat(i, k + 25, p.trim_start_matches([':', ' ']), tr);
            }
        }
    }
}

fn giua_dong(s: &str, tr: usize, dat: &mut impl FnMut(usize, usize, &str, usize)) {
    // Các vị trí bắt đầu từ có nhãn kèm dấu hai chấm
    let tu: Vec<&str> = s.split_whitespace().collect();
    let mut vt: Vec<(usize, usize, usize)> = vec![]; // từ thứ mấy, trường, độ dài nhãn
    for a in 0..tu.len() {
        let con = tu[a..].join(" ");
        for (i, n) in NHAN.iter().enumerate() {
            if let Some((k, sau)) = sau_nhan(&con, n) {
                if sau.trim_start_matches(['.', ' ']).starts_with(':') && vt.last().is_none_or(|v| v.0 + 3 < a || v.1 != i) {
                    vt.push((a, i, k));
                }
            }
        }
    }
    for (x, &(a, i, k)) in vt.iter().enumerate() {
        let b = vt.get(x + 1).map_or(tu.len(), |v| v.0);
        if b > a {
            let con = tu[a..b].join(" ");
            if let Some((_, sau)) = sau_nhan(&con, NHAN[i]) {
                dat(i, k + 28, &gia_tri(&sau), tr);
            }
        }
    }
}

/// Một dòng Excel cho mỗi tài liệu, kèm một dòng tiêu đề.
pub fn ghi_lo(p: &Path, ds: &[(String, ThongTinLo)]) -> Result<()> {
    use rust_xlsxwriter::{Color, Format, FormatBorder, Workbook};
    let mut w = Workbook::new();
    let s = w.add_worksheet();
    s.set_name("Thông tin lô")?;
    let f = Format::new().set_font_name("Arial").set_font_size(10).set_border(FormatBorder::Thin);
    let dam = f.clone().set_bold();
    let vang = f.clone().set_background_color(Color::RGB(0xFFF2A8));
    for (c, t) in TEN_TRUONG.iter().chain(&["File nguồn", "Trạng thái xác nhận", "Ngày sản xuất (chữ gốc)", "Hạn dùng / kiểm lại (chữ gốc)"]).enumerate() {
        s.write_string_with_format(0, c as u16, *t, &dam)?;
    }
    for (h, (ten, l)) in ds.iter().enumerate() {
        let h = h as u32 + 1;
        for (c, t) in l.truong.iter().enumerate() {
            s.write_string_with_format(h, c as u16, &t.gia_tri, if t.xac_nhan { &f } else { &vang })?;
        }
        let thieu: Vec<&str> = l.truong.iter().zip(TEN_TRUONG).filter(|(t, _)| !t.xac_nhan).map(|(_, n)| n).collect();
        s.write_string_with_format(h, 5, ten, &f)?;
        if thieu.is_empty() {
            s.write_string_with_format(h, 6, "Đã xác nhận", &f)?;
        } else {
            s.write_string_with_format(h, 6, format!("Chưa xác nhận: {}", thieu.join(", ")), &vang)?;
        }
        s.write_string_with_format(h, 7, &l.truong[2].goc, &f)?;
        s.write_string_with_format(h, 8, &l.truong[3].goc, &f)?;
    }
    for (c, r) in [32, 20, 16, 24, 36, 30, 32, 24, 28].iter().enumerate() {
        s.set_column_width(c as u16, *r)?;
    }
    w.save(p).with_context(|| format!("Không ghi được {}", p.display()))?;
    Ok(())
}

// ---- So kết quả với giới hạn ----

#[derive(Debug, Clone, PartialEq)]
pub enum KetLuan {
    Dat,
    Ngoai,
    /// Không đủ chắc để so; người dùng phải tự xem.
    KhongSo(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DongKiem {
    pub trang: usize,
    pub chi_tieu: String,
    pub gioi_han: String,
    pub ket_qua: String,
    pub ket_luan: KetLuan,
    /// Trong hàng còn từ chưa soát.
    pub nghi: bool,
}

/// Một số đọc được, kèm mọi cách hiểu dấu phẩy và dấu chấm.
#[derive(Debug, Clone, PartialEq)]
struct So {
    gt: Vec<f64>,
    /// Dấu so sánh đứng ngay trước: < ≤ > ≥ hoặc trống.
    dau: char,
    don_vi: String,
    tu: usize,
    den: usize,
}

fn hieu_so(s: &str) -> Vec<f64> {
    let (cham, phay) = (s.matches('.').count(), s.matches(',').count());
    let doc = |tp: Option<char>| -> Option<f64> {
        s.chars().filter(|c| c.is_ascii_digit() || Some(*c) == tp).map(|c| if Some(c) == tp { '.' } else { c }).collect::<String>().parse().ok()
    };
    let ba_so = |d: char| s.split(d).skip(1).all(|p| p.len() == 3) && !s.starts_with('0');
    let mut v = match (cham, phay) {
        (0, 0) => vec![doc(None)],
        (1, 0) if !ba_so('.') => vec![doc(Some('.'))],
        (0, 1) if !ba_so(',') => vec![doc(Some(','))],
        // "1.234": có thể là 1,234 hoặc một nghìn hai trăm ba tư
        (1, 0) => vec![doc(Some('.')), doc(None)],
        (0, 1) => vec![doc(Some(',')), doc(None)],
        (_, 0) | (0, _) => vec![doc(None)],
        _ => vec![doc(s.chars().rev().find(|c| matches!(c, '.' | ',')))],
    };
    v.dedup();
    v.into_iter().flatten().collect()
}

fn cac_so(s: &str) -> Vec<So> {
    let c: Vec<char> = s.chars().collect();
    let mut ra = vec![];
    let mut i = 0;
    while i < c.len() {
        if !c[i].is_ascii_digit() || (i > 0 && c[i - 1].is_alphabetic()) {
            // Bỏ cả mã như "C70"
            if c[i].is_alphabetic() {
                while i < c.len() && (c[i].is_alphanumeric() || (matches!(c[i], '.' | ',') && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(char::is_ascii_digit))) {
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        let tu = i;
        while i < c.len() && (c[i].is_ascii_digit() || (matches!(c[i], '.' | ',') && c.get(i + 1).is_some_and(char::is_ascii_digit))) {
            i += 1;
        }
        let den = i;
        let so: String = c[tu..den].iter().collect();
        let dau = c[..tu].iter().rev().find(|c| !c.is_whitespace()).copied().filter(|c| "<>≤≥".contains(*c)).unwrap_or(' ');
        let mut j = den;
        while j < c.len() && c[j] == ' ' {
            j += 1;
        }
        let mut dv: String = c[j..].iter().take_while(|c| c.is_alphabetic() || matches!(c, '%' | '/' | '°' | 'µ')).collect::<String>().to_lowercase();
        if !["%", "ppm", "ppb", "mg", "g", "kg", "ml", "l", "mm", "µm", "μm", "°c", "cfu", "eu", "iu", "mg/g", "g/ml", "mg/ml", "cfu/g", "eu/mg", "iu/mg", "µg/mg", "μg/mg"].contains(&dv.as_str()) {
            dv.clear();
        }
        ra.push(So { gt: hieu_so(&so), dau, don_vi: dv, tu, den });
    }
    ra
}

type Khoang = (Option<(So, bool)>, Option<(So, bool)>); // dưới, trên; bool: gồm cả mốc

fn gioi_han(s: &str) -> Option<Khoang> {
    let t = chuan(s).replace("<=", "≤").replace(">=", "≥").replace("< =", "≤").replace("> =", "≥");
    // OCR hay dính chữ vào số: "max0.4"
    let t = ["max", "min", "nmt", "nlt"].iter().fold(t, |t, w| match t.strip_prefix(w) {
        Some(s) if s.starts_with(|c: char| c.is_ascii_digit()) => format!("{w} {s}"),
        _ => t,
    });
    let so = cac_so(&t);
    let co = |ds: &[&str]| ds.iter().any(|d| t.contains(d));
    let c: Vec<char> = t.chars().collect();
    if so.len() == 2 && so[0].dau == ' ' && so[1].dau == ' ' {
        let giua: String = c[so[0].den..so[1].tu].iter().collect();
        let giua = giua.replace(so[0].don_vi.as_str(), "");
        match giua.trim() {
            "-" | "–" | "~" | "to" | "đến" | "÷" | "..." | "and" | "và" => {
                let mut a = so[0].clone();
                if a.don_vi.is_empty() {
                    a.don_vi = so[1].don_vi.clone();
                }
                return Some((Some((a, true)), Some((so[1].clone(), true))));
            }
            "±" => {
                let [x, d] = [&so[0], &so[1]];
                if x.gt.len() == 1 && d.gt.len() == 1 {
                    let m = |v: f64| So { gt: vec![v], ..x.clone() };
                    return Some((Some((m(x.gt[0] - d.gt[0]), true)), Some((m(x.gt[0] + d.gt[0]), true))));
                }
            }
            _ => {}
        }
        return None;
    }
    // Hai phía viết bằng dấu: "≥ 98.0% ≤ 102.0%"
    if so.len() == 2 {
        let (mut d, mut tr) = (None, None);
        for x in &so {
            match x.dau {
                '>' | '≥' => d = Some((x.clone(), x.dau == '≥')),
                '<' | '≤' => tr = Some((x.clone(), x.dau == '≤')),
                _ => return None,
            }
        }
        return (d.is_some() && tr.is_some()).then_some((d, tr));
    }
    let [x] = &so[..] else { return None };
    let x = x.clone();
    match x.dau {
        '<' => return Some((None, Some((x, false)))),
        '≤' => return Some((None, Some((x, true)))),
        '>' => return Some((Some((x, false)), None)),
        '≥' => return Some((Some((x, true)), None)),
        _ => {}
    }
    if co(&["not more than", "nmt", "no more than", "max", "≦", "không quá", "không lớn hơn", "không được quá", "tối đa", "less than or equal"]) {
        Some((None, Some((x, true))))
    } else if co(&["not less than", "nlt", "no less than", "min", "≧", "không ít hơn", "không nhỏ hơn", "không dưới", "không được dưới", "tối thiểu", "at least"]) {
        Some((Some((x, true)), None))
    } else if co(&["less than", "nhỏ hơn", "dưới", "below"]) {
        Some((None, Some((x, false))))
    } else if co(&["more than", "greater than", "lớn hơn", "trên"]) {
        Some((Some((x, false)), None))
    } else {
        None
    }
}

/// So một kết quả với một giới hạn. Chỗ nào không chắc thì trả về KhongSo, không đoán.
pub fn so_ket_qua(gh: &str, kq: &str) -> KetLuan {
    use KetLuan::*;
    if kq.trim().is_empty() {
        return KhongSo("không đọc được kết quả");
    }
    let Some((duoi, tren)) = gioi_han(gh) else { return KhongSo("giới hạn không phải dạng số") };
    let so = cac_so(&chuan(kq));
    let [x] = &so[..] else {
        return KhongSo(if so.is_empty() { "kết quả không có số" } else { "kết quả có nhiều số" });
    };
    // Tập kết luận của mọi cách hiểu dấu phẩy, dấu chấm; khác nhau thì không so
    let mut kl: Vec<KetLuan> = vec![];
    for v in &x.gt {
        let mot = |m: &(So, bool), la_tren: bool| -> Vec<KetLuan> {
            if !m.0.don_vi.is_empty() && !x.don_vi.is_empty() && m.0.don_vi != x.don_vi {
                return vec![KhongSo("khác đơn vị")];
            }
            m.0.gt
                .iter()
                .map(|g| {
                    let trong = if la_tren { v < g || (m.1 && v == g) } else { v > g || (m.1 && v == g) };
                    match x.dau {
                        ' ' => if trong { Dat } else { Ngoai },
                        // "< 10": giá trị thật nằm dưới 10
                        '<' | '≤' if la_tren => if v <= g { Dat } else { KhongSo("kết quả chỉ là một khoảng") },
                        '>' | '≥' if !la_tren => if v >= g { Dat } else { KhongSo("kết quả chỉ là một khoảng") },
                        _ => KhongSo("kết quả chỉ là một khoảng"),
                    }
                })
                .collect()
        };
        let mut a: Vec<KetLuan> = vec![Dat];
        for (m, t) in [(&duoi, false), (&tren, true)] {
            if let Some(m) = m {
                let b = mot(m, t);
                a = a.iter().flat_map(|p| b.iter().map(move |q| match (p, q) {
                    (Ngoai, _) | (_, Ngoai) => Ngoai,
                    (KhongSo(l), _) | (_, KhongSo(l)) => KhongSo(l),
                    _ => Dat,
                })).collect();
            }
        }
        kl.extend(a);
    }
    match kl.first() {
        Some(k) if kl.iter().all(|x| x == k) => k.clone(),
        Some(_) => KhongSo("dấu phẩy, dấu chấm có hai cách hiểu"),
        None => KhongSo("không đọc được số"),
    }
}

pub fn kiem_gioi_han(trang: &[KetQuaTrang]) -> Vec<DongKiem> {
    struct Cot {
        chi_tieu: usize,
        gioi_han: usize,
        tren: Option<usize>,
        ket_qua: usize,
    }
    let bang: Vec<(usize, KhoiBang)> = trang.iter().enumerate().flat_map(|(tr, k)| bo_cuc(k).into_iter().filter_map(move |b| if let Khoi::Bang(b) = b { Some((tr, b)) } else { None })).collect();
    let o = |b: &KhoiBang, h: usize, c: usize| b.o.iter().position(|o| o.h0 <= h && h < o.h1 && o.c0 <= c && c < o.c1);
    let chu = |b: &KhoiBang, h: usize, c: usize| o(b, h, c).map(|i| b.o[i].dong.iter().map(|d| noi(d)).collect::<Vec<_>>().join(" ")).unwrap_or_default();
    // Hàng tiêu đề của từng bảng; có thể không nằm ở đầu bảng
    let tieu_de = |b: &KhoiBang| {
        let tim = |h: usize, ds: &[&str]| (0..b.cot).find(|&c| {
            let t = chuan(&chu(b, h, c));
            t.chars().count() < 60 && ds.iter().any(|d| t.contains(d))
        });
        // Giới hạn nằm trong một cột, hoặc tách hai cột Minimum và Maximum
        let (h, gioi_han, tren, ket_qua) = (0..b.hang).find_map(|h| {
            let k = tim(h, &["result", "kết quả"])?;
            if let Some(g) = tim(h, &["specification", "tiêu chuẩn", "acceptance criteria", "limit", "giới hạn", "yêu cầu", "standard"]).filter(|g| *g != k) {
                return Some((h, g, None, k));
            }
            let (a, b) = (tim(h, &["minimum", "tối thiểu"])?, tim(h, &["maximum", "tối đa"])?);
            (a != b && a != k && b != k).then_some((h, a, Some(b), k))
        })?;
        let chi_tieu = tim(h, &["test", "chỉ tiêu", "parameter", "item", "phép thử", "characteristic"]).filter(|c| *c != gioi_han && *c != ket_qua).unwrap_or(0);
        Some((h + 1, Cot { chi_tieu, gioi_han, tren, ket_qua }))
    };
    let co: Vec<Option<(usize, Cot)>> = bang.iter().map(|b| tieu_de(&b.1)).collect();
    if co.iter().all(Option::is_none) {
        return vec![];
    }
    // Bảng sang trang không lặp lại tiêu đề: tìm cột nằm đúng chỗ đó trên giấy, theo bảng có tiêu đề gần nhất
    let mep = |b: &KhoiBang, c: usize| {
        let l = b.trai + b.rong[..c].iter().sum::<f32>();
        (l, l + b.rong[c])
    };
    let theo = |i: usize| -> Option<(usize, Cot)> {
        let b = &bang[i].1;
        if !b.co_ke {
            return None;
        }
        let (j, m) = (0..i).rev().chain(i + 1..bang.len()).find_map(|j| co[j].as_ref().filter(|_| bang[j].1.co_ke).map(|c| (j, &c.1)))?;
        let tim = |c: usize| {
            let (l, r) = mep(&bang[j].1, c);
            (0..b.cot).find(|&c| {
                let (a, b) = mep(b, c);
                (a - l).abs() < 10.0 && (b - r).abs() < 10.0
            })
        };
        let tren = match m.tren {
            Some(c) => Some(tim(c)?),
            None => None,
        };
        Some((0, Cot { chi_tieu: tim(m.chi_tieu).unwrap_or(0), gioi_han: tim(m.gioi_han)?, tren, ket_qua: tim(m.ket_qua)? }))
    };
    let mut ra = vec![];
    for (i, (tr, b)) in bang.iter().enumerate() {
        let ghep = if co[i].is_none() { theo(i) } else { None };
        let Some((dau, c)) = co[i].as_ref().or(ghep.as_ref()) else {
            if b.co_ke && b.cot >= 3 {
                ra.push(DongKiem { trang: *tr, chi_tieu: format!("Bảng ở trang {}", tr + 1), gioi_han: String::new(), ket_qua: String::new(), ket_luan: KetLuan::KhongSo("không rõ cột giới hạn và cột kết quả"), nghi: true });
            }
            continue;
        };
        for h in *dau..b.hang {
            let (mut g, q) = (chu(b, h, c.gioi_han), chu(b, h, c.ket_qua));
            if let Some(t) = c.tren {
                let tr = chu(b, h, t);
                let so = |s: &str| s.trim().chars().next().is_some_and(|c| c.is_ascii_digit());
                let a = if so(&g) { format!("≥ {}", g.trim()) } else { g.trim().to_string() };
                let b = if so(&tr) { format!("≤ {}", tr.trim()) } else { tr.trim().to_string() };
                g = format!("{a} {b}").trim().to_string();
            }
            if g.trim().is_empty() && q.trim().is_empty() || o(b, h, c.gioi_han) == o(b, h, c.ket_qua) {
                continue;
            }
            let nghi = [Some(c.gioi_han), c.tren, Some(c.ket_qua)].iter().flatten().filter_map(|&c| o(b, h, c)).any(|i| b.o[i].dong.iter().flatten().any(|w| w.nghi));
            ra.push(DongKiem { trang: *tr, chi_tieu: chu(b, h, c.chi_tieu), ket_luan: so_ket_qua(&g, &q), gioi_han: g, ket_qua: q, nghi });
        }
    }
    ra
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn nhieu_kieu_ngay() {
        for (s, v, mh) in [
            ("08-JUL-2026", "08/07/2026", false),
            ("2025/08/30", "30/08/2025", false),
            ("W26Y2026", "tuần 26 năm 2026", false),
            ("Mfg: 08/07/2026.", "08/07/2026", true),
            ("30.08.2025", "30/08/2025", false),
            ("08/30/2025", "30/08/2025", false),
            ("July 8, 2026", "08/07/2026", false),
            ("8 Jul 26", "08/07/2026", false),
            ("Hà Nội, ngày 24 tháng 12 năm 2026", "24/12/2026", false),
            ("2026-Jul-08", "08/07/2026", false),
            ("JUL 2028", "tháng 07/2028", false),
            ("07/2028", "tháng 07/2028", false),
            ("20260708", "08/07/2026", false),
        ] {
            let n = tim_ngay(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!((n.ngay.chu().as_str(), n.mo_ho), (v, mh), "{s}");
        }
        for s in ["31/02/2026", "1.234.567", "IN000123", "98.0-102.0", "W60Y2026", "L100000001", "Rev. 2/2026-05-1", "13"] {
            assert_eq!(tim_ngay(s), None, "{s}");
        }
    }

    #[test]
    fn so_voi_gioi_han() {
        use KetLuan::*;
        for (g, k, r) in [
            ("98.0 - 102.0%", "99.5%", Dat),
            ("98.0 - 102.0%", "102.1 %", Ngoai),
            ("98,0 đến 102,0", "97,9", Ngoai),
            ("≤ 0.5%", "0.5%", Dat),
            ("< 0.5%", "0.5%", Ngoai),
            ("NMT 10 ppm", "<10 ppm", Dat),
            ("Không quá 0,9", "0.90", Dat),
            ("Not less than 900 µg/mg", "912", Dat),
            ("250 ± 5", "256", Ngoai),
            ("<= 0,5", "0,1", Dat),
            ("max0.4", "0.2", Dat),
            ("max. 3 NTU", "3.4", Ngoai),
            ("≥ 7.00 ≤ 11.00", "9.12 %", Dat),
            ("≥ 98.0% ≤ 102.0%", "100.2%", Dat),
        ] {
            assert_eq!(so_ket_qua(g, k), r, "{g} | {k}");
        }
        for (g, k) in [("White powder", "White powder"), ("≤ 0.5%", "ND"), ("≤ 0.5%", ""), ("≤ 0.5%", "10 ppm"), ("NLT 95%", "<98%"), ("≤ 2", "1.234"), ("≤ 0.5", "0.1; 0.2"), ("≤ 0,2", "<i0,1")] {
            assert!(matches!(so_ket_qua(g, k), KhongSo(_)), "{g} | {k}");
        }
    }

    fn trang(ds: &[(&str, f32, f32)]) -> KetQuaTrang {
        let mut k = KetQuaTrang::default();
        for (d, &(s, x, y)) in ds.iter().enumerate() {
            let mut x = x;
            for w in s.split(' ') {
                let r = w.chars().count() as f32 * 6.0;
                k.tu.push(qcf_ocr::Tu { c: w.into(), hop: [x, y, x + r, y + 10.0], dong: d, ..Default::default() });
                x += r + 4.0;
            }
        }
        k
    }

    #[test]
    fn trich_thong_tin_lo() {
        let t = trich_lo(&[trang(&[
            ("CERTIFICATE OF ANALYSIS", 200.0, 20.0),
            ("Product Name", 50.0, 50.0), (": Amoxicillin Trihydrate", 200.0, 50.0),
            ("Batch No. / Số lô: IN000123", 50.0, 70.0),
            ("Mfg. Date: 08-JUL-2026 Retest Date: W26Y2030", 50.0, 90.0),
            ("Manufacturer: Công ty A", 50.0, 110.0),
            ("Product complies with BP", 50.0, 200.0),
        ])]);
        let v: Vec<&str> = t.truong.iter().map(|t| t.gia_tri.as_str()).collect();
        assert_eq!(v, ["Amoxicillin Trihydrate", "IN000123", "08/07/2026", "tuần 26 năm 2030", "Công ty A"]);
        assert_eq!(t.truong[2].goc, "08-JUL-2026");
        assert!(t.truong.iter().all(|t| !t.xac_nhan));
        assert_eq!(trich_lo(&[trang(&[("Không có gì ở đây", 50.0, 50.0)])]), ThongTinLo::default());
    }

    #[test]
    fn bang_sang_trang_dung_cot_cu() {
        let t = |hang: &[[&str; 3]], rong: f32| {
            let mut k = KetQuaTrang::default();
            let mut o = vec![];
            for (h, r) in hang.iter().enumerate() {
                for (c, s) in r.iter().enumerate() {
                    let (x, y) = (50.0 + c as f32 * rong, 100.0 + h as f32 * 30.0);
                    o.push(qcf_image::OBang { h0: h, h1: h + 1, c0: c, c1: c + 1, hop: [x, y, x + rong, y + 30.0] });
                    k.tu.push(qcf_ocr::Tu { c: s.to_string(), hop: [x + 5.0, y + 8.0, x + 60.0, y + 20.0], dong: h * 3 + c, ..Default::default() });
                }
            }
            k.bang = vec![qcf_image::Bang { hang: hang.len(), cot: 3, hop: [50.0, 100.0, 50.0 + rong * 3.0, 100.0 + hang.len() as f32 * 30.0], o }];
            k.gan_o();
            k
        };
        let dau = t(&[["Test", "Specification", "Result"], ["pH", "4.5-7.0", "6.0"]], 100.0);
        let nguon = [dau.clone(), t(&[["Water", "NMT 5.0", "6.1"]], 100.0)];
        let v: Vec<_> = kiem_gioi_han(&nguon).into_iter().map(|d| (d.trang, d.chi_tieu, d.ket_luan)).collect();
        assert_eq!(v, [(0, "pH".into(), KetLuan::Dat), (1, "Water".into(), KetLuan::Ngoai)]);
        // Bảng khác cỡ cột thì không được gán bừa
        let v = kiem_gioi_han(&[dau, t(&[["Water", "NMT 5.0", "6.1"]], 150.0)]);
        assert!(v.len() == 2 && v[1].chi_tieu == "Bảng ở trang 2" && matches!(v[1].ket_luan, KetLuan::KhongSo(_)), "{v:?}");
    }
}
