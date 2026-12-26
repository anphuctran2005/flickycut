# FlickyCut

[English](README.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | **한국어** | [日本語](README.ja.md)

[Rust](https://www.rust-lang.org)로 작성한 Windows 11용 경량 동영상 편집기입니다. 메모리를 적게 쓰고, 빠르고, 쓰기 쉬운 편집기를 목표로 합니다.

**상태:** 동영상을 잇고, 자르고, 나누고, 순서를 바꿀 수 있습니다. 속도, 음량, 색상을 조절하고, 사진을 넣고, 화면을 확대·이동·회전·자르기 하고, 동영상과 사진을 겹쳐 놓고, 키프레임으로 움직이게 하고, 장면 전환, 배경 음악, 자막을 넣어 MP4로 내보낼 수 있습니다. 지금까지는 NVIDIA GPU가 있는 PC 한 대에서만 테스트했습니다. 앱 화면은 영어와 베트남어를 지원합니다. Windows 설정에 맞춰 자동으로 선택되며, 위쪽 막대의 **VI / EN** 버튼으로 바꿀 수 있습니다. 아래에는 각 버튼의 영어 이름을 적었습니다.

**얼마나 가벼운가:** 같은 PC에서 같은 1분짜리 1080p60 동영상을 열었을 때 이 앱은 메모리를 약 80 MB 사용했고, CapCut은 약 1,940 MB, Concat은 372 MB, Cutlass는 321 MB를 사용했습니다. 세 앱은 기능이 훨씬 많으며, 저사양 PC에서는 아직 측정하지 않았습니다. [비교](docs/comparison.md)(베트남어)를 참고하세요.

## 사용법

동영상과 사진을 창으로 끌어다 놓으세요. 타임라인에서 클립을 끌면 위치가 바뀌고, 가장자리를 끌면 길이가 잘립니다.

- **장면 전환:** 두 클립 사이의 둥근 **+** 버튼을 누르면 디졸브가 추가됩니다. 다시 누르면 디졸브(**Dissolve**)나 검은 화면을 거치는 전환(**Through black**)을 고르고, 길이를 0.2~2초로 정하거나 삭제할 수 있습니다. 동영상 전체 길이는 변하지 않습니다.
- **사진:** JPEG, PNG, BMP, TIFF와 GIF의 첫 프레임을 지원합니다. 사진은 3초 길이로 들어가며, 가장자리를 끌어 줄이거나 늘릴 수 있습니다. PNG의 투명한 부분은 그대로 유지됩니다.
- **화면:** 미리보기에서 화면을 클릭하면 클립이 선택됩니다. 끌면 이동하고, 모서리를 끌면 크기가 바뀌고, 둥근 손잡이를 끌면 회전합니다. 동영상 아래의 **Picture**에는 슬라이더, 좌우·상하 반전, 화면 채우기(**Fill the frame**), 9:16과 1:1 같은 비율이 준비된 자르기(**Crop…**)가 있습니다.
- **레이어:** Media의 동영상이나 사진을 클립 바로 위로 끌어다 놓으면 클립 위에 겹쳐집니다. 동시에 두 개까지 표시할 수 있습니다. 클립이 바뀌어도 레이어의 시간은 그대로입니다. 좌우로 끌면 이동하고, 위아래로 끌면 줄이 바뀌고, 가장자리를 끌면 길이가 잘립니다.
- **색상:** 클립을 선택하고 동영상 아래의 **Colors**를 누르세요. 밝기, 대비, 채도, 색온도 슬라이더와 흑백, 따뜻하게, 차갑게, 선명하게의 네 가지 프리셋이 있습니다. **For all clips**은 모든 클립에 같은 색상을 적용합니다.
- **움직임:** 클립을 선택하고 **Play** 옆의 **◇** 버튼을 누르면 키프레임이 추가됩니다. 재생 헤드를 옮긴 뒤 화면을 이동·확대·회전하거나 색상을 바꾸면 그 자리에 키프레임이 자동으로 추가되고, 화면이 두 지점 사이에서 움직입니다. 각 슬라이더 옆의 작은 ◇는 그 슬라이더에만 적용됩니다. 타임라인에서 키프레임을 클릭하면 곡선(부드럽게, 넘쳤다 돌아오기, 스프링, 바운스 등 열 가지, 또는 핸들로 직접 조절)을 고를 수 있고, 끌면 이동하고, Delete 키로 삭제합니다.
- **자막:** **+ Title**를 누르면 재생 헤드 위치에 글자가 추가됩니다. 왼쪽 패널에서 내용을 입력하고, 화면 위의 글자를 끌어 위치를 정하세요. 최대 세 개를 동시에 표시할 수 있습니다. 타임라인에서 위아래로 끌면 트랙이 바뀌며, 위쪽 트랙이 아래쪽 트랙을 덮습니다.
- **음악:** 음악 파일(MP3, M4A, WAV 등)을 클립 아래 트랙으로 끌어다 놓으세요. 동영상을 놓으면 소리만 사용합니다. **Fade out**은 마지막 2초 동안 음악을 서서히 줄입니다.
- **자동 자막:** 위쪽 막대의 **Captions**를 누르면 베트남어 음성이 글자로 바뀌며, 수정하거나 옮기거나 지울 수 있습니다. Ctrl+Z 한 번으로 모두 취소됩니다. 다시 누르면 기존 자막을 바꿀지 둘 다 둘지 묻습니다. 직접 추가한 글자는 바뀌지 않습니다. 현재는 베트남어만 지원합니다. 처음 사용할 때 확인을 받은 뒤 GitHub에서 음성 인식 68 MB를 내려받고, 그 뒤로는 인터넷 없이 작동하며 소리는 PC 밖으로 나가지 않습니다. 틀린 단어가 있을 수 있고 문장 부호는 없으며, 인식하는 동안 메모리를 약 0.5 GB 사용합니다.
- **속도:** 클립을 선택하고 **Speed** 슬라이더를 끌어 0.25배에서 4배까지 조절하세요. 소리의 높낮이는 그대로 유지됩니다.
- **화면 비율:** 동영상 아래의 **16:9 / 9:16** 버튼으로 가로와 세로를 바꿉니다.

탐색이 느린 동영상은 앱이 미리보기용 경량 사본을 자동으로 만들며, 진행률은 위쪽 막대에 표시됩니다. 내보낼 때는 항상 원본을 사용합니다. 경량 사본과 썸네일은 `%LOCALAPPDATA%\FlickyCut\cache`에 최대 2 GB까지 저장되며, 언제든지 지워도 됩니다.

| 키 | 기능 |
|---|---|
| Space | 재생, 일시 정지 |
| Ctrl+B | 재생 헤드에서 나누기 |
| Delete, M | 선택 항목 삭제, 음소거 |
| Esc | 자막 입력 마치기 |
| Ctrl+Z, Ctrl+Y | 실행 취소, 다시 실행 |
| ←, → | 한 프레임 뒤로, 앞으로 |
| Ctrl+I, Ctrl+E | 파일 추가, MP4로 내보내기 |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | 저장, 다른 이름으로 저장, 열기, 새 프로젝트 |
| Ctrl+마우스 휠 | 타임라인 확대, 축소 |

## 빌드

Windows 11 x86-64와 [Rust](https://rustup.rs), 그리고 Visual Studio의 C++ 빌드 도구가 필요합니다. 테스트를 실행하려면 `PATH`에 `ffmpeg`가 있어야 하고, `numpy`가 설치된 Python도 필요합니다.

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # C++ 도구 모음을 내려받고 SHA-256 확인
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # out\flickycut.exe 생성
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # 설치 없이 실행되는 zip으로 묶기
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # 테스트용 미디어 생성
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # 테스트 실행
```

## 구조

| 폴더 | 내용 |
|---|---|
| `app/` | Rust로 작성한 앱 |
| `platform/` | `fc_platform.dll`: 창, Direct3D 11, Media Foundation, WASAPI |
| `tests/`, `tools/` | 테스트, 테스트용 미디어, 빌드 스크립트 |
| `docs/` | [설계](docs/superpowers/specs/2026-12-24-flickycut-design.md), 계획, 단계별 측정 결과 [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md), [5](docs/phase5-results.md) (베트남어) |

## 라이선스

이 프로젝트의 소스 코드는 [MIT 라이선스](LICENSE)를 따릅니다. Rust와 llvm-mingw는 따로 내려받으며 각자의 라이선스가 적용됩니다. 자동 자막은 [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)와 [베트남어 모델](https://huggingface.co/zzasdf/viet_iter3_pseudo_label)을 내려받으며, 둘 다 Apache-2.0입니다.
