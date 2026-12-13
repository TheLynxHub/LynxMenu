use std::ffi::{CStr, c_void};
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::Win32::System::Diagnostics::Debug::{
    IMAGE_DIRECTORY_ENTRY_IMPORT, IMAGE_NT_HEADERS64,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{PAGE_PROTECTION_FLAGS, PAGE_READWRITE, VirtualProtect};
use windows::Win32::System::SystemServices::{
    IMAGE_DOS_HEADER, IMAGE_DOS_SIGNATURE, IMAGE_IMPORT_BY_NAME, IMAGE_IMPORT_DESCRIPTOR,
    IMAGE_NT_SIGNATURE, IMAGE_ORDINAL_FLAG64,
};
use windows::core::w;

static IAT_SLOT: AtomicPtr<*const c_void> = AtomicPtr::new(std::ptr::null_mut());
static ORIGINAL_FN: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

pub fn original_fn() -> *const c_void {
    ORIGINAL_FN.load(Ordering::Acquire)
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
    let base = module.0 as *const u8;
    let Some(slot) = (unsafe { find_import_slot(base, "NtUserTrackPopupMenuEx") }) else {
        return false;
    };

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

    let orig = unsafe { *slot };
    ORIGINAL_FN.store(orig.cast_mut(), Ordering::Release);
    IAT_SLOT.store(slot, Ordering::Release);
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

pub unsafe fn uninstall() {
    let slot = IAT_SLOT.swap(std::ptr::null_mut(), Ordering::AcqRel);
    let orig = ORIGINAL_FN.load(Ordering::Acquire);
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

unsafe fn find_import_slot(base: *const u8, target_func: &str) -> Option<*mut *const c_void> {
    let dos = unsafe { &*(base.cast::<IMAGE_DOS_HEADER>()) };
    if dos.e_magic != IMAGE_DOS_SIGNATURE {
        return None;
    }
    let nt = unsafe { &*(base.offset(dos.e_lfanew as isize).cast::<IMAGE_NT_HEADERS64>()) };
    if nt.Signature != IMAGE_NT_SIGNATURE {
        return None;
    }

    let import_dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT.0 as usize];
    if import_dir.VirtualAddress == 0 {
        return None;
    }

    let mut desc =
        unsafe { base.add(import_dir.VirtualAddress as usize).cast::<IMAGE_IMPORT_DESCRIPTOR>() };

    while unsafe { (*desc).Name } != 0 {
        let orig_thunk_rva = unsafe { (*desc).Anonymous.OriginalFirstThunk };
        let first_thunk_rva = unsafe { (*desc).FirstThunk };
        if orig_thunk_rva != 0 && first_thunk_rva != 0 {
            let mut orig_thunk = unsafe { base.add(orig_thunk_rva as usize).cast::<u64>() };
            let mut iat_thunk =
                unsafe { base.add(first_thunk_rva as usize).cast_mut().cast::<*const c_void>() };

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
}
