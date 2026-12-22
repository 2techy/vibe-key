# Kiểm thử VibeKey

[English](../en/testing.md) · **Tiếng Việt**

Chọn tầng thấp nhất quan sát được hành vi cần kiểm tra. Dùng kiểm thử đơn vị
cho bộ phân tích hoặc máy trạng thái nội bộ. Kiểm tra luồng công khai qua
kiểm thử tích hợp. Gom đầu vào tương đương vào bảng có tên từng trường hợp.
Cần kiểm tra thủ công hook bàn phím, phản ứng của ứng dụng nhận phím và
giao diện WinUI thực tế.

[Kiểm thử đối chiếu cách xuất chữ](../../crates/input/tests/backend_equivalence.rs)
so sánh kết quả hiển thị của hai cách xuất chữ được mô phỏng. Một cách sửa
đoạn cuối, cách kia cập nhật vùng văn bản đang soạn.

## Chạy lệnh từ thư mục gốc

Đặt toàn bộ danh sách package trong một cặp dấu nháy. Ví dụ, khi sửa cách
khôi phục từ, hãy kiểm tra cả quy tắc trong `composition` lẫn kết quả luồng nhập liệu gửi
cho lớp tích hợp.

```powershell
just test-unit "-p vibekey-composition"
just test-integration "-p vibekey-input"
just test "-p vibekey-composition -p vibekey-input"
```

| Phần thay đổi | Nội dung kiểm tra | Lệnh và hướng dẫn |
| --- | --- | --- |
| Bộ gõ | Từ hợp lệ, đang gõ, sai, khôi phục, chỉnh sửa và ranh giới từ | Các lệnh cho `composition` và `input` ở trên |
| Gõ tắt và luồng nhập liệu | Văn bản sau khi đặt dấu, khớp tại ranh giới, hủy ngữ cảnh và chuyển chế độ | `just test "-p vibekey-expansion -p vibekey-input"` |
| Cài đặt | Cấu trúc, tính hợp lệ, lưu nguyên tử, khôi phục và nạp lại | `just test "-p vibekey-settings -p vibekey-windows-runtime -p vibekey-windows-ui"` |
| Runtime Windows | Lọc phím giả lập, chèn dở dang, đặt lại bộ đệm, chạy một phiên và thoát | `just test "-p vibekey-windows-runtime"`, `just check-runtime` và [kiểm tra thủ công](windows/runtime.md) |
| Cửa sổ cài đặt | Chuyển trạng thái, lệnh, bố cục và tương tác | `just test "-p vibekey-windows-ui"`, `just lint` và [kiểm tra hiển thị](windows/ui-foundation.md) |
| Cập nhật và đóng gói | Chữ ký, mã băm, nguồn gốc và tách biệt hai kênh | `just test "-p vibekey-updater --features vibekey-updater/http -p xtask"`, `just test-signing`, `just architecture-check` và [kiểm tra gói](../en/releasing.md) |

`just test` chạy các kiểm thử thông thường trong workspace. Để kiểm tra riêng
mã dành cho Microsoft Store, chọn tính năng MSIX khi chạy các gói Windows.

```powershell
just test "-p vibekey-windows-app -p vibekey-windows-runtime -p vibekey-windows-ui --locked --no-default-features --features msix-distribution"
```

Theo mặc định, nextest bỏ qua các bài đánh dấu `ignored` và không chạy ví dụ
trong tài liệu hay benchmark. Không dùng `--all-targets` hoặc `--benches`
với nextest. Bài thử ký tạo khóa dùng một lần. Để [đo hiệu năng](../en/benchmarks.md),
chạy `just bench` và `just bench-input`.

## Bộ nhớ đệm khi build

Bản dev giữ chế độ biên dịch tăng dần và giảm thông tin gỡ lỗi. Khi cần xem
đầy đủ biến và kiểu dữ liệu trong trình gỡ lỗi, đặt
`$env:CARGO_PROFILE_DEV_DEBUG = "full"` trong phiên PowerShell hiện tại.

Dừng các tiến trình build, xem trước bằng `just prune --dry-run`, rồi chạy
`just prune`. Khi `target/` vượt 12 GiB, lệnh này chạy
`cargo clean --workspace`. Nếu vượt 24 GiB, lệnh chạy `cargo clean` để dọn
toàn bộ đầu ra build, gồm cả kết quả Criterion. Cả hai cách chỉ dọn `target/`.
Trên Windows, dùng `just prune` để biên dịch công cụ dọn dẹp vào
`.cargo/xtask-target/` để công cụ có thể dọn `target/` khi đang chạy.

## Chọn phạm vi kiểm tra

- Chạy `just ci-fast` trước khi bàn giao thay đổi liên quan nhiều package.
  Lệnh kiểm tra định dạng, một số gói dùng chung và gói Windows standalone,
  biên dịch MSIX và ranh giới kiến trúc. Chạy thêm kiểm thử riêng cho các
  gói bị ảnh hưởng ngoài danh sách như `xtask` hoặc `vibekey-diagnostics`.
  `just lint` kiểm tra cả hai kênh.
- [CI cho pull request](../../.github/workflows/ci.yml) chọn tác vụ theo
  [đường dẫn thay đổi](../../.github/scripts/ci-scope.ps1). Kết quả tổng hợp
  là **CI success**. Nếu chỉ sửa README ở gốc hoặc `docs/`, CI bỏ qua bước
  biên dịch Rust. Chạy `just links` và `just spelling` trên máy.
  Để chạy lại các bước kiểm tra Rust trên máy, dùng
  `cargo xtask verify --profile portable` hoặc `cargo xtask verify --profile windows-pr`.
- Khi chuẩn bị phát hành, `just ci-full` kiểm tra hai kênh, chính sách và
  thư viện thừa, chính tả, Clippy cho ARM64, liên kết và chữ ký.
  [CI định kỳ](../../.github/workflows/ci-scheduled.yml) còn chạy ví dụ
  trong tài liệu, kiểm tra gói và so sánh hiệu năng trên nhánh mặc định.
  Lệnh kiểm tra đầy đủ workspace trên Windows là `cargo xtask verify --profile windows-full`.

Ghi rõ ứng dụng, kiến trúc CPU và tỷ lệ hiển thị đã kiểm tra. Khi gộp bài
kiểm thử, dùng `just cov-summary` so sánh độ bao phủ từng crate và tìm
nguyên nhân nếu giảm hơn một điểm phần trăm.
