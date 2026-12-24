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

/// Các mảnh dòng của một trang, theo thứ tự đọc: (chữ số từ, tâm y, cao).
fn manh_dong(k: &KetQuaTrang) -> Vec<Vec<usize>> {
    let mut m: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for (i, t) in k.tu.iter().enumerate() {
        m.entry(t.dong).or_default().push(i);
    }
    m.into_values().collect()
}

pub fn thanh_chu(k: &KetQuaTrang) -> String {
    manh_dong(k).iter().map(|d| d.iter().map(|&i| k.tu[i].c.as_str()).collect::<Vec<_>>().join(" ") + "\n").collect()
}

/// Chấm khi bản chuẩn chỉ có chữ. Mỗi dòng chuẩn ghép với một mảnh dòng, hoặc vài mảnh liền nhau cùng hàng,
/// có ít lỗi nhất. Dòng đọc được mà không có trong bản chuẩn thì bỏ qua.
pub fn cham_dong(chuan: &[&str], trang: &[KetQuaTrang]) -> (Diem, Vec<(String, String, usize)>) {
    // Ứng viên: danh sách (trang, các từ), kèm các mảnh đã dùng
    let mut uv: Vec<(usize, Vec<usize>, Vec<usize>)> = vec![];
    for (p, k) in trang.iter().enumerate() {
        let m = manh_dong(k);
        let hop = |d: &Vec<usize>| {
            d.iter().map(|&i| k.tu[i].hop).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap()
        };
        let h: Vec<Hop> = m.iter().map(hop).collect();
        for i in 0..m.len() {
            let (mut tu, mut dung) = (m[i].clone(), vec![i]);
            uv.push((p, tu.clone(), dung.clone()));
            let mut cuoi = i;
            for _ in 0..4 {
                let ke = (0..m.len())
                    .filter(|j| !dung.contains(j) && h[*j][0] > h[cuoi][2] - 5.0)
                    .filter(|&j| h[j][3].min(h[i][3]) - h[j][1].max(h[i][1]) > 0.5 * (h[j][3] - h[j][1]).min(h[i][3] - h[i][1]))
                    .min_by(|&a, &b| h[a][0].total_cmp(&h[b][0]));
                let Some(j) = ke else { break };
                tu.extend(&m[j]);
                dung.push(j);
                cuoi = j;
                uv.push((p, tu.clone(), dung.clone()));
            }
        }
    }
    let noi = |p: usize, d: &[usize]| d.iter().map(|&i| trang[p].tu[i].c.as_str()).collect::<Vec<_>>().join(" ");
    let chu: Vec<String> = uv.iter().map(|(p, d, _)| noi(*p, d)).collect();
    let mut gia = vec![];
    for (i, c) in chuan.iter().enumerate() {
        for (j, b) in chu.iter().enumerate() {
            let (n, m) = (c.chars().count(), b.chars().count());
            if n.abs_diff(m) * 2 <= n.max(4) {
                gia.push((loi_ky_tu(c, b).0, i, j));
            }
        }
    }
    gia.sort();
    let mut chon = vec![None; chuan.len()];
    let mut dung: std::collections::HashSet<(usize, usize)> = Default::default();
    for (l, i, j) in gia {
        let (p, _, m) = &uv[j];
        if chon[i].is_none() && l * 2 <= chuan[i].chars().count() && m.iter().all(|k| !dung.contains(&(*p, *k))) {
            chon[i] = Some(j);
            dung.extend(m.iter().map(|&k| (*p, k)));
        }
    }
    let mut r = Diem { danh_dau: trang.iter().flat_map(|t| &t.tu).filter(|t| t.nghi).count(), ..Default::default() };
    let mut cap = vec![];
    for (i, c) in chuan.iter().enumerate() {
        let a: Vec<&str> = c.split_whitespace().collect();
        let (b, nghi): (Vec<&str>, Vec<bool>) = match chon[i] {
            Some(j) => uv[j].1.iter().map(|&k| &trang[uv[j].0].tu[k]).map(|t| (t.c.as_str(), t.nghi)).unzip(),
            None => (vec![], vec![]),
        };
        let (loi, dau) = loi_ky_tu(&a.join(" "), &b.join(" "));
        r.tu += a.len();
        r.ky_tu += a.join(" ").chars().count();
        r.loi += loi;
        r.loi_dau += dau;
        cap.push((c.to_string(), b.join(" "), loi));
        let dai = |s: &str| s.chars().count() as u64;
        for x in dong_day(a.len(), b.len(), |i, j| loi_ky_tu(a[i], b[j]).0 as u64, |i| dai(a[i]), |j| dai(b[j])) {
            let (x, y, da) = match x {
                Buoc::Cap(i, j) if a[i] == b[j] => continue,
                Buoc::Cap(i, j) => (a[i], b[j], nghi[j]),
                Buoc::Thua(j) => ("", b[j], nghi[j]),
                // Không có tọa độ nên không biết chỗ thiếu có cảnh báo hay không: tính là lọt,
                // trừ khi chữ đó nằm trọn trong một từ đã đánh dấu (hai từ bị dính), giống cách chấm có tọa độ
                Buoc::Thieu(i) => (a[i], "", b.iter().zip(&nghi).any(|(w, &n)| n && w.contains(a[i]) && !a.contains(w))),
            };
            r.tu_sai += 1;
            if !da {
                r.tu_sai_lot += 1;
                r.lot.push((x.into(), y.into()));
            }
        }
    }
    (r, cap)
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
        let tu = tu.map(|w| qcf_ocr::Tu { c: w.c.clone(), dong: 0, doc: None, hop: [w.x - w.r / 2.0, w.y - w.h / 2.0, w.x + w.r / 2.0, w.y + w.h / 2.0], nghi: false });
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
