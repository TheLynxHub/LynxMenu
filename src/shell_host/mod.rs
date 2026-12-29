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
mod server;
pub mod stuck;
#[cfg(test)]
mod tests;
mod wire;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lynxmenu_protocol::MenuEntry;

use crate::shell_menu::{
    CMD_SHELL_EXT_BASE, ExplorerTarget, HoistedSlots, ShellMenuUpdate, build_menu_with_hoisted,
    normalize_label,
};
use crate::shell_menu_cache;
use crate::shell_send_to::{self, SendToTarget};
use crate::shell_sources;

pub use server::{is_host, run_host};
pub(crate) use server::{clear_warm_cache, warm_cache_bytes};
use wire::{
    HostReply, HostRequest, Reply, STUCK_REPLY, TargetWire, WARM_REPLY, WARMED_DATA_REPLY,
    WARMING_REPLY,
};

pub const HOST_ARG: &str = "--shell-host";
pub(super) const SPARE_ARG: &str = "--spare";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const QUERY_TIMEOUT: Duration = Duration::from_secs(10);
const RECYCLE_AFTER: u32 = 60;

/// Logs anomalies (slow sources/submenus, stuck stack hints, kills, recycles) without touching
/// disk on fast normal right-clicks.
pub(super) fn log_anomaly(line: &str) {
    let path = std::env::temp_dir().join("lynxmenu_host.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn has_submenu_label(entries: &[MenuEntry], norm: &str) -> bool {
    entries.iter().any(|e| match e {
        MenuEntry::Submenu {
            label, children, ..
        } => normalize_label(label) == norm || has_submenu_label(children, norm),
        _ => false,
    })
}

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

pub(super) struct Inner {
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
        Reply::WarmedSendTo { targets } if !targets.is_empty() => {
            shell_send_to::store_cached_targets(targets.clone());
            shell_menu_cache::record_send_to(&targets);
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

pub(super) fn index_live_items(
    hoisted: &HoistedSlots,
    classic_items: &[MenuEntry],
) -> HashMap<String, u32> {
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

pub(super) fn resolve_live_id(map: &HashMap<String, u32>, label_path: &str) -> Option<u32> {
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

type InFlightRequest = Option<(u64, String, Instant)>;

fn handle_reply_msg(
    msg: HostReply,
    in_flight: &Arc<Mutex<InFlightRequest>>,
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
                    && let Some((_, target, _)) =
                        g.last_target.as_ref().filter(|(s, _, _)| *s == seq)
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
