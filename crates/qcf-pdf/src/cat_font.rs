//! Rút gọn font TrueType lấy từ Windows trước khi nhúng: chỉ giữ hình của chữ Latinh, tiếng Việt và các dấu hay dùng.
//! File PDF chỉ nặng thêm vài chục KB thay vì cả MB. Số thứ tự hình không đổi nên không phải sửa chữ ghép.
use crate::sua::trong_bo_chu;
use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashSet};

/// Font đã rút gọn và các chữ nó viết được.
pub struct FontGon {
    pub d: Vec<u8>,
    pub chu: HashSet<char>,
}

fn u16_o(d: &[u8], i: usize) -> Result<u16> {
    Ok(u16::from_be_bytes(d.get(i..i + 2).context("Font hỏng")?.try_into()?))
}
fn u32_o(d: &[u8], i: usize) -> Result<u32> {
    Ok(u32::from_be_bytes(d.get(i..i + 4).context("Font hỏng")?.try_into()?))
}

/// Đọc bảng chữ → số thứ tự hình, chỉ lấy các chữ được giữ lại.
fn doc_cmap(d: &[u8]) -> Result<BTreeMap<u16, u16>> {
    let n = u16_o(d, 2)? as usize;
    let mut chon = None;
    for k in 0..n {
        let o = 4 + k * 8;
        // Bảng Unicode của Windows: (3, 10) đủ hơn (3, 1)
        let hang = match (u16_o(d, o)?, u16_o(d, o + 2)?) {
            (3, 10) => 3,
            (3, 1) => 2,
            (0, _) => 1,
            _ => continue,
        };
        let vt = u32_o(d, o + 4)? as usize;
        if matches!(u16_o(d, vt)?, 4 | 12) && chon.is_none_or(|c: (i32, usize)| hang > c.0) {
            chon = Some((hang, vt));
        }
    }
    let b = d.get(chon.context("Font không có bảng mã Unicode")?.1..).context("Font hỏng")?;
    let mut ra = BTreeMap::new();
    let mut them = |c: u32, g: u32| {
        if g != 0 && g <= 0xFFFF && c <= 0xFFFF && char::from_u32(c).is_some_and(trong_bo_chu) {
            ra.insert(c as u16, g as u16);
        }
    };
    if u16_o(b, 0)? == 12 {
        for k in 0..u32_o(b, 12)? as usize {
            let o = 16 + k * 12;
            let (dau, cuoi, g) = (u32_o(b, o)?, u32_o(b, o + 4)?, u32_o(b, o + 8)?);
            for c in dau..=cuoi.min(0xFFFF) {
                them(c, g.saturating_add(c - dau));
            }
        }
    } else {
        let doi = u16_o(b, 6)? as usize;
        let (cuoi, dau, cong, xa) = (14, 16 + doi, 16 + doi * 2, 16 + doi * 3);
        for k in (0..doi).step_by(2) {
            let (c1, c0, d0, r) = (u16_o(b, cuoi + k)?, u16_o(b, dau + k)?, u16_o(b, cong + k)?, u16_o(b, xa + k)? as usize);
            for c in c0..=c1 {
                let g = if r == 0 {
                    c.wrapping_add(d0)
                } else {
                    match u16_o(b, xa + k + r + (c - c0) as usize * 2) {
                        Ok(0) | Err(_) => 0,
                        Ok(g) => g.wrapping_add(d0),
                    }
                };
                them(c as u32, g as u32);
            }
        }
    }
    Ok(ra)
}

/// Bảng chữ mới, kiểu 4: mỗi đoạn là các chữ liền nhau có số hình liền nhau.
fn ghi_cmap(m: &BTreeMap<u16, u16>) -> Vec<u8> {
    let mut doan: Vec<(u16, u16, u16)> = vec![];
    for (&c, &g) in m {
        match doan.last_mut() {
            Some(d) if d.1 + 1 == c && g.wrapping_sub(c) == d.2 => d.1 = c,
            _ => doan.push((c, c, g.wrapping_sub(c))),
        }
    }
    doan.push((0xFFFF, 0xFFFF, 1));
    let n = doan.len() as u16;
    let mu = n.ilog2() as u16;
    let mut v: Vec<u16> = vec![0, 1, 3, 1, 0, 12, 4, 16 + n * 8, 0, n * 2, 2 << mu, mu, (n - (1 << mu)) * 2];
    v.extend(doan.iter().map(|d| d.1));
    v.push(0);
    v.extend(doan.iter().map(|d| d.0));
    v.extend(doan.iter().map(|d| d.2));
    v.extend(doan.iter().map(|_| 0));
    v.into_iter().flat_map(u16::to_be_bytes).collect()
}

/// `bang` trả về từng bảng của font theo tên, ví dụ `glyf`.
pub fn cat(bang: impl Fn(&[u8; 4]) -> Option<Vec<u8>>) -> Result<FontGon> {
    let can = |t: &[u8; 4]| bang(t).filter(|d| !d.is_empty()).with_context(|| format!("Font thiếu phần {}", String::from_utf8_lossy(t)));
    // Font có thể cấm nhúng vào tài liệu
    if bang(b"OS/2").and_then(|d| u16_o(&d, 8).ok()).is_some_and(|q| q & 0xF == 2) {
        bail!("Nhà sản xuất không cho nhúng font này vào PDF. Hãy chọn font khác.");
    }
    let (Some(glyf), Some(loca)) = (bang(b"glyf").filter(|d| !d.is_empty()), bang(b"loca")) else { bail!("App chưa dùng được loại font này. Hãy chọn font khác.") };
    let (mut dau, maxp, cmap) = (can(b"head")?, can(b"maxp")?, can(b"cmap")?);
    let so = u16_o(&maxp, 4)? as usize;
    let dai = u16_o(&dau, 50)? != 0;
    let vt = |g: usize| -> Result<usize> { Ok(if dai { u32_o(&loca, g * 4)? as usize } else { u16_o(&loca, g * 2)? as usize * 2 }) };
    let hinh = |g: usize| -> Result<&[u8]> { if g >= so { Ok(&[]) } else { glyf.get(vt(g)?..vt(g + 1)?).context("Font hỏng") } };

    let chu = doc_cmap(&cmap)?;
    // Hình 0 là ô vuông báo thiếu chữ, font nào cũng phải có
    let mut giu: Vec<usize> = vec![0];
    giu.extend(chu.values().map(|g| *g as usize));
    let mut co: HashSet<usize> = giu.iter().copied().collect();
    while let Some(g) = giu.pop() {
        let d = hinh(g)?;
        if d.len() < 10 || (u16_o(d, 0)? as i16) >= 0 {
            continue;
        }
        // Chữ ghép từ hình khác, như ế = ê + dấu sắc
        let mut o = 10;
        loop {
            let (cach, con) = (u16_o(d, o)?, u16_o(d, o + 2)? as usize);
            if co.insert(con) {
                giu.push(con);
            }
            o += 4 + if cach & 1 != 0 { 4 } else { 2 } + if cach & 8 != 0 { 2 } else if cach & 0x40 != 0 { 4 } else if cach & 0x80 != 0 { 8 } else { 0 };
            if cach & 0x20 == 0 {
                break;
            }
        }
    }
    let (mut g_moi, mut l_moi) = (vec![], vec![]);
    for g in 0..so {
        l_moi.extend((g_moi.len() as u32).to_be_bytes());
        if co.contains(&g) {
            g_moi.extend_from_slice(hinh(g)?);
            g_moi.resize(g_moi.len().next_multiple_of(4), 0);
        }
    }
    l_moi.extend((g_moi.len() as u32).to_be_bytes());
    dau[50..52].copy_from_slice(&1u16.to_be_bytes());

    let mut ds: Vec<([u8; 4], Vec<u8>)> = vec![(*b"cmap", ghi_cmap(&chu)), (*b"glyf", g_moi), (*b"head", dau), (*b"hhea", can(b"hhea")?), (*b"hmtx", can(b"hmtx")?), (*b"loca", l_moi), (*b"maxp", maxp)];
    for t in [b"OS/2", b"cvt ", b"fpgm", b"name", b"prep"] {
        ds.extend(bang(t).filter(|d| !d.is_empty()).map(|d| (*t, d)));
    }
    // Bỏ tên từng hình, chỉ giữ phần đầu của bảng post
    if let Some(p) = bang(b"post").filter(|p| p.len() >= 32) {
        let mut p = p[..32].to_vec();
        p[..4].copy_from_slice(&0x30000u32.to_be_bytes());
        ds.push((*b"post", p));
    }
    ds.sort_by_key(|d| d.0);

    let n = ds.len() as u16;
    let mu = n.ilog2() as u16;
    let mut d: Vec<u8> = vec![0, 1, 0, 0];
    for v in [n, 16 << mu, mu, (n - (1 << mu)) * 16] {
        d.extend(v.to_be_bytes());
    }
    let mut noi = d.len() + ds.len() * 16;
    let tong = |b: &[u8]| b.chunks(4).fold(0u32, |t, c| t.wrapping_add(c.iter().enumerate().fold(0, |v, (i, x)| v | (*x as u32) << (24 - i * 8))));
    for (t, b) in &ds {
        d.extend(t);
        for v in [tong(b), noi as u32, b.len() as u32] {
            d.extend(v.to_be_bytes());
        }
        noi += b.len().next_multiple_of(4);
    }
    for (_, b) in &ds {
        d.extend(b);
        d.resize(d.len().next_multiple_of(4), 0);
    }
    Ok(FontGon { d, chu: chu.keys().filter_map(|c| char::from_u32(*c as u32)).collect() })
}

/// Lấy từng bảng từ một file font đơn lẻ.
pub fn bang_trong_tep(d: &[u8], ten: &[u8; 4]) -> Option<Vec<u8>> {
    let n = u16_o(d, 4).ok()? as usize;
    let o = (0..n).map(|k| 12 + k * 16).find(|&o| d.get(o..o + 4) == Some(ten))?;
    let (vt, dai) = (u32_o(d, o + 8).ok()? as usize, u32_o(d, o + 12).ok()? as usize);
    d.get(vt..vt + dai).map(<[u8]>::to_vec)
}
