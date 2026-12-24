//! Gọi tesseract.exe trên một tệp TIFF nhiều trang, mỗi trang là một dòng chữ.
use crate::CongCu;
use anyhow::{bail, Context, Result};
use image::GrayImage;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, Clone)]
pub struct TuT {
    pub c: String,
    /// x0, y0, x1, y1 trong ảnh dòng.
    pub hop: [f32; 4],
    pub tin: f32,
}

static SO: AtomicU32 = AtomicU32::new(0);

pub fn doc(cc: &CongCu, anh: &[&GrayImage], luong: usize) -> Result<Vec<Vec<TuT>>> {
    if anh.is_empty() {
        return Ok(vec![]);
    }
    let n = luong.clamp(1, anh.len());
    // Chia đều theo diện tích, dòng thứ i vào nhóm i % n
    let nhom: Vec<Vec<usize>> = (0..n).map(|k| (k..anh.len()).step_by(n).collect()).collect();
    let kq = std::thread::scope(|s| {
        let v: Vec<_> = nhom.iter().map(|g| s.spawn(move || mot_lan(cc, &g.iter().map(|&i| anh[i]).collect::<Vec<_>>()))).collect();
        v.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
    });
    let mut ra = vec![vec![]; anh.len()];
    for (g, r) in nhom.iter().zip(kq) {
        for (&i, d) in g.iter().zip(r?) {
            ra[i] = d;
        }
    }
    Ok(ra)
}

struct XoaKhiXong(std::path::PathBuf);
impl Drop for XoaKhiXong {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn mot_lan(cc: &CongCu, anh: &[&GrayImage]) -> Result<Vec<Vec<TuT>>> {
    let tep = XoaKhiXong(std::env::temp_dir().join(format!("qcf_{}_{}.tif", std::process::id(), SO.fetch_add(1, Ordering::Relaxed))));
    {
        let f = std::io::BufWriter::new(std::fs::File::create(&tep.0)?);
        let mut t = tiff::encoder::TiffEncoder::new(f)?;
        for a in anh {
            t.write_image::<tiff::encoder::colortype::Gray8>(a.width(), a.height(), a.as_raw())?;
        }
    }
    let mut l = Command::new(&cc.tesseract);
    l.arg(&tep.0).arg("stdout").arg("--tessdata-dir").arg(&cc.model);
    l.args(["-l", "vie", "--oem", "1", "--psm", "7", "--dpi", "300"]);
    l.args(["-c", "tessedit_create_tsv=1"]);
    l.env("OMP_THREAD_LIMIT", "1").stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        l.creation_flags(0x0800_0000); // không hiện cửa sổ lệnh
    }
    let r = l.output().with_context(|| format!("Không chạy được {}", cc.tesseract.display()))?;
    if !r.status.success() {
        bail!("Tesseract lỗi: {}", String::from_utf8_lossy(&r.stderr));
    }
    let mut ra = vec![vec![]; anh.len()];
    for d in String::from_utf8_lossy(&r.stdout).lines() {
        let c: Vec<&str> = d.split('\t').collect();
        if c.len() < 12 || c[0] != "5" || c[11].trim().is_empty() {
            continue;
        }
        let so = |i: usize| c[i].parse::<f32>().unwrap_or(0.0);
        let trang = so(1) as usize;
        if trang >= 1 && trang <= ra.len() {
            ra[trang - 1].push(TuT { c: c[11].trim().to_string(), hop: [so(6), so(7), so(6) + so(8), so(7) + so(9)], tin: so(10) });
        }
    }
    Ok(ra)
}
