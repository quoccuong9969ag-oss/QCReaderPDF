//! Mở file PDF theo mọi cách có thể: có mật khẩu, hoặc hỏng phải dựng lại.
//!
//! PDFium tự sửa được bảng địa chỉ sai. Khi nó không mở được, hoặc mở được mà thiếu trang, file được quét lại để
//! gom mọi đối tượng còn đọc được (lopdf làm phần quét), rồi dựng lại danh sách trang từ những gì còn lại.
use crate::{CanMatKhau, Pdf, TaiLieu};
use anyhow::{anyhow, bail, Context, Result};
use lopdf::{dictionary, Dictionary, Document, LoadOptions, Object, ObjectId, Stream};
use std::{collections::{HashMap, HashSet}, panic::{catch_unwind, AssertUnwindSafe}};

/// Kết quả cứu một file hỏng.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BaoCao {
    pub so_trang: usize,
    /// Số trang (ít nhất) có ghi trong file nhưng không còn dữ liệu.
    pub mat: usize,
    /// Các trang (đếm từ 0) còn lại nhưng thiếu một phần nội dung.
    pub thieu: Vec<usize>,
    /// Danh sách trang bị mất nên thứ tự trang phải đoán.
    pub doan_thu_tu: bool,
    /// Số trang dựng lại từ ảnh quét còn sót vì trang gốc đã mất. Các trang này nằm ở cuối.
    pub tu_anh: usize,
}
impl BaoCao {
    fn lanh(&self) -> bool {
        self.mat == 0 && self.thieu.is_empty() && !self.doan_thu_tu
    }
}

impl Pdf {
    /// Mở PDF. File khóa mà thiếu hoặc sai mật khẩu thì lỗi là `CanMatKhau`; mở được thì bỏ khóa luôn, nên mọi bản
    /// lưu ra không còn mật khẩu. File hỏng thì cứu phần còn lại và trả kèm báo cáo.
    pub fn mo_byte(&self, d: Vec<u8>, mk: Option<&str>) -> Result<(TaiLieu, Option<BaoCao>)> {
        let r = self.tu_byte_mk(d.clone(), mk);
        let t = match r {
            Err(e) if e.is::<CanMatKhau>() => return Err(e),
            Err(e) => {
                return match self.cuu(&d, mk) {
                    Ok((t, b)) => Ok((t, Some(b))),
                    Err(c) if c.is::<CanMatKhau>() => Err(c),
                    Err(c) => Err(c.context(e)),
                }
            }
            Ok(t) => t,
        };
        let doc_duoc = (0..t.so_trang()).filter(|&i| t.co_trang(i).is_ok()).count();
        let mut bao = None;
        // Gốc cây trang hỏng thì PDFium coi nó là một trang trắng
        let trang_gia = t.so_trang() == 1 && t.trong(0).unwrap_or(true);
        if doc_duoc < t.so_trang() || doc_duoc == 0 || trang_gia || dang_ngo(&d) {
            if let Ok((c, b)) = self.cuu(&d, mk) {
                if b.so_trang > doc_duoc || (b.so_trang == doc_duoc && doc_duoc < t.so_trang()) {
                    return Ok((c, Some(b)));
                }
                // PDFium đã đọc được đủ trang như bản cứu: dùng bản của nó, chỉ báo nếu có phần thiếu
                bao = Some(b).filter(|b| !b.lanh());
            }
        }
        if doc_duoc == 0 {
            bail!("File hỏng, không đọc được trang nào");
        }
        Ok((if mk.is_some() { self.tu_byte(t.byte_bo_khoa()?)? } else { t }, bao))
    }

    /// Như `mo_byte` nhưng xét cả nội dung từng trang, chậm hơn với file lớn. Không trả báo cáo nghĩa là không thấy chỗ hỏng.
    pub fn mo_va_kiem(&self, d: Vec<u8>, mk: Option<&str>) -> Result<(TaiLieu, Option<BaoCao>)> {
        let (t, b) = self.mo_byte(d.clone(), mk)?;
        if b.is_some() {
            return Ok((t, b));
        }
        let Ok((c, b)) = self.cuu(&d, mk) else {
            // PDFium còn đọc được mà không gom lại được: chắc chắn có hỏng, không rõ ở đâu
            let b = BaoCao { so_trang: t.so_trang(), ..Default::default() };
            return Ok((t, Some(b)));
        };
        Ok(if b.so_trang > t.so_trang() { (c, Some(b)) } else { (t, Some(b).filter(|b| !b.lanh())) })
    }

    /// Dựng lại file từ các đối tượng còn đọc được, dù PDFium có mở được file hay không.
    pub fn cuu(&self, d: &[u8], mk: Option<&str>) -> Result<(TaiLieu, BaoCao)> {
        // File hỏng có thể đẩy bộ đọc vào chỗ không lường trước: đừng để cả app dừng theo
        let (ra, b) = catch_unwind(AssertUnwindSafe(|| dung_lai(d, mk))).unwrap_or_else(|_| Err(anyhow!("File hỏng quá nặng, không cứu được")))?;
        let t = self.tu_byte(ra).context("Không dựng lại được file")?;
        if t.so_trang() == 0 {
            bail!("Không cứu được trang nào");
        }
        Ok((t, b))
    }
}

fn tim(d: &[u8], s: &[u8]) -> Option<usize> {
    d.windows(s.len()).position(|w| w == s)
}

/// Danh mục gốc tạm khi file không còn cái nào. lopdf bỏ qua đối tượng có số lớn hơn 1 triệu.
const TAM: u32 = 999_998;

/// Dấu hiệu file bị cắt hoặc bị lệch, kiểm nhanh ở hai đầu file.
fn dang_ngo(d: &[u8]) -> bool {
    let Some(dau) = tim(&d[..d.len().min(1024)], b"%PDF-") else { return true };
    let duoi = &d[d.len().saturating_sub(2048)..];
    if tim(duoi, b"%%EOF").is_none() {
        return true;
    }
    let Some(k) = duoi.windows(9).rposition(|w| w == b"startxref") else { return true };
    let so: String = duoi[k + 9..].iter().map(|c| *c as char).skip_while(|c| c.is_ascii_whitespace()).take_while(char::is_ascii_digit).collect();
    let Ok(vt) = so.parse::<usize>() else { return true };
    let dung = |vt: usize| d.get(vt..).map(|s| s.trim_ascii_start()).is_some_and(|s| s.starts_with(b"xref") || s.first().is_some_and(u8::is_ascii_digit));
    !dung(vt) && !dung(vt.saturating_add(dau))
}

/// lopdf chỉ mở khóa khi phần khóa là đối tượng riêng. Nhiều phần mềm ghi thẳng nó vào đuôi file: tách ra.
fn tach_khoa(d: &[u8]) -> Option<Vec<u8>> {
    const TEN: &[u8] = b"/Encrypt";
    let (mut v, mut khoa, mut i) = (vec![], None, 0);
    while let Some(k) = tim(&d[i..], TEN).map(|k| i + k + TEN.len()) {
        v.extend_from_slice(&d[i..k]);
        i = k;
        let mo = k + d[k..].len() - d[k..].trim_ascii_start().len();
        if d[mo..].starts_with(b"<<") {
            let dai = het_tu_dien(&d[mo..])?;
            khoa = Some(&d[mo..mo + dai]);
            v.extend_from_slice(b" 999997 0 R");
            i = mo + dai;
        }
    }
    v.extend_from_slice(&d[i..]);
    v.extend_from_slice(b"\n999997 0 obj\n");
    v.extend_from_slice(khoa?);
    v.extend_from_slice(b"\nendobj\n");
    Some(v)
}

/// Độ dài từ điển `<<...>>` ở đầu `d`, bỏ qua dấu ngoặc nằm trong chuỗi.
fn het_tu_dien(d: &[u8]) -> Option<usize> {
    let (mut sau, mut chuoi, mut i) = (0, 0, 0);
    while i < d.len().min(8192) {
        match d[i] {
            b'\\' if chuoi > 0 => i += 1,
            b'(' => chuoi += 1,
            b')' if chuoi > 0 => chuoi -= 1,
            b'<' if chuoi == 0 && d.get(i + 1) == Some(&b'<') => {
                sau += 1;
                i += 1;
            }
            b'>' if chuoi == 0 && d.get(i + 1) == Some(&b'>') && sau > 0 => {
                sau -= 1;
                i += 1;
                if sau == 0 {
                    return Some(i + 1);
                }
            }
            // Chuỗi hệ 16: nhảy qua để dấu > đóng chuỗi không dính với >> phía sau
            b'<' if chuoi == 0 => i += d[i..].iter().position(|c| *c == b'>')?,
            _ => {}
        }
        i += 1;
    }
    None
}

fn nap(d: &[u8], mk: Option<&str>) -> Result<Document> {
    let tach = tach_khoa(d);
    let d = tach.as_deref().unwrap_or(d);
    let doc = |d: &[u8]| Document::load_mem_with_options(d, LoadOptions { password: mk.map(Into::into), force_reconstruct: true, ..Default::default() });
    let khoa = || CanMatKhau { tep: Default::default(), sai: mk.is_some() };
    match doc(d) {
        Ok(t) if t.is_encrypted() => Err(khoa().into()),
        Ok(t) => Ok(t),
        Err(lopdf::Error::InvalidPassword) => Err(khoa().into()),
        Err(_) => {
            // Thiếu phần mở đầu hoặc danh mục gốc: thêm vào một bộ tối thiểu, danh sách trang sẽ được gom ở bước sau
            if tim(d, b"/Encrypt").is_some() {
                bail!("File hỏng có đặt mật khẩu, phần thông tin để mở khóa không còn đọc được");
            }
            // Chữ endstream đóng luồng bị cắt dở ở cuối file, không thì phần thêm vào bị coi là nằm trong luồng đó
            let mut v = b"%PDF-1.7\n".to_vec();
            v.extend_from_slice(d);
            v.extend_from_slice(b"\nendstream\nendobj\n999998 0 obj\n<</Type/Catalog/Pages 999999 0 R>>\nendobj\n999999 0 obj\n<</Type/Pages/Kids[]/Count 0>>\nendobj\ntrailer\n<</Root 999998 0 R/Size 1000000>>\n");
            let t = doc(&v).map_err(|_| anyhow!("File hỏng quá nặng, không cứu được"))?;
            if t.objects.values().filter_map(|o| o.as_dict().ok()).any(|x| x.has(b"O") && x.has(b"U") && x.has(b"P") && x.has(b"Filter")) {
                bail!("File hỏng có đặt mật khẩu, phần thông tin để mở khóa không còn đọc được");
            }
            Ok(t)
        }
    }
}

const THUA_KE: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

/// Đi hết cây trang, chịu được nhánh mất, nhánh lặp.
#[derive(Default)]
struct Cay {
    /// Trang tìm thấy, hoặc nhánh bị mất, theo đúng thứ tự.
    ds: Vec<Result<ObjectId, ObjectId>>,
    nut: HashSet<ObjectId>,
    ke: HashMap<ObjectId, Dictionary>,
}

fn loai(d: &Dictionary, t: &[u8]) -> bool {
    d.get(b"Type").and_then(Object::as_name).is_ok_and(|n| n == t)
}

impl Cay {
    fn di(&mut self, doc: &Document, id: ObjectId, tren: &Dictionary, sau: usize) {
        if !self.nut.insert(id) || sau > 200 {
            return;
        }
        let d = doc.get_dictionary(id).ok();
        let con = d.and_then(|d| d.get_deref(b"Kids", doc).ok()).and_then(|k| k.as_array().ok());
        let Some(d) = d.filter(|d| con.is_some() || loai(d, b"Page") || (!loai(d, b"Pages") && d.has(b"Contents"))) else {
            self.nut.remove(&id);
            self.ds.push(Err(id));
            return;
        };
        let mut ke = tren.clone();
        for k in THUA_KE {
            if let Ok(v) = d.get(k) {
                ke.set(k, v.clone());
            }
        }
        match con {
            Some(con) => con.iter().filter_map(|c| c.as_reference().ok()).for_each(|c| self.di(doc, c, &ke, sau + 1)),
            None => {
                self.ds.push(Ok(id));
                self.ke.insert(id, ke);
            }
        }
    }
}

fn dung_lai(d: &[u8], mk: Option<&str>) -> Result<(Vec<u8>, BaoCao)> {
    let mut doc = nap(d, mk)?;
    // Danh mục gốc thật nếu còn, kể cả khi phần cuối file không chỉ tới nó
    let goc_cua = |doc: &Document, id: ObjectId| doc.get_dictionary(id).ok().and_then(|d| d.get(b"Pages").ok()?.as_reference().ok());
    let danh_muc = doc.trailer.get(b"Root").and_then(Object::as_reference).ok().filter(|r| r.0 != TAM && goc_cua(&doc, *r).is_some());
    let danh_muc = danh_muc.or_else(|| doc.objects.iter().rev().filter(|(k, o)| k.0 != TAM && o.as_dict().is_ok_and(|d| loai(d, b"Catalog"))).map(|(k, _)| *k).find(|k| goc_cua(&doc, *k).is_some()));
    let mut cay = Cay::default();
    if let Some(g) = danh_muc.and_then(|c| goc_cua(&doc, c)) {
        cay.di(&doc, g, &Dictionary::new(), 0);
    }
    let vo = cay.ds.is_empty() || cay.ds.iter().any(Result::is_err);

    // Trang không nằm trong cây: chỉ lấy khi nhánh chứa nó đã mất. Nhánh còn nguyên mà không nhắc tới thì đó là trang đã xóa
    let mut roi: HashMap<Option<ObjectId>, Vec<ObjectId>> = HashMap::new();
    if vo {
        let mat: HashSet<ObjectId> = cay.ds.iter().filter_map(|x| x.err()).collect();
        for (id, o) in &doc.objects {
            let Ok(t) = o.as_dict() else { continue };
            if !loai(t, b"Page") || cay.nut.contains(id) {
                continue;
            }
            let cha = t.get(b"Parent").and_then(Object::as_reference).ok();
            if cha.is_none_or(|c| !cay.nut.contains(&c)) {
                roi.entry(cha.filter(|c| mat.contains(c))).or_default().push(*id);
            }
        }
    }
    let mut b = BaoCao { doan_thu_tu: !roi.is_empty(), ..Default::default() };
    let mut trang = vec![];
    for x in &cay.ds {
        match x {
            Ok(id) => trang.push(*id),
            Err(id) => match roi.remove(&Some(*id)) {
                Some(v) => trang.extend(v),
                None => b.mat += 1,
            },
        }
    }
    trang.extend(roi.remove(&None).unwrap_or_default());
    if vo {
        let anh = anh_sot(&mut doc, &trang);
        b.tu_anh = anh.len();
        b.mat = b.mat.saturating_sub(anh.len());
        trang.extend(anh);
    }
    if trang.is_empty() {
        bail!("Không cứu được trang nào");
    }
    b.so_trang = trang.len();

    // Cây mới một tầng, thuộc tính thừa kế ghi thẳng vào từng trang
    let goc = doc.new_object_id();
    let kho = |doc: &Document, d: &Dictionary| d.get_deref(b"MediaBox", doc).and_then(Object::as_array).is_ok_and(|a| a.len() == 4);
    let co_kho = trang.iter().filter_map(|id| cay.ke.get(id)).find(|k| kho(&doc, k)).and_then(|k| k.get(b"MediaBox").ok().cloned());
    for (n, id) in trang.iter().enumerate() {
        let mut t = doc.get_dictionary(*id)?.clone();
        for (k, v) in cay.ke.get(id).into_iter().flat_map(|k| k.iter()) {
            t.set(k.clone(), v.clone());
        }
        if !kho(&doc, &t) {
            t.set("MediaBox", co_kho.clone().unwrap_or_else(|| vec![0.into(), 0.into(), 595.into(), 842.into()].into()));
        }
        if thieu(&doc, &t) {
            b.thieu.push(n);
        }
        t.set("Type", "Page");
        t.set("Parent", goc);
        doc.objects.insert(*id, t.into());
    }
    doc.objects.insert(goc, dictionary! { "Type" => "Pages", "Count" => trang.len() as i64, "Kids" => trang.iter().map(|t| Object::Reference(*t)).collect::<Vec<_>>() }.into());
    let mut dm = danh_muc.and_then(|c| doc.get_dictionary(c).ok().cloned()).unwrap_or_default();
    dm.set("Type", "Catalog");
    dm.set("Pages", goc);
    let dm = doc.add_object(dm);
    doc.trailer.set("Root", dm);
    let mut ra = vec![];
    doc.save_to(&mut ra)?;
    Ok((ra, b))
}

/// Cạnh nhỏ nhất, tính bằng điểm ảnh, của ảnh được coi là ảnh quét cả trang.
const CANH_QUET: i64 = 600;

/// Ảnh quét không trang nào trong `trang` dùng tới: mỗi ảnh thành một trang mới, bề ngang lấy theo khổ A4.
fn anh_sot(doc: &mut Document, trang: &[ObjectId]) -> Vec<ObjectId> {
    fn nhac(o: &Object, ra: &mut Vec<ObjectId>) {
        match o {
            Object::Reference(r) => ra.push(*r),
            Object::Array(a) => a.iter().for_each(|o| nhac(o, ra)),
            Object::Dictionary(d) => d.iter().filter(|(k, _)| k.as_slice() != b"Parent").for_each(|(_, o)| nhac(o, ra)),
            Object::Stream(s) => s.dict.iter().for_each(|(_, o)| nhac(o, ra)),
            _ => {}
        }
    }
    let mut dung: HashSet<ObjectId> = HashSet::new();
    let mut cho = trang.to_vec();
    while let Some(id) = cho.pop() {
        if dung.insert(id) {
            if let Ok(o) = doc.get_object(id) {
                nhac(o, &mut cho);
            }
        }
    }
    let phu: HashSet<ObjectId> = doc.objects.values().filter_map(|o| o.as_stream().ok()).flat_map(|s| [b"SMask".as_slice(), b"Mask"].map(|k| s.dict.get(k).and_then(Object::as_reference).ok())).flatten().collect();
    let mut anh = vec![];
    for (id, o) in &doc.objects {
        let Ok(s) = o.as_stream() else { continue };
        let so = |k: &[u8]| s.dict.get_deref(k, doc).and_then(Object::as_i64).unwrap_or(0);
        let (w, h) = (so(b"Width"), so(b"Height"));
        let la_anh = s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Image") && !s.dict.get(b"ImageMask").and_then(Object::as_bool).unwrap_or(false);
        let du = !s.content.is_empty() && !s.dict.get(b"ColorSpace").is_ok_and(|c| c.as_reference().is_ok_and(|r| !doc.has_object(r)));
        if la_anh && du && w.min(h) >= CANH_QUET && !dung.contains(id) && !phu.contains(id) {
            anh.push((*id, w as f32, h as f32));
        }
    }
    anh.into_iter()
        .map(|(id, w, h)| {
            let k = 595.0 / w.min(h);
            let nd = doc.add_object(Stream::new(Dictionary::new(), format!("q {} 0 0 {} 0 0 cm /Anh Do Q", w * k, h * k).into_bytes()));
            doc.add_object(dictionary! { "Type" => "Page", "MediaBox" => vec![0.into(), 0.into(), (w * k).into(), (h * k).into()], "Contents" => nd, "Resources" => dictionary! { "XObject" => dictionary! { "Anh" => id } } })
        })
        .collect()
}

/// Trang nhắc tới nội dung, hình hoặc font mà file không còn.
fn thieu(doc: &Document, t: &Dictionary) -> bool {
    let mat = |o: &Object| o.as_reference().is_ok_and(|r| !doc.has_object(r));
    let nd: Vec<&Object> = match t.get(b"Contents") {
        Ok(o) if mat(o) => return true,
        Ok(o) => match doc.dereference(o).map(|x| x.1) {
            Ok(Object::Array(a)) => a.iter().collect(),
            _ => vec![o],
        },
        Err(_) => return false,
    };
    let hong = |o: &Object| mat(o) || doc.dereference(o).ok().and_then(|x| x.1.as_stream().ok()).is_none_or(|s| s.dict.has(b"Filter") && s.decompressed_content().is_err());
    if nd.into_iter().any(hong) {
        return true;
    }
    let Ok(tn) = t.get_deref(b"Resources", doc).and_then(Object::as_dict) else { return true };
    [b"XObject".as_slice(), b"Font"].iter().any(|m| tn.get_deref(m, doc).and_then(Object::as_dict).is_ok_and(|d| d.iter().any(|(_, o)| mat(o) || anh_hong(doc, o))))
}

/// Ảnh nén kiểu Flate hoặc JPEG mà không giải nén được. Các kiểu nén ảnh khác không kiểm được ở đây.
fn anh_hong(doc: &Document, o: &Object) -> bool {
    let Ok((_, Object::Stream(s))) = doc.dereference(o) else { return false };
    if !s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Image") {
        return false;
    }
    let loc = s.dict.get(b"Filter").ok().and_then(|f| match f {
        Object::Array(a) if a.len() == 1 => a[0].as_name().ok(),
        f => f.as_name().ok(),
    });
    match loc {
        Some(b"FlateDecode") => s.decompressed_content().is_err(),
        // Kiểu JPEG hiếm mà bộ giải mã không hỗ trợ thì không phải là hỏng
        Some(b"DCTDecode") => matches!(image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg), Err(image::ImageError::Decoding(_))),
        _ => false,
    }
}
