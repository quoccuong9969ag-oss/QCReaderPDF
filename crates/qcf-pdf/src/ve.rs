//! Nét vẽ và mảng tô sáng thêm vào trang. Mỗi hình là một đối tượng có dấu riêng, nên tẩy được từng hình
//! kể cả sau khi lưu và mở lại; nội dung có sẵn của trang không bao giờ bị tẩy.
use crate::{ffi::P, Hop, TaiLieu, Trang};
use anyhow::{bail, Result};
use std::os::raw::{c_int, c_uint, c_ulong};

pub type Diem = (f32, f32);

#[derive(Debug, Clone, PartialEq)]
pub enum Hinh {
    /// Nét bút tự do qua các điểm.
    But(Vec<Diem>),
    Duong(Diem, Diem),
    MuiTen(Diem, Diem),
    Khung(Hop),
    Elip(Hop),
    /// Tô sáng các ô, chữ bên dưới vẫn đọc được.
    To(Vec<Hop>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetVe {
    pub hinh: Hinh,
    pub mau: [u8; 3],
    /// Độ dày nét, tính bằng điểm. Tô sáng thì không dùng.
    pub day: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Khuc {
    Toi(Diem),
    Thang(Diem),
    Cong(Diem, Diem, Diem),
}
use Khuc::*;

const DAU: &std::ffi::CStr = c"QCFVe";
const KHOA: &std::ffi::CStr = c"so";
/// Tỉ lệ để bốn đường cong thành hình tròn.
const TRON: f32 = 0.5523;

/// Bỏ các điểm gần như nằm trên đường nối hai điểm bên cạnh, để nét bút nhẹ và bớt rung tay.
fn gian_diem(p: &[Diem], lech: f32) -> Vec<Diem> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut giu = vec![false; p.len()];
    (giu[0], giu[p.len() - 1]) = (true, true);
    let mut cho = vec![(0, p.len() - 1)];
    while let Some((a, b)) = cho.pop() {
        let Some((k, d)) = (a + 1..b).map(|k| (k, cach_doan(p[k], p[a], p[b]))).max_by(|x, y| x.1.total_cmp(&y.1)) else { continue };
        if d > lech {
            giu[k] = true;
            cho.extend([(a, k), (k, b)]);
        }
    }
    p.iter().zip(giu).filter(|x| x.1).map(|x| *x.0).collect()
}

/// Khoảng cách từ điểm `p` tới đoạn thẳng ab.
pub fn cach_doan(p: Diem, a: Diem, b: Diem) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

impl NetVe {
    /// Đường nét của hình, theo tọa độ trang.
    pub fn khuc(&self) -> Vec<Khuc> {
        let khung = |h: &Hop| [Toi((h[0], h[1])), Thang((h[2], h[1])), Thang((h[2], h[3])), Thang((h[0], h[3])), Thang((h[0], h[1]))];
        match &self.hinh {
            Hinh::But(p) => {
                let p = gian_diem(p, 0.35);
                let Some(&dau) = p.first() else { return vec![] };
                let mut ra = vec![Toi(dau)];
                if p.len() == 1 {
                    // Một chấm: đoạn cực ngắn với đầu nét tròn
                    ra.push(Thang((dau.0 + 0.01, dau.1)));
                }
                // Đường cong trơn đi qua mọi điểm (Catmull-Rom)
                for k in 1..p.len() {
                    let (a, b, c, d) = (p[k.saturating_sub(2)], p[k - 1], p[k], p[(k + 1).min(p.len() - 1)]);
                    ra.push(Cong((b.0 + (c.0 - a.0) / 6.0, b.1 + (c.1 - a.1) / 6.0), (c.0 - (d.0 - b.0) / 6.0, c.1 - (d.1 - b.1) / 6.0), c));
                }
                ra
            }
            Hinh::Duong(a, b) => vec![Toi(*a), Thang(*b)],
            Hinh::MuiTen(a, b) => {
                let g = (a.1 - b.1).atan2(a.0 - b.0);
                let dai = (7.0 + self.day * 3.0).min((a.0 - b.0).hypot(a.1 - b.1).max(1.0));
                let canh = |lech: f32| (b.0 + dai * (g + lech).cos(), b.1 + dai * (g + lech).sin());
                vec![Toi(*a), Thang(*b), Toi(canh(0.45)), Thang(*b), Thang(canh(-0.45))]
            }
            Hinh::Khung(h) => khung(h).to_vec(),
            Hinh::Elip(h) => {
                let (x, y, rx, ry) = ((h[0] + h[2]) / 2.0, (h[1] + h[3]) / 2.0, (h[2] - h[0]) / 2.0, (h[3] - h[1]) / 2.0);
                let (kx, ky) = (rx * TRON, ry * TRON);
                vec![
                    Toi((x + rx, y)),
                    Cong((x + rx, y + ky), (x + kx, y + ry), (x, y + ry)),
                    Cong((x - kx, y + ry), (x - rx, y + ky), (x - rx, y)),
                    Cong((x - rx, y - ky), (x - kx, y - ry), (x, y - ry)),
                    Cong((x + kx, y - ry), (x + rx, y - ky), (x + rx, y)),
                ]
            }
            Hinh::To(ds) => ds.iter().flat_map(khung).collect(),
        }
    }

    /// Các đường gấp khúc gần đúng, để vẽ nháp trên màn hình.
    pub fn gap(&self) -> Vec<Vec<Diem>> {
        let mut ra: Vec<Vec<Diem>> = vec![];
        for k in self.khuc() {
            match k {
                Toi(p) => ra.push(vec![p]),
                Thang(p) => ra.last_mut().unwrap().push(p),
                Cong(c1, c2, p) => {
                    let v = ra.last_mut().unwrap();
                    let a = *v.last().unwrap();
                    let n = (((a.0 - p.0).hypot(a.1 - p.1) / 3.0) as usize).clamp(2, 24);
                    v.extend((1..=n).map(|i| {
                        let t = i as f32 / n as f32;
                        let u = 1.0 - t;
                        let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                        (f(a.0, c1.0, c2.0, p.0), f(a.1, c1.1, c2.1, p.1))
                    }));
                }
            }
        }
        ra
    }

    /// Hình quá nhỏ, thường do bấm nhầm.
    pub fn qua_nho(&self) -> bool {
        let hep = |a: &Diem, b: &Diem| (a.0 - b.0).hypot(a.1 - b.1) < 3.0;
        match &self.hinh {
            Hinh::But(p) => p.is_empty(),
            Hinh::Duong(a, b) | Hinh::MuiTen(a, b) => hep(a, b),
            Hinh::Khung(h) | Hinh::Elip(h) => hep(&(h[0], h[1]), &(h[2], h[3])),
            Hinh::To(v) => v.iter().all(|h| h[2] - h[0] < 1.0 || h[3] - h[1] < 1.0),
        }
    }
}

impl TaiLieu {
    /// Thêm một hình lên trên cùng của trang. `so` để tìm lại đúng hình này.
    pub fn them_net(&mut self, i: usize, n: &NetVe, so: i32) -> Result<()> {
        let khuc = n.khuc();
        let Some(Toi(dau)) = khuc.first().copied() else { return Ok(()) };
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        let v = |p: Diem| t.vao(p.0, p.1);
        unsafe {
            let (x, y) = v(dau);
            let o = (f.FPDFPageObj_CreateNewPath)(x, y);
            if o.is_null() {
                bail!("Không tạo được nét vẽ");
            }
            for k in &khuc[1..] {
                match *k {
                    Toi(p) => (f.FPDFPath_MoveTo)(o, v(p).0, v(p).1),
                    Thang(p) => (f.FPDFPath_LineTo)(o, v(p).0, v(p).1),
                    Cong(a, b, c) => (f.FPDFPath_BezierTo)(o, v(a).0, v(a).1, v(b).0, v(b).1, v(c).0, v(c).1),
                };
            }
            let [r, g, b] = n.mau.map(|m| m as c_uint);
            if matches!(n.hinh, Hinh::To(_)) {
                (f.FPDFPageObj_SetFillColor)(o, r, g, b, 255);
                (f.FPDFPath_SetDrawMode)(o, 2, 0);
                (f.FPDFPageObj_SetBlendMode)(o, c"Multiply".as_ptr());
            } else {
                (f.FPDFPageObj_SetStrokeColor)(o, r, g, b, 255);
                (f.FPDFPageObj_SetStrokeWidth)(o, n.day);
                // Đầu nét và chỗ gấp đều tròn
                (f.FPDFPageObj_SetLineCap)(o, 1);
                (f.FPDFPageObj_SetLineJoin)(o, 1);
                (f.FPDFPath_SetDrawMode)(o, 0, 1);
            }
            let m = (f.FPDFPageObj_AddMark)(o, DAU.as_ptr());
            (f.FPDFPageObjMark_SetIntParam)(self.doc, o, m, KHOA.as_ptr(), so);
            (f.FPDFPage_InsertObject)(t.p, o);
        }
        self.sinh_noi_dung(&t)
    }

    /// Số của hình do app vẽ; None nếu đối tượng có sẵn trong file.
    unsafe fn so_net(&self, o: P) -> Option<i32> {
        let f = self.h();
        if (f.FPDFPageObj_GetType)(o) != 2 {
            return None;
        }
        (0..(f.FPDFPageObj_CountMarks)(o).max(0)).find_map(|k| {
            let m = (f.FPDFPageObj_GetMark)(o, k as c_ulong);
            let (mut b, mut n) = ([0u16; 16], 0);
            if (f.FPDFPageObjMark_GetName)(m, b.as_mut_ptr(), 32, &mut n) == 0 || !String::from_utf16_lossy(&b).starts_with("QCFVe\0") {
                return None;
            }
            let mut so = 0;
            (f.FPDFPageObjMark_GetParamIntValue)(m, KHOA.as_ptr(), &mut so);
            Some(so)
        })
    }

    unsafe fn bo_doi_tuong(&self, t: &Trang, o: P) -> Result<()> {
        (self.h().FPDFPage_RemoveObject)(t.p, o);
        (self.h().FPDFPageObj_Destroy)(o);
        self.sinh_noi_dung(t)
    }

    /// Bỏ hình mới nhất mang số `so`. Trả về false nếu trang không có.
    pub fn bo_net(&mut self, i: usize, so: i32) -> Result<bool> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            let o = (0..(f.FPDFPage_CountObjects)(t.p)).rev().map(|k| (f.FPDFPage_GetObject)(t.p, k)).find(|o| self.so_net(*o) == Some(so));
            o.map(|o| self.bo_doi_tuong(&t, o)).transpose().map(|o| o.is_some())
        }
    }

    /// Hình do app vẽ nằm dưới điểm (x, y), sai lệch tối đa `gan`. Trả về vị trí để đưa cho `tay_net`.
    pub fn net_tai(&self, i: usize, x: f32, y: f32, gan: f32) -> Result<Option<usize>> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        let f = self.h();
        unsafe {
            for k in (0..(f.FPDFPage_CountObjects)(t.p)).rev() {
                let o = (f.FPDFPage_GetObject)(t.p, k);
                if self.so_net(o).is_none() {
                    continue;
                }
                let h = self.hop_dt(&t, o);
                if x < h[0] - gan || x > h[2] + gan || y < h[1] - gan || y > h[3] + gan {
                    continue;
                }
                let (mut to, mut vien): (c_int, c_int) = (0, 0);
                (f.FPDFPath_GetDrawMode)(o, &mut to, &mut vien);
                let mut day = 0f32;
                (f.FPDFPageObj_GetStrokeWidth)(o, &mut day);
                // Điểm của từng khúc, theo tọa độ trang hiển thị
                let mut m = crate::ffi::MaTran::default();
                (f.FPDFPageObj_GetMatrix)(o, &mut m);
                let mut v: Vec<(c_int, Diem)> = vec![];
                for s in 0..(f.FPDFPath_CountSegments)(o) {
                    let s = (f.FPDFPath_GetPathSegment)(o, s);
                    let (mut a, mut b) = (0f32, 0f32);
                    (f.FPDFPathSegment_GetPoint)(s, &mut a, &mut b);
                    v.push(((f.FPDFPathSegment_GetType)(s), t.ra(m.a * a + m.c * b + m.e, m.b * a + m.d * b + m.f)));
                }
                let trung = if vien != 0 {
                    // 2 là chỗ nhấc bút; điểm điều khiển của đường cong nằm sát nét nên nối thẳng qua là đủ
                    v.windows(2).any(|w| w[1].0 != 2 && cach_doan((x, y), w[0].1, w[1].1) <= gan + day / 2.0)
                } else {
                    v.chunks(5).any(|o| {
                        let bien = |g: fn(&Diem) -> f32| o.iter().map(|p| g(&p.1)).fold((f32::MAX, f32::MIN), |a, b| (a.0.min(b), a.1.max(b)));
                        let ((x0, x1), (y0, y1)) = (bien(|p| p.0), bien(|p| p.1));
                        x >= x0 && x <= x1 && y >= y0 && y <= y1
                    })
                };
                if trung {
                    return Ok(Some(k as usize));
                }
            }
        }
        Ok(None)
    }

    /// Tẩy hình ở vị trí `k` do `net_tai` trả về.
    pub fn tay_net(&mut self, i: usize, k: usize) -> Result<()> {
        let _g = self.pdf.giu();
        let t = self.trang(i)?;
        unsafe {
            let o = (self.h().FPDFPage_GetObject)(t.p, k as c_int);
            if o.is_null() || self.so_net(o).is_none() {
                bail!("Trang đã thay đổi, hãy bấm lại");
            }
            self.bo_doi_tuong(&t, o)
        }
    }
}
