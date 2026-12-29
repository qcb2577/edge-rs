pub const NEWTAB: &str = "edge://newtab";

pub fn is_internal(url: &str) -> bool {
    url == NEWTAB || url == "edge://" || url == "edge://newtab/"
}

pub fn normalize_input(input: &str, engine: &str) -> String {
    let t = input.trim();
    if t.is_empty() {
        return NEWTAB.to_string();
    }
    if is_internal(t) {
        return NEWTAB.to_string();
    }
    let lower = t.to_ascii_lowercase();
    for scheme in [
        "http://",
        "https://",
        "file://",
        "about:",
        "data:",
        "ftp://",
        "view-source:",
        "blob:",
    ] {
        if lower.starts_with(scheme) {
            return t.to_string();
        }
    }
    let is_local = lower.starts_with("localhost")
        || lower.starts_with("127.0.0.1")
        || lower.starts_with("[::1]");
    let looks_like_host = !t.contains(char::is_whitespace)
        && (t.contains('.') || is_local)
        && !t.starts_with('.')
        && !t.ends_with('.')
        && !t.contains("..");
    if looks_like_host {
        return format!("https://{}", t);
    }
    search_url(t, engine)
}

pub fn search_url(query: &str, engine: &str) -> String {
    let q = percent_encode(query);
    match engine {
        "baidu" => format!("https://www.baidu.com/s?wd={}", q),
        "google" => format!("https://www.google.com/search?q={}", q),
        "duckduckgo" => format!("https://duckduckgo.com/?q={}", q),
        "bilibili" => format!("https://search.bilibili.com/all?keyword={}", q),
        "github" => format!("https://github.com/search?q={}", q),
        _ => format!("https://www.bing.com/search?q={}", q),
    }
}

pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn host_of(url: &str) -> String {
    if url == NEWTAB {
        return String::new();
    }
    url.split("://")
        .nth(1)
        .unwrap_or("")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_becomes_https() {
        assert_eq!(normalize_input("example.com", "bing"), "https://example.com");
        assert_eq!(
            normalize_input("  github.com/rust-lang  ", "bing"),
            "https://github.com/rust-lang"
        );
    }

    #[test]
    fn keywords_become_search() {
        assert_eq!(
            normalize_input("rust 浏览器", "bing"),
            "https://www.bing.com/search?q=rust%20%E6%B5%8F%E8%A7%88%E5%99%A8"
        );
        assert!(normalize_input("hello", "baidu").starts_with("https://www.baidu.com/s?wd=hello"));
    }

    #[test]
    fn internal_and_scheme_passthrough() {
        assert_eq!(normalize_input("edge://newtab", "bing"), NEWTAB);
        assert_eq!(normalize_input("localhost:8080", "bing"), "https://localhost:8080");
        assert_eq!(normalize_input("http://a.b/c?x=1", "bing"), "http://a.b/c?x=1");
    }
}
