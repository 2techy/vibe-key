# Phím tắt trên Windows

[English](../../en/windows/shortcuts.md) · **Tiếng Việt**

Mở **Cài đặt → Phím tắt** để đổi tổ hợp phím điều khiển VibeKey. Nếu muốn
thay một cụm ký tự bằng văn bản dài hơn, xem [Gõ tắt](../text-expansion.md).

## Cấu hình và giá trị mặc định

| Trường trong `hotkeys` | Mặc định | Tác dụng |
| --- | --- | --- |
| `switch_language` | `Ctrl+Shift` | Chuyển giữa chế độ gõ tiếng Việt và tiếng Anh |
| `open_settings` | `Ctrl+Alt+V` | Mở hoặc đưa cửa sổ Cài đặt lên trước |
| `restore_raw` | `Escape` | Khôi phục chuỗi phím gốc của từ đang gõ |
| `master_switch` | `Disabled` | Dành riêng, không đăng ký và không hiển thị |
| `quick_disable` | `Ctrl+Alt+D` | Dành riêng, không đăng ký và không hiển thị |

Trang Chung cũng cho sửa phím mở Cài đặt. Trang Bộ gõ cho sửa phím đổi
ngôn ngữ và khôi phục phím gốc. Các trang dùng chung một `HotkeyConfig`.

Trong phần chi tiết **Khôi phục phím gốc** của trang Bộ gõ có tùy chọn
**Khôi phục thông minh**. Khi bật, tính năng tự giữ nguyên địa chỉ email,
đường dẫn và tên biến mã được nhận diện. Tùy chọn này mặc định tắt và hoạt
động độc lập với phím tắt Khôi phục phím gốc, vốn khôi phục thủ công từ đang
ghép.

Mỗi trường nhận một trong các dạng sau.

- `Disabled` để tắt.
- Một hoặc nhiều phím bổ trợ Ctrl, Alt, Shift, Win.
- Một phím chính, có thể kèm phím bổ trợ. Phím chính gồm A–Z, 0–9, Space,
  Escape và F1–F12.

`vibekey-settings` chuẩn hóa chữ cái thành chữ hoa và sắp phím bổ trợ theo
thứ tự cố định. Trường bị thiếu nhận giá trị mặc định. Tổ hợp sai cú pháp
hoặc trùng với tổ hợp khác đang bật sẽ không qua bước kiểm tra. Quy tắc
chống trùng áp dụng cho cả hai trường dành riêng.

## Ghi và lưu phím tắt

1. Mở hộp thoại chỉnh sửa, nhấn tổ hợp mong muốn rồi nhả hết các phím.
   Gõ tổ hợp khác để thay bản nháp. Phím không hỗ trợ bị chặn và giữ nguyên
   bản nháp. Có thể chọn Escape làm phím chính.
2. Dùng Đặt lại để khôi phục mặc định hoặc Xóa để tắt. Hai thao tác này chỉ
   sửa bản nháp.
3. Chọn Lưu để cập nhật cấu hình hợp lệ. Hủy, đóng hộp thoại hoặc chuyển
   trang sẽ bỏ bản nháp và kết thúc ghi.

`shell::shortcut_recorder` quản lý hộp thoại và bản nháp. Cài đặt dùng hook
của tiến trình thường trú. Các thông điệp Windows đã đăng ký gồm
`VibeKey.Shortcut.RecordingStart.v1`, `VibeKey.Shortcut.RecordingCancel.v1`
và `VibeKey.Shortcut.RecordingComplete.v1`. Kết quả mã hóa phím bổ trợ trong
`WPARAM` và mã phím ảo trong `LPARAM`. Mã phím bằng 0 biểu thị tổ hợp chỉ có
phím bổ trợ. Cả hai bằng 0 biểu thị hủy.

Trong lúc ghi, hook chặn các lượt nhấn và nhả, tạm bỏ qua xử lý văn bản và
phím tắt sản phẩm. Hệ thống hủy ghi khi đổi cửa sổ hoặc phiên Windows, nạp
lại cấu hình hoặc tắt tiến trình thường trú. Nếu không gửi được yêu cầu bắt
đầu, hộp thoại báo lỗi. Gửi thành công không đảm bảo tiến trình nhận hỗ trợ
giao thức. Dùng hai tiến trình cùng bản dựng khi kiểm thử.

## Kiểm tra xung đột

Xung đột nội bộ chặn Lưu. Với tổ hợp có cả phím bổ trợ và phím chính, cửa
sổ Cài đặt còn thử `RegisterHotKey` rồi gọi ngay `UnregisterHotKey` nếu thành
công. Lỗi `ERROR_HOTKEY_ALREADY_REGISTERED` chỉ tạo cảnh báo. VibeKey dùng
hook mức thấp nên tổ hợp đã đăng ký với Windows vẫn có thể hoạt động.

Phép thử chỉ có giá trị tại thời điểm kiểm tra. Nó không xác định ứng dụng
đang dùng tổ hợp, không phát hiện phím tắt nội bộ của từng ứng dụng hay
hook khác như Keyboard Manager và AutoHotkey. Tổ hợp chỉ gồm phím bổ trợ,
phím đơn và `Disabled` nằm ngoài phạm vi kiểm tra của Windows.

## Xử lý trong tiến trình thường trú

Khi nạp cấu hình, `HotkeyChord::from_binding` chuyển tổ hợp hợp lệ sang mã
phím ảo và `HotkeyManager` tạo lại các bộ so khớp. Sau khi loại sự kiện do
VibeKey tạo, hook xử lý theo thứ tự sau.

1. Chuyển sự kiện cho bộ ghi nếu đang ghi.
2. Chặn lượt nhả tương ứng với lần nhấn đã bị chặn.
3. Cập nhật trạng thái bàn phím vật lý một lần.
4. Cho các bộ so khớp cùng quan sát sự kiện. Nếu nhiều bộ kích hoạt, chọn
   thao tác đầu tiên theo thứ tự đăng ký.
5. Phân loại phím để gõ nếu không khớp hoặc không có văn bản để khôi phục.

Tổ hợp có phím chính kích hoạt ở lần nhấn đầu tiên và chặn cả lần nhả tương
ứng khi thực thi. Giữ phím không kích hoạt lại. Với tổ hợp chỉ gồm phím bổ
trợ như `Ctrl+Shift`, ứng dụng vẫn nhận phím. Thao tác kích hoạt một lần khi
nhả phím đầu tiên sau khi giữ đủ tổ hợp. Thêm phím khác sẽ hủy chờ. Đổi cửa
sổ hoặc nạp lại cấu hình cũng xóa trạng thái chờ.

`InlinePrefix` giữ nguyên từ đang gõ khi tổ hợp vẫn có thể khớp lệnh khôi phục.
Ví dụ, với `Ctrl+Alt+R`, nhấn Ctrl chưa xóa từ. Nếu tiếp tục bằng Ctrl+C,
phím C vẫn làm mất ngữ cảnh. `InputPipeline::try_restore_raw()` chuyển phép
sửa qua `HookAdapter` ngay trong hook nếu còn từ để khôi phục. Escape
không khớp sẽ xóa ngữ cảnh và đi tiếp tới ứng dụng.

Vòng lặp thông điệp xử lý việc mở Cài đặt và đổi ngôn ngữ. Nếu có hồ sơ ứng
dụng, thay đổi chỉ có hiệu lực đến lần đổi cửa sổ tiếp theo. Nếu không có,
VibeKey áp dụng chế độ chung sau khi lưu thành công.

## Kiểm tra

Chạy kiểm thử các gói settings, input, runtime Windows và UI, rồi chạy
`just check-runtime`, `just lint` và `just ci-fast`. Kiểm tra thủ công cả tổ hợp
còn trống và đã đăng ký, tổ hợp có Win, Escape, tổ hợp chỉ có phím bổ trợ,
ghi liên tiếp, lưu và nạp lại, chuyển cửa sổ và khôi phục trong ứng dụng đích.

Xem [Runtime gõ](runtime.md), [Giao diện Windows](ui-foundation.md) và
[Cài đặt](../settings.md).
