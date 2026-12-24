//! In-memory state, caching, menu construction, and command execution for the "Go to" feature.
//!
//! Right-click hot paths read only from the `RwLock<Snapshot>` cache so there is zero disk I/O
//! or COM blocking when opening a context menu. Icons, missing-path checks, drives, and
//! Explorer Quick Access folders refresh asynchronously on a background thread.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

use lynxmenu_protocol::{MenuEntry, MenuIcon, tidy_entries};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FileOpenDialog,
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_LocalAppData,
    FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Programs,
    FOLDERID_RoamingAppData, FOLDERID_Startup, FOLDERID_Videos, IEnumShellItems, IFileOpenDialog,
    IShellItem, KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHFILEINFOW, SHGFI_DISPLAYNAME,
    SHGetFileInfoW, SHGetKnownFolderPath, SIGDN_FILESYSPATH,
};
use windows::core::{GUID, HSTRING, PCWSTR};

use crate::config::{ExtraFeatures, GoToCustomItem, GoToCustomKind};
use crate::i18n::Strings;
use crate::shell_menu::{
    CMD_GOTO_ADD_CURRENT, CMD_GOTO_APPDATA, CMD_GOTO_APPSFOLDER, CMD_GOTO_CUSTOM_BASE,
    CMD_GOTO_CUSTOM_END, CMD_GOTO_DESKTOP, CMD_GOTO_DOCUMENTS, CMD_GOTO_DOWNLOADS,
    CMD_GOTO_DRIVE_BASE, CMD_GOTO_DRIVE_END, CMD_GOTO_HOME, CMD_GOTO_LOCALAPPDATA,
    CMD_GOTO_MANAGE, CMD_GOTO_MUSIC, CMD_GOTO_PICTURES, CMD_GOTO_PIN_TOGGLE, CMD_GOTO_PROGRAMS,
    CMD_GOTO_QA_BASE, CMD_GOTO_QA_END, CMD_GOTO_SET_APPS, CMD_GOTO_SET_BLUETOOTH,
    CMD_GOTO_SET_DISPLAY, CMD_GOTO_SET_NETWORK, CMD_GOTO_SET_PERSONALIZATION, CMD_GOTO_SET_POWER,
    CMD_GOTO_SET_STORAGE, CMD_GOTO_SET_SYSTEM, CMD_GOTO_SET_UPDATE, CMD_GOTO_STARTUP,
    CMD_GOTO_TEMP, CMD_GOTO_THIS_PC, CMD_GOTO_TOOL_CONTROL_PANEL, CMD_GOTO_TOOL_DEVICE_MGR,
    CMD_GOTO_TOOL_RECYCLE_BIN, CMD_GOTO_TOOL_REGEDIT, CMD_GOTO_TOOL_SERVICES, CMD_GOTO_USER,
    CMD_GOTO_VIDEOS, ExplorerTarget, extract_path_icon, item, item_with_icon,
    navigate_explorer_tab, open_terminal_in, shell_open_str, wide_null, with_com_sta,
};

const DRIVES_TTL: Duration = Duration::from_secs(30);
const QA_TTL: Duration = Duration::from_secs(60);
const MAX_CUSTOM_ITEMS: usize = (CMD_GOTO_CUSTOM_END - CMD_GOTO_CUSTOM_BASE + 1) as usize;
const MAX_QA_ITEMS: usize = 16;
const QUICK_ACCESS_CLSID_URI: &str = "shell:::{679f85cb-0220-4080-b29b-5540cc05aab6}";
const HOME_URI: &str = "shell:::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}";

/// Metadata describing a built-in "Go to" item for both menu building and Settings checkboxes.
pub struct BuiltinDef {
    pub key: &'static str,
    pub id: u32,
    pub icon: &'static str,
    pub label: fn(&Strings) -> &'static str,
    pub separator_before: bool,
}

pub const BUILTIN_FOLDERS: &[BuiltinDef] = &[
    BuiltinDef { key: "user", id: CMD_GOTO_USER, icon: "folder", label: |s| s.menu_goto_user, separator_before: false },
    BuiltinDef { key: "home", id: CMD_GOTO_HOME, icon: "folder-open", label: |s| s.menu_goto_home, separator_before: false },
    BuiltinDef { key: "downloads", id: CMD_GOTO_DOWNLOADS, icon: "folder", label: |s| s.menu_goto_downloads, separator_before: false },
    BuiltinDef { key: "desktop", id: CMD_GOTO_DESKTOP, icon: "monitor", label: |s| s.menu_goto_desktop, separator_before: false },
    BuiltinDef { key: "documents", id: CMD_GOTO_DOCUMENTS, icon: "file-text", label: |s| s.menu_goto_documents, separator_before: false },
    BuiltinDef { key: "pictures", id: CMD_GOTO_PICTURES, icon: "image-play", label: |s| s.menu_goto_pictures, separator_before: false },
    BuiltinDef { key: "videos", id: CMD_GOTO_VIDEOS, icon: "tv-minimal", label: |s| s.menu_goto_videos, separator_before: false },
    BuiltinDef { key: "music", id: CMD_GOTO_MUSIC, icon: "volume-2", label: |s| s.menu_goto_music, separator_before: false },
    BuiltinDef { key: "this_pc", id: CMD_GOTO_THIS_PC, icon: "hard-drive", label: |s| s.menu_goto_this_pc, separator_before: false },
    BuiltinDef { key: "appdata", id: CMD_GOTO_APPDATA, icon: "folder", label: |s| s.menu_goto_appdata, separator_before: true },
    BuiltinDef { key: "localappdata", id: CMD_GOTO_LOCALAPPDATA, icon: "folder", label: |s| s.menu_goto_localappdata, separator_before: false },
    BuiltinDef { key: "temp", id: CMD_GOTO_TEMP, icon: "folder", label: |s| s.menu_goto_temp, separator_before: false },
    BuiltinDef { key: "startup", id: CMD_GOTO_STARTUP, icon: "folder", label: |s| s.menu_goto_startup, separator_before: false },
    BuiltinDef { key: "programs", id: CMD_GOTO_PROGRAMS, icon: "folder", label: |s| s.menu_goto_programs, separator_before: false },
    BuiltinDef { key: "appsfolder", id: CMD_GOTO_APPSFOLDER, icon: "app-window", label: |s| s.menu_goto_appsfolder, separator_before: false },
];

pub const BUILTIN_SETTINGS: &[BuiltinDef] = &[
    BuiltinDef { key: "set_system", id: CMD_GOTO_SET_SYSTEM, icon: "monitor", label: |s| s.menu_goto_set_system, separator_before: false },
    BuiltinDef { key: "set_display", id: CMD_GOTO_SET_DISPLAY, icon: "monitor-dot", label: |s| s.menu_goto_set_display, separator_before: false },
    BuiltinDef { key: "set_network", id: CMD_GOTO_SET_NETWORK, icon: "wifi", label: |s| s.menu_goto_set_network, separator_before: false },
    BuiltinDef { key: "set_bluetooth", id: CMD_GOTO_SET_BLUETOOTH, icon: "settings", label: |s| s.menu_goto_set_bluetooth, separator_before: false },
    BuiltinDef { key: "set_apps", id: CMD_GOTO_SET_APPS, icon: "app-window", label: |s| s.menu_goto_set_apps, separator_before: false },
    BuiltinDef { key: "set_personalization", id: CMD_GOTO_SET_PERSONALIZATION, icon: "palette", label: |s| s.menu_goto_set_personalization, separator_before: false },
    BuiltinDef { key: "set_update", id: CMD_GOTO_SET_UPDATE, icon: "refresh-cw", label: |s| s.menu_goto_set_update, separator_before: false },
    BuiltinDef { key: "set_power", id: CMD_GOTO_SET_POWER, icon: "sliders-horizontal", label: |s| s.menu_goto_set_power, separator_before: false },
    BuiltinDef { key: "set_storage", id: CMD_GOTO_SET_STORAGE, icon: "hard-drive", label: |s| s.menu_goto_set_storage, separator_before: false },
];

pub const BUILTIN_TOOLS: &[BuiltinDef] = &[
    BuiltinDef { key: "tool_recycle_bin", id: CMD_GOTO_TOOL_RECYCLE_BIN, icon: "trash", label: |s| s.menu_goto_tool_recycle_bin, separator_before: false },
    BuiltinDef { key: "tool_control_panel", id: CMD_GOTO_TOOL_CONTROL_PANEL, icon: "sliders-horizontal", label: |s| s.menu_goto_tool_control_panel, separator_before: false },
    BuiltinDef { key: "tool_services", id: CMD_GOTO_TOOL_SERVICES, icon: "settings", label: |s| s.menu_goto_tool_services, separator_before: false },
    BuiltinDef { key: "tool_regedit", id: CMD_GOTO_TOOL_REGEDIT, icon: "wrench", label: |s| s.menu_goto_tool_regedit, separator_before: false },
    BuiltinDef { key: "tool_device_mgr", id: CMD_GOTO_TOOL_DEVICE_MGR, icon: "monitor", label: |s| s.menu_goto_tool_device_mgr, separator_before: false },
];

#[derive(Clone, Debug)]
struct CachedCustomItem {
    item: GoToCustomItem,
    key: String,
    exists: bool,
    resolved: bool,
    icon: Option<MenuIcon>,
}

#[derive(Clone, Debug)]
struct CachedDrive {
    path: String,
    label: String,
    icon: Option<MenuIcon>,
}

#[derive(Clone, Debug)]
struct CachedQuickAccess {
    path: String,
    label: String,
    icon: Option<MenuIcon>,
}

#[derive(Clone, Debug, Default)]
struct Snapshot {
    enabled: bool,
    folders: bool,
    drives_enabled: bool,
    quick_access_enabled: bool,
    settings: bool,
    tools: bool,
    explorer: bool,
    desktop: bool,
    taskbar: bool,
    items_menu: bool,
    pin_action: bool,
    show_add_current: bool,
    show_manage: bool,
    current_window: bool,
    hide_missing: bool,
    hidden_builtins: HashSet<String>,
    custom_items: Vec<CachedCustomItem>,
    drives: Vec<CachedDrive>,
    drives_mask: u32,
    drives_updated: Option<Instant>,
    quick_access: Vec<CachedQuickAccess>,
    qa_updated: Option<Instant>,
}

static STATE: OnceLock<RwLock<Snapshot>> = OnceLock::new();
static REFRESHING: AtomicBool = AtomicBool::new(false);

fn state() -> &'static RwLock<Snapshot> {
    STATE.get_or_init(|| RwLock::new(Snapshot::default()))
}

pub fn is_go_to_cmd(id: u32) -> bool {
    matches!(
        id,
        CMD_GOTO_USER..=CMD_GOTO_MANAGE
            | CMD_GOTO_CUSTOM_BASE..=CMD_GOTO_CUSTOM_END
            | CMD_GOTO_DRIVE_BASE..=CMD_GOTO_DRIVE_END
            | CMD_GOTO_QA_BASE..=CMD_GOTO_QA_END
    )
}

/// Syncs the in-memory snapshot from `ExtraFeatures` and refreshes icons/caches off the UI thread.
pub fn sync_config(ef: &ExtraFeatures) {
    let mut needs_refresh = false;
    {
        let mut g = state().write().unwrap_or_else(|e| e.into_inner());
        let old_custom: HashMap<String, (bool, bool, Option<MenuIcon>)> = g
            .custom_items
            .iter()
            .map(|c| (c.key.clone(), (c.exists, c.resolved, c.icon.clone())))
            .collect();

        g.enabled = ef.go_to;
        g.folders = ef.go_to_folders;
        g.drives_enabled = ef.go_to_drives;
        g.quick_access_enabled = ef.go_to_quick_access;
        g.settings = ef.go_to_settings;
        g.tools = ef.go_to_tools;
        g.explorer = ef.go_to_explorer;
        g.desktop = ef.go_to_desktop;
        g.taskbar = ef.go_to_taskbar;
        g.items_menu = ef.go_to_items;
        g.pin_action = ef.go_to_pin_action;
        g.show_add_current = ef.go_to_show_add_current;
        g.show_manage = ef.go_to_show_manage;
        g.current_window = ef.go_to_current_window;
        g.hide_missing = ef.go_to_hide_missing;
        g.hidden_builtins = ef
            .go_to_hidden_builtins
            .iter()
            .map(|k| k.trim().to_ascii_lowercase())
            .filter(|k| !k.is_empty())
            .collect();

        g.custom_items = ef
            .go_to_custom_items
            .iter()
            .take(MAX_CUSTOM_ITEMS)
            .cloned()
            .map(|item| {
                let key = GoToCustomItem::normalized_key(&item.path);
                let (exists, resolved, icon) = if matches!(item.kind, GoToCustomKind::Link) {
                    (true, true, None)
                } else if let Some((ex, res, ic)) = old_custom.get(&key) {
                    (*ex, *res, ic.clone())
                } else {
                    needs_refresh = true;
                    (true, false, None)
                };
                CachedCustomItem {
                    item,
                    key,
                    exists,
                    resolved,
                    icon,
                }
            })
            .collect();

        if g.enabled {
            let now = Instant::now();
            if g.drives_enabled
                && g.drives_updated
                    .is_none_or(|t| now.duration_since(t) >= DRIVES_TTL)
            {
                needs_refresh = true;
            }
            if g.quick_access_enabled
                && g.qa_updated
                    .is_none_or(|t| now.duration_since(t) >= QA_TTL)
            {
                needs_refresh = true;
            }
        }
    }

    if needs_refresh {
        spawn_background_refresh();
    }
}

/// Returns missing local paths (normalized keys) as last resolved by the background refresher.
pub fn missing_custom_keys() -> HashSet<String> {
    let g = state().read().unwrap_or_else(|e| e.into_inner());
    g.custom_items
        .iter()
        .filter(|c| c.resolved && !c.exists)
        .map(|c| c.key.clone())
        .collect()
}

pub fn is_path_pinned(path: &Path) -> bool {
    let key = GoToCustomItem::normalized_key(&path.to_string_lossy());
    if key.is_empty() {
        return false;
    }
    let g = state().read().unwrap_or_else(|e| e.into_inner());
    g.custom_items.iter().any(|c| c.key == key)
}

pub fn should_show_pin_action() -> bool {
    let g = state().read().unwrap_or_else(|e| e.into_inner());
    g.enabled && g.pin_action
}

pub fn build_pin_action_entry(path: &Path) -> Option<MenuEntry> {
    if !should_show_pin_action() {
        return None;
    }
    let path_str = path.to_string_lossy();
    if path_str.trim().is_empty() {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    let pinned = is_path_pinned(path);
    let label = if pinned {
        s.menu_goto_unpin
    } else {
        s.menu_goto_pin
    };
    let icon = if pinned { "x" } else { "pin" };
    Some(item(CMD_GOTO_PIN_TOGGLE, label, None, false, icon))
}

fn spawn_background_refresh() {
    if REFRESHING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("lynxmenu-goto-refresh".into())
        .spawn(|| {
            let _guard = RefreshGuard;
            let (paths_to_check, want_drives, old_mask, want_qa) = {
                let g = state().read().unwrap_or_else(|e| e.into_inner());
                let now = Instant::now();
                let paths: Vec<(String, String)> = g
                    .custom_items
                    .iter()
                    .filter(|c| !matches!(c.item.kind, GoToCustomKind::Link) && !c.resolved)
                    .map(|c| (c.key.clone(), c.item.path.clone()))
                    .collect();
                let drives_stale = g.enabled
                    && g.drives_enabled
                    && (g.drives_updated
                        .is_none_or(|t| now.duration_since(t) >= DRIVES_TTL)
                        || unsafe { GetLogicalDrives() } != g.drives_mask);
                let qa_stale = g.enabled
                    && g.quick_access_enabled
                    && g.qa_updated
                        .is_none_or(|t| now.duration_since(t) >= QA_TTL);
                (paths, drives_stale, g.drives_mask, qa_stale)
            };

            let mut resolved_custom: HashMap<String, (bool, Option<MenuIcon>)> = HashMap::new();
            for (key, raw_path) in paths_to_check {
                let p = Path::new(raw_path.trim());
                let exists = p.exists();
                let icon = exists.then(|| extract_path_icon(p)).flatten();
                resolved_custom.insert(key, (exists, icon));
            }

            let refreshed_drives = if want_drives {
                let mask = unsafe { GetLogicalDrives() };
                if mask != old_mask || mask != 0 {
                    Some((mask, scan_drives(mask)))
                } else {
                    Some((mask, Vec::new()))
                }
            } else {
                None
            };

            let refreshed_qa = want_qa.then(scan_quick_access);

            if let Ok(mut g) = state().write() {
                if !resolved_custom.is_empty() {
                    for c in &mut g.custom_items {
                        if let Some((ex, ic)) = resolved_custom.get(&c.key) {
                            c.exists = *ex;
                            c.resolved = true;
                            c.icon = ic.clone();
                        }
                    }
                }
                if let Some((mask, drives)) = refreshed_drives {
                    g.drives_mask = mask;
                    g.drives = drives;
                    g.drives_updated = Some(Instant::now());
                }
                if let Some(qa) = refreshed_qa {
                    g.quick_access = qa;
                    g.qa_updated = Some(Instant::now());
                }
            }
        });
}

struct RefreshGuard;
impl Drop for RefreshGuard {
    fn drop(&mut self) {
        REFRESHING.store(false, Ordering::Release);
    }
}

fn scan_drives(mask: u32) -> Vec<CachedDrive> {
    let mut out = Vec::new();
    for i in 0..26u32 {
        if (mask & (1 << i)) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let path_str = format!("{letter}:\\");
        let wide = wide_null(&path_str);
        let kind = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        // Skip unknown / non-root drives (0, 1).
        if kind <= 1 {
            continue;
        }
        let mut info = SHFILEINFOW::default();
        let label = unsafe {
            let res = SHGetFileInfoW(
                PCWSTR(wide.as_ptr()),
                Default::default(),
                Some(&raw mut info),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_DISPLAYNAME,
            );
            if res != 0 {
                let len = info
                    .szDisplayName
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.szDisplayName.len());
                let name = String::from_utf16_lossy(&info.szDisplayName[..len]);
                if name.trim().is_empty() {
                    format!("{letter}:")
                } else {
                    name
                }
            } else {
                format!("{letter}:")
            }
        };
        let icon = extract_path_icon(Path::new(&path_str));
        out.push(CachedDrive {
            path: path_str,
            label,
            icon,
        });
    }
    out
}

fn scan_quick_access() -> Vec<CachedQuickAccess> {
    with_com_sta(|| unsafe {
        let Ok(folder_item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
            &HSTRING::from(QUICK_ACCESS_CLSID_URI),
            None,
        ) else {
            return Vec::new();
        };
        let Ok(enum_items) =
            folder_item.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems)
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut batch: [Option<IShellItem>; 1] = [None];
        while out.len() < MAX_QA_ITEMS {
            let mut fetched = 0u32;
            if enum_items.Next(&mut batch, Some(&raw mut fetched)).is_err() || fetched == 0 {
                break;
            }
            let Some(child) = batch[0].take() else {
                break;
            };
            let Ok(pw_path) = child.GetDisplayName(SIGDN_FILESYSPATH) else {
                continue;
            };
            let path_str = pw_path.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pw_path.0.cast()));
            if path_str.is_empty() {
                continue;
            }
            let p = Path::new(&path_str);
            if !p.is_dir() {
                continue;
            }
            let key = GoToCustomItem::normalized_key(&path_str);
            if !seen.insert(key) {
                continue;
            }
            let label = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| path_str.clone());
            let icon = extract_path_icon(p);
            out.push(CachedQuickAccess {
                path: path_str,
                label,
                icon,
            });
        }
        out
    })
}

fn default_icon_for_custom(kind: GoToCustomKind) -> &'static str {
    match kind {
        GoToCustomKind::Folder => "folder",
        GoToCustomKind::File => "file-text",
        GoToCustomKind::Link => "external-link",
    }
}

fn build_custom_entries(snap: &Snapshot) -> Vec<MenuEntry> {
    let mut top_level = Vec::new();
    let mut groups: BTreeMap<String, Vec<MenuEntry>> = BTreeMap::new();
    let mut group_display: BTreeMap<String, String> = BTreeMap::new();

    for (idx, entry) in snap.custom_items.iter().enumerate() {
        let missing = entry.resolved && !entry.exists;
        if missing && snap.hide_missing {
            continue;
        }
        let id = CMD_GOTO_CUSTOM_BASE + idx as u32;
        let label = entry.item.display_label();
        if label.is_empty() {
            continue;
        }
        let icon = entry
            .icon
            .clone()
            .or_else(|| Some(MenuIcon::Named(default_icon_for_custom(entry.item.kind).into())));
        let row = item_with_icon(id, &label, None, missing, icon);
        let group_trim = entry.item.group.trim();
        if group_trim.is_empty() {
            top_level.push(row);
        } else {
            let gkey = group_trim.to_ascii_lowercase();
            group_display
                .entry(gkey.clone())
                .or_insert_with(|| group_trim.to_string());
            groups.entry(gkey).or_default().push(row);
        }
    }

    for (gkey, rows) in groups {
        let label = group_display.remove(&gkey).unwrap_or(gkey);
        top_level.push(MenuEntry::Submenu {
            label,
            disabled: false,
            icon: Some(MenuIcon::Named("folder".into())),
            mnemonic: None,
            children: rows,
        });
    }
    top_level
}

fn build_builtin_entries(defs: &[BuiltinDef], hidden: &HashSet<String>, s: &Strings) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    for def in defs {
        if hidden.contains(def.key) {
            continue;
        }
        if def.separator_before && !out.is_empty() {
            out.push(MenuEntry::Separator);
        }
        out.push(item(def.id, (def.label)(s), None, false, def.icon));
    }
    out
}

fn build_submenu_from_snapshot(
    snap: &Snapshot,
    for_taskbar: bool,
    is_desktop: bool,
    is_item_menu: bool,
    current_folder: Option<&Path>,
) -> Option<MenuEntry> {
    if !snap.enabled {
        return None;
    }
    let surface_ok = if for_taskbar {
        snap.taskbar
    } else if is_item_menu {
        snap.items_menu
    } else if is_desktop {
        snap.desktop
    } else {
        snap.explorer
    };
    if !surface_ok {
        return None;
    }

    let s = crate::i18n::active_language().strings();
    let mut children = build_custom_entries(snap);

    if snap.folders {
        let folder_rows = build_builtin_entries(BUILTIN_FOLDERS, &snap.hidden_builtins, s);
        if !folder_rows.is_empty() {
            if !children.is_empty() {
                children.push(MenuEntry::Separator);
            }
            children.extend(folder_rows);
        }
    }

    let mut nested_started = false;
    if snap.drives_enabled && !snap.drives.is_empty() {
        if !children.is_empty() && !nested_started {
            children.push(MenuEntry::Separator);
            nested_started = true;
        }
        let drive_rows = snap
            .drives
            .iter()
            .enumerate()
            .take((CMD_GOTO_DRIVE_END - CMD_GOTO_DRIVE_BASE + 1) as usize)
            .map(|(i, d)| {
                let icon = d
                    .icon
                    .clone()
                    .or_else(|| Some(MenuIcon::Named("hard-drive".into())));
                item_with_icon(CMD_GOTO_DRIVE_BASE + i as u32, &d.label, None, false, icon)
            })
            .collect();
        children.push(MenuEntry::Submenu {
            label: s.menu_goto_drives.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("hard-drive".into())),
            mnemonic: None,
            children: drive_rows,
        });
    }

    if snap.quick_access_enabled && !snap.quick_access.is_empty() {
        if !children.is_empty() && !nested_started {
            children.push(MenuEntry::Separator);
            nested_started = true;
        }
        let qa_rows = snap
            .quick_access
            .iter()
            .enumerate()
            .take((CMD_GOTO_QA_END - CMD_GOTO_QA_BASE + 1) as usize)
            .map(|(i, q)| {
                let icon = q
                    .icon
                    .clone()
                    .or_else(|| Some(MenuIcon::Named("pin".into())));
                item_with_icon(CMD_GOTO_QA_BASE + i as u32, &q.label, None, false, icon)
            })
            .collect();
        children.push(MenuEntry::Submenu {
            label: s.menu_goto_quick_access.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("pin".into())),
            mnemonic: None,
            children: qa_rows,
        });
    }

    if snap.settings {
        let setting_rows = build_builtin_entries(BUILTIN_SETTINGS, &snap.hidden_builtins, s);
        if !setting_rows.is_empty() {
            if !children.is_empty() && !nested_started {
                children.push(MenuEntry::Separator);
                nested_started = true;
            }
            children.push(MenuEntry::Submenu {
                label: s.menu_goto_settings.into(),
                disabled: false,
                icon: Some(MenuIcon::Named("settings".into())),
                mnemonic: None,
                children: setting_rows,
            });
        }
    }

    if snap.tools {
        let tool_rows = build_builtin_entries(BUILTIN_TOOLS, &snap.hidden_builtins, s);
        if !tool_rows.is_empty() {
            if !children.is_empty() && !nested_started {
                children.push(MenuEntry::Separator);
            }
            children.push(MenuEntry::Submenu {
                label: s.menu_goto_tools.into(),
                disabled: false,
                icon: Some(MenuIcon::Named("wrench".into())),
                mnemonic: None,
                children: tool_rows,
            });
        }
    }

    let mut footer = Vec::new();
    if snap.show_add_current
        && !for_taskbar
        && !is_desktop
        && !is_item_menu
        && let Some(folder) = current_folder
    {
        let fstr = folder.to_string_lossy();
        let key = GoToCustomItem::normalized_key(&fstr);
        if !key.is_empty() && !snap.custom_items.iter().any(|c| c.key == key) {
            footer.push(item(
                CMD_GOTO_ADD_CURRENT,
                s.menu_goto_add_current,
                None,
                false,
                "pin",
            ));
        }
    }
    if snap.show_manage {
        footer.push(item(
            CMD_GOTO_MANAGE,
            s.menu_goto_manage,
            None,
            false,
            "settings",
        ));
    }

    // Only keep footer actions if there's content or the user explicitly enabled manage/add-current.
    if !footer.is_empty() {
        if !children.is_empty() {
            children.push(MenuEntry::Separator);
        }
        children.extend(footer);
    }

    let children = tidy_entries(children);
    if children.is_empty() {
        return None;
    }

    Some(MenuEntry::Submenu {
        label: s.menu_goto.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("folder-open".into())),
        mnemonic: None,
        children,
    })
}

pub fn build_submenu(
    for_taskbar: bool,
    is_desktop: bool,
    is_item_menu: bool,
    current_folder: Option<&Path>,
) -> Option<MenuEntry> {
    let (entry, need_refresh) = {
        let g = state().read().unwrap_or_else(|e| e.into_inner());
        let entry = build_submenu_from_snapshot(&g, for_taskbar, is_desktop, is_item_menu, current_folder);
        let now = Instant::now();
        let stale_drives = g.enabled
            && g.drives_enabled
            && (g.drives_updated
                .is_none_or(|t| now.duration_since(t) >= DRIVES_TTL)
                || unsafe { GetLogicalDrives() } != g.drives_mask);
        let stale_qa = g.enabled
            && g.quick_access_enabled
            && g.qa_updated
                .is_none_or(|t| now.duration_since(t) >= QA_TTL);
        (entry, stale_drives || stale_qa)
    };
    if need_refresh {
        spawn_background_refresh();
    }
    entry
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GoToTarget {
    KnownFolder(&'static GUID, &'static str),
    TempDir,
    ShellUri(&'static str),
    External(&'static str),
}

fn go_to_builtin_target(id: u32) -> Option<GoToTarget> {
    Some(match id {
        CMD_GOTO_USER => GoToTarget::KnownFolder(&FOLDERID_Profile, "shell:Profile"),
        CMD_GOTO_HOME => GoToTarget::ShellUri(HOME_URI),
        CMD_GOTO_DOWNLOADS => GoToTarget::KnownFolder(&FOLDERID_Downloads, "shell:Downloads"),
        CMD_GOTO_DESKTOP => GoToTarget::KnownFolder(&FOLDERID_Desktop, "shell:Desktop"),
        CMD_GOTO_DOCUMENTS => GoToTarget::KnownFolder(&FOLDERID_Documents, "shell:Personal"),
        CMD_GOTO_PICTURES => GoToTarget::KnownFolder(&FOLDERID_Pictures, "shell:My Pictures"),
        CMD_GOTO_VIDEOS => GoToTarget::KnownFolder(&FOLDERID_Videos, "shell:My Video"),
        CMD_GOTO_MUSIC => GoToTarget::KnownFolder(&FOLDERID_Music, "shell:My Music"),
        CMD_GOTO_THIS_PC => GoToTarget::ShellUri("shell:MyComputerFolder"),
        CMD_GOTO_APPDATA => GoToTarget::KnownFolder(&FOLDERID_RoamingAppData, "shell:AppData"),
        CMD_GOTO_LOCALAPPDATA => {
            GoToTarget::KnownFolder(&FOLDERID_LocalAppData, "shell:Local AppData")
        }
        CMD_GOTO_TEMP => GoToTarget::TempDir,
        CMD_GOTO_STARTUP => GoToTarget::KnownFolder(&FOLDERID_Startup, "shell:Startup"),
        CMD_GOTO_PROGRAMS => GoToTarget::KnownFolder(&FOLDERID_Programs, "shell:Programs"),
        CMD_GOTO_APPSFOLDER => GoToTarget::ShellUri("shell:AppsFolder"),
        CMD_GOTO_SET_SYSTEM => GoToTarget::External("ms-settings:system"),
        CMD_GOTO_SET_DISPLAY => GoToTarget::External("ms-settings:display"),
        CMD_GOTO_SET_NETWORK => GoToTarget::External("ms-settings:network"),
        CMD_GOTO_SET_BLUETOOTH => GoToTarget::External("ms-settings:bluetooth"),
        CMD_GOTO_SET_APPS => GoToTarget::External("ms-settings:appsfeatures"),
        CMD_GOTO_SET_PERSONALIZATION => GoToTarget::External("ms-settings:personalization"),
        CMD_GOTO_SET_UPDATE => GoToTarget::External("ms-settings:windowsupdate"),
        CMD_GOTO_SET_POWER => GoToTarget::External("ms-settings:powersleep"),
        CMD_GOTO_SET_STORAGE => GoToTarget::External("ms-settings:storagesense"),
        CMD_GOTO_TOOL_RECYCLE_BIN => GoToTarget::ShellUri("shell:RecycleBinFolder"),
        CMD_GOTO_TOOL_CONTROL_PANEL => GoToTarget::External("control.exe"),
        CMD_GOTO_TOOL_SERVICES => GoToTarget::External("services.msc"),
        CMD_GOTO_TOOL_REGEDIT => GoToTarget::External("regedit.exe"),
        CMD_GOTO_TOOL_DEVICE_MGR => GoToTarget::External("devmgmt.msc"),
        _ => return None,
    })
}

fn known_folder_path(folder_id: &GUID) -> Option<String> {
    let pw = unsafe { SHGetKnownFolderPath(folder_id, KF_FLAG_DEFAULT, None) }.ok()?;
    let path = unsafe { pw.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pw.0.cast())) };
    path.filter(|s| !s.is_empty())
}

fn open_folder_dest(path: &str, fallback_uri: Option<&str>, in_current: bool, ctrl_held: bool, defview: isize) {
    if ctrl_held {
        open_terminal_in(Path::new(path));
        return;
    }
    if in_current && navigate_explorer_tab(defview, path) {
        return;
    }
    if let Some(uri) = fallback_uri {
        shell_open_str("explorer.exe", Some(uri));
    } else {
        shell_open_str(path, None);
    }
}

pub fn execute_command(id: u32, target: Option<&ExplorerTarget>) {
    let shift_held = unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) } < 0;
    let ctrl_held = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) } < 0;
    let current_window_pref = {
        let g = state().read().unwrap_or_else(|e| e.into_inner());
        g.current_window
    };
    let in_current = current_window_pref ^ shift_held;
    let defview = target
        .filter(|t| !t.is_desktop && t.defview_hwnd != 0)
        .map(|t| t.defview_hwnd)
        .unwrap_or(0);

    if (CMD_GOTO_CUSTOM_BASE..=CMD_GOTO_CUSTOM_END).contains(&id) {
        let idx = (id - CMD_GOTO_CUSTOM_BASE) as usize;
        let entry = {
            let g = state().read().unwrap_or_else(|e| e.into_inner());
            g.custom_items.get(idx).map(|c| c.item.clone())
        };
        let Some(custom) = entry else {
            return;
        };
        let path_str = custom.path.trim();
        if path_str.is_empty() {
            return;
        }
        match custom.kind {
            GoToCustomKind::Folder => {
                open_folder_dest(path_str, None, in_current, ctrl_held, defview);
            }
            GoToCustomKind::File => {
                if ctrl_held {
                    if let Some(parent) = Path::new(path_str).parent() {
                        open_terminal_in(parent);
                    }
                } else {
                    shell_open_str(path_str, None);
                }
            }
            GoToCustomKind::Link => {
                if path_str.starts_with("shell:") && in_current && navigate_explorer_tab(defview, path_str) {
                    return;
                }
                if path_str.starts_with("shell:") {
                    shell_open_str("explorer.exe", Some(path_str));
                } else {
                    shell_open_str(path_str, None);
                }
            }
        }
        return;
    }

    if (CMD_GOTO_DRIVE_BASE..=CMD_GOTO_DRIVE_END).contains(&id) {
        let idx = (id - CMD_GOTO_DRIVE_BASE) as usize;
        let path = {
            let g = state().read().unwrap_or_else(|e| e.into_inner());
            g.drives.get(idx).map(|d| d.path.clone())
        };
        if let Some(p) = path {
            open_folder_dest(&p, None, in_current, ctrl_held, defview);
        }
        return;
    }

    if (CMD_GOTO_QA_BASE..=CMD_GOTO_QA_END).contains(&id) {
        let idx = (id - CMD_GOTO_QA_BASE) as usize;
        let path = {
            let g = state().read().unwrap_or_else(|e| e.into_inner());
            g.quick_access.get(idx).map(|q| q.path.clone())
        };
        if let Some(p) = path {
            open_folder_dest(&p, None, in_current, ctrl_held, defview);
        }
        return;
    }

    let Some(spec) = go_to_builtin_target(id) else {
        return;
    };
    match spec {
        GoToTarget::KnownFolder(folder_id, fallback_uri) => {
            if let Some(path) = known_folder_path(folder_id) {
                open_folder_dest(&path, None, in_current, ctrl_held, defview);
            } else if !ctrl_held {
                if in_current && navigate_explorer_tab(defview, fallback_uri) {
                    return;
                }
                shell_open_str("explorer.exe", Some(fallback_uri));
            }
        }
        GoToTarget::TempDir => {
            let path = std::env::temp_dir();
            open_folder_dest(&path.to_string_lossy(), None, in_current, ctrl_held, defview);
        }
        GoToTarget::ShellUri(uri) => {
            if in_current && navigate_explorer_tab(defview, uri) {
                return;
            }
            shell_open_str("explorer.exe", Some(uri));
        }
        GoToTarget::External(cmd) => shell_open_str(cmd, None),
    }
}

/// Opens a native Windows file picker for pinning any file or executable to "Go to".
pub fn pick_any_file_dialog(owner_hwnd_raw: isize, title: &str) -> Option<PathBuf> {
    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(&HSTRING::from(title))?;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_items_group_into_submenus_and_handle_missing_entries() {
        let snap = Snapshot {
            enabled: true,
            explorer: true,
            folders: true,
            show_add_current: true,
            show_manage: true,
            hide_missing: false,
            custom_items: vec![
                CachedCustomItem {
                    item: GoToCustomItem {
                        path: r"C:\Work\Alpha".into(),
                        label: "Alpha".into(),
                        group: String::new(),
                        kind: GoToCustomKind::Folder,
                    },
                    key: r"c:\work\alpha".into(),
                    exists: true,
                    resolved: true,
                    icon: None,
                },
                CachedCustomItem {
                    item: GoToCustomItem {
                        path: r"C:\Work\Beta".into(),
                        label: String::new(),
                        group: "Work".into(),
                        kind: GoToCustomKind::Folder,
                    },
                    key: r"c:\work\beta".into(),
                    exists: false,
                    resolved: true,
                    icon: None,
                },
            ],
            ..Default::default()
        };

        let menu = build_submenu_from_snapshot(&snap, false, false, false, Some(Path::new(r"C:\Temp"))).unwrap();
        let MenuEntry::Submenu { children, .. } = menu else {
            panic!("expected Go to submenu");
        };
        assert!(children.iter().any(|e| matches!(e, MenuEntry::Item { id, label, disabled: false, .. } if *id == CMD_GOTO_CUSTOM_BASE && label == "Alpha")));
        assert!(children.iter().any(|e| matches!(e, MenuEntry::Submenu { label, children, .. } if label == "Work" && matches!(children.first(), Some(MenuEntry::Item { disabled: true, label: l, .. }) if l == "Beta"))));
        assert!(children.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_GOTO_ADD_CURRENT, .. })));
        assert!(children.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_GOTO_MANAGE, .. })));

        // Already pinned folder omits "Add current folder"; hide_missing omits missing Beta group.
        let mut snap2 = snap;
        snap2.hide_missing = true;
        let menu2 = build_submenu_from_snapshot(&snap2, false, false, false, Some(Path::new(r"C:\Work\Alpha"))).unwrap();
        let MenuEntry::Submenu { children: c2, .. } = menu2 else {
            panic!("expected Go to submenu");
        };
        assert!(!c2.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Work")));
        assert!(!c2.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_GOTO_ADD_CURRENT, .. })));
    }

    #[test]
    fn hidden_builtins_and_item_menu_surface_are_respected() {
        let mut hidden = HashSet::new();
        hidden.insert("user".to_string());
        hidden.insert("downloads".to_string());
        let snap = Snapshot {
            enabled: true,
            folders: true,
            explorer: false,
            items_menu: true,
            hidden_builtins: hidden,
            ..Default::default()
        };
        assert!(build_submenu_from_snapshot(&snap, false, false, false, None).is_none());
        let menu = build_submenu_from_snapshot(&snap, false, false, true, None).unwrap();
        let MenuEntry::Submenu { children, .. } = menu else {
            panic!("expected Go to submenu");
        };
        assert!(!children.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_GOTO_USER | CMD_GOTO_DOWNLOADS, .. })));
        assert!(children.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_GOTO_PICTURES, .. })));
        assert!(children.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_GOTO_THIS_PC, .. })));
    }
}
