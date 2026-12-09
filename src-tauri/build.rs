fn main() {
    for path in [
        "icons/icon.ico",
        "icons/32x32.png",
        "icons/128x128.png",
        "icons/128x128@2x.png",
        "icons/tray.png",
        "tauri.conf.json",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    tauri_build::build()
}
