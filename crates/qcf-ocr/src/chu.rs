//! Kiểm chữ sau khi ghép: số liệu cần xác nhận, từ điển riêng.
//! Mọi hàm ở đây chỉ đánh dấu hoặc gợi ý, không hàm nào sửa chữ.
use crate::{ghep::khac, KetQuaTrang};
use std::{collections::BTreeSet, path::Path};

/// Số lô, ngày, hàm lượng, kết quả kiểm nghiệm: luôn cần người xác nhận, kể cả khi hai engine khớp.
pub fn la_so_lieu(tu: &str) -> bool {
    let s = tu.trim_matches(|c: char| ".,;:()".contains(c));
    let so = s.chars().filter(char::is_ascii_digit).count();
    if so == 0 {
        return false;
    }
    let chu = s.chars().any(char::is_alphabetic);
    // Có phần thập phân, dấu nối, gạch chéo, phần trăm, so sánh; hoặc mã lẫn chữ và số; hoặc dãy số dài
    s.contains(['.', ',', '/', '-', '%', '<', '>', '≤', '≥', '±', '~']) || (chu && so >= 2) || so >= 5
}

/// Từ điển riêng của người dùng: mỗi dòng một tên nguyên liệu, nhà cung cấp hoặc từ viết tắt.
#[derive(Debug, Clone, Default)]
pub struct TuDien {
    pub muc: Vec<String>,
    tu: BTreeSet<String>,
}

impl TuDien {
    pub fn tu_chu(s: &str) -> Self {
        let mut muc: Vec<String> = s.trim_start_matches('\u{feff}').lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        let mut da = BTreeSet::new();
        muc.retain(|m| da.insert(m.clone()));
        let tu = muc.iter().flat_map(|m| m.split(' ')).map(|w| gon(w).to_string()).filter(|w| w.chars().count() >= 2).collect();
        Self { muc, tu }
    }

    /// Chưa có file thì coi như từ điển trống.
    pub fn doc(p: &Path) -> Self {
        std::fs::read_to_string(p).map(|s| Self::tu_chu(&s)).unwrap_or_default()
    }

    pub fn them(&mut self, m: &str) {
        let s = format!("{}\n{m}", self.muc.join("\n"));
        *self = Self::tu_chu(&s);
    }

    pub fn ghi(&self, p: &Path) -> std::io::Result<()> {
        std::fs::write(p, format!("\u{feff}{}\r\n", self.muc.join("\r\n")))
    }

    pub fn co(&self, tu: &str) -> bool {
        self.tu.contains(gon(tu))
    }

    /// Từ gần giống nhất trong từ điển. Không gợi ý cho từ có chữ số, để không đẩy người soát tới số liệu sai.
    pub fn goi_y(&self, tu: &str) -> Option<&str> {
        let g = gon(tu);
        let n = g.chars().count();
        if n < 4 || self.tu.contains(g) || g.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        let nho = g.to_lowercase();
        self.tu
            .iter()
            .filter(|w| w.chars().count().abs_diff(n) <= 2)
            .map(|w| (khac(&w.to_lowercase(), &nho), w))
            .filter(|(k, _)| *k > 0 && *k <= (n / 5).clamp(1, 2))
            .min_by_key(|(k, _)| *k)
            .map(|(_, w)| w.as_str())
    }
}

fn gon(s: &str) -> &str {
    s.trim_matches(|c: char| !c.is_alphanumeric())
}

/// Đánh dấu thêm theo các luật ở trên.
pub fn kiem(k: &mut KetQuaTrang, td: &TuDien) {
    for w in &mut k.tu {
        w.so_lieu = la_so_lieu(&w.c);
        w.goi_y = td.goi_y(&w.c).map(String::from);
        w.nghi |= w.goi_y.is_some();
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn so_lieu() {
        for w in ["4.5", "0,9%", "08-JUL-2026", "2025/08/30", "W26Y2026", "IN000123", "1000234", "≤10ppm", "99.5"] {
            assert!(la_so_lieu(w), "{w}");
        }
        for w in ["13", "2026", "1.", "(2)", "điều", "A4", "-"] {
            assert!(!la_so_lieu(w), "{w}");
        }
    }

    #[test]
    fn tu_dien_chi_goi_y() {
        let mut t = TuDien::tu_chu("Amoxicillin trihydrate\r\n# ghi chú\nCentrient\n");
        assert_eq!(t.goi_y("Amoxicilin"), Some("Amoxicillin"));
        assert_eq!(t.goi_y("Amoxicillin,"), None);
        assert_eq!(t.goi_y("IN000421"), None);
        t.them("Đoàn Minh Khang");
        assert!(t.co("Khang") && t.muc.len() == 3);
        let mut k = KetQuaTrang { tu: vec![crate::Tu { c: "Centriemt".into(), ..Default::default() }], ..Default::default() };
        kiem(&mut k, &t);
        assert_eq!((k.tu[0].c.as_str(), k.tu[0].nghi, k.tu[0].goi_y.as_deref()), ("Centriemt", true, Some("Centrient")));
    }
}
