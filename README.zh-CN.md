# FlickyCut

[English](README.md) | [Tiếng Việt](README.vi.md) | **简体中文** | [한국어](README.ko.md) | [日本語](README.ja.md)

一款适用于 Windows 11 的轻量视频编辑器，使用 [Rust](https://www.rust-lang.org) 编写。目标是占用内存少、速度快、简单易用。

**状态：** 可以拼接、裁剪、拆分、排列、复制/粘贴、冻结和倒放视频，调整速度、音量和颜色，插入图片和贴纸，缩放、移动、旋转和裁剪画面，最多叠加四层画面，用关键帧、片段动画和运动模糊制作动效，叠加视觉特效，添加转场、最多四条音轨（支持麦克风配音）、带样式和动画的文字及 SRT 导入/导出，并导出 16:9、9:16、1:1 或 4:5 的 MP4。目前只在一台配备 NVIDIA 显卡的电脑上测试过。应用界面有英语和越南语，启动时根据 Windows 设置自动选择，也可以用顶栏的 **VI / EN** 按钮切换。下文使用各按钮的英语名称。

**有多轻量：** 在同一台电脑上打开同一段一分钟的 1080p60 视频，本应用约占用 80 MB 内存，CapCut 约 1,940 MB，Concat 372 MB，Cutlass 321 MB。这三款软件的功能要多得多，而且目前还没有在低配电脑上测量过。详见[对比](docs/comparison.md)（越南语）。

## 使用方法

把视频、图片、音乐、`.srt` 字幕或 `.flicky` 项目拖入窗口，或从 **Home Hub** 开始选择画面比例、打开最近项目。在时间线上，拖动片段可移动位置，拖动边缘可裁剪，**Ctrl+点击** 可多选项目一起复制或删除。

- **转场：** 点击两个片段之间的圆形 **+** 按钮，添加叠化效果。再次点击可从 12 种转场中选择（叠化、黑场、白闪、带运动模糊的四向滑动、放大/缩小、旋转、模糊叠化、故障），设置 0.2 到 2 秒的时长，点击 **For all cuts** 应用到所有切点，或将其删除。视频总时长不变。
- **图片：** 支持 JPEG、PNG、BMP、TIFF 以及 GIF 的第一帧。图片加入时为 3 秒，拖动边缘可缩短或延长。PNG 的透明部分会保留。
- **画面：** 在预览中点击画面即可选中片段。拖动画面可移动，拖动四角可缩放，拖动圆形手柄可旋转。视频下方的 **Picture** 提供滑块、镜像、铺满画面（**Fill the frame**）和裁剪（**Crop…**），裁剪有 9:16、16:9、1:1、4:5 等现成比例。
- **叠加层与贴纸：** 把视频或图片从 Media 拖到片段的正上方，或点击 **Sticker** 插入 16 种内置 Direct2D 矢量贴纸（外加 14 种可选的按需下载 3D 表情贴纸）。最多可同时显示四层，支持完整变换、关键帧、片段动画和 GPU 特效；左右拖动可移动，上下拖动可换轨道，拖动边缘可裁剪。
- **颜色：** 选中片段，点击视频下方的 **Colors**。可调节亮度、对比度、饱和度和冷暖，并有黑白、暖色、冷色、鲜艳四种预设。**For all clips** 会把颜色应用到所有片段。
- **运动：** 选中片段，点击视频下方的 **Motion** 可一键应用 22 种片段动画（入场、出场、循环）并调节时长，还可开启 **Blur**（按实际运动轨迹与速度生成的运动模糊）。如需精细控制，点击 **Play** 旁边的 **◇** 按钮添加关键帧，移动播放头，然后移动、缩放、旋转画面或调整颜色：该处会自动添加另一个关键帧，画面在两者之间运动。每个滑块旁边的小 ◇ 只对该滑块起作用。在时间线上点击关键帧可选择曲线（平滑、过冲、弹簧、弹跳等十种预设，也可拖动手柄自定义），拖动可移动，按 Delete 可删除。
- **特效：** 选中片段或叠加层，点击视频下方的 **FX**，可从 12 种内置着色器中最多叠加三种 GPU 特效，涵盖光线（发光、暗角、胶片颗粒、自适应锐化）、镜头（高斯模糊、缩放模糊、色差、鱼眼）和风格（故障、VHS、镜头抖动、闪光），均支持独立调节强度和 **For all clips**。
- **文字与 SRT：** 点击 **+ Title** 在播放头处添加文字，在左侧面板中输入内容，在画面上拖动文字可调整位置。可自定义字体（8 种支持越南语的 Windows 11 快捷字体、任意已安装系统字体，或 10 种可选的按需下载 Google Fonts）、粗体/斜体、对齐方式、描边、投影、圆角背景框、文字动画（含 **Typewriter** 打字机效果）以及逐词卡拉 OK 高亮。通过 **Import / Export SRT**（或直接拖入 `.srt` 文件）处理字幕文件。最多可同时显示三段文字；上下拖动可更换轨道。
- **音乐与配音：** 把音乐（MP3、M4A、WAV 等）拖到片段下方的音轨——最多可同时播放四条音轨。如果拖入的是视频，则只使用其声音。可开关 **Fade in** 和 **Fade out**，用 **Beats** 在波形上标出节拍以供时间线吸附，或点击 **● Record** 通过 WASAPI 直接将麦克风配音录制到时间线上。
- **自动字幕：** 点击顶栏的 **Captions**，可将越南语语音转成可编辑、移动或删除的文字（附带逐词时间戳用于卡拉 OK 高亮），按一次 Ctrl+Z 即可全部撤销。再次点击时，应用会询问是替换原有字幕还是两者都保留；你自己添加的文字不会被替换。首次使用时会先询问，再从 GitHub 下载 68 MB 的语音识别组件；之后无需联网，声音不会离开你的电脑。识别会有错字，没有标点，识别期间约占用 0.5 GB 内存。
- **速度、冻结与倒放：** 选中片段，拖动 **Speed** 滑块，范围为 0.25x 到 4x（音高保持不变）。点击 **Freeze** 可在播放头处插入 3 秒静帧，点击 **Reverse** 可在后台生成支持 VFR 的倒放副本（视频与音频）。
- **画面比例：** 视频下方的比例按钮（及导出对话框中）可在 **16:9**、**9:16**、**1:1** 和 **4:5** 之间切换。

如果某个视频定位较慢，应用会自动生成一份轻量副本用于预览，进度显示在顶栏。导出时始终使用原始视频。轻量副本和缩略图保存在 `%LOCALAPPDATA%\FlickyCut\cache`，最多占用 2 GB，可随时删除。

| 按键 | 功能 |
|---|---|
| Space | 播放、暂停 |
| Ctrl+B | 在播放头处拆分 |
| Ctrl+C, Ctrl+V, Ctrl+D | 复制、粘贴、复制副本 |
| Ctrl+点击 | 在时间线上多选 |
| Delete, M | 删除所选内容、静音 |
| Esc | 结束文字输入 |
| Ctrl+Z, Ctrl+Y | 撤销、重做 |
| ←, → | 后退、前进一帧 |
| Ctrl+I, Ctrl+E | 添加文件、导出 MP4 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | 保存、另存为、打开、新建项目 |
| Ctrl+鼠标滚轮 | 缩放时间线 |

## 构建

需要 Windows 11 x86-64，以及 [Rust](https://rustup.rs) 和 Visual Studio 的 C++ 生成工具。运行测试还需要 `PATH` 中有 `ffmpeg`，以及装有 `numpy` 的 Python。

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # 下载 C++ 工具链并校验 SHA-256
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # 生成 out\flickycut.exe
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # 打包成免安装的 zip
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # 生成测试素材
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # 运行测试
```

## 目录结构

| 目录 | 内容 |
|---|---|
| `app/` | 应用本身，使用 Rust 编写 |
| `platform/` | `fc_platform.dll`：窗口、Direct3D 11、Media Foundation、WASAPI |
| `tests/`, `tools/` | 测试、测试素材、构建脚本 |
| `docs/` | [路线图](docs/roadmap.md)、[设计文档](docs/superpowers/specs/2026-12-24-flickycut-design.md)、计划，以及各阶段的测量结果 [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md), [5](docs/phase5-results.md), [6](docs/phase6-results.md), [7](docs/phase7-results.md), [8](docs/phase8-results.md)（越南语） |

## 许可证

本项目源代码采用 [MIT 许可证](LICENSE)。Rust 和 llvm-mingw 需另行下载，各有其许可证。自动字幕会下载 [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 和一个[越南语模型](https://huggingface.co/zzasdf/viet_iter3_pseudo_label)，均采用 Apache-2.0 许可证。可选的按需字体来自 [Google Fonts](https://fonts.google.com)（SIL Open Font License 1.1），可选的 3D 贴纸来自 [Microsoft Fluent UI Emoji](https://github.com/microsoft/fluentui-emoji)（MIT）。
