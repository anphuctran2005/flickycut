# Giai đoạn 6: chuyển động và hiệu ứng

Trạng thái: hướng đi và thứ tự đã duyệt 2026-12-26 ([lộ trình](../../roadmap.md)). Năm phần: keyframe; nhòe chuyển động và clip động; hiệu ứng; chuyển cảnh; bắt nhịp. Mỗi phần có test, số đo và commit riêng. Phần sau được thiết kế khi làm tới.

**Đạt khi (cả giai đoạn):** cùng một video ngắn theo nhạc dựng ở FlickyCut và CapCut, đặt cạnh nhau, người chủ dự án thấy bản FlickyCut đẹp hơn. Phát 1080p60 với ba hiệu ứng chồng nhau không bỏ khung trên máy phát triển.

## 1. Keyframe

**Dùng**
- Nút hình thoi cạnh mỗi thanh kéo trong bảng **Hình** và **Màu**, và một nút cạnh nút Phát cho cả bảng đang mở. Bấm: đặt keyframe tại đầu phát, bấm lại: bỏ.
- Thứ gì đã có keyframe thì sửa ở đâu, keyframe tự đặt ở đó; kéo trên khung xem trước cũng vậy. Thứ chưa có thì sửa cho cả clip như trước.
- Trên timeline, keyframe là chấm hình thoi ở mép dưới clip đang chọn: bấm để tới đó và mở bảng đường cong, kéo để dời, Delete để xóa.
- Bảng **Đường cong**: mười mẫu (đều, mượt, chậm đầu, chậm cuối, gắt, vọt quá, lấy đà, lò xo, nảy, giữ) và hai tay nắm để tự kéo; dùng được cho mọi keyframe của clip.

**Dữ liệu**
- `Clip.view` gồm hình, màu và keyframe. Keyframe đặt được cho vị trí, cỡ, góc, độ rõ, và từng thông số màu; góc tới 10 vòng.
- Thời điểm tính theo file gốc, không theo clip. Nhờ vậy cắt mép, tách, đổi tốc độ, dời clip đều giữ keyframe đúng chỗ trên hình mà không cần sửa gì.
- Giá trị giữa hai keyframe không làm tròn, để phóng chậm không giật từng nấc. Mép hình đang chuyển động được làm mịn.
- Một loại bước hoàn tác `SetViews` thay cho ba loại cũ. File project version 10.

**Đạt khi:** không có keyframe thì không đổi điểm ảnh nào; vị trí trong file xuất lệch không quá 0,5 điểm ảnh so với tính tay; tách hay đổi tốc độ không làm hình nhảy.

**Không làm trong phần này:** keyframe cho chữ (giai đoạn chữ), cho âm lượng và cho cắt khung.
