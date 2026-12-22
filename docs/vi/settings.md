# Cài đặt và đồng bộ giữa các tiến trình

[English](../en/settings.md) · **Tiếng Việt**

Dùng cửa sổ Cài đặt để thay đổi tùy chọn. Trên Windows, tiến trình thường trú
và Cài đặt dùng chung tệp `%APPDATA%\VibeKey\settings.yaml`. Tệp này và các
bản sao lưu có thể chứa nội dung gõ tắt riêng tư và đường dẫn ứng dụng.
Hãy kiểm tra trước khi chia sẻ.

## Cấu trúc YAML

Ví dụ sau dùng lược đồ phiên bản 1 và các giá trị mặc định. Khi bạn lưu trong
Cài đặt, VibeKey tăng `revision` và yêu cầu tiến trình thường trú nạp lại.
Nếu bạn chỉ sửa tệp, tiến trình đang chạy sẽ không nhận được thông báo.

```yaml
schema_version: 1
revision: 1
general:
  start_with_windows: false
  restore_previous_state: true
  show_settings_on_startup: true
  auto_check_updates: true
appearance:
  theme: System
  app_language: System
  accent_color: Blue
  tray_icon_style: Fluent
  show_tray_status: true
input:
  language_mode: Vietnamese
  encoding: Unicode
  typing_method: Telex
  tone_placement: Traditional
  auto_capitalize: false
  smart_restore: false
diagnostics:
  enabled: false
hotkeys:
  master_switch: Disabled
  switch_language: Ctrl+Shift
  open_settings: Ctrl+Alt+V
  restore_raw: Escape
  quick_disable: Ctrl+Alt+D
text_expansion_enabled: false
text_expansions:
  - { shortcut: dc, value: được }
  - { shortcut: ko, value: không }
  - { shortcut: tg, value: thời gian }
  - { shortcut: vs, value: với }
app_profiles: []
```

Các trường bị bỏ qua nhận giá trị mặc định. Để xóa hết quy tắc, đặt
`text_expansions: []`. Để chuyển quy tắc sang máy khác, dùng chức năng
[nhập bảng gõ tắt](text-expansion.md).

| Tùy chọn | Giá trị hoặc tác dụng |
| --- | --- |
| `general.start_with_windows` | Phản ánh trạng thái đăng ký khởi động. Thay đổi trong Cài đặt để Windows xác nhận kết quả. |
| `general.show_settings_on_startup` | Mở Cài đặt khi khởi chạy nếu tiến trình gõ chưa chạy. |
| `general.restore_previous_state` | Có lưu trong tệp, nhưng trình khởi chạy và tiến trình gõ không đọc cờ này để quyết định hành vi. |
| `general.auto_check_updates` | Bật kiểm tra cập nhật nền. Xem [khởi động và cập nhật](windows/runtime.md#khởi-động-và-cập-nhật). |
| `appearance.theme` | `System`, `Light`, `Dark` |
| `appearance.app_language` | `System`, `English`, `Vietnamese` cho giao diện |
| `appearance.accent_color` | `Blue`, `Purple`, `Green`, `Orange`, `Red` |
| `appearance.tray_icon_style` | `Fluent`, `Classic` |
| `input.language_mode` | `Vietnamese` hoặc `English` cho chế độ gõ |
| `input.encoding` | `Unicode` |
| `input.typing_method` | `Telex`, `SimpleTelex`, `VNI` |
| `input.tone_placement` | `Traditional` (`hòa`), `Modern` (`hoà`) |
| `diagnostics.enabled` | Cho phép ghi [nhật ký hoạt động trên máy](diagnostics.md). |

[Phím tắt](windows/shortcuts.md) dùng chuỗi theo cú pháp quy định hoặc
`Disabled`. Mỗi tổ hợp chỉ được gán cho một thao tác. `hotkeys.restore_raw`
điều khiển chức năng khôi phục phím gốc. `master_switch` và `quick_disable`
là hai trường dự phòng.

## Xử lý khi gõ tiếng Việt

`auto_capitalize` viết hoa chữ cái ASCII đầu tiên sau Enter hoặc sau dấu `.`,
`!`, `?` kèm khoảng trắng. Gõ chữ số sẽ hủy trạng thái chờ viết hoa.
Bộ gõ nhận ký tự đã viết hoa nên khi khôi phục phím gốc, chữ hoa vẫn được giữ.

Trong Cài đặt, vào **Bộ gõ** → **Hỗ trợ khi gõ** và mở rộng **Khôi phục phím gốc**
để hiện **Khôi phục thông minh**. Tính năng này mặc định tắt và khi được bật
sẽ tự động hoạt động, độc lập với phím tắt khôi phục.

`smart_restore` nhận biết `@`, `_`, `/` và `\` trong địa chỉ email, tên định
danh và đường dẫn. VibeKey khôi phục phím gốc của từ đang gõ rồi giữ nguyên
các ký tự tiếp theo. Chuyển từ chữ thường sang chữ hoa trong `camelCase`
cũng có thể kích hoạt tính năng này. Chữ hoa là lệnh Telex vẫn được xử lý
bình thường. Chữ hoa đầu từ hay riêng dấu hai chấm không kích hoạt khôi phục.

Khi gặp dấu câu, VibeKey ưu tiên quy tắc gõ tắt khớp hoặc tiền tố có thể gõ
tiếp. Chế độ giữ nguyên ký tự kết thúc khi nhấn Space, Enter, Tab, khi ngữ
cảnh bị xóa hoặc khi Backspace xóa dấu hiệu đầu tiên. Tên miền không có dấu
hiệu nhận biết và từ đa nghĩa vẫn có thể bị bỏ dấu tiếng Việt.

## Tùy chọn theo ứng dụng

Thay `app_profiles: []` bằng danh sách như ví dụ sau.

```yaml
app_profiles:
  - executable: Code.exe
    language_mode: English
    expansion_enabled: true
    auto_capitalize: false
```

Mỗi ứng dụng chỉ được ghi đè ba tùy chọn trên. Các trường bỏ trống kế thừa
giá trị chung. Tên tệp thực thi phải duy nhất. Khi khởi động và khi đổi cửa
sổ, VibeKey bỏ khoảng trắng ở hai đầu rồi so khớp toàn bộ tên, không phân
biệt chữ hoa và chữ thường ASCII. `executable_path` là đường dẫn tùy chọn để
Cài đặt lấy biểu tượng. Xem [Runtime Windows](windows/runtime.md) về chuyển
cửa sổ và phạm vi áp dụng phím tắt.

## Lưu và khôi phục

`vibekey-settings` cung cấp `SettingsRepository::load` và `save`.
Kho trên đĩa và kho trong bộ nhớ đều trả về `SettingsSnapshot` gồm số phiên
bản dữ liệu, `AppSettings` đã kiểm tra và các cảnh báo. Khi đọc tệp, VibeKey
xử lý các trường hợp sau.

| Tình trạng tệp | Kết quả |
| --- | --- |
| Chưa có tệp | Ghi giá trị mặc định với `revision` bằng 1. |
| Lược đồ 0 hoặc thiếu phiên bản lược đồ | Sao lưu thành `settings.yaml.v0.bak` trước khi ghi lại cấu hình hợp lệ theo lược đồ 1. |
| `revision` bằng 0 hoặc bị thiếu | Đặt lại thành 1. |
| YAML sai định dạng hoặc giá trị không hợp lệ | Sao lưu thành `settings.yaml.invalid.bak`, ghi cấu hình mặc định với `revision` bằng 1 và trả lỗi cho lần đọc đó. |
| Lược đồ mới hơn chưa được hỗ trợ | Từ chối áp dụng. |

Khi lưu toàn bộ cấu hình, hãy truyền số `revision` dự kiến. Nếu có xung đột,
cần đọc lại và đối chiếu thay đổi. Truyền `None` sẽ bỏ qua bước kiểm tra này.
VibeKey giữ khóa liên tiến trình trong lúc đọc, so sánh và thay thế tệp.
Dữ liệu được ghi và đồng bộ vào tệp tạm cùng thư mục trước khi đổi tên để
thay tệp đích. Lưu thất bại sẽ không gửi yêu cầu nạp lại.

Hệ điều hành giải phóng khóa cài đặt khi tiến trình kết thúc, kể cả khi gặp
sự cố. Hãy giữ nguyên tệp `.settings.yaml.os-lock` để dùng lại. Phiên bản
hiện tại bỏ qua tệp đánh dấu cũ `.settings.yaml.lock`. Hãy thoát các phiên
bản cũ trước khi dùng phiên bản hiện tại với cùng thư mục cài đặt, vì hai
phiên bản dùng các khóa khác nhau.

Nếu tiến trình gõ từ chối danh sách gõ tắt, hãy kiểm tra các từ chỉ khác nhau
về chữ hoa và chữ thường ASCII như `dc` và `DC`, hoặc có khoảng trắng ở hai
đầu. Tiến trình gõ kiểm tra cả danh sách ngay cả khi đã tắt gõ tắt.

## Đồng bộ với tiến trình thường trú

1. Cài đặt hiển thị thay đổi ngay và đưa thao tác vào hàng đợi của luồng nền.
   Luồng kiểm tra `revision` khi lưu. Nếu có xung đột, luồng đọc lại cấu hình
   và áp dụng lại thao tác. Khi ghi thành công, Cài đặt gửi thông điệp nạp lại
   đã đăng ký với Windows. Khi khởi động, Cài đặt có thể mở tiến trình thường
   trú và thử gửi lại thông báo trong tối đa hai giây.
2. Luồng nền của tiến trình thường trú đọc bản mới hơn, chuyển `AppSettings`
   thành `RuntimeConfig` rồi gửi về vòng lặp thông điệp để áp dụng. Nếu đọc
   hoặc chuyển đổi thất bại, cấu hình đang dùng vẫn có hiệu lực.
3. Luồng nền của tiến trình thường trú ghi `ProtocolEnvelope<RuntimeSnapshot>`
   vào `%LOCALAPPDATA%\VibeKey\runtime-snapshot.v1.json` rồi thông báo cho
   Cài đặt. Giao thức 1 chứa mã yêu cầu, số phiên bản cấu hình, trạng thái
   bộ gõ, thông tin giao diện và tình trạng tương thích.
4. Luồng nền của Cài đặt kiểm tra phiên bản giao thức và lấy cấu hình trong
   YAML khi `revision` khớp với bản chụp của tiến trình thường trú và bằng hoặc
   mới hơn bản đã xác nhận. Giao diện áp dụng lại các chỉnh sửa đang chờ trên
   cấu hình đã xác nhận. Việc hiển thị bản chụp không tạo yêu cầu lưu.

Đổi ngôn ngữ từ khay hệ thống hoặc phím tắt có hiệu lực ngay. Với chế độ
chung, luồng nền của tiến trình thường trú lưu thay đổi dựa trên `revision`
mới nhất trong YAML. Nếu lưu thất bại, tiến trình hoàn tác lượt đổi đó và
giữ các lượt đổi khác đang chờ. Khi ứng dụng đang dùng khớp một hồ sơ,
thay đổi chỉ áp dụng cho phiên nhập hiện tại.

`RuntimeSnapshot` mô tả cấu hình đang dùng. Trạng thái cập nhật phần mềm
dùng `UpdateSnapshot` riêng. Xem [Kiến trúc Windows](windows/architecture.md)
và [Nền tảng giao diện](windows/ui-foundation.md).

## Kiểm thử

```powershell
just test "-p vibekey-settings -p vibekey-ipc -p vibekey-input -p vibekey-windows-runtime"
just check-runtime
```

Kiểm tra tạo tệp mặc định, chuyển đổi lược đồ, dữ liệu lỗi, xung đột phiên bản,
lỗi ghi, thông báo cũ và việc xóa trạng thái khi đổi cấu hình. Xem
[Kiểm thử](testing.md) để chọn phạm vi phù hợp.
