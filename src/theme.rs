use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Default,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeInfo {
    pub mode: ThemeMode,
    pub filename: Option<String>,
    pub size_bytes: usize,
}

impl Default for ThemeInfo {
    fn default() -> Self {
        Self {
            mode: ThemeMode::Default,
            filename: None,
            size_bytes: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ThemeStore {
    pub info: ThemeInfo,
    meta_path: PathBuf,
    html_path: PathBuf,
    cached_html: Option<String>,
}

impl ThemeStore {
    pub fn default_dir() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("aero-browser")
    }

    pub fn load_default() -> Self {
        Self::load_from_dir(&Self::default_dir())
    }

    pub fn load_from_dir(dir: &Path) -> Self {
        let meta_path = dir.join("theme.json");
        let html_path = dir.join("custom_homepage.html");

        let info = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str::<ThemeInfo>(&s).ok())
            .unwrap_or_default();

        let cached_html = if info.mode == ThemeMode::Custom {
            fs::read_to_string(&html_path).ok()
        } else {
            None
        };

        let mut store = Self {
            info,
            meta_path,
            html_path,
            cached_html,
        };

        if store.info.mode == ThemeMode::Custom && store.cached_html.is_none() {
            store.info = ThemeInfo::default();
        }
        store
    }

    /// Saves an uploaded HTML string as the active custom homepage.
    pub fn set_custom_html(&mut self, filename: &str, html: &str) -> Result<ThemeInfo, String> {
        let trimmed = html.trim();
        if trimmed.is_empty() {
            return Err("File HTML kosong.".to_string());
        }
        let clean_name = sanitize_filename(filename);

        if let Some(parent) = self.html_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder konfigurasi: {e}"))?;
        }

        fs::write(&self.html_path, html)
            .map_err(|e| format!("Gagal menyimpan HTML kustom: {e}"))?;

        let info = ThemeInfo {
            mode: ThemeMode::Custom,
            filename: Some(clean_name),
            size_bytes: html.len(),
        };

        self.save_meta(&info)?;
        self.info = info.clone();
        self.cached_html = Some(html.to_string());
        Ok(info)
    }

    /// Restores the built-in default Metaphor homepage.
    pub fn reset_to_default(&mut self) -> Result<ThemeInfo, String> {
        let _ = fs::remove_file(&self.html_path);
        let info = ThemeInfo::default();
        self.save_meta(&info)?;
        self.info = info.clone();
        self.cached_html = None;
        Ok(info)
    }

    /// Returns the active homepage HTML (custom HTML if set, otherwise `default_html`).
    pub fn active_homepage_html<'a>(&'a self, default_html: &'a str) -> &'a str {
        if self.info.mode == ThemeMode::Custom {
            if let Some(ref html) = self.cached_html {
                return html.as_str();
            }
        }
        default_html
    }

    fn save_meta(&self, info: &ThemeInfo) -> Result<(), String> {
        if let Some(parent) = self.meta_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Gagal membuat folder konfigurasi: {e}"))?;
        }
        let json = serde_json::to_string_pretty(info)
            .map_err(|e| format!("Gagal serialize theme.json: {e}"))?;
        fs::write(&self.meta_path, json).map_err(|e| format!("Gagal menulis theme.json: {e}"))
    }
}

fn sanitize_filename(raw: &str) -> String {
    let base = Path::new(raw.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom.html");
    let clean: String = base
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | '\0'))
        .collect();
    if clean.is_empty() {
        "custom.html".to_string()
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_returns_builtin_html() {
        let dir = std::env::temp_dir().join("aero_theme_test_default");
        let _ = fs::remove_dir_all(&dir);
        let store = ThemeStore::load_from_dir(&dir);
        assert_eq!(store.info.mode, ThemeMode::Default);
        assert_eq!(store.active_homepage_html("<default>"), "<default>");
    }

    #[test]
    fn test_upload_reload_and_reset_custom_html() {
        let dir = std::env::temp_dir().join("aero_theme_test_custom");
        let _ = fs::remove_dir_all(&dir);

        let mut store = ThemeStore::load_from_dir(&dir);
        let html = "<!doctype html><html><body><h1>My Theme</h1></body></html>";
        let info = store
            .set_custom_html("C:\\Users\\me\\my_home.html", html)
            .expect("save should succeed");
        assert_eq!(info.mode, ThemeMode::Custom);
        assert_eq!(info.size_bytes, html.len());
        assert_eq!(store.active_homepage_html("<default>"), html);

        // Persisted across reload
        let reloaded = ThemeStore::load_from_dir(&dir);
        assert_eq!(reloaded.info.mode, ThemeMode::Custom);
        assert_eq!(reloaded.active_homepage_html("<default>"), html);

        // Reset restores built-in
        let mut store2 = reloaded;
        let reset_info = store2.reset_to_default().expect("reset should succeed");
        assert_eq!(reset_info.mode, ThemeMode::Default);
        assert_eq!(store2.active_homepage_html("<default>"), "<default>");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_rejects_empty_html() {
        let dir = std::env::temp_dir().join("aero_theme_test_empty");
        let _ = fs::remove_dir_all(&dir);
        let mut store = ThemeStore::load_from_dir(&dir);
        assert!(store.set_custom_html("empty.html", "   ").is_err());
    }
}
