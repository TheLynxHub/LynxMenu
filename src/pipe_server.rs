use std::sync::mpsc;

use rustclick_protocol::{MenuRequest, MenuResponse, PIPE_NAME};
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::core::PCWSTR;

/// Incoming context menu request paired with a one-shot reply channel for the chosen command ID.
pub struct IncomingMenu {
    pub request: MenuRequest,
    pub reply: mpsc::SyncSender<u32>,
}

/// Spawns the Named Pipe server thread listening on `\\.\pipe\RustClickMenu`.
pub fn start() -> async_channel::Receiver<IncomingMenu> {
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

fn serve_loop(tx: async_channel::Sender<IncomingMenu>) {
    let pipe_name = wide_null(PIPE_NAME);

    loop {
        let pipe = unsafe {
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
        };
        if pipe.is_invalid() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }

        let connected = match unsafe { ConnectNamedPipe(pipe, None) } {
            Ok(()) => true,
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
            Err(_) => false,
        };

        if connected {
            handle_client(pipe, &tx);
            let _ = unsafe { FlushFileBuffers(pipe) };
            let _ = unsafe { DisconnectNamedPipe(pipe) };
        }
        let _ = unsafe { CloseHandle(pipe) };
    }
}

fn handle_client(pipe: HANDLE, tx: &async_channel::Sender<IncomingMenu>) {
    let Some(bytes) = read_frame(pipe) else {
        return;
    };
    let Ok(request) = serde_json::from_slice::<MenuRequest>(&bytes) else {
        return;
    };

    let (reply_tx, reply_rx) = mpsc::sync_channel(1);
    if tx.send_blocking(IncomingMenu { request, reply: reply_tx }).is_err() {
        return;
    }

    let selected_id = reply_rx.recv().unwrap_or(0);
    if let Ok(resp) = serde_json::to_vec(&MenuResponse { selected_id }) {
        let _ = write_frame(pipe, &resp);
    }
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
