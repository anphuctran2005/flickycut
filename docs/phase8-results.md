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

## Phần 2 — Chép / Dán (`Ctrl+C`, `Ctrl+V`, `Ctrl+D`) & Chọn nhiều (`Ctrl+Click`)

- **`Edit::Batch` nguyên tử (`app/timeline.rs`, `app/project.rs`):** cho phép gom nhiều thao tác (xóa nhiều mục, dán nhiều mục) thành **1 bước Undo/Redo duy nhất** và tự rollback nguyên khối nếu một thao tác con thất bại.
- **Clipboard nội bộ & Chọn nhiều (`app/editor.rs`):**
  - `Ctrl+Click` chọn/bỏ chọn nhiều clip chính, lớp đè, chữ và âm thanh cùng lúc (viền sáng vàng trên mọi mục được chọn).
  - `Delete` xóa toàn bộ mục đang chọn trong 1 bước `Ctrl+Z`; `Ctrl+C` chép (giữ nguyên màu, pose, keyframe, clip động, hiệu ứng, kiểu chữ); `Ctrl+V` dán tại đầu phát (tự tìm khoảng trống); `Ctrl+D` nhân đôi nhanh.

### Số đo kiểm chứng (Phần 2)
- **Biên dịch:** `0` lỗi, `0` cảnh báo.
- **Test tự động:** `out\test_logic.exe` (`logic ok`, kiểm tra `Edit::Batch` apply/undo/redo và rollback khi 1 mục lỗi).
- **Cửa sổ thật (`tests\drive.ps1`):** kiểm chứng `Ctrl+D` nhân đôi clip trên timeline kèm toast `"Đã nhân đôi"`.

## Phần 3 — Nhiều đường tiếng (4 đường), To dần đầu (`rise`) & Ghi âm Voiceover

- **WASAPI Capture (`FC_ABI = 18`, `platform/audio.cpp`):** `fc_rec_start`, `fc_rec_level`, `fc_rec_stop` thu trực tiếp từ micro mặc định Windows (tự động chuyển đổi sang PCM 16-bit 48 kHz stereo bằng `AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM`) ghi chuẩn `.wav`, 0 thư viện ngoài.
- **4 đường tiếng (`SOUNDS = 4`) & To dần đầu (`rise`):** mở rộng `Sound` với `lane` (`0..3`) và `rise` (`0..=FADE*30`), lưu/mở tương thích ngược hoàn toàn v1–17; `Mixer` trộn đồng thời `[Voice; SOUNDS]` (đường trống không tốn CPU/RAM).
- **UI (`app/editor.rs`):** tự mở rộng thêm đường tiếng khi xếp chồng, nút **To dần** cạnh **Nhỏ dần** và **Bắt nhịp** (sóng âm trên timeline hiển thị đúng cả to dần đầu & nhỏ dần cuối), nút **● Ghi âm** kèm đồng hồ + thanh mức micro trực tiếp, bấm dừng tự chèn `.wav` vào đường tiếng trống tại đầu phát.

### Số đo kiểm chứng (Phần 3)
- **Biên dịch:** `0` lỗi, `0` cảnh báo.
- **Test tự động:** `out\test_logic.exe` (`logic ok`, kiểm tra 4 đường tiếng, tách clip giữ `rise` đầu / `fade` cuối, lưu/mở), `out\test_engine.exe music` (`engine ok`, xác minh mẫu âm thanh `rise` tăng tuyến tính chuẩn sai số `< 1e-5` và cộng 2 đường tiếng chính xác).
- **Cửa sổ thật (`tests\drive.ps1`):** kiểm chứng nút **● Ghi âm** và sóng âm ở cả `1280×800` và `760×672`.
