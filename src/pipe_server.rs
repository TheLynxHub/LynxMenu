use std::sync::mpsc;

use lynxmenu_protocol::{MenuRequest, MenuResponse, PIPE_NAME, PipeMessage};
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, GENERIC_ALL, HANDLE};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_FLAGS, ACL, ACL_REVISION, AddAccessAllowedAce, AddMandatoryAce,
    CreateWellKnownSid, GetLengthSid, GetTokenInformation, InitializeAcl,
    InitializeSecurityDescriptor, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    SECURITY_DESCRIPTOR, SYSTEM_MANDATORY_LABEL_ACE, SetSecurityDescriptorDacl,
    SetSecurityDescriptorSacl, TOKEN_QUERY, TOKEN_USER, TokenUser, WinMediumLabelSid,
};
use windows::Win32::Storage::FileSystem::{
    FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::SystemServices::{
    SECURITY_DESCRIPTOR_REVISION, SYSTEM_MANDATORY_LABEL_NO_WRITE_UP,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::PCWSTR;

/// Events delivered from `lynxmenu_hook.dll` over `\\.\pipe\LynxMenu`.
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
    },
    /// Early `t = 0 ms` signal so `lynx-menu.exe` reveals its pre-warmed popup immediately.
    PreShow { seq: u64, x: i32, y: i32 },
    /// Full menu payload from `TrackPopupMenuEx`, paired with a one-shot reply channel.
    ShowMenu {
        seq: u64,
        request: MenuRequest,
        reply: mpsc::SyncSender<u32>,
    },
}

/// Spawns the concurrent Named Pipe server thread listening on `\\.\pipe\LynxMenu`.
pub fn start() -> async_channel::Receiver<PipeEvent> {
    let (tx, rx) = async_channel::unbounded();
    std::thread::Builder::new()
        .name("lynxmenu-pipe-server".into())
        .spawn(move || serve_loop(tx))
        .expect("spawn pipe server thread");
    rx
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Self-contained security descriptor restricting Named Pipe access to the current Windows user
/// while allowing Medium-IL clients (such as `explorer.exe`) even if `lynx-menu.exe` runs elevated.
struct UserPipeSecurity {
    // Heap-backed buffers whose addresses stay stable for the lifetime of `sd`.
    _acl: Vec<u32>,
    _sacl: Vec<u32>,
    sd: Box<SECURITY_DESCRIPTOR>,
}

impl UserPipeSecurity {
    fn current_user() -> Option<Self> {
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token).ok()?;
            let mut needed = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &raw mut needed);
            if needed == 0 {
                let _ = CloseHandle(token);
                return None;
            }
            let mut token_buf = vec![0u8; needed as usize];
            let got = GetTokenInformation(
                token,
                TokenUser,
                Some(token_buf.as_mut_ptr().cast()),
                needed,
                &raw mut needed,
            );
            let _ = CloseHandle(token);
            got.ok()?;

            let user_sid = (*(token_buf.as_ptr().cast::<TOKEN_USER>())).User.Sid;
            let sid_len = GetLengthSid(user_sid) as usize;
            let acl_bytes =
                size_of::<ACL>() + size_of::<ACCESS_ALLOWED_ACE>() - size_of::<u32>() + sid_len;
            let acl_u32_len = acl_bytes.div_ceil(size_of::<u32>());
            let mut acl = vec![0u32; acl_u32_len];
            let acl_ptr = acl.as_mut_ptr().cast::<ACL>();

            InitializeAcl(acl_ptr, (acl_u32_len * size_of::<u32>()) as u32, ACL_REVISION).ok()?;
            // Grant full pipe access to the current user (includes FILE_CREATE_PIPE_INSTANCE for
            // standby pipe instances and read/write for Explorer + elevated same-user dialogs).
            AddAccessAllowedAce(acl_ptr, ACL_REVISION, GENERIC_ALL.0, user_sid).ok()?;

            // Set a Medium Mandatory Integrity Label SACL so medium-IL explorer.exe can connect
            // even if lynx-menu.exe is launched elevated, while still blocking low-IL sandboxes.
            let mut label_sid_buf = [0u8; 68];
            let mut label_sid_len = label_sid_buf.len() as u32;
            let label_sid = PSID(label_sid_buf.as_mut_ptr().cast());
            CreateWellKnownSid(
                WinMediumLabelSid,
                None,
                Some(label_sid),
                &raw mut label_sid_len,
            )
            .ok()?;
            let sacl_bytes = size_of::<ACL>() + size_of::<SYSTEM_MANDATORY_LABEL_ACE>()
                - size_of::<u32>()
                + label_sid_len as usize;
            let sacl_u32_len = sacl_bytes.div_ceil(size_of::<u32>());
            let mut sacl = vec![0u32; sacl_u32_len];
            let sacl_ptr = sacl.as_mut_ptr().cast::<ACL>();
            InitializeAcl(
                sacl_ptr,
                (sacl_u32_len * size_of::<u32>()) as u32,
                ACL_REVISION,
            )
            .ok()?;
            AddMandatoryAce(
                sacl_ptr,
                ACL_REVISION,
                ACE_FLAGS(0),
                SYSTEM_MANDATORY_LABEL_NO_WRITE_UP,
                label_sid,
            )
            .ok()?;

            let mut sd = Box::new(SECURITY_DESCRIPTOR::default());
            let sd_ptr = PSECURITY_DESCRIPTOR((&raw mut *sd).cast());
            InitializeSecurityDescriptor(sd_ptr, SECURITY_DESCRIPTOR_REVISION).ok()?;
            SetSecurityDescriptorDacl(sd_ptr, true, Some(acl_ptr), false).ok()?;
            SetSecurityDescriptorSacl(sd_ptr, true, Some(sacl_ptr), false).ok()?;

            Some(Self {
                _acl: acl,
                _sacl: sacl,
                sd,
            })
        }
    }

    fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: (&raw const *self.sd).cast_mut().cast(),
            bInheritHandle: false.into(),
        }
    }
}

fn create_pipe_instance(pipe_name: &[u16], security: Option<&UserPipeSecurity>) -> HANDLE {
    let sa = security.map(UserPipeSecurity::attributes);
    let sa_ptr = sa.as_ref().map(|s| s as *const SECURITY_ATTRIBUTES);
    unsafe {
        CreateNamedPipeW(
            PCWSTR(pipe_name.as_ptr()),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            64 * 1024,
            64 * 1024,
            0,
            sa_ptr,
        )
    }
}

fn serve_loop(tx: async_channel::Sender<PipeEvent>) {
    let pipe_name = wide_null(PIPE_NAME);
    let security = UserPipeSecurity::current_user();
    // Always keep a standby pipe instance alive before handling a client so PreShow and
    // back-to-back ShowMenu calls never hit ERROR_PIPE_BUSY or wait on a prior menu closing.
    let mut current_pipe = create_pipe_instance(&pipe_name, security.as_ref());

    loop {
        if current_pipe.is_invalid() {
            std::thread::sleep(std::time::Duration::from_millis(200));
            current_pipe = create_pipe_instance(&pipe_name, security.as_ref());
            continue;
        }

        let connected = match unsafe { ConnectNamedPipe(current_pipe, None) } {
            Ok(()) => true,
            Err(e) if e.code() == ERROR_PIPE_CONNECTED.to_hresult() => true,
            Err(_) => false,
        };

        let pipe = current_pipe;
        current_pipe = create_pipe_instance(&pipe_name, security.as_ref());

        if !connected {
            let _ = unsafe { CloseHandle(pipe) };
            continue;
        }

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
                });
                close_pipe(pipe);
            }
            Some(PipeMessage::PreShow { seq, x, y }) => {
                // Fire-and-forget: forward immediately and close without spawning a thread.
                let _ = tx.send_blocking(PipeEvent::PreShow { seq, x, y });
                close_pipe(pipe);
            }
            Some(PipeMessage::ShowMenu { seq, request }) => {
                let (reply_tx, reply_rx) = mpsc::sync_channel(1);
                if tx
                    .send_blocking(PipeEvent::ShowMenu {
                        seq,
                        request,
                        reply: reply_tx,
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
    use lynxmenu_protocol::MenuEntry;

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
                radio: false,
                icon: None,
                mnemonic: None,
            }],
            is_shell_menu: false,
            tpm_align: 0,
            preserve_focus: false,
            owner_hwnd: 0,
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

    #[test]
    fn user_scoped_pipe_allows_multiple_instances_and_local_client() {
        use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_NONE, OPEN_EXISTING,
        };

        let sec = UserPipeSecurity::current_user().expect("build current-user pipe security");
        let name = wide_null(&format!(r"\\.\pipe\LynxMenuSecTest-{}", std::process::id()));

        let first = create_pipe_instance(&name, Some(&sec));
        assert!(!first.is_invalid(), "first pipe instance should succeed");
        let standby = create_pipe_instance(&name, Some(&sec));
        assert!(
            !standby.is_invalid(),
            "standby pipe instance must succeed under current-user DACL"
        );

        let client = unsafe {
            CreateFileW(
                PCWSTR(name.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        }
        .expect("same-user local client should connect");

        let _ = unsafe { CloseHandle(client) };
        close_pipe(first);
        close_pipe(standby);
    }

    #[test]
    fn user_scoped_pipe_includes_medium_mandatory_label_sacl() {
        use windows::Win32::Security::GetSecurityDescriptorSacl;
        use windows::core::BOOL;

        let sec = UserPipeSecurity::current_user().expect("build current-user pipe security");
        let sd_ptr = PSECURITY_DESCRIPTOR((&raw const *sec.sd).cast_mut().cast());
        let mut sacl_present = BOOL(0);
        let mut sacl_defaulted = BOOL(0);
        let mut sacl_ptr = std::ptr::null_mut();
        unsafe {
            GetSecurityDescriptorSacl(
                sd_ptr,
                &raw mut sacl_present,
                &raw mut sacl_ptr,
                &raw mut sacl_defaulted,
            )
            .expect("query SACL from UserPipeSecurity");
        }
        assert!(sacl_present.as_bool(), "SACL must be present");
        assert!(!sacl_ptr.is_null(), "SACL pointer must be non-null");
    }
}
