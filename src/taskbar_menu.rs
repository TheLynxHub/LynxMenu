use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use lynxmenu_protocol::{
    MenuEntry, MenuIcon, MenuRequest, TPM_ALIGN_BOTTOM, TPM_ALIGN_RIGHT, parse_menu_label,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    IServiceProvider,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_HDROP, CF_UNICODETEXT};
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegDeleteTreeW, RegGetValueW,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, HWINEVENTHOOK, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationSelectionItemPattern, SetWinEventHook, TreeScope_Children, TreeScope_Descendants,
    UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId,
    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_InvokePatternId, UIA_MenuItemControlTypeId, UIA_SelectionItemPatternId,
    UIA_SplitButtonControlTypeId, UIA_TabItemControlTypeId, UnhookWinEvent,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::Shell::{
    DROPFILES, IFolderView2, IPersistFolder2, IShellBrowser, IShellDispatch4, IShellItem,
    IShellWindows, IWebBrowser2, SHCreateItemFromIDList, SID_STopLevelBrowser,
    SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY, Shell as ShellClsid,
    ShellExecuteW, ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_FOREGROUND, EnumWindows, FindWindowExW,
    FindWindowW, GA_ROOT, GetAncestor, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetParent, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, KBDLLHOOKSTRUCT,
    LLKHF_INJECTED, LLMHF_INJECTED, MSLLHOOKSTRUCT, OBJID_WINDOW, SW_SHOWNORMAL,
    SetForegroundWindow, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WindowFromPoint,
};
use windows::core::{BOOL, BSTR, Interface, PCWSTR, PWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarMenuKind {
    WinX,
    Taskbar,
    Clock,
    Network,
    Sound,
    ShowDesktop,
    NotificationItem,
    NotificationGroup,
    NotificationCenter,
    ExplorerTab,
    ExplorerAddressBar,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplorerBarTarget {
    pub cabinet_hwnd: isize,
    pub tab_index: usize,
    pub tab_count: usize,
    pub tab_selected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationTarget {
    pub app_name: String,
    pub nc_hwnd: isize,
    pub settings_rect: Option<(i32, i32, i32, i32)>,
    pub is_group_header: bool,
}

/// Events emitted from the taskbar / `Win+X` / Notification Center / Explorer bar input hooks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskbarEvent {
    Menu {
        kind: TaskbarMenuKind,
        x: i32,
        y: i32,
        tpm_align: u32,
        notification: Option<NotificationTarget>,
        explorer_bar: Option<ExplorerBarTarget>,
    },
    Dismiss,
}

#[derive(Clone, Debug)]
struct PendingClick {
    kind: TaskbarMenuKind,
    x: i32,
    y: i32,
    tpm_align: u32,
    notification: Option<NotificationTarget>,
    explorer_bar: Option<ExplorerBarTarget>,
}

#[derive(Clone, Debug, Default)]
struct NotificationItemInfo {
    rect: RECT,
    settings_rect: Option<RECT>,
}

#[derive(Clone, Debug, Default)]
struct NotificationGroupInfo {
    rect: RECT,
    app_name: String,
    header_settings_rect: Option<RECT>,
    items: Vec<NotificationItemInfo>,
}

#[derive(Clone, Debug, Default)]
struct NotificationSnapshot {
    updated_ms: u64,
    hwnd: isize,
    rect: RECT,
    grid_rect: Option<RECT>,
    calendar_rect: Option<RECT>,
    excluded: Vec<RECT>,
    groups: Vec<NotificationGroupInfo>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TaskbarEdge {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Clone, Debug, Default)]
struct TaskbarInfo {
    rect: RECT,
    edge: TaskbarEdge,
    start_rect: Option<RECT>,
    clock_rect: Option<RECT>,
    network_rect: Option<RECT>,
    sound_rect: Option<RECT>,
    show_desktop_rect: Option<RECT>,
    occupied: Vec<RECT>,
}

#[derive(Clone, Debug, Default)]
struct ExplorerTabInfo {
    rect: RECT,
    is_selected: bool,
}

#[derive(Clone, Debug, Default)]
struct ExplorerBarSnapshot {
    updated_ms: u64,
    cabinet_hwnd: isize,
    bridge_hwnd: isize,
    bridge_rect: RECT,
    tabs: Vec<ExplorerTabInfo>,
    address_bar_rect: Option<RECT>,
    address_editing: bool,
}

#[derive(Clone, Debug, Default)]
struct TaskbarSnapshot {
    updated_ms: u64,
    taskbars: Vec<TaskbarInfo>,
    nc: NotificationSnapshot,
    explorer_bar: ExplorerBarSnapshot,
}

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static NC_HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static EXPLORER_BAR_ACTIVE: AtomicBool = AtomicBool::new(false);
static POPUP_OPEN: AtomicBool = AtomicBool::new(false);
static GLOBAL_DISMISS_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_REFRESH_REQ_MS: AtomicU64 = AtomicU64::new(0);
static WAS_OVER_TASKBAR: AtomicBool = AtomicBool::new(false);
static WAS_OVER_NC: AtomicBool = AtomicBool::new(false);
static WAS_OVER_EXPLORER_BAR: AtomicBool = AtomicBool::new(false);
static NC_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
static NC_SETTLE_REFRESH: AtomicBool = AtomicBool::new(false);
static EXPLORER_BAR_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
static TB_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
static TB_REFRESH_NEEDED: AtomicBool = AtomicBool::new(false);
static LAST_NC_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static LAST_CABINET_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

static WINX_HELD: AtomicBool = AtomicBool::new(false);
static WINX_SWALLOW_UP: AtomicBool = AtomicBool::new(false);

static SNAPSHOT: OnceLock<Mutex<TaskbarSnapshot>> = OnceLock::new();
static PENDING_CLICK: OnceLock<Mutex<Option<PendingClick>>> = OnceLock::new();
static EVENT_TX: OnceLock<async_channel::Sender<TaskbarEvent>> = OnceLock::new();
static UIA_WAKE_TX: OnceLock<std::sync::mpsc::SyncSender<()>> = OnceLock::new();

const SNAPSHOT_MAX_AGE_MS: u64 = 3000;
const NC_SNAPSHOT_MAX_AGE_MS: u64 = 5000;
const EXPLORER_BAR_SNAPSHOT_MAX_AGE_MS: u64 = 5000;
const HOVER_REFRESH_THROTTLE_MS: u64 = 150;

pub const CMD_TASKBAR_TASKMGR: u32 = 1;
pub const CMD_TASKBAR_SETTINGS: u32 = 2;

const CMD_TB_WIN_CASCADE: u32 = 30;
const CMD_TB_WIN_TILE_H: u32 = 31;
const CMD_TB_WIN_TILE_V: u32 = 32;
const CMD_TB_WIN_MINIMIZE_ALL: u32 = 33;
const CMD_TB_WIN_UNDO_MINIMIZE: u32 = 34;
const CMD_TB_WIN_SHOW_DESKTOP: u32 = 35;
const CMD_TB_RESTART_EXPLORER: u32 = 36;
const CMD_TB_POWER_LOCK: u32 = 37;
const CMD_TB_POWER_SLEEP: u32 = 38;
const CMD_TB_POWER_END_UNRESPONSIVE: u32 = 39;

static EXTRA_TASKBAR_POWER: AtomicU8 = AtomicU8::new(0);
const TB_POWER_ENABLED: u8 = 1 << 0;
const TB_POWER_WINDOWS: u8 = 1 << 1;
const TB_POWER_WIN_SUBMENU: u8 = 1 << 2;
const TB_POWER_RESTART_EXP: u8 = 1 << 3;
const TB_POWER_RESTART_ALWAYS: u8 = 1 << 4;
const TB_POWER_GROUP: u8 = 1 << 5;

pub fn set_extra_taskbar_power(
    enabled: bool,
    window_actions: bool,
    window_submenu: bool,
    restart_explorer: bool,
    restart_explorer_always: bool,
    power_group: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= TB_POWER_ENABLED;
    }
    if window_actions {
        bits |= TB_POWER_WINDOWS;
    }
    if window_submenu {
        bits |= TB_POWER_WIN_SUBMENU;
    }
    if restart_explorer {
        bits |= TB_POWER_RESTART_EXP;
    }
    if restart_explorer_always {
        bits |= TB_POWER_RESTART_ALWAYS;
    }
    if power_group {
        bits |= TB_POWER_GROUP;
    }
    EXTRA_TASKBAR_POWER.store(bits, Ordering::Release);
}

const CMD_CLOCK_DATE_TIME: u32 = 1;
const CMD_CLOCK_NOTIFICATIONS: u32 = 2;

const CMD_NET_DIAGNOSE: u32 = 1;
const CMD_NET_SPEED_TEST: u32 = 2;
const CMD_NET_SETTINGS: u32 = 3;

const CMD_SOUND_TROUBLESHOOT: u32 = 1;
const CMD_SOUND_MIXER: u32 = 2;
const CMD_SOUND_SETTINGS: u32 = 3;

const CMD_SHOW_DESKTOP: u32 = 1;

const CMD_NOTIF_TURN_OFF: u32 = 1;
const CMD_NOTIF_SETTINGS: u32 = 2;
const CMD_NOTIF_HIGH_PRIORITY: u32 = 3;

const CMD_TAB_CLOSE: u32 = 1;
const CMD_TAB_CLOSE_OTHERS: u32 = 2;
const CMD_TAB_CLOSE_RIGHT: u32 = 3;
const CMD_TAB_DUPLICATE: u32 = 4;

const CMD_ADDR_COPY: u32 = 1;
const CMD_ADDR_COPY_TEXT: u32 = 2;
const CMD_ADDR_EDIT: u32 = 3;
const CMD_ADDR_DELETE_HISTORY: u32 = 4;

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

pub fn set_notification_center_active(active: bool) {
    NC_HOOK_ACTIVE.store(active, Ordering::Release);
    if active {
        NC_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    } else if let Ok(mut guard) = snapshot_lock().try_lock() {
        guard.nc = NotificationSnapshot::default();
        WAS_OVER_NC.store(false, Ordering::Release);
        NC_REFRESH_PENDING.store(false, Ordering::Release);
        NC_SETTLE_REFRESH.store(false, Ordering::Release);
    }
}

pub fn set_explorer_bar_active(active: bool) {
    EXPLORER_BAR_ACTIVE.store(active, Ordering::Release);
    if active {
        EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    } else if let Ok(mut guard) = snapshot_lock().try_lock() {
        guard.explorer_bar = ExplorerBarSnapshot::default();
        WAS_OVER_EXPLORER_BAR.store(false, Ordering::Release);
        EXPLORER_BAR_REFRESH_PENDING.store(false, Ordering::Release);
    }
}

/// Wakes the UIA thread to re-scan taskbar button positions (e.g. after Explorer restarts).
pub fn refresh() {
    if HOOK_ACTIVE.load(Ordering::Acquire) {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    }
}

pub fn set_popup_open(open: bool) {
    POPUP_OPEN.store(open, Ordering::Release);
}

/// Enables global Esc / outside-click dismissal for non-activating popups (e.g. Explorer Edit boxes)
/// that do not take Win32 foreground focus.
pub fn set_global_dismiss(active: bool) {
    GLOBAL_DISMISS_ACTIVE.store(active, Ordering::Release);
}

fn point_is_over_own_process(pt: POINT) -> bool {
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hit, Some(&raw mut pid)) };
    pid == std::process::id()
}

pub fn start(
    initial_active: bool,
    initial_nc_active: bool,
    initial_explorer_bar_active: bool,
) -> async_channel::Receiver<TaskbarEvent> {
    let (tx, rx) = async_channel::unbounded();
    let _ = EVENT_TX.set(tx);
    HOOK_ACTIVE.store(initial_active, Ordering::Release);
    NC_HOOK_ACTIVE.store(initial_nc_active, Ordering::Release);
    EXPLORER_BAR_ACTIVE.store(initial_explorer_bar_active, Ordering::Release);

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

fn taskbar_edge(tb_rect: RECT, monitor_rect: RECT) -> TaskbarEdge {
    let tb_w = tb_rect.right - tb_rect.left;
    let tb_h = tb_rect.bottom - tb_rect.top;
    if tb_h > tb_w {
        let tb_cx = tb_rect.left + tb_w / 2;
        let mon_cx = monitor_rect.left + (monitor_rect.right - monitor_rect.left) / 2;
        if tb_cx < mon_cx {
            TaskbarEdge::Left
        } else {
            TaskbarEdge::Right
        }
    } else {
        let tb_cy = tb_rect.top + tb_h / 2;
        let mon_cy = monitor_rect.top + (monitor_rect.bottom - monitor_rect.top) / 2;
        if tb_cy < mon_cy {
            TaskbarEdge::Top
        } else {
            TaskbarEdge::Bottom
        }
    }
}

fn monitor_edge_for_rect(tb_rect: RECT) -> TaskbarEdge {
    let monitor = unsafe { MonitorFromRect(&raw const tb_rect, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &raw mut mi) }.as_bool() {
        taskbar_edge(tb_rect, mi.rcMonitor)
    } else {
        TaskbarEdge::Bottom
    }
}

fn anchor_for_edge(edge: TaskbarEdge, tb_rect: RECT, x: i32, y: i32) -> (i32, i32, u32) {
    match edge {
        TaskbarEdge::Bottom => (x, tb_rect.top - 6, TPM_ALIGN_BOTTOM),
        TaskbarEdge::Top => (x, tb_rect.bottom + 6, 0),
        TaskbarEdge::Left => (tb_rect.right + 6, y, 0),
        TaskbarEdge::Right => (tb_rect.left - 6, y, TPM_ALIGN_RIGHT),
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

fn is_shell_experience_host_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
    else {
        return false;
    };
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &raw mut len,
        )
    }
    .is_ok();
    let _ = unsafe { CloseHandle(handle) };
    if !ok || len == 0 {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.rsplit('\\')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("ShellExperienceHost.exe"))
}

fn is_notification_center_hwnd(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }
    if window_class_name(hwnd) != "Windows.UI.Core.CoreWindow" {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    if !is_shell_experience_host_pid(pid) {
        return false;
    }
    // Exclude small transient toast popups/other flyouts only when empty; NC fills most of display height.
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_err() {
        return false;
    }
    (rect.bottom - rect.top) >= 300 && (rect.right - rect.left) >= 250
}

fn point_is_over_nc_hwnd(pt: POINT, expected_hwnd: isize) -> bool {
    if expected_hwnd == 0 {
        return false;
    }
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    let target = if root.is_invalid() { hit } else { root };
    target.0 as isize == expected_hwnd
}

unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread_id: u32,
    _event_time: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND || id_object != OBJID_WINDOW.0 {
        return;
    }
    let tb_active = HOOK_ACTIVE.load(Ordering::Acquire);
    let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
    let eb_active = EXPLORER_BAR_ACTIVE.load(Ordering::Acquire);
    if !tb_active && !nc_active && !eb_active {
        return;
    }
    let mut wake_uia = false;
    if tb_active && TB_REFRESH_NEEDED.load(Ordering::Acquire) {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        wake_uia = true;
    }
    if nc_active && is_notification_center_hwnd(hwnd) {
        LAST_NC_HWND.store(hwnd.0 as isize, Ordering::Release);
        NC_SETTLE_REFRESH.store(true, Ordering::Release);
        NC_REFRESH_PENDING.store(true, Ordering::Release);
        wake_uia = true;
    } else if eb_active && window_class_name(hwnd) == "CabinetWClass" {
        LAST_CABINET_HWND.store(hwnd.0 as isize, Ordering::Release);
        EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
        wake_uia = true;
    }
    if wake_uia && let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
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
    if code >= 0 && lparam.0 != 0 {
        let tb_active = HOOK_ACTIVE.load(Ordering::Acquire);
        let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
        let global_dismiss = GLOBAL_DISMISS_ACTIVE.load(Ordering::Acquire);
        if tb_active || nc_active || global_dismiss {
            let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            if (nc_active || global_dismiss) && kb.vkCode == 0x1B && POPUP_OPEN.load(Ordering::Acquire) {
                let msg = wparam.0 as u32;
                let key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                if key_down {
                    if global_dismiss {
                        if let Some(tx) = EVENT_TX.get() {
                            let _ = tx.try_send(TaskbarEvent::Dismiss);
                        }
                        return LRESULT(1);
                    }
                    let last_nc = LAST_NC_HWND.load(Ordering::Acquire);
                    let fg =
                        unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
                    if last_nc != 0 && fg.0 as isize == last_nc {
                        if let Some(tx) = EVENT_TX.get() {
                            let _ = tx.try_send(TaskbarEvent::Dismiss);
                        }
                        return LRESULT(1);
                    }
                }
            }
            if tb_active && kb.vkCode == 'X' as u32 {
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
                                notification: None,
                                explorer_bar: None,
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
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let tb_active = HOOK_ACTIVE.load(Ordering::Acquire);
    let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
    let eb_active = EXPLORER_BAR_ACTIVE.load(Ordering::Acquire);
    let global_dismiss = GLOBAL_DISMISS_ACTIVE.load(Ordering::Acquire);
    if code >= 0 && lparam.0 != 0 && (tb_active || nc_active || eb_active || global_dismiss) {
        let msg = wparam.0 as u32;
        let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let injected = (mouse.flags & LLMHF_INJECTED) != 0;

        if global_dismiss
            && POPUP_OPEN.load(Ordering::Acquire)
            && (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN)
            && !point_is_over_own_process(mouse.pt)
            && let Some(tx) = EVENT_TX.get()
        {
            let _ = tx.try_send(TaskbarEvent::Dismiss);
        }

        if msg == WM_MOUSEMOVE {
            if let Ok(guard) = snapshot_lock().try_lock() {
                let over_tb =
                    tb_active && guard.taskbars.iter().any(|tb| rect_contains(tb.rect, mouse.pt));
                let was_over_tb = WAS_OVER_TASKBAR.swap(over_tb, Ordering::AcqRel);
                let over_nc =
                    nc_active && guard.nc.hwnd != 0 && rect_contains(guard.nc.rect, mouse.pt);
                let was_over_nc = WAS_OVER_NC.swap(over_nc, Ordering::AcqRel);
                let over_eb = eb_active
                    && guard.explorer_bar.bridge_hwnd != 0
                    && rect_contains(guard.explorer_bar.bridge_rect, mouse.pt);
                let was_over_eb = WAS_OVER_EXPLORER_BAR.swap(over_eb, Ordering::AcqRel);
                if over_tb || over_nc || over_eb {
                    let now = unsafe { GetTickCount64() };
                    let last = LAST_REFRESH_REQ_MS.load(Ordering::Relaxed);
                    if ((!was_over_tb && over_tb)
                        || (!was_over_nc && over_nc)
                        || (!was_over_eb && over_eb)
                        || now.saturating_sub(last) >= HOVER_REFRESH_THROTTLE_MS)
                        && LAST_REFRESH_REQ_MS
                            .compare_exchange(last, now, Ordering::AcqRel, Ordering::Relaxed)
                            .is_ok()
                        && let Some(tx) = UIA_WAKE_TX.get()
                    {
                        if over_tb {
                            TB_REFRESH_PENDING.store(true, Ordering::Release);
                        }
                        if over_nc {
                            NC_REFRESH_PENDING.store(true, Ordering::Release);
                        }
                        if over_eb {
                            EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
                        }
                        let _ = tx.try_send(());
                    }
                }
            }
        } else if nc_active && msg == WM_MOUSEWHEEL && WAS_OVER_NC.load(Ordering::Acquire) {
            if let Ok(mut guard) = snapshot_lock().try_lock() {
                guard.nc.groups.clear();
            }
            NC_REFRESH_PENDING.store(true, Ordering::Release);
            if let Some(tx) = UIA_WAKE_TX.get() {
                let _ = tx.try_send(());
            }
        } else if !injected && msg == WM_RBUTTONDOWN {
            if !ctrl_bypass_active()
                && let Some(click) = (tb_active.then(|| classify_taskbar_click(mouse.pt)).flatten())
                    .or_else(|| nc_active.then(|| classify_notification_click(mouse.pt)).flatten())
                    .or_else(|| eb_active.then(|| classify_explorer_bar_click(mouse.pt)).flatten())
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
                    notification: click.notification,
                    explorer_bar: click.explorer_bar,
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
            if nc_active {
                if POPUP_OPEN.load(Ordering::Acquire) {
                    let last_nc = LAST_NC_HWND.load(Ordering::Acquire);
                    if last_nc != 0 && point_is_over_nc_hwnd(mouse.pt, last_nc)
                        && let Some(tx) = EVENT_TX.get()
                    {
                        let _ = tx.try_send(TaskbarEvent::Dismiss);
                    }
                }
                let clicked_nc = snapshot_lock()
                    .try_lock()
                    .ok()
                    .is_some_and(|g| g.nc.hwnd != 0 && rect_contains(g.nc.rect, mouse.pt));
                if clicked_nc {
                    NC_SETTLE_REFRESH.store(true, Ordering::Release);
                    NC_REFRESH_PENDING.store(true, Ordering::Release);
                    if let Some(tx) = UIA_WAKE_TX.get() {
                        let _ = tx.try_send(());
                    }
                }
            }
            if eb_active {
                let clicked_eb = snapshot_lock().try_lock().ok().is_some_and(|g| {
                    g.explorer_bar.bridge_hwnd != 0
                        && rect_contains(g.explorer_bar.bridge_rect, mouse.pt)
                });
                if clicked_eb {
                    EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
                    if let Some(tx) = UIA_WAKE_TX.get() {
                        let _ = tx.try_send(());
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn classify_taskbar_click(pt: POINT) -> Option<PendingClick> {
    let now = unsafe { GetTickCount64() };
    let (matched, empty_snapshot, stale) = {
        let guard = snapshot_lock().try_lock().ok()?;
        if guard.taskbars.is_empty() {
            (None, true, true)
        } else {
            let Some(tb) = guard.taskbars.iter().find(|tb| rect_contains(tb.rect, pt)) else {
                return None;
            };
            let stale = now.saturating_sub(guard.updated_ms) > SNAPSHOT_MAX_AGE_MS;
            let has_uia = has_taskbar_uia(tb);
            let hit = if let Some(start) = tb.start_rect
                && rect_contains(start, pt)
            {
                let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, start.left, start.top);
                Some(PendingClick {
                    kind: TaskbarMenuKind::WinX,
                    x,
                    y,
                    tpm_align,
                    notification: None,
                    explorer_bar: None,
                })
            } else if let Some(sd) = tb.show_desktop_rect
                && rect_contains(sd, pt)
            {
                let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                Some(PendingClick {
                    kind: TaskbarMenuKind::ShowDesktop,
                    x,
                    y,
                    tpm_align,
                    notification: None,
                    explorer_bar: None,
                })
            } else if has_uia
                && let Some(clock) = tb.clock_rect
                && rect_contains(clock, pt)
            {
                let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                Some(PendingClick {
                    kind: TaskbarMenuKind::Clock,
                    x,
                    y,
                    tpm_align,
                    notification: None,
                    explorer_bar: None,
                })
            } else if has_uia
                && let Some(net) = tb.network_rect
                && rect_contains(net, pt)
            {
                let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                Some(PendingClick {
                    kind: TaskbarMenuKind::Network,
                    x,
                    y,
                    tpm_align,
                    notification: None,
                    explorer_bar: None,
                })
            } else if has_uia
                && let Some(sound) = tb.sound_rect
                && rect_contains(sound, pt)
            {
                let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                Some(PendingClick {
                    kind: TaskbarMenuKind::Sound,
                    x,
                    y,
                    tpm_align,
                    notification: None,
                    explorer_bar: None,
                })
            } else if has_uia && !tb.occupied.iter().any(|r| rect_contains(*r, pt)) {
                let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                Some(PendingClick {
                    kind: TaskbarMenuKind::Taskbar,
                    x,
                    y,
                    tpm_align,
                    notification: None,
                    explorer_bar: None,
                })
            } else {
                None
            };
            (hit, false, stale)
        }
    };
    if matched.is_some() && point_is_over_taskbar_window(pt) {
        if stale {
            TB_REFRESH_PENDING.store(true, Ordering::Release);
            if let Some(tx) = UIA_WAKE_TX.get() {
                let _ = tx.try_send(());
            }
        }
        return matched;
    }
    if !empty_snapshot || point_is_over_taskbar_window(pt) {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    }
    None
}

fn rect_tuple(r: RECT) -> (i32, i32, i32, i32) {
    (r.left, r.top, r.right, r.bottom)
}

fn hit_test_notification(nc: &NotificationSnapshot, pt: POINT) -> Option<(TaskbarMenuKind, Option<NotificationTarget>)> {
    if !rect_contains(nc.rect, pt) {
        return None;
    }
    if nc.calendar_rect.is_some_and(|r| rect_contains(r, pt)) {
        return None;
    }
    if nc.excluded.iter().any(|r| rect_contains(*r, pt)) {
        return None;
    }
    for group in &nc.groups {
        for item in &group.items {
            if rect_contains(item.rect, pt) {
                return Some((
                    TaskbarMenuKind::NotificationItem,
                    Some(NotificationTarget {
                        app_name: group.app_name.clone(),
                        nc_hwnd: nc.hwnd,
                        settings_rect: item.settings_rect.or(group.header_settings_rect).map(rect_tuple),
                        is_group_header: false,
                    }),
                ));
            }
        }
        if rect_contains(group.rect, pt) {
            return Some((
                TaskbarMenuKind::NotificationGroup,
                Some(NotificationTarget {
                    app_name: group.app_name.clone(),
                    nc_hwnd: nc.hwnd,
                    settings_rect: group.header_settings_rect.map(rect_tuple),
                    is_group_header: true,
                }),
            ));
        }
    }
    if nc.grid_rect.is_some_and(|r| rect_contains(r, pt)) {
        return Some((TaskbarMenuKind::NotificationCenter, None));
    }
    None
}

fn classify_notification_click(pt: POINT) -> Option<PendingClick> {
    let now = unsafe { GetTickCount64() };
    let (hwnd, hit) = {
        let guard = snapshot_lock().try_lock().ok()?;
        let nc = &guard.nc;
        if nc.hwnd == 0 || now.saturating_sub(nc.updated_ms) > NC_SNAPSHOT_MAX_AGE_MS {
            (0, None)
        } else {
            (nc.hwnd, hit_test_notification(nc, pt))
        }
    };
    if let Some((kind, notification)) = hit
        && point_is_over_nc_hwnd(pt, hwnd)
    {
        // Notification Center lives in Windows band ZBID_IMMERSIVE_MCHROME (4), above normal
        // desktop TOPMOST windows (band 1), so anchor immediately left of NC to prevent clipping.
        let nc_left = snapshot_lock()
            .try_lock()
            .ok()
            .map_or(pt.x, |g| g.nc.rect.left);
        let anchor_x = (nc_left - 8).max(0);
        return Some(PendingClick {
            kind,
            x: anchor_x,
            y: pt.y,
            tpm_align: TPM_ALIGN_RIGHT,
            notification,
            explorer_bar: None,
        });
    }
    let hit_hwnd = unsafe { WindowFromPoint(pt) };
    let root = unsafe { GetAncestor(hit_hwnd, GA_ROOT) };
    let target = if root.is_invalid() { hit_hwnd } else { root };
    if is_notification_center_hwnd(target) {
        LAST_NC_HWND.store(target.0 as isize, Ordering::Release);
        NC_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    }
    None
}

fn rects_overlap(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

fn hit_test_explorer_bar(
    eb: &ExplorerBarSnapshot,
    pt: POINT,
) -> Option<(TaskbarMenuKind, ExplorerBarTarget)> {
    if eb.cabinet_hwnd == 0 || !rect_contains(eb.bridge_rect, pt) {
        return None;
    }
    let tab_count = eb.tabs.len();
    for (idx, tab) in eb.tabs.iter().enumerate() {
        if rect_contains(tab.rect, pt) {
            return Some((
                TaskbarMenuKind::ExplorerTab,
                ExplorerBarTarget {
                    cabinet_hwnd: eb.cabinet_hwnd,
                    tab_index: idx,
                    tab_count,
                    tab_selected: tab.is_selected,
                },
            ));
        }
    }
    if !eb.address_editing
        && let Some(addr) = eb.address_bar_rect
        && rect_contains(addr, pt)
    {
        return Some((
            TaskbarMenuKind::ExplorerAddressBar,
            ExplorerBarTarget {
                cabinet_hwnd: eb.cabinet_hwnd,
                tab_index: 0,
                tab_count,
                tab_selected: false,
            },
        ));
    }
    None
}

fn classify_explorer_bar_click(pt: POINT) -> Option<PendingClick> {
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return None;
    }
    if window_class_name(hit) != "Microsoft.UI.Content.DesktopChildSiteBridge" {
        return None;
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    if root.is_invalid() || window_class_name(root) != "CabinetWClass" {
        return None;
    }
    let cab_hwnd = root.0 as isize;
    LAST_CABINET_HWND.store(cab_hwnd, Ordering::Release);

    let now = unsafe { GetTickCount64() };
    let matched = {
        let guard = snapshot_lock().try_lock().ok()?;
        let eb = &guard.explorer_bar;
        if eb.cabinet_hwnd == cab_hwnd
            && now.saturating_sub(eb.updated_ms) <= EXPLORER_BAR_SNAPSHOT_MAX_AGE_MS
        {
            hit_test_explorer_bar(eb, pt)
        } else {
            None
        }
    };
    if let Some((kind, target)) = matched {
        return Some(PendingClick {
            kind,
            x: pt.x,
            y: pt.y,
            tpm_align: 0,
            notification: None,
            explorer_bar: Some(target),
        });
    }
    EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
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

fn fallback_winx_anchor(edge: TaskbarEdge, tb_rect: RECT) -> (i32, i32, u32) {
    let centered = is_taskbar_centered();
    let x = if centered {
        (tb_rect.left + tb_rect.right) / 2 - 140
    } else {
        tb_rect.left + 12
    };
    let y = if centered {
        (tb_rect.top + tb_rect.bottom) / 2 - 140
    } else {
        tb_rect.top + 12
    };
    anchor_for_edge(edge, tb_rect, x, y)
}

fn winx_anchor_from_snapshot() -> (i32, i32, u32) {
    if let Ok(guard) = snapshot_lock().try_lock()
        && let Some(tb) = guard.taskbars.first()
    {
        if let Some(start) = tb.start_rect {
            return anchor_for_edge(tb.edge, tb.rect, start.left, start.top);
        }
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
        return fallback_winx_anchor(tb.edge, tb.rect);
    }
    TB_REFRESH_PENDING.store(true, Ordering::Release);
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
    let class = wide_null("Shell_TrayWnd");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) }
        && !hwnd.is_invalid()
    {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_ok() {
            return fallback_winx_anchor(monitor_edge_for_rect(rect), rect);
        }
    }
    (12, 1000, TPM_ALIGN_BOTTOM)
}

fn input_hook_loop() {
    let hmod = unsafe { GetModuleHandleW(None) }.ok().map(Into::into);
    let kb_hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_ll_proc), hmod, 0) }.ok();
    let ms_hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), hmod, 0) }.ok();
    let fg_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };

    let mut msg = Default::default();
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }

    if !fg_hook.is_invalid() {
        let _ = unsafe { UnhookWinEvent(fg_hook) };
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
    if EXPLORER_BAR_ACTIVE.load(Ordering::Acquire) {
        let _ = refresh_explorer_bar_snapshot(automation.as_ref());
    }

    while rx.recv().is_ok() {
        while rx.try_recv().is_ok() {}
        let tb_active = HOOK_ACTIVE.load(Ordering::Acquire);
        let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
        let eb_active = EXPLORER_BAR_ACTIVE.load(Ordering::Acquire);
        if !tb_active && !nc_active && !eb_active {
            continue;
        }
        let nc_pending = NC_REFRESH_PENDING.swap(false, Ordering::AcqRel);
        let eb_pending = EXPLORER_BAR_REFRESH_PENDING.swap(false, Ordering::AcqRel);
        let tb_pending =
            TB_REFRESH_PENDING.swap(false, Ordering::AcqRel) || (!nc_pending && !eb_pending);
        if nc_pending && nc_active {
            if NC_SETTLE_REFRESH.swap(false, Ordering::AcqRel) {
                std::thread::sleep(std::time::Duration::from_millis(260));
            }
            let settled = refresh_nc_snapshot(automation.as_ref());
            if !settled {
                for _ in 0..3 {
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    if !NC_HOOK_ACTIVE.load(Ordering::Acquire)
                        || refresh_nc_snapshot(automation.as_ref())
                    {
                        break;
                    }
                }
            }
        }
        if eb_pending && eb_active {
            let _ = refresh_explorer_bar_snapshot(automation.as_ref());
        }
        if tb_pending && tb_active && !refresh_snapshot(automation.as_ref()) {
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

fn find_notification_center_hwnd() -> Option<HWND> {
    let last = LAST_NC_HWND.load(Ordering::Acquire);
    if last != 0 {
        let hwnd = HWND(last as *mut _);
        if is_notification_center_hwnd(hwnd) {
            return Some(hwnd);
        }
    }
    let class = wide_null("Windows.UI.Core.CoreWindow");
    let title = wide_null("Notification Center");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr())) }
        && is_notification_center_hwnd(hwnd)
    {
        LAST_NC_HWND.store(hwnd.0 as isize, Ordering::Release);
        return Some(hwnd);
    }
    let mut found: Option<HWND> = None;
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if is_notification_center_hwnd(hwnd) {
            let slot = unsafe { &mut *(lparam.0 as *mut Option<HWND>) };
            *slot = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&raw mut found) as isize)) };
    if let Some(h) = found {
        LAST_NC_HWND.store(h.0 as isize, Ordering::Release);
    }
    found
}

fn el_auto_id(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentAutomationId() }
        .map(|s| s.display().to_string())
        .unwrap_or_default()
}

fn el_class_name(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentClassName() }
        .map(|s| s.display().to_string())
        .unwrap_or_default()
}

fn el_name(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentName() }
        .map(|s| s.display().to_string())
        .unwrap_or_default()
}

fn el_visible_rect(el: &IUIAutomationElement) -> Option<RECT> {
    if unsafe { el.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool()) {
        return None;
    }
    let r = unsafe { el.CurrentBoundingRectangle() }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

fn find_by_auto_id(
    uia: &IUIAutomation,
    parent: &IUIAutomationElement,
    id: &str,
) -> Option<IUIAutomationElement> {
    let cond = unsafe { uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))) }.ok()?;
    unsafe { parent.FindFirst(TreeScope_Descendants, &cond) }.ok()
}

fn refresh_nc_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return true;
    };
    let Some(hwnd) = find_notification_center_hwnd() else {
        if let Ok(mut guard) = snapshot_lock().lock() {
            guard.nc = NotificationSnapshot::default();
        }
        return true;
    };
    let mut nc_rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut nc_rect) }.is_err() {
        return true;
    }
    let mut nc = NotificationSnapshot {
        updated_ms: unsafe { GetTickCount64() },
        hwnd: hwnd.0 as isize,
        rect: nc_rect,
        ..Default::default()
    };

    if let Ok(root) = unsafe { uia.ElementFromHandle(hwnd) } {
        if let Some(cal) = find_by_auto_id(uia, &root, "CalendarCenterGrid") {
            nc.calendar_rect = el_visible_rect(&cal);
        }
        if let Some(grid) = find_by_auto_id(uia, &root, "NotificationCenterGrid") {
            nc.grid_rect = el_visible_rect(&grid);
            if let Some(dnd) = find_by_auto_id(uia, &grid, "DoNotDisturbButton")
                && let Some(r) = el_visible_rect(&dnd)
            {
                nc.excluded.push(r);
            }
            if let Some(clear) = find_by_auto_id(uia, &grid, "ClearAllButton")
                && let Some(r) = el_visible_rect(&clear)
            {
                nc.excluded.push(r);
            }
            if let Some(list) = find_by_auto_id(uia, &grid, "MainListView")
                && let Ok(cond) = unsafe { uia.CreateTrueCondition() }
                && let Ok(group_arr) = unsafe { list.FindAll(TreeScope_Children, &cond) }
                && let Ok(group_len) = unsafe { group_arr.Length() }
            {
                for gi in 0..group_len {
                    let Ok(group_el) = (unsafe { group_arr.GetElement(gi) }) else {
                        continue;
                    };
                    if el_class_name(&group_el) != "ListViewHeaderItem" {
                        continue;
                    }
                    let Some(group_rect) = el_visible_rect(&group_el) else {
                        continue;
                    };
                    let mut group = NotificationGroupInfo {
                        rect: group_rect,
                        app_name: el_name(&group_el)
                            .strip_prefix("Notifications from ")
                            .unwrap_or("")
                            .to_owned(),
                        ..Default::default()
                    };
                    if let Ok(child_arr) = unsafe { group_el.FindAll(TreeScope_Children, &cond) }
                        && let Ok(child_len) = unsafe { child_arr.Length() }
                    {
                        for ci in 0..child_len {
                            let Ok(child_el) = (unsafe { child_arr.GetElement(ci) }) else {
                                continue;
                            };
                            let cls = el_class_name(&child_el);
                            let aid = el_auto_id(&child_el);
                            if aid == "Title" {
                                let title = el_name(&child_el);
                                if !title.trim().is_empty() {
                                    group.app_name = title;
                                }
                            } else if aid == "SettingsButton" {
                                if let Some(r) = el_visible_rect(&child_el) {
                                    group.header_settings_rect = Some(r);
                                    nc.excluded.push(r);
                                }
                            } else if aid == "DismissButton" {
                                if let Some(r) = el_visible_rect(&child_el) {
                                    nc.excluded.push(r);
                                }
                            } else if cls == "ListViewItem"
                                && let Some(item_rect) = el_visible_rect(&child_el)
                            {
                                let mut item = NotificationItemInfo {
                                    rect: item_rect,
                                    settings_rect: None,
                                };
                                if let Ok(sub_arr) =
                                    unsafe { child_el.FindAll(TreeScope_Descendants, &cond) }
                                    && let Ok(sub_len) = unsafe { sub_arr.Length() }
                                {
                                    for si in 0..sub_len {
                                        let Ok(sub_el) = (unsafe { sub_arr.GetElement(si) }) else {
                                            continue;
                                        };
                                        let sub_aid = el_auto_id(&sub_el);
                                        match sub_aid.as_str() {
                                            "SettingsButton" => {
                                                if let Some(r) = el_visible_rect(&sub_el) {
                                                    item.settings_rect = Some(r);
                                                    nc.excluded.push(r);
                                                }
                                            }
                                            "DismissButton"
                                            | "ExpandButton"
                                            | "SeeMoreLessButton" => {
                                                if let Some(r) = el_visible_rect(&sub_el) {
                                                    nc.excluded.push(r);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                group.items.push(item);
                            }
                        }
                    }
                    if !group.app_name.is_empty() {
                        nc.groups.push(group);
                    }
                }
            }
        }
    }

    let settled = nc.grid_rect.is_some_and(|g| {
        (g.right - g.left) >= 240 && g.left <= nc.rect.left + 40
    });
    if settled {
        if let Ok(mut guard) = snapshot_lock().lock() {
            guard.nc = nc;
        }
    }
    settled
}

fn refresh_explorer_bar_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return false;
    };
    let mut cab_raw = LAST_CABINET_HWND.load(Ordering::Acquire);
    if cab_raw == 0 || window_class_name(HWND(cab_raw as *mut _)) != "CabinetWClass" {
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_invalid() && window_class_name(fg) == "CabinetWClass" {
            cab_raw = fg.0 as isize;
            LAST_CABINET_HWND.store(cab_raw, Ordering::Release);
        } else {
            let cls = wide_null("CabinetWClass");
            if let Ok(found) = unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) }
                && !found.is_invalid()
            {
                cab_raw = found.0 as isize;
                LAST_CABINET_HWND.store(cab_raw, Ordering::Release);
            } else {
                return false;
            }
        }
    }
    let cab_hwnd = HWND(cab_raw as *mut _);
    if !unsafe { IsWindowVisible(cab_hwnd) }.as_bool() {
        return false;
    }
    let bridge_cls = wide_null("Microsoft.UI.Content.DesktopChildSiteBridge");
    let Ok(bridge_hwnd) = (unsafe {
        FindWindowExW(
            Some(cab_hwnd),
            None,
            PCWSTR(bridge_cls.as_ptr()),
            PCWSTR::null(),
        )
    }) else {
        return false;
    };
    if bridge_hwnd.is_invalid() {
        return false;
    }
    let mut bridge_rect = RECT::default();
    if unsafe { GetWindowRect(bridge_hwnd, &raw mut bridge_rect) }.is_err() {
        return false;
    }

    let Ok(root) = (unsafe { uia.ElementFromHandle(bridge_hwnd) }) else {
        return false;
    };
    let Ok(cond) = (unsafe { uia.CreateTrueCondition() }) else {
        return false;
    };
    let Ok(arr) = (unsafe { root.FindAll(TreeScope_Descendants, &cond) }) else {
        return false;
    };
    let Ok(len) = (unsafe { arr.Length() }) else {
        return false;
    };

    let mut tabs = Vec::new();
    let mut bc_rect: Option<RECT> = None;
    let mut edit_rects = Vec::new();

    for i in 0..len {
        let Ok(el) = (unsafe { arr.GetElement(i) }) else {
            continue;
        };
        let Ok(ctrl) = (unsafe { el.CurrentControlType() }) else {
            continue;
        };
        if ctrl == UIA_TabItemControlTypeId {
            if let Some(rect) = el_visible_rect(&el) {
                let is_selected = unsafe {
                    el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                }
                .and_then(|p| unsafe { p.CurrentIsSelected() })
                .is_ok_and(|b| b.as_bool());
                tabs.push(ExplorerTabInfo { rect, is_selected });
            }
        } else if ctrl == UIA_EditControlTypeId {
            if let Some(rect) = el_visible_rect(&el) {
                edit_rects.push(rect);
            }
        } else if bc_rect.is_none()
            && let Ok(auto_id) = unsafe { el.CurrentAutomationId() }
            && auto_id.display().to_string() == "PART_BreadcrumbBar"
        {
            bc_rect = el_visible_rect(&el);
        }
    }

    tabs.sort_by_key(|t| t.rect.left);
    let (address_bar_rect, address_editing) = if let Some(bc) = bc_rect {
        let addr = edit_rects.into_iter().find(|r| rects_overlap(*r, bc)).or(Some(bc));
        (addr, false)
    } else {
        (None, true)
    };

    let now = unsafe { GetTickCount64() };
    let ready = !tabs.is_empty() || address_bar_rect.is_some();
    if let Ok(mut guard) = snapshot_lock().lock() {
        guard.explorer_bar = ExplorerBarSnapshot {
            updated_ms: now,
            cabinet_hwnd: cab_raw,
            bridge_hwnd: bridge_hwnd.0 as isize,
            bridge_rect,
            tabs,
            address_bar_rect,
            address_editing,
        };
    }
    ready
}

fn has_taskbar_uia(tb: &TaskbarInfo) -> bool {
    tb.start_rect.is_some() || tb.clock_rect.is_some() || !tb.occupied.is_empty()
}

fn find_taskbar_hwnds() -> Vec<HWND> {
    // Use FindWindowExW rather than EnumWindows: when Start, Power flyout, Search, or Quick
    // Settings opens, Windows promotes Shell_TrayWnd into band 6 where EnumWindows skips it.
    let mut hwnds = Vec::new();
    for cls in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let cls_w = wide_null(cls);
        let mut cur = HWND::default();
        while let Ok(next) = unsafe {
            FindWindowExW(
                None,
                (!cur.is_invalid()).then_some(cur),
                PCWSTR(cls_w.as_ptr()),
                PCWSTR::null(),
            )
        } {
            if next.is_invalid() {
                break;
            }
            cur = next;
            if unsafe { IsWindowVisible(next) }.as_bool() {
                hwnds.push(next);
            }
        }
    }
    hwnds
}

/// Merges a fresh taskbar UIA scan with the previous snapshot so elevated-band UIA blackouts
/// (Start menu / Power flyout / Search) never wipe cached taskbar rects.
/// Returns `(merged, all_fresh, usable)`.
fn merge_taskbar_snapshots(
    previous: &[TaskbarInfo],
    scanned: Vec<TaskbarInfo>,
) -> (Vec<TaskbarInfo>, bool, bool) {
    if scanned.is_empty() {
        return (previous.to_vec(), false, false);
    }
    let mut all_fresh = true;
    let mut merged = Vec::with_capacity(scanned.len());
    for info in scanned {
        if has_taskbar_uia(&info) {
            merged.push(info);
        } else {
            all_fresh = false;
            if let Some(prev) = previous
                .iter()
                .find(|p| p.rect == info.rect && has_taskbar_uia(p))
            {
                merged.push(prev.clone());
            } else {
                merged.push(info);
            }
        }
    }
    let usable = merged.first().is_some_and(|tb| tb.start_rect.is_some())
        && merged[1..].iter().all(has_taskbar_uia);
    (merged, all_fresh && usable, usable)
}

fn refresh_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return false;
    };
    let hwnds = find_taskbar_hwnds();
    let Ok(cond) = (unsafe { uia.CreateTrueCondition() }) else {
        return false;
    };

    let mut scanned = Vec::with_capacity(hwnds.len());
    for hwnd in hwnds {
        let mut tb_rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut tb_rect) }.is_err() {
            continue;
        }
        let mut info = TaskbarInfo {
            rect: tb_rect,
            edge: monitor_edge_for_rect(tb_rect),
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
        scanned.push(info);
    }

    let now = unsafe { GetTickCount64() };
    let mut usable = false;
    let mut all_fresh = false;
    if let Ok(mut guard) = snapshot_lock().lock() {
        let (merged, fresh, ok) = merge_taskbar_snapshots(&guard.taskbars, scanned);
        guard.taskbars = merged;
        if ok {
            guard.updated_ms = now;
        }
        all_fresh = fresh;
        usable = ok;
    }
    TB_REFRESH_NEEDED.store(!all_fresh, Ordering::Release);
    usable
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

fn icon_item_state(id: u32, raw_label: &str, icon: Option<&str>, disabled: bool) -> MenuEntry {
    let (label, shortcut, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut,
        disabled,
        checked: false,
        radio: false,
        icon: icon.map(|name| MenuIcon::Named(name.into())),
        mnemonic,
    }
}

fn icon_item(id: u32, raw_label: &str, icon: &str) -> MenuEntry {
    icon_item_state(id, raw_label, Some(icon), false)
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
        preserve_focus: false,
        owner_hwnd: 0,
    }
}

pub fn build_menu_request(
    kind: TaskbarMenuKind,
    x: i32,
    y: i32,
    tpm_align: u32,
    notification: Option<&NotificationTarget>,
    explorer_bar: Option<&ExplorerBarTarget>,
) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    let app = notification.map(|n| n.app_name.as_str()).unwrap_or("");
    let eb = explorer_bar;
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
                icon_item(CMD_NET_DIAGNOSE, s.net_diagnose, "wrench"),
                MenuEntry::Separator,
                icon_item(CMD_NET_SPEED_TEST, s.net_speed_test, "gauge"),
                MenuEntry::Separator,
                icon_item(CMD_NET_SETTINGS, s.net_settings, "settings"),
            ],
        ),
        TaskbarMenuKind::Sound => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                plain_item(CMD_SOUND_TROUBLESHOOT, s.sound_troubleshoot),
                MenuEntry::Separator,
                icon_item(CMD_SOUND_MIXER, s.sound_mixer, "settings"),
                icon_item(CMD_SOUND_SETTINGS, s.sound_settings, "settings"),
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
        TaskbarMenuKind::NotificationItem => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(
                    CMD_NOTIF_TURN_OFF,
                    &s.notif_turn_off_for.replace("{app}", app),
                    "ban",
                ),
                icon_item(CMD_NOTIF_SETTINGS, s.notif_go_to_settings, "settings"),
            ],
        ),
        TaskbarMenuKind::NotificationGroup => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(
                    CMD_NOTIF_TURN_OFF,
                    &s.notif_turn_off_for.replace("{app}", app),
                    "ban",
                ),
                icon_item(CMD_NOTIF_SETTINGS, s.notif_go_to_settings, "settings"),
                icon_item(
                    CMD_NOTIF_HIGH_PRIORITY,
                    &s.notif_make_high_priority.replace("{app}", app),
                    "important",
                ),
            ],
        ),
        TaskbarMenuKind::NotificationCenter => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![icon_item(
                CMD_NOTIF_SETTINGS,
                s.notif_go_to_settings,
                "settings",
            )],
        ),
        TaskbarMenuKind::ExplorerTab => {
            let (tab_index, tab_count) = eb.map_or((0, 1), |t| (t.tab_index, t.tab_count));
            simple_menu_request(
                x,
                y,
                tpm_align,
                vec![
                    icon_item_state(
                        CMD_TAB_CLOSE,
                        &format!("{}\tCtrl+W", s.tab_close),
                        Some("x"),
                        false,
                    ),
                    icon_item_state(CMD_TAB_CLOSE_OTHERS, s.tab_close_others, None, tab_count <= 1),
                    icon_item_state(
                        CMD_TAB_CLOSE_RIGHT,
                        s.tab_close_right,
                        None,
                        tab_index + 1 >= tab_count,
                    ),
                    icon_item_state(CMD_TAB_DUPLICATE, s.tab_duplicate, Some("copy"), false),
                ],
            )
        }
        TaskbarMenuKind::ExplorerAddressBar => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                plain_item(CMD_ADDR_COPY, s.addr_copy),
                plain_item(CMD_ADDR_COPY_TEXT, s.addr_copy_text),
                plain_item(CMD_ADDR_EDIT, s.addr_edit),
                plain_item(CMD_ADDR_DELETE_HISTORY, s.addr_delete_history),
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
        preserve_focus: false,
        owner_hwnd: 0,
    }
}

fn is_shift_held() -> bool {
    unsafe { (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn build_taskbar_request(x: i32, y: i32, tpm_align: u32) -> MenuRequest {
    build_taskbar_request_with(
        x,
        y,
        tpm_align,
        is_shift_held(),
        EXTRA_TASKBAR_POWER.load(Ordering::Acquire),
    )
}

fn build_taskbar_request_with(
    x: i32,
    y: i32,
    tpm_align: u32,
    shift_held: bool,
    flags: u8,
) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    let mut items = vec![
        icon_item(CMD_TASKBAR_TASKMGR, s.winx_task_manager, "monitor"),
        icon_item(CMD_TASKBAR_SETTINGS, s.taskbar_settings, "settings"),
    ];
    if let Some(go_to) = crate::shell_menu::build_go_to_submenu(true) {
        items.push(MenuEntry::Separator);
        items.push(go_to);
    }
    if (flags & TB_POWER_ENABLED) != 0 {
        if (flags & TB_POWER_WINDOWS) != 0 {
            let win_items = vec![
                icon_item(CMD_TB_WIN_CASCADE, s.menu_tb_cascade, "layout-grid"),
                icon_item(CMD_TB_WIN_TILE_H, s.menu_tb_tile_h, "rows-3"),
                icon_item(CMD_TB_WIN_TILE_V, s.menu_tb_tile_v, "layout-dashboard"),
                MenuEntry::Separator,
                icon_item(CMD_TB_WIN_MINIMIZE_ALL, s.menu_tb_minimize_all, "minimize-2"),
                icon_item(CMD_TB_WIN_UNDO_MINIMIZE, s.menu_tb_undo_minimize, "undo-2"),
                icon_item(CMD_TB_WIN_SHOW_DESKTOP, s.show_desktop, "monitor"),
            ];
            items.push(MenuEntry::Separator);
            if (flags & TB_POWER_WIN_SUBMENU) != 0 {
                items.push(MenuEntry::Submenu {
                    label: s.menu_tb_windows.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("app-window".into())),
                    mnemonic: None,
                    children: win_items,
                });
            } else {
                items.extend(win_items);
            }
        }
        if (flags & TB_POWER_GROUP) != 0 {
            items.push(MenuEntry::Separator);
            items.push(MenuEntry::Submenu {
                label: s.menu_tb_power.into(),
                disabled: false,
                icon: Some(MenuIcon::Named("sliders-horizontal".into())),
                mnemonic: None,
                children: vec![
                    icon_item(CMD_TB_POWER_LOCK, s.menu_tb_lock, "ban"),
                    icon_item(CMD_TB_POWER_SLEEP, s.winx_sleep, "clock"),
                    MenuEntry::Separator,
                    icon_item(CMD_TB_POWER_END_UNRESPONSIVE, s.menu_tb_end_unresponsive, "x"),
                ],
            });
        }
        let show_restart = (flags & TB_POWER_RESTART_EXP) != 0
            && (shift_held || (flags & TB_POWER_RESTART_ALWAYS) != 0);
        if show_restart {
            items.push(MenuEntry::Separator);
            items.push(icon_item(
                CMD_TB_RESTART_EXPLORER,
                s.menu_tb_restart_explorer,
                "refresh-cw",
            ));
        }
    }
    simple_menu_request(x, y, tpm_align, items)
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

fn invoke_element(el: &IUIAutomationElement) -> bool {
    let Ok(pat) = (unsafe { el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }) else {
        return false;
    };
    unsafe { pat.Invoke() }.is_ok()
}

fn find_popup_host_for_nc(nc_pid: u32) -> Vec<HWND> {
    let mut list = Vec::new();
    let mut ctx = (nc_pid, &mut list);
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(hwnd) }.as_bool() {
            let (target_pid, out) = unsafe { &mut *(lparam.0 as *mut (u32, &mut Vec<HWND>)) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
            if pid == *target_pid && window_class_name(hwnd) == "Xaml_WindowedPopupClass" {
                out.push(hwnd);
            }
        }
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&raw mut ctx) as isize)) };
    list
}

fn invoke_notification_flyout_item(target: &NotificationTarget, menu_item_auto_id: &str) {
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return;
    };
    let nc_hwnd = if target.nc_hwnd != 0 {
        HWND(target.nc_hwnd as *mut _)
    } else {
        let Some(h) = find_notification_center_hwnd() else {
            return;
        };
        h
    };
    if !is_notification_center_hwnd(nc_hwnd) {
        return;
    }
    let mut nc_pid = 0u32;
    unsafe { GetWindowThreadProcessId(nc_hwnd, Some(&raw mut nc_pid)) };

    let Ok(root) = (unsafe { uia.ElementFromHandle(nc_hwnd) }) else {
        return;
    };
    let Some(grid) = find_by_auto_id(&uia, &root, "NotificationCenterGrid") else {
        return;
    };
    let Ok(cond) = (unsafe {
        uia.CreatePropertyCondition(
            UIA_AutomationIdPropertyId,
            &VARIANT::from(BSTR::from("SettingsButton")),
        )
    }) else {
        return;
    };
    let Ok(btns) = (unsafe { grid.FindAll(TreeScope_Descendants, &cond) }) else {
        return;
    };
    let Ok(len) = (unsafe { btns.Length() }) else {
        return;
    };

    let mut chosen: Option<IUIAutomationElement> = None;
    for i in 0..len {
        let Ok(btn) = (unsafe { btns.GetElement(i) }) else {
            continue;
        };
        let Some(r) = el_visible_rect(&btn) else {
            continue;
        };
        if let Some(expected) = target.settings_rect
            && rect_tuple(r) == expected
        {
            chosen = Some(btn);
            break;
        }
        let name = el_name(&btn);
        if target.is_group_header
            && name.contains(&target.app_name)
        {
            chosen = Some(btn);
        }
    }
    let Some(btn) = chosen else {
        return;
    };
    if !invoke_element(&btn) {
        return;
    }
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        for popup_hwnd in find_popup_host_for_nc(nc_pid) {
            if let Ok(popup_el) = unsafe { uia.ElementFromHandle(popup_hwnd) }
                && let Some(item_el) = find_by_auto_id(&uia, &popup_el, menu_item_auto_id)
            {
                let _ = invoke_element(&item_el);
                return;
            }
        }
    }
}

fn send_key_combo(cabinet_hwnd: isize, modifier: VIRTUAL_KEY, key: VIRTUAL_KEY) {
    let hwnd = HWND(cabinet_hwnd as *mut _);
    if !hwnd.is_invalid() && unsafe { GetForegroundWindow() } != hwnd {
        let _ = unsafe { SetForegroundWindow(hwnd) };
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let make = |vk, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make(modifier, Default::default()),
        make(key, Default::default()),
        make(key, KEYEVENTF_KEYUP),
        make(modifier, KEYEVENTF_KEYUP),
    ];
    let _ = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

fn collect_explorer_tabs(
    uia: &IUIAutomation,
    cab_hwnd: HWND,
) -> Vec<(i32, IUIAutomationElement)> {
    let bridge_cls = wide_null("Microsoft.UI.Content.DesktopChildSiteBridge");
    let Ok(bridge_hwnd) = (unsafe {
        FindWindowExW(
            Some(cab_hwnd),
            None,
            PCWSTR(bridge_cls.as_ptr()),
            PCWSTR::null(),
        )
    }) else {
        return Vec::new();
    };
    if bridge_hwnd.is_invalid() {
        return Vec::new();
    }
    let Ok(bridge) = (unsafe { uia.ElementFromHandle(bridge_hwnd) }) else {
        return Vec::new();
    };
    let Ok(tab_cond) = (unsafe {
        uia.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_TabItemControlTypeId.0),
        )
    }) else {
        return Vec::new();
    };
    let Ok(arr) = (unsafe { bridge.FindAll(TreeScope_Descendants, &tab_cond) }) else {
        return Vec::new();
    };
    let Ok(len) = (unsafe { arr.Length() }) else {
        return Vec::new();
    };
    let mut tabs = Vec::with_capacity(len as usize);
    for i in 0..len {
        let Ok(el) = (unsafe { arr.GetElement(i) }) else {
            continue;
        };
        if let Some(rect) = el_visible_rect(&el) {
            tabs.push((rect.left, el));
        }
    }
    tabs.sort_by_key(|(left, _)| *left);
    tabs
}

fn wake_explorer_bar_refresh() {
    EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
}

enum TabCloseMode {
    One,
    Others,
    ToRight,
}

fn close_explorer_tabs(target: &ExplorerBarTarget, mode: TabCloseMode) {
    let cab_hwnd = HWND(target.cabinet_hwnd as *mut _);
    if cab_hwnd.is_invalid() || !unsafe { IsWindowVisible(cab_hwnd) }.as_bool() {
        return;
    }
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return;
    };
    let tabs = collect_explorer_tabs(&uia, cab_hwnd);
    if tabs.is_empty() {
        return;
    }
    // Iterate right-to-left so closing a tab never shifts earlier indices.
    for (idx, (_, tab)) in tabs.into_iter().enumerate().rev() {
        let should_close = match mode {
            TabCloseMode::One => idx == target.tab_index,
            TabCloseMode::Others => idx != target.tab_index,
            TabCloseMode::ToRight => idx > target.tab_index,
        };
        if should_close && let Some(btn) = find_by_auto_id(&uia, &tab, "CloseButton") {
            let _ = invoke_element(&btn);
        }
    }
    wake_explorer_bar_refresh();
}

struct ShellTabEntry {
    view_hwnd: isize,
    tab_hwnd: isize,
    browser: IWebBrowser2,
    display_name: String,
    fs_path: Option<String>,
    parsing_name: Option<String>,
}

fn find_tab_ancestor(mut hwnd: HWND) -> isize {
    for _ in 0..8 {
        if hwnd.is_invalid() {
            return 0;
        }
        if window_class_name(hwnd) == "ShellTabWindowClass" {
            return hwnd.0 as isize;
        }
        hwnd = unsafe { GetParent(hwnd) }.unwrap_or_default();
    }
    0
}

fn active_tab_shell_hwnd(cab_hwnd: HWND) -> isize {
    let cls = wide_null("ShellTabWindowClass");
    unsafe { FindWindowExW(Some(cab_hwnd), None, PCWSTR(cls.as_ptr()), PCWSTR::null()) }
        .ok()
        .map_or(0, |h| h.0 as isize)
}

fn shell_item_display_name(item: &IShellItem, form: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    let pwstr = unsafe { item.GetDisplayName(form) }.ok()?;
    let s = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    s.filter(|s| !s.is_empty())
}

fn collect_cabinet_shell_tabs(sw: &IShellWindows, cab_hwnd: HWND) -> Vec<ShellTabEntry> {
    let mut tabs = Vec::new();
    let Ok(count) = (unsafe { sw.Count() }) else {
        return tabs;
    };
    for i in 0..count {
        let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
            continue;
        };
        let Ok(browser) = disp.cast::<IWebBrowser2>() else {
            continue;
        };
        let Ok(sp) = disp.cast::<IServiceProvider>() else {
            continue;
        };
        let Ok(sb) = (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) }) else {
            continue;
        };
        let Ok(shell_view) = (unsafe { sb.QueryActiveShellView() }) else {
            continue;
        };
        let Ok(view_hwnd) = (unsafe { shell_view.GetWindow() }) else {
            continue;
        };
        if unsafe { GetAncestor(view_hwnd, GA_ROOT) } != cab_hwnd {
            continue;
        }
        let tab_hwnd = find_tab_ancestor(view_hwnd);
        let (mut display_name, mut fs_path, mut parsing_name) = (String::new(), None, None);
        if let Ok(fv) = shell_view.cast::<IFolderView2>()
            && let Ok(pf) = unsafe { fv.GetFolder::<IPersistFolder2>() }
            && let Ok(pidl) = unsafe { pf.GetCurFolder() }
            && !pidl.is_null()
        {
            let item: Result<IShellItem, _> = unsafe { SHCreateItemFromIDList(pidl) };
            unsafe { CoTaskMemFree(Some(pidl.cast())) };
            if let Ok(item) = item {
                fs_path = shell_item_display_name(&item, SIGDN_FILESYSPATH);
                parsing_name = shell_item_display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING);
                display_name = shell_item_display_name(&item, SIGDN_NORMALDISPLAY).unwrap_or_default();
            }
        }
        tabs.push(ShellTabEntry {
            view_hwnd: view_hwnd.0 as isize,
            tab_hwnd,
            browser,
            display_name,
            fs_path,
            parsing_name,
        });
    }
    tabs
}

fn find_matching_shell_tab<'a>(
    shell_tabs: &'a [ShellTabEntry],
    active_tab_hwnd: isize,
    tab_selected: bool,
    tab_name: &str,
) -> Option<&'a ShellTabEntry> {
    if tab_selected
        && active_tab_hwnd != 0
        && let Some(t) = shell_tabs.iter().find(|t| t.tab_hwnd == active_tab_hwnd)
    {
        return Some(t);
    }
    if !tab_name.is_empty()
        && let Some(t) = shell_tabs.iter().find(|t| t.display_name == tab_name)
    {
        return Some(t);
    }
    shell_tabs.iter().find(|t| t.tab_hwnd == active_tab_hwnd).or_else(|| shell_tabs.first())
}

fn navigation_target_for_tab(entry: &ShellTabEntry) -> Option<String> {
    if let Some(fs) = &entry.fs_path {
        return Some(fs.clone());
    }
    let parsing = entry.parsing_name.as_deref()?;
    if parsing.starts_with("::{") {
        Some(format!("shell:{parsing}"))
    } else {
        Some(parsing.to_string())
    }
}

/// Duplicates the target Explorer tab via `AddButton` + `IWebBrowser2::Navigate2` (no popup menu,
/// no `Shift+F10`, no cursor movement, no flash above the tab bar).
fn duplicate_explorer_tab(target: &ExplorerBarTarget) {
    let cab_hwnd = HWND(target.cabinet_hwnd as *mut _);
    if cab_hwnd.is_invalid() || !unsafe { IsWindowVisible(cab_hwnd) }.as_bool() {
        return;
    }
    let Ok(sw): Result<IShellWindows, _> =
        (unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) })
    else {
        return;
    };
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return;
    };
    let bridge_cls = wide_null("Microsoft.UI.Content.DesktopChildSiteBridge");
    let Ok(bridge_hwnd) = (unsafe {
        FindWindowExW(
            Some(cab_hwnd),
            None,
            PCWSTR(bridge_cls.as_ptr()),
            PCWSTR::null(),
        )
    }) else {
        return;
    };
    if bridge_hwnd.is_invalid() {
        return;
    }
    let Ok(bridge) = (unsafe { uia.ElementFromHandle(bridge_hwnd) }) else {
        return;
    };
    let Some(add_btn) = find_by_auto_id(&uia, &bridge, "AddButton") else {
        return;
    };

    let tab_name = collect_explorer_tabs(&uia, cab_hwnd)
        .get(target.tab_index)
        .map(|(_, el)| el_name(el))
        .unwrap_or_default();
    let before = collect_cabinet_shell_tabs(&sw, cab_hwnd);
    let active_hwnd = active_tab_shell_hwnd(cab_hwnd);
    let Some(src) = find_matching_shell_tab(&before, active_hwnd, target.tab_selected, &tab_name)
    else {
        return;
    };
    let Some(nav_target) = navigation_target_for_tab(src) else {
        return;
    };
    let existing_views: Vec<isize> = before.iter().map(|t| t.view_hwnd).collect();

    if !invoke_element(&add_btn) {
        return;
    }
    let dest = VARIANT::from(BSTR::from(nav_target));
    let empty = VARIANT::default();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(15));
        let now = collect_cabinet_shell_tabs(&sw, cab_hwnd);
        if let Some(new_tab) = now.into_iter().find(|t| !existing_views.contains(&t.view_hwnd)) {
            let _ = unsafe {
                new_tab.browser.Navigate2(
                    &raw const dest,
                    Some(&raw const empty),
                    Some(&raw const empty),
                    Some(&raw const empty),
                    Some(&raw const empty),
                )
            };
            break;
        }
    }
    wake_explorer_bar_refresh();
}

/// Reads the active tab's folder path (and whether it is a real filesystem path) from `IShellWindows`.
fn active_explorer_tab_address(cabinet_hwnd: isize) -> Option<(String, bool)> {
    let cab_hwnd = HWND(cabinet_hwnd as *mut _);
    if cab_hwnd.is_invalid() {
        return None;
    }
    let sw: IShellWindows = unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) }.ok()?;
    let tabs = collect_cabinet_shell_tabs(&sw, cab_hwnd);
    let active_hwnd = active_tab_shell_hwnd(cab_hwnd);
    let entry = find_matching_shell_tab(&tabs, active_hwnd, true, "")?;
    if let Some(fs) = &entry.fs_path {
        Some((fs.clone(), true))
    } else if !entry.display_name.is_empty() {
        Some((entry.display_name.clone(), false))
    } else {
        None
    }
}

fn set_clipboard_address(path: &str, as_file_drop: bool) {
    if !as_file_drop {
        crate::shell_menu::set_clipboard_text(path);
        return;
    }
    let wide = wide_null(path);
    let text_bytes = wide.len() * size_of::<u16>();
    let mut drop_wide = wide.clone();
    drop_wide.push(0); // double-null terminator for DROPFILES
    let drop_bytes = size_of::<DROPFILES>() + drop_wide.len() * size_of::<u16>();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(hdrop) = GlobalAlloc(GMEM_MOVEABLE, drop_bytes) {
            let ptr = GlobalLock(hdrop);
            if !ptr.is_null() {
                let header = DROPFILES {
                    pFiles: size_of::<DROPFILES>() as u32,
                    fWide: BOOL(1),
                    ..Default::default()
                };
                std::ptr::write_unaligned(ptr.cast::<DROPFILES>(), header);
                std::ptr::copy_nonoverlapping(
                    drop_wide.as_ptr(),
                    ptr.cast::<u8>().add(size_of::<DROPFILES>()).cast::<u16>(),
                    drop_wide.len(),
                );
                let _ = GlobalUnlock(hdrop);
                let _ = SetClipboardData(u32::from(CF_HDROP.0), Some(HANDLE(hdrop.0)));
            }
        }
        if let Ok(htext) = GlobalAlloc(GMEM_MOVEABLE, text_bytes) {
            let ptr = GlobalLock(htext);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
                let _ = GlobalUnlock(htext);
                let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(htext.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

fn delete_explorer_typed_paths() {
    let subkey = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths");
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr())) };
}

pub fn execute_menu_command(
    kind: TaskbarMenuKind,
    id: u32,
    notification: Option<&NotificationTarget>,
    explorer_bar: Option<&ExplorerBarTarget>,
) {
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
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_CASCADE) => {
            arrange_windows(WindowArrange::Cascade);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_TILE_H) => {
            arrange_windows(WindowArrange::TileHorizontal);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_TILE_V) => {
            arrange_windows(WindowArrange::TileVertical);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_MINIMIZE_ALL) => {
            shell_dispatch_action(ShellDispatchAction::MinimizeAll);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_UNDO_MINIMIZE) => {
            shell_dispatch_action(ShellDispatchAction::UndoMinimizeAll);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_SHOW_DESKTOP) => {
            shell_dispatch_action(ShellDispatchAction::ToggleDesktop);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_RESTART_EXPLORER) => {
            std::thread::spawn(|| {
                if crate::registry::restart_explorer().is_ok() {
                    crate::explorer_attach::poke();
                    refresh();
                }
            });
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_POWER_LOCK) => {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn LockWorkStation() -> i32;
            }
            unsafe {
                let _ = LockWorkStation();
            }
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_POWER_SLEEP) => {
            let _ = unsafe { SetSuspendState(0, 0, 0) };
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_POWER_END_UNRESPONSIVE) => {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/FI", "STATUS eq NOT RESPONDING"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        (TaskbarMenuKind::Taskbar, id) if crate::shell_menu::is_go_to_cmd(id) => {
            crate::shell_menu::execute_go_to_command(id, None);
        }
        (TaskbarMenuKind::Clock, CMD_CLOCK_DATE_TIME) => {
            shell_exec("open", "ms-settings:dateandtime", None);
        }
        (
            TaskbarMenuKind::Clock,
            CMD_CLOCK_NOTIFICATIONS,
        )
        | (
            TaskbarMenuKind::NotificationItem
            | TaskbarMenuKind::NotificationGroup
            | TaskbarMenuKind::NotificationCenter,
            CMD_NOTIF_SETTINGS,
        ) => {
            shell_exec("open", "ms-settings:notifications", None);
        }
        (
            TaskbarMenuKind::NotificationItem | TaskbarMenuKind::NotificationGroup,
            CMD_NOTIF_TURN_OFF,
        ) => {
            if let Some(target) = notification {
                invoke_notification_flyout_item(target, "TurnOffNotificationsMenuItem");
            }
        }
        (TaskbarMenuKind::NotificationGroup, CMD_NOTIF_HIGH_PRIORITY) => {
            if let Some(target) = notification {
                invoke_notification_flyout_item(target, "ChangePriorityMenuItem");
            }
        }
        (TaskbarMenuKind::Network, CMD_NET_DIAGNOSE) => {
            shell_exec(
                "open",
                "ms-contact-support://?ActivationType=NetworkDiagnostics&invoker=SystemTrayIcon",
                None,
            );
        }
        (TaskbarMenuKind::Network, CMD_NET_SPEED_TEST) => {
            shell_exec("open", "https://go.microsoft.com/fwlink/?linkid=2324916", None);
        }
        (TaskbarMenuKind::Network, CMD_NET_SETTINGS) => {
            shell_exec("open", "ms-settings:network", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_TROUBLESHOOT) => {
            shell_exec("open", "ms-contact-support://windows-speaker-icon", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_MIXER) => {
            shell_exec("open", "ms-settings:apps-volume", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_SETTINGS) => {
            shell_exec("open", "ms-settings:sound", None);
        }
        (TaskbarMenuKind::ShowDesktop, CMD_SHOW_DESKTOP) => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
        ),
        (TaskbarMenuKind::ExplorerTab, cmd) => {
            if let Some(target) = explorer_bar {
                match cmd {
                    CMD_TAB_CLOSE => close_explorer_tabs(target, TabCloseMode::One),
                    CMD_TAB_CLOSE_OTHERS => close_explorer_tabs(target, TabCloseMode::Others),
                    CMD_TAB_CLOSE_RIGHT => close_explorer_tabs(target, TabCloseMode::ToRight),
                    CMD_TAB_DUPLICATE => duplicate_explorer_tab(target),
                    _ => {}
                }
            }
        }
        (TaskbarMenuKind::ExplorerAddressBar, cmd) => {
            if let Some(target) = explorer_bar {
                match cmd {
                    CMD_ADDR_COPY => {
                        if let Some((path, is_fs)) = active_explorer_tab_address(target.cabinet_hwnd)
                        {
                            set_clipboard_address(&path, is_fs);
                        }
                    }
                    CMD_ADDR_COPY_TEXT => {
                        if let Some((path, _)) = active_explorer_tab_address(target.cabinet_hwnd) {
                            set_clipboard_address(&path, false);
                        }
                    }
                    CMD_ADDR_EDIT => {
                        send_key_combo(target.cabinet_hwnd, VK_MENU, VIRTUAL_KEY(b'D' as u16));
                    }
                    CMD_ADDR_DELETE_HISTORY => delete_explorer_typed_paths(),
                    _ => {}
                }
            }
        }
        _ => {}
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

enum WindowArrange {
    Cascade,
    TileHorizontal,
    TileVertical,
}

fn arrange_windows(mode: WindowArrange) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CascadeWindows(
            hwnd_parent: HWND,
            w_how: u32,
            lp_rect: *const RECT,
            c_kids: u32,
            lp_kids: *const HWND,
        ) -> u16;
        fn TileWindows(
            hwnd_parent: HWND,
            w_how: u32,
            lp_rect: *const RECT,
            c_kids: u32,
            lp_kids: *const HWND,
        ) -> u16;
    }
    const MDITILE_VERTICAL: u32 = 0x0000;
    const MDITILE_HORIZONTAL: u32 = 0x0001;
    const MDITILE_ZORDER: u32 = 0x0004;
    unsafe {
        match mode {
            WindowArrange::Cascade => {
                CascadeWindows(HWND::default(), MDITILE_ZORDER, std::ptr::null(), 0, std::ptr::null());
            }
            WindowArrange::TileHorizontal => {
                TileWindows(HWND::default(), MDITILE_HORIZONTAL, std::ptr::null(), 0, std::ptr::null());
            }
            WindowArrange::TileVertical => {
                TileWindows(HWND::default(), MDITILE_VERTICAL, std::ptr::null(), 0, std::ptr::null());
            }
        }
    }
}

enum ShellDispatchAction {
    MinimizeAll,
    UndoMinimizeAll,
    ToggleDesktop,
}

fn shell_dispatch_action(action: ShellDispatchAction) {
    let Ok(dispatch) = (unsafe {
        CoCreateInstance::<_, IShellDispatch4>(&ShellClsid, None, CLSCTX_INPROC_SERVER)
    }) else {
        if matches!(action, ShellDispatchAction::ToggleDesktop) {
            shell_exec(
                "open",
                "explorer.exe",
                Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
            );
        }
        return;
    };
    unsafe {
        let _ = match action {
            ShellDispatchAction::MinimizeAll => dispatch.MinimizeAll(),
            ShellDispatchAction::UndoMinimizeAll => dispatch.UndoMinimizeALL(),
            ShellDispatchAction::ToggleDesktop => dispatch.ToggleDesktop(),
        };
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

        let tb = build_taskbar_request_with(500, 1386, TPM_ALIGN_BOTTOM, false, 0);
        assert!(!tb.is_shell_menu);
        assert_eq!(tb.tpm_align, TPM_ALIGN_BOTTOM);
        assert_eq!(tb.items.len(), 2);

        for kind in [TaskbarMenuKind::Clock, TaskbarMenuKind::ShowDesktop] {
            let req = build_menu_request(kind, 3300, 1386, TPM_ALIGN_BOTTOM, None, None);
            assert!(!req.is_shell_menu);
            assert_eq!(req.tpm_align, TPM_ALIGN_BOTTOM);
            assert_eq!(req.items.len(), 2);
        }

        let net = build_menu_request(TaskbarMenuKind::Network, 3300, 1386, TPM_ALIGN_BOTTOM, None, None);
        assert!(!net.is_shell_menu);
        assert_eq!(net.tpm_align, TPM_ALIGN_BOTTOM);
        assert_eq!(net.items.len(), 5);
        assert!(matches!(&net.items[0], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Diagnose network problems" && ic == "wrench"));
        assert!(matches!(&net.items[1], MenuEntry::Separator));
        assert!(matches!(&net.items[2], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Perform speed test" && ic == "gauge"));
        assert!(matches!(&net.items[3], MenuEntry::Separator));
        assert!(matches!(&net.items[4], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Network and Internet settings" && ic == "settings"));

        let snd = build_menu_request(TaskbarMenuKind::Sound, 3300, 1386, TPM_ALIGN_BOTTOM, None, None);
        assert!(!snd.is_shell_menu);
        assert_eq!(snd.tpm_align, TPM_ALIGN_BOTTOM);
        assert_eq!(snd.items.len(), 4);
        assert!(matches!(&snd.items[0], MenuEntry::Item { label, icon: None, .. } if label == "Troubleshoot sound problems"));
        assert!(matches!(&snd.items[1], MenuEntry::Separator));
        assert!(matches!(&snd.items[2], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Open volume mixer" && ic == "settings"));
        assert!(matches!(&snd.items[3], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Sound settings" && ic == "settings"));
    }

    #[test]
    fn explorer_bar_menus_build_expected_items_and_hit_test() {
        let eb = ExplorerBarSnapshot {
            updated_ms: 100,
            cabinet_hwnd: 99,
            bridge_hwnd: 100,
            bridge_rect: RECT {
                left: 100,
                top: 200,
                right: 1200,
                bottom: 334,
            },
            tabs: vec![
                ExplorerTabInfo {
                    rect: RECT {
                        left: 110,
                        top: 206,
                        right: 350,
                        bottom: 238,
                    },
                    is_selected: true,
                },
                ExplorerTabInfo {
                    rect: RECT {
                        left: 354,
                        top: 206,
                        right: 594,
                        bottom: 238,
                    },
                    is_selected: false,
                },
            ],
            address_bar_rect: Some(RECT {
                left: 300,
                top: 246,
                right: 900,
                bottom: 278,
            }),
            address_editing: false,
        };

        // First tab -> Close other tabs enabled, Close tabs to the right enabled.
        let (k1, t1) = hit_test_explorer_bar(&eb, POINT { x: 200, y: 220 }).unwrap();
        assert_eq!(k1, TaskbarMenuKind::ExplorerTab);
        assert_eq!(t1.tab_index, 0);
        assert!(t1.tab_selected);
        let r1 = build_menu_request(k1, 200, 220, 0, None, Some(&t1));
        assert!(!r1.is_shell_menu);
        assert_eq!(r1.items.len(), 4);
        assert!(matches!(&r1.items[0], MenuEntry::Item { shortcut: Some(sc), disabled: false, .. } if sc == "Ctrl+W"));
        assert!(matches!(&r1.items[1], MenuEntry::Item { disabled: false, .. }));
        assert!(matches!(&r1.items[2], MenuEntry::Item { disabled: false, .. }));

        // Last tab -> Close tabs to the right disabled.
        let (k2, t2) = hit_test_explorer_bar(&eb, POINT { x: 400, y: 220 }).unwrap();
        let r2 = build_menu_request(k2, 400, 220, 0, None, Some(&t2));
        assert!(!t2.tab_selected);
        assert!(matches!(&r2.items[1], MenuEntry::Item { disabled: false, .. }));
        assert!(matches!(&r2.items[2], MenuEntry::Item { disabled: true, .. }));

        // Address bar -> 4 plain iconless items.
        let (ka, ta) = hit_test_explorer_bar(&eb, POINT { x: 500, y: 260 }).unwrap();
        assert_eq!(ka, TaskbarMenuKind::ExplorerAddressBar);
        let ra = build_menu_request(ka, 500, 260, 0, None, Some(&ta));
        assert_eq!(ra.items.len(), 4);
        assert!(ra.items.iter().all(|e| matches!(e, MenuEntry::Item { icon: None, .. })));

        // Address bar in edit mode -> pass through to Windows.
        let editing = ExplorerBarSnapshot {
            address_editing: true,
            ..eb
        };
        assert!(hit_test_explorer_bar(&editing, POINT { x: 500, y: 260 }).is_none());
    }

    #[test]
    fn notification_menus_build_expected_items_and_hit_test() {
        let nc = NotificationSnapshot {
            updated_ms: 100,
            hwnd: 42,
            rect: RECT {
                left: 3080,
                top: 0,
                right: 3440,
                bottom: 1392,
            },
            grid_rect: Some(RECT {
                left: 3092,
                top: 8,
                right: 3428,
                bottom: 913,
            }),
            calendar_rect: Some(RECT {
                left: 3092,
                top: 925,
                right: 3428,
                bottom: 1380,
            }),
            excluded: vec![RECT {
                left: 3349,
                top: 21,
                right: 3411,
                bottom: 45,
            }],
            groups: vec![NotificationGroupInfo {
                rect: RECT {
                    left: 3093,
                    top: 241,
                    right: 3427,
                    bottom: 390,
                },
                app_name: "Security and Maintenance".into(),
                header_settings_rect: Some(RECT {
                    left: 3331,
                    top: 241,
                    right: 3379,
                    bottom: 281,
                }),
                items: vec![NotificationItemInfo {
                    rect: RECT {
                        left: 3093,
                        top: 282,
                        right: 3427,
                        bottom: 390,
                    },
                    settings_rect: Some(RECT {
                        left: 3331,
                        top: 284,
                        right: 3379,
                        bottom: 316,
                    }),
                }],
            }],
        };

        // Card hit -> 2 items
        let (kind, target) = hit_test_notification(&nc, POINT { x: 3200, y: 330 }).unwrap();
        assert_eq!(kind, TaskbarMenuKind::NotificationItem);
        assert_eq!(target.as_ref().unwrap().app_name, "Security and Maintenance");
        let req = build_menu_request(kind, 3200, 330, TPM_ALIGN_RIGHT, target.as_ref(), None);
        assert_eq!(req.items.len(), 2);
        assert_eq!(req.tpm_align, TPM_ALIGN_RIGHT);
        assert!(matches!(
            &req.items[0],
            MenuEntry::Item { label, .. } if label == "Turn off all notifications for Security and Maintenance"
        ));

        // Group header hit -> 3 items
        let (gkind, gtarget) = hit_test_notification(&nc, POINT { x: 3200, y: 260 }).unwrap();
        assert_eq!(gkind, TaskbarMenuKind::NotificationGroup);
        let greq = build_menu_request(gkind, 3200, 260, TPM_ALIGN_RIGHT, gtarget.as_ref(), None);
        assert_eq!(greq.items.len(), 3);
        assert!(matches!(
            &greq.items[2],
            MenuEntry::Item { label, .. } if label == "Make Security and Maintenance high priority"
        ));

        // Empty NotificationCenterGrid hit -> 1 item
        let (ekind, etarget) = hit_test_notification(&nc, POINT { x: 3200, y: 700 }).unwrap();
        assert_eq!(ekind, TaskbarMenuKind::NotificationCenter);
        assert!(etarget.is_none());
        let ereq = build_menu_request(ekind, 3200, 700, TPM_ALIGN_RIGHT, None, None);
        assert_eq!(ereq.items.len(), 1);

        // Excluded button & calendar -> None
        assert!(hit_test_notification(&nc, POINT { x: 3360, y: 30 }).is_none());
        assert!(hit_test_notification(&nc, POINT { x: 3200, y: 1100 }).is_none());
    }

    #[test]
    fn taskbar_edge_and_anchor_handle_all_four_edges_and_offsets() {
        let mon = RECT {
            left: 0,
            top: 0,
            right: 3440,
            bottom: 1440,
        };
        let bottom = RECT {
            left: 0,
            top: 1392,
            right: 3440,
            bottom: 1440,
        };
        let top = RECT {
            left: 0,
            top: 0,
            right: 3440,
            bottom: 48,
        };
        let left = RECT {
            left: 0,
            top: 0,
            right: 48,
            bottom: 1440,
        };
        let right = RECT {
            left: 3392,
            top: 0,
            right: 3440,
            bottom: 1440,
        };

        assert_eq!(taskbar_edge(bottom, mon), TaskbarEdge::Bottom);
        assert_eq!(taskbar_edge(top, mon), TaskbarEdge::Top);
        assert_eq!(taskbar_edge(left, mon), TaskbarEdge::Left);
        assert_eq!(taskbar_edge(right, mon), TaskbarEdge::Right);

        assert_eq!(
            anchor_for_edge(TaskbarEdge::Bottom, bottom, 1314, 1410),
            (1314, 1386, TPM_ALIGN_BOTTOM)
        );
        assert_eq!(
            anchor_for_edge(TaskbarEdge::Top, top, 1314, 24),
            (1314, 54, 0)
        );
        assert_eq!(
            anchor_for_edge(TaskbarEdge::Left, left, 24, 500),
            (54, 500, 0)
        );
        assert_eq!(
            anchor_for_edge(TaskbarEdge::Right, right, 3416, 500),
            (3386, 500, TPM_ALIGN_RIGHT)
        );

        // Secondary monitor stacked above primary (negative Y coordinates).
        let upper_mon = RECT {
            left: 0,
            top: -1080,
            right: 1920,
            bottom: 0,
        };
        let upper_bottom = RECT {
            left: 0,
            top: -48,
            right: 1920,
            bottom: 0,
        };
        let upper_top = RECT {
            left: 0,
            top: -1080,
            right: 1920,
            bottom: -1032,
        };
        assert_eq!(taskbar_edge(upper_bottom, upper_mon), TaskbarEdge::Bottom);
        assert_eq!(taskbar_edge(upper_top, upper_mon), TaskbarEdge::Top);
    }

    #[test]
    fn taskbar_power_actions_respect_flags_and_shift_gate() {
        let has_cmd = |entries: &[MenuEntry], target: u32| {
            entries.iter().any(|e| matches!(e, MenuEntry::Item { id, .. } if *id == target))
        };
        let has_sub = |entries: &[MenuEntry], needle: &str| {
            entries.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == needle))
        };

        // Master off -> only baseline items even when child flags are set.
        let off = build_taskbar_request_with(
            0,
            0,
            TPM_ALIGN_BOTTOM,
            true,
            TB_POWER_WINDOWS | TB_POWER_RESTART_EXP | TB_POWER_GROUP,
        );
        assert_eq!(off.items.len(), 2);

        // Windows submenu + Shift-gated Restart Explorer.
        let default_on = TB_POWER_ENABLED
            | TB_POWER_WINDOWS
            | TB_POWER_WIN_SUBMENU
            | TB_POWER_RESTART_EXP;
        let no_shift = build_taskbar_request_with(0, 0, TPM_ALIGN_BOTTOM, false, default_on);
        assert!(has_sub(&no_shift.items, "Windows"));
        assert!(!has_cmd(&no_shift.items, CMD_TB_RESTART_EXPLORER));
        assert!(!has_sub(&no_shift.items, "Power"));

        let with_shift = build_taskbar_request_with(0, 0, TPM_ALIGN_BOTTOM, true, default_on);
        assert!(has_sub(&with_shift.items, "Windows"));
        assert!(has_cmd(&with_shift.items, CMD_TB_RESTART_EXPLORER));

        // Always-visible Restart Explorer + inline window items + Power submenu.
        let all_inline = TB_POWER_ENABLED
            | TB_POWER_WINDOWS
            | TB_POWER_RESTART_EXP
            | TB_POWER_RESTART_ALWAYS
            | TB_POWER_GROUP;
        let req = build_taskbar_request_with(0, 0, TPM_ALIGN_BOTTOM, false, all_inline);
        assert!(!has_sub(&req.items, "Windows"));
        assert!(has_cmd(&req.items, CMD_TB_WIN_CASCADE));
        assert!(has_cmd(&req.items, CMD_TB_WIN_SHOW_DESKTOP));
        assert!(has_cmd(&req.items, CMD_TB_RESTART_EXPLORER));
        assert!(has_sub(&req.items, "Power"));
    }

    #[test]
    fn merge_taskbar_snapshots_preserves_cached_entries_during_elevated_band() {
        let tb_rect = RECT { left: 0, top: 1392, right: 3440, bottom: 1440 };
        let start = RECT { left: 1308, top: 1392, right: 1353, bottom: 1440 };
        let cached = vec![TaskbarInfo {
            rect: tb_rect,
            edge: TaskbarEdge::Bottom,
            start_rect: Some(start),
            occupied: vec![start],
            ..Default::default()
        }];

        // Band-6 UIA blackout: taskbar rect still visible, 0 UIA descendants -> keep cached data.
        let blackout = vec![TaskbarInfo { rect: tb_rect, edge: TaskbarEdge::Bottom, ..Default::default() }];
        let (merged, all_fresh, usable) = merge_taskbar_snapshots(&cached, blackout);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].start_rect, Some(start));
        assert!(!all_fresh);
        assert!(usable);

        // Empty scan (e.g. Explorer restarting) -> keep cached taskbars, mark unusable.
        let (kept, all_fresh2, usable2) = merge_taskbar_snapshots(&cached, Vec::new());
        assert_eq!(kept.len(), 1);
        assert!(!all_fresh2);
        assert!(!usable2);

        // Cold start during band-6 blackout -> keep rect stub for hover wake, mark unusable.
        let stub = vec![TaskbarInfo { rect: tb_rect, edge: TaskbarEdge::Bottom, ..Default::default() }];
        let (cold, all_fresh3, usable3) = merge_taskbar_snapshots(&[], stub);
        assert_eq!(cold.len(), 1);
        assert_eq!(cold[0].rect, tb_rect);
        assert!(!all_fresh3);
        assert!(!usable3);
    }
}
