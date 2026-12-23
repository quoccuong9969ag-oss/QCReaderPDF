# QCFineReaderPDF: kế hoạch giao AI viết app

23 thg 12, 2026 · Người viết: @Trương Quốc Cường

## Mục tiêu và phạm vi

QCFineReaderPDF là app Windows cá nhân, chạy hoàn toàn trên máy. App đọc bản scan tiếng Việt đúng dấu, chỉ rõ từ nào chưa chắc, và sửa được PDF.

| Hạng mục | Đã chốt |
| --- | --- |
| Nền tảng | Windows 10 LTSC 21H2, 64-bit; bản portable, không cần cài đặt |
| Máy đích | Intel Core i3-7020U 2.30 GHz, RAM 8 GB, Intel HD Graphics 620, SSD 238 GB; OCR chạy bằng CPU |
| Ngôn ngữ, giao diện | Rust, Win32; toàn bộ chữ trên giao diện là tiếng Việt |
| Ưu tiên 1 | Độ chính xác khi đọc từ, nhất là dấu tiếng Việt và số liệu |
| Ưu tiên 2 | Hiệu năng trên máy đích, không đánh đổi độ chính xác |
| Ưu tiên 3 | Giao diện gọn nhẹ nhất có thể |
| Chức năng chính | OCR bản scan và PDF có sẵn chữ; sửa PDF |
| Không làm | Mật khẩu, chữ ký số, tài khoản, gửi file lên mạng |
| Mã nguồn | Người viết: Trương Quốc Cường. Git trên máy trong lúc làm; chỉ đưa lên GitHub private ở bản cuối v1.0.0 |

Kết quả thử ngày 23/12/2026 trên thông báo lương 2 trang, 1.804 ký tự tiếng Việt, là mốc tối thiểu app phải đạt:

| Cách đọc | Tổng lỗi | Lỗi dấu |
| --- | --- | --- |
| Chỉ Tesseract | 20 | 12 |
| Ghép Tesseract và VietOCR | 8 | 1 |

Lỗi dấu còn lại (“thai” thành “thái”) đã được đánh dấu để soát. Mốc này mới dựa trên một văn bản, nên cần thêm mẫu ở giai đoạn 0.

### Chỉ tiêu phải đạt

Chỉ nhóm Độ chính xác được quyền chặn tiến độ. Hiệu năng không đạt thì ghi vào nhật ký rồi làm tiếp, không được giảm độ chính xác để bù.

| Nhóm | Chỉ tiêu | Bắt buộc |
| --- | --- | --- |
| Độ chính xác | Thông báo lương: tối đa 8 lỗi, trong đó tối đa 1 lỗi dấu | Có |
| Độ chính xác | Thông báo lương: mọi từ sai đều được đánh dấu | Có |
| Độ chính xác | Bộ mẫu tổng hợp: tối đa 1 từ sai không được đánh dấu trên 1.000 từ | Có |
| Độ chính xác | Ô bảng có mực mà không đọc được: luôn có cảnh báo | Có |
| Hiệu năng | OCR tối đa 20 giây/trang trên máy đích, phấn đấu 10 giây | Không |
| Hiệu năng | RAM tối đa 150 MB khi chỉ xem, 1,5 GB khi OCR | Không |
| Giao diện | Mở app dưới 1 giây; cửa sổ không treo khi đang OCR | Không |

Các mức hiệu năng là mục tiêu, chưa đo trên máy đích. Bản thử chưa tối ưu mất khoảng 22 giây/trang trên một máy 2 nhân khác.

## Cách AI tự làm việc

AI làm liên tục từ giai đoạn 0 đến bản cuối, tự sang giai đoạn kế tiếp khi đạt cổng tự kiểm và tự sửa lỗi gặp phải.

| Tình huống | AI xử lý |
| --- | --- |
| Đạt cổng tự kiểm | Commit trên máy, gắn tag, ghi nhật ký, sang giai đoạn sau ngay |
| Build, test hoặc bộ đo báo lỗi | Tái hiện bằng test, tìm nguyên nhân gốc, sửa, chạy lại toàn bộ |
| Có nhiều cách làm kỹ thuật | Tự chọn: chính xác hơn trước, nhanh hơn sau, gọn hơn cuối cùng |
| Chỉ tiêu hiệu năng không đạt sau 3 cách khác nhau | Ghi số đo và cách đã thử vào nhật ký, làm tiếp |
| Chỉ tiêu chính xác không đạt sau 3 cách khác nhau | Dừng và hỏi, vì hạ chỉ tiêu là đổi kế hoạch |
| Cần thêm, bỏ hoặc đổi tính năng; đổi nền tảng hoặc engine | Dừng và hỏi |
| Việc chỉ người dùng làm được, như đăng nhập GitHub | Làm hết phần còn lại rồi mới báo |

Mỗi câu hỏi phải nêu lý do, 2–3 lựa chọn và lựa chọn AI đề nghị.

**Chuẩn bị một lần trước khi bắt đầu**, để AI không phải dừng giữa chừng:

- [ ] Cài Rust, Visual Studio Build Tools (C++), Git, GitHub CLI và Python 64-bit
- [ ] Đăng nhập GitHub bằng `gh auth login`
- [ ] Tạo thư mục dự án riêng, bỏ các trang mẫu đã che thông tin vào thư mục con `mau`
- [ ] Cho phép công cụ AI tự chạy lệnh trong thư mục dự án; nếu không, nó vẫn dừng xin phép từng lệnh

## Kiến trúc và thư viện

Tách phần xử lý khỏi giao diện, để AI kiểm thử OCR và sửa PDF bằng dòng lệnh mà không cần mở cửa sổ.

| Module | Nhiệm vụ | Thư viện |
| --- | --- | --- |
| `qcf-pdf` | Mở, vẽ trang, lấy chữ, sửa chữ, ghép và tách trang, lưu | [pdfium-render](https://github.com/ajrcarey/pdfium-render), kèm `pdfium.dll` |
| `qcf-image` | Làm thẳng, khử nhiễu, bỏ đường kẻ, tìm bảng, cắt dòng | `image`, `imageproc` |
| `qcf-ocr` | Chạy hai engine, ghép kết quả, đánh dấu từ nghi ngờ | Tesseract (`vie`, bản `tessdata_best`); [VietOCR](https://github.com/pbcquoc/vietocr) dạng ONNX qua `ort` |
| `qcf-export` | PDF tìm kiếm được, TXT, Excel, Word | `rust_xlsxwriter`, `docx-rs` |
| `qcf-cli` | Chạy mọi chức năng bằng lệnh, đo độ chính xác | `clap` |
| `qcf-app` | Cửa sổ, xem trang, màn hình soát lỗi | crate `windows` (Win32, Direct2D, DirectWrite) |

- **Tesseract:** gọi `tesseract.exe` đi kèm app và đọc kết quả TSV. Cách này đã chạy đúng trong bản thử.
- **VietOCR:** gồm hai file, bộ mã hóa 113 MB và bộ giải mã 40 MB. Bản ONNX chạy từ Rust cho kết quả trùng bản Python ở 196/196 đoạn chữ.
- **Khi xuất ONNX:** phải viết lại lớp attention để nhận dòng dài ngắn bất kỳ. Xuất mặc định sẽ lỗi khi độ rộng dòng thay đổi.
- **PP-OCR:** không dùng để đọc chữ, vì bộ ký tự của bản PP-OCRv6 small [thiếu 88 trong 146 chữ cái tiếng Việt](https://huggingface.co/antialberteinstein/PP-OCRv6-small-rec-vi).

## Quy trình OCR

Mỗi dòng được hai engine đọc độc lập. Từ nào lệch thì cắt lại ảnh và đọc lượt ba; vẫn lệch thì người dùng quyết định.

*Diagram: Từ nào hai engine đọc lệch thì người soát quyết định (Quy trình OCR một trang)*

+ Mở trang PDF
+ Có lớp chữ tốt?
+ Lấy chữ trực tiếp
+ Làm sạch ảnh · làm thẳng, bỏ đường kẻ, về 300 dpi
+ Cắt ô và dòng · chia dòng dài thành đoạn ngắn
+ Tesseract · vị trí từ, chặn từ bịa thêm
+ VietOCR · quyết định chữ và dấu
+ So từng từ và ghép
+ Nhận kết quả
+ Đọc lượt ba · cắt lại, phóng to, lọc nền khác
+ Tô vàng, người soát · kèm số lô, ngày, hàm lượng
+ Lưu PDF, Excel, Word
+ Mở trang PDF → Có lớp chữ tốt?
+ Có lớp chữ tốt? → Lấy chữ trực tiếp: có
+ Có lớp chữ tốt? → Làm sạch ảnh: không, hoặc chữ hỏng
+ Làm sạch ảnh → Cắt ô và dòng
+ Cắt ô và dòng → Tesseract
+ Cắt ô và dòng → VietOCR
+ Tesseract → So từng từ và ghép
+ VietOCR → So từng từ và ghép
+ So từng từ và ghép → Nhận kết quả: khớp
+ So từng từ và ghép → Đọc lượt ba: lệch, bỏ sót
+ Đọc lượt ba → Tô vàng, người soát: kèm cách đọc đề nghị
+ Nhận kết quả → Lưu PDF, Excel, Word
+ Tô vàng, người soát → Lưu PDF, Excel, Word
+ Lấy chữ trực tiếp → Lưu PDF, Excel, Word

Luật ghép từng từ, theo thứ tự:

1. Hai engine đọc giống nhau: nhận, không đánh dấu.
2. Hai engine đọc khác nhau: đọc lượt ba trên ảnh cắt lại, phóng to và lọc nền theo cách khác.
3. Sau lượt ba, lấy cách đọc có nhiều phiếu nhất; hòa thì lấy VietOCR. Từ này vẫn bị đánh dấu.
4. Chỉ VietOCR thấy từ đó, kể cả sau lượt ba: bỏ từ, đánh dấu vị trí. Đây thường là từ bịa thêm.
5. Chỉ Tesseract thấy từ đó: giữ và đánh dấu.
6. Ký hiệu như gạch đầu dòng, dấu nhân: lấy theo Tesseract, lệch thì đánh dấu.
7. Âm tiết không có trong tiếng Việt và không có trong từ điển riêng: đánh dấu, kể cả khi hai engine khớp. Không tự sửa.
8. Số lô, ngày, hàm lượng, kết quả kiểm nghiệm: luôn yêu cầu xác nhận.
9. Vùng có mực mà không engine nào đọc được: khoanh đỏ.

Các lựa chọn sau luôn nghiêng về độ chính xác:

- **Mô hình:** dùng `tessdata_best` và VietOCR bản đầy đủ. Bản nén int8 chỉ được dùng khi cho kết quả giống hệt trên toàn bộ mẫu.
- **Chế độ:** không có chế độ đọc nhanh bỏ qua engine thứ hai.
- **Bỏ đánh dấu:** chỉ bỏ dấu cho một loại từ khi bộ đo cho thấy loại đó không có lỗi lọt.

Bản thử hai lượt đánh dấu khoảng 13% số từ. Lượt ba và kiểm âm tiết là phần mới, chưa đo; giai đoạn 2 phải chứng minh chúng có ích, không thì bỏ.

## Giao diện

App chỉ có một cửa sổ với sáu nút. Khung soát bên phải chỉ hiện sau khi OCR.

*Diagram: Một cửa sổ, một hàng nút, phần còn lại dành cho tài liệu (Bản phác màn hình chính, số liệu minh họa)*

+ COA\_mau.pdf - QCFineReaderPDF
+ Mở · Lưu · Sửa · Trang · Xuất
+ OCR
+ Tìm (Ctrl+F)
+ Ảnh trang gốc
  + 4.5 🟡
+ Cần soát: 3 từ
+ F8 từ kế tiếp, Enter xác nhận
+ VietOCR: 4.5 · Tesseract: 45 · bấm để chọn, hoặc gõ lại 🟡
+ Số lô: IN000123
+ Ngày: 08-JUL-2026
+ Trang 1/2
+ Đang OCR trang 2, bấm Esc để hủy

- **Dùng sẵn của Windows:** control Win32, font Segoe UI, màu theo hệ thống; không ribbon, không hiệu ứng, không màn hình chào.
- **Ẩn được:** cột ảnh trang và khung soát đều ẩn bằng phím tắt để xem toàn trang.
- **Tính năng phụ:** nằm trong menu chuột phải, không thêm nút.
- **Thao tác bằng phím:** soát hết từ tô vàng mà không cần chuột.

## Kế hoạch theo giai đoạn

Thứ tự theo ưu tiên: độ chính xác ở giai đoạn 1–2, hiệu năng ở giai đoạn 3, rồi mới đến giao diện và các chức năng còn lại. Đạt cổng tự kiểm thì AI sang giai đoạn sau, không hỏi.

| Giai đoạn | AI làm | Cổng tự kiểm |
| --- | --- | --- |
| 0. Khung và bộ mẫu | Tạo các module, Git trên máy, script tải model có kiểm tra SHA-256, lệnh `bench`. Sinh khoảng 200 trang mẫu tiếng Việt từ chữ có sẵn: nhiều font, mờ, nghiêng, có bảng, con dấu, 150–300 dpi | Build và test đạt; `bench` ra đúng số lỗi trên một ca lỗi cài sẵn |
| 1. Lõi OCR, v0.1.0 | Làm sạch ảnh, cắt ô và dòng, hai engine, ghép, đánh dấu | Thông báo lương: tối đa 8 lỗi, 1 lỗi dấu; mọi từ sai được đánh dấu |
| 2. Nâng độ chính xác, v0.2.0 | Đọc lượt ba, kiểm âm tiết, từ điển riêng, cảnh báo ô bỏ sót | Đạt mọi chỉ tiêu Độ chính xác; không mẫu nào kém hơn v0.1.0 |
| 3. Hiệu năng OCR, v0.3.0 | Bộ nhớ đệm khi giải mã, xử lý nhiều dòng cùng lúc, chia luồng CPU, nhả model khi rảnh | Số lỗi không tăng; đo thời gian và RAM trên máy đích |
| 4. Xem và soát, v0.4.0 | Mở, cuộn, phóng to, tìm chữ; soát từ tô vàng; lưu PDF tìm kiếm được | Mở được đường dẫn có dấu; tìm được từ có dấu trong file đã lưu; cửa sổ không treo khi OCR |
| 5. Quản lý trang, v0.5.0 | Ghép, tách, xoay, xóa, sắp xếp trang; hoàn tác | Số trang và nội dung đúng; file gốc không đổi một byte |
| 6. Sửa từng dòng, v0.6.0 | Sửa và thêm chữ, thêm ảnh, che chữ cũ trên bản scan, thay font khi thiếu chữ | Mở lại vẫn đúng dấu; chữ đã xóa không còn tìm thấy trong file |
| 7. Xuất file, v0.7.0 | Nhận dạng bảng; xuất Excel, Word, TXT | Đúng số hàng, số cột trên bảng mẫu; giữ nguyên dấu thập phân |
| 8. Sửa đoạn văn, v0.8.0 | Gom dòng thành đoạn, tự xuống dòng khi sửa | Đoạn không đè nội dung bên dưới; thiếu chỗ thì báo |
| 9. Tính năng QC, v0.9.0 | Năm tính năng ưu tiên Cao ở phần đề xuất | Trích đúng số lô và ngày trên mẫu, hoặc yêu cầu xác nhận |
| 10. Bản cuối, v1.0.0 | Chạy lại mọi cổng, sửa lỗi còn lại, gói portable, viết hướng dẫn, đưa lên GitHub | Mọi cổng đạt trên máy đích; bản tải về từ Releases chạy được |

## Tính năng đề xuất thêm

AI chỉ làm năm tính năng ưu tiên Cao, ở giai đoạn 9. Các mục Vừa và Để sau không làm, trừ khi bạn đổi ưu tiên trong bảng trước khi giao việc.

File Excel trích thông tin lô mặc định gồm: tên hàng, số lô, ngày sản xuất, hạn dùng hoặc ngày kiểm lại, nhà sản xuất, tên file nguồn, trạng thái xác nhận.

| Tính năng | App làm gì | Ưu tiên |
| --- | --- | --- |
| Trích thông tin lô | Lấy tên hàng, số lô, ngày sản xuất, hạn dùng hoặc ngày kiểm lại, đưa ra một dòng Excel. Luôn yêu cầu bạn xác nhận | Cao |
| Hiểu nhiều kiểu ngày | Đọc `08-JUL-2026`, `2025/08/30`, `W26Y2026` (tuần 26 năm 2026); luôn hiện kèm chữ gốc | Cao |
| Kiểm kết quả với giới hạn | So cột Result với cột Specification, báo dòng nằm ngoài giới hạn hoặc không đọc được | Cao |
| Từ điển riêng | Lưu tên nguyên liệu, nhà cung cấp, từ viết tắt; chỉ gợi ý, không tự sửa | Cao |
| Cảnh báo vùng bỏ sót | Khoanh đỏ chỗ có mực mà không engine nào đọc ra chữ | Cao |
| So sánh hai tài liệu | Tô khác biệt giữa bản gốc và bản scan, hoặc giữa hai phiên bản | Vừa |
| Thư mục tự động | Bỏ file scan vào thư mục, app tự OCR và xếp vào danh sách chờ soát | Vừa |
| Đặt tên file tự động | Đổi tên theo mẫu như `COA_TenHang_SoLo.pdf`, xem trước rồi mới đổi | Vừa |
| Ghi chú và tô sáng | Tô sáng, bình luận, đóng dấu chữ như “Đã kiểm” lên PDF | Vừa |
| Nén PDF | Giảm dung lượng bản scan, cho xem trước chất lượng | Vừa |
| OCR vùng màn hình | Nhấn phím tắt, kéo chọn vùng, chép chữ vào bộ nhớ tạm | Để sau |
| Đọc mã vạch, QR | Đọc mã trên nhãn, đối chiếu với số lô đã OCR | Để sau |

Không nên thêm tính năng AI tự viết lại câu sau OCR. Nó có thể đổi số liệu hoặc tên hàng thành nội dung nghe hợp lý nhưng sai.

## Hướng dẫn giao việc cho AI

Chỉ cần dán một câu lệnh bắt đầu. Nếu phiên bị ngắt, dán câu lệnh tiếp tục; AI đọc nhật ký rồi làm tiếp từ chỗ dừng.

### Nội dung file CLAUDE.md của dự án

```
# QCFineReaderPDF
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
- Một cửa sổ, một hàng nút, control có sẵn của Windows. Không ribbon, không hiệu ứng.
- Không thêm thư viện giao diện. OCR chạy ở luồng riêng, có tiến độ và nút Hủy.

## Git trong lúc làm
- Chỉ commit và gắn tag trên máy. KHÔNG tạo repo GitHub, KHÔNG push trước bản cuối.
- SemVer: sửa lỗi = PATCH, tính năng = MINOR. Cập nhật CHANGELOG.md bằng tiếng Việt.
- Sau mỗi giai đoạn, tạo `git bundle` vào thư mục sao lưu ngoài dự án.

## Bản cuối v1.0.0
1. Chạy lại mọi cổng tự kiểm. Còn mục bắt buộc chưa đạt thì chưa phát hành.
2. Dùng `gh` tạo repo private QCFineReaderPDF, push toàn bộ commit và tag.
   Không force-push, không viết lại lịch sử.
3. Tạo Release v1.0.0 kèm file .zip portable và mã SHA-256.
4. Tải bản .zip từ Release về thư mục tạm, giải nén, chạy smoke test.
5. Chỉ khi bước 4 đạt: dọn file thừa và source trên máy, giữ lại app và runtime cần thiết.
   Không xóa thư mục `mau` và bản sao lưu.
```

### Câu lệnh bắt đầu

```
Đọc hết tài liệu kế hoạch QCFineReaderPDF đính kèm.
Tạo CLAUDE.md đúng nội dung trong kế hoạch, kiểm tra các công cụ đã cài,
rồi làm liên tục từ Giai đoạn 0 đến Giai đoạn 10.
Tự sang giai đoạn sau khi đạt cổng tự kiểm, tự sửa lỗi, không hỏi tôi giữa chừng.
Chỉ hỏi khi phải đổi kế hoạch, đổi tính năng hoặc hạ chỉ tiêu độ chính xác.
Chỉ đưa lên GitHub ở bản cuối v1.0.0.
Xong thì báo: số đo so với từng chỉ tiêu, những gì chưa đạt, và cách mở app.
```

### Câu lệnh tiếp tục khi phiên bị ngắt

```
Đọc CLAUDE.md, NHAT_KY.md và git log của QCFineReaderPDF.
Chạy lại build, test và bench để biết trạng thái thật, rồi làm tiếp đến Giai đoạn 10
theo đúng quy tắc trong CLAUDE.md.
```

### Câu lệnh báo lỗi sau bản cuối

```
Lỗi: [mô tả]. Tôi đã làm: [các bước]. Mong đợi: [kết quả đúng].
Clone lại repo, tái hiện lỗi bằng test, sửa tận gốc, chạy lại toàn bộ test và bench.
Đạt thì tăng PATCH, cập nhật CHANGELOG, push, tạo Release và kiểm tra bản tải về.
```

## Rủi ro và điểm cần quyết định

App giúp giảm công gõ và soát, không thay người kiểm COA. Hai engine vẫn có thể cùng đọc sai một chỗ.

| Rủi ro | Cách xử lý |
| --- | --- |
| Mất dấu thập phân: Tesseract đọc 4.5 thành 45 trên COA scan 150 dpi | Scan từ 300 dpi; app cảnh báo ảnh dưới 200 dpi; số liệu luôn hiện cạnh ảnh gốc |
| VietOCR bịa thêm từ ở dòng dài | Chia dòng dài thành đoạn ngắn; bỏ từ mà Tesseract không thấy và đánh dấu chỗ đó |
| Ô chỉ có số “0” bị bỏ sót không cảnh báo | Tìm ô theo đường kẻ bảng, ô có mực mà không có chữ thì khoanh đỏ |
| Sửa file đã ký số làm chữ ký mất hiệu lực | Báo trước khi sửa, chỉ lưu ra file mới |
| Font trong PDF thiếu chữ có dấu | Thay bằng font đầy đủ gần giống nhất và báo cho người dùng |
| Tài liệu nội bộ công ty lọt lên GitHub hoặc dịch vụ AI | Che thông tin trước khi gửi làm mẫu; chặn thư mục mẫu trong `.gitignore` |
| Mất mã nguồn khi hỏng ổ đĩa, vì chưa đưa lên GitHub đến bản cuối | Sao lưu git bundle sau mỗi giai đoạn; nên đặt thư mục sao lưu trên USB hoặc ổ khác |
| AI tự duyệt kết quả của chính mình | Cổng tự kiểm dùng số đo; cấm nới test hoặc sửa bản chữ chuẩn; bạn nên tự soát vài trang thật ở bản cuối |

Còn một điểm chỉ bạn trả lời được:

- [ ] Công ty có cho dùng tài liệu nội bộ làm mẫu thử với dịch vụ AI không?

Khi chưa có câu trả lời, AI chỉ dùng mẫu tổng hợp và những trang bạn đã che thông tin rồi tự bỏ vào thư mục `mau`.
