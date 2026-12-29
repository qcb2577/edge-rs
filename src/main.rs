#![windows_subsystem = "windows"]

mod account;
mod browser;
mod proxy;
mod servo_window;
mod shot;
mod store;

use browser::{host_of, is_internal, normalize_input, NEWTAB};
use serde_json::{json, Value};
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon, Window, WindowBuilder};
use wry::{
    NewWindowResponse, PageLoadEvent, ProxyConfig, ProxyEndpoint, Rect, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

const CHROME_H: f64 = 88.0;
const BAR_H: f64 = 34.0;
const RAIL_W: f64 = 244.0;
const CHROME_HTML: &str = include_str!("../ui/chrome.html");
const NEWTAB_HTML: &str = include_str!("../ui/newtab.html");
const OVERLAY_HTML: &str = include_str!("../ui/overlay.html");
const SHORTCUT_JS: &str = r#"
(function(){
  function send(name, extra){
    try {
      var msg = {cmd: 'shortcut', name: name};
      if (extra) { for (var k in extra) msg[k] = extra[k]; }
      window.ipc.postMessage(JSON.stringify(msg));
    } catch(e){}
  }
  window.__edgeFind = function(q, back){ try { window.find(q, false, !!back, true); } catch(e){} };
  window.__edgeToast = function(msg){
    try {
      var t = document.getElementById('__edge_toast');
      if (!t) {
        t = document.createElement('div');
        t.id = '__edge_toast';
        t.style.cssText = 'position:fixed;left:50%;bottom:26px;transform:translateX(-50%);z-index:2147483647;background:rgba(20,24,36,.92);color:#fff;padding:9px 16px;border-radius:12px;font:13px/1.4 system-ui,sans-serif;box-shadow:0 8px 24px rgba(0,0,0,.35);pointer-events:none;transition:opacity .3s;max-width:70vw;white-space:nowrap;overflow:hidden;text-overflow:ellipsis';
        document.documentElement.appendChild(t);
      }
      t.textContent = msg;
      t.style.opacity = '1';
      clearTimeout(window.__edgeToastT);
      window.__edgeToastT = setTimeout(function(){ t.style.opacity = '0'; }, 2400);
    } catch(e){}
  };
  window.__edgeShot = function(){
    try {
      window.ipc.postMessage(JSON.stringify({
        cmd: 'shot_info',
        sh: Math.max(document.documentElement.scrollHeight, document.body ? document.body.scrollHeight : 0),
        vh: window.innerHeight
      }));
    } catch(e){}
  };
  window.__edgeReader = function(){
    var old = document.getElementById('__edge_reader');
    if (old) { old.remove(); document.documentElement.style.overflow = ''; return 'off'; }
    var cands = document.querySelectorAll('article,main,[role=main],.article,.post,.entry-content,.markdown-body,#article,#content,.content');
    var best = null, bestLen = 0, i;
    for (i = 0; i < cands.length; i++) {
      var l = (cands[i].innerText || '').trim().length;
      if (l > bestLen) { bestLen = l; best = cands[i]; }
    }
    if (bestLen < 300) {
      var tot = 0, ps = document.querySelectorAll('p');
      for (i = 0; i < ps.length; i++) tot += (ps[i].innerText || '').length;
      if (tot < 300) { window.__edgeToast('当前页面不是文章，无法进入阅读模式'); return 'empty'; }
      best = document.body;
    }
    var tpl = best.cloneNode(true);
    var drop = tpl.querySelectorAll('script,style,noscript,iframe,nav,aside,form,button,input,footer,header,svg,object,embed,video,audio,canvas');
    for (i = 0; i < drop.length; i++) drop[i].remove();
    var wrap = document.createElement('div');
    wrap.id = '__edge_reader';
    wrap.style.cssText = 'position:fixed;inset:0;z-index:2147483646;background:#f6f3ec;color:#1c2026;overflow-y:auto';
    var bar = document.createElement('div');
    bar.style.cssText = 'position:sticky;top:0;z-index:2;display:flex;gap:8px;align-items:center;justify-content:flex-end;padding:10px 18px;background:rgba(246,243,236,.94);border-bottom:1px solid rgba(0,0,0,.08);font:13px/1 system-ui,"Microsoft YaHei",sans-serif';
    var tt = document.createElement('div');
    tt.textContent = document.title || '';
    tt.style.cssText = 'flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:#5a6270;font-size:13px';
    bar.appendChild(tt);
    var size = 19;
    function mkBtn(label, fn){
      var b = document.createElement('button');
      b.textContent = label;
      b.style.cssText = 'border:0;background:rgba(0,0,0,.06);color:#1c2026;border-radius:9px;padding:6px 11px;font:13px system-ui,sans-serif;cursor:pointer';
      b.onclick = fn;
      return b;
    }
    var art = document.createElement('div');
    art.style.cssText = 'max-width:760px;margin:0 auto;padding:28px 26px 140px;font:19px/1.85 Georgia,"Songti SC","Microsoft YaHei",serif;word-wrap:break-word';
    art.innerHTML = tpl.innerHTML;
    var imgs = art.querySelectorAll('img');
    for (i = 0; i < imgs.length; i++) { imgs[i].style.maxWidth = '100%'; imgs[i].style.height = 'auto'; }
    bar.appendChild(mkBtn('A-', function(){ size = Math.max(14, size - 1); art.style.fontSize = size + 'px'; }));
    bar.appendChild(mkBtn('A+', function(){ size = Math.min(30, size + 1); art.style.fontSize = size + 'px'; }));
    bar.appendChild(mkBtn('退出阅读', function(){ wrap.remove(); document.documentElement.style.overflow = ''; }));
    wrap.appendChild(bar);
    wrap.appendChild(art);
    document.documentElement.appendChild(wrap);
    return 'on';
  };
  window.__edgeTranslate = function(){
    if (window.__edgeTr) {
      for (var i = 0; i < window.__edgeTr.length; i++) window.__edgeTr[i].n.nodeValue = window.__edgeTr[i].orig;
      window.__edgeTr = null;
      window.__edgeToast('已还原原文');
      return 'restored';
    }
    var dl = ((document.documentElement.lang || '') + '').toLowerCase().slice(0, 2);
    if (!dl) dl = 'en';
    if (dl === 'zh') { window.__edgeToast('当前页面已经是中文，无需翻译'); return 'skip'; }
    var PAIR = dl + '|zh-CN';
    var SKIP = { SCRIPT: 1, STYLE: 1, NOSCRIPT: 1, CODE: 1, PRE: 1, TEXTAREA: 1, OPTION: 1, SVG: 1 };
    var walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
      acceptNode: function(n){
        if (!n.nodeValue || !n.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
        var p = n.parentElement;
        while (p && p !== document.body) { if (SKIP[p.tagName]) return NodeFilter.FILTER_REJECT; p = p.parentElement; }
        if (!n.parentElement) return NodeFilter.FILTER_REJECT;
        var cs = window.getComputedStyle(n.parentElement);
        if (cs && (cs.display === 'none' || cs.visibility === 'hidden')) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }
    });
    var nodes = [], n;
    while ((n = walker.nextNode())) nodes.push(n);
    if (!nodes.length) { window.__edgeToast('没有找到可翻译的文本'); return 'none'; }
    var chunks = [], cur = [], len = 0;
    for (var i = 0; i < nodes.length; i++) {
      var t = nodes[i].nodeValue.trim();
      if (len + t.length > 380 && cur.length) { chunks.push(cur); cur = []; len = 0; }
      cur.push(nodes[i]);
      len += t.length + 1;
    }
    if (cur.length) chunks.push(cur);
    window.__edgeTr = [];
    window.__edgeToast('翻译中 0/' + chunks.length);
    (async function(){
      var done = 0;
      for (var i = 0; i < chunks.length; i++) {
        var chunk = chunks[i];
        var text = chunk.map(function(nd){ return nd.nodeValue.trim(); }).join('\n');
        try {
          var res = await fetch('https://api.mymemory.translated.net/get?langpair=' + encodeURIComponent(PAIR) + '&q=' + encodeURIComponent(text));
          var j = await res.json();
          var tr = (j && j.responseData && j.responseData.translatedText) || '';
          var parts = tr.split('\n');
          if (parts.length === chunk.length) {
            for (var k = 0; k < chunk.length; k++) {
              var nd = chunk[k];
              var v = parts[k].trim();
              if (v) { window.__edgeTr.push({ n: nd, orig: nd.nodeValue }); nd.nodeValue = nd.nodeValue.replace(nd.nodeValue.trim(), v); }
            }
          } else if (tr) {
            var nd0 = chunk[0];
            window.__edgeTr.push({ n: nd0, orig: nd0.nodeValue });
            nd0.nodeValue = tr;
          }
        } catch (e) {}
        done++;
        window.__edgeToast('翻译中 ' + done + '/' + chunks.length);
        await new Promise(function(r){ setTimeout(r, 110); });
      }
      window.__edgeToast('翻译完成（' + chunks.length + ' 段），再点一次可还原');
    })();
    return 'started';
  };

  window.addEventListener('keydown', function(e){
    if (window.top !== window) return;
    var ctrl = e.ctrlKey || e.metaKey;
    var k = (e.key || '').toLowerCase();
    if (ctrl && e.key === 'Tab') { e.preventDefault(); send(e.shiftKey ? 'prev_tab' : 'next_tab'); return; }
    if (ctrl && k === 't') { e.preventDefault(); send(e.shiftKey ? 'reopen_tab' : 'new_tab'); return; }
    if (ctrl && k === 'w') { e.preventDefault(); send('close_active'); return; }
    if (ctrl && k === 'l') { e.preventDefault(); send('focus_address'); return; }
    if (ctrl && k === 'r') { e.preventDefault(); send('reload'); return; }
    if (ctrl && k === 'd') { e.preventDefault(); send('star'); return; }
    if (ctrl && k === 'f') { e.preventDefault(); send('find'); return; }
    if (ctrl && k === 'p') { e.preventDefault(); send('print'); return; }
    if (ctrl && (e.key === '+' || e.key === '=')) { e.preventDefault(); send('zoom_in'); return; }
    if (ctrl && e.key === '-') { e.preventDefault(); send('zoom_out'); return; }
    if (ctrl && e.key === '0') { e.preventDefault(); send('zoom_reset'); return; }
    if (ctrl && k >= '1' && k <= '9') { e.preventDefault(); send('tab_n', {n: parseInt(k, 10)}); return; }
    if (k === 'f5') { e.preventDefault(); send('reload'); return; }
    if (e.altKey && k === 'arrowleft') { e.preventDefault(); send('back'); return; }
    if (e.altKey && k === 'arrowright') { e.preventDefault(); send('forward'); return; }
  }, true);
  window.addEventListener('mousedown', function(e){
    if (window.top !== window) return;
    if (e.button === 0) send('close_overlay');
  }, true);
  window.addEventListener('keydown', function(e){
    if (window.top !== window) return;
    if (e.key === 'Escape') send('close_overlay');
  }, true);
  window.addEventListener('contextmenu', function(e){
    if (window.top !== window) return;
    var a = (e.target && e.target.closest) ? e.target.closest('a') : null;
    var t = e.target;
    var ed = !!(t && (t.isContentEditable || (t.tagName && /^(INPUT|TEXTAREA)$/.test(t.tagName))));
    try {
      window.ipc.postMessage(JSON.stringify({
        cmd: 'context_menu',
        x: Math.round(e.clientX),
        y: Math.round(e.clientY),
        link: a ? a.href : '',
        editable: ed
      }));
    } catch(err){}
    e.preventDefault();
  }, true);
})();
"#;

enum UserEvent {
    ChromeIpc { win: u32, msg: String },
    TabIpc { win: u32, tab_id: u32, msg: String },
    Navigated { win: u32, tab_id: u32, url: String },
    TitleChanged { win: u32, tab_id: u32, title: String },
    LoadState { win: u32, tab_id: u32, loading: bool },
    NewWindow { win: u32, url: String },
    DownloadStarted { win: u32, url: String, path: String },
    DownloadDone { win: u32, url: String, path: Option<String>, success: bool },
    DownloadProgress { win: u32, url: String, size: u64 },
    ServoWake,
    ServoOpen { url: String },
    NewWindowCommand,
}

impl UserEvent {
    fn wid(&self) -> u32 {
        match self {
            UserEvent::ChromeIpc { win, .. }
            | UserEvent::TabIpc { win, .. }
            | UserEvent::Navigated { win, .. }
            | UserEvent::TitleChanged { win, .. }
            | UserEvent::LoadState { win, .. }
            | UserEvent::NewWindow { win, .. }
            | UserEvent::DownloadStarted { win, .. }
            | UserEvent::DownloadDone { win, .. }
            | UserEvent::DownloadProgress { win, .. } => *win,
            UserEvent::ServoWake | UserEvent::ServoOpen { .. } | UserEvent::NewWindowCommand => 0,
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Expect {
    None,
    Back,
    Forward,
    Reload,
}

struct Tab {
    id: u32,
    webview: WebView,
    url: String,
    title: String,
    loading: bool,
    back: Vec<String>,
    forward: Vec<String>,
    expect: Expect,
    last_nav: Option<Instant>,
    private: bool,
    zoom: f64,
}

struct Overlay {
    kind: String,
    webview: WebView,
    ready: bool,
    pending: Option<Value>,
}

struct App {
    wid: u32,
    window: Window,
    chrome: WebView,
    proxy: EventLoopProxy<UserEvent>,
    tabs: Vec<Tab>,
    active: u32,
    next_id: u32,
    store: store::Store,
    panel: Option<String>,
    overlay: Option<Overlay>,
    closed: Vec<String>,
    notice: Option<String>,
    suggest_urls: Vec<String>,
    suggest_active: i64,
    internal_url: String,
    internal_prefix: String,
    chrome_ready: bool,
    focus_address: bool,
    should_exit: bool,
    proxy_port: u16,
    proxy_state: Arc<Mutex<proxy::ProxyState>>,
    store_mtime: Option<std::time::SystemTime>,
    ms_pending: Option<(String, u64)>,
    ms_code: Option<Value>,
}

impl App {
    fn new(
        wid: u32,
        window: Window,
        chrome: WebView,
        proxy: EventLoopProxy<UserEvent>,
        store: store::Store,
        local_proxy: proxy::LocalProxy,
    ) -> Self {
        let dir = store::data_dir().join("internal");
        let _ = fs::create_dir_all(&dir);
        let newtab_path = dir.join("newtab.html");
        let _ = fs::write(&newtab_path, NEWTAB_HTML);
        let internal_url = format!("file:///{}", newtab_path.to_string_lossy().replace('\\', "/"));
        let internal_prefix = format!(
            "file:///{}",
            dir.to_string_lossy().replace('\\', "/")
        );
        Self {
            wid,
            window,
            chrome,
            proxy,
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            store,
            panel: None,
            overlay: None,
            closed: Vec::new(),
            notice: None,
            suggest_urls: Vec::new(),
            suggest_active: 0,
            internal_url,
            internal_prefix,
            chrome_ready: false,
            focus_address: false,
            should_exit: false,
            proxy_port: local_proxy.port,
            proxy_state: local_proxy.state,
            store_mtime: None,
            ms_pending: None,
            ms_code: None,
        }
    }

    fn full_bounds(&self) -> Rect {
        let size = self.window.inner_size();
        let logical: LogicalSize<f64> = size.to_logical(self.window.scale_factor());
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(logical.width, logical.height).into(),
        }
    }

    fn chrome_top(&self) -> f64 {
        CHROME_H + if self.store.settings.show_bookmark_bar { BAR_H } else { 0.0 }
    }

    fn logical_size(&self) -> (f64, f64) {
        let size = self.window.inner_size();
        let logical: LogicalSize<f64> = size.to_logical(self.window.scale_factor());
        (logical.width, logical.height)
    }

    fn sidebar_w(&self) -> f64 {
        if self.store.settings.tab_layout == "vertical" {
            RAIL_W
        } else {
            0.0
        }
    }

    fn content_bounds(&self) -> Rect {
        let (w, h) = self.logical_size();
        let top = self.chrome_top();
        let left = self.sidebar_w();
        Rect {
            position: LogicalPosition::new(left, top).into(),
            size: LogicalSize::new((w - left).max(0.0), (h - top).max(0.0)).into(),
        }
    }

    fn load_in_tab(&self, pos: usize, url: &str) {
        if is_internal(url) {
            let _ = self.tabs[pos].webview.load_html(NEWTAB_HTML);
        } else {
            let target = self.resolve_url(url);
            let _ = self.tabs[pos].webview.load_url(&target);
        }
    }

    fn resolve_url(&self, url: &str) -> String {
        if is_internal(url) {
            self.internal_url.clone()
        } else {
            url.to_string()
        }
    }

    fn display_url(&self, url: &str) -> String {
        if url.starts_with(&self.internal_prefix) || url.starts_with("data:text/html") {
            NEWTAB.to_string()
        } else {
            url.to_string()
        }
    }

    fn active_pos(&self) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == self.active)
    }

    fn create_tab(&mut self, url: &str, activate: bool, private: bool) {
        if url.contains("127.0.0.1:19527") || url.contains("localhost:19527") {
            ensure_yinyun_wait();
        }
        let id = self.next_id;
        self.next_id += 1;

        let display = if is_internal(url) {
            NEWTAB.to_string()
        } else {
            url.to_string()
        };
        let load_url = self.resolve_url(&display);

        let wid = self.wid;
        let p_nav = self.proxy.clone();
        let p_title = self.proxy.clone();
        let p_ipc = self.proxy.clone();
        let p_new = self.proxy.clone();
        let p_load = self.proxy.clone();
        let p_dl_start = self.proxy.clone();
        let p_dl_done = self.proxy.clone();

        let mut builder = WebViewBuilder::new().with_initialization_script(SHORTCUT_JS);
        if let Some(ls) = linkswift_script() {
            builder = builder.with_initialization_script(ls);
        }
        builder = if display == NEWTAB {
            builder.with_html(NEWTAB_HTML)
        } else {
            builder.with_url(&load_url)
        };
        if private {
            builder = builder.with_incognito(true);
        }
        let built = with_debug_args(builder
            .with_browser_extensions_enabled(true)
            .with_extensions_path(extensions_root())
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint {
                host: "127.0.0.1".to_string(),
                port: self.proxy_port.to_string(),
            }))
            .with_bounds(self.content_bounds())
            .with_visible(false)
            .with_devtools(true)
            .with_navigation_handler(move |u| {
                if u.contains("127.0.0.1:19527") || u.contains("localhost:19527") {
                    ensure_yinyun_wait();
                }
                let _ = p_nav.send_event(UserEvent::Navigated { win: wid, tab_id: id, url: u });
                true
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p_title.send_event(UserEvent::TitleChanged { win: wid, tab_id: id, title: t });
            })
            .with_ipc_handler(move |req| {
                let _ = p_ipc.send_event(UserEvent::TabIpc {
                    win: wid,
                    tab_id: id,
                    msg: req.body().clone(),
                });
            })
            .with_new_window_req_handler(move |url, _features| {
                let _ = p_new.send_event(UserEvent::NewWindow { win: wid, url });
                NewWindowResponse::Deny
            })
            .with_on_page_load_handler(move |ev, _url| {
                let _ = p_load.send_event(UserEvent::LoadState {
                    win: wid,
                    tab_id: id,
                    loading: matches!(ev, PageLoadEvent::Started),
                });
            })
            .with_download_started_handler(move |url, path| {
                let _ = p_dl_start.send_event(UserEvent::DownloadStarted {
                    win: wid,
                    url,
                    path: path.to_string_lossy().to_string(),
                });
                true
            })
            .with_download_completed_handler(move |url, path, success| {
                let _ = p_dl_done.send_event(UserEvent::DownloadDone {
                    win: wid,
                    url,
                    path: path.map(|p| p.to_string_lossy().to_string()),
                    success,
                });
            })
            )
            .build_as_child(&self.window);

        match built {
            Ok(webview) => {
                let title = if display == NEWTAB {
                    "新建标签页".to_string()
                } else {
                    store::title_for_url(&display)
                };
                self.tabs.push(Tab {
                    id,
                    webview,
                    url: display,
                    title,
                    loading: true,
                    back: Vec::new(),
                    forward: Vec::new(),
                    expect: Expect::None,
                    last_nav: None,
                    private,
                    zoom: 1.0,
                });
                if activate {
                    self.activate(id);
                } else {
                    self.persist_session();
                }
            }
            Err(e) => {
                eprintln!("failed to create webview: {e}");
            }
        }
    }

    fn persist_session(&mut self) {
        if self.store.settings.restore_session {
            self.store.session = self
                .tabs
                .iter()
                .filter(|t| !t.private && !t.url.is_empty() && !t.url.starts_with("data:"))
                .map(|t| t.url.clone())
                .collect();
        } else {
            self.store.session.clear();
        }
        self.store.save();
    }

    fn switch_relative(&mut self, delta: i32) {
        if self.tabs.is_empty() {
            return;
        }
        let Some(pos) = self.active_pos() else { return };
        let len = self.tabs.len() as i32;
        let next = ((pos as i32 + delta) % len + len) % len;
        let id = self.tabs[next as usize].id;
        self.activate(id);
    }

    fn reopen_closed(&mut self) {
        if let Some(url) = self.closed.pop() {
            self.create_tab(&url, true, false);
        }
    }

    fn move_tab(&mut self, id: u32, to: usize) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let tab = self.tabs.remove(pos);
        let target = to.min(self.tabs.len());
        self.tabs.insert(target, tab);
        self.persist_session();
        self.push_state();
    }

    fn set_zoom(&mut self, zoom: f64) {
        let Some(pos) = self.active_pos() else { return };
        let z = zoom.clamp(0.5, 3.0);
        self.tabs[pos].zoom = z;
        let _ = self.tabs[pos].webview.zoom(z);
        self.push_state();
    }

    fn import_bookmarks(&mut self) {
        let mut added = 0usize;
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let base = std::path::PathBuf::from(local);
            candidates.push(base.join("Microsoft").join("Edge").join("User Data").join("Default").join("Bookmarks"));
            candidates.push(base.join("Microsoft").join("Edge").join("User Data").join("Profile 1").join("Bookmarks"));
            candidates.push(base.join("Google").join("Chrome").join("User Data").join("Default").join("Bookmarks"));
        }
        for path in candidates {
            let Ok(txt) = fs::read_to_string(&path) else { continue };
            let Ok(v) = serde_json::from_str::<Value>(&txt) else { continue };
            if let Some(roots) = v.get("roots") {
                for key in ["bookmark_bar", "other", "synced"] {
                    if let Some(node) = roots.get(key) {
                        self.collect_bookmarks(node, &mut added);
                    }
                }
            }
        }
        self.store.save();
        self.notice = Some(if added > 0 {
            format!("已从 Edge/Chrome 导入 {} 个书签", added)
        } else {
            "没有找到可导入的新书签".to_string()
        });
        self.push_state();
    }

    fn collect_bookmarks(&mut self, node: &Value, added: &mut usize) {
        let ty = node.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if ty == "url" {
            let url = node.get("url").and_then(|u| u.as_str()).unwrap_or("");
            let name = node.get("name").and_then(|n| n.as_str()).unwrap_or("");
            if !url.is_empty() && !self.store.is_bookmarked(url) {
                self.store.toggle_bookmark(url, name);
                *added += 1;
            }
        } else if ty == "folder" {
            if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                for child in children {
                    self.collect_bookmarks(child, added);
                }
            }
        }
    }

    fn effective_theme(&self) -> String {
        let theme = self.store.settings.theme.as_str();
        if theme == "dark" || theme == "light" {
            return theme.to_string();
        }
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .output();
        if let Ok(o) = out {
            let txt = String::from_utf8_lossy(&o.stdout);
            if txt.contains("0x1") {
                return "light".to_string();
            }
        }
        "dark".to_string()
    }

    fn activate(&mut self, id: u32) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }
        self.active = id;
        self.panel = None;
        self.overlay = None;
        let bounds = self.content_bounds();
        for t in &self.tabs {
            let _ = t.webview.set_visible(t.id == id);
            if t.id == id {
                let _ = t.webview.set_bounds(bounds);
            }
        }
        if let Some(pos) = self.active_pos() {
            let _ = self.tabs[pos].webview.focus();
        }
        self.push_state();
    }

    fn navigate_tab(&mut self, id: u32, url: &str) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        if url.contains("127.0.0.1:19527") || url.contains("localhost:19527") {
            ensure_yinyun_wait();
        }
        self.tabs[pos].expect = Expect::None;
        self.tabs[pos].loading = true;
        self.load_in_tab(pos, url);
        self.push_state();
    }

    fn navigate_active(&mut self, url: &str) {
        let id = self.active;
        self.navigate_tab(id, url);
        if let Some(pos) = self.active_pos() {
            let _ = self.tabs[pos].webview.focus();
        }
    }

    fn go_back(&mut self) {
        let Some(pos) = self.active_pos() else { return };
        let Some(prev) = self.tabs[pos].back.pop() else {
            return;
        };
        let current = self.tabs[pos].url.clone();
        self.tabs[pos].forward.push(current);
        self.tabs[pos].expect = Expect::Back;
        self.tabs[pos].loading = true;
        self.load_in_tab(pos, &prev);
        self.push_state();
    }

    fn go_forward(&mut self) {
        let Some(pos) = self.active_pos() else { return };
        let Some(next) = self.tabs[pos].forward.pop() else {
            return;
        };
        let current = self.tabs[pos].url.clone();
        self.tabs[pos].back.push(current);
        self.tabs[pos].expect = Expect::Forward;
        self.tabs[pos].loading = true;
        self.load_in_tab(pos, &next);
        self.push_state();
    }

    fn reload(&mut self) {
        let Some(pos) = self.active_pos() else { return };
        let current = self.tabs[pos].url.clone();
        self.tabs[pos].expect = Expect::Reload;
        self.tabs[pos].loading = true;
        self.load_in_tab(pos, &current);
        self.push_state();
    }

    fn close_tab(&mut self, id: u32) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let was_active = self.tabs[pos].id == self.active;
        let tab = self.tabs.remove(pos);
        if !tab.private && tab.url != NEWTAB && !tab.url.is_empty() {
            self.closed.push(tab.url.clone());
            if self.closed.len() > 20 {
                self.closed.remove(0);
            }
        }
        drop(tab.webview);
        if self.tabs.is_empty() {
            self.create_tab(NEWTAB, true, false);
            return;
        }
        if was_active {
            let next = self.tabs[pos.min(self.tabs.len() - 1)].id;
            self.activate(next);
        } else {
            self.persist_session();
            self.push_state();
        }
    }

    fn on_navigated(&mut self, tab_id: u32, raw_url: String) {
        let display = self.display_url(&raw_url);
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let now = Instant::now();
        let prev_url = self.tabs[pos].url.clone();
        let is_redirect = self.tabs[pos]
            .last_nav
            .map(|t| now.duration_since(t) < Duration::from_millis(900))
            .unwrap_or(false);
        self.tabs[pos].last_nav = Some(now);

        match self.tabs[pos].expect {
            Expect::Back | Expect::Forward | Expect::Reload => {
                self.tabs[pos].expect = Expect::None;
            }
            Expect::None => {
                if is_redirect {
                    if let Some(last) = self.tabs[pos].back.last_mut() {
                        if *last == prev_url {
                            *last = display.clone();
                        }
                    }
                } else if display != prev_url {
                    self.tabs[pos].back.push(prev_url.clone());
                    self.tabs[pos].forward.clear();
                }
            }
        }

        let new_host = host_of(&display);
        let old_host = host_of(&prev_url);
        if display == NEWTAB {
            self.tabs[pos].title = "新建标签页".into();
        } else if is_redirect || old_host != new_host || self.tabs[pos].title.is_empty() {
            self.tabs[pos].title = store::title_for_url(&display);
        }
        self.tabs[pos].url = display.clone();

        let private = self.tabs[pos].private;
        if display != NEWTAB && !private {
            if is_redirect
                && self.store.history.first().map(|h| h.url.as_str())
                    == Some(prev_url.as_str())
            {
                if let Some(first) = self.store.history.first_mut() {
                    first.url = display.clone();
                    first.title = store::title_for_url(&display);
                }
            } else {
                self.store.add_history(&display, &self.tabs[pos].title.clone());
            }
            self.store.save();
        }
        self.persist_session();
        self.push_state();
    }

    fn on_title(&mut self, tab_id: u32, title: String) {
        if title.trim().is_empty() {
            return;
        }
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        self.tabs[pos].title = title.clone();
        let url = self.tabs[pos].url.clone();
        if url != NEWTAB && !self.tabs[pos].private {
            self.store.update_history_title(&url, &title);
        }
        self.push_state();
    }

    fn on_load(&mut self, tab_id: u32, loading: bool) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        self.tabs[pos].loading = loading;
        self.push_state();
    }

    fn set_panel(&mut self, panel: Option<String>) {
        self.panel = panel;
        let Some(pos) = self.active_pos() else {
            self.push_state();
            return;
        };
        let flyout = matches!(self.panel.as_deref(), Some("downloads"));
        let show = self.panel.is_none() || flyout;
        for t in &self.tabs {
            let _ = t.webview.set_visible(show && t.id == self.active);
        }
        if show {
            let _ = self.tabs[pos].webview.focus();
        }
        self.push_state();
    }

    fn on_download_started(&mut self, url: String, path: String) {
        self.store.start_download(&url, &path);
        self.store.save();
        self.push_state();
        let proxy = self.proxy.clone();
        let wid = self.wid;
        std::thread::spawn(move || {
            let mut last: u64 = 0;
            let mut idle = 0;
            let mut now_elapsed = Duration::from_millis(600);
            for _ in 0..4000 {
                let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                if size != last {
                    last = size;
                    idle = 0;
                    if now_elapsed >= Duration::from_millis(600) {
                        now_elapsed = Duration::ZERO;
                        let _ = proxy.send_event(UserEvent::DownloadProgress {
                            win: wid,
                            url: url.clone(),
                            size,
                        });
                    }
                } else {
                    idle += 1;
                    if idle > 40 {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(300));
                now_elapsed += Duration::from_millis(300);
            }
        });
    }

    fn on_download_progress(&mut self, url: String, size: u64) {
        let mut changed = false;
        for d in self.store.downloads.iter_mut() {
            if d.url == url && d.state == "downloading" && d.size != size {
                d.size = size;
                changed = true;
            }
        }
        if changed {
            self.push_state();
        }
    }

    fn on_download_done(&mut self, url: String, path: Option<String>, success: bool) {
        self.store
            .finish_download(&url, path.as_deref(), success);
        self.store.save();
        self.push_state();
    }

    fn refresh_store(&mut self) {
        let path = store::data_dir().join("state.json");
        let Ok(meta) = fs::metadata(&path) else { return };
        let Ok(m) = meta.modified() else { return };
        if self.store_mtime.map(|t| m > t).unwrap_or(false) {
            if let Ok(txt) = fs::read_to_string(&path) {
                if let Ok(loaded) = serde_json::from_str::<store::Store>(&txt) {
                    self.store = loaded;
                }
            }
        }
        self.store_mtime = Some(m);
    }

    fn toggle_bookmark(&mut self) {
        let Some(pos) = self.active_pos() else { return };
        let url = self.tabs[pos].url.clone();
        let title = self.tabs[pos].title.clone();
        if url == NEWTAB {
            return;
        }
        self.store.toggle_bookmark(&url, &title);
        self.store.save();
        self.push_state();
    }

    fn handle_chrome_ipc(&mut self, msg: String) {
        let Ok(v) = serde_json::from_str::<Value>(&msg) else {
            return;
        };
        self.refresh_store();
        let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
        match cmd {
            "ready" => {
                self.chrome_ready = true;
                self.push_state();
            }
            "navigate" => {
                let text = v.get("text").and_then(|t| t.as_str()).unwrap_or("");
                let engine = self.store.settings.search_engine.clone();
                let url = normalize_input(text, &engine);
                self.navigate_active(&url);
            }
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "reload" => self.reload(),
            "stop" => {
                if let Some(pos) = self.active_pos() {
                    let _ = self.tabs[pos]
                        .webview
                        .evaluate_script("window.stop(); undefined;");
                    self.tabs[pos].loading = false;
                }
                self.push_state();
            }
            "home" => {
                let home = self.store.settings.homepage.clone();
                self.navigate_active(&home);
            }
            "print" => self.print_active(),
            "save_pdf" => self.save_pdf_active(),
            "shortcut" => self.handle_shortcut(&v),
            "new_tab" => {
                self.create_tab(NEWTAB, true, false);
                self.focus_address = true;
                self.push_state();
            }
            "new_private" => {
                self.create_tab(NEWTAB, true, true);
                self.focus_address = true;
                self.push_state();
            }
            "switch" => {
                if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                    self.activate(id as u32);
                }
            }
            "close" => {
                if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                    self.close_tab(id as u32);
                }
            }
            "star" => self.toggle_bookmark(),
            "panel" => {
                let name = v
                    .get("name")
                    .and_then(|n| n.as_str())
                    .map(|s| s.to_string());
                self.close_overlay();
                self.set_panel(name);
            }
            "menu_toggle" => self.toggle_menu(),
            "new_window" => {
                self.close_overlay();
                let _ = self.proxy.send_event(UserEvent::NewWindowCommand);
            }
            "servo_open" => {
                self.close_overlay();
                let url = match self.active_pos() {
                    Some(pos) => self.tabs[pos].url.clone(),
                    None => NEWTAB.to_string(),
                };
                let _ = self.proxy.send_event(UserEvent::ServoOpen { url });
            }
            "overlay_ready" => {
                if let Some(ov) = &mut self.overlay {
                    ov.ready = true;
                    if let Some(data) = ov.pending.take() {
                        let js = format!("window.__overlay && window.__overlay({});", data);
                        let _ = ov.webview.evaluate_script(&js);
                    }
                }
            }
            "overlay_close" => {
                if !matches!(self.overlay.as_ref().map(|o| o.kind.as_str()), Some("suggest")) {
                    let was_dl = matches!(self.overlay.as_ref().map(|o| o.kind.as_str()), Some("dlfly"));
                    self.close_overlay();
                    if was_dl || self.panel.as_deref() == Some("downloads") {
                        self.panel = None;
                        self.push_state();
                    }
                }
            }
            "overlay_action" => {
                let action = v.get("action").and_then(|a| a.as_str()).unwrap_or("").to_string();
                let payload = v.get("payload").cloned().unwrap_or(Value::Null);
                self.handle_overlay_action(&action, &payload);
            }
            "suggest_query" => {
                let text = v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                self.show_suggest(&text);
            }
            "suggest_active" => {
                let idx = v.get("index").and_then(|i| i.as_i64()).unwrap_or(0);
                let count = self.suggest_urls.len() as i64;
                if count > 0 {
                    let active = ((idx % count) + count) % count;
                    self.push_overlay_active(active);
                    self.suggest_active = active;
                }
            }
            "suggest_commit" => {
                let idx = v.get("index").and_then(|i| i.as_i64()).unwrap_or(-1);
                let text = v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                let count = self.suggest_urls.len() as i64;
                let picked = if count > 0 && idx >= 0 {
                    let active = (((idx % count) + count) % count) as usize;
                    self.suggest_urls.get(active).cloned()
                } else {
                    None
                };
                self.close_overlay();
                self.suggest_urls.clear();
                if let Some(url) = picked {
                    self.navigate_active(&url);
                    return;
                }
                let engine = self.store.settings.search_engine.clone();
                let url = normalize_input(&text, &engine);
                self.navigate_active(&url);
            }
            "suggest_pick" => {
                let idx = v.get("index").and_then(|i| i.as_i64()).unwrap_or(-1);
                if idx >= 0 {
                    if let Some(url) = self.suggest_urls_get(idx as usize) {
                        self.close_overlay();
                        self.suggest_urls.clear();
                        self.navigate_active(&url);
                    }
                }
            }
            "suggest_hide" => {
                if matches!(self.overlay.as_ref().map(|o| o.kind.as_str()), Some("suggest")) {
                    self.close_overlay();
                }
            }
            "tab_menu" => {
                let id = v.get("id").and_then(|i| i.as_u64()).unwrap_or(0) as u32;
                let x = v.get("x").and_then(|i| i.as_f64()).unwrap_or(0.0);
                let y = v.get("y").and_then(|i| i.as_f64()).unwrap_or(0.0);
                self.open_tab_menu(id, x, y);
            }
            "find_query" | "find_next" => {
                let q = v.get("text").and_then(|t| t.as_str()).unwrap_or("").to_string();
                let back = v.get("back").and_then(|b| b.as_bool()).unwrap_or(false);
                if let Some(pos) = self.active_pos() {
                    let js = format!(
                        "window.__edgeFind && window.__edgeFind({}, {});",
                        serde_json::to_string(&q).unwrap_or_else(|_| "\"\"".into()),
                        back
                    );
                    let _ = self.tabs[pos].webview.evaluate_script(&js);
                }
            }
            "import_bookmarks" => self.import_bookmarks(),
            "move_tab" => {
                let id = v.get("id").and_then(|i| i.as_u64()).unwrap_or(0) as u32;
                let to = v.get("to").and_then(|i| i.as_u64()).unwrap_or(0) as usize;
                self.move_tab(id, to);
            }
            "extensions_pick" => {
                if let Some(src) = pick_folder() {
                    let src_path = std::path::PathBuf::from(&src);
                    if src_path.join("manifest.json").is_file() {
                        let root = extensions_root();
                        let base = src_path
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "extension".to_string());
                        let mut target = root.join(&base);
                        let mut n = 2;
                        while target.exists() {
                            target = root.join(format!("{}-{}", base, n));
                            n += 1;
                        }
                        if let Err(e) = copy_dir_all(&src_path, &target) {
                            eprintln!("failed to install extension: {e}");
                        }
                    }
                    self.push_state();
                }
            }
            "extensions_open_dir" => {
                let dir = extensions_root();
                let path = dir.to_string_lossy().to_string();
                let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
            }
            "extensions_remove" => {
                if let Some(folder) = v.get("folder").and_then(|f| f.as_str()) {
                    for root in [extensions_root(), extensions_disabled_root()] {
                        let target = root.join(folder);
                        if target.is_dir() {
                            let _ = fs::remove_dir_all(&target);
                        }
                    }
                    self.push_state();
                }
            }
            "extensions_disable" => {
                if let Some(folder) = v.get("folder").and_then(|f| f.as_str()) {
                    let src = extensions_root().join(folder);
                    let dst = extensions_disabled_root().join(folder);
                    if src.is_dir() && !dst.exists() {
                        let _ = fs::rename(&src, &dst);
                    }
                    self.push_state();
                }
            }
            "extensions_enable" => {
                if let Some(folder) = v.get("folder").and_then(|f| f.as_str()) {
                    let src = extensions_disabled_root().join(folder);
                    let dst = extensions_root().join(folder);
                    if src.is_dir() && !dst.exists() {
                        let _ = fs::rename(&src, &dst);
                    }
                    self.push_state();
                }
            }
            "open_downloads_folder" => {
                let dir = self
                    .store
                    .downloads
                    .iter()
                    .rev()
                    .find_map(|d| {
                        std::path::Path::new(&d.path)
                            .parent()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| {
                        format!(
                            r"{}\Downloads",
                            std::env::var("USERPROFILE").unwrap_or_default()
                        )
                    });
                self.open_path(&dir, false);
            }
            "open_download_path" => {
                if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                    if let Some(d) = self.store.downloads.iter().find(|d| d.id == id) {
                        let path = d.path.clone();
                        self.open_path(&path, false);
                    }
                }
            }
            "reveal_download" => {
                if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                    if let Some(d) = self.store.downloads.iter().find(|d| d.id == id) {
                        let path = d.path.clone();
                        self.open_path(&path, true);
                    }
                }
            }
            "remove_download" => {
                if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                    self.store.downloads.retain(|d| d.id != id);
                    self.store.save();
                    self.push_state();
                }
            }
            "clear_downloads" => {
                self.store.downloads.clear();
                self.store.save();
                self.push_state();
            }
            "open" => {
                let url = v.get("url").and_then(|u| u.as_str()).unwrap_or("");
                let current = v.get("current").and_then(|c| c.as_bool()).unwrap_or(true);
                if url.is_empty() {
                    return;
                }
                if current {
                    self.set_panel(None);
                    self.navigate_active(url);
                } else {
                    self.panel = None;
                    self.create_tab(url, true, false);
                }
            }
            "remove_history" => {
                if let Some(url) = v.get("url").and_then(|u| u.as_str()) {
                    self.store.history.retain(|h| h.url != url);
                    self.store.save();
                    self.push_state();
                }
            }
            "clear_history" => {
                self.store.history.clear();
                self.store.save();
                self.push_state();
            }
            "remove_bookmark" => {
                if let Some(id) = v.get("id").and_then(|i| i.as_u64()) {
                    self.store.bookmarks.retain(|b| b.id != id);
                    self.store.save();
                    self.push_state();
                }
            }
            "ms_login_start" => {
                match account::device_code_start() {
                    Some(v) => {
                        let dc = v.get("device_code").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let code = v.get("user_code").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let uri = v
                            .get("verification_uri")
                            .and_then(|x| x.as_str())
                            .unwrap_or("https://microsoft.com/devicelogin")
                            .to_string();
                        let expires = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(900);
                        let interval = v.get("interval").and_then(|x| x.as_u64()).unwrap_or(5);
                        self.ms_pending = Some((dc, store::now_ts() + expires));
                        self.ms_code = Some(json!({"code": code, "uri": uri, "interval": interval}));
                        self.notice = Some(format!("在 {} 输入代码 {}", uri, code));
                        self.create_tab(&uri, true, false);
                    }
                    None => {
                        self.notice = Some("无法连接 Microsoft 登录服务".to_string());
                    }
                }
                self.push_state();
            }
            "ms_login_poll" => {
                if let Some((dc, exp)) = self.ms_pending.clone() {
                    if store::now_ts() > exp {
                        self.ms_pending = None;
                        self.ms_code = None;
                        self.notice = Some("登录代码已过期，请重新登录".to_string());
                        self.push_state();
                    } else if let Some(v) = account::poll_token(&dc) {
                        if let Some(at) = v.get("access_token").and_then(|x| x.as_str()) {
                            let rt = v.get("refresh_token").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let exp_in = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
                            let mut acc = store::Account {
                                access_token: at.to_string(),
                                refresh_token: rt,
                                expires_at: store::now_ts() + exp_in,
                                ..Default::default()
                            };
                            if let Some(p) = account::profile(at) {
                                acc.name = p.get("displayName").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                acc.email = p
                                    .get("mail")
                                    .and_then(|x| x.as_str())
                                    .or_else(|| p.get("userPrincipalName").and_then(|x| x.as_str()))
                                    .unwrap_or("")
                                    .to_string();
                            }
                            self.store.account = acc;
                            self.store.save();
                            self.ms_pending = None;
                            self.ms_code = None;
                            self.notice = Some(format!(
                                "已登录 Microsoft 账户：{}",
                                self.store.account.name
                            ));
                            self.push_state();
                            self.sync_with_account();
                        }
                    }
                }
            }
            "ms_logout" => {
                self.store.account = store::Account::default();
                self.store.save();
                self.notice = Some("已退出 Microsoft 账户".to_string());
                self.push_state();
            }
            "ms_sync" => {
                self.sync_with_account();
            }
            "export_history" => {
                self.export_history();
            }
            "export_bookmarks" => {
                self.export_bookmarks();
            }
            "set_setting" => {
                let key = v.get("key").and_then(|k| k.as_str()).unwrap_or("");
                let val = v.get("value").cloned().unwrap_or(Value::Null);
                match key {
                    "search_engine" => {
                        if let Some(s) = val.as_str() {
                            self.store.settings.search_engine = s.to_string();
                        }
                    }
                    "homepage" => {
                        if let Some(s) = val.as_str() {
                            self.store.settings.homepage = s.trim().to_string();
                        }
                    }
                    "restore_session" => {
                        self.store.settings.restore_session = val.as_bool().unwrap_or(true);
                    }
                    "theme" => {
                        if let Some(s) = val.as_str() {
                            self.store.settings.theme = s.to_string();
                        }
                    }
                    "proxy_mode" => {
                        if let Some(s) = val.as_str() {
                            self.store.settings.proxy_mode = s.to_string();
                        }
                    }
                    "proxy_server" => {
                        if let Some(s) = val.as_str() {
                            self.store.settings.proxy_server = s.trim().to_string();
                        }
                    }
                    "show_bookmark_bar" => {
                        self.store.settings.show_bookmark_bar = val.as_bool().unwrap_or(true);
                    }
                    "tab_layout" => {
                        if let Some(s) = val.as_str() {
                            self.store.settings.tab_layout = s.to_string();
                        }
                    }
                    "block_trackers" => {
                        self.store.settings.block_trackers = val.as_bool().unwrap_or(true);
                        if let Ok(mut st) = self.proxy_state.lock() {
                            st.block = self.store.settings.block_trackers;
                        }
                    }
                    _ => {}
                }
                self.store.save();
                if let Ok(mut st) = self.proxy_state.lock() {
                    st.mode = self.store.settings.proxy_mode.clone();
                    st.upstream = self.store.settings.proxy_server.clone();
                }
                if key == "show_bookmark_bar" || key == "tab_layout" {
                    self.relayout();
                }
                self.push_state();
            }
            "drag" => {
                let _ = self.window.drag_window();
            }
            "minimize" => self.window.set_minimized(true),
            "maximize" => {
                let max = self.window.is_maximized();
                self.window.set_maximized(!max);
            }
            "window_close" => {
                self.shutdown();
                self.should_exit = true;
            }
            "devtools" => {
                if let Some(pos) = self.active_pos() {
                    self.tabs[pos].webview.open_devtools();
                }
            }
            _ => {}
        }
    }

    fn handle_tab_ipc(&mut self, tab_id: u32, msg: String) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let Ok(v) = serde_json::from_str::<Value>(&msg) else {
            return;
        };
        self.refresh_store();
        let cmd = v.get("cmd").and_then(|c| c.as_str()).unwrap_or("");
        if cmd == "shortcut" {
            if tab_id == self.active {
                self.handle_shortcut(&v);
            }
            return;
        }
        if cmd == "shot_info" {
            let sh = v.get("sh").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let vh = v.get("vh").and_then(|x| x.as_f64()).unwrap_or(0.0);
            self.do_screenshot(tab_id, sh, vh);
            return;
        }
        if cmd == "context_menu" {
            let x = v.get("x").and_then(|i| i.as_f64()).unwrap_or(0.0);
            let y = v.get("y").and_then(|i| i.as_f64()).unwrap_or(0.0);
            let link = v.get("link").and_then(|l| l.as_str()).unwrap_or("").to_string();
            let editable = v.get("editable").and_then(|e| e.as_bool()).unwrap_or(false);
            self.open_page_menu(x, y, &link, editable);
            return;
        }
        if self.tabs[pos].url != NEWTAB {
            return;
        }
        if cmd == "navigate" {
            let text = v.get("url").and_then(|u| u.as_str()).unwrap_or("");
            let engine = self.store.settings.search_engine.clone();
            let url = normalize_input(text, &engine);
            self.navigate_tab(tab_id, &url);
        }
    }

    fn handle_shortcut(&mut self, v: &Value) {
        let name = v.get("name").and_then(|n| n.as_str()).unwrap_or("");
        match name {
            "close_overlay" => {
                self.close_overlay();
            }
            "print" => {
                self.print_active();
            }
            "save_pdf" => {
                self.save_pdf_active();
            }
            "new_tab" => {
                self.create_tab(NEWTAB, true, false);
                self.focus_address = true;
                self.push_state();
            }
            "close_active" => {
                let id = self.active;
                self.close_tab(id);
            }
            "reload" => self.reload(),
            "star" => self.toggle_bookmark(),
            "back" => self.go_back(),
            "forward" => self.go_forward(),
            "focus_address" => {
                self.focus_address = true;
                self.push_state();
            }
            "next_tab" => self.switch_relative(1),
            "prev_tab" => self.switch_relative(-1),
            "tab_n" => {
                let n = v.get("n").and_then(|n| n.as_u64()).unwrap_or(0) as usize;
                if n >= 1 && n <= self.tabs.len() {
                    let id = self.tabs[n - 1].id;
                    self.activate(id);
                } else if n == 9 && !self.tabs.is_empty() {
                    let id = self.tabs[self.tabs.len() - 1].id;
                    self.activate(id);
                }
            }
            "reopen_tab" => self.reopen_closed(),
            "find" => self.open_find(),
            "zoom_in" => {
                if let Some(pos) = self.active_pos() {
                    let z = self.tabs[pos].zoom + 0.1;
                    self.set_zoom(z);
                }
            }
            "zoom_out" => {
                if let Some(pos) = self.active_pos() {
                    let z = self.tabs[pos].zoom - 0.1;
                    self.set_zoom(z);
                }
            }
            "zoom_reset" => self.set_zoom(1.0),
            _ => {}
        }
    }

    fn overlay_rect(&self, x: f64, y: f64, w: f64, h: f64) -> Rect {
        let (sw, sh) = self.logical_size();
        let w = w.min(sw.max(160.0));
        let h = h.min(sh.max(80.0));
        let x = x.clamp(0.0, (sw - w).max(0.0));
        let y = y.clamp(0.0, (sh - h).max(0.0));
        Rect {
            position: LogicalPosition::new(x, y).into(),
            size: LogicalSize::new(w, h).into(),
        }
    }

    fn show_overlay(&mut self, kind: &str, x: f64, y: f64, w: f64, h: f64, data: Value) {
        let bounds = self.overlay_rect(x, y, w, h);
        if let Some(ov) = &mut self.overlay {
            if ov.kind == kind {
                let _ = ov.webview.set_bounds(bounds);
                if ov.ready {
                    let js = format!("window.__overlay && window.__overlay({});", data);
                    let _ = ov.webview.evaluate_script(&js);
                } else {
                    ov.pending = Some(data);
                }
                return;
            }
        }
        self.overlay = None;
        let theme = self.effective_theme();
        let html = OVERLAY_HTML.replace("__THEME__", &theme);
        let proxy = self.proxy.clone();
        let wid = self.wid;
        let port = self.proxy_port.to_string();
        let built = with_debug_args(WebViewBuilder::new()
            .with_html(html)
            .with_browser_extensions_enabled(true)
            .with_extensions_path(extensions_root())
            .with_proxy_config(ProxyConfig::Http(ProxyEndpoint {
                host: "127.0.0.1".to_string(),
                port,
            }))
            .with_bounds(bounds)
            .with_transparent(true)
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(UserEvent::ChromeIpc {
                    win: wid,
                    msg: req.body().clone(),
                });
            }))
            .build_as_child(&self.window);
        match built {
            Ok(webview) => {
                let _ = webview.set_bounds(bounds);
                self.overlay = Some(Overlay {
                    kind: kind.to_string(),
                    webview,
                    ready: false,
                    pending: Some(data),
                });
            }
            Err(e) => eprintln!("failed to open overlay: {e}"),
        }
    }

    fn close_overlay(&mut self) {
        self.overlay = None;
    }

    fn push_overlay_active(&mut self, active: i64) {
        if let Some(ov) = &self.overlay {
            if ov.ready && ov.kind == "suggest" {
                let _ = ov
                    .webview
                    .evaluate_script(&format!("window.__overlayActive && window.__overlayActive({});", active));
            }
        }
    }

    fn toggle_menu(&mut self) {
        if matches!(self.overlay.as_ref().map(|o| o.kind.as_str()), Some("menu")) {
            self.close_overlay();
            return;
        }
        if self.panel.is_some() {
            self.set_panel(None);
        }
        let (w, _) = self.logical_size();
        let items = json!([
            {"label": "历史记录", "action": "panel", "payload": "history", "icon": "history"},
            {"label": "收藏夹", "action": "panel", "payload": "bookmarks", "icon": "bookmarks"},
            {"label": "扩展", "action": "panel", "payload": "extensions", "icon": "extensions"},
            {"label": "下载", "action": "panel", "payload": "downloads", "icon": "downloads"},
            {"label": "设置", "action": "panel", "payload": "settings", "icon": "settings"},
            {"sep": true},
            {"label": "新建窗口", "action": "new_window", "icon": "window"},
            {"label": "新建无痕标签页", "action": "new_private", "icon": "private"},
            {"label": "在 Servo 引擎中打开", "action": "servo_open", "icon": "globe"},
            {"sep": true},
            {"label": "阅读模式", "action": "reader", "icon": "reader"},
            {"label": "翻译此页", "action": "translate", "icon": "translate"},
            {"label": "整页截图", "action": "screenshot", "icon": "shot"},
            {"label": "打印…", "action": "print", "icon": "page"},
            {"label": "另存为 PDF…", "action": "save_pdf", "icon": "page"},
            {"sep": true},
            {"label": "切换深浅色", "action": "theme", "icon": "theme"},
            {"label": "开发者工具", "action": "devtools", "icon": "devtools"}
        ]);
        let rows: f64 = items
            .as_array()
            .map(|a| a.iter().map(|it| if it.get("sep").is_some() { 11.0 } else { 29.0 }).sum())
            .unwrap_or(0.0);
        let data = json!({"type": "list", "active": -1, "items": items});
        self.show_overlay("menu", (w - 268.0).max(0.0), 84.0, 268.0, rows + 28.0, data);
    }

    fn handle_overlay_action(&mut self, action: &str, payload: &Value) {
        match action {
            "panel" => {
                self.close_overlay();
                if let Some(name) = payload.as_str() {
                    self.set_panel(Some(name.to_string()));
                }
            }
            "new_private" => {
                self.close_overlay();
                self.create_tab(NEWTAB, true, true);
                self.focus_address = true;
                self.push_state();
            }
            "new_window" => {
                self.close_overlay();
                let _ = self.proxy.send_event(UserEvent::NewWindowCommand);
            }
            "theme" => {
                self.close_overlay();
                let cur = self.store.settings.theme.clone();
                self.store.settings.theme = if cur == "dark" { "light".into() } else { "dark".into() };
                self.store.save();
                self.push_state();
            }
            "devtools" => {
                self.close_overlay();
                if let Some(pos) = self.active_pos() {
                    self.tabs[pos].webview.open_devtools();
                }
            }
            "reader" => {
                self.close_overlay();
                if let Some(pos) = self.active_pos() {
                    let _ = self
                        .tabs[pos]
                        .webview
                        .evaluate_script("window.__edgeReader && window.__edgeReader();");
                }
            }
            "translate" => {
                self.close_overlay();
                if let Some(pos) = self.active_pos() {
                    let _ = self
                        .tabs[pos]
                        .webview
                        .evaluate_script("window.__edgeTranslate && window.__edgeTranslate();");
                }
            }
            "print" => {
                self.close_overlay();
                if self.panel.is_some() {
                    self.set_panel(None);
                }
                self.print_active();
            }
            "save_pdf" => {
                self.close_overlay();
                if self.panel.is_some() {
                    self.set_panel(None);
                }
                self.save_pdf_active();
            }
            "screenshot" => {
                self.close_overlay();
                if self.panel.is_some() {
                    self.set_panel(None);
                }
                if let Some(pos) = self.active_pos() {
                    let _ = self
                        .tabs[pos]
                        .webview
                        .evaluate_script("window.__edgeShot && window.__edgeShot();");
                }
            }
            "suggest" => {
                if let Some(idx) = payload.as_u64() {
                    if let Some(url) = self.suggest_urls_get(idx as usize) {
                        self.close_overlay();
                        self.suggest_urls.clear();
                        self.navigate_active(&url);
                    }
                }
            }
            "suggest_hover" => {
                if let Some(idx) = payload.as_i64() {
                    self.suggest_active = idx;
                    self.push_overlay_active(idx);
                }
            }
            "tab_close" => {
                self.close_overlay();
                if let Some(id) = payload.as_u64() {
                    self.close_tab(id as u32);
                }
            }
            "tab_close_others" => {
                self.close_overlay();
                if let Some(id) = payload.as_u64() {
                    let keep = id as u32;
                    let ids: Vec<u32> = self.tabs.iter().filter(|t| t.id != keep).map(|t| t.id).collect();
                    for i in ids {
                        self.close_tab(i);
                    }
                }
            }
            "tab_close_right" => {
                self.close_overlay();
                if let Some(id) = payload.as_u64() {
                    if let Some(pos) = self.tabs.iter().position(|t| t.id == id as u32) {
                        let ids: Vec<u32> = self.tabs[pos + 1..].iter().map(|t| t.id).collect();
                        for i in ids {
                            self.close_tab(i);
                        }
                    }
                }
            }
            "tab_copy_url" => {
                self.close_overlay();
                if let Some(id) = payload.as_u64() {
                    if let Some(t) = self.tabs.iter().find(|t| t.id == id as u32) {
                        let url = t.url.clone();
                        copy_text(&url);
                    }
                }
            }
            "back" => {
                self.close_overlay();
                self.go_back();
            }
            "forward" => {
                self.close_overlay();
                self.go_forward();
            }
            "reload" => {
                self.close_overlay();
                self.reload();
            }
            "copy" => {
                self.close_overlay();
                if let Some(pos) = self.active_pos() {
                    let _ = self.tabs[pos]
                        .webview
                        .evaluate_script("try{document.execCommand('copy')}catch(e){}");
                }
            }
            "paste" => {
                self.close_overlay();
                if let Some(pos) = self.active_pos() {
                    let _ = self.tabs[pos]
                        .webview
                        .evaluate_script("try{document.execCommand('paste')}catch(e){}");
                }
            }
            "select_all" => {
                self.close_overlay();
                if let Some(pos) = self.active_pos() {
                    let _ = self.tabs[pos]
                        .webview
                        .evaluate_script("try{document.execCommand('selectAll')}catch(e){}");
                }
            }
            "open_link_new" => {
                self.close_overlay();
                if let Some(link) = payload.as_str() {
                    self.create_tab(link, true, false);
                }
            }
            "dl_open" => {
                let id = payload.as_u64();
                self.close_overlay();
                if let Some(id) = id {
                    if let Some(d) = self.store.downloads.iter().find(|d| d.id == id) {
                        let p = d.path.clone();
                        self.open_path(&p, false);
                    }
                }
            }
            "dl_reveal" => {
                let id = payload.as_u64();
                self.close_overlay();
                if let Some(id) = id {
                    if let Some(d) = self.store.downloads.iter().find(|d| d.id == id) {
                        let p = d.path.clone();
                        self.open_path(&p, true);
                    }
                }
            }
            "dl_remove" => {
                if let Some(id) = payload.as_u64() {
                    self.store.downloads.retain(|d| d.id != id);
                    self.store.save();
                    self.push_state();
                }
            }
            "dl_folder" => {
                self.close_overlay();
                self.panel = None;
                let dir = self
                    .store
                    .downloads
                    .iter()
                    .rev()
                    .find_map(|d| {
                        std::path::Path::new(&d.path)
                            .parent()
                            .map(|p| p.to_string_lossy().to_string())
                    })
                    .filter(|p| !p.is_empty())
                    .unwrap_or_else(|| {
                        format!(
                            r"{}\Downloads",
                            std::env::var("USERPROFILE").unwrap_or_default()
                        )
                    });
                self.open_path(&dir, false);
            }
            "dl_clear" => {
                self.store.downloads.clear();
                self.store.save();
                self.push_state();
            }
            "copy_link" => {
                self.close_overlay();
                if let Some(link) = payload.as_str() {
                    copy_text(link);
                }
            }
            _ => self.close_overlay(),
        }
    }

    fn open_tab_menu(&mut self, id: u32, x: f64, y: f64) {
        let items = json!([
            {"label": "关闭标签页", "action": "tab_close", "payload": id},
            {"label": "关闭其他标签页", "action": "tab_close_others", "payload": id},
            {"label": "关闭右侧标签页", "action": "tab_close_right", "payload": id},
            {"label": "复制标签页链接", "action": "tab_copy_url", "payload": id}
        ]);
        self.show_overlay(
            "tabmenu",
            x,
            y,
            210.0,
            4.0 * 29.0 + 28.0,
            json!({"type": "list", "active": -1, "items": items}),
        );
    }

    fn account_token(&mut self) -> Option<String> {
        let a = self.store.account.clone();
        if a.access_token.is_empty() && a.refresh_token.is_empty() {
            return None;
        }
        if store::now_ts() + 60 < a.expires_at && !a.access_token.is_empty() {
            return Some(a.access_token);
        }
        if !a.refresh_token.is_empty() {
            if let Some(v) = account::refresh(&a.refresh_token) {
                if let Some(at) = v.get("access_token").and_then(|x| x.as_str()) {
                    self.store.account.access_token = at.to_string();
                    if let Some(rt) = v.get("refresh_token").and_then(|x| x.as_str()) {
                        self.store.account.refresh_token = rt.to_string();
                    }
                    let exp = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600);
                    self.store.account.expires_at = store::now_ts() + exp;
                    self.store.save();
                    return Some(self.store.account.access_token.clone());
                }
            }
        }
        if a.access_token.is_empty() {
            None
        } else {
            Some(a.access_token)
        }
    }

    fn sync_with_account(&mut self) {
        let Some(tok) = self.account_token() else {
            self.notice = Some("请先登录 Microsoft 账户".to_string());
            self.push_state();
            return;
        };
        let name = "edge-rs-sync.json";
        let remote: Option<Value> = account::get_sync_file(&tok, name)
            .and_then(|t| serde_json::from_str::<Value>(&t).ok());

        let mut added_bm = 0usize;
        if let Some(r) = &remote {
            if let Some(arr) = r.get("bookmarks").and_then(|b| b.as_array()) {
                for b in arr {
                    let url = b.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    if url.is_empty() || self.store.is_bookmarked(url) {
                        continue;
                    }
                    let title = b.get("title").and_then(|t| t.as_str()).unwrap_or(url).to_string();
                    self.store.toggle_bookmark(url, &title);
                    added_bm += 1;
                }
            }
        }
        let mut added_hist = 0usize;
        if let Some(r) = &remote {
            if let Some(arr) = r.get("history").and_then(|b| b.as_array()) {
                for h in arr {
                    let url = h.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    let ts = h.get("ts").and_then(|t| t.as_u64()).unwrap_or(0);
                    if url.is_empty() || ts == 0 {
                        continue;
                    }
                    if self.store.history.iter().any(|x| x.url == url && x.ts == ts) {
                        continue;
                    }
                    let title = h.get("title").and_then(|t| t.as_str()).unwrap_or(url).to_string();
                    self.store.history.push(store::HistoryItem { url: url.to_string(), title, ts });
                    added_hist += 1;
                }
            }
        }
        self.store.history.sort_by(|a, b| b.ts.cmp(&a.ts));
        self.store.history.truncate(500);
        if added_bm > 0 || added_hist > 0 {
            self.store.save();
        }

        let payload = json!({
            "version": 1,
            "updated": store::now_ts(),
            "bookmarks": self.store.bookmarks.iter().map(|b| json!({"url": b.url, "title": b.title})).collect::<Vec<_>>(),
            "history": self.store.history.iter().map(|h| json!({"url": h.url, "title": h.title, "ts": h.ts})).collect::<Vec<_>>(),
        });
        if account::put_sync_file(&tok, name, &payload.to_string()) {
            self.store.account.last_sync = store::now_ts();
            self.store.save();
            self.notice = Some(format!(
                "同步完成：收藏 {} 个（新增 {}），历史 {} 条（新增 {}）",
                self.store.bookmarks.len(),
                added_bm,
                self.store.history.len(),
                added_hist
            ));
        } else {
            self.notice = Some("同步失败：无法写入 OneDrive".to_string());
        }
        self.push_state();
    }

    fn export_bookmarks(&mut self) {
        let mut out = String::from(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Edge Rust 收藏夹</title>\n<h1>收藏夹</h1>\n<dl>\n",
        );
        for b in &self.store.bookmarks {
            out.push_str(&format!(
                "<dt><a href=\"{}\">{}</a></dt>\n",
                html_escape(&b.url),
                html_escape(&b.title)
            ));
        }
        out.push_str("</dl>\n");
        let path = desktop_dir().join(format!("EdgeRust-收藏夹-{}.html", now_secs()));
        self.notice = Some(match fs::write(&path, out) {
            Ok(_) => format!("已导出收藏夹：{}", path.display()),
            Err(e) => format!("导出失败：{e}"),
        });
        self.push_state();
    }

    fn export_history(&mut self) {
        let mut out = String::from(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Edge Rust 历史记录</title>\n<h1>历史记录</h1>\n<dl>\n",
        );
        for h in &self.store.history {
            let d = h.ts;
            out.push_str(&format!(
                "<dt><a href=\"{}\">{}</a> <small>{}</small></dt>\n",
                html_escape(&h.url),
                html_escape(&h.title),
                d
            ));
        }
        out.push_str("</dl>\n");
        let path = desktop_dir().join(format!("EdgeRust-历史记录-{}.html", now_secs()));
        self.notice = Some(match fs::write(&path, out) {
            Ok(_) => format!("已导出历史记录：{}", path.display()),
            Err(e) => format!("导出失败：{e}"),
        });
        self.push_state();
    }

    fn print_active(&mut self) {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM, ICoreWebView2_16,
        };
        use windows_core::Interface;
        let Some(pos) = self.active_pos() else { return };
        let wv = self.tabs[pos].webview.webview();
        match wv.cast::<ICoreWebView2_16>() {
            Ok(w16) => {
                if let Err(e) = unsafe { w16.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_SYSTEM) } {
                    self.notice = Some(format!("打印失败：{e}"));
                    self.push_state();
                }
            }
            Err(_) => {
                self.notice = Some("当前 WebView2 版本不支持打印接口".to_string());
                self.push_state();
            }
        }
    }

    fn save_pdf_active(&mut self) {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_7;
        use webview2_com::PrintToPdfCompletedHandler;
        use windows_core::{Interface, PCWSTR};
        let Some(pos) = self.active_pos() else { return };
        let title = self.tabs[pos].title.clone();
        let suggested = format!("{}.pdf", sanitize_filename(&title));
        let Some(path) = pick_save_file(&suggested, "PDF 文件 (*.pdf)|*.pdf") else { return };
        let wv = self.tabs[pos].webview.webview();
        let Ok(w7) = wv.cast::<ICoreWebView2_7>() else {
            self.notice = Some("当前 WebView2 版本不支持导出 PDF".to_string());
            self.push_state();
            return;
        };
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let handler = PrintToPdfCompletedHandler::create(Box::new(move |res, ok| {
            if let Err(e) = res {
                eprintln!("print to pdf failed: {e}");
            } else if !ok {
                eprintln!("print to pdf returned not ok");
            }
            Ok(())
        }));
        let hr = unsafe { w7.PrintToPdf(PCWSTR(wide.as_ptr()), None, &handler) };
        self.notice = Some(match hr {
            Ok(_) => format!("已导出 PDF：{path}"),
            Err(e) => format!("导出 PDF 失败：{e}"),
        });
        self.push_state();
    }

    fn open_page_menu(&mut self, x: f64, y: f64, link: &str, editable: bool) {
        let top = self.chrome_top();
        let mut items: Vec<Value> = Vec::new();
        if !link.is_empty() {
            items.push(json!({"label": "在新标签页中打开链接", "action": "open_link_new", "payload": link}));
            items.push(json!({"label": "复制链接地址", "action": "copy_link", "payload": link}));
            items.push(json!({"sep": true}));
        }
        items.push(json!({"label": "后退", "action": "back"}));
        items.push(json!({"label": "前进", "action": "forward"}));
        items.push(json!({"label": "刷新", "action": "reload"}));
        items.push(json!({"sep": true}));
        if editable {
            items.push(json!({"label": "粘贴", "action": "paste"}));
        }
        items.push(json!({"label": "复制", "action": "copy"}));
        items.push(json!({"label": "全选", "action": "select_all"}));
        items.push(json!({"sep": true}));
        items.push(json!({"label": "阅读模式", "action": "reader"}));
        items.push(json!({"label": "翻译此页", "action": "translate"}));
        items.push(json!({"label": "整页截图", "action": "screenshot"}));
        items.push(json!({"label": "打印…", "action": "print"}));
        items.push(json!({"label": "开发者工具", "action": "devtools"}));
        let h: f64 = items
            .iter()
            .map(|it| if it.get("sep").is_some() { 11.0 } else { 29.0 })
            .sum::<f64>()
            + 28.0;
        self.show_overlay(
            "ctx",
            x,
            top + y,
            226.0,
            h,
            json!({"type": "list", "active": -1, "items": items}),
        );
    }

    fn open_find(&mut self) {
        let (w, _) = self.logical_size();
        let top = self.chrome_top();
        self.show_overlay(
            "find",
            (w - 392.0).max(0.0),
            top + 12.0,
            392.0,
            66.0,
            json!({"type": "find"}),
        );
    }

    fn suggest_urls_get(&self, idx: usize) -> Option<String> {
        self.suggest_urls.get(idx).cloned()
    }

    fn show_suggest(&mut self, text: &str) {
        let q = text.trim().to_string();
        if q.is_empty() {
            if matches!(self.overlay.as_ref().map(|o| o.kind.as_str()), Some("suggest")) {
                self.close_overlay();
            }
            self.suggest_urls.clear();
            return;
        }
        let ql = q.to_lowercase();
        let engine = self.store.settings.search_engine.clone();
        let first_url = normalize_input(&q, &engine);
        let first_label = if q.contains('.') && !q.contains(char::is_whitespace) {
            format!("打开 {}", first_url)
        } else {
            format!("搜索 “{}”", q)
        };
        let mut items: Vec<Value> = vec![json!({"label": first_label, "hint": "", "url": first_url, "kind": "action"})];
        let mut urls: Vec<String> = vec![first_url];
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        if let Some(u) = urls.first() {
            seen.insert(u.clone());
        }

        for h in self.store.history.iter() {
            if items.len() >= 9 {
                break;
            }
            if h.url.to_lowercase().contains(&ql) || h.title.to_lowercase().contains(&ql) {
                if seen.insert(h.url.clone()) {
                    items.push(json!({"label": h.title, "hint": h.url, "url": h.url, "kind": "history"}));
                    urls.push(h.url.clone());
                }
            }
        }
        for b in self.store.bookmarks.iter().rev() {
            if items.len() >= 9 {
                break;
            }
            if b.url.to_lowercase().contains(&ql) || b.title.to_lowercase().contains(&ql) {
                if seen.insert(b.url.clone()) {
                    items.push(json!({"label": b.title, "hint": b.url, "url": b.url, "kind": "bookmark"}));
                    urls.push(b.url.clone());
                }
            }
        }

        self.suggest_urls = urls;
        self.suggest_active = 0;
        let (w, _) = self.logical_size();
        let h = (items.len() as f64) * 36.0 + 24.0;
        let width = (w - 148.0 - 70.0).clamp(320.0, 820.0);
        self.show_overlay(
            "suggest",
            146.0,
            88.0,
            width,
            h,
            json!({"type": "list", "active": 0, "items": items}),
        );
    }

    fn do_screenshot(&mut self, tab_id: u32, scroll_h: f64, vh: f64) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let hwnd = self.tabs[pos].webview.hwnd().0 as isize;
        let vh = vh.max(80.0);
        let scroll_h = scroll_h.max(vh);
        let steps = ((scroll_h / vh).ceil() as usize).clamp(1, 60);
        let Some((cw, ch, _)) = shot::capture(hwnd) else {
            self.notice = Some("截图失败：无法抓取页面画面".to_string());
            self.push_state();
            return;
        };
        let scale = (ch as f64 / vh).max(0.1);
        let total_h = ((scroll_h * scale).round() as usize).clamp(ch as usize, steps * ch as usize);
        let mut full = vec![0u8; (cw as usize) * total_h * 4];
        for i in 0..steps {
            let y_css = ((i as f64) * vh).min((scroll_h - vh).max(0.0));
            let _ = self.tabs[pos]
                .webview
                .evaluate_script(&format!("window.scrollTo(0, {});", y_css));
            std::thread::sleep(Duration::from_millis(260));
            let Some((w, h, buf)) = shot::capture(hwnd) else {
                continue;
            };
            let off = ((y_css * scale).round() as usize).min(total_h.saturating_sub(1));
            let rows = (h as usize).min(total_h.saturating_sub(off));
            let src_row = (w as usize) * 4;
            let dst_row = (cw as usize) * 4;
            for r in 0..rows {
                let s0 = r * src_row;
                let d0 = (off + r) * dst_row;
                let n = dst_row.min(src_row);
                if d0 + n <= full.len() && s0 + n <= buf.len() {
                    full[d0..d0 + n].copy_from_slice(&buf[s0..s0 + n]);
                }
            }
        }
        let _ = self.tabs[pos].webview.evaluate_script("window.scrollTo(0, 0);");
        let dir = screenshot_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let bmp_path = dir.join(format!("shot-{}.bmp", stamp));
        let png_path = dir.join(format!("shot-{}.png", stamp));
        let saved = shot::write_bmp(&bmp_path, cw, total_h as i32, &full)
            .and_then(|_| bmp_to_png(&bmp_path, &png_path).then_some(()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "convert")))
            .is_ok();
        let _ = fs::remove_file(&bmp_path);
        self.notice = Some(if saved {
            format!("整页截图已保存：{}", png_path.to_string_lossy())
        } else {
            "截图失败".to_string()
        });
        self.push_state();
    }

    fn open_path(&self, path: &str, select: bool) {
        if path.is_empty() {
            return;
        }
        let mut cmd = std::process::Command::new("explorer.exe");
        if select {
            cmd.arg(format!("/select,{}", path));
        } else {
            cmd.arg(path);
        }
        let _ = cmd.spawn();
    }

    fn state_json(&self) -> Value {
        let active = self.active_pos().map(|p| &self.tabs[p]);
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id,
                    "title": t.title,
                    "url": t.url,
                    "host": host_of(&t.url),
                    "favicon": if t.url == NEWTAB {
                        String::new()
                    } else {
                        format!("https://{}/favicon.ico", host_of(&t.url))
                    },
                    "loading": t.loading,
                    "private": t.private,
                    "active": t.id == self.active,
                })
            })
            .collect();

        let panel = self.panel.clone();
        let history: Vec<Value> = if panel.as_deref() == Some("history") {
            self.store
                .history
                .iter()
                .map(|h| json!({"url": h.url, "title": h.title, "ts": h.ts, "host": host_of(&h.url)}))
                .collect()
        } else {
            Vec::new()
        };
        let downloads: Vec<Value> = self
            .store
            .downloads
            .iter()
            .map(|d| {
                json!({
                    "id": d.id,
                    "url": d.url,
                    "filename": d.filename,
                    "path": d.path,
                    "state": d.state,
                    "size": d.size,
                    "ts": d.ts
                })
            })
            .collect();
        let bookmarks: Vec<Value> = self
            .store
            .bookmarks
            .iter()
            .rev()
            .map(|b| json!({"id": b.id, "url": b.url, "title": b.title, "host": host_of(&b.url)}))
            .collect();

        json!({
            "tabs": tabs,
            "active": self.active,
            "url": active.map(|t| t.url.clone()).unwrap_or_default(),
            "title": active.map(|t| t.title.clone()).unwrap_or_default(),
            "canBack": active.map(|t| !t.back.is_empty()).unwrap_or(false),
            "canForward": active.map(|t| !t.forward.is_empty()).unwrap_or(false),
            "loading": active.map(|t| t.loading).unwrap_or(false),
            "bookmarked": active.map(|t| self.store.is_bookmarked(&t.url)).unwrap_or(false),
            "zoom": active.map(|t| t.zoom).unwrap_or(1.0),
            "closedCount": self.closed.len(),
            "panel": panel,
            "history": history,
            "bookmarks": bookmarks,
            "downloads": downloads,
            "settings": self.store.settings,
            "extensions": if panel.as_deref() == Some("extensions") {
                let mut list = list_extensions(&extensions_root(), true);
                list.extend(list_extensions(&extensions_disabled_root(), false));
                list
            } else {
                Vec::new()
            },
            "extensionsDir": extensions_root().to_string_lossy().to_string(),
            "proxyPort": self.proxy_port,
            "account": {
                "loggedIn": !self.store.account.access_token.is_empty(),
                "name": self.store.account.name,
                "email": self.store.account.email,
                "lastSync": self.store.account.last_sync,
            },
            "msCode": self.ms_code,
            "blockedCount": self.proxy_state.lock().map(|s| s.blocked).unwrap_or(0),
            "focusAddress": self.focus_address,
        })
    }

    fn push_state(&mut self) {
        let focus_addr = self.focus_address;
        self.focus_address = false;
        if !self.chrome_ready {
            return;
        }
        let mut state = self.state_json();
        if let Some(n) = self.notice.take() {
            state["notice"] = json!(n);
        }
        let script = format!("window.__edge && window.__edge({});", state);
        let _ = self.chrome.evaluate_script(&script);
        if focus_addr {
            let _ = self.chrome.focus();
            let _ = self
                .chrome
                .evaluate_script("window.__edgeFocusAddress && window.__edgeFocusAddress();");
        }
        self.sync_downloads_flyout();
    }

    fn sync_downloads_flyout(&mut self) {
        if self.panel.as_deref() == Some("downloads") {
            let (w, _) = self.logical_size();
            let items: Vec<Value> = self
                .store
                .downloads
                .iter()
                .rev()
                .map(|d| {
                    json!({
                        "id": d.id,
                        "name": d.filename,
                        "state": d.state,
                        "size": d.size,
                        "path": d.path,
                    })
                })
                .collect();
            let count = items.len();
            let h = 96.0 + count as f64 * 66.0;
            self.show_overlay(
                "dlfly",
                (w - 444.0).max(0.0),
                self.chrome_top() + 4.0,
                430.0,
                h.max(150.0),
                json!({"type": "downloads", "items": items}),
            );
        } else if matches!(self.overlay.as_ref().map(|o| o.kind.as_str()), Some("dlfly")) {
            self.close_overlay();
        }
    }

    fn relayout(&mut self) {
        let _ = self.chrome.set_bounds(self.full_bounds());
        let bounds = self.content_bounds();
        for t in &self.tabs {
            let _ = t.webview.set_bounds(bounds);
        }
        self.overlay = None;
    }

    fn shutdown(&mut self) {
        self.persist_session();
    }
}


fn with_debug_args<'a>(b: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
    let port = match std::env::var("EDGE_REMOTE_DEBUG") {
        Ok(v) if !v.is_empty() => v.chars().filter(|c| c.is_ascii_digit()).collect::<String>(),
        _ => return b,
    };
    let port = if port.is_empty() { "9222".to_string() } else { port };
    b.with_additional_browser_args(format!(
        "--remote-debugging-port={} --remote-allow-origins=*",
        port
    ))
}

fn copy_text(text: &str) {
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "Set-Clipboard -Value $env:EDGE_COPY_TEXT"])
        .env("EDGE_COPY_TEXT", text)
        .spawn();
}

const LINKSWIFT_PRELUDE: &str = include_str!("../ui/linkswift_prelude.js");

fn linkswift_script() -> Option<String> {
    use std::sync::OnceLock;
    static CACHE: OnceLock<Option<String>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let us = fs::read_to_string(
                addons_root().join(r"LinkSwift\（改）网盘直链下载助手.user.js"),
            )
            .ok()?;
            let vendor = |n: &str| {
                fs::read_to_string(format!(r"E:\edge-addons\LinkSwift\vendor\{}", n))
                    .unwrap_or_default()
            };
            let mut patterns: Vec<String> = Vec::new();
            for line in us.lines() {
                if let Some(rest) = line.trim().strip_prefix("// @match") {
                    let p = rest.trim();
                    if !p.is_empty() && !patterns.iter().any(|x| x == p) {
                        patterns.push(p.to_string());
                    }
                }
            }
            if patterns.is_empty() {
                return None;
            }
            let pat_json = serde_json::to_string(&patterns).ok()?;
            let css_light = serde_json::to_string(&vendor("SwalLigt.css")).ok()?;
            let css_dark = serde_json::to_string(&vendor("SwalDark.css")).ok()?;
            let mut vendor_js = String::new();
            vendor_js.push_str(&vendor("jquery.min.js"));
            vendor_js.push_str("\n;");
            vendor_js.push_str(&vendor("sweetalert2.min.js"));
            vendor_js.push_str("\n;");
            vendor_js.push_str(&vendor("md5.min.js"));
            Some(
                LINKSWIFT_PRELUDE
                    .replace("__PATTERNS__", &pat_json)
                    .replace("__CSS_DARK__", &css_dark)
                    .replace("__CSS_LIGHT__", &css_light)
                    .replace("__VENDOR_JS__", &vendor_js)
                    .replace("__USER_JS__", &us),
            )
        })
        .clone()
}

fn screenshot_dir() -> std::path::PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| store::data_dir());
    let dir = base.join("Pictures").join("Edge-Rust-Screenshots");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn bmp_to_png(bmp: &std::path::Path, png: &std::path::Path) -> bool {
    let script = format!(
        "Add-Type -AssemblyName System.Drawing; $img=[System.Drawing.Image]::FromFile('{}'); $img.Save('{}', [System.Drawing.Imaging.ImageFormat]::Png); $img.Dispose();",
        bmp.to_string_lossy().replace('\'', "''"),
        png.to_string_lossy().replace('\'', "''")
    );
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn extensions_root() -> std::path::PathBuf {
    let dir = store::data_dir().join("extensions");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn extensions_disabled_root() -> std::path::PathBuf {
    let dir = store::data_dir().join("extensions-disabled");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn copy_dir_all(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn pick_folder() -> Option<String> {
    let script = r#"Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = '选择已解压的扩展程序文件夹（需包含 manifest.json）'; if ($d.ShowDialog() -eq 'OK') { [Console]::Out.Write($d.SelectedPath) }"#;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn list_extensions(dir: &std::path::Path, enabled: bool) -> Vec<Value> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return out;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(txt) = fs::read_to_string(path.join("manifest.json")) else {
            continue;
        };
        let Ok(m) = serde_json::from_str::<Value>(&txt) else {
            continue;
        };
        let folder = e.file_name().to_string_lossy().to_string();
        let raw_name = m
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.starts_with("__MSG_"))
            .unwrap_or(&folder)
            .to_string();
        let name = if raw_name.is_empty() {
            folder.clone()
        } else {
            raw_name
        };
        let version = m
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let description = m
            .get("description")
            .and_then(|v| v.as_str())
            .filter(|s| !s.starts_with("__MSG_"))
            .unwrap_or("")
            .to_string();
        out.push(json!({
            "folder": folder,
            "name": name,
            "version": version,
            "description": description,
            "enabled": enabled,
            "path": path.to_string_lossy().to_string()
        }));
    }
    out
}

fn cleanup_stale_webviews() {
    let script = r#"Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*edge-rs*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }"#;
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output();
}

fn build_app(
    elwt: &EventLoopWindowTarget<UserEvent>,
    proxy: &EventLoopProxy<UserEvent>,
    wid: u32,
    store: &store::Store,
    local_proxy: &proxy::LocalProxy,
    restore: bool,
) -> App {
    let icon = Icon::from_rgba(include_bytes!("../assets/icon256.rgba").to_vec(), 256, 256).ok();
    let window = WindowBuilder::new()
        .with_title("Edge · Rust")
        .with_decorations(false)
        .with_window_icon(icon)
        .with_inner_size(LogicalSize::new(1280.0, 840.0))
        .with_min_inner_size(LogicalSize::new(640.0, 480.0))
        .build(elwt)
        .expect("failed to create window");
    let chrome_proxy = proxy.clone();
    let chrome = with_debug_args(WebViewBuilder::new()
        .with_html(CHROME_HTML)
        .with_devtools(true)
        .with_browser_extensions_enabled(true)
        .with_extensions_path(extensions_root())
        .with_proxy_config(ProxyConfig::Http(ProxyEndpoint {
            host: "127.0.0.1".to_string(),
            port: local_proxy.port.to_string(),
        }))
        .with_ipc_handler(move |req| {
            let _ = chrome_proxy.send_event(UserEvent::ChromeIpc {
                win: wid,
                msg: req.body().clone(),
            });
        }))
        .build_as_child(&window)
        .expect("failed to create chrome webview");
    let _ = chrome.set_bounds(Rect {
        position: LogicalPosition::new(0.0, 0.0).into(),
        size: LogicalSize::new(1280.0, 840.0).into(),
    });
    let mut app = App::new(
        wid,
        window,
        chrome,
        proxy.clone(),
        store.clone(),
        local_proxy.clone(),
    );
    let _ = restore;
    app.create_tab(NEWTAB, true, false);
    app
}

fn addons_root() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("addons");
            if local.exists() {
                return local;
            }
        }
    }
    std::path::PathBuf::from(r"E:\edge-addons")
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn desktop_dir() -> std::path::PathBuf {
    std::env::var("USERPROFILE")
        .map(|p| std::path::PathBuf::from(p).join("Desktop"))
        .unwrap_or_else(|_| std::path::PathBuf::from("."))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn pick_save_file(suggested: &str, filter: &str) -> Option<String> {
    let script = format!(
        r#"Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.FileName = '{}'; $d.Filter = '{}'; if ($d.ShowDialog() -eq 'OK') {{ [Console]::Out.Write($d.FileName) }}"#,
        suggested.replace('\'', "''"),
        filter
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn sanitize_filename(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let t = t.trim().trim_end_matches('.').to_string();
    if t.is_empty() {
        "page".to_string()
    } else if t.chars().count() > 60 {
        t.chars().take(60).collect()
    } else {
        t
    }
}

fn ensure_yinyun() {
    use std::net::TcpStream;
    use std::time::Duration;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 19527));
    if TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
        return;
    }
    let mut candidates = vec![addons_root().join("yinyun-lxserver")];
    candidates.push(std::path::PathBuf::from(r"E:\edge-addons\yinyun-lxserver"));
    let Some(dir) = candidates.into_iter().find(|d| d.join("index.js").exists()) else {
        return;
    };
    let mut cmd = std::process::Command::new("node");
    cmd.arg("index.js").current_dir(&dir);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
}

fn ensure_yinyun_wait() {
    use std::net::TcpStream;
    use std::time::{Duration, Instant};
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 19527));
    if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
        return;
    }
    ensure_yinyun();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(150));
        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            return;
        }
    }
}

fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    cleanup_stale_webviews();
    ensure_yinyun();
    let store = store::Store::load();
    let local_proxy = proxy::start(
        &store.settings.proxy_mode,
        &store.settings.proxy_server,
        store.settings.block_trackers,
    );
    let proxy_for_new = event_loop.create_proxy();

    let mut apps: Vec<App> = Vec::new();
    let mut servo_windows: Vec<servo_window::ServoWindow> = Vec::new();
    let mut servo_engine: Option<servo::Servo> = None;
    let mut next_wid: u32 = 1;
    apps.push(build_app(&event_loop, &proxy, next_wid, &store, &local_proxy, true));

    event_loop.run(move |event, elwt, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent { window_id, event: we, .. } = &event {
            if let Some(sw) = servo_windows.iter_mut().find(|w| w.window.id() == *window_id) {
                sw.handle_event(we);
            }
        }
        match event {
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                window_id,
                ..
            } => {
                if let Some(a) = apps.iter_mut().find(|a| a.window.id() == window_id) {
                    a.relayout();
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if let Some(pos) = apps.iter().position(|a| a.window.id() == window_id) {
                    let mut a = apps.remove(pos);
                    a.shutdown();
                }
            }
            Event::UserEvent(UserEvent::ServoWake) => {
                if let Some(servo) = servo_engine.as_ref() {
                    for sw in servo_windows.iter() {
                        sw.pump(servo);
                        sw.sync_title();
                    }
                }
            }
            Event::UserEvent(UserEvent::ServoOpen { url }) => {
                if servo_engine.is_none() {
                    let mut prefs = servo::Preferences::default();
                    prefs.fonts_default = "Microsoft YaHei UI".to_string();
                    prefs.fonts_sans_serif = "Microsoft YaHei UI".to_string();
                    prefs.fonts_serif = "SimSun".to_string();
                    prefs.fonts_monospace = "Consolas".to_string();
                    let servo = servo::ServoBuilder::default()
                        .preferences(prefs)
                        .event_loop_waker(Box::new(servo_window::ServoWaker(proxy_for_new.clone())))
                        .build();
                    servo.setup_logging();
                    servo_engine = Some(servo);
                }
                match servo_window::ServoWindow::new(elwt, servo_engine.as_ref().unwrap(), &url) {
                    Ok(sw) => servo_windows.push(sw),
                    Err(e) => eprintln!("servo window failed: {e}"),
                }
            }
            Event::UserEvent(UserEvent::NewWindowCommand) => {
                next_wid += 1;
                let base = apps.first().map(|a| a.store.clone()).unwrap_or_default();
                let app = build_app(elwt, &proxy_for_new, next_wid, &base, &local_proxy, false);
                apps.push(app);
            }
            Event::UserEvent(ue) => {
                let wid = ue.wid();
                if let Some(a) = apps.iter_mut().find(|a| a.wid == wid) {
                    match ue {
                        UserEvent::ChromeIpc { msg, .. } => {
                            let cmd = serde_json::from_str::<Value>(&msg)
                                .ok()
                                .and_then(|v| v.get("cmd").and_then(|c| c.as_str()).map(String::from));
                            if cmd.as_deref() == Some("servo_window") {
                                let url = serde_json::from_str::<Value>(&msg)
                                    .ok()
                                    .and_then(|v| v.get("url").and_then(|u| u.as_str()).map(String::from))
                                    .unwrap_or_else(|| "https://www.bing.com/".to_string());
                                let _ = proxy_for_new.send_event(UserEvent::ServoOpen { url });
                            } else {
                                a.handle_chrome_ipc(msg)
                            }
                        }
                        UserEvent::TabIpc { tab_id, msg, .. } => a.handle_tab_ipc(tab_id, msg),
                        UserEvent::Navigated { tab_id, url, .. } => a.on_navigated(tab_id, url),
                        UserEvent::TitleChanged { tab_id, title, .. } => a.on_title(tab_id, title),
                        UserEvent::LoadState { tab_id, loading, .. } => a.on_load(tab_id, loading),
                        UserEvent::NewWindow { url, .. } => a.create_tab(&url, true, false),
                        UserEvent::DownloadStarted { url, path, .. } => a.on_download_started(url, path),
                        UserEvent::DownloadDone { url, path, success, .. } => {
                            a.on_download_done(url, path, success)
                        }
                        UserEvent::DownloadProgress { url, size, .. } => {
                            a.on_download_progress(url, size)
                        }
                        UserEvent::ServoWake | UserEvent::ServoOpen { .. } | UserEvent::NewWindowCommand => {}
                    }
                }
            }
            Event::WindowEvent { window_id, .. } => {
            }
            _ => {}
        }
        if let Some(servo) = servo_engine.as_ref() {
            for sw in servo_windows.iter() {
                sw.pump(servo);
            }
        }
        apps.retain_mut(|a| {
            if a.should_exit {
                a.shutdown();
                false
            } else {
                true
            }
        });
        if apps.is_empty() && servo_windows.is_empty() {
            *control_flow = ControlFlow::Exit;
        }
    });
}
