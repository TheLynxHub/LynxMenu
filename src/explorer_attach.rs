use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{CloseHandle, FreeLibrary, HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, IsWow64Process, OpenProcess, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, EnumChildWindows, EnumWindows,
    FindWindowW, GA_ROOT, GetAncestor, GetClassNameW, GetMessageW, GetWindowTextW,
    GetWindowThreadProcessId, HOOKPROC, IsWindow, MSG, OBJID_WINDOW, PostThreadMessageW,
    SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_CALLWNDPROC, WINEVENT_OUTOFCONTEXT, WM_APP, WM_NULL,
};
use windows::core::{BOOL, PCWSTR, PWSTR, s, w};

use crate::registry;

static WATCHER_TID: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static ATTACHED: RefCell<HashSet<(isize, u32)>> = RefCell::new(HashSet::new());
}

/// Starts the background WinEvent watcher that preloads `lynxmenu_hook.dll` into
/// `explorer.exe` and subclasses `CabinetWClass` / `SHELLDLL_DefView` windows automatically.
pub fn start_watcher() {
    if WATCHER_TID.load(Ordering::Acquire) != 0 {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("lynxmenu-attach".into())
        .spawn(run_watcher);
}

/// Triggers an immediate scan of open Explorer windows (e.g. after Enable or Install).
pub fn poke() {
    let tid = WATCHER_TID.load(Ordering::Acquire);
    if tid != 0 {
        let _ = unsafe { PostThreadMessageW(tid, WM_APP, WPARAM(0), LPARAM(0)) };
    }
}

fn run_watcher() {
    let tid = unsafe { GetCurrentThreadId() };
    WATCHER_TID.store(tid, Ordering::Release);

    let show_hook = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_SHOW,
            EVENT_OBJECT_SHOW,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    let fg_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };

    scan_and_attach();

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        if msg.message == WM_APP {
            scan_and_attach();
            continue;
        }
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }

    if !show_hook.is_invalid() {
        let _ = unsafe { UnhookWinEvent(show_hook) };
    }
    if !fg_hook.is_invalid() {
        let _ = unsafe { UnhookWinEvent(fg_hook) };
    }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if id_object != OBJID_WINDOW.0 || id_child != 0 || hwnd.is_invalid() {
        return;
    }
    attach_if_explorer(hwnd);
}

fn scan_and_attach() {
    if !registry::is_hook_installed() || !registry::is_enabled() {
        return;
    }
    unsafe extern "system" fn enum_cb(hwnd: HWND, _lparam: LPARAM) -> BOOL {
        attach_if_explorer(hwnd);
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM(0)) };
    // EnumWindows skips elevated band-7 windows like TaskbarExtendedUIFlyout; look it up directly.
    if let Ok(flyout) =
        unsafe { FindWindowW(w!("XamlExplorerHostIslandWindow"), w!("TaskbarExtendedUIFlyout")) }
        && !flyout.is_invalid()
    {
        attach_if_explorer(flyout);
    }
}

fn window_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

enum TargetProcess {
    Explorer,
    NativeApp,
}

fn inspect_process(pid: u32) -> Option<TargetProcess> {
    if pid == 0 || pid == std::process::id() {
        return None;
    }
    let proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            proc,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &raw mut len,
        )
    }
    .is_ok();
    let mut is_wow64 = BOOL(0);
    let wow_ok = unsafe { IsWow64Process(proc, &raw mut is_wow64) }.is_ok();
    let _ = unsafe { CloseHandle(proc) };
    if !ok {
        return None;
    }
    let lower = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
    if lower.ends_with("\\lynx-menu.exe") {
        return None;
    }
    if lower.ends_with("\\explorer.exe") {
        return Some(TargetProcess::Explorer);
    }
    // 64-bit lynxmenu_hook.dll only attaches to native 64-bit File Open/Save dialog hosts.
    if wow_ok && is_wow64.as_bool() {
        return None;
    }
    Some(TargetProcess::NativeApp)
}

fn is_dialog_ancestor(hwnd: HWND) -> bool {
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    !root.is_invalid() && window_class_name(root) == "#32770"
}

fn has_defview_child(hwnd: HWND) -> bool {
    unsafe extern "system" fn child_cb(child: HWND, lparam: LPARAM) -> BOOL {
        if window_class_name(child) == "SHELLDLL_DefView" {
            unsafe { *(lparam.0 as *mut bool) = true };
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut found = false;
    let _ = unsafe { EnumChildWindows(Some(hwnd), Some(child_cb), LPARAM((&raw mut found) as isize)) };
    found
}

fn attach_if_explorer(hwnd: HWND) {
    if hwnd.is_invalid() || !registry::is_hook_installed() || !registry::is_enabled() {
        return;
    }
    let class = window_class_name(hwnd);
    if !matches!(
        class.as_str(),
        "CabinetWClass"
            | "SHELLDLL_DefView"
            | "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "XamlExplorerHostIslandWindow"
            | "#32770"
    ) {
        return;
    }

    let mut pid: u32 = 0;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    if tid == 0 {
        return;
    }
    match inspect_process(pid) {
        Some(TargetProcess::Explorer) => {
            // On Win11, Desktop's SHELLDLL_DefView often lives under a WorkerW instead of Progman.
            let ok = matches!(
                class.as_str(),
                "CabinetWClass"
                    | "SHELLDLL_DefView"
                    | "Progman"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
            ) || (class == "WorkerW" && has_defview_child(hwnd))
                || (class == "XamlExplorerHostIslandWindow" && {
                    let mut buf = [0u16; 64];
                    let len = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
                    String::from_utf16_lossy(&buf[..len.min(buf.len())])
                        == "TaskbarExtendedUIFlyout"
                });
            if !ok {
                return;
            }
        }
        Some(TargetProcess::NativeApp) => {
            let is_file_dialog = (class == "SHELLDLL_DefView" && is_dialog_ancestor(hwnd))
                || (class == "#32770" && has_defview_child(hwnd));
            if !is_file_dialog {
                return;
            }
        }
        None => return,
    }

    let key = (hwnd.0 as isize, tid);
    let already = ATTACHED.with(|set| {
        let mut set = set.borrow_mut();
        if set.len() > 64 {
            set.retain(|&(h, _)| unsafe { IsWindow(Some(HWND(h as *mut _))) }.as_bool());
        }
        set.contains(&key)
    });
    if already {
        return;
    }

    if attach_thread_via_hook(hwnd, tid) {
        ATTACHED.with(|set| {
            set.borrow_mut().insert(key);
        });
    }
}

fn attach_thread_via_hook(hwnd: HWND, tid: u32) -> bool {
    let dll_path = registry::hook_dll_path();
    let dll_w: Vec<u16> = dll_path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let Ok(hmod) = (unsafe { LoadLibraryW(PCWSTR(dll_w.as_ptr())) }) else {
        return false;
    };

    let attached = if let Some(proc_addr) = unsafe { GetProcAddress(hmod, s!("LynxMenuWndHook")) } {
        let hook_fn: HOOKPROC = Some(unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(i32, WPARAM, LPARAM) -> windows::Win32::Foundation::LRESULT>(
                proc_addr,
            )
        });
        if let Ok(hhook) = unsafe { SetWindowsHookExW(WH_CALLWNDPROC, hook_fn, Some(hmod.into()), tid) } {
            let mut result = 0usize;
            let sent = unsafe {
                SendMessageTimeoutW(
                    hwnd,
                    WM_NULL,
                    WPARAM(0),
                    LPARAM(0),
                    SMTO_ABORTIFHUNG,
                    150,
                    Some(&raw mut result),
                )
            };
            let _ = unsafe { UnhookWindowsHookEx(hhook) };
            sent.0 != 0
        } else {
            false
        }
    } else {
        false
    };

    let _ = unsafe { FreeLibrary(hmod) };
    attached
}
