//! Cổng tự kiểm giai đoạn 7: đúng số hàng, số cột; giữ nguyên dấu thập phân.
use calamine::{open_workbook_auto, Data, Reader};
use qcf_export::{bo_cuc, ghi_txt, ghi_word, ghi_xlsx, Khoi};
use qcf_image::{Bang, OBang};
use qcf_ocr::{KetQuaTrang, Tu};
use std::path::{Path, PathBuf};

fn tam(ten: &str) -> PathBuf {
    std::env::temp_dir().join(format!("qcf xuất {} {ten}", std::process::id()))
}

fn mau() -> KetQuaTrang {
    let bang = Bang {
        hang: 3,
        cot: 3,
        hop: [50.0, 100.0, 350.0, 190.0],
        o: vec![
            OBang { h0: 0, h1: 1, c0: 0, c1: 3, hop: [50.0, 100.0, 350.0, 130.0] },
            OBang { h0: 1, h1: 3, c0: 0, c1: 1, hop: [50.0, 130.0, 150.0, 190.0] },
            OBang { h0: 1, h1: 2, c0: 1, c1: 2, hop: [150.0, 130.0, 250.0, 160.0] },
            OBang { h0: 1, h1: 2, c0: 2, c1: 3, hop: [250.0, 130.0, 350.0, 160.0] },
            OBang { h0: 2, h1: 3, c0: 1, c1: 2, hop: [150.0, 160.0, 250.0, 190.0] },
            OBang { h0: 2, h1: 3, c0: 2, c1: 3, hop: [250.0, 160.0, 350.0, 190.0] },
        ],
    };
    let ds = [
        ("Kết", 50.0, 50.0, 0), ("luận", 80.0, 50.0, 0), ("Tiêu", 60.0, 105.0, 1), ("chuẩn", 90.0, 105.0, 1), ("Độ ẩm", 60.0, 150.0, 2),
        ("0,9", 160.0, 135.0, 3), ("0.90", 260.0, 135.0, 4), ("08/07/2026", 160.0, 165.0, 5), ("00123", 260.0, 165.0, 6), ("Đạt", 50.0, 210.0, 7),
    ];
    let mut k = KetQuaTrang { bang: vec![bang], ..Default::default() };
    k.tu = ds.iter().map(|&(c, x, y, dong)| Tu { c: c.into(), hop: [x, y, x + 25.0, y + 12.0], dong, nghi: c == "0.90", ..Default::default() }).collect();
    k.gan_o();
    k
}

#[test]
fn ba_dinh_dang_giu_dung_bang_va_dau_thap_phan() {
    let t = vec![bo_cuc(&mau())];
    let (x, w, c) = (tam("a.xlsx"), tam("a.docx"), tam("a.txt"));
    ghi_txt(&c, &t).unwrap();
    ghi_xlsx(&x, &t).unwrap();
    ghi_word(&w, &t).unwrap();
    let s = std::fs::read_to_string(&c).unwrap();
    assert_eq!(s, "\u{feff}Kết luận\r\nTiêu chuẩn\r\nĐộ ẩm\t0,9\t0.90\r\n\t08/07/2026\t00123\r\nĐạt\r\n");
    let mut b = open_workbook_auto(&x).unwrap();
    let r = b.worksheet_range("Trang 1").unwrap();
    for (o, v) in [((2, 1), "0,9"), ((2, 2), "0.90"), ((3, 1), "08/07/2026"), ((3, 2), "00123")] {
        assert_eq!(r.get_value(o), Some(&Data::String(v.into())), "{o:?}");
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(&w).unwrap()).unwrap();
    let mut d = String::new();
    std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut d).unwrap();
    assert_eq!((d.matches("<w:tr>").count() + d.matches("<w:tr ").count(), d.matches("w:gridSpan").count()), (3, 1), "{d}");
    assert!(d.contains("0,9<") && d.contains("0.90<") && d.contains("highlight"));
    if let Some(g) = std::env::var_os("QCF_GHI") {
        for p in [&x, &w, &c] {
            std::fs::copy(p, Path::new(&g).join(p.extension().unwrap()).with_extension(p.extension().unwrap())).unwrap();
        }
    }
    for p in [x, w, c] {
        std::fs::remove_file(p).unwrap();
    }
}

#[test]
fn bang_khong_ke_va_doan_van() {
    let mut k = KetQuaTrang::default();
    let mut dong = 0;
    let mut them = |k: &mut KetQuaTrang, y: f32, ds: &[(&str, f32, f32)]| {
        for &(c, a, b) in ds {
            k.tu.push(Tu { c: c.into(), hop: [a, y, b, y + 10.0], dong, ..Default::default() });
            dong += 1;
        }
    };
    them(&mut k, 10.0, &[("Dòng một dài tới lề phải", 50.0, 500.0)]);
    them(&mut k, 24.0, &[("nối tiếp", 50.0, 120.0)]);
    them(&mut k, 38.0, &[("Đoạn mới", 50.0, 120.0)]);
    for (i, y) in [80.0, 94.0, 108.0, 122.0].iter().enumerate() {
        them(&mut k, *y, &[("Chỉ tiêu", 50.0, 100.0 + i as f32 * 10.0), ("4.5", 200.0, 220.0), ("Đạt", 300.0, 330.0)]);
    }
    let b = bo_cuc(&k);
    let Khoi::Doan(d) = &b[0] else { panic!() };
    assert_eq!(d.dong.len(), 2);
    let Khoi::Bang(t) = &b[2] else { panic!("{b:?}") };
    assert_eq!((b.len(), t.hang, t.cot, t.co_ke), (3, 4, 3, false));
}

/// 50 trang có bảng trong bộ mẫu tổng hợp, gồm trang mờ, nghiêng, 150 dpi. Bỏ qua khi chưa sinh mẫu.
#[test]
fn dung_so_hang_so_cot_tren_bang_mau() {
    #[derive(serde::Deserialize)]
    struct Mau {
        dpi: f32,
        bang: Option<(usize, usize)>,
    }
    let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mau_tong_hop");
    let ds: Vec<(PathBuf, Mau)> = (0..200)
        .map(|i| goc.join(format!("t{i:03}.json")))
        .filter(|p| p.exists())
        .map(|p| (p.with_extension("png"), serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap()))
        .filter(|(_, m): &(_, Mau)| m.bang.is_some())
        .collect();
    let sai: Vec<String> = std::thread::scope(|s| {
        let v: Vec<_> = ds
            .chunks(ds.len().div_ceil(4).max(1))
            .map(|n| {
                s.spawn(move || {
                    n.iter()
                        .filter_map(|(p, m)| {
                            let b = qcf_image::lam_sach(&image::open(p).unwrap().to_rgb8(), m.dpi).bang();
                            let (h, c) = m.bang.unwrap();
                            let dung = b.len() == 1 && (b[0].hang, b[0].cot, b[0].o.len()) == (h, c, h * c);
                            (!dung).then(|| format!("{}: chuẩn {h}x{c}, được {:?}", p.file_name().unwrap().to_string_lossy(), b.iter().map(|b| (b.hang, b.cot, b.o.len())).collect::<Vec<_>>()))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        v.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(sai.is_empty(), "{} trang có bảng, sai {}:\n{}", ds.len(), sai.len(), sai.join("\n"));
    println!("{} bảng đúng", ds.len());
}
