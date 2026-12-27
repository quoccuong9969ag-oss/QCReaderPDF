//! Đọc file ảnh thành các trang: đủ mọi trang của TIFF, đúng chiều theo thẻ hướng của máy ảnh và máy quét.
use anyhow::{bail, Context, Result};
use image::{metadata::Orientation, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};
use std::io::Cursor;

/// Gọi `nhan` với từng trang, theo thứ tự trong file. Trả về số thứ tự (đếm từ 0) các trang không đọc được;
/// không đọc được trang nào thì báo lỗi.
pub fn cac_trang(mut d: Vec<u8>, nhan: &mut dyn FnMut(RgbImage) -> Result<()>) -> Result<Vec<usize>> {
    let Some(t) = dau_tiff(&d) else {
        nhan(giai_ma(ImageReader::new(Cursor::new(&d)).with_guessed_format()?)?)?;
        return Ok(vec![]);
    };
    let ds = t.cac_trang(&d);
    if ds.is_empty() {
        bail!("File TIFF không có trang nào");
    }
    let (mut hong, mut loi) = (vec![], None);
    for (n, &vt) in ds.iter().enumerate() {
        // Bộ giải mã chỉ đọc trang đầu: đổi địa chỉ trang đầu trong phần mở đầu của file thành trang cần đọc
        t.dat_trang_dau(&mut d, vt);
        let mut r = ImageReader::with_format(Cursor::new(&d), ImageFormat::Tiff);
        // Bản vẽ khổ lớn quét màu vượt mức bộ nhớ mặc định
        r.no_limits();
        match giai_ma(r) {
            Ok(a) => nhan(a)?,
            Err(e) => {
                hong.push(n);
                loi.get_or_insert(e);
            }
        }
    }
    match loi {
        Some(e) if hong.len() == ds.len() => Err(e),
        _ => Ok(hong),
    }
}

fn giai_ma(r: ImageReader<Cursor<&Vec<u8>>>) -> Result<RgbImage> {
    let mut g = r.into_decoder().context("File ảnh hỏng hoặc không đúng loại")?;
    let huong = g.orientation().unwrap_or(Orientation::NoTransforms);
    let mut a = DynamicImage::from_decoder(g).context("Không giải mã được ảnh")?;
    a.apply_orientation(huong);
    Ok(a.into_rgb8())
}

/// Cách đọc số trong file TIFF: thứ tự byte, và kiểu thường hay BigTIFF.
struct Tiff {
    nguoc: bool,
    lon: bool,
}

fn dau_tiff(d: &[u8]) -> Option<Tiff> {
    let nguoc = match d.get(..2)? {
        b"II" => false,
        b"MM" => true,
        _ => return None,
    };
    let t = Tiff { nguoc, lon: false };
    match t.so(d, 2, 2)? {
        42 => Some(t),
        43 => Some(Tiff { lon: true, ..t }),
        _ => None,
    }
}

impl Tiff {
    fn so(&self, d: &[u8], vt: usize, n: usize) -> Option<u64> {
        let k = d.get(vt..vt.checked_add(n)?)?;
        let gop = |s: u64, b: &u8| s << 8 | *b as u64;
        Some(if self.nguoc { k.iter().fold(0, gop) } else { k.iter().rev().fold(0, gop) })
    }

    /// (chỗ ghi địa chỉ trang đầu, số byte của một địa chỉ)
    fn dau(&self) -> (usize, usize) {
        if self.lon { (8, 8) } else { (4, 4) }
    }

    /// (số byte của số đếm mục, số byte một mục) trong bảng mô tả trang.
    fn muc(&self) -> (usize, usize) {
        if self.lon { (8, 20) } else { (2, 12) }
    }

    /// Đổi trang đầu thành trang ở `vt`, và cắt nó khỏi các trang sau để chuỗi trang nối vòng không làm hỏng việc đọc.
    fn dat_trang_dau(&self, d: &mut [u8], vt: u64) {
        let (o, n) = self.dau();
        let (dem, muc) = self.muc();
        if let Some(sau) = self.so(d, vt as usize, dem).filter(|s| *s < 65536).and_then(|so| d.get_mut(vt as usize + dem + so as usize * muc..)?.get_mut(..n)) {
            sau.fill(0);
        }
        let mut b = vt.to_le_bytes()[..n].to_vec();
        if self.nguoc {
            b.reverse();
        }
        d[o..o + n].copy_from_slice(&b);
    }

    /// Địa chỉ các trang, không tính ảnh thu nhỏ và mặt nạ đi kèm trang.
    fn cac_trang(&self, d: &[u8]) -> Vec<u64> {
        let ((dem, muc), n) = (self.muc(), self.dau().1);
        let (mut tat, mut trang) = (vec![], vec![]);
        let mut vt = self.so(d, self.dau().0, n);
        while let Some(v) = vt.filter(|v| *v != 0 && !tat.contains(v)) {
            let Some(so) = self.so(d, v as usize, dem).filter(|s| *s < 65536) else {
                // Địa chỉ trỏ ra ngoài file: vẫn tính là một trang, để báo là không đọc được
                trang.push(v);
                break;
            };
            tat.push(v);
            let dau = v as usize + dem;
            let phu = (0..so as usize).map(|k| dau + k * muc).any(|k| {
                let co = if self.so(d, k + 2, 2) == Some(3) { 2 } else { 4 };
                self.so(d, k, 2) == Some(254) && self.so(d, k + muc - n, co).is_some_and(|l| l & 5 != 0)
            });
            if !phu {
                trang.push(v);
            }
            vt = self.so(d, dau + so as usize * muc, n);
        }
        if trang.is_empty() {
            trang.extend(tat.first());
        }
        trang
    }
}
