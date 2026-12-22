# Khái niệm cốt lõi

[English](../en/concepts.md) · **Tiếng Việt**

Xét chuỗi `dduowcj` trong [luồng xử lý của VibeKey](architecture.md). Với
Telex, người dùng thấy `được`. Bộ gõ giữ đủ thông tin để sửa từ này.
Phiên gõ tắt theo dõi chuỗi đang hiển thị.

## Đầu vào và ngữ cảnh

| Thuật ngữ | Ý nghĩa |
| --- | --- |
| Phím vật lý | Sự kiện nhấn hoặc nhả phím kèm trạng thái các phím bổ trợ do hệ điều hành cung cấp. Chữ số ở hàng phím chính và bàn phím số có thể tạo cùng ký tự từ hai sự kiện khác nhau. |
| Ký tự logic | Giá trị vô hướng Unicode mà nền tảng chuyển cho phiên gõ sau khi xử lý phím vật lý. Bộ gõ nhận ký tự phù hợp qua `EngineInput::Character`. |
| Kiểu gõ | Quy tắc ánh xạ ký tự thành lệnh. Telex dùng chữ cái, Simple Telex giữ nguyên `w` đứng riêng và VNI dùng chữ số. |
| Ranh giới từ | Space, Enter, Tab hoặc dấu câu. Kết thúc ghép chữ và có thể kích hoạt gõ tắt. Dấu câu cũng có thể nối tiếp từ viết tắt. |
| Ngữ cảnh mất hiệu lực | Điều hướng, mất tiêu điểm hoặc chèn thiếu văn bản khiến vị trí hay nội dung trước con trỏ không còn chắc chắn. VibeKey xóa trạng thái tạm và bỏ qua việc tra từ gõ tắt. |

## Ghép chữ

[Phiên ghép chữ](composition.md) theo dõi một từ trong lúc người dùng còn có thể
sửa nó. **Chuỗi gốc** gồm các ký tự logic trước khi áp dụng quy tắc tiếng Việt.
**Bộ đệm chuẩn** lưu chữ cái gốc, kiểu viết hoa hay thường, dấu phụ và nét
gạch của từng chữ, cùng thanh điệu và vị trí đặt dấu của cả từ. Kết quả hiển
thị dùng ký tự Unicode dựng sẵn.

**Lệnh** yêu cầu thay đổi như thêm dấu móc, dấu trăng, dấu mũ, nét gạch,
thêm hoặc bỏ dấu thanh. Mỗi kết quả có thể tạo ra là một **phương án**.
Bộ kiểm tra âm tiết phân loại phương án thành hợp lệ (`Valid`), tiền tố có
thể hoàn thiện (`ValidPrefix`) hoặc không hợp lệ (`Invalid`). Bộ gõ ưu tiên
âm tiết hợp lệ rồi mới đến tiền tố và dùng thứ tự cố định trong từng nhóm.
**Cách đặt dấu** quyết định nguyên âm nào mang dấu thanh, như `hòa` theo
kiểu truyền thống và `hoà` theo kiểu hiện đại.

### Cặp nguyên âm có dấu móc

Tùy thứ tự gõ, chuỗi `uo` đi qua các trạng thái khác nhau.

| Trạng thái | Ý nghĩa |
| --- | --- |
| Chờ thêm dấu móc | Bộ đệm đang có `uơ` và vẫn có thể đổi `u` thành `ư`. |
| Chờ ghép cặp | `ư` chờ `o` để tạo `ươ`. |
| Cặp chưa hoàn chỉnh | VNI giữ `ưo` để lệnh bổ sung có thể hoàn thiện cặp. |
| Cặp đã xác nhận | Cặp đã hoàn chỉnh. Thao tác sửa tiếp theo không tự đưa cặp về trạng thái chờ. |

## Chỉnh sửa và khôi phục

- **Điểm lưu** ghi nhận trạng thái trước một phép biến đổi có thể lặp lại.
  Gõ lại phím lệnh có thể hoàn tác biến đổi và giữ nguyên phím vừa gõ.
  Trong VNI, `a11` cho ra `a1`.
- **Xử lý lại** dựng lại từ dựa trên chuỗi gốc đã lưu. Dấu vết xử lý liên kết
  thay đổi hiển thị với phím gốc để Backspace xóa đúng phần cần xóa.
- **Hoàn tác nội bộ** đánh dấu phím lệnh là ký tự thường khi không thể giữ
  phép biến đổi trong lúc xử lý lại.
- **Khôi phục** yêu cầu sửa văn bản hiển thị để trả lại ký tự gốc. Lệnh khôi
  phục phím gốc kết thúc phiên ghép chữ kể cả khi văn bản không cần sửa.

**Thao tác đầu ra** là yêu cầu của bộ gõ để cho phím đi qua, thay đoạn cuối,
khôi phục ký tự gốc hoặc xóa trạng thái ghép chữ. Phiên gõ dùng kết quả này
để theo dõi chuỗi hiển thị và yêu cầu nền tảng xử lý. Xem
[Chèn văn bản trên Windows](windows/injection.md).

## Gõ tắt

[Quy tắc gõ tắt](text-expansion.md) ánh xạ từ viết tắt ASCII thành nội dung
Unicode trên một dòng. **Chuỗi hiển thị** là phần văn bản dự kiến ngay trước
con trỏ, cập nhật sau khi gõ và ghép chữ. Khi gặp ranh giới phù hợp, VibeKey
tra toàn bộ chuỗi đó. Ví dụ, quy tắc `dc` có thể thay `dc` và giữ nguyên
`149dc`.
