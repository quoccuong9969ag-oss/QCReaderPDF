"""Dựng lại đồ thị bộ giải mã VietOCR cho nhẹ, giữ nguyên trọng số.

  gon_giai_ma.py <vietocr_giai_ma.onnx cũ> <file ra>

Khác bản xuất từ torch: mỗi lớp nhận bộ nhớ đệm riêng (bản cũ phải tách, gộp lại 6 lớp ở mỗi bước),
bỏ các phép tính cỡ mảng, và có `che` để giải mã chung các đoạn dài ngắn khác nhau.

  tok (N,), vt (1,), che (N,1,1,S), sk{i}/sv{i} (N,8,T,32), ck{i}/cv{i} (N,8,S,32) -> logit (N,V), rk{i}, rv{i}
"""
import sys
import numpy as np
import onnx
from onnx import TensorProto as T, helper as h, numpy_helper as nh


def trong_so(m):
    """Trọng số theo thứ tự dùng trong đồ thị cũ: (loại phép, mảng)."""
    ds = {t.name: nh.to_array(t) for t in m.graph.initializer}
    for n in m.graph.node:
        if n.op_type == "Constant":
            ds[n.output[0]] = nh.to_array(n.attribute[0].t)
        if n.op_type == "Cast" and n.input[0] in ds and ds[n.input[0]].dtype == np.float16:
            ds[n.output[0]] = ds[n.input[0]]
    return ds


def main(vao, ra):
    m = onnx.load(vao)
    ds = trong_so(m)
    mat, cong, chuan, bang = [], {}, [], []
    dung = {i: n for n in m.graph.node for i in n.input}
    for n in m.graph.node:
        co = [i for i in n.input if i in ds]
        if n.op_type == "MatMul" and co:
            mat.append(ds[co[0]])
            c = dung[n.output[0]]
            cong[len(mat) - 1] = next(ds[i] for i in c.input if i in ds)
        elif n.op_type == "Gemm":
            assert any(a.name == "transB" and a.i == 1 for a in n.attribute)
            mat.append(ds[n.input[1]].T)
            cong[len(mat) - 1] = ds[n.input[2]]
        elif n.op_type == "LayerNormalization":
            chuan.append((ds[n.input[1]], ds[n.input[2]]))
        elif n.op_type == "Gather" and n.input[0] in ds and ds[n.input[0]].ndim == 2:
            bang.append(ds[n.input[0]])
    # Mỗi lớp: tự chú ý 4 ma trận, chú ý chéo 2 (khóa và giá trị đã tính ở bộ mã hóa), truyền thẳng 2; cuối cùng là lớp ra chữ
    assert (len(mat), len(chuan), len(bang)) == (6 * 8 + 1, 19, 2), (len(mat), len(chuan), len(bang))
    I, N = [], []

    def so(ten, a):
        a = np.asarray(a)
        if a.dtype == np.float16:
            I.append(nh.from_array(a.astype(np.float16), ten + "_16"))
            N.append(h.make_node("Cast", [ten + "_16"], [ten], to=T.FLOAT))
        else:
            I.append(nh.from_array(a, ten))
        return ten

    def lam(phep, vao, ra, **k):
        N.append(h.make_node(phep, vao, [ra], **k))
        return ra

    can = so("can", np.float32(1 / np.sqrt(32)))
    dau, phang = so("dau", np.array([0, 8, 1, 32])), so("phang", np.array([0, 256]))

    def tuyen(x, i, ten):
        return lam("Add", [lam("MatMul", [x, so(ten + "w", mat[i])], ten + "m"), so(ten + "b", cong[i])], ten)

    def chuan_hoa(x, i, ten):
        return lam("LayerNormalization", [x, so(ten + "s", chuan[i][0]), so(ten + "d", chuan[i][1])], ten, axis=-1, epsilon=1e-5)

    def chu_y(q, k, v, ten, che=None):
        q = lam("Mul", [lam("Reshape", [q, dau], ten + "q4"), can], ten + "qs")
        a = lam("MatMul", [q, lam("Transpose", [k], ten + "kt", perm=[0, 1, 3, 2])], ten + "a")
        if che:
            a = lam("Add", [a, che], ten + "ac")
        return lam("Reshape", [lam("MatMul", [lam("Softmax", [a], ten + "p", axis=-1), v], ten + "r"), phang], ten + "f")

    x = lam("Add", [lam("Mul", [lam("Gather", [so("chu", bang[0]), "tok"], "e0"), so("nhan", np.float32(16))], "e"), lam("Gather", [so("vi_tri", bang[1]), "vt"], "pe")], "x")
    vao_, ra_ = [h.make_tensor_value_info("tok", T.INT64, ["n"]), h.make_tensor_value_info("vt", T.INT64, [1]), h.make_tensor_value_info("che", T.FLOAT, ["n", 1, 1, "s"])], []
    for i in range(6):
        k0 = 8 * i
        t = f"l{i}_"
        moi = {}
        # Thứ tự trong bản cũ: khóa, giá trị, truy vấn, ra
        for ten, j in (("k", 0), ("v", 1)):
            moi[ten] = lam("Concat", [f"s{ten}{i}", lam("Reshape", [tuyen(x, k0 + j, t + ten), dau], t + ten + "4")], f"r{ten}{i}", axis=2)
        x = chuan_hoa(lam("Add", [x, tuyen(chu_y(tuyen(x, k0 + 2, t + "q"), moi["k"], moi["v"], t + "t"), k0 + 3, t + "o")], t + "x1"), 3 * i, t + "n1")
        x = chuan_hoa(lam("Add", [x, tuyen(chu_y(tuyen(x, k0 + 4, t + "cq"), f"ck{i}", f"cv{i}", t + "c", "che"), k0 + 5, t + "co")], t + "x2"), 3 * i + 1, t + "n2")
        x = chuan_hoa(lam("Add", [x, tuyen(lam("Relu", [tuyen(x, k0 + 6, t + "f1")], t + "fr"), k0 + 7, t + "f2")], t + "x3"), 3 * i + 2, t + "n3")
        for ten, d in (("sk", "t"), ("sv", "t"), ("ck", "s"), ("cv", "s")):
            vao_.append(h.make_tensor_value_info(f"{ten}{i}", T.FLOAT, ["n", 8, d, 32]))
        ra_ += [h.make_tensor_value_info(f"r{ten}{i}", T.FLOAT, ["n", 8, "t2", 32]) for ten in "kv"]
    lam("Identity", [tuyen(chuan_hoa(x, 18, "nc"), 48, "fc")], "logit")
    ra_.insert(0, h.make_tensor_value_info("logit", T.FLOAT, ["n", mat[48].shape[1]]))
    g = h.make_graph(N, "giai_ma", vao_, ra_, I)
    k = h.make_model(g, opset_imports=[h.make_opsetid("", 17)], ir_version=8)
    onnx.checker.check_model(k)
    onnx.save(k, ra)


if __name__ == "__main__":
    main(*sys.argv[1:3])
