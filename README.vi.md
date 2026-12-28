# FlickyCut

[English](README.md) | **Tiếng Việt** | [简体中文](README.zh-CN.md) | [한국어](README.ko.md) | [日本語](README.ja.md)

Trình sửa video nhẹ cho Windows 11, viết bằng [Rust](https://www.rust-lang.org). Mục tiêu: ít RAM, nhanh, dễ dùng.

**Trạng thái:** ghép, cắt, tách, sắp xếp video, đổi tốc độ, âm lượng và màu, chèn ảnh, phóng, dời, xoay, cắt khung hình, đè video và ảnh lên nhau, làm chuyển động bằng keyframe, clip động và nhòe chuyển động, chồng hiệu ứng hình ảnh, thêm chuyển cảnh, nhạc nền và chữ, xuất MP4 được. Đến nay mới thử trên một máy có GPU NVIDIA. Giao diện có tiếng Việt và tiếng Anh: app tự chọn theo Windows, và nút **EN / VI** ở thanh trên cùng để đổi.

**Nhẹ tới đâu:** mở cùng một video 1080p60 dài một phút trên máy đó, app dùng khoảng 80 MB RAM; CapCut khoảng 1.940 MB, Concat 372 MB, Cutlass 321 MB. Ba app kia có nhiều tính năng hơn hẳn, và chưa đo trên máy yếu. Xem [bảng so sánh](docs/comparison.md).

## Dùng

Kéo video và ảnh vào cửa sổ. Trên timeline: kéo clip để đổi chỗ, kéo mép để cắt.

- **Chuyển cảnh:** bấm nút tròn **+** giữa hai clip để thêm hòa tan. Bấm lần nữa để chọn 1 trong 12 kiểu (hòa tan, qua đen, chớp trắng, trượt bốn hướng kèm nhòe chuyển động, phóng vào, thu ra, xoay, xóa mờ, glitch), đổi thời lượng từ 0,2 đến 2 giây, dùng **Cho mọi vết cắt**, hoặc xóa. Độ dài video không đổi.
- **Ảnh:** JPEG, PNG, BMP, TIFF và khung đầu của GIF. Ảnh vào timeline dài 3 giây; kéo mép để ngắn hoặc dài hơn. Phần trong suốt của PNG được giữ.
- **Hình:** bấm vào hình trên khung xem trước để chọn clip. Kéo để dời, kéo góc để phóng, kéo nút tròn để xoay. Nút **Hình** dưới video mở các thanh kéo, lật, **Lấp khung** và **Cắt khung…** với các tỉ lệ có sẵn như 9:16, 1:1.
- **Lớp đè:** kéo video hoặc ảnh từ Media thả ngay phía trên các clip để đè lên chúng. Tối đa hai lớp hiện cùng lúc. Lớp giữ nguyên thời điểm khi các clip thay đổi; kéo ngang để dời, kéo lên xuống để đổi đường, kéo mép để cắt.
- **Màu:** chọn clip rồi bấm **Màu** dưới video. Có thanh chỉnh sáng, tương phản, đậm màu, ấm lạnh và bốn bộ lọc: đen trắng, ấm, lạnh, rực. **Cho mọi clip** dùng màu đó cho tất cả.
- **Chuyển động:** chọn clip rồi bấm **Động** dưới video để dùng nhanh 22 kiểu clip động (vào, ra, lặp) chỉnh được thời lượng và bật **Nhòe** (nhòe chuyển động thật theo đúng đường đi và tốc độ). Để chỉnh chi tiết hơn, bấm nút **◇** cạnh nút **Phát** để đặt keyframe, đưa đầu phát tới chỗ khác, rồi dời, phóng, xoay hoặc đổi màu hình: keyframe mới tự đặt ở đó và hình chuyển động giữa hai điểm. Nút ◇ nhỏ cạnh mỗi thanh kéo chỉ đặt cho thanh đó. Trên timeline, bấm vào keyframe để chọn đường cong (mười mẫu như mượt, vọt quá, lò xo, nảy, hoặc tự kéo tay nắm), kéo để dời, nhấn Delete để xóa.
- **Hiệu ứng:** chọn clip hoặc lớp đè rồi bấm **H.ứng** dưới video để xếp chồng tối đa ba hiệu ứng từ 12 shader tự viết gồm Ánh sáng (phát sáng, tối viền, nhiễu phim, sắc nét), Quang học (mờ Gaussian, mờ phóng, lệch sắc, mắt cá) và Phong cách (glitch, VHS, rung máy, ánh chớp), mỗi hiệu ứng có thanh chỉnh độ mạnh và nút **Cho mọi clip**.
- **Chữ:** bấm **+ Chữ** để đặt chữ tại đầu phát, gõ nội dung ở bảng bên trái, kéo chữ trên video để đổi chỗ. Tối đa ba chữ hiện cùng lúc. Trên timeline, kéo chữ lên hoặc xuống để đổi dải; dải trên đè lên dải dưới.
- **Nhạc:** kéo nhạc (MP3, M4A, WAV...) vào dải bên dưới các clip; thả một video vào đó thì chỉ lấy tiếng. **Nhỏ dần** làm nhạc tắt dần trong 2 giây cuối; **Bắt nhịp** hiện các vạch nhịp dọc sóng âm để đầu phát, mép cắt, lớp đè, chữ và keyframe tự hít vào nhịp.
- **Phụ đề tự động:** bấm **Phụ đề** ở thanh trên cùng để biến lời nói tiếng Việt thành các đoạn chữ sửa, kéo hoặc xóa được; một lần Ctrl+Z bỏ hết. Bấm lần nữa thì app hỏi thay bộ cũ hay giữ cả hai; chữ bạn tự thêm không bị thay. Lần đầu, app hỏi trước khi tải 68 MB bộ nhận dạng giọng nói từ GitHub. Sau đó không cần mạng, và âm thanh không rời khỏi máy bạn. Máy vẫn nghe nhầm một số chữ, không viết dấu câu, và cần khoảng 0,5 GB RAM trong lúc nghe.
- **Tốc độ:** chọn clip rồi kéo thanh **Tốc độ**, từ 0,25x đến 4x. Tiếng giữ nguyên cao độ.
- **Khung hình:** nút **16:9 / 9:16** dưới video đổi khung ngang hoặc dọc.

Video nào tua chậm thì app tự tạo một bản nhẹ để xem trước, tiến độ hiện ở thanh trên cùng. File xuất luôn lấy từ video gốc. Bản nhẹ và ảnh thu nhỏ nằm trong `%LOCALAPPDATA%\FlickyCut\cache`, tối đa 2 GB, xóa lúc nào cũng được.

| Phím | Việc |
|---|---|
| Space | Phát, dừng |
| Ctrl+B | Tách tại đầu phát |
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
| `platform/` | `fc_platform.dll`: cửa sổ, Direct3D 11, Media Foundation, WASAPI |
| `tests/`, `tools/` | Test, file thử, script build |
| `docs/` | [Lộ trình](docs/roadmap.md), [thiết kế](docs/superpowers/specs/2026-12-24-flickycut-design.md), kế hoạch, số đo các giai đoạn [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md), [5](docs/phase5-results.md), [6](docs/phase6-results.md) |

## Giấy phép

Mã nguồn của dự án theo [giấy phép MIT](LICENSE). Rust và llvm-mingw được tải riêng và có giấy phép của chúng. Phụ đề tự động tải [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) và một [mô hình tiếng Việt](https://huggingface.co/zzasdf/viet_iter3_pseudo_label), đều theo Apache-2.0.
