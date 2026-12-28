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

## Phần 4 — Dừng hình (Freeze Frame) & Tua ngược (Reverse)

- **Dừng hình (`app/reverse.rs::freeze_frame`):** trích đúng khung hình tại đầu phát thành ảnh `.bmp` 32-bit BGRA thuần Rust (không tăng ABI, không cần thư viện ngoài) lưu tại `%LOCALAPPDATA%\FlickyCut\freeze\`, tự tách clip nếu đầu phát ở giữa và chèn khung dừng 3 giây hoàn tác 1 bước `Ctrl+Z` qua `Edit::Batch`.
- **Tua ngược (`app/reverse.rs::Reverse`):** chạy trên luồng nền có hộp thoại tiến trình & nút Hủy, giải mã từng đoạn 1 giây từ cuối về đầu (giới hạn VRAM) và lấy mẫu theo mốc thời gian đảo ngược `t_src = end - t_out` (giữ chính xác độ dài & đồng bộ hình–tiếng kể cả với video VFR), đảo ngược cả mẫu âm thanh 48 kHz stereo, lưu đệm tại `%LOCALAPPDATA%\FlickyCut\reverse\`, thay clip bằng bản tua ngược (hoàn tác `Ctrl+Z` về clip gốc ngay lập tức).
- **UI (`app/editor.rs`):** nút **Dừng hình** & **Tua ngược** ngay trên thanh công cụ timeline (tự co gọn thành biểu tượng `❄` / `↺` ở cửa sổ hẹp).

---

## Tổng kết nghiệm thu toàn Giai đoạn 8

- **Bộ test tự động (`tests\run.ps1`):** toàn bộ pass (`0` lỗi, `1m39s`), gồm kiểm tra `1:1`/`4:5`, `Edit::Batch`, 4 đường tiếng + `rise`, trích ảnh Freeze Frame BMP + xuất MP4 Tua ngược.
- **Bit-exact project cũ (so với baseline `64782de`):**
  - `plain_wide.mp4`: `True` (`MD5=29ff68ffa333b937ee290ee24f5117a4`)
  - `layers.mp4`: `True` (`MD5=4559f387fc6b661374f234ff6d3f8e5d`)
  - `keys.mp4`: `True` (`MD5=f6cae3c9edace653ac5285d542d2abc1`)
  - `join_dissolve.mp4`: `True` (`MD5=6175a6496ac6a23bfde4a1090c427a99`)
- **Dung lượng & Khởi động:** `flickycut.exe` + `fc_platform.dll` = **`1,78 MB`** (giới hạn `20 MB`), khung hình đầu tiên **`279–294 ms`** (giới hạn `1 s`).
