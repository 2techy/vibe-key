# Khắc phục lỗi gõ trên Windows

[English](../en/troubleshooting.md) · **Tiếng Việt** · [Tất cả hướng dẫn](README.md)

Mở một trang trắng trong Notepad và chọn đúng kiểu gõ đang dùng ở ứng dụng
gặp lỗi. Dùng bàn phím [gõ thử một từ](getting-started.md#gõ-thử-một-từ).
So sánh hai kết quả để biết nên kiểm tra phần nào.

## Gõ chữ không ra dấu

1. Mở VibeKey từ menu Start. Nhấp chuột phải vào biểu tượng ở khay hệ thống
   và chọn **Mở cài đặt**. Trong **Bộ gõ**, chọn **Tiếng Việt** và kiểm tra
   **Kiểu gõ**.
2. Nếu dùng VNI, hãy đặt dấu bằng hàng phím số phía trên các phím chữ.
   Các phím số ở bàn phím phụ vẫn nhập chữ số.
3. Nếu có bộ gõ tiếng Việt khác đang hoạt động, tạm tắt bộ gõ đó rồi thử lại
   với một bộ gõ duy nhất.
4. Nếu lỗi xuất hiện sau khi mở khóa Windows, chọn **Thoát VibeKey** ở khay
   hệ thống rồi mở lại. Kiểm tra cảnh báo trong **Hỗ trợ**.

## Chỉ một ứng dụng gặp lỗi

- Mở **Hồ sơ** và tìm tên tệp thực thi của ứng dụng. Hồ sơ có thể đặt riêng
  chế độ ngôn ngữ, gõ tắt và tự động viết hoa.
- So sánh ô soạn thảo thông thường với ô đang gặp lỗi trong cùng ứng dụng.
  Chẳng hạn, thanh địa chỉ trình duyệt có thể tự chọn phần gợi ý cuối từ.
- Nếu ứng dụng chạy với quyền quản trị, hãy thử cửa sổ có quyền thông thường
  khi có thể. Windows có thể chặn thao tác chèn chữ từ ứng dụng có quyền thấp hơn.
- Nếu lỗi chỉ xuất hiện ở một ô nhập, ghi rõ tên ô và lúc đó có đoạn văn bản
  nào đang được chọn hay không. Xem [giới hạn trên Windows](windows/runtime.md#giới-hạn).

## Phím tắt hoặc gõ tắt không hoạt động

| Hiện tượng | Cách kiểm tra |
| --- | --- |
| `Ctrl+Shift` không đổi chế độ | Thử đổi bằng biểu tượng ở khay hệ thống. Vào **Phím tắt**, kiểm tra tổ hợp đã gán, xem cảnh báo xung đột và thử tổ hợp khác. |
| `Esc` không khôi phục chữ | Gõ `as` bằng Telex rồi nhấn `Esc` ngay khi thấy **á**. Phím cách, phím điều hướng hoặc việc chuyển cửa sổ có thể kết thúc từ đang gõ. |
| `dc` không thành **được** | Bật **Gõ tắt**, kiểm tra xem còn quy tắc này không rồi nhấn phím cách sau `dc`. Toàn bộ từ hiển thị phải khớp. Kiểm tra cả hồ sơ ứng dụng. |
| Vẫn gõ tắt khi đã chuyển sang tiếng Anh | Gõ tắt hoạt động ở cả hai chế độ. Tắt tính năng này trong cài đặt chung hoặc hồ sơ ứng dụng. |

Nếu lỗi bắt đầu sau khi nhập danh sách gõ tắt, kiểm tra [từ khóa trùng hoặc
thừa khoảng trắng](settings.md#lưu-và-khôi-phục).

## Báo lỗi

[Tạo issue](https://github.com/2techy/vibe-key/issues) kèm phiên bản VibeKey,
kênh cài đặt, phiên bản Windows, ứng dụng, kiểu gõ, chuỗi phím, kết quả mong
muốn và kết quả thực tế. Ghi cả kết quả thử trong Notepad. Dùng ví dụ giả
lập để tránh lộ thông tin cá nhân. Nếu tạo [gói chẩn đoán](diagnostics.md),
hãy kiểm tra nội dung trước khi chia sẻ. Với vấn đề bảo mật, hãy
[liên hệ riêng](../../SECURITY.md).
