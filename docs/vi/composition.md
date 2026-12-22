# Bộ gõ tiếng Việt

[English](../en/composition.md) · **Tiếng Việt**

`vibekey-composition` xử lý từng từ. Thư viện nhận đầu vào logic và trả về thao
tác sửa văn bản đang hiển thị ngay trước con trỏ. Cấu hình mặc định dùng
Telex và đặt dấu theo kiểu truyền thống.

```rust
use vibekey_composition::{Engine, EngineInput, OutputAction};

let mut engine = Engine::default();
assert_eq!(engine.process(EngineInput::Character('a')), OutputAction::PassThrough);
assert_eq!(
    engine.process(EngineInput::Character('s')),
    OutputAction::Replace { delete_count: 1, text: "á".into() }
);
assert_eq!(engine.composing_text(), "á");
```

Dùng `Engine::new(EngineConfig)` để chọn kiểu gõ và cách đặt dấu.
`set_config` xóa trạng thái ghép chữ. `is_composing` kiểm tra xem bộ đệm
còn chữ hay không mà không cần dựng chuỗi hiển thị.

## Kiểu gõ

| Thao tác | Telex | Simple Telex | VNI |
| --- | --- | --- | --- |
| Sắc, huyền, hỏi, ngã, nặng | `s f r x j` | `s f r x j` | `1 2 3 4 5` |
| Dấu mũ | `aa ee oo` | `aa ee oo` | `6` |
| Dấu móc, dấu trăng | `w` | `w` | `7`, `8` |
| Nét gạch | `dd` | `dd` | `9` |
| Xóa dấu thanh | `z` | `z` | `0` |
| `w` đứng riêng | Có thể tạo `ư` | Giữ `w` | Giữ `w` |

[Lớp tích hợp nền tảng](windows/runtime.md) quyết định phím số vật lý nào
được dùng làm lệnh VNI. Kiểu trong Rust là `InputMethod::Vni`, còn giá trị
trong [cấu hình](settings.md) là `VNI`.

## Đầu vào và thao tác sửa văn bản

`EngineInput::Character` thêm một ký tự logic. `Backspace` loại bỏ các phím
gốc ứng với ký tự hiển thị bị xóa rồi xử lý lại phần còn lại. `RestoreRaw`
so sánh từ đang hiển thị với chuỗi phím gốc rồi xóa phiên. `Reset` xóa trạng
thái ghép chữ mà không sửa văn bản trong ứng dụng.

| `OutputAction` | Ý nghĩa |
| --- | --- |
| `PassThrough` | Chuyển phím đang gõ cho ứng dụng như bình thường. |
| `Replace` | Chặn phím và thay đoạn cuối đã thay đổi. |
| `Restore` | Sửa đoạn cuối để khôi phục ký tự gốc. |
| `ClearBuffer` | Xóa ngữ cảnh mà không sửa văn bản, kể cả khi khôi phục một phiên trống hoặc chuỗi vốn đã giống chuỗi gốc. |

Ở cả hai thao tác sửa, `delete_count` đếm giá trị vô hướng Unicode ngay
trước con trỏ. `text` chỉ chứa đoạn cuối mới ở dạng Unicode dựng sẵn. Phần
đầu giống nhau được giữ nguyên. Ví dụ, khôi phục `việt` thành `vieejt` chỉ
cần xóa hai ký tự rồi chèn `eejt`.

[Phiên gõ](architecture.md) dùng kết quả để cập nhật [gõ tắt](text-expansion.md)
và tạo yêu cầu đầu ra. Nền tảng phụ trách [chèn văn bản](windows/injection.md)
và xóa ngữ cảnh khi chuyển cửa sổ, điều hướng hoặc chèn văn bản không trọn vẹn.

## Phiên ghép chữ và xử lý lại

Bộ gõ giữ tối đa 32 ký tự đầu vào, tính cả phím lệnh. Bộ đệm chuẩn cũng chứa
tối đa 32 chữ. Khi nhận ký tự không hỗ trợ hoặc vượt giới hạn đầu vào, bộ gõ
xóa phiên và cho phím đó đi qua.

Mỗi bước liên kết phím gốc với chữ cái và phép biến đổi. Khi thêm phím, bộ
gõ có thể dùng lại kết quả trước nếu các điểm lưu còn hiệu lực. Backspace
khiến bộ gõ xử lý lại từ đầu. Ví dụ, sau khi gõ `cof` → `cò`, xóa ký tự
cuối sẽ còn `c`. Sau `coff` → `cof`, xóa ký tự cuối sẽ còn `co` mà không
làm dấu huyền xuất hiện trở lại.

Gõ lại phím lệnh có thể khôi phục điểm lưu và giữ nguyên phím vừa gõ.
Sau khi thay đổi dấu thanh, lặp lại dấu hiện tại sẽ xóa cả chuỗi lệnh thanh
và giữ phím cuối, như `asff` → `af`. Khi hoàn tác nội bộ, bộ gõ xử lý lại
phím lệnh thất bại như ký tự thường. Nếu dấu móc được thêm ở cuối chuỗi,
phím tiếp theo có thể thay đổi quyết định này nên bộ gõ cũng xử lý lại từ
đầu. Xem [Khái niệm cốt lõi](concepts.md) về trạng thái cặp nguyên âm.

## Chọn phương án và đặt dấu

1. Kiểu gõ ánh xạ phím thành lệnh dùng chung.
2. Phép biến đổi tạo các phương án theo thứ tự ưu tiên.
3. Bộ kiểm tra âm tiết phân loại từng phương án. Bộ gõ ưu tiên `Valid`, sau
   đó đến `ValidPrefix` và giữ thứ tự trong từng nhóm.
4. Bộ gõ xác nhận phương án đã chọn và điểm lưu. Khi không có phương án
   phù hợp, bộ gõ giữ nguyên ký tự hoặc hoàn tác biến đổi tạm thời.

Với Telex `dduowcj`, `dd` tạo `đ`, `uo` thêm hai nguyên âm, `w` tạo cặp
nguyên âm có dấu móc, `c` kết thúc âm tiết và `j` thêm dấu nặng để tạo
`được`. Khi gõ `hoaf`, kiểu truyền thống cho `hòa` và kiểu hiện đại cho `hoà`.
Âm tiết kết thúc bằng `c`, `ch`, `p` hoặc `t` chỉ nhận thanh sắc hoặc nặng.
Nếu chữ cái tiếp theo khiến một phép biến đổi VNI mất hiệu lực, bộ gõ khôi
phục phím gốc rồi kết thúc phiên. Vì vậy `a1b` và `hu2t` giữ nguyên, còn
`hu1t` cho ra `hút`.

## Mã nguồn và kiểm thử

| Trong `crates/composition/src` | Trách nhiệm |
| --- | --- |
| `engine.rs`, `composer.rs` | Vòng đời bộ gõ và lựa chọn bộ xử lý |
| `composition/` | Chuỗi gốc, trạng thái chuẩn và kết quả xử lý lại |
| `methods/telex/`, `methods/vni/` | Điều kiện nhận ký tự và quy tắc theo kiểu gõ |
| `methods/common/` | Lệnh, phép biến đổi, chọn phương án và xử lý lại. Bộ xử lý tách riêng chuyển trạng thái, xử lý dấu móc và dấu vết chỉnh sửa. |
| `phonology/` | Phân tích âm tiết và vị trí đặt dấu |
| `buffer.rs`, `unicode.rs`, `edit.rs` | Chữ cái chuẩn, kết xuất và sửa đoạn cuối |

```powershell
just test-unit "-p vibekey-composition"
just test "-p vibekey-composition -p vibekey-input"
```

Kiểm tra âm tiết hợp lệ, chưa hoàn chỉnh và không hợp lệ, khôi phục, Backspace,
xóa trạng thái, tràn bộ đệm, `gi`/`qu`, `uơ`/`ươ`, thứ tự gõ và ranh giới từ.
Xem [Kiểm thử](testing.md) và [Đo hiệu năng bộ gõ](../en/benchmarks.md).
