//! Gọi tesseract.exe trên một ảnh TIFF nhiều trang, mỗi trang là một dòng chữ.
use crate::CongCu;
use anyhow::{bail, Context, Result};
use image::GrayImage;
use std::process::{Command, Stdio};
use std::io::{Cursor, Read, Write};
use std::sync::atomic::Ordering;

#[derive(Debug, Clone)]
pub struct TuT {
    pub c: String,
    /// x0, y0, x1, y1 trong ảnh dòng.
    pub hop: [f32; 4],
    pub tin: f32,
}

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

fn mot_lan(cc: &CongCu, anh: &[&GrayImage]) -> Result<Vec<Vec<TuT>>> {
    let mut tep = Cursor::new(vec![]);
    let mut t = tiff::encoder::TiffEncoder::new(&mut tep)?;
    for a in anh {
        t.write_image::<tiff::encoder::colortype::Gray8>(a.width(), a.height(), a.as_raw())?;
    }
    let tep = tep.into_inner();
    let mut l = Command::new(&cc.tesseract);
    // Ảnh đi qua ống dẫn và thư mục model là thư mục hiện hành: không để lại file tạm,
    // và tesseract.exe không phải nhận đường dẫn có dấu, thứ nó đọc sai trên Windows
    l.args(["stdin", "stdout", "--tessdata-dir", "."]).current_dir(&cc.model);
    l.args(["-l", "vie", "--oem", "1", "--psm", "7", "--dpi", "300"]);
    l.args(["-c", "tessedit_create_tsv=1"]);
    l.env("OMP_THREAD_LIMIT", "1").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        l.creation_flags(0x0800_0000); // không hiện cửa sổ lệnh
    }
    let mut con = l.spawn().with_context(|| format!("Không chạy được {}", cc.tesseract.display()))?;
    let (mut vao, mut ra1, mut ra2) = (con.stdin.take().unwrap(), con.stdout.take().unwrap(), con.stderr.take().unwrap());
    let ghi = std::thread::spawn(move || vao.write_all(&tep));
    let doc1 = std::thread::spawn(move || {
        let mut v = vec![];
        ra1.read_to_end(&mut v).map(|_| v)
    });
    let doc2 = std::thread::spawn(move || {
        let mut v = vec![];
        ra2.read_to_end(&mut v).map(|_| v)
    });
    let kq = loop {
        if let Some(k) = con.try_wait()? {
            break k;
        }
        if crate::HUY.load(Ordering::Relaxed) {
            let _ = con.kill();
            let _ = con.wait();
            bail!(crate::DA_HUY);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let (chu, bao) = (doc1.join().unwrap()?, doc2.join().unwrap()?);
    if !kq.success() || ghi.join().unwrap().is_err() {
        bail!("Tesseract lỗi: {}", String::from_utf8_lossy(&bao));
    }
    let mut ra = vec![vec![]; anh.len()];
    for d in String::from_utf8_lossy(&chu).lines() {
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
