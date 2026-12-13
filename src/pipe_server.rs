use std::sync::mpsc;
use std::time::Instant;

use rustclick_protocol::{MenuRequest, MenuResponse, PIPE_NAME, PipeMessage};
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::core::PCWSTR;

/// Events delivered from `rustclick_hook.dll` over `\\.\pipe\RustClickMenu`.
pub enum PipeEvent {
    /// Instant intercept from `SHELLDLL_DefView`'s `WM_CONTEXTMENU` before `QueryContextMenu`.
    InstantMenu {
        seq: u64,
        x: i32,
        y: i32,
        defview_hwnd: isize,
        top_hwnd: isize,
        source_hwnd: isize,
        lparam: isize,
        is_desktop: bool,
        extended: bool,
        received_at: Instant,
    },
    /// Early `t = 0 ms` signal so `rust-click.exe` reveals its pre-warmed popup immediately.
    PreShow {
        seq: u64,
        x: i32,
        y: i32,
        received_at: Instant,
    },
    /// Full menu payload from `TrackPopupMenuEx`, paired with a one-shot reply channel.
    ShowMenu {
        seq: u64,
        request: MenuRequest,
        reply: mpsc::SyncSender<u32>,
        received_at: Instant,
    },
}

/// Spawns the concurrent Named Pipe server thread listening on `\\.\pipe\RustClickMenu`.
pub fn start() -> async_channel::Receiver<PipeEvent> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("rustclick-pipe-server".into())
        .spawn(move || serve_loop(tx))
        .expect("spawn pipe server thread");
    rx
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_pipe_instance(pipe_name: &[u16]) -> HANDLE {
    unsafe {
        CreateNamedPipeW(
            PCWSTR(pipe_name.as_ptr()),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            64 * 1024,
            64 * 1024,
            0,
            None,
        )
    }
}

fn serve_loop(tx: async_channel::Sender<PipeEvent>) {
    let pipe_name = wide_null(PIPE_NAME);
    // Always keep a standby pipe instance alive before handling a client so PreShow and
    // back-to-back ShowMenu calls never hit ERROR_PIPE_BUSY or wait on a prior menu closing.
    let mut current_pipe = create_pipe_instance(&pipe_name);

    loop {
        if current_pipe.is_invalid() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            current_pipe = create_pipe_instance(&pipe_name);
            continue;
        }

        let connected = match unsafe { ConnectNamedPipe(current_pipe, None) } {
            Ok(()) => true,
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
            Err(_) => false,
        };

        let pipe = current_pipe;
        current_pipe = create_pipe_instance(&pipe_name);

        if !connected {
            let _ = unsafe { CloseHandle(pipe) };
            continue;
        }

        let received_at = Instant::now();
        let Some(bytes) = read_frame(pipe) else {
            close_pipe(pipe);
            continue;
        };

        match decode_message(&bytes) {
            Some(PipeMessage::InstantMenu {
                seq,
                x,
                y,
                defview_hwnd,
                top_hwnd,
                source_hwnd,
                lparam,
                is_desktop,
                extended,
            }) => {
                let _ = tx.send_blocking(PipeEvent::InstantMenu {
                    seq,
                    x,
                    y,
                    defview_hwnd,
                    top_hwnd,
                    source_hwnd,
                    lparam,
                    is_desktop,
                    extended,
                    received_at,
                });
                close_pipe(pipe);
            }
            Some(PipeMessage::PreShow { seq, x, y }) => {
                // Fire-and-forget: forward immediately and close without spawning a thread.
                let _ = tx.send_blocking(PipeEvent::PreShow {
                    seq,
                    x,
                    y,
                    received_at,
                });
                close_pipe(pipe);
            }
            Some(PipeMessage::ShowMenu { seq, request }) => {
                let (reply_tx, reply_rx) = mpsc::sync_channel(1);
                if tx
                    .send_blocking(PipeEvent::ShowMenu {
                        seq,
                        request,
                        reply: reply_tx,
                        received_at,
                    })
                    .is_err()
                {
                    close_pipe(pipe);
                    continue;
                }
                // Wait for user selection on a worker thread so the accept loop stays free.
                let raw_pipe = pipe.0 as usize;
                std::thread::spawn(move || {
                    let pipe = HANDLE(raw_pipe as *mut _);
                    let selected_id = reply_rx.recv().unwrap_or(0);
                    if let Ok(resp) = serde_json::to_vec(&MenuResponse { selected_id }) {
                        let _ = write_frame(pipe, &resp);
                    }
                    let _ = unsafe { FlushFileBuffers(pipe) };
                    close_pipe(pipe);
                });
            }
            None => close_pipe(pipe),
        }
    }
}

/// Accepts both current `PipeMessage` frames and legacy bare `MenuRequest` payloads so an older
/// loaded DLL still works before Explorer is restarted.
fn decode_message(bytes: &[u8]) -> Option<PipeMessage> {
    if let Ok(msg) = serde_json::from_slice::<PipeMessage>(bytes) {
        return Some(msg);
    }
    serde_json::from_slice::<MenuRequest>(bytes)
        .ok()
        .map(|request| PipeMessage::ShowMenu { seq: 0, request })
}

fn close_pipe(pipe: HANDLE) {
    let _ = unsafe { DisconnectNamedPipe(pipe) };
    let _ = unsafe { CloseHandle(pipe) };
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

#[cfg(test)]
mod tests {
    use super::*;
    use rustclick_protocol::MenuEntry;

    #[test]
    fn decodes_new_and_legacy_payloads() {
        let pre = PipeMessage::PreShow {
            seq: 3,
            x: 100,
            y: 200,
        };
        let bytes = serde_json::to_vec(&pre).unwrap();
        assert_eq!(decode_message(&bytes), Some(pre));

        let legacy = MenuRequest {
            x: 50,
            y: 60,
            top_actions: Vec::new(),
            items: vec![MenuEntry::Item {
                id: 9,
                label: "Open".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                icon: None,
            }],
        };
        let legacy_bytes = serde_json::to_vec(&legacy).unwrap();
        assert_eq!(
            decode_message(&legacy_bytes),
            Some(PipeMessage::ShowMenu {
                seq: 0,
                request: legacy,
            })
        );
    }
}
