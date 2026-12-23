fn main() {
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("../assets/icon.ico").set("ProductName", "Spotify Lite").set("FileDescription", "Spotify Lite");
        if let Err(e) = r.compile() {
            println!("cargo:warning=Symbol nicht eingebettet: {e}");
        }
    }
}
