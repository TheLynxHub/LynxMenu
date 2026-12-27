//! Out-of-process shell extension host (`lynx-menu.exe --shell-host [--spare]`).
//!
//! Keeps third-party shell extensions, `IContextMenu`, `IExplorerCommand`, and `Send to` drop
//! targets completely out of `lynx-menu.exe`:
//! - Runs an active host plus a low-priority warm `--spare` standby.
//! - Enforces a 10 s query timeout (reporting stuck phase + stack modules at 5 s).
//! - Kills hung/crashed hosts, records the offending item kind in `menu-learned.json`, and
//!   promotes the warm spare immediately.
//! - Recycles hosts after 60 reads so leaking extensions don't accumulate threads.
//! - Runs `Invoke` / `SendToInvoke` / `SourceInvoke` in the host, then retires it (20 s linger
//!   for background dialogs or zip tasks) while promoting the spare for the next right-click.

pub mod com_block;
pub mod learned;
pub mod stuck;

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use lynxmenu_protocol::MenuEntry;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, PROPERTYKEY};
use windows::Win32::System::Com::CLSCTX_LOCAL_SERVER;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, MEMORY_PRIORITY_INFORMATION,
    MEMORY_PRIORITY_LOW, MEMORY_PRIORITY_NORMAL, ProcessMemoryPriority, SetPriorityClass,
    SetProcessInformation,
};
use windows::Win32::UI::Shell::{IShellWindows, ShellWindows};
use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
use windows::core::GUID;

use crate::shell_host::learned::{StandIn, Warmer};
use crate::shell_menu::{
    CMD_SHELL_EXT_BASE, ExplorerTarget, ExtSession, HoistedSlots, ShellMenuUpdate, ViewSnapshot,
    build_classic_entries, build_ext_session_with_defer, build_menu_with_hoisted,
    create_ext_owner_window, fill_deferred_submenu, invoke_ext_command, normalize_label,
    partition_ext_entries, pump_sta_messages,
};
use crate::shell_menu_cache;
use crate::shell_send_to::{self, SendToTarget};
use crate::shell_sources;

pub const HOST_ARG: &str = "--shell-host";
const SPARE_ARG: &str = "--spare";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
const STUCK_AFTER: Duration = Duration::from_secs(5);
const WARM_WAIT: Duration = Duration::from_millis(300);
const LINGER: Duration = Duration::from_secs(20);
const RECYCLE_AFTER: u32 = 60;

const WARM_REPLY: u64 = 0;
const STUCK_REPLY: u64 = u64::MAX;
const WARMING_REPLY: u64 = u64::MAX - 2;
const WARMED_DATA_REPLY: u64 = u64::MAX - 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TargetWire {
    folder: PathBuf,
    selected: Vec<PathBuf>,
    is_desktop: bool,
    defview_hwnd: isize,
    top_hwnd: isize,
    source_hwnd: isize,
    lparam: isize,
    view_mode: Option<(i32, i32)>,
    folder_flags: u32,
    sort_col: Option<(u32, u16, u16, [u8; 8], u32, i32)>,
    has_slideshow: bool,
}

impl TargetWire {
    fn from_target(t: &ExplorerTarget) -> Self {
        Self {
            folder: t.folder.clone(),
            selected: t.selected.clone(),
            is_desktop: t.is_desktop,
            defview_hwnd: t.defview_hwnd,
            top_hwnd: t.top_hwnd,
            source_hwnd: t.source_hwnd,
            lparam: t.lparam,
            view_mode: t.view.view_mode,
            folder_flags: t.view.folder_flags,
            sort_col: t.view.sort_col.map(|(pk, dir)| {
                (
                    pk.fmtid.data1,
                    pk.fmtid.data2,
                    pk.fmtid.data3,
                    pk.fmtid.data4,
                    pk.pid,
                    dir,
                )
            }),
            has_slideshow: t.view.has_slideshow,
        }
    }

    fn into_target(self) -> ExplorerTarget {
        ExplorerTarget {
            folder: self.folder,
            selected: self.selected,
            is_desktop: self.is_desktop,
            defview_hwnd: self.defview_hwnd,
            top_hwnd: self.top_hwnd,
            source_hwnd: self.source_hwnd,
            lparam: self.lparam,
            view: ViewSnapshot {
                view_mode: self.view_mode,
                folder_flags: self.folder_flags,
                sort_col: self.sort_col.map(|(d1, d2, d3, d4, pid, dir)| {
                    (
                        PROPERTYKEY {
                            fmtid: GUID::from_values(d1, d2, d3, d4),
                            pid,
                        },
                        dir,
                    )
                }),
                has_slideshow: self.has_slideshow,
                open_icon: None,
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
enum HostRequest {
    Warm {
        menus: Vec<Warmer>,
        #[serde(default)]
        defer: Vec<String>,
        #[serde(default)]
        blocked: Vec<String>,
        #[serde(default)]
        lang: u8,
    },
    Query {
        id: u64,
        seq: u64,
        target: TargetWire,
        can_paste: bool,
        extended: bool,
        defer: Vec<String>,
        #[serde(default)]
        blocked: Vec<String>,
        #[serde(default)]
        profile: bool,
        #[serde(default)]
        lang: u8,
    },
    QuerySendTo {
        id: u64,
        seq: u64,
    },
    FillSubmenu {
        id: u64,
        seq: u64,
        norm_label: String,
    },
    Invoke {
        id: u64,
        seq: u64,
        win32_id: u32,
    },
    SendToInvoke {
        id: u64,
        target: PathBuf,
        selected: Vec<PathBuf>,
    },
    Release {
        seq: u64,
    },
}

#[derive(Debug, Serialize, Deserialize)]
enum Reply {
    Warm,
    Warming(usize),
    WarmedKind {
        key: String,
        hoisted: Box<HoistedSlots>,
        slow_submenus: Vec<String>,
    },
    WarmedSendTo {
        targets: Vec<SendToTarget>,
    },
    Stuck {
        secs: u64,
        phase: String,
        modules: Vec<String>,
    },
    Menu {
        seq: u64,
        hoisted: Box<HoistedSlots>,
        classic_items: Vec<MenuEntry>,
        lazy_submenus: Vec<String>,
        slow_submenus: Vec<String>,
        elapsed_ms: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        timings: Vec<com_block::ExtensionTiming>,
    },
    SendTo {
        seq: u64,
        targets: Vec<SendToTarget>,
    },
    SubmenuFilled {
        seq: u64,
        norm_label: String,
        children: Vec<MenuEntry>,
        elapsed_ms: u64,
    },
    Invoked,
}

#[derive(Debug, Serialize, Deserialize)]
struct HostReply {
    id: u64,
    result: Result<Reply, String>,
}

/// Logs anomalies (slow sources/submenus, stuck stack hints, kills, recycles) without touching
/// disk on fast normal right-clicks.
fn log_anomaly(line: &str) {
    let path = std::env::temp_dir().join("lynxmenu_host.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

// ───────────────────────── Host Process (`--shell-host`) ─────────────────────────

static IS_HOST: AtomicBool = AtomicBool::new(false);

pub(crate) fn warm_cache_dir() -> PathBuf {
    std::env::temp_dir().join("lynxmenu-warm")
}

/// Total size in bytes of files inside `%TEMP%\lynxmenu-warm`.
pub(crate) fn warm_cache_bytes() -> u64 {
    let dir = warm_cache_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Removes `%TEMP%\lynxmenu-warm` stand-in files created for background warm-up.
pub(crate) fn clear_warm_cache() -> Result<(), String> {
    let dir = warm_cache_dir();
    match std::fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed to remove {}: {err}", dir.display())),
    }
}

pub fn is_host() -> bool {
    IS_HOST.load(Ordering::Relaxed)
}

pub fn run_host() {
    IS_HOST.store(true, Ordering::Release);
    let is_spare = std::env::args_os().nth(2).is_some_and(|a| a == SPARE_ARG);
    if is_spare {
        set_low_priority(true);
    }
    serve(BufReader::new(std::io::stdin()), std::io::stdout());
}

fn set_low_priority(low: bool) {
    unsafe {
        let proc_h = GetCurrentProcess();
        let mem = MEMORY_PRIORITY_INFORMATION {
            MemoryPriority: if low {
                MEMORY_PRIORITY_LOW
            } else {
                MEMORY_PRIORITY_NORMAL
            },
        };
        let _ = SetProcessInformation(
            proc_h,
            ProcessMemoryPriority,
            (&raw const mem).cast(),
            size_of::<MEMORY_PRIORITY_INFORMATION>() as u32,
        );
        if low {
            let _ = SetPriorityClass(proc_h, BELOW_NORMAL_PRIORITY_CLASS);
        }
    }
}

fn trim_working_set() {
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

fn serve<R, W>(input: R, output: W)
where
    R: BufRead + Send + 'static,
    W: Write + Send + 'static,
{
    let (out_tx, out_rx) = mpsc::channel::<String>();
    let writer = std::thread::Builder::new()
        .name("lynxmenu-host-out".into())
        .spawn(move || {
            let mut out = output;
            for line in out_rx {
                if out.write_all(line.as_bytes()).is_err() || out.flush().is_err() {
                    break;
                }
            }
        })
        .ok();

    let send_reply = {
        let tx = out_tx.clone();
        move |reply: &HostReply| {
            if let Ok(mut json) = serde_json::to_string(reply) {
                json.push('\n');
                let _ = tx.send(json);
            }
        }
    };

    let (req_tx, req_rx) = mpsc::channel::<HostRequest>();
    let send_in = send_reply.clone();
    let _ = std::thread::Builder::new()
        .name("lynxmenu-host-in".into())
        .spawn(move || {
            for line in input.lines() {
                let Ok(line) = line else { break };
                let Ok(req) = serde_json::from_str::<HostRequest>(&line) else {
                    continue;
                };
                if !matches!(req, HostRequest::Warm { .. }) {
                    set_low_priority(false);
                }
                match req {
                    HostRequest::QuerySendTo { id, seq } => {
                        let tx = send_in.clone();
                        let _ = std::thread::Builder::new()
                            .name("lynxmenu-host-sendto".into())
                            .spawn(move || {
                                handle_query_send_to(id, seq, &tx);
                            });
                    }
                    other => {
                        if req_tx.send(other).is_err() {
                            break;
                        }
                    }
                }
            }
        });

    let watch_tx = start_stuck_watcher(send_reply.clone());

    let _ = unsafe { OleInitialize(None) };
    let owner_hwnd = create_ext_owner_window();
    let mut shell_windows: Option<IShellWindows> =
        unsafe { windows::Win32::System::Com::CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }.ok();
    let mut active: Option<ExtSession> = None;

    let first = warm_host(&req_rx, owner_hwnd, &mut shell_windows, &send_reply);
    send_reply(&HostReply {
        id: WARM_REPLY,
        result: Ok(Reply::Warm),
    });
    if first.is_none() {
        trim_working_set();
    }

    let mut invoked = false;
    let mut pending = first;
    while let Some(mut req) = pending.take().or_else(|| req_rx.recv().ok()) {
        pump_sta_messages();
        // Coalesce superseded Query jobs so only the newest right-click builds extensions.
        while let Ok(next) = req_rx.try_recv() {
            match (&req, &next) {
                (HostRequest::Query { .. }, HostRequest::Query { .. }) => req = next,
                _ => {
                    invoked |= handle_sta_request(
                        req,
                        owner_hwnd,
                        &mut shell_windows,
                        &mut active,
                        &watch_tx,
                        &send_reply,
                    );
                    req = next;
                }
            }
        }
        invoked |= handle_sta_request(
            req,
            owner_hwnd,
            &mut shell_windows,
            &mut active,
            &watch_tx,
            &send_reply,
        );
        pump_sta_messages();
    }

    drop(active);
    drop(shell_windows);
    if !owner_hwnd.is_invalid() {
        unsafe {
            let _ = DestroyWindow(owner_hwnd);
        }
    }
    unsafe { OleUninitialize() };

    drop(send_reply);
    drop(watch_tx);
    drop(out_tx);
    if let Some(w) = writer {
        let _ = w.join();
    }

    // Linger briefly after an invocation so background dialogs or ZIP operations finish.
    if invoked {
        std::thread::sleep(LINGER);
    }
}

fn start_stuck_watcher(send_reply: impl Fn(&HostReply) + Send + 'static) -> mpsc::Sender<bool> {
    let (tx, rx) = mpsc::channel::<bool>();
    let _ = std::thread::Builder::new()
        .name("lynxmenu-host-watch".into())
        .spawn(move || {
            while let Ok(started) = rx.recv() {
                if !started {
                    continue;
                }
                match rx.recv_timeout(STUCK_AFTER) {
                    Ok(_) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if let Some(s) = stuck::whole_read_stuck() {
                    send_reply(&HostReply {
                        id: STUCK_REPLY,
                        result: Ok(Reply::Stuck {
                            secs: s.secs.max(STUCK_AFTER.as_secs()),
                            phase: s.phase,
                            modules: s.modules,
                        }),
                    });
                }
            }
        });
    tx
}

fn warm_host(
    rx: &mpsc::Receiver<HostRequest>,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
    send_reply: &impl Fn(&HostReply),
) -> Option<HostRequest> {
    let (mut menus, defer, blocked, lang) = match rx.recv_timeout(WARM_WAIT) {
        Ok(HostRequest::Warm {
            menus,
            defer,
            blocked,
            lang,
        }) => (menus, defer, blocked, lang),
        Ok(req) => return Some(req),
        Err(mpsc::RecvTimeoutError::Timeout) => (Vec::new(), Vec::new(), Vec::new(), 0),
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
    };
    crate::i18n::set_active_language(crate::i18n::Language::from_u8(lang));
    com_block::set_blocked(&blocked);
    if !blocked.is_empty() {
        com_block::install();
    }

    let Ok(exe) = std::env::current_exe() else {
        return None;
    };
    if menus.is_empty() {
        menus.push(Warmer {
            kind: ".exe".into(),
            path: Some(exe.clone()),
        });
    }

    let warm_dir = warm_cache_dir();
    let _ = std::fs::create_dir_all(&warm_dir);

    for (idx, warmer) in menus.iter().enumerate() {
        if let Ok(req) = rx.try_recv() {
            return Some(req);
        }
        let Some(standin) = StandIn::of(warmer, &exe, &warm_dir) else {
            continue;
        };
        send_reply(&HostReply {
            id: WARMING_REPLY,
            result: Ok(Reply::Warming(idx)),
        });
        let (folder, selected) = if standin.background {
            (standin.path.clone(), Vec::new())
        } else {
            let parent = standin
                .path
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| warm_dir.clone());
            (parent, vec![standin.path.clone()])
        };
        let target = ExplorerTarget {
            folder,
            selected,
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: ViewSnapshot::default(),
        };
        if let Some((session, tagged, _, slow_seen)) =
            build_ext_session_with_defer(0, &target, false, owner_hwnd, shell_windows, &defer)
        {
            drop(session);
            // Send non-background warmed menu items back to pre-fill the disk/RAM snapshot cache
            // (background stand-ins lack an Explorer IShellView site so we skip caching them).
            if !standin.background
                && let Some(key) = shell_menu_cache::cache_key_for_warmer(&warmer.kind)
            {
                let hoisted = partition_ext_entries(&target, tagged);
                send_reply(&HostReply {
                    id: WARMED_DATA_REPLY,
                    result: Ok(Reply::WarmedKind {
                        key,
                        hoisted: Box::new(hoisted),
                        slow_submenus: slow_seen,
                    }),
                });
            }
        }
        pump_sta_messages();
    }
    let _ = std::fs::remove_dir(&warm_dir);
    // Pre-warm Send to folder cache and share it with `lynx-menu.exe` for `t = 0 ms` menus.
    let targets = shell_send_to::list_targets();
    if !targets.is_empty() {
        send_reply(&HostReply {
            id: WARMED_DATA_REPLY,
            result: Ok(Reply::WarmedSendTo { targets }),
        });
    }
    None
}

fn handle_query_send_to(id: u64, seq: u64, send_reply: &impl Fn(&HostReply)) {
    let _ = unsafe { OleInitialize(None) };
    let targets = shell_send_to::list_targets();
    unsafe { OleUninitialize() };
    send_reply(&HostReply {
        id,
        result: Ok(Reply::SendTo { seq, targets }),
    });
}

fn has_submenu_label(entries: &[MenuEntry], norm: &str) -> bool {
    entries.iter().any(|e| match e {
        MenuEntry::Submenu {
            label, children, ..
        } => normalize_label(label) == norm || has_submenu_label(children, norm),
        _ => false,
    })
}

fn handle_sta_request(
    req: HostRequest,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
    active: &mut Option<ExtSession>,
    watch_tx: &mpsc::Sender<bool>,
    send_reply: &impl Fn(&HostReply),
) -> bool {
    match req {
        HostRequest::Query {
            id,
            seq,
            target: wire,
            can_paste,
            extended,
            defer,
            blocked,
            profile,
            lang,
        } => {
            crate::i18n::set_active_language(crate::i18n::Language::from_u8(lang));
            *active = None;
            com_block::set_blocked(&blocked);
            if profile || !blocked.is_empty() {
                com_block::install();
            }
            com_block::set_profiling(profile);
            if profile {
                com_block::clear_timings();
            }
            let target = wire.into_target();
            let started = Instant::now();
            let _ = watch_tx.send(true);
            stuck::begin();
            let (tagged, lazy_submenus, slow_submenus) = match build_ext_session_with_defer(
                seq,
                &target,
                extended,
                owner_hwnd,
                shell_windows,
                &defer,
            ) {
                Some((session, tagged, deferred_out, slow_seen)) => {
                    *active = Some(session);
                    (tagged, deferred_out, slow_seen)
                }
                None => (Vec::new(), Vec::new(), Vec::new()),
            };
            stuck::end();
            let _ = watch_tx.send(false);
            let timings = if profile {
                let collected = com_block::take_timings();
                com_block::set_profiling(false);
                collected
            } else {
                Vec::new()
            };

            let elapsed_ms = started.elapsed().as_millis() as u64;
            for lbl in &slow_submenus {
                log_anomaly(&format!("slow submenu deferred next time: \"{lbl}\""));
            }

            let classic_items = build_classic_entries(&target, can_paste, &tagged);
            let hoisted = partition_ext_entries(&target, tagged);

            send_reply(&HostReply {
                id,
                result: Ok(Reply::Menu {
                    seq,
                    hoisted: Box::new(hoisted),
                    classic_items,
                    lazy_submenus,
                    slow_submenus,
                    elapsed_ms,
                    timings,
                }),
            });
            false
        }
        HostRequest::FillSubmenu {
            id,
            seq,
            norm_label,
        } => {
            let started = Instant::now();
            let children = active
                .as_ref()
                .filter(|s| s.seq == seq)
                .map(|s| fill_deferred_submenu(s, &norm_label))
                .unwrap_or_default();
            let elapsed_ms = started.elapsed().as_millis() as u64;
            send_reply(&HostReply {
                id,
                result: Ok(Reply::SubmenuFilled {
                    seq,
                    norm_label,
                    children,
                    elapsed_ms,
                }),
            });
            false
        }
        HostRequest::Invoke { id, seq, win32_id } => {
            if let Some(session) = active.as_ref().filter(|s| s.seq == seq) {
                invoke_ext_command(session, win32_id);
                pump_sta_messages();
            }
            *active = None;
            send_reply(&HostReply {
                id,
                result: Ok(Reply::Invoked),
            });
            true
        }
        HostRequest::SendToInvoke {
            id,
            target,
            selected,
        } => {
            let _ = shell_send_to::invoke_drop(&target, &selected, owner_hwnd);
            pump_sta_messages();
            send_reply(&HostReply {
                id,
                result: Ok(Reply::Invoked),
            });
            true
        }
        HostRequest::Release { seq } => {
            if active.as_ref().is_some_and(|s| s.seq == seq) {
                *active = None;
            }
            false
        }
        HostRequest::Warm { .. } | HostRequest::QuerySendTo { .. } => false,
    }
}

// ───────────────────────── Client / Supervisor (`lynx-menu.exe`) ─────────────────────────

pub struct LazySubmenuUpdate {
    pub seq: u64,
    pub norm_label: String,
    pub children: Vec<MenuEntry>,
}

pub struct SendToUpdate {
    pub seq: u64,
    pub targets: Vec<SendToTarget>,
}

struct LiveHost {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    reads: u32,
    dead: Arc<AtomicBool>,
    in_flight: Arc<Mutex<Option<(u64, String, Instant)>>>,
}

impl LiveHost {
    fn send(&mut self, req: &HostRequest) -> bool {
        let Some(stdin) = self.stdin.as_mut() else {
            return false;
        };
        let Ok(mut line) = serde_json::to_string(req) else {
            return false;
        };
        line.push('\n');
        stdin.write_all(line.as_bytes()).is_ok() && stdin.flush().is_ok()
    }

    fn kill(&mut self) {
        self.dead.store(true, Ordering::Release);
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Closes stdin so the host finishes any background command/dialog during its 20 s linger,
    /// then exits on its own without being killed.
    fn retire(mut self) {
        self.dead.store(true, Ordering::Release);
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

impl Drop for LiveHost {
    fn drop(&mut self) {
        self.dead.store(true, Ordering::Release);
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
        }
    }
}

struct Inner {
    active: Option<LiveHost>,
    spare: Option<LiveHost>,
    next_id: u64,
    last_target: Option<(u64, ExplorerTarget, bool)>,
    pending_invoke: Option<(u64, String)>,
    last_live_items: Option<(u64, HashMap<String, u32>)>,
    send_to_targets: HashMap<u64, Vec<SendToTarget>>,
    update_tx: async_channel::Sender<ShellMenuUpdate>,
    submenu_tx: async_channel::Sender<LazySubmenuUpdate>,
    send_to_tx: async_channel::Sender<SendToUpdate>,
    blocked_extensions: Vec<String>,
    profiling: bool,
}

/// Thread-safe supervisor owning the active `--shell-host` and a warm `--spare`.
pub struct ShellHostClient {
    inner: Arc<Mutex<Inner>>,
}

impl ShellHostClient {
    pub fn start(
        update_tx: async_channel::Sender<ShellMenuUpdate>,
        submenu_tx: async_channel::Sender<LazySubmenuUpdate>,
        send_to_tx: async_channel::Sender<SendToUpdate>,
        blocked_extensions: Vec<String>,
    ) -> Self {
        let inner = Arc::new(Mutex::new(Inner {
            active: None,
            spare: None,
            next_id: 1,
            last_target: None,
            pending_invoke: None,
            last_live_items: None,
            send_to_targets: HashMap::new(),
            update_tx,
            submenu_tx,
            send_to_tx,
            blocked_extensions: com_block::normalize_clsids(&blocked_extensions),
            profiling: false,
        }));

        // Spawn a low-priority warm spare right away so the first right-click is hot.
        let inner_boot = Arc::clone(&inner);
        let _ = std::thread::Builder::new()
            .name("lynxmenu-host-boot".into())
            .spawn(move || {
                if let Ok(mut g) = inner_boot.lock() {
                    ensure_spare(&mut g, &inner_boot);
                }
            });

        // Timeout watchdog: kills any active host whose Query exceeds 10 s.
        let inner_wd = Arc::clone(&inner);
        let _ = std::thread::Builder::new()
            .name("lynxmenu-host-watchdog".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(500));
                let mut g = match inner_wd.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                let timed_out_kind = g.active.as_ref().and_then(|h| {
                    let flight = h.in_flight.lock().ok()?;
                    let (_, kind, started) = flight.as_ref()?;
                    (started.elapsed() >= QUERY_TIMEOUT).then(|| kind.clone())
                });
                if let Some(kind) = timed_out_kind {
                    log_anomaly(&format!(
                        "killed hung shell-host after {} s on kind '{kind}'",
                        QUERY_TIMEOUT.as_secs()
                    ));
                    learned::gave_up_on(&kind);
                    if let Some(mut dead) = g.active.take() {
                        dead.kill();
                    }
                    promote_spare(&mut g, &inner_wd);
                }
                if g.spare.is_none() {
                    ensure_spare(&mut g, &inner_wd);
                }
            });

        Self { inner }
    }

    pub fn load_menu(&self, seq: u64, target: ExplorerTarget, can_paste: bool, extended: bool) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        let kind = shell_sources::item_kind(&target.selected, target.selected.is_empty());
        let anchor_path = target
            .selected
            .first()
            .cloned()
            .unwrap_or_else(|| target.folder.clone());
        learned::right_clicked(&kind, &anchor_path);

        // Recycle after RECYCLE_AFTER reads to shed leaking extension threads.
        let should_recycle = g
            .active
            .as_ref()
            .is_some_and(|h| h.dead.load(Ordering::Acquire) || h.reads >= RECYCLE_AFTER);
        if should_recycle {
            if let Some(old) = g.active.take() {
                log_anomaly(&format!("recycling shell-host after {} reads", old.reads));
                drop(old);
            }
            promote_spare(&mut g, &self.inner);
        } else if g.active.is_none() {
            promote_spare(&mut g, &self.inner);
        }

        let defer = learned::slow_submenus();
        let blocked = g.blocked_extensions.clone();
        let profile = g.profiling;
        let need_send_to = !target.selected.is_empty();
        g.last_target = Some((seq, target.clone(), can_paste));
        g.pending_invoke = None;
        g.last_live_items = None;
        let id = g.next_id;
        g.next_id += 2;
        let send_to_id = id + 1;

        let req = HostRequest::Query {
            id,
            seq,
            target: TargetWire::from_target(&target),
            can_paste,
            extended,
            defer,
            blocked,
            profile,
            lang: crate::i18n::active_language().to_u8(),
        };
        let send_to_req = need_send_to.then_some(HostRequest::QuerySendTo {
            id: send_to_id,
            seq,
        });

        let mut sent = false;
        if let Some(host) = g.active.as_mut() {
            if let Ok(mut f) = host.in_flight.lock() {
                *f = Some((id, kind.clone(), Instant::now()));
            }
            host.reads += 1;
            if let Some(ref sreq) = send_to_req {
                let _ = host.send(sreq);
            }
            sent = host.send(&req);
        }

        if !sent {
            if let Some(mut dead) = g.active.take() {
                dead.kill();
            }
            promote_spare(&mut g, &self.inner);
            if let Some(host) = g.active.as_mut() {
                if let Ok(mut f) = host.in_flight.lock() {
                    *f = Some((id, kind, Instant::now()));
                }
                host.reads += 1;
                if let Some(ref sreq) = send_to_req {
                    let _ = host.send(sreq);
                }
                let _ = host.send(&req);
            }
        }
    }

    pub fn set_blocked_extensions(&self, clsids: Vec<String>) {
        if let Ok(mut g) = self.inner.lock() {
            g.blocked_extensions = com_block::normalize_clsids(&clsids);
        }
    }

    pub fn set_profiling(&self, enabled: bool) {
        if let Ok(mut g) = self.inner.lock() {
            g.profiling = enabled;
        }
    }

    pub fn fill_submenu(&self, seq: u64, norm_label: String) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        let id = g.next_id;
        g.next_id += 1;
        if let Some(host) = g.active.as_mut() {
            let _ = host.send(&HostRequest::FillSubmenu {
                id,
                seq,
                norm_label,
            });
        }
    }

    pub fn invoke_extension(&self, seq: u64, win32_id: u32) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        g.pending_invoke = None;
        invoke_active_host(&mut g, &self.inner, seq, win32_id);
    }

    /// Invokes a cached `t = 0 ms` extension item by its normalized label path. If live
    /// `IContextMenu` has already replied for `seq`, invokes immediately; otherwise queues it
    /// to fire automatically the instant `Reply::Menu` arrives.
    pub fn invoke_pending_extension(&self, seq: u64, label_path: String) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        if let Some((live_seq, ref map)) = g.last_live_items
            && live_seq == seq
        {
            if let Some(win32_id) = resolve_live_id(map, &label_path) {
                invoke_active_host(&mut g, &self.inner, seq, win32_id);
            } else if let Some(host) = g.active.as_mut() {
                let _ = host.send(&HostRequest::Release { seq });
            }
            return;
        }
        if g.last_target.as_ref().is_some_and(|(s, _, _)| *s == seq) {
            g.pending_invoke = Some((seq, label_path));
        }
    }

    pub fn invoke_send_to(&self, seq: u64, idx: usize, selected: Vec<PathBuf>) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        let target = g
            .send_to_targets
            .get(&seq)
            .and_then(|list| list.get(idx))
            .map(|t| t.path.clone())
            .or_else(|| {
                shell_send_to::cached_targets_only()
                    .and_then(|list| list.into_iter().nth(idx))
                    .map(|t| t.path)
            });
        let Some(target) = target else {
            return;
        };
        if g.active.is_none() {
            promote_spare(&mut g, &self.inner);
        }
        let id = g.next_id;
        g.next_id += 1;
        if let Some(mut host) = g.active.take() {
            let _ = host.send(&HostRequest::SendToInvoke {
                id,
                target,
                selected,
            });
            host.retire();
            promote_spare(&mut g, &self.inner);
        }
    }

    pub fn release(&self, seq: u64) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        g.send_to_targets.remove(&seq);
        if g.pending_invoke.as_ref().is_some_and(|(s, _)| *s == seq) {
            g.pending_invoke = None;
        }
        if let Some(host) = g.active.as_mut() {
            let _ = host.send(&HostRequest::Release { seq });
        }
    }

    pub fn shutdown(&self) {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(mut h) = g.active.take() {
                h.kill();
            }
            if let Some(mut s) = g.spare.take() {
                s.kill();
            }
        }
    }
}

impl Drop for ShellHostClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn promote_spare(g: &mut Inner, inner_arc: &Arc<Mutex<Inner>>) {
    if let Some(spare) = g.spare.take()
        && !spare.dead.load(Ordering::Acquire)
    {
        g.active = Some(spare);
    } else if let Some(h) = spawn_host(false, inner_arc) {
        g.active = Some(h);
    }
    ensure_spare(g, inner_arc);
}

fn invoke_active_host(
    g: &mut Inner,
    inner_arc: &Arc<Mutex<Inner>>,
    seq: u64,
    win32_id: u32,
) {
    let id = g.next_id;
    g.next_id += 1;
    if let Some(mut host) = g.active.take() {
        let _ = host.send(&HostRequest::Invoke { id, seq, win32_id });
        host.retire();
        promote_spare(g, inner_arc);
    }
}

fn ensure_spare(g: &mut Inner, inner_arc: &Arc<Mutex<Inner>>) {
    if g.spare
        .as_ref()
        .is_some_and(|s| !s.dead.load(Ordering::Acquire))
    {
        return;
    }
    if let Some(mut spare) = spawn_host(true, inner_arc) {
        let menus = learned::warmers();
        let defer = learned::slow_submenus();
        let blocked = g.blocked_extensions.clone();
        let _ = spare.send(&HostRequest::Warm {
            menus,
            defer,
            blocked,
            lang: crate::i18n::active_language().to_u8(),
        });
        g.spare = Some(spare);
    }
}

fn spawn_host(is_spare: bool, inner_arc: &Arc<Mutex<Inner>>) -> Option<LiveHost> {
    let exe = std::env::current_exe().ok()?;
    let mut cmd = Command::new(exe);
    cmd.arg(HOST_ARG);
    if is_spare {
        cmd.arg(SPARE_ARG);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().ok()?;
    let stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;

    let dead = Arc::new(AtomicBool::new(false));
    let in_flight: Arc<Mutex<Option<(u64, String, Instant)>>> = Arc::new(Mutex::new(None));
    let warming_kind: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let warm_kinds: Vec<String> = learned::warmers().into_iter().map(|w| w.kind).collect();

    let dead_r = Arc::clone(&dead);
    let flight_r = Arc::clone(&in_flight);
    let warming_r = Arc::clone(&warming_kind);
    let inner_r = Arc::clone(inner_arc);

    let _ = std::thread::Builder::new()
        .name("lynxmenu-host-reader".into())
        .spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(msg) = serde_json::from_str::<HostReply>(&line) else {
                    continue;
                };
                match msg.id {
                    WARM_REPLY => {
                        if let Ok(mut wk) = warming_r.lock() {
                            *wk = None;
                        }
                    }
                    WARMING_REPLY => {
                        if let Ok(Reply::Warming(idx)) = msg.result
                            && let Ok(mut wk) = warming_r.lock()
                        {
                            *wk = warm_kinds.get(idx).cloned();
                        }
                    }
                    STUCK_REPLY => {
                        if let Ok(Reply::Stuck {
                            secs,
                            phase,
                            modules,
                        }) = msg.result
                        {
                            log_anomaly(&format!(
                                "stuck read ({secs} s) at {phase}; modules: {}",
                                modules.join(", ")
                            ));
                        }
                    }
                    WARMED_DATA_REPLY => handle_warmed_reply(msg),
                    _ => handle_reply_msg(msg, &flight_r, &inner_r),
                }
            }
            dead_r.store(true, Ordering::Release);
            // If the host crashed mid-warm or mid-query, remember the offending kind.
            if let Ok(wk) = warming_r.lock()
                && let Some(kind) = wk.as_ref()
            {
                log_anomaly(&format!("shell-host crashed while warming '{kind}'"));
                learned::gave_up_on(kind);
            }
            if let Ok(mut f) = flight_r.lock()
                && let Some((_, kind, _)) = f.take()
            {
                log_anomaly(&format!("shell-host crashed while reading '{kind}'"));
                learned::gave_up_on(&kind);
            }
        });

    Some(LiveHost {
        child: Some(child),
        stdin: Some(stdin),
        reads: 0,
        dead,
        in_flight,
    })
}

fn handle_warmed_reply(msg: HostReply) {
    let Ok(reply) = msg.result else {
        return;
    };
    match reply {
        Reply::WarmedKind {
            key,
            hoisted,
            slow_submenus,
        } => {
            for s in slow_submenus {
                learned::record_slow_submenu(&s);
            }
            if let Some(ico @ lynxmenu_protocol::MenuIcon::Ico(_)) = &hoisted.terminal_icon {
                let _ = crate::shell_menu::terminal_icon(Some(ico.clone()));
            }
            shell_menu_cache::record_warmed(&key, &hoisted);
        }
        Reply::WarmedSendTo { targets } => {
            if !targets.is_empty() {
                shell_send_to::store_cached_targets(targets.clone());
                shell_menu_cache::record_send_to(&targets);
            }
        }
        _ => {}
    }
}

fn index_entries(entries: &[MenuEntry], parent_path: &str, out: &mut HashMap<String, u32>) {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                id,
                label,
                disabled: false,
                ..
            } if *id >= CMD_SHELL_EXT_BASE => {
                let win32_id = *id - CMD_SHELL_EXT_BASE;
                let norm = normalize_label(label);
                if !parent_path.is_empty() {
                    let full = format!("{parent_path}{}{norm}", shell_menu_cache::PATH_SEP);
                    out.entry(full).or_insert(win32_id);
                }
                out.entry(norm).or_insert(win32_id);
            }
            MenuEntry::Submenu {
                label, children, ..
            } => {
                let norm = normalize_label(label);
                let sub = if parent_path.is_empty() {
                    norm
                } else {
                    format!("{parent_path}{}{norm}", shell_menu_cache::PATH_SEP)
                };
                index_entries(children, &sub, out);
            }
            _ => {}
        }
    }
}

fn index_live_items(hoisted: &HoistedSlots, classic_items: &[MenuEntry]) -> HashMap<String, u32> {
    let mut map = HashMap::new();
    index_entries(&hoisted.drive_actions, "", &mut map);
    index_entries(&hoisted.primary_app_verbs, "", &mut map);
    if let Some(e) = &hoisted.open_with {
        index_entries(std::slice::from_ref(e), "", &mut map);
    }
    if let Some(e) = &hoisted.run_as_admin {
        index_entries(std::slice::from_ref(e), "", &mut map);
    }
    if let Some(e) = &hoisted.compress_to {
        index_entries(std::slice::from_ref(e), "", &mut map);
    }
    if let Some(e) = &hoisted.pin_quick_access {
        index_entries(std::slice::from_ref(e), "", &mut map);
    }
    if let Some(e) = &hoisted.pin_start {
        index_entries(std::slice::from_ref(e), "", &mut map);
    }
    if let Some(e) = &hoisted.favorites {
        index_entries(std::slice::from_ref(e), "", &mut map);
    }
    if let Some(share_id) = hoisted.share_id
        && share_id >= CMD_SHELL_EXT_BASE
    {
        map.entry("share".into())
            .or_insert(share_id - CMD_SHELL_EXT_BASE);
    }
    index_entries(&hoisted.app_extensions, "", &mut map);
    index_entries(classic_items, "", &mut map);
    map
}

fn resolve_live_id(map: &HashMap<String, u32>, label_path: &str) -> Option<u32> {
    if let Some(&id) = map.get(label_path) {
        return Some(id);
    }
    // Fall back to leaf label match if nesting changed, or Pin/Unpin / Add/Remove toggles.
    let leaf = label_path
        .rsplit(shell_menu_cache::PATH_SEP)
        .next()
        .unwrap_or(label_path);
    if let Some(&id) = map.get(leaf) {
        return Some(id);
    }
    match leaf {
        "pin to quick access" => map.get("unpin from quick access").copied(),
        "pin to start" => map.get("unpin from start").copied(),
        "add to favorites" => map.get("remove from favorites").copied(),
        _ => None,
    }
}

fn handle_reply_msg(
    msg: HostReply,
    in_flight: &Arc<Mutex<Option<(u64, String, Instant)>>>,
    inner_arc: &Arc<Mutex<Inner>>,
) {
    let Ok(reply) = msg.result else {
        return;
    };
    match reply {
        Reply::Menu {
            seq,
            hoisted,
            classic_items,
            lazy_submenus,
            slow_submenus,
            elapsed_ms: _,
            timings,
        } => {
            if let Ok(mut f) = in_flight.lock()
                && let Some((fid, kind, _)) = f.as_ref()
                && *fid == msg.id
            {
                learned::read_well(kind);
                *f = None;
            }
            for s in slow_submenus {
                learned::record_slow_submenu(&s);
            }
            if let Some(ico @ lynxmenu_protocol::MenuIcon::Ico(_)) = &hoisted.terminal_icon {
                let _ = crate::shell_menu::terminal_icon(Some(ico.clone()));
            }
            let Ok(mut g) = inner_arc.lock() else {
                return;
            };
            let Some((last_seq, target, can_paste)) = g.last_target.clone() else {
                return;
            };
            if last_seq != seq {
                return;
            }
            shell_menu_cache::record_live(&target, &hoisted);
            let live_map = index_live_items(&hoisted, &classic_items);

            // If the user clicked a cached `t = 0 ms` item before live IContextMenu finished,
            // resolve its real Win32 command ID and execute it immediately.
            if let Some((pseq, label_path)) = g.pending_invoke.take()
                && pseq == seq
            {
                if let Some(win32_id) = resolve_live_id(&live_map, &label_path) {
                    invoke_active_host(&mut g, inner_arc, seq, win32_id);
                } else if let Some(host) = g.active.as_mut() {
                    let _ = host.send(&HostRequest::Release { seq });
                }
                return;
            }

            // Build hydrated menu in `lynx-menu.exe` so `target.view` (`open_icon`, view/sort
            // flags), active UI language, and direct ShellNew/SendTo caches stay intact.
            let hydrated = build_menu_with_hoisted(&target, can_paste, Some(hoisted.as_ref()));
            g.last_live_items = Some((seq, live_map));
            let active_lazy: Vec<String> = lazy_submenus
                .into_iter()
                .filter(|l| {
                    has_submenu_label(&hydrated.items, l) || has_submenu_label(&classic_items, l)
                })
                .collect();
            let _ = g.update_tx.send_blocking(ShellMenuUpdate {
                seq,
                top_actions: hydrated.top_actions,
                items: hydrated.items,
                classic_items,
                lazy_submenus: active_lazy,
                timings,
            });
        }
        Reply::SendTo { seq, targets } => {
            if !targets.is_empty()
                && let Ok(mut g) = inner_arc.lock()
            {
                shell_send_to::store_cached_targets(targets.clone());
                shell_menu_cache::record_send_to(&targets);
                g.send_to_targets.insert(seq, targets.clone());
                let _ = g.send_to_tx.send_blocking(SendToUpdate { seq, targets });
            }
        }
        Reply::SubmenuFilled {
            seq,
            norm_label,
            children,
            elapsed_ms,
        } => {
            if elapsed_ms >= learned::SLOW_SUBMENU_MS {
                learned::record_slow_submenu(&norm_label);
            }
            if let Ok(g) = inner_arc.lock() {
                if !children.is_empty()
                    && let Some((_, target, _)) = g.last_target.as_ref().filter(|(s, _, _)| *s == seq)
                {
                    shell_menu_cache::record_submenu_children(target, &norm_label, &children);
                }
                let _ = g.submenu_tx.send_blocking(LazySubmenuUpdate {
                    seq,
                    norm_label,
                    children,
                });
            }
        }
        Reply::Warm
        | Reply::Warming(_)
        | Reply::WarmedKind { .. }
        | Reply::WarmedSendTo { .. }
        | Reply::Stuck { .. }
        | Reply::Invoked => {}
    }
}

use std::collections::HashMap;

#[cfg(test)]
mod tests {
    use super::*;
    use lynxmenu_protocol::MenuIcon;

    #[test]
    fn target_wire_preserves_view_snapshot_and_reply_keeps_open_icon() {
        let custom_ico = MenuIcon::Ico(vec![0, 0, 1, 0, 1, 0]);
        let pk = PROPERTYKEY {
            fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac),
            pid: 10,
        };
        let target = ExplorerTarget {
            folder: PathBuf::from(r"C:\Users\Test\Desktop"),
            selected: vec![PathBuf::from(r"C:\Users\Test\Desktop\App.lnk")],
            is_desktop: true,
            defview_hwnd: 1,
            top_hwnd: 2,
            source_hwnd: 3,
            lparam: 4,
            view: ViewSnapshot {
                view_mode: Some((4, 32)),
                folder_flags: 0x0000_0005,
                sort_col: Some((pk, -1)),
                has_slideshow: true,
                open_icon: Some(custom_ico.clone()),
            },
        };

        let wire = TargetWire::from_target(&target);
        let roundtrip = wire.into_target();
        assert_eq!(roundtrip.view.view_mode, Some((4, 32)));
        assert_eq!(roundtrip.view.folder_flags, 0x0000_0005);
        assert_eq!(roundtrip.view.sort_col, Some((pk, -1)));
        assert!(roundtrip.view.has_slideshow);
        assert!(roundtrip.view.open_icon.is_none());

        let (update_tx, update_rx) = async_channel::unbounded();
        let (submenu_tx, _submenu_rx) = async_channel::unbounded();
        let (send_to_tx, _send_to_rx) = async_channel::unbounded();
        let inner = Arc::new(Mutex::new(Inner {
            active: None,
            spare: None,
            next_id: 1,
            last_target: Some((7, target, false)),
            pending_invoke: None,
            last_live_items: None,
            send_to_targets: HashMap::new(),
            update_tx,
            submenu_tx,
            send_to_tx,
            blocked_extensions: Vec::new(),
            profiling: false,
        }));
        let in_flight = Arc::new(Mutex::new(None));
        let hoisted = HoistedSlots {
            primary_app_verbs: vec![MenuEntry::Item {
                id: 900,
                label: "Edit with Notepad++".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('n'),
            }],
            ..Default::default()
        };

        handle_reply_msg(
            HostReply {
                id: 1,
                result: Ok(Reply::Menu {
                    seq: 7,
                    hoisted: Box::new(hoisted),
                    classic_items: Vec::new(),
                    lazy_submenus: Vec::new(),
                    slow_submenus: Vec::new(),
                    elapsed_ms: 10,
                    timings: Vec::new(),
                }),
            },
            &in_flight,
            &inner,
        );

        let update = update_rx.try_recv().expect("hydrated menu update");
        assert!(matches!(
            update.items.first(),
            Some(MenuEntry::Item { icon: Some(ic), .. }) if *ic == custom_ico
        ));
        assert!(update.items.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, mnemonic: Some('n'), .. } if label == "Edit with Notepad++"
        )));
    }

    #[test]
    fn fast_click_resolver_matches_nested_and_toggle_labels() {
        let hoisted = HoistedSlots {
            primary_app_verbs: vec![MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE + 12,
                label: "Edit with Notepad++".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('n'),
            }],
            open_with: Some(MenuEntry::Submenu {
                label: "Open with".into(),
                disabled: false,
                children: vec![MenuEntry::Item {
                    id: CMD_SHELL_EXT_BASE + 34,
                    label: "Notepad".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: None,
                }],
                icon: None,
                mnemonic: None,
            }),
            pin_quick_access: Some(MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE + 56,
                label: "Unpin from Quick access".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }),
            share_id: Some(CMD_SHELL_EXT_BASE + 78),
            ..Default::default()
        };

        let map = index_live_items(&hoisted, &[]);
        assert_eq!(resolve_live_id(&map, "edit with notepad++"), Some(12));
        assert_eq!(
            resolve_live_id(&map, &format!("open with{}notepad", shell_menu_cache::PATH_SEP)),
            Some(34)
        );
        assert_eq!(resolve_live_id(&map, "pin to quick access"), Some(56));
        assert_eq!(resolve_live_id(&map, "share"), Some(78));
    }
}
