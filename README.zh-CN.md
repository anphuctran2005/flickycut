# rattle-edit

[English](README.md) | [Tiếng Việt](README.vi.md) | **简体中文** | [한국어](README.ko.md) | [日本語](README.ja.md)

一款适用于 Windows 11 的轻量视频编辑器，使用 [Rust](https://www.rust-lang.org) 编写。目标是占用内存少、速度快、简单易用。

**状态：** 可以拼接、裁剪、拆分和排列视频，调整速度、音量和颜色，添加转场、背景音乐和文字，并导出 MP4。目前只在一台配备 NVIDIA 显卡的电脑上测试过。应用界面有英语和越南语，启动时根据 Windows 设置自动选择，也可以用顶栏的 **VI / EN** 按钮切换。下文使用各按钮的英语名称。

**有多轻量：** 在同一台电脑上打开同一段一分钟的 1080p60 视频，本应用约占用 80 MB 内存，CapCut 约 1,940 MB，Concat 372 MB，Cutlass 321 MB。这三款软件的功能要多得多，而且目前还没有在低配电脑上测量过。详见[对比](docs/comparison.md)（越南语）。

## 使用方法

把视频拖入窗口。在时间线上，拖动片段可移动位置，拖动边缘可裁剪。

- **转场：** 点击两个片段之间的圆形 **+** 按钮，添加叠化效果。再次点击可选择叠化（**Dissolve**）或经黑场过渡（**Through black**），设置 0.2 到 2 秒的时长，或将其删除。视频总时长不变。
- **颜色：** 选中片段，点击视频下方的 **Colors**。可调节亮度、对比度、饱和度和冷暖，并有黑白、暖色、冷色、鲜艳四种预设。**For all clips** 会把颜色应用到所有片段。
- **文字：** 点击 **+ Title** 在播放头处添加文字，在左侧面板中输入内容，在画面上拖动文字可调整位置。最多可同时显示三段文字。在时间线上向上或向下拖动文字可更换轨道，上方轨道会盖住下方轨道。
- **音乐：** 把音乐（MP3、M4A、WAV 等）拖到片段下方的轨道。如果拖入的是视频，则只使用其声音。**Fade out** 让音乐在最后 2 秒淡出。
- **自动字幕：** 点击顶栏的 **Captions**，可将越南语语音转成可编辑、移动或删除的文字，按一次 Ctrl+Z 即可全部撤销。目前只支持越南语。首次使用时会先询问，再从 GitHub 下载 68 MB 的语音识别组件；之后无需联网，声音不会离开你的电脑。识别会有错字，没有标点，识别期间约占用 0.5 GB 内存。
- **速度：** 选中片段，拖动 **Speed** 滑块，范围为 0.25x 到 4x。声音的音高保持不变。
- **画面比例：** 视频下方的 **16:9 / 9:16** 按钮可切换横屏或竖屏。

如果某个视频定位较慢，应用会自动生成一份轻量副本用于预览，进度显示在顶栏。导出时始终使用原始视频。轻量副本和缩略图保存在 `%LOCALAPPDATA%\RattleEdit\cache`，最多占用 2 GB，可随时删除。

| 按键 | 功能 |
|---|---|
| Space | 播放、暂停 |
| Ctrl+B | 在播放头处拆分 |
| Delete, M | 删除所选内容、静音 |
| Esc | 结束文字输入 |
| Ctrl+Z, Ctrl+Y | 撤销、重做 |
| ←, → | 后退、前进一帧 |
| Ctrl+I, Ctrl+E | 添加视频、导出 MP4 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | 保存、另存为、打开、新建项目 |
| Ctrl+鼠标滚轮 | 缩放时间线 |

## 构建

需要 Windows 11 x86-64，以及 [Rust](https://rustup.rs) 和 Visual Studio 的 C++ 生成工具。运行测试还需要 `PATH` 中有 `ffmpeg`，以及装有 `numpy` 的 Python。

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # 下载 C++ 工具链并校验 SHA-256
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # 生成 out\rattleedit.exe
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # 打包成免安装的 zip
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # 生成测试素材
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # 运行测试
```

本项目最初使用 Anthropic 创建的语言 [Rattle](https://github.com/anthropics/rattle) 编写，并采用 [rattle-foundation](https://github.com/rattle-foundation/rattle) 社区的 Windows 版编译器。自 2026-12-25 起已改用 Rust，不再使用这两者。本项目与 Anthropic 没有关联。

## 目录结构

| 目录 | 内容 |
|---|---|
| `app/` | 应用本身，使用 Rust 编写 |
| `platform/` | `re_platform.dll`：窗口、Direct3D 11、Media Foundation、WASAPI |
| `tests/`, `tools/` | 测试、测试素材、构建脚本 |
| `docs/` | [设计文档](docs/superpowers/specs/2026-12-24-rattleedit-design.md)、计划，以及各阶段的测量结果 [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md)（越南语） |

## 许可证

本项目源代码采用 [MIT 许可证](LICENSE)。Rust 和 llvm-mingw 需另行下载，各有其许可证。自动字幕会下载 [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 和一个[越南语模型](https://huggingface.co/zzasdf/viet_iter3_pseudo_label)，均采用 Apache-2.0 许可证。
