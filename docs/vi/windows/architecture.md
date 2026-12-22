# Kiến trúc Windows

[English](../../en/windows/architecture.md) · **Tiếng Việt**

VibeKey dùng một tệp `vibekey-windows.exe` cho ba chế độ. Tiến trình gõ
thường trú xử lý bàn phím mà không khởi tạo WinUI. Cửa sổ Cài đặt chạy
trong tiến trình riêng và chỉ mở khi cần. Xem [Kiến trúc chung](../architecture.md)
để biết ranh giới giữa phần dùng chung và mã Windows.

## Chế độ chạy

| Tham số | Vai trò |
| --- | --- |
| Không có tham số chế độ | Thực hiện công việc khởi động theo kênh phân phối, đọc cấu hình và chọn chế độ |
| `--runtime` | Cài hook, xử lý gõ và gõ tắt, chèn văn bản, quản lý biểu tượng khay hệ thống, phím tắt và kiểm tra cập nhật |
| `--settings` | Mở giao diện WinUI, lưu cấu hình, quản lý khởi động cùng Windows, nhập và xuất dữ liệu, hiển thị cập nhật |

Khi chưa có tiến trình gõ, trình khởi chạy dùng `general.show_settings_on_startup`.
Mặc định tùy chọn này bật nên cửa sổ Cài đặt mở và khởi động tiến trình gõ.
Khi tùy chọn tắt, trình khởi chạy tạo tiến trình `--runtime` rồi thoát.
Nếu tiến trình gõ đã chạy, mở VibeKey lần nữa sẽ mở Cài đặt bất kể tùy chọn
này. Bản MSIX kiểm tra xung đột với tiến trình của bản cài khác trước.

Hai mutex có tên riêng giới hạn số phiên bản chạy đồng thời trong cùng phiên
Windows, kể cả khi máy đã cài cả bản standalone và MSIX.

- `Local\VibeKeyTypingRuntime` dành cho tiến trình gõ.
- `Local\VibeKeySettingsWindow` dành cho Cài đặt. Mở thêm lần nữa sẽ đưa
  cửa sổ hiện có lên trước và có thể chuyển yêu cầu kiểm tra cập nhật.

## Phân chia mã nguồn

| Đường dẫn hoặc crate | Trách nhiệm |
| --- | --- |
| `apps/vibekey-windows` | Chọn vai trò, khởi chạy tiến trình, bảo đảm chỉ có một cửa sổ Cài đặt |
| `platforms/windows/runtime` | Ánh xạ cấu hình, hook, bàn phím, phím tắt, chèn văn bản, khay hệ thống, khởi động, ngôn ngữ và cập nhật |
| `platforms/windows/ui` | Cửa sổ WinUI/Reactor, trạng thái giao diện, các thao tác với hệ điều hành |
| `platforms/windows/distribution` | Inno Setup, MSIX và các tập lệnh đóng gói |
| `vibekey-composition`, `vibekey-expansion` | Quy tắc ghép chữ tiếng Việt và đối chiếu chuỗi gõ tắt |
| `vibekey-input` | Phiên gõ, thứ tự xử lý, đặt lại ngữ cảnh và mô tả phép sửa văn bản |
| `vibekey-settings` | Cấu hình YAML, kiểm tra, chuyển đổi lược đồ và lưu theo số phiên bản dữ liệu |
| `vibekey-ipc` | Giao thức liên tiến trình và cấu trúc bản chụp trạng thái |
| `vibekey-localization` | Danh mục tiếng Anh và tiếng Việt dùng chung |
| `vibekey-updater` | Điều phối cập nhật và phần tải, xác minh tùy chọn cho standalone |

Trong ứng dụng, `main.rs` kiểm tra các cờ tính năng khi biên dịch. `command.rs`
đọc tham số và `app.rs` chọn đường chạy trong `launcher.rs`, `resident.rs`
hoặc `settings_window.rs`. `distribution.rs` tách chính sách khởi động theo kênh.

## Tiến trình gõ

```mermaid
flowchart TD
    A["Đọc AppSettings và tạo RuntimeConfig"] --> B["Giữ mutex"]
    B --> C["Khởi tạo phiên gõ, bàn phím và hồ sơ cửa sổ"]
    C --> D["Cài hook bàn phím, chuột và đổi cửa sổ"]
    D --> E["Tạo cửa sổ ẩn, biểu tượng khay và đăng ký nhận sự kiện phiên"]
    E --> F["Lên lịch kiểm tra cập nhật và công bố trạng thái"]
    F --> G["Xử lý thông điệp Windows"]
    G --> H["Gỡ hook, xóa biểu tượng, giải phóng trạng thái và mutex"]
```

Các đường dẫn dưới đây tính từ `platforms/windows/runtime/src`.

| Đường dẫn | Trách nhiệm |
| --- | --- |
| `resident/` | Điểm vào `TypingRuntime`, mutex, vòng lặp thông điệp, thông báo phiên Windows, đọc ghi cấu hình theo thứ tự và công bố bản chụp |
| `adapters/mod.rs` và `adapters/hook/mod.rs` | `HookRuntime` quản lý việc cài và khôi phục hook cùng phiên gõ. Tiến trình thường trú gọi qua tên `InputRuntime` |
| `adapters/hook/callbacks.rs` | Cài và gỡ hook, callback bàn phím và chuột, thông báo đổi cửa sổ |
| `adapters/hook/state.rs` | `HookState` chứa trạng thái phiên gõ, phím tắt, ghi tổ hợp và ghép cặp sự kiện bị chặn |
| `adapters/hook/foreground.rs` | Kiểm tra cửa sổ đang nhận phím để chọn hồ sơ ứng dụng và cách chèn văn bản |
| `adapters/hook/keyboard/`, `hotkey/` và `recorder.rs` | Theo dõi phím vật lý, phân loại sự kiện, đối chiếu và ghi tổ hợp phím |
| `adapters/hook/delivery.rs`, `injection.rs` và `latency.rs` | Áp dụng `InputOutcome`, quyết định chặn phím, tạo và gửi lô sự kiện Windows, đo độ trễ khi bật |
| `shortcut.rs` và `shortcut/conflict.rs` | Mã hóa kết quả ghi tổ hợp và kiểm tra khả dụng của phím tắt Windows, dùng chung với Cài đặt |
| `application.rs` | `RuntimeCommand` và `ApplicationMetadata` |
| `tray/` | Hiển thị `TraySnapshot`, quản lý biểu tượng khay và chuyển thao tác thành `RuntimeCommand` |
| `startup/` và `updaters/` | Đăng ký khởi động cùng Windows và xử lý cập nhật theo kênh phân phối |

Vòng lặp thông điệp báo thay đổi cấu hình và ngữ cảnh qua `InputRuntime`.
Mô-đun hook chuyển sự kiện thành đầu vào logic, gọi luồng
xử lý dùng chung rồi gửi kết quả qua `HookAdapter`. `InputAdapter` là giao
diện đầu ra của luồng xử lý này.

### Luồng nhập và xuất

```text
WH_KEYBOARD_LL → lọc dấu nhận diện VibeKey → trạng thái bàn phím
    → phím tắt hoặc TypingAction → InputPipeline<HookAdapter>
    → ghép chữ và gõ tắt → InputOutcome → HookAdapter
    → InjectionPlan → SendInput hoặc chuyển tiếp
```

Loại sự kiện do VibeKey tạo trước khi cập nhật trạng thái phím. Sự kiện
tổng hợp từ công cụ chuyển tiếp bàn phím khác vẫn có thể ghép chữ. Khi chặn
một lần nhấn để thay văn bản, tiến trình gõ cũng theo dõi lần nhả tương ứng.

Hook bàn phím không đọc tệp, truy cập mạng, phát âm thanh hay mở giao diện.
Lệnh sản phẩm được chuyển về vòng lặp thông điệp. Nút chuột và con lăn
trực tiếp làm mất ngữ cảnh. Hook đổi cửa sổ chỉ gửi thông điệp. Vòng lặp
yêu cầu mô-đun hook xác định ứng dụng, chọn hồ sơ nhập liệu, đặt lại trạng
thái và lưu cách [chèn văn bản](injection.md) cho các phím tiếp theo.

### Đồng bộ cấu hình

1. Luồng nền của Cài đặt áp dụng từng chỉnh sửa vào cấu hình đã xác nhận, lưu
   toàn bộ `AppSettings` với `revision` dự kiến rồi báo nạp lại khi lưu thành công.
2. Luồng nền của tiến trình gõ xử lý yêu cầu theo thứ tự nhận. Luồng đọc
   bản mới hơn, chuyển đổi cấu hình rồi gửi kết quả về vòng lặp thông điệp.
   Nếu đọc hoặc chuyển đổi thất bại, cấu hình đang dùng vẫn có hiệu lực.
3. Vòng lặp áp dụng các thay đổi cấu hình và cập nhật khay hệ thống. Luồng nền
   ghi nguyên tử bản chụp JSON rồi báo cho Cài đặt.
4. Cài đặt nhận thông điệp, đối chiếu bản chụp với số phiên bản trong YAML
   rồi mới cập nhật giao diện.

Đổi ngôn ngữ bằng khay hệ thống hoặc phím tắt có hiệu lực ngay. Với chế độ
chung, luồng nền đọc cấu hình mới nhất rồi lưu thay đổi kèm kiểm tra `revision`.
Vòng lặp cũng áp dụng các thay đổi cấu hình khác có trong bản mới. Nếu lưu
thất bại, vòng lặp tính lại chế độ từ cấu hình đã lưu gần nhất và các lượt đổi
còn chờ. Với hồ sơ ứng dụng phù hợp, thay đổi chỉ áp dụng cho phiên nhập hiện
tại. Bản chụp ghi chế độ đang có hiệu lực.
Xem [Cài đặt](../settings.md).

## Kênh phân phối

Mỗi bản dựng chọn đúng một trong hai tính năng `standalone-distribution` và
`msix-distribution`. Hai kênh dùng chung quy tắc gõ và `UpdateSnapshot`.

| Thành phần | Standalone | MSIX |
| --- | --- | --- |
| Cài đặt | Inno Setup cho từng người dùng | Microsoft Store |
| Khởi động | Giá trị Run trong HKCU | `StartupTask` của gói |
| Cập nhật | GitHub Releases với bản kê đã ký | Microsoft Store |
| Thư viện | `vibekey-updater/http`, `ureq` và `minisign-verify` | Lõi `vibekey-updater` và API Store |

Bộ kiểm tra dùng mutex liên tiến trình và lưu kết quả cho khay hệ thống
cùng Cài đặt. `UpdateCoordinator` điều phối các thao tác. Lỗi tự động giữ
trạng thái trước đó, còn lỗi thủ công cho phép thử lại. Bản standalone chỉ
chuyển `VerifiedArtifact` cho trình cài đặt sau khi kiểm tra chữ ký bản kê,
kênh, kích thước và mã băm. Xem [Hướng dẫn phát hành](../../en/releasing.md).

## Kiểm tra

Chạy `just check-runtime` và kiểm thử gói tương ứng khi sửa tiến trình gõ,
sau đó chạy `just lint` cho cả hai kênh. Kiểm tra tương thích thủ công và ghi
kết quả trong [Runtime gõ](runtime.md). Với thay đổi giao diện, dùng
[danh sách kiểm tra WinUI](ui-foundation.md).
