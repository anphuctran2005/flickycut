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

## 3. Hiệu ứng (2026-12-28)

| | Kết quả |
|---|---|
| 12 hiệu ứng (Phát sáng, Tối viền, Nhiễu phim, Sắc nét CAS, Mờ Gaussian, Mờ phóng, Lệch sắc, Mắt cá, Glitch, VHS, Rung máy, Ánh chớp) trên ảnh thật | cả 12 chạy đúng, kiểm chứng pixel riêng cho Tối viền, Phát sáng (quầng sáng ngoài mép), Mờ Gaussian (mềm mép hai bên), Lệch sắc (tách kênh R/B) |
| Xuất 60 khung 720p30 với 3 hiệu ứng chồng nhau (`Phát sáng 90% + Tối viền 80% + Nhiễu phim 60%`), kiểm tra bằng Python (`tests/fx.py`) | tâm sáng `0,988`, quầng bloom ngoài hộp `0,322`, góc tối `0,000`, độ biến thiên hạt giữa các khung `0,0133` — đạt |
| Bốn project không dùng hiệu ứng (`layers.mp4`, `keys.mp4`, `plain_wide.mp4`, `join_dissolve.mp4`) so với bản `64782de` | hình và tiếng giống từng bit (MD5 trùng nhau) |
| Phát 1080p60 (`bench60.mp4`) với 3 hiệu ứng chồng nhau (`Phát sáng 70% + Lệch sắc 60% + Nhiễu phim 50%`), 10 giây (`--bench 10`) | 5 giây đầu cửa sổ hiển thị bình thường: bỏ 0/297 khung (trễ tối đa 2,8 ms); cả 10 giây: bỏ 2/597 khung (0 khung quá 40 ms); thời gian vẽ mỗi khung **1,65–1,71 ms**; RAM **70 MB** lúc cuối (đỉnh **86 MB**), VRAM **107 MB**; mở khung đầu **277 ms** |
| Dung lượng app (`flickycut.exe` + `fc_platform.dll`) | 1,56 MB (giới hạn 20 MB) |

**Cách làm:** `fc_platform.h` thêm `FcEffect` và `fc_fx_apply` (`FC_ABI` lên 14). `platform/render.cpp` giữ một bể render target dùng lại (tối đa 12 slot, cấp phát theo nhu cầu, không tạo/hủy texture mỗi khung) và shader `FX_SHADER` cho cả 12 hiệu ứng (Bloom 4 pass tách trục ở nửa độ phân giải với ngưỡng mềm, Gaussian Blur 2 pass tách trục, Sharpen kiểu CAS). Xem trước và xuất cùng gọi `Plan::placed_fx` với bán kính co giãn theo chiều cao khung hình. File project lên version 12; version 1–11 vẫn mở được.

**Đã thử trên cửa sổ thật** (`tests/drive.ps1`): mở project 1080p60 có 3 hiệu ứng chồng nhau, kiểm tra bảng **Hiệu ứng / Effects** bằng cả tiếng Việt và tiếng Anh, và thu nhỏ tới kích thước tối thiểu `760 × 672` — không tràn, không chồng nút.

**Hạn chế**
- Chưa có đường hiệu ứng độc lập trên timeline (hiện gắn theo từng clip/lớp đè, xếp chồng tối đa 3 hiệu ứng và có nút **Cho mọi clip**); sẽ cân nhắc thêm khi làm phần 5 (bắt nhịp nhạc).
- Chưa đo trên GPU Intel/AMD hay laptop yếu; chưa so cạnh nhau với CapCut PC.

## 4. Chuyển cảnh mới (2026-12-28)

| | Kết quả |
|---|---|
| 12 kiểu chuyển cảnh (`Hòa tan`, `Qua đen`, `Chớp trắng`, `Trượt 4 hướng`, `Phóng vào`, `Thu ra`, `Xoay`, `Xóa mờ`, `Glitch`) ở giữa vết cắt | cả 12 vẽ đúng, không lỗi |
| Xuất 120 khung 720p60 (`tests/joins.py`) | `dissolve` lệch tối đa 0,9/255; `black` 0,4/255; `slide_left` tỉ lệ vùng trắng lệch tối đa **0,017** so với đường cong bậc 3; `flash` đạt đỉnh trắng **235,0/255** tại đúng khung 60 |
| Bốn project không dùng chuyển cảnh mới (`layers.mp4`, `keys.mp4`, `plain_wide.mp4`, `join_dissolve.mp4`) so với bản `64782de` | hình và tiếng giống từng bit (MD5 trùng nhau) |
| Phát 1080p60 qua 6 chuyển cảnh mới liên tiếp (`SlideLeft`, `ZoomIn`, `Spin`, `Blur`, `Glitch`, `Flash`), 10 giây (`--bench 10`) | 5 giây đầu cửa sổ hiển thị bình thường: bỏ 0/297 khung; cả 10 giây: bỏ 3/598 khung (0 khung quá 40 ms); RAM **200 MB**, VRAM **227 MB**; mở khung đầu **276 ms** |

**Cách làm:** Mở rộng `timeline::Kind` lên 12 kiểu và thêm `Edit::SetJoins` (nút **Cho mọi vết cắt**, hoàn tác trong một bước). Không đổi `FC_ABI` (vẫn là 14): 4 kiểu trượt và xoay dùng nhòe chuyển động (`Quad.blur`) theo đạo hàm đường cong bậc ba; phóng/thu, xóa mờ và glitch dùng lại shader `fc_fx_apply` có đỉnh cường độ tại `p = 0,5`; `Dissolve` và `Black` giữ nguyên đường vẽ cũ. File project lên version 13; version 1–12 vẫn mở được.

**Đã thử trên cửa sổ thật** (`tests/drive.ps1`): mở bảng **Chuyển cảnh / Transition** lưới 3×4 trên project 7 clip 1080p60, kiểm tra biểu tượng trên các vết cắt, cả hai ngôn ngữ và cỡ nhỏ nhất `760 × 672` — không tràn, không chồng nút.

**Hạn chế**
- Trong một lượt chạy toàn bộ `tests\run.ps1` song song, `poses` trượt ngưỡng 20 ms một lần (`29,5 ms` do tranh CPU với 20 tiến trình); chạy riêng đạt ngay (`1,5 ms`). Không nới ngưỡng test.
- Chưa đo trên GPU Intel/AMD hay laptop yếu; chưa so cạnh nhau với CapCut PC.

## 5. Bắt nhịp nhạc (2026-12-28)

| | Kết quả |
|---|---|
| Bắt nhịp thuần Rust (`app/beats.rs`) trên trống tổng hợp 90, 120 và 140 BPM | nhận đủ nhịp, sai số tối đa ≤ 20 ms; âm thanh im lặng trả 0 nhịp |
| Bắt nhịp trên file MP3 thật (`media/ticks.mp3`, 20 giây đầu, nhịp mỗi 1,0 s) | nhận **20/20 nhịp**, sai số tối đa **0,0 ms** |
| Lưu/mở file project version 14 có `beats: true` và mở lại version 13 | đúng nguyên trạng |

**Cách làm:** `app/beats.rs` (không thêm crate) phân tích PCM 48 kHz ngay trong luồng `Loader::wave` (không đọc lại file): tách dải trầm (~180 Hz) và dải cao theo bước 10 ms, tính hàm khởi phát nén log trừ nền cục bộ, ước lượng nhịp độ 60–180 BPM bằng tự tương quan, dò chuỗi nhịp tối ưu bằng quy hoạch động kiểu Ellis và tinh chỉnh về đỉnh cục bộ trong ±30 ms. `Sound` thêm cờ `beats: bool` (mặc định `false`, project version 14). Khi bật **Bắt nhịp / Beats** trên đoạn nhạc, vạch nhịp hiện dọc sóng âm và đầu phát, mép cắt clip, lớp đè, chữ, keyframe tự hít vào nhịp.

**Đã thử trên cửa sổ thật** (`tests/drive.ps1`): mở project có `ticks.mp3` bật **Bắt nhịp / Beats**, kiểm tra vạch nhịp bám đúng mép đầu từng tiếng gõ trên sóng âm, cả hai ngôn ngữ và cỡ nhỏ nhất `760 × 672` — không tràn, không chồng nút.

**Hạn chế**
- Trong lượt chạy song song cả bộ `tests\run.ps1`, lỗi đã biết ở `scrubbing` xuất hiện một lần (`400%: 5/60 bước ≥ 40 ms, lâu nhất 141 ms`); chạy riêng đạt ngay (`0/60 bước ≥ 40 ms, lâu nhất 16 ms`). Không nới ngưỡng test.
- Bắt nhịp hiện áp dụng cho đường nhạc (`Sound`), chưa tách riêng từ tiếng của clip video; chưa so cạnh nhau cả giai đoạn 6 với CapCut PC.
