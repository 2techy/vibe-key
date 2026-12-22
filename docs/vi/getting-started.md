# Gõ tiếng Việt trên Windows

[English](../en/getting-started.md) · **Tiếng Việt** · [Tất cả hướng dẫn](README.md)

## Cài VibeKey

Chọn một trong hai cách cài trên Windows 10 hoặc 11.

| Kênh | Cách cài | Cập nhật |
| --- | --- | --- |
| [Microsoft Store](https://apps.microsoft.com/detail/9pj4sgj4sw4r) | Chọn **Cài đặt** trên trang VibeKey. | Microsoft Store quản lý các bản cập nhật. |
| [Bộ cài riêng](https://github.com/2techy/vibe-key/releases/latest) | Trong **Assets**, chạy tệp có đuôi `windows-x64-Setup.exe` cho máy Intel hoặc AMD, hoặc `windows-arm64-Setup.exe` cho Windows trên ARM. | Nhấp chuột phải vào biểu tượng ở khay hệ thống và chọn **Kiểm tra cập nhật**. |

Mở VibeKey từ menu Start. Nếu chỉ thấy biểu tượng ở khay hệ thống, nhấn
`Ctrl+Alt+V` để mở Cài đặt. Đóng cửa sổ này vẫn gõ được tiếng Việt. Để dừng
hẳn bộ gõ, nhấp chuột phải vào biểu tượng và chọn **Thoát VibeKey**.

## Gõ thử một từ

1. Mở **Bộ gõ**, chọn **Tiếng Việt** ở mục **Trạng thái bộ gõ** và chọn
   **Telex** ở mục **Kiểu gõ**.
2. Mở một trang trắng trong Notepad. Gõ lần lượt `t`, `o`, `o`, `i` rồi nhấn
   phím cách. Bạn sẽ thấy **tôi** kèm một khoảng trắng.
3. Nhấn `Ctrl+Shift` rồi gõ lại dãy phím trên. Ở chế độ tiếng Anh, bạn sẽ thấy
   **tooi**. Nhấn `Ctrl+Shift` lần nữa để quay lại tiếng Việt.

Nếu lần đầu vẫn hiện **tooi**, xem [cách khắc phục](troubleshooting.md).

## Chọn kiểu gõ

| Kiểu gõ | Gõ chữ **tôi** | Gõ chữ **được** | Điểm khác biệt |
| --- | --- | --- | --- |
| Telex | `tooi` | `dduowcj` | Gõ riêng `w` sẽ ra `ư`. |
| Telex đơn giản | `tooi` | `dduowcj` | Giữ nguyên `w` khi đứng riêng. `aw`, `ow` và `uw` vẫn tạo dấu. |
| VNI | `to6i` | `d9u7o7c5` | Dùng hàng phím số phía trên các phím chữ để đặt dấu. |

Để chọn cách viết **hòa** hay **hoà**, vào **Bộ gõ → Vị trí dấu thanh**.
Thử gõ `hoaf` bằng Telex với hai lựa chọn **Truyền thống** và **Hiện đại**.

## Giữ nguyên chữ đã gõ

- Với một từ, thử gõ `as` bằng Telex. Khi thấy **á**, nhấn `Esc` trước khi
  nhấn phím cách để lấy lại **as**. Bạn có thể đổi phím này ở trang
  [Phím tắt](windows/shortcuts.md).
- Khi gõ địa chỉ email, đường dẫn hoặc tên biến, mở rộng **Bộ gõ → Hỗ trợ
  khi gõ → Khôi phục phím gốc** rồi bật **Khôi phục thông minh** nếu bản
  đang dùng có tùy chọn này. Thử gõ `af_` bằng Telex để thấy chữ **à**
  trở về **af** khi bạn gõ `_`. Xem [các trường hợp được nhận diện](settings.md#xử-lý-khi-gõ-tiếng-việt).

## Tùy chỉnh cách gõ hằng ngày

| Bạn muốn | Cách làm |
| --- | --- |
| Đổi `dc` thành **được** khi nhấn phím cách | Vào **Gõ tắt → Bật gõ tắt**. Xem [cách thêm và nhập từ gõ tắt](text-expansion.md). |
| Dùng tiếng Anh riêng trong một trình soạn thảo | Vào **Hồ sơ → Thêm hồ sơ**, chọn ứng dụng đang chạy hoặc tệp thực thi. Đặt **Chế độ ngôn ngữ** thành **Tiếng Anh**. Tắt cả **Gõ tắt** nếu muốn giữ nguyên các từ viết tắt. |
| Đổi ngôn ngữ giao diện | Vào **Giao diện → Ngôn ngữ ứng dụng**. Chế độ gõ vẫn giữ nguyên. |
| Tự chạy sau khi đăng nhập và ẩn cửa sổ cài đặt | Trong **Chung**, bật **Khởi động cùng Windows** và tắt **Mở cửa sổ cài đặt khi khởi động**. |

Hồ sơ áp dụng theo tên tệp thực thi. Nếu ứng dụng có hồ sơ, việc đổi chế độ
gõ bằng phím tắt chỉ có hiệu lực đến khi chuyển cửa sổ. Khi quay lại, VibeKey
áp dụng lại [cài đặt của ứng dụng](settings.md#tùy-chọn-theo-ứng-dụng).
