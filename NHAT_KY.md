# Nhật ký QCReaderPDF (trước 1.2.0 tên là QCFineReaderPDF)

> Từ 24/12/2026 dự án làm trên cloud theo lệnh của Cường: "chuyển toàn bộ dự án lên cloud và tiếp tục hoàn thành,
> chỉ cài đặt trên máy bản final". Không còn điểm dừng giữa các giai đoạn.
> Bản lưu bền: `/mnt/project-files/qcfinereader/` (sao_luu, goi_goc, mau).

## v1.6.1: sửa lỗi thấy trên Windows thật (28/12/2026)

- Đã cài 1.6.0 trên máy đích và thử bằng file tự tạo: nhiều tab, thả 3 file (giả lập), hàng loạt, xoay xem, xem chữ, highlight, vẽ, lưu đều đúng. OCR một trang sạch khoảng 5 giây, RAM cao nhất khoảng 413 MB.
- Lời báo tiến độ bị cất theo tab: nay `nhan_tien_do` đánh dấu để không cất, và tab bị che nhận lời báo xong của chính nó. Tab bị che có trang mới đọc xong thì lúc quay lại mở sẵn chỗ cần soát đầu tiên.
- Chữ trên nút lớn đặt theo chiều cao thật của font, không theo số cố định.
- Còn lại: ở giao diện tối, hộp hỏi Yes/No vẫn nền trắng (của Windows) và chữ gợi ý trong ô tìm hơi mờ; câu dài ở thanh trạng thái bị cắt khi cửa sổ nhỏ.

## v1.6.0: ribbon, sáng/tối, nhiều tab, xử lý hàng loạt (28/12/2026)

Cường gửi ảnh ribbon mẫu, chọn thêm "Mở nhiều file bằng tab, Xử lý hàng loạt, rotate view, text viewer". Bản mẫu 1 bị góp ý còn cao và trống bên phải; bản mẫu 2 được "ok duyệt".

- `ruy.rs`: ribbon và thanh tiêu đề tự vẽ. `tep.rs`: mỗi tab giữ một `Loi` riêng; kết quả OCR về đúng tab nhờ số của tài liệu. `hang.rs`: khung hàng loạt và xem dạng chữ. Một luồng OCR dùng chung, nên hàng loạt và OCR từng file không chạy cùng lúc.
- Xoay cách xem chỉ đổi phép chiếu lúc vẽ. Bấm sửa chữ thì trang về chiều gốc; vẽ và highlight dùng được khi đang xoay.
- Thử: `cargo test` của qcf-pdf và qcf-app đạt. Trên Wine đã bấm: 14 tab, chuyển và đóng tab, đóng khi chưa lưu, hàng loạt có file hỏng, file có mật khẩu và file đã có chữ, thoát khi đang chạy hàng loạt, so sánh ra tab mới, cả hai chế độ màu. File gốc không đổi (so md5).
- Hoàn tác hết thì app vẫn coi file là chưa lưu và vẫn hỏi khi đóng.
- Chưa thử: kéo thả nhiều file một lúc, và toàn bộ bản này trên Windows thật (thanh cuộn, menu, ô chọn màu tối chỉ thấy đúng ở đó).

## v1.5.0: giao diện có biểu tượng, đổi kiểu chữ, vẽ và highlight (27/12/2026)

- Giao diện: nút và biểu tượng tự vẽ bằng mã (`hinh.rs`, `nut.rs`), không thêm thư viện, không kèm ảnh. File exe tăng từ 8,25 lên 8,43 MB.
- Font của máy được cắt còn đúng những chữ đã dùng rồi nhúng vào PDF (`cat_font.rs`). Font cấm nhúng thì app từ chối.
- Nét vẽ mang dấu riêng "QCFVe" trong nội dung trang, nhờ vậy tẩy chỉ xóa nét do app vẽ, kể cả sau khi lưu và mở lại.
- Thử: `cargo test` của qcf-pdf và qcf-app đạt. Đã bấm tay các tính năng mới và OCR trên Wine ở 96 dpi, cửa sổ rộng và hẹp; ở 144 dpi chỉ xem cửa sổ và thanh highlight.
- Lỗi tìm ra và đã sửa khi bấm thử: chọn cỡ chữ bằng phím mũi tên bị nhận sớm; màu bị tắt khi chuyển từ Sửa sang Highlight; thanh kiểu chữ chồng lên nút Xong ở cửa sổ hẹp; trang nhảy khi thanh hiện ra.
- Chưa thử trên Windows thật: biểu tượng trong menu (Wine vẽ nền đen, Windows hỗ trợ ảnh trong suốt), bộ gõ tiếng Việt trong ô sửa.

## v1.4.0: sửa chữ bản quét, TIFF nhiều trang, tự xoay, mật khẩu, sửa file hỏng (27/12/2026)

Cường viết: "làm cả 3, tự test lỗi trên máy ảo, khi nào hoàn thiện mới cài vào máy tôi", rồi thêm "Mở PDF có mật khẩu, Sửa file PDF hỏng" (ý tưởng từ Stirling PDF, mã tự viết).

- Sửa chữ bản quét (`sua_quet.rs`): so từ cũ với từ mới, chỉ che và viết từ bị đổi; từ phía sau dời bằng cách cắt ảnh quét. Font chọn bằng cách so hình với 3 họ chữ kèm; đậm hay thường so với nét của chữ khác cùng trang vì bản quét làm nét dày lên.
- Tự xoay (`huong.rs`): chỉ thử chiều khác khi cả trang đọc kém (độ tin dưới 65), chọn theo số từ đọc rõ. 17 trang quét thật xoay 3 chiều: 51/51 đúng, chữ giống hệt trang thẳng; trang thẳng không trang nào bị xoay nhầm.
- Sửa file hỏng (`cuu.rs`, dùng lopdf): dựng lại cây trang, nhặt trang rời, lấy ảnh quét còn sót làm trang. Khoảng 150 file làm hỏng cố ý: không sập, không treo. Ảnh JPEG hỏng mà vẫn giải nén được thì không phát hiện được.
- Mật khẩu: RC4 40/128, AES 128/256 (cả R5), file do 4 phần mềm khác nhau tạo. lopdf không nhận phần khóa ghi thẳng ở đuôi file nên phải tách ra trước.
- Lỗi cũ sửa luôn: dòng vừa sửa có cả chữ thật lẫn chữ ẩn nên chép ra bị lặp.

## v1.3.1: vẽ trang và tìm chữ ở luồng nền (26/12/2026)

Cường chọn "làm 1,2,3" trong danh sách tối ưu tốc độ; mục 1 và 2 là của app này.

- `nen.rs`: một luồng vẽ trang, ảnh nhỏ, ảnh khung soát và lấy chữ. Mỗi lúc chọn việc gấp nhất; tài liệu đổi thì bỏ việc và kết quả cũ theo số phiên.
- `qcf-pdf`: `BanDoc` cho luồng khác đọc cùng một tài liệu. Mỗi lời gọi giữ khóa PDFium từ đầu tới cuối; tài liệu đóng khi không còn ai dùng.
- Trang chưa có hình thì cửa sổ chờ tối đa 20 ms rồi mới hiện trang trắng, nên trang chữ không bị nháy.

Thời gian cửa sổ phải chờ, đo bằng `do_cho` trên cloud (Linux, 2 nhân), khung nhìn 1900 x 980:

| Việc | 1.3.0 | 1.3.1 |
| --- | --- | --- |
| Phóng to bản quét màu 300 dpi, mỗi nấc | giữa 93 ms, lâu nhất 133 ms | giữa 5,6 ms, lâu nhất 6,1 ms |
| Cuộn bản quét 12 trang | lâu nhất 103 ms, 5 lần trên 50 ms | lâu nhất 23 ms |
| Phóng to PDF chữ | giữa 23 ms, lâu nhất 75 ms | giữa 5,6 ms, lâu nhất 6,8 ms |
| Tìm trong 500 trang chữ | đứng 1.760 ms | mỗi lần chờ 0,2 ms, xong sau 1.749 ms |
| Mở file 500 trang chữ | 283 + 818 ms | 283 ms |

Test mới: hình vẽ nền trùng từng điểm ảnh với vẽ trực tiếp, sửa liên tục khi đang vẽ (chạy lặp 25 lần), thứ tự kết quả tìm, giới hạn RAM hoàn tác.
Giao diện (Wine): mở, cuộn, cột ảnh trang, phóng to, OCR, khung soát đều chạy. Chưa chạy trên máy đích.

## v1.3.0: xóa vùng mật, tìm nhiều file, so sánh (25/12/2026)

Cường viết: "học hỏi 3 mục đầu, riêng mục So sánh hai PDF chỉ cần chính xác tương đối" (ý tưởng từ Paperbat, mã tự viết).

- Xóa vùng: dựng trang thành ảnh, tô đen, ghép tài liệu sang PDF mới; `tia.rs` (dùng lopdf, giấy phép MIT) bỏ ảnh, mẫu và thuộc tính mà không trang nào còn vẽ, vì PDFium giữ lại chúng qua bảng tài nguyên dùng chung.
  Thử với PDF giấu một chữ ở 11 chỗ (chữ, ActualText, mẫu, điểm ảnh, ghi chú, ô nhập, mô tả, mục lục, tiêu đề, đính kèm): sau khi xóa không còn chỗ nào.
  Các trang còn lại của 5 file mẫu nhiều trang vẽ ra giống từng điểm ảnh, trừ khung chữ ký số được vẽ luôn vào trang.
  Trên chính gói 1.3.0 (Wine): OCR bản quét COA, xóa một số đơn hàng, lưu; giải mã cả phần kết quả OCR lưu kèm thì không còn số đó, chỗ tô vàng khác giữ nguyên.
- File nặng hơn: ví dụ COA chữ 2 trang từ 107 lên 863 KB khi xóa ở trang 1.
- So sánh: có chữ thì so từ (Myers), không thì so hình sau khi căn nghiêng và lệch.
  Bản quét giả lập (nghiêng, lệch, nhiễu): 4/4 cặp giống nhau báo 0 chỗ khác; tìm ra chữ thêm 4/4, chữ bị xóa 3/4. Chưa thử với hai bản quét thật của cùng một tài liệu.
- Giao diện (Wine): xóa vùng, hoàn tác, cảnh báo còn chữ, tìm thư mục, mở kết quả, so sánh đều chạy đúng.

## v1.2.0: tối ưu tốc độ, đổi tên (25/12/2026)

Cường viết: "Review code lại 1 lần nữa, tối ưu code nhẹ và nhanh nhất có thể, có thể đề xuất những thành phần gây chậm", rồi "đổi tên dự án và app thành QCReaderPDF".

Thời gian của v1.1.1 trên thông báo 2 trang, 4 luồng: khoảng 90% là VietOCR, phần mã hóa ảnh và giải mã chữ gần bằng nhau.

| Thông báo 2 trang | v1.1.1 | v1.2.0 |
| --- | --- | --- |
| 4 luồng | 30,2 đến 34,3 giây, 551 MB | 20,8 đến 22,6 giây, 428 MB |
| Giả lập 2 nhân | 43,0 đến 44,8 giây, 548 MB | 30,8 đến 34,8 giây, 429 MB |
| Lọc ảnh, một ảnh 200 dpi | 1,5 giây | 0,66 giây |

Đã làm:

- VietOCR: mã hóa và giải mã chạy song song trên hai luồng; giải mã theo nhóm 8, dòng nào xong thì bỏ khỏi nhóm. Đồ thị giải mã dựng lại bằng `scripts/gon_giai_ma.py`, cùng trọng số, lệch tối đa 2,6e-5.
- Lượt đọc thứ ba dừng khi các lượt còn lại không thể đổi kết quả bỏ phiếu; test duyệt hết mọi trường hợp.
- Lọc ảnh: nhị phân bằng tổng trượt thay cho bảng tích phân 140 MB; đổi cỡ ảnh tự viết, trùng từng điểm với thư viện `image`.
- App: đếm số chỗ cần soát mà không sắp xếp, tìm trang đang xem bằng một lượt duyệt, lấy cỡ trang mà không nạp nội dung. Phần đọc 500 trang khi mở: 0,09 giây (bản quét), 1,3 giây (có chữ sẵn).
- Đã thử và bỏ: tích chập Winograd (không nhanh hơn), luồng quay chờ (tốn CPU hơn, không nhanh hơn).

So với bản cũ trên 72 trang thử, 46.237 từ: chữ, chỗ tô vàng và cảnh báo giống hệt.
Bản Windows (Wine), 200 trang mẫu 38.188 từ và thông báo 2 trang 752 từ: chữ, vị trí, chỗ tô vàng, cảnh báo và bảng giống hệt; độ tin lệch cỡ 1e-7.

Giao diện (Wine): chuyển từ điển từ tên cũ, OCR, lưu, mở lại file mới và file do 1.1.1 lưu, tìm chữ, OCR lại sau khi nghỉ hơn 90 giây (RAM về 271 MB) đều đúng.

Đo thử việc bỏ bớt thành phần chậm, bộ dễ nhầm dấu 16 trang, 13.103 từ (không đưa vào app):

| Cách | Thời gian | Từ sai | Sai không đánh dấu | Bị đánh dấu |
| --- | --- | --- | --- | --- |
| v1.2.0 | 180 giây | 42 | 2 | 832 |
| Bỏ lượt đọc thứ ba | 171 giây | 276 | 2 | 832 |
| Bỏ VietOCR ở dòng Tesseract tin từ 90% (321/624 dòng) | 121 giây | 44 | 9 | 546 |
| Như trên, ngưỡng 95% (6/624 dòng) | 173 giây | 42 | 2 | 828 |

Kết luận: giữ nguyên cả hai. Đường còn lại là chạy VietOCR trên GPU tích hợp, chưa thử được trên cloud.

Đã cài trên Cuong-PC ngày 25/12/2026 (66/66 file khớp mã, mở được cửa sổ) và đăng Release v1.2.0. Chưa chạy OCR hay đo tốc độ trên máy này.

## v1.1.1: sửa lỗi tìm thấy khi test v1.1.0 trên máy đích (24/12/2026)

Đo v1.1.0 trên máy đích (i3-7020U), 11 trang thử: 31 từ sai, 7 từ không được đánh dấu (khoảng 1,4 trên 1.000, mốc là 1; v1.0.1 là 97 và 22). 17,9 đến 23,0 giây/trang, mở app 0,31 giây, xem file 82 MB. Cường nói đã hài lòng với độ chính xác này nên dừng tại đây.

Lỗi và cách sửa:

- ONNX Runtime chỉ cho tạo môi trường một lần mỗi tiến trình, nhưng app bỏ bộ đọc khi nghỉ 90 giây rồi tạo lại. Nay môi trường được giữ đến khi đóng app. Test `nap_lai_sau_khi_bo` hỏng với mã cũ, đạt với mã mới. Trên giao diện: nghỉ quá 90 giây RAM giảm từ 533 xuống 260 MB, OCR lại vẫn chạy.
- PDF đã lưu nay kèm kết quả OCR trong dấu nội dung của lớp chữ ẩn, nên mở lại còn đủ từ nghi và bảng. PDFium cắt chuỗi dài hơn 32767 ký tự khi đọc lại, nên dữ liệu được chia khúc 12.000 byte. Trang bị đổi cỡ hoặc xoay thì bỏ dữ liệu này và phải OCR lại.
- Hộp cảnh báo khi xuất đếm theo cùng danh sách với thanh trạng thái.

Đo lại bản Windows (Wine): 200 trang mẫu và thông báo lương cho kết quả trùng từng byte với v1.1.0. Chưa chạy trên máy đích, theo yêu cầu của Cường.

Dở dang, không đưa vào bản này: bộ kiểm dấu mũ, trăng, móc (nhẵn thành nhẫn). Bản huấn luyện nửa chừng bắt 16/16 từ nhầm mũ, báo thừa 8 trên khoảng 23.000 từ.

## v1.1.0: bộ kiểm dấu thanh và gói nhẹ hơn (24/12/2026)

Cường viết lúc 16:37: "tiếp tục hoàn thiện dự án, tối ưu code có thể khiến cho app nhẹ hơn không, đối với các file khó có thể dùng nhiều thời gian hơn để xử lý, khi nào hoàn thành dự án chốt bản cuối cùng thì mới đăng github và cài vào máy".

| Từ sai / sai không đánh dấu / bị đánh dấu | v1.0.1 | v1.1.0 |
| --- | --- | --- |
| Bộ dễ nhầm dấu, chưa dùng để chỉnh, 13.103 từ | 152 / 3 / 1.556 | 42 / 2 / 832 |
| Bộ khó, 6.918 từ | 100 / 0 / 892 | 21 / 0 / 542 |
| 48 trang báo chí, 26.206 từ | 146 / 18 / 1.816 | 119 / 14 / 1.577 |
| 200 trang mẫu, bản Windows (Wine) | 293 / 5 / 4.390 | 275 / 3 / 3.791 |
| Thông báo lương (lỗi ký tự / lỗi dấu / lọt) | 1 / 0 / 0 | 1 / 0 / 0 |

- Không trang nào trong 200 trang kém v0.1.0 hoặc v1.0.1.
- Đọc lại bằng chính hai engine (8 cách biến đổi ảnh) KHÔNG bắt được lỗi cùng nhầm dấu. Mạng nhỏ 91 nghìn tham số, học trên âm tiết ghép ngẫu nhiên, thì bắt được. Mã huấn luyện ở `scripts/dau_thanh`.
- Bản huấn luyện đầu làm sai 3 dấu trên thông báo lương thật ("tính" thành "tinh") vì thiếu chữ i có dấu và bụi giấy; đã huấn luyện lại. 1.667 ảnh từ của bản quét thật chỉ dùng để đo, không dùng để huấn luyện.
- Chữ in hoa đậm "KIỂM" từng bị đổi thành "KIỄM", nên chữ in hoa chỉ được chọn dấu mà một engine đã đọc.
- Gói tải về từ 186 xuống 106 MB, giải nén từ 233 xuống 144 MB: trọng số VietOCR lưu 16 bit, LTO toàn phần, bỏ `qcf.exe` khỏi gói.
- KHÔNG giảm được RAM và thời gian: 7 cấu hình ONNX Runtime chênh dưới 6%. Lượng tử hóa 8 bit phần giải mã không nhanh hơn trên cloud mà số từ bị đánh dấu trên trang thử tăng từ 59 lên 100, nên không dùng.
- Còn lọt: chủ yếu là dấu câu ("...", dấu ngoặc kép kèm dấu phẩy) và nhầm dấu mũ (ă thành â), bộ kiểm chỉ xét dấu thanh.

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
