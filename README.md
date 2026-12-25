# rattle-edit

**English** | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [한국어](README.ko.md) | [日本語](README.ja.md)

A light video editor for Windows 11, written in [Rust](https://www.rust-lang.org). It aims to use little memory, be fast, and be easy to use.

**Status:** you can join, cut, split and reorder videos, change their speed, volume and colors, add transitions, background music and titles, and export to MP4. It has only been tested on one PC with an NVIDIA GPU so far. The app is in English and Vietnamese: it starts in the one that suits your Windows, and the **VI / EN** button in the top bar switches.

**How light:** with the same one-minute 1080p60 video open on that PC, it used about 80 MB of memory; CapCut used about 1,940 MB, Concat 372 MB and Cutlass 321 MB. They have many more features, and nothing has been measured on a slow PC yet. See [the comparison](docs/comparison.md) (in Vietnamese).

## Using it

Drag videos into the window. On the timeline, drag a clip to move it and drag its edges to trim it.

- **Transitions:** press the round **+** button between two clips to add a dissolve. Press it again to choose **Dissolve** or **Through black**, set a length of 0.2 to 2 seconds, or remove it. The length of the video stays the same.
- **Colors:** select a clip and press **Colors** under the video. There are sliders for brightness, contrast, saturation and warmth, and four presets: black and white, warm, cool, vivid. **For all clips** applies the colors to every clip.
- **Titles:** press **+ Title** to put text at the playhead, type in the panel on the left, and drag the text on the video to place it. Up to three titles can be on at once. On the timeline, drag a title up or down to change its lane; higher lanes are drawn on top.
- **Music:** drag music (MP3, M4A, WAV...) onto the lane below the clips. If you drop a video there, only its sound is used. **Fade out** fades the music out over its last 2 seconds.
- **Automatic captions:** press **Captions** in the top bar to turn Vietnamese speech into titles that you can edit, move or delete; one Ctrl+Z removes them all. The first time, it asks to download 68 MB of speech recognition from GitHub. After that it works offline, and your sound never leaves your PC. It gets some words wrong, writes no punctuation, and needs about 0.5 GB of memory while it listens.
- **Speed:** select a clip and drag the **Speed** slider, from 0.25x to 4x. The pitch of the sound stays the same.
- **Frame:** the **16:9 / 9:16** button under the video switches between landscape and portrait.

When a video is slow to seek in, the app makes a light copy of it for the preview and shows the progress in the top bar. Exports always use the original. Light copies and thumbnails are kept in `%LOCALAPPDATA%\RattleEdit\cache`, up to 2 GB, and can be deleted at any time.

| Key | Action |
|---|---|
| Space | Play, pause |
| Ctrl+B | Split at the playhead |
| Delete, M | Delete the selection, mute |
| Esc | Finish typing a title |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| ←, → | Back, forward one frame |
| Ctrl+I, Ctrl+E | Add videos, export to MP4 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | Save, save as, open, new project |
| Ctrl+mouse wheel | Zoom the timeline |

## Building

You need Windows 11 x86-64 and [Rust](https://rustup.rs) with Visual Studio's C++ build tools. The tests also need `ffmpeg` on the `PATH` and Python with `numpy`.

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # download the C++ toolchain and check its SHA-256
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # build out\rattleedit.exe
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # pack it into a zip that runs without installing
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # make the test media
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # run the tests
```

The project began in [Rattle](https://github.com/anthropics/rattle), a language made by Anthropic, using the [rattle-foundation](https://github.com/rattle-foundation/rattle) community's compiler for Windows. It moved to Rust on 2026-12-25 and no longer uses either. It is not affiliated with Anthropic.

## Layout

| Folder | Contents |
|---|---|
| `app/` | The app, written in Rust |
| `platform/` | `re_platform.dll`: window, Direct3D 11, Media Foundation, WASAPI |
| `tests/`, `tools/` | Tests, test media, build scripts |
| `docs/` | [Design](docs/superpowers/specs/2026-12-24-rattleedit-design.md), plans, and measurements for phases [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md) (in Vietnamese) |

## License

The source code is under the [MIT license](LICENSE). Rust and llvm-mingw are downloaded separately and have their own licenses. Automatic captions download [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and a [Vietnamese model](https://huggingface.co/zzasdf/viet_iter3_pseudo_label), both Apache-2.0.
