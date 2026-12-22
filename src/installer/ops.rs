//! Windows install, upgrade, repair, uninstall, shortcut, and UAC elevation engine.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use lynxmenu_protocol::{
    APP_NAME, APP_PUBLISHER, CONTEXT_MENU_SCOPES, LYNXMENU_HANDLER_CLSID,
    REG_HANDLER_CLSID_SUBKEY, REG_HANDLER_INPROC_SUBKEY, REG_RUN_KEY, REG_RUN_VALUE_NAME,
    REG_UNINSTALL_SUBKEY,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HANDLE, HWND};
use windows::Win32::Security::{
    DuplicateTokenEx, GetTokenInformation, SecurityImpersonation, TOKEN_ADJUST_DEFAULT,
    TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_ELEVATION, TOKEN_QUERY,
    TokenElevation, TokenPrimary,
};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, IPersistFile,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WRITE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW,
    RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::System::Threading::{
    CREATE_PROCESS_LOGON_FLAGS, CreateProcessWithTokenW, GetCurrentProcess, OpenProcess,
    OpenProcessToken, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, STARTUPINFOW, TerminateProcess,
};
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop,
    FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
    IShellLinkW, SHCreateItemFromParsingName, SHGetKnownFolderPath, SIGDN_FILESYSPATH,
    ShellExecuteW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetShellWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR};

use super::{APP_VERSION, ExistingInstall, InstallOptions, InstallScope, current_exe_trailer};
use crate::registry;

const SHORTCUT_NAME: &str = "LynxMenu.lnk";

/// Validation issue for a user-selected install directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirError {
    Empty,
    Invalid,
    NotEnoughSpace,
}

/// Completion summary returned by [`run_install`].
#[derive(Clone, Debug)]
pub struct InstallDone {
    pub install_dir: PathBuf,
    pub exe_path: PathBuf,
    pub dll_locked_pending_restart: bool,
}

/// Completion summary returned by [`run_uninstall`].
#[derive(Clone, Debug)]
pub struct UninstallDone {
    pub exe_path: PathBuf,
    pub dll_locked_pending_restart: bool,
    pub needs_self_delete: bool,
}

/// Identifies a step in the visual checklist during install/uninstall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKey {
    Stop,
    Copy,
    Shortcuts,
    Registry,
    Hook,
    RemoveFiles,
    RemoveReg,
    RemoveData,
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn root_hkey(scope: InstallScope) -> HKEY {
    match scope {
        InstallScope::CurrentUser => HKEY_CURRENT_USER,
        InstallScope::AllUsers => HKEY_LOCAL_MACHINE,
    }
}

fn scope_label(scope: InstallScope) -> &'static str {
    match scope {
        InstallScope::CurrentUser => "HKCU",
        InstallScope::AllUsers => "HKLM",
    }
}

/// Returns `true` if this process is currently running with Administrator elevation.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut out_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut out_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// Quotes a single Windows CLI argument safely for `ShellExecuteW`.
fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in arg.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
            out.push('"');
            backslashes = 0;
        } else {
            out.extend(std::iter::repeat_n('\\', backslashes));
            out.push(ch);
            backslashes = 0;
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// Re-launches the current executable with UAC elevation (`runas`).
/// Prefers the outer compressed launcher when set so UAC shows `LynxMenu-Setup.exe`
/// and the temporary extraction folder can be cleaned up without racing the elevated child.
pub fn relaunch_elevated(args: &[String]) -> Result<(), String> {
    let exe = std::env::var_os("LYNXMENU_SETUP_LAUNCHER")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| "Failed to resolve current executable.".to_string())?;
    relaunch_elevated_exe(&exe, args)
}

/// Launches `exe_path` with UAC elevation (`runas`), returning `Err` if cancelled or denied.
pub fn relaunch_elevated_exe(exe_path: &Path, args: &[String]) -> Result<(), String> {
    let param_str = args
        .iter()
        .map(|a| quote_arg(a))
        .collect::<Vec<_>>()
        .join(" ");

    let verb = wide_null("runas");
    let file = wide_null(&exe_path.to_string_lossy());
    let params = wide_null(&param_str);
    let ret = unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if coinit_ok {
            CoUninitialize();
        }
        r
    };
    if ret.0 as isize > 32 {
        Ok(())
    } else {
        Err("Administrator elevation was cancelled or denied.".to_string())
    }
}

/// Default install folder for the given scope.
pub fn default_install_dir(scope: InstallScope) -> PathBuf {
    match scope {
        InstallScope::CurrentUser => {
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                PathBuf::from(local).join("Programs").join(APP_NAME)
            } else {
                PathBuf::from(r"C:\Users\Default\AppData\Local\Programs").join(APP_NAME)
            }
        }
        InstallScope::AllUsers => {
            if let Some(pf) = std::env::var_os("ProgramFiles") {
                PathBuf::from(pf).join(APP_NAME)
            } else {
                PathBuf::from(r"C:\Program Files").join(APP_NAME)
            }
        }
    }
}

/// Checks `HKLM` and `HKCU` `Uninstall\LynxMenu` for an existing installation.
pub fn detect_existing_install() -> Option<ExistingInstall> {
    for scope in [InstallScope::AllUsers, InstallScope::CurrentUser] {
        let hkey = root_hkey(scope);
        if let Some(loc) = read_reg_sz(hkey, REG_UNINSTALL_SUBKEY, Some("InstallLocation")) {
            let dir = PathBuf::from(loc.trim());
            if !dir.as_os_str().is_empty() {
                let version = read_reg_sz(hkey, REG_UNINSTALL_SUBKEY, Some("DisplayVersion"));
                return Some(ExistingInstall {
                    scope,
                    install_dir: dir,
                    version,
                });
            }
        }
    }
    None
}

/// Formats bytes as a human-friendly MB/GB string.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.0} KB", (b / KB).max(1.0))
    }
}

/// Estimates disk space required to install LynxMenu.
pub fn estimate_required_bytes() -> u64 {
    let exe_size = if let Some(t) = current_exe_trailer() {
        t.exe_end + t.dll_len
    } else {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(24 * 1024 * 1024);
        let dll = registry::hook_dll_path();
        let dll_len = std::fs::metadata(dll)
            .map(|m| m.len())
            .unwrap_or(512 * 1024);
        exe + dll_len
    };
    // Include small headroom for shortcuts/config/temp swap.
    exe_size + 2 * 1024 * 1024
}

/// Queries available free bytes on the volume containing `path` (or its closest existing ancestor).
pub fn available_disk_bytes(path: &Path) -> Option<u64> {
    let mut probe = path;
    while !probe.exists() {
        probe = probe.parent()?;
    }
    let wide = wide_null(&probe.to_string_lossy());
    let mut free_available = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            PCWSTR(wide.as_ptr()),
            Some(&raw mut free_available),
            None,
            None,
        )
    }
    .is_ok();
    ok.then_some(free_available)
}

/// Validates a target installation folder string/path.
pub fn validate_install_dir(raw: &str, required_bytes: u64) -> Result<PathBuf, DirError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DirError::Empty);
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() || path.parent().is_none() {
        return Err(DirError::Invalid);
    }
    if trimmed.chars().any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*')) {
        return Err(DirError::Invalid);
    }
    // Reject extra colons outside the drive prefix (e.g. `C:\foo:bar`).
    let after_drive = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix(r"\\"))
        .unwrap_or(trimmed);
    let colon_count = after_drive.chars().filter(|&c| c == ':').count();
    if colon_count > 1 || (colon_count == 1 && after_drive.as_bytes().get(1) != Some(&b':')) {
        return Err(DirError::Invalid);
    }
    if let Some(avail) = available_disk_bytes(&path)
        && avail < required_bytes
    {
        return Err(DirError::NotEnoughSpace);
    }
    Ok(path)
}

/// Opens a native Windows folder picker (`IFileOpenDialog` + `FOS_PICKFOLDERS`).
/// Call from a background thread so the GPUI event loop stays responsive.
pub fn pick_folder_dialog(
    owner_hwnd_raw: isize,
    title: &str,
    initial_dir: Option<&Path>,
) -> Option<PathBuf> {
    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(FOS_PICKFOLDERS | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(&HSTRING::from(title))?;

            if let Some(dir) = initial_dir
                && dir.exists()
                && let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, windows::Win32::UI::Shell::IShellItem>(
                        &HSTRING::from(dir.to_string_lossy().as_ref()),
                        None,
                    )
            {
                let _ = dialog.SetFolder(&item);
            }

            let owner = (owner_hwnd_raw != 0).then(|| HWND(owner_hwnd_raw as *mut _));
            if let Err(err) = dialog.Show(owner) {
                if err.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(err);
            }
            let item = dialog.GetResult()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?.to_string()?;
            Ok(Some(PathBuf::from(path)))
        })();

        if coinit_ok {
            CoUninitialize();
        }
        result.ok().flatten()
    }
}

/// Reads the clean `lynx-menu.exe` bytes (without any `LYNXINST` overlay trailer)
/// and the `lynxmenu_hook.dll` bytes (from overlay trailer or sibling file).
fn read_install_payload() -> Result<(Vec<u8>, Vec<u8>), String> {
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
fn write_file_replacing_locked(dest: &Path, bytes: &[u8]) -> Result<bool, String> {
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
fn remove_file_or_defer(path: &Path) -> bool {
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

/// Stops any other running `lynx-menu.exe` processes (never terminating our own PID).
pub fn stop_running_lynxmenu() -> usize {
    let my_pid = std::process::id();
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return 0;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut stopped = 0usize;
    unsafe {
        if Process32FirstW(snap, &raw mut entry).is_ok() {
            loop {
                if entry.th32ProcessID != my_pid {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if name.eq_ignore_ascii_case("lynx-menu.exe")
                        && let Ok(proc_handle) =
                            OpenProcess(PROCESS_TERMINATE, false, entry.th32ProcessID)
                    {
                        if TerminateProcess(proc_handle, 0).is_ok() {
                            stopped += 1;
                        }
                        let _ = CloseHandle(proc_handle);
                    }
                }
                if Process32NextW(snap, &raw mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    if stopped > 0 {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    stopped
}

fn known_folder_path(folder_id: &windows::core::GUID) -> Option<PathBuf> {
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

fn create_shortcut(lnk_path: &Path, target_exe: &Path, description: &str) -> Result<(), String> {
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

fn register_handler_for_scope(scope: InstallScope, dll_path: &Path) -> Result<(), String> {
    let hkey = root_hkey(scope);
    let dll_str = dll_path.to_string_lossy();
    write_reg_sz(hkey, REG_HANDLER_CLSID_SUBKEY, None, "LynxMenu Context Menu")?;
    write_reg_sz(hkey, REG_HANDLER_INPROC_SUBKEY, None, &dll_str)?;
    write_reg_sz(
        hkey,
        REG_HANDLER_INPROC_SUBKEY,
        Some("ThreadingModel"),
        "Apartment",
    )?;
    for sub in CONTEXT_MENU_SCOPES {
        write_reg_sz(hkey, sub, None, LYNXMENU_HANDLER_CLSID)?;
    }

    // For AllUsers, remove any stale per-user HKCU handler registration so HKCU never shadows
    // the fresh HKLM registration in HKCR (e.g. when upgrading from a dev/portable/per-user copy).
    if scope == InstallScope::AllUsers {
        for sub in CONTEXT_MENU_SCOPES {
            let _ = delete_reg_tree(HKEY_CURRENT_USER, sub);
        }
        let _ = delete_reg_tree(HKEY_CURRENT_USER, REG_HANDLER_CLSID_SUBKEY);
    }

    // For CurrentUser, reuse `registry::set_enabled(true)` which also sets both Win11 XAML overrides.
    // For AllUsers, we never alter TrustedInstaller ACLs under HKLM; apply HKCU override for the
    // installing user so Explorer switches immediately (other users enable on first launch).
    let _ = registry::set_enabled(true);
    Ok(())
}

fn unregister_handler_for_scope(scope: InstallScope) {
    if scope == InstallScope::CurrentUser {
        let _ = registry::uninstall_hook();
        return;
    }
    let _ = registry::set_enabled(false);
    for sub in CONTEXT_MENU_SCOPES {
        let _ = delete_reg_tree(HKEY_LOCAL_MACHINE, sub);
    }
    let _ = delete_reg_tree(HKEY_LOCAL_MACHINE, REG_HANDLER_CLSID_SUBKEY);
    // Also clean any leftover per-user override.
    let _ = registry::uninstall_hook();
}

fn sync_startup_for_scope(scope: InstallScope, exe_path: &Path, enabled: bool) -> Result<(), String> {
    let hkey = root_hkey(scope);
    if enabled {
        let cmd = registry::format_startup_command(exe_path);
        write_reg_sz(hkey, REG_RUN_KEY, Some(REG_RUN_VALUE_NAME), &cmd)?;
        // Clear any older per-user entry when installing All-Users so Windows doesn't launch twice.
        if scope == InstallScope::AllUsers {
            let _ = delete_reg_value(HKEY_CURRENT_USER, REG_RUN_KEY, REG_RUN_VALUE_NAME);
        }
        Ok(())
    } else {
        delete_reg_value(hkey, REG_RUN_KEY, REG_RUN_VALUE_NAME)
    }
}

fn register_uninstall_entry(
    scope: InstallScope,
    install_dir: &Path,
    exe_path: &Path,
    installed_bytes: u64,
) -> Result<(), String> {
    let hkey = root_hkey(scope);
    let exe_str = exe_path.to_string_lossy();
    let dir_str = install_dir.to_string_lossy();
    let uninstall_cmd = format!("\"{}\" --uninstall", exe_str);
    let quiet_uninstall_cmd = format!("\"{}\" --uninstall --silent", exe_str);
    let icon = format!("{},0", exe_str);
    let size_kb = (installed_bytes / 1024).max(1) as u32;

    write_reg_sz(hkey, REG_UNINSTALL_SUBKEY, Some("DisplayName"), APP_NAME)?;
    write_reg_sz(
        hkey,
        REG_UNINSTALL_SUBKEY,
        Some("DisplayVersion"),
        APP_VERSION,
    )?;
    write_reg_sz(
        hkey,
        REG_UNINSTALL_SUBKEY,
        Some("Publisher"),
        APP_PUBLISHER,
    )?;
    write_reg_sz(hkey, REG_UNINSTALL_SUBKEY, Some("DisplayIcon"), &icon)?;
    write_reg_sz(
        hkey,
        REG_UNINSTALL_SUBKEY,
        Some("InstallLocation"),
        &dir_str,
    )?;
    write_reg_sz(
        hkey,
        REG_UNINSTALL_SUBKEY,
        Some("UninstallString"),
        &uninstall_cmd,
    )?;
    write_reg_sz(
        hkey,
        REG_UNINSTALL_SUBKEY,
        Some("QuietUninstallString"),
        &quiet_uninstall_cmd,
    )?;
    write_reg_dword(hkey, REG_UNINSTALL_SUBKEY, "NoModify", 1)?;
    write_reg_dword(hkey, REG_UNINSTALL_SUBKEY, "NoRepair", 1)?;
    write_reg_dword(hkey, REG_UNINSTALL_SUBKEY, "EstimatedSize", size_kb)?;
    Ok(())
}

/// Executes the full installation sequence synchronously (run on a background thread).
pub fn run_install(
    opts: &InstallOptions,
    target_dir: &Path,
    mut on_progress: impl FnMut(f32, TaskKey, String),
) -> Result<InstallDone, String> {
    on_progress(0.08, TaskKey::Stop, "Checking for running LynxMenu instances…".into());
    let stopped = stop_running_lynxmenu();
    if stopped > 0 {
        on_progress(
            0.16,
            TaskKey::Stop,
            format!("Stopped {stopped} running instance(s)."),
        );
    }

    on_progress(0.28, TaskKey::Copy, "Reading installer payload…".into());
    let (exe_bytes, dll_bytes) = read_install_payload()?;

    std::fs::create_dir_all(target_dir)
        .map_err(|e| format!("Failed to create {}: {e}", target_dir.display()))?;
    cleanup_old_files(target_dir);
    let exe_path = target_dir.join("lynx-menu.exe");
    let dll_path = target_dir.join("lynxmenu_hook.dll");

    on_progress(
        0.44,
        TaskKey::Copy,
        format!("Writing {}", exe_path.display()),
    );
    let _exe_locked = write_file_replacing_locked(&exe_path, &exe_bytes)?;

    // Skip touching the hook DLL when it is byte-for-byte identical so Explorer keeps no stale mapping.
    let dll_unchanged = std::fs::read(&dll_path)
        .ok()
        .is_some_and(|existing| existing == dll_bytes);
    let dll_locked = if dll_unchanged {
        false
    } else {
        on_progress(
            0.58,
            TaskKey::Copy,
            format!("Writing {}", dll_path.display()),
        );
        write_file_replacing_locked(&dll_path, &dll_bytes)?
    };

    if opts.portable {
        // Portable updates only replace binaries in place and never add shortcuts, Run entries,
        // or Uninstall metadata. Only refresh the hook path if it already pointed into this folder.
        if opts.register_hook
            && let Some(reg_dll) = registry::registered_dll_path()
            && std::fs::canonicalize(Path::new(&reg_dll)).ok()
                == std::fs::canonicalize(&dll_path).ok()
        {
            let _ = register_handler_for_scope(InstallScope::CurrentUser, &dll_path);
        }
    } else {
        // Shortcuts
        on_progress(0.70, TaskKey::Shortcuts, "Updating shortcuts…".into());
        if opts.start_menu_shortcut
            && let Some(lnk) = start_menu_shortcut_path(opts.scope)
        {
            create_shortcut(&lnk, &exe_path, "LynxMenu — Modern Windows 11 Context Menu")?;
            on_progress(
                0.74,
                TaskKey::Shortcuts,
                format!("Created {}", lnk.display()),
            );
        }
        if opts.desktop_shortcut
            && let Some(lnk) = desktop_shortcut_path(opts.scope)
        {
            create_shortcut(&lnk, &exe_path, "LynxMenu — Modern Windows 11 Context Menu")?;
            on_progress(
                0.78,
                TaskKey::Shortcuts,
                format!("Created {}", lnk.display()),
            );
        }

        // Apps & Features + startup Run entry
        let total_bytes = (exe_bytes.len() + dll_bytes.len()) as u64;
        on_progress(
            0.84,
            TaskKey::Registry,
            format!(
                "Registering in {}\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LynxMenu",
                scope_label(opts.scope)
            ),
        );
        register_uninstall_entry(opts.scope, target_dir, &exe_path, total_bytes)?;
        sync_startup_for_scope(opts.scope, &exe_path, opts.auto_startup)?;

        // Context menu hook
        if opts.register_hook {
            on_progress(
                0.94,
                TaskKey::Hook,
                format!(
                    "Registering Explorer context menu handler ({})",
                    scope_label(opts.scope)
                ),
            );
            register_handler_for_scope(opts.scope, &dll_path)?;
        }
    }

    on_progress(
        1.0,
        TaskKey::Hook,
        format!("Installed LynxMenu v{APP_VERSION} to {}", target_dir.display()),
    );
    Ok(InstallDone {
        install_dir: target_dir.to_path_buf(),
        exe_path,
        dll_locked_pending_restart: dll_locked,
    })
}

/// Executes the full uninstallation sequence synchronously (run on a background thread).
pub fn run_uninstall(
    scope: InstallScope,
    target_dir: &Path,
    remove_data: bool,
    mut on_progress: impl FnMut(f32, TaskKey, String),
) -> Result<UninstallDone, String> {
    on_progress(0.12, TaskKey::Stop, "Stopping running LynxMenu…".into());
    stop_running_lynxmenu();

    on_progress(
        0.32,
        TaskKey::RemoveReg,
        format!("Removing {} registration and shell hook…", scope_label(scope)),
    );
    unregister_handler_for_scope(scope);
    let _ = delete_reg_value(root_hkey(scope), REG_RUN_KEY, REG_RUN_VALUE_NAME);
    let _ = delete_reg_tree(root_hkey(scope), REG_UNINSTALL_SUBKEY);
    // Clean opposite scope's Run key if present.
    let _ = delete_reg_value(HKEY_CURRENT_USER, REG_RUN_KEY, REG_RUN_VALUE_NAME);

    // Shortcuts
    for s in [InstallScope::CurrentUser, InstallScope::AllUsers] {
        if let Some(lnk) = start_menu_shortcut_path(s)
            && lnk.exists()
        {
            let _ = std::fs::remove_file(&lnk);
        }
        if let Some(lnk) = desktop_shortcut_path(s)
            && lnk.exists()
        {
            let _ = std::fs::remove_file(&lnk);
        }
    }

    on_progress(
        0.64,
        TaskKey::RemoveFiles,
        format!("Removing files from {}", target_dir.display()),
    );
    let exe_path = target_dir.join("lynx-menu.exe");
    let dll_path = target_dir.join("lynxmenu_hook.dll");
    let dll_locked = remove_file_or_defer(&dll_path);

    let current_exe = std::env::current_exe().ok();
    let running_from_target = current_exe.as_ref().is_some_and(|cur| {
        std::fs::canonicalize(cur).ok() == std::fs::canonicalize(&exe_path).ok()
    });
    let needs_self_delete = if running_from_target {
        true
    } else {
        let _ = remove_file_or_defer(&exe_path);
        false
    };

    cleanup_old_files(target_dir);

    if remove_data {
        on_progress(
            0.88,
            TaskKey::RemoveData,
            "Removing saved user configuration…".into(),
        );
        if let Some(appdata) = std::env::var_os("APPDATA") {
            let cfg_dir = PathBuf::from(appdata).join(APP_NAME);
            let _ = std::fs::remove_dir_all(&cfg_dir);
        }
        let portable_cfg = target_dir.join("config.json");
        let _ = std::fs::remove_file(portable_cfg);
        let _ = delete_reg_tree(HKEY_CURRENT_USER, lynxmenu_protocol::REG_CONFIG_KEY);
    }

    if !needs_self_delete {
        let _ = std::fs::remove_dir(target_dir);
    }

    on_progress(1.0, TaskKey::RemoveFiles, "Uninstall complete.".into());
    Ok(UninstallDone {
        exe_path,
        dll_locked_pending_restart: dll_locked,
        needs_self_delete,
    })
}

fn build_command_line(exe_path: &Path, args: &[&str]) -> String {
    let mut parts = Vec::with_capacity(1 + args.len());
    parts.push(quote_arg(&exe_path.to_string_lossy()));
    for arg in args {
        parts.push(quote_arg(arg));
    }
    parts.join(" ")
}

/// Launches `exe_path` using the desktop shell's non-elevated Medium-IL token so an elevated
/// installer never starts the resident `lynx-menu.exe` daemon as Administrator.
fn launch_deelevated(exe_path: &Path, args: &[&str]) -> bool {
    unsafe {
        let shell_hwnd = GetShellWindow();
        if shell_hwnd.is_invalid() {
            return false;
        }
        let mut shell_pid: u32 = 0;
        let _ = GetWindowThreadProcessId(shell_hwnd, Some(&raw mut shell_pid));
        if shell_pid == 0 {
            return false;
        }
        let Ok(shell_proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, shell_pid)
        else {
            return false;
        };
        let mut shell_token = HANDLE::default();
        let opened = OpenProcessToken(shell_proc, TOKEN_DUPLICATE, &raw mut shell_token).is_ok();
        let _ = CloseHandle(shell_proc);
        if !opened {
            return false;
        }

        let mut primary_token = HANDLE::default();
        let duplicated = DuplicateTokenEx(
            shell_token,
            TOKEN_ASSIGN_PRIMARY
                | TOKEN_DUPLICATE
                | TOKEN_QUERY
                | TOKEN_ADJUST_DEFAULT
                | TOKEN_ADJUST_SESSIONID,
            None,
            SecurityImpersonation,
            TokenPrimary,
            &raw mut primary_token,
        )
        .is_ok();
        let _ = CloseHandle(shell_token);
        if !duplicated {
            return false;
        }

        let exe_w = wide_null(&exe_path.to_string_lossy());
        let mut cmd_w = wide_null(&build_command_line(exe_path, args));
        let dir_w = exe_path.parent().map(|d| wide_null(&d.to_string_lossy()));
        let dir_ptr = dir_w
            .as_ref()
            .map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr()));
        let si = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut pi = PROCESS_INFORMATION::default();
        let spawned = CreateProcessWithTokenW(
            primary_token,
            CREATE_PROCESS_LOGON_FLAGS(0),
            PCWSTR(exe_w.as_ptr()),
            Some(PWSTR(cmd_w.as_mut_ptr())),
            PROCESS_CREATION_FLAGS(0),
            None,
            dir_ptr,
            &raw const si,
            &raw mut pi,
        )
        .is_ok();
        let _ = CloseHandle(primary_token);
        if spawned {
            let _ = CloseHandle(pi.hThread);
            let _ = CloseHandle(pi.hProcess);
        }
        spawned
    }
}

/// Launches the newly installed `lynx-menu.exe` detached with optional arguments.
/// De-elevates back to the desktop user's Medium-IL token when invoked from an elevated installer.
pub fn launch_installed_app_args(exe_path: &Path, args: &[&str]) {
    if !exe_path.exists() {
        return;
    }
    if is_elevated() && launch_deelevated(exe_path, args) {
        return;
    }
    let mut cmd = Command::new(exe_path);
    cmd.args(args);
    if let Some(dir) = exe_path.parent() {
        cmd.current_dir(dir);
    }
    let _ = cmd.spawn();
}

/// Launches the newly installed `lynx-menu.exe` detached.
pub fn launch_installed_app(exe_path: &Path) {
    launch_installed_app_args(exe_path, &[]);
}

fn spawn_self_delete_cmd(install_dir: &Path, exe_path: &Path, delay_pings: u32) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Pass paths through env vars + raw_arg so Rust doesn't backslash-escape quotes for cmd.exe
    // and special path characters (`&`, `%`, `!`, spaces) never break shell parsing.
    let raw = format!(
        r#"/D /C "ping -n {delay_pings} 127.0.0.1 >nul & del /f /q "%LYNX_DEL_EXE%" & rmdir "%LYNX_DEL_DIR%"""#
    );
    Command::new("cmd.exe")
        .current_dir(std::env::temp_dir())
        .env("LYNX_DEL_EXE", exe_path)
        .env("LYNX_DEL_DIR", install_dir)
        .raw_arg(raw)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

/// Schedules deletion of the running `lynx-menu.exe` and its folder right after exit.
pub fn schedule_self_delete(install_dir: &Path, exe_path: &Path) {
    let _ = spawn_self_delete_cmd(install_dir, exe_path, 3);
}

fn read_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>) -> Option<String> {
    let subkey_w = wide_null(subkey);
    let name_w = value_name.map(wide_null);
    let name_ptr = name_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let mut size: u32 = 0;
    let first = unsafe {
        RegGetValueW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            name_ptr,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&raw mut size),
        )
    };
    if first.is_err() || size < 2 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize).div_ceil(2)];
    let second = unsafe {
        RegGetValueW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            name_ptr,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if second.is_err() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let text = String::from_utf16_lossy(&buf[..len]);
    (!text.trim().is_empty()).then_some(text)
}

fn write_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let mut hkey = Default::default();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &raw mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Failed to open registry key {subkey}: {status:?}"));
    }
    let name_w = value_name.map(wide_null);
    let name_ptr = name_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let data_w = wide_null(data);
    let bytes = unsafe {
        std::slice::from_raw_parts(data_w.as_ptr().cast::<u8>(), data_w.len() * size_of::<u16>())
    };
    let set = unsafe { RegSetValueExW(hkey, name_ptr, None, REG_SZ, Some(bytes)) };
    let _ = unsafe { RegCloseKey(hkey) };
    if set.is_ok() {
        Ok(())
    } else {
        Err(format!("Failed to write {subkey}: {set:?}"))
    }
}

fn write_reg_dword(root: HKEY, subkey: &str, value_name: &str, data: u32) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let value_w = wide_null(value_name);
    let mut hkey = Default::default();
    let status = unsafe {
        RegCreateKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &raw mut hkey,
            None,
        )
    };
    if status.is_err() {
        return Err(format!("Failed to open registry key {subkey}: {status:?}"));
    }
    let bytes = data.to_le_bytes();
    let set = unsafe { RegSetValueExW(hkey, PCWSTR(value_w.as_ptr()), None, REG_DWORD, Some(&bytes)) };
    let _ = unsafe { RegCloseKey(hkey) };
    if set.is_ok() {
        Ok(())
    } else {
        Err(format!("Failed to write {value_name}: {set:?}"))
    }
}

fn delete_reg_tree(root: HKEY, subkey: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let status = unsafe { RegDeleteTreeW(root, PCWSTR(subkey_w.as_ptr())) };
    if status.is_ok() || status.0 == 2 {
        Ok(())
    } else {
        Err(format!("Failed to delete {subkey}: {status:?}"))
    }
}

fn delete_reg_value(root: HKEY, subkey: &str, value_name: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let mut hkey = Default::default();
    let open = unsafe {
        RegOpenKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            None,
            KEY_SET_VALUE,
            &raw mut hkey,
        )
    };
    if open.0 == 2 {
        return Ok(());
    }
    if open.is_err() {
        return Err(format!("Failed to open {subkey}: {open:?}"));
    }
    let value_w = wide_null(value_name);
    let del = unsafe { RegDeleteValueW(hkey, PCWSTR(value_w.as_ptr())) };
    let _ = unsafe { RegCloseKey(hkey) };
    if del.is_ok() || del.0 == 2 {
        Ok(())
    } else {
        Err(format!("Failed to delete {value_name}: {del:?}"))
    }
}

#[cfg(test)]
mod tests {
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
}
