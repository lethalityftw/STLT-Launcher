fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set("ProductName", "STLT Launcher").set("FileDescription", "STLT Launcher")
            .set("CompanyName", "tensu").set_icon("assets/icon.ico");
        r.compile().unwrap();
    }
}
