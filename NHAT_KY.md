# Nhật ký QCFineReaderPDF

> **ĐIỂM DỪNG: đã xong giai đoạn 0, đang chờ lệnh của Cường (23/12/2026).**
> KHÔNG bắt đầu giai đoạn 1, kể cả phần chuẩn bị, cho đến khi Cường ra lệnh.
> Lệnh này thay cho quy tắc "làm liên tục" trong CLAUDE.md và KE_HOACH.md.

## Giai đoạn 0: khung và bộ mẫu (v0.0.1, 23/12/2026)

Đã làm:

- Sáu module trong `crates/`. Năm module mới là khung; `qcf-cli` có lệnh `bench`, `qcf-ocr` có kiểu dữ liệu kết quả.
- `scripts/tai_cong_cu.ps1`: tải công cụ và model từ nguồn chính thức, kiểm SHA-256, bung vào `cong_cu/` và `model/`. Không cài gì vào hệ thống.
- `scripts/xuat_onnx.py`: xuất VietOCR sang ONNX, nhận độ rộng bất kỳ; bộ giải mã đã có bộ nhớ đệm.
- `scripts/sinh_mau.py`: 200 trang mẫu, 8 font, 150–300 dpi, có mờ, nghiêng, nhiễu, bảng, con dấu.

Số đo, chạy trên máy đích (i3-7020U, RAM 8 GB):

| Mục | Kết quả |
| --- | --- |
| Build | Đạt |
| Test | 3/3 đạt |
| Ca lỗi cài sẵn | Đúng: 11 lỗi, 2 lỗi dấu, 7 từ sai, 4 lọt, 1 ô sót |
| Cài lỗi ngẫu nhiên trên 40 trang, 7.802 từ | `bench` đếm đúng 628 lỗi, 284 lỗi dấu, 320 lọt, 308 đánh dấu |
| VietOCR ONNX so với bản Python | Trùng 60/60 đoạn, 31 độ rộng khác nhau |
| Sinh mẫu lặp lại được | Đúng, so mã SHA-256 của 2 file |

Ghi chú:

- Lần chạy đầu của ca lỗi cài sẵn báo sai vì tôi cộng nhầm tổng trong test (ghi 21, đúng là 11). Đã cộng lại bằng bảng đếm tay ở `crates/qcf-cli/tests/ca_loi/DOC.md`, không sửa bộ đo.
- Trong 60 đoạn đối chiếu, VietOCR một mình đọc đúng hoàn toàn 57. Đây không phải số đo độ chính xác của app.
- PDFium dùng bản 8179 để khớp với `pdfium-render` 0.9.8.

Chưa đo hoặc còn thiếu:

- Độ chính xác OCR, thời gian mỗi trang, RAM: chưa đo được, vì lõi OCR thuộc giai đoạn 1.
- `bench` chưa chấm được thông báo lương: bản chữ chuẩn không có tọa độ, cần cách chấm theo dòng. Bản chuẩn này Cường chưa soát.
- Mẫu tổng hợp có dấu "≤", ký tự không có trong bộ chữ VietOCR. Giai đoạn 1 phải đánh dấu các từ này.

Bản quyền: Tesseract, tessdata_best, VietOCR dùng Apache-2.0; ONNX Runtime dùng MIT; PDFium dùng BSD-3/Apache-2.0. Trọng số VietOCR không có giấy phép riêng, tạm hiểu theo repo gốc.

Thư viện dự kiến, đã dựng thử được cùng nhau: `pdfium-render` =0.9.8 (tính năng `pdfium_8179`, `image_025`, `thread_safe`), `ort` =2.0.0-rc.15 (`load-dynamic`, `api-31`), `ndarray` 0.17, `image` 0.25, `imageproc` 0.27, `rust_xlsxwriter` 0.107, `docx-rs` 0.4.

Việc kế tiếp, khi có lệnh: giai đoạn 1, lõi OCR.
