# Giao diện Cài đặt trên Windows

[English](../../en/windows/ui-foundation.md) · **Tiếng Việt**

`vibekey-windows-ui` tạo cửa sổ Cài đặt bằng WinUI/Reactor. Giao diện hiển thị
`AppSettings`, giữ trạng thái tạm của cửa sổ, lưu cấu hình qua
`SettingsRepository` và đọc bản chụp từ tiến trình gõ. Phần xử lý bàn phím
nằm trong [tiến trình thường trú](runtime.md). Xem [Kiến trúc Windows](architecture.md)
và [Cài đặt](../settings.md) để biết cách hai tiến trình đồng bộ.

## Thành phần và trang

Mã giao diện nằm dưới `platforms/windows/ui/src`.

| Thành phần | Trách nhiệm |
| --- | --- |
| `shell.rs` | Điều hướng, trạng thái chung, cập nhật cấu hình và áp dụng chủ đề |
| `state.rs` | Trạng thái trình bày, khởi động, chuyển dữ liệu, tương thích và cập nhật |
| `pages/` | Khai báo `AppPage`, tạo nội dung trang hiện tại và nhận dữ liệu qua `PageContext` |
| `components/` và `styles/` | Bố cục, điều khiển dùng chung, kích thước và màu |
| `effects.rs` | Các thao tác lưu, khởi động, nhập và xuất dữ liệu, cập nhật, điều hướng |
| `native/main_window.rs` và `native/window_config.rs` | Cửa sổ Reactor, kích thước cố định và nền Mica |
| `native/interop.rs` và `native/settings_sync.rs` | Thông điệp Windows, thao tác nền và đồng bộ cấu hình |
| `pages/profiles/discovery.rs` và `icons.rs` | Chọn tệp thực thi, tìm ứng dụng đang chạy và lưu biểu tượng |
| `pages/support/` | Thông tin sản phẩm, cập nhật, chẩn đoán, cảnh báo tương thích và phản hồi |

Thanh điều hướng gồm bảy trang theo thứ tự Chung, Bộ gõ, Hồ sơ, Gõ tắt,
Phím tắt, Giao diện và Hỗ trợ. Trang Chung mặc định cho đổi nhanh chế độ
nhập, sửa phím mở Cài đặt, xem tóm tắt và mở năm trang thiết lập chi tiết,
quản lý khởi động và cập nhật. Trang Bộ gõ chứa các tùy chọn ghép chữ,
phím đổi ngôn ngữ và phím khôi phục. Trang này cũng có Khôi phục thông minh,
giúp giữ nguyên địa chỉ email, đường dẫn và tên biến mã được nhận diện. Đây là
tùy chọn xử lý nội dung gõ, riêng với phím tắt Khôi phục phím gốc.

### Hộp thoại ghi phím tắt

`shell::shortcut_recorder` quản lý bản nháp, nhận kết quả từ hook của tiến
trình gõ và hủy ghi khi chuyển trang. Mô-đun `dialog` dựng `ContentDialog`.
Các trang dùng cùng hàm mở hộp thoại và cùng trạng thái cấu hình.

Mỗi dòng hiển thị tổ hợp và nút sửa. Hộp thoại cho ghi nhiều lần, Đặt lại
hoặc Xóa bản nháp, báo xung đột và chỉ ghi nhận thay đổi khi chọn Lưu. Phím
Windows và Shift có tên để trình đọc màn hình nhận biết. Xem
[Phím tắt](shortcuts.md) để biết phạm vi hỗ trợ và giao thức ghi.

## Cập nhật và lưu cấu hình

1. Trang gửi một thao tác chỉnh sửa có thể áp dụng lại qua hàm cập nhật chung.
   Cửa sổ đưa thao tác vào hàng đợi và cập nhật giao diện ngay, kể cả chủ đề
   và ngôn ngữ.
2. Luồng nền lần lượt áp dụng từng thao tác vào cấu hình đã xác nhận rồi lưu
   toàn bộ `AppSettings` kèm `revision` dự kiến. Nếu có xung đột, luồng đọc
   lại cấu hình và thử áp dụng thao tác lần nữa.
3. Sau mỗi kết quả, cửa sổ lấy bản chụp đã xác nhận và áp dụng lại các thao
   tác đang chờ. Thao tác lưu thất bại bị loại khỏi giao diện. Chỉ khi lưu
   thành công, Cài đặt mới yêu cầu tiến trình gõ nạp lại.
4. Luồng nền kiểm tra thông điệp JSON từ tiến trình gõ và đối chiếu `revision`
   với YAML. Bản chụp ban đầu và bản chụp từ tiến trình gõ cập nhật giao diện
   mà không tạo thêm yêu cầu lưu.

Đăng ký khởi động chạy trên luồng nền riêng và có thể chờ xác nhận của
Windows. Sau khi Windows xác nhận trạng thái, yêu cầu lưu cấu hình vào
cùng hàng đợi với các chỉnh sửa và thao tác nhập bảng gõ tắt. Khi ghi tệp
thành công, luồng lưu báo cho tiến trình gõ và gửi kết quả về cửa sổ. Mục
khởi động hiển thị trạng thái Windows đã xác nhận kể cả khi ghi tệp thất
bại. Nếu đăng ký thất bại, giao diện truy vấn lại trạng thái. Lỗi nhập và
xuất dữ liệu hiển thị trạng thái lỗi và giữ bảng đang dùng.

## Ngôn ngữ

Nhãn, nội dung hộp thoại, trạng thái cập nhật và tên trợ năng dùng
`LanguageKey` từ `vibekey-localization`. Với `AppLanguage::System`, bộ điều
hợp `language` trong `vibekey-windows-runtime` đọc ngôn ngữ hiển thị Windows.
`LanguageConfig::from_system_language` chọn tiếng Việt nếu hệ thống dùng
tiếng Việt, các trường hợp khác dùng tiếng Anh. Hai danh mục được kiểm tra
đủ khóa khi biên dịch. Thay ngôn ngữ không cần mở lại cửa sổ.

## Bố cục và điều hướng

Cửa sổ có vùng nội dung cố định `960 x 640`. `NavigationView` quản lý lựa
chọn, điều hướng bàn phím, trợ năng và chế độ thu gọn. Ngăn mở rộng có chiều
rộng 180 DIP. Cửa sổ giữ trạng thái đóng hoặc mở ngăn khi chuyển trang.

`hooks::RenderCx` giữ trạng thái chung suốt vòng đời cửa sổ. Chỉ trang hiện
tại được dựng. Chuyển trang xóa trạng thái riêng như bản nháp và hộp thoại.
Mỗi khai báo trạng thái cần một vị trí gọi riêng. Callback dùng tham chiếu
yếu để thao tác đến muộn không ảnh hưởng trang mới. Hộp thoại dùng
`ContentDialogExt` của Reactor.

- `page_layout` quy định lề, khoảng cách tiêu đề, cuộn và đưa trang về đầu.
  Tránh thêm lớp lề ngoài thứ hai.
- `section` nhóm các dòng có tiêu đề và vạch phân cách. `detail_card` dùng
  Expander khi có nội dung chi tiết. `status_banner` ánh xạ mức cảnh báo
  sang InfoBar.
- `row` bố trí biểu tượng, nội dung và thao tác. Cột thao tác rộng tối thiểu
  280 DIP và tăng theo nhãn đã dịch. Đặt khoảng đệm trên `Border` bao ngoài
  vì Reactor `Grid` bỏ qua `Padding`.
- `toggle_row`, `select_row` và `link_row` nhận trạng thái từ trang.
  `RowDensity` chọn chiều cao thường hoặc gọn.
- Dùng `styles/metrics.rs` cho kích thước chung và `styles/brushes.rs` cho màu.

## Luồng giao diện và tác vụ nền

`ComponentContext::run_window` lên lịch khởi tạo cửa sổ một lần. Trên luồng
giao diện, `native::interop::window` đặt khung và biểu tượng, cài bộ xử lý
thông điệp bổ sung rồi gỡ khi nhận `WM_NCDESTROY`. Khi mở lại, cửa sổ thu nhỏ
được phục hồi và cửa sổ ẩn được hiển thị trước khi yêu cầu nhận tiêu điểm.

Luồng nền xử lý các công việc sau rồi gửi kết quả về cửa sổ bằng thông điệp
Windows. Chỉ luồng giao diện cập nhật trạng thái Reactor.

- Đọc, phân tích, ghi và nhập tệp gõ tắt sau khi hộp thoại chọn tệp đóng.
- Truy vấn và thay đổi đăng ký khởi động.
- Kiểm tra, tải, dừng tiến trình gõ và mở trình cài đặt standalone.
- Tạo báo cáo chẩn đoán, dọn nhật ký, mở thư mục và đọc bản chụp tương thích.

Luồng nền xử lý việc lưu cấu hình và đọc bản chụp từ tiến trình gõ. Trước khi
mở cửa sổ, bước khởi tạo đọc cấu hình ban đầu và kiểm tra bản cài đặt cũ trên
MSIX. Trang Hồ sơ còn đọc và tạo bộ nhớ đệm biểu tượng khi dựng trang. Cần
kiểm tra độ phản hồi khi tệp cấu hình đang bị khóa và khi chưa có biểu tượng
trong bộ nhớ đệm.

## Hỗ trợ và cập nhật

Trang Hỗ trợ hiển thị phiên bản, thời điểm kiểm tra thành công gần nhất và
liên kết ghi chú phát hành. Thanh trạng thái cập nhật chỉ xuất hiện sau khi
phiên Cài đặt yêu cầu thao tác cập nhật. Cửa sổ đã mở cũng có thể nhận yêu
cầu kiểm tra. `UpdateCoordinator` điều phối thao tác và số phiên bản trạng thái.

- Standalone hỗ trợ kiểm tra, tải, xác minh, dừng tiến trình gõ và chạy
  trình cài đặt. Giao diện báo lỗi và cho phép thử lại.
- MSIX mở Microsoft Store để cập nhật và không liên kết phần tải standalone.

Giao diện đọc bản chụp tương thích mà không thăm dò ứng dụng đang nhận phím.
Trang Hỗ trợ chỉ cảnh báo sau khi kiểm tra phát hiện tiến trình gõ không khả
dụng, trạng thái suy giảm hoặc chèn văn bản thất bại.

## Danh sách kiểm tra trực quan

Khi thay đổi khung cửa sổ hoặc thành phần dùng chung, kiểm tra các mục sau.

- Cửa sổ có kích thước cố định `960 x 640`. Bản phát hành không mở console.
- Nội dung giãn hết chiều ngang khi mở hoặc thu gọn ngăn điều hướng.
- Tiêu đề và nhóm điều khiển thẳng hàng. Chuyển trang đưa vùng cuộn về đầu.
- Liên kết trang Chung và tùy chọn kiểu gõ, đặt dấu trên trang Bộ gõ đều
  truy cập được ở tỉ lệ hiển thị 100%, 125% và 150%.
- Chế độ sáng, tối và hệ thống hiển thị rõ chữ, vạch phân cách, tiêu điểm
  bàn phím và trạng thái vô hiệu hóa.
- Đổi giữa hệ thống, tiếng Anh và tiếng Việt cập nhật ngay thanh điều hướng,
  nội dung trang, hộp thoại, trạng thái cập nhật và tên trợ năng.
- Dùng bàn phím đi qua các mục điều hướng, điều khiển và nút hộp thoại theo
  thứ tự hợp lý.
- Lưu không tạo thêm lượt đổi trạng thái hiển thị. Lỗi lưu không báo nạp lại.
- Xem trước gõ tắt phân biệt mục mới, trùng và sai. Sửa, xóa, bỏ qua và ghi
  đè tác động đúng mục.
- Nhập và xuất dữ liệu, khởi động và cập nhật không làm treo giao diện.
- Thêm hồ sơ từ ứng dụng đang chạy hoặc tệp EXE, tìm kiếm, sửa và xóa đúng
  mục. Dòng hồ sơ vẫn dùng được khi thiếu biểu tượng.
- Tổ hợp và nút sửa vừa cột thao tác. Kiểm tra ghi liên tiếp, Đặt lại, Xóa,
  Lưu, Hủy và cảnh báo xung đột.
- Kiểm tra đầy đủ các trạng thái cập nhật standalone. MSIX mở Store.
- Chẩn đoán mặc định tắt. Tạo báo cáo không tải dữ liệu lên mạng.
- Trang Hỗ trợ không cảnh báo khi hoạt động bình thường. Kiểm tra cảnh báo
  khi tiến trình gõ, hook hoặc việc chèn văn bản gặp lỗi.
- Biểu tượng xuất hiện trong Explorer, thanh tiêu đề, thanh tác vụ và Alt+Tab.
- Nhật ký không có cảnh báo thuộc tính bố cục bị bỏ qua.

## Kiểm thử tự động

Kiểm tra đường dẫn và thứ tự trang, cập nhật trạng thái, lưu thành công và
thất bại, ánh xạ cấu hình, danh mục ngôn ngữ, trạng thái khởi động, kiểm tra
và chuyển dữ liệu gõ tắt, giao diện cập nhật theo kênh và phiên bản gói.
Chạy kiểm thử gói UI và `just lint` cùng danh sách trực quan ở trên.

Xem thêm [Gõ tắt](../text-expansion.md) và
[Hướng dẫn phát hành](../../en/releasing.md).
