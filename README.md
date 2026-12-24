# rattle-edit

Trình sửa video nhẹ cho Windows 11, viết bằng [Rattle](https://github.com/anthropics/rattle). Mục tiêu: ít RAM, nhanh, dễ dùng.

**Trạng thái:** giai đoạn 1 xong (phát video 1080p60 bằng GPU). Giai đoạn 2, bản chỉnh sửa được, đang làm.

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
| `docs/` | [Thiết kế](docs/superpowers/specs/2026-12-24-rattleedit-design.md), kế hoạch, [số đo](docs/phase1-results.md) |
