//! Bố cục không được làm rơi từ nào. Chạy trên kết quả OCR thật nếu đặt QCF_KQ là thư mục chứa file .json.
use qcf_export::{bo_cuc, Khoi};
use qcf_ocr::{KetQuaTrang, Tu};

fn dem(k: &KetQuaTrang) -> (usize, usize) {
    let ra = bo_cuc(k)
        .iter()
        .map(|b| match b {
            Khoi::Doan(d) => d.dong.iter().flatten().flatten().count(),
            Khoi::Bang(b) => {
                // Hai ô không được chiếm cùng một chỗ
                let mut cho = std::collections::HashSet::new();
                for o in &b.o {
                    for h in o.h0..o.h1 {
                        for c in o.c0..o.c1 {
                            assert!(h < b.hang && c < b.cot && cho.insert((h, c)), "ô đè nhau tại {h},{c}");
                        }
                    }
                }
                b.o.iter().flat_map(|o| &o.dong).flatten().count()
            }
        })
        .sum();
    (k.tu.iter().filter(|w| !w.c.trim().is_empty()).count(), ra)
}

#[test]
fn khong_roi_tu_nao() {
    let mut k = KetQuaTrang::default();
    // Tiêu đề rộng trùm lên hai cột của các hàng dưới
    for (n, (c, x0, y, x1)) in [("CERTIFICATE", 50.0, 10.0, 250.0), ("Spec", 400.0, 10.0, 450.0), ("Delivery", 50.0, 30.0, 110.0), ("80000001", 150.0, 30.0, 220.0), ("Material:", 50.0, 44.0, 110.0), ("10000001", 150.0, 44.0, 220.0), ("Examplex", 260.0, 44.0, 320.0), ("Lot", 50.0, 58.0, 80.0), ("L101", 150.0, 58.0, 220.0)].into_iter().enumerate() {
        k.tu.push(Tu { c: c.into(), hop: [x0, y, x1, y + 10.0], dong: n, ..Default::default() });
    }
    let (a, b) = dem(&k);
    assert_eq!(a, b);
    if let Some(d) = std::env::var_os("QCF_KQ") {
        let mut n = 0;
        for p in std::fs::read_dir(d).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|e| e == "json")) {
            let (a, b) = dem(&serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap());
            assert_eq!(a, b, "{}", p.display());
            n += 1;
        }
        println!("{n} trang");
    }
}
