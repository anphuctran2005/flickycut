# Giai đoạn 2 (bản chỉnh sửa dùng được) Implementation Plan

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Thêm video, đổi thứ tự, cắt, tách, xóa, hoàn tác, lưu, mở lại và xuất MP4.

**Architecture:** Lõi thuần (`timeline`, `json`, `project`) không gọi DLL nên test được riêng. `source` (hình) và `mixer` (tiếng) đọc timeline tuần tự; cả phần phát lẫn phần xuất dùng chung hai module này, nên bản xuất giống bản xem trước.

**Tech Stack:** như giai đoạn 1.

## Global Constraints

- Thời gian trong model: `i64`, 705.600.000 đơn vị mỗi giây. Chỉ đổi sang 100 ns ở ranh giới DLL, làm tròn điểm đầu và điểm cuối để các clip vẫn liền nhau.
- Undo tối đa 500 bước; một lần kéo chuột là một bước.
- Không sao chép logo, icon, tài nguyên của CapCut.
- Ngân sách như spec mục 6. Bản dev `--baseline`, số đo dùng `-O3`.

## File

| File | Việc |
|---|---|
| `app/timeline.rt` | Clip, track, lệnh có thể đảo ngược, lịch sử |
| `app/json.rt` | Đọc/ghi JSON, giới hạn độ sâu |
| `app/project.rt` | Media + timeline, đọc/ghi `.rtedit`, kiểm tra dữ liệu |
| `app/source.rt` | Timeline → chuỗi khung hình, chuẩn bị trước clip kế tiếp |
| `app/mixer.rt` | Timeline → mẫu âm thanh liên tục |
| `app/player.rt` | Phát timeline |
| `app/export.rt` | Luồng xuất file |
| `app/ui.rt`, `app/editor.rt` | Vẽ; xử lý chuột, phím và lệnh |
| `platform/export.cpp` | Sink Writer H.264 + AAC |
| `app/test_logic.rt` | Test phần lõi |

## Task 1: Lõi

`Edit` gồm `Insert`, `Delete`, `Move`, `Trim`, `Split`, `Join`, `SetMuted`. `Track::apply(edit) -> Option<Edit>` trả lệnh đảo ngược, hoặc `None` và không đổi gì nếu lệnh không hợp lệ.

- [x] Test từng lệnh, lệnh không hợp lệ, giới hạn 500 bước, redo bị xóa sau lệnh mới.
- [x] Test ngẫu nhiên có seed: sau mỗi lệnh mọi clip nằm trong media và dài ít nhất `MIN_LEN`; undo hết về trạng thái đầu, redo hết về trạng thái cuối.
- [x] Lưu rồi đọc lại cho cùng dữ liệu, kể cả tên có dấu, dấu nháy, `\`; JSON hỏng hoặc bị cắt cụt ở mọi vị trí trả lỗi, không panic.

## Task 2: Phát timeline nhiều clip

- [x] DLL: đóng media không làm mất khung đang hiện; bảng texture 2048 ô.
- [x] `source` nối clip liền mạch; hai nửa của một clip vừa tách không seek lại.
- [x] `mixer` sinh đúng số mẫu; clip tắt tiếng hoặc không có tiếng cho im lặng.
- [x] Phát project nhiều clip: bỏ < 0,5% khung, tính cả chỗ nối.

## Task 3: Giao diện

- [x] Bố cục như spec mục 7; import, kéo thả, kéo mép để cắt, tách, xóa, tắt tiếng, undo/redo, thu phóng, hít điểm.
- [x] Lưu, mở, tự lưu sau 2 giây, khôi phục, hỏi khi đóng mà chưa lưu, tìm lại file bị thiếu.
- [x] Chạy thử bằng sự kiện chuột/phím gửi vào cửa sổ và xem ảnh chụp.

## Task 4: Xuất

- [x] MP4 H.264 + AAC, 1080p/720p, 30/60 fps, tiến độ, Hủy; ghi file tạm rồi đổi tên.
- [x] `ffprobe`: đúng codec, số khung, thời lượng; hình ở các mốc khớp với nguồn.

## Task 5: Đo và ghi kết quả

- [x] `docs/phase2-results.md`, gồm các mục còn nợ: 4K, HEVC, 10 phút trên Intel.

## Lùi lại sau giai đoạn 2

Waveform và cache thumbnail trên đĩa: không cần cho định nghĩa hoàn thành ở spec mục 11.
