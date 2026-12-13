use std::path::{Path, PathBuf};
use std::process::Command;

use rustclick_protocol::{
    CONTEXT_MENU_SCOPES, REG_CONFIG_KEY, REG_ENABLED_VALUE, REG_HANDLER_CLSID_SUBKEY,
    REG_HANDLER_INPROC_SUBKEY, REG_WIN11_MENU_KEYS, RUSTCLICK_HANDLER_CLSID,
};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW,
    RegOpenKeyExW, RegSetValueExW,
};
use windows::core::PCWSTR;

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Path to `rustclick_hook.dll`, expected right next to `rust-click.exe`.
pub fn hook_dll_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("rustclick_hook.dll")))
        .unwrap_or_else(|| PathBuf::from("rustclick_hook.dll"))
}

/// Returns the currently registered RustClick handler DLL path under HKCU, if any.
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
/// 1. Registers RustClick's own ContextMenuHandler CLSID so Explorer loads `rustclick_hook.dll`
///    automatically on the first right-click on files, folders, drives, or desktop.
/// 2. Enables RustClick and sets both Windows 11 modern context menu CLSIDs' `InprocServer32`
///    to `""` so Explorer uses the fast `TrackPopupMenuEx` pipeline instead of its XAML flyout.
pub fn install_hook() -> Result<PathBuf, String> {
    let dll = hook_dll_path();
    if !dll.exists() {
        return Err(format!(
            "Hook DLL not found at {}. Run `cargo build --workspace` first.",
            dll.display()
        ));
    }

    // 1. Register RustClick's own shell extension CLSID pointing to our hook DLL.
    let dll_str = dll.to_string_lossy();
    write_hkcu_sz(REG_HANDLER_CLSID_SUBKEY, None, "RustClick Context Menu")?;
    write_hkcu_sz(REG_HANDLER_INPROC_SUBKEY, None, &dll_str)?;
    write_hkcu_sz(REG_HANDLER_INPROC_SUBKEY, Some("ThreadingModel"), "Apartment")?;

    // 2. Attach handler to files, folders, backgrounds, desktop, and drives.
    for scope in CONTEXT_MENU_SCOPES {
        write_hkcu_sz(scope, None, RUSTCLICK_HANDLER_CLSID)?;
    }

    // 3. Enable RustClick and switch Explorer to the TrackPopupMenuEx pipeline.
    set_enabled(true)?;
    Ok(dll)
}

/// Removes all per-user HKCU RustClick keys, restoring the default Windows 11 menu.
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

pub fn is_enabled() -> bool {
    let subkey = wide_null(REG_CONFIG_KEY);
    let value = wide_null(REG_ENABLED_VALUE);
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
    status.is_ok() && data != 0
}

pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let subkey = wide_null(REG_CONFIG_KEY);
    let value = wide_null(REG_ENABLED_VALUE);
    let mut hkey = Default::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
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
        return Err(format!("Failed to open HKCU\\{REG_CONFIG_KEY}: {:?}", status));
    }

    let dword: u32 = u32::from(enabled);
    let bytes = dword.to_le_bytes();
    let set_status = unsafe {
        RegSetValueExW(hkey, PCWSTR(value.as_ptr()), None, REG_DWORD, Some(&bytes))
    };
    let _ = unsafe { RegCloseKey(hkey) };

    if set_status.is_err() {
        return Err(format!("Failed to write Enabled flag: {:?}", set_status));
    }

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
