# FlickyCut — Master Execution Plan & Verification Spec

**Ngày:** 2026-12-31  
**Baseline HEAD:** `556fd9c` (`Declare mod lut and mod ramp in test_engine.rs`)  
**Project Schema:** `.flicky v18` (backward-compatible với `v17` trở về trước)  
**Platform ABI:** `FC_ABI = 20` (`CompParams`: `sizeof = 232`, `align = 8`)  
**CI Baseline:** 3/3 jobs xanh trên run `52944729350` (`build-and-test`, `android-core`, `android-apk`)

---

## 1. Trạng thái hiện tại (Current Shipped State)

Các phần đã hoàn tất và merge trên `main` tại `556fd9c`:

| Hạng mục | Trạng thái | Commit / Bằng chứng chính |
| --- | --- | --- |
| Phase 9.2 Export Pro (`FC_ABI = 19`, 4K, HEVC, 24/25/50fps, audio-only, ETA) | Shipped | `2eef426`, `d960b5f` |
| Phase 9.3 & 9.4 Core + GPU shaders (`FC_ABI = 20`, `.flicky v18`, LUT `.cube` 3D, Color Grading, Mask, BlendMode, ChromaKey, SpeedRamp) | Shipped | `a1a1653`, `556fd9c` |
| Rust FFI wrappers (`platform::comp_apply`, `platform::lut3d_create`, `platform::lut3d_free`) & unit tests (`app/test_logic.rs`) | Shipped | `app/platform.rs`, `app/test_logic.rs` (`logic ok`) |
| Android Core (`android/core/src/lib.rs`, `FC_ABI = 20`, re-export `app/lut.rs` & `app/ramp.rs`, `fc_core_validate_cube`) | Shipped | `7 passed; 0 failed` |
| Android Kotlin Bridge (`NativeBridge.kt`, `EXPECTED_FC_ABI = 20`) & CI SDK 35 fix | Shipped | `ae7cf5f`, run `52944729350` |
| GitHub Actions CI (`.github/workflows/ci.yml`) | 3/3 Green | `build-and-test`, `android-core`, `android-apk` (run `52944729350`) |

### Tóm tắt 3 CI Jobs (`.github/workflows/ci.yml`)
1. **`build-and-test` (`windows-latest`):** `tools\setup.ps1` → `tools\build.ps1` → `out\probe.exe` & `out\test_logic.exe`.
2. **`android-apk` (`ubuntu-latest`):** JDK 17 + Android SDK 35 + Gradle 8.8 → `gradle -p android assembleDebug --no-daemon` → upload `app-debug.apk`.
3. **`android-core` (`ubuntu-latest`):** Rust stable → `cargo test --manifest-path android/core/Cargo.toml`.

---

## 2. Giao thức Fix-Loop (Bắt buộc cho mọi task T2–T7)

Mỗi task **chỉ được phép chuyển sang task kế tiếp** khi đã pass 100% Verification Commands và toàn bộ DoD checklist. Không bỏ qua test, không dồn lỗi sang task sau.

```text
IMPLEMENT (chỉ trong Owned Files)
   │
   ▼
VERIFY (chạy đủ Verification Commands của task)
   │
   ├── 100% PASS & đủ DoD ──► Đánh dấu [done], chuyển task kế tiếp
   │
   └── CÓ LỖI / FAIL
          │
          ▼
       DIAGNOSE & FIX (nguyên nhân gốc, không hack/disable test)
          │
          ▼
       RE-TEST (chạy lại TOÀN BỘ Verification Commands của task)
          └── Lặp lại cho đến khi 100% PASS
```

### Quy tắc sở hữu file & an toàn
- Mỗi worker/agent **chỉ chỉnh sửa các file trong `Scope (Owned Files)`** của task mình.
- Không sửa song song cùng một file giữa 2 task.
- Không push/commit ngoài **T7** (các task T2–T6 giữ thay đổi local sạch để T7 audit độc lập).
- Mọi chuỗi UI mới bắt buộc song ngữ qua `tr(vi, en)`.
- Không phá vỡ backward compatibility khi đọc `.flicky v17` trở về trước.

---

## 3. Kế hoạch chi tiết 7 Tasks (T1–T7)

### T1 — Shipped Baseline (Phase 9.2 / 9.3 / 9.4 Core, ABI 20, CI 3/3 Green)
- **Trạng thái:** `[DONE]` (shipped tại HEAD `556fd9c`, CI run `52944729350`).
- **Scope (Owned Files — Reference only):**
  - `app/lut.rs`, `app/ramp.rs`, `app/stretch.rs`, `app/motion.rs`, `app/project.rs`
  - `app/platform.rs` (`FC_ABI = 20`, `CompParams` 232B, `lut3d_create`, `lut3d_free`, `comp_apply`)
  - `app/test_logic.rs` (`mod lut;`, `mod ramp;`, `project_v18_tests`, `lut_tests`, `ramp_and_stretch_tests`, `motion_mask_tests`)
  - `android/core/src/lib.rs`, `android/app/src/main/java/app/flickycut/NativeBridge.kt`
  - `.github/workflows/ci.yml`
- **Definition of Done (DoD):**
  - [x] HEAD `556fd9c` có đầy đủ `mod lut;` và `mod ramp;` trong `test_engine.rs`.
  - [x] `.flicky v18` round-trip đầy đủ `BlendMode`, `Mask`, `ChromaKey`, `LutRef`, `Grade`, `SpeedRamp`, `AdjustmentLayer`; `v17` load mặc định an toàn.
  - [x] `FC_ABI = 20` đồng bộ giữa `platform/fc_platform.h`, `app/platform.rs`, `android/core/src/lib.rs`, `NativeBridge.kt`.
  - [x] `CompParams` có compile-time assert `size_of == 232` và `align_of == 8`.
  - [x] Cả 3 CI jobs trên run `52944729350` đều xanh (`build-and-test`, `android-core`, `android-apk`).
- **Verification Commands (baseline):**
  - `git log -n 1 --oneline` → `556fd9c`
  - `cargo test --manifest-path android/core/Cargo.toml` → `7 passed; 0 failed`
- **Fix-Loop Protocol:** Đã hoàn tất trước khi lập spec này. Mọi regression làm gãy baseline T1 phải được fix ngay tại task gây lỗi.

---

### T2 — Wire `ClipPro` / `platform::comp_apply` & Preview `FX_CAP_PREVIEW`
- **Mục tiêu:** Kết nối dữ liệu `ClipPro` (`BlendMode`, `Mask`, `ChromaKey`, `LutRef`, `Grade`) từ project model vào pipeline render/compositing qua `platform::comp_apply` helper và áp dụng giới hạn độ phân giải preview `FX_CAP_PREVIEW` (1280px) / `FX_CAP_PREVIEW_HI` (1920px) đúng cách trong preview path.
- **Scope (Owned Files):**
  - `app/sequence.rs` (434 dòng; đã có `FX_CAP_PREVIEW = 1280`, `FX_CAP_PREVIEW_HI = 1920`, `fx_preview_dims`)
  - `app/player.rs` (385 dòng)
- **Không được sửa:** `platform/`, `app/editor.rs`, `app/mixer.rs`, `app/fonts.rs`, `app/stickers.rs`, `android/`, `docs/`.
- **Definition of Done (DoD):**
  - [ ] Có helper rõ ràng build `platform::CompParams` từ `ClipPro` (`BlendMode`, `Mask`, `ChromaKey`, `LutRef`, `Grade`, opacity/transform tương ứng) với guard an toàn cho trường rỗng/mặc định (no-op fast path khi clip không có FX).
  - [ ] Khi clip có `ClipPro` active, pipeline compose trong `app/sequence.rs` / `app/player.rs` gọi `platform::comp_apply` đúng kích thước frame và dọn/quản lý texture LUT (`lut3d_create` / `lut3d_free`) không leak.
  - [ ] Đường preview luôn scale frame FX qua `fx_preview_dims(..., FX_CAP_PREVIEW)` (hoặc `FX_CAP_PREVIEW_HI` khi bật chế độ hi-res preview); đường export giữ nguyên độ phân giải gốc.
  - [ ] Xử lý lỗi fail-safe: nếu LUT parse/load lỗi hoặc `comp_apply` trả `Err`, fallback về frame gốc không panic và không treo playback.
  - [ ] Có unit test thuần Rust kiểm tra mapping `ClipPro -> CompParams`, no-op detection, và preview cap dimensions.
  - [ ] 0 lỗi compile mới (chỉ còn đúng 8 lỗi `std::os::windows` / `creation_flags` dự kiến khi compile-check `app/main.rs` trên Linux).
- **Verification Commands:**
  ```bash
  # Compile & chạy test_logic (dùng stub libfc_platform.so tạm trên Linux nếu cần)
  rustc --edition 2024 -L /tmp app/test_logic.rs -o /tmp/test_logic && LD_LIBRARY_PATH=/tmp /tmp/test_logic
  # Compile-check app/main.rs
  rustc --edition 2024 --crate-type lib --emit=metadata -o /tmp/fc_main.rmeta app/main.rs
  # Dọn file tạm sau khi chạy
  rm -f /tmp/test_logic /tmp/fc_main.rmeta
  ```
- **Fix-Loop Protocol:** Test → Fix → Re-test trong `app/sequence.rs` và `app/player.rs` cho đến khi `test_logic` exit `0` (`logic ok`) và `app/main.rs` không có lỗi ngoài 8 lỗi Windows-only dự kiến.

---

### T3 — Phase 9 Pro Inspector UI Tab (`app/editor.rs`)
- **Mục tiêu:** Thêm tab **Pro** vào Inspector của `app/editor.rs` cho phép người dùng chỉnh trực tiếp các thuộc tính Phase 9.3/9.4 của clip đang chọn, ghi vào `ClipPro` có hỗ trợ Undo/Redo và song ngữ đầy đủ.
- **Scope (Owned Files):**
  - `app/editor.rs` (4380 dòng)
- **Không được sửa:** `app/sequence.rs`, `app/player.rs`, `app/mixer.rs`, `app/fonts.rs`, `app/stickers.rs`, `android/`, `docs/`.
- **Definition of Done (DoD):**
  - [ ] Có tab **Pro** riêng trong Inspector cho video/image/adjustment clip đang chọn (disabled/empty state rõ ràng khi chưa chọn clip hợp lệ).
  - [ ] Đầy đủ control cho:
    - **Blend Mode:** selector đủ các `BlendMode` supported trong `app/project.rs`.
    - **Mask:** `MaskKind` (None / Rect / Circle / Linear / ...), `invert`, `feather`, vị trí/kích thước/góc.
    - **Chroma Key:** toggle on/off, chọn màu key, `similarity`, `smoothness`, `spill`.
    - **LUT Strength:** chọn/gỡ file `.cube` (reuse parser `app/lut.rs`), slider `strength` (0..100%).
    - **Speed Ramp Presets:** các preset tốc độ chuẩn (ví dụ: Normal, Smooth Slow, Flash In, Hero, Montage) ánh xạ qua `app/ramp.rs` + nút Reset.
  - [ ] Toàn bộ label, tooltip, preset name, empty state dùng song ngữ `tr(vi, en)`.
  - [ ] Mọi chỉnh sửa cập nhật `ClipPro` qua cơ chế state/undo-redo hiện có của editor và kích hoạt preview refresh.
  - [ ] Layout không tràn/clipping ở kích thước cửa sổ mặc định và tối thiểu; 0 lỗi compile mới ngoài 8 lỗi Windows-only trên Linux.
- **Verification Commands:**
  ```bash
  # Kiểm tra song ngữ & symbol trong app/editor.rs
  rg -n "tr\(" app/editor.rs | tail -n 10
  # Compile-check app/main.rs
  rustc --edition 2024 --crate-type lib --emit=metadata -o /tmp/fc_main.rmeta app/main.rs
  rm -f /tmp/fc_main.rmeta
  # Chạy lại test_logic nếu có chỉnh interface
  rustc --edition 2024 -L /tmp app/test_logic.rs -o /tmp/test_logic && LD_LIBRARY_PATH=/tmp /tmp/test_logic
  rm -f /tmp/test_logic
  ```
- **Fix-Loop Protocol:** Sau khi sửa `app/editor.rs`, chạy compile-check + kiểm tra cân bằng ngoặc/bilingual + smoke-check event handler. Nếu phát sinh lỗi type/borrow/signature, fix ngay và re-test đến 100% pass.

---

### T4 — Audio Soft-Knee Peak Limiter & Magic-Byte Header Hardening
- **Mục tiêu:**
  1. Khắc phục hiện tượng clipping khi mix 4 track âm thanh bằng soft-knee peak limiter trong `app/mixer.rs`.
  2. Giảm I/O và bộ nhớ khi validate file font/sticker bằng cách chỉ đọc đúng **8 bytes header** thay vì `std::fs::read(...)` toàn bộ file trong `app/fonts.rs` và `app/stickers.rs`.
- **Scope (Owned Files):**
  - `app/mixer.rs` (160 dòng)
  - `app/fonts.rs` (109 dòng — hiện `std::fs::read(path)` ở dòng ~80)
  - `app/stickers.rs` (103 dòng — hiện `std::fs::read(p)` ở dòng ~79 trong `valid_png`)
- **Không được sửa:** `app/editor.rs`, `app/sequence.rs`, `app/player.rs`, `android/`, `docs/`.
- **Definition of Done (DoD):**
  - [ ] `app/mixer.rs` áp dụng soft-knee peak limiter sau bước cộng dồn track:
    - Tín hiệu nhỏ (dưới ngưỡng knee) giữ gần như tuyến tính/không méo.
    - Cộng 4 track full-scale không tạo giá trị `NaN`, `Inf`, hay vượt trần `[-1.0, 1.0]` (không hard-clip gắt).
    - Không cấp phát heap trong hot loop per-sample.
  - [ ] `app/fonts.rs` chỉ mở file và đọc đúng **8 bytes đầu** (cùng kiểm tra `metadata.len()` nếu cần sanity check kích thước tối thiểu) để validate magic header font, tuyệt đối không gọi `std::fs::read`.
  - [ ] `app/stickers.rs` (`valid_png`) chỉ mở file và đọc đúng **8 bytes đầu** so với `b"\x89PNG\r\n\x1a\n"` (kèm check `metadata.len() > 64`), tuyệt đối không gọi `std::fs::read`.
  - [ ] Xử lý an toàn file rỗng, file < 8 bytes, file hỏng/không tồn tại (trả `false`, không panic).
  - [ ] Có test xác nhận limiter chống clipping 4-track và magic-byte check đúng với file hợp lệ/hỏng/ngắn.
- **Verification Commands:**
  ```bash
  # Đảm bảo không còn std::fs::read trong app/fonts.rs và app/stickers.rs
  ! rg -n "std::fs::read\(" app/fonts.rs app/stickers.rs
  # Compile & chạy test_logic
  rustc --edition 2024 -L /tmp app/test_logic.rs -o /tmp/test_logic && LD_LIBRARY_PATH=/tmp /tmp/test_logic
  # Compile-check app/main.rs
  rustc --edition 2024 --crate-type lib --emit=metadata -o /tmp/fc_main.rmeta app/main.rs
  rm -f /tmp/test_logic /tmp/fc_main.rmeta
  ```
- **Fix-Loop Protocol:** Test → Fix → Re-test cho đến khi cả assertion limiter, assertion không dùng `std::fs::read`, `test_logic`, và compile-check đều pass 100%.

---

### T5 — Android v18 / Pro Parity (`FlickyProject.kt`, `EditorScreen.kt`) & Core Verification
- **Mục tiêu:** Đồng bộ schema `.flicky v18` và UI Pro Tool Sheet trên Android để mở/lưu/chỉnh sửa nhất quán với Desktop `FC_ABI = 20`.
- **Scope (Owned Files):**
  - `android/app/src/main/java/app/flickycut/FlickyProject.kt`
  - `android/app/src/main/java/app/flickycut/EditorScreen.kt`
  - `android/core/src/lib.rs` (verify; chỉ sửa nếu phát hiện bug thật sự khi audit parity)
- **Không được sửa:** `app/*.rs`, `platform/`, `docs/`.
- **Definition of Done (DoD):**
  - [ ] `FlickyProject.kt` đọc/ghi được các trường `.flicky v18` (`version = 18`, `BlendMode`, `Mask`, `ChromaKey`, `LutRef`, `Grade`, `SpeedRamp`, `AdjustmentLayer`) và giữ backward compatibility với project `v17` (mặc định hợp lý khi thiếu field).
  - [ ] `EditorScreen.kt` có **Pro tool sheet** cho phép thao tác các thông số Pro cơ bản (Blend Mode, Mask, Chroma Key, LUT strength, Speed Ramp presets) dùng theme `FlickyTheme.kt` và `Strings.kt`.
  - [ ] `NativeBridge.kt` giữ `EXPECTED_FC_ABI = 20` và `android/core/src/lib.rs` giữ `FC_ABI = 20` đồng bộ 100%.
  - [ ] Toàn bộ test Rust của `android/core` pass 100% và Gradle compile/build debug APK thành công.
- **Verification Commands:**
  ```bash
  cargo test --manifest-path android/core/Cargo.toml
  ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}" gradle -p android assembleDebug --no-daemon
  ```
- **Fix-Loop Protocol:** Mọi lỗi Kotlin compile, Gradle resource, hoặc `cargo test` fail phải được sửa ngay trong phạm vi T5 và chạy lại cả 2 lệnh đến khi 100% pass.

---

### T6 — Final Docs Sync (`README.md`, `README.vi.md`, `docs/roadmap.md`)
- **Mục tiêu:** Đồng bộ tài liệu người dùng và roadmap cho khớp chính xác với code đã ship (`FC_ABI = 20`, `.flicky v18`, Phase 9, Android CI).
- **Scope (Owned Files):**
  - `README.md`
  - `README.vi.md`
  - `docs/roadmap.md`
- **Không được sửa:** Code files (`app/`, `platform/`, `android/`, `.github/`).
- **Definition of Done (DoD):**
  - [ ] `README.md` và `README.vi.md` phản ánh đúng:
    - Trạng thái hiện tại: `FC_ABI = 20`, `.flicky v18`.
    - Các tính năng Phase 9 (Export Pro 4K/HEVC/24-25-50fps/audio-only/ETA, Pro Compositing: BlendMode/Mask/ChromaKey/SpeedRamp, Color Grading: `.cube` 3D LUT/Curves/HSL/Wheels, Pro Inspector).
    - Android companion app & 3 CI jobs (`build-and-test`, `android-core`, `android-apk`).
  - [ ] `docs/roadmap.md` cập nhật trạng thái hoàn thành của Phase 9 và Android parity, không còn thông tin lỗi thời mâu thuẫn với git history.
  - [ ] Nội dung `README.md` (English) và `README.vi.md` (Vietnamese) nhất quán về số liệu/tính năng.
  - [ ] Toàn bộ markdown link nội bộ đều hợp lệ (không dead link).
- **Verification Commands:**
  ```bash
  rg -n "FC_ABI|v18|Phase 9|android-apk|android-core" README.md README.vi.md docs/roadmap.md
  git diff --stat README.md README.vi.md docs/roadmap.md
  ```
- **Fix-Loop Protocol:** Kiểm tra chéo từng số liệu với `app/platform.rs`, `app/project.rs`, `.github/workflows/ci.yml`; nếu phát hiện sai lệch hoặc broken link, sửa ngay và chạy lại lệnh kiểm tra.

---

### T7 — Independent QA Verifier Audit, Commit/Push & 3/3 CI Green Watch
- **Mục tiêu:** Thực hiện kiểm định độc lập toàn bộ kết quả T2–T6, commit & push lên `main`, theo dõi tất cả 3 CI jobs cho đến khi xanh 3/3.
- **Scope (Owned Files):** Toàn bộ thay đổi đã tích hợp từ T2–T6 (chỉ sửa file liên quan khi CI hoặc QA audit phát hiện lỗi thật sự).
- **Definition of Done (DoD):**
  - [ ] QA audit độc lập xác nhận:
    - `test_logic` pass 100% (`logic ok`).
    - `android-core` (`cargo test --manifest-path android/core/Cargo.toml`) pass 100%.
    - `assembleDebug` (`gradle -p android assembleDebug --no-daemon`) `BUILD SUCCESSFUL`.
    - Link check trên `README.md`, `README.vi.md`, `docs/roadmap.md`, `docs/superpowers/specs/2026-12-31-master-execution-plan.md` không có dead relative links.
    - Không còn file tạm/scratch bị untracked trong repo.
  - [ ] `git diff` sạch sẽ, commit message rõ ràng, push thành công lên `main`.
  - [ ] Theo dõi GitHub Actions run mới nhất của `main`:
    - `build-and-test`: **SUCCESS**
    - `android-core`: **SUCCESS**
    - `android-apk`: **SUCCESS**
  - [ ] Nếu bất kỳ job nào fail: đọc log, fix nguyên nhân gốc, re-test local, commit & push lại, theo dõi CI lặp lại cho đến khi **3/3 GREEN**.
- **Verification Commands:**
  ```bash
  # 1. Local QA verification
  rustc --edition 2024 -L /tmp app/test_logic.rs -o /tmp/test_logic && LD_LIBRARY_PATH=/tmp /tmp/test_logic
  cargo test --manifest-path android/core/Cargo.toml
  ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}" gradle -p android assembleDebug --no-daemon
  rm -f /tmp/test_logic

  # 2. Git check & push
  git status -s
  git add -A && git commit -m "Complete Phase 9 wiring, Pro Inspector, audio limiter, Android v18 parity, and docs sync"
  git push origin main

  # 3. CI watch
  gh run list --branch main --limit 3
  gh run watch <RUN_ID> --exit-status
  ```
- **Fix-Loop Protocol:** Audit fail hoặc CI fail → xem log (`gh run view <RUN_ID> --log-failed`) → sửa nguyên nhân gốc → chạy lại local verification → commit/push → `gh run watch` lại cho đến khi **3/3 jobs xanh**.

---

## 4. Ma trận phụ thuộc & thứ tự thực thi

```text
T1 (Shipped @ 556fd9c)
 ├──► T2 (app/sequence.rs, app/player.rs)       [song song được]
 ├──► T3 (app/editor.rs)                        [song song được, sau khi chốt API T2]
 ├──► T4 (app/mixer.rs, app/fonts.rs, app/stickers.rs) [song song hoàn toàn]
 ├──► T5 (android/.../FlickyProject.kt, EditorScreen.kt) [song song hoàn toàn]
 └──► T6 (README.md, README.vi.md, docs/roadmap.md)     [chạy sau T2–T5 để số liệu khớp 100%]
                                                       │
                                                       ▼
                                          T7 (Independent QA -> Push -> 3/3 CI Green)
```

---

## 5. Tổng kết kiểm soát chất lượng (Release Gate)

Phát hành hoàn tất khi và chỉ khi:
- [ ] T1–T7 đều đạt `[DONE]`.
- [ ] `FC_ABI = 20` và `.flicky v18` đồng bộ xuyên suốt Desktop C++/Rust, Android Rust core, Kotlin app, và docs.
- [ ] `test_logic`, `android-core`, và `assembleDebug` đều pass 100% không warning nghiêm trọng.
- [ ] GitHub Actions `main` đạt **3/3 green** (`build-and-test`, `android-core`, `android-apk`).
