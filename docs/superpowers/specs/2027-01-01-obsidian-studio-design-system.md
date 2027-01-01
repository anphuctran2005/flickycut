# Đặc tả hệ thống thiết kế FlickyCut — Obsidian Studio + Signal Vermilion

**Ngày:** 2027-01-01
**Phạm vi:** Windows (`app/canvas.rs`, `app/editor.rs`) & Android (`FlickyTheme.kt`, `colors.xml`, `HomeScreen.kt`, `EditorScreen.kt`, `TimelineView.kt`, `ExportDialog.kt`, adaptive icon)
**Mục tiêu:** Đồng bộ pixel-for-pixel giữa Windows và Android với bản sắc NLE sắc nét, tương phản cao, giàu tính công cụ phần cứng.

---

## 1. Bối cảnh & Triết lý thiết kế

### Vì sao bảng màu cũ nhạt nhòa và thiếu bản sắc?
- **Nền charcoal phẳng, độ chênh bậc thấp:** Các lớp `#101214` → `#1A1C1F` → `#212428` → `#2D3034` gần như hòa lẫn thành một mảng xám ấm đơn điệu, không tạo được cảm giác giếng tối (dark well) và mặt điều khiển nổi.
- **Vàng mờ (`#E0B43A` / `#EDC65A`) thiếu năng lượng:** Dễ lẫn với kiểu UI tối chung chung, độ tương phản cảm giác kém khi đặt cạnh clip video.
- **Lệch thứ tự byte Windows vs. Android:** Trên `app/canvas.rs` (định dạng ABGR `0xAABBGGRR`), `0xFFE0_B43A` thực tế hiển thị thành `#3AB4E0` (xanh cyan) thay vì `#E0B43A` (vàng gold) như Android (`0xAARRGGBB`).
- **Màu track Timeline xỉn màu:** Các lane cũ trên Android (`#2D4356`, `#334139`, `#45354B`, `#263B3D`) quá tối và ít bão hòa, khiến người dùng khó quét nhanh nhiều lớp Video / Overlay / Title / Audio.

### Triết lý: Obsidian Studio + Signal Vermilion
Lấy cảm hứng từ **Teenage Engineering × DaVinci Resolve Studio × đèn tally Kodak Cinema**:
- **Obsidian lạnh sâu (`#090B0E` → `#13171F` → `#191F29` → `#222A38`):** Nền xanh-đen trung tính có chủ đích giúp khung hình video giữ đúng cảm nhận màu, không bị ám ấm như charcoal nâu-xám.
- **Signal Vermilion (`#FF5A36`):** Một điểm nhấn duy nhất mang năng lượng cơ khí & đèn báo REC trên máy quay. Dùng tiết chế cho hành động chính (Export/REC), trạng thái active và kim playhead.
- **Ngôn ngữ màu ngữ nghĩa độ bão hòa rõ:** Mỗi loại track NLE sở hữu một dải màu riêng biệt, đọc được trong tích tắc ngay cả khi thu nhỏ timeline.

---

## 2. Bảng Token Chuẩn (Đồng bộ Windows & Android)

> **Lưu ý thứ tự byte bắt buộc:**
> - Windows (`app/canvas.rs`): **`0xAABBGGRR`** (ABGR — đảo R và B)
> - Android (`FlickyTheme.kt`, `colors.xml`): **`0xAARRGGBB`** (ARGB chuẩn)

| Token | Vai trò | Hex RGB | Windows ABGR (`u32`) | Android ARGB | Tương phản WCAG 2.1 |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `BACK` | Nền gốc (obsidian deep well) | `#090B0E` | `0xFF0E_0B09` | `0xFF090B0E` | Nền chuẩn (`1.00:1`) |
| `SURFACE_LO` | Vùng lõm (giếng timeline, ruler, ô nhập) | `#0E1116` | `0xFF16_110E` | `0xFF0E1116` | Chênh bậc tinh tế vs `PANEL` (`1.05:1`) |
| `PANEL` | Thanh công cụ, inspector, sidebar | `#13171F` | `0xFF1F_1713` | `0xFF13171F` | `1.10:1` vs `BACK` |
| `CARD` | Thẻ Home Hub, cụm điều khiển, clip base | `#191F29` | `0xFF29_1F19` | `0xFF191F29` | `1.19:1` vs `BACK` |
| `RAISED` | Nút nổi, pill điều khiển, bề mặt chọn | `#222A38` | `0xFF38_2A22` | `0xFF222A38` | `1.37:1` vs `BACK` |
| `HOVER` | Trạng thái rê chuột / nhấn | `#2C3648` | `0xFF48_362C` | `0xFF2C3648` | `1.62:1` vs `BACK` |
| `SURFACE_HI` | Mặt nâng cao nhất (chip nổi, handle) | `#323E52` | `0xFF52_3E32` | `0xFF323E52` | `1.83:1` vs `BACK` |
| `BORDER` | Viền mảnh mặc định | `#283140` | `0xFF40_3128` | `0xFF283140` | `1.50:1` vs `BACK` |
| `BORDER_HI` | Viền nhấn / focus / khung thẻ hover | `#3D4B63` | `0xFF63_4B3D` | `0xFF3D4B63` | `2.24:1` vs `BACK` |
| `TEXT` | Chữ chính | `#F4F6FA` | `0xFFFA_F6F4` | `0xFFF4F6FA` | **AAA** (`18.21:1` `BACK` / `16.59:1` `PANEL` / `15.29:1` `CARD`) |
| `TEXT_SUB` | Chữ phụ, nhãn trường | `#B8C2D4` | `0xFFD4_C2B8` | `0xFFB8C2D4` | **AAA** (`10.98:1` `BACK` / `10.00:1` `PANEL` / `9.22:1` `CARD`) |
| `DIM` | Gợi ý, timestamp, nhãn mờ | `#7D8A9F` | `0xFF9F_8A7D` | `0xFF7D8A9F` | **AA** (`5.64:1` `BACK` / `5.13:1` `PANEL` / `4.73:1` `CARD`) |
| `ACCENT` | Signal Vermilion — CTA chính, playhead | `#FF5A36` | `0xFF36_5AFF` | `0xFFFF5A36` | **AA** (`6.35:1` `BACK` / `5.78:1` `PANEL` / `5.33:1` `CARD`) |
| `ACCENT_HI` | Vermilion hover / highlight | `#FF7A59` | `0xFF59_7AFF` | `0xFFFF7A59` | **AAA** (`7.67:1` `BACK` / `6.99:1` `PANEL` / `6.44:1` `CARD`) |
| `ACCENT_SOFT` | Nền tint mờ 18% của `ACCENT` | `rgba(255,90,54,0.18)` | `0x2E36_5AFF` | `0x2EFF5A36` | Dùng cho badge/selection tint trên bề mặt tối |
| `WARN` | Tally Crimson — xóa, lỗi, cảnh báo | `#FF3B5C` | `0xFF5C_3BFF` | `0xFFFF3B5C` | **AA** (`5.66:1` `BACK` / `5.16:1` `PANEL` / `4.75:1` `CARD`) |
| `TRACK_VIDEO` | Filmstrip Cyan — track video chính | `#38BDF8` | `0xFFF8_BD38` | `0xFF38BDF8` | **AAA** (`9.20:1` `BACK` / `8.38:1` `PANEL` / `7.72:1` `CARD`) |
| `TRACK_LAYER` | Prism Violet — lớp phủ / overlay | `#A78BFA` | `0xFFFA_8BA7` | `0xFFA78BFA` | **AA/AAA** (`7.24:1` `BACK` / `6.60:1` `PANEL` / `6.08:1` `CARD`) |
| `TRACK_TITLE` | Cue Amber — chữ / phụ đề | `#FBBF24` | `0xFF24_BFFB` | `0xFFFBBF24` | **AAA** (`11.80:1` `BACK` / `10.75:1` `PANEL` / `9.91:1` `CARD`) |
| `TRACK_AUDIO` | Wave Teal — nhạc / thoại / SFX | `#2DD4BF` | `0xFFBF_D42D` | `0xFF2DD4BF` | **AAA** (`10.58:1` `BACK` / `9.64:1` `PANEL` / `8.89:1` `CARD`) |

### Quy tắc chữ trên nền màu đặc (Chống lỗi tương phản)
- **Bắt buộc dùng chữ mực tối (`#090B0E` / `#0B0D12`)** trên nút hoặc badge nền đặc `ACCENT`, `ACCENT_HI`, `WARN` và cả 4 màu track:
  - `#090B0E` trên `ACCENT` (`#FF5A36`): **`6.35:1` (AA đạt)** — trong khi `#FFFFFF` chỉ đạt `3.10:1` (trượt AA) và `#F4F6FA` chỉ đạt `2.87:1`.
  - `#090B0E` trên `ACCENT_HI` (`#FF7A59`): **`7.67:1` (AAA)**.
  - `#090B0E` trên `WARN` (`#FF3B5C`): **`5.66:1` (AA)**.
  - `#090B0E` trên `TRACK_VIDEO` (`9.20:1`), `TRACK_LAYER` (`7.24:1`), `TRACK_TITLE` (`11.80:1`), `TRACK_AUDIO` (`10.58:1`): đều đạt **AAA**.

---

## 3. Mã hóa màu ngữ nghĩa NLE & Home Hub

### Timeline Lanes
Mỗi nhóm track dùng thanh chỉ thị màu ở mép trái (`V`, `O`, `T`, `A`) để quét toàn bộ timeline dưới 0.1 giây:

| Nhóm track | Token | Mã màu | Ứng dụng trên Timeline |
| :--- | :--- | :--- | :--- |
| **Video chính (`V`)** | `TRACK_VIDEO` | `#38BDF8` | Viền trên mỏng 1–2px trên clip filmstrip, viền selection nổi bật, thanh header `V`. |
| **Lớp phủ / Overlay (`O`)** | `TRACK_LAYER` | `#A78BFA` | Thẻ tint violet mờ, vạch accent trái/trên, nhãn lớp phủ và thanh header `O`. |
| **Tiêu đề / Phụ đề (`T`)** | `TRACK_TITLE` | `#FBBF24` | Pill chữ tint amber ấm, cạnh sắc nét và thanh header `T`. |
| **Âm thanh / Voice / Music (`A`)** | `TRACK_AUDIO` | `#2DD4BF` | Sóng âm teal rõ ràng, nền tint nhẹ và thanh header `A`. |
| **Playhead / CTA chính** | `ACCENT` | `#FF5A36` | Kim playhead dọc, đầu playhead trên ruler, nút Export/REC. |
| **Nguy hiểm / Xóa / Cảnh báo** | `WARN` | `#FF3B5C` | Xóa clip, cắt lỗi, cảnh báo tràn dung lượng/thời lượng. |

### Gán màu thẻ Home Hub (Aspect Ratio Cards)
Thay vì các hộp tối giống hệt nhau, 4 thẻ tỉ lệ khung hình trên Home Hub sử dụng điểm nhấn ngữ nghĩa (khung viền/badge tint nhẹ) để phân biệt tức thì:

| Thẻ tỉ lệ | Token nhấn | Mã màu | Ngữ cảnh sử dụng |
| :--- | :--- | :--- | :--- |
| **16:9** (Ngang / YouTube) | `TRACK_VIDEO` | `#38BDF8` | Video dài, cinema, landscape |
| **9:16** (Dọc / Reels, TikTok) | `ACCENT` | `#FF5A36` | Định dạng chủ lực, nổi bật nhất |
| **1:1** (Vuông / Feed) | `TRACK_LAYER` | `#A78BFA` | Social vuông, lớp bố cục cân đối |
| **4:5** (Chân dung / Editorial) | `TRACK_TITLE` | `#FBBF24` | Khung bài đăng dọc, nhấn tiêu đề |

---

## 4. Quy tắc hoàn thiện cảm giác phần cứng (Tactile Hardware Polish)

1. **1px Specular Top Rim (`rgba(255,255,255,0.08)`):**
   - Áp dụng một đường viền sáng cực mảnh ở cạnh trên của các nút `RAISED`, nút active và bề mặt nổi.
   - Tạo hiệu ứng ánh sáng studio hắt từ trên xuống giống phím cơ/bàn dựng DaVinci mà không cần drop-shadow mờ nặng nề.
2. **Cinema Tally Playhead Cap:**
   - Trục dọc mảnh, sắc bằng `ACCENT` (`#FF5A36`) xuyên suốt toàn bộ các lane.
   - Đầu playhead trên ruler là hình kim cương hoặc pill `ACCENT` sáng rõ (có thể kèm chấm/viền tương phản) để luôn tách bạch khỏi mọi màu track (`Cyan`, `Violet`, `Amber`, `Teal`).
3. **Độ sâu Dark-Well sắc nét:**
   - Phân tầng rõ ràng: vùng phát preview & giếng timeline dùng `BACK` / `SURFACE_LO` (`#090B0E`–`#0E1116`), khung công cụ nổi bằng `PANEL` (`#13171F`), phần tử tương tác bằng `CARD` / `RAISED` (`#191F29`–`#222A38`).
   - Ngăn cách bằng viền `1px` sắc (`BORDER` `#283140` / `BORDER_HI` `#3D4B63`) thay vì bóng đổ rộng.
4. **Adaptive Icon (Android):**
   - Nền obsidian `#090B0E`, biểu tượng lưỡi cắt/play **Signal Vermilion `#FF5A36`** với đường cắt sắc màu `#F4F6FA`.
