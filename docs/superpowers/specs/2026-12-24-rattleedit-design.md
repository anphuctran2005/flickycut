# RattleEdit: thiết kế giai đoạn 1 và 2

Ngày: 2026-12-24. Trạng thái: đã duyệt; giai đoạn 1 xong.

> **Cập nhật 2026-12-25: `app/` chuyển từ Rattle sang Rust.** Tài liệu này giữ nguyên như lúc viết; chỗ nào ghi Rattle thì nay là Rust. Kiến trúc và ranh giới DLL không đổi.
>
> **Vì sao lúc đầu dùng Rattle của rattle-foundation:** bản của Anthropic chỉ hỗ trợ Linux, còn bản cộng đồng tạo được file `.exe` cho Windows.
>
> **Vì sao chuyển:** trên Windows bản đó không chứng minh được gì, lại là bản preview chưa audit. Mã nguồn biên dịch được bằng Rust mà không phải sửa logic, vẫn đạt 28/28 test. Bộ nhớ riêng đã cấp phát giảm từ khoảng 1.090 MB xuống khoảng 217 MB, RAM thật dùng tương đương.
>
> **Giữ như cũ:** panic trên bất kỳ luồng nào cũng kết thúc tiến trình (`panic = "abort"`). Bản release có kiểm tra tràn số.

## 1. Mục tiêu

Trình sửa video cho Windows 11 x86-64, thao tác quen thuộc như CapCut, viết bằng Rattle, ưu tiên theo thứ tự: ít RAM, phản hồi nhanh, dễ dùng.

- **Giai đoạn 1 (thử nghiệm):** chứng minh Rattle mở được cửa sổ và phát video có tiếng bằng GPU. Đây là cổng đạt/không đạt.
- **Giai đoạn 2 (bản dùng được):** import, kéo thả, cắt, tách, ghép, undo, lưu project, xuất MP4.

Chưa làm trong hai giai đoạn này: nhiều track, chữ trên video, nhạc nền, đổi tốc độ, hiệu ứng, chuyển cảnh, video proxy, phụ đề tự động, HDR, tài khoản/đám mây. Không sao chép logo, icon, tài nguyên của CapCut. (Phụ đề tự động đã có từ 2026-12-25, xem `docs/captions-survey.md`.)

## 2. Ràng buộc đã biết

Theo tài liệu của `rattle-foundation/rattle` (v0.1.0-preview.2). Chưa kiểm chứng trên máy này; giai đoạn 1 sẽ kiểm chứng.

| Ràng buộc | Cách xử lý |
|---|---|
| Compiler là của bên thứ ba, chưa audit, chưa ký số | Cố định đúng một phiên bản, kiểm tra SHA-256, giữ bản zip gốc ngoài repo. Không tự nâng cấp |
| Chỉ gọi thẳng được 90 hàm Windows, không có hàm đồ họa | Mọi thứ khác đi qua một DLL, liên kết bằng `--image` |
| Windows không được gọi ngược vào hàm `extern "C"` của Rattle | DLL không có callback. Rattle luôn là bên gọi (polling hoặc hàm chờ) |
| Không có proof trên Windows | Dựa vào kiểm tra lúc chạy và test. Không quảng cáo app là "đã được chứng minh" |
| Panic kết thúc tiến trình ngay, không unwind | Tự lưu thường xuyên, ghi file kiểu nguyên tử |
| Lệnh test của `cargo-rattle` cần Linux | Test là một file `.exe` riêng, trả mã lỗi khác 0 khi hỏng |
| Mã Rattle dùng red zone, không có unwind data | DLL không ném exception qua biên, không dùng user APC trên luồng của Rattle |

## 3. Kiến trúc

```
rattleedit.exe (Rattle)                    re_platform.dll (C++ tối giản, API kiểu C)
  app      vòng lặp chính, lệnh              cửa sổ, chuột, phím, hộp thoại file
  ui       layout, widget, draw list   -->   Direct3D 11: vẽ draw list, compositor
  timeline model, thao tác, undo             DirectWrite: chữ
  playback lịch phát, đệm khung hình  -->    Media Foundation: giải mã, mã hóa
  audio    trộn tiếng                 -->    WASAPI: phát tiếng
  project  đọc/ghi file, tự lưu
  export   điều phối xuất file
```

DLL dùng C++ thay cho C thuần vì DirectWrite là API C++. Tắt exception và RTTI, chỉ dùng thư viện hệ thống. DLL **không chứa logic biên tập**: nếu một quyết định cần biết "clip" hay "timeline" là gì thì nó thuộc về Rattle.

### Ranh giới DLL

- Kiểu dữ liệu: số nguyên, `f32`, con trỏ, struct `repr(C)`. Không truyền `bool`; dùng `u32`.
- Tài nguyên là handle `u64` gồm chỉ số và số thế hệ, nên handle cũ bị từ chối thay vì gây lỗi bộ nhớ.
- Mỗi hàm trả `i32`: 0 là thành công, số âm là mã lỗi. `re_last_error` trả chuỗi UTF-8 chi tiết của luồng hiện tại.
- `re_abi_version` được gọi đầu tiên; sai phiên bản thì app thoát kèm thông báo.

| Nhóm | Hàm |
|---|---|
| Hệ thống | `re_abi_version`, `re_init`, `re_shutdown`, `re_last_error`, `re_memory_stats` |
| Cửa sổ | `re_wait_events` (chờ tới khi có sự kiện, timeout hoặc được đánh thức), `re_wake`, `re_open_dialog`, `re_save_dialog`, `re_message_box` |
| Vẽ | `re_frame_draw` (nhận draw list), `re_text_measure`, `re_text_raster`, `re_texture_create`, `re_texture_free` |
| Giải mã | `re_media_open`, `re_media_info`, `re_media_seek`, `re_media_read_video`, `re_media_read_audio`, `re_media_close`, `re_frame_release` |
| Âm thanh | `re_audio_open`, `re_audio_wait_write`, `re_audio_position`, `re_audio_stop` |
| Xuất | `re_export_begin`, `re_export_video`, `re_export_audio`, `re_export_finish`, `re_export_abort` |

## 4. Mô hình dữ liệu

- **Thời gian:** `i64`, 705.600.000 đơn vị mỗi giây. Con số này biểu diễn chính xác khung hình 24/25/30/60 fps, cả 23,976/29,97/59,94 fps, và mẫu âm thanh 44,1/48 kHz. Không dùng số thực cho thời gian. Chỉ làm tròn khi đổi sang đơn vị 100 ns của Media Foundation.
- **Media:** id, đường dẫn, kích thước, thời lượng, góc xoay, fps, có tiếng hay không.
- **Clip:** id, media id, `source_in`, `duration`, âm lượng gốc bật/tắt.
- **Track chính:** danh sách clip nối liền nhau. Vị trí bắt đầu được tính từ tổng thời lượng phía trước, nên không thể có khoảng trống hay chồng lấn.
- **Lệnh:** `Insert`, `Delete`, `Move`, `Trim`, `Split`, `SetMuted`. Mỗi lệnh có lệnh đảo ngược. Undo lưu lệnh chứ không lưu bản sao project, tối đa 500 bước. Một lần kéo chuột là một bước undo.

Track lưu trong một `Vec`. Cách này đủ cho vài nghìn clip; không dùng cấu trúc phức tạp hơn khi chưa đo thấy cần.

**File project** `.rtedit`: JSON có `version`, do bộ đọc/ghi nhỏ của app xử lý. Lưu đường dẫn tương đối và tuyệt đối tới media. Ghi vào file tạm, flush, rồi đổi tên đè lên. Tự lưu 2 giây sau thay đổi cuối vào file phục hồi riêng, không đè file người dùng. File media bị mất thì clip hiện "Thiếu file" và cho chọn lại.

## 5. Luồng xử lý

| Luồng | Việc |
|---|---|
| Chính | Sự kiện, giao diện, vẽ. Không đọc đĩa hay giải mã |
| Giải mã | Mở, seek và đọc trước khung hình |
| Âm thanh | Trộn tiếng, ghi vào WASAPI |
| Nền | Thumbnail, waveform, tự lưu; xuất file khi cần |

**Phát:** đồng hồ âm thanh là chuẩn; hình trễ thì bỏ khung, không để tiếng chờ hình. Không có tiếng thì phát im lặng để giữ một đồng hồ duy nhất. Khi gần hết clip, luồng giải mã mở sẵn clip kế tiếp.

**Tua:** mỗi yêu cầu có số thứ tự. Yêu cầu mới làm yêu cầu cũ hết hiệu lực, nên kéo nhanh không bị dồn việc. Hiện khung gần nhất có sẵn trước, khung chính xác sau.

**GPU:** một thiết bị D3D11 cho cả giải mã và vẽ, tránh chép khung hình giữa hai GPU. Mặc định là adapter 0; giai đoạn 1 đo cả Intel UHD lẫn RTX 3050. Truy cập immediate context được khóa bên trong DLL.

**Xuất:** MP4, H.264 + AAC, 1080p hoặc 720p, 30 hoặc 60 fps. Dùng cùng compositor với phần xem trước nên kết quả giống nhau. Ưu tiên bộ mã hóa phần cứng, không có thì chuyển sang phần mềm và báo cho người dùng. Trong lúc xuất, phần sửa bị khóa và có nút Hủy. Ghi file tạm, xong mới đổi tên.

## 6. Ngân sách tài nguyên

Đây là mục tiêu, **chưa đo**. RAM là private working set. Driver GPU tự chiếm RAM trong tiến trình, nên giai đoạn 1 đo mức nền này trước; nếu mục tiêu không thực tế, báo người dùng và chốt số mới.

| Hạng mục | Mục tiêu |
|---|---|
| Mở app tới khi dùng được | < 1 giây |
| RAM khi rảnh, project trống | < 80 MB |
| RAM khi sửa 1080p | < 300 MB |
| CPU khi rảnh | ~0%, không vẽ khi không có thay đổi |
| Đệm khung hình | Tối đa 8 khung hoặc 96 MB VRAM, tùy mức nào tới trước (1080p NV12 khoảng 3,1 MB/khung) |
| Đệm thumbnail và chữ | Tối đa 32 MB VRAM, bỏ mục lâu không dùng nhất |
| Cache trên đĩa | Tối đa 2 GB trong `%LOCALAPPDATA%\RattleEdit\cache` |
| Kích thước cài đặt | < 15 MB |

Mỗi bộ đệm có giới hạn cứng trong code và một test chứng minh nó không vượt quá.

## 7. Giao diện

```
+----------------------------------------------------------------+
| RattleEdit   Tên project      Hoàn tác  Làm lại      [Xuất]     |
+----------------------+-----------------------------------------+
| Media     [+ Thêm]   |                                         |
|  [ảnh]  [ảnh]        |              Xem trước                  |
|  [ảnh]  [ảnh]        |                                         |
|                      |      00:03.12 / 01:20.00   [Phát]       |
+----------------------+-----------------------------------------+
| Tách  Xóa  Tắt tiếng                          Thu phóng [---]  |
| 0s        5s        10s        15s                             |
| [ clip 1     ][ clip 2           ][ clip 3 ]                   |
+----------------------------------------------------------------+
```

- Giao diện tiếng Việt và tiếng Anh (từ 2026-12-25), nền tối, chữ rõ, hỗ trợ DPI cao. Hai câu viết cạnh nhau trong mã, `tr("Lưu", "Save")`, nên không thể thiếu bản dịch. Lần đầu mở, app chọn tiếng Việt nếu Windows dùng tiếng Việt, vùng là Việt Nam, hoặc vùng còn để mặc định là Mỹ mà múi giờ là Bangkok, Hà Nội, Jakarta. Lựa chọn của người dùng nằm trong `%LOCALAPPDATA%\RattleEdit\language`.
- Kéo file từ Explorer vào app. Project trống hiện đúng một lời mời: "Kéo video vào đây".
- Kéo clip để đổi chỗ, kéo mép để cắt, có hít (snap) vào đầu phát và mép clip.
- Phím tắt: `Space` phát/dừng, `Ctrl+B` tách, `Delete` xóa, `Ctrl+Z`/`Ctrl+Y`, `Ctrl+S`, mũi tên đi từng khung, `Ctrl`+lăn chuột để thu phóng.
- Mọi nút có tooltip kèm phím tắt.
- Giao diện vẽ kiểu immediate mode: trạng thái vào, draw list ra. Phần này là hàm thuần nên test được mà không cần cửa sổ.

## 8. Xử lý lỗi

| Tình huống | App làm gì |
|---|---|
| Codec không hỗ trợ (ví dụ HEVC khi Windows thiếu extension) | Nói rõ tên codec và cách khắc phục; các file khác vẫn được thêm |
| File hỏng giữa chừng | Giữ khung cuối, đánh dấu clip, không thoát |
| Mất thiết bị GPU | Tạo lại thiết bị và texture; thất bại thì lưu phục hồi và báo |
| Đổi hoặc rút tai nghe | Mở lại thiết bị âm thanh mặc định |
| Hết đĩa khi xuất | Xóa file tạm, báo lỗi, giữ nguyên project |
| App chết đột ngột | Lần mở sau hỏi có khôi phục bản tự lưu không |

Video quay dọc phải xoay đúng, và video fps thay đổi (thường gặp ở điện thoại) phải phát theo timestamp chứ không theo số khung.

## 9. Kiểm thử

- **Logic (timeline, thời gian, project, UI):** test viết trước code. Test ngẫu nhiên có seed: hàng nghìn lệnh, kiểm tra bất biến sau mỗi lệnh, rồi undo toàn bộ phải về đúng trạng thái đầu.
- **DLL:** chương trình test C++ riêng, không cần Rattle, để biết lỗi nằm ở bên nào.
- **Media:** file mẫu tạo bằng FFmpeg có sẵn trên máy (chỉ dùng khi phát triển), có số khung in trên hình. Gồm 30 fps, 29,97 fps, fps thay đổi, xoay 90°, không tiếng, file bị cắt cụt.
- **Xuất:** dùng `ffprobe` kiểm tra thời lượng, số khung, codec; lệch hình/tiếng không quá 40 ms.
- **Hiệu năng:** script đo thời gian mở, RAM, CPU, khung bị bỏ; lưu kết quả để phát hiện thụt lùi.

## 10. Giai đoạn 1: tiêu chí đạt/không đạt

Theo thứ tự, việc rủi ro nhất làm trước:

1. `hello.exe` build và chạy bằng compiler đã cố định phiên bản.
2. Rattle gọi DLL: số, struct, slice, `f32`, từ luồng chính và luồng phụ; 10 triệu lần gọi không lỗi.
3. Cửa sổ mở, đổi kích thước, vẽ hình và chữ tiếng Việt, đóng sạch. Không hiện cửa sổ console thừa; nếu linker luôn tạo app console thì script build sửa trường subsystem trong PE header.
4. Phát một video 1080p60 dài 10 phút có tiếng: bỏ dưới 0,5% khung, lệch hình/tiếng dưới 40 ms, RAM không tăng dần.
5. Tua ngẫu nhiên 500 lần: trung vị dưới 100 ms với file mẫu có keyframe mỗi 1 giây, không crash.
6. Có bảng số đo RAM, thời gian mở và so sánh hai GPU.

**Dừng và hỏi người dùng** nếu bước 1 hoặc 2 thất bại vì lỗi compiler không có cách tránh hợp lý, hoặc bước 4 không đạt sau khi đã tìm ra nguyên nhân. Phương án dự phòng là hướng C (vỏ Rust, lõi Rattle); DLL và file test dùng lại được.

## 11. Giai đoạn 2: định nghĩa hoàn thành

Người chưa đọc hướng dẫn có thể thêm 3 video, đổi thứ tự, cắt đầu/cuối, tách và xóa một đoạn, hoàn tác, lưu, mở lại và xuất MP4 phát được trong trình phát mặc định của Windows. Mọi test ở mục 9 đạt, và số đo ở mục 6 (hoặc số đã chốt lại sau giai đoạn 1) được thỏa mãn.

## 12. Cấu trúc thư mục

```
app/       mã Rattle: main, ui, timeline, playback, audio, project, export
platform/  re_platform.dll và chương trình test của nó
tests/     test logic, script tạo file mẫu, script đo hiệu năng
tools/     build.ps1, lấy compiler và kiểm tra SHA-256
docs/      thiết kế và kế hoạch
```

Bộ công cụ biên dịch C++ là llvm-mingw, bản giải nén không cần cài vào hệ thống. Compiler Rattle và llvm-mingw đặt trong `%LOCALAPPDATA%\RattleEdit-dev` ở ổ C, vì ổ D chỉ còn khoảng 15 GB, và không đưa vào repo.
