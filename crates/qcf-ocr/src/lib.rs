//! OCR một trang: hai engine đọc độc lập, ghép từng từ, đánh dấu chỗ lệch.
use anyhow::Result;
use image::RgbImage;
use qcf_image::{phong, Bang};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub mod chu;
pub mod ghep;
mod huong;
pub mod tesseract;
pub mod thanh;
pub mod vietocr;

/// Đặt true để dừng trang đang đọc; `doc_trang` trả về lỗi `DA_HUY`.
pub static HUY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const DA_HUY: &str = "Đã hủy";

/// [x0, y0, x1, y1] theo điểm ảnh của ảnh trang gốc.
pub type Hop = [f32; 4];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tu {
    pub c: String,
    pub hop: Hop,
    /// Từ cần người soát.
    #[serde(default)]
    pub nghi: bool,
    /// Số thứ tự dòng trong trang.
    #[serde(default)]
    pub dong: usize,
    /// Cách đọc của Tesseract và VietOCR, chỉ có khi hai bên lệch nhau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<(String, String)>,
    /// Độ tin của Tesseract và VietOCR (0 đến 1) khi hai bên đọc giống nhau.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tin: Option<(f32, f32)>,
    /// Số lô, ngày, hàm lượng, kết quả: cần xác nhận dù hai engine khớp.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub so_lieu: bool,
    /// Từ gần giống trong từ điển riêng.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goi_y: Option<String>,
    /// Bảng và ô chứa từ này.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub o: Option<(usize, usize)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KetQuaTrang {
    pub tu: Vec<Tu>,
    /// Vùng có mực mà không đọc được, hoặc chỗ đã bỏ từ.
    #[serde(default)]
    pub canh_bao: Vec<Hop>,
    #[serde(default)]
    pub bang: Vec<Bang>,
    /// Góc nghiêng của trang quét, độ.
    #[serde(default)]
    pub goc: f32,
    /// Trang nằm ngang hoặc ngược nên đã được xoay thêm chừng này phần tư vòng theo chiều kim đồng hồ trước khi đọc.
    /// Mọi tọa độ tính trên trang đã xoay.
    #[serde(skip)]
    pub xoay: i32,
}

impl KetQuaTrang {
    /// Ghi vào mỗi từ ô bảng chứa nó. Hộp của từ và của bảng phải cùng hệ tọa độ.
    pub fn gan_o(&mut self) {
        for w in &mut self.tu {
            let (x, y) = ((w.hop[0] + w.hop[2]) / 2.0, (w.hop[1] + w.hop[3]) / 2.0);
            w.o = self.bang.iter().enumerate().find_map(|(i, b)| Some((i, b.tim_o(x, y)?)));
        }
    }

    /// Đổi đơn vị mọi tọa độ, ví dụ từ điểm ảnh sang điểm in.
    pub fn doi_ti_le(&mut self, k: f32) {
        let bang = self.bang.iter_mut().flat_map(|b| std::iter::once(&mut b.hop).chain(b.o.iter_mut().map(|o| &mut o.hop)));
        for h in self.tu.iter_mut().map(|w| &mut w.hop).chain(self.canh_bao.iter_mut()).chain(bang) {
            *h = h.map(|v| v * k);
        }
    }
}

/// Vị trí các công cụ đi kèm.
#[derive(Clone, Debug)]
pub struct CongCu {
    pub tesseract: PathBuf,
    pub onnxruntime: PathBuf,
    pub pdfium: PathBuf,
    pub model: PathBuf,
}

impl CongCu {
    /// Trong bản portable mọi thứ nằm cạnh file chạy. Khi phát triển, tìm trong thư mục dự án.
    pub fn tim() -> Self {
        let canh = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
        let chon = |ds: &[PathBuf]| ds.iter().find(|p| p.exists()).map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone())).unwrap_or_else(|| ds[0].clone());
        if cfg!(windows) {
            Self {
                tesseract: chon(&[canh.join("tesseract/tesseract.exe"), "cong_cu/tesseract/tesseract.exe".into()]),
                onnxruntime: chon(&[canh.join("onnxruntime.dll"), "cong_cu/onnxruntime/onnxruntime-win-x64-1.32.0/lib/onnxruntime.dll".into()]),
                pdfium: chon(&[canh.join("pdfium.dll"), "cong_cu/pdfium/bin/pdfium.dll".into()]),
                model: chon(&[canh.join("model"), "model".into()]),
            }
        } else {
            let goc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            Self {
                tesseract: "tesseract".into(),
                onnxruntime: goc.join("cong_cu/linux/libonnxruntime.so"),
                pdfium: goc.join("cong_cu/linux/libpdfium.so"),
                model: goc.join("model"),
            }
        }
    }
}

pub struct MayDoc {
    pub cong_cu: CongCu,
    viet: vietocr::VietOcr,
    thanh: thanh::KiemThanh,
    pub luong: usize,
    pub tu_dien: chu::TuDien,
}

/// Chỗ bỏ từ mà đã nằm gần trọn trong một từ đọc được: đánh dấu chính từ đó, không khoanh thêm khung đỏ.
fn canh_bao_vao_tu(k: &mut KetQuaTrang) {
    let tu = &mut k.tu;
    k.canh_bao.retain(|c| {
        let dt = ((c[2] - c[0]) * (c[3] - c[1])).max(1.0);
        let chong = |h: &Hop| ((c[2].min(h[2]) - c[0].max(h[0])).max(0.0) * (c[3].min(h[3]) - c[1].max(h[1])).max(0.0)) / dt;
        let phu: Vec<usize> = (0..tu.len()).filter(|&i| !tu[i].c.is_empty() && chong(&tu[i].hop) > 0.05).collect();
        if phu.iter().map(|&i| chong(&tu[i].hop)).sum::<f32>() < 0.6 {
            return true;
        }
        for i in phu {
            tu[i].nghi = true;
        }
        false
    });
}

impl MayDoc {
    pub fn moi(cong_cu: CongCu, luong: usize) -> Result<Self> {
        let mt = vietocr::moi_truong(&cong_cu)?;
        let viet = vietocr::VietOcr::nap(&mt, &cong_cu, luong)?;
        let thanh = thanh::KiemThanh::nap(&mt, &cong_cu, luong)?;
        Ok(Self { cong_cu, viet, thanh, luong, tu_dien: Default::default() })
    }

    /// Đọc một trang. Trang quét ngược hoặc nằm ngang thì tự xoay lại rồi mới đọc, xem `KetQuaTrang::xoay`.
    pub fn doc_trang(&mut self, anh: &RgbImage, dpi: f32) -> Result<KetQuaTrang> {
        match self.doc_mot_chieu(anh, dpi, true)? {
            (_, Some((xoay, thang))) => Ok(KetQuaTrang { xoay, ..self.doc_mot_chieu(&thang, dpi, false)?.0 }),
            (k, None) => Ok(k),
        }
    }

    /// `do_huong`: nếu chữ đọc ra vô nghĩa thì thử các chiều khác, và trả về ảnh đã xoay thay cho kết quả.
    fn doc_mot_chieu(&mut self, anh: &RgbImage, dpi: f32, do_huong: bool) -> Result<(KetQuaTrang, Option<(i32, RgbImage)>)> {
        let t = qcf_image::lam_sach(anh, dpi);
        let dong = qcf_image::cat_dong(&t);
        let (te, vi) = std::thread::scope(|s| {
            let te = s.spawn(|| tesseract::doc(&self.cong_cu, &dong.iter().map(|d| &d.anh).collect::<Vec<_>>(), self.luong));
            let vi = self.viet.doc_dong(&dong);
            (te.join().unwrap(), vi)
        });
        let (te, vi) = (te?, vi?);
        if do_huong && huong::dang_ngo(&te) {
            if let Some(x) = huong::tim(&self.cong_cu, anh, dpi, self.luong)? {
                return Ok((KetQuaTrang::default(), Some(x)));
            }
        }
        let mut kq = KetQuaTrang::default();
        for (i, d) in dong.iter().enumerate() {
            ghep::ghep_dong(i, d, &te[i], &vi[i], &mut kq);
        }
        let ro = self.lech_dau(&dong, &mut kq)?;
        self.luot_ba(&dong, &mut kq, &ro)?;
        self.kiem_thanh(&dong, &mut kq)?;
        for w in &mut kq.tu {
            if let Some(c) = ghep::bang_hoac(&dong[w.dong], w) {
                w.c = c;
                w.nghi = true;
            }
        }
        for (i, d) in dong.iter().enumerate() {
            if d.muc >= 60 && !kq.tu.iter().any(|w| w.dong == i) {
                kq.canh_bao.push(d.o.map(|v| v as f32));
            }
        }
        canh_bao_vao_tu(&mut kq);
        chu::kiem(&mut kq, &self.tu_dien);
        kq.canh_bao.extend(t.vung_do.iter().map(|o| o.map(|v| v as f32)));
        kq.goc = t.goc;
        kq.bang = t.bang();
        kq.gan_o();
        for w in &mut kq.tu {
            w.hop = t.ve_goc(w.hop);
        }
        for h in kq.bang.iter_mut().flat_map(|b| std::iter::once(&mut b.hop).chain(b.o.iter_mut().map(|o| &mut o.hop))) {
            *h = t.ve_goc(*h);
        }
        for c in &mut kq.canh_bao {
            *c = t.ve_goc(*c);
        }
        Ok((kq, None))
    }

    /// So dấu thanh của từng từ với hình. Chỗ hình thấy dấu khác thì đổi theo hình, giữ cách đọc cũ và luôn đánh dấu để người soát.
    fn kiem_thanh(&mut self, dong: &[qcf_image::Dong], kq: &mut KetQuaTrang) -> Result<()> {
        let (viec, anh): (Vec<usize>, Vec<image::GrayImage>) = kq
            .tu
            .iter()
            .enumerate()
            .filter(|(_, w)| thanh::thanh(&w.c).is_some())
            .filter_map(|(i, w)| Some((i, ghep::cat_tu(&dong[w.dong], &w.hop)?)))
            .unzip();
        let mut ro = vec![false; kq.tu.len()];
        for (i, p) in viec.into_iter().zip(self.thanh.doc(&anh)?) {
            let w = &mut kq.tu[i];
            let khac: Vec<&str> = w.doc.iter().flat_map(|(a, b)| [a.as_str(), b.as_str()]).collect();
            match thanh::xet(&w.c, &khac, &p) {
                Some(thanh::Xet::Doi(c)) => {
                    let cu = std::mem::replace(&mut w.c, c);
                    w.doc.get_or_insert((cu.clone(), cu));
                    w.nghi = true;
                }
                Some(thanh::Xet::Ngo) => w.nghi = true,
                // Hình chỉ xác nhận dấu thanh, không xác nhận dấu câu đi kèm
                Some(thanh::Xet::Khop) => ro[i] = w.c.chars().all(char::is_alphabetic),
                None => {}
            }
        }
        for (w, ro) in kq.tu.iter_mut().zip(ro) {
            w.nghi |= !ro && w.tin.is_some_and(thanh::kem_tin);
        }
        Ok(())
    }

    /// Hai engine chỉ lệch nhau dấu thanh và hình cho thấy rõ dấu nào: chọn luôn, khỏi đọc lại. Từ vẫn được đánh dấu.
    /// Trả về từ nào đã chọn xong.
    fn lech_dau(&mut self, dong: &[qcf_image::Dong], kq: &mut KetQuaTrang) -> Result<Vec<bool>> {
        let (viec, anh): (Vec<usize>, Vec<image::GrayImage>) = kq
            .tu
            .iter()
            .enumerate()
            .filter(|(_, w)| w.doc.as_ref().is_some_and(|(a, b)| a != b && thanh::thanh(a).is_some() && thanh::thanh(b).is_some() && thanh::cung_goc(a, b)))
            .filter_map(|(i, w)| Some((i, ghep::cat_tu(&dong[w.dong], &w.hop)?)))
            .unzip();
        let mut ro = vec![false; kq.tu.len()];
        for (i, p) in viec.into_iter().zip(self.thanh.doc(&anh)?) {
            let w = &mut kq.tu[i];
            let Some((a, b)) = &w.doc else { continue };
            if let Some(c) = [a, b].into_iter().find(|c| thanh::thanh(c).is_some_and(|t| p[t] >= thanh::RO)) {
                w.c = c.clone();
                ro[i] = true;
            }
        }
        Ok(ro)
    }

    /// Đọc lại các từ lệch trên ảnh cắt sát, rồi bỏ phiếu. Từ nào đã lệch thì vẫn giữ dấu nghi.
    /// VietOCR đọc dần từng lần và dừng ngay khi các lần còn lại không thể đổi kết quả.
    fn luot_ba(&mut self, dong: &[qcf_image::Dong], kq: &mut KetQuaTrang, ro: &[bool]) -> Result<()> {
        let viec: Vec<(usize, image::GrayImage)> = kq
            .tu
            .iter()
            .enumerate()
            .filter(|(i, w)| w.doc.is_some() && !ro[*i])
            .filter_map(|(i, w)| Some((i, ghep::cat_tu(&dong[w.dong], &w.hop)?)))
            .collect();
        let to: Vec<image::GrayImage> = viec
            .iter()
            .map(|(_, a)| {
                let l = phong::doi_co(a, a.width() * 3 / 2, a.height() * 3 / 2, phong::Loc::CatmullRom);
                let mut n = image::GrayImage::from_pixel(l.width() + 20, l.height() + 20, image::Luma([255]));
                image::imageops::replace(&mut n, &l, 10, 10);
                n
            })
            .collect();
        let te = tesseract::doc(&self.cong_cu, &to.iter().collect::<Vec<_>>(), self.luong)?;
        let mut ba = vec![(String::new(), vec![]); kq.tu.len()];
        for ((i, _), t) in viec.iter().zip(&te) {
            let t3: String = t.iter().map(|w| w.c.as_str()).collect();
            ba[*i].0 = ghep::chuan_hoa(&t3);
        }
        let can = |ba: &[(String, Vec<String>)]| -> Vec<usize> {
            (0..viec.len())
                .filter(|&k| {
                    let i = viec[k].0;
                    let (t1, v1) = kq.tu[i].doc.as_ref().unwrap();
                    ghep::can_doc_them([t1, &ba[i].0], &std::iter::once(v1.as_str()).chain(ba[i].1.iter().map(String::as_str)).collect::<Vec<_>>())
                })
                .collect()
        };
        for lan in 0..2 {
            let ds = can(&ba);
            // Lần đầu đọc ảnh cắt sát; vẫn chưa ngã ngũ thì đọc thêm hai biến thể
            let anh: Vec<image::GrayImage> = ds.iter().flat_map(|&k| if lan == 0 { vec![viec[k].1.clone()] } else { ghep::bien_the(&viec[k].1).to_vec() }).collect();
            let doc = self.viet.doc_anh(&anh.iter().collect::<Vec<_>>())?;
            for (k, r) in ds.iter().zip(doc.chunks(lan + 1)) {
                ba[viec[*k].0].1.extend(r.iter().map(|v| ghep::chuan_hoa(&v.0.replace(' ', ""))));
            }
        }
        let mut giu = vec![];
        for ((mut w, (t3, v3)), ro) in std::mem::take(&mut kq.tu).into_iter().zip(ba).zip(ro) {
            if let (Some((t1, v1)), false) = (&w.doc, ro) {
                let v: Vec<&str> = std::iter::once(v1.as_str()).chain(v3.iter().map(String::as_str)).collect();
                match ghep::bo_phieu([t1, &t3], &v) {
                    Some(c) => w.c = c,
                    None => {
                        kq.canh_bao.push(w.hop);
                        continue;
                    }
                }
            }
            giu.push(w);
        }
        kq.tu = giu;
        Ok(())
    }
}

#[cfg(test)]
mod kiem {
    use super::*;

    #[test]
    fn canh_bao_trung_tu_da_doc() {
        let tu = |c: &str, x: f32| Tu { c: c.into(), hop: [x, 0.0, x + 40.0, 20.0], ..Default::default() };
        let mut k = KetQuaTrang { tu: vec![tu("ABC", 0.0), tu("PHARMA", 60.0)], canh_bao: vec![[2.0, 0.0, 15.0, 20.0], [200.0, 0.0, 230.0, 20.0]], ..Default::default() };
        canh_bao_vao_tu(&mut k);
        assert_eq!((k.canh_bao.len(), k.tu[0].nghi, k.tu[1].nghi), (1, true, false));
    }
}
