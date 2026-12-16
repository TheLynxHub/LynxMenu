use std::path::{Path, PathBuf};
use std::process::Command;

use lynxmenu_protocol::{
    CONTEXT_MENU_SCOPES, LYNXMENU_HANDLER_CLSID, PIPE_NAME, REG_ADAPT_ACCENT_VALUE,
    REG_AUTO_STARTUP_VALUE, REG_CLOSE_TO_TRAY_VALUE, REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE,
    REG_ENABLED_VALUE, REG_HANDLER_CLSID_SUBKEY, REG_HANDLER_INPROC_SUBKEY,
    REG_MENU_DENSITY_VALUE, REG_RUN_KEY, REG_RUN_VALUE_NAME, REG_START_IN_TRAY_VALUE,
    REG_TASKBAR_MENU_VALUE, REG_THEME_MODE_VALUE, REG_WIN11_MENU_KEYS,
};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE,
    REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegDeleteTreeW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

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

/// Returns the currently registered LynxMenu handler DLL path under HKCU, if any.
pub fn registered_dll_path() -> Option<String> {
    let subkey = wide_null(REG_HANDLER_INPROC_SUBKEY);
    let mut size: u32 = 0;
    let first = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR::null(),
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
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR::null(),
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

pub fn is_hook_installed() -> bool {
    has_handler_registered() && (!is_enabled() || has_win11_classic_override())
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn from_reg_dword(value: u32) -> Self {
        match value {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn to_reg_dword(self) -> u32 {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }
}

pub fn is_enabled() -> bool {
    read_hkcu_dword(REG_CONFIG_KEY, REG_ENABLED_VALUE).is_some_and(|v| v != 0)
}

pub fn theme_preference() -> ThemePreference {
    read_hkcu_dword(REG_CONFIG_KEY, REG_THEME_MODE_VALUE)
        .map(ThemePreference::from_reg_dword)
        .unwrap_or_default()
}

pub fn set_theme_preference(pref: ThemePreference) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_THEME_MODE_VALUE, pref.to_reg_dword())
}

pub fn adapt_accent_color() -> bool {
    read_hkcu_dword(REG_CONFIG_KEY, REG_ADAPT_ACCENT_VALUE).is_some_and(|v| v != 0)
}

pub fn set_adapt_accent_color(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_ADAPT_ACCENT_VALUE, u32::from(enabled))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuDensity {
    #[default]
    Standard,
    Compact,
}

impl MenuDensity {
    pub fn from_reg_dword(value: u32) -> Self {
        match value {
            1 => Self::Compact,
            _ => Self::Standard,
        }
    }

    pub fn to_reg_dword(self) -> u32 {
        match self {
            Self::Standard => 0,
            Self::Compact => 1,
        }
    }

    pub fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }
}

pub fn menu_density() -> MenuDensity {
    read_hkcu_dword(REG_CONFIG_KEY, REG_MENU_DENSITY_VALUE)
        .map(MenuDensity::from_reg_dword)
        .unwrap_or_default()
}

pub fn set_menu_density(density: MenuDensity) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_MENU_DENSITY_VALUE, density.to_reg_dword())
}

pub fn taskbar_menus() -> bool {
    read_hkcu_bool_default_true(REG_TASKBAR_MENU_VALUE)
}

pub fn set_taskbar_menus(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_TASKBAR_MENU_VALUE, u32::from(enabled))
}

pub fn debug_logging() -> bool {
    read_hkcu_dword(REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE).is_some_and(|v| v != 0)
}

pub fn set_debug_logging(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE, u32::from(enabled))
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

/// Resets user preferences (appearance, density, tray, taskbar, and debug logging) to defaults
/// without uninstalling the Explorer shell hook.
pub fn reset_preferences() -> Result<(), String> {
    set_theme_preference(ThemePreference::System)?;
    set_adapt_accent_color(false)?;
    set_menu_density(MenuDensity::Standard)?;
    set_taskbar_menus(true)?;
    set_start_in_tray(true)?;
    set_close_to_tray(true)?;
    set_debug_logging(false)?;
    Ok(())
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

fn read_hkcu_bool_default_true(value_name: &str) -> bool {
    read_hkcu_dword(REG_CONFIG_KEY, value_name).is_none_or(|v| v != 0)
}

fn format_startup_command(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

fn sync_auto_startup(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve current executable path: {e}"))?;
        let cmd = format_startup_command(&exe);
        write_hkcu_sz(REG_RUN_KEY, Some(REG_RUN_VALUE_NAME), &cmd)
    } else {
        delete_hkcu_value(REG_RUN_KEY, REG_RUN_VALUE_NAME)
    }
}

pub fn auto_startup() -> bool {
    read_hkcu_bool_default_true(REG_AUTO_STARTUP_VALUE)
}

pub fn set_auto_startup(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_AUTO_STARTUP_VALUE, u32::from(enabled))?;
    sync_auto_startup(enabled)
}

pub fn sync_auto_startup_if_enabled() {
    if auto_startup() {
        let _ = sync_auto_startup(true);
    }
}

pub fn start_in_tray() -> bool {
    read_hkcu_bool_default_true(REG_START_IN_TRAY_VALUE)
}

pub fn set_start_in_tray(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_START_IN_TRAY_VALUE, u32::from(enabled))
}

pub fn close_to_tray() -> bool {
    read_hkcu_bool_default_true(REG_CLOSE_TO_TRAY_VALUE)
}

pub fn set_close_to_tray(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_CLOSE_TO_TRAY_VALUE, u32::from(enabled))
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
    /// `SystemAccentColorLight3` (`AccentPalette[0]`) for light mode.
    pub light: (u8, u8, u8),
    /// `SystemAccentColorDark2` (`AccentPalette[5]`) for dark mode.
    pub dark: (u8, u8, u8),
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
        });
    }

    const DWM_KEY: &str = r"Software\Microsoft\Windows\DWM";
    let base = read_hkcu_dword(DWM_KEY, "AccentColor")
        .map(decode_abgr_rgb)
        .or_else(|| read_hkcu_dword(DWM_KEY, "ColorizationColor").map(decode_argb_rgb))?;
    Some(WindowsAccentPalette {
        light: base,
        dark: base,
    })
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    write_hkcu_dword(REG_CONFIG_KEY, REG_ENABLED_VALUE, u32::from(enabled))?;

    // Restore the default Windows 11 XAML menu while paused; only redirect when installed and enabled.
    if enabled {
        if has_handler_registered() {
            set_win11_classic_override(true)?;
        }
    } else {
        set_win11_classic_override(false)?;
    }
    Ok(())
}

/// Restarts `explorer.exe` so Explorer picks up a freshly installed or uninstalled registration.
pub fn restart_explorer() -> Result<(), String> {
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "explorer.exe"])
        .output();
    std::thread::sleep(std::time::Duration::from_millis(300));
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
    use super::{MenuDensity, ThemePreference};

    #[test]
    fn theme_preference_roundtrips_registry_dwords() {
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        for pref in [
            ThemePreference::System,
            ThemePreference::Light,
            ThemePreference::Dark,
        ] {
            assert_eq!(ThemePreference::from_reg_dword(pref.to_reg_dword()), pref);
        }
        assert_eq!(ThemePreference::from_reg_dword(99), ThemePreference::System);
    }

    #[test]
    fn menu_density_roundtrips_registry_dwords() {
        assert_eq!(MenuDensity::default(), MenuDensity::Standard);
        for density in [MenuDensity::Standard, MenuDensity::Compact] {
            assert_eq!(MenuDensity::from_reg_dword(density.to_reg_dword()), density);
        }
        assert!(!MenuDensity::Standard.is_compact());
        assert!(MenuDensity::Compact.is_compact());
        assert_eq!(MenuDensity::from_reg_dword(99), MenuDensity::Standard);
    }

    #[test]
    fn startup_command_quotes_executable_path() {
        use std::path::Path;
        assert_eq!(
            super::format_startup_command(Path::new(r"C:\Program Files\LynxMenu\lynx-menu.exe")),
            "\"C:\\Program Files\\LynxMenu\\lynx-menu.exe\""
        );
    }
}
