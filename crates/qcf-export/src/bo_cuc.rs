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
    /// Mép trái của bảng trên trang, tính bằng điểm.
    pub trai: f32,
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
        match hang.iter_mut().rev().take(3).find(|h| h.2.min(b) - h.1.max(a) > 0.35 * (b - a).min(h.2 - h.1) && h.0.iter().all(|x| x.hop[2] <= m.hop[0] + 2.0 || x.hop[0] >= m.hop[2] - 2.0)) {
            Some(h) => h.0.push(m),
            None => hang.push((vec![m], a, b)),
        }
    }
    hang.into_iter()
        .map(|mut h| {
            h.0.sort_by(|a, b| a.hop[0].total_cmp(&b.hop[0]));
            // Các mảnh do bước cắt dòng tách ra nhưng nằm sát nhau, như "97,0 -" và "102,0"
            let mut g: Vec<Manh> = vec![];
            for m in h.0 {
                match g.last_mut() {
                    Some(c) if m.hop[0] - c.hop[2] < (c.hop[3] - c.hop[1]).max(m.hop[3] - m.hop[1]) * 1.1 => {
                        c.tu.extend(m.tu);
                        c.hop = gop(c.hop, m.hop);
                    }
                    _ => g.push(m),
                }
            }
            g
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
    // Mảnh rộng trùm lên nhiều mảnh của hàng khác (như dòng tiêu đề) không được dùng để chia cột
    let trum = |m: &Manh| hang.iter().any(|h| h.iter().filter(|x| x.hop[0] < m.hop[2] && x.hop[2] > m.hop[0]).count() >= 2);
    // Cột là hình chiếu của các mảnh xuống trục ngang
    let mut cot: Vec<(f32, f32)> = vec![];
    let mut ds: Vec<(f32, f32)> = hang.iter().filter(|h| h.len() >= 2).flatten().filter(|m| !trum(m)).map(|m| (m.hop[0], m.hop[2])).collect();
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
    let mut o: Vec<OChu> = vec![];
    for (h, hg) in hang.iter().enumerate() {
        let mut dau = 0;
        for m in hg {
            let c0 = (0..cot.len()).find(|&c| m.hop[2] > cot[c].0 && (m.hop[0] < cot[c].1 || c + 1 == cot.len()))?.max(dau);
            let c1 = (0..cot.len()).rev().find(|&c| m.hop[2] > cot[c].0)? + 1;
            if c1 <= c0 {
                // Hai mảnh rơi vào cùng một cột: nối vào ô trước, không được bỏ chữ
                o.last_mut()?.dong[0].extend(chu(m));
                continue;
            }
            o.push(OChu { h0: h, h1: h + 1, c0, c1, dong: vec![chu(m)] });
            dau = c1;
        }
    }
    let rong = (0..cot.len()).map(|c| cot.get(c + 1).map_or(cot[c].1, |n| n.0) - cot[c].0).collect();
    Some(KhoiBang { hang: hang.len(), cot: cot.len(), rong, co_ke: false, trai: cot[0].0, o })
}

/// Hàng tiêu đề nền đậm thường mất vạch dọc nên bị coi là một ô gộp. Nếu các mảnh chữ nằm gọn trong từng
/// cột khác nhau thì trả lại thành các ô riêng.
fn tach_theo_cot(b: &qcf_image::Bang, x: &qcf_image::OBang, hang: &[Vec<Manh>]) -> Option<Vec<OChu>> {
    if x.c1 - x.c0 < 2 || x.h1 - x.h0 != 1 || hang.iter().flatten().count() < 2 {
        return None;
    }
    let bien = |c: usize| b.o.iter().filter(|o| o.c1 - o.c0 == 1).find_map(|o| if o.c0 == c { Some(o.hop[0]) } else if o.c1 == c { Some(o.hop[2]) } else { None });
    let mut ra: Vec<OChu> = (x.c0..x.c1).map(|c| OChu { h0: x.h0, h1: x.h1, c0: c, c1: c + 1, dong: vec![] }).collect();
    for m in hang.iter().flatten() {
        let c = (x.c0..x.c1).find(|&c| matches!((bien(c), bien(c + 1)), (Some(l), Some(r)) if m.hop[0] >= l - 3.0 && m.hop[2] <= r + 3.0))?;
        ra[c - x.c0].dong.push(chu(m));
    }
    (ra.iter().filter(|o| !o.dong.is_empty()).count() >= 2).then_some(ra)
}

pub fn bo_cuc(k: &KetQuaTrang) -> Vec<Khoi> {
    let doc = k.goc.to_radians().tan();
    // (vị trí trên trang, khối)
    let mut ra: Vec<(f32, Khoi)> = vec![];
    // Khung kẻ bao quanh một biểu mẫu nhiều dòng không phải bảng: chữ bên trong xếp như chữ thường
    let khung: Vec<usize> = (0..k.bang.len())
        .filter(|&i| {
            let b = &k.bang[i];
            b.o.len() <= 3 && (0..b.o.len()).any(|j| {
                let tu: Vec<&Tu> = k.tu.iter().filter(|w| w.o == Some((i, j))).collect();
                let h = hang_chu(&tu, doc);
                h.len() >= 4 && h.iter().filter(|m| m.len() >= 2).count() >= 3
            })
        })
        .collect();
    for (i, b) in k.bang.iter().enumerate().filter(|b| !khung.contains(&b.0)) {
        let mut o: Vec<OChu> = vec![];
        let mut rong = vec![0f32; b.cot];
        for (j, x) in b.o.iter().enumerate() {
            let tu: Vec<&Tu> = k.tu.iter().filter(|w| w.o == Some((i, j))).collect();
            let hang = hang_chu(&tu, doc);
            if let Some(tach) = tach_theo_cot(b, x, &hang) {
                o.extend(tach);
                continue;
            }
            let dong = hang.iter().map(|h| h.iter().flat_map(chu).collect()).collect();
            o.push(OChu { h0: x.h0, h1: x.h1, c0: x.c0, c1: x.c1, dong });
            let r = (x.hop[2] - x.hop[0]) / (x.c1 - x.c0) as f32;
            for v in &mut rong[x.c0..x.c1] {
                if *v == 0.0 || x.c1 - x.c0 == 1 {
                    *v = r;
                }
            }
        }
        ra.push((b.hop[1], Khoi::Bang(KhoiBang { hang: b.hang, cot: b.cot, rong, co_ke: true, trai: b.hop[0], o })));
    }
    let ngoai: Vec<&Tu> = k.tu.iter().filter(|w| w.o.is_none_or(|o| khung.contains(&o.0))).collect();
    let mut hang = hang_chu(&ngoai, doc);
    let trai = hang.iter().flatten().map(|m| m.hop[0]).fold(f32::MAX, f32::min);
    let phai = hang.iter().flatten().map(|m| m.hop[2]).fold(0f32, f32::max);
    let ngat = |a: &[Manh], b: &[Manh]| {
        let (y0, y1) = (a[0].hop[3], b[0].hop[1]);
        // Có bảng nằm giữa hai hàng, hoặc cách nhau quá xa
        k.bang.iter().enumerate().filter(|t| !khung.contains(&t.0)).any(|(_, t)| t.hop[1] > a[0].hop[1] && t.hop[1] < b[0].hop[3]) || y1 - y0 > (a[0].hop[3] - a[0].hop[1]) * 2.5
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
