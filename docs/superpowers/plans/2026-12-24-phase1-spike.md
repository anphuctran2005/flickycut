# Giai đoạn 1 (thử nghiệm phát video) Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Chứng minh Rattle mở được cửa sổ và phát video 1080p60 có tiếng bằng GPU, kèm số đo thật.

**Architecture:** `rattleedit.exe` (Rattle) giữ mọi logic và luôn là bên gọi. `re_platform.dll` (C++, API kiểu C, không callback) bọc Win32, D3D11, DirectWrite/Direct2D, Media Foundation và WASAPI. Đồng hồ âm thanh là chuẩn.

**Tech Stack:** Rattle 0.1.0-preview.2 (rattle-foundation), llvm-mingw 20261215 ucrt-x86_64.

Nguồn chân lý cho chữ ký hàm là `platform/re_platform.h`; kế hoạch không chép lại code của file đó.

## Global Constraints

- Compiler: `rattle-x86_64-windows.zip`, SHA-256 `3322bc405f150385acb5e304ddab8dc5dbf1b10bbc75e21187eb7cd05106ec1a`. Không tự nâng cấp.
- llvm-mingw: SHA-256 `3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797`.
- Công cụ nằm ở `%LOCALAPPDATA%\RattleEdit-dev`, không đưa vào repo.
- DLL: không exception, không RTTI, không callback, không logic biên tập; chỉ phụ thuộc thư viện hệ thống.
- Đệm tối đa 8 khung hình mỗi media.
- Bản dev dùng `--baseline`; mọi số đo hiệu năng dùng `-O3`. Không chạy hai bản `-O3` cùng lúc (mỗi bản giữ chỗ khoảng 9 GB).
- Script đo mặc định khoảng một phút; riêng bài phát 10 phút của spec giữ nguyên độ dài.
- Chỉ commit khi người dùng yêu cầu.

## Task 1: Công cụ và ranh giới gọi hàm

**Files:** `tools/setup.ps1`, `tools/build.ps1`, `tests/ffi/probe.rt`, `tests/ffi/probe.cpp`

- [x] `hello.rt` build và chạy ở `--baseline` (0,7 s) và `-O3` (22 s).
- [x] Struct, con trỏ kèm độ dài, `f32`, `f64`, `i64`, 6 tham số: kết quả đúng.
- [x] 10 triệu lần gọi trên 5 luồng: tổng đúng, 33 ms.
- [x] Đưa bài thử vào repo, `tests/run.ps1` chạy lại được và trả mã khác 0 khi hỏng.

## Task 2: Cửa sổ, hình và chữ

**Files:** `platform/re_platform.h`, `platform/internal.h`, `platform/window.cpp`, `platform/render.cpp`, `app/main.rt`

- [x] `re_abi_version` khác phiên bản thì app thoát với mã 1.
- [x] Cửa sổ mở, đổi kích thước, đóng sạch với mã 0.
- [x] Chụp ảnh cửa sổ, nhìn thấy chữ tiếng Việt đủ dấu.
- [x] Khi rảnh, CPU gần 0% trong 10 giây.
- [x] Không có cửa sổ console: `build.ps1` đặt PE subsystem = 2.

## Task 3: Giải mã và âm thanh

**Files:** `platform/media.cpp`, `platform/audio.cpp`, `platform/test_platform.cpp`, `tests/make-media.ps1`

- [x] File mẫu: 1080p60 có tiếng (keyframe mỗi 1 giây), 29,97 fps, fps thay đổi, xoay 90°, không tiếng, bị cắt cụt.
- [x] Test C++ không cần Rattle: mở từng file, đếm khung, timestamp tăng dần, seek trả đúng khung chứa thời điểm yêu cầu, file cắt cụt không làm crash.
- [x] Giữ quá 8 khung thì hàm đọc trả mã `RE_BUSY` thay vì cấp phát thêm.

## Task 4: Phát và tua trong Rattle

**Files:** `app/main.rt` (vòng lặp chính, giao diện, luồng giải mã, luồng âm thanh)

- [x] Phát, dừng (`Space`), tua bằng thanh thời gian và phím mũi tên.
- [x] Yêu cầu tua có số thứ tự; yêu cầu mới làm yêu cầu cũ hết hiệu lực.
- [x] File không có tiếng vẫn phát đúng tốc độ nhờ ghi im lặng.

## Task 5: Đo và kết luận

**Files:** `docs/phase1-results.md` (đo bằng cờ `--bench`, `--seek-bench`, `--idle` của app)

- [x] `--bench GIÂY`: số khung hiện/bỏ, độ lệch hình so với đồng hồ tiếng, RAM đầu/cuối.
- [x] `--seek-bench 500`: trung vị và p95.
- [x] So sánh Intel UHD và RTX 3050, từng cái một để không ảnh hưởng nhau.
- [x] Phát đủ 10 phút: bỏ dưới 0,5% khung, lệch dưới 40 ms, RAM không tăng dần.
- [x] Ghi kết quả thật, kể cả mục không đạt, và chốt lại ngân sách RAM với người dùng.
