# Phụ đề tiếng Việt tự động

Khảo sát ngày 2026-12-25, trước khi làm. Phần đã làm nằm ở cuối. Máy: i7-14700KF; chỉ dùng CPU.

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

## Đã làm (2026-12-25)

- **Cách chạy:** nút **Phụ đề** trộn tiếng của các clip (không lấy nhạc nền; nếu clip im lặng thì nghe đường nhạc) rồi đưa cho `flickycut.exe --listen`, một tiến trình riêng để trả lại RAM khi xong. Phụ đề là những đoạn chữ bình thường, thêm vào bằng một thao tác hoàn tác được. File project đánh dấu dòng nào là phụ đề (`"caption": true`), nên bấm nút lần nữa thì app hỏi thay bộ cũ hay giữ cả hai, và không đụng tới chữ người dùng tự thêm. Project có phụ đề từ trước khi có dấu này thì app coi như chữ tự thêm.
- **Tải về:** 68 MB, chỉ khi người dùng đồng ý, bằng `curl.exe`, `certutil.exe` và `tar.exe` của Windows. File không khớp SHA-256 thì bỏ. Nằm trong `%LOCALAPPDATA%\FlickyCut\captions`, chiếm 97 MB.
- **Không dùng Silero VAD:** app tự cắt ở chỗ yên tĩnh nhất, trong khoảng 8 đến 18 giây một lần, nên không mất chữ ở bước này.

Đo với tiến trình thật, cùng các câu ở trên nối thành một đoạn dài:

| | Giọng nam | Giọng nữ | Có tạp âm |
|---|---|---|---|
| Chữ sai | 8,3% | 7,7% | 10,1% |

- **Tốc độ:** nhanh hơn thời gian thật khoảng 17 lần trên nhân chậm, 38–40 lần trên nhân nhanh. RAM cao nhất 413–425 MB.
- **Mốc thời gian:** đầu câu lệch trung vị 0,00–0,01 giây. 80% số câu lệch từ −0,09 đến +0,17 giây (giọng nam) và từ 0 đến +0,48 giây (giọng nữ). Lệch nhiều nhất là hơn 1 giây, phần lớn khi máy nghe sót chữ đầu câu.
- **Test:** `tests/captions.ps1 -Video <video có tiếng Việt>` thử 15 tình huống trong cửa sổ thật, gồm mất mạng, hủy khi đang tải, hủy khi đang nghe, bấm nút lần hai, tiến trình nghe bị tắt và đóng app giữa chừng.

**Còn thiếu:** chưa thử trên laptop yếu, với video quay thật, giọng địa phương hay nhạc nền. Tên riêng không viết hoa, không có dấu câu.
