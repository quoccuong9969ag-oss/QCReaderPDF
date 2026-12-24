"""Xuất VietOCR vgg_transformer sang ONNX, độ rộng dòng bất kỳ, giải mã có bộ nhớ đệm.

  vietocr_ma_hoa.onnx: anh (N,3,32,W) -> ck, cv (6,N,8,S,32)
  vietocr_giai_ma.onnx: tok (N,), vt (1,), sk/sv (6,N,8,T,32), ck, cv -> logit (N,V), sk2, sv2.
    App dùng bản đã qua gon_giai_ma.py (cùng trọng số, đồ thị chạy nhanh hơn), không dùng thẳng file này.
"""
import json, math, sys
from pathlib import Path
import torch, yaml
from torch import nn
import torch.nn.functional as F

GOC = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(GOC / "cong_cu" / "vietocr_src"))
from vietocr.model.backbone.vgg import Vgg

H, D, DK = 8, 256, 32


def cau_hinh():
    c = yaml.safe_load(open(GOC / "cong_cu/vietocr_src/config/base.yml", encoding="utf8"))
    c.update(yaml.safe_load(open(GOC / "cong_cu/vietocr_src/config/vgg-transformer.yml", encoding="utf8")))
    return c


def tach(x):  # N,T,D -> N,H,T,DK
    return x.reshape(x.shape[0], -1, H, DK).transpose(1, 2)


def attn(q, k, v, mask=None):
    a = torch.matmul(q, k.transpose(-1, -2)) / math.sqrt(DK)
    if mask is not None:
        a = a + mask
    return torch.matmul(torch.softmax(a, -1), v).transpose(1, 2).flatten(2)


class Chu_y(nn.Module):
    def __init__(s):
        super().__init__()
        s.q, s.k, s.v, s.o = (nn.Linear(D, D) for _ in range(4))

    def nap(s, sd, p):
        for i, m in enumerate((s.q, s.k, s.v)):
            m.weight.data = sd[p + "in_proj_weight"][i * D:(i + 1) * D].clone()
            m.bias.data = sd[p + "in_proj_bias"][i * D:(i + 1) * D].clone()
        s.o.weight.data, s.o.bias.data = sd[p + "out_proj.weight"], sd[p + "out_proj.bias"]


def nap_lop(m, sd, p):
    m.weight.data, m.bias.data = sd[p + "weight"], sd[p + "bias"]


class Lop(nn.Module):
    def __init__(s, giai_ma):
        super().__init__()
        s.a = Chu_y()
        s.n1, s.n2 = nn.LayerNorm(D), nn.LayerNorm(D)
        s.f1, s.f2 = nn.Linear(D, 2048), nn.Linear(2048, D)
        s.giai_ma = giai_ma
        if giai_ma:
            s.c, s.n3 = Chu_y(), nn.LayerNorm(D)

    def nap(s, sd, p):
        s.a.nap(sd, p + "self_attn.")
        nap_lop(s.n1, sd, p + "norm1."); nap_lop(s.n2, sd, p + "norm2.")
        nap_lop(s.f1, sd, p + "linear1."); nap_lop(s.f2, sd, p + "linear2.")
        if s.giai_ma:
            s.c.nap(sd, p + "multihead_attn."); nap_lop(s.n3, sd, p + "norm3.")


class MaHoa(nn.Module):
    def __init__(s, sd, cfg):
        super().__init__()
        s.cnn = Vgg(cfg["backbone"], cfg["cnn"]["ss"], cfg["cnn"]["ks"], cfg["cnn"]["hidden"], pretrained=False)
        s.cnn.load_state_dict({k[len("cnn.model."):]: v for k, v in sd.items() if k.startswith("cnn.model.")})
        s.lop = nn.ModuleList(Lop(False) for _ in range(6))
        for i, l in enumerate(s.lop):
            l.nap(sd, f"transformer.transformer.encoder.layers.{i}.")
        s.norm = nn.LayerNorm(D); nap_lop(s.norm, sd, "transformer.transformer.encoder.norm.")
        s.ck, s.cv = nn.ModuleList(), nn.ModuleList()
        for i in range(6):
            c = Chu_y(); c.nap(sd, f"transformer.transformer.decoder.layers.{i}.multihead_attn.")
            s.ck.append(c.k); s.cv.append(c.v)
        s.register_buffer("pe", sd["transformer.pos_enc.pe"].transpose(0, 1).clone())

    def forward(s, anh):
        # Như Vgg.forward nhưng không dùng trục âm trong permute (ONNX không nhận)
        x = s.cnn.last_conv_1x1(s.cnn.features(anh)).transpose(2, 3).flatten(2).transpose(1, 2) * math.sqrt(D)
        x = x + s.pe[:, : x.shape[1]]
        for l in s.lop:
            x = l.n1(x + l.a.o(attn(tach(l.a.q(x)), tach(l.a.k(x)), tach(l.a.v(x)))))
            x = l.n2(x + l.f2(F.relu(l.f1(x))))
        x = s.norm(x)
        return torch.stack([tach(k(x)) for k in s.ck]), torch.stack([tach(v(x)) for v in s.cv])


class GiaiMa(nn.Module):
    def __init__(s, sd):
        super().__init__()
        s.emb = nn.Embedding(*sd["transformer.embed_tgt.weight"].shape)
        s.emb.weight.data = sd["transformer.embed_tgt.weight"]
        s.lop = nn.ModuleList(Lop(True) for _ in range(6))
        for i, l in enumerate(s.lop):
            l.nap(sd, f"transformer.transformer.decoder.layers.{i}.")
        s.norm = nn.LayerNorm(D); nap_lop(s.norm, sd, "transformer.transformer.decoder.norm.")
        s.fc = nn.Linear(D, sd["transformer.fc.weight"].shape[0]); nap_lop(s.fc, sd, "transformer.fc.")
        s.register_buffer("pe", sd["transformer.pos_enc.pe"][:, 0].clone())

    def forward(s, tok, vt, sk, sv, ck, cv):
        x = (s.emb(tok) * math.sqrt(D) + s.pe[vt]).unsqueeze(1)
        nk, nv = [], []
        for i, l in enumerate(s.lop):
            k = torch.cat([sk[i], tach(l.a.k(x))], 2); v = torch.cat([sv[i], tach(l.a.v(x))], 2)
            nk.append(k); nv.append(v)
            x = l.n1(x + l.a.o(attn(tach(l.a.q(x)), k, v)))
            x = l.n2(x + l.c.o(attn(tach(l.c.q(x)), ck[i], cv[i])))
            x = l.n3(x + l.f2(F.relu(l.f1(x))))
        return s.fc(s.norm(x[:, 0])), torch.stack(nk), torch.stack(nv)


def main():
    cfg = cau_hinh()
    sd = torch.load(GOC / "tai_ve/vgg_transformer.pth", map_location="cpu", weights_only=True)
    mh, gm = MaHoa(sd, cfg).eval(), GiaiMa(sd).eval()
    ra = GOC / "model"
    with torch.no_grad():
        anh = torch.rand(2, 3, 32, 160)
        ck, cv = mh(anh)
        torch.onnx.export(mh, (anh,), str(ra / "vietocr_ma_hoa.onnx"), dynamo=False, opset_version=17,
                          input_names=["anh"], output_names=["ck", "cv"],
                          dynamic_axes={"anh": {0: "n", 3: "w"}, "ck": {1: "n", 3: "s"}, "cv": {1: "n", 3: "s"}})
        sk = torch.zeros(6, 2, H, 3, DK)
        torch.onnx.export(gm, (torch.tensor([1, 1]), torch.tensor([3]), sk, sk, ck, cv),
                          str(ra / "vietocr_giai_ma.onnx"), dynamo=False, opset_version=17,
                          input_names=["tok", "vt", "sk", "sv", "ck", "cv"], output_names=["logit", "sk2", "sv2"],
                          dynamic_axes={"tok": {0: "n"}, "sk": {1: "n", 3: "t"}, "sv": {1: "n", 3: "t"},
                                        "ck": {1: "n", 3: "s"}, "cv": {1: "n", 3: "s"},
                                        "logit": {0: "n"}, "sk2": {1: "n", 3: "t2"}, "sv2": {1: "n", 3: "t2"}})
    json.dump(cfg["vocab"], open(ra / "vietocr_ky_tu.json", "w", encoding="utf8"), ensure_ascii=False)


if __name__ == "__main__":
    main()
