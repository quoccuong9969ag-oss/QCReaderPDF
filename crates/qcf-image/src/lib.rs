//! Xử lý ảnh trang: làm thẳng, bỏ đường kẻ, cắt dòng. Mọi ngưỡng tính theo ảnh 300 dpi.
use image::{GrayImage, Luma, RgbImage};
use imageproc::geometric_transformations::{warp, Border, Interpolation, Projection};

pub mod bang;
pub mod dong;
pub mod phong;
pub mod tep;
pub use bang::{Bang, OBang};
pub use dong::{cat_dong, Dong};

/// [x0, y0, x1, y1], x1 và y1 không thuộc hộp.
pub type O = [i32; 4];

/// Ảnh nhị phân: 1 là mực.
#[derive(Clone)]
pub struct NhiPhan {
    pub w: usize,
    pub h: usize,
    pub d: Vec<u8>,
}

impl NhiPhan {
    pub fn trong(w: usize, h: usize) -> Self {
        Self { w, h, d: vec![0; w * h] }
    }
    pub fn hang(&self, y: usize) -> &[u8] {
        &self.d[y * self.w..(y + 1) * self.w]
    }
}

pub struct TrangSach {
    /// Ảnh xám 300 dpi đã thẳng và đã bỏ đường kẻ.
    pub xam: GrayImage,
    pub muc: NhiPhan,
    /// Đường kẻ đứng: x, y0, y1.
    pub ke_dung: Vec<(i32, i32, i32)>,
    /// Đường kẻ ngang: y, x0, x1.
    pub ke_ngang: Vec<(i32, i32, i32)>,
    /// Mảng nền tối đã đảo màu, thường là hàng tiêu đề bảng.
    pub mang_toi: Vec<O>,
    /// Vùng mực đỏ (thường là con dấu) đã tách ra.
    pub vung_do: Vec<O>,
    /// Góc đã xoay, độ.
    pub goc: f32,
    ti_le: f32,
    nguoc: Projection,
}

impl TrangSach {
    /// Bảng dựng từ đường kẻ. Mép của mảng nền tối (hàng tiêu đề) cũng là đường kẻ.
    pub fn bang(&self) -> Vec<Bang> {
        let (mut dung, mut ngang) = (self.ke_dung.clone(), self.ke_ngang.clone());
        for m in &self.mang_toi {
            ngang.extend([(m[1], m[0], m[2]), (m[3], m[0], m[2])]);
            for d in dung.iter_mut().filter(|d| d.0 > m[0] - 12 && d.0 < m[2] + 12 && d.1 > m[1] && d.1 < m[3] + 20 && d.2 > m[3]) {
                // Chữ tiêu đề vắt ngang qua cột thì ô tiêu đề đó gộp nhiều cột, không kéo đường kẻ lên
                let cao = (m[3] - m[1] - 8).max(1);
                let muc = (m[1] + 4..m[3] - 4).filter(|&y| (d.0 - 3..=d.0 + 3).any(|x| x >= 0 && (x as u32) < self.xam.width() && (y as u32) < self.xam.height() && self.xam.get_pixel(x as u32, y as u32).0[0] < 110)).count() as i32;
                if muc * 100 < cao * 8 || muc * 100 > cao * 80 {
                    d.1 = m[1];
                }
            }
        }
        bang::dung_bang(&dung, &ngang)
    }

    /// Đổi hộp trên ảnh sạch về hộp trên ảnh gốc.
    pub fn ve_goc(&self, o: [f32; 4]) -> [f32; 4] {
        let (cx, cy) = self.nguoc * ((o[0] + o[2]) / 2.0, (o[1] + o[3]) / 2.0);
        // Góc nghiêng nhỏ: giữ cỡ hộp quanh tâm để hộp không phình theo chiều đứng
        let (rw, rh) = ((o[2] - o[0]) / 2.0, (o[3] - o[1]) / 2.0);
        [cx - rw, cy - rh, cx + rw, cy + rh].map(|v| v / self.ti_le)
    }
}

/// Xám hóa. Mực đỏ (con dấu) được làm nhạt và trả về mặt nạ riêng.
fn xam_hoa(im: &RgbImage) -> (GrayImage, NhiPhan) {
    let (w, h) = im.dimensions();
    let mut do_ = NhiPhan::trong(w as usize, h as usize);
    let xam = GrayImage::from_fn(w, h, |x, y| {
        let [r, g, b] = im.get_pixel(x, y).0.map(|v| v as i32);
        let la_do = r > 110 && r - g.max(b) > 45;
        if la_do {
            do_.d[(y * w + x) as usize] = 1;
            // Kênh đỏ: con dấu thành nhạt, còn chữ đen nằm dưới con dấu vẫn đậm
            return Luma([(r + 25).min(255) as u8]);
        }
        // Viền con dấu nhòe hồng: nghiêng về kênh đỏ
        let v = if r > 150 && r - g.max(b) > 15 { r } else { (r * 299 + g * 587 + b * 114) / 1000 };
        Luma([v as u8])
    });
    (xam, do_)
}

/// Ngưỡng Sauvola. Tổng trong cửa sổ được trượt theo hàng và cột nên chỉ cần vài hàng bộ nhớ.
pub fn nhi_phan(im: &GrayImage, ban_kinh: usize, k: f32) -> NhiPhan {
    let (w, h) = (im.width() as usize, im.height() as usize);
    let mut ra = NhiPhan::trong(w, h);
    if w == 0 {
        return ra;
    }
    let hang = |y: usize| &im.as_raw()[y * w..(y + 1) * w];
    // Tổng và tổng bình phương theo cột trong cửa sổ, rồi tổng dồn theo hàng
    let mut cot = vec![(0u32, 0u32); w];
    let mut don = vec![(0u32, 0u32); w + 1];
    for y in 0..h {
        for v in if y == 0 { 0..ban_kinh.min(h) } else { 0..0 } {
            cot.iter_mut().zip(hang(v)).for_each(|(c, &p)| *c = (c.0 + p as u32, c.1 + p as u32 * p as u32));
        }
        if y + ban_kinh < h {
            cot.iter_mut().zip(hang(y + ban_kinh)).for_each(|(c, &p)| *c = (c.0 + p as u32, c.1 + p as u32 * p as u32));
        }
        if y > ban_kinh {
            cot.iter_mut().zip(hang(y - ban_kinh - 1)).for_each(|(c, &p)| *c = (c.0 - p as u32, c.1 - p as u32 * p as u32));
        }
        // Tổng dồn có thể tràn 32 bit, nhưng hiệu hai tổng thì luôn đúng vì một cửa sổ không tới 2^32
        for (x, c) in cot.iter().enumerate() {
            don[x + 1] = (don[x].0.wrapping_add(c.0), don[x].1.wrapping_add(c.1));
        }
        let cao = (y + ban_kinh + 1).min(h) - y.saturating_sub(ban_kinh);
        for (x, (r, &v)) in ra.d[y * w..(y + 1) * w].iter_mut().zip(hang(y)).enumerate() {
            let (a, b) = (don[x.saturating_sub(ban_kinh)], don[(x + ban_kinh + 1).min(w)]);
            let n = (cao * ((x + ban_kinh + 1).min(w) - x.saturating_sub(ban_kinh))) as f32;
            let m = b.0.wrapping_sub(a.0) as f32 / n;
            let dl = (b.1.wrapping_sub(a.1) as f32 / n - m * m).max(0.0).sqrt();
            let v = v as f32;
            // Vùng tối đều (nét rất dày) cũng tính là mực
            *r = (v < m * (1.0 + k * (dl / 128.0 - 1.0)) || v < 70.0) as u8;
        }
    }
    ra
}

/// Góc nghiêng (độ), dương khi chữ đi xuống về bên phải.
pub fn do_nghieng(b: &NhiPhan) -> f32 {
    // Lấy cạnh dưới của mực: chân chữ và đường kẻ cho đỉnh rõ nhất
    let mut diem = vec![];
    for y in 0..b.h.saturating_sub(1) {
        for x in (0..b.w).step_by(3) {
            if b.d[y * b.w + x] == 1 && b.d[(y + 1) * b.w + x] == 0 {
                diem.push((x as f32 - b.w as f32 / 2.0, y as f32));
            }
        }
    }
    if diem.len() < 200 {
        return 0.0;
    }
    let buoc = (diem.len() / 60_000).max(1);
    let diem: Vec<_> = diem.into_iter().step_by(buoc).collect();
    let bu = b.w as f32 * 0.08;
    let mut o = vec![0u32; b.h + 2 * bu as usize + 4];
    let mut cham = |goc: f32| -> f64 {
        o.fill(0);
        let t = goc.to_radians().tan();
        for &(x, y) in &diem {
            o[(y - x * t + bu) as usize] += 1;
        }
        o.iter().map(|&v| (v as f64).powi(2)).sum()
    };
    let mut tim = |giua: f32, rong: f32, buoc: f32| {
        let n = (rong / buoc).round() as i32;
        (-n..=n).map(|i| giua + i as f32 * buoc).map(|g| (g, cham(g))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
    };
    let g = tim(0.0, 5.0, 0.1);
    tim(g, 0.1, 0.01)
}

/// Đoạn mực liền theo hàng, cho qua khe hở nhỏ. Gọi `f(y, x0, x1)`.
fn doan_ngang(b: &NhiPhan, ho: usize, dai: usize, mut f: impl FnMut(usize, usize, usize)) {
    for y in 0..b.h {
        let h = b.hang(y);
        let (mut dau, mut cuoi) = (None::<usize>, 0);
        for x in 0..=b.w {
            if x < b.w && h[x] == 1 {
                dau.get_or_insert(x);
                cuoi = x;
            } else if let Some(d) = dau {
                if x == b.w || x - cuoi > ho {
                    if cuoi + 1 - d >= dai {
                        f(y, d, cuoi + 1);
                    }
                    dau = None;
                }
            }
        }
    }
}

fn chuyen_vi(b: &NhiPhan) -> NhiPhan {
    let mut r = NhiPhan::trong(b.h, b.w);
    for y in 0..b.h {
        for x in 0..b.w {
            r.d[x * b.h + y] = b.d[y * b.w + x];
        }
    }
    r
}

/// Tìm đường kẻ ngang mảnh. Trả về (mặt nạ, danh sách [y giữa, x0, x1]).
fn tim_ke(b: &NhiPhan, dai: usize, day: usize) -> (NhiPhan, Vec<(i32, i32, i32)>) {
    let mut nap = NhiPhan::trong(b.w, b.h);
    doan_ngang(b, 2, dai, |y, x0, x1| {
        for x in x0..x1 {
            // Bề dày theo chiều đứng tại x; chữ cắt qua đường kẻ thì dày hơn và được giữ lại
            let cot = |yy: usize| b.d[yy * b.w + x] == 1;
            if !cot(y) {
                continue;
            }
            let (mut a, mut c) = (y, y);
            while a > 0 && cot(a - 1) && y - a <= day {
                a -= 1;
            }
            while c + 1 < b.h && cot(c + 1) && c - y <= day {
                c += 1;
            }
            if c + 1 - a <= day {
                nap.d[y * b.w + x] = 1;
            }
        }
    });
    // Gom thành đường: các đoạn chồng nhau trên hàng kề nhau
    let mut ke: Vec<(i32, i32, i32, i32)> = vec![]; // y0, y1, x0, x1
    doan_ngang(&nap, 30, dai, |y, x0, x1| {
        let (y, x0, x1) = (y as i32, x0 as i32, x1 as i32);
        if let Some(k) = ke.iter_mut().rev().take(400).find(|k| y - k.1 <= 3 && x0 < k.3 && x1 > k.2) {
            *k = (k.0, y, k.2.min(x0), k.3.max(x1));
        } else {
            ke.push((y, y, x0, x1));
        }
    });
    // Mặt nạ xóa: cả bề dày đường và viền mờ, kể cả chỗ chữ chạm vào từ một phía.
    // Nét chữ cắt ngang qua cả hai phía thì giữ nguyên.
    let mut xoa = nap.clone();
    for k in &ke {
        let (y0, y1) = ((k.0 - 2).max(0) as usize, ((k.1 + 3) as usize).min(b.h));
        let cot: Vec<Option<(f32, i32)>> = (k.2..k.3)
            .map(|x| {
                let ys: Vec<usize> = (y0..y1).filter(|&y| nap.d[y * b.w + x as usize] == 1).collect();
                (!ys.is_empty()).then(|| (ys.iter().sum::<usize>() as f32 / ys.len() as f32, ys.len() as i32))
            })
            .collect();
        let mut dd: Vec<i32> = cot.iter().flatten().map(|c| c.1).collect();
        if dd.is_empty() {
            continue;
        }
        dd.sort_unstable();
        let nua = dd[dd.len() / 2] as f32 / 2.0 + 2.5;
        let mut truoc: Option<(usize, f32)> = None;
        for (i, c) in cot.iter().enumerate() {
            let giua = match c {
                Some(c) => {
                    truoc = Some((i, c.0));
                    c.0
                }
                None => {
                    let sau = cot[i..].iter().take(200).enumerate().find_map(|(n, c)| c.map(|c| (i + n, c.0)));
                    match (truoc, sau) {
                        (Some(t), Some(s)) => t.1 + (s.1 - t.1) * (i - t.0) as f32 / (s.0 - t.0) as f32,
                        (Some(t), None) => t.1,
                        (None, Some(s)) => s.1,
                        _ => continue,
                    }
                }
            };
            let x = k.2 as usize + i;
            let (a, c) = ((giua - nua).round() as i32, (giua + nua).round() as i32);
            let co = |y: i32| y >= 0 && (y as usize) < b.h && b.d[y as usize * b.w + x] == 1;
            if (co(a - 1) || co(a - 2)) && (co(c + 1) || co(c + 2)) {
                continue;
            }
            for y in a.max(0)..=c.min(b.h as i32 - 1) {
                xoa.d[y as usize * b.w + x] = 1;
            }
        }
    }
    (xoa, ke.into_iter().map(|k| ((k.0 + k.1) / 2, k.2, k.3)).collect())
}

/// Đảo màu các mảng nền tối lớn chứa chữ sáng (tiêu đề bảng). Trả về hộp của các mảng đó.
fn dao_mang_toi(xam: &mut GrayImage) -> Vec<O> {
    let mut ra = vec![];
    let (w, h) = (xam.width() as usize, xam.height() as usize);
    const O_LUOI: usize = 12;
    let (gw, gh) = (w / O_LUOI, h / O_LUOI);
    let mut luoi = NhiPhan::trong(gw, gh);
    for gy in 0..gh {
        for gx in 0..gw {
            let mut n = 0;
            for y in 0..O_LUOI {
                for x in 0..O_LUOI {
                    n += (xam.as_raw()[(gy * O_LUOI + y) * w + gx * O_LUOI + x] < 150) as usize;
                }
            }
            luoi.d[gy * gw + gx] = (n * 100 >= O_LUOI * O_LUOI * 45) as u8;
        }
    }
    for t in dong::thanh_phan(&luoi) {
        let [x0, mut y0, x1, mut y1] = t.o;
        // Chữ hay đường kẻ chạm mép làm hộp cao thêm vài hàng thưa: cắt bỏ trước khi xét độ đặc
        let day = |y: i32| luoi.hang(y as usize)[x0 as usize..x1 as usize].iter().filter(|v| **v == 1).count() as i32;
        while y0 < y1 && day(y0) * 100 < (x1 - x0) * 35 {
            y0 += 1;
        }
        while y1 > y0 && day(y1 - 1) * 100 < (x1 - x0) * 35 {
            y1 -= 1;
        }
        let (rw, rh) = (x1 - x0, y1 - y0);
        if rw < 12 || rh < 3 || ((y0..y1).map(day).sum::<i32>() as f32) < 0.75 * (rw * rh) as f32 {
            continue;
        }
        let noi = 6i32;
        let (px0, py0) = ((x0 * O_LUOI as i32 - noi).max(0) as u32, (y0 * O_LUOI as i32 - noi).max(0) as u32);
        let (px1, py1) = (((x1 * O_LUOI as i32 + noi) as u32).min(w as u32), ((y1 * O_LUOI as i32 + noi) as u32).min(h as u32));
        let mut mep = [i32::MAX, i32::MAX, 0, 0];
        for y in py0..py1 {
            // Chỉ đảo từ mép tối đầu đến mép tối cuối của hàng, tránh viền trắng thành đen
            let toi: Vec<u32> = (px0..px1).filter(|&x| xam.get_pixel(x, y).0[0] < 150).collect();
            if (toi.len() as f32) < 0.35 * (px1 - px0) as f32 {
                continue;
            }
            for x in toi[0]..=toi[toi.len() - 1] {
                let p = xam.get_pixel_mut(x, y);
                p.0[0] = 255 - p.0[0];
            }
            mep = [mep[0].min(toi[0] as i32), mep[1].min(y as i32), mep[2].max(toi[toi.len() - 1] as i32), y as i32];
        }
        if mep[2] > mep[0] {
            ra.push(mep);
        }
    }
    ra
}

pub fn lam_sach(im: &RgbImage, dpi: f32) -> TrangSach {
    let ti_le = 300.0 / dpi;
    let (mut xam, mut do_) = xam_hoa(im);
    if (ti_le - 1.0).abs() > 0.01 {
        let (nw, nh) = ((im.width() as f32 * ti_le).round() as u32, (im.height() as f32 * ti_le).round() as u32);
        xam = phong::doi_co(&xam, nw, nh, phong::Loc::CatmullRom);
        do_ = phong::gan_nhat(&do_, nw as usize, nh as usize);
    }
    let mut mang_toi = dao_mang_toi(&mut xam);
    let mut muc = nhi_phan(&xam, 30, 0.22);
    let goc = do_nghieng(&muc);
    let mut nguoc = Projection::scale(1.0, 1.0);
    if goc.abs() >= 0.04 {
        let (cx, cy) = (xam.width() as f32 / 2.0, xam.height() as f32 / 2.0);
        nguoc = Projection::translate(cx, cy) * Projection::rotate(goc.to_radians()) * Projection::translate(-cx, -cy);
        let thuan = nguoc.invert();
        xam = warp(&xam, thuan, Interpolation::Bicubic, Border::Constant(Luma([255])));
        let anh_do = GrayImage::from_raw(do_.w as u32, do_.h as u32, do_.d).unwrap();
        do_ = NhiPhan { w: do_.w, h: do_.h, d: warp(&anh_do, thuan, Interpolation::Nearest, Border::Constant(Luma([0]))).into_raw() };
        muc = nhi_phan(&xam, 30, 0.22);
        for m in &mut mang_toi {
            let (x, y) = ((m[0] + m[2]) as f32 / 2.0, (m[1] + m[3]) as f32 / 2.0);
            let (nx, ny) = thuan * (x, y);
            let (dx, dy) = ((nx - x).round() as i32, (ny - y).round() as i32);
            *m = [m[0] + dx, m[1] + dy, m[2] + dx, m[3] + dy];
        }
    }

    // Đường kẻ
    let (nap_n, ke_ngang) = tim_ke(&muc, 110, 14);
    let (nap_d, ke_d) = tim_ke(&chuyen_vi(&muc), 85, 14);
    let nap_d = chuyen_vi(&nap_d);
    let ke_dung = ke_d;
    let (w, h) = (muc.w, muc.h);
    for i in 0..w * h {
        if nap_n.d[i] | nap_d.d[i] == 1 {
            xam.as_mut()[i] = 255;
            muc.d[i] = 0;
        }
    }

    let nhat = dong::tach_nen_dau(&mut xam, &mut muc);
    // Vùng đỏ: gom các mảnh gần nhau
    let mut vung_do: Vec<O> = dong::thanh_phan(&do_).into_iter().filter(|t| t.dt > 60).map(|t| t.o).collect();
    vung_do.extend(nhat);
    gom_hop(&mut vung_do, 25);
    vung_do.retain(|o| o[2] - o[0] > 30 && o[3] - o[1] > 12);
    TrangSach { xam, muc, ke_dung, ke_ngang, mang_toi, vung_do, goc, ti_le, nguoc }
}

/// Gộp các hộp cách nhau không quá `gan` điểm ảnh.
pub fn gom_hop(v: &mut Vec<O>, gan: i32) {
    let mut i = 0;
    while i < v.len() {
        let a = v[i];
        if let Some(j) = (i + 1..v.len()).find(|&j| {
            let b = v[j];
            a[0] - gan < b[2] && b[0] - gan < a[2] && a[1] - gan < b[3] && b[1] - gan < a[3]
        }) {
            let b = v.swap_remove(j);
            v[i] = [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
            i = 0;
        } else {
            i += 1;
        }
    }
}

#[cfg(test)]
mod kiem {
    use super::*;
    use image::Rgb;

    #[test]
    fn hang_tieu_de_nen_toi_thuoc_bang() {
        let mut a = RgbImage::from_pixel(1000, 700, Rgb([255, 255, 255]));
        let mut to = |x0: u32, y0: u32, x1: u32, y1: u32, m: [u8; 3]| (y0..y1).for_each(|y| (x0..x1).for_each(|x| a.put_pixel(x, y, Rgb(m))));
        to(100, 100, 900, 170, [0, 128, 128]);
        for c in 0..5 {
            to(100 + c * 200 - 2, 170, 100 + c * 200 + 2, 500, [0; 3]);
        }
        for h in 1..5 {
            to(98, 170 + h * 82, 902, 174 + h * 82, [0; 3]);
        }
        // Chữ trắng trong tiêu đề, chữ hàng dưới chạm vào mép mảng tối
        for c in 0..4 {
            to(130 + c * 200, 120, 200 + c * 200, 150, [255; 3]);
        }
        to(130, 170, 260, 200, [0; 3]);
        let b = lam_sach(&a, 300.0).bang();
        assert_eq!(b.iter().map(|b| (b.hang, b.cot, b.o.len())).collect::<Vec<_>>(), [(5, 4, 20)]);
    }

    /// Dòng chữ giả: thân chữ là khối đặc, sau đó là các dấu nằm xa thân chữ dần.
    #[test]
    fn dau_cau_cuoi_dong_khong_bi_cat() {
        let mut a = RgbImage::from_pixel(1200, 400, Rgb([255, 255, 255]));
        let mut to = |x0: u32, y0: u32, x1: u32, y1: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| a.put_pixel(x, y, Rgb([0; 3]))));
        for d in [100, 200] {
            for c in 0..12 {
                to(100 + c * 34, d, 122 + c * 34, d + 32);
            }
        }
        // Dòng một: ba chấm rồi ngoặc kép rồi chấm
        for x in [506, 520, 534] {
            to(x, 127, x + 5, 132);
        }
        to(546, 90, 550, 102);
        to(554, 90, 558, 102);
        to(566, 127, 571, 132);
        // Hạt bụi lơ lửng xa dòng thì không được nhận
        to(700, 160, 705, 165);
        let d = cat_dong(&lam_sach(&a, 300.0));
        assert_eq!(d.len(), 2);
        assert!((569..=573).contains(&d[0].o[2]), "{:?}", d[0].o);
        assert!((494..=498).contains(&d[1].o[2]), "{:?}", d[1].o);
    }

    /// Dòng chỉ có hai chữ thấp ("xứ."): dấu thanh và dấu chấm phải đi cùng chữ.
    #[test]
    fn dong_ngan_giu_du_dau() {
        let mut a = RgbImage::from_pixel(1200, 400, Rgb([255, 255, 255]));
        let mut to = |x0: u32, y0: u32, x1: u32, y1: u32| (y0..y1).for_each(|y| (x0..x1).for_each(|x| a.put_pixel(x, y, Rgb([0; 3]))));
        for c in 0..12 {
            to(100 + c * 34, 100, 122 + c * 34, 140);
        }
        // Hai thân chữ thấp, dấu sắc phía trên chữ thứ hai, dấu chấm ở chân
        to(100, 250, 122, 280);
        to(130, 250, 152, 280);
        to(138, 236, 146, 244);
        to(160, 275, 165, 280);
        let d = cat_dong(&lam_sach(&a, 300.0));
        assert_eq!(d.len(), 2);
        let o = d[1].o;
        assert!((234..=238).contains(&o[1]) && (163..=167).contains(&o[2]), "{o:?}");
    }
}
