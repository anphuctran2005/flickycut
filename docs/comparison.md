# So sánh với CapCut, Concat và Cutlass

Đo ngày 2026-12-25 trên i7-14700KF, 32 GB RAM, RTX 3050, Windows 11. Đây là máy mạnh: bảng cho biết các app hơn kém nhau thế nào trên cùng một máy, **chưa** cho biết app nào chạy được trên máy yếu.

Cùng một video H.264 1080p60 dài 60 giây (tạo bằng FFmpeg, 12 Mbps), timeline 60 hình/giây, cửa sổ 1400x900.

| | FlickyCut (`d37d912`) | CapCut 9.8.0 | Concat 0.2.14 | Cutlass 0.9.2 |
|---|---|---|---|---|
| Dung lượng sau khi cài | ~1,1 MB | 1.822 MB | 351 MB | 131 MB |
| Từ lúc chạy tới khi hiện cửa sổ | ~0,08 giây | 4-11 giây | ~1,05 giây | ~0,6 giây |
| RAM khi đứng yên | 77-82 MB | ~1.940 MB | 372 MB | 321 MB |
| RAM khi phát | 70 MB | ~1.945 MB | 1.107 MB | 336 MB |
| CPU khi phát (100% là một nhân) | 12-14% | 28-38% | 45-46% | 106% |
| Bộ nhớ card đồ họa khi phát | 84 MB | 710-722 MB | 804 MB | 428 MB |
| Xuất 1080p60 | 6,8-7,3 giây | 8-9 giây | 16,3-16,5 giây | 42-43 giây |
| RAM cao nhất khi xuất | 159-175 MB | ~2.450 MB | ~660 MB | ~575 MB |
| File xuất | 130 MB | 105 MB | 178 MB | 87 MB |

## Ba lớp hình

Đo cùng ngày, sau [giai đoạn 5](phase5-results.md): video trên làm nền, cộng hai bản của chính nó thu còn 41% ở góc trên trái và góc dưới phải. Cửa sổ 1400x900, mỗi số đo hai lượt.

| | FlickyCut | CapCut 9.8.0 |
|---|---|---|
| RAM khi đứng yên | 92-138 MB | 1.817-1.891 MB |
| RAM khi phát | 150-168 MB | ~1.890 MB |
| CPU khi phát (100% là một nhân) | 16-19% | 39-41% |
| Bộ nhớ card đồ họa khi phát | 191 MB | 622 MB |
| Xuất 1080p30 | **7,3-7,6 giây** | 15,2 giây |
| RAM cao nhất khi xuất | 435-454 MB | 2.397-2.435 MB |
| File xuất | 88 MB | 70 MB |

- Timeline của CapCut ở đây là 30 hình/giây (mặc định của nó), không phải 60 như bảng trên: tôi không đổi được bằng script. FlickyCut phát ở 60, tức là làm nhiều việc hơn mà vẫn tốn ít CPU hơn.
- Thời gian xuất của CapCut tính từ lúc bấm Export ở cửa sổ chính, gồm khoảng 1 giây mở hộp thoại; của FlickyCut là cả lần chạy `--export`, gồm lúc khởi động. Cả hai file đủ 1.800 khung. Bitrate khác nhau (12 và 9,8 Mbps).
- Phần phát của FlickyCut đo ở `8464306`, phần xuất đo lại ngày 2026-12-26 sau khi [cho CPU giải mã giúp](phase5-results.md#xuất-nhiều-lớp-nhanh-hơn); trước đó là 16,0-16,3 giây và 341-343 MB. Trên máy yếu hơn 12 luồng, nó vẫn xuất theo cách cũ.
- CapCut đo trong một phiên, FlickyCut mở lại cho mỗi lượt. Không đo số khung bị rớt của CapCut.

## Cách đo

- RAM là phần bộ nhớ riêng đang nằm trong RAM (private working set), cộng mọi tiến trình của app. Mỗi app đo hai lượt, sau khi CPU đã lắng.
- "Hiện cửa sổ" là lúc cửa sổ xuất hiện, chưa chắc đã vẽ xong nội dung. FlickyCut tự ghi khung hình đầu tiên vẽ xong sau khoảng 0,3 giây; ba app kia chưa đo được mốc này.
- Proxy (bản xem trước nhẹ) để theo mặc định: Concat và Cutlass tự tạo khi mở video lần đầu, mất khoảng 9 giây và gần 3 phút, và bảng đo sau khi tạo xong. CapCut mặc định tắt; FlickyCut không dùng.
- Mỗi app xuất H.264 theo thiết lập mặc định, chỉ đặt 60 hình/giây. Cả bốn file đều đủ 3.600 khung. Bitrate khác nhau nên thời gian xuất không phải so ở cùng chất lượng.
- FlickyCut xuất bằng một bản build đổi mặc định từ 30 sang 60 hình/giây, vì `--export` cố định ở 30; trong cửa sổ thì chọn được 60. Concat và Cutlass xuất qua chế độ không cửa sổ (MCP) của chính chúng.
- CapCut bắt đầu xuất ngầm ngay khi hộp thoại xuất mở ra, chưa cần bấm nút. Con số 8-9 giây tính từ lúc đó.

## Hạn chế

- Chưa đo số khung hình bị rớt khi phát ở ba app kia, chưa thử video quay thật, chưa đo trên máy yếu hoặc trên Intel.
- CapCut là bản cũ (đã có 10.1), chưa đăng nhập, và phần phát với xuất đo trong một phiên duy nhất. RAM của nó có thể khác khi mới mở lại project.
- Cả ba app kia có nhiều tính năng hơn FlickyCut. Bảng này chỉ nói về độ nhẹ.

## Kết luận

Khác biệt rõ nhất là RAM: trên máy này FlickyCut dùng ít hơn CapCut khoảng 25 lần, ít hơn Concat và Cutlass khoảng 4-5 lần khi đứng yên. Tốc độ xuất chỉ hơn CapCut 1-2 giây, không đủ để coi là ưu điểm; với ba lớp hình thì nhanh hơn khoảng gấp đôi, trên máy có CPU mạnh như máy này.
