fn main() {
    println!("cargo:rerun-if-changed=assets/saite.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/saite.ico").set("ProductName", "Saite").set("FileDescription", "Saite");
        if let Err(e) = r.compile() {
            println!("cargo:warning=Symbol nicht eingebettet: {e}");
        }
    }
}
