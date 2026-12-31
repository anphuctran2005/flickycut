# Giai đoạn 9 — Thiết kế & Kế hoạch Thực thi (Pro Video, Export Pro & Tối ưu GPU)

**Ngày:** 2026-12-31  
**Trạng thái:** Bản thiết kế sẵn sàng triển khai (Design Spec — Implementation Ready)  
**Cơ sở mã nguồn:** `.flicky` `v17`, `FC_ABI = 18`, CI run `41a5926` (`windows-latest`, pass `1m47s`)

---

## 1. Mục tiêu, Phi mục tiêu & Ràng buộc

### 1.1 Mục tiêu (Goals)
Hoàn thiện bộ công cụ dành cho **dân chuyên** theo lộ trình `docs/roadmap.md` mà vẫn giữ vững triết lý siêu nhẹ, không phụ thuộc thư viện ngoài của FlickyCut:
1. **Track A — Export Pro:** Hỗ trợ xuất **4K**, **HEVC/H.265** (tự dò & fallback H.264), tốc độ khung hình **24/25/50 fps** (cạnh 30/60), **chỉnh bitrate/chất lượng**, **xuất chỉ âm thanh** (`M4A`/`WAV`/`MP3`), hiển thị **ETA/thời gian đã chạy** và nút **Mở thư mục**.
2. **Track B — Tối ưu GPU/iGPU Pipeline:** Loại bỏ chi phí biên dịch shader lúc chạy, tăng tốc Gaussian Blur, giảm tải FX trên màn hình 4K/HiDPI, tái sử dụng staging texture & RTV, tách luồng xuất video, và bổ sung fallback WARP / non-`VIDEO_SUPPORT` / HW→SW decode để chạy ổn định trên laptop yếu và máy ảo.
3. **Track C — Pro Compositing & Color:** **Blend modes**, **Masks** (keyframeable), **Chroma Key**, **Adjustment Layer**, **`.cube` 3D LUT**, **Curves / HSL / Color Wheels**, và **Speed Ramp** theo đường cong Bézier tích hợp `app/stretch.rs`.
4. **Ranh giới đa nền tảng (Cross-Platform Core):** Tách sạch logic Rust thuần (0 crate ngoài) để dùng chung trực tiếp với bản Android (`docs/superpowers/specs/2026-12-31-android-design.md`).

### 1.2 Phi mục tiêu (Non-Goals)
- Không thêm tính năng Giai đoạn 10 (khử ồn AI, chống rung, tách nền AI, clip ghép, nhiều máy quay).
- Không thêm crate Rust bên ngoài (`Cargo.toml` giữ nguyên 0 dependency), không dùng FFmpeg hay DLL bên thứ ba.
- Không thay đổi định dạng mặc định hay kết quả pixel của project `v1..=17` (bắt buộc giữ nguyên MD5 baseline).
- Không dùng kho cloud/tài khoản hay render server.

### 1.3 Ràng buộc cứng (Hard Constraints)
| Hạng mục | Ngân sách | Hiện trạng (cuối Giai đoạn 8) | Ghi chú cho Giai đoạn 9 |
|---|---|---|---|
| Phụ thuộc Rust | `0` external crates | `0` (`edition = "2024"`, `lto = true`, `panic = "abort"`) | Parser `.cube`, toán Bézier Speed Ramp, WAV writer đều viết thuần Rust |
| Dung lượng app (giải nén) | `< 20 MB` | **`1,78 MB`** (`flickycut.exe` + `fc_platform.dll`) | Shader precompiled `.cso` tăng thêm `< 40 KB` |
| Thời gian mở app (khung đầu) | `< 1,0 s` | **`279–294 ms`** | Precompile HLSL dự kiến giảm thêm ~30–120 ms (bỏ `LoadLibraryExW(d3dcompiler_47.dll)`) |
| RAM (1 video 1080p60) | `<= 150 MB` | Đạt | Không cấp phát 3D LUT / buffer phụ nếu project không dùng |
| RAM (3 lớp hình 1080p) | `<= 400 MB` | `137–168 MB` | Giữ `FX_POOL = 12`, downsample blur giúp giảm VRAM |
| Tương thích ngược | `.flicky v1..=17` | 100% pass MD5 `64782de` | Mọi trường mới ở `v18` đều optional với giá trị mặc định |
| CI kiểm chứng | `windows-latest` xanh | Run `41a5926` pass `1m47s` | Giữ thời gian CI `< 3m` |

> **Nguyên tắc "không dùng thì không tốn":** Nếu một clip không bật Blend Mode ≠ Normal, Mask, Chroma Key, LUT, Color Grading nâng cao, hoặc Speed Ramp thì đường vẽ và trộn âm đi qua **nhánh nhanh hiện tại** — không tạo thêm render target, không cấp phát `ID3D11Texture3D`, không chạy pass shader phụ.

---

## 2. Track A — Export Pro

### 2.1 Ma trận độ phân giải, FPS & Bitrate
`Aspect` trong `app/project.rs` hiện có `size(hd: bool)` cho `720p` và `1080p`. Giai đoạn 9 mở rộng thành enum `Resolution { Sd720, Hd1080, Uhd4k }`:

| Aspect | `Sd720` | `Hd1080` | `Uhd4k` (mới — mọi cạnh chẵn cho H.264/HEVC) |
|---|---|---|---|
| `Wide` (`16:9`) | `1280 × 720` | `1920 × 1080` | `3840 × 2160` |
| `Tall` (`9:16`) | `720 × 1280` | `1080 × 1920` | `2160 × 3840` |
| `Square` (`1:1`) | `720 × 720` | `1080 × 1080` | `2160 × 2160` |
| `Portrait` (`4:5`) | `720 × 900` | `1080 × 1350` | `2160 × 2700` |

- **FPS hỗ trợ:** `24`, `25`, `30`, `50`, `60`. Hằng số `TICKS = 705_600_000` trong `app/timeline.rs` đã chia hết cho cả 24, 25, 30, 50, 60 (và dạng `1000/1001`), nên không cần đổi hệ thời gian nội bộ.
- **Bitrate mặc định (Mbps):**
  - `720p`: 6 Mbps (≤30 fps), 9 Mbps (>30 fps) — giữ nguyên hành vi cũ.
  - `1080p`: 12 Mbps (≤30 fps), 18 Mbps (>30 fps) — giữ nguyên hành vi cũ.
  - `4K` (H.264): **40 Mbps** (24/25/30 fps), **60 Mbps** (50/60 fps).
  - `4K` (HEVC): **35 Mbps** (24/25/30 fps), **50 Mbps** (50/60 fps).
  - **Slider chất lượng / bitrate tùy chỉnh:** dải `2..=120 Mbps` (preset nhanh: *Tiết kiệm*, *Cân bằng*, *Cao*), kèm ước lượng dung lượng `estimated_bytes ≈ (video_bps + audio_bps) * dur_sec / 8`.

### 2.2 Phát hiện & Fallback HEVC (H.265)
Windows không phải máy nào cũng cài sẵn HEVC Video Extensions (nhất là máy ảo CI hoặc Windows sạch).
- Bổ sung `fc_export_caps(uint32_t* caps)` trong `platform/fc_platform.h` (`FC_CAP_HEVC_HW = 1`, `FC_CAP_HEVC_SW = 2`, `FC_CAP_MP3_ENC = 4`) dùng `MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, ...)` với `MFVideoFormat_HEVC` (`MFVideoFormat_H265` GUID).
- Khi người dùng chọn `Codec::Hevc`:
  - Nếu có HEVC HW → dùng `eAVEncH265VProfile_Main_420_8` + `MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS`.
  - Nếu chỉ có HEVC SW → dùng SW MFT (hiển thị nhãn `"HEVC (CPU)"`).
  - Nếu không có cả hai → **vô hiệu hóa / hiển thị thông báo** trong dialog Xuất và **tự fallback sang H.264** khi gọi CLI `--export` (kèm cờ cảnh báo trong `Progress`).

### 2.3 Chỉ xuất âm thanh (Audio-only Export)
Hỗ trợ 3 định dạng qua `AudioFormat { M4a, Wav, Mp3 }`:
- **WAV (`pcm_s16le`, 48 kHz, stereo):** Ghi **thuần Rust** trong `app/export.rs` (44-byte RIFF header + clamp f32 → i16), **không** mở D3D11/MF, chạy cực nhanh và tái sử dụng thẳng trên Android.
- **M4A (AAC, 192 kbps, 48 kHz, stereo):** Tái sử dụng `IMFSinkWriter` trong `platform/export.cpp` với `MFTranscodeContainerType_MPEG4` và **chỉ add audio stream** (`keys = 0`, `w = 0, h = 0` hoặc cờ `FC_EXPORT_AUDIO_ONLY`).
- **MP3 (192 kbps, 48 kHz, stereo):** Dùng Windows built-in MP3 Encoder MFT (`MFAudioFormat_MP3` + `MFTranscodeContainerType_MP3`) nếu `fc_export_caps` báo `FC_CAP_MP3_ENC`; nếu máy không hỗ trợ thì tự fallback gợi ý `M4A`.
- Khi xuất chỉ âm thanh: **bỏ qua toàn bộ** `Source` video decoder, `plan.draw(...)`, và `fc_export_video(...)` — chỉ chạy `Mixer::fill`.

### 2.4 Thay đổi cụ thể trong mã nguồn
#### `app/export.rs`
```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum VideoCodec { H264, Hevc }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AudioFormat { M4a, Wav, Mp3 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ExportMode { Video(VideoCodec), AudioOnly(AudioFormat) }

#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub w: u32,
    pub h: u32,
    pub fps: u32,
    /// Bitrate tùy chỉnh (bps). `0` = tự chọn theo độ phân giải/fps/codec.
    pub bitrate: u32,
    pub mode: ExportMode,
}
impl Size {
    pub fn effective_bitrate(&self) -> u32 { /* bảng mặc định mục 2.1 */ }
    pub fn audio_bitrate(&self) -> u32 { /* 192_000 cho AAC/MP3, 1_536_000 cho WAV */ }
    pub fn estimated_bytes(&self, dur_100ns: i64) -> u64 { /* ... */ }
}
```
- Mở rộng `Progress` thêm `started: Instant`, `elapsed_ms: u64`, `eta_ms: Option<u64>` (tính bằng trung bình trượt EMA 12 frame gần nhất để số ETA không nhảy loạn), `codec_fallback: bool`, và `out_path: String`.
- Trong UI hoàn tất xuất (`app/editor.rs`): hiển thị thời gian đã chạy (`MM:SS`), **ETA** khi đang chạy, và nút **Mở thư mục** gọi `platform::reveal_file(&path)` (Windows: `explorer.exe /select,"<path>"` — xem `FC_ABI = 19`).
- Giữ nguyên cơ chế ghi file tạm `<path>.part` rồi `rename` nguyên tử để không bao giờ để lại file hỏng khi hủy hoặc lỗi.

#### `platform/export.cpp`
- Thêm struct `FcExportSpec` (Mục 5.2) để truyền `codec` (`0=H264, 1=HEVC`), `audio_only` (`0=MP4 video+audio, 1=M4A, 2=MP3`), `bitrate`, `audio_bitrate`, `fps`, `w`, `h`.
- Giữ nguyên `fc_export_begin(...)` cũ (chuyển tiếp sang `export_begin_ex(...)` với `codec=H264`) để không phá các test FFI hiện có.
- `video_type`: chọn `MFVideoFormat_HEVC` + `eAVEncH265VProfile_Main_420_8` khi `codec == 1`. Với 4K, đặt `MF_MT_MPEG2_LEVEL = eAVEncH264VLevel5_1` (H.264) hoặc tự để encoder chọn level cho HEVC.

---

## 3. Track B — Tối ưu GPU / iGPU Pipeline

Mọi tối ưu dưới đây bám sát mã thực tế đã đọc trong `platform/render.cpp`, `platform/export.cpp`, `platform/media.cpp` và `app/sequence.rs`.

### 3.1 Precompile HLSL lúc build (`vs_5_0` / `ps_5_0`)
- **Hiện trạng:** `make_shaders()` trong `platform/render.cpp` gọi `LoadLibraryExW(L"d3dcompiler_47.dll")`, biên dịch chuỗi `SHADER` và `FX_SHADER` lúc khởi động, rồi `FreeLibrary(lib)`.
- **Thiết kế mới:**
  - Tách shader ra file riêng `platform/shaders/quad.hlsl` và `platform/shaders/fx.hlsl` (kèm `quad_pro.hlsl` cho nhánh compositing nâng cao).
  - Trong `tools/build.ps1`, chạy `fxc.exe` (có sẵn trong Windows SDK) biên dịch sẵn với `/O3 /T vs_5_0` và `/T ps_5_0` thành header mảng byte `out/obj/shaders_gen.h` (`const uint8_t g_vs_bc[] = {...};`).
  - Trong `render.cpp`: gọi thẳng `g_dev->CreateVertexShader(g_vs_bc, sizeof g_vs_bc, ...)`. Bỏ hoàn toàn `LoadLibraryExW(d3dcompiler_47.dll)` lúc runtime (chỉ giữ macro fallback nếu build dev không có `fxc.exe`).
  - **Lợi ích:** Giảm ~30–120 ms thời gian khởi động khung đầu, không còn phụ thuộc `d3dcompiler_47.dll` trên máy đích, lỗi cú pháp HLSL bị bắt ngay lúc build CI.

### 3.2 Downsample Gaussian Blur (`kind = 5`) xuống 1/2 – 1/4 độ phân giải
- **Hiện trạng:** Trong `fc_fx_apply` (`platform/render.cpp:580-584`), Bloom (`kind = 1`) đã downsample xuống `w/2 × h/2`, nhưng Gaussian Blur (`kind = 5`) vẫn chạy **13-tap × 2 pass ở full resolution** `w × h`! Trên 4K đây là ~215 triệu lượt sample texture mỗi frame.
- **Thiết kế mới:**
  - Khi `e.strength <= 0.6f`: downsample nguồn về `hw = max(1, w/2)`, `hh = max(1, h/2)`, chạy pass ngang + pass dọc ở `hw × hh`, rồi blit phóng lên `w × h` với `g_samp` (bilinear).
  - Khi `e.strength > 0.6f`: downsample thêm 1 bước về `qw = max(1, w/4)`, `qh = max(1, h/4)` — ảnh mờ mịn hơn **và** băng thông VRAM giảm tới **16×** mà mắt người không phân biệt được khác biệt ở độ mờ cao.
  - **Lưu ý regression:** Chỉ ảnh hưởng clip có `FxKind::Blur` hoặc chuyển cảnh `Kind::Blur`; 4 project baseline (`plain_wide`, `layers`, `keys`, `join_dissolve`) không dùng `kind = 5` nên MD5 giữ nguyên tuyệt đối.

### 3.3 Giới hạn độ phân giải FX khi xem trước (4K / HiDPI)
- **Hiện trạng:** `Plan::placed_fx` (`app/sequence.rs:100-110`) truyền thẳng `(w.round(), h.round())` của khung xem trước vào `fc_fx_apply`. Trên màn hình 4K DPI 150–200%, khung xem trước dễ đạt `> 2000 px`, tốn VRAM và giật khung hình trên iGPU.
- **Thiết kế mới:**
  - Thêm tham số `fx_cap: u32` (trong `Plan` hoặc `placed_fx_capped(..., fx_cap: u32)`):
    - **Preview:** `fx_cap = 1280` (hoặc `1920` nếu adapter là GPU rời / đang pause để xem chi tiết). Nếu `max(w, h) > fx_cap`, thu tỉ lệ `rt_w, rt_h` giữ nguyên aspect ratio trước khi gọi `fc_fx_apply`, rồi quad trả về vẫn vẽ đúng `(x, y, w, h)`.
    - **Export:** `fx_cap = 0` (không giới hạn — luôn render đủ `3840×2160` cho 4K).

### 3.4 Tái sử dụng Staging Texture trong `fc_texture_read`
- **Hiện trạng:** `fc_texture_read` (`platform/render.cpp:656-673`) gọi `g_dev->CreateTexture2D` (với `D3D11_USAGE_STAGING`) rồi hủy sau **mỗi lần đọc**.
- **Thiết kế mới:**
  - Giữ cache toàn cục `static Com<ID3D11Texture2D> g_stage; static uint32_t g_stage_w, g_stage_h;` (bảo vệ bằng `GpuLock`, dọn trong `render_destroy()`).
  - Chỉ tạo lại khi `d.Width != g_stage_w || d.Height != g_stage_h`.

### 3.5 Cache `ID3D11RenderTargetView` trong `fc_export_video`
- **Hiện trạng:** `fc_export_video` (`platform/export.cpp:137-147`) gọi `gpu()->CreateRenderTargetView(t.p, &v, r.put())` trên **mỗi frame xuất**.
- **Thiết kế mới:**
  - Trong `export.cpp`, lưu bảng cache nhỏ `struct RtvCache { ID3D11Texture2D* tex; UINT sub; Com<ID3D11RenderTargetView> rtv; };` kích thước 16 phần tử (vì `g_pool` có tối đa 8 sample, `tex` được giữ sống bởi allocator cho tới `fc_export_abort()`).
  - Tra theo `(t.p, sub)` trước khi tạo mới; xóa sạch cache trong `fc_export_abort()`.

### 3.6 Pipeline xuất video đa luồng (Decode/Draw ↔ `WriteSample`)
- **Hiện trạng:** Trong `app/export.rs:98-131`, một luồng duy nhất thực hiện tuần tự: `sources.next()` → `all.draw()` → `fc_export_video()` (gồm cả `draw_quads` lẫn `g_writer->WriteSample` đồng bộ). Khi `WriteSample` chờ encoder phần cứng hoặc muxer, GPU và decoder phải đứng đợi.
- **Thiết kế mới:**
  - Chia `fc_export_video` thành 2 pha hoặc tách luồng worker `write_thread` bên trong `platform/export.cpp` (hoặc trên Rust qua `std::sync::mpsc::sync_channel(4)`):
    - **Luồng Producer (App Export):** giải mã + `draw_quads` vào sample lấy từ `g_pool` (được giới hạn bởi `InitializeSampleAllocatorEx(2, 8)` nên không phình RAM) → đẩy `(IMFSample*, time, duration)` vào ring buffer kích thước 4.
    - **Luồng Consumer (Encoder Writer):** lấy sample theo đúng thứ tự FIFO → gọi `g_writer->WriteSample(g_video, s.p)`. Audio sample vẫn giữ interleaving đơn giản từ luồng Producer hoặc chung queue theo timestamp `time`.
  - Lỗi từ Consumer được ghi nguyên tử vào `g_async_hr` và trả về ở lần gọi kế tiếp hoặc `fc_export_finish()`.
  - Dự kiến tăng thông lượng xuất 1080p60/4K từ **25–45%** trên máy có iGPU + CPU đa nhân.

### 3.7 Fallback D3D11 WARP, non-`VIDEO_SUPPORT` & HW→SW Decode Retry
- **`platform/render.cpp:400-402` (`render_create`):**
  1. Thử `g_adapter` + `D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT`.
  2. Nếu thất bại (driver cũ / VM không có D3D11 Video API) → thử lại **bỏ cờ `D3D11_CREATE_DEVICE_VIDEO_SUPPORT`** và đặt cờ `g_video_d3d = false` (tự chuyển `media.cpp` sang decode phần mềm).
  3. Nếu vẫn thất bại → thử `D3D_DRIVER_TYPE_WARP` (rasterizer phần mềm của Windows) với `D3D11_CREATE_DEVICE_BGRA_SUPPORT`, đặt cờ `g_warp = true`.
- **`platform/media.cpp:113-137` (`open`):**
  - Khi mở video với `want == 1` (HW DXVA): nếu `SetCurrentMediaType(NV12)` hoặc `ReadSample` khung đầu tiên trả về lỗi phần cứng (`MF_E_TRANSFORM_TYPE_NOT_SET`, `E_FAIL`, `DXGI_ERROR_DEVICE_REMOVED`...) → tự động đóng `IMFSourceReader` HW và **retry một lần bằng chế độ SW** (`MF_SOURCE_READER_D3D_MANAGER` không set, `few_threads()` giới hạn 4 luồng).

---

## 4. Track C — Pro Compositing & Color

### 4.1 Kiến trúc "Fast Path / Pro Path"
Thay vì phình to `FcQuad` cho hàng nghìn quad UI (nút, chữ, sóng âm), FlickyCut tách 2 đường:
- **Fast Path (`fc_frame_draw`):** giữ nguyên `FcQuad` gọn nhẹ cho UI, video bình thường, text, sticker.
- **Pro Compositing Pass (`fc_comp_apply`):** chỉ kích hoạt khi một clip/layer có **ít nhất một** tính năng sau: Blend Mode ≠ `Normal`, Mask, Chroma Key, LUT `.cube`, hoặc Color Grading nâng cao (Curves/HSL/Wheels). Kết quả trả về là một texture RGBA premultiplied nằm trong `FX_POOL`, vẽ lên frame như `Quad kind = 5`.

### 4.2 Blend Modes
6 chế độ chuẩn: `Normal` (0), `Multiply` (1), `Screen` (2), `Overlay` (3), `Add` (4), `SoftLight` (5).
- Hỗ trợ trên cả **Layer** và **Adjustment Layer**.
- Vì D3D11 fixed-function blend state không biểu diễn được `Overlay` hay `SoftLight`, khi có layer dùng Blend Mode ≠ `Normal` (và ≠ `Add` vốn đã có cờ `ADDS = 8`), `sequence.rs` composite nền hiện tại + layer qua shader `comp_blend_ps` (ping-pong trong `FX_POOL`).
- Công thức chuẩn (tính trên màu straight RGB sau khi un-premultiply):
  - `Multiply`: `b * s`
  - `Screen`: `1 - (1 - b) * (1 - s)`
  - `Overlay`: `b < 0.5 ? 2*b*s : 1 - 2*(1-b)*(1-s)`
  - `Add`: `saturate(b + s)`
  - `SoftLight` (W3C): `(s <= 0.5) ? b - (1 - 2*s)*b*(1 - b) : b + (2*s - 1)*(D(b) - b)`

### 4.3 Masks (Mặt nạ — Keyframeable)
```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MaskKind { Linear, Rect, Circle }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mask {
    pub kind: MaskKind,
    /// Tâm (0..=WHOLE = 0..10000), kích thước nửa (rx, ry), góc (độ -180..180), feather (0..100).
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub angle: i32,
    pub feather: i32,
    pub invert: bool,
}
```
- Tính bằng SDF trực tiếp trong pixel shader (cạnh mịn tuyệt đối ở mọi độ phân giải 720p/1080p/4K):
  - `Linear`: `d = dot(p - c, normal)` → `smoothstep(-f, f, d)`
  - `Rect`: box SDF có bo góc tùy chọn → `smoothstep(f, -f, sdBox(p, b))`
  - `Circle` (ellipse): `length(p / b) - 1.0` → `smoothstep(f, -f, d)`
- `invert`: `alpha = invert ? 1.0 - alpha : alpha`.
- **Keyframeable:** mở rộng `PROPS` trong `app/motion.rs` thêm 6 thuộc tính (`mask_x`, `mask_y`, `mask_w`, `mask_h`, `mask_angle`, `mask_feather`) với nội suy dùng chung hệ `Ease` (Straight / Curve / Hold / Spring / Bounce) sẵn có.

### 4.4 Chroma Key (Phông xanh)
```rust
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ChromaKey {
    /// Màu cần tách 0xRRGGBB (mặc định xanh lá 0x00FF00).
    pub color: u32,
    /// Độ nhạy tương đồng màu (1..=100).
    pub similarity: u8,
    /// Độ mịn biên (0..=100).
    pub smoothness: u8,
    /// Khử ám màu nền quanh viền (0..=100).
    pub spill: u8,
}
```
- Chạy trong không gian **YCbCr** (BT.709) để tách sắc độ khỏi độ sáng, ít nhiễu hơn RGB:
  - Tính khoảng cách sắc độ `dist = length(px.cbcr - key.cbcr)`.
  - `alpha = smoothstep(sim, sim + smooth, dist)`.
  - **Spill suppression:** kéo thành phần màu trùng `key.cbcr` về độ xám (luma) theo hệ số `spill * (1.0 - smoothstep(sim, sim + smooth * 2.0, dist))`.
- Có nút hút màu (eyedropper) lấy trực tiếp pixel từ preview qua `fc_texture_read` (đã tối ưu caching staging texture ở Mục 3.4).

### 4.5 Adjustment Layer (Lớp chỉnh màu toàn cục)
- Biểu diễn bằng `AdjustmentLayer` trên timeline (`id`, `start`, `len`, `lane`, `blend`, `opacity`, `mask`, `look`, `grade`, `lut`, `effects`).
- Khi `Plan::draw` duyệt tới vị trí của `AdjustmentLayer` ở thời điểm `t`:
  1. Nếu có ít nhất 1 `AdjustmentLayer` hoạt động tại `t`, render các quad **nằm bên dưới** nó vào texture tạm `bg` trong `FX_POOL`.
  2. Áp `look` + `grade` + `lut` + `effects` của `AdjustmentLayer` lên `bg` → `adj`.
  3. Trộn `adj` trở lại khung theo `opacity`, `blend`, và `mask` của `AdjustmentLayer`.
- **Chi phí = 0** nếu project không chứa `AdjustmentLayer`.

### 4.6 `.cube` 3D LUT Parser thuần Rust + D3D11 3D Texture
- Module mới **`app/lut.rs`** (pure Rust, 0 dependency, dùng chung 100% với Android):
  - Hỗ trợ chuẩn Adobe/Resolve `.cube` 3D LUT (`TITLE`, `LUT_3D_SIZE N` với `2 <= N <= 65`, `DOMAIN_MIN`/`DOMAIN_MAX`, bỏ qua comment `#` và dòng trống).
  - Tự chuyển đổi sang bảng `Vec<u8>` RGBA8 (`N * N * N * 4`, alpha = 255) để cấp phát nhẹ và hỗ trợ mọi GPU/iGPU kể cả OpenGL ES 3.0 trên Android.
  - Validate nghiêm ngặt: từ chối file quá lớn (`> 4 MB`), `N > 65`, hoặc thiếu dòng dữ liệu.
- Phía platform (`FC_ABI = 19`):
  - `fc_lut3d_create(const uint8_t* rgba, uint32_t size, uint64_t* out)` → tạo `ID3D11Texture3D` (`DXGI_FORMAT_R8G8B8A8_UNORM`, `D3D11_USAGE_IMMUTABLE`, `BIND_SHADER_RESOURCE`) + `SRV` trong bảng slot riêng (`LUT_SLOTS = 32`).
  - Trong shader: lấy mẫu trilinear với công thức bù nửa texel `float3 uvw = rgb * ((size - 1.0) / size) + (0.5 / size);` rồi `lerp(rgb, lut.SampleLevel(s, uvw, 0).rgb, lut_strength)`.
- Cache theo `(path, mtime)` ở tầng Rust để không parse lại mỗi frame.

### 4.7 Curves, HSL & Color Wheels
```rust
#[derive(Clone, PartialEq, Debug)]
pub struct Grade {
    /// Master, R, G, B curves — tối đa 8 điểm kiểm soát mỗi kênh, lưu dạng (x, y) trong 0..=1000.
    pub curves: [Vec<(u16, u16)>; 4],
    /// 8 dải màu HSL (Red, Orange, Yellow, Green, Aqua, Blue, Purple, Magenta): [hue, sat, lum] trong -100..=100.
    pub hsl: [[i8; 3]; 8],
    /// Bánh xe màu Lift (shadows), Gamma (midtones), Gain (highlights): [r, g, b, luma] trong -100..=100.
    pub wheels: [[i8; 4]; 3],
}
```
- **Curves:** Nội suy monotone cubic Hermite (tránh overshoot) trên CPU thuần Rust → nướng thành **1D LUT texture `256 × 4`** (`R, G, B, Master`) **chỉ khi người dùng kéo điểm**. Shader chỉ cần 4 lượt lookup `1D` siêu nhanh!
- **Color Wheels (Lift/Gamma/Gain):** Áp dụng trực tiếp qua 3 vector `uniform float4` trong constant buffer:
  - Lift (bù tối): `c = c + lift * (1.0 - c)`
  - Gamma (midtone): `c = pow(max(c, 0), exp2(-gamma))`
  - Gain (sáng): `c = c * (1.0 + gain)`
- **HSL 8 dải:** Chuyển `RGB ↔ HSL`, cộng trọng số hình nón mượt giữa các tâm hue (`0°, 30°, 60°, 120°, 180°, 210°, 270°, 330°`), chuyển về `RGB`.

### 4.8 Speed Ramp (Tốc độ đường cong Bézier + `app/stretch.rs`)
- **Dữ liệu (`SpeedRamp`):** Danh sách 2..=8 điểm điều khiển `(u, speed)` trên miền chuẩn hóa `u ∈ [0..=10000]` của `source span`, `speed ∈ [25..=400]` (đơn vị `%`), cùng cờ `ease` (`Linear` hoặc cubic Bézier smooth).
- **Ánh xạ thời gian (`app/ramp.rs` hoặc mở rộng `app/motion.rs`):**
  - Tích phân số (bảng 128 mẫu tích lũy, cache trên `Segment`) để tính hàm **song ánh (monotonic)** `timeline_offset ↔ file_offset` chính xác tuyệt đối, bảo toàn độ dài nguồn (`clip.span()`) và hỗ trợ seek O(log N) bằng `partition_point`.
  - Khi `speed_ramp` là `None`, `Segment::in_file` và `Segment::on_timeline` giữ nguyên công thức tuyến tính hiện tại.
- **Tích hợp âm thanh với `app/stretch.rs`:**
  - Mở rộng `Stretch` thêm `set_speed(&mut self, speed: i64)` (cập nhật `self.speed` và `self.half` mà **không** xóa `self.tail` hay gọi `from.seek()`), giúp chuyển tốc độ mượt giữa các grain `10–20 ms` không bị tiếng *click/pop*.
  - Hoặc thêm `piece_at(&mut self, from, target_sample, speed)` để `Mixer` cấp `target_sample` trực tiếp từ bảng tích phân của `SpeedRamp`, giữ hình và tiếng đồng bộ `< 10 ms`.

---

## 5. Thay đổi Định dạng Dữ liệu & ABI

### 5.1 Schema `.flicky` v18 (Tương thích ngược `v1..=17`)
- `"version": 18` khi ghi file mới. `Project::read` chấp nhận `1..=18`.
- **Tất cả trường mới đều optional** và **bỏ qua không ghi** nếu đang ở giá trị mặc định (để file nhỏ gọn và giống hệt `v17` khi không dùng tính năng Pro):
  - Trên `Clip` (cả `clips[]` và `layers[]`):
    - `"blend": "multiply" | "screen" | "overlay" | "add" | "soft_light"` (mặc định `"normal"`, không ghi)
    - `"mask": {"kind": "linear|rect|circle", "x": 5000, "y": 5000, "w": 3000, "h": 3000, "angle": 0, "feather": 10, "invert": false}`
    - `"chroma": {"color": 65280, "sim": 35, "smooth": 15, "spill": 50}`
    - `"lut": {"path": "...", "relative": "...", "strength": 100}`
    - `"grade": {"curves": [...], "hsl": [...], "wheels": [...]}`
    - `"speed_ramp": [{"u": 0, "s": 100}, {"u": 5000, "s": 300}, {"u": 10000, "s": 100}]`
  - Trên `keys[]`: bổ sung tên thuộc tính mới `"mask_x"`, `"mask_y"`, `"mask_w"`, `"mask_h"`, `"mask_angle"`, `"mask_feather"` (`PROPS` tăng từ `9` → `15`, vẫn giữ nguyên thứ tự 9 thuộc tính cũ).
  - Mảng gốc mới: `"adjustments": [...]` (chứa `id`, `start`, `length`, `lane`, `opacity`, `blend`, `mask`, `look`, `grade`, `lut`, `effects`).
  - Trong `Project::read`: nếu `version <= 17`, mọi trường mới mặc định là `None` / `Blend::Normal` / `adjustments = []`.

### 5.2 Thay đổi `FC_ABI = 19` (`platform/fc_platform.h`)
Giữ nguyên 100% chữ ký các hàm ABI 18 để dễ kiểm chứng; nâng `FC_ABI` lên `19` và bổ sung:

```c
// --- Export Pro ---
enum { FC_CODEC_H264 = 0, FC_CODEC_HEVC = 1 };
enum { FC_EXPORT_MP4 = 0, FC_EXPORT_M4A = 1, FC_EXPORT_WAV = 2, FC_EXPORT_MP3 = 3 };
enum { FC_CAP_HEVC_HW = 1, FC_CAP_HEVC_SW = 2, FC_CAP_MP3_ENC = 4 };
struct FcExportSpec {
    uint32_t w, h, fps, bitrate;
    uint32_t codec;         // FC_CODEC_*
    uint32_t format;        // FC_EXPORT_*
    uint32_t audio_bitrate; // bps (0 = default 192_000)
    uint32_t keys;          // 0 = normal export, >0 = light proxy GOP
};
FC_API int32_t fc_export_caps(uint32_t* caps);
FC_API int32_t fc_export_begin_ex(const char* path, size_t len, const FcExportSpec* spec, uint32_t* hardware);
FC_API int32_t fc_reveal_file(const char* path, size_t len); // mở Explorer /select

// --- GPU Optimization / Telemetry ---
enum { FC_HW_FULL = 0, FC_HW_NO_VIDEO = 1, FC_HW_WARP = 2 };
FC_API uint32_t fc_gpu_mode();

// --- Pro Compositing & Color ---
struct FcCompParams {
    uint32_t blend;         // 0=normal, 1=multiply, 2=screen, 3=overlay, 4=add, 5=soft_light
    float opacity;          // 0..1
    // Mask (kind: 0=none, 1=linear, 2=rect, 3=circle)
    uint32_t mask_kind; uint32_t mask_invert;
    float mask_x, mask_y, mask_w, mask_h, mask_angle, mask_feather;
    // Chroma key (enabled: 0/1)
    uint32_t chroma_on; uint32_t chroma_color;
    float chroma_sim, chroma_smooth, chroma_spill;
    // LUT 3D (handle from fc_lut3d_create, 0 = none)
    uint64_t lut_tex; float lut_strength;
    // Curves 1D (256x4 BGRA texture, 0 = none)
    uint64_t curve_tex;
    // Color wheels (lift, gamma, gain: rgba = r,g,b,luma in -1..1)
    float wheels[12];
    // 8-band HSL (each band: hue, sat, lum in -1..1)
    float hsl[24];
};
FC_API int32_t fc_lut3d_create(const uint8_t* rgba, uint32_t size, uint64_t* tex);
FC_API int32_t fc_lut3d_free(uint64_t tex);
FC_API int32_t fc_comp_apply(uint64_t base_tex, uint64_t fg_tex, uint32_t w, uint32_t h, const FcCompParams* p, uint64_t* out_tex);
```

### 5.3 Ranh giới Core đa nền tảng (Dùng chung Windows ↔ Android)
Để bản Android (`android-architect`) tái sử dụng trực tiếp mà không kéo phụ thuộc Windows:

| Nhóm | Modules | Trạng thái |
|---|---|---|
| **Core thuần (Platform-independent)** | `project.rs`, `timeline.rs`, `motion.rs`, `sequence.rs`, `stretch.rs`, `mixer.rs`, `json.rs`, `srt.rs`, `mp3.rs`, `mp4.rs`, `beats.rs`, `words.rs`, `recent.rs`, `lang.rs`, **`lut.rs` (mới)** | 0 crate ngoài, 0 `std::os::windows`, dùng chung cho Windows & Android |
| **Platform Adapter** | `app/platform.rs` (`#[cfg(target_os = "windows")]` vs `#[cfg(target_os = "android")]`) | Gọi `fc_platform.dll` (Win) hoặc JNI/OpenGL ES/AMediaCodec (Android) |
| **App Shell / UI** | `main.rs`, `editor.rs`, `canvas.rs`, `export.rs` (WAV thuần Rust tách vào helper dùng chung), `reverse.rs`, `caption.rs` | UI desktop giữ nguyên, Android dùng Kotlin Touch-first UI gọi Core qua `NativeBridge.kt` |

---

## 6. Lộ trình Milestone (9.1 → 9.4), Kế hoạch Test & Rủi ro

### 6.1 Các giai đoạn thực thi
| Milestone | Phạm vi | Tiêu chí nghiệm thu (Acceptance Criteria) |
|---|---|---|
| **9.1 — GPU Optimization & Stability** | Precompile HLSL (`tools/build.ps1`), downsample Gaussian Blur 1/2–1/4, preview `fx_cap`, cache staging texture & RTV, WARP / non-`VIDEO_SUPPORT` fallback, HW→SW MF decode retry | `flickycut.exe` + `fc_platform.dll` `< 2,5 MB`; cold start giảm hoặc giữ `< 300 ms`; chạy pass test trên cả GPU thường và `--adapter` / WARP; MD5 baseline `v1..v17` khớp 100% |
| **9.2 — Export Pro** | `4K` (tất cả 4 tỉ lệ), `24/25/50/30/60 fps`, `HEVC` detect + fallback `H264`, bitrate slider & ước lượng dung lượng, Audio-only (`WAV` thuần Rust, `M4A`, `MP3`), ETA/elapsed & nút Mở thư mục, pipeline xuất đa luồng | `test_engine.exe` xuất thật `4K`, `24fps`, `50fps`, `wav`, `m4a`; `fc_media_info` xác nhận đúng kích thước/fps/thời lượng; đo thông lượng xuất tăng `>= 20%` trên video 1080p60 nhiều lớp |
| **9.3 — Pro Compositing & Speed Ramp** | `.flicky v18`, `FC_ABI = 19`, `BlendMode`, `Mask` (keyframeable), `ChromaKey`, `AdjustmentLayer`, `SpeedRamp` Bézier + `app/stretch.rs::set_speed` | Unit test đọc/ghi `v18` + `v1..=17` compat; test pixel Python kiểm tra đúng 6 blend mode, SDF mask/invert/feather, chroma key tách nền xanh lá, và speed ramp đồng bộ audio-video `< 10 ms` |
| **9.4 — Color Grading & LUT** | `app/lut.rs` (`.cube` parser), `ID3D11Texture3D` + shader trilinear LUT, Curves (1D LUT 256×4), HSL 8 dải, Color Wheels (Lift/Gamma/Gain), UI Inspector tinh gọn | Unit test parser `.cube` (hợp lệ, comment, lỗi biên); test pixel Python xác minh identity LUT giữ nguyên màu và LUT đảo màu/Curves/Wheels cho sai số `< 2/255`; RAM 3 lớp 1080p vẫn `< 400 MB` |

### 6.2 Kế hoạch Kiểm thử & Đo hiệu năng
1. **Regression MD5 baseline (bắt buộc qua mọi milestone):**
   - `plain_wide.mp4`: `29ff68ffa333b937ee290ee24f5117a4`
   - `layers.mp4`: `4559f387fc6b661374f234ff6d3f8e5d`
   - `keys.mp4`: `f6cae3c9edace653ac5285d542d2abc1`
   - `join_dissolve.mp4`: `6175a6496ac6a23bfde4a1090c427a99`
2. **Test Rust thuần (`out\test_logic.exe`):**
   - `Project::read` / `write` round-trip cho `v18`, giữ nguyên các file `v1..=17`.
   - `lut.rs`: parse `.cube` cỡ 2, 17, 33, kiểm tra từ chối file hỏng / size > 65.
   - `SpeedRamp`: đơn điệu nghiêm ngặt, tổng tích phân khớp `clip.span()`, seek khứ hồi `timeline ↔ file` sai số `< 1 tick`.
   - `Export::estimated_bytes` & bảng độ phân giải `4K` cho cả 4 `Aspect`.
3. **Test Engine & Pixel Python (`tests/*.py`):**
   - `tests/export_pro.py`: xác minh header/độ phân giải `4K`, `24/25/50 fps`, audio-only `WAV` (đọc trực tiếp sample header 44 byte) & `M4A`.
   - `tests/compositing.py`: so sánh pixel `Multiply`, `Screen`, `Overlay`, `SoftLight`, `Mask` (Rect/Circle/Linear + invert), `ChromaKey` trên khung mẫu.
   - `tests/color_pro.py`: xác minh identity `.cube` LUT (`ΔRGB <= 1`), Curves S-curve, Color Wheels Lift/Gamma/Gain.
4. **Benchmark hiệu năng (`--bench`, `--export`, `tests/run.ps1`):**
   - Khởi động (cold start frame đầu) trước/sau precompile HLSL.
   - Thời gian GPU FX `Gaussian Blur (kind=5)` 1080p/4K trước/sau downsample.
   - Thời gian xuất 10s 1080p60 & 4K30 trước/sau RTV cache + pipeline đa luồng.
   - Peak private WS / VRAM với 3 lớp 1080p + Adjustment Layer + LUT 33³.

### 6.3 Rủi ro & Giảm thiểu (Risks & Mitigations)
| Rủi ro | Mức độ | Cách giảm thiểu |
|---|---|---|
| Máy Windows / CI không có codec HEVC | Cao | Dò trước qua `fc_export_caps`; fallback tự động H.264; test HEVC trên CI chấp nhận kết quả fallback hợp lệ nhưng bắt buộc test nhánh H.264 4K. |
| Pipeline xuất đa luồng gặp deadlock hoặc race trên `IMFSample` / `GpuLock` | Cao | Producer sở hữu `GpuLock` khi vẽ; Consumer chỉ gọi `WriteSample` (không giữ `GpuLock`). Giới hạn queue = 4 và timeout hủy rõ ràng trong `fc_export_abort`. |
| Build CI thiếu `fxc.exe` hoặc khác đường dẫn Windows SDK | Trung bình | `tools/build.ps1` dò `fxc.exe` theo `WindowsSdkVerBinPath` hoặc `Get-Command`; thêm fallback giữ biên dịch runtime bằng `d3dcompiler_47.dll` qua cờ build nếu cần. |
| `.cube` LUT lớn (65³) gây tốn RAM/VRAM | Thấp | Từ chối `size > 65`, lưu RGBA8 (`65³ × 4 ≈ 1,1 MB` VRAM/LUT), cache theo path+mtime và giải phóng ngay khi không còn clip tham chiếu. |
| Speed Ramp đổi tốc độ audio gây *click/pop* | Trung bình | Giữ `tail` liên tục trong `app/stretch.rs` với `set_speed()`, dùng cửa sổ Hann/smoothstep crossfade `10 ms` khi tốc độ `< 50%`. |
| Chỉnh `FcQuad` làm chậm toàn bộ giao diện | Thấp | Giữ nguyên `FcQuad` cho Fast Path; toàn bộ dữ liệu compositing mới đưa vào `FcCompParams` chỉ gọi khi clip bật tính năng Pro. |
