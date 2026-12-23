//! Pre-instantiation COM blocker for `--shell-host`.
//!
//! Patches `CoCreateInstance` IAT and delay-load IAT entries in Windows shell DLLs inside the
//! isolated `--shell-host` process (never inside `explorer.exe`). When a requested CLSID matches
//! the active blocklist for `IContextMenu`, `IContextMenu2`, `IContextMenu3`, or
//! `IExplorerCommand`, it returns `E_NOINTERFACE` before the third-party DLL or UWP server loads.

use std::ffi::{CStr, c_void};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use windows::Win32::Foundation::{E_NOINTERFACE, REGDB_E_CLASSNOTREG};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER};
use windows::Win32::System::Diagnostics::Debug::{
    IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT, IMAGE_DIRECTORY_ENTRY_IMPORT, IMAGE_NT_HEADERS64,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
use windows::Win32::System::SystemServices::{
    IMAGE_DOS_HEADER, IMAGE_DOS_SIGNATURE, IMAGE_IMPORT_BY_NAME, IMAGE_IMPORT_DESCRIPTOR,
    IMAGE_NT_SIGNATURE, IMAGE_ORDINAL_FLAG64,
};
use windows::Win32::UI::Shell::{IContextMenu, IContextMenu2, IContextMenu3, IExplorerCommand};
use windows::core::{GUID, HRESULT, Interface, PCSTR, PCWSTR, s, w};

type CoCreateInstanceFn = unsafe extern "system" fn(
    *const GUID,
    *mut c_void,
    u32,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;
type SHCoCreateInstanceFn = unsafe extern "system" fn(
    PCWSTR,
    *const GUID,
    *mut c_void,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;

#[repr(C)]
struct ImageDelayloadDescriptor {
    attributes: u32,
    dll_name_rva: u32,
    module_handle_rva: u32,
    import_address_table_rva: u32,
    import_name_table_rva: u32,
    bound_import_address_table_rva: u32,
    unload_information_table_rva: u32,
    time_date_stamp: u32,
}

const TARGET_MODULES: &[PCWSTR] = &[
    w!("shell32.dll"),
    w!("windows.storage.dll"),
    w!("shcore.dll"),
    w!("explorerframe.dll"),
];

const MAX_TIMINGS: usize = 128;

/// Timing sample captured for a single `IContextMenu` / `IExplorerCommand` activation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionTiming {
    pub clsid: String,
    pub elapsed_us: u64,
    pub is_local_server: bool,
    pub blocked: bool,
}

static ORIGINAL_CCI: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static ORIGINAL_SH_CCI: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
static HAS_BLOCKED: AtomicBool = AtomicBool::new(false);
static PROFILING: AtomicBool = AtomicBool::new(false);
static BLOCKED_COUNT: AtomicUsize = AtomicUsize::new(0);
static BLOCKED_LIST: OnceLock<Mutex<Vec<GUID>>> = OnceLock::new();
static TIMINGS: OnceLock<Mutex<Vec<ExtensionTiming>>> = OnceLock::new();
static PATCHED_SLOTS: OnceLock<Mutex<Vec<usize>>> = OnceLock::new();

fn blocked_list() -> &'static Mutex<Vec<GUID>> {
    BLOCKED_LIST.get_or_init(|| Mutex::new(Vec::new()))
}

fn timings_list() -> &'static Mutex<Vec<ExtensionTiming>> {
    TIMINGS.get_or_init(|| Mutex::new(Vec::new()))
}

fn patched_slots() -> &'static Mutex<Vec<usize>> {
    PATCHED_SLOTS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Parses a CLSID string with or without surrounding `{...}` braces (case-insensitive).
pub fn parse_guid(raw: &str) -> Option<GUID> {
    let s = raw.trim();
    let hex = s
        .strip_prefix('{')
        .and_then(|v| v.strip_suffix('}'))
        .unwrap_or(s);
    let mut parts = hex.split('-');
    let p1 = parts.next()?;
    let p2 = parts.next()?;
    let p3 = parts.next()?;
    let p4 = parts.next()?;
    let p5 = parts.next()?;
    if parts.next().is_some()
        || p1.len() != 8
        || p2.len() != 4
        || p3.len() != 4
        || p4.len() != 4
        || p5.len() != 12
    {
        return None;
    }
    let data1 = u32::from_str_radix(p1, 16).ok()?;
    let data2 = u16::from_str_radix(p2, 16).ok()?;
    let data3 = u16::from_str_radix(p3, 16).ok()?;
    let mut data4 = [0u8; 8];
    data4[0] = u8::from_str_radix(&p4[0..2], 16).ok()?;
    data4[1] = u8::from_str_radix(&p4[2..4], 16).ok()?;
    for i in 0..6 {
        data4[2 + i] = u8::from_str_radix(&p5[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(GUID::from_values(data1, data2, data3, data4))
}

/// Formats a `GUID` as uppercase `"{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}"`.
pub fn format_guid(g: &GUID) -> String {
    format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7],
    )
}

/// Normalizes and deduplicates valid CLSID strings into uppercase braced form.
pub fn normalize_clsids(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        if let Some(g) = parse_guid(item) {
            let norm = format_guid(&g);
            if !out.contains(&norm) {
                out.push(norm);
            }
        }
    }
    out
}

/// Updates the active blocked CLSID list.
pub fn set_blocked(clsids: &[String]) {
    let parsed: Vec<GUID> = clsids.iter().filter_map(|s| parse_guid(s)).collect();
    let any = !parsed.is_empty();
    if let Ok(mut guard) = blocked_list().lock() {
        *guard = parsed;
    }
    HAS_BLOCKED.store(any, Ordering::Release);
}

/// Enables or disables per-extension `CoCreateInstance` timing collection.
/// When disabled, hooks take a single relaxed atomic check with zero allocation or timer cost.
pub fn set_profiling(enabled: bool) {
    PROFILING.store(enabled, Ordering::Release);
}

/// Clears any buffered timing samples before starting a profiled query.
pub fn clear_timings() {
    if let Ok(mut list) = timings_list().lock() {
        list.clear();
    }
}

/// Drains timing samples captured since the last `clear_timings` / `take_timings` call.
pub fn take_timings() -> Vec<ExtensionTiming> {
    timings_list()
        .lock()
        .map(|mut list| std::mem::take(&mut *list))
        .unwrap_or_default()
}

fn record_timing(clsid: &GUID, elapsed_us: u64, is_local_server: bool, blocked: bool) {
    if *clsid == GUID::zeroed() {
        return;
    }
    let key = format_guid(clsid);
    let Ok(mut list) = timings_list().lock() else {
        return;
    };
    if let Some(existing) = list
        .iter_mut()
        .find(|t| t.clsid == key && t.is_local_server == is_local_server)
    {
        existing.elapsed_us = existing.elapsed_us.max(elapsed_us);
        existing.blocked |= blocked;
        return;
    }
    if list.len() < MAX_TIMINGS {
        list.push(ExtensionTiming {
            clsid: key,
            elapsed_us,
            is_local_server,
            blocked,
        });
    }
}

/// Returns the number of `CoCreateInstance` calls blocked since process start (or last reset).
#[cfg(test)]
pub fn blocked_count() -> usize {
    BLOCKED_COUNT.load(Ordering::Relaxed)
}

#[cfg(test)]
pub fn reset_blocked_count() {
    BLOCKED_COUNT.store(0, Ordering::Relaxed);
}

/// Matches Nilesoft Shell's `CoCreateInstanceHook` filter:
/// - In-proc servers: block `IContextMenu`, `IContextMenu2`, `IContextMenu3`, `IExplorerCommand`.
/// - Local (UWP/out-of-proc) servers: block `IExplorerCommand`.
fn is_target_context_menu_call(dw_cls_context: u32, riid: &GUID) -> bool {
    let is_inproc = (dw_cls_context & CLSCTX_INPROC_SERVER.0) != 0;
    let is_local = (dw_cls_context & CLSCTX_LOCAL_SERVER.0) != 0;
    if is_inproc {
        *riid == IContextMenu::IID
            || *riid == IContextMenu2::IID
            || *riid == IContextMenu3::IID
            || *riid == IExplorerCommand::IID
    } else {
        is_local && *riid == IExplorerCommand::IID
    }
}

fn is_clsid_blocked(clsid: &GUID) -> bool {
    blocked_list()
        .lock()
        .is_ok_and(|list| list.iter().any(|b| b == clsid))
}

#[cfg(test)]
fn should_block(clsid: &GUID, dw_cls_context: u32, riid: &GUID) -> bool {
    HAS_BLOCKED.load(Ordering::Relaxed)
        && is_target_context_menu_call(dw_cls_context, riid)
        && is_clsid_blocked(clsid)
}

unsafe extern "system" fn hooked_co_create_instance(
    rclsid: *const GUID,
    punk_outer: *mut c_void,
    dw_cls_context: u32,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let has_blocked = HAS_BLOCKED.load(Ordering::Relaxed);
    let profiling = PROFILING.load(Ordering::Relaxed);
    if (has_blocked || profiling) && !rclsid.is_null() && !riid.is_null() {
        let (is_target, is_local, block) = std::panic::catch_unwind(|| {
            let clsid = unsafe { *rclsid };
            let iface = unsafe { *riid };
            let target = is_target_context_menu_call(dw_cls_context, &iface);
            let local = (dw_cls_context & CLSCTX_LOCAL_SERVER.0) != 0
                && (dw_cls_context & CLSCTX_INPROC_SERVER.0) == 0;
            let blk = target && has_blocked && is_clsid_blocked(&clsid);
            (target, local, blk)
        })
        .unwrap_or((false, false, false));
        if block {
            if !ppv.is_null() {
                unsafe { *ppv = std::ptr::null_mut() };
            }
            BLOCKED_COUNT.fetch_add(1, Ordering::Relaxed);
            if profiling {
                let _ = std::panic::catch_unwind(|| {
                    record_timing(unsafe { &*rclsid }, 0, is_local, true);
                });
            }
            return E_NOINTERFACE;
        }
        if profiling && is_target {
            let orig = ORIGINAL_CCI.load(Ordering::Acquire);
            if orig.is_null() {
                return REGDB_E_CLASSNOTREG;
            }
            let func: CoCreateInstanceFn =
                unsafe { std::mem::transmute::<*const c_void, CoCreateInstanceFn>(orig) };
            let started = Instant::now();
            let hr = unsafe { func(rclsid, punk_outer, dw_cls_context, riid, ppv) };
            let elapsed_us = started.elapsed().as_micros() as u64;
            let _ = std::panic::catch_unwind(|| {
                record_timing(unsafe { &*rclsid }, elapsed_us, is_local, false);
            });
            return hr;
        }
    }

    let orig = ORIGINAL_CCI.load(Ordering::Acquire);
    if orig.is_null() {
        return REGDB_E_CLASSNOTREG;
    }
    let func: CoCreateInstanceFn =
        unsafe { std::mem::transmute::<*const c_void, CoCreateInstanceFn>(orig) };
    unsafe { func(rclsid, punk_outer, dw_cls_context, riid, ppv) }
}

unsafe extern "system" fn hooked_sh_co_create_instance(
    psz_clsid: PCWSTR,
    pclsid: *const GUID,
    punk_outer: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    let has_blocked = HAS_BLOCKED.load(Ordering::Relaxed);
    let profiling = PROFILING.load(Ordering::Relaxed);
    if (has_blocked || profiling) && !riid.is_null() {
        let parsed = std::panic::catch_unwind(|| {
            let clsid = if !pclsid.is_null() {
                unsafe { *pclsid }
            } else if !psz_clsid.is_null() {
                let text = unsafe { psz_clsid.to_string() }.ok()?;
                parse_guid(&text)?
            } else {
                return None;
            };
            let iface = unsafe { *riid };
            let target = is_target_context_menu_call(CLSCTX_INPROC_SERVER.0, &iface);
            let blk = target && has_blocked && is_clsid_blocked(&clsid);
            Some((clsid, target, blk))
        })
        .ok()
        .flatten();
        if let Some((clsid, is_target, block)) = parsed {
            if block {
                if !ppv.is_null() {
                    unsafe { *ppv = std::ptr::null_mut() };
                }
                BLOCKED_COUNT.fetch_add(1, Ordering::Relaxed);
                if profiling {
                    let _ = std::panic::catch_unwind(|| {
                        record_timing(&clsid, 0, false, true);
                    });
                }
                return E_NOINTERFACE;
            }
            if profiling && is_target {
                let orig = ORIGINAL_SH_CCI.load(Ordering::Acquire);
                if orig.is_null() {
                    return REGDB_E_CLASSNOTREG;
                }
                let func: SHCoCreateInstanceFn =
                    unsafe { std::mem::transmute::<*const c_void, SHCoCreateInstanceFn>(orig) };
                let started = Instant::now();
                let hr = unsafe { func(psz_clsid, pclsid, punk_outer, riid, ppv) };
                let elapsed_us = started.elapsed().as_micros() as u64;
                let _ = std::panic::catch_unwind(|| {
                    record_timing(&clsid, elapsed_us, false, false);
                });
                return hr;
            }
        }
    }

    let orig = ORIGINAL_SH_CCI.load(Ordering::Acquire);
    if orig.is_null() {
        return REGDB_E_CLASSNOTREG;
    }
    let func: SHCoCreateInstanceFn =
        unsafe { std::mem::transmute::<*const c_void, SHCoCreateInstanceFn>(orig) };
    unsafe { func(psz_clsid, pclsid, punk_outer, riid, ppv) }
}

/// Idempotently patches `CoCreateInstance` and `SHCoCreateInstance` IAT and delay-load IAT slots
/// in Windows shell DLLs. Returns the number of newly patched slots.
pub fn install() -> usize {
    // Ensure core shell DLLs are loaded so windows.storage.dll is patched before first query.
    unsafe {
        let _ = LoadLibraryW(w!("shell32.dll"));
        let _ = LoadLibraryW(w!("windows.storage.dll"));
    }

    let cci_hook = hooked_co_create_instance as *const () as *const c_void;
    let sh_cci_hook = hooked_sh_co_create_instance as *const () as *const c_void;

    if let Some(orig) = unsafe {
        resolve_export(w!("combase.dll"), s!("CoCreateInstance"))
            .or_else(|| resolve_export(w!("ole32.dll"), s!("CoCreateInstance")))
    } {
        let _ = ORIGINAL_CCI.compare_exchange(
            std::ptr::null_mut(),
            orig as *mut c_void,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
    if let Some(orig) = unsafe { resolve_export(w!("shell32.dll"), s!("SHCoCreateInstance")) } {
        let _ = ORIGINAL_SH_CCI.compare_exchange(
            std::ptr::null_mut(),
            orig as *mut c_void,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    let mut newly_patched = 0;
    for &module_name in TARGET_MODULES {
        let Ok(hmod) = (unsafe { GetModuleHandleW(module_name) }) else {
            continue;
        };
        let base = hmod.0 as *const u8;
        if let Some(slot) = unsafe { find_import_slot(base, "CoCreateInstance") }
            && patch_slot(slot, cci_hook, &ORIGINAL_CCI)
        {
            newly_patched += 1;
        }
        if let Some(slot) = unsafe { find_delay_import_slot(base, "CoCreateInstance") }
            && patch_slot(slot, cci_hook, &ORIGINAL_CCI)
        {
            newly_patched += 1;
        }
        if let Some(slot) = unsafe { find_import_slot(base, "SHCoCreateInstance") }
            && patch_slot(slot, sh_cci_hook, &ORIGINAL_SH_CCI)
        {
            newly_patched += 1;
        }
        if let Some(slot) = unsafe { find_delay_import_slot(base, "SHCoCreateInstance") }
            && patch_slot(slot, sh_cci_hook, &ORIGINAL_SH_CCI)
        {
            newly_patched += 1;
        }
    }
    newly_patched
}

fn patch_slot(
    slot: *mut *const c_void,
    hook_fn: *const c_void,
    orig_store: &AtomicPtr<c_void>,
) -> bool {
    let slot_addr = slot as usize;
    let Ok(mut seen) = patched_slots().lock() else {
        return false;
    };
    if seen.contains(&slot_addr) {
        return false;
    }

    let mut old_protect = PAGE_PROTECTION_FLAGS(0);
    if unsafe {
        VirtualProtect(
            slot.cast(),
            size_of::<*const c_void>(),
            PAGE_READWRITE,
            &raw mut old_protect,
        )
    }
    .is_err()
    {
        return false;
    }

    let current = unsafe { *slot };
    if current == hook_fn {
        let mut _ignored = PAGE_PROTECTION_FLAGS(0);
        let _ = unsafe {
            VirtualProtect(
                slot.cast(),
                size_of::<*const c_void>(),
                old_protect,
                &raw mut _ignored,
            )
        };
        seen.push(slot_addr);
        return false;
    }
    if orig_store.load(Ordering::Acquire).is_null() && !current.is_null() {
        orig_store.store(current as *mut c_void, Ordering::Release);
    }

    unsafe { *slot = hook_fn };
    let mut _ignored = PAGE_PROTECTION_FLAGS(0);
    let _ = unsafe {
        VirtualProtect(
            slot.cast(),
            size_of::<*const c_void>(),
            old_protect,
            &raw mut _ignored,
        )
    };
    seen.push(slot_addr);
    true
}

unsafe fn resolve_export(module_name: PCWSTR, func_name: PCSTR) -> Option<*const c_void> {
    let hmod = unsafe { GetModuleHandleW(module_name) }.ok()?;
    let proc = unsafe { GetProcAddress(hmod, func_name) }?;
    Some(proc as *const c_void)
}

unsafe fn nt_headers(base: *const u8) -> Option<&'static IMAGE_NT_HEADERS64> {
    let dos = unsafe { &*(base.cast::<IMAGE_DOS_HEADER>()) };
    if dos.e_magic != IMAGE_DOS_SIGNATURE {
        return None;
    }
    let nt = unsafe { &*(base.offset(dos.e_lfanew as isize).cast::<IMAGE_NT_HEADERS64>()) };
    if nt.Signature != IMAGE_NT_SIGNATURE {
        return None;
    }
    Some(nt)
}

unsafe fn walk_thunks(
    base: *const u8,
    orig_thunk_rva: u32,
    first_thunk_rva: u32,
    target_func: &str,
) -> Option<*mut *const c_void> {
    let int_rva = if orig_thunk_rva != 0 {
        orig_thunk_rva
    } else {
        first_thunk_rva
    };
    let mut int_ptr = unsafe { base.add(int_rva as usize).cast::<u64>() };
    let mut iat_ptr = unsafe {
        base.add(first_thunk_rva as usize)
            .cast_mut()
            .cast::<*const c_void>()
    };
    while unsafe { *int_ptr } != 0 {
        let entry = unsafe { *int_ptr };
        if (entry & IMAGE_ORDINAL_FLAG64) == 0 {
            let ibn = unsafe { base.add(entry as usize).cast::<IMAGE_IMPORT_BY_NAME>() };
            let name = unsafe { CStr::from_ptr((*ibn).Name.as_ptr().cast()) };
            if name.to_bytes() == target_func.as_bytes() {
                return Some(iat_ptr);
            }
        }
        int_ptr = unsafe { int_ptr.add(1) };
        iat_ptr = unsafe { iat_ptr.add(1) };
    }
    None
}

unsafe fn find_import_slot(base: *const u8, target_func: &str) -> Option<*mut *const c_void> {
    let nt = unsafe { nt_headers(base) }?;
    let import_dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT.0 as usize];
    if import_dir.VirtualAddress == 0 {
        return None;
    }
    let mut desc = unsafe {
        base.add(import_dir.VirtualAddress as usize)
            .cast::<IMAGE_IMPORT_DESCRIPTOR>()
    };
    while unsafe { (*desc).Name } != 0 {
        let found = unsafe {
            walk_thunks(
                base,
                (*desc).Anonymous.OriginalFirstThunk,
                (*desc).FirstThunk,
                target_func,
            )
        };
        if found.is_some() {
            return found;
        }
        desc = unsafe { desc.add(1) };
    }
    None
}

unsafe fn find_delay_import_slot(base: *const u8, target_func: &str) -> Option<*mut *const c_void> {
    let nt = unsafe { nt_headers(base) }?;
    let delay_dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT.0 as usize];
    if delay_dir.VirtualAddress == 0 {
        return None;
    }
    let mut desc = unsafe {
        base.add(delay_dir.VirtualAddress as usize)
            .cast::<ImageDelayloadDescriptor>()
    };
    while unsafe { (*desc).dll_name_rva } != 0 {
        let found = unsafe {
            walk_thunks(
                base,
                (*desc).import_name_table_rva,
                (*desc).import_address_table_rva,
                target_func,
            )
        };
        if found.is_some() {
            return found;
        }
        desc = unsafe { desc.add(1) };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::Shell::IShellLinkW;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn parses_formats_and_deduplicates_clsids() {
        let g = parse_guid("{23170f69-40c1-278a-1000-000100020000}").expect("valid braced guid");
        assert_eq!(
            format_guid(&g),
            "{23170F69-40C1-278A-1000-000100020000}"
        );
        assert_eq!(
            parse_guid("23170F69-40C1-278A-1000-000100020000"),
            Some(g)
        );
        assert!(parse_guid("not-a-guid").is_none());
        assert!(parse_guid("{23170F69-40C1-278A-1000-00010002000}").is_none());

        let deduped = normalize_clsids(&[
            "{23170f69-40c1-278a-1000-000100020000}".into(),
            "23170F69-40C1-278A-1000-000100020000".into(),
            "invalid".into(),
        ]);
        assert_eq!(deduped, vec!["{23170F69-40C1-278A-1000-000100020000}"]);
    }

    #[test]
    fn matches_only_target_context_menu_interfaces_and_clsids() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let target = parse_guid("{23170F69-40C1-278A-1000-000100020000}").unwrap();
        let other = parse_guid("{11111111-2222-3333-4444-555555555555}").unwrap();
        set_blocked(&[format_guid(&target)]);

        assert!(should_block(&target, CLSCTX_INPROC_SERVER.0, &IContextMenu::IID));
        assert!(should_block(&target, CLSCTX_INPROC_SERVER.0, &IContextMenu2::IID));
        assert!(should_block(&target, CLSCTX_INPROC_SERVER.0, &IContextMenu3::IID));
        assert!(should_block(&target, CLSCTX_INPROC_SERVER.0, &IExplorerCommand::IID));
        assert!(should_block(&target, CLSCTX_LOCAL_SERVER.0, &IExplorerCommand::IID));

        // Local server IContextMenu and unrelated interfaces pass through.
        assert!(!should_block(&target, CLSCTX_LOCAL_SERVER.0, &IContextMenu::IID));
        assert!(!should_block(&target, CLSCTX_INPROC_SERVER.0, &IShellLinkW::IID));
        assert!(!should_block(&other, CLSCTX_INPROC_SERVER.0, &IContextMenu::IID));

        // Empty list disables fast-path check completely.
        set_blocked(&[]);
        assert!(!should_block(&target, CLSCTX_INPROC_SERVER.0, &IContextMenu::IID));
    }

    #[test]
    fn install_patches_real_windows_shell_co_create_instance() {
        // Ensure shell32 & windows.storage are loaded in this test process.
        unsafe {
            let _ = windows::Win32::System::LibraryLoader::LoadLibraryW(w!("shell32.dll"));
            let _ = windows::Win32::System::LibraryLoader::LoadLibraryW(w!("windows.storage.dll"));
        }
        let first = install();
        let second = install();
        assert!(first > 0 || !patched_slots().lock().unwrap().is_empty());
        assert_eq!(second, 0, "second install should be idempotent");
        assert!(!ORIGINAL_CCI.load(Ordering::Acquire).is_null());
    }

    #[test]
    fn blocks_installed_shell_extension_before_query_context_menu() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
        use windows::Win32::UI::Shell::{CMF_EXPLORE, CMF_NORMAL, SHBindToParent};
        use windows::Win32::UI::WindowsAndMessaging::{CreatePopupMenu, DestroyMenu};

        const SEVEN_ZIP_CLSID: &str = "{23170F69-40C1-278A-1000-000100020000}";

        let tmp = std::env::temp_dir().join("lynxmenu_com_block_test.txt");
        let _ = std::fs::write(&tmp, b"test");

        let _ = unsafe { OleInitialize(None) };
        install();

        let query_labels = |path: &std::path::Path| -> Vec<String> {
            let pidl = crate::shell_menu::parse_pidl(path).expect("parse pidl");
            let mut child: *mut windows::Win32::UI::Shell::Common::ITEMIDLIST =
                std::ptr::null_mut();
            let parent: windows::Win32::UI::Shell::IShellFolder =
                unsafe { SHBindToParent(pidl.ptr, Some(&raw mut child)) }.expect("bind parent");
            let cm = unsafe {
                parent.GetUIObjectOf::<IContextMenu>(
                    windows::Win32::Foundation::HWND::default(),
                    &[child.cast_const()],
                    None,
                )
            }
            .expect("GetUIObjectOf IContextMenu");
            let hmenu = unsafe { CreatePopupMenu() }.expect("CreatePopupMenu");
            let _ = unsafe { cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, CMF_NORMAL | CMF_EXPLORE) };
            let count = unsafe { windows::Win32::UI::WindowsAndMessaging::GetMenuItemCount(Some(hmenu)) };
            let mut labels = Vec::new();
            for i in 0..count {
                let mut buf = [0u16; 128];
                let mut mii = windows::Win32::UI::WindowsAndMessaging::MENUITEMINFOW {
                    cbSize: size_of::<windows::Win32::UI::WindowsAndMessaging::MENUITEMINFOW>() as u32,
                    fMask: windows::Win32::UI::WindowsAndMessaging::MIIM_STRING,
                    dwTypeData: windows::core::PWSTR(buf.as_mut_ptr()),
                    cch: buf.len() as u32,
                    ..Default::default()
                };
                if unsafe {
                    windows::Win32::UI::WindowsAndMessaging::GetMenuItemInfoW(
                        hmenu,
                        i as u32,
                        true,
                        &raw mut mii,
                    )
                }
                .is_ok()
                {
                    let label = String::from_utf16_lossy(&buf[..mii.cch as usize]);
                    if !label.is_empty() {
                        labels.push(label);
                    }
                }
            }
            let _ = unsafe { DestroyMenu(hmenu) };
            labels
        };

        // Block LynxMenu's own registered hook DLL from loading into the test binary and
        // overwriting CoCreateInstance IAT slots during the baseline QueryContextMenu call.
        let hook_clsid = lynxmenu_protocol::LYNXMENU_HANDLER_CLSID.to_string();

        // 1. Baseline: unblocked (aside from LynxMenu's own hook DLL).
        set_blocked(&[hook_clsid.clone()]);
        reset_blocked_count();
        let baseline = query_labels(&tmp);
        let has_7zip_baseline = baseline.iter().any(|l| l.to_ascii_lowercase().contains("7-zip"));

        // 2. Blocked: only assert blocking if 7-Zip is actually installed on this machine.
        if has_7zip_baseline {
            set_blocked(&[hook_clsid, SEVEN_ZIP_CLSID.to_string()]);
            reset_blocked_count();
            set_profiling(true);
            clear_timings();
            let after = query_labels(&tmp);
            let hits = blocked_count();
            let timings = take_timings();
            set_profiling(false);
            let has_7zip_after = after.iter().any(|l| l.to_ascii_lowercase().contains("7-zip"));
            let blocked_7zip = timings
                .iter()
                .any(|t| t.clsid.eq_ignore_ascii_case(SEVEN_ZIP_CLSID) && t.blocked);
            set_blocked(&[]);
            assert!(
                hits > 0 && blocked_7zip,
                "expected CoCreateInstance block hit for 7-Zip (hits={hits}, timings={timings:?}, baseline={baseline:?}, after={after:?})"
            );
            assert!(
                !has_7zip_after,
                "expected 7-Zip item to be absent when blocked (after={after:?})"
            );
        } else {
            set_blocked(&[]);
        }

        let _ = std::fs::remove_file(&tmp);
        unsafe { OleUninitialize() };
    }

    #[test]
    fn profiling_records_merges_and_ignores_zero_guid() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let g = parse_guid("{23170F69-40C1-278A-1000-000100020000}").unwrap();
        clear_timings();
        record_timing(&GUID::zeroed(), 500, false, false);
        record_timing(&g, 1200, false, false);
        record_timing(&g, 450, false, false);
        record_timing(&g, 2800, false, true);
        let out = take_timings();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].elapsed_us, 2800);
        assert!(out[0].blocked);
        assert!(take_timings().is_empty());
    }
}
