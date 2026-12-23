use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    FindWindowW, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId, HICON,
    IMAGE_ICON, LR_SHARED, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SPI_SETWORKAREA, SetForegroundWindow,
    TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_RBUTTONUP, WM_SETTINGCHANGE, WNDCLASSW,
    WS_OVERLAPPED,
};
use windows::core::PCWSTR;

const TRAY_WINDOW_CLASS: &str = "LynxMenuTrayWindow";
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const WM_UPDATE_TRAY: u32 = WM_APP + 2;
const WM_SHOW_WINDOW: u32 = WM_APP + 3;

/// Signals an already-running LynxMenu instance to restore and focus its main window.
pub fn notify_existing_instance() {
    let class_name = wide_null(TRAY_WINDOW_CLASS);
    let Ok(hwnd) = (unsafe { FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null()) }) else {
        return;
    };
    if hwnd.is_invalid() {
        return;
    }
    let mut pid = 0u32;
    unsafe {
        let _ = GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        let _ = PostMessageW(Some(hwnd), WM_SHOW_WINDOW, WPARAM(0), LPARAM(0));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    ShowWindow,
    OpenMenu { x: i32, y: i32 },
}

struct TrayShared {
    installed: AtomicBool,
    enabled: AtomicBool,
    tx: async_channel::Sender<TrayEvent>,
}

struct TrayWindowState {
    shared: Arc<TrayShared>,
    taskbar_created_msg: u32,
    icon: HICON,
}

pub struct TrayHandle {
    hwnd: Arc<AtomicIsize>,
    shared: Arc<TrayShared>,
    removed: AtomicBool,
    thread: Option<JoinHandle<()>>,
}

impl TrayHandle {
    pub fn start(installed: bool, enabled: bool) -> (Self, async_channel::Receiver<TrayEvent>) {
        let (tx, rx) = async_channel::unbounded();
        let shared = Arc::new(TrayShared {
            installed: AtomicBool::new(installed),
            enabled: AtomicBool::new(enabled),
            tx,
        });
        let hwnd = Arc::new(AtomicIsize::new(0));

        let shared_thread = Arc::clone(&shared);
        let hwnd_thread = Arc::clone(&hwnd);
        let thread = std::thread::Builder::new()
            .name("lynxmenu-tray".into())
            .spawn(move || run_tray_loop(shared_thread, hwnd_thread))
            .ok();

        (
            Self {
                hwnd,
                shared,
                removed: AtomicBool::new(false),
                thread,
            },
            rx,
        )
    }

    pub fn update_status(&self, installed: bool, enabled: bool) {
        self.shared.installed.store(installed, Ordering::Release);
        self.shared.enabled.store(enabled, Ordering::Release);
        let raw = self.hwnd.load(Ordering::Acquire);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(raw as *mut _)),
                    WM_UPDATE_TRAY,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn shutdown(&self) {
        if self.removed.swap(true, Ordering::AcqRel) {
            return;
        }
        let raw = self.hwnd.load(Ordering::Acquire);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        self.shutdown();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (dst, src) in buf.iter_mut().take(127).zip(text.encode_utf16()) {
        *dst = src;
    }
}

pub fn status_label(installed: bool, enabled: bool) -> &'static str {
    let s = crate::i18n::active_language().strings();
    if installed && enabled {
        s.tray_active
    } else if installed {
        s.tray_paused
    } else {
        s.tray_not_installed
    }
}

fn build_nid(hwnd: HWND, icon: HICON, installed: bool, enabled: bool) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        ..Default::default()
    };
    let tip = format!(
        "LynxMenu v{} — {}",
        env!("CARGO_PKG_VERSION"),
        status_label(installed, enabled)
    );
    copy_tip(&mut nid.szTip, &tip);
    nid
}

fn add_tray_icon(hwnd: HWND, state: &TrayWindowState) {
    let nid = build_nid(
        hwnd,
        state.icon,
        state.shared.installed.load(Ordering::Acquire),
        state.shared.enabled.load(Ordering::Acquire),
    );
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn modify_tray_icon(hwnd: HWND, state: &TrayWindowState) {
    let nid = build_nid(
        hwnd,
        state.icon,
        state.shared.installed.load(Ordering::Acquire),
        state.shared.enabled.load(Ordering::Acquire),
    );
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
        ) as *mut TrayWindowState
    };
    if !ptr.is_null() {
        let state = unsafe { &*ptr };
        if msg == state.taskbar_created_msg && msg != 0 {
            add_tray_icon(hwnd, state);
            crate::taskbar_menu::refresh();
            return LRESULT(0);
        }
        match msg {
            WM_DISPLAYCHANGE => {
                crate::taskbar_menu::refresh();
            }
            WM_SETTINGCHANGE if wparam.0 == SPI_SETWORKAREA.0 as usize => {
                crate::taskbar_menu::refresh();
            }
            WM_UPDATE_TRAY => {
                modify_tray_icon(hwnd, state);
                return LRESULT(0);
            }
            WM_SHOW_WINDOW => {
                let _ = state.shared.tx.try_send(TrayEvent::ShowWindow);
                return LRESULT(0);
            }
            WM_TRAY_CALLBACK => {
                let event = lparam.0 as u32;
                if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                    let _ = state.shared.tx.try_send(TrayEvent::ShowWindow);
                } else if event == WM_RBUTTONUP || event == WM_CONTEXTMENU {
                    let mut pt = POINT::default();
                    unsafe {
                        let _ = GetCursorPos(&raw mut pt);
                        let _ = SetForegroundWindow(hwnd);
                    }
                    let _ = state
                        .shared
                        .tx
                        .try_send(TrayEvent::OpenMenu { x: pt.x, y: pt.y });
                }
                return LRESULT(0);
            }
            WM_CLOSE => {
                remove_tray_icon(hwnd);
                let _ = unsafe { DestroyWindow(hwnd) };
                return LRESULT(0);
            }
            WM_DESTROY => {
                unsafe {
                    windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                        0,
                    );
                    drop(Box::from_raw(ptr));
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn run_tray_loop(shared: Arc<TrayShared>, hwnd_out: Arc<AtomicIsize>) {
    unsafe {
        let Ok(hinstance) = GetModuleHandleW(None) else {
            return;
        };
        let class_name = wide_null(TRAY_WINDOW_CLASS);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(class_name.as_ptr()),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(hinstance.into()),
            None,
        ) else {
            return;
        };

        let icon = LoadImageW(
            Some(hinstance.into()),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        )
        .map(|h| HICON(h.0))
        .unwrap_or_default();

        let taskbar_created = wide_null("TaskbarCreated");
        let taskbar_created_msg = RegisterWindowMessageW(PCWSTR(taskbar_created.as_ptr()));

        let state = Box::new(TrayWindowState {
            shared,
            taskbar_created_msg,
            icon,
        });
        let state_ptr = Box::into_raw(state);
        windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            state_ptr as isize,
        );

        hwnd_out.store(hwnd.0 as isize, Ordering::Release);
        add_tray_icon(hwnd, &*state_ptr);

        let mut msg = windows::Win32::UI::WindowsAndMessaging::MSG::default();
        while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
        hwnd_out.store(0, Ordering::Release);
    }
}
