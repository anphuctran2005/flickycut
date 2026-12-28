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
