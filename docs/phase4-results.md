# Kết quả giai đoạn 4

Theo [thiết kế giai đoạn 4](superpowers/specs/2026-12-25-phase4-design.md). Đo trên RTX 3050 với video tạo bằng FFmpeg. Chưa thử trên Intel và chưa thử với video quay thật.

## 1. Chuyển cảnh (2026-12-25)

| | Kết quả |
|---|---|
| Độ trộn màu, 50 thời điểm trong 10 đoạn chuyển | lệch tối đa 2/255 |
| Độ sáng từng khung trong file xuất, hòa tan và qua đen | lệch tối đa 0,9/255, bắt đầu và kết thúc đúng khung |
| Mức tiếng trong đoạn chuyển | lệch tối đa 0,2% so với đường cong tính trước |
| Phát 11 giây qua 10 đoạn chuyển (1080p60, 720p30, tốc độ khung thay đổi) | bỏ 0/564 khung, 201 MB |
| Tua ngẫu nhiên 40 lần trên project đó | trung vị 75-77 ms; lâu nhất 117 ms ở một lượt, 569 ms ở lượt khác |

**Cách làm:** hai clip hòa tan vào nhau nằm trên hai làn đọc riêng (`Plan` trong `app/sequence.rt`), mỗi clip vẫn chỉ được giải mã một lượt. Project không có hòa tan chỉ dùng một làn như trước. Tiếng hòa tan theo một phần tư đường tròn, nên hai tiếng khác nhau cộng lại vẫn to như một. File project lên version 5.

**Hạn chế:** trong đoạn hòa tan có hai bộ giải mã chạy cùng lúc. Hai clip vốn là một đoạn liền (vừa tách ra) thì tiếng hơi to lên khi hòa tan.
