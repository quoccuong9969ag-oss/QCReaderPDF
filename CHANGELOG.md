# Thay đổi

## 0.1.0 - 2026-12-24
- Lõi OCR: làm sạch ảnh, bỏ đường kẻ, tách con dấu, cắt dòng, hai engine đọc độc lập rồi ghép từng từ.
- Đọc lượt ba và bỏ phiếu cho từ lệch; mọi từ lệch đều được đánh dấu để soát.
- Lệnh `qcf ocr` (PDF, PNG, JPG) và `qcf bench-dong`.

## 0.0.1 - 2026-12-23
- Khung sáu module, script tải công cụ có kiểm SHA-256.
- Xuất VietOCR sang ONNX, sinh 200 trang mẫu tổng hợp.
- Lệnh `qcf bench` chấm lỗi ký tự, lỗi dấu, từ sai không được đánh dấu, ô bảng sót.
