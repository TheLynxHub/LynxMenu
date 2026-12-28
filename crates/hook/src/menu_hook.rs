use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use lynxmenu_protocol::{
    FALLBACK_CONTEXTMENU_MSG, MenuEntry, MenuIcon, MenuRequest, MenuResponse, PIPE_NAME,
    PipeMessage, TPM_ALIGN_MASK, encode_bgra_as_ico, parse_menu_label, tidy_entries,
};
use windows::Win32::Foundation::{
    CloseHandle, E_FAIL, ERROR_IO_PENDING, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE, HANDLE,
    HWND, LPARAM, LRESULT, POINT, RECT, REGDB_E_CLASSNOTREG, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW,
    HBITMAP, HDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING,
    ReadFile, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThreadId, INFINITE, ResetEvent, WaitForSingleObject,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetFocus, GetKeyboardState, SetKeyboardState, VK_CONTROL, VK_LCONTROL,
    VK_RCONTROL, VK_SHIFT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, DispatchMessageW, EnumChildWindows, GA_ROOT, GetAncestor,
    GetClassNameW, GetCursorPos, GetForegroundWindow, GetMenuItemCount, GetMenuItemInfoW,
    GetParent, GetPropW, GetSystemMenu, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId,
    GWL_STYLE, HMENU, HTCAPTION, HTSYSMENU, IsIconic, IsZoomed, MENUITEMINFOW, MFS_CHECKED,
    MFS_DISABLED, MFS_GRAYED, MFT_RADIOCHECK, MFT_SEPARATOR, MIIM_BITMAP, MIIM_CHECKMARKS,
    MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MSG, MsgWaitForMultipleObjectsEx,
    MWMO_INPUTAVAILABLE, PM_NOREMOVE, PM_QS_PAINT, PM_QS_SENDMESSAGE, PM_REMOVE, PeekMessageW,
    PostMessageW, QS_PAINT, QS_SENDMESSAGE, RegisterWindowMessageW, RemovePropW, SC_KEYMENU, SC_MAXIMIZE, SC_MINIMIZE,
    SC_MOUSEMENU, SC_MOVE, SC_RESTORE, SC_SIZE, SendMessageW, SetPropW, TPM_NONOTIFY,
    TPM_RETURNCMD, TPMPARAMS, WM_COMMAND, WM_CONTEXTMENU, WM_INITMENU, WM_INITMENUPOPUP,
    WM_NCDESTROY, WM_NCHITTEST, WM_RBUTTONDOWN, WM_SYSCOMMAND, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_THICKFRAME, WindowFromPoint,
};
use windows::core::{BOOL as CoreBOOL, GUID, HRESULT, PCWSTR, PWSTR, w};

use crate::{iat, invalidate_intercept_cache, should_intercept, trace, wide_null};

type TrackPopupMenuExFn =
    unsafe extern "system" fn(HMENU, u32, i32, i32, HWND, *const TPMPARAMS) -> i32;
type IUnknownQueryServiceFn =
    unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type CoCreateInstanceFn = unsafe extern "system" fn(
    *const GUID,
    *mut c_void,
    u32,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;

/// `CDefView::TryGetContextMenuPresenter` service GUID (`{B306C5B1-B4F2-473C-B6FF-701B246CE2D2}`).
const SID_CONTEXT_MENU_PRESENTER: GUID =
    GUID::from_u128(0xB306C5B1_B4F2_473C_B6FF_701B246CE2D2);
/// Windows 11 modern XAML context menu CLSIDs (`Windows.UI.FileExplorer.dll`).
const CLSID_WIN11_MENU_1: GUID = GUID::from_u128(0x86ca1aa0_34aa_4e8b_a509_50c905bae2a2);
const CLSID_WIN11_MENU_2: GUID = GUID::from_u128(0x51668040_5e31_4023_bbe3_149163bd80f1);

pub unsafe extern "system" fn hooked_iunknown_query_service(
    punk: *mut c_void,
    guid_service: *const GUID,
    riid: *const GUID,
    ppv_out: *mut *mut c_void,
) -> HRESULT {
    if !guid_service.is_null() && unsafe { *guid_service } == SID_CONTEXT_MENU_PRESENTER {
        let intercept = std::panic::catch_unwind(|| {
            if !should_intercept() || !context_target_active() {
                return false;
            }
            ensure_defview_subclassed(None);
            maybe_send_pre_show(true);
            true
        })
        .unwrap_or(false);
        if intercept {
            if !ppv_out.is_null() {
                unsafe { *ppv_out = std::ptr::null_mut() };
            }
            return E_FAIL;
        }
    }

    let orig = iat::original_query_service();
    if orig.is_null() {
        return E_FAIL;
    }
    let func: IUnknownQueryServiceFn =
        unsafe { std::mem::transmute::<*const c_void, IUnknownQueryServiceFn>(orig) };
    unsafe { func(punk, guid_service, riid, ppv_out) }
}

pub unsafe extern "system" fn hooked_co_create_instance(
    rclsid: *const GUID,
    punk_outer: *mut c_void,
    dw_cls_context: u32,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if !rclsid.is_null() {
        let clsid = unsafe { *rclsid };
        if clsid == CLSID_WIN11_MENU_1 || clsid == CLSID_WIN11_MENU_2 {
            let intercept = std::panic::catch_unwind(|| {
                if !should_intercept() || !context_target_active() {
                    return false;
                }
                maybe_send_pre_show(true);
                true
            })
            .unwrap_or(false);
            if intercept {
                if !ppv.is_null() {
                    unsafe { *ppv = std::ptr::null_mut() };
                }
                return REGDB_E_CLASSNOTREG;
            }
        }
    }

    let orig = iat::original_co_create_instance();
    if orig.is_null() {
        return REGDB_E_CLASSNOTREG;
    }
    let func: CoCreateInstanceFn =
        unsafe { std::mem::transmute::<*const c_void, CoCreateInstanceFn>(orig) };
    unsafe { func(rclsid, punk_outer, dw_cls_context, riid, ppv) }
}

const FALLBACK_WINDOW_MS: u64 = 3000;
const PRESHOW_DEDUP_MS: u64 = 300;
const MAX_MENU_DEPTH: usize = 3;
const MAX_MENU_ITEMS: usize = 250;
const TPM_SYSMENU: u32 = 0x0200;

static MENU_SEQ: AtomicU64 = AtomicU64::new(0);
static LAST_PRESHOW_MS: AtomicU64 = AtomicU64::new(0);
static PENDING_SEQ: AtomicU64 = AtomicU64::new(0);
static PENDING_SEQ_MS: AtomicU64 = AtomicU64::new(0);
static FALLBACK_MSG_ID: AtomicU32 = AtomicU32::new(0);
const DEFVIEW_SUBCLASS_ID: usize = 0x5243_4C4B;
const CABINET_SUBCLASS_ID: usize = 0x5243_4C4C;
const VIEW_SUBCLASS_ID: usize = 0x5243_4C4D;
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
        let _ = unsafe { SetPropW(hwnd, BYPASS_PROP_NAME, Some(HANDLE(1 as *mut _))) };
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

fn find_defview_ancestor(mut hwnd: HWND) -> Option<HWND> {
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
    let ok = unsafe { SetWindowSubclass(defview, Some(defview_subclass_proc), DEFVIEW_SUBCLASS_ID, 0) }
        .as_bool();
    ensure_view_children_subclassed(defview);
    trace(&format!("ensure_defview_subclassed hwnd=0x{:X} ok={ok}", defview.0 as usize));
}

fn clear_ctrl_key_bits(state: &mut [u8; 256]) {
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
    let _ = unsafe {
        EnumChildWindows(Some(defview), Some(child_cb), LPARAM(defview.0 as isize))
    };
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

fn is_file_dialog_window(hwnd: HWND) -> bool {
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
    let candidate = hint
        .filter(|h| !h.is_invalid())
        .or_else(|| {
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
    let ok = unsafe { SetWindowSubclass(target, Some(sysmenu_subclass_proc), CABINET_SUBCLASS_ID, 0) }
        .as_bool();
    trace(&format!("ensure_sysmenu_subclassed hwnd=0x{:X} ok={ok}", target.0 as usize));
}

/// Attaches subclasses to `hwnd` (`CabinetWClass` + any `SHELLDLL_DefView` children on this thread).
pub fn subclass_explorer_window(hwnd: HWND) {
    if hwnd.is_invalid() {
        return;
    }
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
        WM_POPUPSYSTEMMENU => Some(
            lparam_screen_coords(lparam).unwrap_or_else(|| cursor_or_window_anchor(hwnd)),
        ),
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
            let Some(resp) = query_hmenu_popup(hwnd, hmenu, x, y, true, false, false, true, &class, false, 0)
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

fn window_class_name(hwnd: HWND) -> String {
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
fn is_explorer_context_owner(class_name: &str) -> bool {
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
fn is_edit_box_class(class_name: &str) -> bool {
    matches!(class_name, "Edit" | "SearchEditBoxFakeWindow")
}

/// Returns true for System Tray, Notification Area, Taskbar, and `Win+X` menu owners
/// running inside `explorer.exe` via `TrackPopupMenu` / `TrackPopupMenuEx`.
fn is_tray_or_winx_class(class_name: &str) -> bool {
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

fn is_tray_or_winx_owner(hwnd: HWND, class_name: &str) -> bool {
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

/// Process-wide timestamp (ms) set when Explorer queries our ContextMenuHandler, so our
/// `TrackPopupMenuEx` hook intercepts that menu even if `QueryContextMenu` ran on another thread.
static ARMED_AT_MS: AtomicU64 = AtomicU64::new(0);

pub fn arm_fallback() {
    let now = unsafe { GetTickCount64() };
    ARMED_AT_MS.store(now.max(1), Ordering::Release);
}

fn take_armed_fallback() -> bool {
    let armed = ARMED_AT_MS.swap(0, Ordering::AcqRel);
    if armed == 0 {
        return false;
    }
    let now = unsafe { GetTickCount64() };
    now.saturating_sub(armed) <= FALLBACK_WINDOW_MS
}

fn cursor_over_explorer_view(pt: POINT) -> bool {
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

fn context_target_active() -> bool {
    if crate::is_explorer() {
        return true;
    }
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&raw mut pt) }.is_ok() && cursor_over_explorer_view(pt) {
        return true;
    }
    let focus = unsafe { GetFocus() };
    !focus.is_invalid() && find_defview_ancestor(focus).is_some()
}

#[allow(clippy::too_many_arguments)]
fn should_intercept_owner(
    in_explorer: bool,
    is_sysmenu: bool,
    armed: bool,
    in_defview: bool,
    in_file_dialog_sysmenu: bool,
    owner_class: &str,
    in_tray_or_winx: bool,
    in_edit_box: bool,
) -> bool {
    if !in_explorer {
        // Outside explorer.exe, intercept File Open/Save As SHELLDLL_DefView menus and their #32770 title-bar sysmenu.
        return (!is_sysmenu && in_defview) || (is_sysmenu && in_file_dialog_sysmenu);
    }
    armed
        || is_sysmenu
        || is_explorer_context_owner(owner_class)
        || in_tray_or_winx
        || in_edit_box
}

/// Sends a non-blocking `PreShow` hint at `t = 0 ms` (before Explorer runs slow COM shell
/// extensions) so `lynx-menu.exe` reveals its pre-warmed popup immediately under the cursor.
pub fn maybe_send_pre_show(require_explorer_cursor: bool) {
    let now = unsafe { GetTickCount64() }.max(1);
    let last = LAST_PRESHOW_MS.load(Ordering::Acquire);
    if last != 0 && now.saturating_sub(last) < PRESHOW_DEDUP_MS {
        return;
    }

    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&raw mut pt) }.is_err() {
        return;
    }
    if require_explorer_cursor && !cursor_over_explorer_view(pt) {
        return;
    }
    if LAST_PRESHOW_MS
        .compare_exchange(last, now, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return;
    }

    let seq = MENU_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    PENDING_SEQ.store(seq, Ordering::Release);
    PENDING_SEQ_MS.store(now, Ordering::Release);

    let msg = PipeMessage::PreShow {
        seq,
        x: pt.x,
        y: pt.y,
    };
    let _ = send_pre_show(&msg);
}

fn take_or_next_seq() -> u64 {
    let seq = PENDING_SEQ.swap(0, Ordering::AcqRel);
    let ts = PENDING_SEQ_MS.swap(0, Ordering::AcqRel);
    if seq != 0 && ts != 0 {
        let now = unsafe { GetTickCount64() };
        if now.saturating_sub(ts) <= FALLBACK_WINDOW_MS {
            return seq;
        }
    }
    MENU_SEQ.fetch_add(1, Ordering::AcqRel) + 1
}

fn sync_sysmenu_item_states(items: &mut [MenuEntry], zoomed: bool, iconic: bool, style: u32) {
    let can_size = (style & WS_THICKFRAME.0) != 0;
    let can_min = (style & WS_MINIMIZEBOX.0) != 0;
    let can_max = (style & WS_MAXIMIZEBOX.0) != 0;
    for entry in items {
        if let MenuEntry::Item { id, disabled, .. } = entry {
            match *id & 0xFFF0 {
                x if x == SC_RESTORE => *disabled = !zoomed && !iconic,
                x if x == SC_MOVE => *disabled = zoomed || iconic,
                x if x == SC_SIZE => *disabled = !can_size || zoomed || iconic,
                x if x == SC_MINIMIZE => *disabled = !can_min || iconic,
                x if x == SC_MAXIMIZE => *disabled = !can_max || zoomed,
                _ => {}
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn query_hmenu_popup(
    hwnd: HWND,
    hmenu: HMENU,
    x: i32,
    y: i32,
    is_sysmenu: bool,
    is_shell_menu: bool,
    preserve_focus: bool,
    notify: bool,
    owner_class: &str,
    armed: bool,
    flags: u32,
) -> Option<MenuResponse> {
    if notify {
        if is_sysmenu {
            // Sync Restore/Move/Size/Minimize/Maximize disabled states before reading HMENU.
            let _ = unsafe {
                SendMessageW(
                    hwnd,
                    WM_INITMENU,
                    Some(WPARAM(hmenu.0 as usize)),
                    Some(LPARAM(0)),
                )
            };
            let _ = unsafe {
                SendMessageW(
                    hwnd,
                    WM_INITMENUPOPUP,
                    Some(WPARAM(hmenu.0 as usize)),
                    Some(LPARAM(1 << 16)),
                )
            };
        } else {
            let _ = unsafe {
                SendMessageW(
                    hwnd,
                    WM_INITMENU,
                    Some(WPARAM(hmenu.0 as usize)),
                    Some(LPARAM(0)),
                )
            };
            let _ = unsafe {
                SendMessageW(
                    hwnd,
                    WM_INITMENUPOPUP,
                    Some(WPARAM(hmenu.0 as usize)),
                    Some(LPARAM(0)),
                )
            };
        }
    }

    let seq = take_or_next_seq();
    let mut budget = MAX_MENU_ITEMS;
    let init_hwnd = (!is_sysmenu && notify).then_some(hwnd);
    let mut items = tidy_entries(unsafe { read_hmenu(hmenu, 0, &mut budget, init_hwnd) });
    if is_sysmenu {
        // Intercepting WM_POPUPSYSTEMMENU / SC_KEYMENU skips win32kfull's SetSysMenu pass, so
        // mirror Win32's window-state rules onto the parsed system menu entries.
        let zoomed = unsafe { IsZoomed(hwnd) }.as_bool();
        let iconic = unsafe { IsIconic(hwnd) }.as_bool();
        let style = unsafe { GetWindowLongW(hwnd, GWL_STYLE) } as u32;
        sync_sysmenu_item_states(&mut items, zoomed, iconic, style);
    }
    trace(&format!(
        "HMENU popup intercepted seq={seq} class={owner_class} armed={armed} sysmenu={is_sysmenu} at ({x},{y}) flags=0x{flags:X} items={}",
        items.len()
    ));
    if items.is_empty() {
        return None;
    }

    let msg = PipeMessage::ShowMenu {
        seq,
        request: MenuRequest {
            x,
            y,
            top_actions: Vec::new(),
            items,
            is_shell_menu,
            tpm_align: flags & TPM_ALIGN_MASK,
            preserve_focus,
            owner_hwnd: if preserve_focus { 0 } else { hwnd.0 as isize },
        },
    };
    let resp = request_gpui_menu(&msg);
    // Allow an immediate back-to-back right-click to fire PreShow right after this menu closes.
    LAST_PRESHOW_MS.store(0, Ordering::Release);
    trace(&format!("HMENU popup pipe_resp={resp:?}"));
    resp
}

pub unsafe extern "system" fn hooked_track_popup_menu_ex(
    hmenu: HMENU,
    flags: u32,
    x: i32,
    y: i32,
    hwnd: HWND,
    lptpm: *const TPMPARAMS,
) -> i32 {
    let call_original = || unsafe {
        let orig = iat::original_fn();
        if orig.is_null() {
            return 0;
        }
        let func: TrackPopupMenuExFn = std::mem::transmute::<*const c_void, TrackPopupMenuExFn>(orig);
        func(hmenu, flags, x, y, hwnd, lptpm)
    };

    let armed = take_armed_fallback();
    if !should_intercept() {
        return call_original();
    }

    let has_tpm_sysmenu = (flags & TPM_SYSMENU) != 0;
    let is_sysmenu = has_tpm_sysmenu
        || (!hmenu.is_invalid() && unsafe { GetSystemMenu(hwnd, false) } == hmenu);

    let in_explorer = crate::is_explorer();
    let owner_class = window_class_name(hwnd);
    let in_defview = !in_explorer && find_defview_ancestor(hwnd).is_some();
    let in_file_dialog_sysmenu = is_sysmenu && !in_explorer && is_file_dialog_window(hwnd);
    let in_tray_or_winx = in_explorer && is_tray_or_winx_owner(hwnd, &owner_class);
    let in_edit_box = in_explorer
        && !is_sysmenu
        && crate::edit_box_menus_enabled()
        && is_edit_box_class(&owner_class);
    if !should_intercept_owner(
        in_explorer,
        is_sysmenu,
        armed,
        in_defview,
        in_file_dialog_sysmenu,
        &owner_class,
        in_tray_or_winx,
        in_edit_box,
    ) {
        trace(&format!(
            "TrackPopupMenuEx skipped explorer={in_explorer} class={owner_class} armed={armed} sysmenu={is_sysmenu} in_defview={in_defview} flags=0x{flags:X}"
        ));
        return call_original();
    }
    if !in_tray_or_winx && !in_edit_box {
        ensure_defview_subclassed(Some(hwnd));
    }

    let notify = (flags & TPM_NONOTIFY.0) == 0;
    let is_shell_menu = !is_sysmenu && !in_tray_or_winx && !in_edit_box;
    let result = std::panic::catch_unwind(|| {
        query_hmenu_popup(
            hwnd,
            hmenu,
            x,
            y,
            is_sysmenu,
            is_shell_menu,
            in_edit_box,
            notify,
            &owner_class,
            armed,
            flags,
        )
    })
    .ok()
    .flatten();

    let Some(resp) = result else {
        return call_original();
    };

    if (flags & TPM_RETURNCMD.0) != 0 {
        resp.selected_id as i32
    } else {
        if resp.selected_id != 0 {
            let msg = if is_sysmenu {
                WM_SYSCOMMAND
            } else {
                WM_COMMAND
            };
            let _ = unsafe {
                PostMessageW(
                    Some(hwnd),
                    msg,
                    WPARAM(resp.selected_id as usize),
                    LPARAM(0),
                )
            };
        }
        1
    }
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

fn hbitmap_to_ico_dc(hdc: HDC, hbmp: HBITMAP) -> Option<Vec<u8>> {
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
            biHeight: h as i32,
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

unsafe fn read_hmenu(
    hmenu: HMENU,
    depth: usize,
    budget: &mut usize,
    init_hwnd: Option<HWND>,
) -> Vec<MenuEntry> {
    let dc = ScreenDc::acquire();
    unsafe { read_hmenu_with_dc(hmenu, depth, budget, init_hwnd, dc.0) }
}

unsafe fn read_hmenu_with_dc(
    hmenu: HMENU,
    depth: usize,
    budget: &mut usize,
    init_hwnd: Option<HWND>,
    hdc: HDC,
) -> Vec<MenuEntry> {
    if hmenu.is_invalid() || depth > MAX_MENU_DEPTH || *budget == 0 {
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
            continue;
        }

        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(MenuEntry::Separator);
            continue;
        }

        let raw_label = if info.cch == 0 {
            String::new()
        } else if (info.cch as usize) < stack_buf.len() - 1 {
            String::from_utf16_lossy(&stack_buf[..info.cch as usize])
        } else {
            // Label hit the 128-unit stack buffer limit; re-query exact length once.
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

        let (label, shortcut, mnemonic) = parse_menu_label(&raw_label);
        if label.is_empty() {
            // Skip owner-drawn blank entries in v0.1 rather than showing empty rows.
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let radio = (info.fType & MFT_RADIOCHECK) == MFT_RADIOCHECK;
        let icon = hbitmap_to_ico_dc(hdc, info.hbmpItem)
            .or_else(|| (!checked).then(|| hbitmap_to_ico_dc(hdc, info.hbmpUnchecked)).flatten())
            .map(MenuIcon::Ico);
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            if depth < MAX_MENU_DEPTH
                && let Some(owner) = init_hwnd
            {
                let before = unsafe { GetMenuItemCount(Some(info.hSubMenu)) };
                let _ = unsafe {
                    SendMessageW(
                        owner,
                        WM_INITMENUPOPUP,
                        Some(WPARAM(info.hSubMenu.0 as usize)),
                        Some(LPARAM(pos as isize)),
                    )
                };
                let after = unsafe { GetMenuItemCount(Some(info.hSubMenu)) };
                if before > 0 && after <= 0 {
                    continue;
                }
            }
            let children =
                unsafe { read_hmenu_with_dc(info.hSubMenu, depth + 1, budget, init_hwnd, hdc) };
            out.push(MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            });
        } else {
            out.push(MenuEntry::Item {
                id: info.wID,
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

    out
}

fn open_pipe_with_flags(flags: FILE_FLAGS_AND_ATTRIBUTES) -> Option<HANDLE> {
    let pipe_name = wide_null(PIPE_NAME);
    for attempt in 0..2 {
        match unsafe {
            CreateFileW(
                PCWSTR(pipe_name.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                flags,
                None,
            )
        } {
            Ok(h) => return Some(h),
            Err(e) if attempt == 0 && e.code() == ERROR_PIPE_BUSY.to_hresult() => {
                // Retry once during standby pipe-instance handoff so InstantMenu isn't dropped
                // into the slower TrackPopupMenuEx ShowMenu fallback.
                let _ = unsafe { WaitNamedPipeW(PCWSTR(pipe_name.as_ptr()), 50) };
            }
            Err(_) => break,
        }
    }
    invalidate_intercept_cache();
    None
}

fn open_pipe() -> Option<HANDLE> {
    open_pipe_with_flags(FILE_FLAGS_AND_ATTRIBUTES(0))
}

fn open_pipe_overlapped() -> Option<HANDLE> {
    open_pipe_with_flags(FILE_FLAG_OVERLAPPED)
}

fn allow_pipe_server_foreground(handle: HANDLE) {
    let mut server_pid: u32 = 0;
    if unsafe { GetNamedPipeServerProcessId(handle, &raw mut server_pid) }.is_ok() && server_pid != 0
    {
        let _ = unsafe { AllowSetForegroundWindow(server_pid) };
    } else {
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }
}

fn send_pre_show(msg: &PipeMessage) -> Option<()> {
    let payload = serde_json::to_vec(msg).ok()?;
    let handle = open_pipe()?;
    let _guard = HandleGuard(handle);
    write_frame(handle, &payload)
}

fn send_instant_menu(msg: &PipeMessage) -> Option<()> {
    let payload = serde_json::to_vec(msg).ok()?;
    let handle = open_pipe()?;
    let _guard = HandleGuard(handle);
    allow_pipe_server_foreground(handle);
    write_frame(handle, &payload)
}

fn request_gpui_menu(msg: &PipeMessage) -> Option<MenuResponse> {
    let payload = serde_json::to_vec(msg).ok()?;
    let handle = open_pipe_overlapped()?;
    let _guard = HandleGuard(handle);
    let event = unsafe { CreateEventW(None, true, false, None) }.ok()?;
    let _event_guard = HandleGuard(event);

    // Let lynx-menu.exe bring its popup window to the foreground for keyboard focus & outside-click dismiss.
    allow_pipe_server_foreground(handle);

    write_frame_overlapped(handle, event, &payload)?;
    let resp_bytes = read_frame_overlapped(handle, event)?;
    serde_json::from_slice(&resp_bytes).ok()
}

fn wait_overlapped_pumping(handle: HANDLE, event: HANDLE, ov: &OVERLAPPED) -> Option<u32> {
    let handles = [event];
    let wake_mask = QS_PAINT | QS_SENDMESSAGE;
    loop {
        // MWMO_INPUTAVAILABLE ensures already-queued DWM/paint messages wake immediately instead
        // of freezing Explorer (white title bar) until a new click arrives.
        let wait = unsafe {
            MsgWaitForMultipleObjectsEx(Some(&handles), INFINITE, wake_mask, MWMO_INPUTAVAILABLE)
        };
        if wait == WAIT_OBJECT_0 {
            let mut transferred = 0u32;
            unsafe { GetOverlappedResult(handle, ov, &raw mut transferred, false) }.ok()?;
            return Some(transferred);
        }
        if wait.0 == WAIT_OBJECT_0.0 + 1 {
            // Service inter-thread sent messages (including DWM's WM_NULL hung check and
            // WM_NCACTIVATE) and paint messages without dispatching clicks or keys that
            // could re-enter this hook behind the open popup.
            let mut msg = MSG::default();
            let _ = unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE) };
            let mut pumped = 0;
            while pumped < 16 {
                if !unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE | PM_QS_PAINT) }
                    .as_bool()
                {
                    break;
                }
                unsafe { DispatchMessageW(&msg) };
                pumped += 1;
            }
            if pumped == 16 && unsafe { WaitForSingleObject(event, 1) } == WAIT_OBJECT_0 {
                let mut transferred = 0u32;
                unsafe { GetOverlappedResult(handle, ov, &raw mut transferred, false) }.ok()?;
                return Some(transferred);
            }
            continue;
        }
        // Cancel pending I/O and wait for completion before `ov` and its buffer leave the stack.
        let _ = unsafe { CancelIoEx(handle, Some(ov)) };
        let _ = unsafe { WaitForSingleObject(event, 100) };
        return None;
    }
}

fn write_frame_overlapped(handle: HANDLE, event: HANDLE, payload: &[u8]) -> Option<()> {
    let len = u32::try_from(payload.len()).ok()?.to_le_bytes();
    write_all_overlapped(handle, event, &len)?;
    write_all_overlapped(handle, event, payload)
}

fn write_all_overlapped(handle: HANDLE, event: HANDLE, mut buf: &[u8]) -> Option<()> {
    while !buf.is_empty() {
        let _ = unsafe { ResetEvent(event) };
        let mut ov = OVERLAPPED {
            hEvent: event,
            ..Default::default()
        };
        let mut written = 0u32;
        let res = unsafe { WriteFile(handle, Some(buf), Some(&raw mut written), Some(&raw mut ov)) };
        let transferred = match res {
            Ok(()) => {
                let mut done = 0u32;
                if unsafe { GetOverlappedResult(handle, &ov, &raw mut done, false) }.is_ok() {
                    done
                } else {
                    written
                }
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                wait_overlapped_pumping(handle, event, &ov)?
            }
            Err(_) => return None,
        };
        if transferred == 0 {
            return None;
        }
        buf = &buf[transferred as usize..];
    }
    Some(())
}

fn read_frame_overlapped(handle: HANDLE, event: HANDLE) -> Option<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    read_exact_overlapped(handle, event, &mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > 4 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; len];
    read_exact_overlapped(handle, event, &mut buf)?;
    Some(buf)
}

fn read_exact_overlapped(handle: HANDLE, event: HANDLE, mut buf: &mut [u8]) -> Option<()> {
    while !buf.is_empty() {
        let _ = unsafe { ResetEvent(event) };
        let mut ov = OVERLAPPED {
            hEvent: event,
            ..Default::default()
        };
        let mut read = 0u32;
        let res = unsafe { ReadFile(handle, Some(buf), Some(&raw mut read), Some(&raw mut ov)) };
        let transferred = match res {
            Ok(()) => {
                let mut done = 0u32;
                if unsafe { GetOverlappedResult(handle, &ov, &raw mut done, false) }.is_ok() {
                    done
                } else {
                    read
                }
            }
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                wait_overlapped_pumping(handle, event, &ov)?
            }
            Err(_) => return None,
        };
        if transferred == 0 {
            return None;
        }
        buf = &mut buf[transferred as usize..];
    }
    Some(())
}

fn write_frame(handle: HANDLE, payload: &[u8]) -> Option<()> {
    let len = u32::try_from(payload.len()).ok()?.to_le_bytes();
    write_all(handle, &len)?;
    write_all(handle, payload)
}

fn write_all(handle: HANDLE, mut buf: &[u8]) -> Option<()> {
    while !buf.is_empty() {
        let mut written = 0u32;
        unsafe { WriteFile(handle, Some(buf), Some(&raw mut written), None) }.ok()?;
        if written == 0 {
            return None;
        }
        buf = &buf[written as usize..];
    }
    Some(())
}

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, MF_POPUP, MF_STRING, MFT_OWNERDRAW,
        SetMenuItemInfoW,
    };
    use windows::core::w;

    #[test]
    fn overlapped_pipe_roundtrip_and_disconnect() {
        use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let name = format!(r"\\.\pipe\LynxMenuHookTest_{}", std::process::id());
        let wname = wide_null(&name);
        let server = unsafe {
            CreateNamedPipeW(
                PCWSTR(wname.as_ptr()),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                4096,
                4096,
                0,
                None,
            )
        };
        assert!(!server.is_invalid());
        let server_raw = server.0 as usize;
        let t = std::thread::spawn(move || {
            let srv = HANDLE(server_raw as *mut _);
            let _g = HandleGuard(srv);
            let _ = unsafe { ConnectNamedPipe(srv, None) };
            let mut len_buf = [0u8; 4];
            let mut read = 0u32;
            let _ = unsafe { ReadFile(srv, Some(&mut len_buf), Some(&raw mut read), None) };
            let len = u32::from_le_bytes(len_buf) as usize;
            let mut req = vec![0u8; len];
            let _ = unsafe { ReadFile(srv, Some(&mut req), Some(&raw mut read), None) };
            assert_eq!(req, b"ping");
            std::thread::sleep(std::time::Duration::from_millis(30));
            let _ = write_frame(srv, b"pong");
        });

        let client = unsafe {
            CreateFileW(
                PCWSTR(wname.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
        }
        .expect("connect test pipe");
        let _cg = HandleGuard(client);
        let event = unsafe { CreateEventW(None, true, false, None) }.expect("event");
        let _eg = HandleGuard(event);

        assert!(write_frame_overlapped(client, event, b"ping").is_some());
        assert_eq!(
            read_frame_overlapped(client, event).as_deref(),
            Some(b"pong".as_slice())
        );
        t.join().unwrap();
        assert!(read_frame_overlapped(client, event).is_none());
    }

    #[test]
    fn non_explorer_only_intercepts_defview_and_file_dialog_sysmenu() {
        assert!(should_intercept_owner(
            false,
            false,
            false,
            true,
            false,
            "SHELLDLL_DefView",
            false,
            false
        ));
        assert!(should_intercept_owner(
            false,
            false,
            true,
            true,
            false,
            "DirectUIHWND",
            false,
            false
        ));
        assert!(should_intercept_owner(
            false,
            true,
            false,
            false,
            true,
            "#32770",
            false,
            false
        ));
        // Reject app's own SysListView32, Edit, non-file-dialog system menus, and #32770 body menus even when armed.
        assert!(!should_intercept_owner(
            false,
            true,
            true,
            true,
            false,
            "Notepad",
            false,
            false
        ));
        assert!(!should_intercept_owner(
            false,
            false,
            true,
            false,
            false,
            "SysListView32",
            false,
            false
        ));
        assert!(!should_intercept_owner(
            false,
            false,
            true,
            false,
            false,
            "#32770",
            false,
            false
        ));
        assert!(!should_intercept_owner(
            false,
            false,
            false,
            false,
            false,
            "Edit",
            false,
            false
        ));
        assert!(!should_intercept_owner(
            false,
            false,
            false,
            false,
            false,
            "Edit",
            false,
            true
        ));

        // Explorer keeps existing behavior including system menus, view classes, and tray/Win+X owners.
        assert!(should_intercept_owner(
            true,
            true,
            false,
            false,
            false,
            "CabinetWClass",
            false,
            false
        ));
        assert!(should_intercept_owner(
            true,
            false,
            true,
            false,
            false,
            "#32770",
            false,
            false
        ));
        assert!(should_intercept_owner(
            true,
            false,
            false,
            false,
            false,
            "SysListView32",
            false,
            false
        ));
        assert!(!should_intercept_owner(
            true,
            false,
            false,
            false,
            false,
            "Edit",
            false,
            false
        ));
        for cls in ["Edit", "SearchEditBoxFakeWindow"] {
            assert!(is_edit_box_class(cls), "expected edit box match for {cls}");
            assert!(!should_intercept_owner(
                true,
                false,
                false,
                false,
                false,
                cls,
                false,
                false
            ));
            assert!(should_intercept_owner(
                true,
                false,
                false,
                false,
                false,
                cls,
                false,
                true
            ));
        }

        for cls in [
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "TrayNotifyWnd",
            "NotifyIconOverflowWindow",
            "SystemTray_Main",
            "LauncherTipWnd",
        ] {
            assert!(is_tray_or_winx_class(cls), "expected tray/Win+X match for {cls}");
            assert!(should_intercept_owner(
                true,
                false,
                false,
                false,
                false,
                cls,
                true,
                false
            ));
        }
    }

    #[test]
    fn read_hmenu_reads_owner_drawn_items_preserving_strings() {
        unsafe {
            let root = CreatePopupMenu().expect("create root menu");
            AppendMenuW(root, MF_STRING, 301, w!("Task Manager")).expect("append item");
            let info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE,
                fType: MFT_OWNERDRAW,
                ..Default::default()
            };
            SetMenuItemInfoW(root, 0, true, &raw const info).expect("mark ownerdraw");

            let mut budget = MAX_MENU_ITEMS;
            let entries = read_hmenu(root, 0, &mut budget, None);
            let _ = DestroyMenu(root);

            assert_eq!(entries.len(), 1);
            assert!(matches!(
                &entries[0],
                MenuEntry::Item { id: 301, label, .. } if label == "Task Manager"
            ));
        }
    }

    #[test]
    fn read_hmenu_reads_items_and_submenus() {
        unsafe {
            let root = CreatePopupMenu().expect("create root menu");
            let sub = CreatePopupMenu().expect("create submenu");
            AppendMenuW(sub, MF_STRING, 201, w!("Large icons")).expect("append sub item");
            AppendMenuW(root, MF_STRING, 101, w!("&Select")).expect("append root item");
            AppendMenuW(root, MF_POPUP, sub.0 as usize, w!("&View")).expect("append submenu");

            let mut budget = MAX_MENU_ITEMS;
            let entries = read_hmenu(root, 0, &mut budget, None);
            let _ = DestroyMenu(root);

            assert_eq!(entries.len(), 2);
            assert!(matches!(
                &entries[0],
                MenuEntry::Item { id: 101, label, .. } if label == "Select"
            ));
            assert!(matches!(
                &entries[1],
                MenuEntry::Submenu { label, children, .. }
                    if label == "View" && children.len() == 1
            ));
        }
    }

    #[test]
    fn sync_sysmenu_states_matches_normal_and_maximized_windows() {
        let make = |id: u32| MenuEntry::Item {
            id,
            label: format!("cmd-{id}"),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        };
        let style = WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;

        let mut normal = vec![
            make(SC_RESTORE),
            make(SC_MOVE),
            make(SC_SIZE),
            make(SC_MINIMIZE),
            make(SC_MAXIMIZE),
        ];
        sync_sysmenu_item_states(&mut normal, false, false, style);
        let flags: Vec<bool> = normal
            .iter()
            .map(|e| matches!(e, MenuEntry::Item { disabled: true, .. }))
            .collect();
        assert_eq!(flags, vec![true, false, false, false, false]);

        let mut max = vec![
            make(SC_RESTORE),
            make(SC_MOVE),
            make(SC_SIZE),
            make(SC_MINIMIZE),
            make(SC_MAXIMIZE),
        ];
        sync_sysmenu_item_states(&mut max, true, false, style);
        let max_flags: Vec<bool> = max
            .iter()
            .map(|e| matches!(e, MenuEntry::Item { disabled: true, .. }))
            .collect();
        assert_eq!(max_flags, vec![false, true, true, false, true]);
    }

    #[test]
    fn clear_ctrl_key_bits_leaves_shift_and_toggle_bits_intact() {
        let mut state = [0u8; 256];
        state[usize::from(VK_CONTROL.0)] = 0x81;
        state[usize::from(VK_LCONTROL.0)] = 0x80;
        state[usize::from(VK_RCONTROL.0)] = 0x81;
        state[usize::from(VK_SHIFT.0)] = 0x80;

        clear_ctrl_key_bits(&mut state);

        assert_eq!(state[usize::from(VK_CONTROL.0)], 0x01);
        assert_eq!(state[usize::from(VK_LCONTROL.0)], 0x00);
        assert_eq!(state[usize::from(VK_RCONTROL.0)], 0x01);
        assert_eq!(state[usize::from(VK_SHIFT.0)], 0x80);
    }
}
