# Thiết kế Giai đoạn 7 — Chữ nâng cao, Sticker & SRT

**Ngày:** 2026-12-28
**Phạm vi:** Nâng cấp chữ/phụ đề, thêm sticker vector + tải thêm theo nhu cầu, và nhập/xuất `.srt` trong FlickyCut (Rust + C++ D3D11/DirectWrite/Direct2D).

## 1. Ràng buộc cốt lõi

- **Không dùng thì không tốn:** project không dùng tính năng mới phải xuất **bit-exact** giống bản gốc (`64782de`).
- **Không bắt buộc tải trước:** phông chữ mở rộng (Google Fonts, SIL OFL 1.1) và sticker mở rộng (Microsoft Fluent UI Emoji, MIT) chỉ tải từng mục khi người dùng bấm chọn, lưu tại `%LOCALAPPDATA%\FlickyCut\{fonts,stickers}\`.
- **Ngân sách:** tổng dung lượng ứng dụng `<= 20 MB`, RAM `<= 150 MB` (1× 1080p60) / `<= 400 MB` (3× 1080p), khởi động `<= 1 s`, 0 crate ngoài.
- **UI tối thiểu:** hoạt động gọn gàng ở `760 × 672` cho cả tiếng Việt và tiếng Anh.

## 2. Kiến trúc 4 phần

### Phần 1 — Kiểu chữ, Phông hệ thống & Kho phông Google Fonts (OFL)
- **DLL (`FC_ABI = 15`):**
  - `fc_fonts_list` liệt kê phông hệ thống (`IDWriteFactory::GetSystemFontCollection`) + phông đã tải riêng.
  - `fc_fonts_load` nạp `.ttf`/`.otf` từ `%LOCALAPPDATA%\FlickyCut\fonts\` bằng DirectWrite `IDWriteFactory5::CreateFontSetBuilder` (không cần quyền Admin).
  - `fc_title_raster`, `fc_title_caret`, `fc_title_index`: hỗ trợ `font`, `flags` (Bold, Italic, Align), và vùng tô màu từng từ (`hl_start`, `hl_end`, `hl_color`, `text_color`) qua `IDWriteTextLayout::SetDrawingEffect` trên cùng một layout (giữ nguyên kerning và dấu tiếng Việt).
- **Mô hình (`project.rs` v15):** mở rộng `Title` với `font`, `bold`, `italic`, `align`, `stroke_color`, `stroke_width`, `shadow`, `bg_color`, `bg_alpha` (giá trị mặc định khớp 100% hành vi cũ).
- **Tải phông (`app/fonts.rs`):** 8 phông nhanh Windows 11 + danh mục ~10 phông tiếng Việt miễn phí từ `github.com/google/fonts` tải trên luồng nền bằng `curl.exe`.
- **UI (`title_panel`):** tab **Kiểu / Style** và **Trang trí / Decor** + 4 mẫu nhanh.

### Phần 2 — Chữ động & Phụ đề sáng từng từ (Karaoke)
- Giữ `words: Vec<Word>` trong `words::lines` (không bỏ mốc từng từ từ `sherpa-onnx`).
- Mở rộng `Title` (`project.rs` v16) với `enter`, `leave`, `loop_`, `words`, `highlight`; thêm hiệu ứng đánh máy (`Typewriter`).
- `Titles::draw(..., t)` tính chuyển động + vùng sáng từng từ đồng nhất giữa xem trước và xuất MP4; `Player::advance` đảm bảo 60 fps khi có chữ động/karaoke đang hiện.
- Thêm tab **Động / Motion** trong `title_panel`.

### Phần 3 — 16 Sticker Direct2D & Kho sticker Fluent UI Emoji (MIT)
- `fc_sticker_raster(id, size, FcFrame*)` trong `platform/sticker.cpp` vẽ 16 sticker vector bằng Direct2D thành texture premultiplied RGBA 512×512.
- Nâng `LAYERS` từ `2` lên `4`; hỗ trợ media ảo `"sticker:<id>"` để sticker kế thừa toàn bộ tính năng `Layer` (kéo/phóng/xoay, keyframe, đường cong, 22 clip động, nhòe chuyển động, 12 hiệu ứng GPU).
- `app/stickers.rs` cung cấp thêm kho sticker 3D miễn phí từ `github.com/microsoft/fluentui-emoji` (MIT) tải từng file PNG theo nhu cầu vào `%LOCALAPPDATA%\FlickyCut\stickers\`.

### Phần 4 — Nhập & Xuất phụ đề SRT
- `app/srt.rs` (pure Rust): phân tích & xuất chuẩn `.srt` (UTF-8 BOM, CRLF/LF, dấu `,`/`.`, nhiều dòng, lọc thẻ HTML đơn giản).
- Thêm `kind = 3` (`*.srt`) cho `fc_open_dialog` / `fc_save_dialog`.
- Nút **Nhập SRT** / **Xuất SRT** trong bảng **Chữ** + kéo thả `.srt` thẳng vào cửa sổ (hoàn tác qua `Edit::SwapTitles`).
