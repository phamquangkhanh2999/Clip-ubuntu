import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

const MAX_UNPINNED = 150;
const PREFERRED_MIMES = [
    'image/png',
    'image/jpeg',
    'text/uri-list',
    'text/plain;charset=utf-8',
    'text/plain',
];

const TABS = [
    { id: 'all', label: 'Tất cả' },
    { id: 'pinned', label: 'Ghim' },
    { id: 'text', label: 'Text' },
    { id: 'link', label: 'Link' },
    { id: 'image', label: 'Ảnh' },
];

function formatBytes(bytes) {
    if (bytes >= 1024 * 1024)
        return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
    if (bytes >= 1024)
        return `${(bytes / 1024).toFixed(1)} KB`;
    return `${bytes} B`;
}

function relativeTimeVi(createdAt) {
    const now = Math.floor(Date.now() / 1000);
    const diff = Math.max(0, now - (createdAt || now));
    if (diff < 60)
        return 'vừa xong';
    if (diff < 3600)
        return `${Math.floor(diff / 60)}p`;
    if (diff < 86400)
        return `${Math.floor(diff / 3600)}g`;
    return `${Math.floor(diff / 86400)}n`;
}

function classifyText(text) {
    const t = text.trim();
    if ((t.startsWith('http://') || t.startsWith('https://')) && !t.includes('\n') && !t.includes(' '))
        return 'Link';
    return 'Text';
}

function singleLinePreview(text, maxChars = 64) {
    const compact = String(text || '')
        .split(/\r?\n/)
        .map(s => s.trim())
        .filter(Boolean)
        .join(' ');
    return compact.length > maxChars ? `${compact.slice(0, maxChars)}…` : compact;
}

function readPngDims(u8) {
    if (u8.length >= 24 && u8[0] === 0x89 && u8[1] === 0x50 && u8[2] === 0x4e && u8[3] === 0x47) {
        const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
        return [dv.getUint32(16, false), dv.getUint32(20, false)];
    }
    return [null, null];
}

function hashBytes(bytes) {
    return GLib.compute_checksum_for_bytes(GLib.ChecksumType.SHA256, bytes).slice(0, 16);
}

export default class ClipUbuntuExtension extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._clipboard = St.Clipboard.get_default();
        this._selection = Shell.Global.get().get_display().get_selection();
        this._dataDir = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'share', 'clip-rs']);
        this._imagesDir = GLib.build_filenamev([this._dataDir, 'images']);
        this._historyPath = GLib.build_filenamev([this._dataDir, 'history.json']);
        GLib.mkdir_with_parents(this._imagesDir, 0o755);

        this._store = this._loadStore();
        this._activeTab = 'all';
        this._searchQuery = '';
        this._filtered = [];
        this._ignoreNextOwnerChange = false;

        this._buildIndicator();
        Main.panel.addToStatusArea(this.uuid, this._indicator, 1, 'right');

        this._selectionId = this._selection.connect('owner-changed', (_sel, selectionType) => {
            if (selectionType !== Meta.SelectionType.SELECTION_CLIPBOARD)
                return;
            if (this._ignoreNextOwnerChange) {
                this._ignoreNextOwnerChange = false;
                return;
            }
            this._captureClipboard();
        });

        Main.wm.addKeybinding(
            'toggle-menu',
            this._settings,
            Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.ALL,
            () => this._toggleMenu()
        );
    }

    disable() {
        Main.wm.removeKeybinding('toggle-menu');
        if (this._selection && this._selectionId) {
            this._selection.disconnect(this._selectionId);
            this._selectionId = null;
        }
        if (this._indicator) {
            this._indicator.destroy();
            this._indicator = null;
        }
        this._selection = null;
        this._clipboard = null;
        this._settings = null;
    }

    _loadStore() {
        try {
            const [ok, raw] = GLib.file_get_contents(this._historyPath);
            if (ok) {
                const parsed = JSON.parse(new TextDecoder('utf-8').decode(raw));
                if (parsed && Array.isArray(parsed.items)) {
                    return { paused: Boolean(parsed.paused), items: parsed.items };
                }
            }
        } catch (_e) {}
        return { paused: false, items: [] };
    }

    _saveStore() {
        try {
            GLib.mkdir_with_parents(this._dataDir, 0o755);
            const json = JSON.stringify(this._store, null, 2);
            GLib.file_set_contents(this._historyPath, json);
        } catch (_e) {}
    }

    _upsertItem(item) {
        const idx = this._store.items.findIndex(x => x.id === item.id);
        if (idx !== -1) {
            const old = this._store.items.splice(idx, 1)[0];
            item.pinned = Boolean(old.pinned || item.pinned);
        }
        this._store.items.unshift(item);

        // Trim unpinned beyond MAX_UNPINNED
        let unpinnedCount = 0;
        this._store.items = this._store.items.filter(entry => {
            if (entry.pinned)
                return true;
            unpinnedCount += 1;
            if (unpinnedCount <= MAX_UNPINNED)
                return true;
            if (entry.image_path) {
                try {
                    Gio.File.new_for_path(entry.image_path).delete(null);
                } catch (_e) {}
            }
            return false;
        });

        this._saveStore();
        if (this._indicator && this._indicator.menu.isOpen)
            this._renderList();
    }

    _captureClipboard() {
        if (this._store.paused)
            return;

        try {
            const types = this._clipboard.get_mimetypes(St.ClipboardType.CLIPBOARD);
            if (!types || types.length === 0)
                return;

            const mime = PREFERRED_MIMES.find(m => types.includes(m));
            if (!mime)
                return;

            this._clipboard.get_content(St.ClipboardType.CLIPBOARD, mime, (_cb, bytes) => {
                if (!bytes)
                    return;
                const size = bytes.get_size();
                if (size === 0 || size > 20 * 1024 * 1024)
                    return;

                const u8 = bytes.toArray();
                const now = Math.floor(Date.now() / 1000);

                if (mime === 'image/png' || mime === 'image/jpeg') {
                    const id = `img-${hashBytes(bytes)}`;
                    const ext = mime === 'image/jpeg' ? 'jpg' : 'png';
                    const imgPath = GLib.build_filenamev([this._imagesDir, `${id}.${ext}`]);
                    const [w, h] = readPngDims(u8);
                    if (!GLib.file_test(imgPath, GLib.FileTest.EXISTS)) {
                        try {
                            GLib.file_set_contents(imgPath, u8);
                        } catch (_e) {
                            return;
                        }
                    }
                    this._upsertItem({
                        id,
                        kind: 'Image',
                        text: w && h ? `Ảnh ${w}×${h}` : 'Ảnh từ Clipboard',
                        image_path: imgPath,
                        image_width: w,
                        image_height: h,
                        byte_size: size,
                        source_label: 'Clipboard',
                        pinned: false,
                        created_at: now,
                    });
                    return;
                }

                const text = new TextDecoder('utf-8').decode(u8);
                if (!text || !text.trim())
                    return;

                if (mime === 'text/uri-list') {
                    const trimmed = text.trim();
                    this._upsertItem({
                        id: `file-${hashBytes(bytes)}`,
                        kind: 'File',
                        text: trimmed,
                        image_path: null,
                        image_width: null,
                        image_height: null,
                        byte_size: size,
                        source_label: 'File',
                        pinned: false,
                        created_at: now,
                    });
                    return;
                }

                this._upsertItem({
                    id: `txt-${hashBytes(bytes)}`,
                    kind: classifyText(text),
                    text,
                    image_path: null,
                    image_width: null,
                    image_height: null,
                    byte_size: size,
                    source_label: 'Clipboard',
                    pinned: false,
                    created_at: now,
                });
            });
        } catch (_e) {}
    }

    _copyItem(item) {
        this._ignoreNextOwnerChange = true;
        if (item.kind === 'Image' && item.image_path) {
            try {
                const [ok, raw] = GLib.file_get_contents(item.image_path);
                if (ok) {
                    const mime = item.image_path.endsWith('.jpg') ? 'image/jpeg' : 'image/png';
                    this._clipboard.set_content(St.ClipboardType.CLIPBOARD, mime, GLib.Bytes.new(raw));
                }
            } catch (_e) {}
        } else if (item.kind === 'File') {
            const bytes = GLib.Bytes.new(new TextEncoder().encode(item.text));
            this._clipboard.set_content(St.ClipboardType.CLIPBOARD, 'text/uri-list', bytes);
        } else {
            this._clipboard.set_text(St.ClipboardType.CLIPBOARD, item.text);
        }
        this._indicator.menu.close();
    }

    _toggleMenu() {
        if (!this._indicator)
            return;
        if (this._indicator.menu.isOpen) {
            this._indicator.menu.close();
        } else {
            this._store = this._loadStore();
            this._searchEntry.set_text('');
            this._searchQuery = '';
            this._addBox.hide();
            this._renderList();
            this._indicator.menu.open();
            global.stage.set_key_focus(this._searchEntry);
        }
    }

    _buildIndicator() {
        this._indicator = new PanelMenu.Button(0.5, 'Clip-Ubuntu', false);
        const icon = new St.Icon({
            icon_name: 'edit-paste-symbolic',
            style_class: 'system-status-icon',
        });
        this._indicator.add_child(icon);

        const containerItem = new PopupMenu.PopupBaseMenuItem({
            reactive: false,
            can_focus: false,
        });
        const popup = new St.BoxLayout({
            vertical: true,
            style_class: 'clip-ubuntu-popup',
        });
        containerItem.add_child(popup);
        this._indicator.menu.addMenuItem(containerItem);

        // Keyboard shortcuts inside popup (Alt+1..9)
        popup.connect('key-press-event', (_actor, event) => {
            const state = event.get_state();
            const sym = event.get_key_symbol();
            if (state & Clutter.ModifierType.MOD1_MASK) {
                const idx = sym - Clutter.KEY_1;
                if (idx >= 0 && idx < 9 && this._filtered[idx]) {
                    this._copyItem(this._filtered[idx]);
                    return Clutter.EVENT_STOP;
                }
            }
            return Clutter.EVENT_PROPAGATE;
        });

        // Top bar: Search + Clear + Pause + Close
        const topBar = new St.BoxLayout({ style_class: 'clip-ubuntu-topbar', x_expand: true });
        this._searchEntry = new St.Entry({
            hint_text: 'Tìm kiếm...',
            can_focus: true,
            x_expand: true,
            style_class: 'clip-ubuntu-search',
        });
        this._searchEntry.clutter_text.connect('text-changed', () => {
            this._searchQuery = this._searchEntry.get_text().trim().toLowerCase();
            this._renderList();
        });
        topBar.add_child(this._searchEntry);

        const clearBtn = this._makeIconBtn('edit-clear-all-symbolic', 'Dọn mục chưa ghim', () => {
            this._store.items = this._store.items.filter(item => {
                if (item.pinned)
                    return true;
                if (item.image_path) {
                    try {
                        Gio.File.new_for_path(item.image_path).delete(null);
                    } catch (_e) {}
                }
                return false;
            });
            this._saveStore();
            this._renderList();
        });
        topBar.add_child(clearBtn);

        this._pauseBtn = this._makeIconBtn('media-playback-pause-symbolic', 'Tạm dừng (Riêng tư)', () => {
            this._store.paused = !this._store.paused;
            this._saveStore();
            this._renderList();
        });
        topBar.add_child(this._pauseBtn);

        const closeBtn = this._makeIconBtn('window-close-symbolic', 'Đóng', () => {
            this._indicator.menu.close();
        });
        topBar.add_child(closeBtn);
        popup.add_child(topBar);

        // Filter pills row
        const pillsRow = new St.BoxLayout({ style_class: 'clip-ubuntu-pills', x_expand: true });
        this._tabButtons = new Map();
        for (const tab of TABS) {
            const btn = new St.Button({
                label: tab.label,
                style_class: 'clip-ubuntu-pill',
                can_focus: true,
            });
            btn.connect('clicked', () => {
                this._activeTab = tab.id;
                this._renderList();
            });
            pillsRow.add_child(btn);
            this._tabButtons.set(tab.id, btn);
        }

        const spacer = new St.Widget({ x_expand: true });
        pillsRow.add_child(spacer);

        const addBtn = this._makeIconBtn('list-add-symbolic', 'Thêm mục ghim nhanh', () => {
            if (this._addBox.visible) {
                this._addBox.hide();
            } else {
                this._addBox.show();
                global.stage.set_key_focus(this._addEntry);
            }
        });
        pillsRow.add_child(addBtn);
        popup.add_child(pillsRow);

        // Quick-add pinned snippet box
        this._addBox = new St.BoxLayout({
            vertical: true,
            style_class: 'clip-ubuntu-addbox',
            visible: false,
        });
        this._addEntry = new St.Entry({
            hint_text: 'Nhập nội dung cần ghim (lệnh SSH, email, mẫu câu...)',
            can_focus: true,
            x_expand: true,
            style_class: 'clip-ubuntu-search',
        });
        this._addBox.add_child(this._addEntry);

        const addBtns = new St.BoxLayout({ style: 'spacing: 8px;' });
        const saveBtn = new St.Button({ label: 'Lưu & Ghim', style_class: 'clip-ubuntu-primary-btn' });
        saveBtn.connect('clicked', () => {
            const txt = this._addEntry.get_text().trim();
            if (txt) {
                const bytes = GLib.Bytes.new(new TextEncoder().encode(txt));
                this._upsertItem({
                    id: `manual-${hashBytes(bytes)}`,
                    kind: classifyText(txt),
                    text: txt,
                    image_path: null,
                    image_width: null,
                    image_height: null,
                    byte_size: bytes.get_size(),
                    source_label: 'Đã ghim',
                    pinned: true,
                    created_at: Math.floor(Date.now() / 1000),
                });
                this._addEntry.set_text('');
                this._addBox.hide();
            }
        });
        const cancelBtn = new St.Button({ label: 'Hủy', style_class: 'clip-ubuntu-secondary-btn' });
        cancelBtn.connect('clicked', () => this._addBox.hide());
        addBtns.add_child(saveBtn);
        addBtns.add_child(cancelBtn);
        this._addBox.add_child(addBtns);
        popup.add_child(this._addBox);

        // Scrollable cards list
        const scroll = new St.ScrollView({
            style_class: 'clip-ubuntu-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true,
        });
        this._listBox = new St.BoxLayout({ vertical: true, style_class: 'clip-ubuntu-list' });
        scroll.set_child(this._listBox);
        popup.add_child(scroll);

        // Footer
        const footer = new St.Label({
            text: 'Super+V Mở/Đóng  •  Click Copy  •  Alt+1–9  •  Esc',
            style_class: 'clip-ubuntu-footer',
            x_expand: true,
        });
        popup.add_child(footer);

        // Refresh whenever menu opens via top bar click
        this._indicator.menu.connect('open-state-changed', (_menu, isOpen) => {
            if (isOpen) {
                this._store = this._loadStore();
                this._renderList();
                global.stage.set_key_focus(this._searchEntry);
            }
        });

        this._renderList();
    }

    _makeIconBtn(iconName, _tooltip, onClick) {
        const btn = new St.Button({
            style_class: 'clip-ubuntu-icon-btn',
            can_focus: true,
            child: new St.Icon({ icon_name: iconName, icon_size: 15 }),
        });
        btn.connect('clicked', onClick);
        return btn;
    }

    _matchesTab(item) {
        switch (this._activeTab) {
            case 'pinned':
                return Boolean(item.pinned);
            case 'text':
                return !item.pinned && (item.kind === 'Text' || item.kind === 'Ocr');
            case 'link':
                return !item.pinned && item.kind === 'Link';
            case 'image':
                return !item.pinned && item.kind === 'Image';
            default:
                return !item.pinned;
        }
    }

    _renderList() {
        this._listBox.destroy_all_children();

        const pinnedCount = this._store.items.filter(i => i.pinned).length;
        for (const tab of TABS) {
            const btn = this._tabButtons.get(tab.id);
            if (!btn)
                continue;
            btn.set_label(tab.id === 'pinned' && pinnedCount > 0 ? `Ghim (${pinnedCount})` : tab.label);
            if (tab.id === this._activeTab)
                btn.add_style_class_name('active');
            else
                btn.remove_style_class_name('active');
        }

        if (this._store.paused) {
            this._pauseBtn.child.icon_name = 'media-playback-start-symbolic';
            this._pauseBtn.add_style_class_name('paused');
        } else {
            this._pauseBtn.child.icon_name = 'media-playback-pause-symbolic';
            this._pauseBtn.remove_style_class_name('paused');
        }

        const q = this._searchQuery;
        this._filtered = this._store.items.filter(item => {
            if (!this._matchesTab(item))
                return false;
            if (!q)
                return true;
            return String(item.text || '').toLowerCase().includes(q);
        });

        if (this._filtered.length === 0) {
            this._listBox.add_child(new St.Label({
                text: 'Chưa có mục nào trong tab này.',
                style_class: 'clip-ubuntu-empty',
                x_expand: true,
            }));
            return;
        }

        this._filtered.forEach((item, idx) => {
            const card = new St.BoxLayout({ style_class: 'clip-ubuntu-card', x_expand: true });

            // Left clickable button (copies item & closes popup)
            const bodyBox = new St.BoxLayout({ style_class: 'clip-ubuntu-card-body', x_expand: true });
            if (item.kind === 'Image' && item.image_path) {
                const thumb = new St.Widget({
                    style_class: 'clip-ubuntu-thumb',
                    style: `background-image: url("file://${item.image_path}");`,
                });
                bodyBox.add_child(thumb);
            }

            const textCol = new St.BoxLayout({ vertical: true, x_expand: true, y_align: Clutter.ActorAlign.CENTER });
            const titleStr = item.kind === 'Image'
                ? (item.image_width && item.image_height
                    ? `Ảnh ${item.image_width}×${item.image_height} • ${formatBytes(item.byte_size || 0)}`
                    : `Ảnh • ${formatBytes(item.byte_size || 0)}`)
                : singleLinePreview(item.text, 54);

            textCol.add_child(new St.Label({
                text: titleStr,
                style_class: 'clip-ubuntu-title',
                x_align: Clutter.ActorAlign.START,
            }));
            textCol.add_child(new St.Label({
                text: `${item.pinned ? 'Đã ghim' : item.kind} • ${relativeTimeVi(item.created_at)}`,
                style_class: 'clip-ubuntu-meta',
                x_align: Clutter.ActorAlign.START,
            }));
            bodyBox.add_child(textCol);

            const bodyBtn = new St.Button({
                child: bodyBox,
                x_expand: true,
                can_focus: true,
            });
            bodyBtn.connect('clicked', () => this._copyItem(item));
            card.add_child(bodyBtn);

            // Right independent actions: Alt+N, Pin, Delete
            const actions = new St.BoxLayout({
                y_align: Clutter.ActorAlign.CENTER,
                style: 'spacing: 2px;',
            });
            if (idx < 9) {
                actions.add_child(new St.Label({
                    text: `Alt+${idx + 1}`,
                    style_class: 'clip-ubuntu-meta',
                    y_align: Clutter.ActorAlign.CENTER,
                    style: 'margin-right: 4px;',
                }));
            }

            const pinBtn = this._makeIconBtn('view-pin-symbolic', 'Ghim', () => {
                item.pinned = !item.pinned;
                this._saveStore();
                this._renderList();
            });
            if (item.pinned)
                pinBtn.add_style_class_name('pinned');
            actions.add_child(pinBtn);

            const delBtn = this._makeIconBtn('user-trash-symbolic', 'Xóa', () => {
                this._store.items = this._store.items.filter(x => x.id !== item.id);
                if (item.image_path) {
                    try {
                        Gio.File.new_for_path(item.image_path).delete(null);
                    } catch (_e) {}
                }
                this._saveStore();
                this._renderList();
            });
            actions.add_child(delBtn);

            card.add_child(actions);
            this._listBox.add_child(card);
        });
    }
}
