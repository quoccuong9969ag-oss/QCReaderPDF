//! Mở PDF có mật khẩu và cứu PDF hỏng.
use image::{Rgb, RgbImage};
use lopdf::{encryption::crypt_filters::{Aes128CryptFilter, Aes256CryptFilter, CryptFilter}, Document, EncryptionState, EncryptionVersion, Object, Permissions, SaveOptions};
use qcf_pdf::{sua::Kieu, BaoCao, CanMatKhau, Pdf, TaiLieu};
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, OnceLock}};

fn pdf() -> &'static Pdf {
    static P: OnceLock<Pdf> = OnceLock::new();
    P.get_or_init(|| {
        let goc = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cong_cu");
        let d = if cfg!(windows) { goc.join("pdfium/bin/pdfium.dll") } else { goc.join("linux/libpdfium.so") };
        Pdf::mo(&d).unwrap()
    })
}
fn mau(n: usize) -> Vec<u8> {
    let mut t = pdf().moi();
    for k in 0..n {
        t.trang_moi(k, 595.0, 842.0).unwrap();
        t.them_chu(k, 72.0, 100.0, &format!("Trang số {k}"), &Kieu::default()).unwrap();
    }
    t.thanh_byte().unwrap()
}
/// Cùng nội dung nhưng các đối tượng nằm trong luồng nén, như PDF đời mới.
fn mau_nen(n: usize) -> Vec<u8> {
    let mut d = Document::load_mem(&mau(n)).unwrap();
    let mut v = vec![];
    d.save_with_options(&mut v, SaveOptions::builder().use_object_streams(true).use_xref_streams(true).build()).unwrap();
    assert!(!v.windows(7).any(|w| w == b"trailer"));
    v
}
fn chu(t: &TaiLieu) -> Vec<String> {
    (0..t.so_trang()).map(|i| t.dong_tu(i).unwrap().iter().flatten().map(|w| w.c.as_str()).collect::<Vec<_>>().join(" ")).collect()
}
fn mong(ds: &[usize]) -> Vec<String> {
    ds.iter().map(|k| format!("Trang số {k}")).collect()
}
fn cho(d: &[u8], s: &[u8]) -> usize {
    d.windows(s.len()).position(|w| w == s).unwrap()
}
fn cho_cuoi(d: &[u8], s: &[u8]) -> usize {
    d.windows(s.len()).rposition(|w| w == s).unwrap()
}

// ---- Mật khẩu ----

fn khoa(kieu: u8, mk: &str) -> Vec<u8> {
    let mut d = Document::load_mem(&mau(2)).unwrap();
    let id = Object::string_literal("0123456789abcdef");
    d.trailer.set("ID", vec![id.clone(), id]);
    let p = Permissions::all();
    let loc = |c: Arc<dyn CryptFilter>| BTreeMap::from([(b"StdCF".to_vec(), c)]);
    let (o, s) = ("chủ file", b"StdCF".to_vec());
    let o = if kieu < 5 { "chu" } else { o };
    let v = match kieu {
        1 => EncryptionVersion::V1 { document: &d, owner_password: o, user_password: mk, permissions: p },
        2 => EncryptionVersion::V2 { document: &d, owner_password: o, user_password: mk, key_length: 128, permissions: p },
        4 => EncryptionVersion::V4 { document: &d, encrypt_metadata: true, crypt_filters: loc(Arc::new(Aes128CryptFilter)), stream_filter: s.clone(), string_filter: s, owner_password: o, user_password: mk, permissions: p },
        _ => EncryptionVersion::V5 { encrypt_metadata: true, crypt_filters: loc(Arc::new(Aes256CryptFilter)), file_encryption_key: &[7; 32], stream_filter: s.clone(), string_filter: s, owner_password: o, user_password: mk, permissions: p },
    };
    let e = EncryptionState::try_from(v).unwrap();
    d.encrypt(&e).unwrap();
    let mut v = vec![];
    d.save_to(&mut v).unwrap();
    v
}
fn sai(d: Vec<u8>, mk: Option<&str>) -> Option<bool> {
    pdf().mo_byte(d, mk).err().and_then(|e| e.downcast_ref::<CanMatKhau>().map(|c| c.sai))
}

#[test]
fn mo_pdf_co_mat_khau() {
    for kieu in [1, 2, 4, 5] {
        let mk = if kieu == 5 { "Mật khẩu 9" } else { "mat khau 9" };
        let d = khoa(kieu, mk);
        assert_eq!(sai(d.clone(), None), Some(false), "kiểu {kieu}");
        assert_eq!(sai(d.clone(), Some("nhầm")), Some(true), "kiểu {kieu}");
        let (t, hong) = pdf().mo_byte(d.clone(), Some(mk)).unwrap();
        assert!(hong.is_none());
        assert_eq!(chu(&t), mong(&[0, 1]), "kiểu {kieu}");
        // File lưu ra mở được mà không cần mật khẩu, kể cả sau khi ghép vào file khác
        let ra = t.thanh_byte().unwrap();
        assert_eq!(chu(&pdf().tu_byte(ra).unwrap()), mong(&[0, 1]));
        // Mật khẩu của chủ file cũng mở được
        assert!(pdf().mo_byte(d, Some(if kieu == 5 { "chủ file" } else { "chu" })).is_ok(), "kiểu {kieu}");
    }
}

/// Nhiều phần mềm ghi thẳng phần khóa vào đuôi file thay vì để thành đối tượng riêng.
fn khoa_nam_trong_duoi(d: &[u8]) -> Vec<u8> {
    let so = d[cho_cuoi(d, b"/Encrypt ") + 9..].iter().take_while(|c| c.is_ascii_digit()).count();
    let k = cho_cuoi(d, b"/Encrypt ") + 9;
    let id = std::str::from_utf8(&d[k..k + so]).unwrap();
    let dau = cho(d, format!("\n{id} 0 obj").as_bytes());
    let mo = dau + cho(&d[dau..], b"<<");
    let dong = mo + cho(&d[mo..], b"endobj");
    let mut v = d[..k].to_vec();
    v.extend_from_slice(d[mo..dong].trim_ascii_end());
    v.extend_from_slice(&d[k + so + 4..]);
    v
}

#[test]
fn file_khoa_ghi_thang_o_duoi_khong_bi_coi_la_hong() {
    for kieu in [1, 2, 4, 5] {
        let d = khoa_nam_trong_duoi(&khoa(kieu, "mat khau 9"));
        let (t, b) = pdf().mo_va_kiem(d.clone(), Some("mat khau 9")).unwrap();
        assert_eq!((chu(&t), b.is_none()), (mong(&[0, 1]), true), "kiểu {kieu}");
        // Hỏng thật thì vẫn cứu được
        let mut h = d;
        let k = cho_cuoi(&h, b"startxref");
        h.truncate(k);
        assert_eq!(chu(&pdf().mo_byte(h, Some("mat khau 9")).unwrap().0), mong(&[0, 1]), "kiểu {kieu}");
    }
}

#[test]
fn file_chi_han_che_quyen_mo_thang() {
    let (t, hong) = pdf().mo_byte(khoa(4, ""), None).unwrap();
    assert!(hong.is_none());
    assert_eq!(chu(&t), mong(&[0, 1]));
}

// ---- File hỏng ----

fn cuu(d: Vec<u8>) -> (Vec<String>, Option<BaoCao>) {
    let (t, b) = pdf().mo_byte(d, None).unwrap();
    // Bản đã cứu phải ghi ra và mở lại được
    let lai = pdf().tu_byte(t.thanh_byte().unwrap()).unwrap();
    assert_eq!(chu(&t), chu(&lai));
    (chu(&t), b)
}

#[test]
fn file_lanh_khong_bi_dung_toi() {
    for d in [mau(3), mau_nen(3)] {
        assert_eq!(cuu(d), (mong(&[0, 1, 2]), None));
    }
}

#[test]
fn sai_bang_dia_chi_hoac_mat_duoi_van_du_trang() {
    for d in [mau(3), mau_nen(3)] {
        // Chép bằng chế độ văn bản: thêm byte ở đầu làm mọi địa chỉ lệch
        let mut lech = d.clone();
        lech.splice(9..9, b"% them vao\r\n".iter().copied());
        // Mất phần đuôi có bảng địa chỉ
        let duoi = d[..cho_cuoi(&d, b"startxref") - 30].to_vec();
        // Mất dòng %PDF
        let dau = d[9..].to_vec();
        for (ten, h) in [("lệch", lech), ("mất đuôi", duoi), ("mất đầu", dau)] {
            assert_eq!(cuu(h).0, mong(&[0, 1, 2]), "{ten}");
        }
    }
}

#[test]
fn mat_cay_trang_thi_gom_lai_tu_cac_trang() {
    let d = mau(4);
    let mut h = d.clone();
    // Đè lên gốc cây trang
    let a = cho(&h, b"/Type/Pages");
    h[a..a + 11].fill(b' ');
    let k = cho(&h, b"/Kids");
    h[k..k + 5].fill(b'?');
    let (c, b) = cuu(h);
    assert_eq!(c, mong(&[0, 1, 2, 3]));
    assert!(b.unwrap().doan_thu_tu);
    // Mất cả danh mục gốc
    let mut h = d.clone();
    let a = cho(&h, b"/Catalog");
    h[a..a + 8].fill(b'?');
    assert_eq!(cuu(h).0, mong(&[0, 1, 2, 3]));
}

#[test]
fn tai_do_dang_thi_lay_phan_con_lai_va_bao_thieu() {
    // File ghi trang trước, cây trang sau; cắt giữa chừng nên chỉ còn vài trang đầu
    let mut d = Document::load_mem(&mau(4)).unwrap();
    let trang: Vec<_> = d.get_pages().into_values().collect();
    // Đưa mọi thứ của trang 3 xuống cuối file
    let cu = trang[3];
    let o = d.objects.remove(&cu).unwrap();
    d.objects.insert((900, 0), o);
    for o in d.objects.values_mut() {
        if let Ok(k) = o.as_dict_mut().and_then(|x| x.get_mut(b"Kids")).and_then(Object::as_array_mut) {
            k.iter_mut().filter(|r| r.as_reference().is_ok_and(|r| r == cu)).for_each(|r| *r = Object::Reference((900, 0)));
        }
    }
    d.max_id = 900;
    let mut v = vec![];
    d.save_to(&mut v).unwrap();
    let v = v[..cho(&v, b"\n900 0 obj") + 4].to_vec();
    let (c, b) = cuu(v);
    assert_eq!(c, mong(&[0, 1, 2]));
    let b = b.unwrap();
    assert_eq!((b.so_trang, b.mat), (3, 1));
}

#[test]
fn trang_mat_noi_dung_duoc_chi_ten() {
    let mut d = Document::load_mem(&mau(3)).unwrap();
    let id = d.get_page_contents(d.get_pages()[&2])[0];
    d.objects.remove(&id);
    let mut v = vec![];
    d.save_to(&mut v).unwrap();
    // Mở thường không thấy gì lạ; lệnh sửa file hỏng phải chỉ ra
    let (t, b) = pdf().cuu(&v, None).unwrap();
    assert_eq!((t.so_trang(), b.so_trang, b.thieu, b.mat), (3, 3, vec![1], 0));
}

#[test]
fn khong_lam_song_lai_trang_da_xoa() {
    // Trang bị gỡ khỏi cây nhưng vẫn nằm trong file, như khi lưu nối thêm
    let mut d = Document::load_mem(&mau(3)).unwrap();
    let bo = d.get_pages()[&2];
    for o in d.objects.values_mut() {
        if let Ok(x) = o.as_dict_mut() {
            if let Ok(k) = x.get_mut(b"Kids").and_then(Object::as_array_mut) {
                k.retain(|r| r.as_reference().is_ok_and(|r| r != bo));
                x.set("Count", 2);
            }
        }
    }
    let mut v = vec![];
    d.save_to(&mut v).unwrap();
    let v = v[..cho_cuoi(&v, b"startxref")].to_vec();
    assert_eq!(cuu(v).0, mong(&[0, 2]));
}

#[test]
fn file_hong_co_mat_khau() {
    let d = khoa(4, "abc");
    let mut h = d.clone();
    let a = cho_cuoi(&h, b"xref\n0");
    h.splice(9..9, b"% them vao\r\n".iter().copied());
    h[a + 12..a + 40].fill(b'x');
    assert_eq!(sai(h.clone(), None), Some(false));
    assert_eq!(chu(&pdf().mo_byte(h, Some("abc")).unwrap().0), mong(&[0, 1]));
    // Mất phần đuôi thì mất luôn thông tin giải mã: phải báo lỗi, không đưa ra trang rác
    let h = d[..cho_cuoi(&d, b"trailer")].to_vec();
    let e = pdf().mo_byte(h, Some("abc")).err().unwrap();
    assert!(format!("{e:#}").contains("mật khẩu"), "{e:#}");
}

#[test]
fn rac_thi_bao_loi() {
    for d in [vec![], b"khong phai pdf".to_vec(), vec![0; 5000], b"%PDF-1.7\n".to_vec(), b"1 0 obj <</Type /Pages /Kids [1 0 R]>> endobj".to_vec()] {
        let e = pdf().mo_byte(d, None).err().unwrap();
        assert!(e.downcast_ref::<CanMatKhau>().is_none());
    }
}

#[test]
fn anh_quet_con_nguyen_sau_khi_cuu() {
    let a = RgbImage::from_fn(200, 300, |x, y| Rgb([(x % 200) as u8, (y % 250) as u8, 90]));
    let mut t = pdf().moi();
    t.them_trang_anh(&a, 72.0).unwrap();
    let mut d = t.thanh_byte().unwrap();
    let truoc = pdf().tu_byte(d.clone()).unwrap().ve_trang(0, 72.0).unwrap();
    d.truncate(cho_cuoi(&d, b"xref\r\n0"));
    let (t, _) = pdf().mo_byte(d, None).unwrap();
    assert_eq!(t.ve_trang(0, 72.0).unwrap().as_raw(), truoc.as_raw());
}

/// Bản quét ghi ảnh trước, trang và cây trang sau: tải dở thì chỉ còn ảnh.
#[test]
fn mat_het_trang_thi_dung_lai_tu_anh_quet() {
    let mut t = pdf().moi();
    let anh = |k: u8| RgbImage::from_fn(700, 990, |x, y| Rgb([((x / 7) as u8).wrapping_mul(k), (y / 9) as u8, 40 * k]));
    for k in 1..4 {
        t.them_trang_anh(&anh(k), 84.6).unwrap();
    }
    // Ảnh nhỏ như con dấu không phải là một trang
    t.them_anh(0, &RgbImage::from_pixel(80, 80, Rgb([200, 0, 0])), [10.0, 10.0, 50.0, 50.0]).unwrap();
    let mut d = Document::load_mem(&t.thanh_byte().unwrap()).unwrap();
    let bo: Vec<_> = d.objects.iter().filter(|(_, o)| o.as_stream().is_err() || o.as_stream().unwrap().dict.get(b"Subtype").is_err()).map(|(k, _)| *k).collect();
    bo.iter().for_each(|k| drop(d.objects.remove(k)));
    let mut v = vec![];
    d.save_to(&mut v).unwrap();
    v.truncate(cho_cuoi(&v, b"xref\n0"));
    let (t, b) = pdf().mo_byte(v, None).unwrap();
    let b = b.unwrap();
    assert_eq!((t.so_trang(), b.tu_anh), (3, 3));
    let (w, h) = t.co_trang(0).unwrap();
    assert!((w - 595.0).abs() < 8.0 && (h / w - 990.0 / 700.0).abs() < 0.01);
    for k in 1..4u8 {
        let a = t.ve_trang(k as usize - 1, 72.0).unwrap();
        assert!(a.get_pixel(300, 400)[2].abs_diff(40 * k) < 3, "trang {k} đúng ảnh, đúng thứ tự");
    }
}

/// PDFium mở "được" một file hỏng nhưng không thấy trang nào: phải là lỗi, không phải tài liệu trống.
#[test]
fn khong_con_trang_nao_thi_bao_loi() {
    let d = b"%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n2 0 obj\n<</Type/Pages/Kids[]/Count 0>>\nendobj\ntrailer\n<</Root 1 0 R>>\n".to_vec();
    assert!(pdf().mo_byte(d.clone(), None).is_err());
    assert!(pdf().mo_va_kiem(d, None).is_err());
}

#[test]
fn anh_quet_hong_duoc_chi_ten() {
    let mut t = pdf().moi();
    t.them_trang_anh(&RgbImage::from_fn(300, 400, |x, y| Rgb([(x ^ y) as u8, 9, 200])), 72.0).unwrap();
    // Xóa một vùng nhỏ biến trang thành ảnh JPEG
    let d = t.xoa_vung(0, [5.0, 5.0, 9.0, 9.0]).unwrap().thanh_byte().unwrap();
    assert!(pdf().mo_va_kiem(d.clone(), None).unwrap().1.is_none());
    // Bảng mã Huffman của ảnh bị đè
    let mut h = d;
    let a = cho(&h, b"\xFF\xC4") + 5;
    h[a..a + 16].fill(0xEE);
    assert_eq!(pdf().mo_va_kiem(h, None).unwrap().1.unwrap().thieu, [0]);
}
