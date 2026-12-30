use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

use lynxmenu_protocol::{FALLBACK_CONTEXTMENU_MSG, PipeMessage};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_LCONTROL, VK_RCONTROL,
    VK_SHIFT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, FindWindowW, GA_ROOT, GetAncestor, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetParent, GetPropW, GetSystemMenu, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, HTCAPTION, HTSYSMENU, PostMessageW, RegisterWindowMessageW,
    RemovePropW, SC_KEYMENU, SC_MOUSEMENU, SWP_HIDEWINDOW, SWP_SHOWWINDOW, SetPropW,
    WINDOWPOS, WM_CONTEXTMENU, WM_NCDESTROY, WM_NCHITTEST, WM_RBUTTONDOWN, WM_SYSCOMMAND,
    WM_WINDOWPOSCHANGING, WindowFromPoint,
};
use windows::core::{BOOL as CoreBOOL, PCWSTR, w};

use super::pipe::send_instant_menu;
use super::{MENU_SEQ, query_hmenu_popup};
use crate::{should_intercept, trace, wide_null};

static FALLBACK_MSG_ID: AtomicU32 = AtomicU32::new(0);
const DEFVIEW_SUBCLASS_ID: usize = 0x5243_4C4B;
const CABINET_SUBCLASS_ID: usize = 0x5243_4C4C;
const VIEW_SUBCLASS_ID: usize = 0x5243_4C4D;
const FLYOUT_SUBCLASS_ID: usize = 0x5243_4C4E;
const MK_CONTROL_FLAG: usize = 0x0008;
/// Undocumented Win32 message posted by `ExplorerFrame.dll` / `FileExplorerExtensions.dll`
/// to `CabinetWClass` to open the title-bar system menu without calling `TrackPopupMenuEx`.
const WM_POPUPSYSTEMMENU: u32 = 0x0313;
const BYPASS_PROP_NAME: PCWSTR = w!("LynxMenu.FallbackBypass");

thread_local! {
    static BYPASS_CONTEXTMENU: Cell<bool> = const { Cell::new(false) };
}

struct BypassGuard(HWND);

impl BypassGuard {
    fn enter(hwnd: HWND) -> Self {
        BYPASS_CONTEXTMENU.with(|b| b.set(true));
        let _ = unsafe {
            SetPropW(
                hwnd,
                BYPASS_PROP_NAME,
                Some(HANDLE(std::ptr::without_provenance_mut(1))),
            )
        };
        Self(hwnd)
    }
}

impl Drop for BypassGuard {
    fn drop(&mut self) {
        let _ = unsafe { RemovePropW(self.0, BYPASS_PROP_NAME) };
        BYPASS_CONTEXTMENU.with(|b| b.set(false));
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

pub(super) fn find_defview_ancestor(mut hwnd: HWND) -> Option<HWND> {
    for _ in 0..8 {
        if hwnd.is_invalid() {
            return None;
        }
        if window_class_name(hwnd) == "SHELLDLL_DefView" {
            return Some(hwnd);
        }
        hwnd = unsafe { GetParent(hwnd) }.unwrap_or_default();
    }
    None
}

/// Idempotently attaches our `WM_CONTEXTMENU` subclass to the `SHELLDLL_DefView` on the current
/// Explorer UI thread so subsequent right-clicks bypass Explorer's 150-500 ms `QueryContextMenu`.
/// Also subclasses the owning `CabinetWClass` (or `#32770` File Open/Save dialog) for title-bar system menus.
pub fn ensure_defview_subclassed(hint: Option<HWND>) {
    ensure_sysmenu_subclassed(hint);
    if !crate::is_explorer() {
        return;
    }

    let defview = hint.and_then(find_defview_ancestor).or_else(|| {
        let mut pt = POINT::default();
        if unsafe { GetCursorPos(&raw mut pt) }.is_err() {
            return None;
        }
        find_defview_ancestor(unsafe { WindowFromPoint(pt) })
    });

    let Some(defview) = defview else {
        return;
    };
    let tid = unsafe { GetWindowThreadProcessId(defview, None) };
    if tid == 0 || tid != unsafe { GetCurrentThreadId() } {
        return;
    }
    let _ = fallback_msg_id();
    let ok =
        unsafe { SetWindowSubclass(defview, Some(defview_subclass_proc), DEFVIEW_SUBCLASS_ID, 0) }
            .as_bool();
    ensure_view_children_subclassed(defview);
    trace(&format!(
        "ensure_defview_subclassed hwnd=0x{:X} ok={ok}",
        defview.0 as usize
    ));
}

pub(super) fn clear_ctrl_key_bits(state: &mut [u8; 256]) {
    for vk in [VK_CONTROL, VK_LCONTROL, VK_RCONTROL] {
        state[usize::from(vk.0)] &= !0x80;
    }
}

struct CtrlStateGuard {
    saved: [u8; 256],
    active: bool,
}

impl CtrlStateGuard {
    fn enter() -> Self {
        let mut saved = [0u8; 256];
        if unsafe { GetKeyboardState(&mut saved) }.is_err() {
            return Self {
                saved,
                active: false,
            };
        }
        let mut cleared = saved;
        clear_ctrl_key_bits(&mut cleared);
        let active = unsafe { SetKeyboardState(&cleared) }.is_ok();
        Self { saved, active }
    }
}

impl Drop for CtrlStateGuard {
    fn drop(&mut self) {
        if self.active {
            let _ = unsafe { SetKeyboardState(&self.saved) };
        }
    }
}

/// Subclasses `SHELLDLL_DefView`'s direct view child (`SysListView32` on Desktop,
/// `DirectUIHWND` in File Explorer) so `Ctrl+Right-Click` still selects the clicked item.
fn ensure_view_children_subclassed(defview: HWND) {
    unsafe extern "system" fn child_cb(child: HWND, lparam: LPARAM) -> CoreBOOL {
        let parent = HWND(lparam.0 as *mut _);
        if unsafe { GetParent(child) }.ok() == Some(parent) {
            let tid = unsafe { GetWindowThreadProcessId(child, None) };
            if tid != 0 && tid == unsafe { GetCurrentThreadId() } {
                let cls = window_class_name(child);
                let ref_data = if cls == "SysListView32" {
                    0
                } else if cls == "DirectUIHWND" {
                    1
                } else {
                    return CoreBOOL(1);
                };
                let _ = unsafe {
                    SetWindowSubclass(child, Some(view_subclass_proc), VIEW_SUBCLASS_ID, ref_data)
                };
            }
        }
        CoreBOOL(1)
    }
    let _ = unsafe { EnumChildWindows(Some(defview), Some(child_cb), LPARAM(defview.0 as isize)) };
}

unsafe extern "system" fn view_subclass_proc(
    hwnd: HWND,
    umsg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    dw_ref_data: usize,
) -> LRESULT {
    if umsg == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(view_subclass_proc), uid_subclass) };
        return unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) };
    }

    // Only strip Ctrl on WM_RBUTTONDOWN (never WM_RBUTTONUP, so CtrlStateGuard cannot linger
    // across a synchronous WM_CONTEXTMENU modal loop). SysListView32 (Desktop) only checks
    // MK_CONTROL in wparam; DirectUIHWND (Explorer) also checks GetKeyState(VK_CONTROL).
    if umsg == WM_RBUTTONDOWN && (wparam.0 & MK_CONTROL_FLAG) != 0 {
        let should_strip = std::panic::catch_unwind(|| {
            let ctrl_down = unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) } < 0;
            ctrl_down && crate::is_intercept_ready()
        })
        .unwrap_or(false);
        if should_strip {
            let _guard = (dw_ref_data == 1).then(CtrlStateGuard::enter);
            let stripped = WPARAM(wparam.0 & !MK_CONTROL_FLAG);
            return unsafe { DefSubclassProc(hwnd, umsg, stripped, lparam) };
        }
    }

    unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) }
}

pub(super) fn is_file_dialog_window(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || window_class_name(hwnd) != "#32770" {
        return false;
    }
    unsafe extern "system" fn child_cb(child: HWND, lparam: LPARAM) -> CoreBOOL {
        if window_class_name(child) == "SHELLDLL_DefView" {
            unsafe { *(lparam.0 as *mut bool) = true };
            return CoreBOOL(0);
        }
        CoreBOOL(1)
    }
    let mut found = false;
    let _ = unsafe { EnumChildWindows(Some(hwnd), Some(child_cb), LPARAM((&raw mut found) as isize)) };
    found
}

pub fn ensure_sysmenu_subclassed(hint: Option<HWND>) {
    let candidate = hint.filter(|h| !h.is_invalid()).or_else(|| {
        let fg = unsafe { GetForegroundWindow() };
        (!fg.is_invalid()).then_some(fg)
    });
    let Some(hwnd) = candidate else {
        return;
    };
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let target = if root.is_invalid() { hwnd } else { root };
    let valid_target = if crate::is_explorer() {
        window_class_name(target) == "CabinetWClass"
    } else {
        is_file_dialog_window(target)
    };
    if !valid_target {
        return;
    }
    let tid = unsafe { GetWindowThreadProcessId(target, None) };
    if tid == 0 || tid != unsafe { GetCurrentThreadId() } {
        return;
    }
    let ok =
        unsafe { SetWindowSubclass(target, Some(sysmenu_subclass_proc), CABINET_SUBCLASS_ID, 0) }
            .as_bool();
    trace(&format!(
        "ensure_sysmenu_subclassed hwnd=0x{:X} ok={ok}",
        target.0 as usize
    ));
}

/// Idempotently subclasses Windows 11's `TaskbarExtendedUIFlyout` inside `explorer.exe` so
/// `WM_WINDOWPOSCHANGING` strips `SWP_SHOWWINDOW` before a single native preview frame can flash.
pub fn ensure_flyout_subclassed(hint: Option<HWND>) {
    if !crate::is_explorer() {
        return;
    }
    let flyout = hint.filter(|&h| is_taskbar_flyout_hwnd(h)).or_else(|| {
        unsafe { FindWindowW(w!("XamlExplorerHostIslandWindow"), w!("TaskbarExtendedUIFlyout")) }
            .ok()
            .filter(|h| !h.is_invalid())
    });
    let Some(flyout) = flyout else {
        return;
    };
    let tid = unsafe { GetWindowThreadProcessId(flyout, None) };
    if tid == 0 || tid != unsafe { GetCurrentThreadId() } {
        return;
    }
    let ok = unsafe { SetWindowSubclass(flyout, Some(flyout_subclass_proc), FLYOUT_SUBCLASS_ID, 0) }
        .as_bool();
    trace(&format!(
        "ensure_flyout_subclassed hwnd=0x{:X} ok={ok}",
        flyout.0 as usize
    ));
}

fn is_taskbar_flyout_hwnd(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || window_class_name(hwnd) != "XamlExplorerHostIslandWindow" {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())]) == "TaskbarExtendedUIFlyout"
}

unsafe extern "system" fn flyout_subclass_proc(
    hwnd: HWND,
    umsg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if umsg == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(flyout_subclass_proc), uid_subclass) };
        return unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) };
    }
    if umsg == WM_WINDOWPOSCHANGING && lparam.0 != 0 {
        let suppress = std::panic::catch_unwind(|| crate::should_suppress_hover_flyout())
            .unwrap_or(false);
        if suppress {
            let wp = unsafe { &mut *(lparam.0 as *mut WINDOWPOS) };
            if (wp.flags.0 & SWP_SHOWWINDOW.0) != 0 {
                wp.flags.0 &= !SWP_SHOWWINDOW.0;
                wp.flags.0 |= SWP_HIDEWINDOW.0;
                return LRESULT(0);
            }
        }
    }
    unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) }
}

/// Attaches subclasses to `hwnd` (`CabinetWClass` + any `SHELLDLL_DefView` children on this thread,
/// plus Windows 11's `TaskbarExtendedUIFlyout` when present on this thread).
pub fn subclass_explorer_window(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
    ensure_flyout_subclassed(Some(hwnd));
    ensure_sysmenu_subclassed(Some(hwnd));
    ensure_defview_subclassed(Some(hwnd));

    unsafe extern "system" fn child_cb(child: HWND, _lparam: LPARAM) -> CoreBOOL {
        if window_class_name(child) == "SHELLDLL_DefView" {
            ensure_defview_subclassed(Some(child));
        }
        CoreBOOL(1)
    }

    let _ = unsafe { EnumChildWindows(Some(hwnd), Some(child_cb), LPARAM(0)) };
}

fn lparam_screen_coords(lparam: LPARAM) -> Option<(i32, i32)> {
    let x = (lparam.0 & 0xFFFF) as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
    if (x == 0 && y == 0) || (x == -1 && y == -1) {
        None
    } else {
        Some((x, y))
    }
}

fn cursor_or_window_anchor(hwnd: HWND) -> (i32, i32) {
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&raw mut pt) }.is_ok() {
        return (pt.x, pt.y);
    }
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_ok() {
        return (rect.left + 12, rect.top + 40);
    }
    (0, 0)
}

unsafe extern "system" fn sysmenu_subclass_proc(
    hwnd: HWND,
    umsg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if umsg == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(sysmenu_subclass_proc), uid_subclass) };
        return unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) };
    }

    let anchor = match umsg {
        WM_POPUPSYSTEMMENU => {
            Some(lparam_screen_coords(lparam).unwrap_or_else(|| cursor_or_window_anchor(hwnd)))
        }
        WM_SYSCOMMAND => {
            let cmd = (wparam.0 & 0xFFF0) as u32;
            if cmd == SC_MOUSEMENU {
                Some(lparam_screen_coords(lparam).unwrap_or_else(|| cursor_or_window_anchor(hwnd)))
            } else if cmd == SC_KEYMENU && (lparam.0 as u32) == (' ' as u32) {
                let mut rect = RECT::default();
                if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_ok() {
                    Some((rect.left + 12, rect.top + 40))
                } else {
                    Some(cursor_or_window_anchor(hwnd))
                }
            } else {
                None
            }
        }
        WM_CONTEXTMENU if wparam.0 == hwnd.0 as usize => {
            let hit = unsafe { DefSubclassProc(hwnd, WM_NCHITTEST, WPARAM(0), lparam) }.0 as u32;
            if hit == HTCAPTION || hit == HTSYSMENU {
                Some(lparam_screen_coords(lparam).unwrap_or_else(|| cursor_or_window_anchor(hwnd)))
            } else {
                None
            }
        }
        _ => None,
    };

    if let Some((x, y)) = anchor {
        let handled = std::panic::catch_unwind(|| {
            if !should_intercept() {
                return false;
            }
            let hmenu = unsafe { GetSystemMenu(hwnd, false) };
            if hmenu.is_invalid() {
                return false;
            }
            let class = window_class_name(hwnd);
            let Some(resp) =
                query_hmenu_popup(hwnd, hmenu, x, y, true, false, false, true, &class, false, 0)
            else {
                return false;
            };
            if resp.selected_id != 0 {
                let _ = unsafe {
                    PostMessageW(
                        Some(hwnd),
                        WM_SYSCOMMAND,
                        WPARAM(resp.selected_id as usize),
                        LPARAM(0),
                    )
                };
            }
            true
        })
        .unwrap_or(false);

        if handled {
            return LRESULT(0);
        }
    }

    unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) }
}

unsafe extern "system" fn defview_subclass_proc(
    hwnd: HWND,
    umsg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    uid_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if umsg == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(defview_subclass_proc), uid_subclass) };
        return unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) };
    }

    let fb_msg = fallback_msg_id();
    if fb_msg != 0 && umsg == fb_msg {
        // lynx-menu.exe saw a virtual folder (Recycle Bin, This PC, etc.); replay WM_CONTEXTMENU
        // directly to Explorer's classic handler (caught by our TrackPopupMenuEx fallback hook).
        // The window property prevents ping-pong loops if two copies of the hook DLL coexist.
        let _guard = BypassGuard::enter(hwnd);
        return unsafe { DefSubclassProc(hwnd, WM_CONTEXTMENU, wparam, lparam) };
    }

    if umsg == WM_CONTEXTMENU {
        let bypassed = BYPASS_CONTEXTMENU.with(Cell::get)
            || !unsafe { GetPropW(hwnd, BYPASS_PROP_NAME) }.is_invalid();
        if !bypassed {
            let handled = std::panic::catch_unwind(|| {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                // Keyboard Shift+F10 / Menu key passes (-1, -1); let Explorer position it.
                if x == -1 && y == -1 {
                    return false;
                }
                if !should_intercept() {
                    return false;
                }

                let top_hwnd = unsafe { GetAncestor(hwnd, GA_ROOT) };
                let top_class = window_class_name(top_hwnd);
                let is_desktop = matches!(top_class.as_str(), "Progman" | "WorkerW");
                let extended = unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) } < 0;
                let seq = MENU_SEQ.fetch_add(1, Ordering::AcqRel) + 1;

                let msg = PipeMessage::InstantMenu {
                    seq,
                    x,
                    y,
                    defview_hwnd: hwnd.0 as isize,
                    top_hwnd: top_hwnd.0 as isize,
                    source_hwnd: wparam.0 as isize,
                    lparam: lparam.0,
                    is_desktop,
                    extended,
                };
                let ok = send_instant_menu(&msg).is_some();
                trace(&format!(
                    "WM_CONTEXTMENU instant seq={seq} desktop={is_desktop} at ({x},{y}) ok={ok}"
                ));
                ok
            })
            .unwrap_or(false);

            if handled {
                return LRESULT(0);
            }
        }
    }

    unsafe { DefSubclassProc(hwnd, umsg, wparam, lparam) }
}

pub(super) fn window_class_name(hwnd: HWND) -> String {
    if hwnd.is_invalid() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

/// Returns true for File Explorer & Desktop view windows that own shell context menus,
/// so virtual folders (Recycle Bin, This PC, Home) still get intercepted even when
/// `*\shellex\ContextMenuHandlers` wasn't queried for that right-click.
pub(super) fn is_explorer_context_owner(class_name: &str) -> bool {
    matches!(
        class_name,
        "SHELLDLL_DefView"
            | "CabinetWClass"
            | "Progman"
            | "WorkerW"
            | "DirectUIHWND"
            | "SysListView32"
            | "SysTreeView32"
            | "UIItemsView"
            | "ShellTabWindowClass"
    )
}

/// Returns true for Explorer inline text-box context menu owners (rename box, address bar,
/// search bar).
pub(super) fn is_edit_box_class(class_name: &str) -> bool {
    matches!(class_name, "Edit" | "SearchEditBoxFakeWindow")
}

/// Returns true for System Tray, Notification Area, Taskbar, and `Win+X` menu owners
/// running inside `explorer.exe` via `TrackPopupMenu` / `TrackPopupMenuEx`.
pub(super) fn is_tray_or_winx_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "TrayNotifyWnd"
            | "NotifyIconOverflowWindow"
            | "SystemTray_Main"
            | "LauncherTipWnd"
            | "TrayClockWClass"
            | "TrayShowDesktopButtonWClass"
            | "MSTaskSwWClass"
            | "MSTaskListWClass"
            | "NotificationsMenuOwner"
            | "MultitaskingViewFrame"
            | "PNIHiddenWnd"
            | "Start"
            | "TopLevelWindowForOverflowXamlIsland"
    )
}

pub(super) fn is_tray_or_winx_owner(hwnd: HWND, class_name: &str) -> bool {
    if is_tray_or_winx_class(class_name) {
        return true;
    }
    if hwnd.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    !root.is_invalid()
        && matches!(
            window_class_name(root).as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
        )
}

pub(super) fn cursor_over_explorer_view(pt: POINT) -> bool {
    let fg = unsafe { GetForegroundWindow() };
    if fg.is_invalid() {
        return false;
    }
    let mut fg_pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(fg, Some(&raw mut fg_pid)) };
    if fg_pid != std::process::id() {
        return false;
    }
    let under = unsafe { WindowFromPoint(pt) };
    if under.is_invalid() {
        return false;
    }
    if !crate::is_explorer() {
        return find_defview_ancestor(under).is_some();
    }
    if is_explorer_context_owner(&window_class_name(under)) {
        return true;
    }
    let root = unsafe { GetAncestor(under, GA_ROOT) };
    !root.is_invalid() && is_explorer_context_owner(&window_class_name(root))
}
