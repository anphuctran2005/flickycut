# rattle-edit

Trình sửa video nhẹ cho Windows 11, viết bằng [Rattle](https://github.com/anthropics/rattle). Mục tiêu: ít RAM, nhanh, dễ dùng.

**Trạng thái:** ghép, cắt, tách, sắp xếp video, thêm nhạc nền, chỉnh âm lượng và xuất MP4 được. Đang làm giai đoạn 3; chưa có chữ, đổi tốc độ, hiệu ứng.

## Dùng

Kéo video vào cửa sổ. Trên timeline: kéo clip để đổi chỗ, kéo mép để cắt. Kéo nhạc (MP3, M4A, WAV...) vào dải bên dưới các clip; thả một video vào đó thì chỉ lấy tiếng.

| Phím | Việc |
|---|---|
| Space | Phát, dừng |
| Ctrl+B | Tách tại đầu phát |
| Delete, M | Xóa, tắt tiếng clip đã chọn |
| Ctrl+Z, Ctrl+Y | Hoàn tác, làm lại |
| ←, → | Lùi, tiến một khung |
| Ctrl+I, Ctrl+E | Thêm video, xuất MP4 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | Lưu, lưu tên khác, mở, project mới |
| Ctrl+lăn chuột | Thu phóng timeline |

Dự án dùng bản Rattle cho Windows của cộng đồng [rattle-foundation](https://github.com/rattle-foundation/rattle), không phải của Anthropic và chưa được audit. Trên Windows bản này không chứng minh gì về chương trình.

## Build

Cần Windows 11 x86-64 và `ffmpeg` trên `PATH` (chỉ để tạo file thử).

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1        # tải hai bộ công cụ, kiểm tra SHA-256
powershell -ExecutionPolicy Bypass -File tools\build.ps1 -O3    # tạo out\rattleedit.exe
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1   # tạo file thử
powershell -ExecutionPolicy Bypass -File tests\run.ps1          # chạy test
```

## Cấu trúc

| Thư mục | Nội dung |
|---|---|
| `app/` | Ứng dụng, viết bằng Rattle |
| `platform/` | `re_platform.dll`: cửa sổ, Direct3D 11, Media Foundation, WASAPI |
| `tests/`, `tools/` | Test, file thử, script build |
| `docs/` | [Thiết kế](docs/superpowers/specs/2026-12-24-rattleedit-design.md), kế hoạch, số đo [giai đoạn 1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md) |
