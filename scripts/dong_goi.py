"""Gom bản portable vào dong_goi/QCFineReaderPDF. Chạy sau khi build:
cargo build --release --target x86_64-pc-windows-gnu -p qcf-app -p qcf-cli
"""
import hashlib, pathlib, re, shutil, subprocess, sys, zipfile

G = pathlib.Path(__file__).resolve().parent.parent
RA = G / "dong_goi" / "QCFineReaderPDF"
BIN = G / "target" / "x86_64-pc-windows-gnu" / "release"
TES = G / "cong_cu" / "tesseract"


def phu_thuoc(p):
    s = subprocess.run(["x86_64-w64-mingw32-objdump", "-p", str(p)], capture_output=True, text=True).stdout
    return re.findall(r"DLL Name: (\S+)", s)


def chep(a, b):
    b.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(a, b)


def main():
    if RA.exists():
        shutil.rmtree(RA)
    chep(BIN / "QCFineReaderPDF.exe", RA / "QCFineReaderPDF.exe")
    chep(BIN / "qcf.exe", RA / "qcf.exe")
    chep(G / "cong_cu/pdfium/bin/pdfium.dll", RA / "pdfium.dll")
    chep(next((G / "cong_cu/onnxruntime").rglob("onnxruntime.dll")), RA / "onnxruntime.dll")
    for t in ["vie.traineddata", "vietocr_giai_ma.onnx", "vietocr_ma_hoa.onnx", "vietocr_ky_tu.json"]:
        chep(G / "model" / t, RA / "model" / t)
    # Chỉ lấy các DLL mà tesseract.exe thật sự cần
    co = {p.name.lower(): p for p in TES.glob("*.dll")}
    can, cho = {}, [TES / "tesseract.exe"]
    while cho:
        p = cho.pop()
        can[p.name.lower()] = p
        cho += [co[d.lower()] for d in phu_thuoc(p) if d.lower() in co and d.lower() not in can]
    for p in can.values():
        chep(p, RA / "tesseract" / p.name)
    shutil.copytree(G / "tai_nguyen/giay_phep", RA / "giay_phep")
    C = G / "cong_cu"
    ort = next((C / "onnxruntime").glob("onnxruntime-*"))
    for a, b in [(C / "pdfium/LICENSE", "pdfium.txt"), (ort / "LICENSE", "onnxruntime.txt"), (ort / "ThirdPartyNotices.txt", "onnxruntime_ben_thu_ba.txt"), (C / "tesseract/doc/LICENSE", "tesseract.txt"), (C / "tesseract/doc/sbom.spdx.json", "tesseract_thu_vien_kem.json"), (C / "vietocr_src/LICENSE", "vietocr.txt")]:
        chep(a, RA / "giay_phep" / b)
    shutil.copytree(C / "pdfium/licenses", RA / "giay_phep/pdfium_thu_vien_kem")
    chep(G / "tai_nguyen/font/GIAY_PHEP.txt", RA / "giay_phep/font_Liberation.txt")
    chep(G / "tai_nguyen/HUONG_DAN.txt", RA / "HUONG_DAN.txt")
    for e in ["QCFineReaderPDF.exe", "qcf.exe"]:
        la = [d for d in phu_thuoc(RA / e) if d.lower().startswith(("libgcc", "libstdc", "libwinpthread"))]
        if la:
            sys.exit(f"{e} còn phụ thuộc {la}")
    phien = re.search(r'^version = "(.+?)"', (G / "Cargo.toml").read_text(encoding="utf8"), re.M)[1]
    z = G / "dong_goi" / f"QCFineReaderPDF_v{phien}_portable.zip"
    with zipfile.ZipFile(z, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as f:
        for p in sorted(RA.rglob("*")):
            if p.is_file():
                f.write(p, p.relative_to(RA.parent))
    h = hashlib.sha256(z.read_bytes()).hexdigest()
    z.with_suffix(".zip.sha256").write_text(f"{h}  {z.name}\n")
    print(f"{z.name}: {z.stat().st_size / 1e6:.0f} MB, {len(can)} file Tesseract\n{h}")


main()
