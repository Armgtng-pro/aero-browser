use url::Url;

pub const GOOGLE_SEARCH_BASE: &str = "https://www.google.com/search?q=";

/// Converts raw omnibox/address-bar input into either a direct URL or a Google Search URL.
pub fn resolve_input(raw: &str) -> String {
    let input = raw.trim();
    if input.is_empty() || input.eq_ignore_ascii_case("aero://home") || input.eq_ignore_ascii_case("home") {
        return "aero://home".to_string();
    }
    if input.eq_ignore_ascii_case("aero://settings") {
        return "aero://settings".to_string();
    }

    // Already has a supported scheme
    if input.starts_with("http://") || input.starts_with("https://") || input.starts_with("file://") {
        return input.to_string();
    }

    // Localhost or IPv4 with optional port/path (no spaces)
    if !input.contains(' ') && looks_like_url(input) {
        let scheme = if input.starts_with("localhost") || input.starts_with("127.0.0.1") {
            "http://"
        } else {
            "https://"
        };
        return format!("{scheme}{input}");
    }

    // Otherwise, treat as a Google Search query
    let mut url = Url::parse("https://www.google.com/search").expect("valid base url");
    url.query_pairs_mut().append_pair("q", input);
    url.to_string()
}

fn looks_like_url(input: &str) -> bool {
    let host_part = input.split('/').next().unwrap_or(input);
    let host = host_part.split(':').next().unwrap_or(host_part);

    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }

    // Simple IPv4 check
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok()) {
        return true;
    }

    // Domain-like check: contains a dot, no leading/trailing dot, TLD is >= 2 alpha chars
    if host.contains('.') && !host.starts_with('.') && !host.ends_with('.') {
        if let Some(tld) = parts.last() {
            return tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic());
        }
    }

    false
}

/// Extracts a short readable title from a URL when page title isn't loaded yet.
pub fn display_title_from_url(url_str: &str) -> String {
    if url_str == "aero://home" {
        return "New Tab".to_string();
    }
    if url_str == "aero://settings" {
        return "Pengaturan Shortcut".to_string();
    }
    if let Ok(parsed) = Url::parse(url_str) {
        if let Some(host) = parsed.host_str() {
            return host.trim_start_matches("www.").to_string();
        }
    }
    "Tab".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_home_input() {
        assert_eq!(resolve_input(""), "aero://home");
        assert_eq!(resolve_input("   "), "aero://home");
        assert_eq!(resolve_input("aero://home"), "aero://home");
    }

    #[test]
    fn test_full_urls() {
        assert_eq!(resolve_input("https://google.com"), "https://google.com");
        assert_eq!(resolve_input("http://example.org/test"), "http://example.org/test");
    }

    #[test]
    fn test_bare_domains_and_localhost() {
        assert_eq!(resolve_input("github.com"), "https://github.com");
        assert_eq!(resolve_input("youtube.com/watch?v=123"), "https://youtube.com/watch?v=123");
        assert_eq!(resolve_input("localhost:3000"), "http://localhost:3000");
        assert_eq!(resolve_input("127.0.0.1:8080/api"), "http://127.0.0.1:8080/api");
    }

    #[test]
    fn test_google_search_queries() {
        assert_eq!(
            resolve_input("rust webview2 browser"),
            "https://www.google.com/search?q=rust+webview2+browser"
        );
        assert_eq!(
            resolve_input("apa itu rust"),
            "https://www.google.com/search?q=apa+itu+rust"
        );
        assert_eq!(
            resolve_input("hello"),
            "https://www.google.com/search?q=hello"
        );
    }

    #[test]
    fn test_display_title() {
        assert_eq!(display_title_from_url("aero://home"), "New Tab");
        assert_eq!(display_title_from_url("https://www.google.com/search?q=rust"), "google.com");
        assert_eq!(display_title_from_url("https://github.com/tauri-apps/wry"), "github.com");
    }
}
