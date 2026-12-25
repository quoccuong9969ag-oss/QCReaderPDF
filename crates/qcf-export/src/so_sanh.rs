//! So sánh tương đối hai PDF. Trang có chữ thì so theo từ, nên chữ dời chỗ không bị báo khác.
//! Trang quét chưa OCR thì so theo hình, đã căn thẳng và chịu được lệch nhẹ giữa hai lần quét.
use crate::trang;
use anyhow::{bail, Result};
use image::RgbImage;
use qcf_image::{do_nghieng, gom_hop, nhi_phan, NhiPhan, O};
use qcf_ocr::{Hop, KetQuaTrang};
use qcf_pdf::{sua::Kieu, Pdf, TaiLieu};
use std::{collections::HashMap, ops::Range, path::Path};

/// Một bên của phép so.
pub struct Ben {
    pub tl: TaiLieu,
    /// Chữ của từng trang; None là trang quét chưa OCR.
    pub kq: Vec<Option<KetQuaTrang>>,
    pub ten: String,
}

impl Ben {
    pub fn moi(tl: TaiLieu, ten: String) -> Result<Self> {
        let kq = (0..tl.so_trang())
            .map(|i| match trang::kq_da_luu(&tl, i) {
                Some(k) => Ok(Some(k)),
                None if trang::can_ocr(&tl, i)? => Ok(None),
                None => trang::lay_chu(&tl, i, &Default::default()).map(Some),
            })
            .collect::<Result<_>>()?;
        Ok(Self { tl, kq, ten })
    }

    pub fn mo(pdf: &Pdf, p: &Path) -> Result<Self> {
        Self::moi(pdf.mo_tep(p)?, p.file_name().unwrap_or_default().to_string_lossy().into())
    }

    /// Số trang chưa có chữ.
    pub fn chua_ocr(&self) -> usize {
        self.kq.iter().filter(|k| k.is_none()).count()
    }
}

/// Một chỗ khác nhau. Hộp tính bằng điểm trên trang của từng bên.
#[derive(Debug, Clone, Default)]
pub struct Muc {
    pub a: Vec<(usize, Hop)>,
    pub b: Vec<(usize, Hop)>,
    pub chu_a: String,
    pub chu_b: String,
}

impl Muc {
    pub fn nhan_trang(&self) -> String {
        match (self.a.first(), self.b.first()) {
            (Some(a), Some(b)) if a.0 != b.0 => format!("Trang {} / {}", a.0 + 1, b.0 + 1),
            (Some(a), _) | (None, Some(a)) => format!("Trang {}", a.0 + 1),
            _ => String::new(),
        }
    }
}

pub struct KetQuaSo {
    pub muc: Vec<Muc>,
    /// Số cặp trang phải so theo hình.
    pub theo_hinh: usize,
    /// PDF đối chiếu: danh sách chỗ khác, rồi từng cặp trang đặt cạnh nhau.
    pub ban_doi_chieu: TaiLieu,
}

pub fn so_sanh(a: &Ben, b: &Ben, dung: &dyn Fn() -> bool, bao: &dyn Fn(usize, usize)) -> Result<KetQuaSo> {
    let (na, nb) = (a.kq.len(), b.kq.len());
    let mut muc = vec![];
    let mut theo_hinh = 0;
    if a.chua_ocr() + b.chua_ocr() == 0 {
        // So liền cả tài liệu, để đoạn văn bị đẩy sang trang sau không thành khác nhau
        muc = so_chu(&ds_tu(a, 0..na), &ds_tu(b, 0..nb));
    } else {
        for i in 0..na.max(nb) {
            if dung() {
                bail!(qcf_ocr::DA_HUY);
            }
            bao(i + 1, na.max(nb));
            match (a.kq.get(i), b.kq.get(i)) {
                (Some(Some(_)), Some(Some(_))) => muc.extend(so_chu(&ds_tu(a, i..i + 1), &ds_tu(b, i..i + 1))),
                (Some(_), Some(_)) => {
                    theo_hinh += 1;
                    muc.extend(so_hinh(&a.tl, &b.tl, i)?);
                }
                (Some(_), None) => muc.push(Muc { a: vec![(i, ca_trang(&a.tl, i)?)], chu_a: "(cả trang)".into(), chu_b: "(không có trang này)".into(), ..Default::default() }),
                _ => muc.push(Muc { b: vec![(i, ca_trang(&b.tl, i)?)], chu_a: "(không có trang này)".into(), chu_b: "(cả trang)".into(), ..Default::default() }),
            }
        }
    }
    if dung() {
        bail!(qcf_ocr::DA_HUY);
    }
    let ban_doi_chieu = dung_ban(a, b, &muc, theo_hinh)?;
    Ok(KetQuaSo { muc, theo_hinh, ban_doi_chieu })
}

fn ca_trang(t: &TaiLieu, i: usize) -> Result<Hop> {
    let (w, h) = t.co_trang(i)?;
    Ok([0.0, 0.0, w, h])
}

// ---- So theo chữ ----

struct TuSo {
    trang: usize,
    hop: Hop,
    c: String,
    /// Dạng dùng để so: bỏ dấu câu hai đầu.
    gon: String,
}

/// Các từ theo hàng từ trên xuống, trong hàng từ trái sang. Hai file do phần mềm khác nhau tạo ra vẫn cùng thứ tự.
fn ds_tu(b: &Ben, trang: Range<usize>) -> Vec<TuSo> {
    let mut ra = vec![];
    for i in trang {
        let Some(k) = &b.kq[i] else { continue };
        let doc = k.goc.to_radians().tan();
        let y = |h: &Hop| (h[1] + h[3]) / 2.0 - (h[0] + h[2]) / 2.0 * doc;
        let mut v: Vec<TuSo> = k
            .tu
            .iter()
            .flat_map(|w| w.c.split_whitespace().map(|c| TuSo { trang: i, hop: w.hop, c: c.into(), gon: c.trim_matches(|c: char| ".,;:'\"“”‘’…•".contains(c)).into() }))
            .filter(|w| w.gon.chars().any(char::is_alphanumeric))
            .collect();
        v.sort_by(|p, q| y(&p.hop).total_cmp(&y(&q.hop)));
        let (mut hang, mut moc): (Vec<Vec<TuSo>>, f32) = (vec![], f32::MIN);
        for w in v {
            let (yy, cao) = (y(&w.hop), w.hop[3] - w.hop[1]);
            if (yy - moc).abs() < cao * 0.45 {
                let h = hang.last_mut().unwrap();
                h.push(w);
                moc += (yy - moc) / h.len() as f32;
            } else {
                moc = yy;
                hang.push(vec![w]);
            }
        }
        for mut h in hang {
            h.sort_by(|p, q| p.hop[0].total_cmp(&q.hop[0]));
            ra.extend(h);
        }
    }
    ra
}

/// Các đoạn khác nhau giữa hai dãy, theo thuật toán Myers. Khác quá nhiều thì trả về một đoạn lớn.
fn so_day(a: &[u32], b: &[u32]) -> Vec<(Range<usize>, Range<usize>)> {
    const TOI_DA: usize = 3000;
    let dau = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let cuoi = a[dau..].iter().rev().zip(b[dau..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[dau..a.len() - cuoi], &b[dau..b.len() - cuoi]);
    let (n, m) = (x.len() as i32, y.len() as i32);
    if n == 0 && m == 0 {
        return vec![];
    }
    let gh = ((n + m) as usize).min(TOI_DA);
    let mut v = vec![0i32; 2 * gh + 3];
    let mut vet: Vec<Vec<i32>> = vec![];
    let giua = gh as i32 + 1;
    let mut toi = None;
    'ngoai: for d in 0..=gh as i32 {
        vet.push(v[(giua - d - 1) as usize..=(giua + d + 1) as usize].to_vec());
        for k in (-d..=d).step_by(2) {
            let o = (giua + k) as usize;
            let mut i = if k == -d || (k != d && v[o - 1] < v[o + 1]) { v[o + 1] } else { v[o - 1] + 1 };
            while i < n && i - k < m && i - k >= 0 && x[i as usize] == y[(i - k) as usize] {
                i += 1;
            }
            v[o] = i;
            if i >= n && i - k >= m {
                toi = Some(d);
                break 'ngoai;
            }
        }
    }
    let Some(d) = toi else { return vec![(dau..a.len() - cuoi, dau..b.len() - cuoi)] };
    // Lần ngược: gom các bước thêm, bỏ liền nhau
    let (mut i, mut j) = (n, m);
    let mut ra: Vec<(Range<usize>, Range<usize>)> = vec![];
    for d in (1..=d).rev() {
        let t = &vet[d as usize];
        let (k, o) = (i - j, |k: i32| t[(k + d + 1) as usize]);
        let k0 = if k == -d || (k != d && o(k - 1) < o(k + 1)) { k + 1 } else { k - 1 };
        let (i0, j0) = (o(k0), o(k0) - k0);
        let (i1, j1) = if k0 > k { (i0, j0 + 1) } else { (i0 + 1, j0) };
        let r = (dau + i0 as usize..dau + i1 as usize, dau + j0 as usize..dau + j1 as usize);
        match ra.last_mut() {
            Some(c) if c.0.start == r.0.end && c.1.start == r.1.end => (c.0.start, c.1.start) = (r.0.start, r.1.start),
            _ => ra.push(r),
        }
        (i, j) = (i0, j0);
    }
    ra.reverse();
    ra
}

fn danh_so<'a>(v: &'a [TuSo], so: &mut HashMap<&'a str, u32>) -> Vec<u32> {
    v.iter()
        .map(|w| {
            let n = so.len() as u32;
            *so.entry(&w.gon).or_insert(n)
        })
        .collect()
}

fn so_chu(a: &[TuSo], b: &[TuSo]) -> Vec<Muc> {
    let mut so = HashMap::new();
    let (x, y) = (danh_so(a, &mut so), danh_so(b, &mut so));
    // Một từ giống nhau kẹt giữa hai chỗ khác thường chỉ là trùng hợp: gộp lại cho dễ đọc
    let mut gop: Vec<(Range<usize>, Range<usize>)> = vec![];
    for k in so_day(&x, &y) {
        match gop.last_mut() {
            Some(c) if k.0.start - c.0.end <= 1 && a.get(c.0.end).is_none_or(|w| w.gon.chars().count() <= 3) => (c.0.end, c.1.end) = (k.0.end, k.1.end),
            _ => gop.push(k),
        }
    }
    let noi = |v: &[TuSo]| v.iter().map(|w| w.c.as_str()).collect::<Vec<_>>().join(" ");
    let lien = |v: &[TuSo]| v.iter().map(|w| w.gon.as_str()).collect::<String>();
    let mut ra: Vec<(Range<usize>, Range<usize>)> = gop.into_iter().filter(|(p, q)| lien(&a[p.clone()]) != lien(&b[q.clone()])).collect();
    // Từ bị báo mất ở chỗ này và thêm ở ngay gần đó: chỉ là đổi thứ tự đọc
    let gan = |p: &TuSo, q: &TuSo| p.trang == q.trang && (p.hop[0] - q.hop[0]).abs() < 12.0 && (p.hop[1] - q.hop[1]).abs() < 12.0;
    let mut bo = vec![false; ra.len()];
    for i in 0..ra.len() {
        for j in i + 1..ra.len().min(i + 12) {
            for (m, n) in [(i, j), (j, i)] {
                let (p, q) = (&ra[m], &ra[n]);
                if !bo[i] && !bo[j] && p.1.is_empty() && q.0.is_empty() && x[p.0.clone()] == y[q.1.clone()] && gan(&a[p.0.start], &b[q.1.start]) {
                    (bo[i], bo[j]) = (true, true);
                }
            }
        }
    }
    let mut k = 0;
    ra.retain(|_| {
        k += 1;
        !bo[k - 1]
    });
    ra.into_iter().map(|(p, q)| Muc { a: hop_dong(&a[p.clone()]), b: hop_dong(&b[q.clone()]), chu_a: noi(&a[p]), chu_b: noi(&b[q]) }).collect()
}

/// Gộp hộp của các từ đứng liền nhau trên một dòng.
fn hop_dong(v: &[TuSo]) -> Vec<(usize, Hop)> {
    let mut ra: Vec<(usize, Hop)> = vec![];
    for w in v {
        let h = w.hop;
        match ra.last_mut() {
            Some((t, c)) if *t == w.trang && c[3].min(h[3]) - c[1].max(h[1]) > (h[3] - h[1]) * 0.5 && h[0] >= c[0] && h[0] - c[2] < (h[3] - h[1]) * 1.5 => *c = [c[0], c[1].min(h[1]), c[2].max(h[2]), c[3].max(h[3])],
            _ => ra.push((w.trang, h)),
        }
    }
    ra
}

// ---- So theo hình ----

const D: f32 = 150.0;

/// Mực trên trang đã xoay thẳng, kèm góc để đổi hộp về trang gốc.
struct Hinh {
    b: NhiPhan,
    goc: f32,
}

impl Hinh {
    /// Trả về nét rõ và mọi nét kể cả nét mờ. Nét rõ ở bên này phải không thấy cả nét mờ ở bên kia mới là khác,
    /// vì đường kẻ nhạt có thể rõ ở lần quét này mà mờ ở lần quét kia.
    fn moi(im: &RgbImage) -> (Self, Self) {
        let xam = image::DynamicImage::ImageRgb8(im.clone()).to_luma8();
        let g = nhi_phan(&xam, 15, 0.22);
        let goc = do_nghieng(&g);
        let goc = if goc.abs() < 0.04 { 0.0 } else { goc };
        (Self::thang(&g, goc), Self::thang(&nhi_phan(&xam, 15, 0.08), goc))
    }
    fn thang(g: &NhiPhan, goc: f32) -> Self {
        let mut h = Self { goc, b: NhiPhan::trong(g.w, g.h) };
        for y in 0..g.h {
            for x in 0..g.w {
                let (u, v) = h.goc(x as f32, y as f32);
                let (u, v) = (u.round(), v.round());
                if u >= 0.0 && v >= 0.0 && (u as usize) < g.w && (v as usize) < g.h {
                    h.b.d[y * g.w + x] = g.d[v as usize * g.w + u as usize];
                }
            }
        }
        h
    }
    /// Điểm trên trang thẳng ứng với điểm nào trên trang gốc.
    fn goc(&self, x: f32, y: f32) -> (f32, f32) {
        let (cx, cy) = (self.b.w as f32 / 2.0, self.b.h as f32 / 2.0);
        let (s, c) = self.goc.to_radians().sin_cos();
        (cx + (x - cx) * c - (y - cy) * s, cy + (x - cx) * s + (y - cy) * c)
    }
    fn muc(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.b.w && (y as usize) < self.b.h && self.b.d[y as usize * self.b.w + x as usize] == 1
    }
    fn hop(&self, o: O) -> Hop {
        let (cx, cy) = self.goc((o[0] + o[2]) as f32 / 2.0, (o[1] + o[3]) as f32 / 2.0);
        let (rw, rh) = ((o[2] - o[0]) as f32 / 2.0, (o[3] - o[1]) as f32 / 2.0);
        [cx - rw, cy - rh, cx + rw, cy + rh].map(|v| v * 72.0 / D)
    }
    fn no(&self, r: i32) -> Hinh {
        let mut b = NhiPhan::trong(self.b.w, self.b.h);
        for y in 0..b.h as i32 {
            for x in 0..b.w as i32 {
                if self.b.d[y as usize * b.w + x as usize] == 1 {
                    for v in (y - r).max(0)..(y + r + 1).min(b.h as i32) {
                        let h = v as usize * b.w;
                        b.d[h + (x - r).max(0) as usize..h + (x + r + 1).min(b.w as i32) as usize].fill(1);
                    }
                }
            }
        }
        Hinh { b, goc: self.goc }
    }
}

/// Độ dời làm hai dãy tổng mực khớp nhau nhất.
fn doi_chung(a: &[u32], b: &[u32]) -> i32 {
    let diem = |d: i32| -> u64 { a.iter().enumerate().map(|(i, &v)| v as u64 * *b.get((i as i32 + d) as usize).unwrap_or(&0) as u64).sum() };
    (-120..=120).max_by_key(|&d| (diem(d), -i32::abs(d))).unwrap()
}

/// Vùng mực của `a` không thấy ở `b`, tính trên trang thẳng của `a`.
fn thieu(a: &Hinh, b: &Hinh) -> Vec<O> {
    const KHOI: usize = 120;
    const OX: usize = 30;
    const OY: usize = 20;
    let hang = |h: &Hinh| (0..h.b.h).map(|y| h.b.hang(y).iter().map(|v| *v as u32).sum()).collect::<Vec<u32>>();
    let cot = |h: &Hinh| {
        let mut c = vec![0u32; h.b.w];
        (0..h.b.h).for_each(|y| c.iter_mut().zip(h.b.hang(y)).for_each(|(c, v)| *c += *v as u32));
        c
    };
    let (cx, cy) = (doi_chung(&cot(a), &cot(b)), doi_chung(&hang(a), &hang(b)));
    let (b1, b2) = (b.no(1), b.no(2));
    let mut ra = vec![];
    for ky in (0..a.b.h).step_by(KHOI) {
        for kx in (0..a.b.w).step_by(KHOI) {
            let (x1, y1) = ((kx + KHOI).min(a.b.w), (ky + KHOI).min(a.b.h));
            let diem: Vec<(i32, i32)> = (ky..y1).flat_map(|y| (kx..x1).map(move |x| (x, y))).filter(|&(x, y)| a.b.d[y * a.b.w + x] == 1).map(|(x, y)| (x as i32, y as i32)).collect();
            if diem.is_empty() {
                continue;
            }
            let buoc = (diem.len() / 1200).max(1);
            // Hai lần quét co giãn khác nhau một chút: mỗi khối tự tìm độ dời của mình
            let khop = |dx: i32, dy: i32| diem.iter().step_by(buoc).filter(|p| b1.muc(p.0 + dx, p.1 + dy)).count();
            let (dx, dy) = (-14..=14).flat_map(|u| (-14..=14).map(move |v| (u, v))).max_by_key(|&(u, v)| (khop(cx + u, cy + v), -(u * u + v * v))).map(|(u, v)| (cx + u, cy + v)).unwrap();
            let mut o: HashMap<(i32, i32), (usize, usize)> = HashMap::new();
            for (x, y) in diem {
                let d = o.entry((x / OX as i32, y / OY as i32)).or_default();
                d.0 += 1;
                d.1 += !b2.muc(x + dx, y + dy) as usize;
            }
            ra.extend(o.into_iter().filter(|(_, d)| d.1 >= 14 && d.1 * 6 >= d.0).map(|((x, y), _)| [x * OX as i32, y * OY as i32, (x + 1) * OX as i32, (y + 1) * OY as i32]));
        }
    }
    gom_hop(&mut ra, 12);
    ra
}

fn so_hinh(a: &TaiLieu, b: &TaiLieu, i: usize) -> Result<Vec<Muc>> {
    let (x, y) = (Hinh::moi(&a.ve_trang(i, D)?), Hinh::moi(&b.ve_trang(i, D)?));
    let (p, q) = (thieu(&x.0, &y.1), thieu(&y.0, &x.1));
    let (x, y) = (x.0, y.0);
    let (mut p, mut q): (Vec<Hop>, Vec<Hop>) = (p.into_iter().map(|o| x.hop(o)).collect(), q.into_iter().map(|o| y.hop(o)).collect());
    let tren = |u: &Hop, v: &Hop| u[1].total_cmp(&v[1]);
    p.sort_by(tren);
    q.sort_by(tren);
    if p.is_empty() && q.is_empty() {
        return Ok(vec![]);
    }
    let nhan = |n: usize| if n == 0 { "(không có nét lạ)".to_string() } else { format!("{n} vùng có nét khác (so theo hình)") };
    Ok(vec![Muc { chu_a: nhan(p.len()), chu_b: nhan(q.len()), a: p.into_iter().map(|h| (i, h)).collect(), b: q.into_iter().map(|h| (i, h)).collect() }])
}

// ---- Bản đối chiếu ----

const RONG: f32 = 842.0;
const CAO: f32 = 643.0;

/// Cắt cho vừa cột và bỏ ký tự font đi kèm không có.
fn vua(s: &str, n: usize) -> String {
    let s: String = s.chars().map(|c| if TaiLieu::font_du_chu(c.encode_utf8(&mut [0; 4])) { c } else { '■' }).collect();
    if s.chars().count() <= n { s } else { s.chars().take(n - 1).chain(['…']).collect() }
}

fn dung_ban(a: &Ben, b: &Ben, muc: &[Muc], theo_hinh: usize) -> Result<TaiLieu> {
    const DONG: usize = 36;
    const TOI_DA: usize = 720;
    let mut t = TaiLieu::ghep_doi(&a.tl, &b.tl, RONG, CAO)?;
    let chu = |co: f32| Kieu { co, ..Default::default() };
    let dam = |co: f32, mau: [u8; 3]| Kieu { co, mau, dam: true, ..Default::default() };
    let (do_, xanh) = ([200, 0, 0], [0, 120, 0]);
    let (ten_a, ten_b) = (vua(&a.ten, 60), vua(&b.ten, 60));
    for i in 0..a.kq.len().max(b.kq.len()) {
        let mut so: Vec<(f32, f32, String, Kieu)> = vec![(12.0, 15.0, format!("Bản này: {ten_a} - trang {}", i + 1), chu(8.0)), (RONG / 2.0 + 12.0, 15.0, format!("Bản kia: {ten_b} - trang {}", i + 1), chu(8.0))];
        for (ben, x0, mau) in [(a, 0.0, do_), (b, RONG / 2.0, xanh)] {
            if i >= ben.kq.len() {
                continue;
            }
            let (w, h) = ben.tl.co_trang(i)?;
            let k = (RONG / 2.0 / w).min(CAO / h);
            let (lx, ly) = (x0 + (RONG / 2.0 - w * k) / 2.0, (CAO - h * k) / 2.0);
            let mut vung = vec![];
            for (n, m) in muc.iter().enumerate() {
                let ds = if x0 == 0.0 { &m.a } else { &m.b };
                for (j, (_, h)) in ds.iter().filter(|d| d.0 == i).enumerate() {
                    let g = [lx + h[0] * k - 1.0, ly + h[1] * k - 1.0, lx + h[2] * k + 1.0, ly + h[3] * k + 1.0];
                    if j == 0 {
                        so.push((g[0], g[1] - 0.5, (n + 1).to_string(), dam(5.0, mau)));
                    }
                    vung.push(g);
                }
            }
            t.to_vung(i, &vung, mau)?;
        }
        t.them_nhieu_chu(i, &so.iter().map(|d| (d.0, d.1, d.2.as_str(), d.3)).collect::<Vec<_>>())?;
    }
    let so_to = muc.len().min(TOI_DA).div_ceil(DONG).max(1);
    for to in 0..so_to {
        let mut d: Vec<(f32, f32, String, Kieu)> = vec![];
        if to == 0 {
            d.push((30.0, 32.0, if muc.is_empty() { "Không thấy chỗ khác nhau".into() } else { format!("Có {} chỗ khác nhau", muc.len()) }, dam(15.0, [0, 0, 0])));
            d.push((30.0, 48.0, "Kết quả tương đối: chữ OCR sai cũng bị báo khác, và có thể sót. Hãy đối chiếu lại với bản gốc.".into(), chu(9.0)));
            if theo_hinh > 0 {
                d.push((30.0, 60.0, format!("{theo_hinh} cặp trang có bản quét chưa OCR nên chỉ so theo hình, dễ sót chỗ đổi nhỏ như một chữ số."), chu(9.0)));
            }
        }
        d.push((70.0, 78.0, format!("Bản này: {ten_a}"), dam(9.0, do_)));
        d.push((460.0, 78.0, format!("Bản kia: {ten_b}"), dam(9.0, xanh)));
        for (n, m) in muc.iter().take(TOI_DA).enumerate().skip(to * DONG).take(DONG) {
            let y = 94.0 + (n % DONG) as f32 * 14.5;
            let hoac = |s: &str| if s.is_empty() { "(không có)".to_string() } else { vua(s, 58) };
            d.push((12.0, y, format!("{}. {}", n + 1, m.nhan_trang().replace("Trang ", "tr.")), chu(8.0)));
            d.push((70.0, y, hoac(&m.chu_a), chu(9.0)));
            d.push((460.0, y, hoac(&m.chu_b), chu(9.0)));
        }
        if to + 1 == so_to && muc.len() > TOI_DA {
            d.push((30.0, CAO - 14.0, format!("Còn {} chỗ nữa không ghi ở đây, xem trên các trang sau.", muc.len() - TOI_DA), chu(9.0)));
        }
        t.trang_moi(to, RONG, CAO)?;
        t.them_nhieu_chu(to, &d.iter().map(|d| (d.0, d.1, d.2.as_str(), d.3)).collect::<Vec<_>>())?;
    }
    Ok(t)
}

#[cfg(test)]
mod kiem {
    use super::*;

    fn tu(s: &str) -> Vec<TuSo> {
        s.split(' ').enumerate().map(|(i, c)| TuSo { trang: 0, hop: [i as f32 * 50.0, 10.0, i as f32 * 50.0 + 40.0, 20.0], c: c.into(), gon: c.trim_matches(['.', ',']).into() }).collect()
    }
    fn so(a: &str, b: &str) -> Vec<(String, String)> {
        so_chu(&tu(a), &tu(b)).into_iter().map(|m| (m.chu_a, m.chu_b)).collect()
    }
    fn cap(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn so_theo_chu() {
        assert!(so("Độ ẩm 0,9 đạt.", "Độ ẩm 0,9 đạt").is_empty());
        assert_eq!(so("Độ ẩm 0,9 đạt", "Độ ẩm 0,8 đạt"), [cap("0,9", "0,8")]);
        assert_eq!(so("một hai ba bốn năm", "một ba bốn năm sáu"), [cap("hai", ""), cap("", "sáu")]);
        // Cách tách từ khác nhau không phải là khác nội dung
        assert!(so("hàm lượng 10 mg mỗi viên", "hàm lượng 10mg mỗi viên").is_empty());
        assert_eq!(so("a", "b"), [cap("a", "b")]);
    }

    #[test]
    fn so_hai_file_co_chu() {
        let pdf = Pdf::mo(&qcf_ocr::CongCu::tim().pdfium).unwrap();
        let file = |dong: &[&str]| {
            let mut t = pdf.moi();
            for (k, d) in dong.chunks(3).enumerate() {
                t.trang_moi(k, 595.0, 842.0).unwrap();
                let v: Vec<_> = d.iter().enumerate().map(|(i, s)| (72.0, 100.0 + i as f32 * 20.0, *s, Kieu::default())).collect();
                t.them_nhieu_chu(k, &v).unwrap();
            }
            Ben::moi(t, "a.pdf".into()).unwrap()
        };
        let a = file(&["Phiếu kiểm nghiệm nguyên liệu", "Độ ẩm 0,9 đạt yêu cầu", "Số lô AB123456", "Người kiểm nghiệm ký tên"]);
        // Thêm một dòng ở đầu đẩy một dòng sang trang sau; chỉ dòng thêm và con số đổi mới là khác
        let b = file(&["Bản sửa đổi", "Phiếu kiểm nghiệm nguyên liệu", "Độ ẩm 0,8 đạt yêu cầu", "Số lô AB123456", "Người kiểm nghiệm ký tên"]);
        let k = so_sanh(&a, &b, &|| false, &|_, _| {}).unwrap();
        let c: Vec<_> = k.muc.iter().map(|m| (m.chu_a.as_str(), m.chu_b.as_str())).collect();
        assert_eq!(c, [("", "Bản sửa đổi"), ("0,9", "0,8")]);
        assert_eq!((k.theo_hinh, k.ban_doi_chieu.so_trang()), (0, 3));
        let h = k.muc[1].a[0].1;
        assert!((h[1] - 110.0).abs() < 6.0 && h[0] > 90.0, "{h:?}");
        // Bản đối chiếu mở lại được và vẫn tìm được chữ của cả hai bên
        let t = pdf.tu_byte(k.ban_doi_chieu.thanh_byte().unwrap()).unwrap();
        let s: Vec<String> = t.dong_tu(1).unwrap().into_iter().flatten().map(|w| w.c).collect();
        assert!(s.contains(&"0,9".into()) && s.contains(&"0,8".into()), "{s:?}");
    }

    #[test]
    fn myers_dung_voi_day_ngau_nhien() {
        let mut s = 7u32;
        let mut ng = |n: u32| {
            s = s.wrapping_mul(1103515245).wrapping_add(12345);
            (s >> 16) % n
        };
        for _ in 0..500 {
            let a: Vec<u32> = (0..ng(30)).map(|_| ng(5)).collect();
            let b: Vec<u32> = (0..ng(30)).map(|_| ng(5)).collect();
            // Thay các đoạn khác của a bằng đoạn của b phải ra đúng b
            let (mut c, mut vt): (Vec<u32>, usize) = (vec![], 0);
            for (p, q) in so_day(&a, &b) {
                c.extend(&a[vt..p.start]);
                c.extend(&b[q]);
                vt = p.end;
            }
            c.extend(&a[vt..]);
            assert_eq!(c, b, "{a:?}");
        }
    }
}
