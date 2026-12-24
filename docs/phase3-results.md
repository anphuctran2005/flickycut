# Giai đoạn 3: kết quả

Cùng máy với [giai đoạn 1](phase1-results.md). App build `-O3`.

## Task 1: nhạc nền và âm lượng (2026-12-24)

| | Kết quả |
|---|---|
| Thời điểm nghe nhạc, WAV/M4A/MP3 (kể cả bitrate thay đổi) | lệch tối đa 0,1 ms |
| MP3 dài 150 giây, đọc liền và tua tới 8 chỗ | lệch tối đa 6 mẫu (0,1 ms) |
| Tiếng nhạc trong MP4 đã xuất | lệch 0,06 ms |
| Phát project 3 clip có nhạc, 13 giây, NVIDIA | bỏ 0/775 khung, 93 MB |
| Như trên, Intel | bỏ 5/775 khung (**0,6%**, mục tiêu < 0,5%), 263 MB |

Cả 13 mục của `tests/run.ps1` đạt. Thao tác trên giao diện đã thử qua cửa sổ thật và kiểm tra bằng file project đã lưu.

**Lỗi của Media Foundation với MP3, đã tránh** (`app/mp3.rt`):

- Phát cả phần đệm của bộ mã hóa như nhạc, làm nhạc trễ 51 ms.
- Tua bằng cách ước lượng nếu bitrate thay đổi: file thử 20 giây đã lệch 22-34 ms.
- Nhãn thời gian nhảy thêm 12 ms giữa chừng dù tiếng vẫn liền mạch.

App tự tìm các khung MP3, đưa cho Windows từng phần khoảng 50 giây bắt đầu đúng khung cần, rồi tự đếm mẫu.

**Hạn chế:** tổng tiếng lớn hơn mức tối đa bị cắt ngọn, nên âm lượng cao có thể rè. Chưa có fade. Nhạc ở phần sau cuối video không được phát. MP3 không có khung thông tin của bộ mã hóa thì không biết độ trễ để bù (thường khoảng 25 ms). File WMA, FLAC và AAC rời chưa được thử.

## Task 2: chữ trên video, nhạc nhỏ dần (2026-12-24)

| | Kết quả |
|---|---|
| Chữ đặt từ giây 1 đến giây 2, xuất 1920x1080, 1280x720, 1080x1920 | có mặt đúng ở khung 30-59, không thừa khung nào |
| Vị trí tâm chữ ở ba cỡ khung | lệch dưới 0,1% khung giữa các cỡ |
| Nhạc nhỏ dần, so từng mẫu với bản không nhỏ dần | sai số dưới 0,00001 |
| Phát video điện thoại 5 cảnh có nhạc, NVIDIA, không chữ / có chữ | bỏ 13 / 13 trong khoảng 524 khung (**2,5%**, mục tiêu < 0,5%) |
| Như trên, Intel | bỏ 14-16 / 20-23 khung (**2,7-4,4%**) |

`tests/run.ps1` giờ có 14 mục, đều đạt. Đã thử qua cửa sổ thật: gõ tiếng Việt theo cách bộ gõ gửi phím (xóa lùi rồi gửi chữ có dấu), xuống dòng, emoji, hoàn tác, xóa hết chữ, đóng app khi đang gõ. Chưa thử với một bộ gõ thật.

**Cách làm:** khung xem trước và file xuất dùng chung `app/title.rt`. Chữ được dàn dòng ở cỡ của khung 1080 rồi mới thu phóng, nên mọi cỡ khung đều ngắt dòng ở cùng chỗ. Project (file version 3) lưu khung ngang hay dọc.

**Hạn chế:** chỉ có một dải chữ, nên hai chữ không hiện cùng lúc. Một phông (Segoe UI đậm), emoji một màu. Ô nhập chưa chọn được từng đoạn chữ và chưa chép ra được. Lần vẽ chữ đầu tiên mất khoảng 117 ms trên Intel. Phần lớn khung bị bỏ nằm ở chỗ cắt cảnh, để lại cho Task 4.
