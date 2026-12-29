use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

use lynxmenu_protocol::{MenuRequest, MenuResponse, PipeMessage, TPM_ALIGN_MASK, tidy_entries};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, POINT, REGDB_E_CLASSNOTREG, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Input::KeyboardAndMouse::GetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetCursorPos, GetSystemMenu, GetWindowLongW, HMENU, IsIconic, IsZoomed,
    PostMessageW, SendMessageW, TPM_NONOTIFY, TPM_RETURNCMD, TPMPARAMS, WM_COMMAND, WM_INITMENU,
    WM_INITMENUPOPUP, WM_SYSCOMMAND,
};
use windows::core::{GUID, HRESULT};

use crate::{iat, should_intercept, trace};

mod hmenu;
mod pipe;
mod subclass;
#[cfg(test)]
mod tests;

use hmenu::{read_hmenu, sync_sysmenu_item_states};
use pipe::{request_gpui_menu, send_pre_show};
pub use subclass::{ensure_defview_subclassed, ensure_sysmenu_subclassed, subclass_explorer_window};
use subclass::{
    cursor_over_explorer_view, find_defview_ancestor, is_edit_box_class, is_explorer_context_owner,
    is_file_dialog_window, is_tray_or_winx_owner, window_class_name,
};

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

const FALLBACK_WINDOW_MS: u64 = 3000;
const PRESHOW_DEDUP_MS: u64 = 300;
pub(super) const MAX_MENU_DEPTH: usize = 3;
pub(super) const MAX_MENU_ITEMS: usize = 250;
const TPM_SYSMENU: u32 = 0x0200;

pub(super) static MENU_SEQ: AtomicU64 = AtomicU64::new(0);
static LAST_PRESHOW_MS: AtomicU64 = AtomicU64::new(0);
static PENDING_SEQ: AtomicU64 = AtomicU64::new(0);
static PENDING_SEQ_MS: AtomicU64 = AtomicU64::new(0);

/// Process-wide timestamp (ms) set when Explorer queries our ContextMenuHandler, so our
/// `TrackPopupMenuEx` hook intercepts that menu even if `QueryContextMenu` ran on another thread.
static ARMED_AT_MS: AtomicU64 = AtomicU64::new(0);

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

#[allow(clippy::too_many_arguments)]
pub(super) fn query_hmenu_popup(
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
