# Nhật ký QCFineReaderPDF

> Từ 24/12/2026 dự án làm trên cloud theo lệnh của Cường: "chuyển toàn bộ dự án lên cloud và tiếp tục hoàn thành,
> chỉ cài đặt trên máy bản final". Không còn điểm dừng giữa các giai đoạn.
> Bản lưu bền: `/mnt/project-files/qcfinereader/` (sao_luu, goi_goc, mau).

## v1.0.1: lỗi tìm thấy khi đo trên máy thật (24/12/2026)

Cài v1.0.0 lên Cuong-PC (i3-7020U, 8 GB, Windows 10 LTSC) theo lệnh "cài" của Cường, đo được:

| Chỉ tiêu | v1.0.0 trên Cuong-PC | Mốc |
| --- | --- | --- |
| Tốc độ | 18,6 đến 20,2 giây/trang (đo ngoài: 19,4 đến 21,0) | tối đa 20, xấp xỉ mốc |
| RAM khi đọc chữ | cao nhất 476 MB | 1,5 GB |
| RAM khi xem | 43,7 MB | 150 MB |
| Mở app | 0,15 đến 0,2 giây | 1 giây |

- **Số đo 0,26/1.000 của v1.0.0 quá lạc quan.** 200 trang mẫu chỉ dùng 60 câu lặp lại. Trang thử mới trên máy thật (461 từ, Times New Roman): 9 từ sai, 6 từ không được đánh dấu.
- Làm hai bộ thử mới, không đưa vào Git: 48 trang câu báo chí (26.206 từ, từ UD_Vietnamese-VTB, CC BY-SA 4.0, chỉ dùng để thử) và 8 trang khó toàn từ có dấu chồng (6.918 từ).
- Nguyên nhân 1: "..." và dấu chấm sau ngoặc kép bị coi là hạt bụi khi cắt dòng. Đã sửa trong `cat_dong`.
- Nguyên nhân 2: cả hai engine cùng nhầm dấu (ẩ thành ầ, ẳ thành ắ). Khi đó một bên thường có độ tin thấp, nên nay đánh dấu nếu Tesseract dưới 0,90 hoặc VietOCR dưới 0,60.
- Bộ thử có 4 kiểu từ dùng chữ "Ð" (U+00D0) của nguồn thay cho "Đ" (U+0110). Hai chữ in ra giống hệt nhau, nên sửa ở dữ liệu nguồn; không phải nới cổng.

| Từ sai không được đánh dấu | v1.0.0 | v1.0.1 |
| --- | --- | --- |
| 48 trang báo chí | 4,58/1.000 | 0,69/1.000 |
| 8 trang khó (đo sau khi sửa dấu câu) | 11 từ | 0 từ |
| Từ bị đánh dấu, 48 trang | khoảng 1.260 | 1.816 (6,9% số từ) |

Cổng cũ chạy lại bằng bản Windows (Wine): 200 trang có 335 lỗi ký tự, 293 từ sai, 5 từ không được đánh dấu (0,13/1.000), 0 ô bảng sót, không trang nào kém v0.1.0; từ bị đánh dấu tăng từ 3.311 lên 4.390. Thông báo lương: 1 lỗi ký tự, 0 lỗi dấu, 0 từ sai lọt.

Ngưỡng độ tin chọn trên chính hai bộ này, nên trang thật có thể khác. 18 từ còn lọt gần như đều là dấu câu.

### Đo v1.0.1 trên Cuong-PC và cài đặt (24/12/2026, 16:00)

- 8 trang thử (mỗi trang 461 từ, một nội dung vẽ bằng 8 kiểu chữ): từ sai không được đánh dấu giảm từ 23 xuống 13, tức khoảng 3,5/1.000. Bộ này CHƯA đạt mốc 1/1.000. Tổng số từ sai vẫn là 50.
- Chỗ còn lọt: cẩn thành cần, Quyển thành Quyền, phấn thành phần, đổ thành đồ, bấc thành bắc. Cả hai engine cùng đọc sai và cùng tự tin, nên không bắt được bằng độ tin.
- 17,9 đến 20,7 giây/trang; từ bị đánh dấu tăng 25%.
- Release v1.0.1 tạo bằng gh trên Cuong-PC, tải về lại khớp SHA-256. App cài ở `C:\Program Files\QCFineReaderPDF`, chạy không cần quyền quản trị; OCR trong cửa sổ, menu và từ điển riêng đều chạy đúng. Bản v1.0.0 tạm đã vào Thùng rác.

## Giai đoạn 10: phát hành v1.0.0 (24/12/2026)

- Cường ra lệnh lúc 11:16: "phát hành v1.0.0 trước, đợi lệnh rồi rồi cài trên máy". Vì vậy phát hành TRƯỚC khi chạy cổng trên máy đích, khác với kế hoạch gốc.
- Chưa kiểm trên máy đích (i3-7020U, 8 GB, Windows 10): tốc độ, RAM, thời gian mở app, giao diện. Chưa cài gì lên máy.
- Trước khi đẩy lên GitHub, thay vài mã lô, mã hàng và đoạn chữ lấy từ COA thật trong test, chú thích và kế hoạch bằng mã giả, trên toàn bộ commit. Số commit, ngày và tag giữ nguyên, nhưng mã băm commit đổi. Lịch sử gốc còn trong bản sao lưu `QCF_lich_su_goc_v0.9.0.bundle`.
- Trọng số VietOCR: không có giấy phép riêng, đang hiểu theo Apache-2.0 của kho mã gốc. Phải làm rõ trước khi chia sẻ công khai.

## Giai đoạn 2 đến 9 (v0.9.0, 24/12/2026)

Làm gộp nên chỉ gắn một tag v0.9.0. Sau lần dừng 09:11, Cường viết "làm tiếp" lúc 09:13.

Đo đủ 200 trang mẫu bằng bản Windows (chạy dưới Wine, Tesseract 5.5.6), 38.245 từ:

| Chỉ tiêu | v0.1.0 (Linux) | v0.9.0 (Windows) | Mốc |
| --- | --- | --- | --- |
| Lỗi ký tự | 462 | 335 | |
| Lỗi dấu | 36 | 35 | |
| Từ sai | 404 | 293 | |
| Từ sai không được đánh dấu | 10 (0,26/1.000) | 10 (0,26/1.000) | tối đa 1/1.000 |
| Ô bảng sót không cảnh báo | 0 | 0 | 0 |
| Từ bị đánh dấu | 3.317 | 3.311 | |

- Thông báo lương: 1 lỗi ký tự, 0 lỗi dấu, 0 từ sai lọt. Bản chuẩn Cường chưa soát.
- "Không mẫu nào kém hơn v0.1.0": so với bản đo trên Linux, 3 trang (t128, t140, t172) nhiều hơn 1 lỗi. Build v0.1.0 cho Windows rồi chạy trên cùng nền thì 3 trang này ra đúng số lỗi như v0.9.0, tức là do engine khác bản chứ không phải do mã mới. Cả 200 trang trên cùng nền Windows: v0.1.0 có 444 lỗi ký tự và 392 từ sai, v0.9.0 có 335 và 293; không trang nào kém hơn ở cả bốn số đo. ĐẠT.
- Lượt đọc ba: có ích. Bỏ nó đi thì từ sai tăng từ 293 lên 1.116 (tính lại từ kết quả đã lưu).
- Kiểm âm tiết: không bắt thêm từ sai nào trên 200 trang. Đã BỎ, đúng luật của kế hoạch.
- Tốc độ trên cloud, 2 nhân: trang 1 của thông báo từ 39,8 xuống 19,1 giây. Chưa đo trên máy đích.

Lỗi tìm thấy khi bấm thử trên cửa sổ, đã sửa và có test:

- Sửa một dòng làm mất giãn chữ của các dòng khác (PDFium ghi lại cả trang), và bỏ sót ký hiệu nhỏ như ®. Nay chỉ thay đúng phần đổi.
- Che vùng chỉ xóa chữ OCR ẩn, chữ thật bên dưới vẫn tìm được. Nay xóa hẳn chữ nằm gọn trong vùng, báo nếu chỉ che được một phần. Ảnh quét bên dưới vẫn còn.
- Bảng có tiêu đề nền tối bị mất hàng đầu; bảng sang trang không có tiêu đề bị "So giới hạn" bỏ qua mà không báo. Nay khớp cột theo vị trí trên giấy, không khớp được thì hiện dòng "Tự xem".

Chưa kiểm được trên cloud: tốc độ, RAM, mở app, giao diện trên Windows 10 thật.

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
