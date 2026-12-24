# Giai đoạn 2: kết quả

Ngày 2026-12-24. Cùng máy với [giai đoạn 1](phase1-results.md): i5-12450HX, 20 GB RAM, RTX 3050 Laptop + Intel UHD. App build `-O3`.

**Đã chạy được:** thêm video bằng kéo thả hoặc hộp thoại, đổi thứ tự, cắt đầu/cuối, tách, xóa, tắt tiếng, hoàn tác/làm lại, lưu, mở, tự lưu và khôi phục, tìm lại file thiếu, xuất MP4.

Kịch bản "hoàn thành" trong spec mục 11 đã chạy qua cửa sổ thật, bằng sự kiện chuột/phím do script gửi (`tests/drive.ps1`), và kiểm tra bằng file project đã lưu, `ffprobe` và ảnh chụp. Chưa có người dùng thật nào thử mà không được hướng dẫn. File xuất được kiểm tra bằng `ffprobe`/`ffmpeg`, chưa mở bằng trình phát mặc định của Windows.

## Số đo

| | NVIDIA | Intel | Mục tiêu |
|---|---|---|---|
| Khung hình đầu tiên, có hoặc không có video | 380-463 ms | chưa ghi | < 1 giây |
| RAM khi chưa mở video | 42 MB | 58 MB | < 80 MB |
| RAM khi phát project 3 clip 1080p60/720p | 85-92 MB | 215 MB | < 300 MB |
| Tua 1080p60, 100 lần | 61 ms, p95 98 | 63 ms, p95 106 | trung vị < 100 ms |
| Xuất 21 giây, 1080p30 | 2,1 giây | 4,5 giây | |
| RAM khi xuất | 253 MB | **550 MB** | chưa đặt mục tiêu |
| Phát 10 phút, 10 chỗ nối | chưa đo | bỏ 94/35.992 (0,26%), trễ nhất 17 ms | bỏ < 0,5% |
| RAM khi phát project dài 1080p60 | chưa đo | 217-221 MB; **375-384 MB** trong 5-10 giây đầu sau khi mở | < 300 MB |

RAM là private working set. Bài 10 phút chạy trước khi sửa lỗi RAM bên dưới; sau khi sửa, chạy lại 75 giây qua một chỗ nối thì bỏ 9/4.494 khung (0,2%). RAM lúc mới mở vượt mục tiêu, có lẽ do bộ giải mã tạo ảnh thu nhỏ; chưa xác minh.

| File 4K60 (chỉ đo NVIDIA, 10 giây) | Bỏ khung | RAM | Tua, 60 lần |
|---|---|---|---|
| H.264 45 Mbit/s | 0 | 108-172 MB, 361 MB lúc vừa mở | 197 ms, p95 331 |
| HEVC 30 Mbit/s | 0 | 84-180 MB | 86 ms, p95 151 |

Màu của file xuất lệch tối đa 2/255 so với màu gốc.

`rattleedit.exe` và `re_platform.dll` cộng lại 1,1 MB.

## Lỗi đã tìm ra và sửa

- Media Foundation bỏ qua edit list của MP4: hình trễ 33-67 ms ở file có B-frame, tiếng trễ 21 ms. Giai đoạn 1 chỉ đo độ lệch so với đồng hồ nên không thấy. Giờ app tự đọc edit list và bù (`app/mp4.rt`). File thử có tiếng "bíp" ở giây 1: bíp nghe ở 1002,7 ms, cả khi phát lẫn trong file xuất.
- Gói AAC đầu tiên sau khi tua bị méo, nên bộ trộn đọc sớm 50 ms rồi bỏ phần đó.
- File đọc xong đúng lúc đang kéo clip có thể làm lệch chỉ số clip đang kéo. Giờ kết quả chờ đến khi thả chuột.
- App mở file của clip kế tiếp ngay từ đầu clip hiện tại và giữ nó, tốn khoảng 100 MB trên Intel (311-334 MB khi phát). Giờ chỉ mở khi còn 2 giây.
- Mở project khác có thể nhận nhầm ảnh thu nhỏ của project trước.

## Thử với một video quay bằng điện thoại

H.264 1280x720 xoay 90°, tốc độ khung thay đổi (trung bình 59), 11 giây, keyframe cách nhau khoảng 5 giây.

| | NVIDIA | Intel |
|---|---|---|
| Bỏ khung khi phát | 2/645 (0,3%) | **12/645 (1,9%)** |
| Tua, 60 lần | **130 ms**, p95 190 | 74 ms, p95 111 |
| Xuất 1080x1920, 30 khung/giây | 1,2 giây | 2,4 giây |

110 khung của file xuất được so với bản gốc: khung nào cũng là đúng khung phải hiện ở thời điểm đó. Tiếng lệch 0 ms.

- Đã sửa: video dọc bị xuất trong khung ngang với hai dải đen lớn. Giờ khung xuất theo hướng của clip đầu tiên, và chọn lại được trong hộp thoại.
- Chưa đạt mục tiêu: tua trên NVIDIA (keyframe thưa nên phải giải mã nhiều khung), bỏ khung trên Intel.

## Chưa giải thích được

Một lần phát 18 giây trên Intel bỏ 53/809 khung, có lần vẽ mất 671 ms. Lúc đó một phép thử xuất video khác có thể đang chạy cùng lúc. Chạy riêng ba lần thì bỏ 2/590, 0/592 và 6/591 khung (0-1%) trong 10 giây đầu, nên trên Intel vẫn có lần vượt mức 0,5%.

## Chưa làm hoặc chưa thử

- Sóng âm trên timeline và cache ảnh thu nhỏ trên đĩa. Ảnh thu nhỏ được tạo lại mỗi lần mở.
- Rút tai nghe khi đang phát; mất thiết bị GPU; 4K trên Intel.
- Ctrl+Shift+S và Ctrl+lăn chuột. Các phím tắt khác có Ctrl đã thử.
- Project không lưu đường dẫn tương đối như spec. Khi mở, app tìm file trong thư mục của project và các thư mục con theo đường dẫn cũ.
