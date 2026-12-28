//! Vẽ nét, khung bo góc và biểu tượng thẳng vào mảng điểm ảnh BGRA, có khử răng cưa.
//! Biểu tượng là hình vẽ của app, tả bằng tọa độ trên lưới 24 x 24, nên sắc nét ở mọi độ phóng của màn hình.
use qcf_pdf::ve::{cach_doan, Diem};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Màu theo thứ tự đỏ, lục, lam.
pub type Mau = [u8; 3];

pub const TRANG: Mau = [255, 255, 255];

/// Bộ màu của giao diện. Trang PDF không đổi theo bộ màu này.
pub struct BangMau {
    /// Nền thanh tiêu đề, hàng tab và nhóm nút.
    pub nen: Mau,
    /// Nền khung bên phải, cột ảnh trang và thanh kiểu chữ.
    pub khung: Mau,
    /// Nền quanh trang.
    pub xem: Mau,
    /// Nền ô gõ chữ và nút viền.
    pub o: Mau,
    pub chu: Mau,
    pub mo: Mau,
    /// Chữ và biểu tượng của nút đang tắt.
    pub tat: Mau,
    pub vien: Mau,
    pub vien_o: Mau,
    /// Màu nhấn: tab đang mở và chi tiết của biểu tượng.
    pub nhan: Mau,
    /// Nền nút đang bật, nút đang rê chuột.
    pub bat: Mau,
    pub re: Mau,
    /// Nút nổi bật nhất: thường, rê chuột, đang nhấn.
    pub chinh: [Mau; 3],
}

const SANG: BangMau = BangMau {
    nen: [252, 252, 254], khung: [246, 247, 250], xem: [229, 232, 238], o: TRANG,
    chu: [34, 38, 46], mo: [98, 106, 119], tat: [170, 176, 186], vien: [220, 224, 231], vien_o: [190, 196, 206],
    nhan: [196, 72, 16], bat: [227, 231, 239], re: [238, 240, 246], chinh: [[196, 72, 16], [212, 88, 30], [168, 58, 10]],
};
const TOI: BangMau = BangMau {
    nen: [43, 45, 49], khung: [36, 38, 42], xem: [26, 27, 30], o: [54, 57, 63],
    chu: [232, 234, 238], mo: [166, 172, 182], tat: [104, 109, 118], vien: [68, 71, 78], vien_o: [96, 101, 110],
    nhan: [255, 146, 88], bat: [74, 78, 87], re: [60, 63, 70], chinh: [[196, 78, 26], [214, 94, 40], [170, 64, 18]],
};

static DANG_TOI: AtomicBool = AtomicBool::new(false);

pub fn dang_toi() -> bool {
    DANG_TOI.load(Relaxed)
}
pub fn dat_toi(co: bool) {
    DANG_TOI.store(co, Relaxed);
}
/// Bộ màu đang dùng.
pub fn mau() -> &'static BangMau {
    if dang_toi() { &TOI } else { &SANG }
}

/// Mảng điểm ảnh BGRA cỡ w x h.
pub struct Bang {
    pub w: i32,
    pub h: i32,
    pub d: Vec<u8>,
}

fn tron(a: &mut [u8], m: Mau, phu: f32) {
    let k = (phu.clamp(0.0, 1.0) * 256.0) as i32;
    for (c, m) in a.iter_mut().zip([m[2], m[1], m[0]]) {
        *c = (*c as i32 + ((m as i32 - *c as i32) * k >> 8)) as u8;
    }
}

/// Vẽ các đường gấp khúc với nửa bề dày `nua`, đầu nét tròn, lên mảng BGRA cỡ w x h. `mau` theo thứ tự lam, lục, đỏ.
pub fn to_net(a: &mut [u8], w: i32, h: i32, ds: &[Vec<Diem>], nua: f32, mau: [u8; 3]) {
    let nua = nua.max(0.4);
    let le = nua + 1.0;
    let bien = ds.iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    let (x0, y0) = (((bien[0] - le).floor() as i32).max(0), ((bien[1] - le).floor() as i32).max(0));
    let (x1, y1) = (((bien[2] + le).ceil() as i32).min(w), ((bien[3] + le).ceil() as i32).min(h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    // Gom độ phủ trước rồi mới tô, để chỗ nối hai đoạn không bị tô hai lần
    let rong = (x1 - x0) as usize;
    let mut phu = vec![0u8; rong * (y1 - y0) as usize];
    for v in ds {
        for s in v.windows(2) {
            let (p, q) = (s[0], s[1]);
            let xs = ((p.0.min(q.0) - le) as i32).max(x0)..((p.0.max(q.0) + le).ceil() as i32).min(x1);
            for y in ((p.1.min(q.1) - le) as i32).max(y0)..((p.1.max(q.1) + le).ceil() as i32).min(y1) {
                for x in xs.clone() {
                    let c = (nua + 0.5 - cach_doan((x as f32 + 0.5, y as f32 + 0.5), p, q)).clamp(0.0, 1.0);
                    let o = &mut phu[(y - y0) as usize * rong + (x - x0) as usize];
                    *o = (*o).max((c * 255.0) as u8);
                }
            }
        }
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let c = phu[(y - y0) as usize * rong + (x - x0) as usize];
            if c > 0 {
                let o = ((y * w + x) * 4) as usize;
                tron(&mut a[o..o + 3], [mau[2], mau[1], mau[0]], c as f32 / 255.0);
            }
        }
    }
}

impl Bang {
    pub fn moi(w: i32, h: i32, nen: Mau) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        Self { w, h, d: [nen[2], nen[1], nen[0], 255].repeat((w * h) as usize) }
    }

    /// Khung bo góc bán kính `r`: tô `nen`, viền `vien` dày `day`.
    pub fn khung(&mut self, [x0, y0, x1, y1]: [f32; 4], r: f32, nen: Option<Mau>, vien: Option<(Mau, f32)>) {
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (rx, ry) = ((x1 - x0) / 2.0, (y1 - y0) / 2.0);
        let r = r.min(rx).min(ry);
        for y in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(self.h) {
            for x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(self.w) {
                let (dx, dy) = ((x as f32 + 0.5 - cx).abs() - rx + r, (y as f32 + 0.5 - cy).abs() - ry + r);
                // Khoảng cách tới viền, âm khi ở trong
                let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
                let o = ((y * self.w + x) * 4) as usize;
                let a = &mut self.d[o..o + 3];
                if let Some(m) = nen {
                    tron(a, m, 0.5 - d);
                }
                if let Some((m, day)) = vien {
                    tron(a, m, (0.5 - d).min(d + day + 0.5));
                }
            }
        }
    }

    /// Biểu tượng cỡ `co` điểm ảnh, góc trên trái ở (x, y). `mo`: nút đang tắt.
    pub fn bieu_tuong(&mut self, b: &[Net], x: f32, y: f32, co: f32, mo: bool) {
        let k = co / 24.0;
        for n in b {
            let bang = mau();
            let m = match n.0 {
                _ if mo => bang.tat,
                X => bang.chu,
                L => bang.nhan,
                m => m,
            };
            let d = |p: &Diem| (x + p.0 * k, y + p.1 * k);
            match &n.1 {
                N(p) => self.net(&p.iter().map(d).collect::<Vec<_>>(), m, k),
                T(cx, cy, r) => {
                    let p: Vec<Diem> = (0..=24).map(|i| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| d(&(cx + r * c, cy + r * s))).collect();
                    self.net(&p, m, k);
                }
                C(cx, cy, r, tu, toi) => {
                    let p: Vec<Diem> = (0..=16).map(|i| (tu + (toi - tu) * i as f32 / 16.0).to_radians().sin_cos()).map(|(s, c)| d(&(cx + r * c, cy + r * s))).collect();
                    self.net(&p, m, k);
                }
                K(a, b, c, e, r) => self.khung([x + a * k, y + b * k, x + c * k, y + e * k], r * k, None, Some((m, 2.0 * NUA * k))),
                D(a, b, c, e, r) => {
                    // Nút tắt thì mảng màu chỉ còn xám nhạt
                    let m = if mo { bang.vien } else { m };
                    self.khung([x + a * k, y + b * k, x + c * k, y + e * k], r * k, Some(m), None)
                }
            }
        }
    }

    fn net(&mut self, p: &[Diem], m: Mau, k: f32) {
        to_net(&mut self.d, self.w, self.h, &[p.to_vec()], NUA * k, [m[2], m[1], m[0]]);
    }
}

/// Một phần của biểu tượng.
pub struct Net(pub Mau, pub Phan);
pub enum Phan {
    /// Đường gấp khúc.
    N(&'static [Diem]),
    /// Đường tròn: tâm và bán kính.
    T(f32, f32, f32),
    /// Cung tròn: tâm, bán kính, góc đầu và cuối.
    C(f32, f32, f32, f32, f32),
    /// Khung bo góc: trái, trên, phải, dưới, bán kính góc.
    K(f32, f32, f32, f32, f32),
    /// Mảng đặc bo góc.
    D(f32, f32, f32, f32, f32),
}
use Phan::*;

/// Hai màu mốc của biểu tượng, đổi theo bộ màu lúc vẽ: nét chính và chi tiết nhấn.
const X: Mau = [1, 1, 1];
const L: Mau = [2, 2, 2];
const VANG: Mau = [255, 200, 40];
/// Nửa bề dày nét trên lưới 24.
const NUA: f32 = 0.66;

type B = &'static [Net];

pub const MO: B = &[Net(X, N(&[(3.5, 18.5), (3.5, 5.0), (9.5, 5.0), (11.5, 7.5), (19.5, 7.5), (19.5, 10.5)])), Net(L, N(&[(3.5, 19.0), (6.5, 10.8), (22.0, 10.8), (19.0, 19.0), (3.5, 19.0)]))];
pub const LUU: B = &[Net(X, N(&[(3.0, 3.0), (17.0, 3.0), (21.0, 7.0), (21.0, 21.0), (3.0, 21.0), (3.0, 3.0)])), Net(L, N(&[(7.5, 3.5), (7.5, 8.5), (15.5, 8.5), (15.5, 3.5)])), Net(X, N(&[(7.0, 20.5), (7.0, 13.5), (17.0, 13.5), (17.0, 20.5)]))];
pub const HOAN_TAC: B = &[Net(X, N(&[(8.0, 4.5), (4.0, 8.5), (8.0, 12.5)])), Net(X, N(&[(4.0, 8.5), (14.5, 8.5)])), Net(X, C(14.5, 13.75, 5.25, -90.0, 90.0)), Net(X, N(&[(14.5, 19.0), (8.0, 19.0)]))];
pub const SUA: B = &[Net(X, N(&[(3.0, 5.0), (14.0, 5.0)])), Net(X, N(&[(3.0, 10.0), (10.0, 10.0)])), Net(X, N(&[(3.0, 15.0), (7.0, 15.0)])), Net(L, N(&[(9.0, 20.0), (10.0, 15.8), (18.5, 7.3), (21.7, 10.5), (13.2, 19.0), (9.0, 20.0)])), Net(L, N(&[(16.4, 9.4), (19.6, 12.6)]))];
pub const SUA_DOAN: B = &[Net(X, N(&[(3.0, 4.0), (21.0, 4.0)])), Net(X, N(&[(3.0, 8.5), (13.0, 8.5)])), Net(X, N(&[(3.0, 13.0), (9.0, 13.0)])), Net(X, N(&[(3.0, 17.5), (7.0, 17.5)])), Net(L, N(&[(9.5, 20.5), (10.5, 16.5), (18.0, 9.0), (21.0, 12.0), (13.5, 19.5), (9.5, 20.5)]))];
pub const THEM_CHU: B = &[Net(X, N(&[(3.0, 7.5), (3.0, 4.5), (15.0, 4.5), (15.0, 7.5)])), Net(X, N(&[(9.0, 4.5), (9.0, 19.5)])), Net(X, N(&[(6.5, 19.5), (11.5, 19.5)])), Net(L, N(&[(18.0, 13.0), (18.0, 21.0)])), Net(L, N(&[(14.0, 17.0), (22.0, 17.0)]))];
pub const TO_SANG: B = &[Net(VANG, D(3.0, 19.0, 21.0, 22.0, 0.8)), Net(X, N(&[(7.0, 14.5), (9.0, 9.5), (16.0, 2.8), (20.2, 7.0), (13.5, 14.0), (8.5, 16.0), (7.0, 14.5)])), Net(X, N(&[(9.0, 9.5), (13.5, 14.0)]))];
pub const OCR: B = &[Net(X, N(&[(3.0, 8.0), (3.0, 3.0), (8.0, 3.0)])), Net(X, N(&[(16.0, 3.0), (21.0, 3.0), (21.0, 8.0)])), Net(X, N(&[(21.0, 16.0), (21.0, 21.0), (16.0, 21.0)])), Net(X, N(&[(8.0, 21.0), (3.0, 21.0), (3.0, 16.0)])), Net(L, N(&[(7.5, 17.0), (12.0, 6.5), (16.5, 17.0)])), Net(L, N(&[(9.2, 13.3), (14.8, 13.3)]))];
pub const OCR_LAI: B = &[Net(X, N(&[(3.0, 8.0), (3.0, 3.0), (8.0, 3.0)])), Net(X, N(&[(16.0, 3.0), (21.0, 3.0), (21.0, 8.0)])), Net(X, N(&[(8.0, 21.0), (3.0, 21.0), (3.0, 16.0)])), Net(X, N(&[(7.5, 16.0), (11.5, 6.5), (15.5, 16.0)])), Net(X, N(&[(9.0, 12.5), (14.0, 12.5)])), Net(X, C(17.0, 17.5, 3.8, -30.0, 250.0)), Net(L, N(&[(21.5, 12.8), (20.6, 15.8), (17.6, 15.2)]))];
pub const DUNG: B = &[Net(X, T(12.0, 12.0, 9.0)), Net(L, N(&[(8.5, 8.5), (15.5, 15.5)])), Net(L, N(&[(15.5, 8.5), (8.5, 15.5)]))];
pub const KINH: B = &[Net(X, T(10.5, 10.5, 6.5)), Net(X, N(&[(15.3, 15.3), (20.5, 20.5)]))];
pub const THEM_ANH: B = &[Net(X, K(2.5, 3.5, 21.5, 20.5, 2.0)), Net(L, N(&[(3.5, 18.0), (9.0, 11.5), (13.0, 16.0), (16.0, 13.0), (20.5, 18.0)])), Net(L, T(16.0, 8.3, 1.6))];
pub const CHE: B = &[Net(X, K(3.0, 6.0, 21.0, 18.0, 1.5)), Net(L, N(&[(6.0, 17.0), (15.0, 7.0)])), Net(L, N(&[(11.0, 17.0), (20.0, 7.5)]))];
pub const XOA_VUNG: B = &[Net(X, D(3.0, 4.0, 21.0, 12.0, 1.0)), Net(L, N(&[(8.0, 15.0), (16.0, 21.5)])), Net(L, N(&[(16.0, 15.0), (8.0, 21.5)]))];
pub const GHEP: B = &[Net(X, K(3.0, 3.0, 14.0, 16.0, 1.5)), Net(X, N(&[(9.5, 18.5), (9.5, 21.5), (21.5, 21.5), (21.5, 8.0), (16.5, 8.0)])), Net(L, N(&[(15.5, 11.5), (15.5, 18.5)])), Net(L, N(&[(12.0, 15.0), (19.0, 15.0)]))];
pub const TACH: B = &[Net(X, K(3.0, 3.0, 12.0, 21.0, 1.5)), Net(L, N(&[(12.5, 12.0), (21.0, 12.0)])), Net(L, N(&[(17.5, 8.5), (21.0, 12.0), (17.5, 15.5)]))];
pub const XOAY_P: B = &[Net(X, N(&[(4.0, 13.0), (4.0, 21.0), (15.0, 21.0), (15.0, 13.0), (4.0, 13.0)])), Net(X, C(11.0, 11.0, 7.5, -150.0, -10.0)), Net(L, N(&[(15.0, 6.5), (18.6, 10.0), (21.5, 5.8)]))];
pub const XOAY_T: B = &[Net(X, N(&[(9.0, 13.0), (9.0, 21.0), (20.0, 21.0), (20.0, 13.0), (9.0, 13.0)])), Net(X, C(13.0, 11.0, 7.5, -170.0, -30.0)), Net(L, N(&[(9.0, 6.5), (5.4, 10.0), (2.5, 5.8)]))];
/// Chồng trang có mũi tên chạy tiếp: xử lý hàng loạt.
pub const LOAT: B = &[Net(X, K(3.0, 3.0, 12.0, 14.0, 1.2)), Net(X, N(&[(7.5, 17.0), (15.5, 17.0), (15.5, 6.5)])), Net(X, N(&[(11.0, 20.5), (19.0, 20.5), (19.0, 10.0)])), Net(L, N(&[(6.0, 6.5), (9.2, 8.5), (6.0, 10.5), (6.0, 6.5)]))];
/// Trang trong vòng mũi tên: xoay cách xem.
pub const XOAY_XEM: B = &[Net(X, K(8.5, 7.5, 15.5, 16.5, 0.8)), Net(L, C(12.0, 12.0, 9.0, -60.0, 200.0)), Net(L, N(&[(16.3, 8.0), (16.5, 4.2), (20.3, 4.4)]))];
/// Trang chữ và con mắt: xem dạng chữ.
pub const XEM_CHU: B = &[Net(X, N(&[(11.0, 21.5), (4.0, 21.5), (4.0, 2.5), (18.0, 2.5), (18.0, 10.0)])), Net(X, N(&[(7.5, 7.0), (14.5, 7.0)])), Net(X, N(&[(7.5, 11.0), (13.0, 11.0)])), Net(L, N(&[(10.5, 17.0), (13.0, 14.5), (16.5, 13.5), (20.0, 14.5), (22.5, 17.0), (20.0, 19.5), (16.5, 20.5), (13.0, 19.5), (10.5, 17.0)])), Net(L, T(16.5, 17.0, 1.6))];
pub const LEN: B = &[Net(X, K(4.0, 11.0, 20.0, 21.0, 1.5)), Net(L, N(&[(12.0, 17.5), (12.0, 3.0)])), Net(L, N(&[(7.5, 7.5), (12.0, 3.0), (16.5, 7.5)]))];
pub const XUONG: B = &[Net(X, K(4.0, 3.0, 20.0, 13.0, 1.5)), Net(L, N(&[(12.0, 6.5), (12.0, 21.0)])), Net(L, N(&[(7.5, 16.5), (12.0, 21.0), (16.5, 16.5)]))];
pub const THUNG_RAC: B = &[Net(X, N(&[(4.0, 6.5), (20.0, 6.5)])), Net(X, N(&[(9.0, 6.0), (9.0, 3.0), (15.0, 3.0), (15.0, 6.0)])), Net(X, N(&[(6.0, 7.0), (7.0, 21.0), (17.0, 21.0), (18.0, 7.0)])), Net(L, N(&[(10.3, 11.0), (10.6, 17.0)])), Net(L, N(&[(13.7, 11.0), (13.4, 17.0)]))];
pub const COT: B = &[Net(X, K(3.0, 4.0, 21.0, 20.0, 2.0)), Net(X, N(&[(9.7, 4.5), (9.7, 19.5)])), Net(L, N(&[(5.0, 8.5), (7.7, 8.5)])), Net(L, N(&[(5.0, 12.0), (7.7, 12.0)])), Net(L, N(&[(5.0, 15.5), (7.7, 15.5)]))];
pub const KHUNG: B = &[Net(X, K(3.0, 4.0, 21.0, 20.0, 2.0)), Net(X, N(&[(14.3, 4.5), (14.3, 19.5)])), Net(L, N(&[(16.3, 11.7), (17.4, 13.0), (19.3, 10.5)]))];
pub const KE: B = &[Net(X, N(&[(3.0, 5.0), (14.0, 5.0)])), Net(X, N(&[(3.0, 10.0), (11.0, 10.0)])), Net(X, N(&[(3.0, 15.0), (8.0, 15.0)])), Net(L, N(&[(11.0, 18.0), (21.0, 18.0)])), Net(L, N(&[(17.0, 14.0), (21.0, 18.0), (17.0, 22.0)]))];
pub const EXCEL: B = &[Net(X, K(2.5, 3.5, 21.5, 20.5, 1.5)), Net(X, N(&[(3.0, 9.0), (21.0, 9.0)])), Net(X, N(&[(9.0, 4.0), (9.0, 20.0)])), Net(L, N(&[(12.0, 12.0), (18.0, 17.5)])), Net(L, N(&[(18.0, 12.0), (12.0, 17.5)]))];
pub const WORD: B = &[Net(X, K(4.0, 2.0, 20.0, 22.0, 1.5)), Net(L, N(&[(7.0, 8.0), (9.3, 16.0), (12.0, 9.0), (14.7, 16.0), (17.0, 8.0)]))];
pub const VAN_BAN: B = &[Net(X, K(4.0, 2.0, 20.0, 22.0, 1.5)), Net(L, N(&[(7.5, 7.0), (16.5, 7.0)])), Net(X, N(&[(7.5, 12.0), (16.5, 12.0)])), Net(X, N(&[(7.5, 17.0), (13.0, 17.0)]))];
pub const NHAN: B = &[Net(X, N(&[(3.5, 5.0), (15.0, 5.0), (21.5, 12.0), (15.0, 19.0), (3.5, 19.0), (3.5, 5.0)])), Net(L, T(15.3, 12.0, 1.3)), Net(L, N(&[(6.5, 10.0), (11.0, 10.0)])), Net(L, N(&[(6.5, 14.0), (11.0, 14.0)]))];
pub const KIEM: B = &[Net(L, N(&[(3.0, 6.5), (5.0, 8.5), (8.5, 4.0)])), Net(L, N(&[(3.0, 15.5), (5.0, 17.5), (8.5, 13.0)])), Net(X, N(&[(12.0, 6.5), (21.0, 6.5)])), Net(X, N(&[(12.0, 15.5), (21.0, 15.5)]))];
pub const TIM_NHIEU: B = &[Net(X, N(&[(10.0, 19.0), (3.0, 19.0), (3.0, 5.0), (8.5, 5.0), (10.5, 7.5), (20.0, 7.5), (20.0, 10.0)])), Net(L, T(15.5, 15.0, 4.0)), Net(L, N(&[(18.4, 18.0), (21.5, 21.5)]))];
pub const SO_SANH: B = &[Net(X, K(2.5, 4.0, 10.5, 20.0, 1.0)), Net(X, K(13.5, 4.0, 21.5, 20.0, 1.0)), Net(X, N(&[(5.0, 9.0), (8.0, 9.0)])), Net(X, N(&[(5.0, 14.0), (8.0, 14.0)])), Net(L, N(&[(16.0, 9.0), (19.0, 9.0)])), Net(X, N(&[(16.0, 14.0), (19.0, 14.0)]))];
pub const SUA_HONG: B = &[Net(X, N(&[(13.0, 21.0), (4.5, 21.0), (4.5, 3.0), (14.0, 3.0), (18.5, 7.5), (18.5, 11.0)])), Net(X, N(&[(13.5, 3.5), (13.5, 8.0), (18.0, 8.0)])), Net(L, N(&[(18.0, 13.5), (18.0, 21.5)])), Net(L, N(&[(14.0, 17.5), (22.0, 17.5)]))];
pub const CHEP: B = &[Net(X, N(&[(7.0, 16.0), (3.5, 16.0), (3.5, 3.0), (15.0, 3.0), (15.0, 6.5)])), Net(X, K(8.0, 7.5, 21.0, 21.5, 1.5)), Net(L, N(&[(11.5, 12.0), (17.5, 12.0)])), Net(L, N(&[(11.5, 16.5), (17.5, 16.5)]))];
pub const TU_DIEN: B = &[Net(X, K(4.5, 2.5, 19.5, 21.5, 1.5)), Net(X, N(&[(8.5, 3.0), (8.5, 21.0)])), Net(L, N(&[(11.5, 8.0), (16.5, 8.0)])), Net(L, N(&[(11.5, 12.0), (16.5, 12.0)]))];
pub const GIOI_THIEU: B = &[Net(X, T(12.0, 12.0, 9.0)), Net(L, N(&[(12.0, 11.0), (12.0, 16.5)])), Net(L, N(&[(12.0, 7.5), (12.01, 7.5)]))];
pub const XEM: B = &[Net(X, N(&[(6.0, 3.0), (6.0, 19.0), (10.2, 15.2), (13.0, 21.3), (15.8, 20.0), (13.0, 14.0), (18.5, 13.5), (6.0, 3.0)]))];
pub const VUA_NGANG: B = &[Net(X, K(3.0, 4.0, 21.0, 20.0, 2.0)), Net(L, N(&[(6.0, 12.0), (18.0, 12.0)])), Net(L, N(&[(8.8, 9.2), (6.0, 12.0), (8.8, 14.8)])), Net(L, N(&[(15.2, 9.2), (18.0, 12.0), (15.2, 14.8)]))];
pub const PHONG: B = &[Net(X, T(10.5, 10.5, 7.0)), Net(X, N(&[(15.6, 15.6), (21.0, 21.0)])), Net(L, N(&[(10.5, 7.3), (10.5, 13.7)])), Net(L, N(&[(7.3, 10.5), (13.7, 10.5)]))];
pub const THU: B = &[Net(X, T(10.5, 10.5, 7.0)), Net(X, N(&[(15.6, 15.6), (21.0, 21.0)])), Net(L, N(&[(7.3, 10.5), (13.7, 10.5)]))];
pub const CONG: B = &[Net(X, N(&[(12.0, 5.5), (12.0, 18.5)])), Net(X, N(&[(5.5, 12.0), (18.5, 12.0)]))];
pub const TRU: B = &[Net(X, N(&[(5.5, 12.0), (18.5, 12.0)]))];
pub const DONG: B = &[Net(X, N(&[(6.5, 6.5), (17.5, 17.5)])), Net(X, N(&[(17.5, 6.5), (6.5, 17.5)]))];
pub const GAP_LEN: B = &[Net(X, N(&[(6.5, 14.5), (12.0, 9.0), (17.5, 14.5)]))];
pub const GAP_XUONG: B = &[Net(X, N(&[(6.5, 9.5), (12.0, 15.0), (17.5, 9.5)]))];
pub const CS_THU: B = &[Net(X, N(&[(6.0, 12.0), (18.0, 12.0)]))];
pub const CS_PHONG: B = &[Net(X, K(6.0, 6.0, 18.0, 18.0, 0.5))];
pub const CS_LAI: B = &[Net(X, K(6.0, 9.0, 15.0, 18.0, 0.5)), Net(X, N(&[(9.0, 8.5), (9.0, 6.0), (18.0, 6.0), (18.0, 15.0), (15.5, 15.0)]))];
pub const NGHIENG: B = &[Net(X, N(&[(10.0, 4.5), (18.0, 4.5)])), Net(X, N(&[(6.0, 19.5), (14.0, 19.5)])), Net(X, N(&[(14.0, 4.5), (10.0, 19.5)]))];
pub const BUT: B = &[Net(X, N(&[(3.0, 17.0), (5.0, 9.0), (8.0, 8.0), (9.0, 14.0), (12.0, 16.0), (15.0, 9.0), (17.0, 7.5), (18.0, 13.0), (21.0, 14.0)]))];
pub const DUONG: B = &[Net(X, N(&[(4.5, 19.5), (19.5, 4.5)]))];
pub const MUI_TEN: B = &[Net(X, N(&[(4.5, 19.5), (19.5, 4.5)])), Net(L, N(&[(11.0, 4.5), (19.5, 4.5), (19.5, 13.0)]))];
pub const HINH_KHUNG: B = &[Net(X, K(3.5, 5.5, 20.5, 18.5, 1.0))];
pub const ELIP: B = &[Net(X, T(12.0, 12.0, 8.0))];
pub const TAY: B = &[Net(X, N(&[(9.0, 20.0), (4.0, 15.0), (14.5, 4.5), (20.5, 10.5), (11.0, 20.0), (9.0, 20.0)])), Net(X, N(&[(9.0, 10.0), (15.0, 16.0)])), Net(L, N(&[(11.0, 20.0), (20.0, 20.0)]))];
pub const TRANG_TOI: B = &[Net(X, N(&[(18.9, 14.3), (18.4, 16.1), (17.4, 17.8), (16.0, 19.2), (14.4, 20.3), (12.5, 20.9), (10.6, 21.0), (8.7, 20.6), (6.9, 19.9), (5.3, 18.7), (4.1, 17.1), (3.4, 15.3), (3.0, 13.4), (3.1, 11.5), (3.7, 9.6), (4.8, 8.0), (6.2, 6.6), (7.9, 5.6), (9.7, 5.1), (9.7, 5.1), (9.3, 6.4), (9.2, 7.8), (9.3, 9.2), (9.7, 10.5), (10.4, 11.7), (11.3, 12.7), (12.3, 13.6), (13.5, 14.3), (14.8, 14.7), (16.2, 14.8), (17.6, 14.7), (18.9, 14.3)]))];
pub const TRANG_SANG: B = &[Net(X, T(12.0, 12.0, 4.0)), Net(L, N(&[(18.6, 12.0), (21.4, 12.0)])), Net(L, N(&[(16.7, 16.7), (18.6, 18.6)])), Net(L, N(&[(12.0, 18.6), (12.0, 21.4)])), Net(L, N(&[(7.3, 16.7), (5.4, 18.6)])), Net(L, N(&[(5.4, 12.0), (2.6, 12.0)])), Net(L, N(&[(7.3, 7.3), (5.4, 5.4)])), Net(L, N(&[(12.0, 5.4), (12.0, 2.6)])), Net(L, N(&[(16.7, 7.3), (18.6, 5.4)]))];
pub const XONG: B = &[Net(TRANG, N(&[(4.5, 12.5), (9.5, 17.5), (19.5, 6.5)]))];
pub const DAM: B = &[Net(X, N(&[(7.5, 4.5), (7.5, 19.5)])), Net(X, N(&[(8.8, 4.5), (8.8, 19.5)])), Net(X, N(&[(8.0, 4.5), (13.0, 4.5)])), Net(X, C(13.0, 8.1, 3.6, -90.0, 90.0)), Net(X, C(12.6, 8.1, 3.0, -90.0, 90.0)), Net(X, N(&[(8.0, 11.7), (13.5, 11.7)])), Net(X, C(13.5, 15.6, 3.9, -90.0, 90.0)), Net(X, C(13.0, 15.6, 3.2, -90.0, 90.0)), Net(X, N(&[(8.0, 19.5), (13.5, 19.5)]))];
pub const MAU_KHAC: B = &[Net([214, 56, 56], D(3.5, 3.5, 11.0, 11.0, 2.0)), Net([42, 157, 92], D(13.0, 3.5, 20.5, 11.0, 2.0)), Net([29, 103, 205], D(3.5, 13.0, 11.0, 20.5, 2.0)), Net(VANG, D(13.0, 13.0, 20.5, 20.5, 2.0))];

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn net_dam_giua_va_khong_tran_ra_ngoai() {
        let mut b = Bang::moi(40, 20, TRANG);
        to_net(&mut b.d, 40, 20, &[vec![(-10.0, 10.0), (30.0, 10.0), (30.0, 60.0)]], 2.0, [0, 0, 255]);
        let d = |x: i32, y: i32| b.d[((y * 40 + x) * 4 + 1) as usize];
        assert_eq!((d(0, 9), d(20, 10), d(30, 19)), (0, 0, 0));
        assert_eq!((d(20, 4), d(36, 10)), (255, 255));
    }

    #[test]
    fn khung_bo_goc() {
        let mut b = Bang::moi(20, 20, TRANG);
        b.khung([0.0, 0.0, 20.0, 20.0], 6.0, Some([29, 103, 205]), None);
        let d = |x: i32, y: i32| b.d[((y * 20 + x) * 4 + 2) as usize];
        assert_eq!((d(0, 0), d(10, 10), d(10, 0)), (255, 29, 29));
    }

    /// Xuất bảng biểu tượng để xem bằng mắt.
    #[test]
    #[ignore = "cần QCF_XEM=đường dẫn file PNG"]
    fn xem_bieu_tuong() {
        let ds: &[B] = &[MO, LUU, HOAN_TAC, SUA, SUA_DOAN, THEM_CHU, TO_SANG, OCR, OCR_LAI, DUNG, KINH, THEM_ANH, CHE, XOA_VUNG, GHEP, TACH, XOAY_P, XOAY_T, LOAT, XOAY_XEM, XEM_CHU, LEN, XUONG, THUNG_RAC, COT, KHUNG, KE, EXCEL, WORD, VAN_BAN, NHAN, KIEM, TIM_NHIEU, SO_SANH, SUA_HONG, CHEP, TU_DIEN, GIOI_THIEU, XEM, VUA_NGANG, PHONG, THU, CONG, TRU, DONG, GAP_LEN, GAP_XUONG, CS_THU, CS_PHONG, CS_LAI, NGHIENG, BUT, DUONG, MUI_TEN, HINH_KHUNG, ELIP, TAY, TRANG_TOI, TRANG_SANG, DAM, MAU_KHAC];
        dat_toi(std::env::var_os("QCF_TOI").is_some());
        let mut b = Bang::moi(960, 600, mau().nen);
        for (n, i) in ds.iter().enumerate() {
            let (x, y) = ((n % 12) as f32 * 80.0 + 8.0, (n / 12) as f32 * 118.0 + 8.0);
            b.bieu_tuong(i, x, y, 64.0, false);
            b.bieu_tuong(i, x, y + 74.0, 24.0, false);
            b.bieu_tuong(i, x + 34.0, y + 74.0, 24.0, true);
        }
        let a = image::RgbImage::from_fn(960, 600, |x, y| {
            let o = ((y * 960 + x) * 4) as usize;
            image::Rgb([b.d[o + 2], b.d[o + 1], b.d[o]])
        });
        a.save(std::env::var("QCF_XEM").unwrap()).unwrap();
    }
}
