use lynxmenu_protocol::{MenuResponse, PIPE_NAME, PipeMessage};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE, HANDLE,
    WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING,
    ReadFile, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{GetNamedPipeServerProcessId, WaitNamedPipeW};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, ResetEvent, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, DispatchMessageW, MSG, MsgWaitForMultipleObjectsEx,
    MWMO_INPUTAVAILABLE, PM_NOREMOVE, PM_QS_PAINT, PM_QS_SENDMESSAGE, PM_REMOVE, PeekMessageW,
    QS_PAINT, QS_SENDMESSAGE,
};
use windows::core::PCWSTR;

use crate::{invalidate_intercept_cache, wide_null};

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

pub(super) fn send_pre_show(msg: &PipeMessage) -> Option<()> {
    let payload = serde_json::to_vec(msg).ok()?;
    let handle = open_pipe()?;
    let _guard = HandleGuard(handle);
    write_frame(handle, &payload)
}

pub(super) fn send_instant_menu(msg: &PipeMessage) -> Option<()> {
    let payload = serde_json::to_vec(msg).ok()?;
    let handle = open_pipe()?;
    let _guard = HandleGuard(handle);
    allow_pipe_server_foreground(handle);
    write_frame(handle, &payload)
}

pub(super) fn request_gpui_menu(msg: &PipeMessage) -> Option<MenuResponse> {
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

pub(super) fn write_frame_overlapped(handle: HANDLE, event: HANDLE, payload: &[u8]) -> Option<()> {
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

pub(super) fn read_frame_overlapped(handle: HANDLE, event: HANDLE) -> Option<Vec<u8>> {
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

pub(super) fn write_frame(handle: HANDLE, payload: &[u8]) -> Option<()> {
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

pub(super) struct HandleGuard(pub(super) HANDLE);
impl Drop for HandleGuard {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
