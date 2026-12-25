# Giai đoạn 5: ảnh, biến đổi hình, lớp đè

Trạng thái: hướng đi và thứ tự đã duyệt 2026-12-25 ([lộ trình](../../roadmap.md)). Hai phần; mỗi phần là một bản chạy được, có test, số đo và commit riêng. File project lên version 8 rồi 9, các version cũ vẫn mở được. Mọi thay đổi đều hoàn tác được, xem trước và xuất dùng chung mã.

## 1. Ảnh và biến đổi hình

**Ảnh**
- Thêm ảnh như thêm video: kéo thả, chọn file. Vào timeline dài 3 giây, kéo mép để ngắn hay dài tùy ý. Không có tốc độ và âm lượng.
- Windows tự giải mã (WIC): JPEG, PNG, BMP, GIF (chỉ khung đầu), TIFF; WebP, HEIC, AVIF nếu máy có phần mở rộng. Phần trong suốt của PNG được giữ. Ảnh chụp điện thoại được xoay theo ghi chú EXIF.
- **Dữ liệu:** ảnh là một file "dài" 24 giờ đứng yên, clip mới lấy từ giữa. Nhờ vậy cắt, tách, nối, chuyển cảnh dùng nguyên mã của video, kéo được cả hai mép.
- **Nhẹ:** ảnh được thu nhỏ khi đọc, cạnh dài tối đa 2560 điểm ảnh khi xem trước và 4096 khi xuất. Chỉ mở ảnh kế tiếp trước 2 giây, nên trăm ảnh trên timeline không tốn hơn vài ảnh. Kéo đầu phát trong cùng một ảnh không đọc lại file.

**Biến đổi hình, cho từng clip**
- Phóng 10-1000%, vị trí, xoay từng độ, cắt khung bốn cạnh, lật ngang/dọc, độ mờ 0-100%.
- **Dùng:** bấm vào hình trên khung xem trước để chọn clip; kéo để dời (hít vào giữa), kéo góc để phóng, kéo nút tròn để xoay. Nút **Hình** mở bảng bên trái với thanh kéo, lật, xoay 90°, lấp khung, về mặc định, cho mọi clip. **Cắt khung** hiện cả hình với phần bỏ đi tối lại, có sẵn tỉ lệ 9:16, 16:9, 1:1, 4:5.
- **Dữ liệu:** `Clip.pose`. 100% nghĩa là phần hình còn lại sau khi cắt vừa khít khung. Cắt tính trên hình gốc, sau đó mới lật, xoay.
- **Kỹ thuật:** `FcQuad` thêm góc xoay; shader làm mịn mép khi xoay. Sửa hình không đọc lại file, như sửa màu.
- **Đạt khi:** mặc định không đổi điểm ảnh nào; vị trí, góc, cắt, lật xuất ra đúng trong 1 điểm ảnh; độ mờ và hòa tan đúng trong 2/255.

## 2. Hai đường lớp đè

- Video hoặc ảnh nằm trên đường chính, tối đa hai lớp cùng lúc. Có thời điểm riêng như nhạc và chữ, không chạy theo khi clip chính đổi.
- Kéo file lên trên đường clip để đặt; kéo ngang để dời, lên xuống để đổi đường. Lớp mới bắt đầu ở nửa khung để thấy được cả hai hình.
- Dùng chung mọi thứ của phần 1: hình, màu, cắt, tách, tốc độ, tiếng. Không có chuyển cảnh.
- Thứ tự vẽ: đường chính, lớp 1, lớp 2, chữ.
- **Đạt khi:** ba hình 1080p60 phát cùng lúc bỏ dưới 0,5% khung trên máy này và dùng không quá 400 MB RAM; không có lớp đè thì RAM và số luồng giải mã như trước.

## Không làm trong giai đoạn này

Keyframe, trộn lớp, mặt nạ, phông xanh, ảnh động GIF, quản lý màu ICC (ảnh Display P3 hiện hơi nhạt).
