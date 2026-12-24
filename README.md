# QCFineReaderPDF

App Windows đọc chữ bản quét tiếng Việt, đánh dấu từ chưa chắc, sửa PDF và hỗ trợ kiểm COA. Chạy hoàn toàn trên máy, không gửi dữ liệu ra mạng.

Người viết: Trương Quốc Cường

## Dùng app

Tải file `.zip` trong mục Releases, giải nén cả thư mục rồi mở `QCFineReaderPDF.exe`. Hướng dẫn nằm trong `HUONG_DAN.txt`.

## Số đo

| Chỉ tiêu | Kết quả |
| --- | --- |
| 200 trang mẫu tổng hợp, 38.245 từ | 335 lỗi ký tự, 293 từ sai |
| Từ sai không được đánh dấu, 200 trang mẫu | 0,13 trên 1.000 từ |
| Từ sai không được đánh dấu, 48 trang câu báo chí (26.206 từ) | 0,69 trên 1.000 từ |
| Ô bảng sót không cảnh báo | 0 |

200 trang đo bằng bản Windows chạy giả lập (Wine), 48 trang đo bằng bản Linux.

v1.0.0 trên máy i3-7020U, 8 GB, Windows 10: 19 đến 21 giây mỗi trang, RAM cao nhất 476 MB khi đọc chữ, mở app khoảng 0,2 giây.

## Giới hạn đã biết

- Hai bộ đọc chữ vẫn có thể cùng đọc sai một chỗ. Phải đối chiếu số liệu quan trọng với bản gốc.
- "Che một vùng" không xóa ảnh quét bên dưới, không dùng để giấu thông tin mật.
- Trọng số VietOCR không có giấy phép riêng, cần làm rõ trước khi chia sẻ công khai.

## Build

Cần Rust với target `x86_64-pc-windows-gnu`, MinGW-w64 và Python 3. Công cụ, model và tài liệu mẫu không nằm trong kho này; nguồn tải và mã SHA-256 ở `scripts/nguon_tai.json`.

```
cargo build --release --target x86_64-pc-windows-gnu -p qcf-app -p qcf-cli
python scripts/dong_goi.py
```
