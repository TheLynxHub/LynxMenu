use super::*;

pub(super) fn register_handler_for_scope(scope: InstallScope, dll_path: &Path) -> Result<(), String> {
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

pub(super) fn unregister_handler_for_scope(scope: InstallScope) {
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

pub(super) fn sync_startup_for_scope(scope: InstallScope, exe_path: &Path, enabled: bool) -> Result<(), String> {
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

pub(super) fn register_uninstall_entry(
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


pub(super) fn read_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>) -> Option<String> {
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

pub(super) fn write_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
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

pub(super) fn write_reg_dword(root: HKEY, subkey: &str, value_name: &str, data: u32) -> Result<(), String> {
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

pub(super) fn delete_reg_tree(root: HKEY, subkey: &str) -> Result<(), String> {
    let subkey_w = wide_null(subkey);
    let status = unsafe { RegDeleteTreeW(root, PCWSTR(subkey_w.as_ptr())) };
    if status.is_ok() || status.0 == 2 {
        Ok(())
    } else {
        Err(format!("Failed to delete {subkey}: {status:?}"))
    }
}

pub(super) fn delete_reg_value(root: HKEY, subkey: &str, value_name: &str) -> Result<(), String> {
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

