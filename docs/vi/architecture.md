# Kiến trúc VibeKey

[English](../en/architecture.md) · **Tiếng Việt**

VibeKey chuyển thao tác gõ thành thay đổi văn bản ngay trước con trỏ.
Thư viện `input` quyết định thứ tự xử lý. Windows nhận sự kiện, xác định
ngữ cảnh còn đáng tin cậy hay không và chuyển kết quả đến ứng dụng đang dùng.

## Luồng xử lý phím

```text
platform input → Input → composition/expansion → InputEffect → platform output
```

1. Hook Windows lọc sự kiện mang dấu nhận dạng của VibeKey, theo dõi các
   phím bổ trợ, xử lý [phím tắt](windows/shortcuts.md) và chuyển
   phím phù hợp thành đầu vào logic. Chỉ chữ số ở hàng phím chính khi không
   giữ Shift mới có thể là lệnh VNI. Chữ số ở bàn phím số đi qua
   `InputPipeline::observe_literal`.
2. Ở chế độ tiếng Việt, `InputPipeline<A>` áp dụng tùy chọn nhập liệu rồi gọi
   [bộ gõ](composition.md). Nếu bật [gõ tắt](text-expansion.md), VibeKey theo dõi
   kết quả hiển thị sau khi xử lý dấu. Chế độ tiếng Anh bỏ qua bộ gõ tiếng
   Việt nhưng vẫn hỗ trợ gõ tắt.
3. Khi gặp ranh giới từ, VibeKey tra chuỗi đang hiển thị **trước khi** kết thúc
   phiên ghép chữ hoặc khôi phục phím gốc. Dấu câu có thể nối tiếp từ viết tắt.
   Khi ngữ cảnh mất hiệu lực, VibeKey bỏ chuỗi đang theo dõi mà không tra cứu.
4. Luồng xử lý gửi cho `InputAdapter` một `InputOutcome` chứa sự kiện,
   `InputEffect` và trạng thái nhập liệu sau khi xử lý. Lớp tích hợp áp dụng
   thao tác sửa văn bản vào ứng dụng đang nhận phím.

Ví dụ, khi gõ `as` bằng Telex, kết quả hiển thị là `á` nên nhấn Space không
thể kích hoạt quy tắc `as`. Nếu khôi phục phím gốc trước khi nhấn Space, chuỗi
hiển thị trở lại `as` và quy tắc đó có thể khớp.

## Giao tiếp và trạng thái

| Kiểu dữ liệu | Ý nghĩa và phạm vi |
| --- | --- |
| `Input` | Ký tự, Backspace, ranh giới từ hoặc lý do ngữ cảnh mất hiệu lực do nền tảng cung cấp. |
| `EngineInput` → `OutputAction` | Một phiên ghép chữ. Bộ gõ tính số ký tự cần xóa theo giá trị vô hướng Unicode. |
| `ExpansionSession` | Chuỗi đang hiển thị sau khi ghép chữ, gõ ký tự nguyên dạng và nối dấu câu phù hợp. |
| `InputEffect` | Cho phím đi qua, chèn văn bản, thay đoạn cuối hoặc xóa trạng thái ghép chữ của nền tảng. `ReplaceSuffix.delete_utf16` đếm đơn vị mã UTF-16. Mỗi chữ tiếng Việt dựng sẵn và ký tự ASCII chiếm một đơn vị. |
| `InputOutcome` | Sự kiện, thao tác chỉnh sửa cần thực hiện và trạng thái nhập liệu sau khi xử lý sự kiện. |
| `ContextInvalidation` | Điều hướng, thao tác chuột, chuyển cửa sổ hay phiên làm việc, đổi cấu hình hoặc chế độ, chèn thiếu văn bản và thoát chương trình đều xóa trạng thái ghép chữ, gõ tắt, viết hoa và khôi phục thông minh. |
| `InputConfig` | Cấu hình gõ dùng chung. Nền tảng xác định ứng dụng đang nhận phím và chọn hồ sơ tương ứng. |

Bộ gõ không đọc văn bản trong ứng dụng đích. Khi mất dấu vị trí con trỏ,
nền tảng phải xóa ngữ cảnh trước lần thay thế tiếp theo. Xem
[Khái niệm cốt lõi](concepts.md) để tra thuật ngữ.

## Chuyển kết quả đến ứng dụng

Mô-đun hook Windows chuyển sự kiện Windows thành đầu vào logic. Mô-đun
tạo [`InputPipeline`](../../crates/input/src/pipeline.rs) với
[`HookAdapter`](../../platforms/windows/runtime/src/adapters/hook/delivery.rs),
bản triển khai giao diện đầu ra [`InputAdapter`](../../crates/input/src/adapter.rs)
trên Windows. Luồng xử lý gọi `apply` một lần cho mỗi thao tác. Lớp tích
hợp chọn cách chèn văn bản dựa trên kết quả và dựa vào sự kiện để quyết định
có chuyển tiếp phím gốc hay không. Khi sửa văn bản tại ranh giới từ, phím
phân cách gốc vẫn đến ứng dụng. Xem [Chèn văn bản trên Windows](windows/injection.md).

Nếu chèn văn bản thất bại, lớp tích hợp gọi `outcome.request_invalidation`
với lý do `ContextInvalidation::PartialOutput`. Luồng xử lý xóa trạng thái
nhập liệu tạm thời trước khi xử lý sự kiện tiếp theo.

## Cấu hình phiên gõ

Dùng `InputConfig::try_from(&settings)` để tạo cấu hình gốc từ
`AppSettings`. Bước này chuyển đổi kiểu gõ, cách đặt dấu và kiểm tra mọi
quy tắc gõ tắt. Khi tắt gõ tắt trên toàn hệ thống, cấu hình gốc vẫn giữ bảng
quy tắc để từng ứng dụng có thể bật riêng.

Với mỗi ngữ cảnh, gọi `with_profile(profile)` trên cấu hình gốc. Truyền
`None` để dùng tùy chọn chung. Phiên tắt gõ tắt không giữ bảng quy tắc,
nên khi đổi hồ sơ cần bắt đầu lại từ cấu hình gốc. Dùng một luồng xử lý
riêng cho mỗi ngữ cảnh nhập liệu độc lập hoặc đặt lại phiên hiện tại trước
khi chuyển ngữ cảnh.

## Bố cục mã nguồn và chiều phụ thuộc

Các thư viện dùng chung nằm trong `crates/`. Bảng sau viết gọn tên gói bằng
cách bỏ tiền tố `vibekey-`. Mọi thư viện ở đây phải biên dịch được khi không
có API Windows.

| Thư viện | Trách nhiệm |
| --- | --- |
| `composition` | Telex, Simple Telex, VNI, âm tiết, xử lý lại chuỗi phím, kết xuất Unicode và sửa đoạn cuối. Khi chạy chỉ cần thư viện chuẩn của Rust. |
| `expansion` | Kiểm tra quy tắc, tiền tố, chữ hoa và chuỗi gõ tắt đang hiển thị. |
| `input` | Điều phối ghép chữ và gõ tắt. `contracts.rs` định nghĩa đầu vào và kết quả. `typing_state.rs` quản lý trạng thái nhập liệu tạm thời. |
| `settings` | Cấu hình, phiên bản dữ liệu, lưu YAML, tùy chọn theo ứng dụng, phím tắt và trao đổi bảng gõ tắt. Dùng lại quy tắc từ `expansion`. |
| `ipc` | Thông điệp JSON có phiên bản và thứ tự cập nhật. Dùng chung các kiểu cấu hình và chẩn đoán. |
| `diagnostics` | Sự kiện có kiểu, ghi nhật ký nền, thời hạn lưu và báo cáo ZIP tùy chọn. |
| `localization` | Khóa bản dịch, nội dung tiếng Anh và tiếng Việt, chọn ngôn ngữ từ thông tin hệ thống được cung cấp. |
| `updater` | Cấu trúc thông tin bản phát hành, điều phối cập nhật, gói đã xác minh và mô-đun HTTP tùy chọn. |

Các thành phần dành riêng cho Windows sử dụng những thư viện trên.

- `apps/vibekey-windows` chọn chế độ chạy, kênh phân phối và cung cấp phiên
  bản sản phẩm cho các thư viện nội bộ.
- `platforms/windows/runtime` quản lý hook, phím tắt, chèn văn bản, khay hệ
  thống, đăng ký khởi động, ngôn ngữ Windows, giao tiếp liên tiến trình và cập
  nhật. Tránh thao tác đọc ghi gây chặn trong hàm xử lý hook.
- `platforms/windows/ui` quản lý cửa sổ Cài đặt bằng WinUI, chuyển đổi trạng
  thái giao diện, nhập và xuất dữ liệu, đồng thời bật tính năng `report` của
  thư viện chẩn đoán.
- `platforms/windows/distribution` chứa tài nguyên đóng gói Windows.
  `tools/xtask` kiểm tra quan hệ phụ thuộc, gói cài đặt và dữ liệu xác minh
  bản phát hành. `tools/update-signer` ký thông tin cập nhật khi phát hành.

Xem [Kiến trúc Windows](windows/architecture.md) về tiến trình và luồng,
[Quyết định kiến trúc](../en/adr/README.md) về lý do thiết kế.

## Dữ liệu và dịch vụ

Cùng một tệp thực thi có thể khởi chạy ứng dụng, chạy thường trú hoặc mở
Cài đặt. Tiến trình thường trú và Cài đặt trao đổi lệnh qua thông điệp đã đăng
ký. Tiến trình thường trú áp dụng [cấu hình](settings.md) đã kiểm tra, công bố
trạng thái qua JSON có phiên bản và giữ trạng thái tạm của phiên gõ. Cài đặt
điều khiển đăng ký khởi động và hiển thị kết quả Windows trả về.
[Chẩn đoán](diagnostics.md) dùng lược đồ sự kiện riêng.

Mỗi bản dựng chọn một trong hai kênh standalone và MSIX. Cả hai dùng chung
giao diện cập nhật. Chỉ standalone bật `vibekey-updater/http` và xác minh
Minisign. Bộ cài phải được xác minh trước khi chuyển cho Windows. Kênh MSIX
phân phối qua Microsoft Store. Xem [Hướng dẫn phát hành](../en/releasing.md).

## Kiểm thử

Chạy `just architecture-check` để kiểm tra các phụ thuộc dùng khi chạy trên
mọi nền tảng đích của Cargo, kể cả thư viện chỉ dùng trên hệ điều hành khác.
Engine chỉ dùng thư viện chuẩn. [Quy tắc kiểm tra](../../tools/xtask/src/architecture.rs)
loại các thư viện liên kết với Windows và Apple cùng các lớp tích hợp nền tảng
khỏi những gói dùng chung trong danh sách. Gói `input` còn loại các thư viện
mạng và lưu trữ được liệt kê. Khi review mã nguồn, cần kiểm tra riêng các
thao tác đọc ghi tệp và truy cập mạng trực tiếp.

Xem [Kiểm thử](testing.md) để chọn bộ kiểm thử hành vi và
[Runtime Windows](windows/runtime.md) để kiểm tra trên ứng dụng thực tế.
