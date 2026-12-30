mod iat;
mod menu_hook;

use std::ffi::c_void;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use lynxmenu_protocol::{
    PIPE_NAME, REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE, REG_EDIT_BOX_MENU_VALUE, REG_ENABLED_VALUE,
    REG_TASKBAR_HOVER_PREVIEW_VALUE,
};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, E_NOTIMPL, HINSTANCE, HMODULE, LPARAM, LRESULT, S_FALSE, S_OK,
    WPARAM,
};
use windows::Win32::System::LibraryLoader::{
    DisableThreadLibraryCalls, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleFileNameW, GetModuleHandleExW,
};
use windows::Win32::System::Pipes::WaitNamedPipeW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{CWPSTRUCT, CallNextHookEx, WM_NULL};
use windows::core::{BOOL, GUID, HRESULT, PCWSTR};

/// `{E7A9C310-5F42-4B8E-9C1A-7B2D4E8F1A01}` — LynxMenu's own ContextMenuHandler CLSID.
pub const CLSID_LYNXMENU_HANDLER: GUID =
    GUID::from_u128(0xE7A9C310_5F42_4B8E_9C1A_7B2D4E8F1A01);

static IN_EXPLORER: AtomicBool = AtomicBool::new(false);
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
/// Short-lived cache packing `(timestamp_ms << 4) | (hover_preview << 3) | (edit_box << 2) | (debug_log << 1) | intercept_ready`
/// so a single right-click doesn't repeat Registry + WaitNamedPipeW across 4-5 hook entrypoints.
static INTERCEPT_CACHE: AtomicU64 = AtomicU64::new(0);
const INTERCEPT_CACHE_TTL_MS: u64 = 200;

pub(crate) fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const MAX_TRACE_LOG_BYTES: u64 = 5 * 1024 * 1024;

fn write_trace_line(msg: &str) {
    let path = std::env::temp_dir().join("lynxmenu_hook.log");
    write_trace_line_to(&path, msg, MAX_TRACE_LOG_BYTES);
}

fn write_trace_line_to(path: &Path, msg: &str, max_bytes: u64) {
    if let Ok(meta) = std::fs::metadata(path)
        && meta.len() >= max_bytes
    {
        let backup = path.with_extension("log.old");
        let _ = std::fs::remove_file(&backup);
        if std::fs::rename(path, &backup).is_err() {
            let _ = std::fs::OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(path);
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let pid = std::process::id();
        let ms = unsafe { GetTickCount64() };
        let _ = writeln!(f, "[{ms} pid={pid}] {msg}");
    }
}

/// Lifecycle trace (ATTACH/DETACH); runs once per Explorer process.
pub(crate) fn trace_lifecycle(msg: &str) {
    write_trace_line(msg);
}

/// Hot-path trace; skipped unless `HKCU\Software\LynxMenu\DebugLog == 1` to avoid disk I/O.
pub(crate) fn trace(msg: &str) {
    if (INTERCEPT_CACHE.load(Ordering::Relaxed) & 0b10) != 0 {
        write_trace_line(msg);
    }
}

/// Returns true when optional Explorer inline Edit / Search box menu interception is enabled.
pub(crate) fn edit_box_menus_enabled() -> bool {
    (INTERCEPT_CACHE.load(Ordering::Relaxed) & 0b100) != 0
}

pub(crate) fn invalidate_intercept_cache() {
    INTERCEPT_CACHE.store(0, Ordering::Relaxed);
}

fn current_process_path() -> String {
    let mut buf = [0u16; 512];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len])
}

pub(crate) fn is_explorer() -> bool {
    IN_EXPLORER.load(Ordering::Relaxed)
}

/// Returns true when the hook is installed, LynxMenu is enabled in HKCU, and the daemon pipe is alive.
pub(crate) fn is_intercept_ready() -> bool {
    if !HOOK_INSTALLED.load(Ordering::Relaxed) {
        return false;
    }

    let now = unsafe { GetTickCount64() };
    let cached = INTERCEPT_CACHE.load(Ordering::Relaxed);
    let cached_ts = cached >> 4;
    if cached_ts != 0 && now.saturating_sub(cached_ts) <= INTERCEPT_CACHE_TTL_MS {
        return (cached & 1) != 0;
    }

    let enabled = read_hkcu_dword(REG_CONFIG_KEY, REG_ENABLED_VALUE) != 0;
    let ready = enabled && is_daemon_pipe_available();
    let debug = read_hkcu_dword(REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE) != 0;
    let edit_box = read_hkcu_dword(REG_CONFIG_KEY, REG_EDIT_BOX_MENU_VALUE) != 0;
    let hover_preview = read_hkcu_dword(REG_CONFIG_KEY, REG_TASKBAR_HOVER_PREVIEW_VALUE) != 0;
    let packed = (now.max(1) << 4)
        | (u64::from(hover_preview) << 3)
        | (u64::from(edit_box) << 2)
        | (u64::from(debug) << 1)
        | u64::from(ready);
    INTERCEPT_CACHE.store(packed, Ordering::Relaxed);
    ready
}

/// Returns true when Windows 11's native taskbar hover flyout should be suppressed in-process.
/// Fails open when Ctrl is held, during left-button drag-and-drop, when disabled, or if the
/// LynxMenu daemon is not running.
pub(crate) fn should_suppress_hover_flyout() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON;
    if unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) } < 0
        || unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } < 0
    {
        return false;
    }
    if !is_intercept_ready() {
        return false;
    }
    (INTERCEPT_CACHE.load(Ordering::Relaxed) & 0b1000) != 0
}

/// Returns true only when the hook is installed, LynxMenu is enabled in HKCU, Ctrl is not held,
/// and the GPUI daemon pipe is alive.
pub(crate) fn should_intercept() -> bool {
    // Hold Ctrl while right-clicking to temporarily bypass LynxMenu and show Windows' menu.
    if unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) } < 0 {
        return false;
    }
    is_intercept_ready()
}

fn read_hkcu_dword(subkey_str: &str, value_str: &str) -> u32 {
    let subkey = wide_null(subkey_str);
    let value = wide_null(value_str);
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    let err = unsafe {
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
    if err.is_ok() { data } else { 0 }
}

fn is_daemon_pipe_available() -> bool {
    let pipe = wide_null(PIPE_NAME);
    // 1ms non-blocking probe: returns immediately when server is not running (`ERROR_FILE_NOT_FOUND`).
    unsafe { WaitNamedPipeW(PCWSTR(pipe.as_ptr()), 1) }.as_bool()
}

fn pin_self() {
    let mut pinned = HMODULE::default();
    let _ = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
            PCWSTR((pin_self as *const ()).cast()),
            &raw mut pinned,
        )
    };
}

#[unsafe(no_mangle)]
pub extern "system" fn DllMain(
    hinst: HINSTANCE,
    reason: u32,
    _reserved: *mut c_void,
) -> BOOL {
    let _ = std::panic::catch_unwind(|| match reason {
        DLL_PROCESS_ATTACH => {
            let _ = unsafe { DisableThreadLibraryCalls(hinst.into()) };
            let proc_path = current_process_path();
            let lower = proc_path.to_ascii_lowercase();
            // Never hook LynxMenu's own process or unit test binaries (they call QueryContextMenu).
            let exe_name = lower.rsplit('\\').next().unwrap_or("");
            if exe_name == "lynx-menu.exe" || exe_name.starts_with("lynx_menu-") {
                return;
            }
            let is_exp = lower.ends_with("\\explorer.exe");
            IN_EXPLORER.store(is_exp, Ordering::Relaxed);
            let ok = unsafe { iat::install(menu_hook::hooked_track_popup_menu_ex as *const c_void) };
            let (qs_ok, cci_ok) = if ok {
                unsafe {
                    iat::install_shell_hooks(
                        menu_hook::hooked_iunknown_query_service as *const c_void,
                        menu_hook::hooked_co_create_instance as *const c_void,
                    )
                }
            } else {
                (false, false)
            };
            HOOK_INSTALLED.store(ok, Ordering::Relaxed);
            if ok {
                pin_self();
            }
            if is_exp || read_hkcu_dword(REG_CONFIG_KEY, REG_DEBUG_LOG_VALUE) != 0 {
                trace_lifecycle(&format!(
                    "ATTACH proc={proc_path} explorer={is_exp} iat_ok={ok} qs_ok={qs_ok} cci_ok={cci_ok}"
                ));
            }
        }
        DLL_PROCESS_DETACH => {
            if HOOK_INSTALLED.swap(false, Ordering::SeqCst) {
                unsafe { iat::uninstall() };
                trace_lifecycle("DETACH unhooked");
            }
        }
        _ => {}
    });
    BOOL(1)
}

/// Called by Explorer right as it builds a file/folder/desktop context menu.
///
/// We arm the process-wide fallback timestamp (when LynxMenu is enabled), trigger an early
/// `PreShow` if not already sent, and return `E_NOTIMPL` so Explorer adds no extra items,
/// finishes building `HMENU`, and calls `TrackPopupMenuEx` — where our IAT hook intercepts it.
#[unsafe(no_mangle)]
extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    _riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if !ppv.is_null() {
        unsafe { *ppv = std::ptr::null_mut() };
    }
    if rclsid.is_null() {
        return CLASS_E_CLASSNOTAVAILABLE;
    }

    std::panic::catch_unwind(|| unsafe {
        if *rclsid != CLSID_LYNXMENU_HANDLER {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let intercept = should_intercept();
        let in_exp = is_explorer();
        if intercept {
            if in_exp {
                menu_hook::ensure_defview_subclassed(None);
            }
            menu_hook::arm_fallback();
            // Never fire PreShow inside explorer.exe: Win11 calls DllGetClassObject on left-clicks
            // and selection changes for its command bar, and WM_CONTEXTMENU already opens instantly.
            if !in_exp {
                menu_hook::maybe_send_pre_show(true);
            }
        }
        trace(&format!("DllGetClassObject explorer={in_exp} intercept={intercept}"));
        E_NOTIMPL
    })
    .unwrap_or(E_NOTIMPL)
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    // Keep loaded inside explorer.exe while the IAT hook points into this DLL.
    if HOOK_INSTALLED.load(Ordering::Relaxed) {
        S_FALSE
    } else {
        S_OK
    }
}

/// Thread-scoped `WH_CALLWNDPROC` callback invoked briefly by `lynx-menu.exe` to preload
/// `lynxmenu_hook.dll` into `explorer.exe` and attach window subclasses without a right-click.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn LynxMenuWndHook(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam.0 != 0 && HOOK_INSTALLED.load(Ordering::Relaxed) {
        let cwp = unsafe { &*(lparam.0 as *const CWPSTRUCT) };
        if cwp.message == WM_NULL {
            let _ = std::panic::catch_unwind(|| {
                if is_explorer() {
                    menu_hook::subclass_explorer_window(cwp.hwnd);
                } else {
                    menu_hook::ensure_sysmenu_subclassed(Some(cwp.hwnd));
                }
            });
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::write_trace_line_to;

    #[test]
    fn trace_log_rotates_once_it_reaches_cap() {
        let dir = std::env::temp_dir().join(format!("lynxmenu-log-cap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("lynxmenu_hook.log");
        let backup = dir.join("lynxmenu_hook.log.old");

        write_trace_line_to(&log, "first line long enough to trigger rotation", 32);
        assert!(log.exists());
        assert!(!backup.exists());

        write_trace_line_to(&log, "second line after rotation", 32);
        assert!(backup.exists(), "previous log should rotate to .log.old");
        let active = std::fs::read_to_string(&log).unwrap();
        let old = std::fs::read_to_string(&backup).unwrap();
        assert!(active.contains("second line after rotation"));
        assert!(!active.contains("first line"));
        assert!(old.contains("first line"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
