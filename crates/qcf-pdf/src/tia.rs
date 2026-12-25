//! Bỏ các tài nguyên mà trang không dùng tới.
//!
//! Nhiều PDF cho mọi trang dùng chung một danh sách ảnh. Khi xóa một trang, ảnh của nó vẫn được trang khác
//! nhắc tên trong danh sách chung nên còn nằm nguyên trong file, dù không trang nào vẽ ra.
use anyhow::{Context, Result};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};
use std::collections::HashSet;

/// Các mục có thể chứa hình hoặc chữ của trang khác.
const MUC: [&[u8]; 3] = [b"XObject", b"Pattern", b"Properties"];

pub fn tia(d: &[u8]) -> Result<Vec<u8>> {
    let mut doc = Document::load_mem(d).context("Không đọc lại được file để dọn phần thừa")?;
    let mut da_xet = HashSet::new();
    for (_, id) in doc.get_pages() {
        let mut nd = vec![];
        for c in doc.get_page_contents(id) {
            nd.extend(giai_nen(doc.get_object(c)?.as_stream()?)?);
            nd.push(b'\n');
        }
        let Some(tn) = tu_dien(&doc, doc.get_dictionary(id)?, b"Resources") else { continue };
        let moi = tia_muc(&mut doc, tn, nd, &mut da_xet)?;
        doc.get_object_mut(id)?.as_dict_mut()?.set("Resources", moi);
    }
    doc.prune_objects();
    let mut ra = vec![];
    doc.save_to(&mut ra)?;
    Ok(ra)
}

/// Nội dung không giải nén được thì không biết nó dùng gì: thà báo lỗi còn hơn để sót phần cần xóa.
fn giai_nen(s: &Stream) -> Result<Vec<u8>> {
    if !s.dict.has(b"Filter") {
        return Ok(s.content.clone());
    }
    s.decompressed_content().context("Có nội dung trang không giải nén được, nên không bảo đảm xóa sạch")
}

fn tu_dien(doc: &Document, d: &Dictionary, khoa: &[u8]) -> Option<Dictionary> {
    doc.dereference(d.get(khoa).ok()?).ok()?.1.as_dict().ok().cloned()
}

/// Mọi tên /Abc xuất hiện trong nội dung. Có thể thừa, không bao giờ thiếu.
fn ten_dung(nd: &[u8], ra: &mut HashSet<Vec<u8>>) {
    let het = |c: &u8| c.is_ascii_whitespace() || *c == 0 || b"/()<>[]{}%".contains(c);
    for k in nd.split(|c| *c == b'/').skip(1) {
        let t = &k[..k.iter().position(het).unwrap_or(k.len())];
        // Ký tự viết dạng #xx
        let (mut v, mut i) = (vec![], 0);
        while i < t.len() {
            let hex = (t[i] == b'#').then(|| t.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
            v.push(hex.unwrap_or(t[i]));
            i += if hex.is_some() { 3 } else { 1 };
        }
        ra.insert(v);
    }
}

fn tia_muc(doc: &mut Document, mut tn: Dictionary, nd: Vec<u8>, da_xet: &mut HashSet<ObjectId>) -> Result<Dictionary> {
    let mut dung = HashSet::new();
    ten_dung(&nd, &mut dung);
    // Mảng con (Form, Pattern) không có danh sách riêng thì mượn danh sách của trang: tên nó dùng cũng phải giữ
    let mut da_doc = HashSet::new();
    loop {
        let mut them = vec![];
        for m in [b"XObject".as_slice(), b"Pattern"] {
            for (ten, o) in tu_dien(doc, &tn, m).iter().flat_map(|d| d.iter()) {
                let Ok(id) = o.as_reference() else { continue };
                if dung.contains(ten) && da_doc.insert(id) {
                    if let Some(s) = mang_con(doc, id) {
                        if !s.dict.has(b"Resources") {
                            them.push(giai_nen(s)?);
                        }
                    }
                }
            }
        }
        if them.is_empty() {
            break;
        }
        them.iter().for_each(|n| ten_dung(n, &mut dung));
    }
    for m in MUC {
        if let Some(d) = tu_dien(doc, &tn, m) {
            let giu: Dictionary = d.iter().filter(|(t, _)| dung.contains(*t)).map(|(t, o)| (t.clone(), o.clone())).collect();
            tn.set(m, giu);
        }
    }
    for id in da_doc {
        if !da_xet.insert(id) {
            continue;
        }
        let Some(s) = mang_con(doc, id) else { continue };
        if let (nd, Some(con)) = (giai_nen(s)?, tu_dien(doc, &s.dict, b"Resources")) {
            let moi = tia_muc(doc, con, nd, da_xet)?;
            doc.get_object_mut(id)?.as_stream_mut()?.dict.set("Resources", moi);
        }
    }
    // Font Type3 vẽ chữ bằng nội dung riêng và có danh sách tài nguyên riêng
    for (_, o) in tu_dien(doc, &tn, b"Font").iter().flat_map(|d| d.iter()) {
        let Ok(id) = o.as_reference() else { continue };
        let Ok(f) = doc.get_dictionary(id) else { continue };
        let (Some(con), Some(ve)) = (tu_dien(doc, f, b"Resources"), tu_dien(doc, f, b"CharProcs")) else { continue };
        if !da_xet.insert(id) {
            continue;
        }
        let mut nd = vec![];
        for (_, c) in ve.iter() {
            nd.extend(giai_nen(doc.dereference(c)?.1.as_stream()?)?);
            nd.push(b'\n');
        }
        let moi = tia_muc(doc, con, nd, da_xet)?;
        doc.get_object_mut(id)?.as_dict_mut()?.set("Resources", moi);
    }
    Ok(tn)
}

/// Luồng nội dung con: Form hoặc Pattern lát gạch. Ảnh trả về None.
fn mang_con(doc: &Document, id: ObjectId) -> Option<&Stream> {
    let s = doc.get_object(id).ok()?.as_stream().ok()?;
    let form = s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Form");
    (form || s.dict.has(b"PatternType")).then_some(s)
}

#[cfg(test)]
mod kiem {
    use super::*;
    use lopdf::dictionary;

    /// Hai trang dùng chung danh sách tài nguyên; trang đầu vẽ ảnh A qua một Form mượn danh sách của trang, trang sau vẽ ảnh B.
    #[test]
    fn bo_anh_khong_trang_nao_ve() {
        let mut d = Document::with_version("1.7");
        let mut anh = |c: &[u8]| d.add_object(Stream::new(dictionary! {"Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8}, c.to_vec()));
        let (a, b, c) = (anh(b"ANH-A"), anh(b"ANH-B"), anh(b"ANH-MAT"));
        let form = d.add_object(Stream::new(dictionary! {"Type" => "XObject", "Subtype" => "Form", "BBox" => vec![0.into(), 0.into(), 9.into(), 9.into()]}, b"/A#31 Do".to_vec()));
        let mat = d.add_object(dictionary! {"ActualText" => Object::string_literal("CHU-MAT")});
        let tn = d.add_object(dictionary! {
            "XObject" => dictionary! {"A1" => a, "B" => b, "C" => c, "F" => form},
            "Properties" => dictionary! {"P" => mat},
        });
        let goc = d.new_object_id();
        let trang: Vec<Object> = ["q /F Do Q", "/B Do"]
            .iter()
            .map(|n| {
                let nd = d.add_object(Stream::new(dictionary! {}, n.as_bytes().to_vec()));
                d.add_object(dictionary! {"Type" => "Page", "Parent" => goc, "MediaBox" => vec![0.into(), 0.into(), 9.into(), 9.into()], "Contents" => nd, "Resources" => tn}).into()
            })
            .collect();
        d.objects.insert(goc, dictionary! {"Type" => "Pages", "Kids" => trang, "Count" => 2}.into());
        let cat = d.add_object(dictionary! {"Type" => "Catalog", "Pages" => goc});
        d.trailer.set("Root", cat);
        let mut v = vec![];
        d.save_to(&mut v).unwrap();
        let co = |v: &[u8], s: &str| v.windows(s.len()).any(|w| w == s.as_bytes());
        assert!(co(&v, "ANH-MAT") && co(&v, "CHU-MAT"));
        let r = tia(&v).unwrap();
        assert!(co(&r, "ANH-A") && co(&r, "ANH-B"), "không được bỏ ảnh đang dùng");
        assert!(!co(&r, "ANH-MAT") && !co(&r, "CHU-MAT"));
    }
}
