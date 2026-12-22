# Gõ tắt

[English](../en/text-expansion.md) · **Tiếng Việt**

## Tạo từ gõ tắt

1. Mở **Gõ tắt** và chọn **Bật gõ tắt**.
2. Chọn **Thêm gõ tắt**. Nhập `brb` vào **Từ khóa**, nhập
   `be right back` vào **Nội dung** rồi chọn **Lưu**.
3. Chuyển sang chế độ tiếng Anh. Trong Notepad, gõ `brb` rồi nhấn phím
   cách. Bạn sẽ thấy **be right back** kèm một khoảng trắng.

Danh sách mặc định có quy tắc `dc` → `được`. Toàn bộ từ phải khớp nên
`149dc` vẫn giữ nguyên. Xem [Nhập và xuất](#nhập-và-xuất) để chuyển
danh sách sang máy khác.

## Quy tắc và chữ hoa

| Trường | Điều kiện |
| --- | --- |
| `shortcut` | 1–64 ký tự ASCII in được, không có khoảng trắng. Không được trùng khi bỏ qua khác biệt hoa thường. |
| `value` | 1–1.024 giá trị vô hướng Unicode, có ít nhất một ký tự khác khoảng trắng, không chứa CR hoặc LF. |

Trình chỉnh sửa và chức năng nhập tệp loại bỏ khoảng trắng ở hai đầu.
Khi viết YAML cũng nên theo quy ước này. VibeKey tra cứu không phân biệt
hoa thường trong bảng mã ASCII và chỉ xét các chữ cái khi quyết định viết hoa.

| Chuỗi gõ | Kết quả | Quy tắc |
| --- | --- | --- |
| `dc` | được | Toàn chữ thường hoặc không có chữ cái thì giữ nguyên nội dung thay thế. |
| `Dc` | Được | Chữ đầu viết hoa và các chữ sau viết thường thì viết hoa ký tự đầu của nội dung thay thế. |
| `DC` | ĐƯỢC | Toàn chữ hoa, kể cả khi chỉ có một chữ cái, thì viết hoa cả nội dung thay thế. |
| `dC` | được | Hoa thường xen kẽ thì giữ nguyên nội dung thay thế. |

## Ghép chữ và ranh giới từ

`vibekey-input` điều phối [bộ gõ](composition.md) và `vibekey-expansion`.
Ở chế độ tiếng Việt, phiên gõ tắt theo dõi **kết quả hiển thị** sau khi gõ,
khôi phục và xóa. Ví dụ, Telex đổi `as` thành `á` nên quy tắc `as` chỉ có
thể khớp nếu bạn khôi phục chuỗi gốc. Ở chế độ tiếng Anh, phiên gõ tắt
theo dõi trực tiếp các ký tự và phím Backspace.

- Space, Enter và Tab kết thúc chuỗi và kích hoạt tra cứu toàn bộ chuỗi.
- Nếu thêm dấu câu vẫn tạo thành tiền tố của một quy tắc, VibeKey tiếp tục
  theo dõi ngay cả khi đã gõ đủ từ viết tắt. Quy tắc `->` sẽ được thay thế
  ở ranh giới tiếp theo.
- Nếu không, VibeKey tra chuỗi trước dấu câu. Dấu câu đó có thể bắt đầu
  chuỗi mới nếu có quy tắc tương ứng như `#hcm`.

VibeKey tra cứu trước khi kết thúc ghép chữ hoặc khôi phục thông minh.
Nếu một dấu hiệu khôi phục nối tiếp tiền tố, tính năng khôi phục thông minh
giữ tiền tố đang hiển thị và giữ nguyên các ký tự tiếp theo. Khi khớp,
phiên gõ trả về `InputEffect::ReplaceSuffix`.
[Lớp chèn văn bản Windows](windows/injection.md) xử lý việc thay thế và
phím kết thúc chuỗi.

## Giới hạn phiên gõ

`ExpansionTable` lưu quy tắc và tiền tố đã chuẩn hóa. Windows tạo bảng
khi đọc cấu hình kể cả khi tắt gõ tắt toàn cục, vì từng ứng dụng có thể bật
riêng. Phiên tắt gõ tắt nhận bảng trống.

`ExpansionSession` theo dõi ký tự, thay đổi đoạn cuối và Backspace. Nếu
một thao tác xóa vượt quá chuỗi đang theo dõi, phiên sẽ được đặt lại.
Khi chuỗi vượt quá 64 ký tự, VibeKey dừng theo dõi cho đến ranh giới hoặc
lần đặt lại tiếp theo. Xóa bớt ký tự sau khi tràn không kích hoạt đối sánh
một phần ở cuối chuỗi.

Khi mất ngữ cảnh, đổi cấu hình hoặc chèn văn bản không trọn vẹn, cả trạng
thái ghép chữ lẫn gõ tắt đều bị xóa. Xem [Kiến trúc](architecture.md).

## Nhập và xuất

Trong **Gõ tắt → Nhập hoặc xuất**, chọn **Xuất** để sao lưu danh sách
hoặc **Nhập** để xem trước nội dung tệp trước khi lưu.

Tệp xuất dùng YAML mã hóa UTF-8 và chỉ chứa các quy tắc. Kiểm tra nội dung
riêng tư trước khi chia sẻ.

```yaml
format: vibekey-text-expansions
version: 1
entries:
  - shortcut: dc
    value: được
  - shortcut: "#hcm"
    value: Hồ Chí Minh
```

Có thể nhập tệp theo mẫu trên hoặc văn bản UTF-8 với mỗi dòng gồm
`shortcut:value`. Khi đọc văn bản, VibeKey bỏ qua dòng trống và dòng bắt
đầu bằng `;`. Dấu hai chấm đầu tiên phân cách hai trường. Viết `::colon`
để ánh xạ `:` thành `colon`.

Bộ phân tích nhận tối đa 1 MiB và 10.000 mục đã phân tích. Dữ liệu sai mã
UTF-8, tệp YAML không đúng cấu trúc hoặc phiên bản chưa hỗ trợ sẽ bị từ chối.
Bản xem trước đếm quy tắc mới, quy tắc xung đột với dữ liệu đã lưu và dòng
không hợp lệ. Mỗi từ viết tắt chỉ giữ lần xuất hiện hợp lệ đầu tiên trong tệp.
Chọn bỏ qua để giữ quy tắc có sẵn hoặc ghi đè để thay thế.
[Cài đặt](settings.md) lưu toàn bộ cấu hình đã gộp trước khi thông báo cho
tiến trình thường trú.

## Kiểm thử

```powershell
just test "-p vibekey-expansion -p vibekey-settings -p vibekey-input"
```

Kiểm tra giới hạn, hoa thường, dấu câu trong tiền tố, tràn bộ đệm, sửa chuỗi
hiển thị, Backspace và xung đột khi nhập. Xem [Runtime Windows](windows/runtime.md)
để kiểm tra trên ứng dụng thực tế.
