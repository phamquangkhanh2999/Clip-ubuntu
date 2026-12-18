use std::collections::hash_map::DefaultHasher;
use std::env;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const MAX_UNPINNED_ITEMS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipKind {
    Text,
    Link,
    Image,
    File,
    Ocr,
}

impl ClipKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Link => "Link",
            Self::Image => "Ảnh",
            Self::File => "File",
            Self::Ocr => "OCR từ ảnh",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipItem {
    pub id: String,
    pub kind: ClipKind,
    pub text: String,
    pub image_path: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub byte_size: u64,
    pub source_label: String,
    pub pinned: bool,
    pub created_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryStore {
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub items: Vec<ClipItem>,
}

pub fn data_dir() -> PathBuf {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("clip-rs")
}

pub fn images_dir() -> PathBuf {
    data_dir().join("images")
}

pub fn history_path() -> PathBuf {
    data_dir().join("history.json")
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn hash_bytes(bytes: &[u8]) -> String {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn classify_text(text: &str) -> ClipKind {
    let trimmed = text.trim();
    if (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && !trimmed.contains('\n')
        && !trimmed.contains(' ')
    {
        ClipKind::Link
    } else {
        ClipKind::Text
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn relative_time_vi(created_at: u64, now: u64) -> String {
    let diff = now.saturating_sub(created_at);
    if diff < 60 {
        "vừa xong".to_string()
    } else if diff < 3600 {
        format!("{}p", diff / 60)
    } else if diff < 86400 {
        format!("{}g", diff / 3600)
    } else {
        format!("{}n", diff / 86400)
    }
}

impl HistoryStore {
    pub fn load() -> Self {
        let path = history_path();
        let Ok(content) = fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = data_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục dữ liệu: {e}"))?;
        let path = history_path();
        let tmp = dir.join("history.json.tmp");
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Lỗi serialize history.json: {e}"))?;
        fs::write(&tmp, data).map_err(|e| format!("Lỗi ghi history.json.tmp: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| format!("Lỗi lưu history.json: {e}"))
    }

    /// Inserts or promotes an item to the top (preserving pinned state on duplicates).
    pub fn upsert(&mut self, mut item: ClipItem) {
        if let Some(pos) = self.items.iter().position(|existing| existing.id == item.id) {
            let old = self.items.remove(pos);
            item.pinned = old.pinned || item.pinned;
        }
        self.items.insert(0, item);
        self.trim_unpinned();
    }

    pub fn toggle_pin(&mut self, id: &str) {
        if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
            item.pinned = !item.pinned;
        }
    }

    pub fn delete(&mut self, id: &str) {
        if let Some(pos) = self.items.iter().position(|i| i.id == id) {
            let removed = self.items.remove(pos);
            if let Some(img_path) = removed.image_path {
                let _ = fs::remove_file(img_path);
            }
        }
    }

    pub fn clear_unpinned(&mut self) {
        let mut to_remove_imgs = Vec::new();
        self.items.retain(|item| {
            if item.pinned {
                true
            } else {
                if let Some(p) = &item.image_path {
                    to_remove_imgs.push(p.clone());
                }
                false
            }
        });
        for path in to_remove_imgs {
            let _ = fs::remove_file(path);
        }
    }

    fn trim_unpinned(&mut self) {
        let mut unpinned_seen = 0usize;
        let mut to_remove_imgs = Vec::new();
        self.items.retain(|item| {
            if item.pinned {
                return true;
            }
            unpinned_seen += 1;
            if unpinned_seen <= MAX_UNPINNED_ITEMS {
                true
            } else {
                if let Some(p) = &item.image_path {
                    to_remove_imgs.push(p.clone());
                }
                false
            }
        });
        for path in to_remove_imgs {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_links_and_text() {
        assert_eq!(classify_text("https://github.com/test"), ClipKind::Link);
        assert_eq!(classify_text("http://localhost:3000"), ClipKind::Link);
        assert_eq!(classify_text("hello https://a.com"), ClipKind::Text);
        assert_eq!(classify_text("xin chào"), ClipKind::Text);
    }

    #[test]
    fn formats_bytes_and_time() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(479_232), "468.0 KB");
        assert_eq!(format_bytes(1_216_348), "1.16 MB");
        assert_eq!(relative_time_vi(1000, 1020), "vừa xong");
        assert_eq!(relative_time_vi(1000, 1060), "1p");
        assert_eq!(relative_time_vi(1000, 8200), "2g");
    }

    #[test]
    fn upsert_deduplicates_and_preserves_pin() {
        let mut store = HistoryStore::default();
        let a = ClipItem {
            id: "id1".into(),
            kind: ClipKind::Text,
            text: "hello".into(),
            image_path: None,
            image_width: None,
            image_height: None,
            byte_size: 5,
            source_label: "Clipboard".into(),
            pinned: true,
            created_at: 100,
        };
        store.upsert(a.clone());
        let mut a2 = a;
        a2.pinned = false;
        a2.created_at = 200;
        store.upsert(a2);

        assert_eq!(store.items.len(), 1);
        assert!(store.items[0].pinned);
        assert_eq!(store.items[0].created_at, 200);
    }
}
