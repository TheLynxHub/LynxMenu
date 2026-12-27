//! Direct "Send to" bypass: lists targets from `FOLDERID_SendTo` (plus removable and mapped
//! network drives) in a few milliseconds and invokes them via `IDropTarget` (copy/link only),
//! bypassing Windows' async 0.5–1.6 s Send To shell extension.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use lynxmenu_protocol::{MenuEntry, MenuIcon};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{E_FAIL, HWND, POINTL};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAGS_AND_ATTRIBUTES, GetDriveTypeW, GetLogicalDrives,
};
use windows::Win32::System::Com::{CoTaskMemFree, IDataObject};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE, IDropTarget};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::System::WindowsProgramming::{DRIVE_REMOTE, DRIVE_REMOVABLE};
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::{
    BHID_DataObject, FOLDERID_SendTo, IEnumIDList, IShellFolder, KF_FLAG_DEFAULT,
    SHCONTF_FOLDERS, SHCONTF_NONFOLDERS, SHCreateShellItemArrayFromIDLists, SHFILEINFOW,
    SHGDN_FORPARSING, SHGDN_NORMAL, SHGDNF, SHGFI_DISPLAYNAME, SHGetDesktopFolder, SHGetFileInfoW,
    SHGetKnownFolderPath, StrCmpLogicalW, StrRetToStrW,
};
use windows::core::{PCWSTR, PWSTR};

use crate::shell_menu::{CMD_SEND_TO_BASE, extract_path_icon, il_find_last_id, parse_pidl, wide_null};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SendToTarget {
    pub name: String,
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_ico: Option<Vec<u8>>,
}

type CachedSendTo = (PathBuf, SystemTime, Vec<SendToTarget>);
static CACHE: Mutex<Option<CachedSendTo>> = Mutex::new(None);

/// Returns cached Send To targets instantly if the folder mtime hasn't changed.
pub fn cached_targets_only() -> Option<Vec<SendToTarget>> {
    CACHE.lock().ok()?.as_ref().map(|(_, _, list)| list.clone())
}

/// Caches the Send To targets reported by `--shell-host` inside `lynx-menu.exe` for `t = 0 ms`
/// instant menus and hydrated menu rebuilds.
pub fn store_cached_targets(targets: Vec<SendToTarget>) {
    if !targets.is_empty()
        && let Ok(mut guard) = CACHE.lock()
    {
        *guard = Some((PathBuf::new(), SystemTime::UNIX_EPOCH, targets));
    }
}

type CachedDrives = (u32, Instant, Vec<SendToTarget>);
static DRIVES_CACHE: Mutex<Option<CachedDrives>> = Mutex::new(None);
const DRIVES_CACHE_FOR: Duration = Duration::from_secs(5);

/// Clears cached Send To folder targets and drive entries from memory.
pub(crate) fn clear_caches() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
    if let Ok(mut guard) = DRIVES_CACHE.lock() {
        *guard = None;
    }
}

/// Enumerates `FOLDERID_SendTo` targets (cached by folder modification time) and appends
/// removable/mapped network drives unless blocked by Explorer policy.
pub fn list_targets() -> Vec<SendToTarget> {
    let mut out = list_folder_targets_cached();
    let mask = unsafe { GetLogicalDrives() };
    if let Ok(guard) = DRIVES_CACHE.lock()
        && let Some((cached_mask, at, drives)) = guard.as_ref()
        && *cached_mask == mask
        && at.elapsed() < DRIVES_CACHE_FOR
    {
        out.extend(drives.iter().cloned());
        return out;
    }
    let drives: Vec<SendToTarget> = removable_drives(mask)
        .into_iter()
        .map(|(name, root)| {
            let icon_ico = extract_path_icon(&root).and_then(|i| match i {
                MenuIcon::Ico(b) => Some(b),
                MenuIcon::Named(_) => None,
            });
            SendToTarget {
                name,
                path: root,
                icon_ico,
            }
        })
        .collect();
    if let Ok(mut guard) = DRIVES_CACHE.lock() {
        *guard = Some((mask, Instant::now(), drives.clone()));
    }
    out.extend(drives);
    out
}

/// Builds the `Send to` submenu entry and returns the matching target paths indexed by
/// `id - CMD_SEND_TO_BASE`.
pub fn build_submenu(targets: &[SendToTarget]) -> (MenuEntry, Vec<PathBuf>, Option<u32>) {
    let mut children = Vec::with_capacity(targets.len());
    let mut paths = Vec::with_capacity(targets.len());
    let mut zip_cmd_id = None;

    for (idx, t) in targets.iter().enumerate() {
        let id = CMD_SEND_TO_BASE.saturating_add(idx as u32);
        let lower = t.name.to_ascii_lowercase();
        if zip_cmd_id.is_none() && (lower.contains("compressed") || lower.contains("zipped")) {
            zip_cmd_id = Some(id);
        }
        let icon = t
            .icon_ico
            .clone()
            .map(MenuIcon::Ico)
            .or_else(|| Some(MenuIcon::Named("forward".into())));
        children.push(MenuEntry::Item {
            id,
            label: t.name.clone(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon,
            mnemonic: None,
        });
        paths.push(t.path.clone());
    }

    let s = crate::i18n::active_language().strings();
    let submenu = MenuEntry::Submenu {
        label: s.menu_send_to.into(),
        disabled: children.is_empty(),
        children,
        icon: Some(MenuIcon::Named("forward".into())),
        mnemonic: Some('n'),
    };
    (submenu, paths, zip_cmd_id)
}

/// Drops `selected` onto `target`'s shell `IDropTarget` (copy or link only; never move).
/// Must be called on an OLE-initialized STA thread (e.g. inside `--shell-host`).
pub fn invoke_drop(target: &Path, selected: &[PathBuf], owner: HWND) -> bool {
    if selected.is_empty() {
        return false;
    }
    let mut owned_pidls = Vec::with_capacity(selected.len());
    let mut raw_pidls: Vec<*const ITEMIDLIST> = Vec::with_capacity(selected.len());
    for p in selected {
        let Some(pidl) = parse_pidl(p) else {
            return false;
        };
        raw_pidls.push(pidl.ptr.cast_const());
        owned_pidls.push(pidl);
    }

    let Ok(items) = (unsafe { SHCreateShellItemArrayFromIDLists(&raw_pidls) }) else {
        return false;
    };
    drop(owned_pidls);

    let Ok(data) = (unsafe { items.BindToHandler::<_, IDataObject>(None, &BHID_DataObject) }) else {
        return false;
    };
    let Some(drop_target) = drop_target_of(target, owner) else {
        return false;
    };

    let keys = MODIFIERKEYS_FLAGS(MK_LBUTTON.0);
    let mut effect = DROPEFFECT_COPY | DROPEFFECT_LINK;
    if unsafe { drop_target.DragEnter(&data, keys, POINTL::default(), &raw mut effect) }.is_err() {
        return false;
    }
    if effect == DROPEFFECT_NONE {
        let _ = unsafe { drop_target.DragLeave() };
        return false;
    }
    let mut drop_effect = if (effect.0 & DROPEFFECT_COPY.0) != 0 {
        DROPEFFECT_COPY
    } else {
        effect
    };
    unsafe { drop_target.Drop(&data, keys, POINTL::default(), &raw mut drop_effect) }.is_ok()
}

fn drop_target_of(target: &Path, owner: HWND) -> Option<IDropTarget> {
    let parent = target.parent()?;
    let parent_pidl = parse_pidl(parent)?;
    let full_pidl = parse_pidl(target)?;
    let child = il_find_last_id(full_pidl.ptr);
    if child.is_null() {
        return None;
    }
    let desktop = unsafe { SHGetDesktopFolder() }.ok()?;
    let parent_folder: IShellFolder =
        unsafe { desktop.BindToObject(parent_pidl.ptr, None) }.ok()?;
    unsafe { parent_folder.GetUIObjectOf::<IDropTarget>(owner, &[child], None) }.ok()
}

fn list_folder_targets_cached() -> Vec<SendToTarget> {
    let Some(folder) = send_to_folder() else {
        return Vec::new();
    };
    let modified = std::fs::metadata(&folder).and_then(|m| m.modified()).ok();
    if let Some(mtime) = modified
        && let Ok(guard) = CACHE.lock()
        && let Some((cached_dir, cached_mtime, list)) = guard.as_ref()
        && *cached_dir == folder
        && *cached_mtime == mtime
    {
        return list.clone();
    }

    let targets: Vec<SendToTarget> = enumerate_send_to_folder(&folder)
        .into_iter()
        .map(|(name, path)| {
            let icon_ico = extract_path_icon(&path).and_then(|i| match i {
                MenuIcon::Ico(b) => Some(b),
                MenuIcon::Named(_) => None,
            });
            SendToTarget {
                name,
                path,
                icon_ico,
            }
        })
        .collect();

    if let Some(mtime) = modified
        && let Ok(mut guard) = CACHE.lock()
    {
        *guard = Some((folder, mtime, targets.clone()));
    }
    targets
}

fn send_to_folder() -> Option<PathBuf> {
    let pw = unsafe { SHGetKnownFolderPath(&FOLDERID_SendTo, KF_FLAG_DEFAULT, None) }.ok()?;
    let s = unsafe { pw.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pw.0.cast())) };
    s.filter(|p| !p.is_empty()).map(PathBuf::from)
}

fn enumerate_send_to_folder(folder: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Some(pidl) = parse_pidl(folder) else {
        return out;
    };
    let Ok(desktop) = (unsafe { SHGetDesktopFolder() }) else {
        return out;
    };
    let Ok(shell_folder) = (unsafe { desktop.BindToObject::<_, IShellFolder>(pidl.ptr, None) })
    else {
        return out;
    };
    let mut enum_list: Option<IEnumIDList> = None;
    let flags = (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0) as u32;
    if unsafe { shell_folder.EnumObjects(HWND::default(), flags, &raw mut enum_list) }.is_err() {
        return out;
    }
    let Some(list) = enum_list else {
        return out;
    };
    loop {
        let mut child = [std::ptr::null_mut::<ITEMIDLIST>()];
        let mut got = 0u32;
        if unsafe { list.Next(&mut child, Some(&raw mut got)) }.is_err() || got == 0 {
            break;
        }
        let name = unsafe { display_name(&shell_folder, child[0], SHGDN_NORMAL) };
        let path = unsafe { display_name(&shell_folder, child[0], SHGDN_FORPARSING) };
        unsafe { CoTaskMemFree(Some(child[0].cast_const().cast())) };
        if let (Some(name), Some(path)) = (name, path) {
            out.push((name, PathBuf::from(path)));
        }
    }
    out.sort_by(|(a, _), (b, _)| {
        let (wa, wb) = (wide_null(a), wide_null(b));
        unsafe { StrCmpLogicalW(PCWSTR(wa.as_ptr()), PCWSTR(wb.as_ptr())) }.cmp(&0)
    });
    out
}

unsafe fn display_name(
    folder: &IShellFolder,
    child: *mut ITEMIDLIST,
    how: SHGDNF,
) -> Option<String> {
    let mut strret = STRRET::default();
    unsafe { folder.GetDisplayNameOf(child, how, &raw mut strret) }.ok()?;
    let mut text = PWSTR::null();
    unsafe { StrRetToStrW(&raw mut strret, Some(child.cast_const()), &raw mut text) }.ok()?;
    let out = unsafe { text.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(text.0.cast())) };
    out.filter(|s| !s.is_empty())
}

fn no_drives_policy(root: HKEY) -> bool {
    let key = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer");
    let name = wide_null("NoDrivesInSendToMenu");
    let mut val: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    let res = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut val).cast()),
            Some(&raw mut size),
        )
    };
    res.is_ok() && val != 0
}

fn removable_drives(mask: u32) -> Vec<(String, PathBuf)> {
    if no_drives_policy(HKEY_CURRENT_USER) || no_drives_policy(HKEY_LOCAL_MACHINE) {
        return Vec::new();
    }
    (0..26u8)
        .filter(|bit| (mask & (1 << bit)) != 0)
        .filter_map(|bit| {
            let root = PathBuf::from(format!("{}:\\", char::from(b'A' + bit)));
            let wide = wide_null(&root.to_string_lossy());
            let kind = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
            if kind != DRIVE_REMOVABLE && kind != DRIVE_REMOTE {
                return None;
            }
            let mut info = SHFILEINFOW::default();
            let ok = unsafe {
                SHGetFileInfoW(
                    PCWSTR(wide.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    Some(&raw mut info),
                    size_of::<SHFILEINFOW>() as u32,
                    SHGFI_DISPLAYNAME,
                )
            } != 0;
            let len = info.szDisplayName.iter().position(|&c| c == 0).unwrap_or(0);
            let name = String::from_utf16_lossy(&info.szDisplayName[..len]);
            (ok && !name.is_empty()).then_some((name, root))
        })
        .collect()
}

#[allow(dead_code)]
fn _keep_efail_check() -> windows::core::HRESULT {
    E_FAIL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_send_to_submenu_and_detects_zip_target() {
        let targets = vec![
            SendToTarget {
                name: "Desktop (create shortcut)".into(),
                path: PathBuf::from(r"C:\SendTo\Desktop.DeskLink"),
                icon_ico: None,
            },
            SendToTarget {
                name: "Compressed (zipped) folder".into(),
                path: PathBuf::from(r"C:\SendTo\Compressed.ZFSendToTarget"),
                icon_ico: None,
            },
        ];
        let (entry, paths, zip_id) = build_submenu(&targets);
        assert_eq!(paths.len(), 2);
        assert_eq!(zip_id, Some(CMD_SEND_TO_BASE + 1));
        match entry {
            MenuEntry::Submenu {
                label, children, ..
            } => {
                assert_eq!(label, "Send to");
                assert_eq!(children.len(), 2);
            }
            _ => panic!("expected Send to submenu"),
        }
    }
}
