use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BookmarkStore {
    pub items: Vec<Bookmark>,
}

impl BookmarkStore {
    pub fn default_file_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("aero-browser").join("bookmarks.json")
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::with_defaults(),
        }
    }

    pub fn with_defaults() -> Self {
        Self {
            items: vec![
                Bookmark {
                    title: "Google".into(),
                    url: "https://www.google.com".into(),
                },
                Bookmark {
                    title: "YouTube".into(),
                    url: "https://www.youtube.com".into(),
                },
                Bookmark {
                    title: "GitHub".into(),
                    url: "https://github.com".into(),
                },
            ],
        }
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    pub fn add(&mut self, title: String, url: String) {
        if self.items.iter().any(|b| b.url == url) {
            return;
        }
        self.items.push(Bookmark { title, url });
    }

    pub fn remove_by_url(&mut self, url: &str) {
        self.items.retain(|b| b.url != url);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_and_remove_bookmarks() {
        let mut store = BookmarkStore::default();
        store.add("Google".into(), "https://www.google.com".into());
        store.add("Google Dup".into(), "https://www.google.com".into());
        assert_eq!(store.items.len(), 1);

        store.remove_by_url("https://www.google.com");
        assert!(store.items.is_empty());
    }

    #[test]
    fn test_save_and_load_roundtrip() {
        let path = std::env::temp_dir().join("aero_browser_bookmarks_test.json");
        let mut store = BookmarkStore::default();
        store.add("Rust".into(), "https://www.rust-lang.org".into());
        store.save_to(&path).expect("save should succeed");

        let loaded = BookmarkStore::load_from(&path);
        assert_eq!(loaded.items, store.items);
        let _ = fs::remove_file(&path);
    }
}
