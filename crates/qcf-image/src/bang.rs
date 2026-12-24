//! Dựng bảng từ đường kẻ: hàng, cột và các ô gộp.
use serde::{Deserialize, Serialize};

/// Ô bảng: chiếm hàng h0..h1 và cột c0..c1 (không gồm h1, c1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OBang {
    pub h0: usize,
    pub h1: usize,
    pub c0: usize,
    pub c1: usize,
    pub hop: [f32; 4],
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Bang {
    pub hang: usize,
    pub cot: usize,
    pub hop: [f32; 4],
    pub o: Vec<OBang>,
}

impl Bang {
    /// Ô chứa điểm (x, y).
    pub fn tim_o(&self, x: f32, y: f32) -> Option<usize> {
        self.o.iter().position(|o| x >= o.hop[0] && x < o.hop[2] && y >= o.hop[1] && y < o.hop[3])
    }
}

/// (vị trí, đầu, cuối) của một đường kẻ.
type Ke = (i32, i32, i32);
const CHAM: i32 = 18;

fn goc(cha: &mut [usize], mut i: usize) -> usize {
    while cha[i] != i {
        cha[i] = cha[cha[i]];
        i = cha[i];
    }
    i
}

/// Gom các đường gần như trùng vị trí, trả về vị trí chung.
fn gom(mut v: Vec<i32>, gan: i32) -> Vec<i32> {
    v.sort_unstable();
    let mut ra: Vec<Vec<i32>> = vec![];
    for x in v {
        match ra.last_mut() {
            Some(n) if x - n[n.len() - 1] <= gan => n.push(x),
            _ => ra.push(vec![x]),
        }
    }
    ra.into_iter().map(|n| n[n.len() / 2]).collect()
}

/// Phần của đoạn [a, b] được các đường ở gần vị trí `p` che, theo phần trăm.
fn phu(ke: &[Ke], p: i32, a: i32, b: i32, gan: i32) -> i32 {
    let mut d: Vec<(i32, i32)> = ke.iter().filter(|k| (k.0 - p).abs() <= gan).map(|k| (k.1.max(a), k.2.min(b))).filter(|d| d.1 > d.0).collect();
    d.sort_unstable();
    let (mut tong, mut toi) = (0, a);
    for (x, y) in d {
        tong += (y - x.max(toi)).max(0);
        toi = toi.max(y);
    }
    tong * 100 / (b - a).max(1)
}

pub fn dung_bang(dung: &[Ke], ngang: &[Ke]) -> Vec<Bang> {
    let n = dung.len();
    let mut cha: Vec<usize> = (0..n + ngang.len()).collect();
    for (i, d) in dung.iter().enumerate() {
        for (j, g) in ngang.iter().enumerate() {
            if d.0 > g.1 - CHAM && d.0 < g.2 + CHAM && g.0 > d.1 - CHAM && g.0 < d.2 + CHAM {
                let (a, b) = (goc(&mut cha, i), goc(&mut cha, n + j));
                cha[a] = b;
            }
        }
    }
    let mut nhom: std::collections::BTreeMap<usize, (Vec<Ke>, Vec<Ke>)> = Default::default();
    for i in 0..cha.len() {
        let g = goc(&mut cha, i);
        let e = nhom.entry(g).or_default();
        if i < n { e.0.push(dung[i]) } else { e.1.push(ngang[i - n]) }
    }
    let mut ra: Vec<Bang> = nhom.into_values().filter_map(|(d, g)| mot_bang(&d, &g)).collect();
    // Bảng nằm lọt trong một ô của bảng khác (khung trang bao ngoài): bỏ khung chỉ có một ô
    ra.retain(|b| b.o.len() >= 2);
    ra.sort_by(|a, b| a.hop[1].total_cmp(&b.hop[1]));
    ra
}

fn mot_bang(d: &[Ke], g: &[Ke]) -> Option<Bang> {
    if d.len() < 2 || g.len() < 2 {
        return None;
    }
    let (cot, hang) = (gom(d.iter().map(|k| k.0).collect(), 16), gom(g.iter().map(|k| k.0).collect(), 14));
    if cot.len() < 2 || hang.len() < 2 {
        return None;
    }
    let (nc, nh) = (cot.len() - 1, hang.len() - 1);
    // Bảng hở hai bên hoặc hở trên dưới vẫn dùng biên ngoài cùng của các đường kẻ
    let mut cha: Vec<usize> = (0..nc * nh).collect();
    for h in 0..nh {
        for c in 0..nc {
            let (y0, y1, x0, x1) = (hang[h] + 4, hang[h + 1] - 4, cot[c] + 4, cot[c + 1] - 4);
            if c + 1 < nc && phu(d, cot[c + 1], y0, y1, 16) < 50 {
                let (a, b) = (goc(&mut cha, h * nc + c), goc(&mut cha, h * nc + c + 1));
                cha[a] = b;
            }
            if h + 1 < nh && phu(g, hang[h + 1], x0, x1, 14) < 50 {
                let (a, b) = (goc(&mut cha, h * nc + c), goc(&mut cha, (h + 1) * nc + c));
                cha[a] = b;
            }
        }
    }
    // Ô gộp phải là hình chữ nhật: nới hộp cho tới khi không còn cắt ngang nhóm khác
    let mut hop: Vec<[usize; 4]> = vec![];
    let mut m: std::collections::BTreeMap<usize, [usize; 4]> = Default::default();
    for i in 0..nc * nh {
        let g = goc(&mut cha, i);
        let (h, c) = (i / nc, i % nc);
        let e = m.entry(g).or_insert([h, h + 1, c, c + 1]);
        *e = [e[0].min(h), e[1].max(h + 1), e[2].min(c), e[3].max(c + 1)];
    }
    for mut b in m.into_values() {
        while let Some(j) = hop.iter().position(|a| a[0] < b[1] && b[0] < a[1] && a[2] < b[3] && b[2] < a[3]) {
            let a = hop.swap_remove(j);
            b = [a[0].min(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].max(b[3])];
        }
        hop.push(b);
    }
    hop.sort_unstable_by_key(|b| (b[0], b[2]));
    let o = hop
        .into_iter()
        .map(|[h0, h1, c0, c1]| OBang { h0, h1, c0, c1, hop: [cot[c0] as f32, hang[h0] as f32, cot[c1] as f32, hang[h1] as f32] })
        .collect();
    Some(Bang { hang: nh, cot: nc, hop: [cot[0] as f32, hang[0] as f32, cot[nc] as f32, hang[nh] as f32], o })
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn bang_co_o_gop() {
        // 3 cột, 3 hàng; hàng đầu gộp cột 2 và 3; cột 1 gộp hàng 2 và 3
        let d = [(0, 0, 300), (100, 0, 300), (200, 100, 300), (300, 0, 300)];
        let g = [(0, 0, 300), (100, 0, 300), (200, 100, 300), (300, 0, 300), (900, 0, 300)];
        let b = dung_bang(&d, &g);
        assert_eq!((b.len(), b[0].hang, b[0].cot, b[0].o.len()), (1, 3, 3, 7));
        let o = &b[0].o[b[0].tim_o(250.0, 50.0).unwrap()];
        assert_eq!((o.h0, o.h1, o.c0, o.c1), (0, 1, 1, 3));
        let o = &b[0].o[b[0].tim_o(50.0, 250.0).unwrap()];
        assert_eq!((o.h0, o.h1, o.c0, o.c1), (1, 3, 0, 1));
    }
}
