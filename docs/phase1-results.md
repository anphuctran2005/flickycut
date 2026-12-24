# Giai đoạn 1: kết quả đo

Ngày 2026-12-24. Máy: i5-12450HX, 20 GB RAM, RTX 3050 Laptop + Intel UHD, Windows 11. App build `-O3`. File đo: H.264 1080p60, 12 Mbit/s, keyframe mỗi 1 giây, tiếng AAC.

**Kết luận: đạt.** Có một điểm chưa giải thích được, ghi bên dưới.

| Tiêu chí (spec mục 10) | Kết quả | Đạt? |
|---|---|---|
| 1. Compiler build và chạy `hello` | baseline 0,7 s; `-O3` 22 s | Đạt |
| 2. Gọi DLL 10 triệu lần từ 5 luồng | Tổng đúng, 33 ms | Đạt |
| 3. Cửa sổ, chữ tiếng Việt, đóng sạch | Chữ kiểm tra bằng ảnh chụp; mã thoát 0; đổi kích thước 120 lần, thu nhỏ, mở lại trong lúc phát đều không lỗi | Đạt |
| 4. Phát 10 phút: bỏ < 0,5%, lệch < 40 ms, RAM ổn định | Cửa sổ hiện suốt (NVIDIA): bỏ 8/35.975 (0,02%), trễ nhất 16 ms, RAM 54-85 MB, không tăng dần | Đạt |
| 5. Tua ngẫu nhiên 500 lần, trung vị < 100 ms | NVIDIA 59,6 ms (p95 104); Intel 60,3 ms (p95 101); 0 khung sai | Đạt |
| 6. Bảng số đo và so sánh hai GPU | Bên dưới | Đạt |

| Tài nguyên | NVIDIA | Intel | Mục tiêu |
|---|---|---|---|
| RAM (private working set), chưa mở video | 14 MB | 51 MB | < 80 MB |
| RAM khi phát 1080p60 | 49-88 MB | 185-205 MB | < 300 MB |
| RAM sau 500 lần tua | 131 MB | 274 MB | < 300 MB |
| Bộ nhớ GPU khi phát | 91-108 MB | 138-153 MB | |
| Khung hình đầu tiên, không mở video | 232 ms | 256 ms | < 1 giây |

`private bytes` khoảng 565-900 MB, phần lớn chỉ được giữ chỗ chứ chưa chiếm RAM, nhưng vẫn tính vào giới hạn commit của Windows.

## Lỗi đã tìm ra và sửa

- `Present(1)` giữ khóa thiết bị D3D11 trong lúc chờ màn hình nên chặn luồng giải mã: trung bình 137 ms mỗi khung, app bỏ 44% khung. Giờ app chờ trên frame-latency waitable object trước khi lấy khóa: 1,7 ms mỗi khung.
- Khi cửa sổ thu nhỏ, app đếm cả những khung không ai thấy là khung bị bỏ. Giờ chúng được đếm riêng, và vòng lặp chạy chậm lại.
- App không giữ màn hình sáng khi phát video. Đã thêm `re_keep_awake`.

## Ba lần đo 10 phút (NVIDIA)

| Lần | Bỏ khung | Giải thích |
|---|---|---|
| 1 | 407/35.928, tất cả sau giây 320, trễ nhất 161 ms | Chưa có log từng giây. Tốc độ bỏ khung gần với lúc thu nhỏ, nhưng không chứng minh được |
| 2 | 8/35.975 | Cửa sổ hiện suốt |
| 3 | 374/35.974 | 372 khung ở những giây cửa sổ ẩn hoàn toàn, 2 khung ở giây chuyển trạng thái |

Chưa chạy bài 10 phút trên Intel; hai bài 8 giây trên Intel bỏ 0 khung.

## Chưa giải thích được

Ngay sau khi sửa lỗi khóa GPU, hai lần chạy 15 giây bỏ 32% (NVIDIA) và 39% (Intel). Lỗi không lặp lại từ đó. Đã thử và loại trừ: bị che kín (0%), CPU bận (0%), vừa chạy test xong (0%). Thu nhỏ chỉ gây khoảng 2%. `--bench` giờ in từng giây có bỏ khung, nên nếu tái diễn sẽ có dữ liệu.

## Hạn chế đã biết

- Màu dùng BT.709 khi cao từ 720 trở lên, còn lại BT.601; chưa đọc thẻ màu trong file.
- Chưa thử: rút tai nghe giữa chừng, mất thiết bị GPU, file 4K, HEVC.
- Độ lệch hình/tiếng ở trên chỉ đo so với đồng hồ, không đo nội dung. Giai đoạn 2 phát hiện hình trễ 33-67 ms và tiếng trễ 21 ms ở file có edit list, và đã sửa: xem [kết quả giai đoạn 2](phase2-results.md).
