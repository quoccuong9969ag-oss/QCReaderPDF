//! Chấm kết quả OCR theo bản chữ chuẩn.
//!
//! - Lỗi ký tự: khoảng cách sửa trên từng dòng, tính cả dấu cách.
//! - Lỗi dấu: phần lỗi thay ký tự mà chữ cái gốc vẫn đúng ("á" thành "a", "đ" thành "d").
//! - Từ sai lọt: từ sai, thiếu hoặc thừa mà không được đánh dấu.
use qcf_ocr::{Hop, KetQuaTrang};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct TuChuan {
    pub c: String,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub h: f32,
}
#[derive(Deserialize)]
pub struct DongChuan {
    pub tu: Vec<TuChuan>,
}
#[derive(Deserialize)]
pub struct Chuan {
    pub dong: Vec<DongChuan>,
    /// Ô bảng: x0, y0, x1, y1, chữ.
    #[serde(default)]
    pub o: Vec<(f32, f32, f32, f32, String)>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Diem {
    pub tu: usize,
    pub ky_tu: usize,
    pub loi: usize,
    pub loi_dau: usize,
    pub tu_sai: usize,
    pub tu_sai_lot: usize,
    pub danh_dau: usize,
    pub o_sot: usize,
    /// (chữ chuẩn, chữ đọc được) của các từ sai lọt.
    pub lot: Vec<(String, String)>,
}

impl Diem {
    pub fn cong(&mut self, d: Diem) {
        self.tu += d.tu;
        self.ky_tu += d.ky_tu;
        self.loi += d.loi;
        self.loi_dau += d.loi_dau;
        self.tu_sai += d.tu_sai;
        self.tu_sai_lot += d.tu_sai_lot;
        self.danh_dau += d.danh_dau;
        self.o_sot += d.o_sot;
        self.lot.extend(d.lot);
    }
}

/// Bỏ dấu tiếng Việt, giữ nguyên hoa thường.
fn bo_dau(c: char) -> char {
    const NHOM: [(char, &str); 7] = [
        ('a', "àảãáạăằẳẵắặâầẩẫấậ"),
        ('d', "đ"),
        ('e', "èẻẽéẹêềểễếệ"),
        ('i', "ìỉĩíị"),
        ('o', "òỏõóọôồổỗốộơờởỡớợ"),
        ('u', "ùủũúụưừửữứự"),
        ('y', "ỳỷỹýỵ"),
    ];
    let thuong = c.to_lowercase().next().unwrap_or(c);
    match NHOM.iter().find(|(_, s)| s.contains(thuong)) {
        Some((g, _)) if c.is_uppercase() => g.to_ascii_uppercase(),
        Some((g, _)) => *g,
        None => c,
    }
}

#[derive(Clone, Copy)]
enum Buoc {
    Cap(usize, usize),
    Thieu(usize),
    Thua(usize),
}

/// Dóng hai dãy với chi phí nhỏ nhất.
fn dong_day(n: usize, m: usize, cap: impl Fn(usize, usize) -> u64, thieu: impl Fn(usize) -> u64, thua: impl Fn(usize) -> u64) -> Vec<Buoc> {
    let w = m + 1;
    let mut g = vec![0u64; (n + 1) * w];
    for i in 1..=n {
        g[i * w] = g[(i - 1) * w] + thieu(i - 1);
    }
    for j in 1..=m {
        g[j] = g[j - 1] + thua(j - 1);
    }
    for i in 1..=n {
        for j in 1..=m {
            g[i * w + j] = (g[(i - 1) * w + j - 1] + cap(i - 1, j - 1))
                .min(g[(i - 1) * w + j] + thieu(i - 1))
                .min(g[i * w + j - 1] + thua(j - 1));
        }
    }
    let (mut i, mut j, mut ra) = (n, m, vec![]);
    while i > 0 || j > 0 {
        let v = g[i * w + j];
        if i > 0 && j > 0 && v == g[(i - 1) * w + j - 1] + cap(i - 1, j - 1) {
            i -= 1;
            j -= 1;
            ra.push(Buoc::Cap(i, j));
        } else if i > 0 && v == g[(i - 1) * w + j] + thieu(i - 1) {
            i -= 1;
            ra.push(Buoc::Thieu(i));
        } else {
            j -= 1;
            ra.push(Buoc::Thua(j));
        }
    }
    ra.reverse();
    ra
}

/// (tổng lỗi, lỗi dấu). Số lỗi luôn nhỏ nhất; khi nhiều cách dóng bằng nhau thì ưu tiên cặp cùng chữ gốc.
pub fn loi_ky_tu(chuan: &str, doc: &str) -> (usize, usize) {
    const MOT: u64 = 1 << 20;
    let (a, b): (Vec<char>, Vec<char>) = (chuan.chars().collect(), doc.chars().collect());
    let buoc = dong_day(
        a.len(),
        b.len(),
        |i, j| if a[i] == b[j] { 0 } else if bo_dau(a[i]) == bo_dau(b[j]) { MOT - 1 } else { MOT },
        |_| MOT,
        |_| MOT,
    );
    let (mut loi, mut dau) = (0, 0);
    for x in buoc {
        match x {
            Buoc::Cap(i, j) if a[i] == b[j] => {}
            Buoc::Cap(i, j) => {
                loi += 1;
                dau += (bo_dau(a[i]) == bo_dau(b[j])) as usize;
            }
            _ => loi += 1,
        }
    }
    (loi, dau)
}

fn trong(h: &Hop, x: f32, y: f32) -> bool {
    h[0] <= x && x <= h[2] && h[1] <= y && y <= h[3]
}

pub fn cham(chuan: &Chuan, kq: &KetQuaTrang) -> Diem {
    let tam: Vec<(f32, f32)> = kq.tu.iter().map(|t| ((t.hop[0] + t.hop[2]) / 2.0, (t.hop[1] + t.hop[3]) / 2.0)).collect();
    // Xếp mỗi từ đọc được vào dòng chuẩn gần nhất; xa mọi dòng thì là từ thừa.
    let mut theo_dong: Vec<Vec<usize>> = vec![vec![]; chuan.dong.len()];
    let mut ngoai = vec![];
    for (k, &(x, y)) in tam.iter().enumerate() {
        let gan = chuan
            .dong
            .iter()
            .enumerate()
            .flat_map(|(d, l)| l.tu.iter().map(move |w| (d, w)))
            .map(|(d, w)| {
                let dy = (y - w.y).abs() / w.h.max(1.0);
                let dx = ((x - w.x).abs() - w.r / 2.0).max(0.0) / w.h.max(1.0);
                (d, dy, dy * 4.0 + dx)
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        match gan {
            Some((d, dy, _)) if dy < 1.0 => theo_dong[d].push(k),
            _ => ngoai.push(k),
        }
    }

    let mut r = Diem { danh_dau: kq.tu.iter().filter(|t| t.nghi).count(), ..Default::default() };
    let sai = |r: &mut Diem, a: &str, b: &str, da_danh_dau: bool| {
        r.tu_sai += 1;
        if !da_danh_dau {
            r.tu_sai_lot += 1;
            r.lot.push((a.into(), b.into()));
        }
    };
    for (l, ks) in chuan.dong.iter().zip(&mut theo_dong) {
        ks.sort_by(|&a, &b| tam[a].0.total_cmp(&tam[b].0));
        let a = l.tu.iter().map(|w| w.c.as_str()).collect::<Vec<_>>();
        let b = ks.iter().map(|&k| kq.tu[k].c.as_str()).collect::<Vec<_>>();
        r.tu += a.len();
        r.ky_tu += a.join(" ").chars().count();
        let (loi, dau) = loi_ky_tu(&a.join(" "), &b.join(" "));
        r.loi += loi;
        r.loi_dau += dau;
        let dai = |s: &str| s.chars().count() as u64;
        let buoc = dong_day(a.len(), b.len(), |i, j| loi_ky_tu(a[i], b[j]).0 as u64, |i| dai(a[i]), |j| dai(b[j]));
        for x in buoc {
            match x {
                Buoc::Cap(i, j) if a[i] == b[j] => {}
                Buoc::Cap(i, j) => sai(&mut r, a[i], b[j], kq.tu[ks[j]].nghi),
                Buoc::Thua(j) => sai(&mut r, "", b[j], kq.tu[ks[j]].nghi),
                Buoc::Thieu(i) => {
                    let (x, y) = (l.tu[i].x, l.tu[i].y);
                    let thay = kq.canh_bao.iter().any(|h| trong(h, x, y)) || kq.tu.iter().any(|t| t.nghi && trong(&t.hop, x, y));
                    sai(&mut r, a[i], "", thay)
                }
            }
        }
    }
    for k in ngoai {
        r.loi += kq.tu[k].c.chars().count();
        sai(&mut r, "", &kq.tu[k].c, kq.tu[k].nghi);
    }
    // Ô có mực mà không có từ nào và cũng không có cảnh báo.
    r.o_sot = chuan
        .o
        .iter()
        .filter(|o| !o.4.is_empty())
        .filter(|o| {
            let hop = [o.0, o.1, o.2, o.3];
            let co_tu = tam.iter().any(|&(x, y)| trong(&hop, x, y));
            let co_bao = kq.canh_bao.iter().any(|h| h[0] < hop[2] && h[2] > hop[0] && trong(&hop, (h[0] + h[2]) / 2.0, (h[1] + h[3]) / 2.0));
            !co_tu && !co_bao
        })
        .count();
    r
}

#[cfg(test)]
mod kiem {
    use super::*;

    /// Cổng giai đoạn 0. Số đúng được đếm tay, xem tests/ca_loi/DOC.md.
    #[test]
    fn ca_loi_cai_san() {
        let c: Chuan = serde_json::from_str(include_str!("../tests/ca_loi/chuan.json")).unwrap();
        let k: KetQuaTrang = serde_json::from_str(include_str!("../tests/ca_loi/ket_qua.json")).unwrap();
        let d = cham(&c, &k);
        let lot: Vec<(&str, &str)> = d.lot.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!((d.tu, d.loi, d.loi_dau), (14, 11, 2));
        assert_eq!((d.tu_sai, d.tu_sai_lot, d.danh_dau, d.o_sot), (7, 4, 2, 1));
        assert_eq!(lot, [("4.5", "45"), ("", "là"), ("0", ""), ("", "rác")]);
    }

    #[test]
    fn dung_het_thi_khong_loi() {
        let c: Chuan = serde_json::from_str(include_str!("../tests/ca_loi/chuan.json")).unwrap();
        let tu = c.dong.iter().flat_map(|d| &d.tu);
        let tu = tu.map(|w| qcf_ocr::Tu { c: w.c.clone(), hop: [w.x - w.r / 2.0, w.y - w.h / 2.0, w.x + w.r / 2.0, w.y + w.h / 2.0], nghi: false });
        let d = cham(&c, &KetQuaTrang { tu: tu.collect(), canh_bao: vec![] });
        assert_eq!((d.loi, d.tu_sai, d.o_sot), (0, 0, 0));
    }

    #[test]
    fn phan_biet_loi_dau() {
        assert_eq!(loi_ky_tu("thai", "thái"), (1, 1));
        assert_eq!(loi_ky_tu("ĐỘ", "DỌ"), (2, 2));
        assert_eq!(loi_ky_tu("4.5", "45"), (1, 0));
        assert_eq!(loi_ky_tu("0,9", "0.9"), (1, 0));
        assert_eq!(loi_ky_tu("Lô", "lô"), (1, 0));
    }
}
