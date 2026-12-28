# Kết quả Giai đoạn 7 — Chữ nâng cao, Sticker & SRT

## Phần 1 — Kiểu chữ, Phông hệ thống & Kho phông Google Fonts (OFL)

- **DLL (`FC_ABI = 15`):**
  - `fc_fonts_list` liệt kê toàn bộ phông đã cài trên Windows qua DirectWrite (`IDWriteFactory::GetSystemFontCollection`) kèm các phông đã tải riêng.
  - `fc_fonts_load` nạp `.ttf`/`.otf` từ `%LOCALAPPDATA%\FlickyCut\fonts\` bằng `IDWriteFactory5::CreateFontSetBuilder` (không cần quyền Admin).
  - `fc_title_raster`, `fc_title_caret`, `fc_title_index` hỗ trợ tên phông, in đậm/nghiêng, canh lề trái/giữa/phải và chuẩn bị sẵn vùng tô màu từng từ cho Phần 2.
- **Kho phông 3 tầng (`app/fonts.rs`):**
  - 8 phông nhanh Windows 11 đủ dấu tiếng Việt (`Segoe UI`, `Arial`, `Bahnschrift`, `Georgia`, `Impact`, `Consolas`, `Times New Roman`, `Comic Sans MS`).
  - Danh sách cuộn toàn bộ phông cài trên máy (chỉ đọc khi mở tab `Trên máy`, khởi động không tốn thêm thời gian).
  - 10 phông tiếng Việt miễn phí từ `github.com/google/fonts` (SIL OFL 1.1: `Be Vietnam Pro`, `Montserrat`, `Baloo 2`, `Oswald`, `Anton`, `Nunito`, `Playfair Display`, `Dancing Script`, `Pacifico`, `Lora`), chỉ tải từng phông khi người dùng bấm chọn (đã kiểm chứng HTTP 200 cho cả 11 file `.ttf`).
- **Kiểu chữ & UI (`project.rs` v15, `title.rs`, `editor.rs`):**
  - Mở rộng `Title` với phông, đậm/nghiêng, canh lề, màu & độ dày viền, bóng đổ, màu & độ mờ hộp nền bo góc; tương thích ngược hoàn toàn với project v1–14.
  - Bảng Chữ 3 tab (**Kiểu / Trang trí / Phông**) + 4 mẫu nhanh (**Cơ bản / Phụ đề / Vàng nổi / Hộp sáng**), hiển thị rõ ràng ở cửa sổ nhỏ nhất `760 × 672`.

### Số đo kiểm chứng (Phần 1)
- **Dung lượng app (`FlickyCut.exe` + `fc_platform.dll`):** `1,56 MB` (giới hạn 20 MB).
- **Khởi động tới khung đầu tiên:** `272–519 ms` (giới hạn 1 s).
- **Bộ test tự động (`tests\run.ps1`):** toàn bộ pass (`0` lỗi, `1m42s`), bao gồm `styled_titles`, `fonts_list` và `titles.py` (`styled title: before_diff=0 during_diff=54886 yellow_txt=18925: ok`).
- **Bit-exact project cũ (`plain_wide.mp4` vs baseline `64782de`):** `MD5=29ff68ffa333b937ee290ee24f5117a4` trùng khớp tuyệt đối.

## Phần 2 — Chữ động & Phụ đề sáng theo từng từ (Karaoke)

- **Giữ mốc thời gian từng từ (`app/words.rs`):** `words::lines` trả về `Line { start, end, text, words }` lưu mốc từng từ theo offset tương đối với `title.start` (kéo phụ đề trên timeline tự động kéo theo toàn bộ mốc từng từ). Bổ sung `words::even_words` để bật **Sáng từng từ** ngay cả trên chữ tự gõ.
- **Chữ động & Mô hình v16 (`app/motion.rs`, `app/timeline.rs`, `app/project.rs`):**
  - Bổ sung kiểu **Đánh máy (`Typewriter`)** cùng bộ chữ động Vào (9 kiểu), Ra (6 kiểu), Lặp (5 kiểu) và `eval_anims`.
  - Mở rộng `Title` (`project.rs` v16) với `enter`, `leave`, `loop_`, `words`, `highlight`; phụ đề tự động mặc định bật sáng từ vàng (`0xFF_D60A`); tương thích ngược hoàn toàn với project v1–15.
- **Hiển thị & UI (`app/title.rs`, `app/export.rs`, `app/editor.rs`):**
  - `Titles::draw(..., at)` áp dụng đồng nhất chữ động và vùng tô sáng `[hl_start..hl_end)` bằng DirectWrite `SetDrawingEffect` (không lệch kerning hay dấu tiếng Việt, dùng chung 1 texture cho cả bóng/viền/chữ sáng) cho cả xem trước và xuất MP4.
  - Bổ sung tab thứ 4 **Động / Motion** trong bảng Chữ (vừa khít `760 × 672`).

### Số đo kiểm chứng (Phần 2)
- **Biên dịch:** `0` lỗi, `0` cảnh báo.
- **Test tự động:** `out\test_logic.exe` (`logic ok`), `out\test_engine.exe titles` (`engine ok`), `tests\titles.py` (`karaoke: dL=6060 dR=4350: ok`).
- **Bit-exact project cũ:** `MD5=29ff68ffa333b937ee290ee24f5117a4` trùng khớp tuyệt đối baseline `64782de`.
- **Cửa sổ thật (`tests\drive.ps1`):** tab **Động / Motion** + **Sáng từng từ** hiển thị gọn gàng ở cả `1280×800` và `760×672`.

## Phần 3 — 16 Sticker vector Direct2D & Kho sticker 3D Fluent UI Emoji (MIT)

- **DLL (`FC_ABI = 17`, `platform/render.cpp`):** `fc_sticker_raster(id, size, FcFrame*)` vẽ 16 sticker vector tự thiết kế bằng Direct2D (mũi tên, mũi tên cong, khoanh đỏ, khung nhấn, ngôi sao, trái tim, tia sét, vương miện, dấu tích, dấu chéo, cảnh báo, bong bóng thoại, nhãn `NEW`/`HOT`/`LIKE`/`SUB`) ra texture premultiplied RGBA sắc nét, 0 KB ảnh thừa.
- **4 đường lớp đè (`LAYERS = 4`) & đường dẫn ảo `"sticker:<id>"`:** nâng `LAYERS` từ 2 lên 4 (`app/timeline.rs`, `app/project.rs` điền lần lượt từ đường 0 → 3); `platform::picture` tự giải mã `"sticker:<id>"` để sticker tự động kế thừa kéo/phóng/xoay, keyframe, 22 clip động, nhòe chuyển động và 12 hiệu ứng GPU.
- **Kho sticker 3D tải theo nhu cầu (`app/stickers.rs`):** 14 sticker 3D PNG miễn phí từ `github.com/microsoft/fluentui-emoji` (**MIT License**, đã kiểm chứng HTTP 200 cho cả 14 URL), chỉ tải từng ảnh vào `%LOCALAPPDATA%\FlickyCut\stickers\` khi người dùng bấm chọn.
- **UI (`app/editor.rs`):** nút **Sticker** ngay trong thanh Media, bảng chọn 2 tab (**Sẵn có (16)** dạng lưới 4×4 có ảnh xem trước Direct2D thật, và **Tải thêm (3D)**), hiển thị vừa khít `760 × 672`.

### Số đo kiểm chứng (Phần 3)
- **Biên dịch:** `0` lỗi, `0` cảnh báo.
- **Test tự động:** `out\test_logic.exe` (`logic ok`, kiểm tra `LAYERS = 4`, lưu/mở `"sticker:4"`), `out\test_engine.exe titles` (`engine ok`, kiểm tra render không rỗng cho cả 16 sticker Direct2D + xuất `sticker_layer.mp4`), `tests\titles.py` pass toàn bộ.
- **Bit-exact project cũ:** `MD5=29ff68ffa333b937ee290ee24f5117a4` trùng khớp tuyệt đối baseline `64782de`.
- **Cửa sổ thật (`tests\drive.ps1`):** đã chụp và kiểm tra lưới 4×4 sticker vector ở `1280×800` & `760×672` và danh sách 14 sticker 3D (MIT).

## Phần 4 — Nhập & Xuất phụ đề SRT

- **Parser & Formatter thuần Rust (`app/srt.rs`):** hỗ trợ UTF-8 BOM, CRLF/LF, mili-giây dấu `,` và `.`, nhiều dòng chữ, tự bỏ thẻ HTML/SSA (`<i>`, `<b>`, `<font>`, `{\an8}`), bỏ qua khối lỗi không panic, tự chia mốc từng từ để dùng ngay với sáng từng từ; xuất `.srt` sắp theo thời gian bắt đầu.
- **Hộp thoại & Kéo thả (`platform/window.cpp`, `app/platform.rs`, `app/editor.rs`):**
  - Thêm bộ lọc `kind = 3` (`*.srt`) cho `fc_open_dialog` / `fc_save_dialog`.
  - Nút **Nhập SRT…** / **Xuất SRT…** ngay trong bảng **Chữ** (tab Kiểu) + kéo thả file `.srt` trực tiếp vào cửa sổ, hoàn tác 1 bước `Ctrl+Z` qua `Edit::SwapTitles`, hỏi thay bộ cũ hay giữ lại nếu đã có phụ đề.

---

## Tổng kết nghiệm thu toàn Giai đoạn 7

- **Bộ test tự động (`tests\run.ps1`):** toàn bộ pass (`0` lỗi, `1m50s`), gồm `ffi`, `logic` (SRT, `LAYERS = 4`, v15/v16, `recent.rs`), `titles` (phông, viền, bóng, nền, karaoke, 16 sticker Direct2D), `speeds`, `joins`, `layers`, `keys`, `motion`, `fx`, `light`.
- **Bit-exact project cũ (so với baseline `64782de`):**
  - `plain_wide.mp4`: `True` (`MD5=29ff68ffa333b937ee290ee24f5117a4`)
  - `layers.mp4`: `True` (`MD5=4559f387fc6b661374f234ff6d3f8e5d`)
  - `keys.mp4`: `True` (`MD5=f6cae3c9edace653ac5285d542d2abc1`)
  - `join_dissolve.mp4`: `True` (`MD5=6175a6496ac6a23bfde4a1090c427a99`)
- **Hiệu năng & Ngân sách (`media\bench60.mp4 --bench 10`):**
  - Dung lượng app (`flickycut.exe` + `fc_platform.dll`): **`1,69 MB`** (giới hạn `20 MB`).
  - Khởi động tới khung hình đầu tiên: **`277–455 ms`** (giới hạn `1 s`).
  - RAM khi phát 1080p60: **`64–93 MB`** private working set (giới hạn `150 MB`).
  - Phát 1080p60 trong 10 giây: `595/596` khung, lệch hình–tiếng tối đa `12,6 ms` (`0` lần quá `40 ms`).
