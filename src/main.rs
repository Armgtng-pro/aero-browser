#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use aero_browser::{
    bookmarks::BookmarkStore,
    extensions::{ExtensionSource, ExtensionStore},
    settings::AppSettings,
    shortcuts::{ShortcutAction, ShortcutStore},
    theme::ThemeStore,
    url_utils::{display_title_from_url, resolve_input},
    APP_NAME, HOMEPAGE_HTML, HOMEPAGE_PROTOCOL, SETTINGS_HTML, SETTINGS_PROTOCOL, TOOLBAR_HEIGHT,
    TOOLBAR_HTML,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::WindowBuilder,
};
use wry::{http::Response, Rect, WebView, WebViewBuilder};

const SHORTCUT_INIT_SCRIPT: &str = r#"
(function() {
  if (window.__AERO_SHORTCUT_HOOK__) return;
  window.__AERO_SHORTCUT_HOOK__ = true;
  function toCombo(e) {
    const ignore = ["Control", "Shift", "Alt", "Meta"];
    if (ignore.includes(e.key)) return null;
    const parts = [];
    if (e.ctrlKey) parts.push("Ctrl");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (e.metaKey) parts.push("Meta");
    const k = e.key === " " ? "Space" : (e.key.length === 1 ? e.key.toUpperCase() : e.key);
    parts.push(k);
    return parts.join("+");
  }
  window.addEventListener("keydown", function(e) {
    const hasMod = e.ctrlKey || e.altKey || e.metaKey || /^F\d{1,2}$/i.test(e.key);
    if (!hasMod) return;
    const combo = toCombo(e);
    if (!combo) return;
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify({ type: "keydown_shortcut", combo: combo }));
    }
  }, true);
})();
"#;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum IpcCommand {
    Navigate { value: String },
    Back,
    Forward,
    Reload,
    Home,
    Bookmark,
    NewTab,
    SwitchTab { id: usize },
    CloseTab { id: usize },
    OpenSettings,
    GetShortcuts,
    SaveShortcuts { bindings: BTreeMap<ShortcutAction, String> },
    ResetShortcuts,
    KeydownShortcut { combo: String },
    GetExtensions,
    InstallExtension { path: String, source: Option<ExtensionSource> },
    ToggleExtension { id: String, enabled: bool },
    RemoveExtension { id: String },
    GetTheme,
    SetCustomHomepage { filename: String, html: String },
    ResetTheme,
    GetSettings,
    SaveSettings { settings: AppSettings },
    ResetSettings,
    CheckRemoteUpdate { url: String },
}

#[derive(Debug, Clone, Serialize)]
struct TabSummary {
    id: usize,
    title: String,
    url: String,
}

#[derive(Debug, Clone, Serialize)]
struct ToolbarState {
    active_id: usize,
    active_url: String,
    tabs: Vec<TabSummary>,
}

struct TabEntry {
    id: usize,
    title: String,
    url: String,
    webview: WebView,
}

enum UserEvent {
    Command(IpcCommand),
    TitleChanged(usize, String),
    UrlChanged(usize, String),
}

fn content_bounds(width: f64, height: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0.0, TOOLBAR_HEIGHT).into(),
        size: LogicalSize::new(width.max(1.0), (height - TOOLBAR_HEIGHT).max(1.0)).into(),
    }
}

fn toolbar_bounds(width: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(width.max(1.0), TOOLBAR_HEIGHT).into(),
    }
}

fn create_tab_webview(
    window: &tao::window::Window,
    id: usize,
    initial_url: &str,
    bounds: Rect,
    proxy: tao::event_loop::EventLoopProxy<UserEvent>,
    themes: Arc<Mutex<ThemeStore>>,
) -> wry::Result<WebView> {
    let proxy_ipc = proxy.clone();
    let proxy_title = proxy.clone();
    let proxy_nav = proxy.clone();

    let builder = WebViewBuilder::new()
        .with_bounds(bounds)
        .with_initialization_script(SHORTCUT_INIT_SCRIPT)
        .with_custom_protocol("aero".into(), move |_id, req| {
            let host = req.uri().host().unwrap_or("");
            let body = if host == "settings" || req.uri().path() == "/settings" {
                SETTINGS_HTML.as_bytes().to_vec()
            } else {
                themes
                    .lock()
                    .ok()
                    .map(|store| store.active_homepage_html(HOMEPAGE_HTML).as_bytes().to_vec())
                    .unwrap_or_else(|| HOMEPAGE_HTML.as_bytes().to_vec())
            };
            Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .body(std::borrow::Cow::Owned(body))
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<IpcCommand>(req.body()) {
                let _ = proxy_ipc.send_event(UserEvent::Command(cmd));
            }
        })
        .with_document_title_changed_handler(move |title| {
            let _ = proxy_title.send_event(UserEvent::TitleChanged(id, title));
        })
        .with_navigation_handler(move |url| {
            let _ = proxy_nav.send_event(UserEvent::UrlChanged(id, url));
            true
        });

    builder.with_url(initial_url).build_as_child(window)
}

fn sync_toolbar(toolbar: &WebView, tabs: &[TabEntry], active_id: usize) {
    let active_url = tabs
        .iter()
        .find(|t| t.id == active_id)
        .map(|t| t.url.clone())
        .unwrap_or_else(|| HOMEPAGE_PROTOCOL.to_string());

    let state = ToolbarState {
        active_id,
        active_url,
        tabs: tabs
            .iter()
            .map(|t| TabSummary {
                id: t.id,
                title: t.title.clone(),
                url: t.url.clone(),
            })
            .collect(),
    };

    if let Ok(json) = serde_json::to_string(&state) {
        let script = format!("window.__AERO_UPDATE__ && window.__AERO_UPDATE__({json});");
        let _ = toolbar.evaluate_script(&script);
    }
}

fn push_shortcuts_to_tab(tab: &TabEntry, store: &ShortcutStore) {
    if let Ok(json) = serde_json::to_string(&store.entries()) {
        let script =
            format!("window.__AERO_SET_SHORTCUTS__ && window.__AERO_SET_SHORTCUTS__({json});");
        let _ = tab.webview.evaluate_script(&script);
    }
}

fn push_extensions_to_tab(tab: &TabEntry, store: &ExtensionStore, message: Option<&str>) {
    if let Ok(json) = serde_json::to_string(&store.items) {
        let msg_json = serde_json::to_string(&message.unwrap_or("")).unwrap_or_else(|_| "\"\"".into());
        let script = format!(
            "window.__AERO_SET_EXTENSIONS__ && window.__AERO_SET_EXTENSIONS__({json}, {msg_json});"
        );
        let _ = tab.webview.evaluate_script(&script);
    }
}

fn push_theme_to_tab(tab: &TabEntry, store: &ThemeStore, message: Option<&str>) {
    if let Ok(json) = serde_json::to_string(&store.info) {
        let msg_json = serde_json::to_string(&message.unwrap_or("")).unwrap_or_else(|_| "\"\"".into());
        let script = format!(
            "window.__AERO_SET_THEME__ && window.__AERO_SET_THEME__({json}, {msg_json});"
        );
        let _ = tab.webview.evaluate_script(&script);
    }
}

fn push_settings_to_tab(tab: &TabEntry, settings: &AppSettings, message: Option<&str>) {
    if let Ok(json) = serde_json::to_string(settings) {
        let msg_json = serde_json::to_string(&message.unwrap_or("")).unwrap_or_else(|_| "\"\"".into());
        let script = format!(
            "window.__AERO_SET_SETTINGS__ && window.__AERO_SET_SETTINGS__({json}, {msg_json});"
        );
        let _ = tab.webview.evaluate_script(&script);
    }
}

fn main() -> wry::Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_inner_size(LogicalSize::new(1220.0, 780.0))
        .with_min_inner_size(LogicalSize::new(560.0, 420.0))
        .build(&event_loop)
        .expect("failed to create window");

    let size = window.inner_size().to_logical::<f64>(window.scale_factor());

    let toolbar_proxy = proxy.clone();
    let toolbar = WebViewBuilder::new()
        .with_bounds(toolbar_bounds(size.width))
        .with_html(TOOLBAR_HTML)
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<IpcCommand>(req.body()) {
                let _ = toolbar_proxy.send_event(UserEvent::Command(cmd));
            }
        })
        .build_as_child(&window)?;

    let themes = Arc::new(Mutex::new(ThemeStore::load_default()));

    let first_tab_id = 1usize;
    let first_webview = create_tab_webview(
        &window,
        first_tab_id,
        HOMEPAGE_PROTOCOL,
        content_bounds(size.width, size.height),
        proxy.clone(),
        Arc::clone(&themes),
    )?;

    let mut tabs = vec![TabEntry {
        id: first_tab_id,
        title: "New Tab".to_string(),
        url: HOMEPAGE_PROTOCOL.to_string(),
        webview: first_webview,
    }];
    let mut active_id = first_tab_id;
    let mut next_tab_id = 2usize;

    let bookmark_path = BookmarkStore::default_file_path();
    let bookmarks = Arc::new(Mutex::new(BookmarkStore::load_from(&bookmark_path)));

    let shortcut_path = ShortcutStore::default_file_path();
    let shortcuts = Arc::new(Mutex::new(ShortcutStore::load_from(&shortcut_path)));

    let extension_path = ExtensionStore::default_file_path();
    let extensions = Arc::new(Mutex::new(ExtensionStore::load_from(&extension_path)));

    let settings_path = AppSettings::default_file_path();
    let app_settings = Arc::new(Mutex::new(AppSettings::load_from(&settings_path)));

    sync_toolbar(&toolbar, &tabs, active_id);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        let dispatch_action = |action: ShortcutAction,
                               proxy: &tao::event_loop::EventLoopProxy<UserEvent>| {
            let cmd = match action {
                ShortcutAction::NewTab => IpcCommand::NewTab,
                ShortcutAction::CloseTab => IpcCommand::CloseTab { id: active_id },
                ShortcutAction::FocusOmnibox => {
                    let _ = toolbar.focus();
                    let _ = toolbar.evaluate_script(
                        "window.__AERO_FOCUS_OMNIBOX__ && window.__AERO_FOCUS_OMNIBOX__();",
                    );
                    return;
                }
                ShortcutAction::Reload => IpcCommand::Reload,
                ShortcutAction::GoBack => IpcCommand::Back,
                ShortcutAction::GoForward => IpcCommand::Forward,
                ShortcutAction::GoHome => IpcCommand::Home,
                ShortcutAction::BookmarkPage => IpcCommand::Bookmark,
                ShortcutAction::OpenSettings => IpcCommand::OpenSettings,
                ShortcutAction::NextTab => {
                    if let Some(pos) = tabs.iter().position(|t| t.id == active_id) {
                        let next_id = tabs[(pos + 1) % tabs.len()].id;
                        IpcCommand::SwitchTab { id: next_id }
                    } else {
                        return;
                    }
                }
                ShortcutAction::PrevTab => {
                    if let Some(pos) = tabs.iter().position(|t| t.id == active_id) {
                        let prev_id = tabs[(pos + tabs.len() - 1) % tabs.len()].id;
                        IpcCommand::SwitchTab { id: prev_id }
                    } else {
                        return;
                    }
                }
            };
            let _ = proxy.send_event(UserEvent::Command(cmd));
        };

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(new_size),
                ..
            } => {
                let logical = new_size.to_logical::<f64>(window.scale_factor());
                let _ = toolbar.set_bounds(toolbar_bounds(logical.width));
                let c_bounds = content_bounds(logical.width, logical.height);
                for tab in &tabs {
                    let _ = tab.webview.set_bounds(c_bounds);
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::TitleChanged(id, title) => {
                    if let Some(tab) = tabs.iter_mut().find(|t| t.id == id) {
                        if !title.trim().is_empty() {
                            tab.title = title;
                            sync_toolbar(&toolbar, &tabs, active_id);
                        }
                    }
                }
                UserEvent::UrlChanged(id, url) => {
                    if let Some(tab) = tabs.iter_mut().find(|t| t.id == id) {
                        tab.url = url.clone();
                        if tab.title == "New Tab" && url != HOMEPAGE_PROTOCOL {
                            tab.title = display_title_from_url(&url);
                        }
                        sync_toolbar(&toolbar, &tabs, active_id);
                    }
                }
                UserEvent::Command(cmd) => match cmd {
                    IpcCommand::Navigate { value } => {
                        let target = resolve_input(&value);
                        if let Some(tab) = tabs.iter_mut().find(|t| t.id == active_id) {
                            tab.url = target.clone();
                            tab.title = display_title_from_url(&target);
                            let _ = tab.webview.load_url(&target);
                        }
                        sync_toolbar(&toolbar, &tabs, active_id);
                    }
                    IpcCommand::Home => {
                        if let Some(tab) = tabs.iter_mut().find(|t| t.id == active_id) {
                            tab.url = HOMEPAGE_PROTOCOL.to_string();
                            tab.title = "New Tab".to_string();
                            let _ = tab.webview.load_url(HOMEPAGE_PROTOCOL);
                        }
                        sync_toolbar(&toolbar, &tabs, active_id);
                    }
                    IpcCommand::Back => {
                        if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                            let _ = tab.webview.evaluate_script("history.back()");
                        }
                    }
                    IpcCommand::Forward => {
                        if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                            let _ = tab.webview.evaluate_script("history.forward()");
                        }
                    }
                    IpcCommand::Reload => {
                        if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                            let _ = tab.webview.evaluate_script("location.reload()");
                        }
                    }
                    IpcCommand::Bookmark => {
                        if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                            if tab.url != HOMEPAGE_PROTOCOL && tab.url != SETTINGS_PROTOCOL {
                                if let Ok(mut store) = bookmarks.lock() {
                                    store.add(tab.title.clone(), tab.url.clone());
                                    let _ = store.save_to(&bookmark_path);
                                }
                            }
                        }
                    }
                    IpcCommand::NewTab => {
                        let logical = window
                            .inner_size()
                            .to_logical::<f64>(window.scale_factor());
                        let id = next_tab_id;
                        next_tab_id += 1;

                        if let Ok(wv) = create_tab_webview(
                            &window,
                            id,
                            HOMEPAGE_PROTOCOL,
                            content_bounds(logical.width, logical.height),
                            proxy.clone(),
                            Arc::clone(&themes),
                        ) {
                            for t in &tabs {
                                let _ = t.webview.set_visible(false);
                            }
                            tabs.push(TabEntry {
                                id,
                                title: "New Tab".to_string(),
                                url: HOMEPAGE_PROTOCOL.to_string(),
                                webview: wv,
                            });
                            active_id = id;
                            sync_toolbar(&toolbar, &tabs, active_id);
                        }
                    }
                    IpcCommand::SwitchTab { id } => {
                        if tabs.iter().any(|t| t.id == id) {
                            active_id = id;
                            for t in &tabs {
                                let _ = t.webview.set_visible(t.id == active_id);
                            }
                            sync_toolbar(&toolbar, &tabs, active_id);
                        }
                    }
                    IpcCommand::CloseTab { id } => {
                        if tabs.len() == 1 {
                            *control_flow = ControlFlow::Exit;
                            return;
                        }
                        if let Some(pos) = tabs.iter().position(|t| t.id == id) {
                            tabs.remove(pos);
                            if active_id == id {
                                let next_pos = pos.min(tabs.len() - 1);
                                active_id = tabs[next_pos].id;
                            }
                            for t in &tabs {
                                let _ = t.webview.set_visible(t.id == active_id);
                            }
                            sync_toolbar(&toolbar, &tabs, active_id);
                        }
                    }
                    IpcCommand::OpenSettings => {
                        if let Some(existing) =
                            tabs.iter().find(|t| t.url == SETTINGS_PROTOCOL).map(|t| t.id)
                        {
                            active_id = existing;
                            for t in &tabs {
                                let _ = t.webview.set_visible(t.id == active_id);
                            }
                            sync_toolbar(&toolbar, &tabs, active_id);
                        } else {
                            let logical = window
                                .inner_size()
                                .to_logical::<f64>(window.scale_factor());
                            let id = next_tab_id;
                            next_tab_id += 1;

                            if let Ok(wv) = create_tab_webview(
                                &window,
                                id,
                                SETTINGS_PROTOCOL,
                                content_bounds(logical.width, logical.height),
                                proxy.clone(),
                                Arc::clone(&themes),
                            ) {
                                for t in &tabs {
                                    let _ = t.webview.set_visible(false);
                                }
                                tabs.push(TabEntry {
                                    id,
                                    title: "Pengaturan Shortcut".to_string(),
                                    url: SETTINGS_PROTOCOL.to_string(),
                                    webview: wv,
                                });
                                active_id = id;
                                sync_toolbar(&toolbar, &tabs, active_id);
                            }
                        }
                    }
                    IpcCommand::GetShortcuts => {
                        if let (Ok(store), Some(tab)) =
                            (shortcuts.lock(), tabs.iter().find(|t| t.id == active_id))
                        {
                            push_shortcuts_to_tab(tab, &store);
                        }
                    }
                    IpcCommand::SaveShortcuts { bindings } => {
                        if let Ok(mut store) = shortcuts.lock() {
                            store.apply_map(&bindings);
                            let _ = store.save_to(&shortcut_path);
                        }
                    }
                    IpcCommand::ResetShortcuts => {
                        if let Ok(mut store) = shortcuts.lock() {
                            store.reset_defaults();
                            let _ = store.save_to(&shortcut_path);
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_shortcuts_to_tab(tab, &store);
                            }
                        }
                    }
                    IpcCommand::KeydownShortcut { combo } => {
                        let matched = shortcuts.lock().ok().and_then(|s| s.match_combo(&combo));
                        if let Some(action) = matched {
                            dispatch_action(action, &proxy);
                        }
                    }
                    IpcCommand::GetExtensions => {
                        if let (Ok(store), Some(tab)) =
                            (extensions.lock(), tabs.iter().find(|t| t.id == active_id))
                        {
                            push_extensions_to_tab(tab, &store, None);
                        }
                    }
                    IpcCommand::InstallExtension { path, source } => {
                        if let Ok(mut store) = extensions.lock() {
                            let msg = match store.install_unpacked(Path::new(&path), source) {
                                Ok(entry) => {
                                    let _ = store.save_to(&extension_path);
                                    format!(
                                        "Berhasil memasang \"{}\" ({} · MV{}).",
                                        entry.name,
                                        entry.source.label(),
                                        entry.manifest_version
                                    )
                                }
                                Err(err) => err,
                            };
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_extensions_to_tab(tab, &store, Some(&msg));
                            }
                        }
                    }
                    IpcCommand::ToggleExtension { id, enabled } => {
                        if let Ok(mut store) = extensions.lock() {
                            store.set_enabled(&id, enabled);
                            let _ = store.save_to(&extension_path);
                            let msg = if enabled {
                                "Ekstensi diaktifkan."
                            } else {
                                "Ekstensi dinonaktifkan."
                            };
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_extensions_to_tab(tab, &store, Some(msg));
                            }
                        }
                    }
                    IpcCommand::RemoveExtension { id } => {
                        if let Ok(mut store) = extensions.lock() {
                            store.remove(&id);
                            let _ = store.save_to(&extension_path);
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_extensions_to_tab(tab, &store, Some("Ekstensi dihapus."));
                            }
                        }
                    }
                    IpcCommand::GetTheme => {
                        if let (Ok(store), Some(tab)) =
                            (themes.lock(), tabs.iter().find(|t| t.id == active_id))
                        {
                            push_theme_to_tab(tab, &store, None);
                        }
                    }
                    IpcCommand::SetCustomHomepage { filename, html } => {
                        if let Ok(mut store) = themes.lock() {
                            let msg = match store.set_custom_html(&filename, &html) {
                                Ok(info) => format!(
                                    "Tema \"{}\" tersimpan & langsung aktif di Tab Baru!",
                                    info.filename.as_deref().unwrap_or("custom.html")
                                ),
                                Err(err) => err,
                            };
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_theme_to_tab(tab, &store, Some(&msg));
                            }
                        }
                    }
                    IpcCommand::ResetTheme => {
                        if let Ok(mut store) = themes.lock() {
                            let msg = match store.reset_to_default() {
                                Ok(_) => "Tema dikembalikan ke Metaphor Default.".to_string(),
                                Err(err) => err,
                            };
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_theme_to_tab(tab, &store, Some(&msg));
                            }
                        }
                    }
                    IpcCommand::GetSettings => {
                        if let (Ok(cfg), Some(tab)) =
                            (app_settings.lock(), tabs.iter().find(|t| t.id == active_id))
                        {
                            push_settings_to_tab(tab, &cfg, None);
                        }
                    }
                    IpcCommand::SaveSettings { mut settings } => {
                        settings.clamp_values();
                        if let Ok(mut cfg) = app_settings.lock() {
                            *cfg = settings.clone();
                            let _ = cfg.save_to(&settings_path);
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_settings_to_tab(
                                    tab,
                                    &cfg,
                                    Some("Pengaturan tersimpan & langsung aktif!"),
                                );
                            }
                        }
                    }
                    IpcCommand::ResetSettings => {
                        if let Ok(mut cfg) = app_settings.lock() {
                            *cfg = AppSettings::default();
                            let _ = cfg.save_to(&settings_path);
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_settings_to_tab(
                                    tab,
                                    &cfg,
                                    Some("Pengaturan dikembalikan ke bawaan."),
                                );
                            }
                        }
                    }
                    IpcCommand::CheckRemoteUpdate { url } => {
                        if let Ok(mut cfg) = app_settings.lock() {
                            cfg.remote_manifest_url = url;
                            cfg.clamp_values();
                            let msg = if cfg.is_valid_remote_url() {
                                let _ = cfg.save_to(&settings_path);
                                "URL manifest valid & tersimpan! Di build Windows, Aero akan mengambil pembaruan dari URL ini."
                            } else {
                                "Gunakan URL HTTPS (atau http://localhost) yang valid."
                            };
                            if let Some(tab) = tabs.iter().find(|t| t.id == active_id) {
                                push_settings_to_tab(tab, &cfg, Some(msg));
                            }
                        }
                    }
                },
            },
            _ => {}
        }
    });
}
