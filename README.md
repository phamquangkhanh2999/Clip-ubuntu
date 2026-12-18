# Clip-ubuntu (Clip-RS)

Trình quản lý Clipboard siêu nhẹ, mượt, viết bằng **Rust** (`eframe/egui`) dành cho **Ubuntu Wayland** — trải nghiệm gọn đẹp như `Win+V` hiện đại trên Windows.

## Tính năng nổi bật

- **Mở/đóng 1 cửa sổ duy nhất bằng `Super+V`:** Bấm lần 1 mở, bấm lần 2 đóng; tự đóng ngay khi bấm ra ngoài hoặc chọn mục copy; ẩn khỏi taskbar & `Alt+Tab`.
- **Giao diện nổi bo tròn không viền:** Kéo di chuyển tự do bằng thanh nắm phía trên, hỗ trợ chuyển nhanh Sáng/Tối (`☀/☾`), toàn bộ icon vẽ bằng vector sắc nét.
- **Tách riêng Ghim & Lịch sử:**
  - Tab **Tất cả**, **Text**, **Link**, **Ảnh**, **File**: chỉ hiển thị lịch sử vừa copy mới nhất trên cùng.
  - Tab **Ghim (N)**: chứa riêng toàn bộ mục ghim cố định + nút **`+`** để thêm nhanh snippet/lệnh SSH/mẫu câu.
- **Xem ảnh phóng to & Quét chữ OCR tiếng Việt (`vi-VN`):**
  - Thumbnail ảnh kèm kích thước (`1651×740 • 1.16 MB`) và thời gian tương đối (`1p`, `20p`).
  - Modal xem ảnh có zoom `− 100% +`, **Quét lại OCR**, **Copy File** (dán dạng file đính kèm), phủ khung trực tiếp lên từng dòng chữ OCR để **bấm từng dòng copy** hoặc **Copy tất cả** (tự lưu thành mục `OCR từ ảnh`).
- **Siêu nhẹ — `0.0% CPU` lúc nhàn rỗi:** Dịch vụ nền `systemd --user` chạy theo sự kiện `wl-paste --watch`.
- **Phím tắt đầy đủ:** `Super+V` mở/đóng, `↑/↓` chọn, `Enter` Copy, `Shift+Enter` Copy Plain text, `Alt+1–9` chọn nhanh, `Ctrl+P` Ghim/Bỏ ghim, `Esc` Đóng.

## Cài đặt nhanh trên Ubuntu (Wayland)

```bash
# 1. Cài gói nền (Wayland clipboard + OCR tiếng Việt)
sudo apt install -y wl-clipboard tesseract-ocr tesseract-ocr-vie

# 2. Clone và cài Clip-RS (tự build, bật dịch vụ nền & gán phím tắt Super+V)
git clone https://github.com/phamquangkhanh2999/Clip-ubuntu.git
cd Clip-ubuntu
chmod +x install.sh
./install.sh
```

> Nếu trước đó bạn có bật extension GNOME `Clipboard Indicator`, hãy tắt nó (`gnome-extensions disable clipboard-indicator@tudmotu.com`) để không tranh phím `Super+V`.

## Kiểm thử

```bash
cargo test
```
