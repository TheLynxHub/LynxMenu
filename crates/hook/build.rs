fn main() {
    println!("cargo:rustc-cdylib-link-arg=/EXPORT:DllGetClassObject,PRIVATE");
    println!("cargo:rustc-cdylib-link-arg=/EXPORT:DllCanUnloadNow,PRIVATE");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "LynxMenu");
        res.set("FileDescription", "LynxMenu Windows 11 Explorer Hook");
        res.set("CompanyName", "TheLynxHub");
        res.set(
            "LegalCopyright",
            "Copyright (c) 2026 LynxMenu (AGPL-3.0-or-later)",
        );
        res.set("OriginalFilename", "lynxmenu_hook.dll");
        res.set("InternalName", "lynxmenu_hook");
        res.compile()
            .expect("failed to compile hook DLL version resource");
    }
}
