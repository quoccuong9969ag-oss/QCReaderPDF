//! Nhúng biểu tượng, manifest và thông tin phiên bản vào file .exe.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=tai_nguyen");
    if env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let ra = PathBuf::from(env::var("OUT_DIR").unwrap());
    let goc = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("tai_nguyen");
    let v = env::var("CARGO_PKG_VERSION").unwrap();
    let so = v.split(['.', '-']).take(3).collect::<Vec<_>>().join(",");
    let d = |t: &str| goc.join(t).display().to_string().replace('\\', "/");
    let rc = format!(
        "#pragma code_page(65001)\n1 ICON \"{}\"\n1 24 \"{}\"\n1 VERSIONINFO\nFILEVERSION {so},0\nPRODUCTVERSION {so},0\nBEGIN\nBLOCK \"StringFileInfo\"\nBEGIN\nBLOCK \"042A04B0\"\nBEGIN\n\
         VALUE \"ProductName\", \"QCFineReaderPDF\"\nVALUE \"FileDescription\", \"QCFineReaderPDF\"\nVALUE \"CompanyName\", \"Trương Quốc Cường\"\nVALUE \"FileVersion\", \"{v}\"\nVALUE \"ProductVersion\", \"{v}\"\nEND\nEND\nBLOCK \"VarFileInfo\"\nBEGIN\nVALUE \"Translation\", 0x042A, 1200\nEND\nEND\n",
        d("app.ico"),
        d("app.manifest")
    );
    let (f, o) = (ra.join("app.rc"), ra.join("app.res.o"));
    fs::write(&f, rc).unwrap();
    let windres = env::var("WINDRES").unwrap_or_else(|_| if cfg!(windows) { "windres".into() } else { "x86_64-w64-mingw32-windres".into() });
    let kq = Command::new(&windres).arg(&f).arg("-O").arg("coff").arg("-o").arg(&o).status();
    assert!(kq.is_ok_and(|s| s.success()), "Không chạy được {windres}");
    println!("cargo:rustc-link-arg-bins={}", o.display());
}
