//! OCR một trang: hai engine đọc độc lập, ghép từng từ, đánh dấu chỗ lệch.
use anyhow::Result;
use image::RgbImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub mod ghep;
pub mod tesseract;
pub mod vietocr;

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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KetQuaTrang {
    pub tu: Vec<Tu>,
    /// Vùng có mực mà không đọc được, hoặc chỗ đã bỏ từ.
    #[serde(default)]
    pub canh_bao: Vec<Hop>,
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
        let chon = |ds: &[PathBuf]| ds.iter().find(|p| p.exists()).cloned().unwrap_or_else(|| ds[0].clone());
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
    pub luong: usize,
}

impl MayDoc {
    pub fn moi(cong_cu: CongCu, luong: usize) -> Result<Self> {
        let viet = vietocr::VietOcr::nap(&cong_cu, luong)?;
        Ok(Self { cong_cu, viet, luong })
    }

    pub fn doc_trang(&mut self, anh: &RgbImage, dpi: f32) -> Result<KetQuaTrang> {
        let t = qcf_image::lam_sach(anh, dpi);
        let dong = qcf_image::cat_dong(&t);
        let (te, vi) = std::thread::scope(|s| {
            let te = s.spawn(|| tesseract::doc(&self.cong_cu, &dong.iter().map(|d| &d.anh).collect::<Vec<_>>(), self.luong));
            let vi = self.viet.doc_dong(&dong);
            (te.join().unwrap(), vi)
        });
        let (te, vi) = (te?, vi?);
        let mut kq = KetQuaTrang::default();
        for (i, d) in dong.iter().enumerate() {
            ghep::ghep_dong(i, d, &te[i], &vi[i], &mut kq);
        }
        self.luot_ba(&dong, &mut kq)?;
        for (i, d) in dong.iter().enumerate() {
            if d.muc >= 60 && !kq.tu.iter().any(|w| w.dong == i) {
                kq.canh_bao.push(d.o.map(|v| v as f32));
            }
        }
        kq.canh_bao.extend(t.vung_do.iter().map(|o| o.map(|v| v as f32)));
        for w in &mut kq.tu {
            w.hop = t.ve_goc(w.hop);
        }
        for c in &mut kq.canh_bao {
            *c = t.ve_goc(*c);
        }
        Ok(kq)
    }

    /// Đọc lại các từ lệch trên ảnh cắt sát, rồi bỏ phiếu. Từ nào đã lệch thì vẫn giữ dấu nghi.
    fn luot_ba(&mut self, dong: &[qcf_image::Dong], kq: &mut KetQuaTrang) -> Result<()> {
        let viec: Vec<(usize, image::GrayImage)> = kq
            .tu
            .iter()
            .enumerate()
            .filter(|(_, w)| w.doc.is_some())
            .filter_map(|(i, w)| Some((i, ghep::cat_tu(&dong[w.dong], &w.hop)?)))
            .collect();
        if let Some(d) = std::env::var_os("QCF_CAT") {
            for (i, a) in &viec {
                let _ = a.save(Path::new(&d).join(format!("{i:04}.png")));
            }
        }
        let to: Vec<image::GrayImage> = viec
            .iter()
            .map(|(_, a)| {
                let l = image::imageops::resize(a, a.width() * 3 / 2, a.height() * 3 / 2, image::imageops::FilterType::CatmullRom);
                let mut n = image::GrayImage::from_pixel(l.width() + 20, l.height() + 20, image::Luma([255]));
                image::imageops::replace(&mut n, &l, 10, 10);
                n
            })
            .collect();
        let (te, vi) = std::thread::scope(|s| {
            let te = s.spawn(|| tesseract::doc(&self.cong_cu, &to.iter().collect::<Vec<_>>(), self.luong));
            let them: Vec<_> = viec.iter().map(|v| ghep::bien_the(&v.1)).collect();
            let vi = self.viet.doc_anh(&viec.iter().zip(&them).flat_map(|(v, b)| [&v.1, &b[0], &b[1]]).collect::<Vec<_>>());
            (te.join().unwrap(), vi)
        });
        let (te, vi) = (te?, vi?);
        let mut ba = vec![(String::new(), vec![]); kq.tu.len()];
        for (k, (i, _)) in viec.iter().enumerate() {
            let t3: String = te[k].iter().map(|w| w.c.as_str()).collect();
            ba[*i] = (ghep::chuan_hoa(&t3), vi[k * 3..k * 3 + 3].iter().map(|v| ghep::chuan_hoa(&v.0.replace(' ', ""))).collect());
        }
        let mut giu = vec![];
        for (mut w, (t3, v3)) in std::mem::take(&mut kq.tu).into_iter().zip(ba) {
            if let Some((t1, v1)) = &w.doc {
                if std::env::var_os("QCF_XEM").is_some() {
                    eprintln!("T1={t1}  V1={v1}  T3={t3}  V3={v3:?}");
                }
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
