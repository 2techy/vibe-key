# Chèn văn bản trên Windows

[English](../../en/windows/injection.md) · **Tiếng Việt**

`vibekey-input` mô tả thay đổi văn bản và chuyển cho `HookAdapter`.
[`injection.rs`](../../../platforms/windows/runtime/src/adapters/hook/injection.rs)
lập danh sách sự kiện bàn phím và gửi cả danh sách bằng một lần gọi
`SendInput`. Mô-đun hook lưu cách chèn đã chọn cho cửa sổ, ghép cặp phím bị
chặn và ghi chẩn đoán khi gửi.

## Từ phép sửa đến sự kiện Windows

`InputEffect::ReplaceSuffix` có hai trường.

- `delete_utf16` là độ dài phần cuối cần xóa, tính theo đơn vị mã UTF-16.
  Với các chữ tiếng Việt và chuỗi kích hoạt gõ tắt được hỗ trợ, mỗi ký tự
  cần xóa chiếm một đơn vị.
- `insert` là văn bản cần chèn, có thể rỗng nếu chỉ cần xóa.

`CommitText` chỉ chèn. `PassThrough` và `ResetPlatformComposition` không tạo
sự kiện. Khi không có gì để xóa hay chèn, bộ gửi không gọi Windows.

```mermaid
flowchart LR
    A["InputEffect"] --> P["InjectionPlan"]
    B["OutputProfile đã chọn"] --> P
    P --> C["Mảng INPUT"]
    C --> D["SendInput"]
    D --> E{"Windows nhận đủ?"}
    E -->|Không| F["Xóa ngữ cảnh gõ"]
```

`InjectionPlan` mô tả thứ tự nhấn và nhả Backspace cùng các sự kiện Unicode.
`SendInputSink` chuyển danh sách sang mảng `INPUT`. Hai bộ đệm được dùng lại.
Số sự kiện tăng theo số đơn vị cần xóa và chèn, trong giới hạn của phép sửa.
Bước lập danh sách không đọc cấu hình, tra tiến trình hay truy vấn ô nhập.

Mỗi sự kiện dùng `INPUT_KEYBOARD`, `time = 0` và mang `VIBEKEY_INPUT_MARKER`
trong `dwExtraInfo`. Lượt nhả thêm cờ `KEYEVENTF_KEYUP`. Với văn bản,
`KEYEVENTF_UNICODE` mang một đơn vị UTF-16 trong `wScan`. Ký tự cần cặp
surrogate tạo hai cặp nhấn và nhả.

## Chọn cách chèn

Tiến trình gõ lưu `OutputProfile` trong `HookAdapter` khi nhận biết cửa sổ
trên cùng. Không cần tra lại cửa sổ cho từng phím.

### Default

1. Gửi một cặp nhấn và nhả Backspace cho mỗi đơn vị cần xóa.
2. Gửi một cặp nhấn và nhả Unicode cho mỗi đơn vị UTF-16 cần chèn.

Mọi Backspace tổng hợp đều dùng `KEYEVENTF_SCANCODE`, `wVk = 0` và
`wScan = 0x0E`, gồm cả Backspace bổ sung của Chromium.

### Chromium

Cửa sổ có tên lớp bắt đầu bằng `Chrome_WidgetWin_` thường dùng Chromium.
Riêng VS Code bản ổn định (`Code.exe`, bỏ qua hoa thường) dùng Default
cho mọi cửa sổ. Trình duyệt, Code Insiders và các ứng dụng Electron khác
có lớp trên vẫn dùng Chromium, kể cả khi không lấy được tên tệp thực thi.
Phép so khớp dùng trực tiếp bộ đệm UTF-16 của `GetClassNameW`. Nếu không
lấy được lớp cửa sổ, VibeKey dùng Default.

Khi vừa xóa vừa chèn, Chromium cần thêm bốn sự kiện để xử lý gợi ý tự động.

1. Nhấn và nhả ký tự tạm U+202F NARROW NO-BREAK SPACE để bỏ phần gợi ý.
2. Gửi `delete_utf16 + 1` cặp Backspace để xóa ký tự tạm và phần cần thay.
3. Gửi từng đơn vị UTF-16 của văn bản mới.

Chỉ xóa hoặc chỉ chèn dùng trình tự Default. Cùng một cách áp dụng cho cả
thanh địa chỉ và nội dung trang web. VibeKey không truy vấn ô đang nhận chữ.

## Ví dụ thay `a` bằng `á`

Với Default, `ReplaceSuffix { delete_utf16: 1, insert: "á" }` tạo bốn
sự kiện theo thứ tự nhấn Backspace, nhả Backspace, nhấn Unicode `á`, nhả
Unicode `á`. Bộ gửi gắn dấu nhận diện vào cả bốn rồi gửi cùng lúc.
Tiến trình gõ chặn phím vật lý đã gây ra phép thay và lượt nhả tương ứng.

Hook kiểm tra đúng dấu trong `dwExtraInfo` trước khi xử lý bàn phím, phím tắt
hay ghép chữ. Nhờ vậy VibeKey không xử lý lại sự kiện của chính mình. Chỉ
kiểm tra `LLKHF_INJECTED` sẽ loại cả các phím người dùng chuyển tiếp bằng
công cụ như PowerToys Mouse Without Borders.

## Gửi thiếu sự kiện

`SendInput` trả về số sự kiện Windows chấp nhận. Ngay cả khi nhận đủ, ứng
dụng đích vẫn có thể chưa xử lý chúng. Nếu Windows từ chối một phần hoặc
toàn bộ, `HookAdapter` yêu cầu `InputPipeline` xóa ngữ cảnh ghép chữ
và gõ tắt sau khi gửi. Lượt nhả của phím đã chặn vẫn bị chặn. Phím phân cách
như Space tiếp tục đến ứng dụng.

Không gửi lại phép thay vì có thể xóa nhầm hoặc nhân đôi văn bản. UIPI có
thể chặn việc chèn vào ứng dụng có quyền cao hơn và Windows không phải lúc
nào cũng cho biết đây là nguyên nhân.

## Kiểm tra

Kiểm thử tự động cần bao quát thứ tự Default, cặp surrogate, chỉ xóa, chỉ
chèn, tiền tố Chromium, phép sửa rỗng, tái sử dụng bộ đệm, gửi thiếu sự kiện
và lọc đúng dấu nhận diện.

Thử Chrome, Edge và Brave trên thanh địa chỉ, input, textarea và
contenteditable. Kiểm tra ghép một hoặc nhiều chữ, khôi phục và gõ tắt.
Không được sót vùng chọn, ký tự U+202F, sai vị trí con trỏ, mất hay lặp chữ.

Khi thêm cách chèn, giữ phần nhận diện ngoài bộ lập danh sách, mô tả thứ
tự sự kiện và trường hợp dự phòng, thêm kiểm thử và cập nhật ma trận trong
[Runtime gõ](runtime.md). Chỉ tách lô hoặc thêm độ trễ khi có dữ liệu thử
nghiệm tương thích.

Xem thêm [Kiến trúc Windows](architecture.md), [Bộ gõ](../composition.md) và
[Gõ tắt](../text-expansion.md).
