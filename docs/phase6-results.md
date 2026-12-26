# Kết quả giai đoạn 6

Theo [thiết kế giai đoạn 6](superpowers/specs/2026-12-26-phase6-design.md). Đo trên i7-14700KF, RTX 3050 với video và ảnh tạo bằng FFmpeg. Chưa thử trên Intel, AMD và máy yếu.

## 1. Keyframe (2026-12-26)

| | Kết quả |
|---|---|
| Hình trắng vừa đi ngang vừa lớn dần theo đường cong "Mượt", đo từng khung trong 90 khung 720p đã xuất | tâm lệch tối đa 0,06 điểm ảnh, bề rộng lệch tối đa 0,15 điểm ảnh so với tính riêng bằng Python |
| Tách clip đang chuyển động rồi vẽ lại 10 thời điểm | lệch tối đa 1/255 |
| Hai project không có keyframe, xuất bằng bản trước và bản này | hình và tiếng giống nhau từng bit |
| Phát ba lớp 1080p60, mỗi lớp 180 keyframe (vị trí, cỡ, góc, độ rõ, màu), 10 giây, hai lượt | bỏ 0/595 và 0/596 khung; 116-124 MB RAM lúc cuối, không có keyframe là 109-111 MB |

**Cách làm:** `app/motion.rs` giữ keyframe và mười đường cong. Thời điểm tính theo file gốc, nên cắt, tách, đổi tốc độ không phải sửa keyframe. Giá trị giữa hai keyframe không làm tròn, và mép hình đang chuyển động được làm mịn trong shader. File project lên version 10; các version cũ vẫn mở được, còn bản cũ của app không mở được file mới.

**Đã thử trên cửa sổ thật** (bằng thông điệp gửi tới cửa sổ): đặt keyframe cho hình và cho màu của lớp đè, sửa ở chỗ khác để tự sinh keyframe, chọn mẫu và kéo tay nắm đường cong, kéo và xóa keyframe trên timeline, hoàn tác, cửa sổ nhỏ nhất.

**Hoàn tác** giờ giữ nguyên clip đang chọn và bảng đang mở. Trước đây mỗi lần hoàn tác là mất chọn.

**Hạn chế**
- Chưa có keyframe cho chữ, âm lượng và cắt khung. Một đường cong dùng chung cho mọi thứ được đặt tại cùng một keyframe.
- Trong lần chạy cả bộ test, phần tua (`scrubbing`) trượt một lần: 6/60 bước ở tốc độ 4x lâu hơn 40 ms, lâu nhất 60 ms. Chạy lại 7 lượt đều đạt (lâu nhất 26 ms), xen kẽ với bản trước thì không khác nhau. Chưa biết vì sao; ngưỡng của test giữ nguyên.
- Chưa so cạnh nhau với CapCut. Việc đó làm ở cuối giai đoạn.
