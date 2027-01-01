# Thiết kế: Lộ trình Pro/VFX vượt CapCut & Học Rust từ số 0 (Phương án C)

**Ngày:** 2027-01-01  
**Cơ sở mã nguồn:** HEAD `75d1f34` (`.flicky v18`, `FC_ABI = 21`, Obsidian Studio + Signal Vermilion, 3/3 CI xanh)

---

## 1. Mục tiêu & Lý do (Intent & Why)

Dự án **FlickyCut** hướng tới hai mục tiêu song hành:

1. **Sản phẩm:** Đưa FlickyCut **vượt qua CapCut PC ở mảng dựng chuyên nghiệp & kỹ xảo (VFX / Color)** trong khi giữ nguyên bản sắc cốt lõi: siêu nhẹ, chạy 100% offline, không watermark, không khóa tính năng Pro, mở chung file `.flicky` giữa Windows và Android.
2. **Học tập:** Biến chính quá trình phát triển từng tính năng thành **giáo trình học lập trình Rust từ con số 0** — sau mỗi tính năng hoàn thành, trình bày các khái niệm cốt lõi kèm **hình ảnh/sơ đồ minh hoạ** và **giải thích từng dòng code một** bằng ngôn ngữ đời thường.

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
- Xây dựng bộ công cụ Pro/VFX theo **3 tầng (M1 → M2 → M3)**, mỗi tầng đều build xanh, có unit test thực tế và dùng được ngay.
- Giữ ranh giới **lõi thuần Rust (`zero-dependency`)** để cả Windows và Android (`android/core`) tái sử dụng chung mà không trùng lặp logic.
- Sau mỗi tính năng hoàn tất, xuất kèm **1 bài học Rust ngắn** theo đúng quy chuẩn Mục 6 (có ảnh/sơ đồ + giải thích từng dòng code thực tế).

### Non-Goals
- Không thêm kho mẫu/nhạc có bản quyền, không đồng bộ đám mây, không dùng AI tạo ảnh/video đòi máy chủ (giữ nguyên nguyên tắc `docs/roadmap.md`).
- Không thêm crate Rust bên ngoài (`Cargo.toml` tiếp tục không có dependencies).
- Không thay đổi kiến trúc `FC_ABI` hoặc phá vỡ tương thích ngược `.flicky v1..=18` nếu chưa thực sự cần.

### Anti-Goals (Thất bại dù code chạy được)
- App phình to hoặc khởi động chậm (> 1 s) vì nhồi thuật toán nặng vào luồng UI.
- Các bài học Rust quá học thuật, dùng thuật ngữ khó hiểu mà không giải thích từng dòng.
- Phá vỡ 3/3 job CI (`build-and-test`, `android-core`, `android-apk`).

---

## 3. Ràng buộc kỹ thuật (Constraints)

| Hạng mục | Ngân sách / Chuẩn |
|---|---|
| Rust dependencies | `0` crate ngoài (edition 2024) |
| Dung lượng | Windows `< 20 MB` (hiện ~1.8 MB); Android APK `< 1.5 MB` (hiện ~987 KB) |
| Khởi động | `< 1 s` (mục tiêu `< 300 ms`) |
| Giao diện | Hệ màu **Obsidian Studio + Signal Vermilion** (`#090B0E`, `#FF5A36`, `TRACK_*`), song ngữ Việt/Anh `tr(vi, en)` |
| Kiểm thử | Unit test Rust chạy được trên Linux & CI `windows-latest` + `ubuntu-latest` (3/3 xanh) |

---

## 4. Các phương án đã cân nhắc (Approaches)

| Phương án | Mô tả | Đánh đổi | Quyết định |
|---|---|---|---|
| **A — Color Scopes & Đồ thị trước** | Làm `app/scopes.rs` + UI `SpeedRamp` & `Mask` trước | Nhẹ, đúng chất dân màu, dễ dạy Rust nhập môn; nhưng chưa có VFX chuyển động | Chưa chọn |
| **B — Stabilization & Tracking trước** | Làm chống rung 2D & bám theo vật thể trước | "Wow" về kỹ xảo nhưng nặng toán xử lý ảnh, khó test tự động trên CI, khó dạy lập trình từ số 0 | Chưa chọn |
| **C — Lộ trình 3 tầng tăng dần** | M1: Scopes + Visual Speed Ramp/Mask → M2: Stabilization + Point Tracking → M3: Compound Clip + Export Queue | Cân bằng giữa tiến độ VFX thực chất và lộ trình học Rust từ Level 0 → Level 2 | **Đã chọn** |

---

## 5. Kiến trúc 3 tầng Pro/VFX

### Tầng 1 (M1) — Color Scopes & Visual Control *(làm ngay sau khi duyệt spec)*
1. **`app/scopes.rs` (Mới — thuần Rust, dùng chung Windows ↔ Android):**
   - **RGB Histogram:** Đếm phân bố độ sáng 3 kênh Đỏ (R), Xanh lá (G), Xanh dương (B) và độ sáng tổng (Luma) thành 64 hoặc 256 cột (`bins`).
   - **Luma Waveform:** Chia chiều ngang khung hình thành các cột (`width_bins`), mỗi cột đếm mật độ độ sáng dọc từ tối (đáy) lên sáng (đỉnh) — giúp dân màu kiểm soát cháy sáng / bệt tối tức thì.
   - **Vectorscope (UV/CbCr) + Đường màu da (Skin-tone line):** Chiếu màu từng pixel lên hệ tọa độ sắc độ `CbCr` (BT.709) để cân bằng màu da & độ bão hòa (tính năng CapCut PC miễn phí không có).
   - **Tối ưu hiệu năng:** Chỉ lấy mẫu thưa (stride) trên ảnh preview đã thu nhỏ (`max 160×90` hoặc stride pixel) → tính trong `< 1 ms`, **0 chi phí** khi bảng Scopes đang đóng (*không dùng thì không tốn*).
2. **Hiển thị Scopes & Đồ thị `SpeedRamp` / `Mask`:**
   - **Windows (`app/editor.rs`):** Nút bật bảng **Scopes** gọn nhẹ (dùng đúng bảng màu Obsidian Studio + `#FF5A36` / `#38BDF8` / `#2DD4BF` / `#FBBF24`) + đồ thị mini trực quan xem đường cong `SpeedRamp` trong `pro_panel`.
   - **Android (`android/core/src/lib.rs`):** Tái sử dụng `app/scopes.rs` trực tiếp qua `#[path = "../../../app/scopes.rs"]` và xuất test + helper C ABI nhẹ.

### Tầng 2 (M2) — VFX Motion (Chống rung & Bám theo vật)
- **`app/stabilize.rs` (Thuần Rust):** Ước lượng chuyển động toàn cục 2D (dx, dy, góc xoay) bằng block-matching phân tầng (coarse-to-fine) trên ảnh xám thu nhỏ, làm mượt quỹ đạo (low-pass smoothing), rồi sinh keyframe `pose` tương thích `app/motion.rs`.
- **`app/track.rs` (Thuần Rust):** Point/Region Tracking theo mẫu (SAD/NCC patch matching), xuất chuỗi keyframe `(x, y)` để ghim chữ, sticker hoặc mặt nạ `Mask` chạy theo chủ thể.
- **Tương ứng bài học Rust:** `struct`, `enum`, `match`, `Option`, `Result`.

### Tầng 3 (M3) — Pro Workflow (Compound Clip & Export Queue)
- **Compound Clip (Clip ghép):** Gom nhiều clip/layer thành 1 đơn vị lồng nhau trên timeline (tiến tới `.flicky v19` với danh sách `compounds[]` optional, tương thích ngược `v1..=18`).
- **Export Queue (Hàng đợi xuất hàng loạt):** Xếp nhiều preset (ví dụ 4K YouTube + 9:16 TikTok + WAV podcast) chạy tuần tự nền, lưu tiến độ từng job, thông báo ETA tổng.
- **Tương ứng bài học Rust:** Ownership, Borrowing (`&` / `&mut`), Slice, Concurrency cơ bản (`Arc`, `Mutex`, thread).

---

## 6. Quy chuẩn "Học Rust từ số 0" (Kèm sau mỗi tính năng)

Mỗi khi hoàn thành một tính năng, phản hồi tổng kết **bắt buộc** gồm mục **Bài học Rust** theo cấu trúc 4 phần cố định:

1. **Hình ảnh / Sơ đồ minh hoạ:** Một hình ảnh sinh bằng `generate_image` (ẩn dụ đời thường trực quan, sạch chữ) **hoặc** sơ đồ Mermaid rõ ràng giúp nhớ ngay bản chất.
2. **2–3 khái niệm gốc của bài:** Giải thích như nói chuyện hằng ngày, không dùng thuật ngữ lập trình khi chưa định nghĩa.
3. **Đoạn code thật trích từ tính năng vừa làm (5–15 dòng):** Cắt ngắn đúng phần dễ hiểu nhất.
4. **Giải thích từng dòng một:** Mỗi dòng code có 1 dòng giải thích tiếng Việt cực rõ nghĩa từng ký tự quan trọng (`fn`, `let`, `mut`, `for`, `in`, `&`, `->`, `Vec`, `u8`, `f32`, ...).

Lộ trình bài học khớp chặt với 3 tầng:
- **Bài 1 (Tầng 1 — `app/scopes.rs`):** *Biến (`let`), kiểu số (`u8`, `usize`, `f32`), hàm (`fn`), mảng động (`Vec`), và vòng lặp (`for`).*
- **Bài 2 (Tầng 1 — UI Scopes & `SpeedRamp`):** *`struct` (cái hộp gom dữ liệu), phương thức (`impl`), và điều kiện (`if`/`else`).*
- **Bài 3 (Tầng 2 — `stabilize.rs`):** *`enum` (chọn 1 trong nhiều trạng thái) và `match` (phân loại an toàn).*
- **Bài 4 (Tầng 2 — `track.rs`):** *`Option` (có hoặc không) và `Result` (thành công hoặc lỗi).*
- **Bài 5 (Tầng 3 — Compound Clip / Export Queue):** *Ownership (quyền sở hữu bộ nhớ), Borrowing (`&` mượn đọc, `&mut` mượn sửa), và đa luồng cơ bản (`Arc`/`Mutex`).*

---

## 7. Những phần để builder quyết định (Left to the Builder)
- Kích thước bin cụ thể của Histogram (`64` vs `256`), Waveform (`64×48` vs `96×64`), Vectorscope (`64×64`) miễn sao bộ nhớ thấp và vẽ mượt ở 60 fps.
- Cách bố trí nút bật **Scopes** gọn gàng trong thanh công cụ hiện tại của `app/editor.rs` để không che nội dung ở độ phân giải nhỏ `760×672`.
