# Giai đoạn 3: nhạc, chữ, tốc độ

> **For agentic workers:** Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Làm được một video ngắn hoàn chỉnh: có nhạc nền, chữ trên hình và đoạn nhanh/chậm.

**Ràng buộc:** giữ nguyên giới hạn ở spec mục 2, 5, 6. DLL không chứa logic biên tập. Mỗi thao tác kéo là một bước undo. File project cũ (version 1) vẫn mở được. Mỗi task xong là một bản chạy được: build, chạy `tests/run.ps1`, thử qua cửa sổ, đẩy lên `main`.

## Task 1: Nhạc nền và âm lượng

Một lane nhạc dưới track chính. Đoạn nhạc đặt tự do theo thời gian, không chồng nhau, và bị cắt ở cuối video. Video có tiếng cũng thả vào lane này được.

- `timeline.rt`: `Clip.volume`, `Sound { id, media, start, from, len, volume, muted }`, `Track.music`; lệnh `SetVolume`, `AddSound`, `DeleteSound`, `SetSound`, `SplitSound`, `JoinSound`; `Track::room` tìm chỗ trống gần nhất.
- `project.rt`: version 2, đọc được version 1.
- `sequence.rt`: `music()` đổi lane thành chuỗi đoạn, chỗ trống là đoạn im lặng. `mixer.rt`: hai giọng cộng lại.

- [x] Test từng lệnh, lệnh bị từ chối, và chuỗi lệnh ngẫu nhiên: không chồng nhau, undo hết về đầu, redo hết về cuối.
- [x] File version 1 mở được; version 2 lưu rồi đọc lại giống hệt.
- [x] Nhạc nghe đúng thời điểm, đúng âm lượng, cả khi phát lẫn trong file xuất. Thử mp3, m4a, wav.
- [x] Giao diện: thêm, kéo, cắt mép, tách, xóa, tắt tiếng, thanh âm lượng, sóng âm.

## Task 2: Chữ trên video

- Lane chữ; mỗi chữ có thời điểm, thời lượng, nội dung, cỡ, màu, vị trí. Kéo trực tiếp trên khung xem trước để đặt vị trí.
- Khung xem trước phải theo đúng tỉ lệ khung xuất, nên tỉ lệ ngang/dọc được lưu trong project.
- Gõ được tiếng Việt bằng bộ gõ thường dùng. DLL gửi thêm sự kiện ký tự.

- [x] Chữ trong file xuất nằm đúng chỗ và đúng lúc như xem trước.

## Task 3: Tốc độ clip

- 0,25x đến 4x. Tiếng giữ nguyên cao độ.

- [x] Thời lượng, tách, cắt mép đúng ở mọi tốc độ; hình và tiếng không lệch quá 40 ms.

## Task 4: Nợ hiệu năng

- [ ] Tìm nguyên nhân bỏ khung trên Intel (1,9% với video điện thoại).
- [ ] Tua video có keyframe thưa: trung vị dưới 100 ms trên NVIDIA.
- [ ] RAM khi vừa mở project và khi xuất trên Intel.
