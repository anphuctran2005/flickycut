# Kết quả Giai đoạn 8 — Công việc hằng ngày

## Phần 1 — Tỉ lệ khung hình `1:1` (Vuông) & `4:5` (Dọc Instagram/Facebook)

- **Mô hình & Project v17 (`app/project.rs`, `app/recent.rs`):**
  - Thêm `Aspect` (`Wide` 16:9, `Tall` 9:16, `Square` 1:1, `Portrait` 4:5) cùng bảng độ phân giải chuẩn H.264 chẵn: `1080×1080` / `720×720` cho `1:1` và `1080×1350` / `720×900` cho `4:5`.
  - File `.flicky` lên v17 (giữ nguyên `"auto"`, `"16:9"`, `"9:16"`, bổ sung `"1:1"`, `"4:5"`, tương thích ngược hoàn toàn v1–16). `recent.json` lưu tỉ lệ `aspect` và đọc ngược trường `tall` cũ.
- **UI & Xuất MP4 (`app/editor.rs`, `app/export.rs`):**
  - Nút tỉ lệ góc trái dưới xem trước chuyển vòng `16:9 → 9:16 → 1:1 → 4:5`.
  - Hộp thoại **Xuất video** hiển thị 4 nút chọn khung hình (`16:9`, `9:16`, `1:1`, `4:5`) thẳng hàng với 1080p/720p; `Size::bitrate` tính theo cạnh ngắn (`min(w, h) >= 1080`).

### Số đo kiểm chứng (Phần 1)
- **Test tự động:** `out\test_logic.exe` (`logic ok`), `out\test_engine.exe titles` (`engine ok`, xác minh xuất thật `aspect_1_1.mp4` đúng `720×720` và `aspect_4_5.mp4` đúng `720×900` qua `fc_media_info`).
- **Bit-exact project cũ:** `MD5=29ff68ffa333b937ee290ee24f5117a4` trùng khớp tuyệt đối baseline `64782de`.
- **Cửa sổ thật (`tests\drive.ps1`):** chụp và kiểm tra trực tiếp hộp thoại Xuất video với 4 nút tỉ lệ `16:9 / 9:16 / 1:1 / 4:5`.
