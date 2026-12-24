"""Đối chiếu ONNX với bản Python gốc của VietOCR trên các đoạn cắt từ mẫu tổng hợp. Dùng: so_doan

Cần file giải mã do xuat_onnx.py ghi ra, đặt ở tai_ve/vietocr_giai_ma.onnx (file trong model/ đã qua gon_giai_ma.py, đầu vào khác)."""
import json, sys, time
from pathlib import Path
import numpy as np, onnxruntime as ort, torch
from PIL import Image
GOC = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(GOC / "cong_cu/vietocr_src"), str(GOC / "scripts")]
from vietocr.model.transformerocr import VietOCR
from vietocr.model.vocab import Vocab
from vietocr.tool.translate import translate, process_input
from xuat_onnx import cau_hinh

cfg = cau_hinh(); cfg["cnn"] = dict(cfg["cnn"], pretrained=False)
vocab = Vocab(cfg["vocab"])
goc = VietOCR(len(vocab), cfg["backbone"], cfg["cnn"], cfg["transformer"], "transformer")
goc.load_state_dict(torch.load(GOC / "tai_ve/vgg_transformer.pth", map_location="cpu", weights_only=True)); goc.eval()
mh = ort.InferenceSession(str(GOC / "model/vietocr_ma_hoa.onnx")); gm = ort.InferenceSession(str(GOC / "tai_ve/vietocr_giai_ma.onnx"))

def doc_onnx(x):
    ck, cv = mh.run(None, {"anh": x}); sk = sv = np.zeros((6, 1, 8, 0, 32), np.float32); ids = [1]
    while len(ids) <= 129 and ids[-1] != 2:
        l, sk, sv = gm.run(None, {"tok": np.array([ids[-1]]), "vt": np.array([len(ids) - 1]), "sk": sk, "sv": sv, "ck": ck, "cv": cv})
        ids.append(int(l[0].argmax()))
    return ids

n, khop, dung, tg, to, rong = int(sys.argv[1]), 0, 0, 0, 0, set()
for i in range(n):
    p = GOC / f"mau_tong_hop/t{i * 7 % 200:03}"
    j = json.load(open(f"{p}.json", encoding="utf8")); im = Image.open(f"{p}.png").convert("RGB")
    ws = j["dong"][(i * 5 + 1) % len(j["dong"])]["tu"][: 1 + i % 9]
    h = max(w["h"] for w in ws)
    im = im.crop((ws[0]["x"] - ws[0]["r"] / 2 - 3, min(w["y"] - w["h"] / 2 for w in ws) - .15 * h, ws[-1]["x"] + ws[-1]["r"] / 2 + 3, max(w["y"] + w["h"] / 2 for w in ws) + .15 * h))
    x = process_input(im, 32, 32, 512); rong.add(x.shape[-1])
    t = time.time(); a = translate(x, goc)[0][0].tolist(); tg += time.time() - t
    t = time.time(); b = doc_onnx(x.numpy()); to += time.time() - t
    khop += vocab.decode(a) == vocab.decode(b); dung += vocab.decode(b) == " ".join(w["c"] for w in ws)
print(f"khop {khop}/{n}; dung chuan {dung}/{n}; so do rong {len(rong)}; python {tg:.1f}s onnx {to:.1f}s")
