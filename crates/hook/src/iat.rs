use std::ffi::{CStr, c_void};
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::Win32::System::Diagnostics::Debug::{
    IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT, IMAGE_DIRECTORY_ENTRY_IMPORT, IMAGE_NT_HEADERS64,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
use windows::Win32::System::SystemServices::{
    IMAGE_DOS_HEADER, IMAGE_DOS_SIGNATURE, IMAGE_IMPORT_BY_NAME, IMAGE_IMPORT_DESCRIPTOR,
    IMAGE_NT_SIGNATURE, IMAGE_ORDINAL_FLAG64,
};
use windows::core::{PCSTR, PCWSTR, s, w};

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

pub struct IatPatch {
    slot: AtomicPtr<*const c_void>,
    original: AtomicPtr<c_void>,
}

impl IatPatch {
    const fn new() -> Self {
        Self {
            slot: AtomicPtr::new(std::ptr::null_mut()),
            original: AtomicPtr::new(std::ptr::null_mut()),
        }
    }

    pub fn original(&self) -> *const c_void {
        self.original.load(Ordering::Acquire)
    }

    unsafe fn patch(
        &self,
        slot: *mut *const c_void,
        orig_override: Option<*const c_void>,
        hook_fn: *const c_void,
    ) -> bool {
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

        let orig = orig_override.unwrap_or_else(|| unsafe { *slot });
        self.original.store(orig.cast_mut(), Ordering::Release);
        self.slot.store(slot, Ordering::Release);
        unsafe { *slot = hook_fn };

        let mut ignored = PAGE_PROTECTION_FLAGS(0);
        let _ = unsafe {
            VirtualProtect(
                slot.cast(),
                size_of::<*const c_void>(),
                old_protect,
                &raw mut ignored,
            )
        };
        true
    }

    unsafe fn restore(&self) {
        let slot = self.slot.swap(std::ptr::null_mut(), Ordering::AcqRel);
        let orig = self.original.load(Ordering::Acquire);
        if slot.is_null() || orig.is_null() {
            return;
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
        .is_ok()
        {
            unsafe { *slot = orig };
            let mut ignored = PAGE_PROTECTION_FLAGS(0);
            let _ = unsafe {
                VirtualProtect(
                    slot.cast(),
                    size_of::<*const c_void>(),
                    old_protect,
                    &raw mut ignored,
                )
            };
        }
    }
}

static TRACK_POPUP_PATCH: IatPatch = IatPatch::new();
static QUERY_SERVICE_PATCHES: [IatPatch; 3] = [IatPatch::new(), IatPatch::new(), IatPatch::new()];
static CO_CREATE_PATCHES: [IatPatch; 3] = [IatPatch::new(), IatPatch::new(), IatPatch::new()];

pub fn original_fn() -> *const c_void {
    TRACK_POPUP_PATCH.original()
}

pub fn original_query_service() -> *const c_void {
    QUERY_SERVICE_PATCHES[0].original()
}

pub fn original_co_create_instance() -> *const c_void {
    CO_CREATE_PATCHES[0].original()
}

/// Patches `user32.dll`'s Import Address Table entry for `NtUserTrackPopupMenuEx`.
///
/// Both `TrackPopupMenu` and `TrackPopupMenuEx` in `user32.dll` funnel through this single
/// `win32u.dll` import, so patching one pointer catches every classic popup menu in `explorer.exe`
/// without any assembly trampolines.
pub unsafe fn install(hook_fn: *const c_void) -> bool {
    let Ok(module) = (unsafe { GetModuleHandleW(w!("user32.dll")) }) else {
        return false;
    };
    let Some(slot) = (unsafe { find_import_slot(module.0 as *const u8, "NtUserTrackPopupMenuEx") })
    else {
        return false;
    };
    unsafe { TRACK_POPUP_PATCH.patch(slot, None, hook_fn) }
}

/// Patches `IUnknown_QueryService` and `CoCreateInstance` across `shell32.dll` (delay-IAT),
/// `windows.storage.dll` (delay-IAT), and `explorerframe.dll` (IAT) so LynxMenu dynamically
/// toggles between the default modern Windows 11 XAML menu and LynxMenu without writing
/// `HKCU` CLSID overrides (which would force `Ctrl+Right-Click` to show the old Win32 menu).
pub unsafe fn install_shell_hooks(
    query_service_hook: *const c_void,
    co_create_hook: *const c_void,
) -> (bool, bool) {
    let qs_orig = unsafe { resolve_export(w!("shcore.dll"), s!("IUnknown_QueryService")) };
    let cci_orig = unsafe { resolve_export(w!("combase.dll"), s!("CoCreateInstance")) };

    let targets: &[(PCWSTR, bool)] = &[
        (w!("shell32.dll"), true),
        (w!("windows.storage.dll"), true),
        (w!("explorerframe.dll"), false),
    ];

    let mut qs_ok = false;
    let mut cci_ok = false;
    for (idx, &(dll, is_delay)) in targets.iter().enumerate() {
        let Ok(hmod) = (unsafe { GetModuleHandleW(dll) }) else {
            continue;
        };
        let base = hmod.0 as *const u8;
        if let Some(orig) = qs_orig {
            let slot = unsafe {
                if is_delay {
                    find_delay_import_slot(base, "IUnknown_QueryService")
                } else {
                    find_import_slot(base, "IUnknown_QueryService")
                }
            };
            if let Some(s) = slot {
                qs_ok |= unsafe { QUERY_SERVICE_PATCHES[idx].patch(s, Some(orig), query_service_hook) };
            }
        }
        if let Some(orig) = cci_orig {
            let slot = unsafe {
                if is_delay {
                    find_delay_import_slot(base, "CoCreateInstance")
                } else {
                    find_import_slot(base, "CoCreateInstance")
                }
            };
            if let Some(s) = slot {
                cci_ok |= unsafe { CO_CREATE_PATCHES[idx].patch(s, Some(orig), co_create_hook) };
            }
        }
    }

    (qs_ok, cci_ok)
}

pub unsafe fn uninstall() {
    unsafe {
        for p in &CO_CREATE_PATCHES {
            p.restore();
        }
        for p in &QUERY_SERVICE_PATCHES {
            p.restore();
        }
        TRACK_POPUP_PATCH.restore();
    }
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
    name_table_rva: u32,
    iat_rva: u32,
    target_func: &str,
) -> Option<*mut *const c_void> {
    if name_table_rva == 0 || iat_rva == 0 {
        return None;
    }
    let mut orig_thunk = unsafe { base.add(name_table_rva as usize).cast::<u64>() };
    let mut iat_thunk =
        unsafe { base.add(iat_rva as usize).cast_mut().cast::<*const c_void>() };

    while unsafe { *orig_thunk } != 0 {
        let val = unsafe { *orig_thunk };
        if (val & IMAGE_ORDINAL_FLAG64) == 0 {
            let import_by_name =
                unsafe { base.add(val as usize).cast::<IMAGE_IMPORT_BY_NAME>() };
            let name_ptr = unsafe { (*import_by_name).Name.as_ptr().cast::<i8>() };
            if let Ok(name) = unsafe { CStr::from_ptr(name_ptr) }.to_str()
                && name == target_func
            {
                return Some(iat_thunk);
            }
        }
        orig_thunk = unsafe { orig_thunk.add(1) };
        iat_thunk = unsafe { iat_thunk.add(1) };
    }
    None
}

unsafe fn find_import_slot(base: *const u8, target_func: &str) -> Option<*mut *const c_void> {
    let nt = unsafe { nt_headers(base) }?;
    let import_dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT.0 as usize];
    if import_dir.VirtualAddress == 0 {
        return None;
    }

    let mut desc =
        unsafe { base.add(import_dir.VirtualAddress as usize).cast::<IMAGE_IMPORT_DESCRIPTOR>() };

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
        // Bit 0 indicates RVA-based descriptors (standard on PE64).
        if (unsafe { (*desc).attributes } & 1) != 0 {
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
        }
        desc = unsafe { desc.add(1) };
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::LibraryLoader::LoadLibraryW;
    use windows::Win32::UI::WindowsAndMessaging::{
        HMENU, TPMPARAMS, TrackPopupMenu, TrackPopupMenuEx,
    };

    static HOOK_CALLED: AtomicBool = AtomicBool::new(false);

    unsafe extern "system" fn test_hook(
        _hmenu: HMENU,
        _flags: u32,
        _x: i32,
        _y: i32,
        _hwnd: HWND,
        _lptpm: *const TPMPARAMS,
    ) -> i32 {
        HOOK_CALLED.store(true, Ordering::SeqCst);
        12345
    }

    #[test]
    fn hooking_user32_iat_intercepts_track_popup_menu_ex() {
        let module = unsafe { LoadLibraryW(w!("user32.dll")) }.expect("load user32.dll");
        let slot = unsafe { find_import_slot(module.0 as *const u8, "NtUserTrackPopupMenuEx") };
        assert!(slot.is_some(), "expected NtUserTrackPopupMenuEx in user32.dll IAT");

        assert!(unsafe { install(test_hook as *const c_void) }, "iat::install failed");

        let ret_ex = unsafe { TrackPopupMenuEx(HMENU::default(), 0, 0, 0, HWND::default(), None) };
        let caught_ex = HOOK_CALLED.swap(false, Ordering::SeqCst);

        let ret_plain = unsafe { TrackPopupMenu(HMENU::default(), Default::default(), 0, 0, Some(0), HWND::default(), None) };
        let caught_plain = HOOK_CALLED.swap(false, Ordering::SeqCst);

        unsafe { uninstall() };

        assert!(caught_ex, "TrackPopupMenuEx did NOT go through NtUserTrackPopupMenuEx IAT (ret={ret_ex:?})");
        assert_eq!(ret_ex.0, 12345);
        assert!(caught_plain, "TrackPopupMenu did NOT go through NtUserTrackPopupMenuEx IAT (ret={ret_plain:?})");
        assert_eq!(ret_plain.0, 12345);
    }

    #[test]
    fn shell32_delay_imports_exist_for_dynamic_toggle() {
        let shell32 = unsafe { LoadLibraryW(w!("shell32.dll")) }.expect("load shell32.dll");
        let _shcore = unsafe { LoadLibraryW(w!("shcore.dll")) }.expect("load shcore.dll");
        let _combase = unsafe { LoadLibraryW(w!("combase.dll")) }.expect("load combase.dll");

        let base = shell32.0 as *const u8;
        assert!(
            unsafe { find_delay_import_slot(base, "IUnknown_QueryService") }.is_some(),
            "expected IUnknown_QueryService in shell32.dll delay-IAT"
        );
        assert!(
            unsafe { find_delay_import_slot(base, "CoCreateInstance") }.is_some(),
            "expected CoCreateInstance in shell32.dll delay-IAT"
        );
        assert!(unsafe { resolve_export(w!("shcore.dll"), s!("IUnknown_QueryService")) }.is_some());
        assert!(unsafe { resolve_export(w!("combase.dll"), s!("CoCreateInstance")) }.is_some());
    }
}
