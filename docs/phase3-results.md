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

## Task 3: tốc độ clip (2026-12-25)

Đo trên máy chỉ có RTX 3050, không có Intel UHD, nên **chưa có số đo trên Intel**.

| | Kết quả |
|---|---|
| Hình và tiếng trong file xuất, 0,25x đến 4x (7 tốc độ) | lệch nhau tối đa 18 ms (mục tiêu 40 ms), ở 0,5x |
| Cao độ, tiếng 1000 Hz và tiếng trầm 110 Hz có họa âm | giữ nguyên, lệch dưới 0,1 Hz |
| Âm lượng của tiếng đều sau khi đổi tốc độ | 94-102% mức trung bình |
| Phát 1080p60 ở 4x, 8 giây | bỏ 0/474 khung, 111 MB (1x: 0/472, 65 MB) |

Thời lượng, tách và cắt mép được thử ở mọi tốc độ từ 25% đến 400% trong `app/test_logic.rt`. Đã thử qua cửa sổ thật: đổi tốc độ, hoàn tác, làm lại, cắt mép, tách, lưu, và cửa sổ hẹp nhất.

**Cách làm:** `Clip.len` là độ dài trên timeline, phần của file được dùng là `len * speed / 100`. File project lên version 4. `app/stretch.rt` ghép các mẩu tiếng 40 ms (20 ms nếu dưới 0,5x), mỗi mẩu lấy ở chỗ khớp nhất với mẩu trước (WSOLA). Khi chạy nhanh, app bỏ những khung không kịp hiện trong 1/60 giây.

**Lỗi có từ trước, đã sửa:** app có lúc treo hẳn khi tua hoặc hoàn tác. Luồng vẽ và luồng giải mã lấy hai khóa trong DLL theo thứ tự ngược nhau (`tex_remove` trong `platform/render.cpp`). `test_platform locks` treo với DLL cũ và xong trong 1,3 giây với DLL mới; kịch bản từng treo chạy lại 10 lần đều qua.

**Hạn chế:** mới thử bằng tiếng tổng hợp, chưa nghe thử với giọng nói hay nhạc thật. Nhạc nền không đổi tốc độ được và không dời theo khi clip dài ra hay ngắn lại.

`tests/run.ps1` giờ chạy song song mọi phần trừ phần đo phát video, mất khoảng 30 giây.

## Task 4: tua video có keyframe thưa, NVIDIA (2026-12-25)

RTX 3050. File thử tạo bằng FFmpeg (`sparse.mp4`: 1280x720 60 khung/giây, xoay 90°, keyframe cách nhau 5 giây), không phải video điện thoại ở giai đoạn 2. Tua ngẫu nhiên 60 lần, chạy hai lượt, không lần nào sai khung.

| Trung vị (p95) | Trước | Sau |
|---|---|---|
| `sparse.mp4` | 122-123 ms (217-231) | **80-81 ms** (187-189) |
| Như trên nhưng 1920x1080, có B-frame | 321-322 ms (539-570) | **201-208 ms** (433-450) |
| `bench60.mp4`, keyframe mỗi giây | 60-62 ms (95-109) | 46-47 ms (84-85) |

Kéo đầu phát liên tục 1 giây trên `sparse.mp4` giờ hiện 13-90 hình; phát 1080p60 ở 1x và 4x vẫn bỏ 0/475 khung.

- **Giới hạn là phần cứng:** GPU cần khoảng 0,7 ms cho mỗi khung 720p và 1,7 ms cho mỗi khung 1080p, nên 1080p với keyframe thưa không xuống dưới 100 ms được nếu chỉ giải mã.
- Bộ giải mã chạy ở chế độ độ trễ thấp, không giữ lại nhiều khung trước khi trả khung đầu.
- Nếu keyframe của đích nằm sau chỗ đang đọc thì đọc tiếp, không quay lại (`re_media_seek`).
- Tua tới một chút thì dùng ngay các khung đã giải mã sẵn. Lần tua bị lần sau vượt qua vẫn hiện hình của nó, nên hình không đứng yên khi kéo.

**Còn lại của Task 4:** bỏ khung và RAM trên Intel, cần máy có Intel UHD.

## Bổ sung những gì thiết kế yêu cầu (2026-12-25)

RTX 3050. Các lần "mất thiết bị" dưới đây là giả lập trong DLL (`re_test_lose`), **chưa** rút tai nghe thật hay làm driver khởi động lại thật.

| | Kết quả |
|---|---|
| Mất GPU khi đang phát (`--bench 5 --lose 1`) | phát tiếp sau 141-162 ms, project còn nguyên |
| Mất thiết bị tiếng, rồi không còn thiết bị nào, rồi có lại, trong 5 giây | đầu phát chậm lại tổng cộng 77-136 ms, hình vẫn theo kịp |
| Chép cả thư mục project sang chỗ khác | mở bản chép dùng video của bản chép |
| CPU khi cửa sổ bị che, phát 1080p60 trong 6 giây | 4,4 giây CPU trước, 0,9-1,1 giây sau; bỏ 0/358 khung |
| Bấm tiến khung 60 lần liền ở 4x, video có keyframe thưa | trước: 25-29 lần mất từ 40 ms trở lên; sau: 0, lâu nhất 17 ms |

- **Đường dẫn:** project lưu thêm `relative`. Khi mở, app thử file cạnh project trước, rồi tới đường dẫn tuyệt đối. File phục hồi chỉ có đường dẫn tuyệt đối.
- **Mất GPU:** app đóng mọi file đang đọc, tạo lại thiết bị, thử trong tối đa 10 giây. Không được thì lưu phục hồi, báo và đóng; nhánh thất bại này chưa được thử. Đang xuất thì phải xuất lại.
- **Tiếng:** không có thiết bị nào thì app chạy theo đồng hồ của máy. Thiết bị mặc định đổi thì chuyển theo trong khoảng 1 giây.
- **Ảnh thu nhỏ** được giữ trong `%LOCALAPPDATA%\RattleEdit\cache`, tối đa 200 MB, xóa bản cũ nhất trước.

**Lỗi có từ trước, đã sửa:** khi mất thiết bị tiếng, hình đứng yên dù tiếng chạy tiếp. Bấm tiến khung đúng lúc đang giải mã thì mất khung kế tiếp. Ở tốc độ trên 1x, bấm tiến chỉ nhích một khung của file thay vì 1/60 giây.

## Bản xem nhẹ (proxy) (2026-12-25)

RTX 3050, video tạo bằng FFmpeg. Chưa thử với video điện thoại thật và chưa thử trên Intel.

| | Kết quả |
|---|---|
| Tua ngẫu nhiên 30 lần, `sparse.mp4` (720p60, keyframe cách 5 giây), trung vị | 99-106 ms với file gốc, **5-6 ms** với bản nhẹ (lâu nhất 18-33 ms) |
| Tạo bản nhẹ của 11 giây 720p60 | 0,8 giây, 8,3 MB |
| Từng khung của bản nhẹ so với file gốc | đủ khung (660 và 369), lệch tối đa 18 µs, màu lệch trung bình dưới 1,5/255 |

- **Khi nào có:** app tự tạo cho video từ 720p trở lên mà một lần tua có thể bắt GPU giải mã hơn khoảng 150 ms. Thanh trên cùng hiện tiến độ. Video tua đã nhanh thì không tạo.
- **Bản nhẹ:** cạnh ngắn 720, keyframe cách nhau khoảng 1/4 giây, không có tiếng, nằm trong cache, tối đa 1,8 GB, xóa bản cũ nhất trước.
- **Chỉ để xem trước.** Xuất file luôn dùng video gốc. Bản nhẹ hỏng hay bị xóa thì app dùng lại file gốc.
- Việc tạo dừng khi đang phát hoặc đang kéo, và bị bỏ khi xuất (cả app chỉ có một bộ mã hóa), rồi tự làm lại từ đầu sau đó.
- Bộ chuyển màu của Windows tự thêm bớt khung cho đều, nên phải tắt bằng `MF_XVP_DISABLE_FRC`.

**Hạn chế:** cửa sổ rất lớn thì hình xem trước 720p kém nét hơn bản xuất. Đóng app giữa chừng thì lần sau làm lại từ đầu.
