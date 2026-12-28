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

## 2. Nhòe chuyển động và clip động (2026-12-28)

| | Kết quả |
|---|---|
| Hình trắng (20% khung 720p) đi chéo từ (15%, 20%) tới (85%, 80%) trong 1 giây với `blur = 100`, so 90 khung đã xuất với mô phỏng Python | độ dài vệt lệch tối đa 1,13 điểm ảnh (trên 33,2 px kỳ vọng), góc lệch tối đa 0,26°, sai số trung bình MAE 0,0009 (0,23/255) |
| Hình đứng yên bật `blur = 100` so với `blur = 0` | sai khác 0/255 từng điểm ảnh |
| Clip mờ 50% đang chuyển động với `blur = 100` so với nửa độ sáng của bản 100% | lệch tối đa 0,50/255 |
| Bốn project không dùng tính năng mới (`layers.mp4`, `keys.mp4`, `plain_wide.mp4`, `join_dissolve.mp4`) so với bản `64782de` | hình và tiếng giống từng bit (MD5 trùng nhau) |
| Phát ba lớp 1080p60 (`bench60`, `hd60`, `fs`) cùng chạy clip động (vào + lặp + ra) và `blur = 80`, 10 giây, hai lượt (`--bench 10`) | 5 giây đầu cửa sổ không bị che: bỏ 0/295 khung (trễ hình tối đa 4,6 ms); cả 10 giây (có lúc cửa sổ bị che/mất vsync): bỏ 6/599 và 21/610 khung (trễ tối đa 10,4–12,4 ms, 0 khung quá 40 ms); thời gian vẽ mỗi khung 1,6–4,8 ms; RAM 117–128 MB lúc cuối (đỉnh 144–170 MB) |
| Dung lượng app (`flickycut.exe` + `fc_platform.dll`) | 1,49 MB (giới hạn 20 MB) |

**Cách làm:** `FcQuad` thêm 5 số thực mô tả độ dời/phóng/xoay giữa lúc mở và đóng màn trập (`FC_ABI` lên 13). Shader trong `platform/render.cpp` mở rộng hộp bao phủ đường đi và lấy trung bình từ 4 tới 48 mẫu màu đã nhân alpha (`SampleLevel(..., 0)`), còn khi đứng yên hoặc tắt nhòe thì rẽ đúng nhánh cũ. `app/motion.rs` thêm 22 kiểu clip động (9 vào, 8 ra, 5 lặp) tính theo thời gian timeline (`Segment.clip_start..clip_end`), cộng dồn lên tư thế và keyframe sẵn có, tự co tỉ lệ khi clip ngắn, và tách/hoàn tác (`Edit::Join`, `Edit::JoinLayer`) giữ đúng kiểu vào/ra cho hai nửa. File project lên version 11; version 1–10 vẫn mở được. Sửa thêm vòng lặp `main.rs` để khi cửa sổ bị che (`rushed`) chỉ vẽ khi có khung mới thay vì quay 380 khung/giây làm nghẽn GPU.

**Đã thử trên cửa sổ thật** (bằng `tests/drive.ps1`): mở project 3 lớp 1080p60, chọn clip, mở bảng **Động / Motion**, kiểm tra cả tiếng Việt và tiếng Anh, và thu nhỏ tới kích thước tối thiểu `760 × 672` với 2 đường lớp đè đang mở — không tràn, không chồng nút.

**Hạn chế**
- Khi đo `--bench 10` ở môi trường cửa sổ bị che/không khóa vsync (`rushed`), Windows ngủ theo nhịp đồng hồ 15,6 ms nên đôi lúc có 1 khung cách 21 ms (bỏ 6–21/600 khung trong 10 giây, không khung nào trễ quá 40 ms). Trong 5 giây cửa sổ hiện bình thường, 0/295 khung bị bỏ và thời gian vẽ khung chỉ 1,6–4,8 ms.
- Chưa đo trên GPU Intel/AMD hay laptop yếu; chưa có chữ động (giai đoạn 7).
