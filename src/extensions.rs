use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionSource {
    Chrome,
    Opera,
    Firefox,
}

impl ExtensionSource {
    pub fn label(&self) -> &'static str {
        match self {
            ExtensionSource::Chrome => "Chrome",
            ExtensionSource::Opera => "Opera",
            ExtensionSource::Firefox => "Firefox",
        }
    }

    pub fn compat_note(&self) -> &'static str {
        match self {
            ExtensionSource::Chrome | ExtensionSource::Opera => {
                "Chromium WebView2 (unpacked / content scripts)"
            }
            ExtensionSource::Firefox => {
                "WebExtension Compat (content scripts; API khusus Gecko terbatas)"
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContentScriptRule {
    pub matches: Vec<String>,
    pub js: Vec<String>,
    pub css: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExtensionEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub source: ExtensionSource,
    pub manifest_version: u8,
    pub path: String,
    pub enabled: bool,
    pub content_scripts: Vec<ContentScriptRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtensionStore {
    pub items: Vec<ExtensionEntry>,
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    name: Option<String>,
    version: Option<String>,
    description: Option<String>,
    manifest_version: Option<u8>,
    content_scripts: Option<Vec<RawContentScript>>,
    browser_specific_settings: Option<serde_json::Value>,
    applications: Option<serde_json::Value>,
    #[serde(rename = "update_url")]
    update_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawContentScript {
    matches: Option<Vec<String>>,
    js: Option<Vec<String>>,
    css: Option<Vec<String>>,
}

impl ExtensionStore {
    pub fn default_file_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("aero-browser").join("extensions.json")
    }

    pub fn default_extensions_dir() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("aero-browser").join("extensions")
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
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

    /// Parses a Chromium (Chrome/Opera) or Firefox WebExtension `manifest.json`
    /// and returns a normalized `ExtensionEntry`.
    pub fn parse_manifest_json(
        raw_json: &str,
        ext_path: &Path,
        source_hint: Option<ExtensionSource>,
    ) -> Result<ExtensionEntry, String> {
        let manifest: RawManifest =
            serde_json::from_str(raw_json).map_err(|e| format!("manifest.json tidak valid: {e}"))?;

        let source = source_hint.unwrap_or_else(|| detect_source(&manifest, ext_path));

        let name = manifest
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Unnamed Extension".to_string());
        let version = manifest.version.unwrap_or_else(|| "0.1.0".to_string());
        let description = manifest.description.unwrap_or_default();
        let manifest_version = manifest.manifest_version.unwrap_or(3);

        let content_scripts = manifest
            .content_scripts
            .unwrap_or_default()
            .into_iter()
            .map(|cs| ContentScriptRule {
                matches: cs.matches.unwrap_or_default(),
                js: cs.js.unwrap_or_default(),
                css: cs.css.unwrap_or_default(),
            })
            .collect();

        let id = slugify_id(&name, source);

        Ok(ExtensionEntry {
            id,
            name,
            version,
            description,
            source,
            manifest_version,
            path: ext_path.to_string_lossy().to_string(),
            enabled: true,
            content_scripts,
        })
    }

    /// Loads an unpacked extension folder containing `manifest.json`.
    pub fn install_unpacked(
        &mut self,
        dir: &Path,
        source_hint: Option<ExtensionSource>,
    ) -> Result<ExtensionEntry, String> {
        let manifest_path = dir.join("manifest.json");
        let raw = fs::read_to_string(&manifest_path)
            .map_err(|e| format!("Gagal membaca manifest.json di {}: {e}", dir.display()))?;
        let entry = Self::parse_manifest_json(&raw, dir, source_hint)?;

        if let Some(existing) = self.items.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry.clone();
        } else {
            self.items.push(entry.clone());
        }
        Ok(entry)
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        if let Some(item) = self.items.iter_mut().find(|e| e.id == id) {
            item.enabled = enabled;
            return true;
        }
        false
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|e| e.id != id);
        self.items.len() != before
    }

    /// Collects JS file paths from enabled extensions whose `matches` patterns apply to `url`.
    pub fn matching_js_files_for_url(&self, url: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for ext in self.items.iter().filter(|e| e.enabled) {
            let base = Path::new(&ext.path);
            for rule in &ext.content_scripts {
                if rule.matches.iter().any(|p| url_matches_pattern(url, p)) {
                    for js in &rule.js {
                        let p = base.join(js);
                        out.push(p);
                    }
                }
            }
        }
        out
    }
}

fn detect_source(manifest: &RawManifest, ext_path: &Path) -> ExtensionSource {
    if ext_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("xpi"))
    {
        return ExtensionSource::Firefox;
    }

    let has_gecko = manifest
        .browser_specific_settings
        .as_ref()
        .and_then(|v| v.get("gecko"))
        .is_some()
        || manifest
            .applications
            .as_ref()
            .and_then(|v| v.get("gecko"))
            .is_some();

    if has_gecko {
        return ExtensionSource::Firefox;
    }

    if let Some(update_url) = manifest.update_url.as_deref() {
        let lower = update_url.to_ascii_lowercase();
        if lower.contains("opera.com") {
            return ExtensionSource::Opera;
        }
    }

    ExtensionSource::Chrome
}

fn slugify_id(name: &str, source: ExtensionSource) -> String {
    let slug: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = slug.trim_matches('-');
    format!("{}-{}", source.label().to_ascii_lowercase(), trimmed)
}

/// Simple WebExtension match-pattern matcher supporting `<all_urls>` and `*` wildcards.
pub fn url_matches_pattern(url: &str, pattern: &str) -> bool {
    let p = pattern.trim();
    if p == "<all_urls>" {
        return url.starts_with("http://") || url.starts_with("https://");
    }
    wildcard_match(p, url)
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p_bytes = pattern.as_bytes();
    let t_bytes = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t_bytes.len() {
        if pi < p_bytes.len() && p_bytes[pi] == t_bytes[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p_bytes.len() && p_bytes[pi] == b'*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(s) = star_idx {
            pi = s + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p_bytes.len() && p_bytes[pi] == b'*' {
        pi += 1;
    }

    pi == p_bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detects_chrome_opera_and_firefox() {
        let chrome_manifest = r#"{
            "manifest_version": 3,
            "name": "Dark Helper",
            "version": "1.2.0",
            "content_scripts": [{ "matches": ["<all_urls>"], "js": ["content.js"] }]
        }"#;
        let c = ExtensionStore::parse_manifest_json(chrome_manifest, Path::new("/ext/chrome"), None)
            .expect("chrome manifest");
        assert_eq!(c.source, ExtensionSource::Chrome);
        assert_eq!(c.manifest_version, 3);

        let opera_manifest = r#"{
            "manifest_version": 3,
            "name": "Opera Ad Shield",
            "version": "2.0.0",
            "update_url": "https://addons.opera.com/extensions/update"
        }"#;
        let o = ExtensionStore::parse_manifest_json(opera_manifest, Path::new("/ext/opera"), None)
            .expect("opera manifest");
        assert_eq!(o.source, ExtensionSource::Opera);

        let firefox_manifest = r#"{
            "manifest_version": 2,
            "name": "Gecko Enhancer",
            "version": "0.9.0",
            "browser_specific_settings": { "gecko": { "id": "test@example.org" } }
        }"#;
        let f =
            ExtensionStore::parse_manifest_json(firefox_manifest, Path::new("/ext/ff"), None)
                .expect("firefox manifest");
        assert_eq!(f.source, ExtensionSource::Firefox);
        assert_eq!(f.manifest_version, 2);
    }

    #[test]
    fn test_url_matching() {
        assert!(url_matches_pattern("https://www.google.com/search?q=rust", "<all_urls>"));
        assert!(!url_matches_pattern("aero://home", "<all_urls>"));
        assert!(url_matches_pattern("https://www.youtube.com/watch?v=1", "*://*.youtube.com/*"));
        assert!(!url_matches_pattern("https://github.com/tauri-apps/wry", "*://*.youtube.com/*"));
    }

    #[test]
    fn test_store_toggle_and_remove() {
        let mut store = ExtensionStore::default();
        let manifest = r#"{
            "manifest_version": 3,
            "name": "My Ext",
            "version": "1.0.0",
            "content_scripts": [{ "matches": ["https://github.com/*"], "js": ["main.js"] }]
        }"#;
        let entry = ExtensionStore::parse_manifest_json(manifest, Path::new("/tmp/myext"), None)
            .expect("valid manifest");
        let id = entry.id.clone();
        store.items.push(entry);

        assert_eq!(store.matching_js_files_for_url("https://github.com/rust-lang").len(), 1);
        assert!(store.set_enabled(&id, false));
        assert!(store.matching_js_files_for_url("https://github.com/rust-lang").is_empty());
        assert!(store.remove(&id));
        assert!(store.items.is_empty());
    }
}
