//! Sắp các từ của một trang thành đoạn văn và bảng theo thứ tự đọc.
use qcf_ocr::{Hop, KetQuaTrang, Tu};

/// Một chuỗi chữ liền nhau; `nghi` là từ cần soát chưa được xác nhận.
#[derive(Debug, Clone, PartialEq)]
pub struct Chu {
    pub c: String,
    pub nghi: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doan {
    /// Mỗi dòng trên giấy: các mảnh cách xa nhau, mỗi mảnh gồm các từ.
    pub dong: Vec<Vec<Vec<Chu>>>,
    pub giua: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OChu {
    pub h0: usize,
    pub h1: usize,
    pub c0: usize,
    pub c1: usize,
    pub dong: Vec<Vec<Chu>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KhoiBang {
    pub hang: usize,
    pub cot: usize,
    /// Độ rộng từng cột, tính bằng điểm.
    pub rong: Vec<f32>,
    pub co_ke: bool,
    pub o: Vec<OChu>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Khoi {
    Doan(Doan),
    Bang(KhoiBang),
}

pub fn noi(d: &[Chu]) -> String {
    d.iter().map(|w| w.c.as_str()).collect::<Vec<_>>().join(" ")
}

fn gop(a: Hop, b: Hop) -> Hop {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// Một mảnh dòng: các từ liền nhau.
struct Manh<'a> {
    tu: Vec<&'a Tu>,
    hop: Hop,
}

/// Các hàng chữ từ trên xuống, mỗi hàng gồm các mảnh từ trái sang.
fn hang_chu<'a>(tu: &[&'a Tu], doc: f32) -> Vec<Vec<Manh<'a>>> {
    let phang = |h: Hop| {
        let d = (h[0] + h[2]) / 2.0 * doc;
        [h[0], h[1] - d, h[2], h[3] - d]
    };
    let mut manh: Vec<Manh> = vec![];
    let mut dong: std::collections::BTreeMap<usize, Vec<&Tu>> = Default::default();
    for w in tu.iter().filter(|w| !w.c.trim().is_empty()) {
        dong.entry(w.dong).or_default().push(w);
    }
    for mut d in dong.into_values() {
        d.sort_by(|a, b| a.hop[0].total_cmp(&b.hop[0]));
        let mut cao: Vec<f32> = d.iter().map(|w| w.hop[3] - w.hop[1]).collect();
        cao.sort_by(f32::total_cmp);
        let cao = cao[cao.len() / 2];
        let mut cuoi: Option<Manh> = None;
        for w in d {
            let h = phang(w.hop);
            match &mut cuoi {
                Some(m) if h[0] - m.hop[2] < cao * 1.3 => {
                    m.tu.push(w);
                    m.hop = gop(m.hop, h);
                }
                _ => manh.extend(cuoi.replace(Manh { tu: vec![w], hop: h })),
            }
        }
        manh.extend(cuoi);
    }
    manh.sort_by(|a, b| (a.hop[1] + a.hop[3]).total_cmp(&(b.hop[1] + b.hop[3])));
    let mut hang: Vec<(Vec<Manh>, f32, f32)> = vec![];
    for m in manh {
        let (a, b) = (m.hop[1], m.hop[3]);
        match hang.iter_mut().rev().take(3).find(|h| h.2.min(b) - h.1.max(a) > 0.5 * (b - a).min(h.2 - h.1) && h.0.iter().all(|x| x.hop[2] <= m.hop[0] + 2.0 || x.hop[0] >= m.hop[2] - 2.0)) {
            Some(h) => h.0.push(m),
            None => hang.push((vec![m], a, b)),
        }
    }
    hang.into_iter()
        .map(|mut h| {
            h.0.sort_by(|a, b| a.hop[0].total_cmp(&b.hop[0]));
            h.0
        })
        .collect()
}

fn chu(m: &Manh) -> Vec<Chu> {
    m.tu.iter().map(|w| Chu { c: w.c.clone(), nghi: w.nghi }).collect()
}

/// Các hàng liền nhau có nhiều mảnh thẳng cột thì coi là bảng không kẻ.
fn bang_khong_ke(hang: &[Vec<Manh>]) -> Option<KhoiBang> {
    if hang.iter().filter(|h| h.len() >= 2).count() < 3 {
        return None;
    }
    // Cột là hình chiếu của các mảnh xuống trục ngang
    let mut cot: Vec<(f32, f32)> = vec![];
    let mut ds: Vec<(f32, f32)> = hang.iter().filter(|h| h.len() >= 2).flatten().map(|m| (m.hop[0], m.hop[2])).collect();
    ds.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (a, b) in ds {
        match cot.last_mut() {
            Some(c) if a < c.1 + 1.0 => c.1 = c.1.max(b),
            _ => cot.push((a, b)),
        }
    }
    if cot.len() < 2 {
        return None;
    }
    let mut o = vec![];
    for (h, hg) in hang.iter().enumerate() {
        for m in hg {
            let trong: Vec<usize> = (0..cot.len()).filter(|&c| m.hop[0] < cot[c].1 && m.hop[2] > cot[c].0).collect();
            let c0 = *trong.first()?;
            o.push(OChu { h0: h, h1: h + 1, c0, c1: trong.last()? + 1, dong: vec![chu(m)] });
        }
    }
    let rong = (0..cot.len()).map(|c| cot.get(c + 1).map_or(cot[c].1, |n| n.0) - cot[c].0).collect();
    Some(KhoiBang { hang: hang.len(), cot: cot.len(), rong, co_ke: false, o })
}

pub fn bo_cuc(k: &KetQuaTrang) -> Vec<Khoi> {
    let doc = k.goc.to_radians().tan();
    // (vị trí trên trang, khối)
    let mut ra: Vec<(f32, Khoi)> = vec![];
    for (i, b) in k.bang.iter().enumerate() {
        let mut o: Vec<OChu> = vec![];
        let mut rong = vec![0f32; b.cot];
        for (j, x) in b.o.iter().enumerate() {
            let tu: Vec<&Tu> = k.tu.iter().filter(|w| w.o == Some((i, j))).collect();
            let dong = hang_chu(&tu, doc).iter().map(|h| h.iter().flat_map(chu).collect()).collect();
            o.push(OChu { h0: x.h0, h1: x.h1, c0: x.c0, c1: x.c1, dong });
            let r = (x.hop[2] - x.hop[0]) / (x.c1 - x.c0) as f32;
            for v in &mut rong[x.c0..x.c1] {
                if *v == 0.0 || x.c1 - x.c0 == 1 {
                    *v = r;
                }
            }
        }
        ra.push((b.hop[1], Khoi::Bang(KhoiBang { hang: b.hang, cot: b.cot, rong, co_ke: true, o })));
    }
    let ngoai: Vec<&Tu> = k.tu.iter().filter(|w| w.o.is_none()).collect();
    let mut hang = hang_chu(&ngoai, doc);
    let trai = hang.iter().flatten().map(|m| m.hop[0]).fold(f32::MAX, f32::min);
    let phai = hang.iter().flatten().map(|m| m.hop[2]).fold(0f32, f32::max);
    let ngat = |a: &[Manh], b: &[Manh]| {
        let (y0, y1) = (a[0].hop[3], b[0].hop[1]);
        // Có bảng nằm giữa hai hàng, hoặc cách nhau quá xa
        k.bang.iter().any(|t| t.hop[1] > a[0].hop[1] && t.hop[1] < b[0].hop[3]) || y1 - y0 > (a[0].hop[3] - a[0].hop[1]) * 2.5
    };
    while !hang.is_empty() {
        // Thử lấy một bảng không kẻ dài nhất bắt đầu từ hàng này
        if hang[0].len() >= 2 {
            let mut n = 1;
            while n < hang.len() && hang[n].len() >= 2 && !ngat(&hang[n - 1], &hang[n]) {
                n += 1;
            }
            if let Some(b) = bang_khong_ke(&hang[..n]) {
                ra.push((hang[0][0].hop[1], Khoi::Bang(b)));
                hang.drain(..n);
                continue;
            }
        }
        // Đoạn văn: nối tiếp khi dòng trước đã chạy tới lề phải
        let mut n = 1;
        while n < hang.len() && hang[n - 1].len() == 1 && hang[n].len() == 1 && !ngat(&hang[n - 1], &hang[n]) {
            let (a, b) = (&hang[n - 1][0], &hang[n][0]);
            let cao = a.hop[3] - a.hop[1];
            let dau = b.tu[0].c.chars().next().unwrap_or(' ');
            if a.hop[2] < phai - cao * 4.0 || b.hop[0] > a.hop[0] + cao || !(dau.is_alphanumeric() || dau == '(') || (dau.is_ascii_digit() && b.tu[0].c.ends_with('.')) {
                break;
            }
            n += 1;
        }
        let m = &hang[0][0].hop;
        let (l, r) = (m[0] - trai, phai - m[2]);
        let giua = n == 1 && hang[0].len() == 1 && l > (phai - trai) * 0.1 && (l - r).abs() < (phai - trai) * 0.06;
        let d = Doan { dong: hang[..n].iter().map(|h| h.iter().map(chu).collect()).collect(), giua };
        ra.push((hang[0][0].hop[1], Khoi::Doan(d)));
        hang.drain(..n);
    }
    ra.sort_by(|a, b| a.0.total_cmp(&b.0));
    ra.into_iter().map(|r| r.1).collect()
}
