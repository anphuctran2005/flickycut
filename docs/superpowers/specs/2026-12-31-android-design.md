# Thiết kế Kiến trúc & Kế hoạch Triển khai FlickyCut cho Android

- **Ngày:** 2026-12-31
- **Trạng thái:** Design Spec (Sẵn sàng review trước M0)
- **Mục tiêu ABI:** `FC_ABI = 18` ([`platform/fc_platform.h`](../../../platform/fc_platform.h))
- **Phiên bản project:** `.flicky` **v17** (tương thích ngược & tiến với **v18** tại [`app/project.rs`](../../../app/project.rs))
- **Phạm vi sở hữu tài liệu:** `docs/superpowers/specs/2026-12-31-android-design.md`

---

## 1. Mục tiêu & Nguyên tắc Thiết kế (Goals & Principles)

FlickyCut trên Windows chứng minh được mô hình **zero-dependency pure-Rust core** kết hợp lớp **platform mỏng** (`fc_platform.dll` chỉ ~1.78 MB tổng cộng, cold start ~280 ms, RAM 1080p60 ~64–93 MB). Bản port Android giữ nguyên triết lý này:

1. **Tái sử dụng tối đa lõi thuần Rust (zero-dependency core):**
   - Toàn bộ module nghiệp vụ, parser, DSP và state machine không phụ thuộc Win32/D3D11 được biên dịch nguyên bản cho Android:
     - Dữ liệu & lịch sử: `project.rs`, `timeline.rs`, `recent.rs`, `lang.rs`, `title.rs`, `stickers.rs`, `fonts.rs`
     - Lập kế hoạch & motion: `sequence.rs`, `motion.rs`, `source.rs`, `words.rs`, `caption.rs`
     - Parser thuần Rust: `json.rs`, `srt.rs`, `mp3.rs`, `mp4.rs`
     - DSP / âm thanh: `beats.rs`, `stretch.rs` (WSOLA), `mixer.rs`
   - Các module biên (`platform.rs`, `main.rs`, `editor.rs`, `canvas.rs`) được tách nhánh bằng `#[cfg(target_os = "windows")]` và `#[cfg(target_os = "android")]`, không fork mã nguồn.
2. **Kiến trúc ABI đích (Target ABIs):**
   - **`arm64-v8a` (`aarch64-linux-android`):** ABI chính cho mọi thiết bị Android hiện đại (64-bit).
   - **`armeabi-v7a` (`armv7-linux-androideabi`):** Hỗ trợ thiết bị cũ/giá rẻ 32-bit.
   - **`x86_64` (`x86_64-linux-android`):** Hỗ trợ Android Emulator & ChromeOS/PC testing.
   - Phát hành qua Android App Bundle (`.aab`) để mỗi thiết bị chỉ tải đúng 1 ABI.
3. **Ngân sách hiệu năng & tài nguyên:**
   - **Kích thước APK tải về (arm64-v8a):** ≤ **10 MB** (gồm `libflickycut_core.so` ~1.5–2.0 MB, `libfc_platform.so` ~1.0–1.5 MB, Kotlin shell + resource ~1–2 MB; model phụ đề Whisper/Zipformer vẫn tải rời theo nhu cầu).
   - **Cold start tới khung đầu:** ≤ **600 ms** trên máy tầm trung (không khởi tạo nặng ở `Application.onCreate`, lazy-init media/audio).
   - **RAM phát 1080p60 (1 lớp):** ≤ **180 MB** (tận dụng zero-copy `SurfaceTexture` → GLES texture, hạn chế đọc ngược CPU).
   - **Pin & nhiệt:** Render theo sự kiện (`dirty || playing || animating`), dừng vẽ 60 fps khi idle; hỗ trợ hạ tải động theo `PowerManager.getCurrentThermalStatus()`.
4. **Tương thích tuyệt đối `.flicky` v17/v18 giữa Windows ↔ Android:**
   - Chuẩn thời gian nội bộ giữ nguyên `TICKS = 705_600_000` ticks/giây (`app/timeline.rs:9`), `GRID = TICKS / 60`, quy đổi 100 ns tại biên platform qua `to_100ns` / `from_100ns`.
   - Đường dẫn media trong JSON hỗ trợ cả `\` và `/` (đã xử lý sẵn trong `Media::name()` tại `app/project.rs:30`) và trường `beside` (relative path cạnh file `.flicky`).
   - Trên Android, với file chọn từ Storage Access Framework (SAF), lưu **URI bền vững** (`takePersistableUriPermission`) kèm bản đồ `media_id -> content://...` hoặc cache cục bộ trong `filesDir/projects/` khi export gói project; khi mở `.flicky` từ Windows, cung cấp hộp thoại *Relink media* bằng SAF.
   - Giới hạn an toàn (`LONGEST`, `LAYERS = 4`, `LANES = 3`, `SOUNDS = 4`, `Aspect::{Wide, Tall, Square, Portrait}`) giống hệt Windows; phiên bản tương lai `v18` (Adjustment Layer, Mask, LUT) đọc/ghi thống nhất ở `project.rs`.

---

## 2. Sơ đồ Kiến trúc Tổng thể

```text
+-------------------------------------------------------------------+
|  Android App (Kotlin / API 26–35)                                 |
|  MainActivity (SurfaceView, WindowInsets, SAF, Permissions)       |
|  GestureBridge (MotionEvent, GestureDetector, ScaleGesture)       |
|  NativeBridge.kt (JNI declarations -> libflickycut_core.so)       |
+-------------------------------+-----------------------------------+
                                | JNI (thin, UI/Lifecycle/SAF only)
+-------------------------------v-----------------------------------+
|  FlickyCut Rust Core (libflickycut_core.so, cdylib)               |
|  project.rs, timeline.rs, sequence.rs, motion.rs, mixer.rs,       |
|  stretch.rs, beats.rs, json.rs, srt.rs, mp3.rs, mp4.rs, lang.rs   |
|  app/canvas.rs, app/editor.rs (+ Mobile Layout Shell)             |
|  app/platform.rs  (#[cfg(target_os = "android")])                 |
+-------------------------------+-----------------------------------+
                                | C ABI (FC_ABI = 18, no callbacks)
+-------------------------------v-----------------------------------+
|  Android Platform Layer (libfc_platform.so, C++17 / NDK r27+)     |
|  window_android.cpp  (ALooper, ANativeWindow, Choreographer, JNI) |
|  render_gles.cpp     (EGL + GLES 3.00 shaders + FX pool + text)   |
|  media_ndk.cpp       (AMediaExtractor + AMediaCodec + OES tex)    |
|  export_ndk.cpp      (AMediaCodec H.264/HEVC + AMediaMuxer + AAC) |
|  audio_aaudio.cpp    (AAudio + OpenSL ES fallback + mic capture)  |
|  picture_android.cpp (ImageDecoder / BitmapFactory + EXIF)        |
+-------------------------------------------------------------------+
```

> Lưu ý: Giữ đúng quy ước của [`platform/fc_platform.h`](../../../platform/fc_platform.h): **app luôn chủ động gọi vào platform; platform không gọi callback ngược vào logic Rust.** Các sự kiện từ Android (`Surface`, touch, insets, thermal, SAF result) được đẩy vào hàng đợi lock-free/ring-buffer trong `window_android.cpp` và tiêu thụ qua `fc_wait_events()` + `fc_wake()`.

---

## 3. Bảng Ánh xạ Platform Abstraction (Windows → Android)

Mọi nhóm API trong [`platform/fc_platform.h`](../../../platform/fc_platform.h) (`FC_ABI = 18`) được ánh xạ 1-1 như sau. Giá trị trả về giữ nguyên chuẩn `FC_OK (0)`, `FC_FAIL (-1)`, `FC_BAD_HANDLE (-2)`, `FC_BUSY (-3)`, `FC_EOS (-4)`, `FC_NO_STREAM (-5)`, `FC_UNSUPPORTED (-6)`, `FC_LOST (-7)`.

### 3.1 Window, Lifecycle, DPI, Input & Dialogs (`window.cpp` → `window_android.cpp` + `MainActivity.kt`)

| Hàm C ABI (`fc_platform.h`) | Windows (`platform/window.cpp`) | Android (`window_android.cpp` / Kotlin) | Ghi chú kỹ thuật |
|---|---|---|---|
| `fc_abi_version()` | Trả về `FC_ABI (18)` | Giữ nguyên `FC_ABI (18)` | Kiểm tra tương thích lúc khởi động |
| `fc_init(w, h, adapter, visible)` | `RegisterClassW`, `CreateWindowExW`, tạo D3D11 | Nhận `ANativeWindow` từ `SurfaceView.surfaceCreated`, khởi tạo EGL context & GLES 3.0 | Hỗ trợ tái tạo surface khi xoay màn hình / app resume |
| `fc_shutdown()` | `DestroyWindow`, dọn D3D11 | Giải phóng EGL, `ANativeWindow_release`, đóng media/audio | Đảm bảo idempotent khi `onDestroy` |
| `fc_restore()` | Khôi phục sau `DXGI_ERROR_DEVICE_REMOVED` | Tái tạo EGL context / Surface khi nhận `EGL_CONTEXT_LOST` hoặc `surfaceDestroyed` → `surfaceCreated` | Gọi `e.restore()` hiện có của `app/editor.rs` |
| `fc_wait_events(out, cap, timeout_ms, count)` | `MsgWaitForMultipleObjects` + hàng đợi | `ALooper_pollOnce` / `pthread_cond_timedwait` trên ring-buffer `FcEvent` | Hỗ trợ mở rộng event touch/pinch/insets mà không đổi struct size |
| `fc_wake()` | `SetEvent(g_wake)` | `write(g_wake_fd, ...)` (`eventfd`) | Thread-safe, đánh thức UI thread từ `player`/`loader`/`export` |
| `fc_only_copy()` | Named `CreateMutexW` | Trả về `1` (`android:launchMode="singleTop"` trong Manifest) | Đảm bảo một instance activity |
| `fc_speaks_vietnamese()` | `GetUserDefaultUILanguage` / Geo | `LocaleList.getDefault().get(0).language == "vi"` hoặc timezone `Asia/Ho_Chi_Minh` | Tái sử dụng `app/lang.rs` |
| `fc_set_language(vietnamese)` | Biến `g_vietnamese` cho file dialog | Cập nhật `Locale` cho chuỗi nút/tiêu đề SAF & `AlertDialog` | Đồng bộ qua `lang::choose()` |
| `fc_keep_awake(on)` | `SetThreadExecutionState` | `Window.addFlags(FLAG_KEEP_SCREEN_ON)` qua JNI | Chỉ bật khi phát / export / tạo phụ đề |
| `fc_take_drop(out, cap)` | `WM_DROPFILES` / `DragQueryFileW` | Nhận `Intent.ACTION_SEND` / `ACTION_VIEW` hoặc drag-drop `View.OnDragListener` (Android split-screen/tablet) | Trả về UTF-8 URI/path, phân tách `\n` |
| `fc_open_dialog(kind, ...)` | `IFileOpenDialog` (`0`=media, `1`=project, `3`=SRT) | SAF `ACTION_OPEN_DOCUMENT` (`EXTRA_ALLOW_MULTIPLE` cho `kind=0`; filter MIME `video/*,image/*,audio/*`, `application/octet-stream` cho `.flicky`, `application/x-subrip` cho `.srt`) | Lưu ý: `app/platform.rs:206-210` dùng `kind=3` cho SRT — bổ sung ghi chú vào header khi triển khai |
| `fc_save_dialog(kind, name, ...)` | `IFileSaveDialog` (`1`=project, `2`=MP4, `3`=SRT) | SAF `ACTION_CREATE_DOCUMENT` với `EXTRA_TITLE = name` hoặc `MediaStore.Video.Media` khi export trực tiếp vào Gallery | Trả về `content://` URI dạng UTF-8 |
| `fc_message(kind, text, len)` | `MessageBoxW` | `AlertDialog` / `MaterialAlertDialogBuilder` (blocking qua latch trên worker hoặc non-blocking pending state) | `0`=OK, `1`=Yes/No, `2`=Yes/No/Cancel |
| `fc_set_title(text, len)` | `SetWindowTextW` | Lưu tên project vào `ActivityManager.TaskDescription` / header bar trong app | Không cần titlebar hệ thống |
| `fc_set_cursor(kind)` | `SetCursor` (arrow/resize/hand) | No-op trên cảm ứng; tùy chọn `PointerIcon` khi gắn chuột/DeX (`API 24+`) | Giữ nguyên hàm ABI |
| `fc_window_size(w, h, scale)` | `GetClientRect` + DPI scale | Kích thước pixel của `SurfaceView` + `DisplayMetrics.density` (đã trừ/báo `WindowInsets` qua helper bổ sung) | `k` dùng nhất quán trong `app/canvas.rs` |
| `fc_clipboard(out, cap)` | `GetClipboardData(CF_UNICODETEXT)` | `ClipboardManager.primaryClip` (UTF-8) | Hỗ trợ dán text/phụ đề |
| `fc_memory_stats(out)` | `GetProcessMemoryInfo` / DXGI | `/proc/self/statm` (RSS) + `sysinfo` (`freeram`) + ước lượng texture bytes GLES | Cho phép `app/cache.rs` tự co giãn cache trên máy RAM thấp |
| `fc_adapter_name(out, cap)` | `DXGI_ADAPTER_DESC::Description` | `glGetString(GL_RENDERER)` (vd: `Adreno 740`, `Mali-G715`) | Dùng cho log/benchmark |
| `fc_last_error(out, cap)` | Buffer lỗi thread-safe | Giữ nguyên buffer UTF-8 thread-safe | |
| `fc_test_lose(what)` | Giả lập mất GPU/Audio | Giả lập `EGL_CONTEXT_LOST` / ngắt `AAudio` stream | Phục vụ test resilience |

**Input & Gesture mapping:**
- `MotionEvent.ACTION_DOWN / MOVE / UP` → `FC_EV_DOWN / MOVE / UP` (chuẩn hóa tọa độ theo `SurfaceView`).
- `ScaleGestureDetector` (2 ngón pinch) → `FC_EV_WHEEL` kèm `mods = MOD_CTRL` (pinch-to-zoom timeline & zoom preview).
- `GestureDetector.onScroll` (2 ngón pan) → `FC_EV_WHEEL` không kèm `CTRL`.
- `GestureDetector.onDoubleTap` → cờ `double_click` / `FC_EV_DOWN` liên tiếp.
- Phím cứng / bàn phím rời (Bluetooth / DeX) → `FC_EV_KEY` / `FC_EV_CHAR`; bàn phím ảo `InputMethodManager` (hỗ trợ bộ gõ tiếng Việt Telex/VNI) đẩy chuỗi UTF-8 commit vào `FC_EV_CHAR`.

---

### 3.2 GPU Rendering, Shaders & Text/Vector Raster (`render.cpp` → `render_gles.cpp`)

**Backend chính: OpenGL ES 3.0 + EGL 1.4/1.5** (hỗ trợ ~99% thiết bị Android API 26+, driver ổn định, mã gọn nhẹ). **Tùy chọn tương lai: Vulkan 1.1** (chỉ cân nhắc sau M4 nếu cần tối ưu đa luồng/10-bit HDR trên GPU flagship Adreno/Mali/Xclipse).

| Thành phần (`platform/render.cpp`) | Windows (D3D11 / D2D / DWrite) | Android (GLES 3.0 / EGL / Canvas) |
|---|---|---|
| Swapchain & VSync | `IDXGISwapChain1` + `DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT` | `EGLSurface` + `eglSwapInterval(1)` + `AChoreographer` frame pacing |
| Instanced Quad Pipeline | `ID3D11VertexShader` / `ID3D11PixelShader` (SM 5.0), `MAX_QUADS = 8192` | GLSL ES 3.00 (`#version 300 es`), `glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, n)` với VBO instance động |
| NV12 / YUV Video Sampling | 2 `ID3D11ShaderResourceView` (`R8_UNORM` Y, `R8G8_UNORM` UV), BT.709 (`kind=2`) / BT.601 (`kind=3`) | **Ưu tiên zero-copy:** `samplerExternalOES` (`GL_OES_EGL_image_external_essl3`) qua `SurfaceTexture` (driver tự convert YUV→RGB chuẩn màu). **Fallback SW/buffer:** 2 texture `GL_R8` (Y) & `GL_RG8` (UV) với ma trận BT.709/BT.601 giống hệt HLSL |
| Color `look[4]` & Premultiplied Alpha | `pow(rgb, exp2(-look.x))`, contrast `look.y`, saturation `look.z`, warmth `look.w`; `kind=5` un-premultiply | Chuyển nguyên bản sang GLSL ES 3.00 (`mediump`/`highp float` cho công thức màu để tránh banding trên Mali) |
| Motion Blur (Shutter Sweep) | Loop 4–48 mẫu trong `ps()` khi `travel >= 0.25` | Chuyển nguyên bản sang GLSL ES 3.00; **giới hạn thích ứng theo thermal/GPU tier** (ví dụ cap 16–24 mẫu khi `THERMAL_STATUS_SEVERE` hoặc khi preview di động) |
| FX Pool & 12 Hiệu ứng (`fc_fx_apply`) | `FX_POOL = 12` `ID3D11Texture2D` RTV/SRV + `FX_SHADER` (bloom, vignette, grain, sharpen, gaussian blur 13-tap, zoom blur, chromatic, fisheye, glitch, vhs, shake, flash) | Pool 12 FBO (`RGBA8` `GL_TEXTURE_2D`) tái sử dụng theo `(w, h)` + GLSL ES 3.00 `fx_fs` giữ nguyên 12 `kind` (`1..12`) và 2-pass separable Gaussian blur |
| Texture Handle Table | Mảng `SLOTS = 2048` với `gen` 32-bit | Giữ nguyên thiết kế `SLOTS = 2048` + `gen` (chống stale handle); lưu cả `GLenum target` (`GL_TEXTURE_2D` hoặc `GL_TEXTURE_EXTERNAL_OES`) |
| `fc_texture_create` / `fc_texture_read` | BGRA8 `ID3D11Texture2D` | `RGBA8` (`GL_TEXTURE_2D`); hoán vị B↔R khi cần khớp contract `fc_platform.h:97` hoặc cập nhật flag byte order phía Android để tránh copy thừa trên GPU |
| Text Raster (`fc_text_raster`, `fc_title_raster`, `fc_lines_*`) | DirectWrite (`IDWriteTextLayout`) | **Lựa chọn khuyến nghị (nhẹ APK):** Android `Canvas` + `StaticLayout` / `Paint` + `Typeface` qua JNI → upload `Bitmap` (`ARGB_8888`, premultiplied) lên GL texture (`GLUtils.texImage2D`). Hỗ trợ đầy đủ tiếng Việt có dấu (NFD/NFC), emoji màu, bold/italic/align, highlight karaoke `[hl_start..hl_end)`. **Lựa chọn thay thế:** Skia/HarfBuzz (chỉ nếu muốn pixel-identical tuyệt đối giữa Windows/Android, nhưng tăng APK +8–12 MB — không ưu tiên ở v1) |
| Caret & Hit-Test (`fc_title_caret`, `fc_title_index`) | `IDWriteTextLayout::HitTestTextPosition` / `HitTestPoint` | `StaticLayout.getLineForOffset` / `getPrimaryHorizontal` / `getOffsetForHorizontal` (chuyển đổi UTF-8 byte offset ↔ UTF-16 char index ở lớp JNI bridge) |
| Fonts (`fc_fonts_list`, `fc_fonts_load`) | System fonts + `IDWriteFontCollection1` từ `%LOCALAPPDATA%\FlickyCut\fonts\` | Đọc danh sách font từ `/system/fonts/` (`fonts.xml`) + `Typeface.createFromFile()` cho file `.ttf`/`.otf` tải vào `context.filesDir/fonts/` |
| Brand Logo & Stickers (`fc_logo_raster`, `fc_sticker_raster`) | Direct2D vector geometry | Vẽ bằng Android `Canvas` / `Path` (hoặc xuất 16 SVG/vector drawable nhúng nhẹ <50 KB) → premultiplied RGBA texture `size x size` |

**Cân nhắc bộ nhớ & đa luồng GL:**
- Khác với D3D11 `ID3D11Multithread`, OpenGL ES không dùng chung một context trực tiếp giữa nhiều thread.
- Thiết kế **Shared EGL Context**:
  - `Main/Render thread`: sở hữu primary `EGLContext` (gắn với `SurfaceView`).
  - `Decode/Thumbnail/Export thread`: mỗi worker khi cần upload/render tạo shared `EGLContext` (từ `eglCreateContext(..., primary_ctx, ...)`), bảo vệ bảng `SLOTS` bằng `pthread_mutex_t` và đồng bộ fence `glFenceSync` / `eglWaitSyncKHR` thay vì `glFinish()`.
- Mọi lời gọi giải phóng texture từ Rust (`fc_texture_free`) được đưa vào hàng đợi delete nếu gọi ngoài GL thread và thực thi đầu frame tiếp theo (tránh deadlock tương tự lỗi AB-BA `4305ec8` trên Windows).

---

### 3.3 Video & Audio Decode (`media.cpp` → `media_ndk.cpp`)

| Hàm C ABI | Windows (`media.cpp`) | Android (`media_ndk.cpp`) |
|---|---|---|
| `fc_media_open(path, len, want, out)` | `IMFSourceReader` (HW DXVA hoặc SW khi `want=3`) | Mở `fd` từ `path` hoặc `ContentResolver.openFileDescriptor(uri, "r")`, khởi tạo `AMediaExtractor` + `AMediaCodec` (`want=1`: ưu tiên HW codec, `want=2`: audio track, `want=3`: ưu tiên SW codec `c2.android.*` / `OMX.google.*` cho H.264 ≤1080p khi xuất đa lớp) |
| `fc_media_open_mp3(data, len, out)` | MF in-memory byte stream | `AMediaExtractor` đọc từ `AMediaDataSource` tùy chỉnh bọc buffer bộ nhớ (giữ nguyên cơ chế chia `PART = 2000` frame của `app/platform.rs` để tránh drift timestamp) |
| `fc_media_info(h, out)` | Duration, W, H, FPS, rotation, HW flag | Đọc `AMEDIAFORMAT_KEY_DURATION`, `WIDTH`, `HEIGHT`, `FRAME_RATE`, `ROTATION` (`0/90/180/270` → `turns = 0..3`); chuyển thời gian từ microsecond (µs) sang **100 ns** (`* 10`) |
| `fc_media_key_gap(h, time, gap)` | Đọc index keyframe | Seek `AMEDIAEXTRACTOR_SEEK_PREVIOUS_SYNC` / `NEXT_SYNC` để ước lượng khoảng cách GOP (không decode frame) |
| `fc_media_seek(h, time)` | `SetCurrentPosition` | `AMediaExtractor_seekTo(time_us, SEEK_PREVIOUS_SYNC)` + `AMediaCodec_flush` |
| `fc_media_read_video(h, min_time, out)` | Zero-copy `ID3D11Texture2D` NV12 | **Zero-copy GPU path (mặc định):** Gắn `AMediaCodec` vào `ANativeWindow` lấy từ `SurfaceTexture` → `updateTexImage()` → trả về handle `GL_TEXTURE_EXTERNAL_OES` + transform matrix 4x4. **Fallback HW→SW (khi codec lỗi/hết slot hoặc `want=3`):** đọc `ByteBuffer` `COLOR_FormatYUV420SemiPlanar` (NV12) / `Planar` (I420) → upload lên 2 texture `GL_R8` / `GL_RG8` |
| `fc_media_read_audio(h, out, cap, got, pts)` | MF resampled 48 kHz stereo `f32` | `AMediaCodec` giải mã PCM 16-bit → chuyển đổi sang `f32` + resample tuyến tính/cubic về **48 kHz stereo** trong C++ (hoặc dùng Oboe resampler nhẹ) |
| `fc_frame_release(tex)` / `fc_media_close(h)` | Release COM / SRV | Trả buffer `AMediaCodec` / giảm refcount texture pool; dừng & `AMediaCodec_delete` |

**Lưu ý tương thích thiết bị Android:**
- Giới hạn số HW decoder đồng thời trên SoC tầm trung thường là **2–4 instance**. Khi timeline có `LAYERS = 4` chồng nhau, `media_ndk.cpp` bắt lỗi `AMEDIA_ERROR_UNKNOWN` / `RESOURCE_EXHAUSTED` và tự động fallback lớp phụ sang SW codec (`c2.android.*`) hoặc proxy 720p.
- Xử lý video VFR từ camera điện thoại (Samsung/iPhone): giữ nguyên timestamp `AMediaCodecBufferInfo.presentationTimeUs * 10` và logic `mp4::start_shift` thuần Rust.

---

### 3.4 Export & Mux (`export.cpp` → `export_ndk.cpp`)

Hỗ trợ cả Export hiện tại lẫn **Phase 9 Export Pro** (4K, H.264/HEVC, 24/25/30/50/60 fps, tùy chỉnh bitrate, audio-only).

| Hàm C ABI | Windows (`export.cpp`) | Android (`export_ndk.cpp`) |
|---|---|---|
| `fc_export_begin(path, w, h, fps, bitrate, hw)` | `IMFSinkWriter` (H.264 + AAC) | Tạo `AMediaMuxer` (`AMEDIAMUXER_OUTPUT_FORMAT_MPEG_4` với `fd` từ SAF/`MediaStore`). Video encoder: `AMediaCodec_createEncoderByType` (`video/avc` hoặc `video/hevc` cho Export Pro) với `COLOR_FormatSurface` + `AMediaCodec_createInputSurface()` (EGL zero-copy!). Audio encoder: `audio/mp4a-latm` (AAC-LC 48 kHz stereo 192 kbps). Đặt `*hw = 1` nếu không phải `c2.android.*`/`OMX.google.*` |
| `fc_light_begin(path, w, h, fps, bitrate, keys)` | Proxy MP4 không tiếng, keyframe dày | Giống `fc_export_begin` nhưng bỏ track audio và đặt `KEY_I_FRAME_INTERVAL` (hoặc `requestSyncFrame` mỗi `keys` frame) |
| `fc_export_video(quads, n, time, duration)` | Vẽ quad lên D3D11 RTV → `WriteSample` | Vẽ quad bằng GLES 3.0 trực tiếp vào `EGLSurface` của `InputSurface`, gọi `eglPresentationTimeANDROID(display, surface, time_ns)` (`time * 100`) và `eglSwapBuffers()` → drain encoder output vào `AMediaMuxer_writeSampleData` |
| `fc_export_audio(data, frames, time)` | Gửi `f32` PCM → AAC | Chuyển `f32` → `i16` PCM, đẩy vào input buffer của AAC encoder → drain output vào `AMediaMuxer` |
| `fc_export_finish()` | `Finalize()` | Gửi `AMediaCodec_signalEndOfInputStream` (video) & `BUFFER_FLAG_END_OF_STREAM` (audio), drain hết buffer, `AMediaMuxer_stop` + delete |
| `fc_export_abort()` | Hủy & xóa file dở | Dừng & giải phóng codec/muxer, xóa file tạm hoặc đóng fd chưa hoàn tất |

- **Audio-only Export (mở rộng cho Phase 9):** Khi `w == 0 && h == 0`, bỏ qua video encoder & `InputSurface`, chỉ khởi tạo `audio/mp4a-latm` mux vào `.m4a` (hoặc dùng `app/mp3.rs` / WAV writer thuần Rust).
- **Quản lý nhiệt khi export 4K:** Nếu `PowerManager.getCurrentThermalStatus() >= SEVERE`, tự động báo nhẹ cho người dùng trên UI export hoặc giảm nhịp submit frame để tránh OS kill app.

---

### 3.5 Audio Render & Microphone Capture (`audio.cpp` → `audio_aaudio.cpp`)

| Hàm C ABI | Windows (`audio.cpp`) | Android (`audio_aaudio.cpp`) |
|---|---|---|
| `fc_audio_open()` | `IAudioClient` (WASAPI shared 48 kHz stereo f32) | **Ưu tiên `AAudio` (`API 26+`):** `PERFORMANCE_MODE_LOW_LATENCY`, `SHARING_MODE_SHARED`, `AAUDIO_FORMAT_PCM_FLOAT`, 48 kHz stereo. Dùng lock-free ring buffer (SPSC) cấp dữ liệu cho callback real-time. **Fallback `OpenSL ES`:** cho thiết bị báo lỗi/không ổn định AAudio. Nếu không có thiết bị âm thanh, dùng silent clock giữ nhịp phát |
| `fc_audio_wait_write(data, frames, written)` | Chờ buffer trống rồi ghi | Ghi vào SPSC ring buffer (hoặc chờ eventfd từ audio callback khi đầy); trả lỗi `FC_LOST` khi nhận `AAUDIO_ERROR_DISCONNECTED` (rút tai nghe/Bluetooth) |
| `fc_audio_pause(paused)` | `Start()` / `Stop()` | `AAudioStream_requestPause` / `requestStart` |
| `fc_audio_reset()` | `Reset()` | Xóa SPSC ring buffer, đặt lại `frames_written` clock |
| `fc_audio_position(time)` | `IAudioClock::GetPosition` | `AAudioStream_getTimestamp` + `frames_read` quy đổi về 100 ns (`* 10_000_000 / 48_000`) |
| `fc_audio_close()` | Release WASAPI | `AAudioStream_requestStop` + `AAudioStream_close` |
| `fc_rec_start(path, len)` | WASAPI capture → WAV 48 kHz stereo 16-bit | Yêu cầu quyền `RECORD_AUDIO` trước từ Kotlin; mở `AAudio` stream `DIRECTION_INPUT` (48 kHz, `VOICE_RECOGNITION` hoặc `CAMCORDER` preset), ghi PCM 16-bit WAV chuẩn RIFF giống Windows |
| `fc_rec_level(peak)` | Atomic peak meter | Atomic float peak từ input callback |
| `fc_rec_stop()` | Đóng file WAV, cập nhật header size | Dừng input stream, cập nhật `data`/`RIFF` size trong WAV header |

---

### 3.6 Image Decode (`picture.cpp` → `picture_android.cpp`)

| Hàm C ABI | Windows (`picture.cpp`) | Android (`picture_android.cpp`) |
|---|---|---|
| `fc_picture_open(path, len, most, out)` | WIC (`IWICBitmapDecoder`) + EXIF orientation + downscale `<= most` (≤4096) + premultiplied RGBA | **API 28+:** `ImageDecoder.decodeBitmap()` (tự áp EXIF orientation, set `TargetSize` ≤ `most`, `ALLOCATOR_SOFTWARE` để đảm bảo đọc premultiplied RGBA upload GL). **API 26–27:** `BitmapFactory` (`inJustDecodeBounds` → tính `inSampleSize`) + `ExifInterface` xoay/lật thủ công. Sau đó `glTexImage2D` và trả về `FcFrame`. Đường dẫn ảo `"sticker:<id>"` vẫn route tới `fc_sticker_raster()` như trong `app/platform.rs:134` |

---

## 4. Thích ứng UI/UX Cảm ứng (Touch-First Adaptation)

Hiện tại [`app/editor.rs`](../../../app/editor.rs) (~4.088 dòng) được thiết kế cho cửa sổ Desktop (`1280×800`, 3 cột trên: Files/Inspector | Preview | Properties, timeline phía dưới, hover tooltip). Trên Android giữ nguyên design tokens trong [`app/canvas.rs`](../../../app/canvas.rs) (`BACK`, `PANEL`, `CARD`, `ACCENT` vàng hổ phách, animation `ease_out`), nhưng bổ sung bố cục **Mobile Shell** theo hướng màn hình:

### 4.1 So sánh Bố cục Desktop vs Mobile

| Vùng giao diện | Desktop (`Windows`) | Mobile Dọc (Portrait — Mặc định) | Mobile Ngang (Landscape / Tablet) |
|---|---|---|---|
| Thanh trên cùng (Top Bar) | Menu + Tên project + Undo/Redo + Aspect + Export | Gọn 1 hàng (56 dp): `← Home`, Undo/Redo, nút `Export` (accent) | Giống Portrait, thêm hiển thị tên project & nút đổi tỉ lệ |
| Preview Stage | Giữa trên, cố định | Chiếm **42–50% chiều cao** phía trên, chạm để phát/dừng, chụm 2 ngón zoom khung | Bên trái/giữa **55–60% chiều rộng** |
| Timeline | Đáy màn hình, chuột kéo + lăn `Ctrl+Wheel` | Chiếm **32–38% chiều cao** giữa, cuộn ngang quán tính, playhead đứng giữa khi scrub | Phía dưới **35–40% chiều cao**, nhiều lane hiển thị hơn |
| Inspector / Tools | Cột trái cố định (`Side::{Files, Colors, Picture, Crop, Curve, Motion, Effects, Stickers}`) | **Bottom Toolbar cuộn ngang** (56 dp, sát cạnh dưới) + **Bottom Sheet trượt lên** (45% / 75% màn hình) khi chọn 1 công cụ | Cột phải thu gọn được (collapsible side drawer) |
| Multi-select | `Ctrl+Click` | Nhấn giữ (long-press) clip → bật chế độ chọn nhiều (badge checkbox trên clip) | Hỗ trợ cả long-press và `Ctrl+Click` (nếu có bàn phím) |
| Hover / Tooltips | Có (`quiet = false`, `cursor` resize/hand) | Tắt hover/tooltip (`canvas.quiet = true`), dùng nhãn icon rõ ràng & haptic | Bật lại hover khi có chuột thật |

### 4.2 Tương tác Cảm ứng & Safe-Area
- **Vùng chạm tối thiểu:** Mọi nút, trim handle và diamond keyframe có hitbox tối thiểu **44×44 dp** (kích thước vẽ giữ gọn, mở rộng hitbox khi kiểm tra `over()`/`click()`).
- **Pinch-to-zoom Timeline:** Chụm/mở 2 ngón quanh tâm ngón tay giữ nguyên mốc thời gian dưới midpoint.
- **Long-press Drag Reorder:** Nhấn giữ 250 ms trên clip/layer để nhấc lên (phóng nhẹ 1.05x + bóng đổ) và kéo đổi vị trí; tự động cuộn mép timeline.
- **Haptic Snap Feedback:** Gọi `View.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)` khi playhead hoặc cạnh clip dính (snap) vào marker beat, cạnh clip khác, hoặc góc xoay 0°/90°/180°/270°.
- **Safe-Area Insets & Edge-to-Edge (Android 15 / API 35):**
  - Android 15 bắt buộc edge-to-edge. `MainActivity` bật `WindowCompat.setDecorFitsSystemWindows(window, false)` và đẩy `displayCutout` + `systemBars` + `ime` insets (top, bottom, left, right theo px) vào `window_android.cpp`.
  - Mobile Shell chừa padding ở Top Bar (tránh tai thỏ/camera đục lỗ), Bottom Toolbar (tránh gesture bar) và tự nâng editor chữ khi bàn phím ảo (`ime`) xuất hiện.
- **Tối ưu tiến hóa `app/editor.rs`:** Không sao chép file 4.088 dòng này. Tách phần vẽ layout/UI thành helper hoặc hàm `layout_desktop()` vs `layout_mobile()` (trong `app/editor.rs` hoặc module con `app/editor_mobile.rs` dùng chung state `Editor` và `Edit` actions).

---

## 5. Tích hợp Rust ↔ Android (`cdylib` + JNI Bridge)

### 5.1 Thay đổi tối thiểu trên `Cargo.toml`
Hiện tại [`Cargo.toml`](../../../Cargo.toml) chỉ định nghĩa `[[bin]]`. Để xuất thư viện dùng cho Android mà không ảnh hưởng build Windows:
```toml
[lib]
name = "flickycut_core"
path = "app/lib.rs"
crate-type = ["cdylib", "rlib"]
```
- `app/lib.rs` re-export các module thuần Rust + `android_main` / JNI entrypoints (`#[cfg(target_os = "android")]`).
- `app/main.rs` trên Windows giữ nguyên hành vi cũ (hoặc gọi `flickycut_core::run()`), không đổi bất kỳ cờ build release (`lto = true`, `codegen-units = 1`, `panic = "abort"`, `overflow-checks = true`, `strip = true`) nào.
- `app/platform.rs` tách phần khai báo liên kết bằng `#[cfg(target_os = "windows")] #[link(name = "fc_platform")]` và `#[cfg(target_os = "android")] #[link(name = "fc_platform")]` (trên Android `libfc_platform.so` được nạp trước bằng `System.loadLibrary("fc_platform")` hoặc link trực tiếp qua NDK CMake).

### 5.2 Thiết kế JNI Bridge mỏng (`NativeBridge.kt`)

Đường dẫn dự kiến: `android/app/src/main/java/app/flickycut/NativeBridge.kt`

```kotlin
package app.flickycut

import android.view.Surface

object NativeBridge {
    init {
        System.loadLibrary("fc_platform")
        System.loadLibrary("flickycut_core")
    }

    // Lifecycle & Surface
    external fun nativeOnCreate(activity: MainActivity, filesDir: String, cacheDir: String, isVietnamese: Boolean)
    external fun nativeOnSurfaceChanged(surface: Surface?, width: Int, height: Int, density: Float)
    external fun nativeOnPause()
    external fun nativeOnResume()
    external fun nativeOnDestroy()

    // Safe-area & Thermal
    external fun nativeOnInsets(top: Int, bottom: Int, left: Int, right: Int, imeBottom: Int)
    external fun nativeOnThermalStatus(status: Int)

    // Input
    external fun nativeOnTouch(action: Int, x: Float, y: Float, pointerCount: Int, eventTimeMs: Long)
    external fun nativeOnPinch(scaleFactor: Float, focusX: Float, focusY: Float)
    external fun nativeOnScroll(dx: Float, dy: Float, focusX: Float, focusY: Float)
    external fun nativeOnKey(keyCode: Int, action: Int, mods: Int)
    external fun nativeOnTextCommit(utf8: String)

    // SAF / Dialog results
    external fun nativeOnDialogResult(requestId: Int, uris: Array<String>?)
    external fun nativeOnMessageResult(requestId: Int, result: Int)
}
```

- Toàn bộ cuộc gọi JNI ngược từ C++ (`fc_platform` → Kotlin) chỉ phục vụ các tác vụ buộc phải đi qua Java SDK:
  1. `openSafDocument` / `createSafDocument`
  2. `showAlertDialog`
  3. `setKeepScreenOn` / `triggerHaptic`
  4. `getClipboardText` / `getFontsList`
  5. `decodeBitmapWithImageDecoder` (hoặc gọi `ImageDecoder` NDK trực tiếp trên API 30+)
- Mọi vòng lặp render, decode frame, trộn âm thanh và export chạy **100% trong native C++/Rust**, không đi qua JNI mỗi frame.

---

## 6. Build, Quyền (Permissions), Lưu trữ & CI

### 6.1 Cấu hình Gradle / SDK
- **`minSdk = 26`** (Android 8.0 Oreo — hỗ trợ `AAudio`, `AMediaCodec` ổn định, `NotificationChannel`, bao phủ >96% thiết bị).
- **`targetSdk = 35`** (Android 15 — edge-to-edge bắt buộc, tuân thủ chính sách Google Play).
- **`compileSdk = 35`**, **NDK `r27c`+**, **CMake 3.22+**, **Rust toolchain** với targets:
  - `aarch64-linux-android`
  - `armv7-linux-androideabi`
  - `x86_64-linux-android`
  - Công cụ build gợi ý: **`cargo-ndk`** để biên dịch `libflickycut_core.so` trực tiếp vào `android/app/src/main/jniLibs/<abi>/`.

### 6.2 Quyền & Scoped Storage
- `AndroidManifest.xml`:
  - `android.permission.RECORD_AUDIO` — yêu cầu lúc runtime khi người dùng bấm nút Ghi âm voiceover (không hỏi ngay lúc mở app).
  - `android.permission.INTERNET` — chỉ dùng khi người dùng chủ động tải thêm Google Fonts / Fluent Emoji 3D / model phụ đề rời.
  - Không yêu cầu `READ_EXTERNAL_STORAGE` / `WRITE_EXTERNAL_STORAGE` trên Android 10+: dùng hoàn toàn **SAF (`ACTION_OPEN_DOCUMENT` / `ACTION_CREATE_DOCUMENT`)** và **`MediaStore.Video.Media`** (khi lưu video đã export vào thư viện máy).
- **Cấu trúc thư mục nội bộ (`context.filesDir` / `cacheDir`):**
  - `filesDir/projects/` — auto-save & recovery `.flicky`, `recent.json`
  - `filesDir/fonts/` — Google Fonts OFL tải theo nhu cầu
  - `filesDir/logs/crash.log` — tương đương `%LOCALAPPDATA%\FlickyCut\logs\crash.log` trong `app/main.rs:62-65`
  - `cacheDir/proxies/` — proxy 720p (giới hạn tự dọn ≤ 800 MB trên mobile, thấp hơn mức 1.8 GB trên PC)
  - `cacheDir/thumbs/` — thumbnail cache (giới hạn ≤ 80 MB)

### 6.3 Điều tiết Nhiệt & Pin (`PowerManager`)
- Đăng ký `PowerManager.OnThermalStatusChangedListener` (API 29+):
  - `THERMAL_STATUS_NONE / LIGHT`: chạy bình thường (preview full FPS, motion blur đầy đủ).
  - `THERMAL_STATUS_MODERATE`: hạ preview scale xuống `3/4` khi đang kéo scrub / phát đa lớp.
  - `THERMAL_STATUS_SEVERE / CRITICAL`: tạm giới hạn motion blur tối đa 12–16 mẫu, giảm FPS preview về 30 fps khi không phát video gốc 60 fps, hiển thị cảnh báo nhiệt nhẹ khi đang export 4K.
- Khi `Activity.onPause()`: tạm dừng playback, dừng preview loop, giải phóng wake lock, tự động ghi recovery `.flicky`.

### 6.4 GitHub Actions CI Matrix
- **`windows-latest`:** giữ nguyên pipeline build `tools\build.ps1`, chạy `test_logic`, `test_engine` và bộ test hiện tại.
- **`ubuntu-latest` (Android CI):**
  1. Cài Rust + `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` + `cargo-ndk`.
  2. Chạy `cargo test --lib` (test pure-Rust core: `project`, `timeline`, `motion`, `json`, `srt`, `mp3`, `mp4`, `beats`, `stretch`, `mixer`).
  3. Build `libflickycut_core.so` (3 ABI) + `libfc_platform.so` (CMake/NDK).
  4. Build `./gradlew assembleDebug` (kiểm tra biên dịch Kotlin + JNI + packaging APK) và verify kích thước APK arm64-v8a ≤ ngân sách.
  5. (M3+) Chạy instrumentation test trên Android Emulator (`x86_64`) cho roundtrip `.flicky` v17 và export clip ngắn.

---

## 7. Lộ trình Triển khai theo Cột mốc (Phased Milestones: M0 → M4)

| Mốc | Tên | Deliverables chính | Tiêu chí hoàn thành (Verification) |
|---|---|---|---|
| **M0** | **Nền tảng Build & Pure-Rust Core** | Thêm `[lib]` target (`cdylib`/`rlib`) vào `Cargo.toml`; tách `#[cfg(target_os = "windows" / "android")]` trong `app/platform.rs`; khung Gradle/CMake tối thiểu (`android/`) + `NativeBridge.kt`; stub `window_android.cpp` | Build xanh `libflickycut_core.so` cho cả 3 ABI (`arm64-v8a`, `armv7-a`, `x86_64`); `cargo test` trên core pass 100%; APK rỗng mở lên `SurfaceView` xanh sạch trên emulator & 1 máy thật |
| **M1** | **GLES 3.0 Renderer, Text & Home Hub** | `render_gles.cpp` (EGL, instanced quad GLSL ES 3.00, color `look`, motion blur, FX pool 12 hiệu ứng), `picture_android.cpp` (`ImageDecoder` + EXIF), text raster/caret via `Canvas`/`StaticLayout`, logo/stickers | Home Hub & UI `app/canvas.rs` hiển thị sắc nét đúng DPI/safe-area trên Android 15 (edge-to-edge); tiếng Việt có dấu hiển thị chuẩn; cold start ≤ 600 ms; pass test `fc_fx_apply` 12 FX và `fc_texture_read` |
| **M2** | **Media Playback, AAudio & Roundtrip `.flicky`** | `media_ndk.cpp` (`AMediaExtractor` + `AMediaCodec` + zero-copy `SurfaceTexture` + fallback SW), `audio_aaudio.cpp` (`AAudio` + `OpenSL ES` fallback), SAF mở video/ảnh/nhạc/`.flicky` | Mở & phát mượt clip 1080p60 (60 fps, lệch A/V < 40 ms); seek/scrub phản hồi nhanh; mở được project `.flicky` v17 tạo từ Windows (và lưu lại mở được trên Windows); test rút tai nghe không crash (`FC_LOST` recovery) |
| **M3** | **Touch-First UI, Editing & Export** | `editor_mobile` layout (Portrait Bottom Sheet + Landscape collapsible), pinch-to-zoom timeline, long-press drag reorder, haptic snap, `export_ndk.cpp` (H.264/HEVC + AAC + `AMediaMuxer`), `fc_rec_*` (mic voiceover) | Thực hiện trọn luồng trên điện thoại: import → cắt/tách/transition/text/FX/nhạc/ghi âm → export MP4 1080p & 4K (trên máy hỗ trợ) lưu vào `MediaStore` phát được bằng app Gallery mặc định; test trên cả GPU Adreno (Qualcomm) & Mali (MediaTek/Exynos) |
| **M4** | **Tối ưu, Thermal/Battery, CI & Phát hành Beta** | Điều tiết theo `PowerManager.getCurrentThermalStatus()`, proxy/thumbnail budget mobile, Google Fonts & SRT/SRT import-export trên Android, GitHub Actions matrix (`windows-latest` + `ubuntu-latest`), crash log, release `.aab` | APK arm64-v8a ≤ 10 MB; export 1080p 3 phút không bị OOM hay thermal kill; CI tự động xanh cả Windows & Android; hoàn tất checklist QA trước khi phát hành beta |

---

## 8. Rủi ro Chính & Giải pháp Giảm thiểu

1. **Giới hạn số HW decoder đồng thời trên Android (2–4 instance):**
   - *Giải pháp:* Quản lý quota decoder trong `media_ndk.cpp`, tự fallback lớp phụ/overlay sang SW codec (`c2.android.*`) hoặc proxy 720p khi chạm ngưỡng.
2. **Sự khác biệt driver OpenGL ES (Adreno vs Mali vs PowerVR):**
   - *Giải pháp:* Chỉ dùng GLSL ES 3.00 chuẩn, đặt `highp float` tường minh cho công thức màu/noise/UV, kiểm thử sớm trên tối thiểu 1 máy Adreno và 1 máy Mali ở M1/M2.
3. **Mất quyền truy cập URI `content://` sau khi khởi động lại máy:**
   - *Giải pháp:* Luôn gọi `ContentResolver.takePersistableUriPermission(uri, FLAG_GRANT_READ_URI_PERMISSION)` ngay sau khi nhận kết quả SAF; nếu file bị xóa/mất quyền, hiển thị trạng thái `missing` và luồng *Relink media* giống Windows.
4. **Deadlock hoặc crash do giải phóng GL texture ngoài GL thread:**
   - *Giải pháp:* Dùng hàng đợi delete thread-safe trong `render_gles.cpp`, xử lý đầu frame trên GL thread và luôn giữ lock order duy nhất (`slot_lock` ngoài cùng, không giữ khi gọi driver EGL/GL).
