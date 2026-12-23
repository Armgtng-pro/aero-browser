use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutAction {
    NewTab,
    CloseTab,
    FocusOmnibox,
    Reload,
    GoBack,
    GoForward,
    GoHome,
    BookmarkPage,
    NextTab,
    PrevTab,
    OpenSettings,
}

impl ShortcutAction {
    pub const ALL: [ShortcutAction; 11] = [
        ShortcutAction::NewTab,
        ShortcutAction::CloseTab,
        ShortcutAction::FocusOmnibox,
        ShortcutAction::Reload,
        ShortcutAction::GoBack,
        ShortcutAction::GoForward,
        ShortcutAction::GoHome,
        ShortcutAction::BookmarkPage,
        ShortcutAction::NextTab,
        ShortcutAction::PrevTab,
        ShortcutAction::OpenSettings,
    ];

    pub fn label_id(&self) -> &'static str {
        match self {
            ShortcutAction::NewTab => "Tab Baru",
            ShortcutAction::CloseTab => "Tutup Tab",
            ShortcutAction::FocusOmnibox => "Fokus Address Bar",
            ShortcutAction::Reload => "Muat Ulang Halaman",
            ShortcutAction::GoBack => "Kembali",
            ShortcutAction::GoForward => "Maju",
            ShortcutAction::GoHome => "Homepage",
            ShortcutAction::BookmarkPage => "Simpan Bookmark",
            ShortcutAction::NextTab => "Tab Berikutnya",
            ShortcutAction::PrevTab => "Tab Sebelumnya",
            ShortcutAction::OpenSettings => "Pengaturan Shortcut",
        }
    }

    pub fn default_combo(&self) -> &'static str {
        match self {
            ShortcutAction::NewTab => "Ctrl+T",
            ShortcutAction::CloseTab => "Ctrl+W",
            ShortcutAction::FocusOmnibox => "Ctrl+L",
            ShortcutAction::Reload => "Ctrl+R",
            ShortcutAction::GoBack => "Alt+ArrowLeft",
            ShortcutAction::GoForward => "Alt+ArrowRight",
            ShortcutAction::GoHome => "Alt+Home",
            ShortcutAction::BookmarkPage => "Ctrl+D",
            ShortcutAction::NextTab => "Ctrl+Tab",
            ShortcutAction::PrevTab => "Ctrl+Shift+Tab",
            ShortcutAction::OpenSettings => "Ctrl+,",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub action: ShortcutAction,
    pub label: String,
    pub combo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutStore {
    pub bindings: BTreeMap<ShortcutAction, String>,
}

impl Default for ShortcutStore {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        for action in ShortcutAction::ALL {
            bindings.insert(action, action.default_combo().to_string());
        }
        Self { bindings }
    }
}

impl ShortcutStore {
    pub fn default_file_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("aero-browser").join("shortcuts.json")
    }

    pub fn load_from(path: &Path) -> Self {
        let mut store = match fs::read_to_string(path) {
            Ok(content) => serde_json::from_str::<Self>(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        };
        store.ensure_defaults_and_normalize();
        store
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    pub fn reset_defaults(&mut self) {
        *self = Self::default();
    }

    pub fn set_binding(&mut self, action: ShortcutAction, raw_combo: &str) -> Result<String, &'static str> {
        let normalized = normalize_combo(raw_combo);
        if normalized.is_empty() {
            return Err("Kombinasi shortcut tidak boleh kosong");
        }
        // Clear any conflicting binding so one combo maps cleanly to one action
        for (existing_action, combo) in self.bindings.iter_mut() {
            if *existing_action != action && *combo == normalized {
                *combo = String::new();
            }
        }
        self.bindings.insert(action, normalized.clone());
        Ok(normalized)
    }

    pub fn apply_map(&mut self, incoming: &BTreeMap<ShortcutAction, String>) {
        for (action, combo) in incoming {
            let norm = normalize_combo(combo);
            self.bindings.insert(*action, norm);
        }
    }

    pub fn match_combo(&self, raw_combo: &str) -> Option<ShortcutAction> {
        let norm = normalize_combo(raw_combo);
        if norm.is_empty() {
            return None;
        }
        // Chrome always supports F5 as a secondary reload key
        if norm == "F5" && !self.bindings.values().any(|c| c == "F5") {
            return Some(ShortcutAction::Reload);
        }
        for (action, combo) in &self.bindings {
            if !combo.is_empty() && combo == &norm {
                return Some(*action);
            }
        }
        None
    }

    pub fn entries(&self) -> Vec<ShortcutEntry> {
        ShortcutAction::ALL
            .iter()
            .map(|&action| ShortcutEntry {
                action,
                label: action.label_id().to_string(),
                combo: self
                    .bindings
                    .get(&action)
                    .cloned()
                    .unwrap_or_else(|| action.default_combo().to_string()),
            })
            .collect()
    }

    fn ensure_defaults_and_normalize(&mut self) {
        for action in ShortcutAction::ALL {
            self.bindings
                .entry(action)
                .or_insert_with(|| action.default_combo().to_string());
        }
        for val in self.bindings.values_mut() {
            *val = normalize_combo(val);
        }
    }
}

/// Normalizes a keyboard shortcut combo string into canonical form like `Ctrl+Shift+T`.
pub fn normalize_combo(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut meta = false;
    let mut key: Option<String> = None;

    for part in trimmed.split('+') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "meta" | "cmd" | "command" | "super" | "win" => meta = true,
            other => {
                key = Some(normalize_key_name(other));
            }
        }
    }

    let Some(main_key) = key else {
        return String::new();
    };

    let mut parts = Vec::with_capacity(5);
    if ctrl {
        parts.push("Ctrl".to_string());
    }
    if alt {
        parts.push("Alt".to_string());
    }
    if shift {
        parts.push("Shift".to_string());
    }
    if meta {
        parts.push("Meta".to_string());
    }
    parts.push(main_key);
    parts.join("+")
}

fn normalize_key_name(lower: &str) -> String {
    match lower {
        "left" | "arrowleft" => "ArrowLeft".into(),
        "right" | "arrowright" => "ArrowRight".into(),
        "up" | "arrowup" => "ArrowUp".into(),
        "down" | "arrowdown" => "ArrowDown".into(),
        "tab" => "Tab".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "enter" | "return" => "Enter".into(),
        "esc" | "escape" => "Escape".into(),
        "space" | " " => "Space".into(),
        "backspace" => "Backspace".into(),
        "delete" | "del" => "Delete".into(),
        "comma" => ",".into(),
        "period" => ".".into(),
        s if s.starts_with('f') && s[1..].parse::<u8>().is_ok() => s.to_ascii_uppercase(),
        s if s.len() == 1 => s.to_ascii_uppercase(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chrome_defaults() {
        let store = ShortcutStore::default();
        assert_eq!(store.match_combo("Ctrl+T"), Some(ShortcutAction::NewTab));
        assert_eq!(store.match_combo("ctrl+w"), Some(ShortcutAction::CloseTab));
        assert_eq!(store.match_combo("Control+L"), Some(ShortcutAction::FocusOmnibox));
        assert_eq!(store.match_combo("Ctrl+R"), Some(ShortcutAction::Reload));
        assert_eq!(store.match_combo("F5"), Some(ShortcutAction::Reload));
        assert_eq!(store.match_combo("Alt+ArrowLeft"), Some(ShortcutAction::GoBack));
        assert_eq!(store.match_combo("Alt+ArrowRight"), Some(ShortcutAction::GoForward));
        assert_eq!(store.match_combo("Alt+Home"), Some(ShortcutAction::GoHome));
        assert_eq!(store.match_combo("Ctrl+D"), Some(ShortcutAction::BookmarkPage));
        assert_eq!(store.match_combo("Ctrl+Tab"), Some(ShortcutAction::NextTab));
        assert_eq!(store.match_combo("Ctrl+Shift+Tab"), Some(ShortcutAction::PrevTab));
        assert_eq!(store.match_combo("Ctrl+,"), Some(ShortcutAction::OpenSettings));
    }

    #[test]
    fn test_normalize_order_and_aliases() {
        assert_eq!(normalize_combo("shift+ctrl+t"), "Ctrl+Shift+T");
        assert_eq!(normalize_combo("option+left"), "Alt+ArrowLeft");
        assert_eq!(normalize_combo("control+comma"), "Ctrl+,");
        assert_eq!(normalize_combo("f5"), "F5");
        assert_eq!(normalize_combo("ctrl+"), "");
    }

    #[test]
    fn test_custom_binding_resolves_conflict() {
        let mut store = ShortcutStore::default();
        store
            .set_binding(ShortcutAction::NewTab, "Ctrl+N")
            .expect("valid combo");
        assert_eq!(store.match_combo("Ctrl+N"), Some(ShortcutAction::NewTab));
        assert_eq!(store.match_combo("Ctrl+T"), None);

        // Moving Ctrl+R to NewTab should clear Reload's binding to avoid conflict
        store
            .set_binding(ShortcutAction::NewTab, "Ctrl+R")
            .expect("valid combo");
        assert_eq!(store.match_combo("Ctrl+R"), Some(ShortcutAction::NewTab));
        assert_eq!(store.bindings.get(&ShortcutAction::Reload), Some(&String::new()));
    }

    #[test]
    fn test_save_and_load_roundtrip() {
        let path = std::env::temp_dir().join("aero_browser_shortcuts_test.json");
        let mut store = ShortcutStore::default();
        store
            .set_binding(ShortcutAction::OpenSettings, "Ctrl+Shift+S")
            .expect("valid");
        store.save_to(&path).expect("save should succeed");

        let loaded = ShortcutStore::load_from(&path);
        assert_eq!(
            loaded.match_combo("Ctrl+Shift+S"),
            Some(ShortcutAction::OpenSettings)
        );
        let _ = fs::remove_file(&path);
    }
}
