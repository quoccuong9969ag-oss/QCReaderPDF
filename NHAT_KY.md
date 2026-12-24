# Nhật ký QCFineReaderPDF

> Từ 24/12/2026 dự án làm trên cloud theo lệnh của Cường: "chuyển toàn bộ dự án lên cloud và tiếp tục hoàn thành,
> chỉ cài đặt trên máy bản final". Không còn điểm dừng giữa các giai đoạn.
> Bản lưu bền: `/mnt/project-files/qcfinereader/` (sao_luu, goi_goc, mau).

## Điểm dừng (24/12/2026, 09:11 giờ Việt Nam)

Dừng theo tin của Cường do điều phối chuyển lại. Chưa gắn tag v0.2.0 trở đi, chưa đưa lên GitHub, chưa cài trên Cuong-PC.

Đã viết xong và qua test tự động: sửa/ghép/tách/xoay PDF, sửa đoạn, nhận dạng bảng (50/50 bảng mẫu), xuất Excel/Word/TXT, tính năng QC, cửa sổ app, đóng gói portable.

Số đo:

- v0.1.0 trên đủ 200 trang mẫu: 38.245 từ, 462 lỗi ký tự, 0,26 từ sai lọt trên 1.000 từ, 0 ô bảng sót không cảnh báo.
- Bản Windows chạy dưới Wine, Tesseract 5.5.6: thông báo lương 1 lỗi ký tự, 0 lỗi dấu, 0 từ sai lọt.
- Hai nhân CPU trên cloud: trang 1 của thông báo từ 39,8 xuống 19,1 giây. Chưa đo trên máy đích.
- Đo lại 200 trang bằng bản Windows: DỞ, mới 86 trang. Tổng 86 trang, 16533 từ, 75201 ký tự / Lỗi ký tự: 136, trong đó lỗi dấu: 17 / Từ sai: 129, không được đánh dấu: 6 (0.36/1.000 từ) / Từ bị đánh dấu: 1354; ô bảng sót không cảnh báo: 0

Đã bấm thử trên cửa sổ (Wine): mở file, OCR, F8, Enter, cột ảnh trang, mở ô sửa một dòng.

Việc dở, làm tiếp theo thứ tự:

1. Bấm thử nốt: ghi dòng sửa, sửa đoạn, thêm chữ/ảnh, che, trang, tìm, lưu, xuất, thông tin lô, so giới hạn.
2. Chạy lại đủ 200 trang bằng bản mới nhất (đã thêm: cảnh báo trùng từ đã đọc thì đánh dấu từ), so từng trang với v0.1.0.
3. Kiểm âm tiết chưa bắt thêm lỗi nào trên khoảng 75 trang mẫu: theo kế hoạch phải chứng minh có ích, không thì bỏ. Lượt ba cũng chưa có số đo riêng.
4. Tên hàng của một COA thật chưa trích lại sau lần sửa cuối.
5. Gắn tag, cập nhật CHANGELOG cho các giai đoạn 2-9, rồi giai đoạn 10.

Ghi chú: Wine bị lỗi "free(): invalid pointer" vì biến môi trường của container; chạy bằng `env -i` thì được. PDFium gọi thẳng qua `libloading`, đã bỏ `pdfium-render`. Dùng `windows-sys` và GDI thay cho Direct2D để gọn hơn.

## Giai đoạn 1: lõi OCR (v0.1.0, 24/12/2026)

Đã làm:

- `qcf-image`: làm thẳng, tách con dấu (đỏ và xám), đảo mảng nền tối, bỏ đường kẻ, cắt dòng theo mực, gắn dấu thanh vào đúng dòng.
- `qcf-ocr`: Tesseract đọc mọi dòng trong một lần gọi (TIFF nhiều trang), VietOCR đọc theo đoạn ngắn, ghép từng từ theo luật trong kế hoạch.
- Lượt đọc ba (thuộc giai đoạn 2) làm sớm, vì thiếu nó thì thông báo lương không đạt mốc lỗi dấu.
- `qcf ocr` và `qcf bench-dong` (chấm bản chuẩn không có tọa độ).

Số đo thông báo lương, trên cloud (Linux, Tesseract 5.3.4, 4 nhân), bản chuẩn Cường chưa soát:

| Chỉ tiêu | Mốc | Đo được |
| --- | --- | --- |
| Tổng lỗi ký tự | tối đa 8 | 3 |
| Lỗi dấu | tối đa 1 | 1 ("thai" thành "thải", do hạt bụi trên chữ a) |
| Từ sai không được đánh dấu | 0 | 0 |
| Từ phải soát trên cả tài liệu | không có mốc | 96/753 |

Lưu ý khi đọc số này:

- Bản chuẩn chỉ gồm dòng tiếng Việt (1.687 ký tự); mốc cũ đo trên 1.804 ký tự nên phạm vi không trùng hẳn. Dòng tiếng Anh, công thức và chữ viết tay chưa chấm.
- `bench-dong` ghép mỗi dòng chuẩn với mảnh dòng có ít lỗi nhất. Từ thiếu nằm trong một từ đã đánh dấu (hai từ bị dính) được tính là đã đánh dấu.
- Luật và ngưỡng được chỉnh khi nhìn chính thông báo này, nên 3 lỗi là số lạc quan. Bộ mẫu tổng hợp mới cho biết mức chung.
- Chưa chạy với Tesseract 5.5.6 cho Windows, chưa đo trên máy đích.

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
