use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryItem {
    pub url: String,
    pub title: String,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Bookmark {
    pub id: u64,
    pub url: String,
    pub title: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DownloadItem {
    pub id: u64,
    pub url: String,
    pub filename: String,
    pub path: String,
    pub state: String,
    #[serde(default)]
    pub size: u64,
    pub ts: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Account {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub last_sync: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    #[serde(default = "default_engine")]
    pub search_engine: String,
    #[serde(default = "default_homepage")]
    pub homepage: String,
    #[serde(default = "default_true")]
    pub restore_session: bool,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_proxy_mode")]
    pub proxy_mode: String,
    #[serde(default = "default_proxy_server")]
    pub proxy_server: String,
    #[serde(default = "default_true")]
    pub show_bookmark_bar: bool,
    #[serde(default = "default_tab_layout")]
    pub tab_layout: String,
    #[serde(default = "default_true")]
    pub block_trackers: bool,
}

fn default_engine() -> String {
    "bing".into()
}
fn default_homepage() -> String {
    "edge://newtab".into()
}
fn default_true() -> bool {
    true
}
fn default_theme() -> String {
    "dark".into()
}
fn default_proxy_mode() -> String {
    "direct".into()
}
fn default_proxy_server() -> String {
    "127.0.0.1:7877".into()
}
fn default_tab_layout() -> String {
    "horizontal".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            search_engine: default_engine(),
            homepage: default_homepage(),
            restore_session: false,
            theme: default_theme(),
            proxy_mode: default_proxy_mode(),
            proxy_server: default_proxy_server(),
            show_bookmark_bar: true,
            tab_layout: default_tab_layout(),
            block_trackers: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Store {
    #[serde(default)]
    pub history: Vec<HistoryItem>,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub session: Vec<String>,
    #[serde(default)]
    pub next_bookmark_id: u64,
    #[serde(default)]
    pub downloads: Vec<DownloadItem>,
    #[serde(default)]
    pub next_download_id: u64,
    #[serde(default)]
    pub account: Account,
}

pub fn now_ts() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir());
    let dir = base.join("edge-rs");
    let _ = fs::create_dir_all(&dir);
    dir
}

impl Store {
    pub fn load() -> Self {
        let path = data_dir().join("state.json");
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = data_dir().join("state.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn add_history(&mut self, url: &str, title: &str) {
        if self.history.first().map(|h| h.url.as_str()) == Some(url) {
            return;
        }
        self.history.insert(
            0,
            HistoryItem {
                url: url.to_string(),
                title: if title.is_empty() {
                    title_for_url(url)
                } else {
                    title.to_string()
                },
                ts: now_ts(),
            },
        );
        self.history.truncate(500);
    }

    pub fn update_history_title(&mut self, url: &str, title: &str) {
        if title.is_empty() {
            return;
        }
        if let Some(item) = self.history.iter_mut().find(|h| h.url == url) {
            item.title = title.to_string();
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn toggle_bookmark(&mut self, url: &str, title: &str) -> bool {
        if let Some(pos) = self.bookmarks.iter().position(|b| b.url == url) {
            self.bookmarks.remove(pos);
            false
        } else {
            let id = if self.next_bookmark_id == 0 {
                1
            } else {
                self.next_bookmark_id
            };
            self.next_bookmark_id = id + 1;
            self.bookmarks.push(Bookmark {
                id,
                url: url.to_string(),
                title: if title.is_empty() {
                    title_for_url(url)
                } else {
                    title.to_string()
                },
            });
            true
        }
    }
}

fn file_name_of(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

impl Store {
    pub fn start_download(&mut self, url: &str, path: &str) {
        let filename = file_name_of(path);
        if let Some(existing) = self
            .downloads
            .iter_mut()
            .find(|d| d.url == url && d.path == path && d.state == "downloading")
        {
            existing.ts = now_ts();
            return;
        }
        let id = if self.next_download_id == 0 {
            1
        } else {
            self.next_download_id
        };
        self.next_download_id = id + 1;
        self.downloads.insert(
            0,
            DownloadItem {
                id,
                url: url.to_string(),
                filename,
                path: path.to_string(),
                state: "downloading".into(),
                size: 0,
                ts: now_ts(),
            },
        );
        self.downloads.truncate(80);
    }

    pub fn finish_download(&mut self, url: &str, path: Option<&str>, success: bool) {
        let idx = self
            .downloads
            .iter()
            .position(|d| d.url == url && d.state == "downloading")
            .or_else(|| self.downloads.iter().position(|d| d.url == url));
        if let Some(item) = idx.map(move |i| &mut self.downloads[i]) {
            if let Some(p) = path {
                if !p.is_empty() {
                    item.path = p.to_string();
                    item.filename = file_name_of(p);
                }
            }
            item.state = if success { "done".into() } else { "failed".into() };
            if success {
                if let Ok(meta) = std::fs::metadata(&item.path) {
                    item.size = meta.len();
                }
            }
        }
    }
}

pub fn title_for_url(url: &str) -> String {
    if url == "edge://newtab" {
        return "新建标签页".into();
    }
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .to_string()
}
