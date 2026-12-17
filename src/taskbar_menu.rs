use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use lynxmenu_protocol::{MenuEntry, MenuIcon, MenuRequest, TPM_ALIGN_BOTTOM, parse_menu_label};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COINIT_MULTITHREADED,
    CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_MenuItemControlTypeId, UIA_SplitButtonControlTypeId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EnumWindows, FindWindowW, GA_ROOT, GetAncestor,
    GetClassNameW, GetMessageW, GetWindowRect, IsWindowVisible, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    LLMHF_INJECTED, MSLLHOOKSTRUCT, SW_SHOWNORMAL, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarMenuKind {
    WinX,
    Taskbar,
    Clock,
    Network,
    Sound,
    ShowDesktop,
}

/// Events emitted from the taskbar / `Win+X` input hooks to `lynx-menu.exe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarEvent {
    Menu {
        kind: TaskbarMenuKind,
        x: i32,
        y: i32,
        tpm_align: u32,
    },
    Dismiss,
}

#[derive(Clone, Copy, Debug)]
struct PendingClick {
    kind: TaskbarMenuKind,
    x: i32,
    y: i32,
    tpm_align: u32,
}

#[derive(Clone, Debug, Default)]
struct TaskbarInfo {
    rect: RECT,
    on_top: bool,
    start_rect: Option<RECT>,
    clock_rect: Option<RECT>,
    network_rect: Option<RECT>,
    sound_rect: Option<RECT>,
    show_desktop_rect: Option<RECT>,
    occupied: Vec<RECT>,
}

#[derive(Clone, Debug, Default)]
struct TaskbarSnapshot {
    updated_ms: u64,
    taskbars: Vec<TaskbarInfo>,
}

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static POPUP_OPEN: AtomicBool = AtomicBool::new(false);
static LAST_REFRESH_REQ_MS: AtomicU64 = AtomicU64::new(0);
static WAS_OVER_TASKBAR: AtomicBool = AtomicBool::new(false);

static WINX_HELD: AtomicBool = AtomicBool::new(false);
static WINX_SWALLOW_UP: AtomicBool = AtomicBool::new(false);

static SNAPSHOT: OnceLock<Mutex<TaskbarSnapshot>> = OnceLock::new();
static PENDING_CLICK: OnceLock<Mutex<Option<PendingClick>>> = OnceLock::new();
static EVENT_TX: OnceLock<async_channel::Sender<TaskbarEvent>> = OnceLock::new();
static UIA_WAKE_TX: OnceLock<std::sync::mpsc::SyncSender<()>> = OnceLock::new();

const SNAPSHOT_MAX_AGE_MS: u64 = 3000;
const HOVER_REFRESH_THROTTLE_MS: u64 = 150;

pub const CMD_TASKBAR_TASKMGR: u32 = 1;
pub const CMD_TASKBAR_SETTINGS: u32 = 2;

const CMD_CLOCK_DATE_TIME: u32 = 1;
const CMD_CLOCK_NOTIFICATIONS: u32 = 2;

const CMD_NET_SETTINGS: u32 = 1;
const CMD_NET_CONNECTIONS: u32 = 2;

const CMD_SOUND_SETTINGS: u32 = 1;
const CMD_SOUND_MIXER: u32 = 2;

const CMD_SHOW_DESKTOP: u32 = 1;

const CMD_WINX_INSTALLED_APPS: u32 = 10;
const CMD_WINX_POWER_OPTIONS: u32 = 11;
const CMD_WINX_EVENT_VIEWER: u32 = 12;
const CMD_WINX_SYSTEM: u32 = 13;
const CMD_WINX_DEVICE_MGR: u32 = 14;
const CMD_WINX_NETWORK: u32 = 15;
const CMD_WINX_DISK_MGR: u32 = 16;
const CMD_WINX_COMP_MGR: u32 = 17;
const CMD_WINX_TERMINAL: u32 = 18;
const CMD_WINX_TERMINAL_ADMIN: u32 = 19;
const CMD_WINX_TASK_MGR: u32 = 20;
const CMD_WINX_SETTINGS: u32 = 21;
const CMD_WINX_EXPLORER: u32 = 22;
const CMD_WINX_SEARCH: u32 = 23;
const CMD_WINX_RUN: u32 = 24;
const CMD_WINX_SIGN_OUT: u32 = 25;
const CMD_WINX_SLEEP: u32 = 26;
const CMD_WINX_SHUT_DOWN: u32 = 27;
const CMD_WINX_RESTART: u32 = 28;
const CMD_WINX_DESKTOP: u32 = 29;

fn snapshot_lock() -> &'static Mutex<TaskbarSnapshot> {
    SNAPSHOT.get_or_init(|| Mutex::new(TaskbarSnapshot::default()))
}

fn pending_lock() -> &'static Mutex<Option<PendingClick>> {
    PENDING_CLICK.get_or_init(|| Mutex::new(None))
}

pub fn set_active(active: bool) {
    HOOK_ACTIVE.store(active, Ordering::Release);
    if active {
        refresh();
    }
}

/// Wakes the UIA thread to re-scan taskbar button positions (e.g. after Explorer restarts).
pub fn refresh() {
    if HOOK_ACTIVE.load(Ordering::Acquire)
        && let Some(tx) = UIA_WAKE_TX.get()
    {
        let _ = tx.try_send(());
    }
}

pub fn set_popup_open(open: bool) {
    POPUP_OPEN.store(open, Ordering::Release);
}

pub fn start(initial_active: bool) -> async_channel::Receiver<TaskbarEvent> {
    let (tx, rx) = async_channel::unbounded();
    let _ = EVENT_TX.set(tx);
    HOOK_ACTIVE.store(initial_active, Ordering::Release);

    let (uia_tx, uia_rx) = std::sync::mpsc::sync_channel::<()>(2);
    let _ = UIA_WAKE_TX.set(uia_tx);

    let _ = std::thread::Builder::new()
        .name("lynxmenu-taskbar-uia".into())
        .spawn(move || uia_loop(uia_rx));

    let _ = std::thread::Builder::new()
        .name("lynxmenu-taskbar-input".into())
        .spawn(input_hook_loop);

    rx
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rect_contains(r: RECT, pt: POINT) -> bool {
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

fn anchor_for_rect(tb: &TaskbarInfo, x: i32) -> (i32, i32, u32) {
    if tb.on_top {
        (x, tb.rect.bottom + 6, 0)
    } else {
        (x, tb.rect.top - 6, TPM_ALIGN_BOTTOM)
    }
}

fn window_class_name(hwnd: HWND) -> String {
    if hwnd.is_invalid() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

fn point_is_over_taskbar_window(pt: POINT) -> bool {
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    let target = if root.is_invalid() { hit } else { root };
    matches!(
        window_class_name(target).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

fn ctrl_bypass_active() -> bool {
    (unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) }) < 0
}

fn send_dummy_key() {
    // Unassigned VK 0xE8 keeps releasing Win from opening Start after swallowing Win+X.
    let make_key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xE8),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make_key(Default::default()),
        make_key(KEYEVENTF_KEYUP),
    ];
    let _ = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

unsafe extern "system" fn keyboard_ll_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam.0 != 0 && HOOK_ACTIVE.load(Ordering::Acquire) {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if kb.vkCode == 'X' as u32 {
            let msg = wparam.0 as u32;
            let key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            if !key_down {
                WINX_HELD.store(false, Ordering::Release);
                if WINX_SWALLOW_UP.swap(false, Ordering::AcqRel) {
                    return LRESULT(1);
                }
            } else if (kb.flags.0 & LLKHF_INJECTED.0) == 0 {
                let win_down = (unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) }) < 0
                    || (unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) }) < 0;
                let other_mod = (unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) }) < 0
                    || (unsafe { GetAsyncKeyState(i32::from(VK_MENU.0)) }) < 0
                    || (unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) }) < 0;
                if win_down && !other_mod {
                    if WINX_HELD.swap(true, Ordering::AcqRel) {
                        return LRESULT(1);
                    }
                    WINX_SWALLOW_UP.store(true, Ordering::Release);
                    send_dummy_key();

                    let event = if POPUP_OPEN.load(Ordering::Acquire) {
                        TaskbarEvent::Dismiss
                    } else {
                        let (x, y, tpm_align) = winx_anchor_from_snapshot();
                        TaskbarEvent::Menu {
                            kind: TaskbarMenuKind::WinX,
                            x,
                            y,
                            tpm_align,
                        }
                    };
                    if let Some(tx) = EVENT_TX.get() {
                        let _ = tx.try_send(event);
                    }
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam.0 != 0 && HOOK_ACTIVE.load(Ordering::Acquire) {
        let msg = wparam.0 as u32;
        let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let injected = (mouse.flags & LLMHF_INJECTED) != 0;

        if msg == WM_MOUSEMOVE {
            if let Ok(guard) = snapshot_lock().try_lock() {
                let over = guard.taskbars.iter().any(|tb| rect_contains(tb.rect, mouse.pt));
                let was_over = WAS_OVER_TASKBAR.swap(over, Ordering::AcqRel);
                if over {
                    let now = unsafe { GetTickCount64() };
                    let last = LAST_REFRESH_REQ_MS.load(Ordering::Relaxed);
                    if (!was_over || now.saturating_sub(last) >= HOVER_REFRESH_THROTTLE_MS)
                        && LAST_REFRESH_REQ_MS
                            .compare_exchange(last, now, Ordering::AcqRel, Ordering::Relaxed)
                            .is_ok()
                        && let Some(tx) = UIA_WAKE_TX.get()
                    {
                        let _ = tx.try_send(());
                    }
                }
            }
        } else if !injected && msg == WM_RBUTTONDOWN {
            if !ctrl_bypass_active()
                && let Some(click) = classify_taskbar_click(mouse.pt)
            {
                if let Ok(mut pending) = pending_lock().try_lock() {
                    *pending = Some(click);
                }
                return LRESULT(1);
            }
        } else if !injected && msg == WM_RBUTTONUP {
            if let Ok(mut pending) = pending_lock().try_lock()
                && let Some(click) = pending.take()
            {
                let event = TaskbarEvent::Menu {
                    kind: click.kind,
                    x: click.x,
                    y: click.y,
                    tpm_align: click.tpm_align,
                };
                if let Some(tx) = EVENT_TX.get() {
                    let _ = tx.try_send(event);
                }
                return LRESULT(1);
            }
        } else if !injected && (msg == WM_LBUTTONDOWN || msg == WM_MBUTTONDOWN) {
            if let Ok(mut pending) = pending_lock().try_lock() {
                *pending = None;
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn classify_taskbar_click(pt: POINT) -> Option<PendingClick> {
    let now = unsafe { GetTickCount64() };
    let matched = {
        let guard = snapshot_lock().try_lock().ok()?;
        let tb = guard.taskbars.iter().find(|tb| rect_contains(tb.rect, pt))?;
        let fresh = now.saturating_sub(guard.updated_ms) <= SNAPSHOT_MAX_AGE_MS;
        if let Some(start) = tb.start_rect
            && rect_contains(start, pt)
        {
            let (x, y, tpm_align) = anchor_for_rect(tb, start.left);
            Some(PendingClick {
                kind: TaskbarMenuKind::WinX,
                x,
                y,
                tpm_align,
            })
        } else if let Some(sd) = tb.show_desktop_rect
            && rect_contains(sd, pt)
        {
            let (x, y, tpm_align) = anchor_for_rect(tb, pt.x);
            Some(PendingClick {
                kind: TaskbarMenuKind::ShowDesktop,
                x,
                y,
                tpm_align,
            })
        } else if fresh
            && let Some(clock) = tb.clock_rect
            && rect_contains(clock, pt)
        {
            let (x, y, tpm_align) = anchor_for_rect(tb, pt.x);
            Some(PendingClick {
                kind: TaskbarMenuKind::Clock,
                x,
                y,
                tpm_align,
            })
        } else if fresh
            && let Some(net) = tb.network_rect
            && rect_contains(net, pt)
        {
            let (x, y, tpm_align) = anchor_for_rect(tb, pt.x);
            Some(PendingClick {
                kind: TaskbarMenuKind::Network,
                x,
                y,
                tpm_align,
            })
        } else if fresh
            && let Some(sound) = tb.sound_rect
            && rect_contains(sound, pt)
        {
            let (x, y, tpm_align) = anchor_for_rect(tb, pt.x);
            Some(PendingClick {
                kind: TaskbarMenuKind::Sound,
                x,
                y,
                tpm_align,
            })
        } else if fresh && !tb.occupied.iter().any(|r| rect_contains(*r, pt)) {
            let (x, y, tpm_align) = anchor_for_rect(tb, pt.x);
            Some(PendingClick {
                kind: TaskbarMenuKind::Taskbar,
                x,
                y,
                tpm_align,
            })
        } else {
            None
        }
    };
    if matched.is_some() && point_is_over_taskbar_window(pt) {
        return matched;
    }
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
    None
}

fn is_taskbar_centered() -> bool {
    let subkey = wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
    let value = wide_null("TaskbarAl");
    let mut data: u32 = 1;
    let mut size = size_of::<u32>() as u32;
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
    status.0 != 0 || data != 0
}

fn fallback_winx_x(tb_rect: RECT) -> i32 {
    if is_taskbar_centered() {
        (tb_rect.left + tb_rect.right) / 2 - 140
    } else {
        tb_rect.left + 12
    }
}

fn winx_anchor_from_snapshot() -> (i32, i32, u32) {
    if let Ok(guard) = snapshot_lock().try_lock()
        && let Some(tb) = guard.taskbars.first()
    {
        if let Some(start) = tb.start_rect {
            return anchor_for_rect(tb, start.left);
        }
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
        return anchor_for_rect(tb, fallback_winx_x(tb.rect));
    }
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
    let class = wide_null("Shell_TrayWnd");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) }
        && !hwnd.is_invalid()
    {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_ok() {
            let on_top = rect.top <= 4;
            let x = fallback_winx_x(rect);
            return if on_top {
                (x, rect.bottom + 6, 0)
            } else {
                (x, rect.top - 6, TPM_ALIGN_BOTTOM)
            };
        }
    }
    (12, 1000, TPM_ALIGN_BOTTOM)
}

fn input_hook_loop() {
    let hmod = unsafe { GetModuleHandleW(None) }.ok().map(Into::into);
    let kb_hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_ll_proc), hmod, 0) }.ok();
    let ms_hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), hmod, 0) }.ok();

    let mut msg = Default::default();
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }

    if let Some(h) = kb_hook {
        let _ = unsafe { UnhookWindowsHookEx(h) };
    }
    if let Some(h) = ms_hook {
        let _ = unsafe { UnhookWindowsHookEx(h) };
    }
}

fn uia_loop(rx: std::sync::mpsc::Receiver<()>) {
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let automation: Option<IUIAutomation> =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();

    if !refresh_snapshot(automation.as_ref()) {
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if refresh_snapshot(automation.as_ref()) {
                break;
            }
        }
    }

    while rx.recv().is_ok() {
        while rx.try_recv().is_ok() {}
        if HOOK_ACTIVE.load(Ordering::Acquire) && !refresh_snapshot(automation.as_ref()) {
            for _ in 0..3 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if !HOOK_ACTIVE.load(Ordering::Acquire) || refresh_snapshot(automation.as_ref()) {
                    break;
                }
            }
        }
    }

    drop(automation);
    if com_ok {
        unsafe { CoUninitialize() };
    }
}

fn refresh_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return false;
    };
    let mut hwnds: Vec<(HWND, bool)> = Vec::new();
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(hwnd) }.as_bool() {
            let cls = window_class_name(hwnd);
            if cls == "Shell_TrayWnd" || cls == "Shell_SecondaryTrayWnd" {
                let list = unsafe { &mut *(lparam.0 as *mut Vec<(HWND, bool)>) };
                list.push((hwnd, cls == "Shell_TrayWnd"));
            }
        }
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&raw mut hwnds) as isize)) };
    // Put primary Shell_TrayWnd first so Win+X keyboard chord anchors to it.
    hwnds.sort_by_key(|&(_, is_primary)| !is_primary);

    let Ok(cond) = (unsafe { uia.CreateTrueCondition() }) else {
        return false;
    };

    let mut taskbars = Vec::with_capacity(hwnds.len());
    for (hwnd, _) in hwnds {
        let mut tb_rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut tb_rect) }.is_err() {
            continue;
        }
        let monitor = unsafe { MonitorFromRect(&raw const tb_rect, MONITOR_DEFAULTTONEAREST) };
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let on_top = unsafe { GetMonitorInfoW(monitor, &raw mut mi) }.as_bool()
            && tb_rect.top <= mi.rcMonitor.top + 4;

        let mut info = TaskbarInfo {
            rect: tb_rect,
            on_top,
            ..Default::default()
        };

        if let Ok(root) = unsafe { uia.ElementFromHandle(hwnd) }
            && let Ok(arr) = unsafe { root.FindAll(TreeScope_Descendants, &cond) }
            && let Ok(len) = unsafe { arr.Length() }
        {
            for i in 0..len {
                let Ok(el) = (unsafe { arr.GetElement(i) }) else {
                    continue;
                };
                let Ok(ctrl) = (unsafe { el.CurrentControlType() }) else {
                    continue;
                };
                let interactive = ctrl == UIA_ButtonControlTypeId
                    || ctrl == UIA_EditControlTypeId
                    || ctrl == UIA_ComboBoxControlTypeId
                    || ctrl == UIA_MenuItemControlTypeId
                    || ctrl == UIA_SplitButtonControlTypeId
                    || ctrl == UIA_HyperlinkControlTypeId;
                if !interactive {
                    continue;
                }
                if unsafe { el.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool()) {
                    continue;
                }
                let Ok(rect) = (unsafe { el.CurrentBoundingRectangle() }) else {
                    continue;
                };
                if rect.right <= rect.left || rect.bottom <= rect.top {
                    continue;
                }
                if let Ok(auto_id) = unsafe { el.CurrentAutomationId() } {
                    let id_str = auto_id.display().to_string();
                    if info.start_rect.is_none() && id_str == "StartButton" {
                        info.start_rect = Some(rect);
                    } else if id_str == "SystemTrayIcon"
                        && let Ok(cls) = unsafe { el.CurrentClassName() }
                    {
                        match cls.display().to_string().as_str() {
                            "SystemTray.ShowDesktopButton" => info.show_desktop_rect = Some(rect),
                            "SystemTray.OmniButton" => {
                                let name = unsafe { el.CurrentName() }
                                    .map(|n| n.display().to_string().to_ascii_lowercase())
                                    .unwrap_or_default();
                                if !name.contains("volume") && !name.contains("network") {
                                    info.clock_rect = Some(rect);
                                }
                            }
                            "SystemTray.AccentButton" => info.network_rect = Some(rect),
                            "SystemTray.OmniButtonRight" => info.sound_rect = Some(rect),
                            _ => {}
                        }
                    }
                }
                info.occupied.push(rect);
            }
        }
        taskbars.push(info);
    }

    let has_start_rect = taskbars.first().is_some_and(|tb| tb.start_rect.is_some());
    let now = unsafe { GetTickCount64() };
    if let Ok(mut guard) = snapshot_lock().lock() {
        guard.updated_ms = now;
        guard.taskbars = taskbars;
    }
    has_start_rect
}

fn plain_item(id: u32, raw_label: &str) -> MenuEntry {
    let (label, shortcut, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut,
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic,
    }
}

fn icon_item(id: u32, raw_label: &str, icon: &str) -> MenuEntry {
    let (label, shortcut, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut,
        disabled: false,
        checked: false,
        radio: false,
        icon: Some(MenuIcon::Named(icon.into())),
        mnemonic,
    }
}

fn is_terminal_installed() -> bool {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .is_some_and(|p| p.join(r"Microsoft\WindowsApps\wt.exe").is_file())
}

pub fn build_winx_request(x: i32, y: i32, tpm_align: u32) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    let has_wt = is_terminal_installed();
    let term_label = if has_wt {
        s.winx_terminal
    } else {
        s.winx_powershell
    };
    let term_admin_label = if has_wt {
        s.winx_terminal_admin
    } else {
        s.winx_powershell_admin
    };

    MenuRequest {
        x,
        y,
        top_actions: Vec::new(),
        items: vec![
            plain_item(CMD_WINX_INSTALLED_APPS, s.winx_installed_apps),
            plain_item(CMD_WINX_POWER_OPTIONS, s.winx_power_options),
            plain_item(CMD_WINX_EVENT_VIEWER, s.winx_event_viewer),
            plain_item(CMD_WINX_SYSTEM, s.winx_system),
            plain_item(CMD_WINX_DEVICE_MGR, s.winx_device_manager),
            plain_item(CMD_WINX_NETWORK, s.winx_network_connections),
            plain_item(CMD_WINX_DISK_MGR, s.winx_disk_management),
            plain_item(CMD_WINX_COMP_MGR, s.winx_computer_management),
            plain_item(CMD_WINX_TERMINAL, term_label),
            plain_item(CMD_WINX_TERMINAL_ADMIN, term_admin_label),
            MenuEntry::Separator,
            plain_item(CMD_WINX_TASK_MGR, s.winx_task_manager),
            plain_item(CMD_WINX_SETTINGS, s.winx_settings),
            plain_item(CMD_WINX_EXPLORER, s.winx_file_explorer),
            plain_item(CMD_WINX_SEARCH, s.winx_search),
            plain_item(CMD_WINX_RUN, s.winx_run),
            MenuEntry::Separator,
            MenuEntry::Submenu {
                label: s.winx_shutdown_submenu.into(),
                disabled: false,
                icon: None,
                mnemonic: Some('u'),
                children: vec![
                    plain_item(CMD_WINX_SIGN_OUT, s.winx_sign_out),
                    plain_item(CMD_WINX_SLEEP, s.winx_sleep),
                    plain_item(CMD_WINX_SHUT_DOWN, s.winx_shut_down),
                    plain_item(CMD_WINX_RESTART, s.winx_restart),
                ],
            },
            plain_item(CMD_WINX_DESKTOP, s.winx_desktop),
        ],
        is_shell_menu: false,
        tpm_align,
    }
}

pub fn build_menu_request(kind: TaskbarMenuKind, x: i32, y: i32, tpm_align: u32) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    match kind {
        TaskbarMenuKind::WinX => build_winx_request(x, y, tpm_align),
        TaskbarMenuKind::Taskbar => build_taskbar_request(x, y, tpm_align),
        TaskbarMenuKind::Clock => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_CLOCK_DATE_TIME, s.clock_date_time, "clock"),
                icon_item(CMD_CLOCK_NOTIFICATIONS, s.clock_notifications, "bell"),
            ],
        ),
        TaskbarMenuKind::Network => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_NET_SETTINGS, s.net_settings, "wifi"),
                icon_item(CMD_NET_CONNECTIONS, s.winx_network_connections, "sliders-horizontal"),
            ],
        ),
        TaskbarMenuKind::Sound => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_SOUND_SETTINGS, s.sound_settings, "volume-2"),
                icon_item(CMD_SOUND_MIXER, s.sound_mixer, "sliders-horizontal"),
            ],
        ),
        TaskbarMenuKind::ShowDesktop => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_SHOW_DESKTOP, s.show_desktop, "monitor"),
                icon_item(CMD_TASKBAR_SETTINGS, s.taskbar_settings, "settings"),
            ],
        ),
    }
}

fn simple_menu_request(x: i32, y: i32, tpm_align: u32, items: Vec<MenuEntry>) -> MenuRequest {
    MenuRequest {
        x,
        y,
        top_actions: Vec::new(),
        items,
        is_shell_menu: false,
        tpm_align,
    }
}

pub fn build_taskbar_request(x: i32, y: i32, tpm_align: u32) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    simple_menu_request(
        x,
        y,
        tpm_align,
        vec![
            icon_item(CMD_TASKBAR_TASKMGR, s.winx_task_manager, "monitor"),
            icon_item(CMD_TASKBAR_SETTINGS, s.taskbar_settings, "settings"),
        ],
    )
}

fn shell_exec(verb: &str, file: &str, params: Option<&str>) {
    let verb_w = wide_null(verb);
    let file_w = wide_null(file);
    let params_w = params.map(wide_null);
    let params_ptr = params_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(file_w.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

fn is_hiberboot_enabled() -> bool {
    let subkey = wide_null(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power");
    let value = wide_null("HiberbootEnabled");
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&raw mut size),
        )
    }
    .is_ok()
        && data != 0
}

pub fn execute_winx_command(id: u32) {
    if id == 0 {
        return;
    }
    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }
    .is_ok();

    match id {
        CMD_WINX_INSTALLED_APPS => shell_exec("open", "ms-settings:appsfeatures", None),
        CMD_WINX_POWER_OPTIONS => shell_exec("open", "ms-settings:powersleep", None),
        CMD_WINX_EVENT_VIEWER => shell_exec("open", "eventvwr.msc", None),
        CMD_WINX_SYSTEM => shell_exec("open", "ms-settings:about", None),
        CMD_WINX_DEVICE_MGR => shell_exec("open", "devmgmt.msc", None),
        CMD_WINX_NETWORK => shell_exec("open", "ms-settings:network", None),
        CMD_WINX_DISK_MGR => shell_exec("open", "diskmgmt.msc", None),
        CMD_WINX_COMP_MGR => shell_exec("open", "compmgmt.msc", None),
        CMD_WINX_TERMINAL | CMD_WINX_TERMINAL_ADMIN => {
            let exe = if is_terminal_installed() {
                "wt.exe"
            } else {
                "powershell.exe"
            };
            let verb = if id == CMD_WINX_TERMINAL_ADMIN {
                "runas"
            } else {
                "open"
            };
            shell_exec(verb, exe, None);
        }
        CMD_WINX_TASK_MGR => shell_exec("open", "taskmgr.exe", None),
        CMD_WINX_SETTINGS => shell_exec("open", "ms-settings:", None),
        CMD_WINX_EXPLORER => shell_exec("open", "explorer.exe", None),
        CMD_WINX_SEARCH => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{2559a1f8-21d7-11d4-bdaf-00c04f60b9f0}"),
        ),
        CMD_WINX_RUN => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}"),
        ),
        CMD_WINX_SIGN_OUT => shell_exec("open", "shutdown.exe", Some("/l")),
        CMD_WINX_SLEEP => {
            let _ = unsafe { SetSuspendState(0, 0, 0) };
        }
        CMD_WINX_SHUT_DOWN => {
            let args = if is_hiberboot_enabled() {
                "/s /hybrid /t 0"
            } else {
                "/s /t 0"
            };
            shell_exec("open", "shutdown.exe", Some(args));
        }
        CMD_WINX_RESTART => shell_exec("open", "shutdown.exe", Some("/r /t 0")),
        CMD_WINX_DESKTOP => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
        ),
        _ => {}
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

pub fn execute_menu_command(kind: TaskbarMenuKind, id: u32) {
    if id == 0 {
        return;
    }
    if kind == TaskbarMenuKind::WinX {
        execute_winx_command(id);
        return;
    }
    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }
    .is_ok();

    match (kind, id) {
        (TaskbarMenuKind::Taskbar, CMD_TASKBAR_TASKMGR) => shell_exec("open", "taskmgr.exe", None),
        (TaskbarMenuKind::Taskbar | TaskbarMenuKind::ShowDesktop, CMD_TASKBAR_SETTINGS) => {
            shell_exec("open", "ms-settings:taskbar", None);
        }
        (TaskbarMenuKind::Clock, CMD_CLOCK_DATE_TIME) => {
            shell_exec("open", "ms-settings:dateandtime", None);
        }
        (TaskbarMenuKind::Clock, CMD_CLOCK_NOTIFICATIONS) => {
            shell_exec("open", "ms-settings:notifications", None);
        }
        (TaskbarMenuKind::Network, CMD_NET_SETTINGS) => {
            shell_exec("open", "ms-settings:network", None);
        }
        (TaskbarMenuKind::Network, CMD_NET_CONNECTIONS) => {
            shell_exec("open", "ncpa.cpl", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_SETTINGS) => {
            shell_exec("open", "ms-settings:sound", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_MIXER) => {
            shell_exec("open", "ms-settings:apps-volume", None);
        }
        (TaskbarMenuKind::ShowDesktop, CMD_SHOW_DESKTOP) => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
        ),
        _ => {}
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winx_and_taskbar_requests_use_bottom_alignment_and_skip_shell_reorg() {
        let winx = build_winx_request(1314, 1386, TPM_ALIGN_BOTTOM);
        assert!(!winx.is_shell_menu);
        assert_eq!(winx.tpm_align, TPM_ALIGN_BOTTOM);
        assert!(winx.items.len() >= 18);
        assert!(winx.items.iter().any(|e| matches!(
            e,
            MenuEntry::Submenu { label, children, .. }
                if label == "Shut down or sign out" && children.len() == 4
        )));

        let tb = build_taskbar_request(500, 1386, TPM_ALIGN_BOTTOM);
        assert!(!tb.is_shell_menu);
        assert_eq!(tb.tpm_align, TPM_ALIGN_BOTTOM);
        assert_eq!(tb.items.len(), 2);

        for kind in [
            TaskbarMenuKind::Clock,
            TaskbarMenuKind::Network,
            TaskbarMenuKind::Sound,
            TaskbarMenuKind::ShowDesktop,
        ] {
            let req = build_menu_request(kind, 3300, 1386, TPM_ALIGN_BOTTOM);
            assert!(!req.is_shell_menu);
            assert_eq!(req.tpm_align, TPM_ALIGN_BOTTOM);
            assert_eq!(req.items.len(), 2);
        }
    }

    #[test]
    fn anchor_for_rect_places_above_bottom_taskbar_and_below_top_taskbar() {
        let bottom_tb = TaskbarInfo {
            rect: RECT {
                left: 0,
                top: 1392,
                right: 3440,
                bottom: 1440,
            },
            on_top: false,
            ..Default::default()
        };
        assert_eq!(anchor_for_rect(&bottom_tb, 1314), (1314, 1386, TPM_ALIGN_BOTTOM));

        let top_tb = TaskbarInfo {
            rect: RECT {
                left: 0,
                top: 0,
                right: 3440,
                bottom: 48,
            },
            on_top: true,
            ..Default::default()
        };
        assert_eq!(anchor_for_rect(&top_tb, 1314), (1314, 54, 0));
    }
}
