//! Ghép hai cách đọc của một dòng theo luật trong kế hoạch.
use crate::{tesseract::TuT, vietocr::TuV, KetQuaTrang, Tu};
use image::GrayImage;
use qcf_image::{dong::LE, Dong};

/// Khoảng cách sửa.
pub fn khac(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut h: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cheo = h[0];
        h[0] = i;
        for j in 1..=b.len() {
            let v = (cheo + (a[i - 1] != b[j - 1]) as usize).min(h[j] + 1).min(h[j - 1] + 1);
            cheo = h[j];
            h[j] = v;
        }
    }
    h[b.len()]
}

/// Đưa các biến thể dấu câu về một dạng để so và để ghi ra.
pub fn chuan_hoa(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '‘' | '’' | '‛' | '`' | '´' => '\'',
            '“' | '”' | '„' => '"',
            '–' | '—' | '−' | '‐' | '‑' => '-',
            c => c,
        })
        .collect::<String>()
        .replace("''", "\"")
}

pub fn la_ky_hieu(s: &str) -> bool {
    !s.chars().any(char::is_alphanumeric)
}

/// Ký hiệu cả hai engine dễ cùng đọc sai: VietOCR không có ≤ ≥, thường đọc thành < >.
fn de_nham(s: &str) -> bool {
    s.contains(['<', '>', '≤', '≥', '±'])
}

enum Cap {
    Hai(usize, usize),
    T(usize),
    V(usize),
}

fn dong_tu(t: &[(String, (f32, f32))], v: &[(String, (f32, f32))], cao: f32) -> Vec<Cap> {
    let (n, m) = (t.len(), v.len());
    let gia = |i: usize, j: usize| -> f32 {
        let (a, b) = (&t[i], &v[j]);
        let k = khac(&a.0, &b.0) as f32 / a.0.chars().count().max(b.0.chars().count()).max(1) as f32;
        let xa = ((a.1 .0 + a.1 .1) / 2.0 - (b.1 .0 + b.1 .1) / 2.0).abs() / (cao * 6.0);
        k * 1.5 + xa.min(1.0) * 0.6
    };
    let w = m + 1;
    let mut g = vec![0f32; (n + 1) * w];
    for i in 0..=n {
        for j in 0..=m {
            if i + j == 0 {
                continue;
            }
            let mut b = f32::MAX;
            if i > 0 {
                b = b.min(g[(i - 1) * w + j] + 1.0);
            }
            if j > 0 {
                b = b.min(g[i * w + j - 1] + 1.0);
            }
            if i > 0 && j > 0 {
                b = b.min(g[(i - 1) * w + j - 1] + gia(i - 1, j - 1));
            }
            g[i * w + j] = b;
        }
    }
    let (mut i, mut j, mut ra) = (n, m, vec![]);
    while i > 0 || j > 0 {
        let x = g[i * w + j];
        if i > 0 && j > 0 && (x - g[(i - 1) * w + j - 1] - gia(i - 1, j - 1)).abs() < 1e-4 {
            i -= 1;
            j -= 1;
            ra.push(Cap::Hai(i, j));
        } else if i > 0 && (x - g[(i - 1) * w + j] - 1.0).abs() < 1e-4 {
            i -= 1;
            ra.push(Cap::T(i));
        } else {
            j -= 1;
            ra.push(Cap::V(j));
        }
    }
    ra.reverse();
    ra
}

pub fn ghep_dong(so: usize, d: &Dong, te: &[TuT], vi: &[TuV], kq: &mut KetQuaTrang) {
    let (x, y) = ((d.o[0] - LE) as f32, (d.o[1] - LE) as f32);
    let t: Vec<(String, (f32, f32))> = te.iter().map(|w| (chuan_hoa(&w.c), (w.hop[0], w.hop[2]))).collect();
    let v: Vec<(String, (f32, f32))> = vi.iter().map(|w| (chuan_hoa(&w.c), w.x)).collect();
    let cap = dong_tu(&t, &v, d.cao as f32);

    let hop_t = |i: usize| [te[i].hop[0] + x, te[i].hop[1] + y, te[i].hop[2] + x, te[i].hop[3] + y];
    let hop_v = |j: usize| [v[j].1 .0 + x, d.o[1] as f32, v[j].1 .1 + x, d.o[3] as f32];
    let khop = |c: &Cap| matches!(c, Cap::Hai(i, j) if t[*i].0 == v[*j].0);

    // Khe rộng cỡ dấu cách nằm giữa một từ: có thể cả hai engine cùng dính hai từ
    let co_khe = |i: usize| {
        let (a, b) = (te[i].hop[0] as i32 + d.o[0] - LE + 4, te[i].hop[2] as i32 + d.o[0] - LE - 4);
        d.khe.iter().any(|q| q.0 > a && q.1 < b && (q.1 - q.0) * 100 >= d.cao * 30)
    };
    let co_vet = |i: usize| {
        let (a, b) = (te[i].hop[0] as i32 + d.o[0] - LE, te[i].hop[2] as i32 + d.o[0] - LE);
        d.vet.iter().any(|v| v.0 < b && v.1 > a)
    };
    let mut k = 0;
    while k < cap.len() {
        if khop(&cap[k]) {
            let Cap::Hai(i, j) = cap[k] else { unreachable!() };
            kq.tu.push(Tu { c: t[i].0.clone(), hop: hop_t(i), nghi: de_nham(&t[i].0) || co_khe(i) || co_vet(i), dong: so, tin: Some((te[i].tin / 100.0, vi[j].tin)), ..Default::default() });
            k += 1;
            continue;
        }
        // Cả cụm lệch liền nhau
        let mut e = k;
        while e < cap.len() && !khop(&cap[e]) {
            e += 1;
        }
        let ti: Vec<usize> = cap[k..e].iter().filter_map(|c| match c { Cap::Hai(i, _) | Cap::T(i) => Some(*i), _ => None }).collect();
        let vj: Vec<usize> = cap[k..e].iter().filter_map(|c| match c { Cap::Hai(_, j) | Cap::V(j) => Some(*j), _ => None }).collect();
        let nt: String = ti.iter().map(|&i| t[i].0.as_str()).collect();
        let nv: String = vj.iter().map(|&j| v[j].0.as_str()).collect();
        if nt == nv {
            // Chỉ khác chỗ cách chữ: chữ không nghi ngờ, nhưng chỗ cách thì có
            for &i in &ti {
                kq.tu.push(Tu { c: t[i].0.clone(), hop: hop_t(i), nghi: true, dong: so, ..Default::default() });
            }
        } else {
            for c in &cap[k..e] {
                match *c {
                    Cap::Hai(i, j) => {
                        let (a, b) = (&t[i].0, &v[j].0);
                        let c = if la_ky_hieu(a) && la_ky_hieu(b) { a } else { b };
                        kq.tu.push(Tu { c: c.clone(), hop: hop_t(i), nghi: true, dong: so, doc: Some((a.clone(), b.clone())), ..Default::default() });
                    }
                    Cap::T(i) => kq.tu.push(Tu { c: t[i].0.clone(), hop: hop_t(i), nghi: true, dong: so, doc: Some((t[i].0.clone(), String::new())), ..Default::default() }),
                    // Chữ để trống: lượt ba quyết định giữ hay bỏ
                    Cap::V(j) => kq.tu.push(Tu { c: String::new(), hop: hop_v(j), nghi: true, dong: so, doc: Some((String::new(), v[j].0.clone())), ..Default::default() }),
                }
            }
        }
        k = e;
    }
}

/// Ảnh cắt lại quanh một từ cho lượt đọc ba: mép đặt vào khe trống, bỏ phần thừa trên dưới, kéo giãn tương phản.
pub fn cat_tu(d: &Dong, hop: &crate::Hop) -> Option<GrayImage> {
    let (w, h) = (d.anh.width() as i32, d.anh.height() as i32);
    let dx = (d.o[0] - LE) as f32;
    let (mut a, mut b) = ((hop[0] - dx) as i32, (hop[2] - dx) as i32);
    let rong = d.cao * 20 / 100;
    let khe: Vec<(i32, i32)> = d.khe.iter().map(|k| (k.0 - d.o[0] + LE, k.1 - d.o[0] + LE)).filter(|k| k.1 - k.0 >= rong).collect();
    // Chỉ lùi vào trong rất ít để không cắt mất chữ cái, nới ra ngoài thì thoải mái hơn
    let (trong, ngoai) = (d.cao * 12 / 100, d.cao / 2);
    if let Some(k) = khe.iter().filter(|k| k.1 - a <= trong && a - k.1 <= ngoai).min_by_key(|k| (k.1 - a).abs()) {
        a = k.1;
    }
    if let Some(k) = khe.iter().filter(|k| b - k.0 <= trong && k.0 - b <= ngoai).min_by_key(|k| (k.0 - b).abs()) {
        b = k.0;
    }
    let (a, b) = ((a - 5).max(0), (b + 5).min(w));
    if b - a < 6 {
        return None;
    }
    let g = image::imageops::crop_imm(&d.anh, a as u32, 0, (b - a) as u32, h as u32).to_image();
    let mut v: Vec<u8> = g.as_raw().clone();
    v.sort_unstable();
    let (den, trang) = (v[v.len() / 50] as f32, v[v.len() * 7 / 10] as f32);
    if trang - den < 25.0 {
        return None;
    }
    let co_muc = |y: u32| (0..g.width()).any(|x| (g.get_pixel(x, y).0[0] as f32) < (den + trang) / 2.0);
    let y0 = (0..g.height()).find(|&y| co_muc(y))?.saturating_sub(5);
    let y1 = ((0..g.height()).rev().find(|&y| co_muc(y))? + 6).min(g.height());
    let mut r = image::imageops::crop_imm(&g, 0, y0, g.width(), y1 - y0).to_image();
    for p in r.pixels_mut() {
        p.0[0] = (((p.0[0] as f32 - den) / (trang - 12.0 - den)).clamp(0.0, 1.0) * 255.0) as u8;
    }
    Some(r)
}

/// Hai engine đều không đọc được ≤ và ≥, chỉ trả về < và >. Nhìn thẳng vào ảnh: có vạch ngang riêng dưới mũi nhọn thì sửa lại.
pub fn bang_hoac(d: &Dong, w: &Tu) -> Option<String> {
    let dau = w.c.chars().next().filter(|c| matches!(c, '<' | '>'))?;
    let a = cat_tu(d, &w.hop)?;
    if !co_vach_duoi(&a) {
        return None;
    }
    Some(format!("{}{}", if dau == '<' { '≤' } else { '≥' }, &w.c[1..]))
}

/// Ký hiệu đầu tiên trong ảnh có một vạch ngang nằm dưới, trải gần hết bề ngang.
fn co_vach_duoi(a: &GrayImage) -> bool {
    let muc = |x: u32, y: u32| a.get_pixel(x, y).0[0] < 128;
    let cot = |x: u32| (0..a.height()).any(|y| muc(x, y));
    let Some(x0) = (0..a.width()).find(|&x| cot(x)) else { return false };
    let x1 = (x0..a.width()).find(|&x| !cot(x)).unwrap_or(a.width());
    let hang: Vec<u32> = (0..a.height()).map(|y| (x0..x1).filter(|&x| muc(x, y)).count() as u32).collect();
    let (Some(y0), Some(y1)) = (hang.iter().position(|&n| n > 0), hang.iter().rposition(|&n| n > 0)) else { return false };
    let (rong, cao) = (x1 - x0, y1 - y0 + 1);
    // Ký hiệu dính vào chữ kế bên thì không kết luận
    if rong < 6 || rong as usize > cao * 3 / 2 {
        return false;
    }
    let vach = (y0 + cao * 3 / 4..=y1).filter(|&y| hang[y] * 10 >= rong * 8).count();
    vach >= 1 && !(y0..y0 + cao * 5 / 8).any(|y| hang[y] * 10 >= rong * 8)
}

/// Các biến thể ảnh của một từ cho VietOCR đọc lại: thêm lề, và làm nhòe nhẹ để bớt răng cưa.
pub fn bien_the(a: &GrayImage) -> [GrayImage; 2] {
    let mut rong = GrayImage::from_pixel(a.width() + 12, a.height() + 10, image::Luma([255]));
    image::imageops::replace(&mut rong, a, 6, 5);
    [rong, image::imageops::blur(a, 1.0)]
}

/// Các lần đọc VietOCR còn thiếu (tổng cộng bốn) có thể làm đổi kết quả bỏ phiếu hay không.
/// Thử mọi khả năng: trùng một cách đọc đã có, bỏ trống, một chữ mới, một chữ mới có "?" ở giữa.
pub fn can_doc_them(t: [&str; 2], v: &[&str]) -> bool {
    let kha: Vec<&str> = t.iter().chain(v).copied().chain(["", "\u{1}moi", "\u{1}?moi"]).collect();
    let dau = bo_phieu(t, v);
    let mut thu: Vec<Vec<&str>> = vec![v.to_vec()];
    while thu[0].len() < 4 {
        thu = thu.iter().flat_map(|d| kha.iter().map(move |k| d.iter().copied().chain([*k]).collect())).collect();
    }
    thu.iter().any(|v| bo_phieu(t, v) != dau)
}

/// Bỏ phiếu sau lượt ba. `v` gồm lần đọc đầu và các lần đọc lại của VietOCR, `t` tương tự của Tesseract.
/// Trả về None nếu nên bỏ từ.
pub fn bo_phieu(t: [&str; 2], v: &[&str]) -> Option<String> {
    let (t1, v1) = (t[0], v[0]);
    if v1.is_empty() {
        return Some(t1.to_string());
    }
    if t1.is_empty() {
        // Chỉ VietOCR thấy: giữ khi Tesseract cũng thấy ở lượt ba
        return (!t[1].is_empty() && khac(t[1], v1) * 2 <= v1.chars().count()).then(|| v1.to_string());
    }
    if la_ky_hieu(t1) && la_ky_hieu(v1) {
        return Some(t1.to_string());
    }
    // VietOCR không có dấu ≤ nên hay đọc < và ≤ thành số 5: ký hiệu này theo Tesseract
    if t1.contains(['<', '>', '≤', '≥']) {
        return Some(t1.to_string());
    }
    // VietOCR đọc dấu nối nhỏ giữa hai số thành "?": một cách đọc có "?" ở giữa từ thì không đáng tin
    let hoi = |s: &str| s.trim_end_matches(['?', '.', ')', '"']).contains('?');
    if hoi(v1) && !hoi(t1) {
        let co: Vec<&str> = v[1..].iter().copied().filter(|s| !s.is_empty() && !hoi(s)).collect();
        return Some(if co.len() * 2 > v.len() && t1 != t[1] { co[0].into() } else { t1.into() });
    }
    // VietOCR có thêm lần đọc nên phiếu Tesseract nặng hơn một chút, nhưng cả hai phiếu vẫn thua ba phiếu VietOCR
    let mut diem: Vec<(&str, u32)> = vec![];
    for (s, p) in v.iter().map(|s| (*s, 10)).chain(t.iter().map(|s| (*s, 13))) {
        if s.is_empty() {
            continue;
        }
        match diem.iter_mut().find(|d| d.0 == s) {
            Some(d) => d.1 += p,
            None => diem.push((s, p)),
        }
    }
    let cao = diem.iter().map(|d| d.1).max()?;
    let chon = diem.iter().find(|d| d.1 == cao)?.0;
    // Dấu câu cuối từ theo Tesseract khi cả hai lượt đều thấy
    let than = |s: &str| s.trim_end_matches(['.', ',', ':', ';', ')']).to_string();
    if t1 == t[1] && t1.len() > chon.len() && than(t1) == than(chon) {
        return Some(t1.to_string());
    }
    Some(chon.to_string())
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn khoang_cach() {
        assert_eq!(khac("thái", "thai"), 1);
        assert_eq!(khac("", "ab"), 2);
        assert_eq!(chuan_hoa("“a” – b"), "\"a\" - b");
    }

    fn dong() -> Dong {
        Dong { o: [100, 50, 500, 90], anh: image::GrayImage::new(416, 56), cao: 30, khe: vec![], vet: vec![], muc: 1000 }
    }
    fn te(ds: &[(&str, f32)]) -> Vec<TuT> {
        ds.iter().map(|&(c, x)| TuT { c: c.into(), hop: [x, 8.0, x + 40.0, 40.0], tin: 90.0 }).collect()
    }
    fn vi(ds: &[(&str, f32)]) -> Vec<TuV> {
        ds.iter().map(|&(c, x)| TuV { c: c.into(), x: (x, x + 40.0), tin: 0.9 }).collect()
    }
    fn chay(a: &[(&str, f32)], b: &[(&str, f32)]) -> KetQuaTrang {
        let mut k = KetQuaTrang::default();
        ghep_dong(0, &dong(), &te(a), &vi(b), &mut k);
        k
    }

    #[test]
    fn khop_thi_nhan() {
        let k = chay(&[("Số", 10.0), ("lô:", 60.0)], &[("Số", 12.0), ("lô:", 63.0)]);
        assert!(k.tu.iter().all(|t| !t.nghi) && k.tu.len() == 2 && k.canh_bao.is_empty());
    }

    #[test]
    fn lech_thi_lay_vietocr_va_danh_dau() {
        let k = chay(&[("thai", 10.0), ("sản", 60.0)], &[("thái", 12.0), ("sản", 63.0)]);
        assert_eq!((k.tu[0].c.as_str(), k.tu[0].nghi, k.tu[1].nghi), ("thái", true, false));
    }

    #[test]
    fn vietocr_bia_tu_thi_bo_va_canh_bao() {
        let k = chay(&[("Công", 10.0)], &[("Công", 12.0), ("ty", 200.0)]);
        assert_eq!((k.tu.len(), k.tu[1].c.as_str(), k.tu[1].nghi), (2, "", true));
        assert_eq!(bo_phieu(["", ""], &["ty", "ty"]), None);
        assert_eq!(bo_phieu(["", "ty"], &["ty", "ty"]).as_deref(), Some("ty"));
    }

    #[test]
    fn chi_tesseract_thay_thi_giu_va_danh_dau() {
        let k = chay(&[("Công", 10.0), ("ty", 200.0)], &[("Công", 12.0)]);
        assert_eq!((k.tu[1].c.as_str(), k.tu[1].nghi), ("ty", true));
    }

    #[test]
    fn bo_phieu_luot_ba() {
        assert_eq!(bo_phieu(["Giám", "Giám"], &["giám", "Giám"]).as_deref(), Some("Giám"));
        assert_eq!(bo_phieu(["a", "c"], &["b", "b", "d"]).as_deref(), Some("b"));
        assert_eq!(bo_phieu(["a", "a"], &["b", "b", "b"]).as_deref(), Some("b"));
        assert_eq!(bo_phieu(["•", ""], &["-", ""]).as_deref(), Some("•"));
        assert_eq!(bo_phieu(["nhận.", "nhận."], &["nhận", "nhận", "nhận"]).as_deref(), Some("nhận."));
        assert_eq!(bo_phieu(["4-3-13,", "4-3-13,"], &["4?3?13,", "4?3?13,", "4?3?13,", "4?3?13,"]).as_deref(), Some("4-3-13,"));
        assert_eq!(bo_phieu(["<67.2%", "<67.2%"], &["567.2%", "567.2%"]).as_deref(), Some("<67.2%"));
    }

    #[test]
    fn dung_som_khong_doi_ket_qua() {
        // Mọi tổ hợp: đọc dần rồi dừng khi được phép phải ra đúng kết quả của việc đọc đủ bốn lần
        let c = ["", "cần", "cẩn", "cẩn.", "a?b", "≤", "-"];
        let mut dung = 0;
        for n in 0..c.len().pow(6) {
            let l: Vec<&str> = (0..6).scan(n, |n, _| { let k = *n % c.len(); *n /= c.len(); Some(c[k]) }).collect();
            let (t, v) = ([l[0], l[1]], &l[2..]);
            let ket = [1, 2].into_iter().find(|&k| !can_doc_them(t, &v[..k])).inspect(|_| dung += 1).unwrap_or(4);
            assert_eq!(bo_phieu(t, &v[..ket]), bo_phieu(t, v), "{t:?} {v:?} dừng ở {ket}");
        }
        assert!(dung > 0);
    }

    #[test]
    fn nhan_ra_dau_bang_hoac() {
        let ve = |vach: bool| {
            let mut a = GrayImage::from_pixel(40, 40, image::Luma([255]));
            for i in 0..16u32 {
                for d in 0..3 {
                    a.put_pixel(20 - i, 4 + i / 2 + d, image::Luma([0]));
                    a.put_pixel(5 + i, 11 + i / 2 + d, image::Luma([0]));
                    if vach {
                        a.put_pixel(5 + i, 25 + d, image::Luma([0]));
                    }
                }
            }
            a
        };
        assert!(co_vach_duoi(&ve(true)) && !co_vach_duoi(&ve(false)));
    }

    #[test]
    fn dau_nho_hon_luon_danh_dau() {
        assert!(chay(&[("<", 10.0)], &[("<", 12.0)]).tu[0].nghi);
    }
}
