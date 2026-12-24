//! VietOCR (vgg_transformer) chạy bằng ONNX Runtime.
use crate::CongCu;
use anyhow::{anyhow, Context, Result};
use image::{imageops, GrayImage};
use ndarray::{Array1, Array4, Array5, ArrayD, Axis};
use ort::{environment::Environment, session::{builder::GraphOptimizationLevel, Session}, value::Tensor};
use qcf_image::{Dong, dong::LE};
use std::collections::BTreeMap;

const CAO: u32 = 32;
const RONG_TOI_DA: u32 = 512;
/// Đoạn dài hơn tỉ lệ này thì cắt, để tránh VietOCR bịa thêm từ.
const TI_LE_DOAN: i32 = 11;
const DAI_TOI_DA: usize = 128;

#[derive(Debug, Clone)]
pub struct TuV {
    pub c: String,
    /// Mép trái, mép phải ước lượng, theo ảnh dòng.
    pub x: (f32, f32),
    pub tin: f32,
}

pub struct VietOcr {
    ma_hoa: Session,
    giai_ma: Session,
    ky_tu: Vec<char>,
}

pub(crate) fn loi<E: std::fmt::Display>(e: E) -> anyhow::Error {
    anyhow!("ONNX Runtime: {e}")
}

/// Cắt dòng thành các đoạn [x0, x1) theo ảnh dòng, chỉ cắt ở khe trống.
pub fn chia_doan(d: &Dong) -> Vec<(i32, i32)> {
    let (w, h) = (d.anh.width() as i32, d.anh.height() as i32);
    let gioi_han = h * TI_LE_DOAN;
    let khe: Vec<(i32, i32)> = d.khe.iter().map(|k| (k.0 - d.o[0] + LE, k.1 - d.o[0] + LE)).collect();
    let (mut ra, mut dau) = (vec![], 0);
    while w - dau > gioi_han {
        let con = w - dau;
        // Chia đều phần còn lại để đoạn cuối không quá ngắn
        let muc_tieu = con / ((con + gioi_han - 1) / gioi_han);
        let k = khe
            .iter()
            .filter(|k| k.0 > dau + gioi_han * 35 / 100 && k.1 < dau + gioi_han && (k.1 - k.0) * 100 >= d.cao * 22)
            .max_by_key(|k| (k.1 - k.0) * 6 - ((k.0 + k.1) / 2 - dau - muc_tieu).abs());
        let k = k.or_else(|| khe.iter().filter(|k| k.0 > dau + h && k.1 < dau + gioi_han * 14 / 10).max_by_key(|k| k.1 - k.0));
        let Some(k) = k else { break };
        let x = (k.0 + k.1) / 2;
        ra.push((dau, x));
        dau = x;
    }
    ra.push((dau, w));
    ra
}

/// Môi trường ONNX Runtime: mỗi tiến trình chỉ được có một, các model dùng chung.
/// Giữ đến hết tiến trình, vì ONNX Runtime không cho tạo lại sau khi đã bỏ bộ đọc cũ.
pub(crate) fn moi_truong(cc: &CongCu) -> Result<Environment> {
    static MT: std::sync::Mutex<Option<Environment>> = std::sync::Mutex::new(None);
    let mut mt = MT.lock().unwrap_or_else(|e| e.into_inner());
    if mt.is_none() {
        *mt = Some(ort::init_from(&cc.onnxruntime).map_err(loi)?.with_telemetry(false).build().map_err(loi)?);
    }
    Ok(mt.clone().unwrap())
}

/// Mở một model trong thư mục model.
pub(crate) fn mo(mt: &Environment, cc: &CongCu, ten: &str, luong: usize) -> Result<Session> {
    Session::builder(mt)
        .map_err(loi)?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(loi)?
        .with_intra_threads(luong)
        .map_err(loi)?
        // Không quay vòng chờ việc: để CPU cho Tesseract đang chạy song song
        .with_config_entry("session.intra_op.allow_spinning", "0")
        .map_err(loi)?
        .commit_from_file(cc.model.join(ten))
        .map_err(loi)
        .with_context(|| format!("Không nạp được {ten}"))
}

impl VietOcr {
    pub(crate) fn nap(mt: &Environment, cc: &CongCu, luong: usize) -> Result<Self> {
        let ky_tu: String = serde_json::from_str(&std::fs::read_to_string(cc.model.join("vietocr_ky_tu.json"))?)?;
        Ok(Self { ma_hoa: mo(mt, cc, "vietocr_ma_hoa.onnx", luong)?, giai_ma: mo(mt, cc, "vietocr_giai_ma.onnx", luong)?, ky_tu: ky_tu.chars().collect() })
    }

    pub fn doc_dong(&mut self, dong: &[Dong]) -> Result<Vec<Vec<TuV>>> {
        let mut doan = vec![];
        for (i, d) in dong.iter().enumerate() {
            for (a, b) in chia_doan(d) {
                doan.push((i, a, imageops::crop_imm(&d.anh, a as u32, 0, (b - a) as u32, d.anh.height()).to_image()));
            }
        }
        let chu = self.doc_anh(&doan.iter().map(|d| &d.2).collect::<Vec<_>>())?;
        let mut ra = vec![vec![]; dong.len()];
        for ((i, x, a), (c, tin)) in doan.iter().zip(chu) {
            let n = c.chars().count().max(1) as f32;
            // Phần có mực của đoạn, bỏ lề
            let moi = (a.width() as f32 - 1.0) / n;
            let mut vt = 0usize;
            for t in c.split(' ') {
                let l = t.chars().count();
                if l > 0 {
                    let p = tin[vt.min(tin.len() - 1)..(vt + l).min(tin.len())].iter().cloned().fold(1.0, f32::min);
                    ra[*i].push(TuV { c: t.into(), x: (*x as f32 + vt as f32 * moi, *x as f32 + (vt + l) as f32 * moi), tin: p });
                }
                vt += l + 1;
            }
        }
        Ok(ra)
    }

    /// Đọc các ảnh, trả về chữ và độ tin của từng ký tự.
    pub fn doc_anh(&mut self, anh: &[&GrayImage]) -> Result<Vec<(String, Vec<f32>)>> {
        let mut theo_rong: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (i, a) in anh.iter().enumerate() {
            let w = (CAO as f32 * a.width() as f32 / a.height() as f32) as u32;
            theo_rong.entry((w.div_ceil(10) * 10).clamp(32, RONG_TOI_DA)).or_default().push(i);
        }
        let mut ra = vec![(String::new(), vec![]); anh.len()];
        for (w, ds) in theo_rong {
            for lo in ds.chunks(8) {
                if crate::HUY.load(std::sync::atomic::Ordering::Relaxed) {
                    anyhow::bail!(crate::DA_HUY);
                }
                let mut x = Array4::<f32>::zeros((lo.len(), 3, CAO as usize, w as usize));
                for (n, &i) in lo.iter().enumerate() {
                    let r = imageops::resize(anh[i], w, CAO, imageops::FilterType::Lanczos3);
                    for (px, py, p) in r.enumerate_pixels() {
                        for c in 0..3 {
                            x[[n, c, py as usize, px as usize]] = p.0[0] as f32 / 255.0;
                        }
                    }
                }
                for (&i, r) in lo.iter().zip(self.giai(x)?) {
                    ra[i] = r;
                }
            }
        }
        Ok(ra)
    }

    fn giai(&mut self, x: Array4<f32>) -> Result<Vec<(String, Vec<f32>)>> {
        let n = x.shape()[0];
        let r = self.ma_hoa.run(ort::inputs!["anh" => Tensor::from_array(x).map_err(loi)?]).map_err(loi)?;
        let lay = |v: &ort::value::DynValue| -> Result<ArrayD<f32>> { Ok(v.try_extract_array::<f32>().map_err(loi)?.to_owned()) };
        let ck = Tensor::from_array(lay(&r["ck"])?).map_err(loi)?;
        let cv = Tensor::from_array(lay(&r["cv"])?).map_err(loi)?;
        drop(r);
        let mut sk = Array5::<f32>::zeros((6, n, 8, 0, 32)).into_dyn();
        let mut sv = sk.clone();
        let mut tok = vec![1i64; n];
        let mut xong = vec![false; n];
        let mut ra = vec![(String::new(), vec![]); n];
        for buoc in 0..DAI_TOI_DA {
            let r = self
                .giai_ma
                .run(ort::inputs![
                    "tok" => Tensor::from_array(Array1::from(tok.clone())).map_err(loi)?,
                    "vt" => Tensor::from_array(Array1::from(vec![buoc as i64])).map_err(loi)?,
                    "sk" => Tensor::from_array(sk).map_err(loi)?,
                    "sv" => Tensor::from_array(sv).map_err(loi)?,
                    "ck" => &ck,
                    "cv" => &cv,
                ])
                .map_err(loi)?;
            let l = lay(&r["logit"])?;
            for i in 0..n {
                let h = l.index_axis(Axis(0), i);
                let (k, m) = h.iter().enumerate().fold((0, f32::MIN), |a, (j, &v)| if v > a.1 { (j, v) } else { a });
                tok[i] = k as i64;
                if xong[i] {
                    continue;
                }
                if k == 2 {
                    xong[i] = true;
                    continue;
                }
                let p = 1.0 / h.iter().map(|&v| (v - m).exp()).sum::<f32>();
                if k >= 4 && k - 4 < self.ky_tu.len() {
                    ra[i].0.push(self.ky_tu[k - 4]);
                    ra[i].1.push(p);
                }
            }
            if xong.iter().all(|&v| v) {
                break;
            }
            sk = lay(&r["sk2"])?;
            sv = lay(&r["sv2"])?;
        }
        Ok(ra)
    }
}
