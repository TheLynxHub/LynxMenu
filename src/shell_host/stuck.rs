//! Tracks the active menu read inside `--shell-host` and samples the modules on the reading
//! thread's stack when a read appears stuck (5 s+) so slow or hung shell extensions can be named
//! in `%TEMP%\lynxmenu_host.log`.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE};
use windows::Win32::System::Diagnostics::Debug::{CONTEXT, GetThreadContext};
use windows::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQuery};
use windows::Win32::System::ProcessStatus::{
    K32EnumProcessModules, K32GetModuleFileNameExW, K32GetModuleInformation, MODULEINFO,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread,
    THREAD_GET_CONTEXT, THREAD_SUSPEND_RESUME,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Adding,
    Reading,
    Submenu(String),
}

impl Phase {
    fn describe(&self) -> String {
        match self {
            Self::Adding => "QueryContextMenu (extensions adding items)".into(),
            Self::Reading => "reading menu items".into(),
            Self::Submenu(label) => format!("filling \"{label}\""),
        }
    }
}

struct Busy {
    since: Instant,
    thread: u32,
    phase: Phase,
}

static BUSY: Mutex<Option<Busy>> = Mutex::new(None);

thread_local! {
    static TRACKED: Cell<bool> = const { Cell::new(false) };
}

pub fn begin() {
    TRACKED.set(true);
    if let Ok(mut guard) = BUSY.lock() {
        *guard = Some(Busy {
            since: Instant::now(),
            thread: unsafe { GetCurrentThreadId() },
            phase: Phase::Adding,
        });
    }
}

pub fn end() {
    TRACKED.set(false);
    if let Ok(mut guard) = BUSY.lock() {
        *guard = None;
    }
}

pub fn phase(phase: impl FnOnce() -> Phase) {
    if TRACKED.get()
        && let Ok(mut guard) = BUSY.lock()
        && let Some(busy) = guard.as_mut()
    {
        busy.phase = phase();
    }
}

pub struct StuckRead {
    pub secs: u64,
    pub phase: String,
    pub modules: Vec<String>,
}

const STACK_WORDS: usize = 8 * 1024;
const MODULES_KEPT: usize = 6;
const COMMON: &[&str] = &[
    "ntdll.dll",
    "kernelbase.dll",
    "kernel32.dll",
    "win32u.dll",
    "user32.dll",
    "ucrtbase.dll",
    "msvcrt.dll",
    "combase.dll",
    "rpcrt4.dll",
    "xtajit64.dll",
    "xtajit64se.dll",
];

/// Pauses the reading thread briefly to inspect return addresses on its stack. Call only after
/// a read has exceeded `STUCK_AFTER`.
pub fn whole_read_stuck() -> Option<StuckRead> {
    let (since, thread, phase) = BUSY
        .lock()
        .ok()?
        .as_ref()
        .map(|b| (b.since, b.thread, b.phase.clone()))?;
    let own = std::env::current_exe().ok().and_then(|exe| {
        exe.file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
    });
    let modules = stack_modules(thread)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            !COMMON.contains(&lower.as_str()) && own.as_ref() != Some(&lower)
        })
        .take(MODULES_KEPT)
        .collect();
    Some(StuckRead {
        secs: (since.elapsed() + Duration::from_millis(500)).as_secs(),
        phase: phase.describe(),
        modules,
    })
}

fn stack_modules(id: u32) -> Option<Vec<String>> {
    // Allocate before pausing the target thread to avoid deadlocking on the process heap lock.
    let mut words = vec![0usize; STACK_WORDS];
    let thread =
        unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT, false, id) }.ok()?;
    let copied = if unsafe { SuspendThread(thread) } != u32::MAX {
        let res = copy_stack(thread, &mut words);
        unsafe { ResumeThread(thread) };
        res
    } else {
        None
    };
    let _ = unsafe { CloseHandle(thread) };
    let (pc, len) = copied?;
    let modules = loaded_modules();
    let mut out = Vec::new();
    for addr in std::iter::once(pc).chain(words[..len].iter().copied()) {
        if let Some((_, _, name)) = modules
            .iter()
            .find(|(base, end, _)| (*base..*end).contains(&addr))
            && !out.contains(name)
        {
            out.push(name.clone());
        }
    }
    Some(out)
}

#[repr(C, align(16))]
struct Aligned(CONTEXT);

fn copy_stack(thread: HANDLE, words: &mut [usize]) -> Option<(usize, usize)> {
    let mut context = Aligned(unsafe { std::mem::zeroed() });
    context.0.ContextFlags = control_flags();
    unsafe { GetThreadContext(thread, &raw mut context.0) }.ok()?;
    let (sp, pc) = sp_pc(&context.0);
    let mut info = MEMORY_BASIC_INFORMATION::default();
    let got = unsafe {
        VirtualQuery(
            Some(sp as *const c_void),
            &raw mut info,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    if got == 0 || info.State != MEM_COMMIT {
        return Some((pc, 0));
    }
    let end = info.BaseAddress as usize + info.RegionSize;
    let len = (end.saturating_sub(sp) / size_of::<usize>()).min(words.len());
    unsafe { std::ptr::copy_nonoverlapping(sp as *const usize, words.as_mut_ptr(), len) };
    Some((pc, len))
}

#[cfg(target_arch = "x86_64")]
fn control_flags() -> windows::Win32::System::Diagnostics::Debug::CONTEXT_FLAGS {
    windows::Win32::System::Diagnostics::Debug::CONTEXT_CONTROL_AMD64
}

#[cfg(target_arch = "aarch64")]
fn control_flags() -> windows::Win32::System::Diagnostics::Debug::CONTEXT_FLAGS {
    windows::Win32::System::Diagnostics::Debug::CONTEXT_CONTROL_ARM64
}

#[cfg(target_arch = "x86_64")]
fn sp_pc(context: &CONTEXT) -> (usize, usize) {
    (context.Rsp as usize, context.Rip as usize)
}

#[cfg(target_arch = "aarch64")]
fn sp_pc(context: &CONTEXT) -> (usize, usize) {
    (context.Sp as usize, context.Pc as usize)
}

fn loaded_modules() -> Vec<(usize, usize, String)> {
    let process = unsafe { GetCurrentProcess() };
    let mut handles = vec![HMODULE::default(); 1024];
    let mut needed = 0u32;
    let ok = unsafe {
        K32EnumProcessModules(
            process,
            handles.as_mut_ptr(),
            u32::try_from(handles.len() * size_of::<HMODULE>()).unwrap_or(u32::MAX),
            &raw mut needed,
        )
    };
    if !ok.as_bool() {
        return Vec::new();
    }
    handles.truncate((needed as usize / size_of::<HMODULE>()).min(handles.len()));
    handles
        .into_iter()
        .filter_map(|module| {
            let mut info = MODULEINFO::default();
            let ok = unsafe {
                K32GetModuleInformation(
                    process,
                    module,
                    &raw mut info,
                    size_of::<MODULEINFO>() as u32,
                )
            };
            if !ok.as_bool() {
                return None;
            }
            let mut path = [0u16; 260];
            let len = unsafe { K32GetModuleFileNameExW(Some(process), Some(module), &mut path) };
            let path = String::from_utf16_lossy(&path[..len as usize]);
            let name = path.rsplit('\\').next().unwrap_or(&path).to_owned();
            let base = info.lpBaseOfDll as usize;
            Some((base, base + info.SizeOfImage as usize, name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn reports_phase_and_filters_common_modules() {
        let (ready, is_ready) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let worker = std::thread::spawn(move || {
            begin();
            phase(|| Phase::Submenu("Open with".into()));
            let _ = ready.send(());
            let _ = released.recv_timeout(Duration::from_secs(5));
            end();
        });
        is_ready.recv().expect("ready");
        std::thread::sleep(Duration::from_millis(30));
        let stuck = whole_read_stuck().expect("active read");
        assert_eq!(stuck.phase, "filling \"Open with\"");
        assert!(!stuck.modules.iter().any(|m| m.eq_ignore_ascii_case("ntdll.dll")));
        let _ = release.send(());
        worker.join().expect("join");
        assert!(whole_read_stuck().is_none());
    }
}
