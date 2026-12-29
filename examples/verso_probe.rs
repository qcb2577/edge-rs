use std::io::Write;
use std::time::Duration;

fn log(s: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("C:/Users/Administrator/.capy/work/verso_probe.log")
    {
        let _ = writeln!(f, "{}", s);
    }
    println!("{}", s);
}

fn main() {
    let exe = std::env::args()
        .nth(1)
        .unwrap_or_else(|| r"C:\Users\Administrator\.capy\work\versoview\versoview.exe".to_string());
    let url_str = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "https://cn.bing.com/".to_string());
    let url = url::Url::parse(&url_str).expect("bad url");
    log("building");
    let ctrl = verso::VersoBuilder::new()
        .with_panel(false)
        .inner_size(dpi::LogicalSize::new(1000.0, 700.0))
        .position(dpi::LogicalPosition::new(80.0, 80.0))
        .title("Edge-Servo Probe")
        .build(&exe, url.clone());
    log("spawned");
    std::thread::sleep(Duration::from_secs(6));
    log(&format!("url after load: {:?}", ctrl.get_current_url()));
    match ctrl.execute_script("document.title = 'SERVO-OK ' + document.title;".to_string()) {
        Ok(_) => log("script sent"),
        Err(e) => log(&format!("script err: {:?}", e)),
    }
    std::thread::sleep(Duration::from_secs(2));
    let _ = ctrl.navigate(url::Url::parse("https://www.baidu.com/").unwrap());
    std::thread::sleep(Duration::from_secs(5));
    log(&format!("url after nav: {:?}", ctrl.get_current_url()));
    std::thread::sleep(Duration::from_secs(5));
    let _ = ctrl.exit();
    log("exit sent");
}
