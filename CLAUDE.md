# QCReaderPDF
Người viết: Trương Quốc Cường (ghi trong Cargo.toml và mục Giới thiệu của app).
App Windows 10 LTSC 21H2 64-bit, Rust + Win32, portable, chạy hoàn toàn offline.
Máy đích: Intel i3-7020U, RAM 8 GB, không có GPU rời. OCR chạy bằng CPU.
Người dùng không biết lập trình: báo cáo bằng tiếng Việt, ngắn gọn.

## Thứ tự ưu tiên khi phải chọn
1. Độ chính xác khi đọc từ, dấu tiếng Việt và số liệu.
2. Hiệu năng. Không được đánh đổi độ chính xác.
3. Giao diện gọn nhẹ nhất có thể.

## Tự làm việc
- Làm liên tục từ giai đoạn 0 đến 10. Đạt cổng tự kiểm thì sang giai đoạn sau, không hỏi.
- Tự sửa lỗi: tái hiện bằng test, tìm nguyên nhân gốc, sửa, chạy lại toàn bộ.
- Chỉ dừng để hỏi khi phải đổi kế hoạch, đổi tính năng, hoặc hạ chỉ tiêu độ chính xác.
- Không nới test, không xóa ca lỗi, không sửa bản chữ chuẩn để qua cổng.
- Sau mỗi giai đoạn, cập nhật NHAT_KY.md: đã làm gì, số đo, lỗi còn lại, việc kế tiếp.
- Chỉ đọc, ghi, xóa trong thư mục dự án và thư mục sao lưu.

## Bắt buộc
- Không ghi đè file PDF gốc. Luôn lưu ra file mới.
- App không gửi dữ liệu ra mạng.
- Không đưa tài liệu mẫu, model, DLL, file .exe vào Git. Dùng .gitignore.
- Không tự sửa số, số lô, ngày, hàm lượng. Hai engine lệch nhau thì đánh dấu.
- Vùng có chữ mà không đọc được phải có cảnh báo.
- Giữ nguyên dấu thập phân như bản gốc (0,9 và 0.9 không đổi qua lại).
- Kiểm tra giấy phép của mọi thư viện và model trước khi thêm.

## Giao diện
- Một cửa sổ, Win32 thuần, không hiệu ứng. Ribbon thấp gồm 5 tab (Cường duyệt mẫu 28/12/2026), nút có biểu tượng kèm chữ và giãn kín bề ngang; thanh kiểu chữ, vẽ, highlight chỉ hiện khi đang dùng. Mỗi file là một tab.
- Có chế độ sáng và tối. Chỉ đổi màu giao diện, trang PDF giữ nguyên màu. Màu lấy từ `hinh::mau()`, không ghi thẳng trong mã.
- Biểu tượng vẽ bằng mã trong `hinh.rs`, không kèm file ảnh hay font biểu tượng. Nút tự vẽ ở `nut.rs`, ribbon ở `cua_so/ruy.rs`, tab file ở `cua_so/tep.rs`, xử lý hàng loạt và xem dạng chữ ở `cua_so/hang.rs`, thanh thứ hai ở `cua_so/thanh.rs`.
- Không thêm thư viện giao diện. OCR chạy ở luồng riêng, có tiến độ và nút Hủy.

## Git trong lúc làm
- Chỉ commit và gắn tag trên máy. KHÔNG tạo repo GitHub, KHÔNG push trước bản cuối.
- SemVer: sửa lỗi = PATCH, tính năng = MINOR. Cập nhật CHANGELOG.md bằng tiếng Việt.
- Sau mỗi giai đoạn, tạo `git bundle` vào thư mục sao lưu ngoài dự án.

## Bản cuối v1.0.0
1. Chạy lại mọi cổng tự kiểm. Còn mục bắt buộc chưa đạt thì chưa phát hành.
2. Dùng `gh` tạo repo private QCReaderPDF, push toàn bộ commit và tag.
   Không force-push, không viết lại lịch sử.
3. Tạo Release v1.0.0 kèm file .zip portable và mã SHA-256.
4. Tải bản .zip từ Release về thư mục tạm, giải nén, chạy smoke test.
5. Chỉ khi bước 4 đạt: dọn file thừa và source trên máy, giữ lại app và runtime cần thiết.
   Không xóa thư mục `mau` và bản sao lưu.
