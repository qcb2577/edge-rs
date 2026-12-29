fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let res = std::path::Path::new(&manifest).join("assets").join("icon.res");
    println!("cargo:rerun-if-changed=assets/icon.res");
    if res.exists() {
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
