#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

echo "=== [1/5] Kiểm tra gói GTK4 build & wl-clipboard ==="
MISSING_PKGS=()
for pkg in libgtk-4-dev pkg-config wl-clipboard; do
    if ! dpkg -s "$pkg" >/dev/null 2>&1; then
        MISSING_PKGS+=("$pkg")
    fi
done
if [ "${#MISSING_PKGS[@]}" -gt 0 ]; then
    echo "Đang cài các gói còn thiếu: ${MISSING_PKGS[*]}"
    sudo apt-get update
    sudo apt-get install -y "${MISSING_PKGS[@]}"
else
    echo "Đã có đủ libgtk-4-dev, pkg-config, wl-clipboard."
fi

echo "=== [2/5] Build Clip-RS GTK4 (release) ==="
cd "$ROOT_DIR"
cargo test --quiet
cargo build --release

echo "=== [3/5] Cài đặt binary, icon và App Launcher ==="
mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/scalable/apps"
install -m 755 target/release/clip-rs "$HOME/.local/bin/clip-rs"
install -m 644 assets/clip-rs.svg "$HOME/.local/share/icons/hicolor/scalable/apps/clip-rs.svg"

rm -f "$HOME/.local/share/applications/clip-rs.desktop"
cat > "$HOME/.local/share/applications/dev.cliprs.app.desktop" <<EOF
[Desktop Entry]
Name=Clip-RS
Comment=Trình quản lý Clipboard native GTK4 bằng Rust (Super+V)
Exec=$HOME/.local/bin/clip-rs
Icon=$HOME/.local/share/icons/hicolor/scalable/apps/clip-rs.svg
StartupWMClass=dev.cliprs.app
Terminal=false
Type=Application
Categories=Utility;
Keywords=clipboard;history;paste;rust;
EOF
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true

echo "=== [4/5] Cài đặt cầu nối GNOME Mutter không mất focus ==="
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/clip-rs-bridge@clip-rs"
mkdir -p "$EXT_DIR"
install -m 644 "$ROOT_DIR/gnome-extension/clip-rs-bridge@clip-rs/metadata.json" "$EXT_DIR/metadata.json"
install -m 644 "$ROOT_DIR/gnome-extension/clip-rs-bridge@clip-rs/extension.js" "$EXT_DIR/extension.js"
gnome-extensions enable clip-rs-bridge@clip-rs 2>/dev/null || \
    echo "Lưu ý: Đăng xuất & đăng nhập lại 1 lần để GNOME tự bật cầu nối theo dõi clipboard 'clip-rs-bridge@clip-rs'."

echo "=== [5/5] Gán phím tắt Super+V trong GNOME ==="
if command -v gsettings >/dev/null 2>&1; then
    BASE="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/"
    gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "@as []" || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:"$BASE" name 'Clip-RS' || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:"$BASE" command "$HOME/.local/bin/clip-rs" || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:"$BASE" binding '<Super>v' || true
    gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "['$BASE']" || true
fi

echo ""
echo "HOÀN TẤT! Bấm Super+V để mở Clip-RS (native GTK4 — 0 nháy màn hình)."
