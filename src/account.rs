use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CLIENT_ID: &str = "14d82eec-204b-4c2f-b7e8-296a70dab67e";
const AUTH_BASE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
pub const SCOPE: &str = "User.Read Files.ReadWrite offline_access";
const GRAPH: &str = "https://graph.microsoft.com/v1.0";

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn tmp_file(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("edgers_{}_{}.tmp", tag, now_secs()))
}

fn ps(method: &str, url: &str, token: Option<&str>, body: Option<&str>, content_type: &str) -> Option<(i64, String)> {
    let mut body_arg = String::new();
    let mut path = None;
    if let Some(b) = body {
        let p = tmp_file("body");
        fs::write(&p, b.as_bytes()).ok()?;
        body_arg = format!("-InFile '{}'", p.display());
        path = Some(p);
    }
    let headers = match token {
        Some(t) => format!("@{{ Authorization = 'Bearer {}' }}", t),
        None => "@{}".to_string(),
    };
    let script = format!(
        r#"[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $ErrorActionPreference='Stop'; try {{ $r = Invoke-WebRequest -UseBasicParsing -Method {m} -Uri '{u}' -Headers {h} -ContentType '{ct}' {b}; [Console]::Out.Write("200`n" + $r.Content) }} catch {{ $resp = $_.Exception.Response; if ($resp) {{ $sr = New-Object System.IO.StreamReader($resp.GetResponseStream(), [System.Text.Encoding]::UTF8); [Console]::Out.Write(([int]$resp.StatusCode).ToString() + "`n" + $sr.ReadToEnd()) }} else {{ [Console]::Out.Write("0`n" + $_.Exception.Message) }} }}"#,
        m = method,
        u = url,
        h = headers,
        ct = content_type,
        b = body_arg
    );
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        if let Some(p) = path {
            let _ = fs::remove_file(p);
        }
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let mut it = text.splitn(2, '\n');
        let code: i64 = it.next().unwrap_or("0").trim().parse().unwrap_or(0);
        Some((code, it.next().unwrap_or("").trim().to_string()))
    }
    #[cfg(not(windows))]
    {
        let _ = (method, url, token, body, content_type);
        None
    }
}

pub fn device_code_start() -> Option<serde_json::Value> {
    let body = format!(
        "client_id={}&scope={}",
        CLIENT_ID,
        SCOPE.replace(' ', "%20")
    );
    let (code, text) = ps(
        "POST",
        &format!("{AUTH_BASE}/devicecode"),
        None,
        Some(&body),
        "application/x-www-form-urlencoded",
    )?;
    if code != 200 {
        return None;
    }
    serde_json::from_str(&text).ok()
}

pub fn poll_token(device_code: &str) -> Option<serde_json::Value> {
    let body = format!(
        "grant_type=urn:ietf:params:oauth:grant-type:device_code&client_id={}&device_code={}",
        CLIENT_ID, device_code
    );
    let (_, text) = ps(
        "POST",
        &format!("{AUTH_BASE}/token"),
        None,
        Some(&body),
        "application/x-www-form-urlencoded",
    )?;
    serde_json::from_str(&text).ok()
}

pub fn refresh(refresh_token: &str) -> Option<serde_json::Value> {
    let body = format!(
        "grant_type=refresh_token&client_id={}&refresh_token={}&scope={}",
        CLIENT_ID,
        refresh_token,
        SCOPE.replace(' ', "%20")
    );
    let (code, text) = ps(
        "POST",
        &format!("{AUTH_BASE}/token"),
        None,
        Some(&body),
        "application/x-www-form-urlencoded",
    )?;
    if code != 200 {
        return None;
    }
    serde_json::from_str(&text).ok()
}

pub fn profile(access_token: &str) -> Option<serde_json::Value> {
    let (code, text) = ps(
        "GET",
        &format!("{GRAPH}/me?$select=displayName,userPrincipalName,mail"),
        Some(access_token),
        None,
        "application/json",
    )?;
    if code != 200 {
        return None;
    }
    serde_json::from_str(&text).ok()
}

pub fn get_sync_file(access_token: &str, name: &str) -> Option<String> {
    let (code, text) = ps(
        "GET",
        &format!("{GRAPH}/me/drive/special/approot:/{name}:/content"),
        Some(access_token),
        None,
        "application/json",
    )?;
    if code == 200 {
        Some(text)
    } else {
        None
    }
}

pub fn put_sync_file(access_token: &str, name: &str, content: &str) -> bool {
    match ps(
        "PUT",
        &format!("{GRAPH}/me/drive/special/approot:/{name}:/content"),
        Some(access_token),
        Some(content),
        "application/json",
    ) {
        Some((code, _)) => (200..300).contains(&code),
        None => false,
    }
}
