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
