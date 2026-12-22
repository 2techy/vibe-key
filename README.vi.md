<div align="center">
  <img src="assets/icons/logo.png" width="84" alt="">

# VibeKey

Bộ gõ tiếng Việt cho Windows, viết bằng Rust.

[![Phiên bản](https://img.shields.io/github/v/release/2techy/vibe-key?label=VibeKey&color=0078D4)](https://github.com/2techy/vibe-key/releases/latest)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4)
[![MIT](https://img.shields.io/badge/License-MIT-238636)](LICENSE)

[English](README.md) · **Tiếng Việt**

[**Microsoft Store**](https://apps.microsoft.com/detail/9pj4sgj4sw4r) ·
[**Tải bộ cài**](https://github.com/2techy/vibe-key/releases/latest) ·
[Trang chủ](https://vibekey.2techy.dev/) ·
[Tài liệu](docs/vi/README.md) ·
[Báo lỗi](https://github.com/2techy/vibe-key/issues)

</div>

![Gõ Tieengs Vieetj bằng Telex để viết Tiếng Việt](assets/readme/telex.gif)

## Tính năng

- **Gõ tiếng Việt** bằng Telex, Telex đơn giản hoặc VNI. Chọn cách đặt
  dấu truyền thống hoặc hiện đại để viết **hòa** hay **hoà**.
- **Khôi phục thông minh** giữ nguyên địa chỉ email, đường dẫn và tên biến
  khi nhận diện được. Bạn cũng có thể nhấn `Esc` để lấy lại phím gốc của từ đang gõ.
- **Hồ sơ ứng dụng** cho phép dùng tiếng Việt khi nhắn tin và tiếng Anh
  trong trình soạn thảo mã.
- **Gõ tắt** đổi `ko` thành **không** khi nhấn phím cách, kể cả trong
  chế độ tiếng Anh.
- **Xử lý trên máy** giúp giữ nội dung bạn gõ trên thiết bị.
  [Chẩn đoán](docs/vi/diagnostics.md) mặc định tắt và chỉ bật khi bạn chọn.

## Cài đặt

Chọn một trong hai cách cài trên Windows 10 hoặc 11.

| Kênh | Cách cài |
| --- | --- |
| [Microsoft Store](https://apps.microsoft.com/detail/9pj4sgj4sw4r) | Chọn **Cài đặt**. Microsoft Store quản lý các bản cập nhật. |
| [Bộ cài riêng](https://github.com/2techy/vibe-key/releases/latest) | Trong **Assets**, chọn bản `x64` cho máy Intel hoặc AMD, hoặc `arm64` cho Windows trên ARM. |

## Gõ thử

Mở trang **Bộ gõ** trong VibeKey, chọn **Tiếng Việt** và chọn kiểu gõ.
Mở Notepad, gõ thử theo bảng dưới đây và nhấn phím cách sau mỗi ví dụ.

| Kiểu gõ | Phím cần gõ | Kết quả |
| --- | --- | --- |
| Telex hoặc Telex đơn giản | `tooi` | tôi |
| Telex hoặc Telex đơn giản | `Tieengs Vieetj` | Tiếng Việt |
| VNI | `to6i` | tôi |
| VNI | `Tie6ng1 Vie6t5` | Tiếng Việt |

Nhấn `Ctrl+Shift` để chuyển giữa tiếng Việt và tiếng Anh. Dùng `Ctrl+Alt+V`
để mở Cài đặt. Khi đóng cửa sổ Cài đặt, VibeKey vẫn chạy ở khay hệ thống.

## Tài liệu

- [Chọn kiểu gõ và tùy chỉnh bộ gõ](docs/vi/getting-started.md)
- [Đổi phím tắt](docs/vi/windows/shortcuts.md) và [nhập danh sách gõ tắt](docs/vi/text-expansion.md)
- [Khắc phục lỗi gõ trong từng ứng dụng](docs/vi/troubleshooting.md)
- [Tìm hiểu kiến trúc và mã nguồn](docs/vi/README.md#phát-triển-vibekey)

## Phát triển

Chuẩn bị [môi trường biên dịch trên Windows](CONTRIBUTING.md#build-from-source),
rồi mở PowerShell tại thư mục gốc của dự án và chạy các lệnh sau.

```powershell
just install
just run
```

## Đóng góp

Xem [hướng dẫn báo lỗi](docs/vi/troubleshooting.md#báo-lỗi) và
[cách gửi pull request](CONTRIBUTING.md). Vui lòng
[báo vấn đề bảo mật qua kênh riêng](SECURITY.md#tiếng-việt).

## Giấy phép

[MIT](LICENSE)
