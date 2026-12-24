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
