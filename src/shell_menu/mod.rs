use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;

use lynxmenu_protocol::{
    FALLBACK_CONTEXTMENU_MSG, MenuEntry, MenuIcon, MenuRequest, TopAction, encode_bgra_as_ico,
    parse_menu_label, tidy_entries,
};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{
    CloseHandle, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, FILETIME, GlobalFree, HANDLE, HWND,
    LPARAM, PROPERTYKEY, SYSTEMTIME, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICBitmapFlipRotator, IWICBitmapSource, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapEncoderNoCache, WICBitmapPaletteTypeCustom, WICBitmapTransformFlipHorizontal,
    WICBitmapTransformFlipVertical, WICBitmapTransformOptions, WICBitmapTransformRotate180,
    WICBitmapTransformRotate270, WICBitmapTransformRotate90, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, DeleteFileW, FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES,
    FIND_FIRST_EX_LARGE_FETCH, FindClose, FindExInfoBasic, FindExSearchNameMatch,
    FindFirstFileExW, FindNextFileW, GetDriveTypeW, GetFileAttributesExW, GetFileAttributesW,
    GetFileExInfoStandard, INVALID_FILE_ATTRIBUTES, OPEN_EXISTING, SetFileAttributesW,
    SetFileTime, WIN32_FILE_ATTRIBUTE_DATA, WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED,
    COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IPersistFile, IServiceProvider, STGM_READ,
};
use windows::Win32::System::Com::StructuredStorage::{
    CreateStreamOnHGlobal, GetHGlobalFromStream, PROPVARIANT, PropVariantClear,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{CF_HDROP, IObjectWithSite};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::{
    CMF_EXPLORE, CMF_EXTENDEDVERBS, CMF_NORMAL, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX,
    CSIDL_DESKTOP, DSD_FORWARD, DSS_SLIDESHOW, DesktopWallpaper, FOLDERVIEWMODE, FVM_CONTENT,
    FVM_DETAILS, FVM_ICON, FVM_LIST, FVM_SMALLICON, FVM_TILE, FWF_AUTOARRANGE, FWF_NOICONS,
    FWF_SNAPTOGRID, GCS_VERBA, GCS_VERBW, IContextMenu, IContextMenu2, IContextMenu3,
    IDesktopWallpaper, IFolderView2, IPersistFolder2, IShellBrowser, IShellFolder, IShellItem,
    IShellItemArray, IShellLinkW, IShellView, IShellWindows, IWebBrowser2,
    SEE_MASK_UNICODE, SHBindToObject, SHBindToParent, SHCNE_ATTRIBUTES, SHCNE_RENAMEITEM,
    SHCNE_UPDATEITEM, SHCNF_PATHW, SHChangeNotify, SHCreateItemFromIDList, SHFILEINFOW,
    SHGFI_ICON, SHGFI_SMALLICON, SHGDN_FORPARSING, SHGDN_INFOLDER, SHGDNF, SHGetFileInfoW,
    SHGetSetSettings, SHParseDisplayName, SHQUERYRBINFO, SHQueryRecycleBinW,
    SHELLSTATEA, SID_STopLevelBrowser, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH,
    SLGP_RAWPATH, SORT_ASCENDING, SORT_DESCENDING, SORTCOLUMN, SSF_AUTOCHECKSELECT, SSF_MASK,
    SSF_SHOWALLOBJECTS, SSF_SHOWEXTENSIONS, SSF_SHOWSUPERHIDDEN, SVGIO_ALLVIEW, SVGIO_SELECTION,
    SVSI_DESELECT, SVSI_DESELECTOTHERS, SVSI_EDIT, SVSI_ENSUREVISIBLE, SVSI_FOCUSED, SVSI_SELECT,
    SVUIA_ACTIVATE_FOCUS, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellExecuteW, ShellLink, ShellWindows,
    StrRetToBufW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DispatchMessageW, GetClassNameW, GetIconInfo, GetMenuItemCount, GetMenuItemInfoW,
    GetParent, HICON, HMENU, ICONINFO, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED,
    MFS_GRAYED, MFT_RADIOCHECK, MFT_SEPARATOR, MIIM_BITMAP,
    MIIM_CHECKMARKS, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MSG,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, PostMessageW, QS_ALLINPUT, RegisterClassW,
    RegisterWindowMessageW, SW_SHOWNORMAL, SetForegroundWindow, TranslateMessage,
    WINDOW_EX_STYLE, WM_COMMAND, WM_INITMENUPOPUP, WNDCLASSW, WS_POPUP,
};
use windows::core::{BSTR, GUID, Interface as _, PCSTR, PCWSTR, PSTR, PWSTR, w};

mod clipboard;
mod builder;
mod extensions;
mod file_ops;
mod folder_size;
mod options;
mod sta;
mod view_sort;
#[cfg(test)]
mod tests;

#[cfg(test)]
use builder::build_menu_with_hoisted_mode;
pub use builder::{build_instant_menu, organize_classic_shell_menu};
pub(crate) use builder::{HoistedSlots, build_menu_with_hoisted};
use clipboard::*;
use extensions::*;
use file_ops::*;
use folder_size::*;
use options::*;
use sta::*;
use view_sort::*;

pub use clipboard::{copy_relative_indent_px, is_copy_relative_cmd};
pub(crate) use clipboard::set_clipboard_text;
pub(crate) use extensions::{ExtSession, build_classic_entries, build_ext_session_with_defer, create_ext_owner_window, fill_deferred_submenu, il_find_last_id, invoke_ext_command, normalize_label, parse_pidl, partition_ext_entries, pump_sta_messages};
#[cfg(test)]
pub(crate) use extensions::TaggedEntry;
pub use file_ops::{append_quick_new_templates_if_enabled, change_selected_extension, validate_extension_input};
#[cfg(test)]
pub use file_ops::change_extension_paths;
pub use folder_size::{begin_folder_size_session, cancel_folder_size_scan, compute_folder_size_entries, is_folder_size_submenu_label};
pub(crate) use folder_size::{folder_size_lazy_label_in};
pub use options::{build_go_to_submenu, cancel_active_hash, execute_go_to_command, has_folder_size_session, is_copy_path_submenu_enabled, is_copy_path_submenu_label, is_folder_size_inline_enabled, is_go_to_cmd, set_extra_copy_file_contents, set_extra_copy_file_hash, set_extra_copy_path, set_extra_copy_relative_path, set_extra_file_attrs, set_extra_folder_size, set_extra_quick_select, set_extra_quick_utils, set_extra_view_toggles};
pub(crate) use options::{navigate_explorer_tab};
pub(crate) use sta::{clear_terminal_icon_cache, extract_path_icon, hicon_to_ico, terminal_icon, terminal_icon_cache_bytes};

/// Core instant action command IDs (below `CMD_SHELL_EXT_BASE`).
pub const CMD_OPEN: u32 = 1;
pub const CMD_OPEN_TERMINAL: u32 = 2;
pub const CMD_CUT: u32 = 3;
pub const CMD_COPY: u32 = 4;
pub const CMD_COPY_PATH: u32 = 5;
pub const CMD_PASTE: u32 = 6;
pub const CMD_UNDO: u32 = 7;
pub const CMD_RENAME: u32 = 8;
pub const CMD_DELETE: u32 = 9;
pub const CMD_REFRESH: u32 = 10;
pub const CMD_PROPERTIES: u32 = 11;
pub const CMD_DISPLAY_SETTINGS: u32 = 14;
pub const CMD_PERSONALIZE: u32 = 15;
pub const CMD_NEXT_WALLPAPER: u32 = 16;
pub const CMD_OPEN_NEW_WINDOW: u32 = 17;
pub const CMD_OPEN_NEW_TAB: u32 = 18;
pub const CMD_SHARE: u32 = 19;
pub const CMD_SHOW_MORE_OPTIONS: u32 = 0x7FFF_FFFE;

// Native Explorer View & Sort commands (executed via IFolderView2 on the warm STA thread).
pub const CMD_VIEW_EXTRA_LARGE: u32 = 30;
pub const CMD_VIEW_LARGE: u32 = 31;
pub const CMD_VIEW_MEDIUM: u32 = 32;
pub const CMD_VIEW_SMALL: u32 = 33;
pub const CMD_VIEW_LIST: u32 = 34;
pub const CMD_VIEW_DETAILS: u32 = 35;
pub const CMD_VIEW_TILES: u32 = 36;
pub const CMD_VIEW_CONTENT: u32 = 37;
pub const CMD_VIEW_AUTO_ARRANGE: u32 = 38;
pub const CMD_VIEW_ALIGN_GRID: u32 = 39;
pub const CMD_VIEW_SHOW_DESKTOP_ICONS: u32 = 40;

pub const CMD_SORT_NAME: u32 = 41;
pub const CMD_SORT_SIZE: u32 = 42;
pub const CMD_SORT_TYPE: u32 = 43;
pub const CMD_SORT_DATE: u32 = 44;
pub const CMD_SORT_ASC: u32 = 45;
pub const CMD_SORT_DESC: u32 = 46;
pub const CMD_VIEW_HIDDEN_FILES: u32 = 47;
pub const CMD_VIEW_FILE_EXTENSIONS: u32 = 48;

// Placeholder command IDs replaced by live `CMD_SHELL_EXT_BASE + id` once IContextMenu loads.
pub const CMD_PIN_QUICK_ACCESS: u32 = 50;
pub const CMD_PIN_START: u32 = 51;
pub const CMD_FAVORITES: u32 = 52;
pub const CMD_RUN_AS_ADMIN: u32 = 53;

// Direct "New" submenu actions (Folder, Shortcut, and cached ShellNew / packaged file types).
pub const CMD_NEW_FOLDER: u32 = 60;
pub const CMD_NEW_SHORTCUT: u32 = 61;

// Enhanced "Copy path" submenu actions (opt-in via Extra features).
pub const CMD_COPY_PATH_QUOTED: u32 = 70;
pub const CMD_COPY_PATH_UNQUOTED: u32 = 71;
pub const CMD_COPY_PATH_FORWARD: u32 = 72;
pub const CMD_COPY_PATH_FILE_URI: u32 = 73;
pub const CMD_COPY_PATH_PARENT: u32 = 74;
pub const CMD_COPY_PATH_NAME: u32 = 75;
pub const CMD_COPY_PATH_STEM: u32 = 76;
pub const CMD_COPY_PATH_EXT: u32 = 77;
pub const CMD_COPY_PATH_SHORTCUT_TARGET: u32 = 78;
pub const CMD_COPY_PATH_WSL: u32 = 79;
pub const CMD_COPY_PATH_ESCAPED: u32 = 80;
pub const CMD_COPY_PATH_CD: u32 = 81;

// Additional Explorer View toggles (opt-in via Extra features).
pub const CMD_VIEW_SYSTEM_FILES: u32 = 82;
pub const CMD_VIEW_CHECKBOXES: u32 = 83;

// Quick selection helpers (opt-in via Extra features).
pub const CMD_SELECT_ALL: u32 = 84;
pub const CMD_SELECT_INVERT: u32 = 85;
pub const CMD_SELECT_NONE: u32 = 86;
pub const CMD_SELECT_SAME_TYPE: u32 = 87;

pub const CMD_ATTR_HIDDEN: u32 = 88;
pub const CMD_ATTR_SYSTEM: u32 = 89;
pub const CMD_ATTR_READONLY: u32 = 90;
pub const CMD_ATTR_ARCHIVE: u32 = 91;
pub const CMD_ATTR_TOUCH: u32 = 92;
pub const CMD_ATTR_COPY_CREATED: u32 = 93;
pub const CMD_ATTR_COPY_MODIFIED: u32 = 94;
pub const CMD_ATTR_COPY_ACCESSED: u32 = 95;
pub const CMD_ATTR_COPY_SIZE: u32 = 96;

// Quick utilities (opt-in via Extra features).
pub const CMD_CHANGE_EXT: u32 = 97;
pub const CMD_TAKE_OWNERSHIP: u32 = 98;
pub const CMD_REG_DLL: u32 = 99;
pub const CMD_UNREG_DLL: u32 = 100;
pub const CMD_FOLDER_OPTIONS: u32 = 101;
pub const CMD_CUSTOMIZE_FOLDER: u32 = 102;
pub const CMD_NEW_DATED_FOLDER: u32 = 103;
pub const CMD_NEW_BLANK_TXT: u32 = 104;
pub const CMD_NEW_BLANK_JSON: u32 = 105;
pub const CMD_NEW_BLANK_XML: u32 = 106;
pub const CMD_NEW_BLANK_HTML: u32 = 107;

// "Go to" quick-jump submenu (opt-in via Extra features).
pub const CMD_GOTO_USER: u32 = 108;
pub const CMD_GOTO_DOWNLOADS: u32 = 109;
pub const CMD_GOTO_DESKTOP: u32 = 110;
pub const CMD_GOTO_DOCUMENTS: u32 = 111;
pub const CMD_GOTO_APPDATA: u32 = 112;
pub const CMD_GOTO_LOCALAPPDATA: u32 = 113;
pub const CMD_GOTO_TEMP: u32 = 114;
pub const CMD_GOTO_STARTUP: u32 = 115;
pub const CMD_GOTO_PROGRAMS: u32 = 116;
pub const CMD_GOTO_APPSFOLDER: u32 = 117;

pub const CMD_GOTO_SET_SYSTEM: u32 = 118;
pub const CMD_GOTO_SET_DISPLAY: u32 = 119;
pub const CMD_GOTO_SET_NETWORK: u32 = 120;
pub const CMD_GOTO_SET_BLUETOOTH: u32 = 121;
pub const CMD_GOTO_SET_APPS: u32 = 122;
pub const CMD_GOTO_SET_PERSONALIZATION: u32 = 123;
pub const CMD_GOTO_SET_UPDATE: u32 = 124;
pub const CMD_GOTO_SET_POWER: u32 = 125;
pub const CMD_GOTO_SET_STORAGE: u32 = 126;

pub const CMD_GOTO_TOOL_RECYCLE_BIN: u32 = 127;
pub const CMD_GOTO_TOOL_CONTROL_PANEL: u32 = 128;
pub const CMD_GOTO_TOOL_SERVICES: u32 = 129;
pub const CMD_GOTO_TOOL_REGEDIT: u32 = 130;
pub const CMD_GOTO_TOOL_DEVICE_MGR: u32 = 131;
pub const CMD_GOTO_PICTURES: u32 = 132;
pub const CMD_GOTO_VIDEOS: u32 = 133;
pub const CMD_GOTO_MUSIC: u32 = 134;
pub const CMD_GOTO_THIS_PC: u32 = 135;
pub const CMD_GOTO_HOME: u32 = 136;
pub const CMD_GOTO_ADD_CURRENT: u32 = 140;
pub const CMD_GOTO_PIN_TOGGLE: u32 = 141;
pub const CMD_GOTO_MANAGE: u32 = 142;

// "Copy file hash" submenu (opt-in via Extra features).
pub const CMD_COPY_HASH_MD5: u32 = 143;
pub const CMD_COPY_HASH_SHA1: u32 = 144;
pub const CMD_COPY_HASH_SHA256: u32 = 145;
pub const CMD_COPY_HASH_SHA512: u32 = 146;
pub const CMD_UNBLOCK_FILE: u32 = 147;
pub const CMD_COPY_FILE_CONTENTS: u32 = 148;
pub const CMD_FOLDER_SIZE_BYTES: u32 = 149;
pub const CMD_FOLDER_SIZE_FILES: u32 = 150;
pub const CMD_FOLDER_SIZE_FOLDERS: u32 = 151;
pub const CMD_FOLDER_SIZE_ITEMS: u32 = 152;

pub const CMD_NEW_TYPE_BASE: u32 = 0x2000;
pub const CMD_NEW_TYPE_END: u32 = 0x2FFF;

// Direct "Send to" bypass targets (SendTo folder + removable/mapped drives).
pub const CMD_SEND_TO_BASE: u32 = 0x3000;
pub const CMD_SEND_TO_END: u32 = 0x3FFF;

// Cached shell-extension placeholder IDs shown at t = 0 ms before live IContextMenu finishes;
// clicking one queues it by normalized label path and runs it automatically once the host replies.
pub const CMD_CACHED_EXT_BASE: u32 = 0x4000;
pub const CMD_CACHED_EXT_END: u32 = 0x4FFF;

// "Copy relative path" submenu (opt-in via Extra features).
pub const CMD_COPY_RELATIVE_BASE: u32 = 0x5000;
pub const CMD_COPY_RELATIVE_END: u32 = 0x50FF;
pub const CMD_COPY_RELATIVE_PICK: u32 = 0x5100;
pub const CMD_COPY_RELATIVE_HEADER: u32 = 0x5101;
// Dynamic "Go to" custom pins, drives, and Explorer Quick Access folders.
pub const CMD_GOTO_CUSTOM_BASE: u32 = 0x5200;
pub const CMD_GOTO_CUSTOM_END: u32 = 0x52FF;
pub const CMD_GOTO_DRIVE_BASE: u32 = 0x5300;
pub const CMD_GOTO_DRIVE_END: u32 = 0x53FF;
pub const CMD_GOTO_QA_BASE: u32 = 0x5400;
pub const CMD_GOTO_QA_END: u32 = 0x54FF;
pub(super) const MAX_RELATIVE_ANCESTORS: usize = 10;
pub(super) const RELATIVE_PREVIEW_MAX_CHARS: usize = 34;

/// Any selected command ID `>= CMD_SHELL_EXT_BASE` maps to a live Windows `IContextMenu` item
/// (`win32_id = id - CMD_SHELL_EXT_BASE`) held by the isolated `--shell-host` process.
pub const CMD_SHELL_EXT_BASE: u32 = 0x10000;

/// Submenu label used in unit tests.
#[cfg(test)]
pub const APP_EXTENSIONS_LABEL: &str = "App extensions";

// Standard Windows ShellView (`SHELLDLL_DefView`) WM_COMMAND IDs (shlobj/shell32).
pub(super) const FCIDM_SHVIEW_DELETE: usize = 0x7011;
pub(super) const FCIDM_SHVIEW_RENAME: usize = 0x7012;
pub(super) const FCIDM_SHVIEW_PROPERTIES: usize = 0x7013;
pub(super) const FCIDM_SHVIEW_CUT: usize = 0x7018;
pub(super) const FCIDM_SHVIEW_COPY: usize = 0x7019;
pub(super) const FCIDM_SHVIEW_PASTE: usize = 0x701A;
pub(super) const FCIDM_SHVIEW_UNDO: usize = 0x701B;
pub(super) const FCIDM_SHVIEW_REFRESH: usize = 0x7103;
pub(super) const CMD_WIN_CUSTOMIZE_FOLDER: usize = 28722;

// Standard Windows Shell property keys (FMTID_Storage = {B725F130-47EF-101A-A5F1-02608C9EEBAC}).
pub(super) const FMTID_STORAGE: GUID = GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac);
pub(super) const PKEY_ITEM_TYPE_TEXT: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 4,
};
pub(super) const PKEY_ITEM_NAME_DISPLAY: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 10,
};
pub(super) const PKEY_SIZE: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 12,
};
pub(super) const PKEY_DATE_MODIFIED: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 14,
};

pub(super) const CF_DIB_FMT: u32 = 8;
pub(super) const CF_UNICODETEXT_FMT: u32 = 13;
pub(super) const MAX_COPY_TEXT_BYTES: u64 = 16 * 1024 * 1024;
pub(super) const MAX_COPY_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
pub(super) const MAX_COPY_IMAGE_PIXELS: u64 = 64_000_000;
pub(super) const MAX_EXT_DEPTH: usize = 3;
pub(super) const MAX_EXT_ITEMS: usize = 250;


pub(super) fn should_show_instant_open_with(path: &Path) -> bool {
    let key = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    !matches!(
        key.as_str(),
        "lnk" | "exe" | "bat" | "cmd" | "com" | "msi" | "scr" | "cpl" | "pif" | "url"
    )
}

pub(super) fn should_show_instant_exe_verbs(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}


#[derive(Clone, Debug, Default)]
pub struct ViewSnapshot {
    pub view_mode: Option<(i32, i32)>,
    pub folder_flags: u32,
    pub sort_col: Option<(PROPERTYKEY, i32)>,
    pub has_slideshow: bool,
    pub open_icon: Option<MenuIcon>,
}

#[derive(Clone, Debug)]
pub struct ExplorerTarget {
    pub folder: PathBuf,
    pub selected: Vec<PathBuf>,
    pub is_desktop: bool,
    pub defview_hwnd: isize,
    pub top_hwnd: isize,
    pub source_hwnd: isize,
    pub lparam: isize,
    pub view: ViewSnapshot,
}

#[derive(Clone, Debug)]
pub struct InstantMenuData {
    pub top_actions: Vec<TopAction>,
    pub items: Vec<MenuEntry>,
    /// Normalized label paths indexed by `id - CMD_CACHED_EXT_BASE` for fast-click replay.
    pub cached_labels: Vec<String>,
}

/// Complete hydrated menu update delivered once Windows `IContextMenu` finishes loading.
pub struct ShellMenuUpdate {
    pub seq: u64,
    pub top_actions: Vec<TopAction>,
    pub items: Vec<MenuEntry>,
    pub classic_items: Vec<MenuEntry>,
    pub lazy_submenus: Vec<String>,
    pub timings: Vec<crate::shell_host::com_block::ExtensionTiming>,
}

pub(super) enum ResolveJob {
    Resolve {
        defview_hwnd: isize,
        top_hwnd: isize,
        source_hwnd: isize,
        lparam: isize,
        is_desktop: bool,
        reply: mpsc::SyncSender<Option<(ExplorerTarget, bool)>>,
    },
    ApplyView {
        target: ExplorerTarget,
        cmd: u32,
    },
    SelectAndRename {
        target: ExplorerTarget,
        path: PathBuf,
    },
}

/// Hybrid shell backend:
/// - `resolve_tx`: warm in-process COM STA thread talking only to Explorer's `IShellWindows` /
///   `IFolderView2` (~1–3 ms, loads zero third-party shell extensions).
/// - `host`: out-of-process `--shell-host` (+ warm `--spare`) for all third-party `IContextMenu`,
///   `IExplorerCommand`, `Send to` drops, and lazy submenu fills.
pub struct ShellBackend {
    pub(super) resolve_tx: mpsc::Sender<ResolveJob>,
    pub(super) host: crate::shell_host::ShellHostClient,
}

impl ShellBackend {
    pub fn start(
        blocked_extensions: Vec<String>,
    ) -> (
        Self,
        async_channel::Receiver<ShellMenuUpdate>,
        async_channel::Receiver<crate::shell_host::LazySubmenuUpdate>,
        async_channel::Receiver<crate::shell_host::SendToUpdate>,
    ) {
        let (resolve_tx, resolve_rx) = mpsc::channel::<ResolveJob>();
        let (update_tx, update_rx) = async_channel::unbounded::<ShellMenuUpdate>();
        let (submenu_tx, submenu_rx) = async_channel::unbounded();
        let (send_to_tx, send_to_rx) = async_channel::unbounded();

        // Preload disk-cached menu snapshots + ShellNew templates in the background at startup so
        // the very first right-click after launch never touches disk or waits on cold scans.
        crate::shell_menu_cache::preload_async();
        let _ = crate::shell_new::cached_or_refresh();

        std::thread::Builder::new()
            .name("lynxmenu-shell-resolve".into())
            .spawn(move || resolve_sta_loop(resolve_rx))
            .expect("spawn shell resolve STA thread");

        let host = crate::shell_host::ShellHostClient::start(
            update_tx,
            submenu_tx,
            send_to_tx,
            blocked_extensions,
        );

        (Self { resolve_tx, host }, update_rx, submenu_rx, send_to_rx)
    }

    /// Resolves `(ExplorerTarget, can_paste)` for `defview_hwnd` on the warm COM STA thread.
    /// Returns `None` for virtual folders (Recycle Bin, This PC, Home, etc.).
    pub fn resolve_target(
        &self,
        defview_hwnd: isize,
        top_hwnd: isize,
        source_hwnd: isize,
        lparam: isize,
        is_desktop: bool,
    ) -> Option<(ExplorerTarget, bool)> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.resolve_tx
            .send(ResolveJob::Resolve {
                defview_hwnd,
                top_hwnd,
                source_hwnd,
                lparam,
                is_desktop,
                reply,
            })
            .ok()?;
        rx.recv().ok().flatten()
    }

    /// Starts loading Windows `IContextMenu` + parallel sources in `--shell-host`.
    pub fn load_shell_extensions(
        &self,
        seq: u64,
        target: ExplorerTarget,
        can_paste: bool,
        extended: bool,
    ) {
        self.host.load_menu(seq, target, can_paste, extended);
    }

    /// Updates the CLSIDs blocked before COM instantiation inside `--shell-host`.
    pub fn set_blocked_extensions(&self, clsids: Vec<String>) {
        self.host.set_blocked_extensions(clsids);
    }

    /// Enables or disables per-extension timing capture inside `--shell-host`.
    pub fn set_profiling(&self, enabled: bool) {
        self.host.set_profiling(enabled);
    }

    /// Requests lazy fill for a deferred slow submenu inside `--shell-host`.
    pub fn fill_submenu(&self, seq: u64, norm_label: String) {
        self.host.fill_submenu(seq, norm_label);
    }

    /// Invokes a Windows `IContextMenu` extension item inside `--shell-host`.
    pub fn invoke_extension(&self, seq: u64, win32_id: u32) {
        self.host.invoke_extension(seq, win32_id);
    }

    /// Queues a fast-click on a cached `t = 0 ms` extension item so it fires automatically once
    /// `--shell-host` finishes loading the live `IContextMenu` for `seq`.
    pub fn invoke_pending_extension(&self, seq: u64, label_path: String) {
        self.host.invoke_pending_extension(seq, label_path);
    }

    /// Invokes a direct `Send to` target via `IDropTarget` inside `--shell-host`.
    pub fn invoke_send_to(&self, seq: u64, idx: usize, selected: Vec<PathBuf>) {
        self.host.invoke_send_to(seq, idx, selected);
    }

    /// Releases the active `IContextMenu` COM session once a menu is dismissed.
    pub fn release_extensions(&self, seq: u64) {
        self.host.release(seq);
    }

    pub fn shutdown(&self) {
        crate::shell_menu_cache::flush_if_dirty();
        self.host.shutdown();
    }

    pub(super) fn apply_view_cmd(&self, target: ExplorerTarget, cmd: u32) {
        let _ = self.resolve_tx.send(ResolveJob::ApplyView { target, cmd });
    }

    pub(super) fn select_and_rename(&self, target: ExplorerTarget, path: PathBuf) {
        let _ = self
            .resolve_tx
            .send(ResolveJob::SelectAndRename { target, path });
    }
}

/// Replays `WM_CONTEXTMENU` back into `SHELLDLL_DefView` when the target is a virtual shell object
/// (or if `Show more options` is clicked before `IContextMenu` finishes loading).
pub fn post_fallback_context_menu(defview_hwnd: isize, source_hwnd: isize, lparam: isize) {
    if defview_hwnd == 0 {
        return;
    }
    let msg = fallback_msg_id();
    if msg == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(
            Some(HWND(defview_hwnd as *mut _)),
            msg,
            WPARAM(source_hwnd as usize),
            LPARAM(lparam),
        );
    }
}

pub(super) fn fallback_msg_id() -> u32 {
    let cached = FALLBACK_MSG_ID.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let name = wide_null(FALLBACK_CONTEXTMENU_MSG);
    let id = unsafe { RegisterWindowMessageW(PCWSTR(name.as_ptr())) };
    if id != 0 {
        FALLBACK_MSG_ID.store(id, Ordering::Relaxed);
    }
    id
}

pub(crate) fn loading_placeholder() -> MenuEntry {
    MenuEntry::Item {
        id: 0,
        label: crate::i18n::active_language().strings().menu_loading.into(),
        shortcut: None,
        disabled: true,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    }
}

pub(super) fn radio_item(id: u32, raw_label: &str, checked: bool) -> MenuEntry {
    let (label, shortcut, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut,
        disabled: false,
        checked,
        radio: true,
        icon: None,
        mnemonic,
    }
}

pub(super) fn view_item(
    id: u32,
    raw_label: &str,
    shortcut: Option<&str>,
    checked: bool,
    radio: bool,
    icon_name: &str,
) -> MenuEntry {
    let (label, _, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut: shortcut.map(str::to_owned),
        disabled: false,
        checked,
        radio,
        icon: Some(MenuIcon::Named(icon_name.into())),
        mnemonic,
    }
}

pub(crate) fn item(
    id: u32,
    raw_label: &str,
    shortcut: Option<&str>,
    disabled: bool,
    icon_name: &str,
) -> MenuEntry {
    let (label, _, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut: shortcut.map(str::to_owned),
        disabled,
        checked: false,
        radio: false,
        icon: Some(MenuIcon::Named(icon_name.into())),
        mnemonic,
    }
}

pub(crate) fn item_with_icon(
    id: u32,
    raw_label: &str,
    shortcut: Option<&str>,
    disabled: bool,
    icon: Option<MenuIcon>,
) -> MenuEntry {
    let (label, _, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut: shortcut.map(str::to_owned),
        disabled,
        checked: false,
        radio: false,
        icon,
        mnemonic,
    }
}

pub(super) fn with_mnemonic(mut entry: MenuEntry, ch: char) -> MenuEntry {
    match &mut entry {
        MenuEntry::Item { mnemonic, .. } | MenuEntry::Submenu { mnemonic, .. } => {
            *mnemonic = Some(ch);
        }
        MenuEntry::Separator | MenuEntry::Header { .. } => {}
    }
    entry
}

pub(super) fn top_action(id: u32, label: &str, disabled: bool, icon_name: &str) -> TopAction {
    let mnemonic = match normalize_label(label).as_str() {
        "cut" => Some('t'),
        "copy" => Some('c'),
        "paste" => Some('p'),
        "rename" => Some('m'),
        "share" => Some('h'),
        "delete" => Some('d'),
        _ => label.chars().next().map(|c| c.to_ascii_lowercase()),
    };
    TopAction {
        id,
        label: label.into(),
        disabled,
        icon: Some(MenuIcon::Named(icon_name.into())),
        mnemonic,
    }
}


/// Executes a chosen instant menu item (`CMD_*` natively, queues cached placeholders until
/// live `IContextMenu` replies, or delegates `>= CMD_SHELL_EXT_BASE` to the live session).
pub fn execute_action(
    id: u32,
    seq: u64,
    target: &ExplorerTarget,
    cached_labels: &[String],
    backend: &ShellBackend,
) {
    if id == 0 {
        backend.release_extensions(seq);
        return;
    }
    if id == CMD_SHOW_MORE_OPTIONS {
        // Fallback path if clicked before `IContextMenu` finished loading into PopupCoordinator.
        backend.release_extensions(seq);
        post_fallback_context_menu(target.defview_hwnd, target.source_hwnd, target.lparam);
        return;
    }
    if (CMD_SEND_TO_BASE..=CMD_SEND_TO_END).contains(&id) {
        let idx = (id - CMD_SEND_TO_BASE) as usize;
        backend.invoke_send_to(seq, idx, target.selected.clone());
        return;
    }
    if (CMD_CACHED_EXT_BASE..=CMD_CACHED_EXT_END).contains(&id) {
        let idx = (id - CMD_CACHED_EXT_BASE) as usize;
        if let Some(label_path) = cached_labels.get(idx) {
            backend.invoke_pending_extension(seq, label_path.clone());
        } else {
            backend.release_extensions(seq);
        }
        return;
    }
    match id {
        CMD_SHARE => {
            backend.invoke_pending_extension(seq, "share".into());
            return;
        }
        CMD_PIN_QUICK_ACCESS => {
            backend.invoke_pending_extension(seq, "pin to quick access".into());
            return;
        }
        CMD_PIN_START => {
            backend.invoke_pending_extension(seq, "pin to start".into());
            return;
        }
        CMD_FAVORITES => {
            backend.invoke_pending_extension(seq, "add to favorites".into());
            return;
        }
        CMD_RUN_AS_ADMIN => {
            backend.invoke_pending_extension(seq, "run as administrator".into());
            return;
        }
        _ => {}
    }
    if id >= CMD_SHELL_EXT_BASE {
        backend.invoke_extension(seq, id - CMD_SHELL_EXT_BASE);
        return;
    }

    backend.release_extensions(seq);

    match id {
        CMD_NEW_FOLDER => {
            if let Some(created) = crate::shell_new::create_new_folder(&target.folder) {
                backend.select_and_rename(target.clone(), created);
            } else {
                send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
            }
        }
        CMD_NEW_SHORTCUT => {
            let _ = crate::shell_new::create_new_shortcut(&target.folder);
        }
        CMD_NEW_TYPE_BASE..=CMD_NEW_TYPE_END => {
            let idx = (id - CMD_NEW_TYPE_BASE) as usize;
            if let Some(created) = crate::shell_new::create_new_type_by_index(&target.folder, idx) {
                backend.select_and_rename(target.clone(), created);
            } else {
                send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
            }
        }
        CMD_OPEN => {
            for path in &target.selected {
                shell_open(path, None);
            }
        }
        CMD_OPEN_NEW_TAB => {
            if let Some(dir) = target.selected.first() {
                shell_exec_verb(dir, w!("opennewtab"));
            }
        }
        CMD_OPEN_NEW_WINDOW => {
            if let Some(dir) = target.selected.first() {
                shell_exec_verb(dir, w!("opennewwindow"));
            }
        }
        CMD_OPEN_TERMINAL => {
            let dir = if target.selected.len() == 1 && target.selected[0].is_dir() {
                &target.selected[0]
            } else {
                &target.folder
            };
            open_terminal_in(dir);
        }
        CMD_CUT => send_defview_cmd(target, FCIDM_SHVIEW_CUT),
        CMD_COPY => send_defview_cmd(target, FCIDM_SHVIEW_COPY),
        CMD_COPY_PATH => copy_paths_for_cmd(target, default_copy_path_cmd(active_copy_path_default())),
        CMD_COPY_PATH_QUOTED..=CMD_COPY_PATH_CD => copy_paths_for_cmd(target, id),
        CMD_COPY_RELATIVE_BASE..=CMD_COPY_RELATIVE_END => copy_relative_for_index(target, id),
        CMD_COPY_RELATIVE_PICK => pick_and_copy_relative_path(target),
        CMD_COPY_HASH_MD5..=CMD_COPY_HASH_SHA512 => copy_file_hashes(target, id),
        CMD_COPY_FILE_CONTENTS => copy_file_contents_action(target),
        CMD_PASTE => send_defview_cmd(target, FCIDM_SHVIEW_PASTE),
        CMD_UNDO => send_explorer_cmd(target, FCIDM_SHVIEW_UNDO),
        CMD_RENAME => send_defview_cmd(target, FCIDM_SHVIEW_RENAME),
        CMD_DELETE => send_defview_cmd(target, FCIDM_SHVIEW_DELETE),
        CMD_REFRESH => send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH),
        CMD_PROPERTIES => send_defview_cmd(target, FCIDM_SHVIEW_PROPERTIES),
        CMD_DISPLAY_SETTINGS => shell_open_str("ms-settings:display", None),
        CMD_PERSONALIZE => shell_open_str("ms-settings:personalization", None),
        CMD_NEXT_WALLPAPER => advance_desktop_wallpaper(),
        CMD_VIEW_HIDDEN_FILES => toggle_shell_state_bit(SSF_SHOWALLOBJECTS, SS_SHOW_ALL_OBJECTS, false),
        CMD_VIEW_FILE_EXTENSIONS => toggle_shell_state_bit(SSF_SHOWEXTENSIONS, SS_SHOW_EXTENSIONS, false),
        CMD_VIEW_SYSTEM_FILES => toggle_shell_state_bit(SSF_SHOWSUPERHIDDEN, SS_SHOW_SUPER_HIDDEN, false),
        CMD_VIEW_CHECKBOXES => toggle_shell_state_bit(SSF_AUTOCHECKSELECT, SS_AUTO_CHECK_SELECT, true),
        CMD_VIEW_EXTRA_LARGE..=CMD_SORT_DESC => backend.apply_view_cmd(target.clone(), id),
        CMD_SELECT_ALL..=CMD_SELECT_SAME_TYPE => backend.apply_view_cmd(target.clone(), id),
        CMD_ATTR_HIDDEN => toggle_file_attribute(target, FILE_ATTRIBUTE_HIDDEN.0),
        CMD_ATTR_SYSTEM => toggle_file_attribute(target, FILE_ATTRIBUTE_SYSTEM.0),
        CMD_ATTR_READONLY => toggle_file_attribute(target, FILE_ATTRIBUTE_READONLY.0),
        CMD_ATTR_ARCHIVE => toggle_file_attribute(target, FILE_ATTRIBUTE_ARCHIVE.0),
        CMD_ATTR_TOUCH => touch_selected_modified(target),
        CMD_ATTR_COPY_CREATED | CMD_ATTR_COPY_MODIFIED | CMD_ATTR_COPY_ACCESSED => {
            copy_file_timestamp(target, id);
        }
        CMD_ATTR_COPY_SIZE => copy_selected_size(target),
        CMD_FOLDER_SIZE_BYTES..=CMD_FOLDER_SIZE_ITEMS => copy_folder_size_field(seq, id),
        CMD_NEW_DATED_FOLDER => {
            if let Some(created) = crate::shell_new::create_dated_folder(&target.folder) {
                backend.select_and_rename(target.clone(), created);
            } else {
                send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
            }
        }
        CMD_NEW_BLANK_TXT => create_quick_blank_file(target, backend, ".txt"),
        CMD_NEW_BLANK_JSON => create_quick_blank_file(target, backend, ".json"),
        CMD_NEW_BLANK_XML => create_quick_blank_file(target, backend, ".xml"),
        CMD_NEW_BLANK_HTML => create_quick_blank_file(target, backend, ".html"),
        CMD_FOLDER_OPTIONS => open_folder_options(),
        CMD_CUSTOMIZE_FOLDER => send_explorer_cmd(target, CMD_WIN_CUSTOMIZE_FOLDER),
        CMD_TAKE_OWNERSHIP => take_ownership_elevated(&target.selected),
        CMD_REG_DLL => regsvr32_elevated(&target.selected, false),
        CMD_UNREG_DLL => regsvr32_elevated(&target.selected, true),
        CMD_UNBLOCK_FILE => unblock_selected_files(target),
        id if is_go_to_cmd(id) => execute_go_to_command(id, Some(target)),
        _ => {}
    }
}


pub(crate) fn with_com_sta<T>(f: impl FnOnce() -> T) -> T {
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let out = f();
    if init.is_ok() {
        unsafe { CoUninitialize() };
    }
    out
}

pub(super) fn shell_open(path: &Path, args: Option<&str>) {
    shell_open_str(&path.to_string_lossy(), args);
}

pub(super) fn shell_exec_verb(path: &Path, verb: PCWSTR) {
    let file_w = wide_null(&path.to_string_lossy());
    with_com_sta(|| unsafe {
        let _ = ShellExecuteW(
            None,
            verb,
            PCWSTR(file_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    });
}

pub(crate) fn shell_open_str(target: &str, args: Option<&str>) {
    let file_w = wide_null(target);
    let args_w = args.map(wide_null);
    let args_ptr = args_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    with_com_sta(|| unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file_w.as_ptr()),
            args_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    });
}

pub(crate) fn open_terminal_in(dir: &Path) {
    // Direct CreateProcessW avoids ShellExecuteW's file-association/COM overhead.
    if std::process::Command::new("wt.exe")
        .arg("-d")
        .arg(dir)
        .spawn()
        .is_err()
    {
        let _ = std::process::Command::new("powershell.exe")
            .current_dir(dir)
            .spawn();
    }
}


pub(crate) fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

