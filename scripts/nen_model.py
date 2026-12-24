"""Lưu trọng số VietOCR ở dạng số thực 16 bit để gói nhẹ đi một nửa.

ONNX Runtime đổi lại 32 bit ngay lúc nạp, nên tốc độ và cách tính không đổi; trọng số chỉ lệch ở chữ số thứ tư.
Chạy sau xuat_onnx.py: python scripts/nen_model.py <file 32 bit> <file 16 bit>
"""
import sys
import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper


def main(vao, ra):
    m = onnx.load(vao)
    nut = []
    for t in m.graph.initializer:
        if t.data_type != TensorProto.FLOAT or np.prod(t.dims) < 1024:
            continue
        a = numpy_helper.to_array(t)
        assert np.abs(a).max() < 6e4
        ten = t.name
        t.CopyFrom(numpy_helper.from_array(a.astype(np.float16), ten + "_16"))
        nut.append(helper.make_node("Cast", [ten + "_16"], [ten], to=TensorProto.FLOAT, name="doi_" + ten))
    for n in reversed(nut):
        m.graph.node.insert(0, n)
    onnx.checker.check_model(m)
    onnx.save(m, ra)


if __name__ == "__main__":
    main(*sys.argv[1:3])
