pub mod bookmarks;
pub mod extensions;
pub mod settings;
pub mod shortcuts;
pub mod theme;
pub mod url_utils;

pub const APP_NAME: &str = "Aero Browser";
pub const HOMEPAGE_PROTOCOL: &str = "aero://home";
pub const SETTINGS_PROTOCOL: &str = "aero://settings";
pub const HOMEPAGE_HTML: &str = include_str!("../assets/homepage.html");
pub const SETTINGS_HTML: &str = include_str!("../assets/settings.html");
pub const TOOLBAR_HTML: &str = include_str!("../assets/toolbar.html");
pub const TOOLBAR_HEIGHT: f64 = 78.0;
