use super::*;

/// Reads the clean `lynx-menu.exe` bytes (without any `LYNXINST` overlay trailer)
/// and the `lynxmenu_hook.dll` bytes (from overlay trailer or sibling file).
pub(super) fn read_install_payload() -> Result<(Vec<u8>, Vec<u8>), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve setup executable path: {e}"))?;
    let mut file = std::fs::File::open(&exe)
        .map_err(|e| format!("Failed to open {}: {e}", exe.display()))?;
    let file_len = file
        .metadata()
        .map_err(|e| format!("Failed to inspect {}: {e}", exe.display()))?
        .len();

    if let Some(trailer) = current_exe_trailer() {
        let mut exe_bytes = vec![0u8; trailer.exe_end as usize];
        file.read_exact(&mut exe_bytes)
            .map_err(|e| format!("Failed to read embedded executable payload: {e}"))?;

        file.seek(SeekFrom::Start(trailer.dll_offset))
            .map_err(|e| format!("Failed to seek to embedded hook DLL: {e}"))?;
        let mut dll_bytes = vec![0u8; trailer.dll_len as usize];
        file.read_exact(&mut dll_bytes)
            .map_err(|e| format!("Failed to read embedded hook DLL payload: {e}"))?;
        return Ok((exe_bytes, dll_bytes));
    }

    // Development / unpackaged fallback: copy current exe and sibling `lynxmenu_hook.dll`.
    let mut exe_bytes = Vec::with_capacity(file_len as usize);
    file.read_to_end(&mut exe_bytes)
        .map_err(|e| format!("Failed to read {}: {e}", exe.display()))?;
    let dll_path = exe
        .parent()
        .map(|d| d.join("lynxmenu_hook.dll"))
        .unwrap_or_else(|| PathBuf::from("lynxmenu_hook.dll"));
    let dll_bytes = std::fs::read(&dll_path).map_err(|e| {
        format!(
            "Hook DLL not found at {}. Build with `cargo build --workspace` or use scripts/package-installer.ps1. ({e})",
            dll_path.display()
        )
    })?;
    Ok((exe_bytes, dll_bytes))
}

/// Writes `bytes` to `dest`; if the existing file is locked (e.g. pinned by `explorer.exe`),
/// renames it aside to `<name>.old.<pid>` and retries once. Returns `true` if a locked file was renamed.
pub(super) fn write_file_replacing_locked(dest: &Path, bytes: &[u8]) -> Result<bool, String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }

    let tmp = dest.with_extension(format!(
        "{}.tmp",
        dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")
    ));
    let mut f = std::fs::File::create(&tmp)
        .map_err(|e| format!("Failed to create {}: {e}", tmp.display()))?;
    f.write_all(bytes)
        .map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
    drop(f);

    if std::fs::rename(&tmp, dest).is_ok() {
        return Ok(false);
    }

    if dest.exists() {
        // Rename-aside works even when Explorer has mapped a DLL into memory.
        let pid = std::process::id();
        let aside = dest.with_extension(format!(
            "{}.old.{pid}",
            dest.extension().and_then(|e| e.to_str()).unwrap_or("bin")
        ));
        let _ = std::fs::remove_file(&aside);
        std::fs::rename(dest, &aside).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!(
                "Cannot replace {} because it is in use ({e}). Close LynxMenu or restart Explorer and retry.",
                dest.display()
            )
        })?;
        std::fs::rename(&tmp, dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Failed to finalize {}: {e}", dest.display())
        })?;
        return Ok(true);
    }

    let _ = std::fs::remove_file(&tmp);
    Err(format!("Failed to write {}", dest.display()))
}

/// Best-effort cleanup of renamed `*.old.<pid>` binaries left behind when Explorer held a DLL lock.
pub fn cleanup_old_files(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if name.contains(".old.") {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

/// Removes a file, renaming it aside if locked by `explorer.exe`. Returns `true` if deferred.
pub(super) fn remove_file_or_defer(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    if std::fs::remove_file(path).is_ok() {
        return false;
    }
    let aside = path.with_extension(format!(
        "{}.old.{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or("bin"),
        std::process::id()
    ));
    let _ = std::fs::remove_file(&aside);
    std::fs::rename(path, &aside).is_ok()
}


pub(super) fn known_folder_path(folder_id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let raw = SHGetKnownFolderPath(folder_id, windows::Win32::UI::Shell::KF_FLAG_DEFAULT, None)
            .ok()?;
        let text = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        text.map(PathBuf::from)
    }
}

pub fn start_menu_shortcut_path(scope: InstallScope) -> Option<PathBuf> {
    let base = match scope {
        InstallScope::CurrentUser => known_folder_path(&FOLDERID_Programs)?,
        InstallScope::AllUsers => known_folder_path(&FOLDERID_CommonPrograms)?,
    };
    Some(base.join(SHORTCUT_NAME))
}

pub fn desktop_shortcut_path(scope: InstallScope) -> Option<PathBuf> {
    let base = match scope {
        InstallScope::CurrentUser => known_folder_path(&FOLDERID_Desktop)?,
        InstallScope::AllUsers => known_folder_path(&FOLDERID_PublicDesktop)?,
    };
    Some(base.join(SHORTCUT_NAME))
}

pub(super) fn create_shortcut(lnk_path: &Path, target_exe: &Path, description: &str) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let res = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?;
            link.SetPath(&HSTRING::from(target_exe.to_string_lossy().as_ref()))?;
            if let Some(dir) = target_exe.parent() {
                link.SetWorkingDirectory(&HSTRING::from(dir.to_string_lossy().as_ref()))?;
            }
            link.SetDescription(&HSTRING::from(description))?;
            link.SetIconLocation(&HSTRING::from(target_exe.to_string_lossy().as_ref()), 0)?;
            let persist: IPersistFile = link.cast()?;
            persist.Save(&HSTRING::from(lnk_path.to_string_lossy().as_ref()), true)?;
            Ok(())
        })();
        if coinit_ok {
            CoUninitialize();
        }
        res.map_err(|e| format!("Failed to create shortcut {}: {e}", lnk_path.display()))
    }
}

