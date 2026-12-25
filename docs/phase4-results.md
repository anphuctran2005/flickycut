# Kết quả giai đoạn 4

Theo [thiết kế giai đoạn 4](superpowers/specs/2026-12-25-phase4-design.md). Đo trên RTX 3050 với video tạo bằng FFmpeg. Chưa thử trên Intel và chưa thử với video quay thật.

## 1. Chuyển cảnh (2026-12-25)

| | Kết quả |
|---|---|
| Độ trộn màu, 50 thời điểm trong 10 đoạn chuyển | lệch tối đa 2/255 |
| Độ sáng từng khung trong file xuất, hòa tan và qua đen | lệch tối đa 0,9/255, bắt đầu và kết thúc đúng khung |
| Mức tiếng trong đoạn chuyển | lệch tối đa 0,2% so với đường cong tính trước |
| Phát 11 giây qua 10 đoạn chuyển (1080p60, 720p30, tốc độ khung thay đổi) | bỏ 0/564 khung, 201 MB |
| Tua ngẫu nhiên 40 lần trên project đó | trung vị 75-77 ms; lâu nhất thường 117-123 ms, nhưng có lượt gặp một lần 569 ms và một lần 902 ms ([chưa rõ nguyên nhân](#tua-chậm-hiếm-gặp)) |

**Cách làm:** hai clip hòa tan vào nhau nằm trên hai làn đọc riêng (`Plan` trong `app/sequence.rs`), mỗi clip vẫn chỉ được giải mã một lượt. Project không có hòa tan chỉ dùng một làn như trước. Tiếng hòa tan theo một phần tư đường tròn, nên hai tiếng khác nhau cộng lại vẫn to như một. File project lên version 5.

**Hạn chế:** trong đoạn hòa tan có hai bộ giải mã chạy cùng lúc. Hai clip vốn là một đoạn liền (vừa tách ra) thì tiếng hơi to lên khi hòa tan.

### Mất hình khi kéo qua hòa tan (đã sửa 2026-12-25)

Hai clip hòa tan được giải mã trên hai luồng. Khi kéo nhanh, hình của một clip về trước và bị ghép với khoảng trống cũ của luồng kia, nên khung xem trước hiện "Thiếu file". Nay khi mới có một hình thì chỉ vẽ hình đó. Test kéo 1.200 bước qua 10 đoạn chuyển: trước khi sửa 14 lần không có hình, sau khi sửa 0. File xuất không bị ảnh hưởng.

### Tua chậm hiếm gặp

Hai lần tua 569 và 902 ms chưa gặp lại sau hơn 2.500 lần tua có gắn đồng hồ, kể cả khi chạy nguyên bộ test 8 lượt. Vì chưa gặp lại nên chưa biết nguyên nhân. Trong các lượt đã đo, mở file và tạo bộ giải mã chỉ tốn vài ms, còn khi chương trình khác dùng chung GPU thì tua lên tới khoảng 250 ms. Thời gian tua thông thường gần như chỉ là giải mã từ khung khóa tới chỗ cần tua. Test `joined` ghi lại lần tua nào quá 300 ms. Ngày 2026-12-25 nó ghi được một lần 355 ms (tua thứ 20, tới 3.219 ms), vẫn chưa rõ nguyên nhân.

## 2. Màu (2026-12-25)

| | Kết quả |
|---|---|
| Màu GPU vẽ ra so với công thức, 9 cách chỉnh trên 14.400 điểm màu | lệch tối đa 0,56/255 |
| Bốn thanh ở 0 | giống hệt từng điểm ảnh |
| File xuất hai clip, clip sau đen trắng | clip sau không còn màu, clip trước giữ nguyên |

**Cách làm:** bốn số nằm trong `ReQuad` và được tính trong pixel shader, nên đổi màu không phải đọc lại video. Sáng là đường cong gamma, giữ nguyên điểm đen và điểm trắng. File project lên version 6.

## 3. Nhiều dải chữ (2026-12-25)

| | Kết quả |
|---|---|
| Ba chữ chồng nhau trong file xuất, 60 khung | đúng thứ tự đè và đúng khung bắt đầu, kết thúc ở mọi khung đã xét (45 khung có chữ) |
| Cửa sổ nhỏ nhất với đủ 3 dải | bảng bên trái, video và timeline đều còn đủ chỗ |

**Cách làm:** danh sách chữ xếp theo dải rồi theo thời gian, cũng là thứ tự vẽ. Dải mới mọc lên phía trên, nên clip và nhạc không nhảy chỗ khi kéo. File project lên version 7. Cửa sổ nhỏ nhất tăng từ 760x520 lên 760x640, nhân theo tỉ lệ màn hình.
