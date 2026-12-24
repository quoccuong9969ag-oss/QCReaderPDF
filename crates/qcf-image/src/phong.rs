//! Đổi cỡ ảnh xám. Kết quả trùng từng điểm ảnh với `image::imageops::resize`, nhưng nhanh hơn nhiều lần
//! và không cần ảnh trung gian bốn kênh số thực (khoảng 140 MB với một trang 300 dpi).
use crate::NhiPhan;
use image::GrayImage;

#[derive(Debug, Clone, Copy)]
pub enum Loc {
    Tuyen,
    CatmullRom,
    Lanczos3,
}

impl Loc {
    fn tam(self) -> f32 {
        match self {
            Loc::Tuyen => 1.0,
            Loc::CatmullRom => 2.0,
            Loc::Lanczos3 => 3.0,
        }
    }

    fn nhan(self, x: f32) -> f32 {
        let a = x.abs();
        match self {
            Loc::Tuyen if a < 1.0 => 1.0 - a,
            Loc::CatmullRom if a < 1.0 => (9.0 * a.powi(3) + -15.0 * a.powi(2) + 6.0) / 6.0,
            Loc::CatmullRom if a < 2.0 => (-3.0 * a.powi(3) + 15.0 * a.powi(2) + -24.0 * a + 12.0) / 6.0,
            Loc::Lanczos3 if a < 3.0 => sinc(x) * sinc(x / 3.0),
            _ => 0.0,
        }
    }
}

fn sinc(t: f32) -> f32 {
    let a = t * std::f32::consts::PI;
    if t == 0.0 { 1.0 } else { a.sin() / a }
}

/// Với mỗi điểm ra: điểm vào đầu tiên và các trọng số.
fn trong_so(vao: u32, ra: u32, loc: Loc) -> Vec<(usize, Vec<f32>)> {
    let ti = vao as f32 / ra as f32;
    let sti = if ti < 1.0 { 1.0 } else { ti };
    let ban = loc.tam() * sti;
    (0..ra)
        .map(|o| {
            let giua = (o as f32 + 0.5) * ti;
            let a = ((giua - ban).floor() as i64).clamp(0, vao as i64 - 1);
            let b = ((giua + ban).ceil() as i64).clamp(a + 1, vao as i64);
            let giua = giua - 0.5;
            let mut w: Vec<f32> = (a..b).map(|i| loc.nhan((i as u32 as f32 - giua) / sti)).collect();
            let tong = w.iter().fold(0.0, |s, v| s + v);
            w.iter_mut().for_each(|v| *v /= tong);
            (a as usize, w)
        })
        .collect()
}

pub fn doi_co(im: &GrayImage, rong: u32, cao: u32, loc: Loc) -> GrayImage {
    if im.width() == 0 || im.height() == 0 || rong == 0 || cao == 0 {
        return GrayImage::new(rong, cao);
    }
    if im.dimensions() == (rong, cao) {
        return im.clone();
    }
    /// Số hàng làm một lượt, đủ nhỏ để nằm trong bộ nhớ đệm của CPU.
    const DAI: usize = 32;
    let (w, nw) = (im.width() as usize, rong as usize);
    let (doc, ngang) = (trong_so(im.height(), cao, loc), trong_so(im.width(), rong, loc));
    let d = im.as_raw();
    let mut ra = GrayImage::new(rong, cao);
    // `cot` là dải hàng đã đổi cỡ theo chiều đứng, xếp theo cột để chiều ngang cũng cộng được cả dải một lúc
    let (mut hang, mut cot) = (vec![0f32; w], vec![0f32; w * DAI]);
    for (ra, doc) in ra.as_mut().chunks_mut(nw * DAI).zip(doc.chunks(DAI)) {
        for (y, (dau, ws)) in doc.iter().enumerate() {
            hang.fill(0.0);
            for (i, &t) in ws.iter().enumerate() {
                for (h, &v) in hang.iter_mut().zip(&d[(dau + i) * w..]) {
                    *h += v as f32 * t;
                }
            }
            for (c, &h) in cot.chunks_exact_mut(DAI).zip(&hang) {
                c[y] = h;
            }
        }
        for (x, (dau, ws)) in ngang.iter().enumerate() {
            let mut t = [0f32; DAI];
            for (c, &w) in cot[dau * DAI..].chunks_exact(DAI).zip(ws) {
                for (t, &v) in t.iter_mut().zip(c) {
                    *t += v * w;
                }
            }
            for (ra, t) in ra.chunks_exact_mut(nw).zip(t) {
                ra[x] = t.clamp(0.0, 255.0).round() as u8;
            }
        }
    }
    ra
}

/// Đổi cỡ mặt nạ, mỗi điểm lấy điểm gần nhất.
pub fn gan_nhat(b: &NhiPhan, w: usize, h: usize) -> NhiPhan {
    let vi_tri = |vao: usize, ra: usize| (0..ra).map(move |o| (((o as f32 + 0.5) * (vao as f32 / ra as f32)) as usize).min(vao - 1));
    let cot: Vec<usize> = vi_tri(b.w, w).collect();
    let mut d = Vec::with_capacity(w * h);
    for y in vi_tri(b.h, h) {
        let hang = b.hang(y);
        d.extend(cot.iter().map(|&x| hang[x]));
    }
    NhiPhan { w, h, d }
}

#[cfg(test)]
mod kiem {
    use super::*;
    use image::imageops::{resize, FilterType};

    #[test]
    fn trung_voi_thu_vien_image() {
        // Ảnh giả ngẫu nhiên, có cả vùng trắng và đen tuyệt đối
        let mut s = 7u32;
        let a = GrayImage::from_fn(97, 61, |x, _| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            image::Luma([if x % 9 < 2 { 255 } else if x % 13 == 0 { 0 } else { (s >> 24) as u8 }])
        });
        for (nw, nh) in [(97, 61), (146, 92), (300, 32), (40, 32), (31, 200), (1, 1)] {
            for (l, f) in [(Loc::Tuyen, FilterType::Triangle), (Loc::CatmullRom, FilterType::CatmullRom), (Loc::Lanczos3, FilterType::Lanczos3)] {
                assert!(doi_co(&a, nw, nh, l) == resize(&a, nw, nh, f), "{nw}x{nh} {l:?}");
            }
            let b = gan_nhat(&NhiPhan { w: 97, h: 61, d: a.as_raw().clone() }, nw as usize, nh as usize);
            assert!(b.d == resize(&a, nw, nh, FilterType::Nearest).into_raw(), "{nw}x{nh}");
        }
    }
}
