use std::io::{Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct ProxyState {
    pub mode: String,
    pub upstream: String,
    pub block: bool,
    pub blocked: u64,
}

#[derive(Clone)]
pub struct LocalProxy {
    pub port: u16,
    pub state: Arc<Mutex<ProxyState>>,
}

impl LocalProxy {
    pub fn set_block(&self, on: bool) {
        if let Ok(mut g) = self.state.lock() {
            g.block = on;
        }
    }
    pub fn blocked_count(&self) -> u64 {
        self.state.lock().map(|g| g.blocked).unwrap_or(0)
    }
}

fn blocked(state: &Arc<Mutex<ProxyState>>, host: &str) -> bool {
    let mut g = state.lock().unwrap();
    if !g.block || !is_tracker(host) {
        return false;
    }
    g.blocked += 1;
    true
}

pub fn start(mode: &str, upstream: &str, block: bool) -> LocalProxy {
    let state = Arc::new(Mutex::new(ProxyState {
        mode: mode.to_string(),
        upstream: upstream.to_string(),
        block,
        blocked: 0,
    }));
    let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind local proxy");
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let st = state.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if let Ok(stream) = conn {
                let s = st.clone();
                std::thread::spawn(move || {
                    let _ = handle_client(stream, s);
                });
            }
        }
    });
    LocalProxy { port, state }
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn read_head(stream: &mut TcpStream) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buf = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];
    loop {
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Ok((buf, Vec::new()));
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_subsequence(&buf, b"\r\n\r\n") {
            let head = buf[..pos + 4].to_vec();
            let rest = buf[pos + 4..].to_vec();
            return Ok((head, rest));
        }
        if buf.len() > 65536 {
            return Ok((buf, Vec::new()));
        }
    }
}

pub fn parse_upstream(s: &str) -> Option<(String, u16)> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let t = t
        .strip_prefix("http://")
        .or_else(|| t.strip_prefix("https://"))
        .or_else(|| t.strip_prefix("HTTP://"))
        .unwrap_or(t);
    let t = t.split('/').next().unwrap_or(t);
    let (h, p) = t.rsplit_once(':')?;
    let port: u16 = p.parse().ok()?;
    let host = h.trim_matches(|c| c == '[' || c == ']');
    if host.is_empty() || port == 0 {
        return None;
    }
    Some((host.to_string(), port))
}

fn split_host_port(target: &str) -> Option<(String, u16)> {
    let (h, p) = target.rsplit_once(':')?;
    let port: u16 = p.parse().ok()?;
    let host = h.trim_start_matches('[').trim_end_matches(']');
    if host.is_empty() || port == 0 {
        return None;
    }
    Some((host.to_string(), port))
}

fn parse_http_url(url: &str) -> Option<(String, u16, String)> {
    let lower = url.to_ascii_lowercase();
    let rest = if lower.starts_with("http://") {
        &url[7..]
    } else {
        return None;
    };
    let (hostpart, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (h, port) = match hostpart.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()?),
        None => (hostpart, 80),
    };
    if h.is_empty() {
        return None;
    }
    Some((h.to_string(), port, path.to_string()))
}

const CN_DOMAINS: &[&str] = &[
    "baidu.com",
    "baidustatic.com",
    "bdstatic.com",
    "bdimg.com",
    "qq.com",
    "gtimg.cn",
    "gtimg.com",
    "qpic.cn",
    "qlogo.cn",
    "weixin.qq.com",
    "wechat.com",
    "tencent.com",
    "myqcloud.com",
    "qcloud.com",
    "alicdn.com",
    "aliyuncs.com",
    "aliyun.com",
    "taobao.com",
    "tmall.com",
    "alipay.com",
    "alibaba.com",
    "alibabacloud.com",
    "bilibili.com",
    "bilibili.net",
    "hdslb.com",
    "bilivideo.com",
    "biliapi.net",
    "zhihu.com",
    "zhimg.com",
    "weibo.com",
    "weibo.cn",
    "sina.com.cn",
    "sina.com",
    "douyin.com",
    "douyinpic.com",
    "douyinvod.com",
    "byteimg.com",
    "bytedance.com",
    "snssdk.com",
    "amemv.com",
    "toutiao.com",
    "toutiaoimg.com",
    "ixigua.com",
    "jd.com",
    "360buyimg.com",
    "pinduoduo.com",
    "yangkeduo.com",
    "163.com",
    "126.com",
    "126.net",
    "sohu.com",
    "iqiyi.com",
    "youku.com",
    "kuaishou.com",
    "xiaomi.com",
    "mi.com",
    "miui.com",
    "huawei.com",
    "hicloud.com",
    "meituan.com",
    "meituan.net",
    "dianping.com",
    "ctrip.com",
    "12306.cn",
    "gitee.com",
    "csdn.net",
    "csdnimg.cn",
    "cnblogs.com",
    "oschina.net",
    "juejin.cn",
    "douban.com",
    "doubanio.com",
    "xueqiu.com",
    "eastmoney.com",
    "4399.com",
    "360.cn",
    "qhimg.com",
    "xunlei.com",
    "wps.cn",
    "kingsoft.com",
    "npmmirror.com",
    "taobao.org",
    "aliyundoc.com",
    "xiaoheihe.cn",
    "hupu.com",
    "tieba.baidu.com",
    "jianshu.com",
    "smzdm.com",
    "zol.com.cn",
    "pconline.com.cn",
    "autohome.com.cn",
    "xiaohongshu.com",
    "xhscdn.com",
    "huya.com",
    "douyu.com",
    "yy.com",
    "178.com",
    "ngacn.cc",
    "miHoYo.com",
    "mihoyo.com",
    "yuanshen.com",
    "comfy.org",
    "modelscope.cn",
];

pub fn is_domestic(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    if h.is_empty() {
        return true;
    }
    if let Ok(ip) = h.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()
            }
            IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
        };
    }
    if h == "localhost" || h.ends_with(".local") || h.ends_with(".lan") {
        return true;
    }
    if h.ends_with(".cn") || h.ends_with(".中国") || h.ends_with(".xn--fiqs8s") {
        return true;
    }
    for d in CN_DOMAINS {
        if h == *d {
            return true;
        }
        if h.len() > d.len() + 1 && h.ends_with(d) {
            let boundary = h.as_bytes()[h.len() - d.len() - 1];
            if boundary == b'.' {
                return true;
            }
        }
    }
    false
}

fn decide_use_proxy(mode: &str, host: &str) -> bool {
    match mode {
        "direct" => false,
        "global" => true,
        _ => !is_domestic(host),
    }
}

fn direct_connect(host: &str, port: u16) -> Option<TcpStream> {
    use std::net::ToSocketAddrs;
    let addrs = (host, port).to_socket_addrs().ok()?;
    for addr in addrs {
        if let Ok(s) = TcpStream::connect_timeout(&addr, Duration::from_secs(8)) {
            let _ = s.set_read_timeout(None);
            return Some(s);
        }
    }
    None
}

fn upstream_connect(up: &(String, u16), host: &str, port: u16) -> Option<(TcpStream, Vec<u8>)> {
    let mut s = TcpStream::connect((up.0.as_str(), up.1)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(15)));
    let req = format!(
        "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\nProxy-Connection: keep-alive\r\n\r\n",
        host, port, host, port
    );
    s.write_all(req.as_bytes()).ok()?;
    let (head, rest) = read_head(&mut s).ok()?;
    let text = String::from_utf8_lossy(&head);
    let ok = text.starts_with("HTTP/1.1 200") || text.starts_with("HTTP/1.0 200");
    if !ok {
        return None;
    }
    let _ = s.set_read_timeout(None);
    Some((s, rest))
}

fn relay(mut client: TcpStream, remote: TcpStream, rest: Vec<u8>) {
    if !rest.is_empty() {
        let mut r = &remote;
        let _ = r.write_all(&rest);
    }
    let c_reader = match client.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    };
    let r_reader = match remote.try_clone() {
        Ok(r) => r,
        Err(_) => return,
    };
    let t = std::thread::spawn(move || {
        let mut c = c_reader;
        let mut r = r_reader;
        let _ = std::io::copy(&mut c, &mut r);
        let _ = r.shutdown(Shutdown::Write);
    });
    let mut rr = remote;
    let _ = std::io::copy(&mut rr, &mut client);
    let _ = client.shutdown(Shutdown::Write);
    let _ = t.join();
}

fn write_status(client: &mut TcpStream, status: &str) {
    let _ = client.write_all(format!("HTTP/1.1 {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", status).as_bytes());
    let _ = client.flush();
}

const TRACKER_DOMAINS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "googleadservices.com",
    "adservice.google.com",
    "ads.google.com",
    "adnxs.com",
    "adsrvr.org",
    "amazon-adsystem.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "scorecardresearch.com",
    "quantserve.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "segment.com",
    "fullstory.com",
    "mouseflow.com",
    "crazyegg.com",
    "optimizely.com",
    "newrelic.com",
    "sentry-cdn.com",
    "branch.io",
    "adjust.com",
    "appsflyer.com",
    "unityads.unity3d.com",
    "app-measurement.com",
    "facebook.net",
    "connect.facebook.net",
    "pixel.facebook.com",
    "an.facebook.com",
    "analytics.tiktok.com",
    "ads.tiktok.com",
    "business-api.tiktok.com",
    "ads.twitter.com",
    "static.ads-twitter.com",
    "ads.linkedin.com",
    "px.ads.linkedin.com",
    "bat.bing.com",
    "c.bing.com",
    "clarity.ms",
    "ads.yahoo.com",
    "analytics.yahoo.com",
    "advertising.com",
    "adform.net",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "smartadserver.com",
    "sharethrough.com",
    "teads.tv",
    "spotxchange.com",
    "springserve.com",
    "yieldmo.com",
    "gumgum.com",
    "2mdn.net",
    "moatads.com",
    "adcolony.com",
    "chartbeat.com",
    "parsely.com",
    "indexww.com",
    "liadm.com",
    "crwdcntrl.net",
    "exelator.com",
    "bluekai.com",
    "demdex.net",
    "omtrdc.net",
    "everesttech.net",
    "krxd.net",
    "rlcdn.com",
    "agkn.com",
    "mathtag.com",
    "simpli.fi",
    "tapad.com",
    "zeotap.com",
    "id5-sync.com",
];

fn is_tracker(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    TRACKER_DOMAINS
        .iter()
        .any(|d| h == *d || (h.len() > d.len() && h.ends_with(d) && h.as_bytes()[h.len() - d.len() - 1] == b'.'))
}

fn handle_client(mut client: TcpStream, state: Arc<Mutex<ProxyState>>) -> std::io::Result<()> {
    let _ = client.set_read_timeout(Some(Duration::from_secs(30)));
    let (head_bytes, rest) = read_head(&mut client)?;
    if head_bytes.is_empty() {
        return Ok(());
    }
    let _ = client.set_read_timeout(None);
    let head = String::from_utf8_lossy(&head_bytes).to_string();
    let first_line = head.lines().next().unwrap_or("").to_string();
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();

    let (mode, upstream) = {
        let g = state.lock().unwrap();
        (g.mode.clone(), g.upstream.clone())
    };
    let up = parse_upstream(&upstream);

    if method.eq_ignore_ascii_case("CONNECT") {
        let Some((host, port)) = split_host_port(&target) else {
            write_status(&mut client, "400 Bad Request");
            return Ok(());
        };
        if blocked(&state, &host) {
            let _ = client.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return Ok(());
        }
        let use_proxy = decide_use_proxy(&mode, &host) && up.is_some();
        let mut remote: Option<(TcpStream, Vec<u8>)> = None;
        if use_proxy {
            if let Some(upx) = &up {
                remote = upstream_connect(upx, &host, port);
            }
        }
        if remote.is_none() && mode != "global" {
            remote = direct_connect(&host, port).map(|s| (s, Vec::new()));
        }
        let Some((remote_stream, extra)) = remote else {
            write_status(&mut client, "502 Bad Gateway");
            return Ok(());
        };
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
        if !extra.is_empty() {
            client.write_all(&extra)?;
        }
        relay(client, remote_stream, rest);
        return Ok(());
    }

    // Plain HTTP proxy request (absolute-form URL)
    let Some((host, port, path)) = parse_http_url(&target) else {
        write_status(&mut client, "400 Bad Request");
        return Ok(());
    };
    if blocked(&state, &host) {
        let _ = client.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return Ok(());
    }
    let use_proxy = decide_use_proxy(&mode, &host) && up.is_some();
    let mut remote: Option<TcpStream> = None;
    let mut head_to_send = head_bytes.clone();
    if use_proxy {
        if let Some(upx) = &up {
            if let Some(s) = direct_connect(&upx.0, upx.1) {
                remote = Some(s);
            }
        }
    }
    if remote.is_none() && mode != "global" {
        remote = direct_connect(&host, port);
        if remote.is_some() {
            let new_first = format!("{} {} HTTP/1.1", method, path);
            let mut lines = head.lines();
            lines.next();
            let remainder: String = lines.map(|l| format!("{}\r\n", l)).collect();
            head_to_send = format!("{}\r\n{}", new_first, remainder).into_bytes();
        }
    }
    let Some(remote_stream) = remote else {
        write_status(&mut client, "502 Bad Gateway");
        return Ok(());
    };
    let mut r = &remote_stream;
    r.write_all(&head_to_send)?;
    relay(client, remote_stream, rest);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_parsing() {
        assert_eq!(parse_upstream("127.0.0.1:7877"), Some(("127.0.0.1".into(), 7877)));
        assert_eq!(
            parse_upstream("http://127.0.0.1:7890/"),
            Some(("127.0.0.1".into(), 7890))
        );
        assert_eq!(parse_upstream(""), None);
        assert_eq!(parse_upstream("bad"), None);
    }

    #[test]
    fn domestic_routing() {
        assert!(is_domestic("www.baidu.com"));
        assert!(is_domestic("www.bilibili.com"));
        assert!(is_domestic("www.gov.cn"));
        assert!(is_domestic("127.0.0.1"));
        assert!(is_domestic("localhost"));
        assert!(!is_domestic("www.google.com"));
        assert!(!is_domestic("github.com"));
        assert!(!is_domestic("old.reddit.com"));
        assert!(!is_domestic("cdn.npmmirror.com.evil.com"));
    }

    fn spawn_echo() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let mut s = conn.unwrap();
                let mut buf = [0u8; 128];
                let n = s.read(&mut buf).unwrap_or(0);
                if n > 0 {
                    let _ = s.write_all(&buf[..n]);
                }
            }
        });
        port
    }

    fn read_n(s: &mut TcpStream, n: usize) -> Vec<u8> {
        let mut out = vec![0u8; n];
        let mut got = 0;
        while got < n {
            match s.read(&mut out[got..]) {
                Ok(0) => break,
                Ok(k) => got += k,
                Err(_) => break,
            }
        }
        out.truncate(got);
        out
    }

    #[test]
    fn direct_tunnel_to_local_echo() {
        let echo_port = spawn_echo();
        let lp = start("auto", "");
        let mut c = TcpStream::connect(("127.0.0.1", lp.port)).unwrap();
        let req = format!(
            "CONNECT 127.0.0.1:{} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
            echo_port, echo_port
        );
        c.write_all(req.as_bytes()).unwrap();
        let (head, _) = read_head(&mut c).unwrap();
        assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 200"));
        c.write_all(b"ping").unwrap();
        assert_eq!(read_n(&mut c, 4), b"ping");
    }

    #[test]
    fn tunnel_through_upstream_proxy() {
        let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let up_port = upstream.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for conn in upstream.incoming() {
                let mut s = conn.unwrap();
                let (head, _) = read_head(&mut s).unwrap();
                if String::from_utf8_lossy(&head).starts_with("CONNECT") {
                    let _ = s.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n");
                    let mut buf = [0u8; 64];
                    let n = s.read(&mut buf).unwrap_or(0);
                    if n > 0 {
                        let _ = s.write_all(&buf[..n]);
                    }
                }
            }
        });
        let lp = start("global", &format!("127.0.0.1:{}", up_port));
        let mut c = TcpStream::connect(("127.0.0.1", lp.port)).unwrap();
        c.write_all(b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n")
            .unwrap();
        let (head, _) = read_head(&mut c).unwrap();
        assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 200"));
        c.write_all(b"pong").unwrap();
        assert_eq!(read_n(&mut c, 4), b"pong");
    }

    #[test]
    fn url_parsing() {
        assert_eq!(
            parse_http_url("http://example.com/a?b=1"),
            Some(("example.com".into(), 80, "/a?b=1".into()))
        );
        assert_eq!(
            parse_http_url("http://example.com:8080/"),
            Some(("example.com".into(), 8080, "/".into()))
        );
    }
}
