# Thay đổi

## 1.0.1 - 2026-12-24
- Sửa: dấu câu cuối từ như "..." hoặc dấu chấm sau ngoặc kép bị cắt khỏi ảnh nên đọc thiếu mà không báo.
- Đánh dấu thêm các từ hai engine đọc giống nhau nhưng một bên không chắc, để bắt lỗi cùng nhầm dấu (ẩ thành ầ).
- Từ điển riêng chuyển sang %APPDATA%\QCFineReaderPDF, để app chạy được từ C:\Program Files.
- Thanh cuộn ngang chỉ hiện khi cần; chữ gợi ý trong ô Tìm nằm giữa ô.

## 1.0.0 - 2026-12-24
- Bản phát hành đầu tiên, tính năng như 0.9.0.
- Thêm README và ghi rõ giới hạn đã biết.
- Chưa kiểm trên Windows 10 thật: tốc độ, RAM, thời gian mở app và giao diện.

## 0.9.0 - 2026-12-24
- Độ chính xác: nhận ≤ và ≥ từ ảnh, từ điển riêng, đánh dấu số liệu cần xác nhận. Bỏ kiểm âm tiết vì đo không có ích.
- OCR nhanh hơn khoảng hai lần, chạy trên luồng riêng, hủy được.
- Cửa sổ app: mở PDF và ảnh, soát từ nghi ngờ (F8, Enter), tìm có dấu, ảnh trang nhỏ (F4), hoàn tác.
- Trang: ghép, tách, xoay, chuyển chỗ, xóa. Luôn lưu ra file mới.
- Sửa: một dòng, cả đoạn, thêm chữ, thêm ảnh, che vùng.
- Xuất Excel, Word, TXT, giữ bảng và dấu thập phân.
- QC: trích thông tin lô có xác nhận, so kết quả với giới hạn.
- Bản portable cho Windows.

## 0.1.0 - 2026-12-24
- Lõi OCR: làm sạch ảnh, bỏ đường kẻ, tách con dấu, cắt dòng, hai engine đọc độc lập rồi ghép từng từ.
- Đọc lượt ba và bỏ phiếu cho từ lệch; mọi từ lệch đều được đánh dấu để soát.
- Lệnh `qcf ocr` (PDF, PNG, JPG) và `qcf bench-dong`.

## 0.0.1 - 2026-12-23
- Khung sáu module, script tải công cụ có kiểm SHA-256.
- Xuất VietOCR sang ONNX, sinh 200 trang mẫu tổng hợp.
- Lệnh `qcf bench` chấm lỗi ký tự, lỗi dấu, từ sai không được đánh dấu, ô bảng sót.
