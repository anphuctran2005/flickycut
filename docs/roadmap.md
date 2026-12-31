# Lộ trình: làm được việc của CapCut PC mà vẫn nhẹ

Mục tiêu (2026-12-25): làm được những việc người ta dùng CapCut PC để làm, tốn ít RAM và dung lượng, chạy được từ máy yếu tới máy mạnh, hợp cả người mới lẫn dân chuyên.

So với CapCut 9.8.0 cài trên máy phát triển. Danh sách tính năng lấy từ chữ trong giao diện của nó, nên có mục có thể cần tài khoản Pro hoặc chưa mở ở mọi vùng.

## Đang ở đâu

| Nhóm | FlickyCut đã có | Còn thiếu so với CapCut |
|---|---|---|
| Timeline | Cắt, tách, xếp lại, hít mép, hoàn tác, tự lưu, chép/dán/nhân đôi (`Ctrl+C/V/D`), chọn nhiều (`Ctrl+Click`) | Nhóm, đánh dấu, clip ghép, nhiều máy quay |
| Hình | Một đường video và ảnh, bốn đường lớp đè (kèm sticker), 16:9 / 9:16 / 1:1 / 4:5, phóng/dời/xoay/cắt khung/lật, độ mờ; lõi Pro: trộn lớp (`BlendMode`), mặt nạ (`Mask`), phông xanh (`ChromaKey`), lớp chỉnh màu (`AdjustmentLayer`) | Hoàn thiện UI trực quan cho keyframe mặt nạ |
| Chuyển động | Tốc độ 0,25-4x, dừng hình, tua ngược (hình + tiếng), keyframe cho hình và màu với đường cong, nhòe chuyển động thật, 22 kiểu clip động (vào, ra, lặp), lõi `SpeedRamp` | Chống rung, bám theo vật |
| Chuyển cảnh, hiệu ứng | 12 chuyển cảnh (hòa tan, qua đen, chớp trắng, trượt 4 hướng, phóng/thu, xoay, xóa mờ, glitch); 12 hiệu ứng GPU (xếp chồng tối đa 3/clip); tối ưu GPU (blur nửa độ phân giải, `fx_cap` xem trước, cache RTV/staging, fallback WARP & HW→SW) | Bộ lọc màu bổ sung |
| Màu | Sáng, tương phản, đậm, ấm, 4 mẫu; lõi Pro: `.cube` 3D LUT, Curves 1D, HSL 8-band, Color Wheels, `AdjustmentLayer` | Biểu đồ vectorscope / waveform |
| Chữ | 3 đường chữ, 8 phông nhanh + mọi phông máy + tải thêm Google Fonts (OFL), đậm/nghiêng, canh lề, viền, bóng, hộp nền, 4 mẫu nhanh, chữ động (gồm đánh máy), 16 sticker vector + tải thêm 3D (MIT) | Mẫu chữ hoạt hình phức tạp |
| Phụ đề | Tự động tiếng Việt không cần mạng, sáng theo từng từ (karaoke), nhập/xuất SRT (kèm kéo thả) | Tiếng khác, dịch |
| Tiếng | 4 đường tiếng, âm lượng, to dần đầu, nhỏ dần cuối, soft-knee peak limiter, ghi âm micro trực tiếp (WASAPI), bắt nhịp nhạc (hít mép) | Khử ồn, cân độ to, đọc chữ thành tiếng |
| Xuất | Xuất Pro: MP4 H.264 / HEVC (tự nhận diện + fallback), 720p/1080p/4K ở 4 tỉ lệ, 24/25/30/50/60 fps, chọn bitrate/thanh trượt, chỉ xuất tiếng (WAV/M4A/MP3), ETA & Mở thư mục | AV1, hàng đợi xuất nhiều file |

## Thứ tự làm

Phần nào nhiều phần khác cần tới thì làm trước. Mỗi giai đoạn là một bản dùng được, có test và số đo riêng.

| Giai đoạn | Làm gì | Vì sao ở đây |
|---|---|---|
| 5, [xong](phase5-results.md) | Ảnh; phóng, dời, xoay, cắt khung, lật, độ mờ; hai đường lớp đè | Thiếu nó thì chưa làm được video TikTok bình thường. Keyframe, mặt nạ, phông xanh, sticker đều cần nó |
| 6, [xong](phase6-results.md) | Keyframe và đường cong; nhòe chuyển động, clip động; hiệu ứng; chuyển cảnh; bắt nhịp nhạc | Hiệu ứng là chỗ phải hơn CapCut thì người dùng mới có lý do đổi app |
| 7, [xong](phase7-results.md) | Chữ: phông (hệ thống + tải thêm OFL), viền, bóng, nền, chữ động, 16 sticker vector + tải thêm 3D (MIT), phụ đề sáng từng từ, SRT; logo/icon, Intro & Home Hub | Video ngắn nào cũng có chữ |
| 8, [xong](phase8-results.md) | Chép/dán, chọn nhiều, 4 đường tiếng, to dần đầu, ghi âm micro, dừng hình, tua ngược, 1:1 và 4:5 | Việc hằng ngày của mọi người dùng |
| 9, **xong (9.1–9.4)** | Tối ưu GPU (9.1), Xuất Pro 4K/HEVC/24-25-30-50-60fps/audio-only/ETA (9.2), lõi & shader Pro Compositing/Color/LUT `.cube`/Curves 1D/HSL 8-band/Wheels/`BlendMode`/`Mask`/`ChromaKey`/`AdjustmentLayer`/`SpeedRamp` (9.3–9.4), soft-knee limiter, `.flicky v18`, `FC_ABI = 20`. Xem [thiết kế Phase 9](superpowers/specs/2026-12-31-phase9-design.md) & [kế hoạch thực thi](superpowers/specs/2026-12-31-master-execution-plan.md) | Cho dân chuyên |
| Android M0/Scaffold, **xong** | Ứng dụng Android (`android/`) + lõi Rust thuần (NDK, `FC_ABI = 20`) + CI 3 job (`build-and-test`, `android-core`, `android-apk`). Xem [thiết kế Android](superpowers/specs/2026-12-31-android-design.md) | Mở rộng đa nền tảng dùng chung lõi Rust |
| 10 | Khử ồn, chống rung, tách nền, clip ghép, nhiều máy quay | Khó và nặng; bộ nào lớn thì tải riêng khi cần, như phụ đề |

Thứ tự đổi ngày 2026-12-26: chưa phát hành v0.1.0 công khai cho tới khi tính năng gần như CapCut và hiệu ứng tốt hơn.

## Giữ nhẹ bằng cách nào

Mục tiêu cho mọi giai đoạn sau; giai đoạn nào vượt thì sửa rồi mới làm tiếp.

| | Mức cho phép | CapCut 9.8.0, đo cùng máy |
|---|---|---|
| App sau khi giải nén, không tính bộ tải riêng | 20 MB | 1.822 MB |
| RAM khi mở một video 1080p60 | 150 MB | ~1.940 MB |
| RAM khi phát ba lớp hình 1080p | 400 MB (đo được 137-168 MB) | [~1.890 MB](comparison.md#ba-lớp-hình) |
| Mở app | 1 giây | 4-11 giây |

- Không dùng thì không tốn: tính năng nào không có trong project thì không giữ bộ nhớ và không chạy.
- Máy yếu: xem trước bằng bản nhẹ, giảm độ phân giải xem trước khi không kịp. File xuất luôn đủ chất lượng.
- Người mới chỉ thấy các nút cơ bản; công cụ chuyên sâu chỉ hiện khi chọn đúng thứ cần chỉnh.

## Chấm điểm thế nào

Cuối mỗi giai đoạn, làm cùng một video mẫu trong FlickyCut và CapCut trên cùng máy, rồi ghi vào [bảng so sánh](comparison.md): làm được hay không, số bước, RAM, thời gian xuất.

So trên một máy mạnh không cho biết app chạy ra sao trên máy yếu. Phần đó cần một laptop yếu thật (`do-may.cmd` trong file zip).

## Không làm theo

- Logo, icon, hiệu ứng, mẫu, nhạc và sticker của CapCut: có bản quyền. Hiệu ứng thì tự viết; phông và âm thanh chỉ dùng thứ có giấy phép cho phép.
- Kho mẫu và nhạc trực tuyến, lưu đám mây, AI tạo ảnh/video, người ảo: cần máy chủ và tiền thuê hằng tháng.
