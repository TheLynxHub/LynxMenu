use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use lynxmenu_protocol::{
    CONTEXT_MENU_SCOPES, LYNXMENU_HANDLER_CLSID, PIPE_NAME, REG_ADAPT_ACCENT_VALUE,
    REG_AUTO_STARTUP_VALUE, REG_CLOSE_TO_TRAY_VALUE, REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE,
    REG_EDIT_BOX_MENU_VALUE, REG_ENABLED_VALUE, REG_HANDLER_CLSID_SUBKEY,
    REG_TASKBAR_HOVER_PREVIEW_VALUE,
    REG_HANDLER_INPROC_SUBKEY,
    REG_MENU_DENSITY_VALUE, REG_RUN_KEY, REG_RUN_VALUE_NAME, REG_START_IN_TRAY_VALUE,
    REG_TASKBAR_MENU_VALUE, REG_THEME_MODE_VALUE, REG_WIN11_MENU_KEYS,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE,
    KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW,
    RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetShellWindow, GetWindowThreadProcessId, SW_SHOWNORMAL,
};
use windows::core::{PCWSTR, PWSTR};

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Path to `lynxmenu_hook.dll`, expected right next to `lynx-menu.exe`.
pub fn hook_dll_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("lynxmenu_hook.dll")))
        .unwrap_or_else(|| PathBuf::from("lynxmenu_hook.dll"))
}

fn read_first_subkey(root: HKEY, subkey: &str) -> Option<String> {
    let subkey_w = wide_null(subkey);
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), None, KEY_READ, &raw mut hkey) }
        .is_err()
    {
        return None;
    }
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    let res = unsafe {
        RegEnumKeyExW(
            hkey,
            0,
            Some(PWSTR(buf.as_mut_ptr())),
            &raw mut len,
            None,
            None,
            None,
            None,
        )
    };
    let _ = unsafe { RegCloseKey(hkey) };
    res.is_ok()
        .then(|| String::from_utf16_lossy(&buf[..len as usize]))
        .filter(|s| !s.is_empty())
}

fn resolve_display_text(pkg: &str, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let resolved = if let Some(res_name) = trimmed.strip_prefix("ms-resource:") {
        let direct = crate::shell_new::resolve_indirect(&format!("@{{{pkg}?{trimmed}}}"));
        if !direct.starts_with('@') && !direct.trim().is_empty() {
            direct
        } else {
            let pkg_id = pkg.split('_').next().unwrap_or(pkg);
            let res_key = res_name.trim_start_matches('/');
            let qualified = if res_key.contains('/') {
                format!("@{{{pkg}?ms-resource://{pkg_id}/{res_key}}}")
            } else {
                format!("@{{{pkg}?ms-resource://{pkg_id}/Resources/{res_key}}}")
            };
            crate::shell_new::resolve_indirect(&qualified)
        }
    } else if trimmed.starts_with('@') {
        crate::shell_new::resolve_indirect(trimmed)
    } else {
        trimmed.to_string()
    };
    (!resolved.is_empty()
        && !resolved.starts_with('@')
        && !resolved.starts_with("ms-resource:"))
        .then_some(resolved)
}

fn clean_package_name(pkg: &str) -> String {
    let id = pkg.split('_').next().unwrap_or(pkg);
    id.rsplit_once('.')
        .map(|(_, app)| app)
        .filter(|app| !app.is_empty())
        .unwrap_or(id)
        .to_string()
}

/// Resolves a shell extension CLSID's friendly name (checking both classic `HKCR\CLSID` and
/// Windows 11 MSIX `HKCR\PackagedCom\ClassIndex`) and whether it is a packaged/local server.
pub fn describe_clsid(clsid: &str) -> (String, bool) {
    let base = format!(r"CLSID\{clsid}");
    let inproc = read_reg_default_sz(HKEY_CLASSES_ROOT, &format!(r"{base}\InprocServer32"));
    let local = read_reg_default_sz(HKEY_CLASSES_ROOT, &format!(r"{base}\LocalServer32"));
    let classic_name = read_reg_default_sz(HKEY_CLASSES_ROOT, &base)
        .and_then(|s| resolve_display_text("", &s));
    if let Some(name) = classic_name {
        return (name, inproc.is_none() && local.is_some());
    }
    if let Some(file_name) = inproc
        .as_deref()
        .or(local.as_deref())
        .and_then(|p| Path::new(p).file_name())
        .map(|f| f.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
    {
        return (file_name, inproc.is_none() && local.is_some());
    }

    // Windows 11 packaged / MSIX IExplorerCommand extensions live under PackagedCom\ClassIndex.
    if let Some(pkg) = read_first_subkey(HKEY_CLASSES_ROOT, &format!(r"PackagedCom\ClassIndex\{clsid}"))
    {
        let pkg_key = format!(
            r"Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\{pkg}"
        );
        let display = read_reg_sz(HKEY_CLASSES_ROOT, &pkg_key, Some("DisplayName"))
            .and_then(|raw| resolve_display_text(&pkg, &raw));
        let name = display
            .or_else(|| {
                let class_key = format!(r"PackagedCom\Package\{pkg}\Class\{clsid}");
                read_reg_sz(HKEY_CLASSES_ROOT, &class_key, Some("DllPath"))
                    .and_then(|p| Path::new(&p).file_name().map(|f| f.to_string_lossy().into_owned()))
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| clean_package_name(&pkg));
        return (name, true);
    }

    (clsid.to_string(), false)
}

/// Returns the currently registered LynxMenu handler DLL path under HKCU or HKLM, if any.
pub fn registered_dll_path() -> Option<String> {
    select_registered_dll_path(
        read_reg_default_sz(HKEY_CURRENT_USER, REG_HANDLER_INPROC_SUBKEY),
        read_reg_default_sz(HKEY_LOCAL_MACHINE, REG_HANDLER_INPROC_SUBKEY),
    )
}

fn select_registered_dll_path(hkcu: Option<String>, hklm: Option<String>) -> Option<String> {
    hkcu.or(hklm)
}

fn read_reg_default_sz(root: HKEY, subkey: &str) -> Option<String> {
    read_reg_sz(root, subkey, None)
}

fn read_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>) -> Option<String> {
    let subkey = wide_null(subkey);
    let value_w = value_name.map(wide_null);
    let value_ptr = value_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let mut size: u32 = 0;
    let first = unsafe {
        RegGetValueW(
            root,
            PCWSTR(subkey.as_ptr()),
            value_ptr,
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
            PCWSTR(subkey.as_ptr()),
            value_ptr,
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
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

fn hkcu_key_exists(subkey: &str) -> bool {
    let subkey_w = wide_null(subkey);
    let mut hkey = Default::default();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            None,
            KEY_READ,
            &raw mut hkey,
        )
    };
    if status.is_ok() {
        let _ = unsafe { RegCloseKey(hkey) };
        true
    } else {
        false
    }
}

fn has_handler_registered() -> bool {
    registered_dll_path().is_some_and(|p| Path::new(&p).exists())
}

fn has_win11_classic_override() -> bool {
    REG_WIN11_MENU_KEYS
        .iter()
        .all(|(_, inproc)| hkcu_key_exists(inproc))
}

/// Adds or removes the HKCU empty `InprocServer32` overrides for Windows 11's modern XAML menu CLSIDs.
fn set_win11_classic_override(enable: bool) -> Result<(), String> {
    for &(clsid_key, inproc_key) in REG_WIN11_MENU_KEYS {
        delete_hkcu_tree(clsid_key)?;
        if enable {
            write_hkcu_sz(inproc_key, None, "")?;
        }
    }
    Ok(())
}

/// Removes any stale HKCU classic-menu overrides so `Ctrl+Right-Click` opens Windows 11's modern
/// XAML menu (LynxMenu intercepts dynamically via `shell32.dll` / `windows.storage.dll` hooks).
pub fn sync_win11_classic_override(active: bool) -> Result<(), String> {
    if !has_handler_registered() {
        return Ok(());
    }
    // On first launch after a machine-wide (All Users) install by another account, `Enabled` has
    // never been written for this user yet (None, vs explicitly paused Some(0)) — enable cleanly.
    if active && read_hkcu_dword(REG_CONFIG_KEY, REG_ENABLED_VALUE).is_none() {
        return set_enabled(true);
    }
    set_win11_classic_override(false)
}

pub fn is_hook_installed() -> bool {
    has_handler_registered()
}

/// Installs the per-user HKCU registration (no Administrator elevation required):
/// 1. Registers LynxMenu's own ContextMenuHandler CLSID so Explorer loads `lynxmenu_hook.dll`
///    automatically on the first right-click on files, folders, drives, or desktop.
/// 2. Enables LynxMenu and sets both Windows 11 modern context menu CLSIDs' `InprocServer32`
///    to `""` so Explorer uses the fast `TrackPopupMenuEx` pipeline instead of its XAML flyout.
pub fn install_hook() -> Result<PathBuf, String> {
    let dll = hook_dll_path();
    if !dll.exists() {
        return Err(format!(
            "Hook DLL not found at {}. Run `cargo build --workspace` first.",
            dll.display()
        ));
    }

    // 1. Register LynxMenu's own shell extension CLSID pointing to our hook DLL.
    let dll_str = dll.to_string_lossy();
    write_hkcu_sz(REG_HANDLER_CLSID_SUBKEY, None, "LynxMenu Context Menu")?;
    write_hkcu_sz(REG_HANDLER_INPROC_SUBKEY, None, &dll_str)?;
    write_hkcu_sz(REG_HANDLER_INPROC_SUBKEY, Some("ThreadingModel"), "Apartment")?;

    // 2. Attach handler to files, folders, backgrounds, desktop, and drives.
    for scope in CONTEXT_MENU_SCOPES {
        write_hkcu_sz(scope, None, LYNXMENU_HANDLER_CLSID)?;
    }

    // 3. Enable LynxMenu and switch Explorer to the TrackPopupMenuEx pipeline.
    set_enabled(true)?;
    Ok(dll)
}

/// Removes all per-user HKCU LynxMenu keys, restoring the default Windows 11 menu.
pub fn uninstall_hook() -> Result<(), String> {
    let _ = set_enabled(false);
    for scope in CONTEXT_MENU_SCOPES {
        delete_hkcu_tree(scope)?;
    }
    delete_hkcu_tree(REG_HANDLER_CLSID_SUBKEY)?;
    set_win11_classic_override(false)?;
    Ok(())
}

fn delete_hkcu_tree(subkey: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let status = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey_w.as_ptr())) };
    // ERROR_FILE_NOT_FOUND (2) is fine — already removed.
    if status.is_ok() || status.0 == 2 {
        Ok(())
    } else {
        Err(format!("Failed to delete HKCU\\{subkey}: {:?}", status))
    }
}

fn read_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
    let subkey = wide_null(subkey);
    let value = wide_null(value_name);
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&raw mut size),
        )
    };
    status.is_ok().then_some(data)
}

fn write_hkcu_dword(subkey: &str, value_name: &str, data: u32) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let value_w = wide_null(value_name);
    let mut hkey = Default::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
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
        return Err(format!("Failed to open HKCU\\{subkey}: {:?}", status));
    }

    let bytes = data.to_le_bytes();
    let set_status = unsafe {
        RegSetValueExW(hkey, PCWSTR(value_w.as_ptr()), None, REG_DWORD, Some(&bytes))
    };
    let _ = unsafe { RegCloseKey(hkey) };

    if set_status.is_ok() {
        Ok(())
    } else {
        Err(format!("Failed to write {value_name}: {:?}", set_status))
    }
}

pub use crate::config::{MenuDensity, ThemePreference};

pub fn is_enabled() -> bool {
    read_hkcu_dword(REG_CONFIG_KEY, REG_ENABLED_VALUE).is_some_and(|v| v != 0)
}

/// Reads any legacy `HKCU\Software\LynxMenu` preference DWORDs for first-run `config.json` migration.
pub fn read_legacy_preferences() -> crate::config::LegacyRegistryPrefs {
    crate::config::LegacyRegistryPrefs {
        theme: read_hkcu_dword(REG_CONFIG_KEY, REG_THEME_MODE_VALUE)
            .map(ThemePreference::from_reg_dword),
        adapt_accent: read_hkcu_dword(REG_CONFIG_KEY, REG_ADAPT_ACCENT_VALUE).map(|v| v != 0),
        menu_density: read_hkcu_dword(REG_CONFIG_KEY, REG_MENU_DENSITY_VALUE)
            .map(MenuDensity::from_reg_dword),
        taskbar_menus: read_hkcu_dword(REG_CONFIG_KEY, REG_TASKBAR_MENU_VALUE).map(|v| v != 0),
        auto_startup: read_hkcu_dword(REG_CONFIG_KEY, REG_AUTO_STARTUP_VALUE).map(|v| v != 0),
        start_in_tray: read_hkcu_dword(REG_CONFIG_KEY, REG_START_IN_TRAY_VALUE).map(|v| v != 0),
        close_to_tray: read_hkcu_dword(REG_CONFIG_KEY, REG_CLOSE_TO_TRAY_VALUE).map(|v| v != 0),
        debug_logging: read_hkcu_dword(REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE).map(|v| v != 0),
    }
}

/// Mirrors `debug_logging` to `HKCU\Software\LynxMenu\DebugLog` so `lynxmenu_hook.dll`
/// inside `explorer.exe` can read it without touching `config.json`.
pub fn sync_debug_logging(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE, u32::from(enabled))
}

/// Mirrors `edit_box_menus` to `HKCU\Software\LynxMenu\EditBoxMenus` so `lynxmenu_hook.dll`
/// inside `explorer.exe` can read it without touching `config.json`.
pub fn sync_edit_box_menus(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_EDIT_BOX_MENU_VALUE, u32::from(enabled))
}

/// Mirrors `taskbar_hover_preview` to `HKCU\Software\LynxMenu\TaskbarHoverPreview` so
/// `lynxmenu_hook.dll` inside `explorer.exe` blocks Windows' hover flyout before it paints.
pub fn sync_taskbar_hover_preview(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(
        REG_CONFIG_KEY,
        REG_TASKBAR_HOVER_PREVIEW_VALUE,
        u32::from(enabled),
    )
}

pub fn debug_log_path() -> PathBuf {
    std::env::temp_dir().join("lynxmenu_hook.log")
}

pub fn debug_log_size() -> Option<u64> {
    std::fs::metadata(debug_log_path()).ok().map(|m| m.len())
}

pub fn clear_debug_log() -> Result<(), String> {
    let path = debug_log_path();
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed to clear log: {err}")),
    }
}

pub fn open_debug_log() -> Result<(), String> {
    let path = debug_log_path();
    if !path.exists() {
        std::fs::write(&path, "").map_err(|e| format!("Failed to create log file: {e}"))?;
    }
    let op = wide_null("open");
    let file = wide_null(&path.to_string_lossy());
    let ret = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if ret.0 as isize > 32 {
        Ok(())
    } else {
        Err(format!("Failed to open {}", path.display()))
    }
}



/// Read-only check for whether any running `explorer.exe` process has `lynxmenu_hook.dll` loaded.
pub fn is_explorer_hook_loaded() -> bool {
    let Ok(proc_snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return false;
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = false;
    if unsafe { Process32FirstW(proc_snap, &raw mut entry) }.is_ok() {
        loop {
            let name_len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let exe = String::from_utf16_lossy(&entry.szExeFile[..name_len]);
            if exe.eq_ignore_ascii_case("explorer.exe")
                && process_has_module(entry.th32ProcessID, "lynxmenu_hook.dll")
            {
                found = true;
                break;
            }
            if unsafe { Process32NextW(proc_snap, &raw mut entry) }.is_err() {
                break;
            }
        }
    }
    let _ = unsafe { CloseHandle(proc_snap) };
    found
}

fn process_has_module(pid: u32, needle: &str) -> bool {
    let Ok(mod_snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) }) else {
        return false;
    };
    let mut entry = MODULEENTRY32W {
        dwSize: size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = false;
    if unsafe { Module32FirstW(mod_snap, &raw mut entry) }.is_ok() {
        loop {
            let len = entry
                .szModule
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szModule.len());
            let module = String::from_utf16_lossy(&entry.szModule[..len]);
            if module.eq_ignore_ascii_case(needle) {
                found = true;
                break;
            }
            if unsafe { Module32NextW(mod_snap, &raw mut entry) }.is_err() {
                break;
            }
        }
    }
    let _ = unsafe { CloseHandle(mod_snap) };
    found
}

#[derive(Clone, Debug)]
pub struct DiagnosticsSnapshot {
    pub hook_dll_path: PathBuf,
    pub hook_dll_exists: bool,
    pub registered_dll_path: Option<String>,
    pub registered_path_matches: bool,
    pub win11_override_active: bool,
    pub explorer_hook_loaded: bool,
    pub pipe_name: &'static str,
    pub debug_log_bytes: Option<u64>,
    pub accent_palette: Option<WindowsAccentPalette>,
}

/// Collects a read-only snapshot of LynxMenu's shell hook, registry, Explorer module, and log state.
pub fn collect_diagnostics() -> DiagnosticsSnapshot {
    let hook_dll_path = hook_dll_path();
    let hook_dll_exists = hook_dll_path.exists();
    let registered_dll_path = registered_dll_path();
    let registered_path_matches = registered_dll_path
        .as_deref()
        .is_some_and(|reg| Path::new(reg).eq(&hook_dll_path));
    DiagnosticsSnapshot {
        hook_dll_path,
        hook_dll_exists,
        registered_dll_path,
        registered_path_matches,
        win11_override_active: has_win11_classic_override(),
        explorer_hook_loaded: is_explorer_hook_loaded(),
        pipe_name: PIPE_NAME,
        debug_log_bytes: debug_log_size(),
        accent_palette: windows_accent_palette(),
    }
}

pub const AUTOSTART_ARG: &str = "--autostart";

pub(crate) fn format_startup_command(exe_path: &Path) -> String {
    format!("\"{}\" {AUTOSTART_ARG}", exe_path.display())
}

fn startup_command_target_exists(cmd: &str) -> bool {
    let trimmed = cmd.trim();
    let exe = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    !exe.is_empty() && Path::new(exe).exists()
}

fn has_live_hklm_startup_entry() -> bool {
    read_reg_sz(HKEY_LOCAL_MACHINE, REG_RUN_KEY, Some(REG_RUN_VALUE_NAME))
        .is_some_and(|cmd| startup_command_target_exists(&cmd))
}

pub fn sync_auto_startup(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve current executable path: {e}"))?;
        // Avoid adding a duplicate HKCU Run entry when an All-Users HKLM entry already exists.
        if has_live_hklm_startup_entry() {
            let _ = delete_hkcu_value(REG_RUN_KEY, REG_RUN_VALUE_NAME);
            return Ok(());
        }
        let cmd = format_startup_command(&exe);
        write_hkcu_sz(REG_RUN_KEY, Some(REG_RUN_VALUE_NAME), &cmd)
    } else {
        delete_hkcu_value(REG_RUN_KEY, REG_RUN_VALUE_NAME)
    }
}

fn decode_abgr_rgb(raw: u32) -> (u8, u8, u8) {
    (
        (raw & 0xFF) as u8,
        ((raw >> 8) & 0xFF) as u8,
        ((raw >> 16) & 0xFF) as u8,
    )
}

fn decode_argb_rgb(raw: u32) -> (u8, u8, u8) {
    (
        ((raw >> 16) & 0xFF) as u8,
        ((raw >> 8) & 0xFF) as u8,
        (raw & 0xFF) as u8,
    )
}

/// Windows 11 `AccentPalette` stops used for Acrylic menu tinting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowsAccentPalette {
    /// `SystemAccentColorLight3` (`AccentPalette[0]`) for light mode glass tint.
    pub light: (u8, u8, u8),
    /// `SystemAccentColorDark2` (`AccentPalette[5]`) for dark mode glass tint.
    pub dark: (u8, u8, u8),
    /// `SystemAccentColorLight1` (`AccentPalette[2]`) for text/hotkey hints on dark glass.
    pub hint_light: (u8, u8, u8),
    /// `SystemAccentColorDark1` (`AccentPalette[4]`) for text/hotkey hints on light glass.
    pub hint_dark: (u8, u8, u8),
}

impl WindowsAccentPalette {
    /// Derives light/dark glass and contrast-adjusted hint stops from a custom RGB color.
    pub fn from_rgb([r, g, b]: [u8; 3]) -> Self {
        let mix = |target: u8, t: f32| -> (u8, u8, u8) {
            let ch = |c: u8| ((f32::from(c) * (1.0 - t)) + (f32::from(target) * t)).round() as u8;
            (ch(r), ch(g), ch(b))
        };
        Self {
            light: mix(255, 0.65),
            dark: (r, g, b),
            hint_light: mix(255, 0.30),
            hint_dark: mix(0, 0.25),
        }
    }
}

fn read_hkcu_binary(subkey: &str, value_name: &str, buf: &mut [u8]) -> Option<usize> {
    let subkey = wide_null(subkey);
    let value = wide_null(value_name);
    let mut size: u32 = buf.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_BINARY,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    status.is_ok().then_some(size as usize)
}

/// Reads Windows 11's precomputed `AccentPalette` (`Light3` & `Dark2`), falling back to DWM `AccentColor`.
pub fn windows_accent_palette() -> Option<WindowsAccentPalette> {
    const ACCENT_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
    let mut buf = [0u8; 32];
    if let Some(len) = read_hkcu_binary(ACCENT_KEY, "AccentPalette", &mut buf)
        && len >= 24
    {
        return Some(WindowsAccentPalette {
            light: (buf[0], buf[1], buf[2]),
            dark: (buf[20], buf[21], buf[22]),
            hint_light: (buf[8], buf[9], buf[10]),
            hint_dark: (buf[16], buf[17], buf[18]),
        });
    }

    const DWM_KEY: &str = r"Software\Microsoft\Windows\DWM";
    let base = read_hkcu_dword(DWM_KEY, "AccentColor")
        .map(decode_abgr_rgb)
        .or_else(|| read_hkcu_dword(DWM_KEY, "ColorizationColor").map(decode_argb_rgb))?;
    Some(WindowsAccentPalette {
        light: base,
        dark: base,
        hint_light: base,
        hint_dark: base,
    })
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_ENABLED_VALUE, u32::from(enabled))?;
    // Keep HKCU Win11 XAML CLSIDs clean so Ctrl+Right-Click and pausing always show the modern
    // Windows 11 menu; LynxMenu toggles dynamically in-memory inside explorer.exe.
    set_win11_classic_override(false)?;
    Ok(())
}

fn current_shell_pid() -> u32 {
    let hwnd = unsafe { GetShellWindow() };
    if hwnd.is_invalid() {
        return 0;
    }
    let mut pid: u32 = 0;
    let _ = unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid
}

/// Restarts `explorer.exe` so Explorer picks up a freshly installed or uninstalled registration.
pub fn restart_explorer() -> Result<(), String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let old_pid = current_shell_pid();
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "explorer.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    // Winlogon auto-restarts explorer.exe at Medium IL when AutoRestartShell == 1.
    // Wait briefly for the new shell window so we don't spawn a duplicate or elevated Explorer.
    for _ in 0..16 {
        std::thread::sleep(std::time::Duration::from_millis(150));
        let pid = current_shell_pid();
        if pid != 0 && pid != old_pid {
            return Ok(());
        }
    }
    Command::new("explorer.exe")
        .spawn()
        .map_err(|e| format!("Failed to launch explorer.exe: {e}"))?;
    Ok(())
}

fn delete_hkcu_value(subkey: &str, value_name: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let mut hkey = Default::default();
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey_w.as_ptr()),
            None,
            KEY_SET_VALUE,
            &raw mut hkey,
        )
    };
    if open_status.0 == 2 {
        return Ok(());
    }
    if open_status.is_err() {
        return Err(format!("Failed to open HKCU\\{subkey}: {:?}", open_status));
    }

    let value_w = wide_null(value_name);
    let del_status = unsafe { RegDeleteValueW(hkey, PCWSTR(value_w.as_ptr())) };
    let _ = unsafe { RegCloseKey(hkey) };
    if del_status.is_ok() || del_status.0 == 2 {
        Ok(())
    } else {
        Err(format!("Failed to delete {value_name}: {:?}", del_status))
    }
}

fn write_hkcu_sz(subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let mut hkey = Default::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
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
        return Err(format!("Failed to create HKCU\\{subkey}: {:?}", status));
    }

    let name_w = value_name.map(wide_null);
    let name_ptr = name_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let data_w = wide_null(data);
    let bytes = unsafe {
        std::slice::from_raw_parts(data_w.as_ptr().cast::<u8>(), data_w.len() * size_of::<u16>())
    };

    let set_status = unsafe { RegSetValueExW(hkey, name_ptr, None, REG_SZ, Some(bytes)) };
    let _ = unsafe { RegCloseKey(hkey) };

    if set_status.is_ok() {
        Ok(())
    } else {
        Err(format!("Failed to write HKCU\\{subkey}: {:?}", set_status))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn startup_command_quotes_executable_path_and_adds_autostart_arg() {
        use std::path::Path;
        assert_eq!(
            super::format_startup_command(Path::new(r"C:\Program Files\LynxMenu\lynx-menu.exe")),
            "\"C:\\Program Files\\LynxMenu\\lynx-menu.exe\" --autostart"
        );
    }

    #[test]
    fn startup_command_target_exists_parses_quoted_and_unquoted_paths() {
        let exe = std::env::current_exe().unwrap();
        assert!(super::startup_command_target_exists(&format!(
            "\"{}\" --autostart",
            exe.display()
        )));
        assert!(super::startup_command_target_exists(&exe.display().to_string()));
        assert!(!super::startup_command_target_exists(
            r#""C:\definitely-missing-lynxmenu-dir\lynx-menu.exe" --autostart"#
        ));
        assert!(!super::startup_command_target_exists("   "));
    }

    #[test]
    fn clean_package_name_strips_publisher_and_version() {
        assert_eq!(
            super::clean_package_name(
                "Microsoft.WindowsTerminal_1.25.3521.0_x64__8wekyb3d8bbwe"
            ),
            "WindowsTerminal"
        );
        assert_eq!(
            super::clean_package_name("ZedIndustries.Zed_1.0.0.0_neutral__japxn1gcva8rg"),
            "Zed"
        );
    }

    #[test]
    fn describes_real_packaged_com_clsid_if_present() {
        let (name, is_local) = super::describe_clsid("{6A1F6B13-3B82-48A1-9E06-7BB0A6D0BFFD}");
        if name != "{6A1F6B13-3B82-48A1-9E06-7BB0A6D0BFFD}" {
            assert!(is_local);
            assert!(!name.starts_with('{'));
            assert!(!name.starts_with("ms-resource:"));
        }
        // Check Windows Terminal resource resolution when installed.
        let (wt, is_local) = super::describe_clsid("{9F156763-7844-4DC4-B2B1-901F640F5155}");
        if wt != "{9F156763-7844-4DC4-B2B1-901F640F5155}" {
            assert!(is_local);
            assert_eq!(wt, "Windows Terminal");
        }
    }

    #[test]
    fn registered_dll_path_prefers_hkcu_and_falls_back_to_hklm() {
        assert_eq!(
            super::select_registered_dll_path(
                Some(r"C:\Users\Me\lynxmenu_hook.dll".into()),
                Some(r"C:\Program Files\LynxMenu\lynxmenu_hook.dll".into()),
            ),
            Some(r"C:\Users\Me\lynxmenu_hook.dll".into())
        );
        assert_eq!(
            super::select_registered_dll_path(
                None,
                Some(r"C:\Program Files\LynxMenu\lynxmenu_hook.dll".into()),
            ),
            Some(r"C:\Program Files\LynxMenu\lynxmenu_hook.dll".into())
        );
        assert_eq!(super::select_registered_dll_path(None, None), None);
    }
}
