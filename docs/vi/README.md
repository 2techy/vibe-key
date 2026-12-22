# Tài liệu VibeKey

[English](../en/README.md) · **Tiếng Việt**

## Sử dụng VibeKey

- [Cài đặt và thử gõ Telex, Telex đơn giản hoặc VNI](getting-started.md)
- [Chuyển chế độ gõ, khôi phục phím gốc hoặc đổi phím tắt](windows/shortcuts.md)
- [Cấu hình gõ tắt và nhập danh sách từ viết tắt](text-expansion.md)
- [Tìm tệp cài đặt và cấu hình theo ứng dụng](settings.md)
- [Khắc phục lỗi gõ](troubleshooting.md) hoặc [tạo gói chẩn đoán](diagnostics.md)
- [Báo lỗi gõ](troubleshooting.md#báo-lỗi) hoặc [báo vấn đề bảo mật](../../SECURITY.md)

## Phát triển VibeKey

Sau khi [biên dịch từ mã nguồn](../../CONTRIBUTING.md#build-from-source), hãy đọc
[thuật ngữ](concepts.md) và [luồng xử lý phím](architecture.md). Trang
[kiểm thử](testing.md) hướng dẫn chọn lệnh và các bước kiểm tra thủ công.

| Phần cần sửa | Mã nguồn | Tài liệu |
| --- | --- | --- |
| Chính tả, đặt dấu và sửa từ | [composition](../../crates/composition) | [Bộ gõ](composition.md) |
| So khớp từ viết tắt | [expansion](../../crates/expansion) | [Gõ tắt](text-expansion.md) |
| Thứ tự xử lý, đặt lại trạng thái và trả kết quả | [input](../../crates/input) | [Kiến trúc chung](architecture.md) |
| Cấu trúc, kiểm tra và lưu cài đặt | [settings](../../crates/settings) | [Cài đặt](settings.md) |
| Vai trò và liên lạc giữa các tiến trình | [app](../../apps/vibekey-windows), [IPC](../../crates/ipc) | [Kiến trúc Windows](windows/architecture.md) |
| Nhận phím và chèn văn bản | [Windows runtime](../../platforms/windows/runtime) | [Xử lý phím](windows/runtime.md), [chèn văn bản](windows/injection.md) |
| Giao diện cài đặt và bản dịch | [UI](../../platforms/windows/ui), [localization](../../crates/localization) | [Giao diện và kiểm tra hiển thị](windows/ui-foundation.md) |
| Ghi sự kiện và tạo báo cáo | [diagnostics](../../crates/diagnostics) | [Chẩn đoán](diagnostics.md) |
| Xác minh bản cập nhật và đóng gói | [updater](../../crates/updater), [xtask](../../tools/xtask) | [Phát hành](../en/releasing.md) |

## Bảo trì

[Đo độ trễ và tài nguyên trên Windows](windows/profiling.md) có hướng dẫn
bằng tiếng Việt. Các tài liệu sau dùng tiếng Anh.

- [Phương pháp đo hiệu năng](../en/benchmarks.md)
- [Đóng gói, ký và phát hành](../en/releasing.md)
- [Các quyết định kiến trúc](../en/adr/README.md)
- [Hướng phát triển và tiêu chí đánh giá](../en/roadmap.md)

Khi thay đổi hành vi, hãy cập nhật trang tiếng Anh và tiếng Việt tương ứng
trong cùng pull request. Ghi lý do chọn kiến trúc trong hồ sơ quyết định và
thay đổi dành cho người dùng trong [nhật ký phát hành](../../CHANGELOG.md).
