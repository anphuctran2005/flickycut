# Giai đoạn 4: chuyển cảnh, màu, nhiều dải chữ

Trạng thái: đã duyệt 2026-12-25. Làm lần lượt ba phần; mỗi phần là một bản chạy được, có test, số đo và commit riêng. File project tăng một version sau mỗi phần (5, 6, 7), các version cũ vẫn mở được. Mọi thay đổi đều hoàn tác được, xem trước và xuất dùng chung mã.

## 1. Chuyển cảnh

- **Kiểu:** hòa tan (clip trước mờ dần vào clip sau) và qua đen.
- **Dùng:** giữa hai clip liền nhau có một nút nhỏ trên timeline. Bấm để thêm hòa tan 0,5 giây; bấm lần nữa để chọn kiểu, thời lượng (0,2-2 giây) hoặc xóa.
- **Tổng thời lượng video không đổi**, nên nhạc và chữ không lệch. Đoạn chuyển nằm giữa điểm cắt, lấy phần video đã bị cắt bỏ ở hai bên. Clip nào không còn phần dư thì giữ yên khung cuối (hoặc khung đầu).
- **Tiếng** của hai clip cũng chuyển dần. Phần dư không còn thì là im lặng.
- **Dữ liệu:** clip sau giữ `join: { kind, len }` với clip đứng trước nó. Mỗi bên dùng tối đa nửa độ dài clip; clip ngắn lại thì đoạn chuyển tự ngắn theo. Dời, xóa clip làm nó đứng đầu thì đoạn chuyển không có tác dụng nhưng vẫn còn để hoàn tác. Tách clip: phần sau không có đoạn chuyển.
- **Kỹ thuật:** `Source` đọc hai file cùng lúc trong đoạn chuyển, `Pic` mang thêm khung thứ hai và độ trộn. Tốn thêm một bộ giải mã (tới khoảng 100 MB) trong lúc đó.
- **Đạt khi:** từng khung xuất ra có độ trộn đúng trong 2/255; tổng năng lượng tiếng không nhảy bậc; phát 1080p60 qua 10 điểm chuyển bỏ dưới 0,5% khung.

## 2. Màu

- **Chỉnh cho từng clip:** sáng, tương phản, đậm màu, ấm/lạnh; mỗi thanh từ -100 đến 100, giữa là 0.
- **Bộ lọc sẵn:** đen trắng, ấm, lạnh, rực. Bộ lọc chỉ đặt sẵn bốn thanh trên, không phải hiệu ứng riêng.
- **Dùng:** chọn clip, bấm **Màu**, bảng hiện bên trái như bảng chữ. Có nút áp dụng cho mọi clip và nút về mặc định. Không ảnh hưởng tới chữ.
- **Kỹ thuật:** tính trong pixel shader, thêm bốn số vào `ReQuad`. Tất cả ở 0 thì hình giống hệt bây giờ.
- **Đạt khi:** màu xuất ra khớp công thức trong 3/255, clip ở mặc định không đổi điểm ảnh nào.

## 3. Nhiều dải chữ

- **Tối đa 3 dải**, nên ba chữ hiện cùng lúc được. Dải trên đè lên dải dưới.
- **Dùng:** chữ mới vào dải trống đầu tiên tại đầu phát. Kéo lên hoặc xuống để đổi dải. Timeline chỉ hiện các dải đang có chữ, cộng một dải trống khi đang kéo.
- **Dữ liệu:** `Title.lane` từ 0 đến 2. Quy tắc không chồng nhau áp dụng trong từng dải. Project cũ mở ra ở dải 0.
- **Đạt khi:** ba chữ cùng lúc xuất ra đúng khung, đúng thứ tự đè; cửa sổ hẹp nhất vẫn dùng được với đủ 3 dải.

## Không làm

Chuyển cảnh trượt/xoay, đường cong màu, LUT, hiệu ứng động cho chữ, đổi phông.
