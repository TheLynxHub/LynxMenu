use lynxmenu_protocol::{MenuEntry, MenuIcon, encode_bgra_as_ico, parse_menu_label};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW,
    HBITMAP, HDC, HGDIOBJ, ReleaseDC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED,
    MFS_GRAYED, MFT_RADIOCHECK, MFT_SEPARATOR, MIIM_BITMAP, MIIM_CHECKMARKS, MIIM_FTYPE, MIIM_ID,
    MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
    SendMessageW, WM_INITMENUPOPUP, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
};
use windows::core::PWSTR;

use super::MAX_MENU_DEPTH;

pub(super) fn sync_sysmenu_item_states(
    items: &mut [MenuEntry],
    zoomed: bool,
    iconic: bool,
    style: u32,
) {
    let can_size = (style & WS_THICKFRAME.0) != 0;
    let can_min = (style & WS_MINIMIZEBOX.0) != 0;
    let can_max = (style & WS_MAXIMIZEBOX.0) != 0;
    for entry in items {
        if let MenuEntry::Item { id, disabled, .. } = entry {
            match *id & 0xFFF0 {
                x if x == SC_RESTORE => *disabled = !zoomed && !iconic,
                x if x == SC_MOVE => *disabled = zoomed || iconic,
                x if x == SC_SIZE => *disabled = !can_size || zoomed || iconic,
                x if x == SC_MINIMIZE => *disabled = !can_min || iconic,
                x if x == SC_MAXIMIZE => *disabled = !can_max || zoomed,
                _ => {}
            }
        }
    }
}

struct ScreenDc(HDC);

impl ScreenDc {
    fn acquire() -> Self {
        Self(unsafe { GetDC(None) })
    }
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe { ReleaseDC(None, self.0) };
        }
    }
}

fn is_valid_menu_bitmap(raw: isize) -> bool {
    !(-1..=11).contains(&raw)
}

fn hbitmap_to_ico_dc(hdc: HDC, hbmp: HBITMAP) -> Option<Vec<u8>> {
    if hdc.is_invalid() || !is_valid_menu_bitmap(hbmp.0 as isize) {
        return None;
    }
    let mut bm = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut bm).cast()),
        )
    };
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight == 0 {
        return None;
    }
    let w = bm.bmWidth as u32;
    let h = bm.bmHeight.unsigned_abs();
    if w > 128 || h > 128 {
        return None;
    }
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let lines = unsafe {
        GetDIBits(
            hdc,
            hbmp,
            0,
            h,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if lines == 0 {
        return None;
    }
    encode_bgra_as_ico(w, h, &mut pixels)
}

pub(super) unsafe fn read_hmenu(
    hmenu: HMENU,
    depth: usize,
    budget: &mut usize,
    init_hwnd: Option<HWND>,
) -> Vec<MenuEntry> {
    let dc = ScreenDc::acquire();
    unsafe { read_hmenu_with_dc(hmenu, depth, budget, init_hwnd, dc.0) }
}

unsafe fn read_hmenu_with_dc(
    hmenu: HMENU,
    depth: usize,
    budget: &mut usize,
    init_hwnd: Option<HWND>,
    hdc: HDC,
) -> Vec<MenuEntry> {
    if hmenu.is_invalid() || depth > MAX_MENU_DEPTH || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE
                | MIIM_STATE
                | MIIM_ID
                | MIIM_SUBMENU
                | MIIM_STRING
                | MIIM_BITMAP
                | MIIM_CHECKMARKS,
            dwTypeData: PWSTR(stack_buf.as_mut_ptr()),
            cch: stack_buf.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_err() {
            continue;
        }

        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(MenuEntry::Separator);
            continue;
        }

        let raw_label = if info.cch == 0 {
            String::new()
        } else if (info.cch as usize) < stack_buf.len() - 1 {
            String::from_utf16_lossy(&stack_buf[..info.cch as usize])
        } else {
            // Label hit the 128-unit stack buffer limit; re-query exact length once.
            let mut len_info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STRING,
                ..Default::default()
            };
            if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok()
                && len_info.cch > 0
            {
                let mut heap_buf = vec![0u16; len_info.cch as usize + 1];
                len_info.dwTypeData = PWSTR(heap_buf.as_mut_ptr());
                len_info.cch = heap_buf.len() as u32;
                if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok() {
                    String::from_utf16_lossy(&heap_buf[..len_info.cch as usize])
                } else {
                    String::new()
                }
            } else {
                String::from_utf16_lossy(&stack_buf[..info.cch as usize])
            }
        };

        let (label, shortcut, mnemonic) = parse_menu_label(&raw_label);
        if label.is_empty() {
            // Skip owner-drawn blank entries in v0.1 rather than showing empty rows.
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let radio = (info.fType & MFT_RADIOCHECK) == MFT_RADIOCHECK;
        let icon = hbitmap_to_ico_dc(hdc, info.hbmpItem)
            .or_else(|| {
                (!checked)
                    .then(|| hbitmap_to_ico_dc(hdc, info.hbmpUnchecked))
                    .flatten()
            })
            .map(MenuIcon::Ico);
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            if depth < MAX_MENU_DEPTH
                && let Some(owner) = init_hwnd
            {
                let before = unsafe { GetMenuItemCount(Some(info.hSubMenu)) };
                let _ = unsafe {
                    SendMessageW(
                        owner,
                        WM_INITMENUPOPUP,
                        Some(WPARAM(info.hSubMenu.0 as usize)),
                        Some(LPARAM(pos as isize)),
                    )
                };
                let after = unsafe { GetMenuItemCount(Some(info.hSubMenu)) };
                if before > 0 && after <= 0 {
                    continue;
                }
            }
            let children =
                unsafe { read_hmenu_with_dc(info.hSubMenu, depth + 1, budget, init_hwnd, hdc) };
            out.push(MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            });
        } else {
            out.push(MenuEntry::Item {
                id: info.wID,
                label,
                shortcut,
                disabled,
                checked,
                radio,
                icon,
                mnemonic,
            });
        }
    }

    out
}
