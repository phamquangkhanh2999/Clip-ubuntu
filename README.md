# Clip-ubuntu (Clip-RS)

Trình quản lý Clipboard siêu nhẹ, ổn định, viết bằng **Rust** (`eframe/egui`) dành cho **Ubuntu Wayland**.

## Tính năng

- **Mở/đóng 1 cửa sổ duy nhất bằng `Super+V`:** Bấm lần 1 mở, bấm lần 2 đóng; ẩn khỏi taskbar.
- **Giao diện gọn đẹp, không nháy màn hình:** Nền đặc ổn định trên Wayland, kéo di chuyển tự do bằng thanh nắm phía trên, đổi Sáng/Tối (`☀/☾`), toàn bộ icon vẽ vector sắc nét.
- **Tách riêng Ghim & Lịch sử:**
  - Tab **Tất cả**, **Text**, **Link**, **Ảnh**, **File**: hiển thị lịch sử mới copy theo thứ tự mới nhất trên cùng.
  - Tab **Ghim (N)**: chứa riêng toàn bộ mục ghim cố định + nút **`+`** thêm nhanh snippet/lệnh/mẫu câu.
- **Xem trước ảnh nhẹ nhàng:** Thumbnail rõ nét kèm kích thước (`WxH • MB`), phóng to nhanh với nút **Copy ảnh** / **Copy File**.
- **Theo dõi nền không mất focus:** Cầu nối gốc GNOME Mutter (`clip-rs-bridge@clip-rs`) — `0.0% CPU` lúc nhàn rỗi, không tạo cửa sổ ẩn, không làm đóng menu/dropdown.
- **Phím tắt:** `Super+V` mở/đóng, `↑/↓` chọn, `Enter` Copy, `Shift+Enter` Copy Plain text, `Alt+1–9` chọn nhanh, `Ctrl+P` Ghim/Bỏ ghim, `Esc` Đóng.

## Cài đặt nhanh trên Ubuntu (Wayland)

```bash
sudo apt install -y wl-clipboard
git clone https://github.com/phamquangkhanh2999/Clip-ubuntu.git
cd Clip-ubuntu
chmod +x install.sh
./install.sh
```

> Sau khi cài lần đầu trên GNOME Wayland, **Đăng xuất → Đăng nhập lại 1 lần** để GNOME nạp extension nền `clip-rs-bridge@clip-rs`.
