//! Direct binary Windows 11 Jump List reader (`.customDestinations-ms` and
//! `.automaticDestinations-ms`) and taskbar app button menu builder/executor.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use lynxmenu_protocol::{MenuEntry, MenuIcon, MenuRequest};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::System::Com::StructuredStorage::StgOpenStorage;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoUninitialize, IPersistStream, STATFLAG_NONAME, STGM_READ,
    STGM_SHARE_DENY_WRITE, STGM_SHARE_EXCLUSIVE,
};
use windows::Win32::System::DataExchange::GlobalGetAtomNameW;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellLinkW, SHCreateMemStream, SHFILEINFOW, SHGFI_ICON,
    SHGFI_SMALLICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW, SLGP_RAWPATH, ShellExecuteW,
    ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetIconInfo, GetPropW, GetWindowTextW, GetWindowThreadProcessId,
    ICONINFO, IsWindow, IsWindowVisible, PostMessageW, SW_SHOWNORMAL, WM_CLOSE,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR};

use super::wide_null;

const MAX_CACHE_APPS: usize = 16;
const MAX_AUTO_ITEMS: usize = 13;
const MAX_CUSTOM_ITEMS: usize = 12;
const MAX_ICON_BYTES: usize = 64 * 1024;
const CATEGORY_FOOTER: u32 = 0xBABF_FBAB;
const CLSID_SHELL_LINK: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];

// `System.AppUserModel.*` window property names (stored by Windows as global atoms).
pub(crate) const PROP_AUMID: &str = "{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3} 5";
const PROP_RELAUNCH_DISPLAY: &str = "{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3} 4";
const PROP_RELAUNCH_ICON: &str = "{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3} 3";
const PROP_RELAUNCH_CMD: &str = "{9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3} 2";

// `PKEY_Title` and `PKEY_AppUserModel_IsDestListSeparator` GUIDs (little-endian bytes).
const FMTID_SUMMARY_INFO: [u8; 16] = [
    0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9,
];
const FMTID_APP_USER_MODEL: [u8; 16] = [
    0x55, 0x28, 0x4C, 0x9F, 0x79, 0x9F, 0x39, 0x4B, 0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3,
];

pub const CMD_APP_LAUNCH: u32 = 1;
pub const CMD_APP_TOGGLE_PIN: u32 = 2;
pub const CMD_APP_END_TASK: u32 = 3;
pub const CMD_APP_CLOSE: u32 = 4;
pub const CMD_APP_ITEM_BASE: u32 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppJumpListTarget {
    pub automation_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug)]
struct ResolvedApp {
    app_name: String,
    app_id: Option<String>,
    exe_path: Option<String>,
    relaunch_cmd: Option<String>,
    pinned_lnk: Option<PathBuf>,
    hwnds: Vec<isize>,
    pids: Vec<u32>,
    hash: Option<String>,
    app_icon: Option<MenuIcon>,
}

#[derive(Clone, Debug)]
pub(super) struct JumpListItem {
    pub(super) title: String,
    pub(super) target: String,
    pub(super) args: String,
    pub(super) workdir: String,
    pub(super) show_cmd: i32,
    pub(super) is_separator: bool,
    pub(super) icon: Option<MenuIcon>,
}

#[derive(Clone, Debug)]
struct JumpListSection {
    title: String,
    is_tasks: bool,
    items: Vec<JumpListItem>,
}

#[derive(Clone, Debug)]
struct CachedJumpList {
    auto_mtime: Option<SystemTime>,
    cust_mtime: Option<SystemTime>,
    sections: Vec<JumpListSection>,
    last_used: u64,
}

#[derive(Clone, Debug)]
struct CachedActiveMenu {
    items: Vec<JumpListItem>,
    app: ResolvedApp,
}

#[derive(Clone, Debug)]
struct PinnedShortcut {
    lnk_path: PathBuf,
    app_id: Option<String>,
    target: String,
    args: String,
    name: String,
}

#[derive(Default)]
struct PinnedCache {
    dir_mtime: Option<SystemTime>,
    items: Vec<PinnedShortcut>,
}

static JL_CACHE: OnceLock<Mutex<HashMap<String, CachedJumpList>>> = OnceLock::new();
static ACTIVE_MENU: OnceLock<Mutex<Option<CachedActiveMenu>>> = OnceLock::new();
static PINNED_CACHE: OnceLock<Mutex<PinnedCache>> = OnceLock::new();
static USE_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn jl_cache() -> &'static Mutex<HashMap<String, CachedJumpList>> {
    JL_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn active_menu() -> &'static Mutex<Option<CachedActiveMenu>> {
    ACTIVE_MENU.get_or_init(|| Mutex::new(None))
}

fn pinned_cache() -> &'static Mutex<PinnedCache> {
    PINNED_CACHE.get_or_init(|| Mutex::new(PinnedCache::default()))
}

/// Computes Windows' 64-bit Jump List CRC hash for an `AppUserModelID` or normalized path.
pub(crate) fn app_id_hash(app_id: &str) -> String {
    const POLY: u64 = 0x92C6_4265_D321_39A4;
    static TABLE: OnceLock<[u64; 256]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u64; 256];
        for i in 0..256u64 {
            let mut v = i;
            for _ in 0..8 {
                v = if (v & 1) != 0 {
                    (v >> 1) ^ POLY
                } else {
                    v >> 1
                };
            }
            t[i as usize] = v;
        }
        t
    });
    let mut crc = u64::MAX;
    for unit in app_id.to_uppercase().encode_utf16() {
        for b in unit.to_le_bytes() {
            crc = table[((crc ^ u64::from(b)) & 0xFF) as usize] ^ (crc >> 8);
        }
    }
    format!("{crc:016x}")
}

fn expand_env(raw: &str) -> String {
    if !raw.contains('%') {
        return raw.to_string();
    }
    let wide = wide_null(raw);
    let mut buf = vec![0u16; raw.len().max(260) * 2];
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(wide.as_ptr()), Some(&mut buf)) };
    if n == 0 || n as usize > buf.len() {
        return raw.to_string();
    }
    String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)])
}

fn parse_icon_location(raw: &str) -> Option<(String, i32)> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    if let Some((path, idx_str)) = trimmed.rsplit_once(',') {
        let idx = idx_str.trim().parse::<i32>().ok()?;
        let clean = path.trim().trim_matches('"');
        if !clean.is_empty() {
            return Some((clean.to_string(), idx));
        }
    }
    Some((trimmed.to_string(), 0))
}

fn read_u16_le(d: &[u8], off: usize) -> Option<u16> {
    let b = d.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32_le(d: &[u8], off: usize) -> Option<u32> {
    let b = d.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_i32_le(d: &[u8], off: usize) -> Option<i32> {
    Some(read_u32_le(d, off)? as i32)
}

fn read_u64_le(d: &[u8], off: usize) -> Option<u64> {
    let b = d.get(off..off + 8)?;
    Some(u64::from_le_bytes([
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
    ]))
}

fn read_prop_string(typed: &[u8], vt: u16) -> Option<String> {
    let raw_len = read_u32_le(typed, 4)? as usize;
    let byte_len = match vt {
        // VT_LPWSTR stores character count; VT_BSTR stores byte length.
        31 => raw_len.checked_mul(2)?,
        8 => raw_len,
        _ => return None,
    };
    let raw = typed.get(8..8 + byte_len)?;
    let s = decode_utf16_le(raw);
    (!s.is_empty()).then_some(s)
}

fn decode_utf16_le(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Computes the byte length of a serialized ShellLink starting right AFTER its 16-byte CLSID.
fn shell_link_payload_len(d: &[u8]) -> Option<usize> {
    let hdr_size = read_u32_le(d, 0)? as usize;
    if hdr_size < 0x4C || d.len() < hdr_size {
        return None;
    }
    let flags = read_u32_le(d, 20)?;
    let mut pos = hdr_size;
    if (flags & 0x01) != 0 {
        // HasLinkTargetIDList
        let idl_size = read_u16_le(d, pos)? as usize;
        pos = pos.checked_add(2 + idl_size)?;
    }
    if (flags & 0x02) != 0 {
        // HasLinkInfo
        let li_size = read_u32_le(d, pos)? as usize;
        pos = pos.checked_add(li_size)?;
    }
    let is_unicode = (flags & 0x80) != 0;
    for bit in [0x04u32, 0x08, 0x10, 0x20, 0x40] {
        if (flags & bit) != 0 {
            let cch = read_u16_le(d, pos)? as usize;
            let stride = if is_unicode { 2 } else { 1 };
            pos = pos.checked_add(2 + cch.checked_mul(stride)?)?;
        }
    }
    // ExtraData blocks terminated by block size < 4.
    while pos + 4 <= d.len() {
        let blk = read_u32_le(d, pos)? as usize;
        if blk < 4 {
            return Some(pos + 4);
        }
        if blk > d.len() - pos {
            return None;
        }
        pos += blk;
    }
    Some(pos)
}

#[derive(Default)]
struct LnkProps {
    title: Option<String>,
    app_id: Option<String>,
    is_separator: bool,
    env_icon: Option<String>,
}

/// Extracts `PKEY_Title`, `PKEY_AppUserModel_ID`, and `IsDestListSeparator` directly from a
/// ShellLink payload's `ExtraData` blocks (starting immediately after the 16-byte CLSID).
fn parse_lnk_extra_props(d: &[u8]) -> LnkProps {
    let mut out = LnkProps::default();
    let Some(hdr_size) = read_u32_le(d, 0).map(|v| v as usize) else {
        return out;
    };
    let Some(flags) = read_u32_le(d, 20) else {
        return out;
    };
    if hdr_size < 0x4C || d.len() < hdr_size {
        return out;
    }
    let mut pos = hdr_size;
    if (flags & 0x01) != 0 {
        let Some(n) = read_u16_le(d, pos) else {
            return out;
        };
        pos = pos.saturating_add(2 + n as usize);
    }
    if (flags & 0x02) != 0 {
        let Some(n) = read_u32_le(d, pos) else {
            return out;
        };
        pos = pos.saturating_add(n as usize);
    }
    let stride = if (flags & 0x80) != 0 { 2usize } else { 1usize };
    for bit in [0x04u32, 0x08, 0x10, 0x20, 0x40] {
        if (flags & bit) != 0 {
            let Some(cch) = read_u16_le(d, pos) else {
                return out;
            };
            pos = pos.saturating_add(2 + (cch as usize) * stride);
        }
    }
    while pos + 8 <= d.len() {
        let Some(blk_size) = read_u32_le(d, pos).map(|v| v as usize) else {
            break;
        };
        if blk_size < 4 || blk_size > d.len() - pos {
            break;
        }
        let sig = read_u32_le(d, pos + 4).unwrap_or(0);
        let body = &d[pos + 8..pos + blk_size];
        if sig == 0xA000_0009 {
            // PropertyStoreDataBlock (sequence of SerializedPropertyStorage)
            let mut sp = 0usize;
            while sp + 24 <= body.len() {
                let st_size = read_u32_le(body, sp).unwrap_or(0) as usize;
                if st_size < 24 || st_size > body.len() - sp {
                    break;
                }
                let storage = &body[sp..sp + st_size];
                if storage.get(4..8) == Some(b"1SPS")
                    && let Some(fmtid) = storage.get(8..24)
                {
                    let mut vp = 24usize;
                    while vp + 9 <= storage.len() {
                        let val_size = read_u32_le(storage, vp).unwrap_or(0) as usize;
                        if val_size < 9 || val_size > storage.len() - vp {
                            break;
                        }
                        let val_id = read_u32_le(storage, vp + 4).unwrap_or(0);
                        let typed = &storage[vp + 9..vp + val_size];
                        if typed.len() >= 4 {
                            let vt = read_u16_le(typed, 0).unwrap_or(0);
                            if fmtid == FMTID_SUMMARY_INFO && val_id == 2 {
                                if let Some(s) = read_prop_string(typed, vt) {
                                    out.title = Some(s);
                                }
                            } else if fmtid == FMTID_APP_USER_MODEL && val_id == 5 {
                                if let Some(s) = read_prop_string(typed, vt) {
                                    out.app_id = Some(s);
                                }
                            } else if fmtid == FMTID_APP_USER_MODEL && val_id == 6 && vt == 11 {
                                // VT_BOOL (-1 = TRUE)
                                if let Some(b) = read_u16_le(typed, 4) {
                                    out.is_separator = b != 0;
                                }
                            }
                        }
                        vp += val_size;
                    }
                }
                sp += st_size;
            }
        } else if sig == 0xA000_0007 && body.len() >= 780 {
            // IconEnvironmentDataBlock: 260 ANSI + 520 UTF-16LE bytes.
            let s = decode_utf16_le(&body[260..780]);
            if !s.is_empty() {
                out.env_icon = Some(s);
            }
        }
        pos += blk_size;
    }
    out
}

fn parse_lnk_bytes(payload: &[u8], fallback_title: Option<&str>) -> Option<JumpListItem> {
    let props = parse_lnk_extra_props(payload);
    if props.is_separator {
        return Some(JumpListItem {
            title: String::new(),
            target: String::new(),
            args: String::new(),
            workdir: String::new(),
            show_cmd: SW_SHOWNORMAL.0,
            is_separator: true,
            icon: None,
        });
    }

    let sl: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let persist: IPersistStream = sl.cast().ok()?;
    let stream = unsafe { SHCreateMemStream(Some(payload)) }?;
    let loaded = unsafe { persist.Load(&stream) };
    if loaded.is_err() {
        return None;
    }

    let mut path_buf = [0u16; 1024];
    let _ = unsafe { sl.GetPath(&mut path_buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32) };
    let target = decode_u16_slice(&path_buf);

    let mut args_buf = [0u16; 2048];
    let _ = unsafe { sl.GetArguments(&mut args_buf) };
    let args = decode_u16_slice(&args_buf);

    let mut dir_buf = [0u16; 512];
    let _ = unsafe { sl.GetWorkingDirectory(&mut dir_buf) };
    let workdir = decode_u16_slice(&dir_buf);

    let mut desc_buf = [0u16; 512];
    let _ = unsafe { sl.GetDescription(&mut desc_buf) };
    let desc = decode_u16_slice(&desc_buf);

    let mut icon_buf = [0u16; 1024];
    let mut icon_idx = 0i32;
    let _ = unsafe { sl.GetIconLocation(&mut icon_buf, &raw mut icon_idx) };
    let icon_path_raw = decode_u16_slice(&icon_buf);
    let icon_path = if !icon_path_raw.is_empty() {
        expand_env(&icon_path_raw)
    } else if let Some(env_p) = props.env_icon {
        expand_env(&env_p)
    } else {
        target.clone()
    };

    let show_cmd = unsafe { sl.GetShowCmd() }.map(|c| c.0).unwrap_or(SW_SHOWNORMAL.0);

    let title = props
        .title
        .filter(|s| !s.trim().is_empty())
        .or_else(|| (!desc.trim().is_empty()).then_some(desc))
        .or_else(|| {
            fallback_title
                .map(|s| s.to_string())
                .filter(|s| !s.trim().is_empty())
        })
        .or_else(|| {
            Path::new(&target)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
        })?;

    if target.is_empty() && args.is_empty() {
        return None;
    }

    let icon = extract_icon_ico(&icon_path, icon_idx)
        .or_else(|| (!target.is_empty()).then(|| extract_icon_ico(&target, 0)).flatten())
        .map(MenuIcon::Ico);

    Some(JumpListItem {
        title,
        target,
        args,
        workdir,
        show_cmd,
        is_separator: false,
        icon,
    })
}

fn decode_u16_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[derive(Debug)]
enum CustomCategory {
    Custom { title: String, lnks: Vec<Vec<u8>> },
    Known(u32), // 1 = Frequent, 2 = Recent
    Tasks(Vec<Vec<u8>>),
}

fn parse_custom_destinations_raw(data: &[u8]) -> Vec<CustomCategory> {
    if data.len() < 12 {
        return Vec::new();
    }
    let Some(cat_count) = read_u32_le(data, 4) else {
        return Vec::new();
    };
    let mut pos = 12usize;
    let mut out = Vec::new();

    for _ in 0..cat_count.min(32) {
        let Some(cat_type) = read_u32_le(data, pos) else {
            break;
        };
        pos += 4;
        match cat_type {
            0 => {
                let Some(tlen) = read_u16_le(data, pos) else {
                    break;
                };
                pos += 2;
                let byte_len = (tlen as usize).saturating_mul(2);
                let Some(raw_title) = data.get(pos..pos + byte_len) else {
                    break;
                };
                let title = decode_utf16_le(raw_title);
                pos += byte_len;
                let Some(count) = read_u32_le(data, pos) else {
                    break;
                };
                pos += 4;
                let Some((lnks, next)) = read_lnk_sequence(data, pos, count as usize) else {
                    break;
                };
                pos = next;
                out.push(CustomCategory::Custom { title, lnks });
            }
            1 => {
                let Some(known_kind) = read_u32_le(data, pos) else {
                    break;
                };
                pos += 4;
                out.push(CustomCategory::Known(known_kind));
            }
            2 => {
                let Some(count) = read_u32_le(data, pos) else {
                    break;
                };
                pos += 4;
                let Some((lnks, next)) = read_lnk_sequence(data, pos, count as usize) else {
                    break;
                };
                pos = next;
                out.push(CustomCategory::Tasks(lnks));
            }
            _ => break,
        }
        if let Some(footer) = read_u32_le(data, pos) {
            if footer != CATEGORY_FOOTER {
                break;
            }
            pos += 4;
        }
    }
    out
}

fn read_lnk_sequence(data: &[u8], mut pos: usize, count: usize) -> Option<(Vec<Vec<u8>>, usize)> {
    let mut lnks = Vec::with_capacity(count.min(32));
    for _ in 0..count.min(64) {
        if data.get(pos..pos + 16) != Some(&CLSID_SHELL_LINK) {
            return None;
        }
        pos += 16;
        let payload_len = shell_link_payload_len(&data[pos..])?;
        lnks.push(data[pos..pos + payload_len].to_vec());
        pos += payload_len;
    }
    Some((lnks, pos))
}

#[derive(Debug)]
struct AutoDestEntry {
    entry_id: u64,
    pin_index: i32,
    data: String,
    access_count: f32,
    last_access: u64,
}

fn parse_dest_list_v3_plus(buf: &[u8]) -> Vec<AutoDestEntry> {
    if buf.len() < 32 {
        return Vec::new();
    }
    let version = read_u32_le(buf, 0).unwrap_or(0);
    if version < 3 {
        return Vec::new();
    }
    let count = read_u32_le(buf, 4).unwrap_or(0).min(256) as usize;
    let mut pos = 32usize;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 130 > buf.len() {
            break;
        }
        let entry_id = read_u64_le(buf, pos + 88).unwrap_or(0);
        let access_count = read_u32_le(buf, pos + 96)
            .map(f32::from_bits)
            .unwrap_or(0.0);
        let last_access = read_u64_le(buf, pos + 100).unwrap_or(0);
        let pin_index = read_i32_le(buf, pos + 108).unwrap_or(-1);
        let path_len = read_u16_le(buf, pos + 128).unwrap_or(0) as usize;
        let path_bytes = path_len.saturating_mul(2);
        let Some(raw) = buf.get(pos + 130..pos + 130 + path_bytes) else {
            break;
        };
        let data = decode_utf16_le(raw);
        entries.push(AutoDestEntry {
            entry_id,
            pin_index,
            data,
            access_count,
            last_access,
        });
        pos += 130 + path_bytes + 4;
    }
    entries
}

fn read_auto_destinations(path: &Path, want_frequent: bool) -> (Vec<JumpListItem>, Vec<JumpListItem>) {
    let path_w = wide_null(&path.to_string_lossy());
    let stg_mode = STGM_READ | STGM_SHARE_DENY_WRITE;
    let stm_mode = STGM_READ | STGM_SHARE_EXCLUSIVE;
    let Ok(stg) = (unsafe { StgOpenStorage(PCWSTR(path_w.as_ptr()), None, stg_mode, None, 0) })
    else {
        return (Vec::new(), Vec::new());
    };

    let dest_name = wide_null("DestList");
    let Ok(dest_stm) = (unsafe { stg.OpenStream(PCWSTR(dest_name.as_ptr()), None, stm_mode, 0) })
    else {
        return (Vec::new(), Vec::new());
    };
    let mut stat = Default::default();
    if unsafe { dest_stm.Stat(&raw mut stat, STATFLAG_NONAME) }.is_err() {
        return (Vec::new(), Vec::new());
    }
    let size = stat.cbSize.min(512 * 1024) as usize;
    let mut buf = vec![0u8; size];
    let mut read = 0u32;
    let _ = unsafe { dest_stm.Read(buf.as_mut_ptr().cast(), size as u32, Some(&raw mut read)) };
    buf.truncate(read as usize);

    let mut entries = parse_dest_list_v3_plus(&buf);
    let mut pinned_entries: Vec<&AutoDestEntry> =
        entries.iter().filter(|e| e.pin_index >= 0).collect();
    pinned_entries.sort_by_key(|e| e.pin_index);

    let mut other_entries: Vec<&AutoDestEntry> =
        entries.iter().filter(|e| e.pin_index < 0).collect();
    if want_frequent {
        other_entries.sort_by(|a, b| {
            b.access_count
                .total_cmp(&a.access_count)
                .then_with(|| b.last_access.cmp(&a.last_access))
        });
    } else {
        other_entries.sort_by(|a, b| b.last_access.cmp(&a.last_access));
    }

    let load_entry = |entry: &AutoDestEntry| -> Option<JumpListItem> {
        let name = wide_null(&format!("{:x}", entry.entry_id));
        let stm = unsafe { stg.OpenStream(PCWSTR(name.as_ptr()), None, stm_mode, 0) }.ok()?;
        let mut st = Default::default();
        unsafe { stm.Stat(&raw mut st, STATFLAG_NONAME) }.ok()?;
        let len = st.cbSize.min(256 * 1024) as usize;
        if len < 0x4C {
            return None;
        }
        let mut data = vec![0u8; len];
        let mut n = 0u32;
        let _ = unsafe { stm.Read(data.as_mut_ptr().cast(), len as u32, Some(&raw mut n)) };
        data.truncate(n as usize);
        let fallback = Path::new(&entry.data)
            .file_name()
            .map(|f| f.to_string_lossy().to_string());
        parse_lnk_bytes(&data, fallback.as_deref())
    };

    let pinned: Vec<JumpListItem> = pinned_entries
        .into_iter()
        .take(MAX_AUTO_ITEMS)
        .filter_map(load_entry)
        .collect();
    let others: Vec<JumpListItem> = other_entries
        .into_iter()
        .take(MAX_AUTO_ITEMS)
        .filter_map(load_entry)
        .collect();
    entries.clear();
    (pinned, others)
}

fn load_jump_list_sections(hash: &str) -> Vec<JumpListSection> {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let auto_path = appdata
        .join(r"Microsoft\Windows\Recent\AutomaticDestinations")
        .join(format!("{hash}.automaticDestinations-ms"));
    let cust_path = appdata
        .join(r"Microsoft\Windows\Recent\CustomDestinations")
        .join(format!("{hash}.customDestinations-ms"));
    let auto_mtime = std::fs::metadata(&auto_path).and_then(|m| m.modified()).ok();
    let cust_mtime = std::fs::metadata(&cust_path).and_then(|m| m.modified()).ok();

    if auto_mtime.is_none() && cust_mtime.is_none() {
        return Vec::new();
    }

    if let Ok(mut guard) = jl_cache().lock()
        && let Some(cached) = guard.get_mut(hash)
        && cached.auto_mtime == auto_mtime
        && cached.cust_mtime == cust_mtime
    {
        cached.last_used = USE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return cached.sections.clone();
    }

    let s = crate::i18n::active_language().strings();
    let mut sections = Vec::new();
    let cust_cats = if cust_mtime.is_some() {
        std::fs::read(&cust_path)
            .ok()
            .map(|b| parse_custom_destinations_raw(&b))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let want_frequent = cust_cats
        .iter()
        .any(|c| matches!(c, CustomCategory::Known(1)));
    let (pinned, auto_list) = if auto_mtime.is_some() {
        read_auto_destinations(&auto_path, want_frequent)
    } else {
        (Vec::new(), Vec::new())
    };

    let mut non_task_count = 0usize;
    let take_capped = |items: Vec<JumpListItem>,
                       is_task: bool,
                       max_items: usize,
                       count: &mut usize|
     -> Vec<JumpListItem> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            if item.is_separator {
                out.push(item);
                continue;
            }
            if !is_task {
                if *count >= max_items {
                    break;
                }
                *count += 1;
            }
            out.push(item);
        }
        out
    };

    if !pinned.is_empty() {
        let items = take_capped(pinned, false, MAX_CUSTOM_ITEMS, &mut non_task_count);
        if !items.is_empty() {
            sections.push(JumpListSection {
                title: s.jumplist_pinned.to_string(),
                is_tasks: false,
                items,
            });
        }
    }

    for cat in cust_cats {
        match cat {
            CustomCategory::Custom { title, lnks } => {
                let raw_items: Vec<JumpListItem> = lnks
                    .into_iter()
                    .filter_map(|b| parse_lnk_bytes(&b, None))
                    .collect();
                let items = take_capped(raw_items, false, MAX_CUSTOM_ITEMS, &mut non_task_count);
                if !items.is_empty() {
                    sections.push(JumpListSection {
                        title,
                        is_tasks: false,
                        items,
                    });
                }
            }
            CustomCategory::Known(kind) => {
                if !auto_list.is_empty() {
                    let title = if kind == 1 {
                        s.jumplist_frequent
                    } else {
                        s.jumplist_recent
                    };
                    let items = take_capped(
                        auto_list.clone(),
                        false,
                        MAX_CUSTOM_ITEMS,
                        &mut non_task_count,
                    );
                    if !items.is_empty() {
                        sections.push(JumpListSection {
                            title: title.to_string(),
                            is_tasks: false,
                            items,
                        });
                    }
                }
            }
            CustomCategory::Tasks(lnks) => {
                let items: Vec<JumpListItem> = lnks
                    .into_iter()
                    .filter_map(|b| parse_lnk_bytes(&b, None))
                    .collect();
                if !items.is_empty() {
                    sections.push(JumpListSection {
                        title: s.jumplist_tasks.to_string(),
                        is_tasks: true,
                        items,
                    });
                }
            }
        }
    }

    // Windows only falls back to automaticDestinations when no customDestinations file exists.
    if cust_mtime.is_none() && !auto_list.is_empty() {
        let items = take_capped(auto_list, false, MAX_AUTO_ITEMS, &mut non_task_count);
        if !items.is_empty() {
            sections.push(JumpListSection {
                title: s.jumplist_recent.to_string(),
                is_tasks: false,
                items,
            });
        }
    }

    if let Ok(mut guard) = jl_cache().lock() {
        if guard.len() >= MAX_CACHE_APPS
            && let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
        {
            guard.remove(&oldest_key);
        }
        guard.insert(
            hash.to_string(),
            CachedJumpList {
                auto_mtime,
                cust_mtime,
                sections: sections.clone(),
                last_used: USE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            },
        );
    }

    sections
}

pub(crate) fn read_window_prop_atom(hwnd: HWND, prop_name: &str) -> Option<String> {
    let name_w = wide_null(prop_name);
    let data = unsafe { GetPropW(hwnd, PCWSTR(name_w.as_ptr())) };
    if data.is_invalid() || data.0.is_null() {
        return None;
    }
    let atom = data.0 as usize as u16;
    if atom == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let n = unsafe { GlobalGetAtomNameW(atom, &mut buf) } as usize;
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
}

pub(crate) fn process_image_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &raw mut len)
    }
    .is_ok();
    let _ = unsafe { CloseHandle(h) };
    (ok && len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}

fn known_folder_normalized_path(exe_path: &str) -> Option<String> {
    let lower = exe_path.to_ascii_lowercase();
    let replacements = [
        (
            std::env::var_os("ProgramFiles").map(|p| p.to_string_lossy().to_ascii_lowercase()),
            "{6D809377-6AF0-444B-8957-A3773F02200E}",
        ),
        (
            std::env::var_os("ProgramFiles(x86)")
                .map(|p| p.to_string_lossy().to_ascii_lowercase()),
            "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}",
        ),
        (
            std::env::var_os("SystemRoot")
                .map(|p| format!("{}\\system32", p.to_string_lossy().to_ascii_lowercase())),
            "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}",
        ),
    ];
    for (prefix_opt, guid) in replacements {
        if let Some(prefix) = prefix_opt
            && !prefix.is_empty()
            && lower.starts_with(&prefix)
            && exe_path.len() > prefix.len()
        {
            return Some(format!("{guid}{}", &exe_path[prefix.len()..]));
        }
    }
    None
}

fn find_jump_list_hash(candidates: &[String]) -> Option<String> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
    let auto_dir = appdata.join(r"Microsoft\Windows\Recent\AutomaticDestinations");
    let cust_dir = appdata.join(r"Microsoft\Windows\Recent\CustomDestinations");
    for cand in candidates {
        if cand.is_empty() {
            continue;
        }
        let h = app_id_hash(cand);
        if auto_dir.join(format!("{h}.automaticDestinations-ms")).is_file()
            || cust_dir.join(format!("{h}.customDestinations-ms")).is_file()
        {
            return Some(h);
        }
    }
    None
}

fn load_pinned_shortcuts() -> Vec<PinnedShortcut> {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Vec::new();
    };
    let dir = appdata.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let dir_mtime = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
    if let Ok(guard) = pinned_cache().lock()
        && guard.dir_mtime == dir_mtime
        && dir_mtime.is_some()
    {
        return guard.items.clone();
    }

    let mut items = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                && let Ok(bytes) = std::fs::read(&p)
                && bytes.len() >= 0x4C
            {
                let props = parse_lnk_extra_props(&bytes);
                let name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                let (mut target, mut args) = (String::new(), String::new());
                if let Ok(sl) =
                    unsafe { CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) }
                    && let Ok(persist) = sl.cast::<IPersistStream>()
                    && let Some(stm) = unsafe { SHCreateMemStream(Some(&bytes)) }
                    && unsafe { persist.Load(&stm) }.is_ok()
                {
                    let mut tb = [0u16; 1024];
                    let _ = unsafe { sl.GetPath(&mut tb, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32) };
                    target = decode_u16_slice(&tb);
                    let mut ab = [0u16; 1024];
                    let _ = unsafe { sl.GetArguments(&mut ab) };
                    args = decode_u16_slice(&ab);
                }
                items.push(PinnedShortcut {
                    lnk_path: p,
                    app_id: props.app_id,
                    target,
                    args,
                    name,
                });
            }
        }
    }

    if let Ok(mut guard) = pinned_cache().lock() {
        guard.dir_mtime = dir_mtime;
        guard.items = items.clone();
    }
    items
}

fn extract_profile_dir(args: &str) -> Option<String> {
    let key = "--profile-directory=";
    let lower = args.to_ascii_lowercase();
    let idx = lower.find(key)?;
    let rest = &args[idx + key.len()..];
    let val = if let Some(after_q) = rest.strip_prefix('"') {
        after_q.split('"').next().unwrap_or("")
    } else {
        rest.split_whitespace().next().unwrap_or("")
    };
    (!val.is_empty()).then(|| val.to_ascii_lowercase())
}

fn icon_from_lnk_file(lnk: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(lnk).ok()?;
    let props = parse_lnk_extra_props(&bytes);
    let sl: IShellLinkW =
        unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let persist: IPersistStream = sl.cast().ok()?;
    let stream = unsafe { SHCreateMemStream(Some(&bytes)) }?;
    if unsafe { persist.Load(&stream) }.is_err() {
        return None;
    }
    let mut icon_buf = [0u16; 1024];
    let mut icon_idx = 0i32;
    let _ = unsafe { sl.GetIconLocation(&mut icon_buf, &raw mut icon_idx) };
    let raw = decode_u16_slice(&icon_buf);
    let path = if !raw.is_empty() {
        expand_env(&raw)
    } else if let Some(env_p) = props.env_icon {
        expand_env(&env_p)
    } else {
        return None;
    };
    extract_icon_ico(&path, icon_idx)
}

fn find_implicit_pinned_lnk(hash: Option<&str>) -> Option<PathBuf> {
    let hash = hash?;
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from)?;
    let dir = appdata
        .join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\ImplicitAppShortcuts")
        .join(hash);
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let p = entry.path();
        p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
            .then_some(p)
    })
}

fn truncate_jumplist_label(raw: &str) -> String {
    const MAX_CHARS: usize = 34;
    if raw.chars().count() <= MAX_CHARS {
        return raw.to_string();
    }
    let mut out: String = raw.chars().take(MAX_CHARS - 1).collect();
    out = out.trim_end_matches(|c: char| c.is_whitespace() || c == '.').to_string();
    out.push('…');
    out
}

fn find_matching_pinned(
    app_id: Option<&str>,
    exe_path: Option<&str>,
    relaunch_cmd: Option<&str>,
    display_name: &str,
) -> Option<PinnedShortcut> {
    let shortcuts = load_pinned_shortcuts();
    if let Some(id) = app_id {
        if let Some(m) = shortcuts
            .iter()
            .find(|s| s.app_id.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(id)))
        {
            return Some(m.clone());
        }
    }
    let want_profile = relaunch_cmd.and_then(extract_profile_dir);
    if let Some(exe) = exe_path {
        if let Some(m) = shortcuts.iter().find(|s| {
            !s.target.is_empty()
                && s.target.eq_ignore_ascii_case(exe)
                && match (&want_profile, extract_profile_dir(&s.args)) {
                    (Some(wp), Some(sp)) => wp == &sp,
                    _ => true,
                }
        }) {
            return Some(m.clone());
        }
    }
    let clean = strip_taskbar_button_suffix(display_name);
    shortcuts
        .iter()
        .find(|s| !s.name.is_empty() && s.name.eq_ignore_ascii_case(&clean))
        .cloned()
}

pub(crate) fn strip_taskbar_button_suffix(raw: &str) -> String {
    let mut s = raw.trim();
    for suffix in [" - pinned", " pinned"] {
        if let Some(rest) = s.strip_suffix(suffix) {
            s = rest.trim();
        }
    }
    if let Some(idx) = s.rfind(" - ") {
        let tail = &s[idx + 3..];
        if tail.contains("running window") {
            s = s[..idx].trim();
        }
    }
    s.to_string()
}

fn resolve_app_target(target: &AppJumpListTarget) -> ResolvedApp {
    let mut app_id = None;
    let mut exe_path = None;
    let mut relaunch_cmd = None;
    let mut relaunch_display = None;
    let mut relaunch_icon = None;
    let mut hwnds = Vec::new();
    let mut pids = Vec::new();

    if let Some(hex) = target.automation_id.strip_prefix("Window: 0x")
        && let Ok(raw) = usize::from_str_radix(hex.trim(), 16)
    {
        let hwnd = HWND(raw as *mut _);
        if unsafe { IsWindow(Some(hwnd)) }.as_bool() {
            app_id = read_window_prop_atom(hwnd, PROP_AUMID);
            relaunch_display = read_window_prop_atom(hwnd, PROP_RELAUNCH_DISPLAY);
            relaunch_cmd = read_window_prop_atom(hwnd, PROP_RELAUNCH_CMD);
            relaunch_icon = read_window_prop_atom(hwnd, PROP_RELAUNCH_ICON)
                .and_then(|s| parse_icon_location(&s));
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
            exe_path = process_image_path(pid);
            hwnds.push(raw as isize);
            if pid != 0 {
                pids.push(pid);
            }
            // Collect sibling windows sharing the same AppID (for grouped taskbar buttons).
            if let Some(ref id) = app_id {
                let mut ctx = (id.as_str(), &mut hwnds, &mut pids);
                unsafe extern "system" fn cb(w: HWND, lp: LPARAM) -> BOOL {
                    if unsafe { IsWindowVisible(w) }.as_bool() {
                        let (want_id, hwnds, pids) = unsafe {
                            &mut *(lp.0 as *mut (&str, &mut Vec<isize>, &mut Vec<u32>))
                        };
                        let raw = w.0 as isize;
                        if !hwnds.contains(&raw)
                            && read_window_prop_atom(w, PROP_AUMID)
                                .is_some_and(|a| a.eq_ignore_ascii_case(want_id))
                        {
                            hwnds.push(raw);
                            let mut p = 0u32;
                            unsafe { GetWindowThreadProcessId(w, Some(&raw mut p)) };
                            if p != 0 && !pids.contains(&p) {
                                pids.push(p);
                            }
                        }
                    }
                    BOOL(1)
                }
                let _ = unsafe { EnumWindows(Some(cb), LPARAM((&raw mut ctx) as isize)) };
            }
        }
    } else if let Some(id) = target.automation_id.strip_prefix("Appid: ") {
        let trimmed = id.trim();
        if !trimmed.is_empty() {
            app_id = Some(trimmed.to_string());
        }
    }

    let pinned = find_matching_pinned(
        app_id.as_deref(),
        exe_path.as_deref(),
        relaunch_cmd.as_deref(),
        &target.display_name,
    );
    if exe_path.is_none()
        && let Some(ref p) = pinned
        && !p.target.is_empty()
    {
        exe_path = Some(p.target.clone());
    }

    let mut hash_candidates = Vec::new();
    if let Some(ref id) = app_id {
        hash_candidates.push(id.clone());
    }
    if let Some(ref p) = pinned
        && let Some(ref pid) = p.app_id
    {
        hash_candidates.push(pid.clone());
    }
    if let Some(ref exe) = exe_path {
        if let Some(kf) = known_folder_normalized_path(exe) {
            hash_candidates.push(kf);
        }
        hash_candidates.push(exe.clone());
    }
    let hash = find_jump_list_hash(&hash_candidates);
    let pinned_lnk = pinned
        .as_ref()
        .map(|p| p.lnk_path.clone())
        .or_else(|| find_implicit_pinned_lnk(hash.as_deref()));

    let app_name = relaunch_display
        .filter(|s| !s.trim().is_empty())
        .or_else(|| pinned.as_ref().map(|p| p.name.clone()).filter(|s| !s.is_empty()))
        .or_else(|| {
            exe_path.as_ref().and_then(|p| {
                Path::new(p)
                    .file_stem()
                    .map(|f| f.to_string_lossy().to_string())
            })
        })
        .unwrap_or_else(|| {
            let cleaned = strip_taskbar_button_suffix(&target.display_name);
            if cleaned.is_empty() {
                if let Some(&h) = hwnds.first() {
                    let mut buf = [0u16; 256];
                    let n = unsafe { GetWindowTextW(HWND(h as *mut _), &mut buf) } as usize;
                    String::from_utf16_lossy(&buf[..n])
                } else {
                    "App".to_string()
                }
            } else {
                cleaned
            }
        });

    let app_icon = relaunch_icon
        .as_ref()
        .and_then(|(p, i)| extract_icon_ico(&expand_env(p), *i))
        .or_else(|| pinned_lnk.as_deref().and_then(icon_from_lnk_file))
        .or_else(|| exe_path.as_ref().and_then(|p| extract_icon_ico(p, 0)))
        .map(MenuIcon::Ico);

    ResolvedApp {
        app_name,
        app_id,
        exe_path,
        relaunch_cmd,
        pinned_lnk,
        hwnds,
        pids,
        hash,
        app_icon,
    }
}

fn is_end_task_enabled() -> bool {
    let subkey = wide_null(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings",
    );
    let val_name = wide_null("TaskbarEndTask");
    let mut val = 0u32;
    let mut sz = size_of::<u32>() as u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(val_name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut val).cast()),
            Some(&raw mut sz),
        )
    };
    err.is_ok() && val == 1
}

/// Builds the full themed Jump List `MenuRequest` directly from Windows' binary Jump List files.
pub fn build_app_jumplist_request(
    target: &AppJumpListTarget,
    x: i32,
    y: i32,
    tpm_align: u32,
) -> MenuRequest {
    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }
    .is_ok();

    let app = resolve_app_target(target);
    let sections = app
        .hash
        .as_deref()
        .map(load_jump_list_sections)
        .unwrap_or_default();

    let s = crate::i18n::active_language().strings();
    let mut entries = Vec::new();
    let mut flat_items = Vec::new();

    for sec in sections {
        let mut added_header = false;
        let mut sec_has_item = false;
        for item in sec.items {
            if item.is_separator {
                if sec_has_item {
                    entries.push(MenuEntry::Separator);
                }
                continue;
            }
            if !added_header && !sec.title.is_empty() {
                entries.push(MenuEntry::Header {
                    label: sec.title.clone(),
                });
                added_header = true;
            }
            let id = CMD_APP_ITEM_BASE + flat_items.len() as u32;
            let label = truncate_jumplist_label(&item.title);
            entries.push(MenuEntry::Item {
                id,
                label,
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: item.icon.clone(),
                mnemonic: None,
            });
            flat_items.push(item);
            sec_has_item = true;
        }
        if sec.is_tasks && sec_has_item {
            entries.push(MenuEntry::Separator);
        }
    }

    if !entries.is_empty() && !matches!(entries.last(), Some(MenuEntry::Separator)) {
        entries.push(MenuEntry::Separator);
    }

    entries.push(MenuEntry::Item {
        id: CMD_APP_LAUNCH,
        label: app.app_name.clone(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: app.app_icon.clone(),
        mnemonic: None,
    });

    let pin_label = if app.pinned_lnk.is_some() {
        s.jumplist_unpin
    } else {
        s.jumplist_pin
    };
    entries.push(MenuEntry::Item {
        id: CMD_APP_TOGGLE_PIN,
        label: pin_label.to_string(),
        shortcut: None,
        disabled: app.pinned_lnk.is_none() && app.exe_path.is_none(),
        checked: false,
        radio: false,
        icon: Some(MenuIcon::Named(
            if app.pinned_lnk.is_some() {
                "unpin"
            } else {
                "pin"
            }
            .into(),
        )),
        mnemonic: None,
    });

    if !app.hwnds.is_empty() {
        if is_end_task_enabled() {
            entries.push(MenuEntry::Item {
                id: CMD_APP_END_TASK,
                label: s.jumplist_end_task.to_string(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("ban".into())),
                mnemonic: None,
            });
        }
        let close_label = if app.hwnds.len() > 1 {
            s.jumplist_close_all
        } else {
            s.jumplist_close_window
        };
        entries.push(MenuEntry::Item {
            id: CMD_APP_CLOSE,
            label: close_label.to_string(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: Some(MenuIcon::Named("x".into())),
            mnemonic: None,
        });
    }

    if let Ok(mut guard) = active_menu().lock() {
        *guard = Some(CachedActiveMenu {
            items: flat_items,
            app,
        });
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }

    MenuRequest {
        x,
        y,
        top_actions: Vec::new(),
        items: lynxmenu_protocol::tidy_entries(entries),
        is_shell_menu: false,
        tpm_align,
        preserve_focus: false,
        owner_hwnd: 0,
    }
}

/// Executes an action chosen from the direct Jump List menu.
pub fn execute_app_jumplist_command(id: u32) {
    let Some(active) = active_menu().lock().ok().and_then(|mut g| g.take()) else {
        return;
    };
    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }
    .is_ok();

    match id {
        CMD_APP_LAUNCH => launch_resolved_app(&active.app),
        CMD_APP_TOGGLE_PIN => toggle_pin(&active.app),
        CMD_APP_END_TASK => {
            for pid in active.app.pids {
                if let Ok(h) = unsafe { OpenProcess(PROCESS_TERMINATE, false, pid) } {
                    let _ = unsafe { TerminateProcess(h, 1) };
                    let _ = unsafe { CloseHandle(h) };
                }
            }
        }
        CMD_APP_CLOSE => {
            for raw in active.app.hwnds {
                let _ = unsafe {
                    PostMessageW(Some(HWND(raw as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0))
                };
            }
        }
        n if n >= CMD_APP_ITEM_BASE => {
            if let Some(item) = active.items.get((n - CMD_APP_ITEM_BASE) as usize) {
                shell_open(
                    &item.target,
                    (!item.args.is_empty()).then_some(item.args.as_str()),
                    (!item.workdir.is_empty()).then_some(item.workdir.as_str()),
                    item.show_cmd,
                );
            }
        }
        _ => {}
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

fn launch_resolved_app(app: &ResolvedApp) {
    if let Some(ref cmd) = app.relaunch_cmd {
        let (file, args) = split_command_line(cmd);
        if !file.is_empty() {
            shell_open(&file, args.as_deref(), None, SW_SHOWNORMAL.0);
            return;
        }
    }
    if let Some(ref lnk) = app.pinned_lnk {
        shell_open(&lnk.to_string_lossy(), None, None, SW_SHOWNORMAL.0);
        return;
    }
    if let Some(ref exe) = app.exe_path {
        shell_open(exe, None, None, SW_SHOWNORMAL.0);
        return;
    }
    if let Some(ref id) = app.app_id {
        let uri = format!(r"shell:AppsFolder\{id}");
        shell_open(&uri, None, None, SW_SHOWNORMAL.0);
    }
}

fn split_command_line(cmd: &str) -> (String, Option<String>) {
    let trimmed = cmd.trim();
    if let Some(rest) = trimmed.strip_prefix('"')
        && let Some(end) = rest.find('"')
    {
        let file = rest[..end].to_string();
        let args = rest[end + 1..].trim();
        return (file, (!args.is_empty()).then(|| args.to_string()));
    }
    if let Some((file, args)) = trimmed.split_once(' ') {
        return (file.to_string(), Some(args.trim().to_string()));
    }
    (trimmed.to_string(), None)
}

fn toggle_pin(app: &ResolvedApp) {
    let Some(target) = app
        .pinned_lnk
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .or_else(|| app.exe_path.clone())
    else {
        return;
    };
    let verb = if app.pinned_lnk.is_some() {
        "taskbarunpin"
    } else {
        "taskbarpin"
    };
    let verb_w = wide_null(verb);
    let file_w = wide_null(&target);
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(file_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
    if let Ok(mut guard) = pinned_cache().lock() {
        guard.dir_mtime = None;
    }
}

fn shell_open(file: &str, args: Option<&str>, workdir: Option<&str>, show_cmd: i32) {
    if file.is_empty() {
        return;
    }
    let op = wide_null("open");
    let file_w = wide_null(file);
    let args_w = args.map(wide_null);
    let dir_w = workdir.map(wide_null);
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(file_w.as_ptr()),
            args_w.as_ref().map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr())),
            dir_w.as_ref().map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr())),
            windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD(show_cmd.max(1)),
        );
    }
}

fn extract_icon_ico(path: &str, index: i32) -> Option<Vec<u8>> {
    if path.is_empty() {
        return None;
    }
    let p = Path::new(path);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    // Fast path: extension-only icon lookup for documents/media avoids waking sleeping HDDs or
    // touching disconnected network paths on Jump List right-clicks.
    let is_binary_or_icon = matches!(
        ext.as_str(),
        "ico" | "tmp" | "exe" | "dll" | "lnk" | "icl" | "cpl" | "scr"
    );
    if !is_binary_or_icon {
        let fake = if ext.is_empty() {
            path.to_string()
        } else {
            format!("file.{ext}")
        };
        let fake_w = wide_null(&fake);
        let mut sfi = SHFILEINFOW::default();
        let res = unsafe {
            SHGetFileInfoW(
                PCWSTR(fake_w.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&raw mut sfi),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES,
            )
        };
        if res != 0 && !sfi.hIcon.is_invalid() {
            let ico = hicon_to_ico(sfi.hIcon);
            let _ = unsafe { DestroyIcon(sfi.hIcon) };
            return ico;
        }
        return None;
    }

    if index == 0
        && matches!(ext.as_str(), "ico" | "tmp")
        && let Ok(meta) = std::fs::metadata(p)
        && meta.is_file()
        && meta.len() >= 22
        && meta.len() <= MAX_ICON_BYTES as u64
        && let Ok(bytes) = std::fs::read(p)
        && bytes.starts_with(&[0, 0, 1, 0])
    {
        return Some(bytes);
    }

    let path_w = wide_null(path);
    let mut small = windows::Win32::UI::WindowsAndMessaging::HICON::default();
    let count = unsafe { ExtractIconExW(PCWSTR(path_w.as_ptr()), index, None, Some(&raw mut small), 1) };
    let hicon = if count > 0 && !small.is_invalid() {
        small
    } else {
        if !small.is_invalid() {
            let _ = unsafe { DestroyIcon(small) };
        }
        let mut sfi = SHFILEINFOW::default();
        let res = unsafe {
            SHGetFileInfoW(
                PCWSTR(path_w.as_ptr()),
                FILE_ATTRIBUTE_NORMAL,
                Some(&raw mut sfi),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES,
            )
        };
        if res == 0 || sfi.hIcon.is_invalid() {
            return None;
        }
        sfi.hIcon
    };

    let ico = hicon_to_ico(hicon);
    let _ = unsafe { DestroyIcon(hicon) };
    ico
}

pub(crate) fn hicon_to_ico(hicon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<Vec<u8>> {
    let mut ii = ICONINFO::default();
    unsafe { GetIconInfo(hicon, &raw mut ii) }.ok()?;
    let hbm_color = ii.hbmColor;
    let hbm_mask = ii.hbmMask;
    let mut result = None;

    if !hbm_color.is_invalid() {
        let mut bm = BITMAP::default();
        let got = unsafe {
            GetObjectW(
                hbm_color.into(),
                size_of::<BITMAP>() as i32,
                Some((&raw mut bm).cast()),
            )
        };
        if got > 0 && bm.bmWidth > 0 && bm.bmHeight > 0 && bm.bmWidth <= 128 && bm.bmHeight <= 128 {
            let w = bm.bmWidth as u32;
            let h = bm.bmHeight as u32;
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: bm.bmWidth,
                    biHeight: bm.bmHeight,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            let hdc = unsafe { GetDC(None) };
            let rows = unsafe {
                GetDIBits(
                    hdc,
                    hbm_color,
                    0,
                    h,
                    Some(bgra.as_mut_ptr().cast()),
                    &raw mut bi,
                    DIB_RGB_COLORS,
                )
            };
            let _ = unsafe { ReleaseDC(None, hdc) };
            if rows > 0 {
                result = lynxmenu_protocol::encode_bgra_as_ico(w, h, &mut bgra);
            }
        }
    }

    if !hbm_color.is_invalid() {
        let _ = unsafe { DeleteObject(hbm_color.into()) };
    }
    if !hbm_mask.is_invalid() {
        let _ = unsafe { DeleteObject(hbm_mask.into()) };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_prop_string_supports_lpwstr_and_bstr() {
        // VT_LPWSTR (31) with char count
        let mut lpwstr = Vec::new();
        lpwstr.extend_from_slice(&31u16.to_le_bytes());
        lpwstr.extend_from_slice(&0u16.to_le_bytes());
        let units: Vec<u16> = "Hello\0".encode_utf16().collect();
        lpwstr.extend_from_slice(&(units.len() as u32).to_le_bytes());
        for u in units {
            lpwstr.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(read_prop_string(&lpwstr, 31).as_deref(), Some("Hello"));

        // VT_BSTR (8) with byte length
        let mut bstr = Vec::new();
        bstr.extend_from_slice(&8u16.to_le_bytes());
        bstr.extend_from_slice(&0u16.to_le_bytes());
        let zed: Vec<u16> = "ZedIndustries.Zed\0".encode_utf16().collect();
        bstr.extend_from_slice(&((zed.len() * 2) as u32).to_le_bytes());
        for u in zed {
            bstr.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(read_prop_string(&bstr, 8).as_deref(), Some("ZedIndustries.Zed"));
    }

    #[test]
    fn app_id_hash_matches_windows_jumplist_hashes() {
        assert_eq!(app_id_hash("MSEdge"), "ccba5a5986c77e43");
        assert_eq!(app_id_hash("MSEdge.UserData.Profile1"), "188f5ec9d11ded56");
        assert_eq!(app_id_hash("Koimsurai.Arke"), "f1702356838cc19c");
        assert_eq!(
            app_id_hash(
                r"{6D809377-6AF0-444B-8957-A3773F02200E}\DAUM\PotPlayer\PotPlayerMini64.exe"
            ),
            "95597e2f40dbd9aa"
        );
    }

    #[test]
    fn strip_suffix_and_split_command_line() {
        assert_eq!(
            strip_taskbar_button_suffix("Antigravity - 1 running window"),
            "Antigravity"
        );
        assert_eq!(strip_taskbar_button_suffix("Arke pinned"), "Arke");
        assert_eq!(
            split_command_line(r#""C:\Program Files\Edge\msedge.exe" --profile-directory=Default"#),
            (
                r"C:\Program Files\Edge\msedge.exe".to_string(),
                Some("--profile-directory=Default".to_string())
            )
        );
    }

    #[test]
    fn parse_custom_destinations_handles_known_and_custom_categories() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&2u32.to_le_bytes()); // version
        buf.extend_from_slice(&2u32.to_le_bytes()); // category count
        buf.extend_from_slice(&0u32.to_le_bytes()); // reserved
        // Category 0: Known (Recent = 2)
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&CATEGORY_FOOTER.to_le_bytes());
        // Category 1: Custom ("Top Sites") with 0 items
        let title_u16: Vec<u16> = "Top Sites".encode_utf16().collect();
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&(title_u16.len() as u16).to_le_bytes());
        for u in title_u16 {
            buf.extend_from_slice(&u.to_le_bytes());
        }
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&CATEGORY_FOOTER.to_le_bytes());

        let cats = parse_custom_destinations_raw(&buf);
        assert_eq!(cats.len(), 2);
        assert!(matches!(cats[0], CustomCategory::Known(2)));
        assert!(matches!(&cats[1], CustomCategory::Custom { title, lnks } if title == "Top Sites" && lnks.is_empty()));
    }
}
