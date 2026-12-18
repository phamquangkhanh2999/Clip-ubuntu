#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

echo "=== [1/4] Build Clip-RS (release) ==="
cd "$ROOT_DIR"
cargo test --quiet
cargo build --release

echo "=== [2/4] Cài đặt binary, icon và App Launcher ==="
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps" "$HOME/.config/systemd/user"
install -m 755 target/release/clip-rs "$HOME/.local/bin/clip-rs"
install -m 644 assets/clip-rs.svg "$HOME/.local/share/icons/hicolor/scalable/apps/clip-rs.svg"

cat > "$HOME/.local/share/applications/clip-rs.desktop" <<EOF
[Desktop Entry]
Name=Clip-RS
Comment=Trình quản lý Clipboard siêu mượt bằng Rust (Super+V)
Exec=$HOME/.local/bin/clip-rs
Icon=$HOME/.local/share/icons/hicolor/scalable/apps/clip-rs.svg
Terminal=false
Type=Application
Categories=Utility;
Keywords=clipboard;history;ocr;paste;rust;
EOF
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

echo "=== [3/4] Kích hoạt dịch vụ nền systemd --user (wl-paste --watch) ==="
cat > "$HOME/.config/systemd/user/clip-rs.service" <<EOF
[Unit]
Description=Clip-RS Wayland Clipboard Watcher Daemon
After=graphical-session.target

[Service]
ExecStart=$HOME/.local/bin/clip-rs daemon
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
EOF
systemctl --user daemon-reload
systemctl --user enable --now clip-rs.service

echo "=== [4/4] Gán phím tắt Super+V trong GNOME ==="
if command -v gsettings >/dev/null 2>&1; then
    BASE="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/"
    gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "@as []" || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:"$BASE" name 'Clip-RS' || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:"$BASE" command "$HOME/.local/bin/clip-rs" || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:"$BASE" binding '<Super>v' || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "['$BASE']" || true
fi

echo ""
echo "HOÀN TẤT! Bấm Super+V để mở Clip-RS."
echo "Lưu ý: Để dùng quét chữ OCR tiếng Việt trên ảnh, cài thêm:"
echo "  sudo apt install -y wl-clipboard tesseract-ocr tesseract-ocr-vie"
