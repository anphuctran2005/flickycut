# Kết quả giai đoạn 5

Theo [thiết kế giai đoạn 5](superpowers/specs/2026-12-25-phase5-design.md). Đo trên RTX 3050 với video và ảnh tạo bằng FFmpeg. Chưa thử trên Intel, chưa thử với ảnh và video quay thật.

## 1. Ảnh và biến đổi hình (2026-12-25)

| | Kết quả |
|---|---|
| 240 cách đặt hình ngẫu nhiên (phóng, dời, xoay, cắt, lật, độ mờ), so với kết quả tính riêng bằng CPU trên 8 triệu điểm ảnh | lệch tối đa 0,93/255; bên ngoài hình đen hoàn toàn |
| Hòa tan giữa các clip đã phóng, xoay, làm mờ | lệch tối đa 2/255 |
| Project không dùng tính năng mới, xuất bằng bản trước và bản này | hình và tiếng giống nhau từng bit |
| Ảnh xoay theo ghi chú EXIF | đúng cả 8 kiểu |
| Mở ảnh JPEG 12 megapixel | 85-113 ms |
| Tua trong cùng một ảnh, 60 lần | lâu nhất 2 ms |
| RAM khi phát 100 ảnh 12 megapixel, mỗi ảnh 0,5 giây | 62 MB lúc cao nhất ghi được, bỏ 0/19 lần đổi ảnh |

**Cách làm:** Windows tự giải mã ảnh (`platform/picture.cpp`), thu nhỏ ngay khi đọc. Ảnh được coi như một file dài 24 giờ đứng yên và clip lấy từ giữa, nên cắt, tách, chuyển cảnh dùng nguyên mã của video. Vị trí, góc, phần cắt nằm trong `Clip.pose` và chỉ đổi cách vẽ, không đọc lại file. File project lên version 8.

**Hạn chế:** GIF chỉ lấy khung đầu. Chưa quản lý màu ICC, nên ảnh Display P3 (iPhone) có thể hiện hơi nhạt. HEIC, WebP, AVIF cần phần mở rộng của Windows; chưa thử. Xem trước dùng ảnh tối đa 2560 điểm ảnh cạnh dài, nên phóng rất to thì xem trước mờ hơn file xuất.

## 2. Hai đường lớp đè (2026-12-25)

| | Kết quả |
|---|---|
| App thật phát ba video 1080p60 cùng lúc, 10 giây, hai lượt | bỏ 0/592 khung; 137-142 MB RAM, 280 MB bộ nhớ card đồ họa |
| Cùng cách đo, project một video không có lớp đè | 58-63 MB RAM, 102-105 MB bộ nhớ card đồ họa |
| Tua ngẫu nhiên 40 lần khi có đủ ba video | trung vị 149-154 ms, lâu nhất 282 ms |
| Màu khi lớp mờ 50% và ảnh trong suốt chồng lên nhau | lệch tối đa 1,8/255 |
| Tiếng của lớp đè so với cùng file đặt ở đường nhạc | giống nhau |
| Lớp xuất hiện và biến mất trong file xuất, 75 khung | đúng từng khung |
| Project cũ không có lớp đè, xuất bằng bản trước và bản này | hình và tiếng giống nhau từng bit |

RAM ở trên là phần riêng đang nằm trong RAM (private working set), như [bảng so sánh](comparison.md). Phần bộ nhớ app đã xin nhưng không nằm hết trong RAM (private bytes) là 422-430 MB với ba video.

**Cách làm:** mỗi đường lớp là một làn đọc nữa trong `Plan` (`app/sequence.rs`), nên hình, tiếng, xem trước và xuất dùng chung mã với clip. Luồng giải mã của lớp chỉ được tạo khi project có lớp. Đường lớp chỉ hiện trên timeline khi có lớp, hoặc trong lúc đang kéo một file. File project lên version 9.

**Hạn chế:** lớp đè không có chuyển cảnh, và chưa kéo được clip từ đường chính lên thành lớp. Kéo mép lớp thì thấy ngay khung ở mép, còn kéo cả lớp sang chỗ khác thì hình chỉ đổi khi thả. Tua với ba video chậm khoảng gấp đôi một video. Cửa sổ nhỏ nhất cao hơn trước (672 thay vì 640) và các đường thấp lại khi thiếu chỗ. Ba video 1080p60 cùng lúc chưa thử trên máy yếu.

## So với CapCut

Cùng một video mẫu ba lớp dựng được ở cả hai app, và hình xuất ra khớp nhau khi so bằng mắt ở một khung. FlickyCut dùng ít RAM hơn khoảng 11 lần khi phát, và xuất nhanh khoảng gấp đôi sau khi [sửa phần xuất](#xuất-nhiều-lớp-nhanh-hơn). Số liệu ở [bảng so sánh](comparison.md#ba-lớp-hình).

## Xuất nhiều lớp nhanh hơn

Lần so đầu tiên FlickyCut xuất ba lớp mất 16 giây, chậm hơn CapCut khoảng 1 giây (2026-12-26 sửa).

**Nguyên nhân:** bộ giải mã của card bận 97%, còn bộ nén chỉ khoảng 20% và CPU dưới một nhân. Riêng việc giải mã ba video này bằng FFmpeg, không vẽ không nén, cũng mất 15 giây, nên tối ưu chỗ khác không giúp gì.

**Cách sửa:** khi có nhiều video cùng lúc, CPU giải mã giúp một hoặc hai lớp. Chỉ làm vậy khi xuất, với H.264 tới 1080p, máy có từ 12 luồng (16 luồng thì hai lớp), còn trống từ 3 GB RAM và có bộ nén bằng card. Các máy khác chạy y như trước.

| Xuất 1080p30, 60 giây, nguồn 1080p60 | Trước | Sau |
|---|---|---|
| Ba video | 14,8-15,2 giây | 6,7-7,0 giây |
| Hai video | 10,9 giây (gồm khoảng 0,7 giây mở app) | 5,7-5,9 giây |
| Một video | 5,4 giây | 5,4 giây |
| RAM cao nhất với ba video | 341-343 MB | 435-454 MB |
| Tổng CPU với ba video | 7-9 giây | 54 giây |

- Mỗi lớp dùng bốn luồng. Để bộ giải mã tự chọn số luồng thì tốn thêm khoảng 220 MB mà chỉ nhanh hơn khoảng nửa giây.
- Khi cửa sổ không ở phía trước, Windows chuyển việc sang nhân tiết kiệm điện và cùng việc đó mất 12,6-14,5 giây. App giờ xin chạy đủ tốc độ trong lúc xuất.
- File xuất giống hệt từng bit dù CPU có giúp hay không; `tests/layers.py` kiểm tra việc này.

**Lỗi tìm thấy khi so hai cách giải mã:** ở mép hình, màu bị lẫn với vùng đệm nằm ngoài khung hình (video 1080 được lưu cao 1088), sai tới 64 mức trên 255 ở một, hai hàng điểm ảnh cuối của lớp đè. Đã sửa cho cả xem trước và xuất.

**Kiểm tra:** cả bộ test đạt, trừ một lần `scrubbing` có một bước tua mất đúng 40 ms (mức phải dưới 40). Chạy lại nhiều lượt thì đều đạt, và so xen kẽ với bản trước thì hai bản như nhau, nên đó là lần tua chậm hiếm gặp đã có từ trước.

**Chưa biết:** ngưỡng 12 và 16 luồng chọn theo máy này, có giả lập máy 8 và 12 luồng bằng cách giới hạn nhân. Chưa thử trên máy khác, GPU Intel hay AMD.

## Còn lại

Chưa đếm số bước: project mẫu của FlickyCut được ghi thẳng ra file, không dựng bằng chuột. Chưa so việc cắt khung, xoay, độ mờ và ảnh.
