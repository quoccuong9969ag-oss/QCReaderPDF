"""Sinh trang mẫu tổng hợp có bản chữ chuẩn. Mỗi trang: tNNN.png + tNNN.json.

JSON: {dpi, loai, dong:[{tu:[{c, x, y, r, h}]}], o:[[x0,y0,x1,y1,chu]], bang:[hang,cot]|null}
x,y là tâm từ, tính theo điểm ảnh của ảnh đã lưu (sau khi nghiêng). Hạt giống cố định theo số trang.
"""
import json, math, random, sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

GOC = Path(__file__).resolve().parent.parent
RA = GOC / "mau_tong_hop"
CAU = [l.strip() for l in open(Path(__file__).parent / "cau_mau.txt", encoding="utf8") if l.strip()]
FONT = {"times": ("times.ttf", "timesbd.ttf"), "arial": ("arial.ttf", "arialbd.ttf"), "calibri": ("calibri.ttf", "calibrib.ttf"),
        "tahoma": ("tahoma.ttf", "tahomabd.ttf"), "verdana": ("verdana.ttf", "verdanab.ttf"), "cambria": ("cambria.ttc", "cambriab.ttf"),
        "courier": ("cour.ttf", "courbd.ttf"), "segoe": ("segoeui.ttf", "segoeuib.ttf")}
HANG = ["Vitamin C", "Paracetamol", "Magnesium Stearate", "Lactose Monohydrate", "Calcium Carbonate", "Tinh bột ngô",
        "Cellulose vi tinh thể", "Talc", "Zinc Gluconate", "Đường trắng", "Citric Acid", "Bao bì PVC"]
NSX = ["Công ty TNHH Dược phẩm An Bình", "Công ty Cổ phần Hóa chất Miền Nam", "Shandong Pharma Co., Ltd", "BASF SE", "Công ty TNHH Thực phẩm Hương Việt"]
CHI_TIEU = [("Appearance", "White powder", "Conforms"), ("Cảm quan", "Bột trắng mịn", "Đạt"), ("Assay", "{a} - {b}%", "{m}%"),
            ("Độ ẩm", "≤ {b}%", "{m}%"), ("Loss on drying", "NMT {b}%", "{m}%"), ("pH", "{a} - {b}", "{m}"),
            ("Heavy metals", "NMT 10 ppm", "< 10 ppm"), ("Tro toàn phần", "≤ {b}%", "{m}%"), ("Total plate count", "NMT 1000 cfu/g", "{n} cfu/g"),
            ("E. coli", "Negative", "Negative"), ("Nấm men, nấm mốc", "≤ 100 CFU/g", "0"), ("Số vỏ hỏng", "0", "0"), ("Khối lượng tịnh", "25 kg", "{m} kg")]
THANG = "JAN FEB MAR APR MAY JUN JUL AUG SEP OCT NOV DEC".split()


def so(r, le=None):
    v = r.choice([r.uniform(0, 10), r.uniform(10, 105)])
    s = f"{v:.{le if le is not None else r.choice([1, 2, 2, 3])}f}"
    return s.replace(".", ",") if r.random() < 0.4 else s


def ngay(r):
    d, m, y = r.randint(1, 28), r.randint(1, 12), r.randint(2024, 2029)
    return r.choice([f"{d:02}/{m:02}/{y}", f"{d:02}-{THANG[m-1]}-{y}", f"{y}/{m:02}/{d:02}", f"{y}-{m:02}-{d:02}", f"{d:02}.{m:02}.{y}"])


def lo(r):
    return r.choice([f"IN{r.randint(100000, 999999)}", f"{r.randint(20, 29)}{r.randint(1, 12):02}{r.randint(1, 999):03}",
                     f"LOT{r.randint(1000, 9999)}{r.choice('ABCDEFGH')}", f"{r.choice('ABCXYZ')}{r.randint(10, 99)}-{r.randint(1000, 9999)}"])


class Trang:
    def __init__(s, r, k):
        s.r = r
        s.k = k  # điểm ảnh / pt
        s.W, s.H = round(595 * k), round(842 * k)
        s.im = Image.new("RGB", (s.W, s.H), "white")
        s.d = ImageDraw.Draw(s.im)
        s.dong, s.o, s.bang = [], [], None
        s.ho = r.choice(list(FONT))
        s.nho = {}

    def f(s, co, dam=False):
        key = (co, dam)
        if key not in s.nho:
            s.nho[key] = ImageFont.truetype("C:/Windows/Fonts/" + FONT[s.ho][dam], round(co * s.k))
        return s.nho[key]

    def ve_dong(s, x, y, tu, f):
        ds = []
        for t in tu:
            b = s.d.textbbox((x, y), t, font=f)
            s.d.text((x, y), t, font=f, fill=s.muc)
            ds.append({"c": t, "x": (b[0] + b[2]) / 2, "y": (b[1] + b[3]) / 2, "r": b[2] - b[0], "h": b[3] - b[1]})
            x += s.d.textlength(t + " ", font=f)
        s.dong.append({"tu": ds})

    def doan(s, x, y, rong, chu, co, dam=False, giua=False):
        f, dong = s.f(co, dam), []
        for t in chu.split():
            if dong and s.d.textlength(" ".join(dong + [t]), font=f) > rong:
                s.ve_dong(x, y, dong, f); y += co * 1.45 * s.k; dong = []
            dong.append(t)
        xx = x + (rong - s.d.textlength(" ".join(dong), font=f)) / 2 if giua else x
        s.ve_dong(xx, y, dong, f)
        return y + co * 1.45 * s.k

    def ve_bang(s, x, y, rong, hang, ti_le, co):
        f, fb = s.f(co), s.f(co, True)
        cot = [x + rong * sum(ti_le[:i]) for i in range(len(ti_le) + 1)]
        cao, net, dem = co * 1.9 * s.k, max(1, round(s.r.choice([0.5, 0.75, 1.0]) * s.k)), 5 * s.k
        for i, h in enumerate(hang):
            for j, t in enumerate(h):
                ff = fb if i == 0 else f
                l = s.d.textlength(t, font=ff)
                assert l < cot[j + 1] - cot[j] - 4 * s.k, t
                xx = cot[j] + dem if j == 0 or s.r.random() < .5 else (cot[j] + cot[j + 1] - l) / 2
                s.ve_dong(xx, y + i * cao + co * 0.35 * s.k, t.split(), ff)
                s.o.append([cot[j], y + i * cao, cot[j + 1], y + (i + 1) * cao, t])
        day = y + len(hang) * cao
        for i in range(len(hang) + 1):
            s.d.line([(cot[0], y + i * cao), (cot[-1], y + i * cao)], fill=s.muc, width=net)
        for c in cot:
            s.d.line([(c, y), (c, day)], fill=s.muc, width=net)
        s.bang = [len(hang), len(ti_le)]
        return day


def sinh(so_trang):
    r = random.Random(20261223 + so_trang)
    loai = ["van_ban", "van_ban", "bang", "bieu_mau"][so_trang % 4]
    dpi = r.choice([150, 200, 200, 300, 300, 300])
    k = 300 / 72
    t = Trang(r, k)
    m = r.randint(0, 60); t.muc = (m, m, m)
    le, rong = 55 * k, 485 * k
    co = r.choice([10.5, 11, 12, 13])
    y = t.doan(le, 45 * k, rong, r.choice(["THÔNG BÁO", "PHIẾU KIỂM NGHIỆM", "BIÊN BẢN GIAO NHẬN HÀNG HÓA", "CERTIFICATE OF ANALYSIS", "QUY ĐỊNH NỘI BỘ"]), 15, True, True)
    y += 8 * k
    if loai == "van_ban":
        for i, c in enumerate(r.sample(CAU, r.randint(9, 14))):
            if r.random() < .3: c = f"{i + 1}. {c}"
            elif r.random() < .2: c = "- " + c
            if r.random() < .3: c += f" Số tiền: {r.randint(1, 99)}.{r.randint(0, 999):03}.000 đồng, tỷ lệ {so(r, 1)}%."
            y = t.doan(le, y, rong, c, co) + r.choice([2, 5]) * k
            if y > 760 * k: break
    else:
        for n, v in [("Tên hàng:", r.choice(HANG)), ("Số lô:", lo(r)), ("Ngày sản xuất:", ngay(r)), ("Hạn dùng:", ngay(r)), ("Nhà sản xuất:", r.choice(NSX))]:
            y = t.doan(le, y, rong, n + " " + v, co)
        y += 10 * k
        if loai == "bang":
            hang = [("STT", "Chỉ tiêu", "Tiêu chuẩn", "Kết quả")]
            for i, (a, b, c) in enumerate(r.sample(CHI_TIEU, r.randint(7, 12))):
                lo_, hi = sorted((so(r, 1), so(r, 1)), key=lambda z: float(z.replace(",", ".")))
                g = dict(a=lo_, b=hi, m=so(r), n=r.randint(1, 999))
                hang.append((str(i + 1), a.format(**g), b.format(**g), c.format(**g)))
            y = t.ve_bang(le, y, rong, hang, [.09, .37, .30, .24], min(co, 11)) + 14 * k
        for c in r.sample(CAU, 3 if loai == "bang" else 7):
            y = t.doan(le, y, rong, c, co) + 3 * k
    dau = r.random() < .25
    if dau:
        lop = Image.new("RGBA", t.im.size, (0, 0, 0, 0)); d = ImageDraw.Draw(lop)
        cx, cy, R = r.uniform(.55, .8) * t.W, min(y + 10 * k, 740 * k), 48 * k
        mau = (200, 30, 40, 150)
        d.ellipse([cx - R, cy - R, cx + R, cy + R], outline=mau, width=round(2.2 * k))
        d.ellipse([cx - R * .68, cy - R * .68, cx + R * .68, cy + R * .68], outline=mau, width=round(k))
        d.regular_polygon((cx, cy, R * .25), 5, fill=mau)
        t.im = Image.alpha_composite(t.im.convert("RGBA"), lop).convert("RGB")
    # Suy giảm: nghiêng, về dpi, mờ, nhiễu, JPEG
    goc = r.choice([0, 0, r.uniform(-1.8, 1.8), r.uniform(-.7, .7)])
    im = t.im.rotate(goc, Image.BICUBIC, fillcolor="white")
    tl = dpi / 300
    im = im.resize((round(t.W * tl), round(t.H * tl)), Image.LANCZOS)
    mo = r.choice([0, 0, .5, .8]) * (dpi / 200)
    if mo: im = im.filter(ImageFilter.GaussianBlur(mo))
    a = np.asarray(im).astype(np.float32)
    rg = np.random.default_rng(so_trang)
    nen = r.choice([0, 0, 8, 18])
    a = a * (255 - nen) / 255 + rg.normal(0, r.choice([0, 3, 7]), a.shape[:2])[..., None]
    im = Image.fromarray(a.clip(0, 255).astype(np.uint8))
    if r.random() < .5: im = im.convert("L")
    c, s_ = math.cos(math.radians(goc)), math.sin(math.radians(goc))

    def quay(x, y):
        dx, dy = x - t.W / 2, y - t.H / 2
        return round((t.W / 2 + c * dx + s_ * dy) * tl, 1), round((t.H / 2 - s_ * dx + c * dy) * tl, 1)
    for d in t.dong:
        for w in d["tu"]:
            w["x"], w["y"] = quay(w["x"], w["y"]); w["r"] = round(w["r"] * tl, 1); w["h"] = round(w["h"] * tl, 1)
    o = [[*quay(q[0], q[1]), *quay(q[2], q[3]), q[4]] for q in t.o]
    ten = f"t{so_trang:03}"
    im.save(RA / f"{ten}.png", dpi=(dpi, dpi))
    json.dump({"dpi": dpi, "loai": loai, "font": t.ho, "goc": round(goc, 3), "dau": dau, "mo": mo, "dong": t.dong, "o": o, "bang": t.bang},
              open(RA / f"{ten}.json", "w", encoding="utf8"), ensure_ascii=False)


if __name__ == "__main__":
    a, b = int(sys.argv[1]), int(sys.argv[2])
    RA.mkdir(exist_ok=True)
    for i in range(a, b): sinh(i)
