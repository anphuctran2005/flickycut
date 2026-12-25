# Khảo sát phụ đề tiếng Việt tự động

Ngày 2026-12-25. Chỉ đo thử, chưa có gì trong app. Máy: i7-14700KF; chỉ dùng CPU.

## Kết luận

Làm được trên máy yếu, nếu dùng **Zipformer-vi** (`sherpa-onnx-zipformer-vi-int8-2025-04-20`, Apache-2.0) chạy bằng sherpa-onnx (Apache-2.0): sai khoảng 7–9% số chữ, một nhân CPU chậm nhận dạng nhanh gấp khoảng 20 lần thời gian thật, tải về khoảng 65 MB. Đổi lại, nó không viết dấu câu, và cần khoảng 430–500 MB RAM trong lúc chạy.

## Tỉ lệ sai

Phần trăm chữ sai, thiếu hoặc thừa (WER), không tính hoa thường và dấu câu. Mỗi cột 40 câu đọc từ bộ FLEURS (CC-BY 4.0), 7–8 phút; cột tạp âm trộn 20 câu nam và 20 câu nữ với tạp âm hồng thấp hơn giọng 10 dB. Câu có chữ số bị bỏ ra.

| Mô hình | File mô hình | Giọng nam | Giọng nữ | Có tạp âm | Dấu câu |
|---|---|---|---|---|---|
| **Zipformer-vi** | 77 MB | **7,8%** | **6,9%** | **8,7%** | không |
| Whisper large-v3-turbo q5 | 547 MB | 7,8% | – | – | có |
| VietASR 86M | 82 MB | 16,8% (13,5% khi chỉnh) | 16,5% | 18,6% | có |
| Whisper small q8 | 252 MB | 22,3% | – | – | có |
| Whisper base q8 | 77 MB | 45,4% | 29,7% | – | có |
| Whisper tiny q8 | 41 MB | 62,2% | – | – | có |
| Zipformer 30M (hynt) | 34 MB | 6,4% | 5,2% | 6,6% | không |

- **Zipformer 30M không dùng được:** giấy phép CC BY-NC-ND 4.0 cấm dùng thương mại và cấm sửa đổi. Nó cũng được huấn luyện bằng FLEURS, nên điểm ở đây cao hơn thực tế.
- **VietASR** hay bỏ sót chữ, nhất là tên nước ngoài.
- **PhoWhisper** chưa đo: phải đăng nhập và chấp nhận điều khoản mới tải được.

## Tốc độ và RAM

Âm thanh liên tục dài 465 giây (Whisper: 60 giây), tiến trình chỉ được dùng 4 nhân tiết kiệm điện, có bước tự tách câu bằng Silero VAD (Whisper thì không).

| Mô hình | Luồng | Nhanh hơn thời gian thật | RAM cao nhất |
|---|---|---|---|
| **Zipformer-vi** | 1 | 20 lần | 433 MB |
| Zipformer-vi | 4 | 11 lần | 434 MB |
| VietASR 86M | 4 | 10 lần | 426 MB |
| Whisper base q8 | 4 | 18 lần | 226 MB |
| Whisper small q8 | 4 | 4,6 lần | 469 MB |

Thêm luồng còn làm chậm đi, nên chỉ cần một.

## Những điều phải nhớ khi làm

- **Bước tách câu làm mất chữ:** với ngưỡng mặc định 0,5, tỉ lệ sai của cả đoạn dài là 16,9%; ngưỡng 0,2 đưa về 7,9%.
- **Đưa nhiều file vào một lượt tốn 10–17 GB RAM** và từng làm chương trình sập. Phải nhận dạng từng đoạn một.
- Đoạn dài nhất vẫn tới 21–24 giây, nên phải tự cắt thành dòng phụ đề theo mốc thời gian của từng chữ. Chưa kiểm tra các mốc này chính xác đến đâu.
- Kết quả là chữ in hoa toàn bộ; app phải tự đổi lại, và tên riêng sẽ mất chữ hoa.

## Chưa biết

- FLEURS là giọng đọc rõ ràng. Nói chuyện tự nhiên, giọng địa phương và nhạc nền sẽ sai nhiều hơn: tác giả của mô hình 30M đo được Zipformer-vi sai 13,6–15,1% trên các bộ VLSP 2023 và 2025.
- Không rõ Zipformer-vi có được huấn luyện bằng FLEURS không. Mô hình ghi Apache-2.0, nhưng tác giả chỉ nói dữ liệu là "khoảng 70 nghìn giờ".
- Bốn nhân tiết kiệm điện chỉ gần giống laptop yếu; chưa đo trên laptop yếu thật.
