# Giai đoạn 6: chuyển động và hiệu ứng

Trạng thái: hướng đi và thứ tự đã duyệt 2026-12-26 ([lộ trình](../../roadmap.md)). Năm phần: keyframe; nhòe chuyển động và clip động; hiệu ứng; chuyển cảnh; bắt nhịp. Mỗi phần có test, số đo và commit riêng. Phần sau được thiết kế khi làm tới.

**Đạt khi (cả giai đoạn):** cùng một video ngắn theo nhạc dựng ở FlickyCut và CapCut, đặt cạnh nhau, người chủ dự án thấy bản FlickyCut đẹp hơn. Phát 1080p60 với ba hiệu ứng chồng nhau không bỏ khung trên máy phát triển.

## 1. Keyframe

**Dùng**
- Nút hình thoi cạnh mỗi thanh kéo trong bảng **Hình** và **Màu**, và một nút cạnh nút Phát cho cả bảng đang mở. Bấm: đặt keyframe tại đầu phát, bấm lại: bỏ.
- Thứ gì đã có keyframe thì sửa ở đâu, keyframe tự đặt ở đó; kéo trên khung xem trước cũng vậy. Thứ chưa có thì sửa cho cả clip như trước.
- Trên timeline, keyframe là chấm hình thoi ở mép dưới clip đang chọn: bấm để tới đó và mở bảng đường cong, kéo để dời, Delete để xóa.
- Bảng **Đường cong**: mười mẫu (đều, mượt, chậm đầu, chậm cuối, gắt, vọt quá, lấy đà, lò xo, nảy, giữ) và hai tay nắm để tự kéo; dùng được cho mọi keyframe của clip.

**Dữ liệu**
- `Clip.view` gồm hình, màu và keyframe. Keyframe đặt được cho vị trí, cỡ, góc, độ rõ, và từng thông số màu; góc tới 10 vòng.
- Thời điểm tính theo file gốc, không theo clip. Nhờ vậy cắt mép, tách, đổi tốc độ, dời clip đều giữ keyframe đúng chỗ trên hình mà không cần sửa gì.
- Giá trị giữa hai keyframe không làm tròn, để phóng chậm không giật từng nấc. Mép hình đang chuyển động được làm mịn.
- Một loại bước hoàn tác `SetViews` thay cho ba loại cũ. File project version 10.

**Đạt khi:** không có keyframe thì không đổi điểm ảnh nào; vị trí trong file xuất lệch không quá 0,5 điểm ảnh so với tính tay; tách hay đổi tốc độ không làm hình nhảy.

**Không làm trong phần này:** keyframe cho chữ (giai đoạn chữ), cho âm lượng và cho cắt khung.

## 2. Nhòe chuyển động và clip động

### Nhòe chuyển động thật

**Dùng**
- Bật/tắt theo clip (và lớp đè) trong bảng **Động**, kèm thanh chỉnh độ mạnh 0–100% (mặc định 50% khi bật), hoàn tác được.
- Dùng được cho mọi chuyển động tạo trong app: keyframe, clip động, hoặc cả hai cộng lại (dời, phóng, xoay). Không tính nhòe theo vật chuyển động bên trong video gốc.

**Kỹ thuật**
- Thời gian mở màn trập cố định theo thời gian timeline: nửa cửa sổ bằng `(1/60 giây) × blur / 100` (tổng thời gian mở màn trập 1/60 s ở mức 50% — tương đương màn trập 180° ở 30 fps — và 1/30 s ở mức 100%). Nhờ không phụ thuộc tần số quét hay fps xuất, xem trước và xuất ra cùng một hình (trừ độ phân giải).
- `FcQuad` thêm 5 số thực `bx, by, bw, bh, ba` (độ thay đổi tâm, bề rộng, chiều cao, góc từ lúc mở tới lúc đóng màn trập); `FC_ABI` lên 13.
- Trong shader (`platform/render.cpp`):
  - Khi cả 5 số bằng 0 hoặc quãng đường góc xa nhất < 0,25 điểm ảnh: đi đúng nhánh vẽ cũ, không tốn thêm chi phí và không đổi điểm ảnh nào.
  - Khi đang chuyển động: vertex shader mở rộng hộp bao phủ hết đường đi từ mở tới đóng màn trập cộng 1 điểm ảnh viền mềm; pixel shader lấy trung bình `N` mẫu (tăng theo quãng đường, từ 4 tới 48) theo quy tắc trung điểm, dùng `SampleLevel(..., 0)` và cộng dồn màu đã nhân alpha (`premultiplied RGBA`). Nhờ đó độ trong suốt của PNG, độ mờ 50% và hòa tan (`ADDS`) đều chính xác, không bị viền tối hay sai độ trong.

### Clip động (22 kiểu)

**Dùng**
- Nút **Động** ngay dưới khung xem trước, chia ba nhóm:
  - **Vào (9):** Mờ dần, Trượt trái, Trượt phải, Trượt lên, Trượt xuống, Phóng vào, Xoay vào, Lò xo, Nảy.
  - **Ra (8):** Mờ dần, Trượt trái, Trượt phải, Trượt lên, Trượt xuống, Thu nhỏ, Xoay ra, Nảy ra.
  - **Lặp (5):** Nhịp thở, Đung đưa, Rung, Lắc, Bồng bềnh.
- Bấm một kiểu để bật (bấm lại để bỏ), chỉnh được thời lượng/chu kỳ (0,1–5,0 giây; mặc định 0,5 giây cho vào/ra, 1,0 giây cho lặp), có nút **Bỏ hết** và **Cho mọi clip**.
- Cộng dồn lên vị trí, cỡ, góc, độ rõ và keyframe sẵn có của clip (dời và xoay cộng thẳng; phóng và độ rõ nhân tỉ lệ), không ghi đè lên chúng.

**Dữ liệu và các biên khó**
- `View` thêm `enter: Option<Anim>`, `leave: Option<Anim>`, `loop_: Option<Anim>`, `blur: u8`. File project lên **version 11** (version 1–10 vẫn mở được; trường mới chỉ ghi khi khác mặc định).
- **Mốc thời gian:** clip động tính theo thời gian trên timeline (mốc đầu/cuối thật của clip `clip_start..clip_end` trên `Segment`), nên đổi tốc độ clip không làm clip động nhanh/chậm theo.
- **Hòa tan:** `Segment` giữ thêm `clip_start` và `clip_end` thật của clip. Clip động neo theo `[clip_start, clip_end]` (thời điểm ngoài khoảng này kẹp vào đầu/cuối clip), nên khung chọn trên xem trước và hình vẽ ra luôn khớp nhau, không bị nhảy khi chồng lên hòa tan.
- **Tách clip và hoàn tác:** tách clip (và lớp đè) giữ kiểu vào ở phần đầu, kiểu ra ở phần sau, giữ kiểu lặp và nhòe ở cả hai phần, không phát lại ở vết cắt. `Edit::Join` và `Edit::JoinLayer` ghép lại kiểu ra từ phần sau để hoàn tác trả nguyên trạng.
- **Clip ngắn:** lúc tính hình, nếu tổng thời lượng vào + ra lớn hơn độ dài clip thì tự co tỉ lệ cả hai cho vừa khít, kể cả sau khi cắt mép hay tăng tốc, mà không làm mất giá trị người dùng đặt nếu sau đó kéo dài lại.
- **Mép hình và 60 fps:** bit `SOFT` bật khi clip có keyframe, clip động hoặc nhòe. `Player::advance` báo có hình mới mỗi khung khi clip đang chạy keyframe hoặc clip động, nên ảnh tĩnh và video 30 fps vẫn chuyển động mượt 60 fps khi phát.
- **Tay nắm trên xem trước:** khung chọn vẽ theo hình đã cộng clip động; khi kéo dời/phóng/xoay thì cộng/nhân vào tư thế gốc quanh tâm hình đang thấy nên không nhảy và ghi đúng vị trí gốc.

**Đạt khi:** project không dùng tính năng mới xuất giống bản `64782de` từng bit; độ dài và hướng vệt nhòe khớp tính riêng bằng Python; hình đứng yên không đổi điểm ảnh nào; phát ba lớp 1080p60 có clip động và nhòe không bỏ khung và RAM trong giới hạn; đủ test cho tách/hoàn tác, đổi tốc độ, clip ngắn, hòa tan, lưu/mở và version 10; đã thử trên cửa sổ thật cả hai ngôn ngữ và cỡ nhỏ nhất.

## 3. Hiệu ứng

**Dùng**
- Nút **H.ứng / FX** ngay dưới khung xem trước, gắn theo từng clip hoặc lớp đè, xếp chồng tối đa **3 hiệu ứng** mỗi clip, có nút **Bỏ hết** và **Cho mọi clip**, hoàn tác được.
- 12 hiệu ứng tự viết shader chia 3 nhóm:
  - **Ánh sáng (4):** Phát sáng (Bloom), Tối viền (Vignette), Nhiễu phim (Film Grain), Sắc nét (CAS Sharpen).
  - **Quang học (4):** Mờ Gaussian (Gaussian Blur), Mờ phóng (Zoom Blur), Lệch sắc (Chromatic), Mắt cá (Fisheye).
  - **Phong cách (4):** Glitch, VHS, Rung máy (Camera Shake), Ánh chớp (Flash).
- Mỗi hiệu ứng bật lên có sẵn thanh **Độ mạnh (1–100%)** (mặc định 50%), hiện đủ danh sách hiệu ứng đang bật ngay trong bảng để chỉnh trực tiếp hoặc bấm **×** để bỏ.

**Kỹ thuật và dữ liệu**
- `View` thêm `effects: Vec<Effect>` (tối đa 3 hiệu ứng khác loại). File project lên **version 12** (version 1–11 vẫn mở được; chỉ ghi `"effects"` khi không rỗng).
- **Không dùng thì không tốn:** clip không có hiệu ứng đi đúng nhánh `draw_quads` cũ, không cấp phát render target, không đổi điểm ảnh nào.
- **Pipeline GPU (`fc_platform.h`, `platform/render.cpp`, `FC_ABI` lên 14):**
  - Thêm struct `FcEffect { kind, strength, time }` và hàm `fc_fx_apply`: vẽ quad của clip vào render target trong suốt có kích thước đúng khung hình (`w × h`), chạy lần lượt các pass hiệu ứng qua bộ render target dùng lại (ping-pong pool, cấp phát theo nhu cầu, không tạo/hủy texture mỗi khung), rồi trả texture kết quả để ghép vào khung hình chính (giữ đúng alpha, hòa tan `ADDS` và lớp đè).
  - Bloom dùng ngưỡng sáng mềm (*soft knee*) + blur tách trục H/V ở nửa độ phân giải cộng tuyến tính; Gaussian Blur dùng 2 pass tách trục H/V; Sharpen dùng thuật toán thích ứng tương phản kiểu CAS để hạn chế viền trắng. Bán kính hiệu ứng co giãn theo chiều cao khung hình nên xem trước và xuất ra cùng một hình (trừ độ phân giải).
  - Các hiệu ứng biến thiên theo thời gian (Nhiễu phim, Glitch, VHS, Rung máy, Ánh chớp) dùng thời gian timeline; `Player::advance` tự cập nhật mượt 60 fps kể cả trên ảnh tĩnh và video 30 fps.

**Đạt khi:** project không có hiệu ứng xuất giống bản trước từng bit; cả 12 hiệu ứng có kiểm chứng tự động (pixel/Python cho Bloom, Gaussian Blur, Vignette, Chromatic); phát 1080p60 với 3 hiệu ứng chồng nhau không bỏ khung trên máy phát triển và RAM < 400 MB; mở được file version 11; đã thử cửa sổ thật cả hai ngôn ngữ và cỡ nhỏ nhất.

**Không làm trong phần này:** đường hiệu ứng độc lập trên timeline (xem xét ở phần 5 bắt nhịp nhạc), hiệu ứng cho chữ (giai đoạn chữ).

## 4. Chuyển cảnh mới

**Dùng**
- Bấm nút tròn **+** giữa hai clip trên timeline để mở bảng **Chuyển cảnh**, chọn một trong **12 kiểu** (lưới 3×4):
  - Cơ bản: **Hòa tan** (*Dissolve*), **Qua đen** (*Through black*), **Chớp trắng** (*White flash*).
  - Đẩy khung kèm nhòe chuyển động: **Trượt trái**, **Trượt phải**, **Trượt lên**, **Trượt xuống**.
  - Động & quang học: **Phóng vào** (*Zoom in*), **Thu ra** (*Zoom out*), **Xoay** (*Spin*), **Xóa mờ** (*Blur dissolve*), **Glitch**.
- Giữ nguyên thanh chỉnh thời lượng (0,2–2,0 giây), nút **Xóa** và thêm nút **Cho mọi vết cắt** để áp dụng nhanh cho toàn bộ các vết cắt trên timeline (hoàn tác được trong một bước).

**Kỹ thuật và dữ liệu**
- Mở rộng `timeline::Kind` lên 12 kiểu; không cần đổi `FC_ABI` (vẫn là 14) vì mọi chuyển cảnh mới dựng trực tiếp trên nhòe chuyển động (`Quad.blur`) và shader hiệu ứng (`fc_fx_apply`) đã có ở phần 2 và 3.
- **Giữ nguyên 100% đường cũ:** `Dissolve` và `Black` giữ nguyên mã vẽ và trộn tiếng, không đổi điểm ảnh nào.
- **Âm thanh và chồng hình:** `Black` và `Flash` cắt ở giữa (âm thanh nhỏ/to tuyến tính nửa thời lượng mỗi bên); 10 kiểu còn lại chồng hai clip trên hai luồng `runs[0..2]` suốt `[t - half, t + half]` với âm thanh hòa theo cung phần tư đường tròn (giữ độ to ổn định).
- **Chuyển động mượt:** các kiểu trượt, phóng, xoay dùng đường cong bậc ba (*cubic ease-in-out*) và tính vận tốc tức thời để tạo nhòe chuyển động thật hoặc *Zoom Blur* / *Gaussian Blur* / *Glitch* đạt đỉnh đúng giữa vết cắt (`p = 0,5`).
- File project lên **version 13** (version 1–12 vẫn mở được; `"dissolve"` và `"black"` giữ nguyên tên chuỗi cũ).

**Đạt khi:** `join_dissolve.mp4`, `join_black.mp4` và các project không dùng chuyển cảnh mới xuất giống bản `64782de` từng bit; cả 12 kiểu chuyển cảnh chạy đúng, có kiểm chứng Python cho chuyển cảnh trượt (vị trí ranh giới hai clip di chuyển đúng theo đường cong) và chớp trắng; phát qua 10 chuyển cảnh mới không bỏ khung; mở được file version 12; đã thử trên cửa sổ thật cả hai ngôn ngữ và cỡ nhỏ nhất.

## 5. Bắt nhịp nhạc

**Dùng**
- Khi chọn một đoạn nhạc trên timeline, bấm nút **Bắt nhịp / Beats** cạnh nút **Nhỏ dần / Fade out** để hiện các vạch nhịp màu nhấn dọc theo sóng âm (hoàn tác được).
- Đầu phát, mép cắt clip, lớp đè, chữ và keyframe tự **hít vào các mốc nhịp** đang hiện khi kéo gần, giúp cắt ghép và đặt chuyển cảnh đúng phách nhạc.

**Kỹ thuật và dữ liệu**
- Module thuần Rust [beats.rs](file:///D:/Desktop/rattle-edit/app/beats.rs) (không thêm crate):
  - Phân tích ngay trong luồng nền `Loader::wave` khi giải mã PCM 48 kHz (không đọc lại file lần hai): tách hai dải năng lượng (trầm/trống kick qua lọc thông thấp 1 cực ~180 Hz và dải cao) theo bước 10 ms (100 Hz), tính hàm khởi phát (*onset flux*) nén log và trừ nền cục bộ.
  - Ước lượng nhịp độ trong khoảng 60–180 BPM bằng tự tương quan (*autocorrelation*) có trọng số ưu tiên vùng 120 BPM, rồi dò chuỗi nhịp tối ưu bằng quy hoạch động (kiểu Ellis) và tinh chỉnh mỗi mốc về đỉnh khởi phát gần nhất trong ±30 ms.
  - Mốc nhịp lưu theo thời gian của file gốc (tính bằng `TICKS`), nên khi dời hoặc cắt mép đoạn nhạc, vạch nhịp luôn bám đúng tiếng trống trong sóng âm.
- `Sound` thêm cờ `beats: bool` (mặc định `false` — không bật thì không vẽ và không hít). File project lên **version 14** (version 1–13 vẫn mở được; chỉ ghi `"beats": true` khi bật). Không ảnh hưởng dữ liệu xuất video/tiếng.

**Đạt khi:** nhận đúng nhịp trên tín hiệu nhịp chuẩn (90, 120, 140 BPM) với sai số ≤ 20 ms và trên file `media/ticks.mp3`; tín hiệu im lặng không sinh nhịp giả; lưu/mở version 14 và mở version 13 đúng; toàn bộ bộ test đạt; đã thử trên cửa sổ thật cả hai ngôn ngữ và cỡ nhỏ nhất.
