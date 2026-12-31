# FlickyCut

[English](README.md) | **Tiếng Việt** | [简体中文](README.zh-CN.md) | [한국어](README.ko.md) | [日本語](README.ja.md)

Trình sửa video nhẹ cho Windows 11, viết bằng [Rust](https://www.rust-lang.org). Mục tiêu: ít RAM, nhanh, dễ dùng.

**Trạng thái:** ghép, cắt, tách, sắp xếp, sao chép/dán, đóng băng và đảo ngược video, đổi tốc độ (kèm preset `SpeedRamp`), âm lượng (có soft-knee peak limiter) và màu, chèn ảnh và sticker, phóng, dời, xoay, cắt khung hình, chồng tối đa bốn lớp phủ lên nhau, làm chuyển động bằng keyframe, clip động và nhòe chuyển động, chồng hiệu ứng hình ảnh, thêm chuyển cảnh, tối đa bốn đường tiếng kèm thu âm micro, chữ có kiểu dáng/hoạt ảnh kèm nhập/xuất SRT, và **Xuất Pro** lên tới **4K** ở 4 tỉ lệ 16:9, 9:16, 1:1 hoặc 4:5 (H.264 hoặc HEVC tự nhận diện kèm fallback, 24/25/30/50/60 fps, chọn bitrate/thanh trượt, chỉ xuất tiếng WAV/M4A/MP3, ETA & Mở thư mục). **Giai đoạn 9 (9.1–9.4)** bổ sung tối ưu GPU (làm mờ Gaussian nửa độ phân giải, giới hạn `fx_cap` khi xem trước, cache RTV/staging, fallback WARP & giải mã HW→SW) cùng lõi dựng/màu Pro (`BlendMode`, `Mask`, `ChromaKey`, `AdjustmentLayer`, `.cube` 3D LUT, Curves 1D, HSL 8-band, Color Wheels, `SpeedRamp`) trên định dạng **`.flicky v18`** và **`FC_ABI = 20`**. Ứng dụng **Android + lõi Rust thuần (NDK)** nằm tại `android/`, được kiểm tra bằng **CI 3 job** (`build-and-test` trên `windows-latest`, `android-core`, và `android-apk`). Đến nay mới thử trên một máy có GPU NVIDIA. Giao diện có tiếng Việt và tiếng Anh: app tự chọn theo Windows, và nút **EN / VI** ở thanh trên cùng để đổi.

**Nhẹ tới đâu:** mở cùng một video 1080p60 dài một phút trên máy đó, app dùng khoảng 80 MB RAM; CapCut khoảng 1.940 MB, Concat 372 MB, Cutlass 321 MB. Ba app kia có nhiều tính năng hơn hẳn, và chưa đo trên máy yếu. Xem [bảng so sánh](docs/comparison.md).

## Dùng

Kéo video, ảnh, nhạc, phụ đề `.srt` hoặc project `.flicky` vào cửa sổ, hoặc bắt đầu từ **Màn hình chính (Home Hub)** để chọn tỉ lệ khung hình hoặc mở lại project gần đây. Trên timeline: kéo clip để đổi chỗ, kéo mép để cắt, và **Ctrl+Click** để chọn nhiều mục cùng lúc khi sao chép hoặc xóa.

- **Chuyển cảnh:** bấm nút tròn **+** giữa hai clip để thêm hòa tan. Bấm lần nữa để chọn 1 trong 12 kiểu (hòa tan, qua đen, chớp trắng, trượt bốn hướng kèm nhòe chuyển động, phóng vào, thu ra, xoay, xóa mờ, glitch), đổi thời lượng từ 0,2 đến 2 giây, dùng **Cho mọi vết cắt**, hoặc xóa. Độ dài video không đổi.
- **Ảnh:** JPEG, PNG, BMP, TIFF và khung đầu của GIF. Ảnh vào timeline dài 3 giây; kéo mép để ngắn hoặc dài hơn. Phần trong suốt của PNG được giữ.
- **Hình:** bấm vào hình trên khung xem trước để chọn clip. Kéo để dời, kéo góc để phóng, kéo nút tròn để xoay. Nút **Hình** dưới video mở các thanh kéo, lật, **Lấp khung** và **Cắt khung…** với các tỉ lệ có sẵn như 9:16, 16:9, 1:1 và 4:5.
- **Lớp đè & Sticker:** kéo video hoặc ảnh từ Media thả ngay phía trên các clip, hoặc bấm **Sticker** để chèn một trong 16 sticker vector Direct2D tích hợp sẵn (cùng 14 sticker emoji 3D tải theo nhu cầu). Tối đa bốn lớp phủ hiện cùng lúc. Chúng hỗ trợ đầy đủ biến đổi hình, keyframe, clip động và hiệu ứng GPU; kéo ngang để dời, kéo lên xuống để đổi đường, kéo mép để cắt.
- **Màu:** chọn clip rồi bấm **Màu** dưới video. Có thanh chỉnh sáng, tương phản, đậm màu, ấm lạnh và bốn bộ lọc: đen trắng, ấm, lạnh, rực. **Cho mọi clip** dùng màu đó cho tất cả.
- **Chuyển động:** chọn clip rồi bấm **Động** dưới video để dùng nhanh 22 kiểu clip động (vào, ra, lặp) chỉnh được thời lượng và bật **Nhòe** (nhòe chuyển động thật theo đúng đường đi và tốc độ). Để chỉnh chi tiết hơn, bấm nút **◇** cạnh nút **Phát** để đặt keyframe, đưa đầu phát tới chỗ khác, rồi dời, phóng, xoay hoặc đổi màu hình: keyframe mới tự đặt ở đó và hình chuyển động giữa hai điểm. Nút ◇ nhỏ cạnh mỗi thanh kéo chỉ đặt cho thanh đó. Trên timeline, bấm vào keyframe để chọn đường cong (mười mẫu như mượt, vọt quá, lò xo, nảy, hoặc tự kéo tay nắm), kéo để dời, nhấn Delete để xóa.
- **Hiệu ứng:** chọn clip hoặc lớp đè rồi bấm **H.ứng** dưới video để xếp chồng tối đa ba hiệu ứng từ 12 shader tự viết gồm Ánh sáng (phát sáng, tối viền, nhiễu phim, sắc nét), Quang học (mờ Gaussian, mờ phóng, lệch sắc, mắt cá) và Phong cách (glitch, VHS, rung máy, ánh chớp), mỗi hiệu ứng có thanh chỉnh độ mạnh và nút **Cho mọi clip**.
- **Chữ & SRT:** bấm **+ Chữ** để đặt chữ tại đầu phát, gõ nội dung ở bảng bên trái, kéo chữ trên video để đổi chỗ. Tùy chỉnh phông chữ (8 phông Windows 11 hỗ trợ tiếng Việt, mọi phông hệ thống đã cài, hoặc 10 Google Fonts tải theo nhu cầu), đậm/nghiêng, căn lề, viền chữ, bóng đổ, hộp nền bo góc, hoạt ảnh chữ (gồm **Gõ chữ / Typewriter**) và tô sáng karaoke từng từ. Dùng **Nhập / Xuất SRT** (hoặc thả file `.srt` vào cửa sổ) để làm việc với phụ đề. Tối đa ba chữ hiện cùng lúc; kéo chữ lên hoặc xuống để đổi dải.
- **Nhạc & Thu âm:** kéo nhạc (MP3, M4A, WAV...) vào các dải bên dưới clip — tối đa bốn đường tiếng có thể phát cùng lúc. Thả một video vào đó thì chỉ lấy tiếng. Bật/tắt **Tăng dần** và **Nhỏ dần**, dùng **Bắt nhịp** để hiện các vạch nhịp dọc sóng âm phục vụ tự hít trên timeline, hoặc bấm **● Ghi** để thu âm giọng nói trực tiếp từ micro qua WASAPI vào timeline.
- **Phụ đề tự động:** bấm **Phụ đề** ở thanh trên cùng để biến lời nói tiếng Việt thành các đoạn chữ (kèm thời gian từng từ cho hiệu ứng karaoke) sửa, kéo hoặc xóa được; một lần Ctrl+Z bỏ hết. Bấm lần nữa thì app hỏi thay bộ cũ hay giữ cả hai; chữ bạn tự thêm không bị thay. Lần đầu, app hỏi trước khi tải 68 MB bộ nhận dạng giọng nói từ GitHub. Sau đó không cần mạng, và âm thanh không rời khỏi máy bạn. Máy vẫn nghe nhầm một số chữ, không viết dấu câu, và cần khoảng 0,5 GB RAM trong lúc nghe.
- **Tốc độ, Đóng băng & Đảo ngược:** chọn clip rồi kéo thanh **Tốc độ** từ 0,25x đến 4x (tiếng giữ nguyên cao độ). Bấm **Đóng băng** để chèn khung hình tĩnh 3 giây tại đầu phát, hoặc **Đảo ngược** để xuất bản sao đảo ngược (hình và tiếng, an toàn VFR) ở chế độ nền.
- **Khung hình:** nút tỉ lệ dưới video (và trong hộp thoại Xuất) chuyển giữa **16:9**, **9:16**, **1:1** và **4:5**.

Video nào tua chậm thì app tự tạo một bản nhẹ để xem trước, tiến độ hiện ở thanh trên cùng. File xuất luôn lấy từ video gốc. Bản nhẹ và ảnh thu nhỏ nằm trong `%LOCALAPPDATA%\FlickyCut\cache`, tối đa 2 GB, xóa lúc nào cũng được.

| Phím | Việc |
|---|---|
| Space | Phát, dừng |
| Ctrl+B | Tách tại đầu phát |
| Ctrl+C, Ctrl+V, Ctrl+D | Sao chép, dán, nhân đôi phần đã chọn |
| Ctrl+Click | Chọn nhiều mục trên timeline |
| Delete, M | Xóa phần đã chọn, tắt tiếng |
| Esc | Gõ xong chữ |
| Ctrl+Z, Ctrl+Y | Hoàn tác, làm lại |
| ←, → | Lùi, tiến một khung |
| Ctrl+I, Ctrl+E | Thêm file, xuất MP4 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | Lưu, lưu tên khác, mở, project mới |
| Ctrl+lăn chuột | Thu phóng timeline |

## Build

Cần Windows 11 x86-64 và [Rust](https://rustup.rs) kèm bộ công cụ build C++ của Visual Studio. Để chạy test cần thêm `ffmpeg` trên `PATH` và Python có `numpy`.

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # tải bộ công cụ C++, kiểm tra SHA-256
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # tạo out\flickycut.exe
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # đóng gói thành file zip, giải nén là chạy
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # tạo file thử
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # chạy test
```

## Cấu trúc

| Thư mục | Nội dung |
|---|---|
| `app/` | Ứng dụng, viết bằng Rust |
| `platform/` | `fc_platform.dll`: cửa sổ, Direct3D 11, Media Foundation, WASAPI (`FC_ABI = 20`) |
| `android/` | Ứng dụng Android đi kèm + lõi Rust thuần (NDK, `android/core`) |
| `.github/` | GitHub Actions CI 3 job (`build-and-test`, `android-core`, `android-apk`) |
| `tests/`, `tools/` | Test, file thử, script build |
| `docs/` | [Lộ trình](docs/roadmap.md), [thiết kế](docs/superpowers/specs/2026-12-24-flickycut-design.md), [thiết kế Phase 9](docs/superpowers/specs/2026-12-31-phase9-design.md), [thiết kế Android](docs/superpowers/specs/2026-12-31-android-design.md), [kế hoạch thực thi](docs/superpowers/specs/2026-12-31-master-execution-plan.md), kế hoạch, số đo các giai đoạn [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md), [5](docs/phase5-results.md), [6](docs/phase6-results.md), [7](docs/phase7-results.md), [8](docs/phase8-results.md) |

## Giấy phép

Mã nguồn của dự án theo [giấy phép MIT](LICENSE). Rust và llvm-mingw được tải riêng và có giấy phép của chúng. Phụ đề tự động tải [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) và một [mô hình tiếng Việt](https://huggingface.co/zzasdf/viet_iter3_pseudo_label), đều theo Apache-2.0. Phông chữ tải theo nhu cầu lấy từ [Google Fonts](https://fonts.google.com) (SIL Open Font License 1.1) và sticker 3D tùy chọn lấy từ [Microsoft Fluent UI Emoji](https://github.com/microsoft/fluentui-emoji) (MIT).
