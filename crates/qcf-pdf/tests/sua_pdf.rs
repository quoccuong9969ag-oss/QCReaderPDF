//! Cổng tự kiểm của giai đoạn 4, 5, 6 phần PDF.
use image::{Rgb, RgbImage};
use qcf_pdf::{cat_font, sua::{DoiKieu, Kieu}, ve::{Hinh, NetVe}, LopChu, Pdf, TaiLieu, TuPdf};
use std::{path::PathBuf, sync::OnceLock};

fn pdf() -> &'static Pdf {
    static P: OnceLock<Pdf> = OnceLock::new();
    P.get_or_init(|| {
        let goc = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cong_cu");
        let d = if cfg!(windows) { goc.join("pdfium/bin/pdfium.dll") } else { goc.join("linux/libpdfium.so") };
        Pdf::mo(&d).unwrap()
    })
}
fn trang_trong(t: &mut TaiLieu) {
    t.them_trang_anh(&RgbImage::from_pixel(595, 842, Rgb([255, 255, 255])), 72.0).unwrap();
}
/// Tài liệu n trang, trang k có dòng "Trang số k".
fn mau(n: usize) -> TaiLieu {
    let mut t = pdf().moi();
    for k in 0..n {
        trang_trong(&mut t);
        t.them_chu(k, 72.0, 100.0, &format!("Trang số {k}"), &Kieu::default()).unwrap();
    }
    pdf().tu_byte(t.thanh_byte().unwrap()).unwrap()
}
fn chu(t: &TaiLieu, i: usize) -> String {
    t.dong_tu(i).unwrap().iter().map(|d| d.iter().map(|w| w.c.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}
fn mo_lai(t: &TaiLieu) -> TaiLieu {
    pdf().tu_byte(t.thanh_byte().unwrap()).unwrap()
}

#[test]
fn lop_chu_an_tim_duoc_tu_co_dau() {
    let d = std::env::temp_dir().join(format!("qcf thử {}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut t = pdf().moi();
    trang_trong(&mut t);
    let tu: Vec<TuPdf> = [("Thưởng", 100.0), ("nghỉ", 160.0), ("ốm", 200.0)].iter().map(|&(c, x)| TuPdf { c: c.into(), hop: [x, 200.0, x + 35.0, 214.0] }).collect();
    t.dat_lop_chu(0, &tu, b"").unwrap();
    t.dat_lop_chu(0, &tu, b"").unwrap(); // ghi lần hai phải thay, không cộng thêm
    let p = d.join("Bản quét số một.pdf");
    t.luu(&p, &[]).unwrap();
    let m = pdf().mo_tep(&p).unwrap();
    assert_eq!(chu(&m, 0), "Thưởng nghỉ ốm");
    let w = &m.dong_tu(0).unwrap()[0][0];
    assert!((w.hop[0] - 100.0).abs() < 3.0 && (w.hop[2] - 135.0).abs() < 3.0, "{:?}", w.hop);
    assert_eq!(m.lop_chu(0).unwrap(), LopChu::Hong, "lớp chữ ẩn trên ảnh quét phải được OCR lại");
    assert!(m.dong_sua(0).unwrap().is_empty());
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn khong_ghi_de_file_goc() {
    let p = std::env::temp_dir().join(format!("qcf_goc_{}.pdf", std::process::id()));
    let goc = mau(3).thanh_byte().unwrap();
    std::fs::write(&p, &goc).unwrap();
    let mut t = pdf().mo_tep(&p).unwrap();
    t.xoa_trang(&[1]).unwrap();
    assert!(t.luu(&p, &[&p]).is_err());
    let q = p.with_extension("moi.pdf");
    t.luu(&q, &[&p]).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), goc);
    assert_eq!(pdf().mo_tep(&q).unwrap().so_trang(), 2);
    let _ = (std::fs::remove_file(p), std::fs::remove_file(q));
}

#[test]
fn quan_ly_trang() {
    let mut t = mau(5);
    t.chuyen_trang(&[4], 0).unwrap();
    assert_eq!((0..5).map(|i| chu(&t, i)).collect::<Vec<_>>(), ["Trang số 4", "Trang số 0", "Trang số 1", "Trang số 2", "Trang số 3"]);
    t.xoa_trang(&[1, 3]).unwrap();
    let t = mo_lai(&t);
    assert_eq!((0..t.so_trang()).map(|i| chu(&t, i)).collect::<Vec<_>>(), ["Trang số 4", "Trang số 1", "Trang số 3"]);
    let s = t.tach(&[2, 0]).unwrap();
    assert_eq!((chu(&s, 0), chu(&s, 1), s.so_trang()), ("Trang số 3".into(), "Trang số 4".into(), 2));
    let mut g = mau(1);
    g.chen_trang(&t, &[], 1).unwrap();
    assert_eq!((g.so_trang(), chu(&g, 3)), (4, "Trang số 3".into()));
    g.xoay_trang(&[0], 1).unwrap();
    let g = mo_lai(&g);
    assert_eq!(g.co_trang(0).unwrap().0.round(), 842.0);
    assert!(g.tach(&[0]).unwrap().xoa_trang(&[0]).is_err());
}

#[test]
fn sua_mot_dong() {
    for xoay in 0..4 {
        let mut t = pdf().moi();
        trang_trong(&mut t);
        t.xoay_trang(&[0], xoay).unwrap();
        let k = Kieu { ho: 1, dam: true, co: 14.0, mau: [200, 0, 0], ..Default::default() };
        t.them_chu(0, 72.0, 100.0, "Ngày sản xuất: 08/07/2026", &k).unwrap();
        t.them_chu(0, 72.0, 130.0, "Dòng giữ nguyên", &Kieu::default()).unwrap();
        let mut t = mo_lai(&t);
        let d = t.dong_sua(0).unwrap();
        assert_eq!(d.iter().map(|d| d.chu.as_str()).collect::<Vec<_>>(), ["Ngày sản xuất: 08/07/2026", "Dòng giữ nguyên"]);
        assert_eq!((d[0].kieu.ho, d[0].kieu.dam, d[0].kieu.mau, d[0].kieu.co.round()), (1, true, [200, 0, 0], 14.0));
        t.sua_dong(0, &d[0], "Hạn dùng: ẵm cả ỷ lại").unwrap();
        let t = mo_lai(&t);
        assert_eq!(chu(&t, 0), "Hạn dùng: ẵm cả ỷ lại\nDòng giữ nguyên");
        if let Some(d) = std::env::var_os("QCF_GHI") {
            std::fs::write(PathBuf::from(d).join(format!("sua{xoay}.pdf")), t.thanh_byte().unwrap()).unwrap();
        }
        let m = t.dong_sua(0).unwrap();
        assert!((m[0].hop[0] - d[0].hop[0]).abs() < 2.0 && (m[0].chan - d[0].chan).abs() < 0.5 && m[0].kieu.dam);
    }
}

#[test]
fn xoa_dong_va_che_vung() {
    let mut t = mau(1);
    let d = t.dong_sua(0).unwrap();
    t.sua_dong(0, &d[0], "").unwrap();
    t.dat_lop_chu(0, &[TuPdf { c: "MẬT".into(), hop: [50.0, 50.0, 90.0, 64.0] }, TuPdf { c: "còn".into(), hop: [50.0, 80.0, 90.0, 94.0] }], b"").unwrap();
    t.che_vung(0, [45.0, 45.0, 95.0, 68.0], [255, 255, 255]).unwrap();
    let t = mo_lai(&t);
    assert_eq!(chu(&t, 0), "còn");
}

#[test]
fn che_chu_nhin_thay() {
    let mut t = mau(1);
    let d = t.dong_sua(0).unwrap();
    let h = d[0].hop;
    assert!(t.che_vung(0, [h[0], h[1], (h[0] + h[2]) / 2.0, h[3]], [255, 255, 255]).unwrap(), "che nửa dòng phải báo còn chữ");
    assert!(!t.che_vung(0, [h[0] - 1.0, h[1] - 1.0, h[2] + 1.0, h[3] + 1.0], [255, 255, 255]).unwrap());
    let t = mo_lai(&t);
    assert!(!chu(&t, 0).contains(&d[0].chu));
}

#[test]
fn them_anh_dung_cho() {
    let mut t = mau(1);
    t.them_anh(0, &RgbImage::from_pixel(10, 10, Rgb([0, 0, 255])), [100.0, 300.0, 200.0, 350.0]).unwrap();
    let a = mo_lai(&t).ve_trang(0, 72.0).unwrap();
    assert_eq!(a.get_pixel(150, 325).0, [0, 0, 255]);
    assert_eq!(a.get_pixel(150, 355).0, [255, 255, 255]);
    assert_eq!(a.get_pixel(95, 325).0, [255, 255, 255]);
}

#[test]
fn do_rong_chu() {
    let mut t = mau(1);
    let k = Kieu { co: 20.0, ..Default::default() };
    let w = t.do_rong("Trân trọng", &k).unwrap();
    let that = t.them_chu(0, 72.0, 300.0, "Trân trọng", &k).unwrap();
    assert!((w - that).abs() < 2.5, "{w} {that}");
}

/// Trang có một đoạn ba dòng và một dòng khác nằm dưới, cách `cach` điểm.
fn co_doan(cach: f32) -> TaiLieu {
    let mut t = pdf().moi();
    trang_trong(&mut t);
    let k = Kieu { ho: 1, co: 12.0, ..Default::default() };
    for (n, s) in ["Người lao động nghỉ ốm có giấy của bệnh viện", "được hưởng lương theo quy định hiện hành của", "công ty kể từ ngày ký."].iter().enumerate() {
        t.them_chu(0, 72.0, 100.0 + 15.0 * n as f32, s, &k).unwrap();
    }
    t.them_chu(0, 72.0, 130.0 + cach, "Nội dung bên dưới", &k).unwrap();
    mo_lai(&t)
}

#[test]
fn sua_doan_tu_xuong_dong() {
    let mut t = co_doan(60.0);
    let d = t.doan_sua(0).unwrap();
    assert_eq!((d.len(), d[0].dong.len()), (2, 3), "{d:?}");
    let moi = format!("{} Bổ sung: trường hợp nghỉ quá ba ngày phải báo trước cho phòng nhân sự.", d[0].chu());
    t.sua_doan(0, &d[0], &moi).unwrap();
    let t = mo_lai(&t);
    let m = t.doan_sua(0).unwrap();
    assert_eq!((m[0].chu(), m[1].chu()), (moi, "Nội dung bên dưới".into()));
    assert!(m[0].dong.len() >= 4 && m[0].hop()[2] <= d[0].hop()[2] + 3.0);
    assert!(m[0].hop()[3] <= m[1].hop()[1], "đè lên nội dung bên dưới");
    let b: Vec<f32> = m[0].dong.windows(2).map(|w| w[1].chan - w[0].chan).collect();
    assert!(b.iter().all(|b| (b - 15.0).abs() < 0.3), "{b:?}");
}

#[test]
fn thieu_cho_thi_bao_va_khong_doi_gi() {
    let mut t = co_doan(28.0);
    let d = t.doan_sua(0).unwrap();
    let truoc = chu(&t, 0);
    let loi = t.sua_doan(0, &d[0], &"dài thêm nhiều chữ nữa ".repeat(20)).unwrap_err().to_string();
    assert!(loi.contains("Thiếu chỗ"), "{loi}");
    assert_eq!(chu(&mo_lai(&t), 0), truoc);
}

/// PDF thật do phần mềm khác tạo. Đặt QCF_PDF là đường dẫn file có sẵn chữ; sửa một dòng rồi so phần còn lại.
#[test]
fn sua_mot_dong_khong_doi_cho_khac() {
    let Some(p) = std::env::var_os("QCF_PDF") else { return };
    let mut t = pdf().mo_tep(&PathBuf::from(p)).unwrap();
    let truoc = t.ve_trang(0, 100.0).unwrap();
    let ds = t.dong_sua(0).unwrap();
    let d = &ds[ds.len() / 3];
    let moi = format!("{}x", d.chu);
    t.sua_dong(0, d, &moi).unwrap();
    let t = mo_lai(&t);
    let sau = t.ve_trang(0, 100.0).unwrap();
    let h = d.hop.map(|v| v * 100.0 / 72.0);
    let khac = truoc.enumerate_pixels().zip(sau.pixels()).filter(|((x, y, a), b)| !(*y as f32 > h[1] - 4.0 && (*y as f32) < h[3] + 4.0 && *x as f32 > h[0] - 4.0) && a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 90)).count();
    if let Some(g) = std::env::var_os("QCF_GHI") {
        sau.save(PathBuf::from(g).join("that.png")).unwrap();
    }
    assert!(khac < 60, "{khac} điểm ảnh đổi ngoài chỗ sửa");
    assert!(t.dong_sua(0).unwrap().iter().any(|x| x.chu == moi), "{moi}");
}

#[test]
fn du_lieu_kem_dai_khong_bi_cat() {
    let mut t = pdf().moi();
    t.them_trang_anh(&image::RgbImage::from_pixel(595, 842, image::Rgb([255, 255, 255])), 72.0).unwrap();
    let tu = [TuPdf { c: "một".into(), hop: [50.0, 50.0, 90.0, 64.0] }];
    // Dài hơn mức 32767 ký tự mà PDFium cắt, có đủ mọi giá trị byte
    let kem: Vec<u8> = (0..100_000u32).map(|k| (k * 7 % 256) as u8).collect();
    t.dat_lop_chu(0, &tu, &kem).unwrap();
    let t2 = pdf().tu_byte(t.thanh_byte().unwrap()).unwrap();
    assert!(t2.du_lieu_kem(0).unwrap().unwrap() == kem);
}

#[test]
fn xoa_vung_khong_con_dau_vet() {
    // Trang giữa: ảnh quét nhiều màu, chữ thật và lớp chữ ẩn cùng nằm trong vùng xóa
    let mut t = mau(3);
    let anh = RgbImage::from_fn(800, 600, |x, y| Rgb([(x / 4) as u8, (y / 3) as u8, ((x + y) / 6) as u8]));
    t.them_anh(1, &anh, [60.0, 150.0, 460.0, 450.0]).unwrap();
    t.dat_lop_chu(1, &[TuPdf { c: "BIMAT".into(), hop: [100.0, 200.0, 140.0, 212.0] }], b"kem BIMAT").unwrap();
    let truoc = t.ve_trang(1, 72.0).unwrap();
    let vung = [90.0, 80.0, 200.0, 220.0];
    let m = mo_lai(&t.xoa_vung(1, vung).unwrap());
    assert_eq!((m.so_trang(), chu(&m, 0), chu(&m, 1), chu(&m, 2)), (3, "Trang số 0".into(), "".into(), "Trang số 2".into()));
    assert!(m.du_lieu_kem(1).unwrap().is_none());
    let sau = m.ve_trang(1, 72.0).unwrap();
    for (x, y, p) in sau.enumerate_pixels() {
        let (fx, fy) = (x as f32, y as f32);
        if fx > 91.0 && fx < 198.0 && fy > 81.0 && fy < 218.0 {
            assert!(p.0.iter().all(|v| *v < 12), "{x},{y}: {p:?}");
        } else if (fx < 87.0 || fx > 203.0 || fy < 77.0 || fy > 223.0) && ![59, 60, 459, 460].contains(&x) && ![149, 150, 449, 450].contains(&y) {
            // Bỏ qua mép ảnh, nơi hai lần vẽ làm tròn khác nhau
            assert!(p.0.iter().zip(truoc.get_pixel(x, y).0).all(|(a, b)| a.abs_diff(b) < 70), "{x},{y}: {p:?} {:?}", truoc.get_pixel(x, y));
        }
    }
    let (a, b) = (m.co_trang(1).unwrap(), t.co_trang(1).unwrap());
    assert!((a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1);
}

#[test]
fn xoa_vung_tren_trang_xoay() {
    let mut t = mau(1);
    t.xoay_trang(&[0], 1).unwrap();
    let w = t.dong_tu(0).unwrap()[0][0].hop;
    let m = t.xoa_vung(0, w).unwrap();
    assert_eq!(m.co_trang(0).unwrap(), t.co_trang(0).unwrap());
    let a = m.ve_trang(0, 72.0).unwrap();
    assert!(a.get_pixel(((w[0] + w[2]) / 2.0) as u32, ((w[1] + w[3]) / 2.0) as u32).0[0] < 12);
}

#[test]
fn anh_xam_giu_nguyen_diem_va_khong_phinh_gap_ba() {
    // Nhiễu không nén được, nên cỡ file nói đúng số kênh màu đã ghi
    let mut n = 1u32;
    let a = RgbImage::from_fn(303, 400, |_, _| {
        n = n.wrapping_mul(1664525).wrapping_add(1013904223);
        Rgb([(n >> 24) as u8; 3])
    });
    let mut t = pdf().moi();
    t.them_trang_anh(&a, 72.0).unwrap();
    let d = t.thanh_byte().unwrap();
    assert!(d.len() < 303 * 400 * 3 / 2, "{} byte", d.len());
    let b = pdf().tu_byte(d).unwrap().ve_trang(0, 72.0).unwrap();
    assert_eq!(a.as_raw(), b.as_raw());
}

/// Font của máy, giả lập bằng một file font đi kèm.
fn font_may(k: &Kieu) {
    let d = std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tai_nguyen/font/QCFSerif-Bold.ttf")).unwrap();
    let f = cat_font::cat(|t| cat_font::bang_trong_tep(&d, t)).unwrap();
    assert!(f.chu.contains(&'ộ') && !f.chu.contains(&'中'));
    assert!(f.d.len() <= d.len() * 11 / 10, "{} so với {}", f.d.len(), d.len());
    pdf().dat_font(k, f);
}

#[test]
fn viet_bang_font_cua_may() {
    let k = Kieu { ho: 3, co: 16.0, ..Default::default() };
    font_may(&k);
    let mut t = mau(1);
    t.them_chu(0, 72.0, 200.0, "Độ ẩm ≤ 0,9 % đạt", &k).unwrap();
    // Cùng hình với font đi kèm: cắt font không được làm méo chữ
    let mut u = mau(1);
    u.them_chu(0, 72.0, 200.0, "Độ ẩm ≤ 0,9 % đạt", &Kieu { ho: 1, dam: true, ..k }).unwrap();
    let (t, u) = (mo_lai(&t), mo_lai(&u));
    assert!(chu(&t, 0).contains("Độ ẩm ≤ 0,9 % đạt"), "{}", chu(&t, 0));
    assert_eq!(t.ve_trang(0, 100.0).unwrap(), u.ve_trang(0, 100.0).unwrap());
    let mut t = mau(1);
    assert!(t.them_chu(0, 72.0, 200.0, "中", &k).is_err());
}

fn dem_mau(t: &TaiLieu, hop: [u32; 4], m: impl Fn(&Rgb<u8>) -> bool) -> usize {
    let a = t.ve_trang(0, 72.0).unwrap();
    (hop[1]..hop[3]).flat_map(|y| (hop[0]..hop[2]).map(move |x| (x, y))).filter(|&(x, y)| m(a.get_pixel(x, y))).count()
}

#[test]
fn doi_kieu_chu_ca_dong_va_ca_doan() {
    let do_ = |p: &Rgb<u8>| p[0] > 150 && p[1] < 90 && p[2] < 90;
    // Chỉ đổi cỡ và màu: giữ font gốc
    let mut t = mau(1);
    let d = t.dong_sua(0).unwrap().remove(0);
    let r = t.sua_dong_kieu(0, &d, "Trang số 0", &DoiKieu { co: Some(22.0), mau: Some([220, 0, 0]), ..Default::default() }).unwrap();
    assert!(!r.thay_font);
    let t2 = mo_lai(&t);
    let m = t2.dong_sua(0).unwrap().remove(0);
    assert_eq!((m.chu.as_str(), m.kieu.mau, &m.ten_font), ("Trang số 0", [220, 0, 0], &d.ten_font));
    assert!((m.kieu.co - 22.0).abs() < 0.1 && (m.chan - d.chan).abs() < 0.3 && (m.hop[0] - d.hop[0]).abs() < 2.0, "{m:?}");
    assert!(dem_mau(&t2, [60, 70, 300, 110], do_) > 50);
    // Đổi cả chữ lẫn font
    let mut t = mo_lai(&t);
    let d = t.dong_sua(0).unwrap().remove(0);
    t.sua_dong_kieu(0, &d, "Trang số không", &DoiKieu { ho: Some(1), dam: Some(true), ..Default::default() }).unwrap();
    let t = mo_lai(&t);
    let m = t.dong_sua(0).unwrap().remove(0);
    assert_eq!((m.chu.as_str(), m.kieu.ho, m.kieu.dam, m.kieu.mau), ("Trang số không", 1, true, [220, 0, 0]));
    // Đoạn văn: chữ to hơn thì tự xuống dòng lại
    let mut t = pdf().moi();
    trang_trong(&mut t);
    for (n, s) in ["Nguyên liệu được bảo quản ở nơi khô", "ráo, tránh ánh sáng trực tiếp và ẩm."].iter().enumerate() {
        t.them_chu(0, 72.0, 100.0 + 14.0 * n as f32, s, &Kieu::default()).unwrap();
    }
    let d = t.doan_sua(0).unwrap().remove(0);
    assert_eq!(d.dong.len(), 2);
    let c = d.chu();
    t.sua_doan_kieu(0, &d, &c, &DoiKieu { co: Some(16.0), mau: Some([220, 0, 0]), ..Default::default() }).unwrap();
    let ds = mo_lai(&t).dong_sua(0).unwrap();
    assert!(ds.len() > 2 && ds.iter().all(|d| d.kieu.mau == [220, 0, 0] && (d.kieu.co - 16.0).abs() < 0.1), "{ds:?}");
    assert_eq!(ds.iter().map(|d| d.chu.as_str()).collect::<Vec<_>>().join(" "), c);
}

#[test]
fn ve_to_sang_va_tay() {
    let mut t = mau(1);
    let truoc = t.ve_trang(0, 72.0).unwrap();
    let net = |hinh, mau| NetVe { hinh, mau, day: 3.0 };
    let ds = [
        net(Hinh::But(vec![(100.0, 300.0), (140.0, 320.0), (180.0, 300.0)]), [220, 0, 0]),
        net(Hinh::Duong((100.0, 400.0), (300.0, 400.0)), [0, 0, 220]),
        net(Hinh::MuiTen((100.0, 450.0), (300.0, 450.0)), [0, 0, 220]),
        net(Hinh::Khung([100.0, 500.0, 200.0, 560.0]), [0, 150, 0]),
        net(Hinh::Elip([250.0, 500.0, 350.0, 560.0]), [0, 150, 0]),
        net(Hinh::To(vec![[70.0, 88.0, 130.0, 104.0], [110.0, 88.0, 160.0, 104.0]]), [255, 238, 88]),
    ];
    for (k, n) in ds.iter().enumerate() {
        assert!(!n.qua_nho());
        t.them_net(0, n, k as i32 + 1).unwrap();
    }
    let mut t = mo_lai(&t);
    assert_eq!(chu(&t, 0), "Trang số 0", "tô sáng không được làm mất chữ");
    // Chữ dưới mảng tô vẫn đen, chỗ hai ô đè nhau không bị đậm gấp đôi
    assert!(dem_mau(&t, [70, 88, 160, 104], |p| p[0] < 90 && p[2] < 90) > 20);
    assert_eq!(t.ve_trang(0, 72.0).unwrap().get_pixel(120, 102).0, [255, 238, 88]);
    let tai = |t: &TaiLieu, x, y| t.net_tai(0, x, y, 4.0).unwrap();
    assert!(tai(&t, 200.0, 401.0).is_some() && tai(&t, 100.0, 530.0).is_some() && tai(&t, 120.0, 95.0).is_some());
    assert_eq!(tai(&t, 150.0, 530.0), None, "giữa khung rỗng không có nét nào");
    assert_eq!(tai(&t, 300.0, 700.0), None);
    // Hoàn tác theo số, tẩy theo chỗ bấm; tẩy hết thì trang như cũ
    assert!(t.bo_net(0, 1).unwrap() && !t.bo_net(0, 1).unwrap());
    for (x, y) in [(200.0, 400.0), (200.0, 450.0), (100.0, 530.0), (250.0, 530.0), (120.0, 95.0)] {
        let k = tai(&t, x, y).unwrap_or_else(|| panic!("không thấy nét ở {x}, {y}"));
        t.tay_net(0, k).unwrap();
    }
    assert_eq!(mo_lai(&t).ve_trang(0, 72.0).unwrap(), truoc);
}

#[test]
fn ve_tren_trang_xoay_dung_cho() {
    let mut t = mau(1);
    t.xoay_trang(&[0], 1).unwrap();
    t.them_net(0, &NetVe { hinh: Hinh::Duong((400.0, 200.0), (600.0, 200.0)), mau: [220, 0, 0], day: 4.0 }, 1).unwrap();
    let t = mo_lai(&t);
    assert!(dem_mau(&t, [410, 199, 590, 201], |p| p[0] > 200 && p[1] < 60) > 340);
}
