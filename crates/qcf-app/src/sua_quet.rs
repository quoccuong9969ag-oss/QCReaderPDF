//! Sửa chữ trên trang quét: chỉ vẽ lại từ bị sửa, các từ khác giữ nguyên điểm ảnh gốc.
//!
//! Font, cỡ chữ, chân chữ và màu mực đo từ chính dòng đang sửa. Chữ mới dài hơn chỗ cũ thì mảnh ảnh của các từ
//! đứng sau được dời sang phải, tới đường kẻ hoặc chữ kế tiếp là dừng.
use crate::loi::Loi;
use anyhow::{bail, Context, Result};
use image::{imageops, GrayImage, Luma, Rgb, RgbImage};
use qcf_ocr::{Hop, Tu};
use qcf_pdf::{sua::Kieu, Pdf};

/// Chữ mới được bóp ngang tới mức này; hẹp hơn nữa thì khó đọc, thà báo hết chỗ.
const HEP: f32 = 0.75;
/// Cỡ chữ dùng khi vẽ thử các font.
const CO_THU: f32 = 20.0;

pub struct Khop {
    pub kieu: Kieu,
    /// Chữ quét rộng gấp mấy lần font cùng chiều cao.
    keo: f32,
    /// Chân chữ: y = chan + doc * x.
    chan: f32,
    doc: f32,
    nen: [u8; 3],
    /// Tối hơn mức này là mực.
    nguong: u8,
}

fn xam(p: &Rgb<u8>) -> u8 {
    ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8
}
fn giua(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or_default()
}

/// Hộp điểm ảnh [x0, y0, x1, y1) của một hộp tính bằng điểm in, không ra ngoài ảnh.
fn o_anh(a: &RgbImage, dpi: f32, h: Hop) -> [u32; 4] {
    let v = |x: f32, le: fn(f32) -> f32, toi: u32| le(x * dpi / 72.0).clamp(0.0, toi as f32) as u32;
    [v(h[0], f32::floor, a.width()), v(h[1], f32::floor, a.height()), v(h[2], f32::ceil, a.width()), v(h[3], f32::ceil, a.height())]
}

/// Phần có mực trong ô, cắt sát mép: độ đậm từ 0 đến 255, và góc trên trái.
fn cat_muc(a: &RgbImage, o: [u32; 4], nen: u8, muc: u8) -> Option<(GrayImage, u32, u32)> {
    let nguong = (nen as u32 + muc as u32) / 2;
    let mut r = [u32::MAX, u32::MAX, 0, 0];
    for y in o[1]..o[3] {
        for x in o[0]..o[2] {
            if (xam(a.get_pixel(x, y)) as u32) < nguong {
                r = [r[0].min(x), r[1].min(y), r[2].max(x + 1), r[3].max(y + 1)];
            }
        }
    }
    let (w, h) = (r[2].checked_sub(r[0])?, r[3].checked_sub(r[1])?);
    let k = 255.0 / (nen as f32 - muc as f32).max(1.0);
    let g = GrayImage::from_fn(w, h, |x, y| Luma([((nen as f32 - xam(a.get_pixel(r[0] + x, r[1] + y)) as f32) * k) as u8]));
    (w > 1 && h > 1).then_some((g, r[0], r[1]))
}

/// Đo màu và chọn font đi kèm giống chữ của các từ `tu` nhất. `ca_trang`: mọi từ trên trang.
pub fn khop_kieu(pdf: &Pdf, a: &RgbImage, dpi: f32, tu: &[Tu], ca_trang: &[Tu]) -> Result<Khop> {
    // Nền và mực lấy từ quanh các từ
    let mut diem: Vec<[u8; 3]> = vec![];
    for w in tu {
        let o = o_anh(a, dpi, [w.hop[0] - 2.0, w.hop[1] - 2.0, w.hop[2] + 2.0, w.hop[3] + 2.0]);
        diem.extend((o[1]..o[3]).flat_map(|y| (o[0]..o[2]).map(move |x| (x, y))).map(|(x, y)| a.get_pixel(x, y).0));
    }
    if diem.is_empty() {
        bail!("Dòng nằm ngoài trang");
    }
    diem.sort_unstable_by_key(|p| xam(&Rgb(*p)));
    let (mut muc, nen) = (diem[diem.len() / 20], diem[diem.len() * 3 / 4]);
    // Quá nhạt để đo: viết bằng mực đen, cỡ chữ lấy theo hộp
    let nhat = xam(&Rgb(nen)).saturating_sub(xam(&Rgb(muc))) < 30;
    if nhat {
        muc = [0; 3];
    }
    let (muc_x, nen_x) = (xam(&Rgb(muc)), xam(&Rgb(nen)));

    // Vài từ dài và đọc chắc làm mẫu
    let mut mau: Vec<&Tu> = tu.iter().filter(|w| !nhat && w.c.chars().any(char::is_alphanumeric)).collect();
    mau.sort_by_key(|w| (w.nghi, std::cmp::Reverse(w.c.chars().count().min(8))));
    mau.truncate(6);
    let lay = |ds: Vec<&Tu>| -> Vec<Mau> { ds.into_iter().filter_map(|w| Mau::moi(a, dpi, w, nen_x, muc_x)).collect() };
    let mau = lay(mau);
    let khop = |kieu: Kieu, keo: f32, chan: f32, doc: f32| Khop { kieu: Kieu { mau: muc, ..kieu }, keo, chan, doc, nen, nguong: ((nen_x as u32 + muc_x as u32) / 2) as u8 };
    if mau.is_empty() {
        // Không có gì để đo: lấy theo chiều cao hộp
        let cao = giua(tu.iter().map(|w| w.hop[3] - w.hop[1]).collect());
        let day = giua(tu.iter().map(|w| w.hop[3]).collect());
        return Ok(khop(Kieu { ho: 1, co: (cao * 0.92).clamp(5.0, 60.0), ..Default::default() }, 1.0, day - cao * 0.1, 0.0));
    }
    let do_12 = so_font(pdf, dpi, &mau, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11])?;
    let giong = do_12.iter().max_by(|x, y| x.diem.total_cmp(&y.diem)).context("Không đo được kiểu chữ của dòng")?.font;

    // Bản quét thường làm nét dày lên, nên đậm hay không phải so với chữ khác trên cùng trang
    let thuong = giong & !1;
    let mut nen_trang: Vec<&Tu> = ca_trang.iter().filter(|w| !w.nghi && w.c.chars().count() >= 4 && !tu.iter().any(|t| t.hop == w.hop)).collect();
    let buoc = (nen_trang.len() / 16).max(1);
    nen_trang = nen_trang.into_iter().step_by(buoc).take(16).collect();
    let nen_trang = lay(nen_trang);
    let goc = if nen_trang.len() >= 8 { so_font(pdf, dpi, &nen_trang, &[thuong])?.first().map_or(NET, |d| d.dam) } else { NET };
    let dam = do_12.iter().find(|d| d.font == thuong).map_or(0.0, |d| d.dam);
    let la_dam = dam > goc * 1.17 || (goc > NET * 1.45 && dam > goc * 0.9);
    let d = do_12.iter().find(|d| d.font == thuong | la_dam as u8).context("Không đo được kiểu chữ của dòng")?;

    // Dòng nghiêng: chân chữ là đường thẳng khớp nhất qua chân từng từ
    let n = d.chan.len() as f32;
    let (tx, ty) = (d.chan.iter().map(|p| p.0).sum::<f32>() / n, d.chan.iter().map(|p| p.1).sum::<f32>() / n);
    let sxx: f32 = d.chan.iter().map(|p| (p.0 - tx).powi(2)).sum();
    let doc = if d.chan.len() >= 3 && sxx.sqrt() > 80.0 { (d.chan.iter().map(|p| (p.0 - tx) * (p.1 - ty)).sum::<f32>() / sxx).clamp(-0.1, 0.1) } else { 0.0 };
    let chan = giua(d.chan.iter().map(|p| p.1 - doc * p.0).collect());
    Ok(khop(kieu_so(d.font, (CO_THU * d.co).clamp(4.0, 90.0)), d.keo, chan, doc))
}

/// Nét quét thường dày hơn nét font chừng này khi không có gì trên trang để so.
const NET: f32 = 1.12;

fn kieu_so(s: u8, co: f32) -> Kieu {
    Kieu { ho: s / 4, dam: s & 1 != 0, nghieng: s & 2 != 0, co, mau: [0; 3] }
}

/// Một từ cắt từ bản quét: chữ, ảnh độ đậm, góc trên trái tính bằng điểm in.
struct Mau {
    c: String,
    anh: GrayImage,
    x: f32,
    y: f32,
}
impl Mau {
    fn moi(a: &RgbImage, dpi: f32, w: &Tu, nen: u8, muc: u8) -> Option<Self> {
        let (anh, x, y) = cat_muc(a, o_anh(a, dpi, [w.hop[0] - 0.3, w.hop[1] - 0.3, w.hop[2] + 0.3, w.hop[3] + 0.3]), nen, muc)?;
        Some(Self { c: w.c.clone(), anh, x: x as f32 * 72.0 / dpi, y: y as f32 * 72.0 / dpi })
    }
}

/// Kết quả so các từ mẫu với một font.
struct DoFont {
    font: u8,
    /// Càng cao càng giống về hình.
    diem: f32,
    /// Nét quét đậm gấp mấy lần nét font.
    dam: f32,
    /// Cỡ chữ gấp mấy lần `CO_THU`.
    co: f32,
    keo: f32,
    /// Chân từng từ: (x, y).
    chan: Vec<(f32, f32)>,
}

/// Viết các từ mẫu bằng từng font lên một trang nháp rồi so với bản quét.
fn so_font(pdf: &Pdf, dpi: f32, mau: &[Mau], font: &[u8]) -> Result<Vec<DoFont>> {
    let mut t = pdf.moi();
    let mut dat = vec![];
    let mut rong_trang = 0f32;
    for (hang, &s) in font.iter().enumerate() {
        let k = kieu_so(s, CO_THU);
        let mut x = 10.0;
        for (j, m) in mau.iter().enumerate() {
            let r = t.do_rong(&m.c, &k)?;
            dat.push((s, j, x, CO_THU * 2.0 * (hang as f32 + 1.0), r, k));
            x += r + CO_THU;
        }
        rong_trang = rong_trang.max(x);
    }
    t.trang_moi(0, rong_trang, CO_THU * 2.0 * (font.len() as f32 + 1.0))?;
    let viet: Vec<(f32, f32, &str, Kieu)> = dat.iter().map(|&(_, j, x, y, _, k)| (x, y, mau[j].c.as_str(), k)).collect();
    t.them_nhieu_chu(0, &viet)?;
    let dpi_thu = dpi.min(200.0);
    let nhap = t.ve_trang(0, dpi_thu)?;

    let mut ra = vec![];
    for &font in font {
        let (mut cao, mut ngang, mut dam, mut giong, mut chan) = (vec![], vec![], vec![], 0.0, vec![]);
        for &(_, j, x, y, r, _) in dat.iter().filter(|d| d.0 == font) {
            let Some((g, _, gy)) = cat_muc(&nhap, o_anh(&nhap, dpi_thu, [x - 6.0, y - CO_THU * 1.3, x + r + 6.0, y + CO_THU * 0.5]), 255, 0) else { continue };
            let m = &mau[j];
            let k = |n: u32, d: u32| (n as f32 / dpi) / (d as f32 / dpi_thu);
            let kc = k(m.anh.height(), g.height());
            cao.push(kc);
            ngang.push(k(m.anh.width(), g.width()));
            // Lượng mực trên một đơn vị diện tích, không phụ thuộc ảnh nhòe hay sắc
            let day = |g: &GrayImage| g.pixels().map(|p| p[0] as f32).sum::<f32>() / (g.width() * g.height()) as f32;
            dam.push(day(&m.anh) / day(&g).max(1.0));
            chan.push((m.x, m.y + (y - gy as f32 * 72.0 / dpi_thu) * kc));
            let g = imageops::resize(&g, m.anh.width(), m.anh.height(), imageops::FilterType::Triangle);
            let (nho, lon) = g.pixels().zip(m.anh.pixels()).fold((0u64, 0u64), |(n, l), (a, b)| (n + a[0].min(b[0]) as u64, l + a[0].max(b[0]) as u64));
            giong += nho as f32 / lon.max(1) as f32;
        }
        if cao.is_empty() {
            continue;
        }
        // Tỉ lệ ngang trên đứng của từng từ: font đúng thì gần 1
        let ti_le = giua(ngang.iter().zip(&cao).map(|(a, b)| a / b).collect());
        let diem = giong / cao.len() as f32 - ti_le.ln().abs() * 0.5;
        // Chiều cao và bề ngang cùng nói về cỡ chữ; lấy trung bình cho đỡ sai số một điểm ảnh
        let (c, r) = (giua(cao), giua(ngang));
        let co = if (r / c).ln().abs() < 0.04 { (c + r) / 2.0 } else { c };
        ra.push(DoFont { font, diem, dam: giua(dam), co, keo: (r / co).clamp(0.7, 1.4), chan });
    }
    Ok(ra)
}

/// Các chỗ khác nhau giữa hai dãy từ: (từ cũ a..b, từ mới c..d). Số từ bằng nhau thì tách thành từng cặp.
fn cho_khac(cu: &[&str], moi: &[&str]) -> Vec<[usize; 4]> {
    let (n, m) = (cu.len(), moi.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if cu[i] == moi[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut ra) = (0, 0, vec![]);
    while i < n || j < m {
        let (a, c) = (i, j);
        while (i < n || j < m) && !(i < n && j < m && cu[i] == moi[j]) {
            if j == m || (i < n && l[i + 1][j] >= l[i][j + 1]) { i += 1 } else { j += 1 }
        }
        if i - a == j - c {
            ra.extend((0..i - a).map(|k| [a + k, a + k + 1, c + k, c + k + 1]));
        } else {
            ra.push([a, i, c, j]);
        }
        while i < n && j < m && cu[i] == moi[j] {
            (i, j) = (i + 1, j + 1);
        }
    }
    ra
}

/// Vật đầu tiên bên phải `tu` trong dải ngang [y0, y1]: đường kẻ, chữ chưa đọc, con dấu.
fn vat_can(a: &RgbImage, dpi: f32, nguong: u8, y: (f32, f32), tu: f32, toi: f32) -> Option<f32> {
    let o = o_anh(a, dpi, [tu, y.0, toi, y.1]);
    let can = ((o[3] - o[1]) / 8).max(2) as usize;
    (o[0]..o[2]).find(|&x| (o[1]..o[3]).filter(|&y| xam(a.get_pixel(x, y)) < nguong).count() >= can).map(|x| x as f32 * 72.0 / dpi)
}

struct Viet {
    x: f32,
    chu: String,
    keo: f32,
}

impl Loi {
    pub(crate) fn sua_quet(&mut self, i: usize, ds: Vec<usize>, chu: &str) -> Result<Option<String>> {
        let k = self.trang[i].kq.as_ref().context("Trang chưa OCR")?;
        let cu: Vec<Tu> = ds.iter().map(|&j| k.tu[j].clone()).collect();
        let moi: Vec<&str> = chu.split_whitespace().collect();
        let doi = self.doi_kieu;
        // Đổi kiểu chữ thì viết lại cả dòng, không chỉ từ có chữ khác
        let khac = if doi.khong() || moi.is_empty() { cho_khac(&cu.iter().map(|w| w.c.as_str()).collect::<Vec<_>>(), &moi) } else { vec![[0, cu.len(), 0, moi.len()]] };
        if khac.is_empty() || cu.is_empty() {
            return Ok(None);
        }
        // Viết lại cả dòng là đưa cả chữ OCR lên trang: chữ chưa ai xác nhận thì không được phép
        if !doi.khong() && cu.iter().any(|w| (w.nghi || w.so_lieu) && moi.contains(&w.c.as_str())) {
            bail!("Dòng này còn chữ hoặc số chưa soát. Hãy soát xong (F8) rồi mới đổi kiểu chữ, để chữ đọc sai không bị ghi lên trang.");
        }
        let n = cu.len();
        let t = self.tl.as_ref().context("Chưa mở file nào")?;
        // Ảnh mờ thì vẽ ở bội số nguyên của độ phân giải gốc, để mảnh ảnh dời đi không bị nhòe thêm
        let dpi = t.dpi_anh(i)?.map_or(300.0, |d| if d < 150.0 { d * (150.0 / d.max(20.0)).ceil() } else { d.min(400.0) });
        let a = t.ve_trang(i, dpi)?;
        // Cỡ ảnh bị làm tròn theo điểm ảnh nên tỉ lệ thật hơi khác `dpi`
        let diem = self.trang[i].rong / a.width() as f32;
        let dpi = 72.0 / diem;
        let rong_trang = self.trang[i].rong;
        let mut kh = khop_kieu(&self.pdf, &a, dpi, &cu, &k.tu)?;
        kh.kieu = doi.ap(kh.kieu);
        if doi.ho.is_some() {
            // Độ kéo ngang đo theo font giống bản quét, không dùng được cho font khác
            kh.keo = 1.0;
        }
        let cach = kh.kieu.co * 0.27;
        let mut do_chu = self.pdf.moi();
        let mut rong = |s: &str| do_chu.do_rong(s, &kh.kieu).map(|r| r * kh.keo);

        // Độ dời sang phải của từng từ cũ, và chữ sẽ viết
        let mut doi = vec![0f32; n];
        let mut viet: Vec<Viet> = vec![];
        let mut hop_moi: Vec<Vec<Hop>> = vec![];
        let (mut da_doi, mut da_bop) = (false, false);
        let dai = |r: &[Tu]| r.iter().fold((f32::MAX, f32::MIN), |d, w| (d.0.min(w.hop[1]), d.1.max(w.hop[3])));
        let y = dai(&cu);
        let cao = giua(cu.iter().map(|w| w.hop[3] - w.hop[1]).collect());
        // Có đường kẻ giữa hai từ liền nhau thì chúng thuộc hai ô khác nhau
        let ngan = |j: usize| {
            let (x0, x1) = (cu[j].hop[2] + 0.7, cu[j + 1].hop[0] - 0.7);
            (x1 > x0).then(|| vat_can(&a, dpi, kh.nguong, y, x0, x1)).flatten()
        };
        for &[a0, a1, b0, b1] in &khac {
            if b0 == b1 {
                viet.push(Viet { x: 0.0, chu: String::new(), keo: 1.0 });
                hop_moi.push(vec![]);
                continue;
            }
            let s = moi[b0..b1].join(" ");
            let w = rong(&s)?;
            // Từ đứng ngay trước chỗ còn trống
            let truoc = if a1 > a0 { Some(a1 - 1) } else { a0.checked_sub(1) };
            let x = match truoc {
                Some(_) if a1 > a0 => cu[a0].hop[0] + doi[a0],
                Some(p) => cu[p].hop[2] + doi[p] + cach,
                None => cu[0].hop[0] + doi[0],
            };
            let ke = truoc.filter(|&p| p + 1 < n).and_then(ngan);
            let sau = (a1 < n && ke.is_none()).then_some(a1);
            let khe = match (truoc, sau) {
                (Some(p), Some(q)) if a1 > a0 => (cu[q].hop[0] - cu[p].hop[2]).clamp(cach * 0.5, cach * 1.2),
                _ => cach,
            };
            // Mép phải trống được tới đâu khi không còn từ nào đứng sau từ `p`
            let het = |p: Option<usize>| {
                let tu = p.map_or(x, |p| cu[p].hop[2]) + 0.7;
                vat_can(&a, dpi, kh.nguong, y, tu, rong_trang).unwrap_or(rong_trang - 14.0) - 1.5
            };
            let mut cho = match sau {
                Some(q) => cu[q].hop[0] + doi[q] - khe,
                None => ke.map_or_else(|| het(truoc), |k| k - 1.5),
            } - x;
            if let (Some(q), true) = (sau, w * 0.93 > cho) {
                // Cụm từ liền sau dời theo; khoảng trống lớn hoặc đường kẻ là chỗ dừng
                let mut e = q;
                while e + 1 < n && cu[e + 1].hop[0] + doi[e + 1] - cu[e].hop[2] - doi[e] <= cao * 1.5 && ngan(e).is_none() {
                    e += 1;
                }
                let toi = match ngan(e.min(n.saturating_sub(2))).filter(|_| e + 1 < n) {
                    Some(k) => k - 1.5,
                    None if e + 1 < n => cu[e + 1].hop[0] + doi[e + 1] - cach * 2.0,
                    None => het(Some(e)),
                };
                // Dời chẵn điểm ảnh để mảnh ảnh không bị nhòe
                let d = ((w - cho).min(toi - cu[e].hop[2] - doi[e]) / diem).ceil() * diem;
                if d > 0.0 {
                    doi[q..=e].iter_mut().for_each(|v| *v += d);
                    cho += d;
                    da_doi = true;
                }
            }
            let bop = (cho / w).min(1.0);
            if bop < HEP {
                bail!("Không đủ chỗ trên dòng cho \"{s}\". Hãy rút ngắn chữ.");
            }
            da_bop |= bop < 0.93;
            // Hộp từng từ mới, lấy chiều cao của chữ cũ gần nhất
            let (y0, y1) = dai(if a1 > a0 { &cu[a0..a1] } else { std::slice::from_ref(&cu[truoc.unwrap_or(0)]) });
            let mut v = vec![];
            for j in b0..b1 {
                let dau = if j > b0 { rong(&(moi[b0..j].join(" ") + " "))? } else { 0.0 };
                v.push([x + dau * bop, y0, x + (dau + rong(moi[j])?) * bop, y1]);
            }
            hop_moi.push(v);
            viet.push(Viet { x, chu: s, keo: kh.keo * bop });
        }

        // Mảnh ảnh của các cụm từ phải dời, cắt chẵn điểm ảnh trước khi che
        let nua = |j: usize, sang: bool| {
            let k = if sang { cu.get(j + 1).map(|w| w.hop[0] - cu[j].hop[2]) } else { j.checked_sub(1).map(|p| cu[j].hop[0] - cu[p].hop[2]) };
            (k.unwrap_or(2.4) / 2.0).clamp(0.0, 1.2)
        };
        let vung = |a0: usize, a1: usize| {
            let (y0, y1) = dai(&cu[a0..a1]);
            [cu[a0].hop[0] - nua(a0, false), y0 - 0.8, cu[a1 - 1].hop[2] + nua(a1 - 1, true), y1 + 0.8]
        };
        let bo = |j: usize| khac.iter().any(|k| (k[0]..k[1]).contains(&j));
        let mut manh: Vec<(RgbImage, Hop, f32)> = vec![];
        let mut che: Vec<Hop> = khac.iter().filter(|k| k[1] > k[0]).map(|k| vung(k[0], k[1])).collect();
        let mut j = 0;
        while j < n {
            let dau = j;
            j += 1;
            if doi[dau] == 0.0 || bo(dau) {
                continue;
            }
            while j < n && doi[j] == doi[dau] && !bo(j) {
                j += 1;
            }
            let o = o_anh(&a, dpi, vung(dau, j));
            let h = o.map(|v| v as f32 * diem);
            manh.push((imageops::crop_imm(&a, o[0], o[1], o[2] - o[0], o[3] - o[1]).to_image(), h, doi[dau]));
            che.push(h);
        }

        self.lam(|s| {
            let t = s.tl.as_mut().context("Chưa mở file nào")?;
            for h in &che {
                t.che_vung(i, *h, kh.nen)?;
            }
            for (m, h, d) in &manh {
                // Dòng nghiêng thì mảnh dời cũng xuống theo dốc của dòng
                let dy = (kh.doc * d / diem).round() * diem;
                // Lùi vào một phần nhỏ điểm ảnh: lệch ra ngoài thì PDFium giãn ảnh thêm một điểm và làm nhòe chữ
                let le = diem * 0.05;
                t.them_anh(i, m, [h[0] + d + le, h[1] + dy + le, h[2] + d - le, h[3] + dy - le])?;
            }
            for v in viet.iter().filter(|v| !v.chu.is_empty()) {
                t.them_chu_khop(i, v.x, kh.chan + kh.doc * v.x, &v.chu, &kh.kieu, v.keo, kh.doc)?;
            }
            let k = s.trang[i].kq.as_mut().unwrap();
            let dong = cu[0].dong;
            for (&j, d) in ds.iter().zip(&doi) {
                let h = &mut k.tu[j].hop;
                *h = [h[0] + d, h[1] + kh.doc * d, h[2] + d, h[3] + kh.doc * d];
            }
            // Từ mới vào đúng chỗ từ cũ trong danh sách
            let mut them: Vec<(usize, Vec<Tu>)> = vec![];
            for (&[a0, a1, b0, _], hop) in khac.iter().zip(hop_moi) {
                let vt = if a1 > a0 { ds[a0] } else { a0.checked_sub(1).map_or(ds[0], |p| ds[p] + 1) };
                them.push((vt, hop.into_iter().enumerate().map(|(n, hop)| Tu { c: moi[b0 + n].into(), hop, dong, ..Default::default() }).collect()));
            }
            let mut ra = vec![];
            for (j, w) in std::mem::take(&mut k.tu).into_iter().map(Some).chain([None]).enumerate() {
                them.iter_mut().filter(|t| t.0 == j).for_each(|t| ra.append(&mut t.1));
                let con = ds.iter().position(|&d| d == j).is_none_or(|p| !bo(p));
                ra.extend(w.filter(|_| con));
            }
            k.tu = ra;
            k.gan_o();
            s.soat = None;
            s.doi_trang(i);
            Ok(())
        })?;
        let mut loi = "Đã thay chữ, các từ khác giữ nguyên ảnh quét. Ảnh gốc của chữ cũ vẫn còn bên dưới lớp che.".to_string();
        if da_doi {
            loi = format!("Chữ mới dài hơn nên đã dời các từ phía sau sang phải, hãy kiểm tra lại. {loi}");
        }
        if da_bop {
            loi = format!("Chỗ hẹp nên chữ mới bị bóp ngang. {loi}");
        }
        Ok(Some(loi))
    }
}

#[cfg(test)]
mod kiem {
    use crate::loi::kiem::pdf;
    use qcf_pdf::sua::DoiKieu;
    use crate::loi::{CheDo, Loi};
    use image::{Rgb, RgbImage};
    use qcf_ocr::{Hop, KetQuaTrang, Tu};
    use qcf_pdf::sua::Kieu;

    const D: f32 = 300.0;

    /// Trang quét giả ở 300 dpi: chữ xám đậm trên nền ngà có nhiễu, mỗi từ có hộp ôm sát nét mực.
    /// `ke`: các đường kẻ đứng.
    fn quet(ten: &str, dong: &[(f32, f32, &str, Kieu)], ke: &[f32]) -> Loi {
        let mut t = pdf().moi();
        t.trang_moi(0, 595.0, 842.0).unwrap();
        let mut k = KetQuaTrang::default();
        for (n, (x, y, s, kieu)) in dong.iter().enumerate() {
            let mut x = *x;
            for w in s.split(' ') {
                t.them_chu(0, x, *y, w, kieu).unwrap();
                let r = t.do_rong(w, kieu).unwrap();
                k.tu.push(Tu { c: w.into(), hop: [x, y - kieu.co, x + r, y + kieu.co * 0.3], dong: n, ..Default::default() });
                x += r + kieu.co * 0.28;
            }
        }
        let mut a = t.ve_trang(0, D).unwrap();
        for &x in ke {
            for y in 0..a.height() {
                (0..4).for_each(|d| a.put_pixel((x * D / 72.0) as u32 + d, y, Rgb([0; 3])));
            }
        }
        for w in &mut k.tu {
            w.hop = muc(&a, w.hop);
        }
        let mut n = 7u32;
        for p in a.pixels_mut() {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            let nhieu = (n >> 28) as i32 - 8;
            p.0 = [0, 1, 2].map(|c| (40.0 + p.0[c] as f32 / 255.0 * [205.0, 203.0, 190.0][c]) as i32 + nhieu).map(|v| v.clamp(0, 255) as u8);
        }
        let d = std::env::temp_dir().join(format!("qcf_quet_{}_{ten}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut m = pdf().moi();
        m.them_trang_anh(&a, D).unwrap();
        m.luu(&d.join("quet.pdf"), &[]).unwrap();
        let mut l = Loi::moi(pdf(), d.join("td.txt"), || {});
        l.mo(&d.join("quet.pdf")).unwrap();
        let ma = l.trang[0].ma;
        l.nhan_kq(ma, k);
        l.che_do = CheDo::SuaDong;
        l
    }
    /// Hộp ôm sát nét mực trong một vùng.
    fn muc(a: &RgbImage, h: Hop) -> Hop {
        let v = h.map(|v| (v * D / 72.0).max(0.0) as u32);
        let mut r = [f32::MAX, f32::MAX, 0.0f32, 0.0f32];
        for y in v[1]..v[3].min(a.height()) {
            for x in v[0]..v[2].min(a.width()) {
                if a.get_pixel(x, y)[0] < 128 {
                    r = [r[0].min(x as f32), r[1].min(y as f32), r[2].max(x as f32 + 1.0), r[3].max(y as f32 + 1.0)];
                }
            }
        }
        r.map(|v| v * 72.0 / D)
    }
    fn anh(l: &Loi) -> RgbImage {
        l.tl.as_ref().unwrap().ve_trang(0, D).unwrap()
    }
    fn sua(l: &mut Loi, cu: &str, moi: &str) -> anyhow::Result<Option<String>> {
        let h = l.trang[0].kq.as_ref().unwrap().tu.iter().find(|w| cu.starts_with(&w.c)).unwrap().hop;
        let (c, _) = l.bat_dau_sua(0, (h[0] + h[2]) / 2.0, (h[1] + h[3]) / 2.0)?.unwrap();
        assert_eq!(c, cu);
        l.xong_sua(moi)
    }
    fn cac_tu(l: &Loi) -> Vec<Tu> {
        l.trang[0].kq.as_ref().unwrap().tu.clone()
    }
    fn chu(l: &Loi) -> String {
        cac_tu(l).iter().map(|w| w.c.as_str()).collect::<Vec<_>>().join(" ")
    }
    /// Số điểm ảnh khác hẳn nhau trong một vùng của hai ảnh, vùng bên `b` dời đi (dx, dy) điểm ảnh.
    fn khac(a: &RgbImage, b: &RgbImage, h: Hop, dx: i32) -> usize {
        let v = h.map(|v| (v * D / 72.0) as i32);
        (v[1]..v[3]).flat_map(|y| (v[0]..v[2]).map(move |x| (x, y))).filter(|&(x, y)| a.get_pixel(x as u32, y as u32)[0].abs_diff(b.get_pixel((x + dx) as u32, y as u32)[0]) > 60).count()
    }
    fn kieu(ho: u8, dam: bool, co: f32) -> Kieu {
        Kieu { ho, dam, co, ..Default::default() }
    }

    #[test]
    fn tu_khong_sua_giu_nguyen_diem_anh() {
        let mut l = quet("giu", &[(72.0, 100.0, "Độ ẩm của lô AB12 đạt yêu cầu", kieu(1, false, 12.0)), (72.0, 118.0, "Dòng dưới không được đổi", kieu(1, false, 12.0))], &[]);
        // OCR đọc sai một từ khác trong dòng và đã tô vàng nó: chữ sai không được hiện lên trang
        let w = &mut l.trang[0].kq.as_mut().unwrap().tu[1];
        (w.c, w.nghi, w.doc) = ("âm".into(), true, Some(("am".into(), "ẩm".into())));
        let (truoc, tu) = (anh(&l), cac_tu(&l));
        assert!(sua(&mut l, "Độ âm của lô AB12 đạt yêu cầu", "Độ âm của lô AB13 đạt yêu cầu").unwrap().is_some());
        let (sau, moi) = (anh(&l), cac_tu(&l));
        for (n, w) in tu.iter().enumerate().filter(|w| w.0 != 4) {
            assert_eq!(khac(&truoc, &sau, w.hop, 0), 0, "từ {} bị vẽ lại", w.c);
            assert_eq!((&moi[n].c, moi[n].nghi, &moi[n].doc, moi[n].dong), (&w.c, w.nghi, &w.doc, w.dong));
        }
        assert!(khac(&truoc, &sau, tu[4].hop, 0) > 20);
        assert_eq!((moi[4].c.as_str(), moi[4].nghi, moi[4].dong, moi.len()), ("AB13", false, 0, tu.len()));
        assert_eq!(l.tim("lô ab13 đạt").unwrap(), (1, 1));
        // Chữ mới nằm đúng chỗ, đúng cỡ chữ cũ; mực và nền cùng màu với bản quét
        let h = muc(&sau, [tu[4].hop[0] - 2.0, tu[4].hop[1] - 3.0, tu[4].hop[2] + 2.0, tu[4].hop[3] + 3.0]);
        for (a, b) in h.iter().zip(tu[4].hop) {
            assert!((a - b).abs() < 0.8, "{h:?} {:?}", tu[4].hop);
        }
        let toi = |a: &RgbImage| {
            let v = tu[4].hop.map(|v| (v * D / 72.0) as u32);
            (v[1]..v[3]).flat_map(|y| (v[0]..v[2]).map(move |x| (x, y))).map(|(x, y)| a.get_pixel(x, y)[0]).min().unwrap()
        };
        assert!(toi(&sau).abs_diff(toi(&truoc)) < 25);
        assert!(l.hoan_tac().unwrap());
        assert_eq!(khac(&truoc, &anh(&l), [0.0, 0.0, 595.0, 842.0], 0), 0);
    }

    #[test]
    fn doi_kieu_ca_dong_quet() {
        let mut l = quet("kieu", &[(72.0, 100.0, "Độ ẩm đạt yêu cầu", kieu(1, false, 12.0))], &[]);
        let h = cac_tu(&l)[0].hop;
        let truoc = anh(&l);
        let doi = |l: &mut Loi| {
            let (c, _) = l.bat_dau_sua(0, (h[0] + h[2]) / 2.0, (h[1] + h[3]) / 2.0).unwrap().unwrap();
            l.doi_kieu = DoiKieu { mau: Some([200, 0, 0]), dam: Some(true), ..Default::default() };
            l.xong_sua(&c)
        };
        // Còn chữ chưa soát thì từ chối và không đổi gì
        l.trang[0].kq.as_mut().unwrap().tu[1].nghi = true;
        assert!(doi(&mut l).is_err());
        assert_eq!(anh(&l), truoc);
        l.trang[0].kq.as_mut().unwrap().tu[1].nghi = false;
        doi(&mut l).unwrap();
        assert_eq!(chu(&l), "Độ ẩm đạt yêu cầu");
        let sau = anh(&l);
        let dem = |a: &RgbImage, f: fn(&Rgb<u8>) -> bool| a.pixels().filter(|p| f(p)).count();
        assert!(dem(&sau, |p| p[0] > 150 && p[1] < 60) > 300, "chữ mới phải màu đỏ");
        assert_eq!(dem(&sau, |p| p[0] < 90), 0, "không còn chữ đen cũ lòi ra");
    }

    #[test]
    fn chu_dai_hon_thi_day_tu_sau_sang_phai() {
        let mut l = quet("day", &[(72.0, 100.0, "Số lô: A1 của công ty", kieu(0, false, 11.0))], &[]);
        let (truoc, tu) = (anh(&l), cac_tu(&l));
        assert!(sua(&mut l, "Số lô: A1 của công ty", "Số lô: AB123456 của công ty").unwrap().unwrap().contains("dời"));
        let (sau, moi) = (anh(&l), cac_tu(&l));
        assert_eq!(chu(&l), "Số lô: AB123456 của công ty");
        for n in 3..6 {
            let dx = moi[n].hop[0] - tu[n].hop[0];
            assert!(dx > 20.0);
            assert_eq!(khac(&truoc, &sau, tu[n].hop, (dx * D / 72.0).round() as i32), 0, "từ {} phải là ảnh gốc dời chỗ", tu[n].c);
        }
        assert!(moi[2].hop[2] + 1.5 < moi[3].hop[0], "chữ mới không được dính từ sau");
        assert_eq!(khac(&truoc, &sau, [70.0, 85.0, tu[1].hop[2], 105.0], 0), 0);
        // Sửa tiếp chính chữ vừa viết
        sua(&mut l, "Số lô: AB123456 của công ty", "Số lô: C3 của công ty").unwrap();
        assert_eq!(chu(&l), "Số lô: C3 của công ty");
    }

    #[test]
    fn het_cho_trong_o_thi_bao_loi_va_khong_doi_gi() {
        // Đường kẻ bảng ngay sau chữ, bên kia là ô khác
        let mut l = quet("het", &[(72.0, 100.0, "Lô A1", kieu(0, false, 11.0)), (120.0, 100.0, "Đạt", kieu(0, false, 11.0))], &[112.0]);
        let truoc = anh(&l);
        let e = sua(&mut l, "Lô A1", "Lô AB12345678901234").unwrap_err();
        assert!(format!("{e:#}").contains("chỗ"), "{e:#}");
        assert_eq!((khac(&truoc, &anh(&l), [0.0, 0.0, 595.0, 842.0], 0), chu(&l), l.co_hoan_tac()), (0, "Lô A1 Đạt".into(), false));
        // Vừa ô thì được, và không chạm đường kẻ
        sua(&mut l, "Lô A1", "Lô B24").unwrap();
        assert_eq!(khac(&truoc, &anh(&l), [110.0, 80.0, 200.0, 110.0], 0), 0);
    }

    #[test]
    fn xoa_va_them_tu() {
        let mut l = quet("xoa", &[(72.0, 100.0, "Không đạt yêu cầu", kieu(1, true, 13.0))], &[]);
        let (truoc, tu) = (anh(&l), cac_tu(&l));
        sua(&mut l, "Không đạt yêu cầu", "đạt yêu cầu").unwrap();
        assert_eq!(chu(&l), "đạt yêu cầu");
        let sau = anh(&l);
        assert_eq!(khac(&truoc, &sau, [tu[1].hop[0], 85.0, 300.0, 105.0], 0), 0);
        assert!(muc(&sau, noi(tu[0].hop))[2] == 0.0, "chữ đã xóa phải sạch mực");
        sua(&mut l, "đạt yêu cầu", "đạt đủ yêu cầu ngay").unwrap();
        assert_eq!(chu(&l), "đạt đủ yêu cầu ngay");
        let m = cac_tu(&l);
        assert!(m.windows(2).all(|w| w[0].hop[2] < w[1].hop[0]), "{m:?}");
        sua(&mut l, "đạt đủ yêu cầu ngay", "").unwrap();
        assert!(cac_tu(&l).is_empty() && muc(&anh(&l), [60.0, 80.0, 400.0, 110.0])[2] == 0.0);
    }
    fn noi(h: Hop) -> Hop {
        [h[0] - 1.0, h[1] - 1.0, h[2] + 0.5, h[3] + 1.0]
    }

    #[test]
    fn chon_dung_kieu_chu() {
        for (ho, dam, nghieng) in [(0, false, false), (0, true, false), (1, false, false), (1, true, false), (1, false, true), (2, false, false)] {
            let k = Kieu { ho, dam, nghieng, co: 12.0, ..Default::default() };
            let l = quet(&format!("kieu{ho}{dam}{nghieng}"), &[(72.0, 100.0, "Kết quả kiểm nghiệm nguyên liệu", k)], &[]);
            let r = super::khop_kieu(&l.pdf, &anh(&l), D, &cac_tu(&l), &cac_tu(&l)).unwrap().kieu;
            assert_eq!((r.ho, r.dam, r.nghieng), (ho, dam, nghieng));
            assert!((r.co - 12.0).abs() < 0.5, "{}", r.co);
        }
    }

    #[test]
    fn file_luu_khong_lap_chu_vua_sua() {
        let mut l = quet("lap", &[(72.0, 100.0, "Số lô cũ", kieu(1, false, 13.0)), (72.0, 140.0, "Đạt yêu cầu", kieu(1, false, 13.0))], &[]);
        sua(&mut l, "Số lô cũ", "Số lô mới").unwrap();
        let p = std::env::temp_dir().join(format!("qcf_quet_{}_lap/luu.pdf", std::process::id()));
        l.luu(&p).unwrap();
        let chu_pdf = |p: &std::path::Path| {
            let mut v: Vec<String> = pdf().mo_tep(p).unwrap().dong_tu(0).unwrap().into_iter().flatten().map(|w| w.c).collect();
            v.sort();
            v.join(" ")
        };
        let mong = "Số cầu lô mới yêu Đạt";
        assert_eq!(chu_pdf(&p), mong);
        // Mở lại, lưu tiếp: vẫn đủ chữ, mỗi từ một lần
        l.mo(&p).unwrap();
        assert_eq!((l.trang[0].ocr, chu(&l).as_str()), (true, "Số lô mới Đạt yêu cầu"));
        l.luu(&p.with_file_name("luu2.pdf")).unwrap();
        assert_eq!(chu_pdf(&p.with_file_name("luu2.pdf")), mong);
        // Sửa dòng cuối
        l.che_do = CheDo::SuaDong;
        sua(&mut l, "Đạt yêu cầu", "Đạt tiêu chuẩn").unwrap();
        l.luu(&p.with_file_name("luu3.pdf")).unwrap();
        assert_eq!(chu_pdf(&p.with_file_name("luu3.pdf")), "Số chuẩn lô mới tiêu Đạt");
    }
}
