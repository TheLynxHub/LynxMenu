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
const MAX_RELATIVE_ANCESTORS: usize = 10;
const RELATIVE_PREVIEW_MAX_CHARS: usize = 34;

/// Any selected command ID `>= CMD_SHELL_EXT_BASE` maps to a live Windows `IContextMenu` item
/// (`win32_id = id - CMD_SHELL_EXT_BASE`) held by the isolated `--shell-host` process.
pub const CMD_SHELL_EXT_BASE: u32 = 0x10000;

/// Submenu label used in unit tests.
#[cfg(test)]
pub const APP_EXTENSIONS_LABEL: &str = "App extensions";

// Standard Windows ShellView (`SHELLDLL_DefView`) WM_COMMAND IDs (shlobj/shell32).
const FCIDM_SHVIEW_DELETE: usize = 0x7011;
const FCIDM_SHVIEW_RENAME: usize = 0x7012;
const FCIDM_SHVIEW_PROPERTIES: usize = 0x7013;
const FCIDM_SHVIEW_CUT: usize = 0x7018;
const FCIDM_SHVIEW_COPY: usize = 0x7019;
const FCIDM_SHVIEW_PASTE: usize = 0x701A;
const FCIDM_SHVIEW_UNDO: usize = 0x701B;
const FCIDM_SHVIEW_REFRESH: usize = 0x7103;
const CMD_WIN_CUSTOMIZE_FOLDER: usize = 28722;

// Standard Windows Shell property keys (FMTID_Storage = {B725F130-47EF-101A-A5F1-02608C9EEBAC}).
const FMTID_STORAGE: GUID = GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac);
const PKEY_ITEM_TYPE_TEXT: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 4,
};
const PKEY_ITEM_NAME_DISPLAY: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 10,
};
const PKEY_SIZE: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 12,
};
const PKEY_DATE_MODIFIED: PROPERTYKEY = PROPERTYKEY {
    fmtid: FMTID_STORAGE,
    pid: 14,
};

const CF_DIB_FMT: u32 = 8;
const CF_UNICODETEXT_FMT: u32 = 13;
const MAX_COPY_TEXT_BYTES: u64 = 16 * 1024 * 1024;
const MAX_COPY_IMAGE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_COPY_IMAGE_PIXELS: u64 = 64_000_000;
const MAX_EXT_DEPTH: usize = 3;
const MAX_EXT_ITEMS: usize = 250;

enum TerminalIconCache {
    Uninit,
    Cached(Option<MenuIcon>),
}

static FALLBACK_MSG_ID: AtomicU32 = AtomicU32::new(0);
static TERMINAL_ICON_CACHE: Mutex<TerminalIconCache> = Mutex::new(TerminalIconCache::Uninit);
static TERMINAL_ICON_SAVED: AtomicBool = AtomicBool::new(false);
static EXTRA_VIEW_TOGGLES: AtomicU8 = AtomicU8::new(0);
static EXTRA_COPY_PATH_SUBMENU: AtomicBool = AtomicBool::new(false);
static EXTRA_COPY_PATH_DEFAULT: AtomicU8 = AtomicU8::new(0);
static EXTRA_COPY_PATH_DEV_FORMATS: AtomicBool = AtomicBool::new(false);
static EXTRA_COPY_RELATIVE_PATH: AtomicBool = AtomicBool::new(false);
static EXTRA_COPY_FILE_HASH: AtomicBool = AtomicBool::new(false);
static EXTRA_COPY_FILE_CONTENTS: AtomicBool = AtomicBool::new(false);
static EXTRA_FOLDER_SIZE: AtomicU8 = AtomicU8::new(0);
static FOLDER_SIZE_GEN: AtomicU64 = AtomicU64::new(0);
static ACTIVE_FOLDER_SIZE_TARGET: Mutex<Option<(u64, Vec<PathBuf>)>> = Mutex::new(None);
static LAST_FOLDER_SIZE_STATS: Mutex<Option<(u64, FolderSizeStats)>> = Mutex::new(None);
static HASH_JOB_GEN: AtomicU64 = AtomicU64::new(0);
const SLOW_HASH_NOTIFY_DELAY: std::time::Duration = std::time::Duration::from_millis(350);
const HASH_PROGRESS_THROTTLE: std::time::Duration = std::time::Duration::from_millis(45);

/// Cancels any currently running background file-hash job.
pub fn cancel_active_hash() {
    HASH_JOB_GEN.fetch_add(1, Ordering::AcqRel);
}
static EXTRA_QUICK_SELECT: AtomicU8 = AtomicU8::new(0);
static EXTRA_FILE_ATTRS: AtomicU8 = AtomicU8::new(0);
static EXTRA_QUICK_UTILS: AtomicU8 = AtomicU8::new(0);

pub fn is_go_to_cmd(id: u32) -> bool {
    crate::shell_go_to::is_go_to_cmd(id)
}

pub fn build_go_to_submenu(for_taskbar: bool) -> Option<MenuEntry> {
    crate::shell_go_to::build_submenu(for_taskbar, false, false, None)
}

pub(crate) fn navigate_explorer_tab(target_defview: isize, dest: &str) -> bool {
    if target_defview == 0 {
        return false;
    }
    let target_hwnd = HWND(target_defview as *mut _);
    let dest = dest.to_string();
    with_com_sta(|| {
        let Some(sw) = create_shell_windows() else {
            return false;
        };
        let Ok(count) = (unsafe { sw.Count() }) else {
            return false;
        };
        for i in 0..count {
            let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
                continue;
            };
            let Ok(sp) = disp.cast::<IServiceProvider>() else {
                continue;
            };
            let Ok(browser) =
                (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) })
            else {
                continue;
            };
            let Ok(shell_view) = (unsafe { browser.QueryActiveShellView() }) else {
                continue;
            };
            if let Ok(view_hwnd) = unsafe { shell_view.GetWindow() }
                && view_hwnd == target_hwnd
                && let Ok(wb) = disp.cast::<IWebBrowser2>()
            {
                let url = VARIANT::from(BSTR::from(dest.as_str()));
                let empty = VARIANT::default();
                let res = unsafe {
                    wb.Navigate2(
                        &raw const url,
                        Some(&raw const empty),
                        Some(&raw const empty),
                        Some(&raw const empty),
                        Some(&raw const empty),
                    )
                };
                return res.is_ok();
            }
        }
        false
    })
}

pub fn execute_go_to_command(id: u32, target: Option<&ExplorerTarget>) {
    crate::shell_go_to::execute_command(id, target);
}

const UTIL_ENABLED: u8 = 1 << 0;
const UTIL_CHANGE_EXT: u8 = 1 << 1;
const UTIL_NEW_TEMPLATES: u8 = 1 << 2;
const UTIL_FOLDER_OPTIONS: u8 = 1 << 3;
const UTIL_TAKE_OWNERSHIP: u8 = 1 << 4;
const UTIL_REG_DLL: u8 = 1 << 5;
const UTIL_UNBLOCK_FILE: u8 = 1 << 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct QuickUtilOptions {
    enabled: bool,
    change_ext: bool,
    new_templates: bool,
    folder_options: bool,
    take_ownership: bool,
    reg_dll: bool,
    unblock_file: bool,
}

impl QuickUtilOptions {
    fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & UTIL_ENABLED) != 0,
            change_ext: (bits & UTIL_CHANGE_EXT) != 0,
            new_templates: (bits & UTIL_NEW_TEMPLATES) != 0,
            folder_options: (bits & UTIL_FOLDER_OPTIONS) != 0,
            take_ownership: (bits & UTIL_TAKE_OWNERSHIP) != 0,
            reg_dll: (bits & UTIL_REG_DLL) != 0,
            unblock_file: (bits & UTIL_UNBLOCK_FILE) != 0,
        }
    }
}

pub fn set_extra_quick_utils(
    enabled: bool,
    change_ext: bool,
    new_templates: bool,
    folder_options: bool,
    take_ownership: bool,
    reg_dll: bool,
    unblock_file: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= UTIL_ENABLED;
    }
    if change_ext {
        bits |= UTIL_CHANGE_EXT;
    }
    if new_templates {
        bits |= UTIL_NEW_TEMPLATES;
    }
    if folder_options {
        bits |= UTIL_FOLDER_OPTIONS;
    }
    if take_ownership {
        bits |= UTIL_TAKE_OWNERSHIP;
    }
    if reg_dll {
        bits |= UTIL_REG_DLL;
    }
    if unblock_file {
        bits |= UTIL_UNBLOCK_FILE;
    }
    EXTRA_QUICK_UTILS.store(bits, Ordering::Release);
}

const FILE_ATTRS_ENABLED: u8 = 1 << 0;
const FILE_ATTRS_DATES: u8 = 1 << 1;
const FILE_ATTRS_TOUCH: u8 = 1 << 2;
const FILE_ATTRS_SIZE: u8 = 1 << 3;
const MAX_ATTR_INSPECT: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FileAttrOptions {
    enabled: bool,
    dates: bool,
    touch: bool,
    size: bool,
}

impl FileAttrOptions {
    fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & FILE_ATTRS_ENABLED) != 0,
            dates: (bits & FILE_ATTRS_DATES) != 0,
            touch: (bits & FILE_ATTRS_TOUCH) != 0,
            size: (bits & FILE_ATTRS_SIZE) != 0,
        }
    }
}

pub fn set_extra_file_attrs(enabled: bool, dates: bool, touch: bool, size: bool) {
    let mut bits = 0u8;
    if enabled {
        bits |= FILE_ATTRS_ENABLED;
    }
    if dates {
        bits |= FILE_ATTRS_DATES;
    }
    if touch {
        bits |= FILE_ATTRS_TOUCH;
    }
    if size {
        bits |= FILE_ATTRS_SIZE;
    }
    EXTRA_FILE_ATTRS.store(bits, Ordering::Release);
}

const QUICK_SELECT_ENABLED: u8 = 1 << 0;
const QUICK_SELECT_INLINE: u8 = 1 << 1;
const QUICK_SELECT_SAME_TYPE: u8 = 1 << 2;
const QUICK_SELECT_DESKTOP: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct QuickSelectOptions {
    enabled: bool,
    inline: bool,
    same_type: bool,
    desktop: bool,
}

impl QuickSelectOptions {
    fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & QUICK_SELECT_ENABLED) != 0,
            inline: (bits & QUICK_SELECT_INLINE) != 0,
            same_type: (bits & QUICK_SELECT_SAME_TYPE) != 0,
            desktop: (bits & QUICK_SELECT_DESKTOP) != 0,
        }
    }
}

pub fn set_extra_quick_select(
    enabled: bool,
    style: crate::config::SelectMenuStyle,
    same_type: bool,
    desktop: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= QUICK_SELECT_ENABLED;
    }
    if style == crate::config::SelectMenuStyle::Inline {
        bits |= QUICK_SELECT_INLINE;
    }
    if same_type {
        bits |= QUICK_SELECT_SAME_TYPE;
    }
    if desktop {
        bits |= QUICK_SELECT_DESKTOP;
    }
    EXTRA_QUICK_SELECT.store(bits, Ordering::Release);
}

const VIEW_TOGGLE_ENABLED: u8 = 1 << 0;
const VIEW_TOGGLE_SYSTEM_FILES: u8 = 1 << 1;
const VIEW_TOGGLE_DESKTOP: u8 = 1 << 2;
const VIEW_TOGGLE_CHECKBOXES: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ViewToggleOptions {
    enabled: bool,
    system_files: bool,
    desktop: bool,
    checkboxes: bool,
}

impl ViewToggleOptions {
    fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & VIEW_TOGGLE_ENABLED) != 0,
            system_files: (bits & VIEW_TOGGLE_SYSTEM_FILES) != 0,
            desktop: (bits & VIEW_TOGGLE_DESKTOP) != 0,
            checkboxes: (bits & VIEW_TOGGLE_CHECKBOXES) != 0,
        }
    }
}

pub fn set_extra_view_toggles(
    enabled: bool,
    system_files: bool,
    desktop: bool,
    checkboxes: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= VIEW_TOGGLE_ENABLED;
    }
    if system_files {
        bits |= VIEW_TOGGLE_SYSTEM_FILES;
    }
    if desktop {
        bits |= VIEW_TOGGLE_DESKTOP;
    }
    if checkboxes {
        bits |= VIEW_TOGGLE_CHECKBOXES;
    }
    EXTRA_VIEW_TOGGLES.store(bits, Ordering::Release);
}

pub fn set_extra_copy_path(
    enabled: bool,
    default_format: crate::config::CopyPathFormat,
    dev_formats: bool,
) {
    let fmt = match default_format {
        crate::config::CopyPathFormat::Quoted => 0,
        crate::config::CopyPathFormat::Unquoted => 1,
        crate::config::CopyPathFormat::ForwardSlashes => 2,
    };
    EXTRA_COPY_PATH_SUBMENU.store(enabled, Ordering::Release);
    EXTRA_COPY_PATH_DEFAULT.store(fmt, Ordering::Release);
    EXTRA_COPY_PATH_DEV_FORMATS.store(dev_formats, Ordering::Release);
}

pub fn is_copy_path_submenu_enabled() -> bool {
    EXTRA_COPY_PATH_SUBMENU.load(Ordering::Acquire)
}

pub fn is_copy_path_submenu_label(label: &str) -> bool {
    crate::config::normalize_item_key(label) == "copy as path"
}

pub fn set_extra_copy_relative_path(enabled: bool) {
    EXTRA_COPY_RELATIVE_PATH.store(enabled, Ordering::Release);
}

pub fn set_extra_copy_file_hash(enabled: bool) {
    EXTRA_COPY_FILE_HASH.store(enabled, Ordering::Release);
}

pub fn set_extra_copy_file_contents(enabled: bool) {
    EXTRA_COPY_FILE_CONTENTS.store(enabled, Ordering::Release);
}

const FOLDER_SIZE_ENABLED: u8 = 1 << 0;
const FOLDER_SIZE_INLINE: u8 = 1 << 1;
const FOLDER_SIZE_SHOW_SIZE: u8 = 1 << 2;
const FOLDER_SIZE_SHOW_FILES: u8 = 1 << 3;
const FOLDER_SIZE_SHOW_FOLDERS: u8 = 1 << 4;
const FOLDER_SIZE_SHOW_ITEMS: u8 = 1 << 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FolderSizeOptions {
    enabled: bool,
    inline: bool,
    show_size: bool,
    show_files: bool,
    show_folders: bool,
    show_items: bool,
}

impl FolderSizeOptions {
    fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & FOLDER_SIZE_ENABLED) != 0,
            inline: (bits & FOLDER_SIZE_INLINE) != 0,
            show_size: (bits & FOLDER_SIZE_SHOW_SIZE) != 0,
            show_files: (bits & FOLDER_SIZE_SHOW_FILES) != 0,
            show_folders: (bits & FOLDER_SIZE_SHOW_FOLDERS) != 0,
            show_items: (bits & FOLDER_SIZE_SHOW_ITEMS) != 0,
        }
    }

    fn has_any_field(self) -> bool {
        self.show_size || self.show_files || self.show_folders || self.show_items
    }
}

pub fn set_extra_folder_size(
    enabled: bool,
    style: crate::config::SelectMenuStyle,
    show_size: bool,
    show_files: bool,
    show_folders: bool,
    show_items: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= FOLDER_SIZE_ENABLED;
    }
    if style == crate::config::SelectMenuStyle::Inline {
        bits |= FOLDER_SIZE_INLINE;
    }
    if show_size {
        bits |= FOLDER_SIZE_SHOW_SIZE;
    }
    if show_files {
        bits |= FOLDER_SIZE_SHOW_FILES;
    }
    if show_folders {
        bits |= FOLDER_SIZE_SHOW_FOLDERS;
    }
    if show_items {
        bits |= FOLDER_SIZE_SHOW_ITEMS;
    }
    EXTRA_FOLDER_SIZE.store(bits, Ordering::Release);
    if !enabled {
        FOLDER_SIZE_GEN.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut g) = ACTIVE_FOLDER_SIZE_TARGET.lock() {
            *g = None;
        }
        if let Ok(mut g) = LAST_FOLDER_SIZE_STATS.lock() {
            *g = None;
        }
    }
}

pub fn is_folder_size_inline_enabled() -> bool {
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    opts.enabled && opts.inline && opts.has_any_field()
}

pub fn has_folder_size_session(seq: u64) -> bool {
    ACTIVE_FOLDER_SIZE_TARGET
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|(s, _)| *s == seq))
        .unwrap_or(false)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct FolderSizeStats {
    total_bytes: u64,
    files: u64,
    folders: u64,
    truncated: bool,
    had_errors: bool,
}

const FOLDER_SIZE_MAX_ENTRIES: u64 = 500_000;
const FOLDER_SIZE_MAX_DURATION: std::time::Duration = std::time::Duration::from_secs(3);

/// Resets any in-flight folder-size scan and records the active menu target for lazy/inline calculation.
pub fn begin_folder_size_session(seq: u64, target: &ExplorerTarget) {
    FOLDER_SIZE_GEN.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut g) = LAST_FOLDER_SIZE_STATS.lock() {
        *g = None;
    }
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    let paths = if !opts.enabled || !opts.has_any_field() {
        None
    } else if target.selected.is_empty() {
        (!target.is_desktop && target.folder.parent().is_some())
            .then(|| vec![target.folder.clone()])
    } else if selection_has_scannable_folder(&target.selected) {
        Some(target.selected.clone())
    } else {
        None
    };
    if let Ok(mut g) = ACTIVE_FOLDER_SIZE_TARGET.lock() {
        *g = paths.map(|p| (seq, p));
    }
}

/// Cancels any active folder-size scan belonging to `seq` when its menu closes.
pub fn cancel_folder_size_scan(seq: u64) {
    if has_folder_size_session(seq) {
        FOLDER_SIZE_GEN.fetch_add(1, Ordering::AcqRel);
    }
}

/// Returns the normalized label of a placeholder-only Folder size submenu in `entries`, if present.
pub(crate) fn folder_size_lazy_label_in(entries: &[MenuEntry]) -> Option<String> {
    let norm_target = normalize_label(crate::i18n::active_language().strings().menu_folder_size);
    for entry in entries {
        if let MenuEntry::Submenu {
            label, children, ..
        } = entry
            && normalize_label(label) == norm_target
            && matches!(
                children.as_slice(),
                [MenuEntry::Item {
                    id: 0,
                    disabled: true,
                    ..
                }]
            )
        {
            return Some(norm_target);
        }
    }
    None
}

pub fn is_folder_size_submenu_label(norm_label: &str) -> bool {
    norm_label == normalize_label(crate::i18n::active_language().strings().menu_folder_size)
}

fn selection_has_scannable_folder(selected: &[PathBuf]) -> bool {
    selected
        .iter()
        .take(MAX_ATTR_INSPECT)
        .any(|p| p.parent().is_some() && p.is_dir())
}

fn build_folder_size_placeholder_rows(opts: FolderSizeOptions) -> Vec<MenuEntry> {
    let s = crate::i18n::active_language().strings();
    let mut rows = Vec::new();
    if opts.show_size {
        rows.push(item(CMD_FOLDER_SIZE_BYTES, s.menu_attr_size, Some(s.menu_loading), true, "file-text"));
    }
    if opts.show_files {
        rows.push(item(CMD_FOLDER_SIZE_FILES, s.menu_folder_files, Some(s.menu_loading), true, "file"));
    }
    if opts.show_folders {
        rows.push(item(CMD_FOLDER_SIZE_FOLDERS, s.menu_folder_folders, Some(s.menu_loading), true, "folder"));
    }
    if opts.show_items {
        rows.push(item(CMD_FOLDER_SIZE_ITEMS, s.menu_folder_items, Some(s.menu_loading), true, "folder-open"));
    }
    rows
}

fn append_folder_size_entries(entries: &mut Vec<MenuEntry>, selected: Option<&[PathBuf]>) {
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    if !opts.enabled || !opts.has_any_field() {
        return;
    }
    if let Some(sel) = selected
        && !selection_has_scannable_folder(sel)
    {
        return;
    }
    if opts.inline {
        entries.extend(build_folder_size_placeholder_rows(opts));
    } else {
        let s = crate::i18n::active_language().strings();
        entries.push(MenuEntry::Submenu {
            label: s.menu_folder_size.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("folder-open".into())),
            mnemonic: None,
            children: vec![loading_placeholder()],
        });
    }
}

/// Runs the lazy/inline folder-size scan for `seq` off the UI thread; returns `None` if canceled or stale.
pub fn compute_folder_size_entries(seq: u64) -> Option<Vec<MenuEntry>> {
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    if !opts.enabled || !opts.has_any_field() {
        return None;
    }
    let paths = {
        let g = ACTIVE_FOLDER_SIZE_TARGET.lock().ok()?;
        let (active_seq, paths) = g.as_ref()?;
        if *active_seq != seq {
            return None;
        }
        paths.clone()
    };
    let my_gen = FOLDER_SIZE_GEN.load(Ordering::Acquire);
    let stats = scan_paths_for_size(
        &paths,
        FOLDER_SIZE_MAX_ENTRIES,
        FOLDER_SIZE_MAX_DURATION,
        || FOLDER_SIZE_GEN.load(Ordering::Acquire) != my_gen,
    )?;
    if FOLDER_SIZE_GEN.load(Ordering::Acquire) != my_gen {
        return None;
    }
    if let Ok(mut g) = LAST_FOLDER_SIZE_STATS.lock() {
        *g = Some((seq, stats));
    }
    Some(build_folder_size_entries_from_stats(stats, opts))
}

fn build_folder_size_entries_from_stats(
    stats: FolderSizeStats,
    opts: FolderSizeOptions,
) -> Vec<MenuEntry> {
    let s = crate::i18n::active_language().strings();
    let suffix = if stats.truncated { "+" } else { "" };
    let mut entries = Vec::new();
    if opts.show_size {
        let size_text = format!("{}{suffix}", format_file_size(stats.total_bytes));
        entries.push(item(
            CMD_FOLDER_SIZE_BYTES,
            s.menu_attr_size,
            Some(&size_text),
            false,
            "file-text",
        ));
    }
    if opts.show_files {
        let files_text = format!("{}{suffix}", format_bytes_with_commas(stats.files));
        entries.push(item(
            CMD_FOLDER_SIZE_FILES,
            s.menu_folder_files,
            Some(&files_text),
            false,
            "file",
        ));
    }
    if opts.show_folders {
        let folders_text = format!("{}{suffix}", format_bytes_with_commas(stats.folders));
        entries.push(item(
            CMD_FOLDER_SIZE_FOLDERS,
            s.menu_folder_folders,
            Some(&folders_text),
            false,
            "folder",
        ));
    }
    if opts.show_items {
        let items_text = format!(
            "{}{suffix}",
            format_bytes_with_commas(stats.files.saturating_add(stats.folders))
        );
        entries.push(item(
            CMD_FOLDER_SIZE_ITEMS,
            s.menu_folder_items,
            Some(&items_text),
            false,
            "folder-open",
        ));
    }
    if !opts.inline && (stats.truncated || stats.had_errors) {
        entries.push(MenuEntry::Separator);
        entries.push(MenuEntry::Item {
            id: 0,
            label: s.menu_folder_size_partial.into(),
            shortcut: None,
            disabled: true,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        });
    }
    entries
}

fn copy_folder_size_field(seq: u64, cmd: u32) {
    let stats = LAST_FOLDER_SIZE_STATS
        .lock()
        .ok()
        .and_then(|g| g.filter(|(s, _)| *s == seq).map(|(_, st)| st));
    let Some(stats) = stats else {
        return;
    };
    let text = match cmd {
        CMD_FOLDER_SIZE_BYTES => format_size_clipboard(stats.total_bytes),
        CMD_FOLDER_SIZE_FILES => format_bytes_with_commas(stats.files),
        CMD_FOLDER_SIZE_FOLDERS => format_bytes_with_commas(stats.folders),
        CMD_FOLDER_SIZE_ITEMS => {
            format_bytes_with_commas(stats.files.saturating_add(stats.folders))
        }
        _ => return,
    };
    set_clipboard_text(&text);
}

struct FindHandleGuard(HANDLE);
impl Drop for FindHandleGuard {
    fn drop(&mut self) {
        let _ = unsafe { FindClose(self.0) };
    }
}

fn win32_find_pattern(dir: &Path) -> Vec<u16> {
    let raw = dir.to_string_lossy();
    let trimmed = raw.trim_end_matches(['\\', '/']);
    let mut wide_str = if trimmed.len() >= 240
        && !trimmed.starts_with(r"\\?\")
        && trimmed.as_bytes().get(1) == Some(&b':')
    {
        format!(r"\\?\{trimmed}\*")
    } else {
        format!(r"{trimmed}\*")
    };
    wide_str.push('\0');
    wide_str.encode_utf16().collect()
}

fn is_dot_or_dotdot(name_utf16: &[u16]) -> bool {
    name_utf16 == [b'.' as u16] || name_utf16 == [b'.' as u16, b'.' as u16]
}

fn scan_paths_for_size(
    paths: &[PathBuf],
    max_entries: u64,
    max_duration: std::time::Duration,
    is_canceled: impl Fn() -> bool,
) -> Option<FolderSizeStats> {
    let started = std::time::Instant::now();
    let mut stats = FolderSizeStats::default();
    let mut seen: u64 = 0;
    let mut stack: Vec<PathBuf> = Vec::with_capacity(64);
    let multi = paths.len() > 1;

    for path in paths {
        if is_canceled() {
            return None;
        }
        let Some(data) = read_file_attr_data(path) else {
            stats.had_errors = true;
            continue;
        };
        if (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) != 0 {
            if multi {
                stats.folders = stats.folders.saturating_add(1);
            }
            if (data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0) == 0 {
                stack.push(path.clone());
            }
        } else {
            stats.files = stats.files.saturating_add(1);
            let bytes = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
            stats.total_bytes = stats.total_bytes.saturating_add(bytes);
        }
    }

    let mut find_data = WIN32_FIND_DATAW::default();
    while let Some(dir) = stack.pop() {
        if is_canceled() {
            return None;
        }
        if started.elapsed() >= max_duration {
            stats.truncated = true;
            break;
        }
        let pattern = win32_find_pattern(&dir);
        let handle = unsafe {
            FindFirstFileExW(
                PCWSTR(pattern.as_ptr()),
                FindExInfoBasic,
                (&raw mut find_data).cast(),
                FindExSearchNameMatch,
                None,
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };
        let Ok(handle) = handle else {
            stats.had_errors = true;
            continue;
        };
        let _guard = FindHandleGuard(handle);
        loop {
            let name_len = find_data
                .cFileName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(find_data.cFileName.len());
            let name = &find_data.cFileName[..name_len];
            if !is_dot_or_dotdot(name) {
                seen = seen.saturating_add(1);
                if (seen & 0xFF) == 0 {
                    if is_canceled() {
                        return None;
                    }
                    if started.elapsed() >= max_duration {
                        stats.truncated = true;
                        break;
                    }
                }
                if seen > max_entries {
                    stats.truncated = true;
                    break;
                }
                let attrs = find_data.dwFileAttributes;
                if (attrs & FILE_ATTRIBUTE_DIRECTORY.0) != 0 {
                    stats.folders = stats.folders.saturating_add(1);
                    if (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) == 0 {
                        let child_name = String::from_utf16_lossy(name);
                        stack.push(dir.join(child_name));
                    }
                } else {
                    stats.files = stats.files.saturating_add(1);
                    let bytes =
                        ((find_data.nFileSizeHigh as u64) << 32) | (find_data.nFileSizeLow as u64);
                    stats.total_bytes = stats.total_bytes.saturating_add(bytes);
                }
            }
            if unsafe { FindNextFileW(handle, &raw mut find_data) }.is_err() {
                break;
            }
        }
        if stats.truncated {
            break;
        }
    }

    Some(stats)
}

pub fn is_copy_relative_cmd(id: u32) -> bool {
    (CMD_COPY_RELATIVE_BASE..=CMD_COPY_RELATIVE_END).contains(&id)
        || id == CMD_COPY_RELATIVE_PICK
        || id == CMD_COPY_RELATIVE_HEADER
}

/// Horizontal step (in logical px) used to indent both icon and label for each folder level.
pub fn copy_relative_indent_px(id: u32) -> f32 {
    if (CMD_COPY_RELATIVE_BASE..=CMD_COPY_RELATIVE_END).contains(&id) {
        ((id - CMD_COPY_RELATIVE_BASE).min(6) as f32) * 12.0
    } else {
        0.0
    }
}

fn active_copy_path_default() -> crate::config::CopyPathFormat {
    match EXTRA_COPY_PATH_DEFAULT.load(Ordering::Acquire) {
        1 => crate::config::CopyPathFormat::Unquoted,
        2 => crate::config::CopyPathFormat::ForwardSlashes,
        _ => crate::config::CopyPathFormat::Quoted,
    }
}

fn should_show_instant_open_with(path: &Path) -> bool {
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

fn should_show_instant_exe_verbs(path: &Path) -> bool {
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

enum ResolveJob {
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
    resolve_tx: mpsc::Sender<ResolveJob>,
    host: crate::shell_host::ShellHostClient,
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

    fn apply_view_cmd(&self, target: ExplorerTarget, cmd: u32) {
        let _ = self.resolve_tx.send(ResolveJob::ApplyView { target, cmd });
    }

    fn select_and_rename(&self, target: ExplorerTarget, path: PathBuf) {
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

fn fallback_msg_id() -> u32 {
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

fn radio_item(id: u32, raw_label: &str, checked: bool) -> MenuEntry {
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

fn view_item(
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

fn with_mnemonic(mut entry: MenuEntry, ch: char) -> MenuEntry {
    match &mut entry {
        MenuEntry::Item { mnemonic, .. } | MenuEntry::Submenu { mnemonic, .. } => {
            *mnemonic = Some(ch);
        }
        MenuEntry::Separator => {}
    }
    entry
}

fn top_action(id: u32, label: &str, disabled: bool, icon_name: &str) -> TopAction {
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

fn terminal_icon_cache_path() -> PathBuf {
    crate::config::config_path().with_file_name("terminal_icon.ico")
}

/// Current on-disk size of `terminal_icon.ico` in bytes (`0` if missing).
pub(crate) fn terminal_icon_cache_bytes() -> u64 {
    std::fs::metadata(terminal_icon_cache_path())
        .map(|m| m.len())
        .unwrap_or(0)
}

/// Clears the cached Windows Terminal icon from memory and deletes `terminal_icon.ico`.
pub(crate) fn clear_terminal_icon_cache() -> Result<(), String> {
    TERMINAL_ICON_SAVED.store(false, Ordering::Release);
    if let Ok(mut guard) = TERMINAL_ICON_CACHE.lock() {
        *guard = TerminalIconCache::Uninit;
    }
    let path = terminal_icon_cache_path();
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed to remove {}: {err}", path.display())),
    }
}

pub(crate) fn terminal_icon(override_ico: Option<MenuIcon>) -> Option<MenuIcon> {
    if let Some(ico) = override_ico {
        // Persist the real IContextMenu bitmap icon in memory and on disk so subsequent
        // right-clicks (even right after app launch) show it at t = 0 ms.
        if let MenuIcon::Ico(ref bytes) = ico {
            if let Ok(mut guard) = TERMINAL_ICON_CACHE.lock() {
                *guard = TerminalIconCache::Cached(Some(ico.clone()));
            }
            if !TERMINAL_ICON_SAVED.swap(true, Ordering::AcqRel) {
                let path = terminal_icon_cache_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, bytes);
            }
        }
        return Some(ico);
    }
    let cached = TERMINAL_ICON_CACHE
        .lock()
        .ok()
        .and_then(|mut guard| {
            if matches!(*guard, TerminalIconCache::Uninit) {
                let on_disk = std::fs::read(terminal_icon_cache_path())
                    .ok()
                    .filter(|b| !b.is_empty())
                    .map(MenuIcon::Ico);
                *guard = TerminalIconCache::Cached(on_disk);
            }
            match &*guard {
                TerminalIconCache::Cached(icon) => icon.clone(),
                TerminalIconCache::Uninit => None,
            }
        });
    cached.or_else(|| Some(MenuIcon::Named("square-terminal".into())))
}

fn build_view_submenu(target: &ExplorerTarget, s: &'static crate::i18n::Strings) -> MenuEntry {
    build_view_submenu_inner(
        target,
        ViewToggleOptions::from_bits(EXTRA_VIEW_TOGGLES.load(Ordering::Acquire)),
        s,
    )
}

fn append_view_toggles(
    items: &mut Vec<MenuEntry>,
    is_desktop: bool,
    opts: ViewToggleOptions,
    s: &'static crate::i18n::Strings,
) {
    if !opts.enabled || (is_desktop && !opts.desktop) {
        return;
    }
    let show_checkboxes = opts.checkboxes && !is_desktop;
    let state = read_explorer_view_toggles(opts.system_files, show_checkboxes);
    items.push(MenuEntry::Separator);
    items.push(view_item(
        CMD_VIEW_HIDDEN_FILES,
        s.menu_hidden_items,
        None,
        state.show_hidden,
        false,
        "sliders-horizontal",
    ));
    items.push(view_item(
        CMD_VIEW_FILE_EXTENSIONS,
        s.menu_file_extensions,
        None,
        state.show_extensions,
        false,
        "file-text",
    ));
    if opts.system_files {
        items.push(view_item(
            CMD_VIEW_SYSTEM_FILES,
            s.menu_system_files,
            None,
            state.show_system_files,
            false,
            "important",
        ));
    }
    if show_checkboxes {
        items.push(view_item(
            CMD_VIEW_CHECKBOXES,
            s.menu_item_checkboxes,
            None,
            state.item_checkboxes,
            false,
            "square",
        ));
    }
}

fn build_view_submenu_inner(
    target: &ExplorerTarget,
    opts: ViewToggleOptions,
    s: &'static crate::i18n::Strings,
) -> MenuEntry {
    let (mode, icon_sz) = target.view.view_mode.unwrap_or((FVM_ICON.0, 48));
    let flags = target.view.folder_flags;

    let mut children = if target.is_desktop {
        let is_large = mode == FVM_ICON.0 && icon_sz >= 72;
        let is_small = mode == FVM_SMALLICON.0 || (mode == FVM_ICON.0 && icon_sz <= 36);
        let is_medium = !is_large && !is_small;
        vec![
            view_item(
                CMD_VIEW_LARGE,
                s.menu_view_large,
                Some("Ctrl+Shift+2"),
                is_large,
                true,
                "tv-minimal",
            ),
            view_item(
                CMD_VIEW_MEDIUM,
                s.menu_view_medium,
                Some("Ctrl+Shift+3"),
                is_medium,
                true,
                "square",
            ),
            view_item(
                CMD_VIEW_SMALL,
                s.menu_view_small,
                Some("Ctrl+Shift+4"),
                is_small,
                true,
                "layout-grid",
            ),
            MenuEntry::Separator,
            view_item(
                CMD_VIEW_AUTO_ARRANGE,
                s.menu_view_auto_arrange,
                None,
                (flags & FWF_AUTOARRANGE.0 as u32) != 0,
                false,
                "frame",
            ),
            view_item(
                CMD_VIEW_ALIGN_GRID,
                s.menu_view_align_grid,
                None,
                (flags & FWF_SNAPTOGRID.0 as u32) != 0,
                false,
                "crop",
            ),
            MenuEntry::Separator,
            view_item(
                CMD_VIEW_SHOW_DESKTOP_ICONS,
                s.menu_view_show_desktop_icons,
                None,
                (flags & FWF_NOICONS.0 as u32) == 0,
                false,
                "monitor-dot",
            ),
        ]
    } else {
        vec![
            view_item(
                CMD_VIEW_EXTRA_LARGE,
                s.menu_view_extra_large,
                Some("Ctrl+Shift+1"),
                mode == FVM_ICON.0 && icon_sz >= 160,
                true,
                "monitor",
            ),
            view_item(
                CMD_VIEW_LARGE,
                s.menu_view_large,
                Some("Ctrl+Shift+2"),
                mode == FVM_ICON.0 && (72..160).contains(&icon_sz),
                true,
                "tv-minimal",
            ),
            view_item(
                CMD_VIEW_MEDIUM,
                s.menu_view_medium,
                Some("Ctrl+Shift+3"),
                mode == FVM_ICON.0 && icon_sz < 72,
                true,
                "square",
            ),
            view_item(
                CMD_VIEW_SMALL,
                s.menu_view_small,
                Some("Ctrl+Shift+4"),
                mode == FVM_SMALLICON.0,
                true,
                "layout-grid",
            ),
            view_item(
                CMD_VIEW_LIST,
                s.menu_view_list,
                Some("Ctrl+Shift+5"),
                mode == FVM_LIST.0,
                true,
                "list",
            ),
            view_item(
                CMD_VIEW_DETAILS,
                s.menu_view_details,
                Some("Ctrl+Shift+6"),
                mode == FVM_DETAILS.0,
                true,
                "table-properties",
            ),
            view_item(
                CMD_VIEW_TILES,
                s.menu_view_tiles,
                Some("Ctrl+Shift+7"),
                mode == FVM_TILE.0,
                true,
                "layout-dashboard",
            ),
            view_item(
                CMD_VIEW_CONTENT,
                s.menu_view_content,
                Some("Ctrl+Shift+8"),
                mode == FVM_CONTENT.0,
                true,
                "rows-3",
            ),
        ]
    };
    append_view_toggles(&mut children, target.is_desktop, opts, s);

    MenuEntry::Submenu {
        label: s.menu_view.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("layout-grid".into())),
        mnemonic: Some('v'),
        children,
    }
}

fn build_sort_submenu(target: &ExplorerTarget, s: &'static crate::i18n::Strings) -> MenuEntry {
    let (active_key, active_dir) = target
        .view
        .sort_col
        .unwrap_or((PKEY_ITEM_NAME_DISPLAY, SORT_ASCENDING.0));

    let mut children = if target.is_desktop {
        vec![
            radio_item(CMD_SORT_NAME, s.menu_sort_name, active_key == PKEY_ITEM_NAME_DISPLAY),
            radio_item(CMD_SORT_SIZE, s.menu_sort_size, active_key == PKEY_SIZE),
            radio_item(CMD_SORT_TYPE, s.menu_sort_item_type, active_key == PKEY_ITEM_TYPE_TEXT),
            radio_item(
                CMD_SORT_DATE,
                s.menu_sort_date_modified,
                active_key == PKEY_DATE_MODIFIED,
            ),
        ]
    } else {
        vec![
            radio_item(CMD_SORT_NAME, s.menu_sort_name, active_key == PKEY_ITEM_NAME_DISPLAY),
            radio_item(
                CMD_SORT_DATE,
                s.menu_sort_date_modified,
                active_key == PKEY_DATE_MODIFIED,
            ),
            radio_item(CMD_SORT_TYPE, s.menu_sort_type, active_key == PKEY_ITEM_TYPE_TEXT),
            radio_item(CMD_SORT_SIZE, s.menu_sort_size, active_key == PKEY_SIZE),
            MenuEntry::Separator,
            radio_item(CMD_SORT_ASC, s.menu_sort_ascending, active_dir >= 0),
            radio_item(CMD_SORT_DESC, s.menu_sort_descending, active_dir < 0),
        ]
    };

    if target.is_desktop && target.view.sort_col.is_none() {
        // On Desktop, icon positions can be manual (unsorted); avoid forcing a false checkmark.
        for entry in &mut children {
            if let MenuEntry::Item { checked, .. } = entry {
                *checked = false;
            }
        }
    }

    MenuEntry::Submenu {
        label: s.menu_sort_by.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("arrow-up-down".into())),
        mnemonic: Some('o'),
        children,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct HoistedSlots {
    pub(crate) new_children: Option<Vec<MenuEntry>>,
    pub(crate) undo_item: Option<(u32, String, Option<char>)>,
    pub(crate) next_wallpaper_id: Option<u32>,
    pub(crate) open_with: Option<MenuEntry>,
    #[serde(default)]
    pub(crate) run_as_admin: Option<MenuEntry>,
    pub(crate) send_to: Option<MenuEntry>,
    pub(crate) compress_to: Option<MenuEntry>,
    pub(crate) open_new_tab: Option<MenuEntry>,
    pub(crate) open_new_window: Option<MenuEntry>,
    pub(crate) pin_quick_access: Option<MenuEntry>,
    pub(crate) pin_start: Option<MenuEntry>,
    pub(crate) favorites: Option<MenuEntry>,
    pub(crate) share_id: Option<u32>,
    pub(crate) terminal_icon: Option<MenuIcon>,
    #[serde(default)]
    pub(crate) drive_actions: Vec<MenuEntry>,
    pub(crate) primary_app_verbs: Vec<MenuEntry>,
    pub(crate) app_extensions: Vec<MenuEntry>,
}

/// Builds the instant Windows 11-matched menu in < 0.1 ms before `IContextMenu` finishes.
pub fn build_instant_menu(target: &ExplorerTarget, can_paste: bool) -> InstantMenuData {
    let s = crate::i18n::active_language().strings();
    match crate::shell_menu_cache::lookup_preview(target) {
        Some(preview) if preview.exact_hit => {
            let mut data =
                build_menu_with_hoisted_mode(target, can_paste, Some(&preview.hoisted), true, &[], s);
            data.cached_labels = preview.cached_labels;
            data
        }
        Some(preview) => {
            let mut data = build_menu_with_hoisted_mode(
                target,
                can_paste,
                None,
                true,
                &preview.hoisted.primary_app_verbs,
                s,
            );
            data.cached_labels = preview.cached_labels;
            data
        }
        None => build_menu_with_hoisted_mode(target, can_paste, None, true, &[], s),
    }
}

pub(crate) fn build_menu_with_hoisted(
    target: &ExplorerTarget,
    can_paste: bool,
    hoisted: Option<&HoistedSlots>,
) -> InstantMenuData {
    build_menu_with_hoisted_mode(
        target,
        can_paste,
        hoisted,
        false,
        &[],
        crate::i18n::active_language().strings(),
    )
}

fn build_menu_with_hoisted_mode(
    target: &ExplorerTarget,
    can_paste: bool,
    hoisted: Option<&HoistedSlots>,
    is_cached_preview: bool,
    fallback_primary_verbs: &[MenuEntry],
    s: &'static crate::i18n::Strings,
) -> InstantMenuData {
    let app_ext_children = match hoisted {
        None => vec![loading_placeholder()],
        Some(h) => h.app_extensions.clone(),
    };
    let show_app_extensions = hoisted.is_none() || !app_ext_children.is_empty();
    let app_extensions = MenuEntry::Submenu {
        label: s.menu_app_extensions.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("blocks".into())),
        mnemonic: Some('x'),
        children: app_ext_children,
    };
    let show_more_options = item(
        CMD_SHOW_MORE_OPTIONS,
        s.menu_show_more_options,
        None,
        false,
        "square-arrow-out-up-right",
    );

    if target.selected.is_empty() {
        let mut top_actions = Vec::new();
        if can_paste {
            top_actions.push(top_action(CMD_PASTE, s.menu_paste, false, "clipboard-paste"));
        }

        // Prefer Explorer's native IContextMenu "New" submenu once hydrated so creating a folder
        // or file happens immediately with native placement and inline rename (plus PowerToys New+);
        // show the cached ShellNew list instantly at t = 0 ms so hovering "New" never blocks.
        let util_opts = QuickUtilOptions::from_bits(EXTRA_QUICK_UTILS.load(Ordering::Acquire));
        let mut new_children = match hoisted.and_then(|h| h.new_children.as_ref()) {
            Some(children)
                if !children.is_empty()
                    && !matches!(children.as_slice(), [MenuEntry::Item { id: 0, disabled: true, .. }]) =>
            {
                children.clone()
            }
            _ => {
                let direct_new = crate::shell_new::cached_or_refresh();
                crate::shell_new::build_submenu_children(&direct_new)
            }
        };
        if util_opts.enabled && util_opts.new_templates {
            let direct_new = crate::shell_new::cached_or_refresh();
            append_quick_new_templates(&mut new_children, &direct_new.types);
        }

        let undo_entry = match hoisted.and_then(|h| h.undo_item.as_ref()) {
            Some((id, lbl, mnemonic)) => MenuEntry::Item {
                id: *id,
                label: lbl.clone(),
                shortcut: Some("Ctrl+Z".into()),
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("undo-2".into())),
                mnemonic: resolve_slot_mnemonic(lbl, *mnemonic, 'u'),
            },
            None => with_mnemonic(
                item(CMD_UNDO, s.menu_undo, Some("Ctrl+Z"), false, "undo-2"),
                'u',
            ),
        };

        let mut entries = vec![
            build_view_submenu(target, s),
            build_sort_submenu(target, s),
            with_mnemonic(item(CMD_REFRESH, s.menu_refresh, None, false, "refresh-cw"), 'e'),
            MenuEntry::Separator,
        ];
        append_quick_select_bg_entries(
            &mut entries,
            target.is_desktop,
            QuickSelectOptions::from_bits(EXTRA_QUICK_SELECT.load(Ordering::Acquire)),
        );

        if target.is_desktop
            && (target.view.has_slideshow || hoisted.and_then(|h| h.next_wallpaper_id).is_some())
        {
            let next_id = hoisted
                .and_then(|h| h.next_wallpaper_id)
                .unwrap_or(CMD_NEXT_WALLPAPER);
            entries.push(with_mnemonic(
                item(next_id, s.menu_next_background, None, false, "image-play"),
                'n',
            ));
        }

        entries.extend([
            undo_entry,
            MenuEntry::Submenu {
                label: s.menu_new.into(),
                disabled: false,
                icon: Some(MenuIcon::Named("circle-plus".into())),
                mnemonic: Some('w'),
                children: new_children,
            },
        ]);
        if let Some(go_to) = crate::shell_go_to::build_submenu(
            false,
            target.is_desktop,
            false,
            (!target.is_desktop).then_some(target.folder.as_path()),
        ) {
            entries.push(go_to);
        }
        if EXTRA_COPY_RELATIVE_PATH.load(Ordering::Acquire)
            && let Some(rel) =
                build_copy_relative_submenu_inner(target, active_copy_path_default(), true)
        {
            entries.push(rel);
        }
        if !target.is_desktop && target.folder.parent().is_some() {
            append_folder_size_entries(&mut entries, None);
        }
        entries.push(MenuEntry::Separator);

        if target.is_desktop {
            entries.extend([
                with_mnemonic(
                    item(
                        CMD_DISPLAY_SETTINGS,
                        s.menu_display_settings,
                        None,
                        false,
                        "monitor-cog",
                    ),
                    'd',
                ),
                with_mnemonic(
                    item(CMD_PERSONALIZE, s.menu_personalize, None, false, "paintbrush"),
                    'p',
                ),
            ]);
        } else {
            if util_opts.enabled && util_opts.folder_options {
                entries.push(item(
                    CMD_FOLDER_OPTIONS,
                    s.menu_util_folder_options,
                    None,
                    false,
                    "settings",
                ));
                entries.push(item(
                    CMD_CUSTOMIZE_FOLDER,
                    s.menu_util_customize_folder,
                    None,
                    false,
                    "sliders-horizontal",
                ));
            }
            entries.push(with_mnemonic(
                item(
                    CMD_PROPERTIES,
                    s.menu_properties,
                    Some("Alt+Enter"),
                    false,
                    "wrench",
                ),
                'r',
            ));
        }

        entries.push(MenuEntry::Separator);
        entries.push(with_mnemonic(
            item_with_icon(
                CMD_OPEN_TERMINAL,
                s.menu_open_terminal,
                None,
                false,
                terminal_icon(hoisted.and_then(|h| h.terminal_icon.clone())),
            ),
            't',
        ));
        if show_app_extensions {
            entries.push(app_extensions);
        }
        entries.push(show_more_options);

        return InstantMenuData {
            top_actions,
            items: tidy_entries(entries),
            cached_labels: Vec::new(),
        };
    }

    let single = target.selected.len() == 1;
    let single_dir = single && target.selected[0].is_dir();
    let single_drive = single_dir && target.selected[0].parent().is_none();

    // Windows 11 top command bar: drives expose Copy | Rename; files/folders expose Cut | Copy | Rename | Share | Delete.
    let mut top_actions = if single_drive {
        vec![
            top_action(CMD_COPY, s.menu_copy, false, "copy"),
            top_action(CMD_RENAME, s.menu_rename, false, "text-cursor-input"),
        ]
    } else {
        let mut actions = vec![
            top_action(CMD_CUT, s.menu_cut, false, "scissors"),
            top_action(CMD_COPY, s.menu_copy, false, "copy"),
        ];
        if single {
            actions.push(top_action(CMD_RENAME, s.menu_rename, false, "text-cursor-input"));
        }
        if !single_dir {
            match hoisted {
                None => actions.push(top_action(CMD_SHARE, s.menu_share, false, "share")),
                Some(h) => {
                    if let Some(share_id) = h.share_id {
                        actions.push(top_action(share_id, s.menu_share, false, "share"));
                    }
                }
            }
        }
        actions.push(top_action(CMD_DELETE, s.menu_delete, false, "trash"));
        actions
    };
    let _ = &mut top_actions;

    let open_icon = target.view.open_icon.clone().or_else(|| {
        Some(MenuIcon::Named(
            if single_dir {
                "folder-open"
            } else {
                "external-link"
            }
            .into(),
        ))
    });

    let mut entries = vec![with_mnemonic(
        item_with_icon(CMD_OPEN, s.menu_open, Some("Enter"), false, open_icon),
        'o',
    )];

    if single_dir {
        match hoisted {
            None => {
                entries.push(with_mnemonic(
                    item(
                        CMD_OPEN_NEW_TAB,
                        s.menu_open_new_tab,
                        None,
                        false,
                        "square-arrow-out-up-right",
                    ),
                    't',
                ));
                entries.push(with_mnemonic(
                    item(
                        CMD_OPEN_NEW_WINDOW,
                        s.menu_open_new_window,
                        None,
                        false,
                        "external-link",
                    ),
                    'w',
                ));
            }
            Some(h) => {
                if let Some(tab) = &h.open_new_tab {
                    entries.push(tab.clone());
                } else {
                    entries.push(with_mnemonic(
                        item(
                            CMD_OPEN_NEW_TAB,
                            s.menu_open_new_tab,
                            None,
                            false,
                            "square-arrow-out-up-right",
                        ),
                        't',
                    ));
                }
                if let Some(win) = &h.open_new_window {
                    entries.push(win.clone());
                } else {
                    entries.push(with_mnemonic(
                        item(
                            CMD_OPEN_NEW_WINDOW,
                            s.menu_open_new_window,
                            None,
                            false,
                            "external-link",
                        ),
                        'w',
                    ));
                }
            }
        }
    } else if single {
        match hoisted {
            None if should_show_instant_exe_verbs(&target.selected[0]) => {
                entries.push(with_mnemonic(
                    item(
                        CMD_RUN_AS_ADMIN,
                        s.menu_run_as_admin,
                        None,
                        false,
                        "run-as-admin",
                    ),
                    'a',
                ));
            }
            None if should_show_instant_open_with(&target.selected[0]) => {
                entries.push(MenuEntry::Submenu {
                    label: s.menu_open_with.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("app-window".into())),
                    mnemonic: Some('h'),
                    children: vec![loading_placeholder()],
                });
            }
            None => {}
            Some(h) => {
                if let Some(ra) = &h.run_as_admin {
                    entries.push(ra.clone());
                } else if is_cached_preview && should_show_instant_exe_verbs(&target.selected[0]) {
                    entries.push(with_mnemonic(
                        item(
                            CMD_RUN_AS_ADMIN,
                            s.menu_run_as_admin,
                            None,
                            false,
                            "run-as-admin",
                        ),
                        'a',
                    ));
                }
                if let Some(ow) = &h.open_with {
                    entries.push(ow.clone());
                }
            }
        }
    }

    let copy_as_path_entry = if EXTRA_COPY_PATH_SUBMENU.load(Ordering::Acquire) {
        build_copy_path_submenu_inner(
            target,
            active_copy_path_default(),
            EXTRA_COPY_PATH_DEV_FORMATS.load(Ordering::Acquire),
        )
    } else {
        with_mnemonic(
            item(
                CMD_COPY_PATH,
                s.menu_copy_as_path,
                Some("Ctrl+Shift+C"),
                false,
                "link",
            ),
            'p',
        )
    };
    let mut copy_as_path_placed = false;

    if !single_drive {
        let direct_send_to = crate::shell_send_to::cached_targets_only()
            .filter(|list| !list.is_empty())
            .map(|list| crate::shell_send_to::build_submenu(&list));

        if let Some((send_to_entry, _, _)) = &direct_send_to {
            entries.push(send_to_entry.clone());
        } else {
            match hoisted {
                None => entries.push(MenuEntry::Submenu {
                    label: s.menu_send_to.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("forward".into())),
                    mnemonic: Some('n'),
                    children: vec![loading_placeholder()],
                }),
                Some(h) => {
                    if let Some(st) = &h.send_to {
                        entries.push(st.clone());
                    }
                }
            }
        }

        // Windows 11 places "Copy as path" between "Send to" and "Compress to".
        entries.push(copy_as_path_entry.clone());
        copy_as_path_placed = true;

        match hoisted {
            None => {
                if let Some((_, _, Some(zip_id))) = &direct_send_to {
                    entries.push(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![with_mnemonic(
                            item(*zip_id, s.menu_zip_file, None, false, "file-archive"),
                            'z',
                        )],
                    });
                } else {
                    entries.push(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![loading_placeholder()],
                    });
                }
            }
            Some(h) => {
                if let Some(comp) = &h.compress_to {
                    entries.push(comp.clone());
                } else if let Some((_, _, Some(zip_id))) = &direct_send_to {
                    entries.push(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![with_mnemonic(
                            item(*zip_id, s.menu_zip_file, None, false, "file-archive"),
                            'z',
                        )],
                    });
                }
            }
        }
    }

    if single_dir {
        match hoisted {
            None => {
                entries.push(with_mnemonic(
                    item(
                        CMD_PIN_QUICK_ACCESS,
                        s.menu_pin_quick_access,
                        None,
                        false,
                        "pin",
                    ),
                    'q',
                ));
                entries.push(with_mnemonic(
                    item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                    's',
                ));
            }
            Some(h) => {
                if let Some(qa) = &h.pin_quick_access {
                    entries.push(qa.clone());
                } else if is_cached_preview {
                    entries.push(with_mnemonic(
                        item(
                            CMD_PIN_QUICK_ACCESS,
                            s.menu_pin_quick_access,
                            None,
                            false,
                            "pin",
                        ),
                        'q',
                    ));
                }
                if let Some(start) = &h.pin_start {
                    entries.push(start.clone());
                } else if is_cached_preview {
                    entries.push(with_mnemonic(
                        item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                        's',
                    ));
                }
            }
        }
    } else if single {
        match hoisted {
            None => {
                if should_show_instant_exe_verbs(&target.selected[0]) {
                    entries.push(with_mnemonic(
                        item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                        's',
                    ));
                }
                entries.push(with_mnemonic(
                    item(CMD_FAVORITES, s.menu_add_favorites, None, false, "star"),
                    'f',
                ));
            }
            Some(h) => {
                if let Some(start) = &h.pin_start {
                    entries.push(start.clone());
                } else if is_cached_preview && should_show_instant_exe_verbs(&target.selected[0]) {
                    entries.push(with_mnemonic(
                        item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                        's',
                    ));
                }
                if let Some(fav) = &h.favorites {
                    entries.push(fav.clone());
                } else if is_cached_preview {
                    entries.push(with_mnemonic(
                        item(CMD_FAVORITES, s.menu_add_favorites, None, false, "star"),
                        'f',
                    ));
                }
            }
        }
    }

    if single_drive && let Some(h) = hoisted {
        entries.extend(h.drive_actions.iter().cloned());
    }

    if !copy_as_path_placed {
        entries.push(copy_as_path_entry);
    }

    if !single_drive {
        if EXTRA_COPY_RELATIVE_PATH.load(Ordering::Acquire)
            && let Some(rel) =
                build_copy_relative_submenu_inner(target, active_copy_path_default(), true)
        {
            entries.push(rel);
        }
        if EXTRA_COPY_FILE_HASH.load(Ordering::Acquire)
            && let Some(hash_menu) = build_copy_hash_submenu(&target.selected)
        {
            entries.push(hash_menu);
        }
        if EXTRA_COPY_FILE_CONTENTS.load(Ordering::Acquire)
            && single
            && !single_dir
            && let Some(contents_entry) = build_copy_file_contents_entry(&target.selected)
        {
            entries.push(contents_entry);
        }
        let sel_opts = QuickSelectOptions::from_bits(EXTRA_QUICK_SELECT.load(Ordering::Acquire));
        append_quick_select_item_entries(
            &mut entries,
            single.then_some((target.selected[0].as_path(), single_dir)),
            target.is_desktop,
            sel_opts,
        );
        let attr_opts = FileAttrOptions::from_bits(EXTRA_FILE_ATTRS.load(Ordering::Acquire));
        append_file_attrs_submenu(&mut entries, &target.selected, attr_opts);
        append_folder_size_entries(&mut entries, Some(&target.selected));
        let util_opts = QuickUtilOptions::from_bits(EXTRA_QUICK_UTILS.load(Ordering::Acquire));
        append_quick_util_item_entries(&mut entries, &target.selected, util_opts);
        if single && let Some(pin_entry) = crate::shell_go_to::build_pin_action_entry(&target.selected[0]) {
            entries.push(pin_entry);
        }
        if let Some(go_to) =
            crate::shell_go_to::build_submenu(false, target.is_desktop, true, Some(&target.folder))
        {
            entries.push(go_to);
        }
    }

    entries.push(with_mnemonic(
        item(
            CMD_PROPERTIES,
            s.menu_properties,
            Some("Alt+Enter"),
            false,
            "wrench",
        ),
        'r',
    ));
    entries.push(MenuEntry::Separator);

    if single_dir {
        entries.push(with_mnemonic(
            item_with_icon(
                CMD_OPEN_TERMINAL,
                s.menu_open_terminal,
                None,
                false,
                terminal_icon(hoisted.and_then(|h| h.terminal_icon.clone())),
            ),
            't',
        ));
    } else if let Some(h) = hoisted {
        entries.extend(h.primary_app_verbs.iter().cloned());
    } else if !fallback_primary_verbs.is_empty() {
        entries.extend(fallback_primary_verbs.iter().cloned());
    }

    if show_app_extensions {
        entries.push(app_extensions);
    }
    entries.push(show_more_options);

    InstantMenuData {
        top_actions,
        items: tidy_entries(entries),
        cached_labels: Vec::new(),
    }
}

fn recycle_bin_has_items() -> bool {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &raw mut info) }.is_ok() && info.i64NumItems > 0
}

/// Reorganizes a flat Win32 shell `HMENU` (e.g. File Open / Save As `SHELLDLL_DefView`) into
/// the Windows 11 layout (top command bar, primary actions, `App extensions ›`, `Show more options`),
/// keeping the original Win32 command IDs intact and returning `Some(classic_items)` for 0 ms swap.
pub fn organize_classic_shell_menu(req: MenuRequest) -> (MenuRequest, Option<Vec<MenuEntry>>) {
    let classic_items = req.items.clone();
    let has_shell_anchor = req.items.iter().any(|entry| match entry {
        MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => matches!(
            normalize_label(label).as_str(),
            "cut" | "copy" | "paste" | "rename" | "delete" | "select" | "open" | "view"
                | "sort by" | "properties"
        ),
        MenuEntry::Separator => false,
    });
    if !has_shell_anchor || req.items.len() < 6 {
        return (req, None);
    }

    // [Cut, Copy, Paste, Rename, Share, Delete]
    let mut top_slots: [Option<TopAction>; 6] = std::array::from_fn(|_| None);
    let mut has_recycle_empty = false;
    let mut has_restore = false;
    let mut has_open = false;
    let mut has_bg_verb = false;
    for entry in &req.items {
        let (MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. }) = entry else {
            continue;
        };
        match normalize_label(label).as_str() {
            "empty recycle bin" => has_recycle_empty = true,
            "restore" => has_restore = true,
            "open" | "select" => has_open = true,
            "view" | "sort by" | "group by" | "refresh" => has_bg_verb = true,
            _ => {}
        }
    }
    let is_recycle_item = has_restore && !has_open && !has_bg_verb;
    let is_recycle_bin = has_recycle_empty || is_recycle_item;
    let mut primary_top = Vec::new();
    let mut primary_view = Vec::new();
    let mut primary_misc = Vec::new();
    let mut primary_app_verbs = Vec::new();
    let mut app_extensions = Vec::new();
    let mut copy_as_path_entry: Option<MenuEntry> = None;
    let mut compress_to = None;
    let mut has_compress_to = false;
    let mut seen_primary: HashSet<String> = HashSet::new();
    let mut seen_ext: HashSet<String> = HashSet::new();
    let mut hid_classic = false;

    let s = crate::i18n::active_language().strings();
    for mut entry in req.items {
        if matches!(entry, MenuEntry::Separator) {
            app_extensions.push(MenuEntry::Separator);
            continue;
        }
        let label = match &entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label.as_str(),
            MenuEntry::Separator => continue,
        };
        let norm = normalize_label(label);

        if let MenuEntry::Item { id, disabled, .. } = &entry {
            let slot = match norm.as_str() {
                "cut" => Some((0, s.menu_cut, "scissors")),
                "copy" => Some((1, s.menu_copy, "copy")),
                "paste" => Some((2, s.menu_paste, "clipboard-paste")),
                "rename" => Some((3, s.menu_rename, "text-cursor-input")),
                "share" => Some((4, s.menu_share, "share")),
                "delete" => Some((5, s.menu_delete, "trash")),
                _ => None,
            };
            if let Some((idx, title, icon_name)) = slot {
                if top_slots[idx].is_none() {
                    top_slots[idx] = Some(top_action(*id, title, *disabled, icon_name));
                }
                continue;
            }
        }

        if (is_recycle_item && norm == "restore")
            || matches!(
                norm.as_str(),
                "select"
                    | "open"
                    | "open in new tab"
                    | "open in new window"
                    | "run as administrator"
                    | "edit"
                    | "empty recycle bin"
                    | "open with"
                    | "send to"
                    | "compress to"
            )
        {
            if seen_primary.insert(norm.clone()) {
                if let MenuEntry::Item {
                    icon,
                    shortcut,
                    disabled,
                    ..
                } = &mut entry
                {
                    if norm == "run as administrator" {
                        *icon = Some(MenuIcon::Named("run-as-admin".into()));
                    } else if is_recycle_item && norm == "restore" && icon.is_none() {
                        *icon = Some(MenuIcon::Named("restore-item".into()));
                    } else if norm == "open" {
                        if has_recycle_empty && icon.is_none() {
                            *icon = Some(MenuIcon::Named("folder-open".into()));
                        }
                        if shortcut.is_none() {
                            *shortcut = Some("Enter".into());
                        }
                    } else if norm == "empty recycle bin"
                        && *disabled
                        && recycle_bin_has_items()
                    {
                        // Guard against stale MFS_DISABLED from Explorer's classic handler when items exist.
                        *disabled = false;
                    }
                }
                if norm == "compress to" {
                    has_compress_to = true;
                } else if norm == "send to"
                    && compress_to.is_none()
                    && let Some(zip_id) = find_zip_item_in_send_to(&entry)
                {
                    compress_to = Some(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![with_mnemonic(
                            item(zip_id, s.menu_zip_file, None, false, "file-archive"),
                            'z',
                        )],
                    });
                }
                primary_top.push(entry);
            }
            continue;
        }

        if matches!(
            norm.as_str(),
            "view"
                | "sort by"
                | "group by"
                | "refresh"
                | "undo"
                | "new"
                | "display settings"
                | "personalize"
        ) || crate::mui::is_undo_label(label)
        {
            let dedup_key = if crate::mui::is_undo_label(label) {
                "undo".to_owned()
            } else {
                norm
            };
            if seen_primary.insert(dedup_key) {
                primary_view.push(entry);
            }
            continue;
        }

        if matches!(
            norm.as_str(),
            "copy as path"
                | "copy folder path"
                | "pin to quick access"
                | "unpin from quick access"
                | "pin to start"
                | "unpin from start"
                | "add to favorites"
                | "remove from favorites"
                | "format"
                | "eject"
                | "disconnect"
                | "map network drive"
                | "disconnect network drive"
                | "open in terminal"
                | "properties"
        ) {
            if seen_primary.insert(norm.clone()) {
                if norm == "copy as path"
                    && let MenuEntry::Item { shortcut, .. } = &mut entry
                    && shortcut.is_none()
                {
                    *shortcut = Some("Ctrl+Shift+C".into());
                } else if norm == "properties"
                    && let MenuEntry::Item { shortcut, .. } = &mut entry
                    && shortcut.is_none()
                {
                    *shortcut = Some("Alt+Enter".into());
                }
                if norm == "copy as path" {
                    copy_as_path_entry = Some(entry);
                } else {
                    primary_misc.push(entry);
                }
            }
            continue;
        }

        if is_builtin_or_classic_label(&norm) {
            hid_classic = true;
            continue;
        }

        if seen_ext.insert(norm.clone()) {
            if primary_app_verbs.is_empty()
                && norm.starts_with("edit with ")
                && matches!(entry, MenuEntry::Item { .. })
            {
                primary_app_verbs.push(entry);
            } else {
                app_extensions.push(entry);
            }
        }
    }

    if let Some(copy_path) = copy_as_path_entry {
        if let Some(idx) = primary_top.iter().position(|e| {
            matches!(e, MenuEntry::Submenu { label, .. } if normalize_label(label) == "send to")
        }) {
            primary_top.insert(idx + 1, copy_path);
        } else {
            primary_misc.insert(0, copy_path);
        }
    }
    if !has_compress_to && let Some(comp) = compress_to {
        if let Some(idx) = primary_top.iter().position(|e| {
            matches!(e, MenuEntry::Item { label, .. } if normalize_label(label) == "copy as path")
        }) {
            primary_top.insert(idx + 1, comp);
        } else {
            primary_top.push(comp);
        }
    }
    // Keep "Pin to Start" above "Add to Favorites" matching Windows 11.
    if let (Some(pin_idx), Some(fav_idx)) = (
        primary_misc.iter().position(|e| matches!(e, MenuEntry::Item { label, .. } if matches!(normalize_label(label).as_str(), "pin to start" | "unpin from start"))),
        primary_misc.iter().position(|e| matches!(e, MenuEntry::Item { label, .. } if matches!(normalize_label(label).as_str(), "add to favorites" | "remove from favorites"))),
    ) && pin_idx > fav_idx
    {
        let pin = primary_misc.remove(pin_idx);
        primary_misc.insert(fav_idx, pin);
    }

    // Drop a lone disabled Paste button on empty folder backgrounds when clipboard has no files.
    let mut top_actions: Vec<TopAction> = top_slots.into_iter().flatten().collect();
    if top_actions.len() == 1
        && normalize_label(&top_actions[0].label) == "paste"
        && top_actions[0].disabled
    {
        top_actions.clear();
    }

    let app_extensions = tidy_entries(app_extensions);
    let has_app_ext = !app_extensions.is_empty();
    let mut items = Vec::new();
    let _ = is_recycle_bin;
    if !primary_top.is_empty() {
        items.extend(primary_top);
        if !primary_view.is_empty() {
            items.push(MenuEntry::Separator);
        }
    }
    if !primary_view.is_empty() {
        items.extend(primary_view);
        if has_bg_verb
            && let Some(go_to) = crate::shell_go_to::build_submenu(false, false, false, None)
        {
            items.push(go_to);
        }
        items.push(MenuEntry::Separator);
    }
    if !primary_misc.is_empty() {
        items.extend(primary_misc);
        items.push(MenuEntry::Separator);
    }
    items.extend(primary_app_verbs);
    if has_app_ext {
        items.push(MenuEntry::Submenu {
            label: s.menu_app_extensions.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("blocks".into())),
            mnemonic: Some('x'),
            children: app_extensions,
        });
    }
    let has_show_more = has_app_ext || hid_classic || !top_actions.is_empty();
    if has_show_more {
        items.push(item(
            CMD_SHOW_MORE_OPTIONS,
            s.menu_show_more_options,
            None,
            false,
            "square-arrow-out-up-right",
        ));
    }

    (
        MenuRequest {
            x: req.x,
            y: req.y,
            top_actions,
            items: tidy_entries(items),
            is_shell_menu: req.is_shell_menu,
            tpm_align: req.tpm_align,
            preserve_focus: req.preserve_focus,
            owner_hwnd: req.owner_hwnd,
        },
        has_show_more.then_some(classic_items),
    )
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

fn advance_desktop_wallpaper() {
    with_com_sta(|| unsafe {
        if let Ok(wp) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
        {
            let _ = wp.AdvanceSlideshow(PCWSTR::null(), DSD_FORWARD);
        }
    });
}

// Bit positions in SHELLSTATEA._bitfield1 / _bitfield2 (ShlObj_core.h).
const SS_SHOW_ALL_OBJECTS: i32 = 1 << 0;
const SS_SHOW_EXTENSIONS: i32 = 1 << 1;
const SS_SHOW_SUPER_HIDDEN: i32 = 1 << 15;
const SS_AUTO_CHECK_SELECT: i32 = 1 << 3;

#[derive(Default)]
struct ExplorerViewToggleState {
    show_hidden: bool,
    show_extensions: bool,
    show_system_files: bool,
    item_checkboxes: bool,
}

fn read_explorer_view_toggles(
    include_system_files: bool,
    include_checkboxes: bool,
) -> ExplorerViewToggleState {
    let mut mask = SSF_SHOWALLOBJECTS | SSF_SHOWEXTENSIONS;
    if include_system_files {
        mask |= SSF_SHOWSUPERHIDDEN;
    }
    if include_checkboxes {
        mask |= SSF_AUTOCHECKSELECT;
    }
    let mut state = SHELLSTATEA::default();
    unsafe {
        SHGetSetSettings(Some(&raw mut state), mask, false);
    }
    ExplorerViewToggleState {
        show_hidden: (state._bitfield1 & SS_SHOW_ALL_OBJECTS) != 0,
        show_extensions: (state._bitfield1 & SS_SHOW_EXTENSIONS) != 0,
        show_system_files: (state._bitfield1 & SS_SHOW_SUPER_HIDDEN) != 0,
        item_checkboxes: (state._bitfield2 & SS_AUTO_CHECK_SELECT) != 0,
    }
}

fn toggle_shell_state_bit(mask: SSF_MASK, bit: i32, bitfield2: bool) {
    let mut state = SHELLSTATEA::default();
    unsafe {
        SHGetSetSettings(Some(&raw mut state), mask, false);
    }
    if bitfield2 {
        state._bitfield2 ^= bit;
    } else {
        state._bitfield1 ^= bit;
    }
    unsafe {
        SHGetSetSettings(Some(&raw mut state), mask, true);
    }
}

fn is_explorer_cmd_class(class: &str) -> bool {
    class.eq_ignore_ascii_case("ShellTabWindowClass") || class.eq_ignore_ascii_case("Progman")
}

/// Walks up to the owning `ShellTabWindowClass` or `Progman` so tab-level Explorer
/// `WM_COMMAND`s (Undo, Refresh, Folder Options, etc.) are not dropped by child views.
fn resolve_explorer_cmd_target(start: HWND) -> HWND {
    let mut cur = start;
    let mut buf = [0u16; 64];
    for _ in 0..16 {
        if cur.is_invalid() {
            break;
        }
        let len = unsafe { GetClassNameW(cur, &mut buf) } as usize;
        if len > 0 && is_explorer_cmd_class(&String::from_utf16_lossy(&buf[..len.min(buf.len())]))
        {
            return cur;
        }
        let Ok(parent) = (unsafe { GetParent(cur) }) else {
            break;
        };
        cur = parent;
    }
    start
}

fn send_explorer_cmd(target: &ExplorerTarget, cmd: usize) {
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    let start_raw = if target.defview_hwnd != 0 {
        target.defview_hwnd
    } else {
        target.source_hwnd
    };
    if start_raw != 0 {
        let dest = resolve_explorer_cmd_target(HWND(start_raw as *mut _));
        unsafe {
            let _ = PostMessageW(Some(dest), WM_COMMAND, WPARAM(cmd), LPARAM(0));
        }
    }
}

fn send_defview_cmd(target: &ExplorerTarget, cmd: usize) {
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    if target.defview_hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(target.defview_hwnd as *mut _)),
                WM_COMMAND,
                WPARAM(cmd),
                LPARAM(0),
            );
        }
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

fn shell_open(path: &Path, args: Option<&str>) {
    shell_open_str(&path.to_string_lossy(), args);
}

fn shell_exec_verb(path: &Path, verb: PCWSTR) {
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

fn default_copy_path_cmd(fmt: crate::config::CopyPathFormat) -> u32 {
    match fmt {
        crate::config::CopyPathFormat::Quoted => CMD_COPY_PATH_QUOTED,
        crate::config::CopyPathFormat::Unquoted => CMD_COPY_PATH_UNQUOTED,
        crate::config::CopyPathFormat::ForwardSlashes => CMD_COPY_PATH_FORWARD,
    }
}

fn build_copy_path_submenu_inner(
    target: &ExplorerTarget,
    default_fmt: crate::config::CopyPathFormat,
    dev_formats: bool,
) -> MenuEntry {
    let s = crate::i18n::active_language().strings();
    let paths: &[PathBuf] = if target.selected.is_empty() {
        std::slice::from_ref(&target.folder)
    } else {
        &target.selected
    };
    let has_parent = paths
        .iter()
        .any(|p| p.parent().is_some_and(|par| !par.as_os_str().is_empty()));
    let has_file = paths.iter().any(|p| !p.is_dir());
    let has_ext = paths
        .iter()
        .any(|p| !p.is_dir() && p.extension().is_some_and(|e| !e.is_empty()));
    let is_single_lnk = paths.len() == 1
        && paths[0]
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));

    let mut primary = [
        (CMD_COPY_PATH_QUOTED, s.copy_path_quoted, "link"),
        (CMD_COPY_PATH_UNQUOTED, s.copy_path_unquoted, "copy"),
        (CMD_COPY_PATH_FORWARD, s.copy_path_forward, "external-link"),
    ];
    let default_cmd = default_copy_path_cmd(default_fmt);
    if let Some(pos) = primary.iter().position(|(id, _, _)| *id == default_cmd)
        && pos > 0
    {
        primary.swap(0, pos);
    }

    let mut children = Vec::with_capacity(12);
    for (idx, (id, label, icon_name)) in primary.into_iter().enumerate() {
        let sc = (idx == 0).then_some("Ctrl+Shift+C");
        children.push(item(id, label, sc, false, icon_name));
    }
    children.push(item(
        CMD_COPY_PATH_FILE_URI,
        s.copy_path_file_uri,
        None,
        false,
        "external-link",
    ));
    children.push(MenuEntry::Separator);

    if has_parent {
        children.push(item(
            CMD_COPY_PATH_PARENT,
            s.copy_path_parent,
            None,
            false,
            "folder",
        ));
    }
    children.push(item(
        CMD_COPY_PATH_NAME,
        s.copy_path_name,
        None,
        false,
        "file-text",
    ));
    if has_file {
        children.push(item(
            CMD_COPY_PATH_STEM,
            s.copy_path_stem,
            None,
            false,
            "file-text",
        ));
    }
    if has_ext {
        children.push(item(
            CMD_COPY_PATH_EXT,
            s.copy_path_ext,
            None,
            false,
            "file-text",
        ));
    }
    if is_single_lnk {
        children.push(item(
            CMD_COPY_PATH_SHORTCUT_TARGET,
            s.copy_path_shortcut_target,
            None,
            false,
            "external-link",
        ));
    }

    if dev_formats {
        children.push(MenuEntry::Separator);
        children.push(item(
            CMD_COPY_PATH_WSL,
            s.copy_path_wsl,
            None,
            false,
            "square-terminal",
        ));
        children.push(item(
            CMD_COPY_PATH_ESCAPED,
            s.copy_path_escaped,
            None,
            false,
            "file-text",
        ));
        children.push(item(
            CMD_COPY_PATH_CD,
            s.copy_path_cd,
            None,
            false,
            "square-terminal",
        ));
    }

    MenuEntry::Submenu {
        label: s.menu_copy_as_path.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("link".into())),
        mnemonic: Some('p'),
        children: tidy_entries(children),
    }
}

fn to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let encoded: String = trimmed
        .chars()
        .flat_map(|ch| match ch {
            ' ' => "%20".chars().collect::<Vec<_>>(),
            '%' => "%25".chars().collect(),
            '#' => "%23".chars().collect(),
            '?' => "%3F".chars().collect(),
            '[' => "%5B".chars().collect(),
            ']' => "%5D".chars().collect(),
            _ => vec![ch],
        })
        .collect();
    if let Some(unc) = encoded.strip_prefix("//") {
        format!("file://{unc}")
    } else {
        format!("file:///{encoded}")
    }
}

fn to_wsl_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        let rest = trimmed[2..].trim_start_matches('/');
        if rest.is_empty() {
            format!("/mnt/{drive}/")
        } else {
            format!("/mnt/{drive}/{rest}")
        }
    } else {
        trimmed.to_string()
    }
}

fn format_copy_paths(target: &ExplorerTarget, cmd: u32) -> Option<String> {
    let paths: &[PathBuf] = if target.selected.is_empty() {
        std::slice::from_ref(&target.folder)
    } else {
        &target.selected
    };
    if cmd == CMD_COPY_PATH_CD {
        let dir = if paths.len() == 1 && paths[0].is_dir() {
            &paths[0]
        } else if let Some(parent) = paths[0].parent().filter(|p| !p.as_os_str().is_empty()) {
            parent
        } else {
            &target.folder
        };
        return Some(format!("cd /d \"{}\"", dir.display()));
    }
    if cmd == CMD_COPY_PATH_SHORTCUT_TARGET {
        return paths.first().and_then(|p| resolve_shortcut_target(p));
    }

    let lines: Vec<String> = paths
        .iter()
        .filter_map(|p| match cmd {
            CMD_COPY_PATH_QUOTED => Some(format!("\"{}\"", p.display())),
            CMD_COPY_PATH_UNQUOTED => Some(p.to_string_lossy().into_owned()),
            CMD_COPY_PATH_FORWARD => Some(p.to_string_lossy().replace('\\', "/")),
            CMD_COPY_PATH_FILE_URI => Some(to_file_uri(p)),
            CMD_COPY_PATH_PARENT => p
                .parent()
                .filter(|par| !par.as_os_str().is_empty())
                .map(|par| par.to_string_lossy().into_owned()),
            CMD_COPY_PATH_NAME => Some(
                p.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.to_string_lossy().into_owned()),
            ),
            CMD_COPY_PATH_STEM => (!p.is_dir())
                .then(|| p.file_stem())
                .flatten()
                .map(|n| n.to_string_lossy().into_owned()),
            CMD_COPY_PATH_EXT => (!p.is_dir())
                .then(|| p.extension())
                .flatten()
                .filter(|e| !e.is_empty())
                .map(|e| format!(".{}", e.to_string_lossy())),
            CMD_COPY_PATH_WSL => Some(to_wsl_path(p)),
            CMD_COPY_PATH_ESCAPED => Some(p.to_string_lossy().replace('\\', "\\\\")),
            _ => None,
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

fn hash_algorithm_for_cmd(cmd: u32) -> Option<crate::updater::HashAlgorithm> {
    use crate::updater::HashAlgorithm;
    match cmd {
        CMD_COPY_HASH_MD5 => Some(HashAlgorithm::Md5),
        CMD_COPY_HASH_SHA1 => Some(HashAlgorithm::Sha1),
        CMD_COPY_HASH_SHA256 => Some(HashAlgorithm::Sha256),
        CMD_COPY_HASH_SHA512 => Some(HashAlgorithm::Sha512),
        _ => None,
    }
}

fn build_copy_hash_submenu(selected: &[PathBuf]) -> Option<MenuEntry> {
    if !selected.iter().take(MAX_ATTR_INSPECT).any(|p| p.is_file()) {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    Some(MenuEntry::Submenu {
        label: s.menu_copy_hash.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("copy".into())),
        mnemonic: None,
        children: vec![
            item(CMD_COPY_HASH_SHA256, "SHA-256", None, false, "copy"),
            item(CMD_COPY_HASH_SHA512, "SHA-512", None, false, "copy"),
            item(CMD_COPY_HASH_SHA1, "SHA-1", None, false, "copy"),
            item(CMD_COPY_HASH_MD5, "MD5", None, false, "copy"),
        ],
    })
}

fn format_file_hashes_with_progress(
    paths: &[PathBuf],
    algorithm: crate::updater::HashAlgorithm,
    on_progress: &mut dyn FnMut(u64) -> bool,
) -> Option<String> {
    let files: Vec<&Path> = paths
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| p.is_file())
        .collect();
    if files.is_empty() {
        return None;
    }
    if files.len() == 1 {
        return crate::updater::hash_file_with_progress(files[0], algorithm, on_progress)
            .ok()
            .flatten();
    }
    let mut lines = Vec::with_capacity(files.len());
    let mut completed_bytes = 0u64;
    for file in files {
        let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let mut last_file_bytes = 0u64;
        let res = crate::updater::hash_file_with_progress(file, algorithm, &mut |bytes| {
            last_file_bytes = bytes;
            on_progress(completed_bytes.saturating_add(bytes))
        });
        match res {
            Ok(Some(digest)) => {
                completed_bytes = completed_bytes.saturating_add(file_len.max(last_file_bytes));
                let name = file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| file.to_string_lossy().into_owned());
                lines.push(format!("{digest}  {name}"));
            }
            Ok(None) => return None,
            Err(_) => {
                completed_bytes = completed_bytes.saturating_add(file_len);
                continue;
            }
        }
    }
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

#[cfg(test)]
fn format_file_hashes(
    paths: &[PathBuf],
    algorithm: crate::updater::HashAlgorithm,
) -> Option<String> {
    format_file_hashes_with_progress(paths, algorithm, &mut |_| true)
}

fn copy_file_hashes(target: &ExplorerTarget, cmd: u32) {
    let Some(algorithm) = hash_algorithm_for_cmd(cmd) else {
        return;
    };
    let my_gen = HASH_JOB_GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let s = crate::i18n::active_language().strings();
    let alg_label = algorithm.label();

    let files: Vec<&Path> = target
        .selected
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| p.is_file())
        .collect();
    let total_bytes: u64 = files
        .iter()
        .filter_map(|p| p.metadata().ok().map(|m| m.len()))
        .fold(0u64, u64::saturating_add);
    let subtitle = if files.len() == 1 {
        files[0]
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        s.util_change_ext_multi_tpl
            .replace("{count}", &files.len().to_string())
    };

    let started = std::time::Instant::now();
    let mut last_push = std::time::Instant::now();
    let mut notified = false;
    let mut cancelled = false;

    let result = format_file_hashes_with_progress(&target.selected, algorithm, &mut |done_bytes| {
        if HASH_JOB_GEN.load(Ordering::Acquire) != my_gen {
            cancelled = true;
            return false;
        }
        let elapsed = started.elapsed();
        let should_push = (!notified && elapsed >= SLOW_HASH_NOTIFY_DELAY)
            || (notified && last_push.elapsed() >= HASH_PROGRESS_THROTTLE);
        if should_push {
            notified = true;
            last_push = std::time::Instant::now();
            let progress = (total_bytes > 0).then(|| (done_bytes as f64 / total_bytes as f64) as f32);
            crate::hash_toast::send(crate::hash_toast::ToastEvent::Progress {
                job_id: my_gen,
                algorithm: alg_label,
                subtitle: subtitle.clone(),
                progress,
            });
        }
        true
    });

    if cancelled || HASH_JOB_GEN.load(Ordering::Acquire) != my_gen {
        return;
    }
    if let Some(text) = result {
        set_clipboard_text(&text);
        if notified {
            crate::hash_toast::send(crate::hash_toast::ToastEvent::Done {
                job_id: my_gen,
                algorithm: alg_label,
                subtitle,
            });
        }
    } else {
        crate::hash_toast::send(crate::hash_toast::ToastEvent::Error {
            job_id: my_gen,
            subtitle,
        });
    }
}

fn file_ext_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_image_extension(path: &Path) -> bool {
    matches!(
        file_ext_lower(path).as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "jfif"
            | "bmp"
            | "dib"
            | "gif"
            | "tif"
            | "tiff"
            | "webp"
            | "ico"
            | "cur"
            | "heic"
            | "heif"
            | "avif"
            | "jxl"
            | "jxr"
            | "wdp"
            | "hdp"
    )
}

fn is_known_binary_extension(path: &Path) -> bool {
    matches!(
        file_ext_lower(path).as_str(),
        "exe"
            | "dll"
            | "sys"
            | "drv"
            | "ocx"
            | "lib"
            | "obj"
            | "pdb"
            | "msi"
            | "msp"
            | "cab"
            | "zip"
            | "7z"
            | "rar"
            | "tar"
            | "gz"
            | "bz2"
            | "xz"
            | "zst"
            | "mp3"
            | "wav"
            | "flac"
            | "ogg"
            | "opus"
            | "m4a"
            | "aac"
            | "wma"
            | "mp4"
            | "mkv"
            | "avi"
            | "mov"
            | "wmv"
            | "webm"
            | "flv"
            | "m4v"
            | "iso"
            | "img"
            | "vhd"
            | "vhdx"
            | "wim"
            | "esd"
            | "dmg"
            | "ttf"
            | "otf"
            | "woff"
            | "woff2"
            | "eot"
            | "pdf"
            | "doc"
            | "docx"
            | "xls"
            | "xlsx"
            | "ppt"
            | "pptx"
            | "db"
            | "sqlite"
            | "sqlite3"
            | "class"
            | "pyc"
            | "so"
            | "dylib"
    )
}

fn is_png_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

fn looks_like_image_magic(bytes: &[u8]) -> bool {
    is_png_magic(bytes)
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"BM")
        || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || bytes.starts_with(&[b'I', b'I', 0x2A, 0x00])
        || bytes.starts_with(&[b'M', b'M', 0x00, 0x2A])
        || bytes.starts_with(&[0x00, 0x00, 0x01, 0x00])
        || bytes.starts_with(&[0x00, 0x00, 0x02, 0x00])
}

fn build_copy_file_contents_entry(selected: &[PathBuf]) -> Option<MenuEntry> {
    if selected.len() != 1 {
        return None;
    }
    let path = &selected[0];
    if is_known_binary_extension(path) {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    let (label, icon) = if is_image_extension(path) {
        (s.menu_copy_image, "copy")
    } else {
        (s.menu_copy_file_contents, "file-text")
    };
    Some(item(CMD_COPY_FILE_CONTENTS, label, None, false, icon))
}

fn decode_text_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        if rest.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        if rest.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    let utf8_slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if !utf8_slice.contains(&0)
        && let Ok(text) = std::str::from_utf8(utf8_slice)
    {
        return Some(text.to_string());
    }
    // Fall back to system ANSI code page only for non-NUL text with minimal control bytes.
    if bytes.contains(&0) {
        return None;
    }
    let control_count = bytes
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\t' | b'\r' | b'\n' | 0x0C))
        .count();
    if control_count * 100 > bytes.len() {
        return None;
    }
    let Ok(in_len) = i32::try_from(bytes.len()) else {
        return None;
    };
    unsafe {
        let wide_len = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        if wide_len <= 0 {
            return None;
        }
        let mut wide = vec![0u16; wide_len as usize];
        let written = MultiByteToWideChar(
            CP_ACP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut wide),
        );
        if written <= 0 || in_len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&wide[..written as usize]))
    }
}

fn format_cf_html(html: &str) -> Vec<u8> {
    const START_MARK: &str = "<!--StartFragment-->";
    const END_MARK: &str = "<!--EndFragment-->";
    const HEADER_TEMPLATE: &str = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n";

    let body = if html.contains(START_MARK) && html.contains(END_MARK) {
        html.to_string()
    } else if let Some(body_start) = html.to_ascii_lowercase().find("<body")
        && let Some(tag_end_rel) = html[body_start..].find('>')
        && let Some(body_close) = html.to_ascii_lowercase().rfind("</body>")
        && body_start + tag_end_rel + 1 <= body_close
    {
        let inner_start = body_start + tag_end_rel + 1;
        format!(
            "{}{START_MARK}{}{END_MARK}{}",
            &html[..inner_start],
            &html[inner_start..body_close],
            &html[body_close..]
        )
    } else {
        format!("{START_MARK}{html}{END_MARK}")
    };

    let header_len = HEADER_TEMPLATE.len();
    let start_html = header_len;
    let end_html = header_len + body.len();
    let start_frag = body
        .find(START_MARK)
        .map(|i| header_len + i + START_MARK.len())
        .unwrap_or(start_html);
    let end_frag = body
        .find(END_MARK)
        .map(|i| header_len + i)
        .unwrap_or(end_html);

    let mut out = format!(
        "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_frag:010}\r\nEndFragment:{end_frag:010}\r\n{body}"
    )
    .into_bytes();
    out.push(0);
    out
}

fn utf16_nul_bytes(text: &str) -> Vec<u8> {
    let wide = wide_null(text);
    let mut bytes = Vec::with_capacity(wide.len() * 2);
    for unit in wide {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

fn register_clipboard_fmt(name: &str) -> u32 {
    let wide = wide_null(name);
    unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) }
}

fn exif_transform_option(orientation: u16) -> WICBitmapTransformOptions {
    match orientation {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformOptions(0),
    }
}

fn decode_image_to_clipboard_formats(bytes: &[u8], is_png: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    with_com_sta(|| unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;

        let in_hmem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let in_ptr = GlobalLock(in_hmem);
        if in_ptr.is_null() {
            let _ = GlobalFree(Some(in_hmem));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), in_ptr.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(in_hmem);

        let in_stream = match CreateStreamOnHGlobal(in_hmem, true) {
            Ok(s) => s,
            Err(_) => {
                let _ = GlobalFree(Some(in_hmem));
                return None;
            }
        };

        let decoder = factory
            .CreateDecoderFromStream(&in_stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;

        // Honor EXIF orientation when present so phone JPEGs paste upright.
        let mut transform = WICBitmapTransformOptions(0);
        if let Ok(reader) = frame.GetMetadataQueryReader() {
            let mut pv = PROPVARIANT::default();
            if reader
                .GetMetadataByName(w!("System.Photo.Orientation"), &raw mut pv)
                .is_ok()
            {
                if pv.Anonymous.Anonymous.vt.0 == 18 /* VT_UI2 */ {
                    transform = exif_transform_option(pv.Anonymous.Anonymous.Anonymous.uiVal);
                }
                let _ = PropVariantClear(&raw mut pv);
            }
        }

        let source: IWICBitmapSource = if transform.0 != 0 {
            let rotator: IWICBitmapFlipRotator = factory.CreateBitmapFlipRotator().ok()?;
            rotator.Initialize(&frame, transform).ok()?;
            rotator.cast().ok()?
        } else {
            frame.cast().ok()?
        };

        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &source,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;

        let mut width = 0u32;
        let mut height = 0u32;
        converter.GetSize(&raw mut width, &raw mut height).ok()?;
        if width == 0 || height == 0 || (width as u64) * (height as u64) > MAX_COPY_IMAGE_PIXELS {
            return None;
        }
        let stride = width.checked_mul(4)?;
        let pixel_bytes = (stride as usize).checked_mul(height as usize)?;
        let mut pixels = vec![0u8; pixel_bytes];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;

        // Bottom-up 32-bit BI_RGB CF_DIB works across legacy and modern Windows apps.
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: height as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: pixel_bytes as u32,
            ..Default::default()
        };
        let mut dib = Vec::with_capacity(size_of::<BITMAPINFOHEADER>() + pixel_bytes);
        let hdr_bytes = std::slice::from_raw_parts(
            (&raw const header).cast::<u8>(),
            size_of::<BITMAPINFOHEADER>(),
        );
        dib.extend_from_slice(hdr_bytes);
        let row_len = stride as usize;
        for y in (0..height as usize).rev() {
            let start = y * row_len;
            dib.extend_from_slice(&pixels[start..start + row_len]);
        }

        // Preserve exact PNG bytes untouched when the file is already PNG with no rotation.
        let png_bytes = if is_png && transform.0 == 0 {
            bytes.to_vec()
        } else {
            let out_stream = CreateStreamOnHGlobal(Default::default(), true).ok()?;
            let encoder = factory
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
                .ok()?;
            encoder
                .Initialize(&out_stream, WICBitmapEncoderNoCache)
                .ok()?;
            let mut frame_enc = None;
            let mut props = None;
            encoder
                .CreateNewFrame(&raw mut frame_enc, &raw mut props)
                .ok()?;
            let frame_enc = frame_enc?;
            frame_enc.Initialize(props.as_ref()).ok()?;
            frame_enc.SetSize(width, height).ok()?;
            let bgra_source: IWICBitmapSource = converter.cast().ok()?;
            frame_enc.WriteSource(&bgra_source, std::ptr::null()).ok()?;
            frame_enc.Commit().ok()?;
            encoder.Commit().ok()?;

            let out_hmem = GetHGlobalFromStream(&out_stream).ok()?;
            let out_len = GlobalSize(out_hmem);
            let out_ptr = GlobalLock(out_hmem);
            if out_ptr.is_null() || out_len == 0 {
                return None;
            }
            let data = std::slice::from_raw_parts(out_ptr.cast::<u8>(), out_len).to_vec();
            let _ = GlobalUnlock(out_hmem);
            data
        };

        Some((png_bytes, dib))
    })
}

fn copy_file_contents_action(target: &ExplorerTarget) {
    let Some(path) = target.selected.first() else {
        return;
    };
    let s = crate::i18n::active_language().strings();
    let subtitle = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let notify = |title: &str, is_error: bool| {
        crate::hash_toast::send(crate::hash_toast::ToastEvent::Notice {
            title: title.to_string(),
            subtitle: subtitle.clone(),
            is_error,
        });
    };

    let Ok(meta) = std::fs::metadata(path) else {
        notify(s.copy_contents_failed, true);
        return;
    };
    if !meta.is_file() {
        return;
    }

    let ext = file_ext_lower(path);
    let is_img_ext = is_image_extension(path);
    let file_len = meta.len();

    // Sniff magic bytes before imposing the smaller text limit so misnamed images still copy as images.
    let mut header = [0u8; 16];
    let head_len = std::fs::File::open(path)
        .ok()
        .and_then(|mut f| std::io::Read::read(&mut f, &mut header).ok())
        .unwrap_or(0);
    let head = &header[..head_len];
    let try_image = is_img_ext || looks_like_image_magic(head);

    let max_bytes = if try_image {
        MAX_COPY_IMAGE_BYTES
    } else {
        MAX_COPY_TEXT_BYTES
    };
    if file_len > max_bytes {
        notify(s.copy_contents_too_large, true);
        return;
    }

    let Ok(bytes) = std::fs::read(path) else {
        notify(s.copy_contents_failed, true);
        return;
    };

    if try_image {
        let is_png = is_png_magic(&bytes);
        if let Some((png_bytes, dib_bytes)) = decode_image_to_clipboard_formats(&bytes, is_png) {
            let png_fmt = register_clipboard_fmt("PNG");
            let mut formats: Vec<(u32, &[u8])> = Vec::with_capacity(2);
            if png_fmt != 0 {
                formats.push((png_fmt, &png_bytes));
            }
            formats.push((CF_DIB_FMT, &dib_bytes));
            if set_clipboard_formats(&formats) {
                notify(s.copy_contents_copied_image, false);
            } else {
                notify(s.copy_contents_failed, true);
            }
            return;
        }
        if is_img_ext {
            notify(s.copy_contents_failed, true);
            return;
        }
    }

    let Some(text) = decode_text_bytes(&bytes) else {
        notify(s.copy_contents_binary, true);
        return;
    };

    let wide_bytes = utf16_nul_bytes(&text);
    let mut owned_extra: Vec<(u32, Vec<u8>)> = Vec::new();
    match ext.as_str() {
        "html" | "htm" => {
            let fmt = register_clipboard_fmt("HTML Format");
            if fmt != 0 {
                owned_extra.push((fmt, format_cf_html(&text)));
            }
        }
        "rtf" => {
            let fmt = register_clipboard_fmt("Rich Text Format");
            if fmt != 0 {
                let mut rtf_bytes = bytes;
                if rtf_bytes.last() != Some(&0) {
                    rtf_bytes.push(0);
                }
                owned_extra.push((fmt, rtf_bytes));
            }
        }
        "csv" => {
            let fmt = register_clipboard_fmt("Csv");
            if fmt != 0 {
                let mut csv_bytes = text.as_bytes().to_vec();
                csv_bytes.push(0);
                owned_extra.push((fmt, csv_bytes));
            }
        }
        _ if ext == "svg"
            || (text.trim_start().starts_with("<svg")
                || (text.trim_start().starts_with("<?xml") && text.contains("<svg"))) =>
        {
            let fmt = register_clipboard_fmt("image/svg+xml");
            if fmt != 0 {
                owned_extra.push((fmt, text.as_bytes().to_vec()));
            }
        }
        _ => {}
    }

    let mut formats: Vec<(u32, &[u8])> = Vec::with_capacity(1 + owned_extra.len());
    for (fmt, buf) in &owned_extra {
        formats.push((*fmt, buf.as_slice()));
    }
    formats.push((CF_UNICODETEXT_FMT, &wide_bytes));

    if set_clipboard_formats(&formats) {
        notify(s.copy_contents_copied_text, false);
    } else {
        notify(s.copy_contents_failed, true);
    }
}

fn copy_paths_for_cmd(target: &ExplorerTarget, cmd: u32) {
    if let Some(text) = format_copy_paths(target, cmd) {
        set_clipboard_text(&text);
    }
}

fn copy_relative_targets(target: &ExplorerTarget) -> &[PathBuf] {
    if target.selected.is_empty() {
        std::slice::from_ref(&target.folder)
    } else {
        &target.selected
    }
}

fn component_key(comp: std::path::Component<'_>) -> String {
    comp.as_os_str().to_string_lossy().to_lowercase()
}

fn common_ancestor_dir(paths: &[PathBuf], is_bg_folder: bool) -> Option<PathBuf> {
    if paths.is_empty() {
        return None;
    }
    let parent_of = |p: &Path| -> Option<PathBuf> {
        p.parent()
            .filter(|par| !par.as_os_str().is_empty())
            .map(Path::to_path_buf)
    };
    let bases: Vec<PathBuf> = if is_bg_folder {
        vec![parent_of(&paths[0])?]
    } else {
        let mut out = Vec::with_capacity(paths.len());
        for p in paths {
            out.push(parent_of(p)?);
        }
        out
    };

    let first_comps: Vec<_> = bases[0].components().collect();
    if first_comps.is_empty()
        || !first_comps
            .iter()
            .any(|c| matches!(c, std::path::Component::RootDir))
    {
        return None;
    }
    let mut shared_len = first_comps.len();
    for other in &bases[1..] {
        let other_comps: Vec<_> = other.components().collect();
        let mut matched = 0;
        for (a, b) in first_comps.iter().take(shared_len).zip(other_comps.iter()) {
            if component_key(*a) == component_key(*b) {
                matched += 1;
            } else {
                break;
            }
        }
        shared_len = matched;
        if shared_len == 0 {
            return None;
        }
    }
    let mut common = PathBuf::new();
    for comp in first_comps.into_iter().take(shared_len) {
        common.push(comp.as_os_str());
    }
    if !common
        .components()
        .any(|c| matches!(c, std::path::Component::RootDir))
    {
        return None;
    }
    Some(common)
}

fn relative_ancestor_bases(target: &ExplorerTarget) -> (Vec<PathBuf>, bool) {
    let paths = copy_relative_targets(target);
    let Some(deepest) = common_ancestor_dir(paths, target.selected.is_empty()) else {
        return (Vec::new(), false);
    };
    let mut full: Vec<PathBuf> = deepest
        .ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect();
    full.reverse();
    if full.len() <= MAX_RELATIVE_ANCESTORS {
        (full, false)
    } else {
        let keep_tail = MAX_RELATIVE_ANCESTORS.saturating_sub(1);
        let tail_start = full.len() - keep_tail;
        let mut capped = Vec::with_capacity(MAX_RELATIVE_ANCESTORS);
        capped.push(full[0].clone());
        capped.extend(full[tail_start..].iter().cloned());
        (capped, true)
    }
}

fn relative_path_between(target: &Path, base_dir: &Path, forward_slashes: bool) -> String {
    let sep = if forward_slashes { "/" } else { "\\" };
    let t_comps: Vec<_> = target.components().collect();
    let b_comps: Vec<_> = base_dir.components().collect();

    let mut common = 0;
    for (a, b) in t_comps.iter().zip(b_comps.iter()) {
        if component_key(*a) == component_key(*b) {
            common += 1;
        } else {
            break;
        }
    }
    // Cross-drive or non-matching root: no relative path exists on Windows.
    if common == 0 {
        let s = target.to_string_lossy();
        return if forward_slashes {
            s.replace('\\', "/")
        } else {
            s.into_owned()
        };
    }

    let mut parts = Vec::new();
    for comp in &b_comps[common..] {
        if !matches!(
            comp,
            std::path::Component::RootDir | std::path::Component::CurDir
        ) {
            parts.push("..".to_string());
        }
    }
    for comp in &t_comps[common..] {
        if !matches!(
            comp,
            std::path::Component::RootDir | std::path::Component::CurDir
        ) {
            parts.push(comp.as_os_str().to_string_lossy().into_owned());
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join(sep)
    }
}

fn format_relative_paths(
    paths: &[PathBuf],
    base_dir: &Path,
    forward_slashes: bool,
) -> Option<String> {
    let lines: Vec<String> = paths
        .iter()
        .map(|p| relative_path_between(p, base_dir, forward_slashes))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

fn format_relative_preview(
    paths: &[PathBuf],
    base_dir: &Path,
    forward_slashes: bool,
) -> String {
    let sep = if forward_slashes { '/' } else { '\\' };
    let first = relative_path_between(&paths[0], base_dir, forward_slashes);
    let shortened = if first.chars().count() <= RELATIVE_PREVIEW_MAX_CHARS {
        first
    } else {
        let parts: Vec<&str> = first.split(sep).collect();
        if parts.len() >= 3 {
            let head = parts[0];
            let tail_two = format!("{}{sep}{}", parts[parts.len() - 2], parts[parts.len() - 1]);
            let with_two = format!("{head}{sep}…{sep}{tail_two}");
            if with_two.chars().count() <= RELATIVE_PREVIEW_MAX_CHARS {
                with_two
            } else {
                format!("{head}{sep}…{sep}{}", parts[parts.len() - 1])
            }
        } else {
            let chars: Vec<char> = first.chars().collect();
            let keep = RELATIVE_PREVIEW_MAX_CHARS.saturating_sub(1);
            let head_len = keep / 3;
            let tail_len = keep - head_len;
            let head: String = chars[..head_len].iter().collect();
            let tail: String = chars[chars.len() - tail_len..].iter().collect();
            format!("{head}…{tail}")
        }
    };
    if paths.len() > 1 {
        format!("{shortened} (+{})", paths.len() - 1)
    } else {
        shortened
    }
}

fn is_local_drive_for_git_probe(root: &Path) -> bool {
    let s = root.to_string_lossy();
    // Skip UNC paths (`\\server\share`) and verbatim UNC (`\\?\UNC\...`).
    if (s.starts_with(r"\\") && !s.starts_with(r"\\?\"))
        || s.to_ascii_lowercase().starts_with(r"\\?\unc\")
    {
        return false;
    }
    let mut normalized = s.into_owned();
    if !normalized.ends_with('\\') {
        normalized.push('\\');
    }
    let wide = wide_null(&normalized);
    // DRIVE_REMOVABLE = 2, DRIVE_FIXED = 3, DRIVE_RAMDISK = 6.
    matches!(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) }, 2 | 3 | 6)
}

fn ancestor_display_name(dir: &Path, is_root: bool) -> String {
    if is_root {
        let s = dir.to_string_lossy().into_owned();
        if s.starts_with(r"\\") {
            s.trim_end_matches('\\').to_string()
        } else {
            s
        }
    } else {
        dir.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| dir.to_string_lossy().into_owned())
    }
}

fn build_copy_relative_submenu_inner(
    target: &ExplorerTarget,
    default_fmt: crate::config::CopyPathFormat,
    probe_git: bool,
) -> Option<MenuEntry> {
    let (ancestors, truncated) = relative_ancestor_bases(target);
    if ancestors.is_empty() {
        return None;
    }
    let paths = copy_relative_targets(target);
    let forward_slashes = matches!(default_fmt, crate::config::CopyPathFormat::ForwardSlashes);
    let allow_git = probe_git && is_local_drive_for_git_probe(&ancestors[0]);
    let s = crate::i18n::active_language().strings();

    let mut children = Vec::with_capacity(ancestors.len() + 5);
    children.push(MenuEntry::Item {
        id: CMD_COPY_RELATIVE_HEADER,
        label: s.copy_relative_header_base.into(),
        shortcut: Some(s.copy_relative_header_preview.into()),
        disabled: true,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    });
    children.push(MenuEntry::Separator);

    let last_idx = ancestors.len() - 1;
    for (idx, dir) in ancestors.iter().enumerate() {
        if truncated && idx == 1 {
            children.push(MenuEntry::Item {
                id: 0,
                label: "…".into(),
                shortcut: None,
                disabled: true,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("ellipsis".into())),
                mnemonic: None,
            });
        }
        let is_root = idx == 0;
        let is_git = allow_git && dir.join(".git").exists();
        let mut label = ancestor_display_name(dir, is_root);
        if is_git {
            label.push_str(" (.git)");
        }
        let icon_name = if is_git {
            "star"
        } else if idx == last_idx {
            "folder-open"
        } else {
            "folder"
        };
        let preview = format_relative_preview(paths, dir, forward_slashes);
        // Build directly without parse_menu_label so folder names containing `&` stay intact.
        children.push(MenuEntry::Item {
            id: CMD_COPY_RELATIVE_BASE + idx as u32,
            label,
            shortcut: Some(preview),
            disabled: false,
            checked: false,
            radio: false,
            icon: Some(MenuIcon::Named(icon_name.into())),
            mnemonic: None,
        });
    }

    children.push(MenuEntry::Separator);
    children.push(item(
        CMD_COPY_RELATIVE_PICK,
        s.copy_relative_pick,
        None,
        false,
        "folder-plus",
    ));

    Some(MenuEntry::Submenu {
        label: s.menu_copy_relative_path.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("folder-open".into())),
        mnemonic: None,
        children,
    })
}

fn copy_relative_for_index(target: &ExplorerTarget, id: u32) {
    let idx = (id - CMD_COPY_RELATIVE_BASE) as usize;
    let (ancestors, _) = relative_ancestor_bases(target);
    let Some(base_dir) = ancestors.get(idx) else {
        return;
    };
    let forward_slashes = matches!(
        active_copy_path_default(),
        crate::config::CopyPathFormat::ForwardSlashes
    );
    if let Some(text) = format_relative_paths(copy_relative_targets(target), base_dir, forward_slashes)
    {
        set_clipboard_text(&text);
    }
}

fn pick_and_copy_relative_path(target: &ExplorerTarget) {
    let paths = copy_relative_targets(target).to_vec();
    let initial = common_ancestor_dir(&paths, target.selected.is_empty())
        .unwrap_or_else(|| target.folder.clone());
    let owner_hwnd = target.top_hwnd;
    let forward_slashes = matches!(
        active_copy_path_default(),
        crate::config::CopyPathFormat::ForwardSlashes
    );
    let title = crate::i18n::active_language()
        .strings()
        .copy_relative_pick_title
        .to_string();

    std::thread::spawn(move || {
        if let Some(picked) =
            crate::installer::ops::pick_folder_dialog(owner_hwnd, &title, Some(&initial))
            && let Some(text) = format_relative_paths(&paths, &picked, forward_slashes)
        {
            set_clipboard_text(&text);
        }
    });
}

fn resolve_shortcut_target(lnk_path: &Path) -> Option<String> {
    with_com_sta(|| unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let wide = wide_null(&lnk_path.to_string_lossy());
        persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let resolved = String::from_utf16_lossy(&buf[..len]);
        (!resolved.is_empty()).then_some(resolved)
    })
}

pub(crate) fn set_clipboard_formats(formats: &[(u32, &[u8])]) -> bool {
    if formats.is_empty() {
        return false;
    }
    unsafe {
        let mut opened = false;
        for attempt in 0..4 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            if attempt < 3 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if !opened {
            return false;
        }
        let _ = EmptyClipboard();
        let mut ok = false;
        for &(fmt, data) in formats {
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, data.len()) {
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    if !data.is_empty() {
                        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u8>(), data.len());
                    }
                    let _ = GlobalUnlock(hmem);
                    if SetClipboardData(fmt, Some(HANDLE(hmem.0))).is_ok() {
                        ok = true;
                    } else {
                        let _ = GlobalFree(Some(hmem));
                    }
                } else {
                    let _ = GlobalFree(Some(hmem));
                }
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

pub(crate) fn set_clipboard_text(text: &str) {
    let wide = utf16_nul_bytes(text);
    set_clipboard_formats(&[(CF_UNICODETEXT_FMT, &wide)]);
}

pub(crate) fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn extract_path_icon(path: &Path) -> Option<MenuIcon> {
    let wide = wide_null(&path.to_string_lossy());
    let mut info = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&raw mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        )
    };
    if res == 0 || info.hIcon.is_invalid() {
        return None;
    }
    let ico = hicon_to_ico(info.hIcon);
    let _ = unsafe { DestroyIcon(info.hIcon) };
    ico.map(MenuIcon::Ico)
}

pub(crate) fn hicon_to_ico(hicon: HICON) -> Option<Vec<u8>> {
    let mut ii = ICONINFO::default();
    if unsafe { GetIconInfo(hicon, &raw mut ii) }.is_err() {
        return None;
    }
    let result = if !ii.hbmColor.is_invalid() {
        hbitmap_to_ico(ii.hbmColor)
    } else {
        None
    };
    if !ii.hbmColor.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(ii.hbmColor.0)) };
    }
    if !ii.hbmMask.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(ii.hbmMask.0)) };
    }
    result
}

// ───────────────────── Thread 1: Fast Explorer Resolver STA ─────────────────────

fn resolve_sta_loop(rx: mpsc::Receiver<ResolveJob>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut shell_windows = create_shell_windows();
    let mut desktop_wallpaper: Option<IDesktopWallpaper> =
        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok();

    while let Ok(job) = rx.recv() {
        match job {
            ResolveJob::Resolve {
                defview_hwnd,
                top_hwnd,
                source_hwnd,
                lparam,
                is_desktop,
                reply,
            } => {
                let mut outcome = shell_windows
                    .as_ref()
                    .map(|sw| {
                        resolve_via_shell_windows(
                            sw,
                            desktop_wallpaper.as_ref(),
                            defview_hwnd,
                            top_hwnd,
                            source_hwnd,
                            lparam,
                            is_desktop,
                        )
                    })
                    .unwrap_or(ResolveOutcome::Stale);

                // If Explorer restarted, IShellWindows proxy goes stale; reconnect once.
                // Skip reconnecting for confirmed virtual folders (Recycle Bin, This PC, etc.).
                if matches!(outcome, ResolveOutcome::Stale) {
                    shell_windows = create_shell_windows();
                    desktop_wallpaper =
                        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok();
                    outcome = shell_windows
                        .as_ref()
                        .map(|sw| {
                            resolve_via_shell_windows(
                                sw,
                                desktop_wallpaper.as_ref(),
                                defview_hwnd,
                                top_hwnd,
                                source_hwnd,
                                lparam,
                                is_desktop,
                            )
                        })
                        .unwrap_or(ResolveOutcome::Stale);
                }

                let resolved = match outcome {
                    ResolveOutcome::Resolved(t) => Some(t),
                    ResolveOutcome::VirtualFallback | ResolveOutcome::Stale => None,
                };
                let can_paste = unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_ok();
                let _ = reply.send(resolved.map(|t| (t, can_paste)));
            }
            ResolveJob::ApplyView { target, cmd } => {
                let ok = shell_windows
                    .as_ref()
                    .is_some_and(|sw| apply_folder_view_cmd(sw, &target, cmd));
                if !ok {
                    shell_windows = create_shell_windows();
                    if let Some(sw) = shell_windows.as_ref() {
                        let _ = apply_folder_view_cmd(sw, &target, cmd);
                    }
                }
            }
            ResolveJob::SelectAndRename { target, path } => {
                if let Some(sw) = shell_windows.as_ref() {
                    select_and_rename_in_view(sw, &target, &path);
                }
            }
        }
    }

    drop(desktop_wallpaper);
    drop(shell_windows);
    unsafe { CoUninitialize() };
}

fn create_shell_windows() -> Option<IShellWindows> {
    unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }.ok()
}

const RECYCLE_BIN_PARSING_NAME: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

enum ResolveOutcome {
    Resolved(ExplorerTarget),
    VirtualFallback,
    Stale,
}

fn is_recycle_bin_parsing_name(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(RECYCLE_BIN_PARSING_NAME)
}

fn pidl_is_recycle_bin(pidl: *const ITEMIDLIST) -> bool {
    if pidl.is_null() {
        return false;
    }
    let Ok(item) = (unsafe { SHCreateItemFromIDList::<IShellItem>(pidl) }) else {
        return false;
    };
    let Ok(pwstr) = (unsafe { item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }) else {
        return false;
    };
    let name = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    name.as_deref().is_some_and(is_recycle_bin_parsing_name)
}

fn resolve_via_shell_windows(
    sw: &IShellWindows,
    wallpaper: Option<&IDesktopWallpaper>,
    defview_hwnd: isize,
    top_hwnd: isize,
    source_hwnd: isize,
    lparam: isize,
    is_desktop: bool,
) -> ResolveOutcome {
    let view = if is_desktop {
        find_desktop_folder_view(sw)
    } else {
        find_tab_folder_view(sw, HWND(defview_hwnd as *mut _))
    };
    let Some(view) = view else {
        return ResolveOutcome::Stale;
    };

    let Ok(folder_persist) = (unsafe { view.GetFolder::<IPersistFolder2>() }) else {
        return ResolveOutcome::Stale;
    };
    let Ok(folder_pidl) = (unsafe { folder_persist.GetCurFolder() }) else {
        return ResolveOutcome::Stale;
    };
    let is_recycle_bin = pidl_is_recycle_bin(folder_pidl);
    let folder_path = if is_recycle_bin {
        None
    } else {
        pidl_to_fs_path(folder_pidl)
    };
    unsafe { CoTaskMemFree(Some(folder_pidl.cast())) };
    // Deleted items inside Recycle Bin still expose a `$RECYCLE.BIN\$R...` filesystem path,
    // so always fall back to Explorer's native Recycle Bin context menu (Restore / Empty).
    if is_recycle_bin {
        return ResolveOutcome::VirtualFallback;
    }

    let mut selected = Vec::new();
    if let Ok(items) = unsafe { view.Items::<IShellItemArray>(SVGIO_SELECTION) } {
        let count = unsafe { items.GetCount() }.unwrap_or(0);
        for i in 0..count {
            let Ok(shell_item) = (unsafe { items.GetItemAt(i) }) else {
                return ResolveOutcome::VirtualFallback;
            };
            // Any virtual item (e.g. Recycle Bin / This PC icon on Desktop) triggers classic fallback.
            let Some(path) = shell_item_fs_path(&shell_item) else {
                return ResolveOutcome::VirtualFallback;
            };
            selected.push(path);
        }
    }

    // Virtual containers (This PC, Home, Search Results) have no filesystem folder path: empty
    // space falls back to Explorer's classic menu, while selected real items (drives like `C:\`
    // in This PC, or files/folders in Home) use the fast instant path.
    let folder = match folder_path {
        Some(f) => f,
        None => {
            let Some(first) = selected.first() else {
                return ResolveOutcome::VirtualFallback;
            };
            first.parent().unwrap_or(first).to_path_buf()
        }
    };

    let mut snapshot = ViewSnapshot::default();
    if selected.is_empty() {
        let mut vm = FOLDERVIEWMODE::default();
        let mut icon_sz = 0i32;
        if unsafe { view.GetViewModeAndIconSize(&raw mut vm, &raw mut icon_sz) }.is_ok() {
            snapshot.view_mode = Some((vm.0, icon_sz));
        }
        snapshot.folder_flags = unsafe { view.GetCurrentFolderFlags() }.unwrap_or(0);
        let mut cols = [SORTCOLUMN::default(); 1];
        if unsafe { view.GetSortColumns(&mut cols) }.is_ok() && cols[0].propkey.pid != 0 {
            snapshot.sort_col = Some((cols[0].propkey, cols[0].direction.0));
        }
        if is_desktop && let Some(wp) = wallpaper {
            snapshot.has_slideshow = unsafe { wp.GetStatus() }
                .map(|s| (s.0 & DSS_SLIDESHOW.0) != 0)
                .unwrap_or(false);
        }
    } else if let Some(first) = selected.first() {
        snapshot.open_icon = extract_path_icon(first);
    }

    ResolveOutcome::Resolved(ExplorerTarget {
        folder,
        selected,
        is_desktop,
        defview_hwnd,
        top_hwnd,
        source_hwnd,
        lparam,
        view: snapshot,
    })
}

fn select_and_rename_in_view(sw: &IShellWindows, target: &ExplorerTarget, path: &Path) {
    let Some(shell_view) = (if target.is_desktop {
        find_desktop_shell_view(sw)
    } else {
        find_tab_shell_view(sw, HWND(target.defview_hwnd as *mut _))
    }) else {
        send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        return;
    };
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    let Some(full_pidl) = parse_pidl(path) else {
        return;
    };
    let child = il_find_last_id(full_pidl.ptr);
    if child.is_null() {
        return;
    }
    let flags = (SVSI_SELECT.0
        | SVSI_DESELECTOTHERS.0
        | SVSI_ENSUREVISIBLE.0
        | SVSI_FOCUSED.0
        | SVSI_EDIT.0) as u32;
    // Explorer processes SHCNE_CREATE asynchronously; retry briefly so inline rename catches the new row.
    for _ in 0..20 {
        if unsafe { shell_view.SelectItem(child, flags) }.is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

fn apply_folder_view_cmd(sw: &IShellWindows, target: &ExplorerTarget, cmd: u32) -> bool {
    let Some(view) = (if target.is_desktop {
        find_desktop_folder_view(sw)
    } else {
        find_tab_folder_view(sw, HWND(target.defview_hwnd as *mut _))
    }) else {
        return false;
    };

    unsafe {
        match cmd {
            CMD_VIEW_EXTRA_LARGE => view.SetViewModeAndIconSize(FVM_ICON, 256).is_ok(),
            CMD_VIEW_LARGE => view.SetViewModeAndIconSize(FVM_ICON, 96).is_ok(),
            CMD_VIEW_MEDIUM => view.SetViewModeAndIconSize(FVM_ICON, 48).is_ok(),
            CMD_VIEW_SMALL => {
                if target.is_desktop {
                    view.SetViewModeAndIconSize(FVM_ICON, 32).is_ok()
                } else {
                    view.SetViewModeAndIconSize(FVM_SMALLICON, 16).is_ok()
                }
            }
            CMD_VIEW_LIST => view.SetViewModeAndIconSize(FVM_LIST, 16).is_ok(),
            CMD_VIEW_DETAILS => view.SetViewModeAndIconSize(FVM_DETAILS, 16).is_ok(),
            CMD_VIEW_TILES => view.SetViewModeAndIconSize(FVM_TILE, 48).is_ok(),
            CMD_VIEW_CONTENT => view.SetViewModeAndIconSize(FVM_CONTENT, 32).is_ok(),
            CMD_VIEW_AUTO_ARRANGE => toggle_folder_flag(&view, FWF_AUTOARRANGE.0 as u32),
            CMD_VIEW_ALIGN_GRID => toggle_folder_flag(&view, FWF_SNAPTOGRID.0 as u32),
            CMD_VIEW_SHOW_DESKTOP_ICONS => toggle_folder_flag(&view, FWF_NOICONS.0 as u32),
            CMD_SORT_NAME | CMD_SORT_SIZE | CMD_SORT_TYPE | CMD_SORT_DATE => {
                let key = match cmd {
                    CMD_SORT_SIZE => PKEY_SIZE,
                    CMD_SORT_TYPE => PKEY_ITEM_TYPE_TEXT,
                    CMD_SORT_DATE => PKEY_DATE_MODIFIED,
                    _ => PKEY_ITEM_NAME_DISPLAY,
                };
                let mut cur = [SORTCOLUMN::default(); 1];
                let dir = if view.GetSortColumns(&mut cur).is_ok() && cur[0].propkey == key {
                    if cur[0].direction == SORT_ASCENDING {
                        SORT_DESCENDING
                    } else {
                        SORT_ASCENDING
                    }
                } else if cmd == CMD_SORT_DATE {
                    SORT_DESCENDING
                } else {
                    SORT_ASCENDING
                };
                view.SetSortColumns(&[SORTCOLUMN {
                    propkey: key,
                    direction: dir,
                }])
                .is_ok()
            }
            CMD_SORT_ASC | CMD_SORT_DESC => {
                let mut cur = [SORTCOLUMN::default(); 1];
                let key = if view.GetSortColumns(&mut cur).is_ok() && cur[0].propkey.pid != 0 {
                    cur[0].propkey
                } else {
                    PKEY_ITEM_NAME_DISPLAY
                };
                let dir = if cmd == CMD_SORT_DESC {
                    SORT_DESCENDING
                } else {
                    SORT_ASCENDING
                };
                view.SetSortColumns(&[SORTCOLUMN {
                    propkey: key,
                    direction: dir,
                }])
                .is_ok()
            }
            CMD_SELECT_ALL..=CMD_SELECT_SAME_TYPE => apply_folder_selection_cmd(&view, target, cmd),
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SameTypeFilter {
    Folders,
    Extension(String),
    NoExtension,
}

fn same_type_filter(path: &Path, is_dir: bool) -> Option<SameTypeFilter> {
    path.parent()?;
    if is_dir {
        return Some(SameTypeFilter::Folders);
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
    {
        Some(ext) => Some(SameTypeFilter::Extension(ext.to_ascii_lowercase())),
        None => Some(SameTypeFilter::NoExtension),
    }
}

fn matches_same_type(is_folder: bool, name: &str, filter: &SameTypeFilter) -> bool {
    match filter {
        SameTypeFilter::Folders => is_folder,
        SameTypeFilter::Extension(ext) => {
            !is_folder
                && Path::new(name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        }
        SameTypeFilter::NoExtension => !is_folder && Path::new(name).extension().is_none(),
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct FileAttrSummary {
    inspected: usize,
    all_mask: u32,
    file_count: usize,
    total_file_bytes: u64,
    single_created: Option<FILETIME>,
    single_modified: Option<FILETIME>,
    single_accessed: Option<FILETIME>,
}

fn read_file_attr_data(path: &Path) -> Option<WIN32_FILE_ATTRIBUTE_DATA> {
    let wide = wide_null(&path.to_string_lossy());
    let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
    unsafe {
        GetFileAttributesExW(
            PCWSTR(wide.as_ptr()),
            GetFileExInfoStandard,
            (&raw mut data).cast(),
        )
        .ok()?;
    }
    Some(data)
}

fn inspect_file_attrs(selected: &[PathBuf]) -> FileAttrSummary {
    if selected.is_empty() || selected.len() > MAX_ATTR_INSPECT {
        return FileAttrSummary::default();
    }
    let mut summary = FileAttrSummary {
        all_mask: u32::MAX,
        ..Default::default()
    };
    for (idx, path) in selected.iter().enumerate() {
        let Some(data) = read_file_attr_data(path) else {
            continue;
        };
        summary.inspected += 1;
        summary.all_mask &= data.dwFileAttributes;
        if (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) == 0 {
            summary.file_count += 1;
            let bytes = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
            summary.total_file_bytes = summary.total_file_bytes.saturating_add(bytes);
        }
        if idx == 0 && selected.len() == 1 {
            summary.single_created = Some(data.ftCreationTime);
            summary.single_modified = Some(data.ftLastWriteTime);
            summary.single_accessed = Some(data.ftLastAccessTime);
        }
    }
    if summary.inspected == 0 {
        summary.all_mask = 0;
    }
    summary
}

fn format_filetime_local(ft: FILETIME) -> Option<String> {
    if ft.dwLowDateTime == 0 && ft.dwHighDateTime == 0 {
        return None;
    }
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&ft, &raw mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &raw mut local).ok()?;
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond
    ))
}

fn format_bytes_with_commas(bytes: u64) -> String {
    let digits = bytes.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

fn format_size_clipboard(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} bytes", format_bytes_with_commas(bytes))
    } else {
        format!(
            "{} ({} bytes)",
            format_file_size(bytes),
            format_bytes_with_commas(bytes)
        )
    }
}

fn next_toggled_attr(all_have_flag: bool, current: u32, flag: u32) -> u32 {
    if all_have_flag {
        current & !flag
    } else {
        current | flag
    }
}

fn build_file_attrs_submenu_from_summary(
    selected: &[PathBuf],
    opts: FileAttrOptions,
    summary: FileAttrSummary,
) -> Option<MenuEntry> {
    if !opts.enabled || selected.is_empty() || selected.iter().any(|p| p.parent().is_none()) {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    let has_flag = |flag: u32| summary.inspected > 0 && (summary.all_mask & flag) != 0;

    let mut children = vec![
        view_item(
            CMD_ATTR_HIDDEN,
            s.menu_attr_hidden,
            None,
            has_flag(FILE_ATTRIBUTE_HIDDEN.0),
            false,
            "sliders-horizontal",
        ),
        view_item(
            CMD_ATTR_SYSTEM,
            s.menu_attr_system,
            None,
            has_flag(FILE_ATTRIBUTE_SYSTEM.0),
            false,
            "important",
        ),
        view_item(
            CMD_ATTR_READONLY,
            s.menu_attr_readonly,
            None,
            has_flag(FILE_ATTRIBUTE_READONLY.0),
            false,
            "file",
        ),
        view_item(
            CMD_ATTR_ARCHIVE,
            s.menu_attr_archive,
            None,
            has_flag(FILE_ATTRIBUTE_ARCHIVE.0),
            false,
            "folder-archive",
        ),
    ];

    let mut info_rows = Vec::new();
    if opts.size && summary.file_count > 0 {
        let label = if selected.len() == 1 {
            s.menu_attr_size.to_string()
        } else {
            s.menu_attr_files_size_tpl
                .replace("{count}", &summary.file_count.to_string())
        };
        info_rows.push(item(
            CMD_ATTR_COPY_SIZE,
            &label,
            Some(&format_file_size(summary.total_file_bytes)),
            false,
            "file-text",
        ));
    }
    if opts.dates && selected.len() == 1 {
        if let Some(created) = summary.single_created.and_then(format_filetime_local) {
            info_rows.push(item(
                CMD_ATTR_COPY_CREATED,
                s.menu_attr_created,
                Some(&created),
                false,
                "clock",
            ));
        }
        if let Some(modified) = summary.single_modified.and_then(format_filetime_local) {
            info_rows.push(item(
                CMD_ATTR_COPY_MODIFIED,
                s.menu_attr_modified,
                Some(&modified),
                false,
                "clock",
            ));
        }
        if let Some(accessed) = summary.single_accessed.and_then(format_filetime_local) {
            info_rows.push(item(
                CMD_ATTR_COPY_ACCESSED,
                s.menu_attr_accessed,
                Some(&accessed),
                false,
                "clock",
            ));
        }
    }
    if !info_rows.is_empty() {
        children.push(MenuEntry::Separator);
        children.extend(info_rows);
    }

    if opts.touch {
        children.push(MenuEntry::Separator);
        children.push(item(
            CMD_ATTR_TOUCH,
            s.menu_attr_touch,
            None,
            false,
            "refresh-cw",
        ));
    }

    Some(MenuEntry::Submenu {
        label: s.menu_attr_submenu.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("sliders-horizontal".into())),
        mnemonic: None,
        children,
    })
}

fn append_file_attrs_submenu(
    entries: &mut Vec<MenuEntry>,
    selected: &[PathBuf],
    opts: FileAttrOptions,
) {
    if !opts.enabled || selected.is_empty() || selected.iter().any(|p| p.parent().is_none()) {
        return;
    }
    let summary = inspect_file_attrs(selected);
    if let Some(submenu) = build_file_attrs_submenu_from_summary(selected, opts, summary) {
        entries.push(submenu);
    }
}

fn toggle_file_attribute_paths(paths: &[PathBuf], flag: u32) -> usize {
    let mut current: Vec<(Vec<u16>, u32)> = Vec::with_capacity(paths.len());
    let mut all_have = true;
    for path in paths {
        let wide = wide_null(&path.to_string_lossy());
        let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
        let ok = unsafe {
            GetFileAttributesExW(
                PCWSTR(wide.as_ptr()),
                GetFileExInfoStandard,
                (&raw mut data).cast(),
            )
            .is_ok()
        };
        if !ok {
            continue;
        }
        if (data.dwFileAttributes & flag) == 0 {
            all_have = false;
        }
        current.push((wide, data.dwFileAttributes));
    }
    if current.is_empty() {
        return 0;
    }
    let mut updated = 0usize;
    for (wide, attrs) in current {
        let next = next_toggled_attr(all_have, attrs, flag);
        if next != attrs
            && unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(next)) }
                .is_ok()
        {
            updated += 1;
        }
    }
    updated
}

fn notify_paths_changed(paths: &[PathBuf], event: windows::Win32::UI::Shell::SHCNE_ID) {
    for path in paths.iter().take(MAX_ATTR_INSPECT) {
        let wide = wide_null(&path.to_string_lossy());
        unsafe {
            SHChangeNotify(event, SHCNF_PATHW, Some(wide.as_ptr().cast()), None);
        }
    }
}

fn toggle_file_attribute(target: &ExplorerTarget, flag: u32) {
    if toggle_file_attribute_paths(&target.selected, flag) > 0 {
        if target.selected.len() <= MAX_ATTR_INSPECT {
            notify_paths_changed(&target.selected, SHCNE_ATTRIBUTES);
        } else {
            send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        }
    }
}

fn touch_modified_paths(paths: &[PathBuf]) -> usize {
    let now = unsafe { GetSystemTimeAsFileTime() };
    let mut updated = 0usize;
    for path in paths {
        let wide = wide_null(&path.to_string_lossy());
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_WRITE_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )
        };
        let Ok(handle) = handle else {
            continue;
        };
        if unsafe { SetFileTime(handle, None, None, Some(&now)) }.is_ok() {
            updated += 1;
        }
        let _ = unsafe { CloseHandle(handle) };
    }
    updated
}

fn touch_selected_modified(target: &ExplorerTarget) {
    if touch_modified_paths(&target.selected) > 0 {
        if target.selected.len() <= MAX_ATTR_INSPECT {
            notify_paths_changed(&target.selected, SHCNE_UPDATEITEM);
        } else {
            send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        }
    }
}

fn copy_file_timestamp(target: &ExplorerTarget, cmd: u32) {
    let Some(path) = target.selected.first() else {
        return;
    };
    let Some(data) = read_file_attr_data(path) else {
        return;
    };
    let ft = match cmd {
        CMD_ATTR_COPY_CREATED => data.ftCreationTime,
        CMD_ATTR_COPY_MODIFIED => data.ftLastWriteTime,
        CMD_ATTR_COPY_ACCESSED => data.ftLastAccessTime,
        _ => return,
    };
    if let Some(formatted) = format_filetime_local(ft) {
        set_clipboard_text(&formatted);
    }
}

fn copy_selected_size(target: &ExplorerTarget) {
    let summary = inspect_file_attrs(&target.selected);
    if summary.file_count > 0 {
        set_clipboard_text(&format_size_clipboard(summary.total_file_bytes));
    }
}

fn create_quick_blank_file(target: &ExplorerTarget, backend: &ShellBackend, ext: &str) {
    let stem = format!("New {}", ext.trim_start_matches('.').to_uppercase());
    if let Some(created) = crate::shell_new::create_blank_file(&target.folder, &stem, ext) {
        backend.select_and_rename(target.clone(), created);
    } else {
        send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
    }
}

pub fn append_quick_new_templates_if_enabled(children: &mut Vec<MenuEntry>) {
    let opts = QuickUtilOptions::from_bits(EXTRA_QUICK_UTILS.load(Ordering::Acquire));
    if !opts.enabled || !opts.new_templates {
        return;
    }
    if children
        .iter()
        .any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_DATED_FOLDER, .. }))
    {
        return;
    }
    let direct_new = crate::shell_new::cached_or_refresh();
    append_quick_new_templates(children, &direct_new.types);
}

fn append_quick_new_templates(children: &mut Vec<MenuEntry>, existing: &[crate::shell_new::NewType]) {
    let s = crate::i18n::active_language().strings();
    let has_ext = |ext: &str| existing.iter().any(|t| t.ext.eq_ignore_ascii_case(ext));
    let mut extras = vec![item(
        CMD_NEW_DATED_FOLDER,
        s.menu_util_dated_folder,
        Some(&crate::shell_new::today_ymd()),
        false,
        "folder-plus",
    )];
    for (id, ext, label) in [
        (CMD_NEW_BLANK_TXT, ".txt", s.menu_util_new_txt),
        (CMD_NEW_BLANK_JSON, ".json", s.menu_util_new_json),
        (CMD_NEW_BLANK_XML, ".xml", s.menu_util_new_xml),
        (CMD_NEW_BLANK_HTML, ".html", s.menu_util_new_html),
    ] {
        if !has_ext(ext) {
            extras.push(item(id, label, Some(ext), false, "file-text"));
        }
    }
    if !extras.is_empty() {
        children.push(MenuEntry::Separator);
        children.extend(extras);
    }
}

fn is_com_library_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("ocx"))
}

fn all_com_libraries(paths: &[PathBuf]) -> bool {
    !paths.is_empty()
        && paths
            .iter()
            .take(MAX_ATTR_INSPECT)
            .all(|p| is_com_library_path(p) && p.is_file())
}

fn append_quick_util_item_entries(
    entries: &mut Vec<MenuEntry>,
    selected: &[PathBuf],
    opts: QuickUtilOptions,
) {
    if !opts.enabled || selected.is_empty() || selected.iter().any(|p| p.parent().is_none()) {
        return;
    }
    let s = crate::i18n::active_language().strings();
    if opts.change_ext && selected.iter().take(MAX_ATTR_INSPECT).any(|p| p.is_file()) {
        entries.push(item(
            CMD_CHANGE_EXT,
            s.menu_util_change_ext,
            None,
            false,
            "pencil",
        ));
    }
    if opts.reg_dll && all_com_libraries(selected) {
        entries.push(item(
            CMD_REG_DLL,
            s.menu_util_reg_dll,
            None,
            false,
            "settings",
        ));
        entries.push(item(
            CMD_UNREG_DLL,
            s.menu_util_unreg_dll,
            None,
            false,
            "ban",
        ));
    }
    if opts.unblock_file && selected.iter().take(MAX_ATTR_INSPECT).any(|p| is_file_blocked(p)) {
        entries.push(item(
            CMD_UNBLOCK_FILE,
            s.menu_util_unblock_file,
            None,
            false,
            "check",
        ));
    }
    if opts.take_ownership {
        entries.push(item(
            CMD_TAKE_OWNERSHIP,
            s.menu_util_take_ownership,
            None,
            false,
            "important",
        ));
    }
}

fn is_internet_zone_identifier(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        if let Some((key, val)) = line.trim().split_once('=')
            && key.trim().eq_ignore_ascii_case("ZoneId")
            && let Ok(zone_id) = val.trim().parse::<u32>()
        {
            return zone_id >= 3;
        }
    }
    false
}

fn is_file_blocked(path: &Path) -> bool {
    if path.parent().is_none() {
        return false;
    }
    let ads = format!("{}:Zone.Identifier", path.to_string_lossy());
    let ads_w = wide_null(&ads);
    let attrs = unsafe { GetFileAttributesW(PCWSTR(ads_w.as_ptr())) };
    if attrs == INVALID_FILE_ATTRIBUTES || !path.is_file() {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(&ads) else {
        return false;
    };
    let mut buf = [0u8; 512];
    let Ok(n) = std::io::Read::read(&mut file, &mut buf) else {
        return false;
    };
    is_internet_zone_identifier(&buf[..n])
}

fn unblock_file_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut unblocked = Vec::new();
    for path in paths {
        if !is_file_blocked(path) {
            continue;
        }
        let path_w = wide_null(&path.to_string_lossy());
        let ads_w = wide_null(&format!("{}:Zone.Identifier", path.to_string_lossy()));
        let orig_attrs = unsafe { GetFileAttributesW(PCWSTR(path_w.as_ptr())) };
        let was_readonly =
            orig_attrs != INVALID_FILE_ATTRIBUTES && (orig_attrs & FILE_ATTRIBUTE_READONLY.0) != 0;
        if was_readonly {
            let _ = unsafe {
                SetFileAttributesW(
                    PCWSTR(path_w.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(orig_attrs & !FILE_ATTRIBUTE_READONLY.0),
                )
            };
        }
        let deleted = unsafe { DeleteFileW(PCWSTR(ads_w.as_ptr())) }.is_ok();
        if was_readonly {
            let _ = unsafe {
                SetFileAttributesW(
                    PCWSTR(path_w.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(orig_attrs),
                )
            };
        }
        if deleted {
            unblocked.push(path.clone());
        }
    }
    unblocked
}

fn unblock_selected_files(target: &ExplorerTarget) {
    let unblocked = unblock_file_paths(&target.selected);
    if !unblocked.is_empty() {
        if unblocked.len() <= MAX_ATTR_INSPECT {
            notify_paths_changed(&unblocked, SHCNE_UPDATEITEM);
        } else {
            send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        }
    }
}

pub fn validate_extension_input(raw: &str) -> Result<String, ()> {
    let trimmed = raw.trim().trim_start_matches('.');
    if trimmed
        .chars()
        .any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
    {
        return Err(());
    }
    Ok(trimmed.to_string())
}

fn target_path_with_extension(path: &Path, clean_ext: &str) -> Option<PathBuf> {
    let _ = path.file_name()?;
    let stem = path.file_stem()?.to_string_lossy();
    let new_name = if clean_ext.is_empty() {
        stem.into_owned()
    } else {
        format!("{stem}.{clean_ext}")
    };
    let next = path.with_file_name(new_name);
    (next != path).then_some(next)
}

pub fn change_extension_paths(paths: &[PathBuf], clean_ext: &str) -> Vec<(PathBuf, PathBuf)> {
    let mut renamed = Vec::new();
    for path in paths {
        if !path.is_file() {
            continue;
        }
        let Some(next) = target_path_with_extension(path, clean_ext) else {
            continue;
        };
        // Never overwrite an existing file when changing extensions.
        if next.exists() {
            continue;
        }
        if std::fs::rename(path, &next).is_ok() {
            renamed.push((path.clone(), next));
        }
    }
    renamed
}

pub fn change_selected_extension(target: &ExplorerTarget, clean_ext: &str) {
    let renamed = change_extension_paths(&target.selected, clean_ext);
    if renamed.is_empty() {
        return;
    }
    if renamed.len() <= MAX_ATTR_INSPECT {
        for (old_path, new_path) in &renamed {
            let old_w = wide_null(&old_path.to_string_lossy());
            let new_w = wide_null(&new_path.to_string_lossy());
            unsafe {
                SHChangeNotify(
                    SHCNE_RENAMEITEM,
                    SHCNF_PATHW,
                    Some(old_w.as_ptr().cast()),
                    Some(new_w.as_ptr().cast()),
                );
            }
        }
    } else {
        send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
    }
}

fn open_folder_options() {
    let _ = std::process::Command::new("rundll32.exe")
        .arg("shell32.dll,Options_RunDLL")
        .arg("0")
        .spawn();
}

fn shell_exec_runas(program: PCWSTR, args: &str) {
    let args_w = wide_null(args);
    with_com_sta(|| unsafe {
        let _ = ShellExecuteW(
            None,
            w!("runas"),
            program,
            PCWSTR(args_w.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    });
}

fn build_take_ownership_args(paths: &[PathBuf]) -> Option<String> {
    let mut cmds = Vec::new();
    for path in paths {
        if path.parent().is_none() {
            continue;
        }
        let escaped = path.to_string_lossy().replace('"', "");
        if path.is_dir() {
            cmds.push(format!(
                "takeown /f \"{escaped}\" /a /r /d y && icacls \"{escaped}\" /grant *S-1-5-32-544:F /t /c"
            ));
        } else {
            cmds.push(format!(
                "takeown /f \"{escaped}\" /a && icacls \"{escaped}\" /grant *S-1-5-32-544:F /c"
            ));
        }
    }
    if cmds.is_empty() {
        return None;
    }
    Some(format!("/c \"({}) || pause\"", cmds.join(" & ")))
}

fn take_ownership_elevated(paths: &[PathBuf]) {
    if let Some(args) = build_take_ownership_args(paths) {
        shell_exec_runas(w!("cmd.exe"), &args);
    }
}

fn build_regsvr32_args(paths: &[PathBuf], unregister: bool) -> Option<String> {
    let quoted: Vec<String> = paths
        .iter()
        .filter(|p| is_com_library_path(p))
        .map(|p| format!("\"{}\"", p.to_string_lossy().replace('"', "")))
        .collect();
    if quoted.is_empty() {
        return None;
    }
    if unregister {
        Some(format!("/u {}", quoted.join(" ")))
    } else {
        Some(quoted.join(" "))
    }
}

fn regsvr32_elevated(paths: &[PathBuf], unregister: bool) {
    if let Some(args) = build_regsvr32_args(paths, unregister) {
        shell_exec_runas(w!("regsvr32.exe"), &args);
    }
}

fn append_quick_select_bg_entries(
    entries: &mut Vec<MenuEntry>,
    is_desktop: bool,
    opts: QuickSelectOptions,
) {
    if !opts.enabled || (is_desktop && !opts.desktop) {
        return;
    }
    // Right-clicking empty space clears selection first in Explorer/Desktop, so only Select all
    // makes sense on the background; Invert selection and Select none live on item menus.
    let s = crate::i18n::active_language().strings();
    entries.push(item(
        CMD_SELECT_ALL,
        s.menu_select_all,
        Some("Ctrl+A"),
        false,
        "rows-3",
    ));
    entries.push(MenuEntry::Separator);
}

fn append_quick_select_item_entries(
    entries: &mut Vec<MenuEntry>,
    single_target: Option<(&Path, bool)>,
    is_desktop: bool,
    opts: QuickSelectOptions,
) {
    if !opts.enabled || (is_desktop && !opts.desktop) {
        return;
    }
    let s = crate::i18n::active_language().strings();
    let mut items = Vec::with_capacity(4);
    if opts.same_type
        && let Some((path, is_dir)) = single_target
        && let Some(filter) = same_type_filter(path, is_dir)
    {
        let (label, icon) = match &filter {
            SameTypeFilter::Folders => (s.menu_select_all_folders.to_string(), "folder"),
            SameTypeFilter::Extension(ext) => (
                s.menu_select_ext_tpl.replace("{ext}", &format!(".{ext}")),
                "file-text",
            ),
            SameTypeFilter::NoExtension => (s.menu_select_no_ext.to_string(), "file-text"),
        };
        items.push(item(CMD_SELECT_SAME_TYPE, &label, None, false, icon));
    }
    items.push(item(
        CMD_SELECT_ALL,
        s.menu_select_all,
        Some("Ctrl+A"),
        false,
        "rows-3",
    ));
    items.push(item(
        CMD_SELECT_INVERT,
        s.menu_select_invert,
        None,
        false,
        "refresh-cw",
    ));
    items.push(item(CMD_SELECT_NONE, s.menu_select_none, None, false, "minus"));

    if opts.inline {
        entries.extend(items);
    } else {
        entries.push(MenuEntry::Submenu {
            label: s.menu_select_submenu.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("list".into())),
            mnemonic: None,
            children: items,
        });
    }
}

fn restore_view_focus(view: &IFolderView2, target: &ExplorerTarget) {
    let hwnd_raw = if target.top_hwnd != 0 {
        target.top_hwnd
    } else {
        target.defview_hwnd
    };
    if hwnd_raw != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(hwnd_raw as *mut _));
        }
    }
    // Activate the inner ShellView so Desktop/Explorer list items keep keyboard focus.
    if let Ok(sv) = view.cast::<IShellView>() {
        unsafe {
            let _ = sv.UIActivate(SVUIA_ACTIVATE_FOCUS.0 as u32);
        }
    }
}

fn apply_folder_selection_cmd(view: &IFolderView2, target: &ExplorerTarget, cmd: u32) -> bool {
    let count = unsafe { view.ItemCount(SVGIO_ALLVIEW) }.unwrap_or(0);
    if count <= 0 {
        return true;
    }
    let ok = match cmd {
        CMD_SELECT_ALL => {
            let mut pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(pidl) = unsafe { view.Item(i) } {
                    pidls.push(pidl);
                }
            }
            let ok = if pidls.is_empty() {
                true
            } else {
                unsafe {
                    view.SelectAndPositionItems(
                        pidls.len() as u32,
                        pidls.as_ptr() as *const *const ITEMIDLIST,
                        None,
                        SVSI_SELECT.0 as u32,
                    )
                }
                .is_ok()
            };
            for pidl in pidls {
                unsafe { CoTaskMemFree(Some(pidl.cast())) };
            }
            ok
        }
        CMD_SELECT_NONE => {
            for i in 0..count {
                if let Ok(pidl) = unsafe { view.Item(i) } {
                    if unsafe { view.GetSelectionState(pidl) }.unwrap_or(0) != 0 {
                        let _ = unsafe { view.SelectItem(i, SVSI_DESELECT.0 as u32) };
                    }
                    unsafe { CoTaskMemFree(Some(pidl.cast())) };
                }
            }
            true
        }
        CMD_SELECT_INVERT => {
            let mut to_select: Vec<*mut ITEMIDLIST> = Vec::new();
            let mut selected_indices: Vec<i32> = Vec::new();
            let mut all_pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(pidl) = unsafe { view.Item(i) } {
                    if unsafe { view.GetSelectionState(pidl) }.unwrap_or(0) == 0 {
                        to_select.push(pidl);
                    } else {
                        selected_indices.push(i);
                    }
                    all_pidls.push(pidl);
                }
            }
            // Never pass SVSI_DESELECTOTHERS to SelectAndPositionItems: Explorer applies it per
            // item in the array, leaving only the last item selected.
            for i in selected_indices {
                let _ = unsafe { view.SelectItem(i, SVSI_DESELECT.0 as u32) };
            }
            let ok = if to_select.is_empty() {
                true
            } else {
                unsafe {
                    view.SelectAndPositionItems(
                        to_select.len() as u32,
                        to_select.as_ptr() as *const *const ITEMIDLIST,
                        None,
                        SVSI_SELECT.0 as u32,
                    )
                }
                .is_ok()
            };
            for pidl in all_pidls {
                unsafe { CoTaskMemFree(Some(pidl.cast())) };
            }
            ok
        }
        CMD_SELECT_SAME_TYPE => {
            let Some(ref_path) = target.selected.first() else {
                return false;
            };
            let Some(filter) = same_type_filter(ref_path, ref_path.is_dir()) else {
                return false;
            };
            let Ok(folder) = (unsafe { view.GetFolder::<IShellFolder>() }) else {
                return false;
            };
            let mut matches: Vec<*mut ITEMIDLIST> = Vec::new();
            let mut deselect_indices: Vec<i32> = Vec::new();
            let mut all_pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(count as usize);
            let mut buf = [0u16; 512];
            for i in 0..count {
                let Ok(pidl) = (unsafe { view.Item(i) }) else {
                    continue;
                };
                all_pidls.push(pidl);
                let mut attrs = SFGAO_FOLDER.0;
                let is_folder = unsafe { folder.GetAttributesOf(&[pidl.cast_const()], &mut attrs) }
                    .is_ok()
                    && (attrs & SFGAO_FOLDER.0) != 0;
                let matched = match &filter {
                    SameTypeFilter::Folders => is_folder,
                    _ if is_folder => false,
                    _ => {
                        let mut strret = STRRET::default();
                        if unsafe {
                            folder.GetDisplayNameOf(
                                pidl.cast_const(),
                                SHGDNF(SHGDN_FORPARSING.0 | SHGDN_INFOLDER.0),
                                &mut strret,
                            )
                        }
                        .is_ok()
                            && unsafe { StrRetToBufW(&mut strret, Some(pidl.cast_const()), &mut buf) }
                                .is_ok()
                        {
                            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                            let name = String::from_utf16_lossy(&buf[..len]);
                            matches_same_type(is_folder, &name, &filter)
                        } else {
                            false
                        }
                    }
                };
                if matched {
                    matches.push(pidl);
                } else if unsafe { view.GetSelectionState(pidl) }.unwrap_or(0) != 0 {
                    deselect_indices.push(i);
                }
            }
            for i in deselect_indices {
                let _ = unsafe { view.SelectItem(i, SVSI_DESELECT.0 as u32) };
            }
            let ok = if matches.is_empty() {
                true
            } else {
                unsafe {
                    view.SelectAndPositionItems(
                        matches.len() as u32,
                        matches.as_ptr() as *const *const ITEMIDLIST,
                        None,
                        SVSI_SELECT.0 as u32,
                    )
                }
                .is_ok()
            };
            for pidl in all_pidls {
                unsafe { CoTaskMemFree(Some(pidl.cast())) };
            }
            ok
        }
        _ => false,
    };
    if ok {
        restore_view_focus(view, target);
    }
    ok
}

unsafe fn toggle_folder_flag(view: &IFolderView2, flag: u32) -> bool {
    let cur = unsafe { view.GetCurrentFolderFlags() }.unwrap_or(0);
    let next = if (cur & flag) != 0 { 0 } else { flag };
    unsafe { view.SetCurrentFolderFlags(flag, next) }.is_ok()
}

fn find_desktop_shell_view(sw: &IShellWindows) -> Option<windows::Win32::UI::Shell::IShellView> {
    let mut hwnd = 0i32;
    let loc = VARIANT::from(CSIDL_DESKTOP as i32);
    let empty = VARIANT::default();
    let disp = unsafe {
        sw.FindWindowSW(
            &loc,
            &empty,
            SWC_DESKTOP,
            &raw mut hwnd,
            SWFO_NEEDDISPATCH,
        )
    }
    .ok()?;
    let sp: IServiceProvider = disp.cast().ok()?;
    let browser: IShellBrowser = unsafe { sp.QueryService(&SID_STopLevelBrowser) }.ok()?;
    unsafe { browser.QueryActiveShellView() }.ok()
}

fn find_desktop_folder_view(sw: &IShellWindows) -> Option<IFolderView2> {
    find_desktop_shell_view(sw)?.cast::<IFolderView2>().ok()
}

fn find_tab_shell_view(
    sw: &IShellWindows,
    target_defview: HWND,
) -> Option<windows::Win32::UI::Shell::IShellView> {
    let count = unsafe { sw.Count() }.ok()?;
    for i in 0..count {
        let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
            continue;
        };
        let Ok(sp) = disp.cast::<IServiceProvider>() else {
            continue;
        };
        let Ok(browser) = (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) })
        else {
            continue;
        };
        let Ok(shell_view) = (unsafe { browser.QueryActiveShellView() }) else {
            continue;
        };
        if let Ok(view_hwnd) = unsafe { shell_view.GetWindow() }
            && view_hwnd == target_defview
        {
            return Some(shell_view);
        }
    }
    None
}

fn find_tab_folder_view(sw: &IShellWindows, target_defview: HWND) -> Option<IFolderView2> {
    find_tab_shell_view(sw, target_defview)?
        .cast::<IFolderView2>()
        .ok()
}

fn pidl_to_fs_path(pidl: *const ITEMIDLIST) -> Option<PathBuf> {
    if pidl.is_null() {
        return None;
    }
    let item: IShellItem = unsafe { SHCreateItemFromIDList(pidl) }.ok()?;
    shell_item_fs_path(&item)
}

fn shell_item_fs_path(item: &IShellItem) -> Option<PathBuf> {
    let pwstr = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    let path = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    path.filter(|s| !s.is_empty()).map(PathBuf::from)
}

// ────────────────── Thread 2: Background IContextMenu STA ──────────────────

pub(crate) struct ExtSession {
    pub(crate) seq: u64,
    cm: IContextMenu,
    hmenu: HMENU,
    top_hwnd: HWND,
    directory: PathBuf,
}

impl Drop for ExtSession {
    fn drop(&mut self) {
        if let Ok(with_site) = self.cm.cast::<IObjectWithSite>() {
            let _ = unsafe { with_site.SetSite(None) };
        }
        if !self.hmenu.is_invalid() {
            let _ = unsafe { DestroyMenu(self.hmenu) };
        }
    }
}

pub(crate) struct TaggedEntry {
    entry: MenuEntry,
    verb: Option<String>,
}

unsafe extern "system" fn ext_owner_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub(crate) fn create_ext_owner_window() -> HWND {
    let class = w!("LynxMenuExtMenuOwner");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(ext_owner_wndproc),
        lpszClassName: class,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&raw const wc);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
        .unwrap_or(HWND::default())
    }
}

pub(crate) fn pump_sta_messages() {
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }
}

pub(crate) fn build_classic_entries(
    target: &ExplorerTarget,
    can_paste: bool,
    tagged: &[TaggedEntry],
) -> Vec<MenuEntry> {
    let mut out = Vec::with_capacity(tagged.len() + 10);
    let is_bg = target.selected.is_empty();

    let has_tagged = |verb_match: &str, label_match: &str| {
        tagged.iter().any(|t| {
            t.verb.as_deref() == Some(verb_match)
                || match &t.entry {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        let norm = normalize_label(label);
                        norm == label_match
                            || (label_match == "undo" && crate::mui::is_undo_label(label))
                    }
                    MenuEntry::Separator => false,
                }
        })
    };

    let s = crate::i18n::active_language().strings();
    if is_bg {
        if !has_tagged("view", "view") {
            out.push(build_view_submenu(target, s));
            out.push(build_sort_submenu(target, s));
            out.push(item(CMD_REFRESH, s.menu_refresh, None, false, "refresh-cw"));
            out.push(MenuEntry::Separator);
        }
        if !has_tagged("paste", "paste") {
            out.push(item(
                CMD_PASTE,
                s.menu_paste,
                None,
                !can_paste,
                "clipboard-paste",
            ));
        }
        if !has_tagged("undo", "undo") {
            out.push(item(CMD_UNDO, s.menu_undo, Some("Ctrl+Z"), false, "undo-2"));
        }
    }

    let mut need_next_bg = is_bg
        && target.is_desktop
        && target.view.has_slideshow
        && !has_tagged("nextbackground", "next desktop background");

    let mut seen_labels: HashSet<String> = HashSet::new();
    for entry in &out {
        if let MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } = entry {
            let norm = normalize_label(label);
            if !norm.is_empty() {
                seen_labels.insert(norm);
            }
        }
    }

    for t in tagged {
        let norm = match &t.entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                normalize_label(label)
            }
            MenuEntry::Separator => String::new(),
        };
        if is_bg && target.is_desktop {
            let verb = t.verb.as_deref().unwrap_or("");
            // Desktop binds the filesystem Desktop folder; drop folder-only items Windows omits on Desktop.
            if norm == "give access to" || verb == "properties" || norm == "properties" {
                continue;
            }
            if need_next_bg && (verb == "new" || norm == "new") {
                while matches!(out.last(), Some(MenuEntry::Separator)) {
                    out.pop();
                }
                out.push(item(
                    CMD_NEXT_WALLPAPER,
                    s.menu_next_background,
                    None,
                    false,
                    "image-play",
                ));
                out.push(MenuEntry::Separator);
                need_next_bg = false;
            }
        }
        // Windows 11 surfaces both legacy COM and modern MSIX verbs for apps like PowerToys;
        // keep only the first occurrence per normalized label in Show more options.
        if !norm.is_empty() && !seen_labels.insert(norm) {
            continue;
        }
        out.push(t.entry.clone());
    }

    if is_bg && target.is_desktop {
            if need_next_bg {
                out.push(item(
                    CMD_NEXT_WALLPAPER,
                    s.menu_next_background,
                    None,
                    false,
                    "image-play",
                ));
            }
        let need_display = !has_tagged("display", "display settings");
        let need_personalize = !has_tagged("personalize", "personalize");
        if need_display || need_personalize {
            out.push(MenuEntry::Separator);
            if need_display {
                out.push(item(
                    CMD_DISPLAY_SETTINGS,
                    s.menu_display_settings,
                    None,
                    false,
                    "monitor-cog",
                ));
            }
            if need_personalize {
                out.push(item(
                    CMD_PERSONALIZE,
                    s.menu_personalize,
                    None,
                    false,
                    "paintbrush",
                ));
            }
        }
    }

    tidy_entries(out)
}

pub(crate) fn normalize_label(label: &str) -> String {
    if let Some(canon) = crate::mui::canonical_key(label) {
        return canon.to_owned();
    }
    if let Some(canon) = crate::i18n::canonical_menu_key(label) {
        return canon.to_owned();
    }
    label
        .trim()
        .to_lowercase()
        .trim_end_matches("...")
        .trim_end_matches('…')
        .trim()
        .to_owned()
}

fn is_builtin_or_classic_verb(verb: &str) -> bool {
    matches!(
        verb,
        "open"
            | "opennewtab"
            | "opennewwindow"
            | "opennewprocess"
            | "openas"
            | "runas"
            | "sendto"
            | "cut"
            | "copy"
            | "paste"
            | "pastelink"
            | "copyaspath"
            | "link"
            | "delete"
            | "rename"
            | "properties"
            | "pintohome"
            | "unpinfromhome"
            | "pintostartscreen"
            | "unpinfromstartscreen"
            | "pintofavorites"
            | "unpinfromfavorites"
            | "share"
            | "modernshare"
            | "windowsterminal"
            | "refresh"
            | "undo"
            | "new"
            | "display"
            | "personalize"
            | "nextbackground"
            | "prevver"
            | "includelibrary"
            | "print"
            | "printto"
            | "preview"
            | "explore"
            | "find"
            | "windows.open"
            | "windows.openinnewtab"
            | "windows.opennewwindow"
            | "windows.openwith"
            | "windows.sendto"
            | "windows.cut"
            | "windows.copy"
            | "windows.paste"
            | "windows.copyaspath"
            | "windows.delete"
            | "windows.rename"
            | "windows.properties"
            | "windows.pintohome"
            | "windows.pintostartscreen"
            | "windows.modernshare"
            | "windows.share"
            | "windows.compress"
            | "windows.new"
    )
}

fn is_builtin_or_classic_label(norm: &str) -> bool {
    if crate::mui::is_undo_label(norm) {
        return true;
    }
    matches!(
        norm,
        "open"
            | "open in new tab"
            | "open in new window"
            | "open in new process"
            | "open with"
            | "run as administrator"
            | "send to"
            | "cut"
            | "copy"
            | "paste"
            | "paste shortcut"
            | "copy as path"
            | "copy folder path"
            | "create shortcut"
            | "delete"
            | "rename"
            | "properties"
            | "pin to quick access"
            | "unpin from quick access"
            | "pin to start"
            | "unpin from start"
            | "add to favorites"
            | "remove from favorites"
            | "share"
            | "compress to"
            | "open in terminal"
            | "refresh"
            | "new"
            | "view"
            | "sort by"
            | "group by"
            | "display settings"
            | "personalize"
            | "next desktop background"
            | "give access to"
            | "restore previous versions"
            | "include in library"
            | "customize this folder"
            | "show more options"
            | "manage extensions"
            | "print"
            | "copy to folder"
            | "move to folder"
    )
}

/// Keeps the instant menu's mnemonic on hydrated built-in slots whenever the label contains it,
/// avoiding hotkey underline jumps after `IContextMenu` finishes while preserving localized Win32 mnemonics.
fn resolve_slot_mnemonic(label: &str, existing: Option<char>, preferred: char) -> Option<char> {
    if label.chars().any(|c| c.eq_ignore_ascii_case(&preferred)) {
        Some(preferred)
    } else {
        existing
    }
}

fn with_slot_defaults(
    entry: MenuEntry,
    fallback_icon: &str,
    preferred_mnemonic: char,
) -> MenuEntry {
    match entry {
        MenuEntry::Item {
            id,
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
        } => {
            let mnemonic = resolve_slot_mnemonic(&label, mnemonic, preferred_mnemonic);
            MenuEntry::Item {
                id,
                label,
                shortcut,
                disabled,
                checked,
                radio,
                icon: icon.or_else(|| Some(MenuIcon::Named(fallback_icon.into()))),
                mnemonic,
            }
        }
        MenuEntry::Submenu {
            label,
            disabled,
            children,
            icon,
            mnemonic,
        } => {
            let mnemonic = resolve_slot_mnemonic(&label, mnemonic, preferred_mnemonic);
            MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon: icon.or_else(|| Some(MenuIcon::Named(fallback_icon.into()))),
                mnemonic,
            }
        }
        MenuEntry::Separator => MenuEntry::Separator,
    }
}

fn find_zip_item_in_send_to(entry: &MenuEntry) -> Option<u32> {
    let MenuEntry::Submenu { children, .. } = entry else {
        return None;
    };
    for child in children {
        if let MenuEntry::Item {
            id,
            label,
            disabled: false,
            ..
        } = child
        {
            let norm = normalize_label(label);
            if norm.contains("compressed") || norm.contains("zipped") {
                return Some(*id);
            }
        }
    }
    None
}

/// Splits raw `IContextMenu` items into:
/// - Hoisted primary Windows 11 slots (`New`, `Open with`, `Send to`, `Compress to`,
///   `Open in new tab`, `Open in new window`, `Pin to Quick access`, `Pin to Start`,
///   `Add to Favorites`, `Share`, dynamic `Undo <action>`, file-specific `Edit with ...`)
/// - Cleanly deduplicated `App extensions` (zero built-in / classic duplicates).
pub(crate) fn partition_ext_entries(target: &ExplorerTarget, tagged: Vec<TaggedEntry>) -> HoistedSlots {
    let mut hoisted = HoistedSlots::default();
    let mut seen_ext_labels: HashSet<String> = HashSet::new();
    let single_file = target.selected.len() == 1 && !target.selected[0].is_dir();

    for TaggedEntry { entry, verb } in tagged {
        if matches!(entry, MenuEntry::Separator) {
            hoisted.app_extensions.push(MenuEntry::Separator);
            continue;
        }

        let verb_str = verb.as_deref().unwrap_or("");
        let (label_str, entry_id, entry_icon, entry_mnemonic) = match &entry {
            MenuEntry::Item {
                id,
                label,
                icon,
                mnemonic,
                ..
            } => (label.as_str(), Some(*id), icon.clone(), *mnemonic),
            MenuEntry::Submenu {
                label,
                icon,
                mnemonic,
                ..
            } => (label.as_str(), None, icon.clone(), *mnemonic),
            MenuEntry::Separator => continue,
        };
        let norm = normalize_label(label_str);

        // 1. Hoist native Windows 11 slots.
        if (verb_str == "new" || norm == "new")
            && hoisted.new_children.is_none()
            && let MenuEntry::Submenu { children, .. } = entry
        {
            hoisted.new_children = Some(children);
            continue;
        }
        if (verb_str == "undo" || crate::mui::is_undo_label(label_str))
            && hoisted.undo_item.is_none()
            && let Some(id) = entry_id
        {
            hoisted.undo_item = Some((id, label_str.to_owned(), entry_mnemonic));
            continue;
        }
        if (verb_str == "nextbackground" || norm == "next desktop background")
            && hoisted.next_wallpaper_id.is_none()
            && let Some(id) = entry_id
        {
            hoisted.next_wallpaper_id = Some(id);
            continue;
        }
        if (verb_str == "windowsterminal" || norm == "open in terminal")
            && hoisted.terminal_icon.is_none()
        {
            hoisted.terminal_icon = entry_icon;
            continue;
        }
        if (verb_str == "openas" || verb_str == "windows.openwith" || norm == "open with")
            && hoisted.open_with.is_none()
        {
            hoisted.open_with = Some(with_slot_defaults(entry, "app-window", 'h'));
            continue;
        }
        if single_file
            && (verb_str == "runas" || norm == "run as administrator")
            && hoisted.run_as_admin.is_none()
        {
            let mut slot = with_slot_defaults(entry, "run-as-admin", 'a');
            if let MenuEntry::Item { icon, .. } = &mut slot {
                *icon = Some(MenuIcon::Named("run-as-admin".into()));
            }
            hoisted.run_as_admin = Some(slot);
            continue;
        }
        if (verb_str == "sendto" || verb_str == "windows.sendto" || norm == "send to")
            && hoisted.send_to.is_none()
        {
            if hoisted.compress_to.is_none()
                && let Some(zip_id) = find_zip_item_in_send_to(&entry)
            {
                let s = crate::i18n::active_language().strings();
                hoisted.compress_to = Some(MenuEntry::Submenu {
                    label: s.menu_compress_to.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("folder-archive".into())),
                    mnemonic: Some('c'),
                    children: vec![with_mnemonic(
                        item(zip_id, s.menu_zip_file, None, false, "file-archive"),
                        'z',
                    )],
                });
            }
            hoisted.send_to = Some(with_slot_defaults(entry, "forward", 'n'));
            continue;
        }
        if (verb_str == "windows.compress" || norm == "compress to")
            && matches!(entry, MenuEntry::Submenu { .. })
        {
            hoisted.compress_to = Some(with_slot_defaults(entry, "folder-archive", 'c'));
            continue;
        }
        if (verb_str == "opennewtab"
            || verb_str == "windows.openinnewtab"
            || norm == "open in new tab")
            && hoisted.open_new_tab.is_none()
        {
            hoisted.open_new_tab =
                Some(with_slot_defaults(entry, "square-arrow-out-up-right", 't'));
            continue;
        }
        if (verb_str == "opennewwindow"
            || verb_str == "windows.opennewwindow"
            || norm == "open in new window")
            && hoisted.open_new_window.is_none()
        {
            hoisted.open_new_window = Some(with_slot_defaults(entry, "external-link", 'w'));
            continue;
        }
        if (verb_str == "pintohome"
            || verb_str == "unpinfromhome"
            || verb_str == "windows.pintohome"
            || norm == "pin to quick access"
            || norm == "unpin from quick access")
            && hoisted.pin_quick_access.is_none()
        {
            hoisted.pin_quick_access = Some(with_slot_defaults(entry, "pin", 'q'));
            continue;
        }
        if (verb_str == "pintostartscreen"
            || verb_str == "unpinfromstartscreen"
            || verb_str == "windows.pintostartscreen"
            || norm == "pin to start"
            || norm == "unpin from start")
            && hoisted.pin_start.is_none()
        {
            hoisted.pin_start = Some(with_slot_defaults(entry, "pin", 's'));
            continue;
        }
        if (verb_str == "pintofavorites"
            || verb_str == "unpinfromfavorites"
            || norm == "add to favorites"
            || norm == "remove from favorites")
            && hoisted.favorites.is_none()
        {
            hoisted.favorites = Some(with_slot_defaults(entry, "star", 'f'));
            continue;
        }
        if (verb_str == "share"
            || verb_str == "modernshare"
            || verb_str == "windows.modernshare"
            || verb_str == "windows.share"
            || norm == "share")
            && hoisted.share_id.is_none()
            && let Some(id) = entry_id
        {
            hoisted.share_id = Some(id);
            continue;
        }

        if (verb_str == "format" || norm == "format")
            && matches!(entry, MenuEntry::Item { .. })
            && seen_ext_labels.insert("format".to_owned())
        {
            hoisted
                .drive_actions
                .push(with_slot_defaults(entry, "disk-format", 'a'));
            continue;
        }
        if (verb_str == "eject" || norm == "eject")
            && matches!(entry, MenuEntry::Item { .. })
            && seen_ext_labels.insert("eject".to_owned())
        {
            hoisted
                .drive_actions
                .push(with_slot_defaults(entry, "eject", 'j'));
            continue;
        }
        if (verb_str == "disconnect" || norm == "disconnect")
            && matches!(entry, MenuEntry::Item { .. })
            && seen_ext_labels.insert("disconnect".to_owned())
        {
            hoisted
                .drive_actions
                .push(with_slot_defaults(entry, "disconnect-drive", 'd'));
            continue;
        }

        // 2. Drop all built-in / classic system entries so `App extensions` never duplicates them.
        if is_builtin_or_classic_verb(verb_str) || is_builtin_or_classic_label(&norm) {
            continue;
        }

        // 3. Deduplicate repeated 3rd-party extension entries by normalized label.
        if !seen_ext_labels.insert(norm.clone()) {
            continue;
        }

        // Promote a single file's primary `"Edit with ..."` verb (e.g. `Edit with Notepad++`)
        // to Group 2 just like Windows 11, without duplicating it inside `App extensions`.
        if single_file
            && hoisted.primary_app_verbs.is_empty()
            && norm.starts_with("edit with ")
            && matches!(entry, MenuEntry::Item { .. })
        {
            hoisted.primary_app_verbs.push(entry);
            continue;
        }

        hoisted.app_extensions.push(entry);
    }

    hoisted.app_extensions = tidy_entries(hoisted.app_extensions);
    hoisted
}

fn attach_explorer_view_site(
    cm: &IContextMenu,
    target: &ExplorerTarget,
    shell_windows: &mut Option<IShellWindows>,
) {
    let Ok(with_site) = cm.cast::<IObjectWithSite>() else {
        return;
    };
    let find_view = |sw: &IShellWindows| {
        if target.is_desktop {
            find_desktop_shell_view(sw)
        } else if target.defview_hwnd != 0 {
            find_tab_shell_view(sw, HWND(target.defview_hwnd as *mut _))
        } else {
            None
        }
    };
    let mut view = shell_windows.as_ref().and_then(find_view);
    if view.is_none() && (shell_windows.is_none() || target.defview_hwnd != 0) {
        *shell_windows = create_shell_windows();
        view = shell_windows.as_ref().and_then(find_view);
    }
    if let Some(view) = view {
        // Explorer's ShellView provides IServiceProvider / IFolderView so background shell
        // extensions (PowerToys New+, Sharing/"Give access to", etc.) resolve the target folder.
        let _ = unsafe { with_site.SetSite(&view) };
    }
}

pub(crate) fn build_ext_session_with_defer(
    seq: u64,
    target: &ExplorerTarget,
    extended: bool,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
    defer: &[String],
) -> Option<(ExtSession, Vec<TaggedEntry>, Vec<String>, Vec<String>)> {
    let top_hwnd = HWND(target.top_hwnd as *mut _);
    let query_hwnd = if owner_hwnd.is_invalid() {
        top_hwnd
    } else {
        owner_hwnd
    };
    let cm = query_context_menu_interface(target, query_hwnd)?;
    if target.selected.is_empty() {
        attach_explorer_view_site(&cm, target, shell_windows);
    }
    let hmenu = unsafe { CreatePopupMenu() }.ok()?;

    let mut flags = CMF_NORMAL | CMF_EXPLORE;
    if extended {
        flags |= CMF_EXTENDEDVERBS;
    }
    crate::shell_host::stuck::phase(|| crate::shell_host::stuck::Phase::Adding);
    let hr = unsafe { cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, flags) };
    if hr.is_err() {
        let _ = unsafe { DestroyMenu(hmenu) };
        return None;
    }

    let cm2 = cm.cast::<IContextMenu2>().ok();
    let cm3 = cm.cast::<IContextMenu3>().ok();
    let mut budget = MAX_EXT_ITEMS;
    let mut deferred_out = Vec::new();
    let mut slow_seen = Vec::new();
    let dc = ScreenDc::acquire();
    crate::shell_host::stuck::phase(|| crate::shell_host::stuck::Phase::Reading);
    let tagged = unsafe {
        read_ext_hmenu_tagged(
            hmenu,
            &cm,
            cm2.as_ref(),
            cm3.as_ref(),
            dc.0,
            &mut budget,
            defer,
            &mut deferred_out,
            &mut slow_seen,
        )
    };

    Some((
        ExtSession {
            seq,
            cm,
            hmenu,
            top_hwnd,
            directory: target.folder.clone(),
        },
        tagged,
        deferred_out,
        slow_seen,
    ))
}

#[cfg(test)]
#[allow(dead_code)]
fn build_ext_session(
    seq: u64,
    target: &ExplorerTarget,
    extended: bool,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
) -> Option<(ExtSession, Vec<TaggedEntry>)> {
    build_ext_session_with_defer(seq, target, extended, owner_hwnd, shell_windows, &[])
        .map(|(s, t, _, _)| (s, t))
}

/// Lazily fills a previously deferred submenu inside the active `ExtSession`'s `HMENU`.
pub(crate) fn fill_deferred_submenu(session: &ExtSession, norm_target: &str) -> Vec<MenuEntry> {
    if session.hmenu.is_invalid() {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(session.hmenu)) };
    if count <= 0 {
        return Vec::new();
    }
    let cm2 = session.cm.cast::<IContextMenu2>().ok();
    let cm3 = session.cm.cast::<IContextMenu3>().ok();
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        let Some((info, raw_label)) =
            (unsafe { read_menu_item_info(session.hmenu, pos, &mut stack_buf) })
        else {
            continue;
        };
        if info.hSubMenu.is_invalid() {
            continue;
        }
        let (label, _, _) = parse_menu_label(&raw_label);
        if normalize_label(&label) != norm_target {
            continue;
        }
        let self_emptied = init_ext_submenu(cm2.as_ref(), cm3.as_ref(), info.hSubMenu, pos);
        if self_emptied {
            return Vec::new();
        }
        let mut budget = MAX_EXT_ITEMS;
        let dc = ScreenDc::acquire();
        return unsafe {
            read_ext_hmenu(info.hSubMenu, cm2.as_ref(), cm3.as_ref(), dc.0, 1, &mut budget)
        };
    }
    Vec::new()
}

fn query_context_menu_interface(
    target: &ExplorerTarget,
    top_hwnd: HWND,
) -> Option<IContextMenu> {
    if target.selected.is_empty() {
        let folder_pidl = parse_pidl(&target.folder)?;
        let folder: IShellFolder = unsafe { SHBindToObject(None, folder_pidl.ptr, None) }.ok()?;
        return unsafe { folder.CreateViewObject::<IContextMenu>(top_hwnd) }.ok();
    }

    // Parse full PIDLs and bind to item 0's true shell parent via `SHBindToParent` so drive
    // roots (`C:\` -> This PC), folders, and files all resolve their parent IShellFolder cleanly.
    let mut owned_pidls = Vec::with_capacity(target.selected.len());
    for path in &target.selected {
        owned_pidls.push(parse_pidl(path)?);
    }
    let mut first_child: *mut ITEMIDLIST = std::ptr::null_mut();
    let parent: IShellFolder =
        unsafe { SHBindToParent(owned_pidls[0].ptr, Some(&raw mut first_child)) }.ok()?;
    if first_child.is_null() {
        return None;
    }

    let mut child_ptrs: Vec<*const ITEMIDLIST> = Vec::with_capacity(owned_pidls.len());
    child_ptrs.push(first_child.cast_const());
    for full in &owned_pidls[1..] {
        let last = il_find_last_id(full.ptr);
        if last.is_null() {
            return None;
        }
        child_ptrs.push(last);
    }

    let cm = unsafe { parent.GetUIObjectOf::<IContextMenu>(top_hwnd, &child_ptrs, None) }.ok();
    drop(owned_pidls);
    cm
}

pub(crate) struct OwnedPidl {
    pub(crate) ptr: *mut ITEMIDLIST,
}

impl Drop for OwnedPidl {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { CoTaskMemFree(Some(self.ptr.cast())) };
        }
    }
}

pub(crate) fn parse_pidl(path: &Path) -> Option<OwnedPidl> {
    let wide = wide_null(&path.to_string_lossy());
    let mut ptr: *mut ITEMIDLIST = std::ptr::null_mut();
    let res = unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &raw mut ptr, 0, None) };
    if res.is_ok() && !ptr.is_null() {
        Some(OwnedPidl { ptr })
    } else {
        None
    }
}

/// Pure-Rust equivalent of `ILFindLastID`: walks a PIDL chain to the final child `SHITEMID`.
pub(crate) fn il_find_last_id(mut pidl: *const ITEMIDLIST) -> *const ITEMIDLIST {
    if pidl.is_null() {
        return std::ptr::null();
    }
    let mut last = pidl;
    loop {
        let cb = unsafe { (*pidl).mkid.cb };
        if cb == 0 {
            break;
        }
        last = pidl;
        pidl = unsafe { (pidl.cast::<u8>()).add(usize::from(cb)).cast() };
    }
    last
}

fn query_verb(cm: &IContextMenu, win32_id: u32) -> Option<String> {
    if win32_id == 0 {
        return None;
    }
    let offset = (win32_id - 1) as usize;
    let mut wide = [0u16; 128];
    match unsafe {
        cm.GetCommandString(
            offset,
            GCS_VERBW,
            None,
            PSTR(wide.as_mut_ptr().cast::<u8>()),
            wide.len() as u32,
        )
    } {
        Ok(()) => {
            let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
            let s = String::from_utf16_lossy(&wide[..end])
                .trim()
                .to_ascii_lowercase();
            if !s.is_empty() {
                return Some(s);
            }
            return None;
        }
        Err(e) if matches!(e.code(), E_NOTIMPL | E_NOINTERFACE | E_INVALIDARG) => {
            return None;
        }
        Err(_) => {}
    }
    let mut ansi = [0u8; 128];
    if unsafe {
        cm.GetCommandString(
            offset,
            GCS_VERBA,
            None,
            PSTR(ansi.as_mut_ptr()),
            ansi.len() as u32,
        )
    }
    .is_ok()
    {
        let end = ansi.iter().position(|&c| c == 0).unwrap_or(ansi.len());
        let s = String::from_utf8_lossy(&ansi[..end])
            .trim()
            .to_ascii_lowercase();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

unsafe fn read_ext_hmenu_tagged(
    hmenu: HMENU,
    cm: &IContextMenu,
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    hdc: HDC,
    budget: &mut usize,
    defer: &[String],
    deferred_out: &mut Vec<String>,
    slow_seen: &mut Vec<String>,
) -> Vec<TaggedEntry> {
    if hmenu.is_invalid() || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let Some((info, raw_label)) = (unsafe { read_menu_item_info(hmenu, pos, &mut stack_buf) })
        else {
            continue;
        };
        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(TaggedEntry {
                entry: MenuEntry::Separator,
                verb: None,
            });
            continue;
        }
        let (label, shortcut, mnemonic) = parse_menu_label(&raw_label);
        if label.is_empty() {
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let radio = (info.fType & MFT_RADIOCHECK) == MFT_RADIOCHECK;
        let icon = hbitmap_to_ico_dc(hdc, info.hbmpItem)
            .or_else(|| hbitmap_to_ico_dc(hdc, info.hbmpUnchecked))
            .map(MenuIcon::Ico);
        let verb = if info.wID >= 1 {
            query_verb(cm, info.wID)
        } else {
            None
        };
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            let norm = normalize_label(&label);
            // Defer submenus learned as slow or still holding only a lazy placeholder (<= 1 item)
            // so WM_INITMENUPOPUP never blocks popup open; FillSubmenu hydrates them on hover.
            let sub_count = unsafe { GetMenuItemCount(Some(info.hSubMenu)) };
            let is_placeholder = sub_count <= 1;
            if is_placeholder || defer.iter().any(|d| d == &norm) {
                if !norm.is_empty() && !deferred_out.contains(&norm) {
                    deferred_out.push(norm);
                }
                out.push(TaggedEntry {
                    entry: MenuEntry::Submenu {
                        label,
                        disabled,
                        children: vec![loading_placeholder()],
                        icon,
                        mnemonic,
                    },
                    verb,
                });
                continue;
            }
            crate::shell_host::stuck::phase(|| crate::shell_host::stuck::Phase::Submenu(label.clone()));
            let t_sub = std::time::Instant::now();
            let self_emptied = init_ext_submenu(cm2, cm3, info.hSubMenu, pos);
            let sub_ms = t_sub.elapsed().as_millis() as u64;
            if sub_ms >= crate::shell_host::learned::SLOW_SUBMENU_MS
                && !norm.is_empty()
                && norm != "send to"
                && !slow_seen.contains(&norm)
            {
                slow_seen.push(norm);
            }
            if self_emptied {
                continue;
            }
            let children = unsafe { read_ext_hmenu(info.hSubMenu, cm2, cm3, hdc, 1, budget) };
            out.push(TaggedEntry {
                entry: MenuEntry::Submenu {
                    label,
                    disabled,
                    children,
                    icon,
                    mnemonic,
                },
                verb,
            });
        } else if info.wID >= 1 {
            out.push(TaggedEntry {
                entry: MenuEntry::Item {
                    id: CMD_SHELL_EXT_BASE.saturating_add(info.wID),
                    label,
                    shortcut,
                    disabled,
                    checked,
                    radio,
                    icon,
                    mnemonic,
                },
                verb,
            });
        }
    }
    out
}

unsafe fn read_menu_item_info(
    hmenu: HMENU,
    pos: u32,
    stack_buf: &mut [u16; 128],
) -> Option<(MENUITEMINFOW, String)> {
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE
            | MIIM_STATE
            | MIIM_ID
            | MIIM_SUBMENU
            | MIIM_STRING
            | MIIM_BITMAP
            | MIIM_CHECKMARKS,
        dwTypeData: PWSTR(stack_buf.as_mut_ptr()),
        cch: stack_buf.len() as u32,
        ..Default::default()
    };
    if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_err() {
        return None;
    }
    if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
        return Some((info, String::new()));
    }
    let raw_label = if info.cch == 0 {
        String::new()
    } else if (info.cch as usize) < stack_buf.len() - 1 {
        String::from_utf16_lossy(&stack_buf[..info.cch as usize])
    } else {
        let mut len_info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_STRING,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok()
            && len_info.cch > 0
        {
            let mut heap_buf = vec![0u16; len_info.cch as usize + 1];
            len_info.dwTypeData = PWSTR(heap_buf.as_mut_ptr());
            len_info.cch = heap_buf.len() as u32;
            if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok() {
                String::from_utf16_lossy(&heap_buf[..len_info.cch as usize])
            } else {
                String::new()
            }
        } else {
            String::from_utf16_lossy(&stack_buf[..info.cch as usize])
        }
    };
    Some((info, raw_label))
}

unsafe fn read_ext_hmenu(
    hmenu: HMENU,
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    hdc: HDC,
    depth: usize,
    budget: &mut usize,
) -> Vec<MenuEntry> {
    if hmenu.is_invalid() || depth > MAX_EXT_DEPTH || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let Some((info, raw_label)) = (unsafe { read_menu_item_info(hmenu, pos, &mut stack_buf) })
        else {
            continue;
        };
        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(MenuEntry::Separator);
            continue;
        }
        let (label, shortcut, mnemonic) = parse_menu_label(&raw_label);
        if label.is_empty() {
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let radio = (info.fType & MFT_RADIOCHECK) == MFT_RADIOCHECK;
        let icon = hbitmap_to_ico_dc(hdc, info.hbmpItem)
            .or_else(|| hbitmap_to_ico_dc(hdc, info.hbmpUnchecked))
            .map(MenuIcon::Ico);
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            let mut self_emptied = false;
            if depth < MAX_EXT_DEPTH {
                self_emptied = init_ext_submenu(cm2, cm3, info.hSubMenu, pos);
            }
            if self_emptied {
                continue;
            }
            let children = unsafe { read_ext_hmenu(info.hSubMenu, cm2, cm3, hdc, depth + 1, budget) };
            out.push(MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            });
        } else if info.wID >= 1 {
            out.push(MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE.saturating_add(info.wID),
                label,
                shortcut,
                disabled,
                checked,
                radio,
                icon,
                mnemonic,
            });
        }
    }
    tidy_entries(out)
}

pub(crate) fn invoke_ext_command(session: &ExtSession, win32_id: u32) {
    if win32_id == 0 {
        return;
    }
    if !session.top_hwnd.is_invalid() {
        unsafe {
            let _ = SetForegroundWindow(session.top_hwnd);
        }
    }
    let dir_str = session.directory.to_string_lossy();
    let dir_w = wide_null(&dir_str);
    let dir_a: Vec<u8> = dir_str.bytes().chain(std::iter::once(0)).collect();
    // QueryContextMenu was called with idCmdFirst = 1, so verb offset is (win32_id - 1).
    let offset = (win32_id - 1) as usize;
    let info = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE,
        hwnd: session.top_hwnd,
        lpVerb: PCSTR(offset as *const u8),
        lpVerbW: PCWSTR(offset as *const u16),
        lpDirectory: PCSTR(dir_a.as_ptr()),
        lpDirectoryW: PCWSTR(dir_w.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let _ = unsafe {
        session
            .cm
            .InvokeCommand((&raw const info).cast::<CMINVOKECOMMANDINFO>())
    };
}

fn submenu_has_text(hmenu: HMENU) -> bool {
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    (0..count.max(0) as u32).any(|pos| {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STRING | MIIM_SUBMENU,
            ..Default::default()
        };
        unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_ok()
            && (info.fType & MFT_SEPARATOR) != MFT_SEPARATOR
            && (info.cch > 0 || !info.hSubMenu.is_invalid())
    })
}

/// Sends `WM_INITMENUPOPUP` and pumps STA messages briefly if the submenu populates
/// asynchronously. Returns `true` only if the extension explicitly removed its placeholder
/// (`before > 0 && after <= 0`) and still has 0 items after pumping.
fn init_ext_submenu(
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    submenu: HMENU,
    pos: u32,
) -> bool {
    let before = unsafe { GetMenuItemCount(Some(submenu)) };
    let wparam = WPARAM(submenu.0 as usize);
    let lparam = LPARAM(pos as isize);
    let send_init = || {
        if let Some(cm3) = cm3 {
            let mut lres = windows::Win32::Foundation::LRESULT(0);
            let _ = unsafe {
                cm3.HandleMenuMsg2(WM_INITMENUPOPUP, wparam, lparam, Some(&raw mut lres))
            };
        } else if let Some(cm2) = cm2 {
            let _ = unsafe { cm2.HandleMenuMsg(WM_INITMENUPOPUP, wparam, lparam) };
        }
    };

    send_init();
    if submenu_has_text(submenu) {
        return false;
    }
    if before == 0 && unsafe { GetMenuItemCount(Some(submenu)) } <= 0 {
        return false;
    }

    // Some extensions (e.g. PowerToys New+, Send to) delete a placeholder and populate
    // asynchronously on the STA message loop. Wait on messages instead of sleeping 4 timer ticks.
    pump_sta_messages();
    send_init();
    if submenu_has_text(submenu) {
        return false;
    }
    unsafe {
        let _ = MsgWaitForMultipleObjects(None, false, 15, QS_ALLINPUT);
    }
    pump_sta_messages();
    send_init();
    if submenu_has_text(submenu) {
        return false;
    }

    let after = unsafe { GetMenuItemCount(Some(submenu)) };
    before > 0 && after <= 0
}

struct ScreenDc(HDC);

impl ScreenDc {
    fn acquire() -> Self {
        Self(unsafe { GetDC(None) })
    }
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe { ReleaseDC(None, self.0) };
        }
    }
}

fn is_valid_menu_bitmap(raw: isize) -> bool {
    !(-1..=11).contains(&raw)
}

/// Extracts a shell extension menu item's `HBITMAP` (e.g. WinRAR, Notepad++, Zed, PowerRename)
/// into a 32-bit BGRA `.ico` byte buffer that GPUI's `Image::from_bytes(ImageFormat::Ico, ...)`
/// renders with full alpha transparency.
fn hbitmap_to_ico(hbmp: HBITMAP) -> Option<Vec<u8>> {
    if !is_valid_menu_bitmap(hbmp.0 as isize) {
        return None;
    }
    let dc = ScreenDc::acquire();
    hbitmap_to_ico_dc(dc.0, hbmp)
}

fn hbitmap_to_ico_dc(hdc: HDC, hbmp: HBITMAP) -> Option<Vec<u8>> {
    // Skip NULL, HBMMENU_CALLBACK (-1), and system pseudo-bitmap sentinels (1..=11).
    // Note: 64-bit HBITMAP handles frequently have bit 63 set (negative isize < -1), so never use `<= 11`.
    if hdc.is_invalid() || !is_valid_menu_bitmap(hbmp.0 as isize) {
        return None;
    }

    let mut bm = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut bm).cast()),
        )
    };
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight == 0 {
        return None;
    }
    let w = bm.bmWidth as u32;
    let h = bm.bmHeight.unsigned_abs();
    if w > 128 || h > 128 {
        return None;
    }

    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32, // Positive = bottom-up, matching ICO DIB layout.
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let lines = unsafe {
        GetDIBits(
            hdc,
            hbmp,
            0,
            h,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if lines == 0 {
        return None;
    }

    encode_bgra_as_ico(w, h, &mut pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target_desktop() -> ExplorerTarget {
        ExplorerTarget {
            folder: PathBuf::from(r"C:\Users\Test\Desktop"),
            selected: Vec::new(),
            is_desktop: true,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot {
                has_slideshow: true,
                ..Default::default()
            },
        }
    }

    #[test]
    fn builds_win11_desktop_file_and_folder_menus() {
        let bg = target_desktop();
        let bg_menu = build_instant_menu(&bg, false);
        assert!(bg_menu.top_actions.is_empty());
        assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "View")));
        assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Sort by")));
        assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEXT_WALLPAPER, .. })));
        assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PERSONALIZE, .. })));
        assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == APP_EXTENSIONS_LABEL)));
        assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SHOW_MORE_OPTIONS, .. })));

        // Background with clipboard files shows top Paste action.
        let bg_paste = build_instant_menu(&bg, true);
        assert_eq!(bg_paste.top_actions.len(), 1);
        assert_eq!(bg_paste.top_actions[0].id, CMD_PASTE);

        let file = ExplorerTarget {
            folder: PathBuf::from(r"C:\Temp"),
            selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let file_menu = build_instant_menu(&file, false);
        assert_eq!(file_menu.top_actions.len(), 5); // Cut, Copy, Rename, Share, Delete
        assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Open with")));
        assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Send to")));
        assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Compress to")));
        assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { label, .. } if label == "Add to Favorites")));

        // Executable menu matches Windows 11 order: Run as administrator, Pin to Start,
        // Copy as path between Send to and Compress to, and only one divider (after Properties).
        let exe = ExplorerTarget {
            folder: PathBuf::from(r"C:\Temp"),
            selected: vec![PathBuf::from(r"C:\Temp\demo.exe")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let exe_instant = build_instant_menu(&exe, false);
        let exe_labels: Vec<&str> = exe_instant
            .items
            .iter()
            .map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label.as_str(),
                MenuEntry::Separator => "---",
            })
            .collect();
        assert_eq!(
            exe_labels,
            vec![
                "Open",
                "Run as administrator",
                "Send to",
                "Copy as path",
                "Compress to",
                "Pin to Start",
                "Add to Favorites",
                "Properties",
                "---",
                APP_EXTENSIONS_LABEL,
                "Show more options",
            ]
        );
        let exe_hoisted = partition_ext_entries(
            &exe,
            vec![
                TaggedEntry {
                    entry: item(CMD_SHELL_EXT_BASE + 1, "Run as &administrator", None, false, "wrench"),
                    verb: Some("runas".into()),
                },
                TaggedEntry {
                    entry: item(CMD_SHELL_EXT_BASE + 2, "Pin to &Start", None, false, "pin"),
                    verb: Some("pintostartscreen".into()),
                },
            ],
        );
        assert!(matches!(
            exe_hoisted.run_as_admin,
            Some(MenuEntry::Item {
                icon: Some(MenuIcon::Named(ref n)),
                mnemonic: Some('a'),
                ..
            }) if n == "run-as-admin"
        ));
        assert!(exe_hoisted.pin_start.is_some());
        assert!(exe_hoisted.app_extensions.is_empty());
        let exe_live = build_menu_with_hoisted(&exe, false, Some(&exe_hoisted));
        let exe_live_labels: Vec<&str> = exe_live
            .items
            .iter()
            .map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label.as_str(),
                MenuEntry::Separator => "---",
            })
            .collect();
        assert_eq!(
            exe_live_labels,
            vec![
                "Open",
                "Run as administrator",
                "Copy as path",
                "Pin to Start",
                "Properties",
                "---",
                "Show more options",
            ]
        );

        // Cached primary "Edit with ..." verb appears in instant menu with its mnemonic preserved
        // and a fast-click placeholder ID mapped to its normalized label.
        let edit_entry = item(CMD_SHELL_EXT_BASE + 900, "Edit with &Notepad++", None, false, "file-pen");
        let txt_hoisted = HoistedSlots {
            primary_app_verbs: vec![edit_entry.clone()],
            open_with: Some(MenuEntry::Submenu {
                label: "Open with".into(),
                disabled: false,
                children: vec![item(CMD_SHELL_EXT_BASE + 901, "Notepad", None, false, "file")],
                icon: Some(MenuIcon::Named("app-window".into())),
                mnemonic: Some('h'),
            }),
            share_id: Some(CMD_SHELL_EXT_BASE + 902),
            ..Default::default()
        };
        crate::shell_menu_cache::record_live(&file, &txt_hoisted);
        let cached_file_menu = build_instant_menu(&file, false);
        assert!(cached_file_menu.items.iter().any(|e| matches!(
            e,
            MenuEntry::Item { id, label, mnemonic: Some('n'), .. }
                if label == "Edit with Notepad++" && (CMD_CACHED_EXT_BASE..=CMD_CACHED_EXT_END).contains(id)
        )));
        assert!(cached_file_menu.cached_labels.iter().any(|l| l == "edit with notepad++"));

        // Hydrating with the same ExplorerTarget preserves the file's real Open icon.
        let custom_ico = MenuIcon::Ico(vec![0, 0, 1, 0, 1, 0]);
        let mut with_open_icon = file.clone();
        with_open_icon.view.open_icon = Some(custom_ico.clone());
        let instant_open = build_instant_menu(&with_open_icon, false);
        let hydrated_open =
            build_menu_with_hoisted(&with_open_icon, false, Some(&HoistedSlots::default()));
        assert!(matches!(
            instant_open.items.first(),
            Some(MenuEntry::Item { id: CMD_OPEN, icon: Some(ic), .. }) if *ic == custom_ico
        ));
        assert!(matches!(
            hydrated_open.items.first(),
            Some(MenuEntry::Item { id: CMD_OPEN, icon: Some(ic), .. }) if *ic == custom_ico
        ));

        // Seeing the same verb on a second extension promotes it (with mnemonic) as fallback.
        let mut second = file.clone();
        second.selected = vec![PathBuf::from(r"C:\Temp\Cargo.toml")];
        crate::shell_menu_cache::record_live(&second, &txt_hoisted);
        let mut unseen = file;
        unseen.selected = vec![PathBuf::from(r"C:\Temp\Cargo.lock")];
        let unseen_menu = build_instant_menu(&unseen, false);
        assert!(unseen_menu.items.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, mnemonic: Some('n'), .. } if label == "Edit with Notepad++"
        )));

        // Seeing None (e.g. software uninstalled) clears the fallback for unseen extensions.
        crate::shell_menu_cache::record_live(&unseen, &HoistedSlots::default());
        let mut another = unseen;
        another.selected = vec![PathBuf::from(r"C:\Temp\README.md")];
        let cleared_menu = build_instant_menu(&another, false);
        assert!(!cleared_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { label, .. } if label == "Edit with Notepad++")));

        // Shortcuts/executables never show "Open with", and extensions observed without it stay hidden.
        let mut lnk = another.clone();
        lnk.selected = vec![PathBuf::from(r"C:\Users\Test\Desktop\App.lnk")];
        let lnk_menu = build_instant_menu(&lnk, false);
        assert!(!lnk_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Open with")));

        let mut custom = another;
        custom.selected = vec![PathBuf::from(r"C:\Temp\archive.customext")];
        crate::shell_menu_cache::record_live(&custom, &HoistedSlots::default());
        let custom_menu = build_instant_menu(&custom, false);
        assert!(!custom_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Open with")));
    }

    #[test]
    fn deduplicates_builtins_and_hoists_win11_slots() {
        let file = ExplorerTarget {
            folder: PathBuf::from(r"C:\Temp"),
            selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let raw = vec![
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 1, "Open", None, false, "file"),
                verb: Some("open".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 2, "Edit with Notepad++", None, false, "file"),
                verb: None,
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 3, "Open with Zed", None, false, "file"),
                verb: None,
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 4, "Open with Zed", None, false, "file"),
                verb: None,
            },
            TaggedEntry {
                entry: MenuEntry::Submenu {
                    label: "Send to".into(),
                    disabled: false,
                    icon: None,
                    mnemonic: None,
                    children: vec![item(
                        CMD_SHELL_EXT_BASE + 20,
                        "Compressed (zipped) folder",
                        None,
                        false,
                        "folder-archive",
                    )],
                },
                verb: Some("sendto".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 5, "Cut", None, false, "scissors"),
                verb: Some("cut".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 6, "Copy", None, false, "copy"),
                verb: Some("copy".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 7, "Delete", None, false, "trash"),
                verb: Some("delete".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 8, "Rename", None, false, "pencil"),
                verb: Some("rename".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 9, "Properties", None, false, "wrench"),
                verb: Some("properties".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 10, "Share", None, false, "share"),
                verb: Some("modernshare".into()),
            },
        ];

        let hoisted = partition_ext_entries(&file, raw);
        // Built-ins never leak into App extensions, and duplicate "Open with Zed" is collapsed to 1.
        assert_eq!(hoisted.app_extensions.len(), 1);
        assert!(matches!(
            &hoisted.app_extensions[0],
            MenuEntry::Item { label, .. } if label == "Open with Zed"
        ));
        // "Edit with Notepad++" promoted cleanly to primary Group 2.
        assert_eq!(hoisted.primary_app_verbs.len(), 1);
        // Share hoisted to top command bar, Send to & Compress to synthesized from Send to > Compressed.
        assert_eq!(hoisted.share_id, Some(CMD_SHELL_EXT_BASE + 10));
        assert!(hoisted.send_to.is_some());
        assert!(hoisted.compress_to.is_some());

        // Hoisted folder/background slots keep the instant menu's mnemonics even when Windows
        // returns different or missing `&` accelerators.
        let folder_raw = vec![
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 30, "Open in &new tab", None, false, "file"),
                verb: Some("opennewtab".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 31, "Open in new window", None, false, "file"),
                verb: Some("opennewwindow".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 32, "&Pin to Quick access", None, false, "pin"),
                verb: Some("pintohome".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 33, "&Pin to Start", None, false, "pin"),
                verb: Some("pintostartscreen".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 34, "Undo Copy", None, false, "undo-2"),
                verb: Some("undo".into()),
            },
        ];
        let folder_hoisted = partition_ext_entries(&target_desktop(), folder_raw);
        assert!(matches!(
            folder_hoisted.open_new_tab,
            Some(MenuEntry::Item { mnemonic: Some('t'), .. })
        ));
        assert!(matches!(
            folder_hoisted.open_new_window,
            Some(MenuEntry::Item { mnemonic: Some('w'), .. })
        ));
        assert!(matches!(
            folder_hoisted.pin_quick_access,
            Some(MenuEntry::Item { mnemonic: Some('q'), .. })
        ));
        assert!(matches!(
            folder_hoisted.pin_start,
            Some(MenuEntry::Item { mnemonic: Some('s'), .. })
        ));
        let bg_hydrated = build_menu_with_hoisted(&target_desktop(), false, Some(&folder_hoisted));
        assert!(bg_hydrated.items.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, mnemonic: Some('u'), .. } if label == "Undo Copy"
        )));
        // Localized labels without the English character still preserve their Win32 mnemonic.
        assert_eq!(resolve_slot_mnemonic("Rückgängig", Some('r'), 'u'), Some('r'));
    }

    #[test]
    fn encodes_premultiplied_and_legacy_bgra_bitmaps_as_ico() {
        let mut premul = vec![
            64, 0, 128, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        let ico = encode_bgra_as_ico(2, 2, &mut premul).expect("valid ico");
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 2);
        assert_eq!(ico[7], 2);
        assert_eq!(&ico[62..66], &[128, 0, 255, 128]);

        let mut legacy = vec![10, 20, 30, 0];
        let legacy_ico = encode_bgra_as_ico(1, 1, &mut legacy).expect("legacy ico");
        assert_eq!(&legacy_ico[62..66], &[10, 20, 30, 255]);

        assert!(!is_valid_menu_bitmap(0));
        assert!(!is_valid_menu_bitmap(-1));
        assert!(!is_valid_menu_bitmap(11));
        assert!(is_valid_menu_bitmap(0x0505_18e7));
        assert!(is_valid_menu_bitmap(0xffff_ffff_8b05_12f2_u64 as isize));
    }

    #[test]
    fn builds_classic_desktop_menu_matching_windows() {
        let desktop = target_desktop();
        let raw = vec![
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 1, "Open in Terminal", None, false, "terminal"),
                verb: Some("windowsterminal".into()),
            },
            TaggedEntry {
                entry: MenuEntry::Separator,
                verb: None,
            },
            TaggedEntry {
                entry: MenuEntry::Submenu {
                    label: "Give access to".into(),
                    disabled: false,
                    icon: None,
                    mnemonic: None,
                    children: Vec::new(),
                },
                verb: None,
            },
            TaggedEntry {
                entry: MenuEntry::Separator,
                verb: None,
            },
            TaggedEntry {
                entry: MenuEntry::Submenu {
                    label: "New".into(),
                    disabled: false,
                    icon: None,
                    mnemonic: None,
                    children: Vec::new(),
                },
                verb: Some("new".into()),
            },
            TaggedEntry {
                entry: MenuEntry::Separator,
                verb: None,
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 2, "Properties", None, false, "wrench"),
                verb: Some("properties".into()),
            },
        ];

        let classic = build_classic_entries(&desktop, false, &raw);
        assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PASTE, disabled: true, .. })));
        assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_UNDO, .. })));
        assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEXT_WALLPAPER, .. })));
        assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_DISPLAY_SETTINGS, .. })));
        assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PERSONALIZE, .. })));
        assert!(!classic.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Give access to")));
        assert!(!classic.iter().any(|e| matches!(e, MenuEntry::Item { label, .. } if label == "Properties")));

        let next_pos = classic
            .iter()
            .position(|e| matches!(e, MenuEntry::Item { id: CMD_NEXT_WALLPAPER, .. }))
            .unwrap();
        let new_pos = classic
            .iter()
            .position(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "New"))
            .unwrap();
        assert!(next_pos < new_pos);
    }

    #[test]
    fn terminal_icon_persists_override_ico_for_subsequent_calls() {
        let sample = MenuIcon::Ico(vec![0, 0, 1, 0, 1, 0]);
        assert_eq!(terminal_icon(Some(sample.clone())), Some(sample.clone()));
        assert_eq!(terminal_icon(None), Some(sample));
    }

    #[test]
    fn organizes_classic_file_dialog_menu_into_win11_layout() {
        let raw_items = vec![
            item(1, "Select", None, false, "check"),
            item(2, "Open", None, false, "external-link"),
            item(3, "Pin to Quick access", None, false, "pin"),
            item(4, "Unlock with File Locksmith", None, false, "wrench"),
            item(5, "Rename with PowerRename", None, false, "wrench"),
            item(6, "Unlock with File Locksmith", None, false, "wrench"),
            item(7, "Open with Zed", None, false, "app-window"),
            MenuEntry::Submenu {
                label: "Give access to".into(),
                disabled: false,
                icon: None,
                mnemonic: None,
                children: Vec::new(),
            },
            item(8, "Restore previous versions", None, false, "undo-2"),
            item(9, "Cut", None, false, "scissors"),
            item(10, "Copy", None, false, "copy"),
            item(11, "Create shortcut", None, false, "link"),
            item(12, "Delete", None, false, "trash"),
            item(13, "Rename", None, false, "text-cursor-input"),
            item(14, "Properties", None, false, "wrench"),
        ];
        let req = MenuRequest {
            x: 100,
            y: 200,
            top_actions: Vec::new(),
            items: raw_items.clone(),
            is_shell_menu: true,
            tpm_align: 0,
            preserve_focus: false,
            owner_hwnd: 0,
        };
        let (organized, classic) = organize_classic_shell_menu(req);
        assert_eq!(classic.as_ref().map(Vec::len), Some(raw_items.len()));

        let top_labels: Vec<&str> = organized.top_actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(top_labels, vec!["Cut", "Copy", "Rename", "Delete"]);
        assert_eq!(organized.top_actions[0].id, 9);
        assert_eq!(organized.top_actions[3].id, 12);

        // Classic clutter hidden from top level, 3rd-party items deduplicated into App extensions.
        assert!(!organized.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Give access to")));
        assert!(organized.items.iter().any(|e| matches!(e, MenuEntry::Item { id: 1, label, .. } if label == "Select")));
        assert!(organized.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SHOW_MORE_OPTIONS, .. })));

        let Some(MenuEntry::Submenu { children, .. }) = organized
            .items
            .iter()
            .find(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == APP_EXTENSIONS_LABEL))
        else {
            panic!("expected App extensions submenu");
        };
        let ext_labels: Vec<&str> = children
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { label, .. } => Some(label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            ext_labels,
            vec!["Unlock with File Locksmith", "Rename with PowerRename", "Open with Zed"]
        );

        // Non-shell utility menu (e.g. column picker) stays untouched.
        let col_req = MenuRequest {
            x: 0,
            y: 0,
            top_actions: Vec::new(),
            items: vec![
                item(1, "Name", None, false, "check"),
                item(2, "Date modified", None, false, "check"),
                item(3, "Type", None, false, "check"),
                item(4, "Size", None, false, "check"),
            ],
            is_shell_menu: true,
            tpm_align: 0,
            preserve_focus: false,
            owner_hwnd: 0,
        };
        let (unchanged, col_classic) = organize_classic_shell_menu(col_req);
        assert!(col_classic.is_none());
        assert_eq!(unchanged.items.len(), 4);
    }

    #[test]
    fn classic_entries_deduplicate_repeated_extension_labels() {
        let target = ExplorerTarget {
            folder: PathBuf::from(r"C:\Temp"),
            selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let tagged = vec![
            TaggedEntry {
                entry: item(10, "Rename with PowerRename", None, false, "edit"),
                verb: None,
            },
            TaggedEntry {
                entry: item(11, "Open with Zed", None, false, "code"),
                verb: None,
            },
            TaggedEntry {
                entry: item(12, "&Rename with PowerRename", None, false, "edit"),
                verb: None,
            },
        ];
        let classic = build_classic_entries(&target, false, &tagged);
        let labels: Vec<&str> = classic
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { label, .. } => Some(label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, vec!["Rename with PowerRename", "Open with Zed"]);
    }

    #[test]
    fn drive_menu_hoists_format_out_of_app_extensions_with_icon() {
        let target = ExplorerTarget {
            folder: PathBuf::from(r"C:\"),
            selected: vec![PathBuf::from(r"C:\")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let tagged = vec![
            TaggedEntry {
                entry: MenuEntry::Item {
                    id: CMD_SHELL_EXT_BASE + 1,
                    label: "Format...".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: Some('a'),
                },
                verb: Some("format".into()),
            },
            TaggedEntry {
                entry: MenuEntry::Item {
                    id: CMD_SHELL_EXT_BASE + 2,
                    label: "Search Everything...".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: None,
                },
                verb: None,
            },
        ];
        let hoisted = partition_ext_entries(&target, tagged);
        assert_eq!(hoisted.drive_actions.len(), 1);
        assert!(matches!(
            &hoisted.drive_actions[0],
            MenuEntry::Item { label, icon: Some(MenuIcon::Named(n)), .. }
                if label == "Format..." && n == "disk-format"
        ));
        assert_eq!(hoisted.app_extensions.len(), 1);

        let menu = build_menu_with_hoisted(&target, false, Some(&hoisted));
        let top_labels: Vec<&str> = menu.top_actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(top_labels, vec!["Copy", "Rename"]);
        assert!(menu.items.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, .. } if label == "Format..."
        )));
        let ext = menu
            .items
            .iter()
            .find_map(|e| match e {
                MenuEntry::Submenu { label, children, .. } if label == APP_EXTENSIONS_LABEL => {
                    Some(children)
                }
                _ => None,
            })
            .expect("App extensions submenu");
        assert!(ext.iter().all(|e| !matches!(
            e,
            MenuEntry::Item { label, .. } if label == "Format..."
        )));

        // Classic fallback organization also keeps Format... in the main menu.
        let classic_req = MenuRequest {
            x: 0,
            y: 0,
            top_actions: Vec::new(),
            items: vec![
                item(1, "Open", None, false, "folder-open"),
                item(2, "Pin to Quick access", None, false, "pin"),
                item(3, "Search Everything...", None, false, "search"),
                item(4, "Format...", None, false, "disk-format"),
                item(5, "Copy", None, false, "copy"),
                item(6, "Properties", None, false, "wrench"),
            ],
            is_shell_menu: true,
            tpm_align: 0,
            preserve_focus: false,
            owner_hwnd: 0,
        };
        let (org, _) = organize_classic_shell_menu(classic_req);
        assert!(org.items.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, .. } if label == "Format..."
        )));
    }

    #[test]
    fn recycle_bin_detection_and_classic_menus_preserve_correct_actions() {
        assert!(is_recycle_bin_parsing_name("::{645FF040-5081-101B-9F08-00AA002F954E}"));
        assert!(is_recycle_bin_parsing_name("::{645ff040-5081-101b-9f08-00aa002f954e}"));
        assert!(!is_recycle_bin_parsing_name(r"C:\Temp"));
        assert!(!is_recycle_bin_parsing_name("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"));

        // Deleted item inside Recycle Bin: Restore stays at top (with restore-item icon),
        // Properties gets Alt+Enter, no separator between them, and no bogus App extensions.
        let item_req = MenuRequest {
            x: 0,
            y: 0,
            top_actions: Vec::new(),
            items: vec![
                MenuEntry::Item {
                    id: 167,
                    label: "Restore".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: Some('e'),
                },
                MenuEntry::Separator,
                item(25, "Cut", None, false, "scissors"),
                MenuEntry::Separator,
                item(18, "Delete", None, false, "trash"),
                MenuEntry::Separator,
                item(20, "Properties", None, false, "wrench"),
            ],
            is_shell_menu: true,
            tpm_align: 0,
            preserve_focus: false,
            owner_hwnd: 0,
        };
        let (org_item, _) = organize_classic_shell_menu(item_req);
        let top_labels: Vec<&str> = org_item.top_actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(top_labels, vec!["Cut", "Delete"]);
        assert!(matches!(
            org_item.items.first(),
            Some(MenuEntry::Item { id: 167, label, icon: Some(MenuIcon::Named(n)), .. })
                if label == "Restore" && n == "restore-item"
        ));
        assert!(matches!(
            org_item.items.get(1),
            Some(MenuEntry::Item { id: 20, label, shortcut: Some(sc), .. })
                if label == "Properties" && sc == "Alt+Enter"
        ));
        assert!(!org_item.items.iter().any(|e| matches!(
            e,
            MenuEntry::Submenu { label, .. } if label == APP_EXTENSIONS_LABEL
        )));

        // Desktop Recycle Bin icon matches Win11: Rename in top bar, Create shortcut hidden under
        // Show more options, Open uses folder-open + Enter, Properties uses Alt+Enter, single group.
        let icon_req = MenuRequest {
            x: 0,
            y: 0,
            top_actions: Vec::new(),
            items: vec![
                MenuEntry::Item {
                    id: 34,
                    label: "Open".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: Some('o'),
                },
                item(38, "Pin to Quick access", None, false, "pin"),
                item(39, "Search Everything...", None, false, "search"),
                item(31, "Empty Recycle Bin", None, false, "trash"),
                item(30, "Pin to Start", None, false, "pin"),
                MenuEntry::Separator,
                item(17, "Create shortcut", None, false, "link"),
                item(19, "Rename", None, false, "text-cursor-input"),
                MenuEntry::Separator,
                item(20, "Properties", None, false, "wrench"),
            ],
            is_shell_menu: true,
            tpm_align: 0,
            preserve_focus: false,
            owner_hwnd: 0,
        };
        let (org_icon, _) = organize_classic_shell_menu(icon_req);
        let icon_top: Vec<&str> = org_icon.top_actions.iter().map(|a| a.label.as_str()).collect();
        assert_eq!(icon_top, vec!["Rename"]);
        assert!(matches!(
            org_icon.items.first(),
            Some(MenuEntry::Item { label, shortcut: Some(sc), icon: Some(MenuIcon::Named(n)), .. })
                if label == "Open" && sc == "Enter" && n == "folder-open"
        ));
        let labels: Vec<&str> = org_icon
            .items
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { label, .. } => Some(label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            labels,
            vec![
                "Open",
                "Empty Recycle Bin",
                "Pin to Quick access",
                "Pin to Start",
                "Properties",
                "Show more options",
            ]
        );
        assert!(matches!(
            org_icon.items.get(4),
            Some(MenuEntry::Item { label, shortcut: Some(sc), .. })
                if label == "Properties" && sc == "Alt+Enter"
        ));
        assert!(!matches!(org_icon.items.get(2), Some(MenuEntry::Separator)));
    }

    #[test]
    fn explorer_cmd_routing_and_view_toggles() {
        assert!(is_explorer_cmd_class("ShellTabWindowClass"));
        assert!(is_explorer_cmd_class("shelltabwindowclass"));
        assert!(is_explorer_cmd_class("Progman"));
        assert!(!is_explorer_cmd_class("SHELLDLL_DefView"));
        assert!(!is_explorer_cmd_class("WorkerW"));

        assert_eq!(SS_SHOW_ALL_OBJECTS, SSF_SHOWALLOBJECTS.0 as i32);
        assert_eq!(SS_SHOW_EXTENSIONS, SSF_SHOWEXTENSIONS.0 as i32);
        assert_eq!(SS_SHOW_SUPER_HIDDEN, 1 << 15);
        assert_eq!(SS_AUTO_CHECK_SELECT, 1 << 3);

        let item_ids = |target: &ExplorerTarget, opts: ViewToggleOptions| -> Vec<u32> {
            let MenuEntry::Submenu { children, .. } =
                build_view_submenu_inner(target, opts, crate::i18n::Language::English.strings())
            else {
                panic!("expected View submenu");
            };
            children
                .iter()
                .filter_map(|e| match e {
                    MenuEntry::Item { id, .. } => Some(*id),
                    _ => None,
                })
                .collect()
        };

        let folder = ExplorerTarget {
            folder: PathBuf::from("C:\\"),
            selected: Vec::new(),
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let off = item_ids(&folder, ViewToggleOptions::default());
        assert!(!off.contains(&CMD_VIEW_HIDDEN_FILES));
        assert!(!off.contains(&CMD_VIEW_FILE_EXTENSIONS));
        assert!(!off.contains(&CMD_VIEW_SYSTEM_FILES));
        assert!(!off.contains(&CMD_VIEW_CHECKBOXES));

        let basic = item_ids(
            &folder,
            ViewToggleOptions {
                enabled: true,
                ..ViewToggleOptions::default()
            },
        );
        assert!(basic.contains(&CMD_VIEW_HIDDEN_FILES));
        assert!(basic.contains(&CMD_VIEW_FILE_EXTENSIONS));
        assert!(!basic.contains(&CMD_VIEW_SYSTEM_FILES));
        assert!(!basic.contains(&CMD_VIEW_CHECKBOXES));

        let all = ViewToggleOptions {
            enabled: true,
            system_files: true,
            desktop: true,
            checkboxes: true,
        };
        let folder_all = item_ids(&folder, all);
        assert!(folder_all.contains(&CMD_VIEW_HIDDEN_FILES));
        assert!(folder_all.contains(&CMD_VIEW_FILE_EXTENSIONS));
        assert!(folder_all.contains(&CMD_VIEW_SYSTEM_FILES));
        assert!(folder_all.contains(&CMD_VIEW_CHECKBOXES));

        let desktop = ExplorerTarget {
            is_desktop: true,
            ..folder
        };
        let desktop_off = item_ids(
            &desktop,
            ViewToggleOptions {
                desktop: false,
                ..all
            },
        );
        assert!(!desktop_off.contains(&CMD_VIEW_HIDDEN_FILES));
        assert!(!desktop_off.contains(&CMD_VIEW_SYSTEM_FILES));
        assert!(!desktop_off.contains(&CMD_VIEW_CHECKBOXES));

        let desktop_on = item_ids(&desktop, all);
        assert!(desktop_on.contains(&CMD_VIEW_HIDDEN_FILES));
        assert!(desktop_on.contains(&CMD_VIEW_FILE_EXTENSIONS));
        assert!(desktop_on.contains(&CMD_VIEW_SYSTEM_FILES));
        assert!(!desktop_on.contains(&CMD_VIEW_CHECKBOXES));
    }

    #[test]
    fn file_attrs_formatting_rules_and_roundtrip() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(886), "886 B");
        assert_eq!(format_file_size(1536), "1.50 KB");
        assert_eq!(format_file_size(15 * 1024), "15.0 KB");
        assert_eq!(format_file_size(150 * 1024 * 1024), "150 MB");
        assert_eq!(format_bytes_with_commas(1_234_567), "1,234,567");
        assert_eq!(format_size_clipboard(512), "512 bytes");
        assert_eq!(format_size_clipboard(1536), "1.50 KB (1,536 bytes)");

        assert_eq!(
            next_toggled_attr(false, FILE_ATTRIBUTE_ARCHIVE.0, FILE_ATTRIBUTE_HIDDEN.0),
            FILE_ATTRIBUTE_ARCHIVE.0 | FILE_ATTRIBUTE_HIDDEN.0
        );
        assert_eq!(
            next_toggled_attr(
                true,
                FILE_ATTRIBUTE_ARCHIVE.0 | FILE_ATTRIBUTE_HIDDEN.0,
                FILE_ATTRIBUTE_HIDDEN.0
            ),
            FILE_ATTRIBUTE_ARCHIVE.0
        );

        let opts = FileAttrOptions {
            enabled: true,
            dates: true,
            touch: true,
            size: true,
        };
        let ft = FILETIME {
            dwLowDateTime: 0x1000_0000,
            dwHighDateTime: 0x01DB_0000,
        };
        let summary = FileAttrSummary {
            inspected: 1,
            all_mask: FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_ARCHIVE.0,
            file_count: 1,
            total_file_bytes: 2048,
            single_created: Some(ft),
            single_modified: Some(ft),
            single_accessed: Some(ft),
        };
        assert!(build_file_attrs_submenu_from_summary(&[], opts, summary).is_none());
        assert!(
            build_file_attrs_submenu_from_summary(&[PathBuf::from(r"C:\")], opts, summary)
                .is_none()
        );
        let Some(MenuEntry::Submenu { children, .. }) = build_file_attrs_submenu_from_summary(
            &[PathBuf::from(r"C:\test\a.txt")],
            opts,
            summary,
        ) else {
            panic!("expected attributes submenu");
        };
        assert!(children.iter().any(|e| matches!(
            e,
            MenuEntry::Item {
                id: CMD_ATTR_HIDDEN,
                checked: true,
                ..
            }
        )));
        assert!(children.iter().any(|e| matches!(
            e,
            MenuEntry::Item {
                id: CMD_ATTR_READONLY,
                checked: false,
                ..
            }
        )));
        assert!(
            children
                .iter()
                .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_SIZE, .. }))
        );
        assert!(
            children
                .iter()
                .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_CREATED, .. }))
        );
        assert!(
            children
                .iter()
                .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_TOUCH, .. }))
        );

        let multi = vec![
            PathBuf::from(r"C:\test\a.txt"),
            PathBuf::from(r"C:\test\b.txt"),
        ];
        let Some(MenuEntry::Submenu {
            children: multi_children,
            ..
        }) = build_file_attrs_submenu_from_summary(&multi, opts, FileAttrSummary { file_count: 2, ..summary })
        else {
            panic!("expected multi attributes submenu");
        };
        assert!(
            !multi_children
                .iter()
                .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_CREATED, .. }))
        );
        assert!(
            multi_children
                .iter()
                .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_SIZE, .. }))
        );

        let temp_dir = std::env::temp_dir().join(format!("lynxmenu_attr_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();
        let file_a = temp_dir.join("a.txt");
        std::fs::write(&file_a, b"hello").unwrap();
        let before = read_file_attr_data(&file_a).unwrap().dwFileAttributes;
        assert_eq!(toggle_file_attribute_paths(&[file_a.clone()], FILE_ATTRIBUTE_HIDDEN.0), 1);
        let after = read_file_attr_data(&file_a).unwrap().dwFileAttributes;
        assert_ne!(before & FILE_ATTRIBUTE_HIDDEN.0, after & FILE_ATTRIBUTE_HIDDEN.0);
        assert_eq!(toggle_file_attribute_paths(&[file_a.clone()], FILE_ATTRIBUTE_HIDDEN.0), 1);
        assert_eq!(touch_modified_paths(&[file_a.clone(), temp_dir.clone()]), 2);
        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn unblock_downloaded_file_detects_and_removes_zone_identifier() {
        assert!(is_internet_zone_identifier(b"[ZoneTransfer]\r\nZoneId=3\r\n"));
        assert!(is_internet_zone_identifier(b"[ZoneTransfer]\nzoneid = 4\n"));
        assert!(!is_internet_zone_identifier(b"[ZoneTransfer]\r\nZoneId=1\r\n"));
        assert!(!is_internet_zone_identifier(b"[ZoneTransfer]\r\nZoneId=2\r\n"));
        assert!(!is_internet_zone_identifier(b"[ZoneTransfer]\r\n"));

        let tmp = std::env::temp_dir().join(format!("lynxmenu_unblock_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let plain = tmp.join("plain.txt");
        let intranet = tmp.join("intranet.txt");
        let blocked = tmp.join("download.exe");
        let ro_blocked = tmp.join("readonly_download.zip");
        for f in [&plain, &intranet, &blocked, &ro_blocked] {
            std::fs::write(f, b"data").unwrap();
        }
        std::fs::write(
            format!("{}:Zone.Identifier", intranet.to_string_lossy()),
            b"[ZoneTransfer]\r\nZoneId=1\r\n",
        )
        .unwrap();
        std::fs::write(
            format!("{}:Zone.Identifier", blocked.to_string_lossy()),
            b"[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/\r\n",
        )
        .unwrap();
        std::fs::write(
            format!("{}:Zone.Identifier", ro_blocked.to_string_lossy()),
            b"[ZoneTransfer]\r\nZoneId=3\r\n",
        )
        .unwrap();

        let ro_w = wide_null(&ro_blocked.to_string_lossy());
        let orig_ro = unsafe { GetFileAttributesW(PCWSTR(ro_w.as_ptr())) };
        unsafe {
            SetFileAttributesW(
                PCWSTR(ro_w.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(orig_ro | FILE_ATTRIBUTE_READONLY.0),
            )
            .unwrap();
        }

        assert!(!is_file_blocked(&plain));
        assert!(!is_file_blocked(&intranet));
        assert!(!is_file_blocked(&tmp));
        assert!(is_file_blocked(&blocked));
        assert!(is_file_blocked(&ro_blocked));

        let opts = QuickUtilOptions {
            enabled: true,
            unblock_file: true,
            ..Default::default()
        };
        let mut plain_entries = Vec::new();
        append_quick_util_item_entries(&mut plain_entries, std::slice::from_ref(&plain), opts);
        assert!(plain_entries.is_empty());

        let mut blocked_entries = Vec::new();
        append_quick_util_item_entries(
            &mut blocked_entries,
            &[plain.clone(), blocked.clone()],
            opts,
        );
        assert!(
            blocked_entries
                .iter()
                .any(|e| matches!(e, MenuEntry::Item { id: CMD_UNBLOCK_FILE, .. }))
        );

        let unblocked =
            unblock_file_paths(&[plain.clone(), intranet.clone(), blocked.clone(), ro_blocked.clone(), tmp.clone()]);
        assert_eq!(unblocked, vec![blocked.clone(), ro_blocked.clone()]);
        assert!(!is_file_blocked(&blocked));
        assert!(!is_file_blocked(&ro_blocked));
        // Read-only attribute must be preserved after unblocking.
        let after_ro = unsafe { GetFileAttributesW(PCWSTR(ro_w.as_ptr())) };
        assert_ne!(after_ro & FILE_ATTRIBUTE_READONLY.0, 0);
        // Intranet ZoneId=1 stream should be untouched.
        let intranet_ads_w = wide_null(&format!("{}:Zone.Identifier", intranet.to_string_lossy()));
        assert_ne!(
            unsafe { GetFileAttributesW(PCWSTR(intranet_ads_w.as_ptr())) },
            INVALID_FILE_ATTRIBUTES
        );

        unsafe {
            let _ = SetFileAttributesW(
                PCWSTR(ro_w.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(after_ro & !FILE_ATTRIBUTE_READONLY.0),
            );
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn quick_utilities_validation_rename_and_args() {
        assert_eq!(validate_extension_input(" .JSON "), Ok("JSON".into()));
        assert_eq!(validate_extension_input(""), Ok(String::new()));
        assert!(validate_extension_input("a/b").is_err());
        assert!(validate_extension_input("a*b").is_err());

        assert_eq!(
            target_path_with_extension(Path::new(r"C:\tmp\note.txt"), "md"),
            Some(PathBuf::from(r"C:\tmp\note.md"))
        );
        assert_eq!(
            target_path_with_extension(Path::new(r"C:\tmp\note.txt"), ""),
            Some(PathBuf::from(r"C:\tmp\note"))
        );
        assert_eq!(
            target_path_with_extension(Path::new(r"C:\tmp\note.txt"), "txt"),
            None
        );

        let tmp = std::env::temp_dir().join(format!("lynxmenu_util_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let f1 = tmp.join("alpha.txt");
        let f2 = tmp.join("beta.txt");
        let conflict = tmp.join("beta.md");
        std::fs::write(&f1, b"1").unwrap();
        std::fs::write(&f2, b"2").unwrap();
        std::fs::write(&conflict, b"keep").unwrap();

        let moved = change_extension_paths(&[f1.clone(), f2.clone(), tmp.clone()], "md");
        assert_eq!(moved.len(), 1);
        assert!(tmp.join("alpha.md").is_file());
        assert!(f2.is_file());
        assert_eq!(std::fs::read(&conflict).unwrap(), b"keep");

        let _ = std::fs::remove_dir_all(&tmp);

        let dlls = vec![PathBuf::from(r"C:\x\foo.DLL"), PathBuf::from(r"C:\x\bar.ocx")];
        assert!(is_com_library_path(&dlls[0]));
        assert!(is_com_library_path(&dlls[1]));
        assert!(!is_com_library_path(Path::new(r"C:\x\bar.txt")));
        assert_eq!(
            build_regsvr32_args(&dlls, false).as_deref(),
            Some("\"C:\\x\\foo.DLL\" \"C:\\x\\bar.ocx\"")
        );
        assert_eq!(
            build_regsvr32_args(&dlls, true).as_deref(),
            Some("/u \"C:\\x\\foo.DLL\" \"C:\\x\\bar.ocx\"")
        );
        assert!(build_take_ownership_args(&[PathBuf::from(r"C:\")]).is_none());
        let own = build_take_ownership_args(&[PathBuf::from(r"C:\tmp\locked.txt")]).unwrap();
        assert!(own.contains("takeown /f \"C:\\tmp\\locked.txt\" /a"));
        assert!(own.contains("*S-1-5-32-544:F"));

        let mut rows = vec![item(CMD_NEW_FOLDER, "Folder", None, false, "folder-plus")];
        let existing = vec![crate::shell_new::NewType {
            ext: ".txt".into(),
            label: "Text Document".into(),
            item_name: None,
            fill: crate::shell_new::NewFill::Empty,
            icon: None,
        }];
        append_quick_new_templates(&mut rows, &existing);
        assert!(rows.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_DATED_FOLDER, .. })));
        assert!(!rows.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_BLANK_TXT, .. })));
        assert!(rows.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_BLANK_JSON, .. })));
    }

    #[test]
    fn quick_select_helpers_rules_and_matching() {
        assert_eq!(same_type_filter(Path::new(r"C:\"), true), None);
        assert_eq!(
            same_type_filter(Path::new(r"C:\Docs\Photos"), true),
            Some(SameTypeFilter::Folders)
        );
        assert_eq!(
            same_type_filter(Path::new(r"C:\Docs\pic.PNG"), false),
            Some(SameTypeFilter::Extension("png".into()))
        );
        assert_eq!(
            same_type_filter(Path::new(r"C:\Docs\Makefile"), false),
            Some(SameTypeFilter::NoExtension)
        );

        let folders = SameTypeFilter::Folders;
        assert!(matches_same_type(true, "Subdir", &folders));
        assert!(!matches_same_type(false, "file.txt", &folders));

        let png = SameTypeFilter::Extension("png".into());
        assert!(matches_same_type(false, "hero.PNG", &png));
        assert!(!matches_same_type(true, "pics.png", &png));
        assert!(!matches_same_type(false, "hero.jpg", &png));

        let no_ext = SameTypeFilter::NoExtension;
        assert!(matches_same_type(false, "LICENSE", &no_ext));
        assert!(!matches_same_type(false, "a.txt", &no_ext));
        assert!(!matches_same_type(true, "Folder", &no_ext));

        let mut entries = Vec::new();
        append_quick_select_bg_entries(&mut entries, false, QuickSelectOptions::default());
        assert!(entries.is_empty());

        let submenu_opts = QuickSelectOptions {
            enabled: true,
            inline: false,
            same_type: true,
            desktop: false,
        };
        append_quick_select_bg_entries(&mut entries, false, submenu_opts);
        assert!(matches!(entries.first(), Some(MenuEntry::Item { id: CMD_SELECT_ALL, .. })));
        assert!(!entries.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_INVERT | CMD_SELECT_NONE, .. })));

        let mut desktop_entries = Vec::new();
        append_quick_select_bg_entries(&mut desktop_entries, true, submenu_opts);
        assert!(desktop_entries.is_empty());

        let inline_desktop = QuickSelectOptions {
            inline: true,
            desktop: true,
            ..submenu_opts
        };
        append_quick_select_bg_entries(&mut desktop_entries, true, inline_desktop);
        assert!(matches!(desktop_entries.first(), Some(MenuEntry::Item { id: CMD_SELECT_ALL, .. })));

        let mut item_sub = Vec::new();
        append_quick_select_item_entries(&mut item_sub, Some((Path::new(r"C:\a.png"), false)), false, submenu_opts);
        assert!(matches!(item_sub.first(), Some(MenuEntry::Submenu { children, .. }) if children.len() == 4));

        let mut item_multi = Vec::new();
        append_quick_select_item_entries(&mut item_multi, None, false, inline_desktop);
        assert_eq!(item_multi.len(), 3);
        assert!(item_multi.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_ALL, .. })));
        assert!(item_multi.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_INVERT, .. })));
        assert!(item_multi.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_NONE, .. })));

        let mut item_desktop_off = Vec::new();
        append_quick_select_item_entries(&mut item_desktop_off, Some((Path::new(r"C:\a.png"), false)), true, submenu_opts);
        assert!(item_desktop_off.is_empty());
    }

    #[test]
    fn copy_path_submenu_formats_and_context_rules() {
        let file = ExplorerTarget {
            folder: PathBuf::from(r"C:\My Docs"),
            selected: vec![PathBuf::from(r"C:\My Docs\report final.pdf")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };

        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_QUOTED).as_deref(),
            Some("\"C:\\My Docs\\report final.pdf\"")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_UNQUOTED).as_deref(),
            Some(r"C:\My Docs\report final.pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_FORWARD).as_deref(),
            Some("C:/My Docs/report final.pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_FILE_URI).as_deref(),
            Some("file:///C:/My%20Docs/report%20final.pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_PARENT).as_deref(),
            Some(r"C:\My Docs")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_NAME).as_deref(),
            Some("report final.pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_STEM).as_deref(),
            Some("report final")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_EXT).as_deref(),
            Some(".pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_WSL).as_deref(),
            Some("/mnt/c/My Docs/report final.pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_ESCAPED).as_deref(),
            Some(r"C:\\My Docs\\report final.pdf")
        );
        assert_eq!(
            format_copy_paths(&file, CMD_COPY_PATH_CD).as_deref(),
            Some("cd /d \"C:\\My Docs\"")
        );

        let MenuEntry::Submenu { children, .. } = build_copy_path_submenu_inner(
            &file,
            crate::config::CopyPathFormat::ForwardSlashes,
            false,
        ) else {
            panic!("expected Copy as path submenu");
        };
        assert!(matches!(
            children.first(),
            Some(MenuEntry::Item {
                id: CMD_COPY_PATH_FORWARD,
                shortcut: Some(sc),
                ..
            }) if sc == "Ctrl+Shift+C"
        ));
        assert!(!children.iter().any(|e| matches!(
            e,
            MenuEntry::Item {
                id: CMD_COPY_PATH_WSL | CMD_COPY_PATH_SHORTCUT_TARGET,
                ..
            }
        )));

        let lnk = ExplorerTarget {
            selected: vec![PathBuf::from(r"C:\My Docs\App.lnk")],
            ..file.clone()
        };
        let MenuEntry::Submenu { children: lnk_items, .. } = build_copy_path_submenu_inner(
            &lnk,
            crate::config::CopyPathFormat::Quoted,
            true,
        ) else {
            panic!("expected Copy as path submenu");
        };
        let lnk_ids: Vec<u32> = lnk_items
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert!(lnk_ids.contains(&CMD_COPY_PATH_SHORTCUT_TARGET));
        assert!(lnk_ids.contains(&CMD_COPY_PATH_WSL));
        assert!(lnk_ids.contains(&CMD_COPY_PATH_ESCAPED));
        assert!(lnk_ids.contains(&CMD_COPY_PATH_CD));

        let drive = ExplorerTarget {
            selected: vec![PathBuf::from(r"C:\")],
            ..file
        };
        let MenuEntry::Submenu { children: drive_items, .. } = build_copy_path_submenu_inner(
            &drive,
            crate::config::CopyPathFormat::Quoted,
            false,
        ) else {
            panic!("expected Copy as path submenu");
        };
        assert!(!drive_items.iter().any(|e| matches!(
            e,
            MenuEntry::Item {
                id: CMD_COPY_PATH_PARENT | CMD_COPY_PATH_EXT,
                ..
            }
        )));
    }

    #[test]
    fn go_to_command_id_ranges_cover_builtins_actions_and_dynamic_items() {
        assert!(is_go_to_cmd(CMD_GOTO_USER));
        assert!(is_go_to_cmd(CMD_GOTO_HOME));
        assert!(is_go_to_cmd(CMD_GOTO_TOOL_DEVICE_MGR));
        assert!(is_go_to_cmd(CMD_GOTO_ADD_CURRENT));
        assert!(is_go_to_cmd(CMD_GOTO_PIN_TOGGLE));
        assert!(is_go_to_cmd(CMD_GOTO_MANAGE));
        assert!(is_go_to_cmd(CMD_GOTO_CUSTOM_BASE));
        assert!(is_go_to_cmd(CMD_GOTO_DRIVE_BASE));
        assert!(is_go_to_cmd(CMD_GOTO_QA_BASE));
        assert!(!is_go_to_cmd(CMD_NEW_BLANK_HTML));
        assert!(!is_go_to_cmd(CMD_GOTO_MANAGE + 1));
    }

    #[test]
    fn copy_relative_path_tree_formatting_and_edge_cases() {
        let target = ExplorerTarget {
            folder: PathBuf::from(r"D:\Project\LynxMenu\src"),
            selected: vec![PathBuf::from(r"D:\Project\LynxMenu\src\ui.rs")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let Some(MenuEntry::Submenu { children, .. }) = build_copy_relative_submenu_inner(
            &target,
            crate::config::CopyPathFormat::Quoted,
            false,
        ) else {
            panic!("expected Copy relative path submenu");
        };
        // Header row, then root down: D:\, Project, LynxMenu, src, separator, Choose folder...
        let items: Vec<(u32, &str, Option<&str>)> = children
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item {
                    id,
                    label,
                    shortcut,
                    ..
                } => Some((*id, label.as_str(), shortcut.as_deref())),
                _ => None,
            })
            .collect();
        assert_eq!(items.len(), 6);
        assert_eq!(items[0], (CMD_COPY_RELATIVE_HEADER, "Relative to", Some("Copies")));
        assert_eq!(items[1], (CMD_COPY_RELATIVE_BASE, r"D:\", Some(r"Project\LynxMenu\src\ui.rs")));
        assert_eq!(items[2].1, "Project");
        assert_eq!(items[2].2, Some(r"LynxMenu\src\ui.rs"));
        assert_eq!(items[3].1, "LynxMenu");
        assert_eq!(items[3].2, Some(r"src\ui.rs"));
        assert_eq!(items[4].1, "src");
        assert_eq!(items[4].2, Some("ui.rs"));
        assert!(items.iter().all(|(_, label, _)| !label.contains('└')));
        assert_eq!(copy_relative_indent_px(CMD_COPY_RELATIVE_BASE), 0.0);
        assert_eq!(copy_relative_indent_px(CMD_COPY_RELATIVE_BASE + 2), 24.0);

        // Long previews use middle truncation so top rows stay distinct.
        let long_a = format_relative_preview(
            &[PathBuf::from(r"D:\Project\LynxMenu\LynxMenu\very-long-sub\i18n.rs")],
            Path::new(r"D:\"),
            false,
        );
        let long_b = format_relative_preview(
            &[PathBuf::from(r"D:\Project\LynxMenu\LynxMenu\very-long-sub\i18n.rs")],
            Path::new(r"D:\Project"),
            false,
        );
        assert!(long_a.starts_with(r"Project\…\"));
        assert!(long_b.starts_with(r"LynxMenu\…\"));
        assert_ne!(long_a, long_b);

        // Forward slashes when default Copy as path is ForwardSlashes.
        assert_eq!(
            relative_path_between(
                Path::new(r"D:\Project\LynxMenu\src\ui.rs"),
                Path::new(r"D:\Project\Other\sub"),
                true
            ),
            "../../LynxMenu/src/ui.rs"
        );
        // Case-insensitive common ancestor on multi-select.
        let multi = vec![
            PathBuf::from(r"D:\Project\LynxMenu\src\ui.rs"),
            PathBuf::from(r"d:\project\lynxmenu\src\main.rs"),
        ];
        let common = common_ancestor_dir(&multi, false).unwrap();
        assert_eq!(common, PathBuf::from(r"D:\Project\LynxMenu\src"));
        assert_eq!(
            format_relative_preview(&multi, &common, false),
            "ui.rs (+1)"
        );
        assert_eq!(
            format_relative_paths(&multi, &common, true).unwrap(),
            "ui.rs\r\nmain.rs"
        );
        // Drive root has no parent, so submenu is hidden.
        let drive = ExplorerTarget {
            folder: PathBuf::from(r"C:\"),
            selected: vec![PathBuf::from(r"C:\")],
            ..target.clone()
        };
        assert!(
            build_copy_relative_submenu_inner(
                &drive,
                crate::config::CopyPathFormat::Quoted,
                false
            )
            .is_none()
        );
        // Deep path caps ancestors and keeps root + ellipsis + tail.
        let deep = ExplorerTarget {
            folder: PathBuf::from(r"C:\a\b\c\d\e\f\g\h\i\j\k\l"),
            selected: vec![PathBuf::from(r"C:\a\b\c\d\e\f\g\h\i\j\k\l\file.txt")],
            ..target
        };
        let (capped, truncated) = relative_ancestor_bases(&deep);
        assert!(truncated);
        assert_eq!(capped.len(), MAX_RELATIVE_ANCESTORS);
        assert_eq!(capped[0], PathBuf::from(r"C:\"));
        assert_eq!(
            capped.last().unwrap(),
            &PathBuf::from(r"C:\a\b\c\d\e\f\g\h\i\j\k\l")
        );
        assert!(is_copy_relative_cmd(CMD_COPY_RELATIVE_BASE));
        assert!(is_copy_relative_cmd(CMD_COPY_RELATIVE_PICK));
        assert!(!is_copy_relative_cmd(CMD_COPY_PATH));
    }

    #[test]
    fn copy_file_hash_submenu_and_digests() {
        use crate::updater::HashAlgorithm;

        let dir = std::env::temp_dir().join(format!("lynxmenu_hash_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let a = dir.join("alpha.txt");
        let b = dir.join("beta.txt");
        let sub = dir.join("folder");
        std::fs::write(&a, b"abc").expect("write alpha");
        std::fs::write(&b, b"").expect("write beta");
        std::fs::create_dir_all(&sub).expect("create sub");

        assert!(build_copy_hash_submenu(std::slice::from_ref(&sub)).is_none());
        let Some(MenuEntry::Submenu { children, .. }) =
            build_copy_hash_submenu(&[sub.clone(), a.clone()])
        else {
            panic!("expected Copy hash submenu when selection contains a file");
        };
        let ids: Vec<u32> = children
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(
            ids,
            vec![
                CMD_COPY_HASH_SHA256,
                CMD_COPY_HASH_SHA512,
                CMD_COPY_HASH_SHA1,
                CMD_COPY_HASH_MD5,
            ]
        );

        assert_eq!(
            format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Md5).as_deref(),
            Some("900150983cd24fb0d6963f7d28e17f72")
        );
        assert_eq!(
            format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Sha1).as_deref(),
            Some("a9993e364706816aba3e25717850c26c9cd0d89d")
        );
        assert_eq!(
            format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Sha256).as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Sha512).as_deref(),
            Some(
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
            )
        );
        assert_eq!(
            format_file_hashes(&[sub, a.clone(), b], HashAlgorithm::Sha256).as_deref(),
            Some(
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  alpha.txt\r\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  beta.txt"
            )
        );
        assert!(format_file_hashes_with_progress(&[a], HashAlgorithm::Sha256, &mut |_| false).is_none());
        assert_eq!(crate::updater::hash_buffer_size(100), 64 * 1024);
        assert_eq!(crate::updater::hash_buffer_size(500 * 1024), 500 * 1024);
        assert_eq!(crate::updater::hash_buffer_size(50 * 1024 * 1024), 1024 * 1024);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_file_contents_detection_and_formats() {
        // Menu label and visibility rules (zero disk I/O).
        let Some(MenuEntry::Item { id, label, icon, .. }) =
            build_copy_file_contents_entry(&[PathBuf::from("photo.webp")])
        else {
            panic!("expected Copy image entry for .webp");
        };
        assert_eq!(id, CMD_COPY_FILE_CONTENTS);
        assert_eq!(label, "Copy image");
        assert!(matches!(icon, Some(MenuIcon::Named(ref n)) if n == "copy"));

        let Some(MenuEntry::Item { label, icon, .. }) =
            build_copy_file_contents_entry(&[PathBuf::from("notes.txt")])
        else {
            panic!("expected Copy file contents entry for .txt");
        };
        assert_eq!(label, "Copy file contents");
        assert!(matches!(icon, Some(MenuIcon::Named(ref n)) if n == "file-text"));

        assert!(build_copy_file_contents_entry(&[PathBuf::from("app.exe")]).is_none());
        assert!(build_copy_file_contents_entry(&[PathBuf::from("a.txt"), PathBuf::from("b.txt")]).is_none());

        // Text decoding: UTF-8, UTF-8 BOM, UTF-16 LE/BE, binary rejection.
        assert_eq!(decode_text_bytes(b"").as_deref(), Some(""));
        assert_eq!(decode_text_bytes(b"hello").as_deref(), Some("hello"));
        assert_eq!(decode_text_bytes(b"\xEF\xBB\xBFhello").as_deref(), Some("hello"));
        assert_eq!(decode_text_bytes(b"\xFF\xFEh\x00i\x00").as_deref(), Some("hi"));
        assert_eq!(decode_text_bytes(b"\xFE\xFF\x00h\x00i").as_deref(), Some("hi"));
        assert!(decode_text_bytes(b"abc\x00def").is_none());

        // CF_HTML offsets point directly at the fragment body.
        let cf_html = format_cf_html("<html><body><b>Hi</b></body></html>");
        let cf_str = std::str::from_utf8(&cf_html[..cf_html.len() - 1]).expect("utf8 cf_html");
        let start_frag: usize = cf_str
            .lines()
            .find_map(|l| l.strip_prefix("StartFragment:"))
            .unwrap()
            .parse()
            .unwrap();
        let end_frag: usize = cf_str
            .lines()
            .find_map(|l| l.strip_prefix("EndFragment:"))
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(&cf_str[start_frag..end_frag], "<b>Hi</b>");

        // Image magic detection.
        assert!(looks_like_image_magic(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        assert!(looks_like_image_magic(b"RIFF\x00\x00\x00\x00WEBP"));
        assert!(!looks_like_image_magic(b"plain text"));

        // Real 1x2 uncompressed 24-bit BMP decoded by WIC into PNG + bottom-up 32-bit CF_DIB.
        let mut bmp = Vec::with_capacity(54 + 8);
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&(62u32).to_le_bytes()); // file size
        bmp.extend_from_slice(&0u32.to_le_bytes()); // reserved
        bmp.extend_from_slice(&(54u32).to_le_bytes()); // pixel offset
        bmp.extend_from_slice(&(40u32).to_le_bytes()); // BITMAPINFOHEADER size
        bmp.extend_from_slice(&(1i32).to_le_bytes()); // width
        bmp.extend_from_slice(&(2i32).to_le_bytes()); // height (bottom-up)
        bmp.extend_from_slice(&(1u16).to_le_bytes()); // planes
        bmp.extend_from_slice(&(24u16).to_le_bytes()); // bpp
        bmp.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        bmp.extend_from_slice(&(8u32).to_le_bytes()); // image size
        bmp.extend_from_slice(&[0u8; 16]); // dpi + colors
        bmp.extend_from_slice(&[0xFF, 0x00, 0x00, 0x00]); // bottom row: blue + pad
        bmp.extend_from_slice(&[0x00, 0x00, 0xFF, 0x00]); // top row: red + pad

        let (png_out, dib_out) =
            decode_image_to_clipboard_formats(&bmp, false).expect("decode 1x2 bmp");
        assert!(is_png_magic(&png_out));
        assert_eq!(dib_out.len(), 40 + 8);
        let dib_w = i32::from_le_bytes(dib_out[4..8].try_into().unwrap());
        let dib_h = i32::from_le_bytes(dib_out[8..12].try_into().unwrap());
        assert_eq!((dib_w, dib_h), (1, 2));
        // Bottom row in CF_DIB should be blue (B=255, G=0, R=0, A=255).
        assert_eq!(&dib_out[40..44], &[0xFF, 0x00, 0x00, 0xFF]);
        // Top row in CF_DIB should be red (B=0, G=0, R=255, A=255).
        assert_eq!(&dib_out[44..48], &[0x00, 0x00, 0xFF, 0xFF]);
    }

    #[test]
    fn folder_size_scan_counts_and_truncates_cleanly() {
        let base = std::env::temp_dir().join(format!(
            "lynxmenu_folder_size_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let sub = base.join("sub");
        let empty = base.join("empty");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(base.join("a.bin"), vec![1u8; 100]).unwrap();
        std::fs::write(sub.join("b.bin"), vec![2u8; 250]).unwrap();

        let stats = scan_paths_for_size(
            std::slice::from_ref(&base),
            100,
            std::time::Duration::from_secs(5),
            || false,
        )
        .expect("scan succeeds");
        assert_eq!(stats.total_bytes, 350);
        assert_eq!(stats.files, 2);
        assert_eq!(stats.folders, 2);
        assert!(!stats.truncated);
        assert!(!stats.had_errors);

        let mixed = scan_paths_for_size(
            &[sub.clone(), base.join("a.bin")],
            100,
            std::time::Duration::from_secs(5),
            || false,
        )
        .expect("mixed scan succeeds");
        assert_eq!(mixed.total_bytes, 350);
        assert_eq!(mixed.files, 2);
        assert_eq!(mixed.folders, 1);

        let capped = scan_paths_for_size(
            std::slice::from_ref(&base),
            1,
            std::time::Duration::from_secs(5),
            || false,
        )
        .expect("capped scan succeeds");
        assert!(capped.truncated);

        assert!(
            scan_paths_for_size(
                std::slice::from_ref(&base),
                100,
                std::time::Duration::from_secs(5),
                || true,
            )
            .is_none()
        );

        let prev_lang = crate::i18n::active_language();
        crate::i18n::set_active_language(crate::i18n::Language::English);
        let placeholder = MenuEntry::Submenu {
            label: "Folder size".into(),
            disabled: false,
            icon: None,
            mnemonic: None,
            children: vec![loading_placeholder()],
        };
        assert_eq!(
            folder_size_lazy_label_in(std::slice::from_ref(&placeholder)).as_deref(),
            Some("folder size")
        );
        let all_opts = FolderSizeOptions {
            enabled: true,
            inline: false,
            show_size: true,
            show_files: true,
            show_folders: true,
            show_items: true,
        };
        let entries = build_folder_size_entries_from_stats(stats, all_opts);
        assert_eq!(entries.len(), 4);
        assert!(matches!(
            &entries[0],
            MenuEntry::Item {
                id: CMD_FOLDER_SIZE_BYTES,
                shortcut: Some(s),
                ..
            } if s == "350 B"
        ));
        assert!(matches!(
            &entries[3],
            MenuEntry::Item {
                id: CMD_FOLDER_SIZE_ITEMS,
                shortcut: Some(s),
                ..
            } if s == "4"
        ));
        let partial_entries = build_folder_size_entries_from_stats(capped, all_opts);
        assert_eq!(partial_entries.len(), 6);
        let size_only_inline = FolderSizeOptions {
            enabled: true,
            inline: true,
            show_size: true,
            show_files: false,
            show_folders: false,
            show_items: false,
        };
        let inline_entries = build_folder_size_entries_from_stats(capped, size_only_inline);
        assert_eq!(inline_entries.len(), 1);
        assert!(matches!(
            &inline_entries[0],
            MenuEntry::Item {
                id: CMD_FOLDER_SIZE_BYTES,
                shortcut: Some(s),
                disabled: false,
                ..
            } if s == "100 B+" || s.ends_with('+')
        ));
        let filled = MenuEntry::Submenu {
            label: "Folder size".into(),
            disabled: false,
            icon: None,
            mnemonic: None,
            children: entries,
        };
        assert!(folder_size_lazy_label_in(&[filled]).is_none());
        crate::i18n::set_active_language(prev_lang);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn desktop_file_and_folder_menus_localize_to_zh_cn() {
        let s = crate::i18n::Language::ChineseSimplified.strings();
        let entry_labels = |entries: &[MenuEntry]| -> Vec<String> {
            entries
                .iter()
                .filter_map(|e| match e {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        Some(label.clone())
                    }
                    MenuEntry::Separator => None,
                })
                .collect()
        };

        let desktop = target_desktop();
        let desk_menu = build_menu_with_hoisted_mode(&desktop, true, None, true, &[], s);
        assert_eq!(
            desk_menu
                .top_actions
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            vec!["粘贴"]
        );
        let desk_labels = entry_labels(&desk_menu.items);
        for expected in [
            "查看",
            "排序方式",
            "刷新",
            "撤销",
            "新建",
            "显示设置",
            "个性化",
            "在终端中打开",
            "应用扩展",
            "显示更多选项",
        ] {
            assert!(
                desk_labels.iter().any(|l| l == expected),
                "missing zh-CN desktop label `{expected}` in {desk_labels:?}"
            );
        }

        let MenuEntry::Submenu { children: view_children, .. } =
            build_view_submenu_inner(&desktop, ViewToggleOptions::default(), s)
        else {
            panic!("expected View submenu");
        };
        let view_labels = entry_labels(&view_children);
        assert!(view_labels.contains(&"大图标".to_string()));
        assert!(view_labels.contains(&"自动排列图标".to_string()));
        assert!(view_labels.contains(&"显示桌面图标".to_string()));

        let MenuEntry::Submenu { children: sort_children, .. } = build_sort_submenu(&desktop, s)
        else {
            panic!("expected Sort by submenu");
        };
        let sort_labels = entry_labels(&sort_children);
        assert_eq!(sort_labels, vec!["名称", "大小", "项目类型", "修改日期"]);

        let file_target = ExplorerTarget {
            folder: PathBuf::from(r"C:\Temp"),
            selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        let file_menu = build_menu_with_hoisted_mode(&file_target, false, None, true, &[], s);
        assert_eq!(
            file_menu
                .top_actions
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            vec!["剪切", "复制", "重命名", "共享", "删除"]
        );
        let file_labels = entry_labels(&file_menu.items);
        for expected in [
            "打开",
            "打开方式",
            "发送到",
            "复制文件地址",
            "压缩为",
            "添加到收藏夹",
            "属性",
            "应用扩展",
            "显示更多选项",
        ] {
            assert!(
                file_labels.iter().any(|l| l == expected),
                "missing zh-CN file label `{expected}` in {file_labels:?}"
            );
        }

        let dir_target = ExplorerTarget {
            selected: vec![std::env::temp_dir()],
            ..file_target
        };
        let dir_menu = build_menu_with_hoisted_mode(&dir_target, false, None, true, &[], s);
        let dir_labels = entry_labels(&dir_menu.items);
        for expected in [
            "打开",
            "在新标签页中打开",
            "在新窗口中打开",
            "固定到快速访问",
            "固定到“开始”菜单",
            "属性",
            "在终端中打开",
        ] {
            assert!(
                dir_labels.iter().any(|l| l == expected),
                "missing zh-CN folder label `{expected}` in {dir_labels:?}"
            );
        }

        let prev_lang = crate::i18n::active_language();
        crate::i18n::set_active_language(crate::i18n::Language::ChineseSimplified);
        assert_eq!(normalize_label("新建"), "new");
        assert_eq!(normalize_label("查看"), "view");
        assert_eq!(normalize_label("排序方式"), "sort by");
        assert_eq!(normalize_label("复制文件地址"), "copy as path");
        assert_eq!(normalize_label("删除"), "delete");
        assert_eq!(normalize_label("应用扩展"), "app extensions");
        assert_eq!(normalize_label("显示更多选项"), "show more options");
        crate::i18n::set_active_language(prev_lang);
    }
}
