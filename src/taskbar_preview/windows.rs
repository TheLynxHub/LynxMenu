//! Collects top-level windows belonging to a hovered taskbar button and provides
//! lightweight window actions (switch/minimize toggle, close, always-on-top pin).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GCLP_HICON, GCLP_HICONSM, GW_OWNER, GWL_EXSTYLE, GetClassLongPtrW,
    GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowPlacement, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, HICON, HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG,
    ICON_SMALL, ICON_SMALL2, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
    SMTO_ABORTIFHUNG, SW_MINIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SendMessageTimeoutW, SetForegroundWindow, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WM_CLOSE,
    WM_GETICON, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};
use windows::core::BOOL;

use crate::taskbar_menu::{
    AppJumpListTarget, PROP_AUMID, hicon_to_ico, process_image_path, read_window_prop_atom,
};

#[derive(Clone, Debug)]
pub(super) struct PreviewWindowItem {
    pub(super) hwnd: isize,
    pub(super) title: String,
    pub(super) is_rtl: bool,
    pub(super) is_active: bool,
    pub(super) is_topmost: bool,
    /// True normal/restored window aspect dimensions `(width, height)` in physical px.
    pub(super) source_size: (i32, i32),
    pub(super) icon_ico: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct GroupSnapshot {
    pub(super) app_id: Option<String>,
    pub(super) exe_stem: Option<String>,
    pub(super) windows: Vec<PreviewWindowItem>,
}

static ICON_CACHE: OnceLock<Mutex<HashMap<isize, Option<Vec<u8>>>>> = OnceLock::new();

fn icon_cache() -> &'static Mutex<HashMap<isize, Option<Vec<u8>>>> {
    ICON_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Returns `true` if the text contains Hebrew, Arabic, Persian, or related RTL characters.
pub(super) fn has_rtl_text(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c as u32,
            0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF
        )
    })
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
    }
}

fn is_taskbar_eligible(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }
    if is_cloaked(hwnd) {
        return false;
    }
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let is_app = (ex & WS_EX_APPWINDOW.0) != 0;
    let is_tool = (ex & WS_EX_TOOLWINDOW.0) != 0;
    if is_tool && !is_app {
        return false;
    }
    let owner = unsafe { GetWindow(hwnd, GW_OWNER) }.unwrap_or_default();
    if !owner.is_invalid() && !is_app {
        return false;
    }
    true
}

fn window_title(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
        .trim()
        .to_string()
}

fn window_logical_size(hwnd: HWND, is_minimized: bool) -> (i32, i32) {
    if is_minimized {
        let mut wp = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if unsafe { GetWindowPlacement(hwnd, &raw mut wp) }.is_ok() {
            let w = (wp.rcNormalPosition.right - wp.rcNormalPosition.left).max(1);
            let h = (wp.rcNormalPosition.bottom - wp.rcNormalPosition.top).max(1);
            return (w, h);
        }
    }
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut r) }.is_ok() {
        let w = (r.right - r.left).max(1);
        let h = (r.bottom - r.top).max(1);
        return (w, h);
    }
    (16, 10)
}

fn window_icon_ico(hwnd: HWND, pid: u32) -> Option<Vec<u8>> {
    let key = hwnd.0 as isize;
    if let Ok(cache) = icon_cache().lock()
        && let Some(cached) = cache.get(&key)
    {
        return cached.clone();
    }

    let mut found: HICON = HICON::default();
    for icon_kind in [ICON_SMALL2, ICON_SMALL, ICON_BIG] {
        let mut out = 0usize;
        let ok = unsafe {
            SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                WPARAM(icon_kind as usize),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                40,
                Some(&raw mut out),
            )
        };
        if ok.0 != 0 && out != 0 {
            found = HICON(out as *mut _);
            break;
        }
    }
    if found.is_invalid() {
        for idx in [GCLP_HICONSM, GCLP_HICON] {
            let raw = unsafe { GetClassLongPtrW(hwnd, idx) };
            if raw != 0 {
                found = HICON(raw as *mut _);
                break;
            }
        }
    }
    let mut bytes = (!found.is_invalid()).then(|| hicon_to_ico(found)).flatten();
    if bytes.is_none()
        && let Some(exe) = process_image_path(pid)
    {
        bytes = extract_small_exe_icon(&exe);
    }

    if let Ok(mut cache) = icon_cache().lock() {
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert(key, bytes.clone());
    }
    bytes
}

fn extract_small_exe_icon(exe: &str) -> Option<Vec<u8>> {
    let wide: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let mut small = HICON::default();
    let count = unsafe {
        windows::Win32::UI::Shell::ExtractIconExW(
            windows::core::PCWSTR(wide.as_ptr()),
            0,
            None,
            Some(&raw mut small),
            1,
        )
    };
    if count == 0 || small.is_invalid() {
        return None;
    }
    let bytes = hicon_to_ico(small);
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyIcon(small) };
    bytes
}

fn exe_stem_of(path: Option<&str>) -> Option<String> {
    let p = path?;
    let name = p.rsplit('\\').next()?;
    let stem = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".EXE")).unwrap_or(name);
    (!stem.is_empty()).then(|| stem.to_ascii_lowercase())
}

/// Resolves all live visible top-level windows belonging to `target`'s taskbar group.
pub(super) fn collect_group_windows(target: &AppJumpListTarget) -> GroupSnapshot {
    let Some(hex) = target.automation_id.strip_prefix("Window: 0x") else {
        return GroupSnapshot::default();
    };
    let Ok(primary_raw) = usize::from_str_radix(hex.trim(), 16) else {
        return GroupSnapshot::default();
    };
    let primary = HWND(primary_raw as *mut _);
    if !unsafe { IsWindow(Some(primary)) }.as_bool() {
        return GroupSnapshot::default();
    }

    let app_id = read_window_prop_atom(primary, PROP_AUMID);
    let mut primary_pid = 0u32;
    unsafe { GetWindowThreadProcessId(primary, Some(&raw mut primary_pid)) };
    let exe_path = process_image_path(primary_pid);
    let exe_stem = exe_stem_of(exe_path.as_deref());
    let fg = unsafe { GetForegroundWindow() };

    let mut raw_hwnds: Vec<isize> = Vec::new();
    if is_taskbar_eligible(primary) {
        raw_hwnds.push(primary_raw as isize);
    }

    struct Ctx<'a> {
        app_id: Option<&'a str>,
        exe_path: Option<&'a str>,
        out: &'a mut Vec<isize>,
    }
    let mut ctx = Ctx {
        app_id: app_id.as_deref(),
        exe_path: exe_path.as_deref(),
        out: &mut raw_hwnds,
    };

    unsafe extern "system" fn enum_cb(w: HWND, lp: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lp.0 as *mut Ctx<'_>) };
        let raw = w.0 as isize;
        if ctx.out.contains(&raw) || !is_taskbar_eligible(w) {
            return BOOL(1);
        }
        let matches = if let Some(want_id) = ctx.app_id {
            read_window_prop_atom(w, PROP_AUMID)
                .is_some_and(|a| a.eq_ignore_ascii_case(want_id))
        } else if let Some(want_exe) = ctx.exe_path {
            let mut p = 0u32;
            unsafe { GetWindowThreadProcessId(w, Some(&raw mut p)) };
            // Avoid accidentally merging windows with distinct explicit AUMIDs (e.g. Edge profiles).
            read_window_prop_atom(w, PROP_AUMID).is_none()
                && process_image_path(p).is_some_and(|ep| ep.eq_ignore_ascii_case(want_exe))
        } else {
            false
        };
        if matches {
            ctx.out.push(raw);
        }
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&raw mut ctx) as isize)) };

    let mut windows = Vec::with_capacity(raw_hwnds.len());
    for raw in raw_hwnds {
        let hwnd = HWND(raw as *mut _);
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        let title = window_title(hwnd);
        if title.is_empty() && raw != primary_raw as isize {
            continue;
        }
        let display_title = if title.is_empty() {
            crate::taskbar_menu::strip_taskbar_button_suffix(&target.display_name)
        } else {
            title
        };
        let is_minimized = unsafe { IsIconic(hwnd) }.as_bool();
        let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        let is_topmost = (ex & WS_EX_TOPMOST.0) != 0;
        let source_size = window_logical_size(hwnd, is_minimized);
        let icon_ico = window_icon_ico(hwnd, pid);
        windows.push(PreviewWindowItem {
            hwnd: raw,
            is_rtl: has_rtl_text(&display_title),
            title: display_title,
            is_active: hwnd == fg,
            is_topmost,
            source_size,
            icon_ico,
        });
    }

    GroupSnapshot {
        app_id,
        exe_stem,
        windows,
    }
}

/// Switches to `hwnd`, restoring it if minimized, or minimizes it if already active foreground.
pub(super) fn activate_or_toggle_window(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut _);
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return;
    }
    let fg = unsafe { GetForegroundWindow() };
    let is_min = unsafe { IsIconic(hwnd) }.as_bool();
    if is_min {
        let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
        let _ = unsafe { SetForegroundWindow(hwnd) };
    } else if fg == hwnd {
        let _ = unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
    } else {
        let _ = unsafe { SetForegroundWindow(hwnd) };
    }
}

pub(super) fn close_window(hwnd_raw: isize) {
    let hwnd = HWND(hwnd_raw as *mut _);
    if unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

pub(super) fn toggle_topmost(hwnd_raw: isize) -> bool {
    let hwnd = HWND(hwnd_raw as *mut _);
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return false;
    }
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let now_topmost = (ex & WS_EX_TOPMOST.0) == 0;
    let insert_after = if now_topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            Some(insert_after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
    now_topmost
}
