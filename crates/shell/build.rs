//! Gives the program its icon, its manifest and what Explorer says about it.
fn main() {
    // At sign-in the taskbar has to be out of sight before Explorer draws it. Everything that is needed only later is loaded later.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        for dll in [
            "d2d1",
            "d3d11",
            "dcomp",
            "dwrite",
            "dxgi",
            "dxva2",
            "dwmapi",
            "imm32",
            "iphlpapi",
            "pdh",
            "powrprof",
            "propsys",
            "secur32",
            "shell32",
            "uiautomationcore",
            "version",
            "winhttp",
            "winsqlite3",
            "wlanapi",
            "wtsapi32",
        ] {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        // Not every one of them has to be there.
        println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
    }
    println!("cargo:rerun-if-changed=res");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/smooth.ico")
        .set_manifest_file("res/smooth.manifest")
        .set("ProductName", "levigo")
        .set("FileDescription", "levigo")
        .set("CompanyName", "Smooth contributors")
        .set("OriginalFilename", "levigo.exe")
        .set("InternalName", "levigo")
        .set("LegalCopyright", "Smooth contributors, GPL-3.0");
    if let Err(e) = r.compile() {
        // The program works without it, for those who build without the resource compiler.
        println!("cargo:warning=no icon: {e}");
    }
}
