use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchEngine {
    Google,
    DuckDuckGo,
    Bing,
    Brave,
}

impl SearchEngine {
    pub fn search_url(&self, query: &str) -> String {
        let base = match self {
            SearchEngine::Google => "https://www.google.com/search",
            SearchEngine::DuckDuckGo => "https://duckduckgo.com/",
            SearchEngine::Bing => "https://www.bing.com/search",
            SearchEngine::Brave => "https://search.brave.com/search",
        };
        let mut url = url::Url::parse(base).expect("valid search engine url");
        url.query_pairs_mut().append_pair("q", query);
        url.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupMode {
    Homepage,
    Google,
    Blank,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppSettings {
    pub search_engine: SearchEngine,
    pub startup_mode: StartupMode,
    pub adblock_enabled: bool,
    pub do_not_track: bool,
    pub auto_sleep_tabs: bool,
    pub hardware_acceleration: bool,
    pub default_zoom_percent: u16,
    pub show_bookmark_bar: bool,
    pub remote_sync_enabled: bool,
    pub remote_manifest_url: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::Google,
            startup_mode: StartupMode::Homepage,
            adblock_enabled: true,
            do_not_track: true,
            auto_sleep_tabs: true,
            hardware_acceleration: true,
            default_zoom_percent: 100,
            show_bookmark_bar: false,
            remote_sync_enabled: false,
            remote_manifest_url: String::new(),
        }
    }
}

impl AppSettings {
    pub fn default_file_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("aero-browser").join("settings.json")
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => {
                let mut s = serde_json::from_str::<Self>(&content).unwrap_or_default();
                s.clamp_values();
                s
            }
            Err(_) => Self::default(),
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

    pub fn clamp_values(&mut self) {
        self.default_zoom_percent = self.default_zoom_percent.clamp(50, 200);
        self.remote_manifest_url = self.remote_manifest_url.trim().to_string();
    }

    pub fn is_valid_remote_url(&self) -> bool {
        self.remote_manifest_url.starts_with("https://")
            || self.remote_manifest_url.starts_with("http://localhost")
            || self.remote_manifest_url.starts_with("http://127.0.0.1")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_settings_use_google() {
        let s = AppSettings::default();
        assert_eq!(s.search_engine, SearchEngine::Google);
        assert_eq!(s.startup_mode, StartupMode::Homepage);
        assert!(s.adblock_enabled);
        assert_eq!(s.default_zoom_percent, 100);
        assert_eq!(
            s.search_engine.search_url("rust browser"),
            "https://www.google.com/search?q=rust+browser"
        );
    }

    #[test]
    fn test_zoom_clamp_and_remote_url_validation() {
        let mut s = AppSettings::default();
        s.default_zoom_percent = 500;
        s.remote_manifest_url = "  https://raw.githubusercontent.com/user/aero/main/manifest.json  ".into();
        s.clamp_values();
        assert_eq!(s.default_zoom_percent, 200);
        assert!(s.is_valid_remote_url());

        s.remote_manifest_url = "ftp://bad.example.com/x.json".into();
        assert!(!s.is_valid_remote_url());
    }

    #[test]
    fn test_save_and_load_roundtrip() {
        let path = std::env::temp_dir().join("aero_browser_settings_test.json");
        let mut s = AppSettings::default();
        s.search_engine = SearchEngine::DuckDuckGo;
        s.default_zoom_percent = 125;
        s.remote_sync_enabled = true;
        s.remote_manifest_url = "https://example.com/aero.json".into();
        s.save_to(&path).expect("save should succeed");

        let loaded = AppSettings::load_from(&path);
        assert_eq!(loaded, s);
        let _ = fs::remove_file(&path);
    }
}
