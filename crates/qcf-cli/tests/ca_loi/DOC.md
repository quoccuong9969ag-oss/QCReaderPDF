# Ca lỗi cài sẵn

Đếm tay, không lấy từ kết quả của `bench`:

| Chuẩn | Đọc được | Lỗi ký tự | Lỗi dấu | Đánh dấu? |
| --- | --- | --- | --- | --- |
| thai | thái | 1 | 1 | có |
| ẩm | âm | 1 | 1 | có |
| 4.5 | 45 | 1 | 0 | không, lọt |
| (không có) | là | 3 (gồm dấu cách) | 0 | không, lọt |
| 0 | (thiếu) | 1 | 0 | không, lọt, ô bảng sót |
| 7 | (thiếu) | 1 | 0 | có vùng cảnh báo |
| (không có) | rác | 3 | 0 | không, lọt |

Tổng: 11 lỗi, 2 lỗi dấu, 7 từ sai, 4 lọt, 2 từ bị đánh dấu, 1 ô sót. Ô trống không tính là sót.
