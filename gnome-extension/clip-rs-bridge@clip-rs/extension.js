import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';
import { Extension } from 'resource:///org/gnome/shell/extensions/extension.js';

const PREFERRED_MIMES = [
    'image/png',
    'image/jpeg',
    'text/uri-list',
    'text/plain;charset=utf-8',
    'text/plain',
];

export default class ClipRsBridgeExtension extends Extension {
    enable() {
        this._bin = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'bin', 'clip-rs']);
        this._clipboard = St.Clipboard.get_default();
        this._selection = Shell.Global.get().get_display().get_selection();
        this._signalId = this._selection.connect('owner-changed', (_sel, selectionType) => {
            if (selectionType !== Meta.SelectionType.SELECTION_CLIPBOARD)
                return;
            this._captureClipboard();
        });
    }

    disable() {
        if (this._selection && this._signalId) {
            this._selection.disconnect(this._signalId);
            this._signalId = null;
        }
        this._selection = null;
        this._clipboard = null;
    }

    _captureClipboard() {
        try {
            const types = this._clipboard.get_mimetypes(St.ClipboardType.CLIPBOARD);
            if (!types || types.length === 0)
                return;

            const mime = PREFERRED_MIMES.find(m => types.includes(m));
            if (!mime)
                return;

            this._clipboard.get_content(St.ClipboardType.CLIPBOARD, mime, (_cb, bytes) => {
                if (!bytes || bytes.get_size() === 0)
                    return;
                try {
                    const proc = new Gio.Subprocess({
                        argv: [this._bin, 'ingest', mime],
                        flags: Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_SILENCE | Gio.SubprocessFlags.STDERR_SILENCE,
                    });
                    proc.init(null);
                    proc.communicate_async(bytes, null, (_p, res) => {
                        try {
                            proc.communicate_finish(res);
                        } catch (_e) {}
                    });
                } catch (_e) {}
            });
        } catch (_e) {}
    }
}
