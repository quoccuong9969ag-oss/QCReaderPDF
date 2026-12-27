//! Mở file ảnh: đủ trang và đúng chiều.
use image::{GrayImage, ImageFormat, Luma, RgbImage};
use qcf_image::tep::cac_trang;
use std::io::Cursor;
use tiff::{encoder::{colortype::Gray8, TiffEncoder}, tags::Tag};

fn doc(d: &[u8]) -> (Vec<RgbImage>, Vec<usize>) {
    let mut v = vec![];
    let hong = cac_trang(d.to_vec(), &mut |a| {
        v.push(a);
        Ok(())
    })
    .unwrap();
    (v, hong)
}
/// Mỗi trang một cỡ và một độ xám: (rộng, cao, xám, loại trang phụ).
fn tiff(ds: &[(u32, u32, u8, u32)], lon: bool) -> Vec<u8> {
    let mut c = Cursor::new(vec![]);
    macro_rules! ghi {
        ($e:expr) => {{
            let mut e = $e;
            for &(w, h, m, loai) in ds {
                let mut i = e.new_image::<Gray8>(w, h).unwrap();
                i.encoder().write_tag(Tag::NewSubfileType, loai).unwrap();
                i.write_data(&vec![m; (w * h) as usize]).unwrap();
            }
        }};
    }
    if lon { ghi!(TiffEncoder::new_big(&mut c).unwrap()) } else { ghi!(TiffEncoder::new(&mut c).unwrap()) }
    c.into_inner()
}
fn tom(v: &[RgbImage]) -> Vec<(u32, u32, u8)> {
    v.iter().map(|a| (a.width(), a.height(), a.get_pixel(0, 0)[0])).collect()
}

#[test]
fn doc_du_trang_tiff() {
    for lon in [false, true] {
        let (v, hong) = doc(&tiff(&[(30, 40, 10, 2), (40, 30, 20, 2), (30, 40, 30, 2)], lon));
        assert_eq!((tom(&v), hong), (vec![(30, 40, 10), (40, 30, 20), (30, 40, 30)], vec![]), "BigTIFF: {lon}");
    }
}

#[test]
fn bo_anh_thu_nho_kem_theo() {
    // Loại 1 là bản thu nhỏ của trang trước nó
    let (v, _) = doc(&tiff(&[(30, 40, 10, 0), (3, 4, 10, 1), (30, 40, 30, 0)], false));
    assert_eq!(tom(&v), [(30, 40, 10), (30, 40, 30)]);
    // File chỉ có bản thu nhỏ thì vẫn phải mở được
    assert_eq!(tom(&doc(&tiff(&[(3, 4, 10, 1)], false)).0), [(3, 4, 10)]);
}

#[test]
fn doc_tiff_den_trang_cua_may_fax() {
    let (v, _) = doc(include_bytes!("ba_trang_g4.tif"));
    assert_eq!(v.len(), 3);
    for (k, a) in v.iter().enumerate() {
        let x = |n: usize| a.get_pixel(10 + n as u32 * 20, 10)[0];
        assert_eq!((0..3).map(x).collect::<Vec<_>>(), (0..3).map(|n| if n == k { 0 } else { 255 }).collect::<Vec<_>>());
    }
}

#[test]
fn tiff_noi_vong_khong_treo() {
    let mut d = tiff(&[(30, 40, 10, 0)], false);
    // Trang duy nhất trỏ ngược về chính nó
    let i = u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
    let n = u16::from_le_bytes([d[i], d[i + 1]]) as usize;
    let dau = d[4..8].to_vec();
    d[i + 2 + n * 12..][..4].copy_from_slice(&dau);
    assert_eq!(doc(&d).0.len(), 1);
}

#[test]
fn trang_tiff_hong_duoc_bao_lai() {
    let mut d = tiff(&[(30, 40, 10, 0), (30, 40, 20, 0)], false);
    // Kiểu nén không có thật ở trang hai
    let i = u32::from_le_bytes(d[4..8].try_into().unwrap()) as usize;
    let n = u16::from_le_bytes([d[i], d[i + 1]]) as usize;
    let j = u32::from_le_bytes(d[i + 2 + n * 12..][..4].try_into().unwrap()) as usize;
    let m = u16::from_le_bytes([d[j], d[j + 1]]) as usize;
    let k = (0..m).map(|k| j + 2 + k * 12).find(|&k| d[k..k + 2] == 259u16.to_le_bytes()).unwrap();
    d[k + 8..k + 10].copy_from_slice(&9999u16.to_le_bytes());
    let (v, hong) = doc(&d);
    assert_eq!((v.len(), hong), (1, vec![1]));
}

#[test]
fn jpg_dung_chieu_theo_may_anh() {
    // Ảnh 60x20, nửa trái đen; hướng 6: phải xoay 90 độ theo chiều kim đồng hồ khi xem
    let a = GrayImage::from_fn(60, 20, |x, _| Luma([if x < 30 { 0 } else { 255 }]));
    let mut j = Cursor::new(vec![]);
    a.write_to(&mut j, ImageFormat::Jpeg).unwrap();
    let j = j.into_inner();
    let exif: &[u8] = b"\xFF\xE1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    let (v, _) = doc(&[&j[..2], exif, &j[2..]].concat());
    assert_eq!(v[0].dimensions(), (20, 60));
    assert!(v[0].get_pixel(10, 10)[0] < 60 && v[0].get_pixel(10, 50)[0] > 200);
    assert_eq!(doc(&j).0[0].dimensions(), (60, 20));
}

#[test]
fn file_khong_phai_anh_thi_bao_loi() {
    assert!(cac_trang(b"II*\0khong phai anh".to_vec(), &mut |_| Ok(())).is_err());
    assert!(cac_trang(vec![], &mut |_| Ok(())).is_err());
}
