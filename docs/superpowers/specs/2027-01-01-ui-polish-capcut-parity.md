# Đặc tả nâng cấp UI/UX tiệm cận CapCut — FlickyCut (`77842be`)

Ngày: 2027-01-01 · Phạm vi: audit đối chiếu trực diện & thiết kế 4 lát cắt nâng cấp độc lập (U1–U4) bám sát kiến trúc **zero-dependency** (không thêm crate nặng, không phá MD5 baseline, giữ Windows CI và Android APK xanh).

---

## 1. So sánh trực diện CapCut vs FlickyCut (HEAD `77842be`)

> Số liệu hiệu năng desktop lấy từ [comparison.md](../../comparison.md) (đo 2026-12-25 trên i7-14700KF, 32 GB RAM, RTX 3050, Windows 11) cùng số đo build hiện tại (~1,8 MB exe / ~964 KB APK).

### 1.1. Giao diện (UI, layout, hierarchy, contrast, scrollbars, hover/active)

| Hạng mục | CapCut 9.8.0 | FlickyCut (`77842be`) | Khoảng cách cần lấp |
|---|---|---|---|
| Ngôn ngữ thiết kế & bảng màu | Dark studio nhất quán, phân tầng card/modal/glow rõ | `app/canvas.rs` (`BACK` `#101214`, `PANEL` `#1A1C1F`, `CARD` `#212428`, `RAISED` `#2D3034`, `BORDER` `#363A3F`, `ACCENT` `#E0B43A`) & `FlickyTheme.kt` đồng bộ màu tốt | Tương phản tốt nhưng thiếu token elevation/shadow mềm và focus ring khi điều hướng bàn phím |
| Bố cục & phân cấp | Panel có header, nhóm điều khiển rõ, cuộn mượt | Immediate-mode (`app/editor.rs`), Home Hub 6 thẻ + danh sách gần đây; Editor có top bar 44 px, panel trái 292 px, preview, timeline | Thiếu layout cursor dạng `Row` trong `canvas.rs` nên tọa độ hardcode nhiều (`b(x, w)`, `y += ...`), dễ lệch khi đổi chuỗi VI/EN |
| Thanh cuộn (scrollbar) | Mảnh, mờ khi nghỉ, rõ khi hover/cuộn | `home_screen`, `media`, `title_panel` (`System`/`More`), `sticker_panel` (`More`) đều cuộn bằng bánh xe chuột nhưng **không vẽ thanh cuộn** | Người dùng không biết danh sách còn nội dung phía dưới |
| Hover / active / press | Phản hồi press, glow nhẹ, active state rõ | `Canvas::card` nâng 2 px + nhấn 1 px; `Canvas::button` có hover/press inset; Android mới chỉ có `RippleDrawable` | Desktop thiếu focus ring & press glow tinh tế; Android thiếu press-scale feedback |
| Đồng nhất đa ngôn ngữ | Đa ngôn ngữ đồng bộ | Phần lớn đã dùng `tr(vi, en)`, nhưng còn sót label tiếng Anh cứng: `"Media"` (`app/editor.rs:3037`), `"Sticker"` (`app/editor.rs:2933, 3040`) | Cần chuẩn hóa qua `tr(vi, en)` |
| Thước thời gian (ruler) | Chia nhỏ tới frame/sub-second khi zoom sâu | `app/editor.rs:3228-3243` chỉ chia mốc giây nguyên `[1, 2, 5, 10, 30, 60, ...]` kể cả khi `zoom` tới 600 px/s; `TimelineView.kt:411-431` chỉ chia `1/2/5s` | Thiếu vạch phụ sub-second (0,1s / 0,2s / 0,5s) khi phóng to để cắt chính xác |

### 1.2. Chữ & Phụ đề (typography, presets, effects, karaoke, SRT, tiếng Việt)

| Hạng mục | CapCut 9.8.0 | FlickyCut (`77842be`) | Khoảng cách cần lấp |
|---|---|---|---|
| Typography & dấu tiếng Việt | Font phong phú, một số font lỗi dấu VN | 3 tầng (`app/fonts.rs`): 8 font Windows 11 chuẩn dấu VN (`QUICK`) + font hệ thống qua DirectWrite + 10 font Google OFL tải theo nhu cầu (`EXTRAS`: *Be Vietnam Pro*, *Montserrat*, *Baloo 2*, *Oswald*, *Anton*, *Nunito*, *Playfair Display*, *Dancing Script*, *Pacifico*, *Lora*) | Lợi thế lớn về dấu tiếng Việt; cần ghép cặp font sẵn vào preset |
| Title presets | Rất nhiều mẫu 1-click (Reel, Neon, News, Sub, Cinema…) | Chỉ có **4 preset cứng** trong `app/editor.rs:2078-2083` (`Classic`, `Caption`, `Pop`, `Box`); `app/title.rs` chưa có module preset dùng chung; Android `EditorScreen.kt:391-402` chưa có preset | Bổ sung bộ preset nổi bật kiểu CapCut trong `app/title.rs` (desktop) và nút preset nhanh trong sheet Text (Android) |
| Bóng / viền / glow | Drop shadow mềm, viền dày, neon outer glow | `app/title.rs:80-112` vẽ 4 lớp: nền pill (`bg_alpha`), bóng đổ cứng (`shadow`), viền 8 hướng (`stroke_width` / `STROKE_AUTO`), chữ chính | Chưa có lớp **soft glow / neon** đa vòng alpha thấp và chưa hỗ trợ metadata preset (font pairing, highlight mặc định, animation gợi ý) |
| Karaoke & SRT | Auto-caption + highlight từng từ | `app/title.rs:54-68, 119-133` hỗ trợ tô sáng từng từ (`kind = 5` RGBA) + `even_words`; nhập/xuất SRT có sẵn | Rất sát CapCut; chỉ cần preset *Karaoke Pop* bật sẵn `highlight` + màu nổi |
| Khả năng tương thích ngược | Độc quyền theo phiên bản | Định dạng `.flicky v18` giữ cấu trúc `Title` (`app/timeline.rs:175-213`) | Preset phải là dữ liệu/hàm áp dụng lên các trường `Title` hiện có (không đổi format nhị phân v18) |

### 1.3. Hiệu ứng giao diện (micro-interactions, transitions, feedback)

| Hạng mục | CapCut 9.8.0 | FlickyCut (`77842be`) | Khoảng cách cần lấp |
|---|---|---|---|
| Animation loop | Luôn nặng, nhiều thread UI | `Canvas::anim` / `anim_from` (`app/canvas.rs:108-129`) nội suy độc lập FPS và **tự ngủ khi ổn định** (`moving == false`) | Kiến trúc tốt, cần tận dụng rộng hơn mà không làm app thức liên tục |
| Chuyển cảnh panel / dialog | Mượt, có slide/fade | `dialogs()` & `shortcuts_overlay()` đã có fade+slide; chuyển Home→Editor có fade-in (`app/editor.rs:1556`). Riêng **chuyển giữa các side panel** (`Color`/`Picture`/`Motion`/`FX`/`Pro`/`Title`/`Sticker`) và Android `toolSheetContainer` (`VISIBLE`/`GONE`) vẫn bật/tắt tức thì | Thêm fade/slide ngắn (~120–160 ms) khi đổi panel/sheet |
| Toast thông báo | Nổi nhẹ, fade+slide | `frame()` (`app/editor.rs:1546-1554`) và `home_screen()` (`app/editor.rs:1698-1705`) lặp lại cùng đoạn vẽ toast slide-in; chưa có fade-out mượt khi sắp hết hạn | Đưa `toast()` vào `app/canvas.rs` hỗ trợ slide+fade vào và ra |
| Tooltip | Trễ nhẹ (~350–500 ms), không nhấp nháy | `Canvas::end()` (`app/canvas.rs:249-263`) bật tooltip **ngay khung hình đầu tiên** chuột chạm nút (dù có fade-in) | Dễ gây rối khi lia chuột nhanh; nên thêm độ trễ ngắn + bóng/đường viền rõ hơn |
| Phản hồi loading / chờ | Skeleton/spinner | Có chữ `"Đang đọc…"` ở Media và dialog progress cho Export/Caption/Reverse | Có thể thêm shimmer/pulse nhẹ trong `canvas.rs` cho trạng thái bận mà không tốn tài nguyên |

### 1.4. Chức năng hỗ trợ người dùng

| Hạng mục | CapCut 9.8.0 | FlickyCut (`77842be`) | Khoảng cách cần lấp |
|---|---|---|---|
| Empty states | Hướng dẫn rõ + CTA nhập media | Home Hub đã có khung gợi ý kéo thả. Media panel (`app/editor.rs:3045`) chỉ có 1 dòng chữ mờ `"Chưa có video hay ảnh nào"`; Preview empty card ổn nhưng chưa nhấn CTA phụ | Nâng cấp Media empty state thành khung hướng dẫn kéo thả + nút chọn file ngay |
| Khám phá phím tắt | Có nút mở bảng phím tắt | `shortcuts_overlay()` (`app/editor.rs:4416-4472`) rất đầy đủ nhưng **ẩn sau phím `F1` / `?`**, không có nút bấm trên top bar | Thêm nút `?` trực tiếp trên `top()` (`app/editor.rs:1708-1755`) |
| Gợi ý theo ngữ cảnh | Tooltip & tips theo tab đang mở | Chỉ có tooltip từng nút; chưa có **quick tip bar** ngắn gọn theo panel đang mở (ví dụ ở `Pro`, `Title`, `Color`, `Curve`) | Thêm thanh gợi ý 1 dòng (tinh gọn, không chiếm chỗ preview) |
| Smart defaults & recovery | Khôi phục phiên làm việc | Có auto-recovery, `2× click` reset slider, `Alt+Drag` tắt snap, undo/redo có tên thao tác | Rất tốt; cần hiển thị rõ hơn qua quick tip bar và tooltip đồng nhất |
| Accessibility & focus | Focus ring khi dùng bàn phím | Chưa có focus ring helper trong `app/canvas.rs` | Thêm `focus_ring` primitive để sẵn sàng cho focus bàn phím / highlight nút đang thao tác |

### 1.5. Hiệu năng & dung lượng (lợi thế cốt lõi phải giữ nguyên)

| Chỉ số | FlickyCut | CapCut 9.8.0 | Chênh lệch |
|---|---|---|---|
| Dung lượng cài đặt (desktop) | ~1,1 MB (đo `d37d912`) / ~1,8 MB (HEAD hiện tại) | 1.822 MB (~1,8 GB) | Nhẹ hơn **~1.000×** |
| Dung lượng Android APK | ~964 KB | >200 MB | Nhẹ hơn **>200×** |
| Thời gian mở cửa sổ | ~0,08 s (khung đầu ~0,3 s) | 4–11 s | Nhanh hơn **15–50×** |
| RAM khi nghỉ / phát 1 lớp | 77–82 MB / 70 MB | ~1.940 MB / ~1.945 MB | Ít hơn **~25×** |
| RAM khi phát 3 lớp | 150–168 MB | ~1.890 MB | Ít hơn **~11×** |
| CPU khi phát (100% = 1 nhân) | 12–14% (1 lớp) / 16–19% (3 lớp) | 28–38% / 39–41% | Tiết kiệm **~2×** |
| Xuất 1080p30 3 lớp | 7,3–7,6 s | 15,2 s | Nhanh hơn **~2×** |

---

## 2. Kế hoạch nâng cấp 4 lát cắt độc lập (U1–U4)

Nguyên tắc chung:
- **Zero-dependency:** không thêm crate mới, không tải tài nguyên runtime bắt buộc.
- **Không phá MD5 baseline:** thay đổi giao diện (`canvas.rs`, `editor.rs`, Android) không chạm pipeline render/export; thay đổi `title.rs` giữ nguyên kết quả mặc định cho `Title` hiện có.
- **Không đụng file chéo:** mỗi lát cắt sở hữu một tập file riêng, có thể làm và review song song.

---

### U1 — `app/canvas.rs`: Nâng cấp primitive UI & micro-interactions

**Sở hữu:** `app/canvas.rs`

1. **Token tương phản & elevation:**
   - Bổ sung hằng số viền nhấn / focus / nền tooltip / scrollbar thumb (ví dụ `BORDER_HI`, `SCROLL_THUMB`, `SCROLL_THUMB_HI`, `TOAST_BG`) theo hệ màu ấm tối hiện có.
   - Helper `shadow_soft(r, radius, alpha)` vẽ 2–3 lớp quad mở rộng alpha giảm dần cho dialog/toast/card nổi (chi phí GPU gần như bằng 0).
2. **`Row` flow layout cursor:**
   - Thêm struct nhỏ `pub struct Row { pub x: f32, pub y: f32, pub h: f32, pub gap: f32, k: f32 }` với `.next(w)` / `.remaining(right)` / `.wrap(...)` để `editor.rs` bớt hardcode tọa độ khi đặt nhóm nút có chuỗi VI/EN độ dài khác nhau.
3. **Scrollbar mảnh (subtle thin scrollbar):**
   - Thêm `pub fn scrollbar(&mut self, track: Rect, content_h: f32, scroll: f32) -> Option<f32>` (hoặc chỉ vẽ trước + trả trạng thái hover/drag): tự ẩn khi `content_h <= track.h`, thumb mảnh ~4 px (nở ~6 px khi hover), hỗ trợ màu sáng hơn khi rê chuột.
4. **Focus ring & button press/glow ring:**
   - Thêm `pub fn focus_ring(&mut self, r: Rect, radius: f32, alpha: f32)` vẽ viền nhấn rõ nhưng không chói (`ACCENT` + `with_alpha`).
   - Nâng cấp `button()` & `card()`: thêm viền sáng tinh tế khi hover/strong, giữ `pr` scale/inset mượt khi nhấn.
5. **Tooltip có độ trễ & polish:**
   - Theo dõi `(tip_hash, tip_since: Instant)` trong `Canvas` để tooltip chỉ hiện sau **~320 ms** đứng yên trên nút, sau đó fade-in + slide 4 px; vẽ thêm `shadow_soft` nhẹ dưới khung tooltip.
   - Quan trọng: chỉ đặt `self.moving = true` trong thời gian chuyển tiếp (không làm vòng lặp vẽ 60 fps liên tục khi đứng yên sau khi tooltip đã hiện).
6. **Toast helper dùng chung (`toast_box`):**
   - Thêm `pub fn toast(&mut self, s: &str, age_s: f32, dur_s: f32, center_x: f32, bottom_y: f32)` hỗ trợ slide + fade-in ở 0,2s đầu và fade-out mượt ở 0,35s cuối, thay thế code lặp ở `home_screen` và `frame`.

**Tiêu chí xong:** `app/canvas.rs` biên dịch sạch, không thêm dependency, không giữ `animating() == true` sau khi animation dừng.

---

### U2 — `app/title.rs`: Bộ Title Presets kiểu CapCut & hiệu ứng glow

**Sở hữu:** `app/title.rs`

1. **Struct `TitlePreset` & danh sách 6 preset nổi bật:**
   - Định nghĩa `pub struct TitlePreset` (id, `vn`, `en`, `color`, `stroke_color`, `stroke_width`, `shadow`, `bg_color`, `bg_alpha`, `font`, `bold`, `italic`, `highlight: Option<u32>`, `glow: bool` / gợi ý `enter: Option<AnimKind>`).
   - Bổ sung `pub const PRESETS: &[TitlePreset]` gồm 6 mẫu thực dụng:
     1. **Bold Reel** (`Chữ đậm Reel`) — chữ trắng cỡ lớn, bold, viền đen dày, bóng vừa, hợp TikTok/Reels.
     2. **Neon Glow** (`Phát sáng Neon`) — chữ xanh cyan/hồng sáng, viền màu mềm + lớp glow, hợp hook/chuyển cảnh.
     3. **Clean Sub** (`Phụ đề sạch`) — chữ trắng, không viền nặng, nền pill đen mờ 72%, đọc dễ trên mọi nền.
     4. **Cinema Serif** (`Điện ảnh`) — font *Georgia* (hoặc *Playfair Display* nếu đã tải), mảnh/nghiêng thanh lịch, bóng nhẹ, không hộp nền.
     5. **Karaoke Pop** (`Karaoke nổi`) — chữ trắng đậm, viền đen rõ, bật sẵn `highlight = Some(0xFF_D60A)` (vàng) để tô từng từ.
     6. **Breaking News** (`Tin nóng`) — chữ trắng trên hộp đỏ nổi (`bg_color = 0xD9_2626`, `bg_alpha = 95`), bold, hợp tin nhanh/vlog.
2. **Helper áp dụng an toàn tương thích `.flicky v18`:**
   - Thêm `TitlePreset::apply(&self, t: &Title) -> Title` và `TitlePreset::matches(&self, t: &Title) -> bool` để `editor.rs` chỉ cần gọi thay vì lặp lại 6 tuple cứng.
   - **Không đổi struct `Title` hay định dạng file `.flicky v18`.** Nếu muốn hiệu ứng glow cho *Neon Glow*, có thể suy diễn sạch bằng một pass vẽ phụ alpha thấp (4–8 hướng rộng hơn stroke) khi màu viền là màu sáng có độ bão hòa cao **và** `shadow == 0` / hoặc cờ nội bộ riêng ở bước preview/export mà không phá chữ mặc định (MD5 baseline của project không dùng preset giữ nguyên 100%).
   - Giữ `active_word_range` và cache LRU `KEPT = 16` nguyên vẹn.

**Tiêu chí xong:** preset compile độc lập, tương thích ngược `.flicky v18`, không đổi pixel render của `Title::plain(...)` hiện có.

---

### U3 — `app/editor.rs`: Hoàn thiện giao diện, điều hướng & hỗ trợ người dùng

**Sở hữu:** `app/editor.rs`

1. **Scrollbar rõ ràng cho mọi danh sách cuộn:**
   - Gọi `self.canvas.scrollbar(...)` cho: danh sách dự án gần đây ở `home_screen()`, lưới media ở `media()`, danh sách font `System`/`More` ở `title_panel()`, và danh sách sticker `More` ở `sticker_panel()`.
2. **Empty-state onboarding ở `media()`:**
   - Thay dòng chữ đơn `"Chưa có video hay ảnh nào"` bằng thẻ hướng dẫn rõ ràng (icon/tiêu đề, gợi ý kéo thả video/ảnh/nhạc/SRT, và nút bấm **"+ Chọn file"** ngay trong khung).
3. **Sub-second ruler ticks khi zoom >100% (`ruler()`):**
   - Khi `self.zoom >= 100.0` (ví dụ `100..250`: vạch phụ 0,5s; `>= 250`: vạch phụ 0,2s hoặc 0,1s kèm nhãn `mm:ss.d` nếu đủ chỗ), giúp căn cắt chuẩn frame hơn.
4. **Nút `?` mở bảng phím tắt ngay trên top bar (`top()`):**
   - Đặt nút `?` cạnh nút `EN/VI` (dùng `Row` hoặc căn lại tọa độ sạch, tránh chồng lấn trên cửa sổ hẹp), click để bật/tắt `self.shortcuts`, tooltip `tr("Phím tắt (F1 / ?)", "Shortcuts (F1 / ?)")`.
5. **Quick tip bar theo panel đang mở:**
   - Thanh gợi ý 1 dòng mảnh (~22 px) ở đáy panel trái với mẹo thực dụng theo ngữ cảnh:
     - *Media:* kéo file vào timeline hoặc nhấn `+` để chèn nhanh.
     - *Title:* nhấn đúp chữ trên preview để sửa trực tiếp · kéo thanh cỡ chữ hoặc lăn chuột.
     - *Color / Picture:* nhấn biểu tượng kim cương để đặt keyframe · `2× click` reset thanh trượt.
     - *Pro:* kết hợp Mặt nạ + Hòa trộn để tạo chuyển cảnh mượt.
     - *Sticker:* kéo thả vị trí và phóng to trực tiếp trên khung preview.
6. **Hiệu ứng chuyển panel mượt & gom toast:**
   - Dùng `self.canvas.anim_from(panel_id, 0.0, 1.0, 18.0)` khi đổi `Side` / mở `title_panel` / `join_panel` để tạo hiệu ứng trượt/fade tinh tế (~120–160 ms).
   - Thay 2 đoạn vẽ toast lặp ở `frame()` và `home_screen()` bằng `self.canvas.toast(...)` từ U1.
   - Tích hợp `title::PRESETS` (từ U2) vào `title_panel()` (hiển thị 6 preset theo lưới 3×2 gọn đẹp).
7. **Đồng nhất nhãn `tr(vi, en)`:**
   - Thay `"Media"` (`app/editor.rs:3037`) → `tr("Tư liệu", "Media")` (hoặc giữ ngắn gọn phù hợp độ rộng nút).
   - Thay `"Sticker"` (`app/editor.rs:2933, 3040`) → `tr("Nhãn dán", "Sticker")`.

**Tiêu chí xong:** `cargo check` xanh trên Windows CI target, không cắt chữ ở cả VI/EN tại cửa sổ 1280×720 trở lên, không hồi quy thao tác kéo/thả/shortcut.

---

### U4 — `android/app/src/main/java/app/flickycut/`: UI, typography & micro-interaction Android

**Sở hữu:** `FlickyTheme.kt`, `HomeScreen.kt`, `EditorScreen.kt`, `TimelineView.kt`

1. **`FlickyTheme.kt`:**
   - Thêm helper `attachPressScale(view: View, pressedScale: Float = 0.96f)` dùng `ViewPropertyAnimator` (100 ms, không allocate nặng) cho card/button chính.
   - Thêm `tipCard(context, icon, text)` tạo thẻ gợi ý viền nhấn `ACCENT` alpha thấp, nền `PANEL` / `CARD`.
   - Thêm `elevation` / token viền nhấn (`BORDER_HI`, `ACCENT_SOFT`) đồng bộ với desktop U1.
2. **`HomeScreen.kt`:**
   - Gắn `attachPressScale` cho 6 thẻ tạo dự án mới và các dòng Recent Projects.
   - Thêm **contextual tip card** ngắn gọn cuối/dưới header (ví dụ mẹo chạm tỷ lệ khung hình để bắt đầu nhanh hoặc nhập `.flicky`).
3. **`EditorScreen.kt`:**
   - Animate mở/đóng `toolSheetContainer` bằng fade + translationY ngắn (~140 ms) thay vì `VISIBLE`/`GONE` cứng.
   - Trong tool sheet `"text"` (`EditorScreen.kt:391-402`), bổ sung hàng chip **Text Preset** nhanh khớp với desktop U2: *Bold Reel*, *Neon Glow*, *Clean Sub*, *Cinema Serif*, *Karaoke Pop*, *Breaking News*. Khi chọn preset, cập nhật kiểu hiển thị preview trên `PreviewStageView` (hoặc áp vào title đang có/tạo mới) + toast xác nhận.
   - Thêm contextual tip card 1 dòng trong sheet khi cần (ví dụ sheet Pro / Text).
   - Đồng nhất nhãn `Strings.tr("Nhãn dán", "Sticker")` thay vì `"Sticker"` cứng ở dòng 252.
   - Gắn `attachPressScale` cho nút Play, Export, các chip công cụ đáy.
4. **`TimelineView.kt`:**
   - Nâng cấp `drawRulerTicks()` hỗ trợ vạch phụ sub-second (0,5s khi `pxPerSec >= dpf(110f)`, 0,2s khi `pxPerSec >= dpf(170f)`) khớp với desktop U3.

**Tiêu chí xong:** APK Android build xanh (không thêm dependency Gradle), dung lượng giữ mức ~1 MB, animation mượt trên cả Kotlin Preview lẫn NDK Core.

---

## 3. Thứ tự tích hợp & kiểm thử

1. **U1 (`app/canvas.rs`)** và **U2 (`app/title.rs`)** triển khai song song trước (không phụ thuộc nhau).
2. **U4 (Android)** có thể triển khai song song cùng U1/U2 vì khác hoàn toàn cây thư mục.
3. **U3 (`app/editor.rs`)** triển khai ngay sau khi U1 + U2 chốt chữ ký helper (`Row`, `scrollbar`, `toast`, `TitlePreset`).
4. Kiểm chứng cuối: build Windows CI (`cargo test` / kiểm tra MD5 baseline không đổi), build Android APK (`assembleDebug` / `assembleRelease` xanh), kiểm tra nhanh cả 2 ngôn ngữ VI và EN.
