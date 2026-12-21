fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/lynxmenu.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icons/lynxmenu.ico");
        res.set("ProductName", "LynxMenu");
        res.set("FileDescription", "LynxMenu Setup");
        res.set("CompanyName", "TheLynxHub");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 LynxMenu (AGPL-3.0-or-later)",
        );
        res.set("OriginalFilename", "LynxMenu-Setup.exe");
        res.set("InternalName", "LynxMenu-Setup");
        res.compile()
            .expect("failed to compile setup launcher Windows resource");
    }
}
