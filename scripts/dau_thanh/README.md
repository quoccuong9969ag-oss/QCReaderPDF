# Bộ kiểm dấu thanh

Mạng nhỏ (khoảng 90 nghìn tham số) nhìn ảnh cắt sát một từ và trả về một trong sáu dấu thanh. Trương Quốc Cường tự huấn luyện, không dùng model có sẵn.

- Dữ liệu: ảnh từ vẽ bằng phông tự do có đủ dấu tiếng Việt, chữ là âm tiết ghép ngẫu nhiên để mạng không học thói quen ngôn ngữ. Không dùng tài liệu thật.
- Dựng lại: `pip install jax optax onnx fonttools pillow`, rồi chạy lần lượt trong thư mục này:

```
python tim_phong.py
python sinh_anh.py hoc.npz 400000 5 ''
python sinh_anh.py kiem.npz 8000 77 ''
python huan_luyen.py hoc.npz kiem.npz m.npz 8000
python xuat_onnx.py m.npz ../../model/dau_thanh.onnx
```

File `dau_thanh.onnx` không nằm trong Git, giống các model khác.
