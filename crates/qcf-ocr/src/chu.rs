//! Kiểm chữ sau khi ghép: âm tiết tiếng Việt, số liệu cần xác nhận, từ điển riêng.
//! Mọi hàm ở đây chỉ đánh dấu hoặc gợi ý, không hàm nào sửa chữ.
use crate::{ghep::khac, KetQuaTrang};
use std::{collections::BTreeSet, path::Path};

const NGUYEN_AM: &str = "aàáảãạ ăằắẳẵặ âầấẩẫậ eèéẻẽẹ êềếểễệ iìíỉĩị oòóỏõọ ôồốổỗộ ơờớởỡợ uùúủũụ ưừứửữự yỳýỷỹỵ";
const AM_DAU: [&str; 27] = [
    "ngh", "ch", "gh", "gi", "kh", "ng", "nh", "ph", "qu", "th", "tr", "b", "c", "d", "đ", "g", "h", "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
];
const VAN: &str = " a ac ach ai am an ang anh ao ap at au ay ăc ăm ăn ăng ăp ăt âc âm ân âng âp ât âu ây e ec em en eng eo ep et ê êch êm ên ênh êp êt êu \
    i ia ich iêc iêm iên iêng iêp iêt iêu im in inh ip it iu o oa oac oach oai oam oan oang oanh oao oap oat oay oăc oăm oăn oăng oăt oc oe oen oeo oet oi om on ong ooc oong op ot \
    ô ôc ôi ôm ôn ông ôp ôt ơ ơi ơm ơn ơp ơt u ua uân uâng uât uây uc uê uêch uênh ui um un ung uôc uôi uôm uôn uông uôt uơ up ut uy uya uych uyên uyêt uynh uyt uyu \
    ư ưa ưc ưi ưm ưn ưng ưt ưu ươc ươi ươm ươn ương ươp ươt ươu y yêm yên yêng yêt yêu yt ynh ych ";

/// Bỏ thanh điệu của một chữ cái, giữ dấu mũ, móc. Trả về chữ và số thanh (0 ngang, 1 huyền, 2 sắc, 3 hỏi, 4 ngã, 5 nặng).
fn tach_thanh(c: char) -> (char, usize) {
    for n in NGUYEN_AM.split(' ') {
        if let Some(k) = n.chars().position(|x| x == c) {
            return (n.chars().next().unwrap(), k);
        }
    }
    (c, 0)
}

/// Từ có chữ cái riêng của tiếng Việt mà không ghép được thành âm tiết hợp lệ.
/// Từ không dấu bị bỏ qua, vì có thể là tiếng Anh hoặc viết tắt.
pub fn am_tiet_sai(tu: &str) -> bool {
    let s = tu.to_lowercase();
    s.split(|c: char| !c.is_alphabetic()).filter(|p| !p.is_empty()).any(|p| {
        let co_dau = p.chars().any(|c| c == 'đ' || tach_thanh(c).1 > 0 || "ăâêôơư".contains(c));
        // Chữ viết tắt như "NVSX", "QĐ" không phải âm tiết
        co_dau && p.chars().any(|c| "aăâeêioôơuưy".contains(tach_thanh(c).0)) && !am_tiet_dung(p)
    })
}

fn am_tiet_dung(p: &str) -> bool {
    let mut thanh = 0;
    let mut goc = String::new();
    for c in p.chars() {
        let (g, t) = tach_thanh(c);
        if t > 0 {
            if thanh > 0 {
                return false;
            }
            thanh = t;
        }
        goc.push(g);
    }
    let hop = |v: &str| {
        let tac = ["c", "ch", "p", "t"].iter().any(|k| v.ends_with(k));
        !v.is_empty() && VAN.contains(&format!(" {v} ")) && (!tac || matches!(thanh, 2 | 5))
    };
    if hop(&goc) {
        return true;
    }
    AM_DAU.iter().filter_map(|a| goc.strip_prefix(a).map(|v| (*a, v))).any(|(a, v)| match a {
        // "gì", "giếng", "giặt": chữ i vừa thuộc âm đầu vừa thuộc vần
        "gi" => hop(v) || hop(&format!("i{v}")),
        "qu" => hop(v) || hop(&format!("u{v}")),
        "k" | "gh" | "ngh" => hop(v) && "eêiy".contains(v.chars().next().unwrap()),
        "c" | "g" | "ng" => hop(v) && !"eêiy".contains(v.chars().next().unwrap()),
        _ => hop(v),
    })
}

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
        w.nghi |= w.goi_y.is_some() || (am_tiet_sai(&w.c) && !td.co(&w.c));
    }
}

#[cfg(test)]
mod kiem_thu {
    use super::*;

    #[test]
    fn am_tiet() {
        let dung = "Thưởng lương nghỉ quyết giếng gì giặt khuỷu nguyễn đường yêu ý uống oái hoặc quý quốc tuyệt huỳnh ngoằn, (Tết) Đông 1.000đ khuếch thuở nghiêng ghế kỹ xoong giữ của suýt quýt thuế huấn quở ỷ ĐƯỢC";
        for w in dung.split(' ').filter(|w| *w != "1.000đ") {
            assert!(!am_tiet_sai(w), "{w}");
        }
        for w in ["thưởg", "ngíh", "cếu", "kặt", "đượcc", "thuởngg", "tàc", "ngoàa", "qiền", "lưong"] {
            assert!(am_tiet_sai(w), "{w}");
        }
        for w in ["Certificate", "QĐ", "TB", "ppm", "HĐLĐ"] {
            assert!(!am_tiet_sai(w), "{w}");
        }
    }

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
        assert_eq!(t.goi_y("IN558421"), None);
        t.them("Đoàn Minh Khang");
        assert!(t.co("Khang") && t.muc.len() == 3);
        let mut k = KetQuaTrang { tu: vec![crate::Tu { c: "Centriemt".into(), ..Default::default() }], ..Default::default() };
        kiem(&mut k, &t);
        assert_eq!((k.tu[0].c.as_str(), k.tu[0].nghi, k.tu[0].goi_y.as_deref()), ("Centriemt", true, Some("Centrient")));
    }
}
