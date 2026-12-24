"""Tạo bộ font nhúng cho phần sửa PDF từ Liberation (OFL 1.1): bỏ ký tự không dùng, đổi tên theo yêu cầu của giấy phép."""
import sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont
NGUON = Path(sys.argv[1] if len(sys.argv) > 1 else "/usr/share/fonts/truetype/liberation")
RA = Path(__file__).resolve().parent.parent / "tai_nguyen/font"
MA = [*range(0x20, 0x7F), *range(0xA0, 0x250), *range(0x300, 0x30A), 0x323, *range(0x370, 0x400), *range(0x1E00, 0x1F00), *range(0x2010, 0x2060),
      *range(0x2070, 0x20CF), 0x2103, 0x2116, 0x2122, *range(0x2190, 0x2196), 0x2202, 0x2206, 0x220F, 0x2211, 0x2212, 0x221A, 0x221E, 0x222B, 0x2248, 0x2260, 0x2264, 0x2265, 0x25A0, 0x25CF]
for goc, moi in (("Sans", "Sans"), ("Serif", "Serif"), ("Mono", "Mono")):
    for kieu in ("Regular", "Bold", "Italic", "BoldItalic"):
        f = TTFont(NGUON / f"Liberation{goc}-{kieu}.ttf")
        o = subset.Options(); o.name_IDs = ["*"]; o.hinting = False; o.layout_features = []; o.notdef_outline = True
        s = subset.Subsetter(o); s.populate(unicodes=MA); s.subset(f)
        for r in f["name"].names:
            if r.nameID in (1, 3, 4, 6, 16):
                t = f"QCF {moi}" if r.nameID in (1, 16) else (f"QCF{moi}-{kieu}" if r.nameID in (3, 6) else f"QCF {moi} {kieu}")
                f["name"].setName(t, r.nameID, r.platformID, r.platEncID, r.langID)
        f.save(RA / f"QCF{moi}-{kieu}.ttf")
