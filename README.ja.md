# FlickyCut

[English](README.md) | [Tiếng Việt](README.vi.md) | [简体中文](README.zh-CN.md) | [한국어](README.ko.md) | **日本語**

[Rust](https://www.rust-lang.org) で書かれた、Windows 11 向けの軽量な動画編集ソフトです。メモリ使用量が少なく、速く、使いやすいことを目指しています。

**現状:** 動画の結合、カット、分割、並べ替え、速度・音量・色の調整、写真の挿入、画面の拡大縮小・移動・回転・切り抜き、トランジション・BGM・テキストの追加、MP4 への書き出しができます。動作確認は、今のところ NVIDIA GPU を搭載した PC 1 台のみです。アプリの画面は英語とベトナム語に対応しています。起動時に Windows の設定に合わせて選ばれ、上部のバーの **VI / EN** ボタンで切り替えられます。以下では各ボタンの英語表記を使います。

**軽さ:** 同じ PC で同じ 1 分間の 1080p60 動画を開いたとき、メモリ使用量は本アプリが約 80 MB、CapCut が約 1,940 MB、Concat が 372 MB、Cutlass が 321 MB でした。3 つのアプリのほうが機能ははるかに多く、低スペックの PC ではまだ測定していません。詳しくは[比較](docs/comparison.md)（ベトナム語）をご覧ください。

## 使い方

動画や写真をウィンドウにドラッグします。タイムラインでは、クリップをドラッグすると移動、端をドラッグするとトリミングできます。

- **トランジション:** 2 つのクリップの間にある丸い **+** ボタンを押すと、ディゾルブが追加されます。もう一度押すと、ディゾルブ（**Dissolve**）か黒を挟む切り替え（**Through black**）を選び、長さを 0.2～2 秒で設定したり、削除したりできます。動画全体の長さは変わりません。
- **写真:** JPEG、PNG、BMP、TIFF と、GIF の最初のフレームに対応しています。写真は 3 秒の長さで追加され、端をドラッグすると短くも長くもできます。PNG の透明な部分はそのまま残ります。
- **画面:** プレビューの画面をクリックすると、そのクリップが選ばれます。ドラッグで移動、角のドラッグで拡大縮小、丸いハンドルのドラッグで回転できます。動画の下の **Picture** には、スライダー、反転、画面いっぱいに広げる **Fill the frame**、9:16 や 1:1 などの比率を選べる切り抜き（**Crop…**）があります。
- **色:** クリップを選び、動画の下の **Colors** を押します。明るさ、コントラスト、彩度、色温度のスライダーと、白黒、暖色、寒色、鮮やかの 4 つのプリセットがあります。**For all clips** を押すと、すべてのクリップに同じ色を適用します。
- **テキスト:** **+ Title** を押すと再生ヘッドの位置に文字が追加されます。左のパネルで入力し、画面上の文字をドラッグして配置します。同時に 3 つまで表示できます。タイムラインで上下にドラッグするとトラックが変わり、上のトラックが手前に表示されます。
- **音楽:** 音楽ファイル（MP3、M4A、WAV など）をクリップの下のトラックにドラッグします。動画をドロップした場合は音声だけを使います。**Fade out** を押すと、最後の 2 秒でフェードアウトします。
- **自動字幕:** 上部のバーの **Captions** を押すと、ベトナム語の音声が文字になり、編集、移動、削除ができます。Ctrl+Z を 1 回押すとすべて取り消せます。もう一度押すと、置き換えるか両方残すかを確認します。自分で追加したテキストは置き換えられません。対応しているのは今のところベトナム語のみです。初回は確認のうえ、GitHub から音声認識 68 MB をダウンロードします。その後はオフラインで動作し、音声が PC の外に出ることはありません。誤認識があり、句読点は付きません。認識中はメモリを約 0.5 GB 使います。
- **速度:** クリップを選び、**Speed** スライダーを 0.25 倍から 4 倍の間で動かします。音の高さは変わりません。
- **画面比率:** 動画の下の **16:9 / 9:16** ボタンで横長と縦長を切り替えます。

シークが遅い動画については、プレビュー用の軽量コピーを自動で作成し、進み具合を上部のバーに表示します。書き出しには常に元の動画を使います。軽量コピーとサムネイルは `%LOCALAPPDATA%\FlickyCut\cache` に最大 2 GB まで保存され、いつでも削除できます。

| キー | 操作 |
|---|---|
| Space | 再生、一時停止 |
| Ctrl+B | 再生ヘッドの位置で分割 |
| Delete, M | 選択部分を削除、ミュート |
| Esc | テキストの入力を終える |
| Ctrl+Z, Ctrl+Y | 元に戻す、やり直す |
| ←, → | 1 フレーム戻る、進む |
| Ctrl+I, Ctrl+E | ファイルを追加、MP4 に書き出す |
| Ctrl+S, Ctrl+Shift+S, Ctrl+O, Ctrl+N | 保存、名前を付けて保存、開く、新規プロジェクト |
| Ctrl+マウスホイール | タイムラインの拡大、縮小 |

## ビルド

Windows 11 x86-64 と [Rust](https://rustup.rs)、Visual Studio の C++ ビルドツールが必要です。テストの実行には、`PATH` の通った `ffmpeg` と、`numpy` を入れた Python も必要です。

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup.ps1         # C++ ツールチェーンを取得し、SHA-256 を確認
powershell -ExecutionPolicy Bypass -File tools\build.ps1         # out\flickycut.exe を作成
powershell -ExecutionPolicy Bypass -File tools\package.ps1       # インストール不要の zip にまとめる
powershell -ExecutionPolicy Bypass -File tests\make-media.ps1    # テスト用メディアを作成
powershell -ExecutionPolicy Bypass -File tests\run.ps1           # テストを実行
```

## 構成

| フォルダー | 内容 |
|---|---|
| `app/` | アプリ本体（Rust で記述） |
| `platform/` | `fc_platform.dll`: ウィンドウ、Direct3D 11、Media Foundation、WASAPI |
| `tests/`, `tools/` | テスト、テスト用メディア、ビルドスクリプト |
| `docs/` | [設計](docs/superpowers/specs/2026-12-24-flickycut-design.md)、計画、各段階の測定結果 [1](docs/phase1-results.md), [2](docs/phase2-results.md), [3](docs/phase3-results.md), [4](docs/phase4-results.md), [5](docs/phase5-results.md)（ベトナム語） |

## ライセンス

このプロジェクトのソースコードは [MIT ライセンス](LICENSE) です。Rust と llvm-mingw は別途ダウンロードされ、それぞれのライセンスが適用されます。自動字幕は [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) と[ベトナム語モデル](https://huggingface.co/zzasdf/viet_iter3_pseudo_label)をダウンロードします。どちらも Apache-2.0 です。
