# Đo hiệu năng Runtime Windows

**Tiếng Việt** · [English](../../en/windows/profiling.md)

Dùng các quy trình này để đo độ trễ gõ, tài nguyên runtime và thời gian mở
Cài đặt. Ghi kèm build executable, build Windows, kiến trúc, phiên bản ứng
dụng đích và workload. Chỉ so sánh các điều kiện tương đương vì tải máy và
các hook đã cài có thể ảnh hưởng thời gian.

## Báo cáo độ trễ gõ

Chế độ đo mặc định tắt. Thoát runtime đang chạy trước. Chạy lệnh sau trong
PowerShell, gõ thử Telex `af` trong tài liệu nháp rồi thoát VibeKey từ khay
hệ thống để hoàn tất báo cáo.

```powershell
$report = Join-Path $env:TEMP "vibekey-$([guid]::NewGuid()).csv"
$env:VIBEKEY_INPUT_LATENCY_REPORT = $report
try { just run-runtime } finally { Remove-Item Env:VIBEKEY_INPUT_LATENCY_REPORT }
Import-Csv $report
```

Dùng đường dẫn mới. Nếu tệp đã tồn tại hoặc không tạo được, bộ gõ vẫn chạy
và tắt phép đo. Để đo hiệu năng sử dụng thực tế, chạy bản release với
`--runtime` và cùng biến môi trường. So sánh cùng cấu hình build, ứng dụng và
workload. Buộc dừng tiến trình có thể khiến tệp trống.

Khi tắt đo, hook và hàm gửi phím kiểm tra trạng thái riêng của luồng rồi bỏ
qua đọc đồng hồ, cấp phát mẫu và ghi báo cáo. Luồng hook giữ thời lượng của
8.192 batch đầu tiên trong bộ nhớ cấp phát sẵn. Sau khi gỡ hook, CSV ghi số
mẫu và p50, p95, p99 theo nanô giây bằng phương pháp hạng gần nhất. Báo cáo
không chứa phím hoặc dữ liệu cửa sổ.

| Chỉ số | Khoảng thời gian |
| --- | --- |
| `hook_to_send` | Sau khi lọc sự kiện VibeKey, từ trước khi thử lấy khóa đến khi chuẩn bị xong batch native |
| `send_input` | Thời gian bên trong lời gọi gửi phím của Windows |
| `hook_to_send_complete` | Tổng hai khoảng trên theo từng batch trước khi tính phân vị |

Phím đi thẳng tới ứng dụng không tạo mẫu. Lần gửi thất bại hoặc chỉ gửi được
một phần vẫn được tính. Phép đo kết thúc khi Windows trả về, chưa xác nhận
ứng dụng đã xử lý phím. Adapter theo dõi phím bổ trợ cục bộ, dùng lại profile
cửa sổ và không truy vấn layout hoặc cửa sổ cho từng phím. Mỗi lần thay chữ
chỉ gửi một batch, kể cả phần bổ sung dành cho Chromium.

Để chạy phép đo lặp lại với gửi phím giả lập và không cài hook toàn hệ thống:

```powershell
just test "-p vibekey-windows-runtime --release --no-capture latency_samples_follow"
```

Bài thử đo xử lý adapter và chuyển đổi dữ liệu native cho 2.048 lần thay chữ
Telex. Mỗi profile chạy 512 lần `af` và 512 lần `uow`, cách nhau bằng khoảng
trắng. Default gửi lần lượt 4 và 8 sự kiện; Chromium gửi 8 và 12. Phép thử
không tính thời gian gửi phím qua Windows hay lấy khóa trạng thái hook.

Để thử gửi phím thật, mở khóa Windows, nhả phím bổ trợ và không dùng chuột
hay bàn phím trong lúc chạy bài thử tự chọn sau trên desktop.

```powershell
just test "-p vibekey-windows-runtime --release --no-capture --run-ignored only live_win32_replacement_latency"
```

Bài thử mở ô EDIT Win32 riêng, đặt sẵn `a` và đưa sự kiện Telex vào mô-đun
hook qua khóa trạng thái không chặn. Nó gửi Backspace và Unicode thật. Hook tạm kiểm tra
focus khi chuyển phím. Bài thử dừng khi mất focus, có phím bổ trợ đang giữ
hoặc nội dung sai. `edit_text_observed` đo từ lúc xử lý `f` đến khi ô chứa
chính xác `à`, gồm xử lý hàng đợi và đọc nội dung. Khoảng này chưa gồm nhận
phím vật lý, vẽ chữ lên màn hình hay độ trễ hiển thị.

## Đọc kết quả đo

Trên bản biên dịch tối ưu bằng Rust 1.95, mỗi cặp kiểm tra khi tắt đo có
trung vị khoảng 4 ns qua 11 cặp thử, mỗi biến thể tám triệu lần gọi.
Phép đo mô phỏng hàm nhận sự kiện, không cài hook hay gửi phím.

Trong [phép thử VS Code 1.150.0](runtime.md#kết-quả-kiểm-tra-thủ-công),
bảng dưới ghi p50/p95 theo mili giây cho mỗi đợt thay chữ đến khi
`SendInput` trả về. Mỗi cách chèn dùng 64 từ, không tính thời gian tự lưu.

| Telex | Số đợt mỗi cách chèn | Chromium | Default |
| --- | ---: | ---: | ---: |
| `af` | 64 | 5,03 / 7,08 | 2,59 / 3,99 |
| `uow` | 64 | 7,56 / 10,09 | 4,70 / 5,86 |
| `dduowcj` | 192 | 7,44 / 12,29 | 5,02 / 8,80 |

Khi đảo thứ tự thử trên mẫu 32 từ, trung vị của Chromium và Default lần
lượt là 4,78 và 3,59 ms cho `af`, 8,09 và 8,15 ms cho `uow`. Nên kiểm tra
qua nhiều lượt trước khi kết luận về chênh lệch nhỏ.

## Theo dõi tài nguyên dài hạn

Build executable standalone x64 bằng `just release x64` trước khi chạy
runtime thử nghiệm. Tệp nằm tại
`target\x86_64-pc-windows-msvc\release\vibekey-windows.exe`. Chạy với
`--runtime` trong phiên thử nghiệm chưa có VibeKey resident. Dùng đường dẫn
báo cáo mới và thay `1234` bằng PID runtime vừa khởi động. Để runtime nhàn
rỗi làm mốc hoặc dùng máy bình thường để ghi workload.

```powershell
$runtimePid = 1234
$soakReport = Join-Path $env:TEMP "vibekey-soak-$([guid]::NewGuid()).csv"
.\platforms\windows\scripts\measure-windows-runtime.ps1 -RuntimePid $runtimePid -ReportPath $soakReport -DurationSeconds 14400 -IntervalSeconds 60
```

CSV ghi thời gian CPU tích lũy, phần trăm CPU trong mỗi khoảng so với một lõi
logic, working set, bộ nhớ riêng, số handle và số thread. Nếu tiến trình
thoát, script ghi dòng trạng thái cuối với mã thoát rồi dừng. So sánh mức tài
nguyên trong toàn bộ lần đo và kiểm tra mức tăng kéo dài sau từng giai đoạn
workload.

## Thời gian mở Cài đặt

Dùng executable release tương ứng trên desktop tương tác, đóng Cài đặt và
giữ runtime được chỉ định chạy suốt phép đo. Trước mỗi lần mở, script xác
nhận resident được chỉ định sở hữu cửa sổ khay và Cài đặt đang đóng. Script
mở `--settings` với thư mục dữ liệu ứng dụng tạm, đợi cửa sổ chính, đóng tiến
trình con rồi lặp lại. Không thao tác với các cửa sổ thử nghiệm khi chạy.

```powershell
$settingsReport = Join-Path $env:TEMP "vibekey-settings-$([guid]::NewGuid()).csv"
.\platforms\windows\scripts\measure-windows-runtime.ps1 -RuntimePid $runtimePid -ReportPath $settingsReport -SettingsExe .\target\x86_64-pc-windows-msvc\release\vibekey-windows.exe -SettingsCycles 10
```

Thời gian mở là thời gian đến khi script phát hiện cửa sổ chính hiển thị qua
polling mỗi 25 ms. CSV cũng ghi mức tài nguyên của Cài đặt lúc phát hiện,
thời gian đóng và mức tài nguyên resident sau mỗi lần đóng. Xem chuỗi chu kỳ
để theo dõi thời gian mở và mức tăng tài nguyên resident kéo dài.
