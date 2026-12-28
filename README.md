# QCReaderPDF

App Windows đọc chữ bản quét tiếng Việt, đánh dấu từ chưa chắc, sửa PDF, vẽ, highlight, xử lý nhiều file một lượt và hỗ trợ kiểm COA. Chạy hoàn toàn trên máy, không gửi dữ liệu ra mạng.

Người viết: Trương Quốc Cường

## Dùng app

Tải file `.zip` trong mục Releases, giải nén cả thư mục rồi mở `QCReaderPDF.exe`. Hướng dẫn nằm trong `HUONG_DAN.txt`.

## Số đo

| Chỉ tiêu | Kết quả |
| --- | --- |
| 200 trang mẫu tổng hợp, 38.245 từ | 316 lỗi ký tự, 275 từ sai |
| Từ sai không được đánh dấu, 200 trang mẫu | 0,08 trên 1.000 từ |
| Từ sai không được đánh dấu, 48 trang câu báo chí (26.206 từ) | 0,53 trên 1.000 từ |
| Từ sai không được đánh dấu, 16 trang toàn từ dễ nhầm dấu (13.103 từ) | 0,15 trên 1.000 từ |
| Từ sai không được đánh dấu, 11 trang thử trên máy i3-7020U (bản 1.1.0) | khoảng 1,4 trên 1.000 từ |
| Ô bảng sót không cảnh báo | 0 |

200 trang đo bằng bản Windows chạy giả lập (Wine), hai bộ còn lại đo bằng bản Linux.

v1.1.0 trên máy i3-7020U, 8 GB, Windows 10: 18 đến 23 giây mỗi trang, RAM cao nhất 448 MB khi đọc chữ, mở app khoảng 0,3 giây. v1.2.0 nhanh hơn v1.1.1 khoảng 25% khi giả lập máy 2 nhân, chưa đo trên máy này.

## Giới hạn đã biết

- Hai bộ đọc chữ vẫn có thể cùng đọc sai một chỗ. Phải đối chiếu số liệu quan trọng với bản gốc.
- "Che vùng" không xóa ảnh quét bên dưới. Muốn giấu thông tin mật phải dùng "Xóa hẳn vùng".
- "Xóa hẳn vùng" biến cả trang thành ảnh và bỏ chữ ký số, mục lục, file đính kèm khỏi file mới.
- So sánh hai file chỉ tương đối: với bản quét, có thể sót chỗ bị xóa hoặc đổi nhỏ.
- Tìm trong nhiều file không thấy chữ ở trang quét chưa OCR.
- PDF có mật khẩu: file lưu ra không còn mật khẩu. Xử lý hàng loạt bỏ qua file này, phải mở riêng.
- Xử lý hàng loạt không thay cho việc soát: file lưu ra vẫn còn từ chưa chắc, app chỉ ghi số chỗ cần soát của từng file.
- Sửa PDF hỏng: phần đã mất không lấy lại được. Ảnh quét hỏng mà vẫn giải nén được thì app không báo.
- Tự xoay trang chỉ nhận góc 90, 180, 270 độ. Trang quá ít chữ hoặc quá mờ thì giữ nguyên chiều.
- Nét vẽ và highlight là một phần của trang, không phải ghi chú (annotation) của PDF. App đọc PDF khác không sửa riêng từng nét được.
- Trọng số VietOCR không có giấy phép riêng, cần làm rõ trước khi chia sẻ công khai.

## Build

Cần Rust với target `x86_64-pc-windows-gnu`, MinGW-w64 và Python 3. Công cụ, model và tài liệu mẫu không nằm trong kho này; nguồn tải và mã SHA-256 ở `scripts/nguon_tai.json`. Bộ kiểm dấu thanh tự huấn luyện, cách dựng lại ở `scripts/dau_thanh`; trọng số VietOCR nén bằng `scripts/nen_model.py`.

```
cargo build --release --target x86_64-pc-windows-gnu -p qcf-app -p qcf-cli
python scripts/dong_goi.py
```
