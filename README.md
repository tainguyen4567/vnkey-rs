<p align="center">
  <img src="assets/logo.png" alt="vnkey-rs logo" width="96" />
</p>

# vnkey-rs

Bộ gõ tiếng Việt gọn nhẹ, hiệu năng cao viết bằng **Rust** dành riêng cho **Windows**, thiết kế giao diện sáng tối giản theo phong cách utility ngang kiểu **Argus**.

## Tính năng chính

- **Đầy đủ kiểu gõ tiếng Việt:** `Telex`, `VNI`, `VIQR`.
- **Xử lý dấu chuẩn xác:** Đặt dấu kiểu mới (`oà`, `uý`) / kiểu cũ (`òa`, `úy`), bỏ dấu tự do, xử lý `qu`, `gi`, `ươ`, tự khôi phục phím khi lặp (`aaa` → `aa`, `ass` → `as`), kiểm tra phụ âm đầu tránh biến đổi từ tiếng Anh (`class`, `print`).
- **Chế độ Game (FC Online / FIFA / Valorant / CS2 / Roblox):** Tự động nhận diện tiến trình game và gửi từng ký tự Unicode kèm khoảng trễ cấu hình (`game_delay_ms`) giúp gõ tiếng Việt có dấu ổn định khi chat trong game.
- **Tự chuyển Anh/Việt theo ứng dụng:** Tự tắt tiếng Việt khi focus vào IDE / Terminal (`code.exe`, `cursor.exe`, `windowsterminal.exe`, `pwsh.exe`...).
- **Chuyển mã & Chuẩn hóa Clipboard:** Bỏ dấu tiếng Việt, IN HOA / in thường / Viết Hoa Đầu Từ, chuyển đổi `Unicode ↔ VNI Windows` chỉ với 1 click.
- **Gõ tắt (Macro):** Mở rộng từ viết tắt khi nhấn phím cách (`Space`).
- **Phím tắt linh hoạt:** `Alt+Z`, `Ctrl+Shift`, hoặc `CapsLock`.
- **Siêu nhẹ & không framework nặng:** Chỉ dùng `windows-sys` + GDI double-buffer + DWM light rounded window.

## Giao diện (5 tab ngang)

1. **Tổng quan:** KPI Strip thời gian thực (Trạng thái, Kiểu gõ, Game Mode, Macro, Phiên gõ) + 8 thẻ điều khiển nhanh + Inspector Sidebar.
2. **Ứng dụng & Game:** Chuyển đổi 1 click giữa `VI` / `EN` / `GAME` cho từng tiến trình `.exe`.
3. **Gõ tắt:** Xem danh sách macro đang kích hoạt.
4. **Chuyển mã:** Bộ công cụ chuyển đổi trực tiếp trong Clipboard.
5. **Cài đặt:** Đổi phím tắt, độ trễ gửi phím Game Mode (`0ms` / `4ms` / `8ms` / `15ms`), mở/tải lại `config.toml`.

## Cấu trúc mã nguồn

```text
src/
├── main.rs      # Điểm khởi chạy (ẩn console ở bản release)
├── config.rs    # Đọc/ghi config.toml & quản lý chế độ VI/EN/GAME theo app
├── engine.rs    # Lõi xử lý tiếng Việt thuần Rust (Telex, VNI, VIQR) + unit tests
├── convert.rs   # Chuyển đổi bảng mã & chuẩn hóa văn bản Clipboard
├── ui.rs        # Giao diện sáng ngang phong cách Argus (Win32 GDI double-buffer)
└── win.rs       # Hook phím/chuột mức thấp, Game Mode sender, Clipboard, System Tray
```

## Build từ mã nguồn

Yêu cầu: **Rust 1.85+** (edition 2024) trên Windows.

```powershell
cargo test
cargo build --release
```

File thực thi sau khi build nằm tại: `target/release/vnkey-rs.exe`.

## Cấu hình (`config.toml`)

Lần đầu chạy, `vnkey-rs.exe` tự tạo `config.toml` nằm ngay cạnh file `.exe`. Bạn có thể sửa trực tiếp hoặc bật/tắt trên giao diện rồi nhấn **Tải lại**.

## License

MIT
