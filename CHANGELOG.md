# Thay đổi

## 1.6.1 - 2026-12-28
- Sửa: chuyển sang tab khác khi đang OCR rồi quay lại thì thanh trạng thái vẫn ghi "Đang OCR" dù đã xong, và khung Soát chữ không hiện từ cần soát.
- Sửa: chữ dòng dưới của nút bị cắt chân ở tỉ lệ màn hình 150%.
- Sửa: vệt trắng ở tiêu đề danh sách Xử lý hàng loạt khi dùng giao diện tối.

## 1.6.0 - 2026-12-28
- Giao diện mới dạng ribbon, vẫn là Win32 thuần: 5 tab Tệp, Trang chủ, Chỉnh sửa, Xem và trang, OCR và công cụ. Thu gọn được bằng Ctrl+F1.
- Thêm chế độ sáng và tối, app nhớ lựa chọn. Trang PDF giữ nguyên màu.
- Mở nhiều file cùng lúc, mỗi file một tab. OCR vẫn chạy khi chuyển sang tab khác. Kết quả so sánh hai file mở ở tab mới.
- Thêm Xử lý hàng loạt: chọn nhiều file, app OCR lần lượt và lưu từng file thành PDF mới có đuôi _ocr. Không ghi đè file nào.
- Thêm Xoay cách xem: xoay trang trên màn hình, file không đổi.
- Thêm Xem dạng chữ (Ctrl+6): đọc và chép chữ của cả tài liệu.
- Sửa: ô sửa một dòng che mất đầu dòng khi dòng dài; giờ ô tự xuống dòng và cao thêm.
- Sửa: bấm Esc khi đang kéo nét vẽ làm chuột không bấm được nút nào.
- Sửa: thoáng hiện vệt màu khi chuyển giữa Highlight và Vẽ.
- Phần đọc chữ OCR không đổi.

## 1.5.0 - 2026-12-27
- Giao diện mới, vẫn là Win32 thuần: mỗi nút và mỗi mục menu có biểu tượng, nút có chú thích và phím tắt khi rê chuột. Phóng to, thu nhỏ và số trang nằm ở thanh dưới. Cửa sổ hẹp thì nút chỉ còn biểu tượng.
- Khi sửa hoặc thêm chữ, đổi được font (font có tiếng Việt đang cài trên máy), cỡ, đậm, nghiêng, màu. Font được nhúng vào file nên máy khác mở vẫn đúng.
- Bản quét: đổi kiểu thì cả dòng được viết lại. Dòng còn từ chưa soát thì app yêu cầu soát trước.
- Thêm Highlight: kéo qua chữ, phần tô ôm sát dòng; có 6 màu và màu tự chọn.
- Thêm Vẽ: bút, đường thẳng, mũi tên, khung, elip, tẩy; đổi màu và độ dày nét. Tẩy chỉ xóa nét vẽ và highlight, không đụng tới nội dung.
- Hoàn tác được tới 100 nét vẽ.
- Phần đọc chữ OCR không đổi.

## 1.4.0 - 2026-12-27
- Sửa chữ trên bản quét chỉ thay những từ bị đổi. Các từ khác trong dòng giữ nguyên ảnh quét, nên từ OCR đọc sai không còn hiện lên trang. Chữ mới lấy font, cỡ, nét đậm, màu và độ nghiêng gần giống dòng đó.
- Mở TIFF nhiều trang ra đủ mọi trang (trước đây chỉ lấy trang đầu). Ảnh JPG và TIFF được xoay đúng chiều ghi trong file.
- OCR tự nhận trang quét ngược hoặc nằm ngang, xoay lại rồi báo đã xoay trang nào.
- Mở được PDF có mật khẩu. File lưu ra không còn mật khẩu, app có nhắc.
- Thêm "Sửa file PDF hỏng" trong Công cụ. Khi mở file hỏng bình thường, app cũng tự thử sửa. App báo phần nào mất hoặc có thể thiếu; file gốc giữ nguyên.
- Sửa: chép chữ từ file đã lưu bị lặp ở những dòng vừa sửa.
- Vẽ lại sạch khung bên phải khi đổi từ soát chữ sang Tìm trong nhiều file.
- Kết quả OCR của trang đúng chiều giữ như 1.3.1.

## 1.3.1 - 2026-12-26
- Cuộn, phóng to và mở cột ảnh trang không còn làm cửa sổ khựng với bản quét. Trang kế được vẽ sẵn; khi phóng to, hình cũ hiện tạm rồi nét dần.
- Ô Tìm (Ctrl+F) không còn làm cửa sổ đứng với file dài: kết quả hiện dần và số trang đã tìm có ở thanh trạng thái.
- Mở file dài nhanh hơn: trang đầu hiện ngay, số trang cần OCR hiện sau.
- Hoàn tác tốn ít RAM hơn với file lớn: giữ tối đa 200 MB, ít nhất 3 bước. File thường vẫn giữ 10 bước.
- Phần đọc chữ OCR không đổi.

## 1.3.0 - 2026-12-25
- Thêm "Xóa hẳn một vùng (thông tin mật)" trong Sửa: xóa cả ảnh lẫn chữ của vùng chọn, không khôi phục được từ file mới. App báo nếu mã số vừa xóa còn ở chỗ khác trong file.
- Thêm "Tìm trong nhiều file" trong Công cụ: tìm một thư mục và các thư mục con, gõ không dấu cũng ra chữ có dấu. App liệt kê file còn trang quét chưa OCR.
- Thêm "So sánh với file khác" trong Công cụ: tạo PDF đặt hai bản cạnh nhau, tô chỗ khác nhau. Kết quả chỉ tương đối.
- Ô Tìm (Ctrl+F) cũng nhận chữ gõ không dấu.

## 1.2.0 - 2026-12-25
- Đổi tên app thành QCReaderPDF. Từ điển riêng của bản cũ được chép sang tự động, file cũ giữ nguyên. PDF do bản cũ lưu vẫn mở lại được đủ kết quả.
- OCR nhanh hơn khoảng 25% khi giả lập máy 2 nhân, RAM khi đọc giảm từ khoảng 550 xuống 430 MB. Chữ đọc được và chỗ tô vàng giữ như 1.1.1.
- File chạy nhẹ hơn, từ 10,8 xuống 6,2 MB.
- Mở và cuộn file nhiều trang nhẹ hơn.

## 1.1.1 - 2026-12-24
- Sửa: để app nghỉ hơn 90 giây rồi bấm OCR lại thì báo lỗi "only one environment is allowed per process" và không đọc được trang nào.
- Sửa: mở lại PDF do app đã lưu thì app coi là chưa OCR và không tìm được chữ. Nay mở lại tìm được ngay, còn nguyên các chỗ tô vàng và bảng để soát tiếp.
- Tìm được cả chữ trong lớp chữ ẩn do phần mềm khác hoặc bản app cũ ghi.
- Sửa: số chỗ chưa soát trong hộp cảnh báo khi xuất khác với thanh trạng thái.
- Độ chính xác OCR giữ như 1.1.0.

## 1.1.0 - 2026-12-24
- Thêm bộ kiểm dấu thanh: nhìn hình từng từ để bắt lỗi cả hai engine cùng nhầm dấu (cẩn thành cần, Quyển thành Quyền). Chỗ nào sửa theo hình vẫn tô vàng để soát.
- Tô vàng ít hơn: từ mà hình đã xác nhận đúng dấu thì không còn tô chỉ vì một engine kém chắc.
- Sửa: dòng rất ngắn chỉ có chữ thấp (như "xứ.") bị mất dấu thanh và dấu câu.
- Gói nhẹ hơn: trọng số VietOCR lưu 16 bit, file chạy gọn hơn, bỏ công cụ dòng lệnh khỏi gói.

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
