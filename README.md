# FlickyCut

**English** | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [한국어](README.ko.md) | [日本語](README.ja.md)

A light video editor for Windows 11, written in [Rust](https://www.rust-lang.org). It aims to use little memory, be fast, and be easy to use.

**Status:** you can join, cut, split, reorder, copy/paste, freeze and reverse videos, change their speed (plus `SpeedRamp` presets), volume (with a soft-knee peak limiter) and colors, add photos and stickers, scale, move, turn and crop the picture, lay up to four overlays over each other, animate all of that with keyframes, clip animations and motion blur, stack visual effects, add transitions, up to four audio tracks with microphone voiceover, styled animated titles with SRT import/export, and export **Pro** video up to **4K** across 16:9, 9:16, 1:1 or 4:5 (H.264 or HEVC with auto-detect & fallback, 24/25/30/50/60 fps, bitrate presets/slider, audio-only WAV/M4A/MP3, ETA & Open folder). **Phase 9 (9.1–9.4)** adds GPU optimizations (half-res Gaussian blur, preview `fx_cap`, RTV/staging caching, WARP & HW→SW decode fallback) and the Pro Compositing & Color core (`BlendMode`, `Mask`, `ChromaKey`, `AdjustmentLayer`, `.cube` 3D LUT, Curves 1D, HSL 8-band, Color Wheels, `SpeedRamp`) on project schema **`.flicky v18`** and **`FC_ABI = 20`**. An **Android companion app + NDK pure-Rust core** lives in `android/`, verified by a **3-job CI** pipeline (`build-and-test` on `windows-latest`, `android-core`, and `android-apk`). It has only been tested on one PC with an NVIDIA GPU so far. The app is in English and Vietnamese: it starts in the one that suits your Windows, and the **VI / EN** button in the top bar switches.

**How light:** with the same one-minute 1080p60 video open on that PC, it used about 80 MB of memory; CapCut used about 1,940 MB, Concat 372 MB and Cutlass 321 MB. They have many more features, and nothing has been measured on a slow PC yet. See [the comparison](docs/comparison.md) (in Vietnamese).

## Using it

Drag videos, photos, music, `.srt` subtitles or `.flicky` projects into the window, or start from the **Home Hub** to pick a frame ratio or reopen a recent project. On the timeline, drag a clip to move it, drag its edges to trim it, and **Ctrl+Click** multiple items to copy or delete them together.

- **Transitions:** press the round **+** button between two clips to add a dissolve. Press it again to pick from 12 transitions (dissolve, black, white flash, four-way slides with motion blur, zoom in/out, spin, blur dissolve, glitch), set a length of 0.2 to 2 seconds, apply **For all cuts**, or remove it. The length of the video stays the same.
- **Photos:** JPEG, PNG, BMP, TIFF and the first frame of a GIF. A photo is added for 3 seconds; pull its edges to make it shorter or longer. Transparent parts of a PNG stay transparent.
- **Picture:** click the picture in the preview to select its clip. Drag it to move it, a corner to scale it, the round handle to turn it. **Picture** under the video opens sliders, mirroring, **Fill the frame** and **Crop…**, which has ready-made shapes such as 9:16, 16:9, 1:1 and 4:5.
- **Layers & Stickers:** drag a video or photo from Media to just above the clips, or press **Sticker** to place one of 16 built-in Direct2D vector stickers (plus 14 optional on-demand 3D emoji stickers). Up to four overlay layers can be on at once. They support full transform, keyframes, clip animations and GPU effects; drag one sideways to move it, up or down to change its lane, and pull its edges to trim it.
- **Colors:** select a clip and press **Colors** under the video. There are sliders for brightness, contrast, saturation and warmth, and four presets: black and white, warm, cool, vivid. **For all clips** applies the colors to every clip.
- **Movement:** select a clip and press **Motion** under the video for 22 ready-made animations (in, out, loop) with adjustable length and per-clip **Blur** (true motion blur that follows the clip's path and speed). For finer control, press the **◇** button beside **Play** to set a keyframe, move the playhead, then move, scale, turn or recolor the picture: it gets another keyframe there and moves from one to the next. The small ◇ beside each slider does the same for that slider alone. On the timeline, click a keyframe to choose its curve (ten ready-made ones, such as smooth, overshoot, spring and bounce, or pull the handles), drag it to move it, and press Delete to remove it.
- **Effects:** select a clip or layer and press **FX** under the video to stack up to three GPU effects from 12 built-in shaders across Light (bloom, vignette, film grain, CAS sharpen), Lens (Gaussian blur, zoom blur, chromatic aberration, fisheye) and Style (glitch, VHS, camera shake, flash), each with its own strength slider and **For all clips**.
- **Titles & SRT:** press **+ Title** to put text at the playhead, type in the panel on the left, and drag the text on the video to place it. Customize fonts (8 quick Windows 11 Vietnamese-ready fonts, any installed system font, or 10 optional on-demand Google Fonts), bold/italic, alignment, outline stroke, drop shadow, rounded background box, text animations (including **Typewriter**), and word-level karaoke highlight. Use **Import / Export SRT** (or drop a `.srt` file into the window) to work with subtitle files. Up to three titles can be on at once; drag a title up or down to change its lane.
- **Music & Voiceover:** drag music (MP3, M4A, WAV...) onto the audio lanes below the clips — up to four audio tracks can play together. If you drop a video there, only its sound is used. Toggle **Fade in** and **Fade out**, use **Beats** to mark beats along the waveform for timeline snapping, or press **● Record** to capture microphone voiceover directly onto the timeline via WASAPI.
- **Automatic captions:** press **Captions** in the top bar to turn Vietnamese speech into titles (with word-level timings for karaoke highlight) that you can edit, move or delete; one Ctrl+Z removes them all. Press it again and the app asks whether to replace them or keep both; your own titles are never replaced. The first time, it asks to download 68 MB of speech recognition from GitHub. After that it works offline, and your sound never leaves your PC. It gets some words wrong, writes no punctuation, and needs about 0.5 GB of memory while it listens.
- **Speed, Freeze & Reverse:** select a clip and drag the **Speed** slider from 0.25x to 4x (pitch stays the same). Press **Freeze** to insert a 3-second still frame at the playhead, or **Reverse** to render a VFR-safe reversed copy (video and audio) in the background.
- **Frame:** the aspect button under the video (and in the Export dialog) switches between **16:9**, **9:16**, **1:1**, and **4:5**.

When a video is slow to seek in, the app makes a light copy of it for the preview and shows the progress in the top bar. Exports always use the original. Light copies and thumbnails are kept in `%LOCALAPPDATA%\FlickyCut\cache`, up to 2 GB, and can be deleted at any time.

| Key | Action |
|---|---|
| Space | Play, pause |
| Ctrl+B | Split at the playhead |
| Ctrl+C, Ctrl+V, Ctrl+D | Copy, paste, duplicate selection |
| Ctrl+Click | Multi-select items on the timeline |
| Delete, M | Delete the selection, mute |
| Esc | Finish typing a title |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| ←, → | Back, forward one frame |
| Ctrl+I, Ctrl+E | Add files, export to MP4 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | Save, save as, open, new project |
| Ctrl+mouse wheel | Zoom the timeline |

## Building

You need Windows 11 x86-64 and [Rust](https://rustup.rs) with Visual Studio's C++ build tools. The tests also need `ffmpeg` on the `PATH` and Python with `numpy`.

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # download the C++ toolchain and check its SHA-256
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # build out\flickycut.exe
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # pack it into a zip that runs without installing
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # make the test media
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # run the tests
```

## Layout

| Folder | Contents |
|---|---|
| `app/` | The app, written in Rust |
| `platform/` | `fc_platform.dll`: window, Direct3D 11, Media Foundation, WASAPI (`FC_ABI = 20`) |
| `android/` | Android companion app + NDK pure-Rust core (`android/core`) |
| `.github/` | 3-job GitHub Actions CI (`build-and-test`, `android-core`, `android-apk`) |
| `tests/`, `tools/` | Tests, test media, build scripts |
| `docs/` | [Roadmap](docs/roadmap.md), [design](docs/superpowers/specs/2026-12-24-flickycut-design.md), [Phase 9 design](docs/superpowers/specs/2026-12-31-phase9-design.md), [Android design](docs/superpowers/specs/2026-12-31-android-design.md), [master execution plan](docs/superpowers/specs/2026-12-31-master-execution-plan.md), plans, and measurements for phases [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md), [5](docs/phase5-results.md), [6](docs/phase6-results.md), [7](docs/phase7-results.md), [8](docs/phase8-results.md) (in Vietnamese) |

## License

The source code is under the [MIT license](LICENSE). Rust and llvm-mingw are downloaded separately and have their own licenses. Automatic captions download [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and a [Vietnamese model](https://huggingface.co/zzasdf/viet_iter3_pseudo_label), both Apache-2.0. Optional on-demand fonts come from [Google Fonts](https://fonts.google.com) (SIL Open Font License 1.1) and optional 3D stickers come from [Microsoft Fluent UI Emoji](https://github.com/microsoft/fluentui-emoji) (MIT).
