//! Cổng tự kiểm của giai đoạn 4, 5, 6 phần PDF.
use image::{Rgb, RgbImage};
use qcf_pdf::{sua::Kieu, LopChu, Pdf, TaiLieu, TuPdf};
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
    t.dat_lop_chu(0, &tu).unwrap();
    t.dat_lop_chu(0, &tu).unwrap(); // ghi lần hai phải thay, không cộng thêm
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
    t.dat_lop_chu(0, &[TuPdf { c: "MẬT".into(), hop: [50.0, 50.0, 90.0, 64.0] }, TuPdf { c: "còn".into(), hop: [50.0, 80.0, 90.0, 94.0] }]).unwrap();
    t.che_vung(0, [45.0, 45.0, 95.0, 68.0], [255, 255, 255]).unwrap();
    let t = mo_lai(&t);
    assert_eq!(chu(&t, 0), "còn");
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
