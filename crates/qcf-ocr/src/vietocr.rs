//! VietOCR (vgg_transformer) chạy bằng ONNX Runtime.
use crate::CongCu;
use anyhow::{anyhow, bail, Context, Result};
use image::{imageops, GrayImage};
use ndarray::Array4;
use ort::{environment::Environment, session::{builder::GraphOptimizationLevel, Session, SessionInputValue}, value::{DynValue, Tensor}};
use qcf_image::{dong::LE, phong, Dong};
use std::{borrow::Cow, collections::BTreeMap};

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
        // Không quay vòng chờ việc: để CPU cho Tesseract và luồng giải mã đang chạy song song
        .with_config_entry("session.intra_op.allow_spinning", "0")
        .map_err(loi)?
        .commit_from_file(cc.model.join(ten))
        .map_err(loi)
        .with_context(|| format!("Không nạp được {ten}"))
}

impl VietOcr {
    pub(crate) fn nap(mt: &Environment, cc: &CongCu, luong: usize) -> Result<Self> {
        let ky_tu: String = serde_json::from_str(&std::fs::read_to_string(cc.model.join("vietocr_ky_tu.json"))?)?;
        // Giải mã là nhiều phép nhân nhỏ, chia luồng còn chậm hơn chạy một luồng
        Ok(Self { ma_hoa: mo(mt, cc, "vietocr_ma_hoa.onnx", luong)?, giai_ma: mo(mt, cc, "vietocr_giai_ma.onnx", 1)?, ky_tu: ky_tu.chars().collect() })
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
    /// Bộ mã hóa chạy ở luồng này, bộ giải mã chạy ở luồng riêng: đoạn sau đang mã hóa thì đoạn trước đã giải mã.
    pub fn doc_anh(&mut self, anh: &[&GrayImage]) -> Result<Vec<(String, Vec<f32>)>> {
        let mut theo_rong: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (i, a) in anh.iter().enumerate() {
            let w = (CAO as f32 * a.width() as f32 / a.height() as f32) as u32;
            theo_rong.entry((w.div_ceil(10) * 10).clamp(32, RONG_TOI_DA)).or_default().push(i);
        }
        let Self { ma_hoa, giai_ma, ky_tu } = self;
        std::thread::scope(|s| {
            let (gui, nhan) = std::sync::mpsc::sync_channel::<Vec<MaHoa>>(0);
            let giai = s.spawn(move || -> Result<Vec<(usize, Chu)>> {
                let mut ra = vec![];
                for nhom in nhan {
                    giai_nhom(giai_ma, ky_tu, nhom, &mut ra)?;
                }
                Ok(ra)
            });
            let ma = (|| -> Result<()> {
                let (mut nhom, mut so) = (vec![], 0);
                for (w, ds) in theo_rong {
                    for lo in ds.chunks(LO_MA_HOA) {
                        kiem_huy()?;
                        let mut x = Array4::<f32>::zeros((lo.len(), 3, CAO as usize, w as usize));
                        for (n, &i) in lo.iter().enumerate() {
                            let r = phong::doi_co(anh[i], w, CAO, phong::Loc::Lanczos3);
                            for (px, py, p) in r.enumerate_pixels() {
                                for c in 0..3 {
                                    x[[n, c, py as usize, px as usize]] = p.0[0] as f32 / 255.0;
                                }
                            }
                        }
                        let mut r = ma_hoa.run(ort::inputs!["anh" => Tensor::from_array(x).map_err(loi)?]).map_err(loi)?;
                        let mut lay = |ten: &str| r.remove(ten).context("Bộ mã hóa thiếu đầu ra");
                        nhom.push(MaHoa { ds: lo.to_vec(), k: lay("ck")?, v: lay("cv")? });
                        so += lo.len();
                        if so >= NHOM_GIAI_MA {
                            so = 0;
                            // Luồng giải mã đã dừng vì lỗi thì thôi, lỗi được lấy ở dưới
                            if gui.send(std::mem::take(&mut nhom)).is_err() {
                                return Ok(());
                            }
                        }
                    }
                }
                let _ = gui.send(nhom);
                Ok(())
            })();
            drop(gui);
            let ds = giai.join().unwrap();
            ma?;
            let mut ra = vec![Chu::default(); anh.len()];
            for (i, c) in ds? {
                ra[i] = c;
            }
            Ok(ra)
        })
    }
}

/// Số đoạn mã hóa một lượt, và số đoạn gom lại để giải mã chung. Gom nhiều hơn không nhanh thêm mà tốn RAM.
const LO_MA_HOA: usize = 4;
const NHOM_GIAI_MA: usize = 8;
/// Số lớp của bộ giải mã, số đầu chú ý, cỡ mỗi đầu.
const LOP: usize = 6;
const DAU: usize = 8;
const CO_DAU: usize = 32;

type Chu = (String, Vec<f32>);

/// Đầu ra bộ mã hóa cho một lô đoạn cùng độ rộng: khóa và giá trị (6, N, 8, S, 32).
struct MaHoa {
    ds: Vec<usize>,
    k: DynValue,
    v: DynValue,
}

fn kiem_huy() -> Result<()> {
    if crate::HUY.load(std::sync::atomic::Ordering::Relaxed) {
        bail!(crate::DA_HUY);
    }
    Ok(())
}

fn mang(co: [usize; 4], d: Vec<f32>) -> Result<DynValue> {
    Ok(Tensor::from_array((co, d)).map_err(loi)?.into_dyn())
}

/// Chỉ giữ các hàng `giu` của bộ nhớ đệm (N, 8, T, 32).
fn loc(v: &DynValue, giu: &[usize]) -> Result<DynValue> {
    let (co, d) = v.try_extract_tensor::<f32>().map_err(loi)?;
    let hang = d.len() / co[0] as usize;
    let moi = giu.iter().flat_map(|&i| &d[i * hang..(i + 1) * hang]).copied().collect();
    mang([giu.len(), DAU, co[2] as usize, CO_DAU], moi)
}

/// Giải mã chung các đoạn dài ngắn khác nhau. Đoạn ngắn được đệm thêm và che phần đệm, nên kết quả như khi đọc riêng.
fn giai_nhom(giai_ma: &mut Session, ky_tu: &[char], nhom: Vec<MaHoa>, ra: &mut Vec<(usize, Chu)>) -> Result<()> {
    let dai = |m: &MaHoa| m.k.shape()[3] as usize;
    let s = nhom.iter().map(dai).max().unwrap_or(0);
    let mut hang: Vec<usize> = nhom.iter().flat_map(|m| m.ds.clone()).collect();
    if hang.is_empty() {
        return Ok(());
    }
    // Bộ nhớ của từng lớp: khóa và giá trị từ hình (cố định), khóa và giá trị của chữ đã viết (dài thêm mỗi bước)
    let (mut hinh, mut viet) = (vec![], vec![]);
    for lop in 0..LOP {
        for la_k in [true, false] {
            let mut d = vec![0f32; hang.len() * DAU * s * CO_DAU];
            let mut dich = d.chunks_exact_mut(s * CO_DAU);
            for m in &nhom {
                let (_, g) = if la_k { &m.k } else { &m.v }.try_extract_tensor::<f32>().map_err(loi)?;
                let (mot, lop_co) = (dai(m) * CO_DAU, m.ds.len() * DAU * dai(m) * CO_DAU);
                for (a, b) in g[lop * lop_co..(lop + 1) * lop_co].chunks_exact(mot).zip(&mut dich) {
                    b[..mot].copy_from_slice(a);
                }
            }
            hinh.push(mang([hang.len(), DAU, s, CO_DAU], d)?);
            viet.push(mang([hang.len(), DAU, 0, CO_DAU], vec![])?);
        }
    }
    let mut che: Vec<Vec<f32>> = nhom.iter().flat_map(|m| m.ds.iter().map(|_| (0..s).map(|x| if x < dai(m) { 0.0 } else { -1e9 }).collect())).collect();
    drop(nhom);

    let mut tok = vec![1i64; hang.len()];
    let mut chu = vec![Chu::default(); hang.len()];
    let mut xong = vec![false; hang.len()];
    let mut mat_na = mang([hang.len(), 1, 1, s], che.concat())?;
    for buoc in 0..DAI_TOI_DA {
        kiem_huy()?;
        let mut vao: Vec<(Cow<str>, SessionInputValue)> = vec![
            ("tok".into(), Tensor::from_array(([tok.len()], tok.clone())).map_err(loi)?.into()),
            ("vt".into(), Tensor::from_array(([1], vec![buoc as i64])).map_err(loi)?.into()),
            ("che".into(), (&mat_na).into()),
        ];
        for i in 0..LOP {
            vao.push((format!("ck{i}").into(), (&hinh[2 * i]).into()));
            vao.push((format!("cv{i}").into(), (&hinh[2 * i + 1]).into()));
            vao.push((format!("sk{i}").into(), (&viet[2 * i]).into()));
            vao.push((format!("sv{i}").into(), (&viet[2 * i + 1]).into()));
        }
        let mut r = giai_ma.run(vao).map_err(loi)?;
        {
            let (co, l) = r["logit"].try_extract_tensor::<f32>().map_err(loi)?;
            for (i, h) in l.chunks_exact(co[1] as usize).enumerate() {
                let (k, m) = h.iter().enumerate().fold((0, f32::MIN), |a, (j, &v)| if v > a.1 { (j, v) } else { a });
                tok[i] = k as i64;
                if xong[i] || k == 2 {
                    xong[i] = true;
                    continue;
                }
                let p = 1.0 / h.iter().map(|&v| (v - m).exp()).sum::<f32>();
                if k >= 4 && k - 4 < ky_tu.len() {
                    chu[i].0.push(ky_tu[k - 4]);
                    chu[i].1.push(p);
                }
            }
        }
        let moi = (0..LOP).flat_map(|i| [format!("rk{i}"), format!("rv{i}")]).map(|t| r.remove(t).context("Bộ giải mã thiếu đầu ra")).collect::<Result<Vec<_>>>()?;
        drop(r);
        viet = moi;
        let con = xong.iter().filter(|x| !**x).count();
        if con == 0 {
            break;
        }
        // Bỏ các đoạn đã đọc hết khi đủ nhiều, khỏi tính thừa
        if con * 4 <= xong.len() * 3 {
            let giu: Vec<usize> = (0..xong.len()).filter(|&i| !xong[i]).collect();
            for i in (0..xong.len()).rev().filter(|&i| xong[i]) {
                ra.push((hang[i], std::mem::take(&mut chu[i])));
            }
            for v in hinh.iter_mut().chain(&mut viet) {
                *v = loc(v, &giu)?;
            }
            (tok, hang, chu, che) = (giu.iter().map(|&i| tok[i]).collect(), giu.iter().map(|&i| hang[i]).collect(), giu.iter().map(|&i| std::mem::take(&mut chu[i])).collect(), giu.iter().map(|&i| std::mem::take(&mut che[i])).collect());
            xong = vec![false; giu.len()];
            mat_na = mang([giu.len(), 1, 1, s], che.concat())?;
        }
    }
    ra.extend(hang.into_iter().zip(chu));
    Ok(())
}

#[cfg(test)]
mod kiem {
    use super::*;
    use image::Luma;

    #[test]
    fn giai_ma_chung_trung_voi_doc_rieng() {
        let cc = CongCu::tim();
        let mut v = VietOcr::nap(&moi_truong(&cc).unwrap(), &cc, 2).unwrap();
        let font = ab_glyph::FontRef::try_from_slice(include_bytes!("../../../tai_nguyen/font/QCFSans-Regular.ttf")).unwrap();
        let cau = ["Quyển", "cẩn thận", "Kết quả kiểm nghiệm nguyên liệu", "độ ẩm", "Phòng đảm bảo chất lượng", "nhẵn", "hàm lượng nước", "Tổng tạp chất", "và", "Người kiểm nghiệm ký tên"];
        let anh: Vec<GrayImage> = cau
            .iter()
            .map(|c| {
                let (w, _) = imageproc::drawing::text_size(40.0, &font, c);
                let mut a = GrayImage::from_pixel(w + 12, 56, Luma([255]));
                imageproc::drawing::draw_text_mut(&mut a, Luma([0]), 6, 6, 40.0, &font, c);
                a
            })
            .collect();
        let chung = v.doc_anh(&anh.iter().collect::<Vec<_>>()).unwrap();
        for ((a, c), (chu, tin)) in anh.iter().zip(cau).zip(&chung) {
            let rieng = v.doc_anh(&[a]).unwrap().remove(0);
            assert_eq!(chu, &rieng.0);
            // VietOCR một mình đọc nhầm dấu hai từ này; bộ kiểm dấu lo việc đó, không thuộc test này
            assert!(chu == c || matches!(c, "cẩn thận" | "nhẵn"), "{c}: {chu}");
            assert!(tin.len() == c.chars().count() && tin.iter().zip(&rieng.1).all(|(a, b)| (a - b).abs() < 1e-3), "{c}: {tin:?} {:?}", rieng.1);
        }
        assert!(v.doc_anh(&[]).unwrap().is_empty());
    }
}
