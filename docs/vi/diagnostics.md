# Chẩn đoán trên máy

[English](../en/diagnostics.md) · **Tiếng Việt**

VibeKey mặc định tắt ghi nhật ký. Bật chẩn đoán trong Cài đặt khi cần theo dõi
hoạt động của tiến trình thường trú hoặc cửa sổ Cài đặt. Dữ liệu ở trên máy
cho đến khi bạn chia sẻ. Tắt ghi nhật ký vẫn giữ các tệp có sẵn.

## Tạo báo cáo

1. Trong **Hỗ trợ**, bật **Dữ liệu chẩn đoán**, thực hiện lại thao tác gây lỗi và ghi nhớ thời điểm cùng tên
   ứng dụng.
2. Mở trang Hỗ trợ. Kiểm tra cảnh báo về tiến trình thường trú, hook hoặc chèn
   văn bản. VibeKey chỉ đọc trạng thái tương thích gần nhất và không gửi phím
   thử vào ứng dụng.
3. Chọn **Tạo gói** rồi chọn nơi lưu tệp ZIP. Kiểm tra xem `logs/` có bản ghi trong khoảng
   thời gian cần tìm hay không. Nếu ZIP chỉ có `manifest.json`, báo cáo không
   chứa sự kiện nào. Dùng chức năng mở thư mục chẩn đoán để kiểm tra xem có
   bản ghi trên máy hay không.
4. Kiểm tra báo cáo trước khi chia sẻ. Bạn có thể tắt ghi nhật ký và xóa dữ
   liệu chẩn đoán trên trang Hỗ trợ. Các tệp ZIP đã xuất cần được quản lý riêng.

Bộ lọc báo cáo có thể bỏ qua bản ghi khi tên phiên bản Windows có dạng
`25H2 (build 26200.8894)`. Báo cáo trống chưa đủ để kết luận tính năng ghi
nhật ký đã tắt. Tránh chia sẻ nhật ký chưa lọc.

## Quyền riêng tư và nội dung báo cáo

Lược đồ sự kiện không có trường lưu phím đã gõ, văn bản gốc hoặc đã xử lý,
nội dung gõ tắt, bộ nhớ tạm, tiêu đề cửa sổ, dòng lệnh hay đường dẫn đầy đủ.
Sự kiện tương thích có thể cho biết ứng dụng đang dùng qua tên tệp thực thi và
lớp cửa sổ. Các trường khác gồm kiến trúc tiến trình, trạng thái giả lập, chế
độ nhập, kiểu gõ và cách chèn văn bản. Sự kiện vận hành phản ánh tình trạng
hook và kết quả chèn văn bản.

Khi xuất báo cáo, VibeKey đọc từng bản ghi JSONL, chọn lược đồ 2, kiểm tra
siêu dữ liệu rồi ghi lại các bản ghi đạt yêu cầu dưới `logs/` theo thứ tự
đường dẫn. Tệp không có bản ghi đạt yêu cầu sẽ bị bỏ qua. Tên định danh ứng
dụng không được chứa dấu phân cách đường dẫn, ký tự điều khiển hoặc vượt quá
giới hạn độ dài. Tệp mô tả trong ZIP ghi phiên bản ứng dụng, nền tảng, kênh
phân phối, thời điểm tạo, phiên bản lược đồ và mã chính sách riêng tư.
VibeKey không tải báo cáo lên mạng hay thu thập bản kết xuất bộ nhớ khi gặp lỗi.

## Lưu trữ và dọn dẹp

Windows lưu nhật ký ở `%APPDATA%\VibeKey\diagnostics`. Mỗi tiến trình ghi
tệp JSONL riêng trong thư mục theo ngày UTC. Tên tệp gồm vai trò tiến trình,
giờ UTC và mã tiến trình. VibeKey đổi tệp khi sang ngày mới và đánh số phần
tiếp theo trước khi tệp vượt khoảng 4 MiB.

Khi bắt đầu ghi và khi đổi tệp, VibeKey xóa tệp `.jsonl` cũ hơn bảy ngày.
Nếu tổng dung lượng vượt 12 MiB, VibeKey xóa từ tệp cũ nhất cho đến khi còn
tối đa 10 MiB. Tác vụ dọn dẹp và xóa nhật ký áp dụng cho cả thư mục con lẫn
định dạng cũ và xóa thư mục trống. Dung lượng có thể tạm vượt giới hạn giữa
hai lần kiểm tra.

## Đọc sự kiện

Thành phần thực hiện thao tác tạo sự kiện có kiểu tương ứng. Ví dụ sau thể
hiện một lần áp dụng cấu hình thành công.

```json
{
  "domain": "settings",
  "operation": "apply",
  "state": "succeeded"
}
```

Các trường tùy chọn gồm `target`, `reason`, `reset_reason` và `compatibility`.
Bản ghi bao quanh sự kiện chứa phiên bản lược đồ và ứng dụng, thời điểm UTC
và Unix, hệ điều hành, kiến trúc, vai trò và mã tiến trình, thời điểm bắt đầu
ghi, số thứ tự và tổng số sự kiện bị bỏ qua do hàng đợi đầy.

Mỗi bộ ghi có hàng đợi tối đa 256 mục. Nơi phát sự kiện không phải chờ hàng
đợi trống. Luồng nền yêu cầu ghi dữ liệu từ bộ đệm sau 64 bản ghi, sau một
giây không có sự kiện, khi đổi tệp hoặc dừng ghi. Các lần xóa ngữ cảnh thành
công do chuột và điều hướng có giới hạn tần suất riêng theo từng lý do. Khi
bật lại chẩn đoán, cùng một tiến trình có thể bắt đầu phiên ghi mới.

Xem [Cài đặt](settings.md) và [Runtime Windows](windows/runtime.md) về phiên
bản cấu hình và ngữ cảnh ứng dụng liên quan.
