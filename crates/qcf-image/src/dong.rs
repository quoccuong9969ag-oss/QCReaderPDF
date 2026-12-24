//! Tìm thành phần liên thông và ghép thành dòng chữ.
use crate::{NhiPhan, TrangSach, O};
use image::{GrayImage, Luma};

#[derive(Clone, Debug)]
pub struct ThanhPhan {
    pub o: O,
    /// Số điểm mực.
    pub dt: i32,
    pub nhan: u32,
}

/// Thành phần liên thông 8 hướng, kèm ảnh nhãn.
pub fn gan_nhan(b: &NhiPhan) -> (Vec<u32>, Vec<ThanhPhan>) {
    let mut nhan = vec![0u32; b.w * b.h];
    let mut cha: Vec<u32> = vec![0];
    fn goc(cha: &mut [u32], mut a: u32) -> u32 {
        while cha[a as usize] != a {
            cha[a as usize] = cha[cha[a as usize] as usize];
            a = cha[a as usize];
        }
        a
    }
    for y in 0..b.h {
        for x in 0..b.w {
            let i = y * b.w + x;
            if b.d[i] == 0 {
                continue;
            }
            let mut m = 0;
            let ke = [
                (x > 0).then(|| nhan[i - 1]),
                (y > 0 && x > 0).then(|| nhan[i - b.w - 1]),
                (y > 0).then(|| nhan[i - b.w]),
                (y > 0 && x + 1 < b.w).then(|| nhan[i - b.w + 1]),
            ];
            for k in ke.into_iter().flatten().filter(|&k| k > 0) {
                let k = goc(&mut cha, k);
                if m == 0 {
                    m = k;
                } else if m != k {
                    let (a, c) = (m.min(k), m.max(k));
                    cha[c as usize] = a;
                    m = a;
                }
            }
            if m == 0 {
                m = cha.len() as u32;
                cha.push(m);
            }
            nhan[i] = m;
        }
    }
    let mut so = vec![0u32; cha.len()];
    let mut tp: Vec<ThanhPhan> = vec![];
    for y in 0..b.h {
        for x in 0..b.w {
            let i = y * b.w + x;
            if nhan[i] == 0 {
                continue;
            }
            let g = goc(&mut cha, nhan[i]) as usize;
            if so[g] == 0 {
                tp.push(ThanhPhan { o: [x as i32, y as i32, x as i32 + 1, y as i32 + 1], dt: 0, nhan: tp.len() as u32 + 1 });
                so[g] = tp.len() as u32;
            }
            nhan[i] = so[g];
            let t = &mut tp[so[g] as usize - 1];
            t.dt += 1;
            t.o = [t.o[0].min(x as i32), t.o[1], t.o[2].max(x as i32 + 1), y as i32 + 1];
        }
    }
    (nhan, tp)
}

pub fn thanh_phan(b: &NhiPhan) -> Vec<ThanhPhan> {
    gan_nhan(b).1
}

/// Một dòng chữ (hoặc một mảnh dòng, nếu có khoảng trống lớn hay đường kẻ chen giữa).
pub struct Dong {
    pub o: O,
    /// Ảnh xám đã xóa mực của dòng khác, có lề `LE`.
    pub anh: GrayImage,
    /// Cao thân chữ ước lượng, điểm ảnh.
    pub cao: i32,
    /// Mép phải và mép trái của các khe giữa hai cụm mực, theo tọa độ trang.
    pub khe: Vec<(i32, i32)>,
    /// Khoảng ngang có mực bị cắt rời khỏi dòng khác hoặc nằm dưới con dấu: từ ở đó luôn phải soát.
    pub vet: Vec<(i32, i32)>,
    /// Số điểm mực, dùng khi quyết định cảnh báo.
    pub muc: i32,
}
pub const LE: i32 = 8;

fn trung_vi(v: &mut [i32]) -> i32 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[v.len() / 2]
}

fn cao(o: &O) -> i32 {
    o[3] - o[1]
}
fn rong(o: &O) -> i32 {
    o[2] - o[0]
}

/// Chữ ở hai dòng dính nhau (đuôi "y" chạm dấu "ế"): cắt ở hàng ít mực nhất.
/// Chỉ cắt khi hai bên có chữ nằm riêng ở nửa trên và nửa dưới.
fn tach_chu_dinh(muc: &mut NhiPhan, nhan: &[u32], tp: &[ThanhPhan], hm: i32) -> Vec<O> {
    let mut vet = vec![];
    for t in tp {
        let (c, r) = (cao(&t.o), rong(&t.o));
        if c * 10 < hm * 20 || c > hm * 5 || r > hm * 8 || r < 8 {
            continue;
        }
        let giua = (t.o[1] + t.o[3]) / 2;
        let gan: Vec<&O> = tp
            .iter()
            .map(|x| &x.o)
            .filter(|o| cao(o) * 100 >= hm * 55 && cao(o) * 10 < c * 8 && o[0] < t.o[2] + hm * 3 && o[2] > t.o[0] - hm * 3 && o[1] < t.o[3] && o[3] > t.o[1])
            .collect();
        let tren = gan.iter().any(|o| o[3] <= giua + c / 8);
        let duoi = gan.iter().any(|o| o[1] >= giua - c / 8);
        if !tren || !duoi {
            continue;
        }
        let dem = |y: i32| (t.o[0]..t.o[2]).filter(|&x| nhan[y as usize * muc.w + x as usize] == t.nhan).count();
        // Chỗ nối thường ở ngay dưới đuôi chữ dòng trên, phía trên dấu của dòng dưới
        let hang: Vec<(i32, usize)> = (t.o[1] + c * 3 / 10..t.o[1] + c * 7 / 10).map(|y| (y, dem(y))).collect();
        let it = hang.iter().map(|h| h.1).min().unwrap();
        let y = hang.iter().find(|h| h.1 <= it + 3).unwrap().0;
        for x in t.o[0]..t.o[2] {
            let i = y as usize * muc.w + x as usize;
            if nhan[i] == t.nhan {
                muc.d[i] = 0;
            }
        }
        vet.push(t.o);
    }
    vet
}

/// Con dấu trên bản scan đen trắng: nét nhạt hơn chữ nhưng dính vào chữ.
/// Trong mảng dính lớn có nét nhạt, chỉ giữ phần đậm như chữ. Trả về các vùng đã tách.
pub fn tach_nen_dau(xam: &mut GrayImage, muc: &mut NhiPhan) -> Vec<O> {
    let (nhan, tp) = gan_nhan(muc);
    let hm = cao_chuan(&tp);
    let w = muc.w;
    let muc_xam = |t: &ThanhPhan, xam: &GrayImage| {
        let mut v = vec![];
        for y in t.o[1]..t.o[3] {
            for x in t.o[0]..t.o[2] {
                let i = y as usize * w + x as usize;
                if nhan[i] == t.nhan {
                    v.push(xam.as_raw()[i] as i32);
                }
            }
        }
        trung_vi(&mut v)
    };
    let mut chu: Vec<i32> = tp.iter().filter(|t| (hm * 7 / 10..hm * 2).contains(&cao(&t.o)) && t.dt > 60).step_by(3).map(|t| muc_xam(t, xam)).collect();
    let dam = trung_vi(&mut chu);
    let mut vung = vec![];
    for t in tp.iter().filter(|t| cao(&t.o) * 10 > hm * 35 && rong(&t.o) * 10 > hm * 35) {
        let m = muc_xam(t, xam);
        if m < dam + 45 {
            continue;
        }
        let nguong = (dam + m) / 2;
        for y in t.o[1]..t.o[3] {
            for x in t.o[0]..t.o[2] {
                let i = y as usize * w + x as usize;
                if nhan[i] == t.nhan && xam.as_raw()[i] as i32 > nguong {
                    muc.d[i] = 0;
                    xam.as_mut()[i] = 255;
                }
            }
        }
        vung.push(t.o);
    }
    vung
}

fn cao_chuan(tp: &[ThanhPhan]) -> i32 {
    let mut cs: Vec<i32> = tp.iter().filter(|c| cao(&c.o) >= 14 && cao(&c.o) <= 110 && rong(&c.o) >= 4 && rong(&c.o) < 200 && c.dt > 60).map(|c| cao(&c.o)).collect();
    trung_vi(&mut cs).max(18)
}

pub fn cat_dong(t: &TrangSach) -> Vec<Dong> {
    let mut muc = t.muc.clone();
    let (mut nhan, mut tp) = gan_nhan(&muc);
    let vet_cat = tach_chu_dinh(&mut muc, &nhan, &tp, cao_chuan(&tp));
    if !vet_cat.is_empty() {
        (nhan, tp) = gan_nhan(&muc);
    }
    // Mẩu đường kẻ còn sót: mảnh, song song và nằm sát đường kẻ
    let sot_ke = |o: &O| {
        let (c, r) = (cao(o), rong(o));
        (c <= 14 && r >= c * 2 && t.ke_ngang.iter().any(|k| (k.0 - (o[1] + o[3]) / 2).abs() <= 14 && o[0] < k.2 + 60 && o[2] > k.1 - 60))
            || (r <= 14 && c >= r * 2 && t.ke_dung.iter().any(|k| (k.0 - (o[0] + o[2]) / 2).abs() <= 12 && o[1] < k.2 + 60 && o[3] > k.1 - 60))
    };
    let hm = cao_chuan(&tp);
    let bo: Vec<bool> = tp.iter().map(|x| sot_ke(&x.o)).collect();

    // Chữ chính: đủ cao để định dòng
    let chinh: Vec<usize> = (0..tp.len())
        .filter(|&i| {
            let o = &tp[i].o;
            let (c, r) = (cao(o), rong(o));
            !bo[i] && c * 100 >= hm * 55 && c <= (hm * 4).max(120) && r <= hm * 14 && tp[i].dt >= 40 && !(c > hm * 3 && r < 8)
        })
        .collect();
    // Dấu mũ kèm dấu thanh (ề, ố) có khi cao gần bằng thân chữ: nằm sát trên một chữ khác thì không phải chữ chính
    let mut theo_x = chinh.clone();
    theo_x.sort_by_key(|&i| tp[i].o[0]);
    let chinh: Vec<usize> = chinh
        .into_iter()
        .filter(|&i| {
            let a = tp[i].o;
            cao(&a) * 100 >= hm * 120
                || !theo_x.iter().take_while(|&&j| tp[j].o[0] < a[2]).any(|&j| {
                    let b = tp[j].o;
                    let chong = a[2].min(b[2]) - a[0].max(b[0]);
                    j != i && cao(&b) * 10 >= cao(&a) * 8 && chong * 10 >= rong(&a) * 6 && b[1] >= a[3] - 4 && b[1] - a[3] <= hm * 28 / 100
                })
        })
        .collect();
    let mut thu_tu = chinh.clone();
    thu_tu.sort_by_key(|&i| tp[i].o[0]);

    // Đường kẻ đứng chặn giữa hai chữ
    let bi_chan = |a: &O, b: &O| {
        let (x0, x1) = (a[2].min(b[2]) - 3, b[0].max(a[0]) + 3);
        let y = (a[1].max(b[1]) + a[3].min(b[3])) / 2;
        t.ke_dung.iter().any(|k| k.0 >= x0 && k.0 <= x1 && k.1 <= y && k.2 >= y)
    };
    // Nối mỗi chữ với chữ gần nhất bên phải cùng hàng
    let mut cha: Vec<usize> = (0..tp.len()).collect();
    fn goc(cha: &mut [usize], mut a: usize) -> usize {
        while cha[a] != a {
            cha[a] = cha[cha[a]];
            a = cha[a];
        }
        a
    }
    for (k, &i) in thu_tu.iter().enumerate() {
        let a = tp[i].o;
        let mut noi = 0;
        for &j in &thu_tu[k + 1..] {
            let b = tp[j].o;
            let c = cao(&a).max(cao(&b)).min(hm * 2).max(hm);
            if b[0] - a[2] > c * 17 / 10 {
                if b[0] - a[0] > c * 40 {
                    break;
                }
                continue;
            }
            let chong = a[3].min(b[3]) - a[1].max(b[1]);
            let nho = cao(&a).min(cao(&b));
            if chong * 100 < nho * 55 || cao(&a).max(cao(&b)) > nho * 3 || bi_chan(&a, &b) {
                continue;
            }
            let (ga, gb) = (goc(&mut cha, i), goc(&mut cha, j));
            cha[gb] = ga;
            noi += 1;
            if noi >= 3 {
                break;
            }
        }
    }
    let mut cum: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for &i in &thu_tu {
        cum.entry(goc(&mut cha, i)).or_default().push(i);
    }
    let mut dong_cua = vec![usize::MAX; tp.len()];
    let mut nhom: Vec<Vec<usize>> = vec![];
    let mut le_loi = vec![];
    for ds in cum.into_values() {
        // Cụm chỉ có một hai mảnh thấp (dấu phẩy, dấu mũ) chưa chắc là dòng riêng: thử gắn vào chữ gần nhất trước
        if ds.len() <= 2 && ds.iter().all(|&i| cao(&tp[i].o) * 100 < hm * 98) {
            le_loi.extend(ds);
            continue;
        }
        for &i in &ds {
            dong_cua[i] = nhom.len();
        }
        nhom.push(ds);
    }
    let chinh: Vec<usize> = chinh.into_iter().filter(|&i| dong_cua[i] != usize::MAX).collect();

    // Mảnh nhỏ (dấu thanh, chấm, phẩy, gạch): gắn vào mảnh gần nhất đã có dòng, gần trước xa sau.
    // Nhờ vậy dấu ngã trên "ẫ" gắn qua dấu mũ thay vì nhầm sang dòng trên.
    let mut con_lai = vec![];
    let mut cho: Vec<usize> = vec![];
    for i in 0..tp.len() {
        if dong_cua[i] != usize::MAX || tp[i].dt < 6 || bo[i] {
            continue;
        }
        if cao(&tp[i].o) > hm * 4 || rong(&tp[i].o) > hm * 14 {
            con_lai.push(i);
        } else {
            cho.push(i);
        }
    }
    // Chỉ mục theo cột để không phải so mọi cặp
    const COT: i32 = 64;
    let so_cot = t.muc.w as i32 / COT + 1;
    let mut cot: Vec<Vec<usize>> = vec![vec![]; so_cot as usize];
    let them = |cot: &mut Vec<Vec<usize>>, i: usize| {
        for c in tp[i].o[0] / COT..=(tp[i].o[2] / COT).min(so_cot - 1) {
            cot[c as usize].push(i);
        }
    };
    chinh.iter().for_each(|&i| them(&mut cot, i));
    let mut la_chinh: std::collections::HashSet<usize> = chinh.iter().copied().collect();
    let khoang_cach = |la_chinh: &std::collections::HashSet<usize>, i: usize, j: usize| -> Option<i32> {
        let (o, b) = (tp[i].o, tp[j].o);
        let dx = (b[0] - o[2]).max(o[0] - b[2]).max(0);
        let dy = (b[1] - o[3]).max(o[1] - b[3]).max(0);
        let c = cao(&b).min(hm * 2).max(hm);
        let (tx, ty) = if la_chinh.contains(&j) { (c * 12 / 10, c * 45 / 100) } else { (0, hm * 30 / 100) };
        if dx > tx || dy > ty {
            return None;
        }
        if dx > 0 && (if b[0] < o[0] { bi_chan(&b, &o) } else { bi_chan(&o, &b) }) {
            return None;
        }
        // Chấm lẻ xa chữ thường là bụi giấy
        if dx > hm * 6 / 10 && rong(&o) < hm / 3 && cao(&o) < hm / 3 {
            return None;
        }
        // Dưới thân chữ chỉ có dấu nặng (chấm tròn, nằm giữa); mảnh khác thường là dấu của dòng sau
        let (r, c) = (rong(&o), cao(&o));
        let nang = r * 100 <= hm * 40 && c * 100 <= hm * 40 && tp[i].dt * 100 >= r * c * 66 && r * 10 >= c * 7 && c * 10 >= r * 7
            && (o[0] + o[2] - b[0] - b[2]).abs() * 50 <= rong(&b) * 30;
        let phat = if o[1] >= b[3] - 2 && !nang { hm * 6 / 10 } else { 0 };
        Some(dx + dy * 2 + phat)
    };
    // Vòng đầu gắn vào các dòng đã rõ. Vòng sau gắn vào các dòng ngắn chỉ có chữ thấp ("xứ."), vốn chỉ lộ ra sau vòng đầu.
    for vong in 0..2 {
        for muc_xa in [15, 30, 50, 80, 120, 300] {
            for _ in 0..4 {
                let mut gan = vec![];
                for &i in &cho {
                    let o = tp[i].o;
                    let (a, b) = (((o[0] - hm * 24 / 10) / COT).max(0), ((o[2] + hm * 24 / 10) / COT).min(so_cot - 1));
                    let j = (a..=b).flat_map(|c| cot[c as usize].iter().copied()).filter_map(|j| Some((khoang_cach(&la_chinh, i, j)?, j))).min();
                    if let Some((_, j)) = j.filter(|k| k.0 * 100 <= hm * muc_xa) {
                        gan.push((i, j));
                    }
                }
                if gan.is_empty() {
                    break;
                }
                for &(i, j) in &gan {
                    dong_cua[i] = dong_cua[j];
                    nhom[dong_cua[j]].push(i);
                    them(&mut cot, i);
                }
                cho.retain(|&i| dong_cua[i] == usize::MAX);
            }
        }
        // Dấu ở chân dòng đứng sau dấu khác ("...", "\"."): không gần chữ nào nhưng nối tiếp nhau trên chân chữ
        cho.sort_by_key(|&i| tp[i].o[0]);
        cho.retain(|&i| {
            let o = tp[i].o;
            let (r, c) = (rong(&o), cao(&o));
            if r * 100 > hm * 40 || c * 100 > hm * 50 || r * 100 < hm * 7 || c * 100 < hm * 7 || tp[i].dt < 9 {
                return true;
            }
            let quanh: Vec<usize> = (((o[0] - hm * 8) / COT).max(0)..=((o[2] + hm * 8) / COT).min(so_cot - 1)).flat_map(|c| cot[c as usize].iter().copied()).collect();
            let j = quanh
                .iter()
                .copied()
                .filter(|&j| {
                    let b = tp[j].o;
                    // Dấu đứng sau, hoặc đứng đầu dòng ngay trước chữ
                    let dx = (o[0] - b[2]).max(b[0] - o[2]);
                    if dx < -2 || dx * 100 > hm * 55 || b[1] > o[3] + hm * 12 / 10 || o[1] - b[3] > hm * 12 / 10 || (if b[0] < o[0] { bi_chan(&b, &o) } else { bi_chan(&o, &b) }) {
                        return false;
                    }
                    let mut chan: Vec<i32> = quanh.iter().filter(|&&k| dong_cua[k] == dong_cua[j] && la_chinh.contains(&k)).map(|&k| tp[k].o[3]).collect();
                    let y = trung_vi(&mut chan);
                    let g = (o[1] + o[3]) / 2;
                    // Dấu ngoặc kép đứng sau dấu chấm thì nằm cao, chỉ nối qua một dấu khác
                    let cao = !la_chinh.contains(&j) && g > y - hm * 160 / 100 && g < y - hm * 60 / 100;
                    !chan.is_empty() && (cao || g > y - hm * 25 / 100 && g < y + hm * 20 / 100)
                })
                .min_by_key(|&j| (o[0] - tp[j].o[2]).abs().min((tp[j].o[0] - o[2]).abs()));
            let Some(j) = j else { return true };
            dong_cua[i] = dong_cua[j];
            nhom[dong_cua[j]].push(i);
            them(&mut cot, i);
            false
        });
        if vong == 1 {
            break;
        }
        // Mảnh thấp không gắn được vào đâu: các mảnh từng nối nhau thành một dòng riêng
        let mut rieng: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for &i in le_loi.iter().filter(|&&i| dong_cua[i] == usize::MAX) {
            rieng.entry(goc(&mut cha, i)).or_default().push(i);
        }
        cho.retain(|i| !le_loi.contains(i));
        for ds in rieng.into_values() {
            for &i in &ds {
                dong_cua[i] = nhom.len();
                la_chinh.insert(i);
                them(&mut cot, i);
            }
            nhom.push(ds);
        }
    }
    con_lai.extend(cho);
    // Gạch ngang đứng một mình trong ô vẫn là nội dung
    for i in con_lai {
        let o = tp[i].o;
        if rong(&o) * 100 >= hm * 30 && cao(&o) >= 3 && tp[i].dt >= 30 && cao(&o) <= hm * 6 {
            dong_cua[i] = nhom.len();
            nhom.push(vec![i]);
        }
    }

    let (w, h) = (t.muc.w as i32, t.muc.h as i32);
    let mut ra = vec![];
    for (n, ds) in nhom.iter().enumerate() {
        let mut o = [i32::MAX, i32::MAX, 0, 0];
        for &i in ds {
            let b = tp[i].o;
            o = [o[0].min(b[0]), o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])];
        }
        let muc: i32 = ds.iter().map(|&i| tp[i].dt).sum();
        let mut hs: Vec<i32> = ds.iter().map(|&i| cao(&tp[i].o)).filter(|&c| c * 100 >= hm * 55).collect();
        let c = if hs.is_empty() { hm } else { trung_vi(&mut hs) };
        if muc < 30 {
            continue;
        }
        // Khe giữa các cụm mực theo chiều ngang
        let mut khoang: Vec<(i32, i32)> = ds.iter().map(|&i| (tp[i].o[0], tp[i].o[2])).collect();
        khoang.sort_unstable();
        let mut khe = vec![];
        let mut phai = khoang[0].1;
        for &(a, b) in &khoang[1..] {
            if a > phai {
                khe.push((phai, a));
            }
            phai = phai.max(b);
        }
        // Cắt ảnh, thay mực của dòng khác bằng nền
        let (aw, ah) = ((o[2] - o[0] + 2 * LE) as u32, (o[3] - o[1] + 2 * LE) as u32);
        let nen = nen_cuc_bo(t, &o);
        let mut anh = GrayImage::from_pixel(aw, ah, Luma([nen]));
        for y in 0..ah as i32 {
            for x in 0..aw as i32 {
                let (px, py) = (o[0] - LE + x, o[1] - LE + y);
                if px < 0 || py < 0 || px >= w || py >= h {
                    continue;
                }
                let khac = |qx: i32, qy: i32| {
                    if qx < 0 || qy < 0 || qx >= w || qy >= h {
                        return (false, false);
                    }
                    let l = nhan[(qy * w + qx) as usize];
                    if l == 0 { (false, false) } else { let d = dong_cua[l as usize - 1] == n; (d, !d) }
                };
                let (mut minh, mut la) = khac(px, py);
                if !minh && !la {
                    // Viền mờ thuộc về mực kề bên
                    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-2, 0), (2, 0), (0, -2), (0, 2)] {
                        let (m, k) = khac(px + dx, py + dy);
                        minh |= m;
                        la |= k;
                    }
                }
                if minh || !la {
                    anh.put_pixel(x as u32, y as u32, *t.xam.get_pixel(px as u32, py as u32));
                }
            }
        }
        let vet = vet_cat
            .iter()
            .chain(&t.vung_do)
            .filter(|v| v[0] < o[2] && v[2] > o[0] && v[1] < o[3] && v[3] > o[1])
            .map(|v| (v[0], v[2]))
            .collect();
        ra.push(Dong { o, anh, cao: c, khe, vet, muc });
    }
    // Từ trên xuống, trái sang phải
    ra.sort_by_key(|d| (d.o[1] + d.o[3], d.o[0]));
    ra
}

fn nen_cuc_bo(t: &TrangSach, o: &O) -> u8 {
    let mut v = vec![];
    for y in (o[1]..o[3]).step_by(5) {
        for x in (o[0]..o[2]).step_by(7) {
            if t.muc.d[y as usize * t.muc.w + x as usize] == 0 {
                v.push(t.xam.get_pixel(x as u32, y as u32).0[0] as i32);
            }
        }
    }
    if v.is_empty() { 255 } else { trung_vi(&mut v) as u8 }
}
