use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};

use rustclick_protocol::{
    MenuEntry, MenuRequest, MenuResponse, PIPE_NAME, clean_menu_label, tidy_entries,
};
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING, ReadFile, WriteFile,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, GetClassNameW, GetMenuItemCount, GetMenuItemInfoW, HMENU,
    MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED, MFS_GRAYED, MFT_SEPARATOR, MIIM_FTYPE, MIIM_ID,
    MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, PostMessageW, TPM_RETURNCMD, TPMPARAMS, WM_COMMAND,
};
use windows::core::{PCWSTR, PWSTR};

use crate::{iat, should_intercept, trace, wide_null};

type TrackPopupMenuExFn =
    unsafe extern "system" fn(HMENU, u32, i32, i32, HWND, *const TPMPARAMS) -> i32;

const FALLBACK_WINDOW_MS: u64 = 3000;
const MAX_MENU_DEPTH: usize = 3;
const MAX_MENU_ITEMS: usize = 250;
const TPM_SYSMENU: u32 = 0x0200;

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

    if (flags & TPM_SYSMENU) != 0 {
        return call_original();
    }

    let armed = take_armed_fallback();
    if !should_intercept() {
        return call_original();
    }

    let owner_class = window_class_name(hwnd);
    if !armed && !is_explorer_context_owner(&owner_class) {
        trace(&format!(
            "TrackPopupMenuEx skipped class={owner_class} armed=false flags=0x{flags:X}"
        ));
        return call_original();
    }

    let result = std::panic::catch_unwind(|| {
        let mut budget = MAX_MENU_ITEMS;
        let items = tidy_entries(unsafe { read_hmenu(hmenu, 0, &mut budget) });
        trace(&format!(
            "TrackPopupMenuEx intercepted class={owner_class} armed={armed} at ({x},{y}) flags=0x{flags:X} items={}",
            items.len()
        ));
        if items.is_empty() {
            return None;
        }

        let req = MenuRequest { x, y, items };
        let resp = request_gpui_menu(&req);
        trace(&format!("TrackPopupMenuEx pipe_resp={resp:?}"));
        resp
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
            let _ = unsafe {
                PostMessageW(
                    Some(hwnd),
                    WM_COMMAND,
                    WPARAM(resp.selected_id as usize),
                    LPARAM(0),
                )
            };
        }
        1
    }
}

unsafe fn read_hmenu(hmenu: HMENU, depth: usize, budget: &mut usize) -> Vec<MenuEntry> {
    if hmenu.is_invalid() || depth > MAX_MENU_DEPTH || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_err() {
            continue;
        }

        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(MenuEntry::Separator);
            continue;
        }

        let raw_label = if info.cch > 0 {
            let mut buf = vec![0u16; info.cch as usize + 1];
            info.dwTypeData = PWSTR(buf.as_mut_ptr());
            info.cch = buf.len() as u32;
            info.fMask = MIIM_STRING;
            if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_ok() {
                String::from_utf16_lossy(&buf[..info.cch as usize])
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let (label, shortcut) = clean_menu_label(&raw_label);
        if label.is_empty() {
            // Skip owner-drawn blank entries in v0.1 rather than showing empty rows.
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            let children = unsafe { read_hmenu(info.hSubMenu, depth + 1, budget) };
            out.push(MenuEntry::Submenu {
                label,
                disabled,
                children,
            });
        } else {
            out.push(MenuEntry::Item {
                id: info.wID,
                label,
                shortcut,
                disabled,
                checked,
            });
        }
    }

    out
}

fn request_gpui_menu(req: &MenuRequest) -> Option<MenuResponse> {
    let payload = serde_json::to_vec(req).ok()?;
    let pipe_name = wide_null(PIPE_NAME);

    let handle = unsafe {
        CreateFileW(
            PCWSTR(pipe_name.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;

    let _guard = HandleGuard(handle);

    // Let rust-click.exe bring its popup window to the foreground for keyboard focus & outside-click dismiss.
    let mut server_pid: u32 = 0;
    if unsafe { GetNamedPipeServerProcessId(handle, &raw mut server_pid) }.is_ok() && server_pid != 0
    {
        let _ = unsafe { AllowSetForegroundWindow(server_pid) };
    } else {
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    }

    write_frame(handle, &payload)?;
    let resp_bytes = read_frame(handle)?;
    serde_json::from_slice(&resp_bytes).ok()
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

fn read_frame(handle: HANDLE) -> Option<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    read_exact(handle, &mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > 4 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; len];
    read_exact(handle, &mut buf)?;
    Some(buf)
}

fn read_exact(handle: HANDLE, mut buf: &mut [u8]) -> Option<()> {
    while !buf.is_empty() {
        let mut read = 0u32;
        unsafe { ReadFile(handle, Some(buf), Some(&raw mut read), None) }.ok()?;
        if read == 0 {
            return None;
        }
        buf = &mut buf[read as usize..];
    }
    Some(())
}

struct HandleGuard(HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
