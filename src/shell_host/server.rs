use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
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

use super::wire::{HostReply, HostRequest, Reply, STUCK_REPLY, WARM_REPLY, WARMED_DATA_REPLY, WARMING_REPLY};
use super::{SPARE_ARG, com_block, log_anomaly, stuck};
use crate::shell_host::learned::{StandIn, Warmer};
use crate::shell_menu::{
    ExplorerTarget, ExtSession, ViewSnapshot, build_classic_entries, build_ext_session_with_defer,
    create_ext_owner_window, fill_deferred_submenu, invoke_ext_command, partition_ext_entries,
    pump_sta_messages,
};
use crate::shell_menu_cache;
use crate::shell_send_to;

const STUCK_AFTER: Duration = Duration::from_secs(5);
const WARM_WAIT: Duration = Duration::from_millis(300);
const LINGER: Duration = Duration::from_secs(20);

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
    let mut shell_windows: Option<IShellWindows> = unsafe {
        windows::Win32::System::Com::CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)
    }
    .ok();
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
