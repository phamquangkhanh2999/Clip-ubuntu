use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::store::{
    classify_text, hash_bytes, images_dir, now_unix, ClipItem, ClipKind, HistoryStore,
};

fn list_mime_types() -> Vec<String> {
    let Ok(output) = Command::new("wl-paste").arg("--list-types").output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn paste_bytes(mime: &str) -> Option<Vec<u8>> {
    let output = Command::new("wl-paste")
        .args(["--no-newline", "--type", mime])
        .output()
        .ok()?;
    if output.status.success() && !output.stdout.is_empty() {
        Some(output.stdout)
    } else {
        None
    }
}

/// Captures the current Wayland clipboard content into HistoryStore.
/// Returns `Ok(Some(id))` if an item was seen (even if unchanged).
pub fn capture_if_changed(last_seen_id: &mut Option<String>) -> Result<(), String> {
    let mut store = HistoryStore::load();
    if store.paused {
        return Ok(());
    }

    let types = list_mime_types();
    if types.is_empty() {
        return Ok(());
    }

    // 1. Image capture (PNG / JPEG)
    let image_mime = types
        .iter()
        .find(|t| t.as_str() == "image/png")
        .or_else(|| types.iter().find(|t| t.as_str() == "image/jpeg"));

    if let Some(mime) = image_mime {
        if let Some(bytes) = paste_bytes(mime) {
            if bytes.len() > 25 * 1024 * 1024 {
                return Ok(());
            }
            let id = format!("img-{}", hash_bytes(&bytes));
            if last_seen_id.as_deref() == Some(id.as_str()) {
                return Ok(());
            }
            *last_seen_id = Some(id.clone());

            let dir = images_dir();
            fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục ảnh: {e}"))?;
            let ext = if mime == "image/jpeg" { "jpg" } else { "png" };
            let img_path = dir.join(format!("{id}.{ext}"));

            let (width, height) = match image::load_from_memory(&bytes) {
                Ok(img) => (Some(img.width()), Some(img.height())),
                Err(_) => (None, None),
            };

            if !img_path.exists() {
                fs::write(&img_path, &bytes).map_err(|e| format!("Không lưu được ảnh: {e}"))?;
            }

            let item = ClipItem {
                id,
                kind: ClipKind::Image,
                text: match (width, height) {
                    (Some(w), Some(h)) => format!("Ảnh {w}×{h}"),
                    _ => "Ảnh từ Clipboard".to_string(),
                },
                image_path: Some(img_path.to_string_lossy().into_owned()),
                image_width: width,
                image_height: height,
                byte_size: bytes.len() as u64,
                source_label: "Clipboard".to_string(),
                pinned: false,
                created_at: now_unix(),
            };
            store.upsert(item);
            return store.save();
        }
    }

    // 2. File URI list
    if types.iter().any(|t| t == "text/uri-list") {
        if let Some(bytes) = paste_bytes("text/uri-list") {
            let text = String::from_utf8_lossy(&bytes).trim().to_string();
            if !text.is_empty() {
                let id = format!("file-{}", hash_bytes(text.as_bytes()));
                if last_seen_id.as_deref() == Some(id.as_str()) {
                    return Ok(());
                }
                *last_seen_id = Some(id.clone());

                let item = ClipItem {
                    id,
                    kind: ClipKind::File,
                    byte_size: text.len() as u64,
                    text,
                    image_path: None,
                    image_width: None,
                    image_height: None,
                    source_label: "File".to_string(),
                    pinned: false,
                    created_at: now_unix(),
                };
                store.upsert(item);
                return store.save();
            }
        }
    }

    // 3. Plain text / Link
    let text_mime = types
        .iter()
        .find(|t| t.as_str() == "text/plain;charset=utf-8")
        .or_else(|| types.iter().find(|t| t.as_str() == "text/plain"));

    if let Some(mime) = text_mime {
        if let Some(bytes) = paste_bytes(mime) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            if text.trim().is_empty() {
                return Ok(());
            }
            let id = format!("txt-{}", hash_bytes(text.as_bytes()));
            if last_seen_id.as_deref() == Some(id.as_str()) {
                return Ok(());
            }
            *last_seen_id = Some(id.clone());

            let kind = classify_text(&text);
            let item = ClipItem {
                id,
                kind,
                byte_size: text.len() as u64,
                text,
                image_path: None,
                image_width: None,
                image_height: None,
                source_label: "Clipboard".to_string(),
                pinned: false,
                created_at: now_unix(),
            };
            store.upsert(item);
            return store.save();
        }
    }

    Ok(())
}

/// Captures the current Wayland clipboard content once into HistoryStore.
pub fn capture_once() -> Result<(), String> {
    let mut none = None;
    capture_if_changed(&mut none)
}

/// Copies raw bytes to the Wayland clipboard using `wl-copy` (which forks to keep ownership).
pub fn wl_copy_bytes(mime: &str, data: &[u8]) -> Result<(), String> {
    let mut child = Command::new("wl-copy")
        .args(["--type", mime])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Không chạy được wl-copy: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(data)
            .map_err(|e| format!("Lỗi ghi dữ liệu vào wl-copy: {e}"))?;
    }
    let _ = child.wait();
    Ok(())
}

pub fn copy_text(text: &str) -> Result<(), String> {
    wl_copy_bytes("text/plain;charset=utf-8", text.as_bytes())
}

pub fn copy_item(item: &ClipItem, plain_only: bool) -> Result<(), String> {
    match item.kind {
        ClipKind::Image if !plain_only => {
            if let Some(path) = &item.image_path {
                let bytes =
                    fs::read(path).map_err(|e| format!("Không đọc được file ảnh: {e}"))?;
                let mime = if path.ends_with(".jpg") {
                    "image/jpeg"
                } else {
                    "image/png"
                };
                wl_copy_bytes(mime, &bytes)
            } else {
                copy_text(&item.text)
            }
        }
        ClipKind::File if !plain_only => wl_copy_bytes("text/uri-list", item.text.as_bytes()),
        _ => copy_text(&item.text),
    }
}

pub fn copy_image_as_file(image_path: &str) -> Result<(), String> {
    let uri = format!("file://{image_path}\r\n");
    wl_copy_bytes("text/uri-list", uri.as_bytes())
}

/// Runs the Wayland clipboard watcher daemon.
/// Uses `wl-paste --watch` on wlroots compositors, and automatically falls back
/// to low-overhead hash-based polling on GNOME Mutter (which lacks wlr-data-control).
pub fn run_daemon() -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Không xác định được đường dẫn clip-rs: {e}"))?;
    let exe_str = exe.to_string_lossy().into_owned();

    let mut last_seen_id: Option<String> = None;
    let _ = capture_if_changed(&mut last_seen_id);

    // Probe wl-paste --watch once; on GNOME Mutter it exits immediately with data-control error
    let probe = Command::new("wl-paste")
        .args(["--watch", &exe_str, "capture"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output();

    if let Ok(out) = probe {
        if out.status.success() {
            return Ok(());
        }
    }

    // GNOME Wayland fallback: smart polling (zero disk writes when clipboard is unchanged)
    loop {
        let _ = capture_if_changed(&mut last_seen_id);
        std::thread::sleep(std::time::Duration::from_millis(900));
    }
}
