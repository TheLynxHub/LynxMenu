use super::*;

#[test]
fn validates_install_paths() {
    assert_eq!(validate_install_dir("", 0), Err(DirError::Empty));
    assert_eq!(validate_install_dir("relative/path", 0), Err(DirError::Invalid));
    assert_eq!(validate_install_dir(r"C:\", 0), Err(DirError::Invalid));
    assert_eq!(
        validate_install_dir(r"C:\Bad<Path>\LynxMenu", 0),
        Err(DirError::Invalid)
    );
    assert!(validate_install_dir(r"C:\Program Files\LynxMenu", 0).is_ok());
}

#[test]
fn formats_sizes_human_readably() {
    assert_eq!(format_bytes(512), "1 KB");
    assert_eq!(format_bytes(22 * 1024 * 1024), "22.0 MB");
    assert_eq!(format_bytes(184 * 1024 * 1024 * 1024), "184.0 GB");
}

#[test]
fn quotes_windows_cli_args() {
    assert_eq!(quote_arg("--install"), "--install");
    assert_eq!(
        quote_arg(r"C:\Program Files\LynxMenu"),
        "\"C:\\Program Files\\LynxMenu\""
    );
    assert_eq!(
        build_command_line(
            Path::new(r"C:\Program Files\LynxMenu\lynx-menu.exe"),
            &["--post-update-restart"],
        ),
        "\"C:\\Program Files\\LynxMenu\\lynx-menu.exe\" --post-update-restart"
    );
}

#[test]
fn default_dirs_end_with_app_name() {
    assert!(default_install_dir(InstallScope::CurrentUser).ends_with(APP_NAME));
    assert!(default_install_dir(InstallScope::AllUsers).ends_with(APP_NAME));
}

#[test]
fn self_delete_cmd_removes_file_and_dir_with_special_chars() {
    let dir = std::env::temp_dir().join(format!(
        "lynxmenu & 100%! self-del-{}",
        std::process::id()
    ));
    let exe = dir.join("lynx-menu.exe");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&exe, b"test").unwrap();

    let mut child = spawn_self_delete_cmd(&dir, &exe, 1).unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "self-delete cmd exited with {status:?}");
    assert!(!exe.exists(), "dummy exe should be deleted");
    assert!(!dir.exists(), "install dir should be removed");
}
