# Tiến trình gõ trên Windows

[English](../../en/windows/runtime.md) · **Tiếng Việt**

Tiến trình thường trú chạy với `--runtime`. Nó chạy vòng lặp thông điệp,
quản lý khay hệ thống và đồng bộ cấu hình. Mô-đun hook nhận phím, chạy
luồng xử lý gõ dùng chung rồi gửi phép sửa đến ứng dụng đang nhận phím.
Cửa sổ Cài đặt chạy riêng. Xem [Kiến trúc Windows](architecture.md).

## Trạng thái phiên gõ

| Thành phần trong `HookState` | Vai trò |
| --- | --- |
| `KeyboardState` | Theo dõi phím vật lý, phím bổ trợ và Caps Lock |
| `HotkeyManager` | Đối chiếu tổ hợp phím và chọn thao tác |
| `InputPipeline` | Giữ cấu hình có hiệu lực, từ đang ghép, chuỗi và bảng gõ tắt |
| Bảng chặn lượt nhả | Ghép lần nhấn đã chặn với lần nhả tương ứng |
| `HookAdapter` | Lưu `OutputProfile` của cửa sổ đang nhận phím và dùng lại `InjectionPlan` cùng bộ gửi |

Hook chỉ thử lấy khóa trạng thái một lần. Nếu khóa đang bận, hook chuyển tiếp
sự kiện ngay. Bỏ lỡ một sự kiện bàn phím hoặc lần đặt lại do chuột sẽ đánh
dấu cần phục hồi. Lần lấy khóa thành công tiếp theo sẽ cập nhật phím bổ trợ
trái/phải và Caps Lock từ Windows, xóa bảng chặn và trạng thái phím tắt,
hủy ghi tổ hợp và xóa ngữ cảnh gõ trước khi xử lý sự kiện.

## Xử lý bàn phím

1. Loại sự kiện mang dấu nhận diện của VibeKey. Nếu đang ghi phím tắt,
   bộ ghi xử lý và chặn sự kiện.
2. Chặn lượt nhả đã được đánh dấu, cập nhật trạng thái phím vật lý và xét
   [phím tắt](shortcuts.md). Lệnh khôi phục chạy ngay trong hook. Lệnh đổi
   ngôn ngữ hoặc mở Cài đặt được gửi về vòng lặp thông điệp.
3. Phân loại sự kiện còn lại thành chuyển tiếp, xóa ngữ cảnh, chữ cái,
   chữ số hàng trên, Backspace hoặc dấu phân cách.
4. Trong chế độ tiếng Việt, các phím A–Z tham gia ghép chữ. VNI còn dùng
   chữ số hàng trên khi không giữ Shift. Chữ số trên bàn phím số và ký hiệu
   gõ bằng Shift không làm nhiệm vụ thêm dấu.

Ví dụ với Telex `af`, phím `a` đi đến ứng dụng. Khi nhận `f`, phiên gõ
tạo phép thay `a` bằng `à` rồi cập nhật chuỗi gõ tắt theo văn bản hiển thị.
`InputPipeline` chuyển phép sửa cho `HookAdapter`, nơi áp dụng cách
chèn đã chọn cho cửa sổ đích và gọi `SendInput` một lần. Hook chặn
phím `f` và lần nhả tương ứng. Chi tiết các sự kiện nằm trong
[Chèn văn bản](injection.md).

## Khi nào xóa ngữ cảnh

`ContextInvalidation` xóa cả từ đang ghép và chuỗi gõ tắt khi không còn biết
chắc nội dung ngay trước con trỏ.

| Sự kiện | Xử lý |
| --- | --- |
| Điều hướng, dùng tổ hợp lệnh, nhấn nút chuột hoặc cuộn | Xóa ngữ cảnh gõ |
| Đổi cửa sổ đang nhận phím | Xóa ngữ cảnh và trạng thái phím tắt, cập nhật hồ sơ nhập liệu và cách chèn |
| Khóa hoặc mở khóa phiên Windows | Đặt lại trạng thái phím vật lý, bảng chặn, phiên gõ và phím tắt. Cài lại hook khi mở khóa |
| Nạp cấu hình mới hợp lệ | Thay cấu hình, phím tắt và bảng gõ tắt, xóa trạng thái tạm rồi công bố bản chụp |
| Đổi chế độ gõ | Xóa ngữ cảnh gõ |
| Gửi thiếu sự kiện hoặc gửi thất bại | Xóa ngữ cảnh gõ sau khi gửi và giữ ghép cặp nhấn/nhả đã chặn |
| Thoát | Giải phóng trạng thái và gỡ các hook |

Danh sách gợi ý của trình soạn thảo có thể phát sự kiện trợ năng mà con trỏ
vẫn đứng yên. VibeKey không dùng các sự kiện đó để xác định vị trí con trỏ.
Các thao tác đổi bố cục như Win+Space, Alt+Shift, Ctrl+Shift và phím đổi chế
độ IME có thể làm mất ngữ cảnh. Hook không truy vấn bố cục sau mỗi phím nên
không phát hiện được mọi thay đổi bên ngoài.

## Viết hoa đầu câu

Khi bật `input.auto_capitalize` ở chế độ tiếng Việt, `InputPipeline` viết
hoa chữ ASCII đầu tiên sau Enter hoặc sau `.`, `!`, `?` kèm khoảng trắng.
Chữ hoa tiếp tục tham gia ghép chữ bằng Telex hoặc VNI. Nếu cần thay phím
thường bằng chữ hoa, phiên gõ trả về `CommitText`. Chữ số, dấu câu khác và
việc xóa ngữ cảnh sẽ hủy trạng thái chờ viết hoa.

Backspace có thể khôi phục tối đa 16 trạng thái phân cách gần nhất mà không
lưu nội dung đã gõ trong danh sách này. Xóa khoảng trắng duy nhất sau dấu
chấm sẽ hủy viết hoa (`.b`). Gõ lại khoảng trắng sẽ bật lại viết hoa
(`. B`). Xóa hết từ vừa được tự động viết hoa cũng cho phép viết hoa từ thay thế.

## Khôi phục phím gốc

`hotkeys.restore_raw` mặc định là Escape. Đổi tổ hợp ở trang Bộ gõ hoặc
Phím tắt. `InputPipeline::try_restore_raw()` chỉ khôi phục từ đang ghép,
ví dụ `việt` thành `vieejt` hoặc `á` thành `a1` trong VNI. Nếu văn bản
thay đổi, phiên gõ cập nhật chuỗi gõ tắt, đặt lại trạng thái viết hoa và gửi
`ReplaceSuffix` qua `HookAdapter`. Phím chính và lượt nhả tương ứng bị chặn.

Nếu không có gì để khôi phục, hàm trả về `None` và hook phân loại phím như
bình thường. Escape không khớp sẽ xóa ngữ cảnh rồi đi đến ứng dụng.
Dấu phân cách, điều hướng, chuột, đổi cửa sổ, nạp lại cấu hình hoặc gửi thiếu
sự kiện đều kết thúc từ có thể khôi phục.

## Gõ tắt và khôi phục thông minh

Gõ tắt hoạt động độc lập trong cả hai chế độ. Phiên gõ theo dõi văn bản sau
khi ghép chữ ở chế độ tiếng Việt và ký tự gốc ở chế độ tiếng Anh. Khi có dấu
phân cách, phiên gõ đối chiếu chuỗi hiển thị trước khi kết thúc từ. Nếu
khớp, VibeKey thay phần cuối văn bản. Dấu câu có thể tiếp tục một chuỗi gõ
tắt. Phím phân cách vẫn đi tới ứng dụng. Xem [Gõ tắt](../text-expansion.md).

Ở chế độ tiếng Việt, `input.smart_restore` cho phép khôi phục chuỗi phím khi
gặp `@`, `_`, `/` hoặc `\`, rồi giữ nguyên các ký tự tiếp theo. Gõ tắt
được ưu tiên nếu dấu câu làm khớp hoặc tiếp tục một chuỗi. Một chữ thường
theo sau bởi chữ hoa cũng có thể kích hoạt khôi phục, trừ chữ hoa dùng làm
lệnh Telex. Space, Enter, Tab hoặc việc xóa ngữ cảnh kết thúc chế độ gõ
nguyên văn. Backspace có thể xóa dấu đã kích hoạt chế độ này.

## Hồ sơ nhập liệu theo ứng dụng

Trang Hồ sơ cho phép chọn tệp EXE hoặc ứng dụng đang hiển thị. VibeKey đối
chiếu chính xác tên tệp thực thi, bỏ qua khác biệt hoa thường của ký tự ASCII.
Các trường không khai báo kế thừa cấu hình chung. Ví dụ sau tắt ghép chữ và
gõ tắt cho Chrome, bật viết hoa tự động trong Notepad.

```yaml
app_profiles:
  - executable: chrome.exe
    executable_path: 'C:\Program Files\Google\Chrome\Application\chrome.exe'
    language_mode: English
    expansion_enabled: false
  - executable: notepad.exe
    auto_capitalize: true
```

Khi đổi cửa sổ, vòng lặp thông điệp lấy tên tệp, tìm hồ sơ, áp dụng cấu hình
và xóa ngữ cảnh. Nếu không có hồ sơ, đổi ngôn ngữ bằng phím tắt hoặc khay hệ
thống sẽ lưu chế độ chung. Nếu có hồ sơ, thay đổi tạm thời hết hiệu lực ngay
lần đổi cửa sổ tiếp theo, kể cả khi hai cửa sổ thuộc cùng ứng dụng.

Đường dẫn chỉ dùng để lấy biểu tượng. Bộ nhớ đệm PNG đặt tại
`%LOCALAPPDATA%\VibeKey\icons`. Khi không có biểu tượng, giao diện dùng biểu
tượng thay thế. Không thể khớp theo đường dẫn, ký tự đại diện, tiêu đề hay
lớp cửa sổ. Những ứng dụng trùng tên tệp hoặc cùng dùng
`ApplicationFrameHost.exe` có thể dùng chung hồ sơ.

## Đo hiệu năng

Quy trình đo độ trễ gõ, tài nguyên dài hạn và thời gian mở Cài đặt được
trình bày trong [Tài liệu đo hiệu năng Windows](profiling.md). Kết quả thủ
công hiện có cùng điều kiện build được tóm tắt bên dưới.

## Vòng lặp thông điệp

Luồng nhận thông điệp cũng là luồng nhận callback của hook. Việc chậm đọc tệp
hoặc tra cứu tiến trình trong phần xử lý thông điệp vẫn có thể làm trễ bàn
phím. Vòng lặp đảm nhiệm các việc sau.

- Lưu chế độ nhập, phát âm báo khi dùng phím tắt, cập nhật nhãn và biểu
  tượng khay theo ngôn ngữ và giao diện Windows.
- Mở hoặc đóng Cài đặt, đọc và áp dụng cấu hình mới hơn phiên bản đang dùng.
- Công bố bản chụp trạng thái khi nạp cấu hình, đổi cửa sổ hoặc thay đổi kết
  quả chèn văn bản. Việc đổi cửa sổ không cần tạo phiên bản YAML mới.
- Nhận kết quả kiểm tra cập nhật, xử lý lệnh thoát hoặc bàn giao cho trình
  cài đặt standalone.

### Trạng thái tương thích

VibeKey truy vấn tên tệp để chọn hồ sơ và lớp cửa sổ để chọn cách chèn kể
cả khi tắt chẩn đoán. Bản chụp chỉ giữ thông tin nhận diện ứng dụng, lớp cửa
sổ, kiến trúc và trạng thái giả lập khi được phép. Nó không chứa đường dẫn
đầy đủ, tiêu đề cửa sổ, dòng lệnh, văn bản đã gõ hoặc độ dài chính xác của
phép sửa. Xem [Chẩn đoán](../diagnostics.md).

Bản chụp phản ánh chế độ gõ, kiểu gõ, cách chèn và kết quả gửi sự kiện.
Cờ hook có thể vẫn báo hoạt động nếu cài lại thất bại sau khi mở khóa.
Thay đổi riêng về kết quả chèn dùng lại thông tin cửa sổ đã lưu và giữ
nguyên ngữ cảnh gõ.

### Khởi động và cập nhật

Cài đặt quản lý đăng ký khởi động, chạy tệp chính mà không thêm tham số.
Bản standalone dùng giá trị Run trong HKCU và cần xác nhận trước khi sửa
lệnh không thuộc VibeKey. MSIX dùng `VibeKeyStartup` và tôn trọng lựa chọn
tắt của người dùng hoặc chính sách hệ thống.

Cả hai kênh có thể kiểm tra cập nhật khi khởi động. Sau khi kiểm tra thành
công, VibeKey bỏ qua lần kiểm tra tự động trong vòng 24 giờ. Sau khi lỗi,
thời gian chờ thử lại có thể là 30 phút. Kiểm tra thủ công trên standalone
bỏ qua hai giới hạn này. MSIX truy vấn StoreContext và mở Store để cập nhật.

## Giới hạn

- Bộ chuyển phím không xử lý đầy đủ các bố cục khác và phím chết.
- UIPI có thể chặn `SendInput` với ứng dụng chạy ở mức đặc quyền cao hơn.
- Ô mật khẩu và phiên từ xa không có xử lý riêng. Hồ sơ có thể tắt ghép
  chữ và gõ tắt nhưng hook và phím tắt vẫn hoạt động.
- Chuỗi gõ tắt dùng ASCII in được, không có khoảng trắng. Văn bản thay thế
  là Unicode trên một dòng.
- Trò chơi và phần mềm chống gian lận có thể hạn chế hook toàn hệ thống.
- CI biên dịch chéo ARM64 từ x64. Cần thử trực tiếp trên máy ARM64.

## Ma trận tương thích

Kiểm tra từng mục trên Windows 10 và 11 x64 cùng Windows 11 ARM64 bản địa.

| Ứng dụng hoặc môi trường | Mức yêu cầu | Kiểm tra thủ công |
| --- | --- | --- |
| Notepad | Bắt buộc | Mọi kiểu gõ, `gi`/`qu`, `uơ`/`ươ`, bỏ dấu muộn, khôi phục, Backspace, chữ số và Shift |
| Edge, Chrome, Brave | Bắt buộc | Gợi ý thanh địa chỉ, input, textarea, contenteditable, ghép chữ, gõ tắt, xóa ngữ cảnh |
| VS Code và JetBrains IDE | Bắt buộc | Mọi kiểu gõ, bỏ dấu muộn, khôi phục, Backspace, gõ tắt và phím tắt |
| Windows Terminal | Tùy môi trường | Không mang ngữ cảnh hoặc chuỗi gõ tắt sang lệnh khác |
| Mouse Without Borders | Bắt buộc | Ghép chữ với phím chuyển tiếp và loại sự kiện VibeKey tự tạo |
| League of Legends | Theo dõi | Cửa sổ chính, toàn màn hình, không viền, trò chuyện, Alt+Tab, phím tắt |
| Google Play Games trên PC | Theo dõi | Xóa một hoặc nhiều ký tự trong bản nháp, bỏ dấu muộn và chuyển về trình soạn thảo |
| Ứng dụng chạy quyền cao | Giới hạn đã biết | Kiểm tra việc UIPI chặn chèn vào ứng dụng có quyền cao hơn |
| Remote Desktop | Theo dõi | So sánh hook và kết quả gõ ở hai đầu phiên |
| Ô mật khẩu | Theo dõi | Dùng dữ liệu giả để kiểm tra chuyển tiếp và xóa ngữ cảnh |

So sánh một tổ hợp có phím bổ trợ và phím chính chưa được đăng ký với một
tổ hợp đã được Windows hoặc ứng dụng khác đăng ký. Xem giới hạn của phép
thử trong [Phím tắt](shortcuts.md).

## Kết quả kiểm tra thủ công

Các kết quả chỉ áp dụng cho cấu hình trong bảng. Dùng
[phiếu kiểm tra](#phiếu-kiểm-tra-bản-phát-hành) cho bản cần phát hành.

| Ứng dụng | Kết quả | Phạm vi |
| --- | --- | --- |
| Thanh địa chỉ Chrome 159 | Khi Chrome tự chọn `gs` sau `chrome://fla`, thay `a` bằng `à` cho ra `chrome://flaà` với Default và `chrome://flà` với Chromium. | Hai lần thử mỗi cách chèn, không gửi địa chỉ. |
| VS Code 1.150.0 | Cả 512 từ đều khớp qua hai lượt thử với hai cách chèn. | Hồ sơ mới, tắt tiện ích, kiểm tra tệp văn bản qua lưu tự động. Chưa thử terminal, webview và cửa sổ gợi ý. |
| Google Play Games trên Windows 11 x64 | Gõ `af` bằng Telex đơn giản để lại cả `a` và `à` trong ô chat. Với cấu hình riêng `scan_code_backspace`, gõ `chafo moji nguowif` sau `xin ` cho ra `xin chào mọi người`. | Bản nháp chưa gửi trong một game chạy bằng `crosvm.exe`. Cần kiểm tra cách dùng mã quét chung cho các ứng dụng. |
| Hộp thoại phím tắt | Đã kiểm tra nhãn phím, Đặt lại, Xóa và đóng mà không lưu trong giao diện tối tiếng Việt. | Chỉ thử giao diện bản phát triển. Cần tiến trình gõ cùng bản dựng để kiểm tra ghi phím, tổ hợp Win, đồng bộ, hủy ghi và khôi phục. |

### Độ trễ thay chữ

Đo trên bản release cục bộ khi gõ Telex `af`, tính bằng mili giây từ lúc
vào bộ chuyển đổi đến khi `SendInput` trả về. Tiến trình thường trú đã cài
vẫn chạy. Tải máy và các hook khác có thể ảnh hưởng đến số đo.
Các phân vị cao chỉ mang tính tham khảo khi số mẫu ít.

| Ứng dụng | Cách chèn | Số lần đúng | p50 | p95 | p99 |
| --- | --- | ---: | ---: | ---: | ---: |
| Win32 EDIT | Default | 256/256 | 1,36 | 2,07 | 2,48 |
| Notepad 11.2609.11.0 | Default | 64/64 | 4,51 | 6,99 | 8,20 |
| Ô HTML trên Chrome 159.0.8154.108 | Chromium | 64/64 | 6,23 | 8,92 | 10,04 |
| Cùng ô Chrome trong lượt đo riêng | Default | 64/64 | 1,95 | 3,20 | 4,14 |
| VS Code 1.150.0 | Chromium | 16/16 | 5,98 | 8,19 | 8,19 |

Với EDIT, thời gian đến lúc đọc được chữ cuối cùng lần lượt là
4,11/5,48/6,33 ms ở p50/p95/p99. Xem [hướng dẫn đo](profiling.md)
để biết cách xác định mốc thời gian và so sánh trên VS Code.

## Phiếu kiểm tra bản phát hành

Tự chạy các bước kiểm tra này trong phiên Windows dành cho thử nghiệm. Sao
chép bảng cho bản phát hành cần kiểm tra và ghi phiên bản VibeKey, build hoặc
commit, kênh phân phối, phiên bản và build Windows, cùng kiến trúc bộ xử lý.
Ghi `Đạt`, `Không đạt` hoặc `Chưa chạy` cho mỗi mục, kèm phiên bản ứng dụng
và các bước tái hiện nếu có. Ghi kết quả mới cho từng bản dựng.

| Phiên bản/build và kênh VibeKey | Build Windows và kiến trúc | Ứng dụng và nội dung kiểm tra | Kết quả | Ghi chú |
| --- | --- | --- | --- | --- |
| `phiên bản / build / kênh` | `build Windows / kiến trúc` | Tổ hợp và thay thế văn bản trên Notepad, Chrome/Edge/Brave và VS Code | Chưa chạy | Ghi một dòng cho mỗi ứng dụng và kiểu gõ |
| `phiên bản / build / kênh` | `build Windows / kiến trúc` | Các mục tương thích còn lại ở trên | Chưa chạy | Ghi một dòng cho mỗi mục |
| `phiên bản / build / kênh` | `build Windows / kiến trúc` | Đổi foreground, đổi bố cục, mở khóa phiên và khôi phục khi ghi phím tắt | Chưa chạy | Ghi thao tác và trạng thái cần reset |

## Kiểm tra

```powershell
just check-runtime
just test "-p vibekey-windows-runtime"
```

Lệnh thứ hai kiểm tra các thành phần Windows. Kiểm thử tích hợp của phần
dùng chung chạy với `just test-integration "-p vibekey-input"`. Xem
[Kiểm thử](../testing.md).

Kiểm tra ánh xạ cấu hình, phân loại phím, chặn lượt nhả, lọc sự kiện tổng hợp,
đổi cửa sổ, chuột, phím tắt, gõ tắt, gửi thiếu sự kiện, giới hạn một tiến trình,
khay hệ thống và giải phóng tài nguyên. Kiểm thử tự động không thay thế việc
chạy ma trận tương thích thủ công.

## Tài liệu liên quan

- [Kiến trúc Windows](architecture.md)
- [Core engine](../composition.md)
- [Gõ tắt](../text-expansion.md)
- [Cài đặt](../settings.md)
- [Chèn văn bản](injection.md)
- [Phím tắt](shortcuts.md)
