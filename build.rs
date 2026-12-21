fn main() {
    println!("cargo:rerun-if-changed=assets/icons/lynxmenu.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/lynxmenu.ico");
        res.set("ProductName", "LynxMenu");
        res.set(
            "FileDescription",
            "LynxMenu - Windows 11 Context Menu Replacement",
        );
        res.set("CompanyName", "TheLynxHub");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 LynxMenu (AGPL-3.0-or-later)",
        );
        res.set("OriginalFilename", "lynx-menu.exe");
        res.set("InternalName", "lynx-menu");
        res.compile().expect("failed to compile Windows resource");
    }
}
