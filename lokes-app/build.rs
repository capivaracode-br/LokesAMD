//! The icon of Lokes.exe in Explorer and the taskbar: assets/lokes.ico, as a Windows resource.

fn main() {
    println!("cargo:rerun-if-changed=assets/lokes.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/lokes.ico");
        if let Err(e) = res.compile() {
            // No resource compiler (rc.exe): the app still builds, without its icon.
            println!("cargo:warning=Lokes.exe sem ícone: {e}");
        }
    }
}
