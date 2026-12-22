//! Build script (runs on the build machine before compiling the crate).
//! When the *target* is Windows, embed the icon and version info into the .exe.
//! Cross-compiling from Linux uses mingw's `x86_64-w64-mingw32-windres`.

fn main() {
    println!("cargo::rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico")
            .set("ProductName", "RelicView")
            .set("FileDescription", "RelicView command-line tool");
        res.compile().expect("failed to embed Windows resources");
    }
}
