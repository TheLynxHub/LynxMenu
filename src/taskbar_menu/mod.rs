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
    AppJumpList,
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
        app_target: Option<AppJumpListTarget>,
    },
    HoverPreview {
        target: AppJumpListTarget,
        button_rect: (i32, i32, i32, i32),
        taskbar_rect: (i32, i32, i32, i32),
        edge: TaskbarEdge,
    },
    HidePreview,
    Dismiss,
}

#[derive(Clone, Debug)]
pub(super) struct PendingClick {
    pub(super) kind: TaskbarMenuKind,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) tpm_align: u32,
    pub(super) notification: Option<NotificationTarget>,
    pub(super) explorer_bar: Option<ExplorerBarTarget>,
    pub(super) app_target: Option<AppJumpListTarget>,
    pub(super) source_btn_rect: Option<RECT>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct NotificationItemInfo {
    pub(super) rect: RECT,
    pub(super) settings_rect: Option<RECT>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct NotificationGroupInfo {
    pub(super) rect: RECT,
    pub(super) app_name: String,
    pub(super) header_settings_rect: Option<RECT>,
    pub(super) items: Vec<NotificationItemInfo>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct NotificationSnapshot {
    pub(super) updated_ms: u64,
    pub(super) hwnd: isize,
    pub(super) rect: RECT,
    pub(super) grid_rect: Option<RECT>,
    pub(super) calendar_rect: Option<RECT>,
    pub(super) excluded: Vec<RECT>,
    pub(super) groups: Vec<NotificationGroupInfo>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskbarEdge {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Clone, Debug)]
pub(super) struct TaskbarAppButton {
    pub(super) rect: RECT,
    pub(super) automation_id: String,
    pub(super) display_name: String,
}

#[derive(Clone, Debug, Default)]
pub(super) struct TaskbarInfo {
    pub(super) rect: RECT,
    pub(super) edge: TaskbarEdge,
    pub(super) start_rect: Option<RECT>,
    pub(super) clock_rect: Option<RECT>,
    pub(super) network_rect: Option<RECT>,
    pub(super) sound_rect: Option<RECT>,
    pub(super) show_desktop_rect: Option<RECT>,
    pub(super) app_buttons: Vec<TaskbarAppButton>,
    pub(super) occupied: Vec<RECT>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ExplorerTabInfo {
    pub(super) rect: RECT,
    pub(super) is_selected: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ExplorerBarSnapshot {
    pub(super) updated_ms: u64,
    pub(super) cabinet_hwnd: isize,
    pub(super) bridge_hwnd: isize,
    pub(super) bridge_rect: RECT,
    pub(super) tabs: Vec<ExplorerTabInfo>,
    pub(super) address_bar_rect: Option<RECT>,
    pub(super) address_editing: bool,
}

#[derive(Clone, Debug, Default)]
pub(super) struct TaskbarSnapshot {
    pub(super) updated_ms: u64,
    pub(super) taskbars: Vec<TaskbarInfo>,
    pub(super) nc: NotificationSnapshot,
    pub(super) explorer_bar: ExplorerBarSnapshot,
}

pub(super) static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static APP_JUMPLIST_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static HOVER_PREVIEW_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static HOVER_PREVIEW_DELAY_MS: AtomicU64 = AtomicU64::new(350);
pub(super) static PREVIEW_VISIBLE: AtomicBool = AtomicBool::new(false);
pub(super) static PREVIEW_SUPPRESS_FLYOUT: AtomicBool = AtomicBool::new(false);
pub(super) static PREVIEW_SUPPRESS_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
pub(super) static PREVIEW_RECT: OnceLock<Mutex<Option<RECT>>> = OnceLock::new();
pub(super) static HOVER_STATE: OnceLock<Mutex<HoverState>> = OnceLock::new();
pub(super) static NC_HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static EXPLORER_BAR_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static POPUP_OPEN: AtomicBool = AtomicBool::new(false);
pub(super) static GLOBAL_DISMISS_ACTIVE: AtomicBool = AtomicBool::new(false);
pub(super) static LAST_REFRESH_REQ_MS: AtomicU64 = AtomicU64::new(0);
pub(super) static WAS_OVER_TASKBAR: AtomicBool = AtomicBool::new(false);
pub(super) static WAS_OVER_NC: AtomicBool = AtomicBool::new(false);
pub(super) static WAS_OVER_EXPLORER_BAR: AtomicBool = AtomicBool::new(false);
pub(super) static NC_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
pub(super) static NC_SETTLE_REFRESH: AtomicBool = AtomicBool::new(false);
pub(super) static EXPLORER_BAR_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
pub(super) static TB_REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
pub(super) static TB_REFRESH_NEEDED: AtomicBool = AtomicBool::new(false);
pub(super) static LAST_NC_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub(super) static LAST_CABINET_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub(super) static HIDDEN_THUMB_FLYOUT: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub(super) static SUPPRESS_THUMB_FLYOUT: AtomicBool = AtomicBool::new(false);
pub(super) static OPEN_APP_BTN_RECT: OnceLock<Mutex<Option<RECT>>> = OnceLock::new();

pub(super) fn open_app_btn_lock() -> &'static Mutex<Option<RECT>> {
    OPEN_APP_BTN_RECT.get_or_init(|| Mutex::new(None))
}

#[derive(Clone, Debug, Default)]
pub(super) struct HoverState {
    /// Currently hovered running taskbar app button.
    pub(super) pending: Option<PendingHover>,
    /// Automation ID of the button whose preview is currently visible.
    pub(super) shown_id: Option<String>,
    /// Deadline (`GetTickCount64` ms) to emit `HoverPreview`.
    pub(super) show_at_ms: Option<u64>,
    /// Deadline (`GetTickCount64` ms) to emit `HidePreview`.
    pub(super) hide_at_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub(super) struct PendingHover {
    pub(super) target: AppJumpListTarget,
    pub(super) button_rect: RECT,
    pub(super) taskbar_rect: RECT,
    pub(super) edge: TaskbarEdge,
}

pub(super) fn hover_state_lock() -> &'static Mutex<HoverState> {
    HOVER_STATE.get_or_init(|| Mutex::new(HoverState::default()))
}

pub(super) fn preview_rect_lock() -> &'static Mutex<Option<RECT>> {
    PREVIEW_RECT.get_or_init(|| Mutex::new(None))
}

pub(super) const PREVIEW_HIDE_GRACE_MS: u64 = 240;

pub(super) static WINX_HELD: AtomicBool = AtomicBool::new(false);
pub(super) static WINX_SWALLOW_UP: AtomicBool = AtomicBool::new(false);

pub(super) static SNAPSHOT: OnceLock<Mutex<TaskbarSnapshot>> = OnceLock::new();
pub(super) static PENDING_CLICK: OnceLock<Mutex<Option<PendingClick>>> = OnceLock::new();
pub(super) static EVENT_TX: OnceLock<async_channel::Sender<TaskbarEvent>> = OnceLock::new();
pub(super) static UIA_WAKE_TX: OnceLock<std::sync::mpsc::SyncSender<()>> = OnceLock::new();

pub(super) const SNAPSHOT_MAX_AGE_MS: u64 = 3000;
pub(super) const NC_SNAPSHOT_MAX_AGE_MS: u64 = 5000;
pub(super) const EXPLORER_BAR_SNAPSHOT_MAX_AGE_MS: u64 = 5000;
pub(super) const HOVER_REFRESH_THROTTLE_MS: u64 = 150;

pub const CMD_TASKBAR_TASKMGR: u32 = 1;
pub const CMD_TASKBAR_SETTINGS: u32 = 2;

pub(super) const CMD_TB_WIN_CASCADE: u32 = 30;
pub(super) const CMD_TB_WIN_TILE_H: u32 = 31;
pub(super) const CMD_TB_WIN_TILE_V: u32 = 32;
pub(super) const CMD_TB_WIN_MINIMIZE_ALL: u32 = 33;
pub(super) const CMD_TB_WIN_UNDO_MINIMIZE: u32 = 34;
pub(super) const CMD_TB_WIN_SHOW_DESKTOP: u32 = 35;
pub(super) const CMD_TB_RESTART_EXPLORER: u32 = 36;
pub(super) const CMD_TB_POWER_LOCK: u32 = 37;
pub(super) const CMD_TB_POWER_SLEEP: u32 = 38;
pub(super) const CMD_TB_POWER_END_UNRESPONSIVE: u32 = 39;

pub(super) static EXTRA_TASKBAR_POWER: AtomicU8 = AtomicU8::new(0);
pub(super) const TB_POWER_ENABLED: u8 = 1 << 0;
pub(super) const TB_POWER_WINDOWS: u8 = 1 << 1;
pub(super) const TB_POWER_WIN_SUBMENU: u8 = 1 << 2;
pub(super) const TB_POWER_RESTART_EXP: u8 = 1 << 3;
pub(super) const TB_POWER_RESTART_ALWAYS: u8 = 1 << 4;
pub(super) const TB_POWER_GROUP: u8 = 1 << 5;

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

pub(super) const CMD_CLOCK_DATE_TIME: u32 = 1;
pub(super) const CMD_CLOCK_NOTIFICATIONS: u32 = 2;

pub(super) const CMD_NET_DIAGNOSE: u32 = 1;
pub(super) const CMD_NET_SPEED_TEST: u32 = 2;
pub(super) const CMD_NET_SETTINGS: u32 = 3;

pub(super) const CMD_SOUND_TROUBLESHOOT: u32 = 1;
pub(super) const CMD_SOUND_MIXER: u32 = 2;
pub(super) const CMD_SOUND_SETTINGS: u32 = 3;

pub(super) const CMD_SHOW_DESKTOP: u32 = 1;

pub(super) const CMD_NOTIF_TURN_OFF: u32 = 1;
pub(super) const CMD_NOTIF_SETTINGS: u32 = 2;
pub(super) const CMD_NOTIF_HIGH_PRIORITY: u32 = 3;

pub(super) const CMD_TAB_CLOSE: u32 = 1;
pub(super) const CMD_TAB_CLOSE_OTHERS: u32 = 2;
pub(super) const CMD_TAB_CLOSE_RIGHT: u32 = 3;
pub(super) const CMD_TAB_DUPLICATE: u32 = 4;

pub(super) const CMD_ADDR_COPY: u32 = 1;
pub(super) const CMD_ADDR_COPY_TEXT: u32 = 2;
pub(super) const CMD_ADDR_EDIT: u32 = 3;
pub(super) const CMD_ADDR_DELETE_HISTORY: u32 = 4;

pub(super) const CMD_WINX_INSTALLED_APPS: u32 = 10;
pub(super) const CMD_WINX_POWER_OPTIONS: u32 = 11;
pub(super) const CMD_WINX_EVENT_VIEWER: u32 = 12;
pub(super) const CMD_WINX_SYSTEM: u32 = 13;
pub(super) const CMD_WINX_DEVICE_MGR: u32 = 14;
pub(super) const CMD_WINX_NETWORK: u32 = 15;
pub(super) const CMD_WINX_DISK_MGR: u32 = 16;
pub(super) const CMD_WINX_COMP_MGR: u32 = 17;
pub(super) const CMD_WINX_TERMINAL: u32 = 18;
pub(super) const CMD_WINX_TERMINAL_ADMIN: u32 = 19;
pub(super) const CMD_WINX_TASK_MGR: u32 = 20;
pub(super) const CMD_WINX_SETTINGS: u32 = 21;
pub(super) const CMD_WINX_EXPLORER: u32 = 22;
pub(super) const CMD_WINX_SEARCH: u32 = 23;
pub(super) const CMD_WINX_RUN: u32 = 24;
pub(super) const CMD_WINX_SIGN_OUT: u32 = 25;
pub(super) const CMD_WINX_SLEEP: u32 = 26;
pub(super) const CMD_WINX_SHUT_DOWN: u32 = 27;
pub(super) const CMD_WINX_RESTART: u32 = 28;
pub(super) const CMD_WINX_DESKTOP: u32 = 29;

pub(super) fn snapshot_lock() -> &'static Mutex<TaskbarSnapshot> {
    SNAPSHOT.get_or_init(|| Mutex::new(TaskbarSnapshot::default()))
}

pub(super) fn pending_lock() -> &'static Mutex<Option<PendingClick>> {
    PENDING_CLICK.get_or_init(|| Mutex::new(None))
}

pub fn set_active(active: bool) {
    HOOK_ACTIVE.store(active, Ordering::Release);
    if active {
        refresh();
    }
}

pub fn set_app_jumplist_active(active: bool) {
    APP_JUMPLIST_ACTIVE.store(active, Ordering::Release);
    if active {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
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

pub fn set_hover_preview_active(active: bool) {
    HOVER_PREVIEW_ACTIVE.store(active, Ordering::Release);
    if active {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    } else {
        clear_hover_and_restore_flyout(true);
    }
}

pub fn set_hover_preview_delay_ms(delay_ms: u64) {
    HOVER_PREVIEW_DELAY_MS.store(delay_ms.clamp(50, 2000), Ordering::Release);
}

pub fn set_preview_bounds(rect: Option<(i32, i32, i32, i32)>) {
    PREVIEW_VISIBLE.store(rect.is_some(), Ordering::Release);
    if let Ok(mut guard) = preview_rect_lock().try_lock() {
        *guard = rect.map(|(left, top, right, bottom)| RECT {
            left,
            top,
            right,
            bottom,
        });
    }
    if rect.is_none() {
        PREVIEW_SUPPRESS_FLYOUT.store(false, Ordering::Release);
        // Never call SW_SHOWNA on normal preview hide: Windows may still have stale content
        // mounted in TaskbarExtendedUIFlyout, which flashes behind our preview as it closes.
        if let Ok(mut st) = hover_state_lock().try_lock() {
            st.shown_id = None;
            st.hide_at_ms = None;
        }
    }
}

pub(super) fn clear_hover_and_restore_flyout(force_show_native: bool) {
    let was_visible = PREVIEW_VISIBLE.swap(false, Ordering::AcqRel);
    PREVIEW_SUPPRESS_FLYOUT.store(false, Ordering::Release);
    if force_show_native {
        PREVIEW_SUPPRESS_UNTIL_MS.store(0, Ordering::Release);
    } else {
        // Keep blocking delayed native hover timers briefly while the cursor leaves the taskbar.
        let until = unsafe { GetTickCount64() }.saturating_add(1200);
        PREVIEW_SUPPRESS_UNTIL_MS.store(until, Ordering::Release);
    }
    if let Ok(mut guard) = preview_rect_lock().try_lock() {
        *guard = None;
    }
    if let Ok(mut st) = hover_state_lock().try_lock() {
        st.pending = None;
        st.shown_id = None;
        st.show_at_ms = None;
        st.hide_at_ms = None;
    }
    if force_show_native {
        maybe_restore_flyout();
    } else {
        HIDDEN_THUMB_FLYOUT.store(0, Ordering::Release);
    }
    if was_visible && let Some(tx) = EVENT_TX.get() {
        let _ = tx.try_send(TaskbarEvent::HidePreview);
    }
}

/// Wakes the UIA thread to re-scan taskbar button positions (e.g. after Explorer restarts).
pub fn refresh() {
    if HOOK_ACTIVE.load(Ordering::Acquire)
        || APP_JUMPLIST_ACTIVE.load(Ordering::Acquire)
        || HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire)
    {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    }
}

pub(super) fn is_taskbar_hover_flyout_hwnd(hwnd: HWND) -> bool {
    if hwnd.is_invalid() {
        return false;
    }
    let cached = HIDDEN_THUMB_FLYOUT.load(Ordering::Acquire);
    if cached != 0 && hwnd.0 as isize == cached {
        return true;
    }
    if window_class_name(hwnd) != "XamlExplorerHostIslandWindow" {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buf)
    } as usize;
    String::from_utf16_lossy(&buf[..len]) == "TaskbarExtendedUIFlyout"
}

pub(super) fn suppress_flyout_now() {
    let cls = wide_null("XamlExplorerHostIslandWindow");
    let title = wide_null("TaskbarExtendedUIFlyout");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr())) }
        && !hwnd.is_invalid()
    {
        HIDDEN_THUMB_FLYOUT.store(hwnd.0 as isize, Ordering::Release);
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
            )
        };
    }
}

pub(super) fn hide_taskbar_hover_flyout() {
    SUPPRESS_THUMB_FLYOUT.store(true, Ordering::Release);
    suppress_flyout_now();
}

pub(super) fn maybe_restore_flyout() {
    if SUPPRESS_THUMB_FLYOUT.load(Ordering::Acquire)
        || PREVIEW_SUPPRESS_FLYOUT.load(Ordering::Acquire)
    {
        return;
    }
    let raw = HIDDEN_THUMB_FLYOUT.swap(0, Ordering::AcqRel);
    if raw != 0 {
        let hwnd = HWND(raw as *mut _);
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNA,
            )
        };
    }
}

pub(super) fn restore_taskbar_hover_flyout() {
    SUPPRESS_THUMB_FLYOUT.store(false, Ordering::Release);
    if let Ok(mut guard) = open_app_btn_lock().try_lock() {
        *guard = None;
    }
    maybe_restore_flyout();
}

pub fn set_popup_open(open: bool) {
    POPUP_OPEN.store(open, Ordering::Release);
    if !open {
        restore_taskbar_hover_flyout();
    }
}

/// Enables global Esc / outside-click dismissal for non-activating popups (e.g. Explorer Edit boxes)
/// that do not take Win32 foreground focus.
pub fn set_global_dismiss(active: bool) {
    GLOBAL_DISMISS_ACTIVE.store(active, Ordering::Release);
}

pub(super) fn point_is_over_own_process(pt: POINT) -> bool {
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
    initial_app_jumplist_active: bool,
    initial_hover_preview_active: bool,
    initial_hover_preview_delay_ms: u64,
    initial_nc_active: bool,
    initial_explorer_bar_active: bool,
) -> async_channel::Receiver<TaskbarEvent> {
    let (tx, rx) = async_channel::unbounded();
    let _ = EVENT_TX.set(tx);
    HOOK_ACTIVE.store(initial_active, Ordering::Release);
    APP_JUMPLIST_ACTIVE.store(initial_app_jumplist_active, Ordering::Release);
    HOVER_PREVIEW_ACTIVE.store(initial_hover_preview_active, Ordering::Release);
    HOVER_PREVIEW_DELAY_MS.store(initial_hover_preview_delay_ms.clamp(50, 2000), Ordering::Release);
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

mod actions;
mod hooks;
mod jumplist;
mod menus;
mod uia;
#[cfg(test)]
mod tests;

use hooks::*;
pub use jumplist::{AppJumpListTarget, build_app_jumplist_request};
pub(crate) use jumplist::{
    PROP_AUMID, hicon_to_ico, process_image_path, read_window_prop_atom,
    strip_taskbar_button_suffix,
};
use menus::*;
use uia::*;

pub use actions::execute_menu_command;
pub use menus::build_menu_request;
#[cfg(test)]
pub use menus::build_winx_request;
