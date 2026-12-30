use super::*;

pub(super) fn extract_hwnd_raw(window: &Window) -> isize {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return 0;
    };
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => win32.hwnd.get(),
        _ => 0,
    }
}

/// Configures 8px Windows 11 rounded corners, disables DWM's slow ~150ms open/close fade, and
/// swaps GPUI's plain accent blur for the real Win11 menu material (`DWMSBT_TRANSIENTWINDOW`):
/// only it has Acrylic's luminosity/saturation layer, which `SrcOver` tints can't reproduce.
pub(crate) fn configure_persistent_dwm(hwnd: HWND) {
    let corner = crate::ui_tweaks::POPUP_WINDOW_ROUNDING.dwm_preference();
    let disable_transitions = BOOL(1);
    let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
    disable_accent_blur(hwnd);
    keep_backdrop_active(hwnd);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop).cast(),
            size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&raw const disable_transitions).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

/// Sets the `SetWindowCompositionAttribute` accent policy:
/// - `state = 0` (`ACCENT_DISABLED`) lets DWM system backdrops (`DWMSBT_TRANSIENTWINDOW`) draw.
/// - `state = 2` (`ACCENT_ENABLE_TRANSPARENTGRADIENT`) with transparent gradient gives pure
///   per-pixel alpha DirectComposition (used by optical Liquid Glass).
pub(super) fn set_accent_policy(hwnd: HWND, state: u32, flags: u32) {
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        gradient: u32,
        animation: u32,
    }
    #[repr(C)]
    struct CompositionData {
        attrib: u32,
        data: *mut std::ffi::c_void,
        size: usize,
    }
    type Swca = unsafe extern "system" fn(HWND, *mut CompositionData) -> BOOL;
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else {
            return;
        };
        let Some(proc) = GetProcAddress(user32, windows::core::s!("SetWindowCompositionAttribute"))
        else {
            return;
        };
        let swca: Swca = std::mem::transmute(proc);
        let mut accent = AccentPolicy {
            state,
            flags,
            gradient: 0,
            animation: 0,
        };
        let mut data = CompositionData {
            attrib: 0x13, // WCA_ACCENT_POLICY
            data: (&raw mut accent).cast(),
            size: size_of::<AccentPolicy>(),
        };
        let _ = swca(hwnd, &raw mut data);
    }
}

pub(crate) fn disable_accent_blur(hwnd: HWND) {
    set_accent_policy(hwnd, 0, 0);
}

/// DWM renders system backdrops flat grey on inactive windows; `SWP_NOACTIVATE` popups are never
/// active, so mark the frame active (like native menus) to keep Acrylic on.
pub(crate) fn keep_backdrop_active(hwnd: HWND) {
    unsafe {
        let _ = SendMessageW(hwnd, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(0)));
    }
}

pub(crate) fn set_cloaked(hwnd: HWND, cloaked: bool) {
    let val = BOOL::from(cloaked);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            (&raw const val).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

pub(super) fn activate_hwnd(hwnd: HWND) {
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        if GetForegroundWindow() != hwnd {
            let nop = INPUT {
                r#type: INPUT_MOUSE,
                ..Default::default()
            };
            let _ = SendInput(&[nop], size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(hwnd);
        }
        if GetForegroundWindow() != hwnd {
            // Elevated-band UWP shell surfaces (e.g. Start menu / Power flyout) can refuse
            // foreground handoff; fall back to global Esc / outside-click dismissal.
            crate::taskbar_menu::set_global_dismiss(true);
        }
    }
}

pub(super) fn hsla_to_colorref(color: Hsla) -> u32 {
    let rgba: Rgba = color.into();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    r | (g << 8) | (b << 16)
}

pub(crate) fn nc_frame_size(hwnd: HWND) -> (i32, i32) {
    let mut wr = RECT::default();
    let mut cr = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut wr).is_ok() && GetClientRect(hwnd, &raw mut cr).is_ok() }
    {
        (
            ((wr.right - wr.left) - (cr.right - cr.left)).max(0),
            ((wr.bottom - wr.top) - (cr.bottom - cr.top)).max(0),
        )
    } else {
        (0, 0)
    }
}

/// Applies DWM dark/light mode, backdrop material, corner rounding, and border color for the active theme.
pub(crate) fn configure_floating_transparent_hwnd(hwnd: HWND) {
    configure_persistent_dwm(hwnd);
    apply_dwm_theme(hwnd, false, crate::config::MenuTheme::Minimalist);
}

pub(crate) fn apply_dwm_theme(hwnd: HWND, is_dark: bool, menu_theme: crate::config::MenuTheme) {
    let use_dark = BOOL::from(is_dark);
    let is_transparent = menu_theme.uses_transparent_canvas();
    let backdrop: DWM_SYSTEMBACKDROP_TYPE = if is_transparent {
        DWMSBT_AUTO
    } else {
        DWMSBT_TRANSIENTWINDOW
    };
    let corner: DWM_WINDOW_CORNER_PREFERENCE = if is_transparent {
        DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_DONOTROUND.0)
    } else {
        crate::ui_tweaks::POPUP_WINDOW_ROUNDING.dwm_preference()
    };
    let nc_policy: u32 = if is_transparent {
        DWMNCRP_DISABLED.0 as u32
    } else {
        DWMNCRP_USEWINDOWSTYLE.0 as u32
    };
    let border_color: u32 = match menu_theme {
        crate::config::MenuTheme::Windows11 => DWMWA_COLOR_DEFAULT,
        crate::config::MenuTheme::Lynx => {
            let hero = if is_dark {
                crate::heroui::HeroTokens::dark()
            } else {
                crate::heroui::HeroTokens::light()
            };
            hsla_to_colorref(hero.border)
        }
        crate::config::MenuTheme::LiquidGlass
        | crate::config::MenuTheme::SpatialUi
        | crate::config::MenuTheme::Material3Expressive
        | crate::config::MenuTheme::BentoGrid
        | crate::config::MenuTheme::Minimalist
        | crate::config::MenuTheme::TerminalMono => DWMWA_COLOR_NONE,
    };

    if is_transparent {
        set_accent_policy(hwnd, 2, 2);
    } else {
        set_accent_policy(hwnd, 0, 0);
    }

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&raw const nc_policy).cast(),
            size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop).cast(),
            size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const use_dark).cast(),
            size_of::<BOOL>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const border_color).cast(),
            size_of::<u32>() as u32,
        );
    }
    if !is_transparent {
        keep_backdrop_active(hwnd);
    }
}


pub(super) const GRAB_CURSOR_DEFAULT: u8 = 0;
pub(super) const GRAB_CURSOR_OPEN: u8 = 1;
pub(super) const GRAB_CURSOR_CLOSED: u8 = 2;

pub(super) static GRAB_CURSOR_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub(super) static NO_ACTIVATE_POPUP: AtomicBool = AtomicBool::new(false);
pub(super) static GRIP_HOVERED: AtomicBool = AtomicBool::new(false);

pub(super) fn prev_wndprocs() -> &'static std::sync::Mutex<HashMap<isize, isize>> {
    static MAP: std::sync::OnceLock<std::sync::Mutex<HashMap<isize, isize>>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub(super) fn compile_cursor_masks(rows: &[&str]) -> ([u8; 128], [u8; 128]) {
    let mut and_mask = [0xFFu8; 128];
    let mut xor_mask = [0x00u8; 128];
    let row_offset = (32 - rows.len()) / 2;
    for (r, line) in rows.iter().enumerate() {
        let y = row_offset + r;
        if y >= 32 {
            break;
        }
        let col_offset = (32 - line.chars().count()) / 2;
        for (c, ch) in line.chars().enumerate() {
            let x = col_offset + c;
            if x >= 32 {
                break;
            }
            let byte_idx = y * 4 + (x / 8);
            let bit = 1u8 << (7 - (x % 8));
            match ch {
                '#' => {
                    // Opaque black outline (AND=0, XOR=0).
                    and_mask[byte_idx] &= !bit;
                }
                'W' => {
                    // Opaque white fill (AND=0, XOR=1).
                    and_mask[byte_idx] &= !bit;
                    xor_mask[byte_idx] |= bit;
                }
                _ => {}
            }
        }
    }
    (and_mask, xor_mask)
}

pub(super) fn create_ascii_cursor(rows: &[&str], hotspot_x: i32, hotspot_y: i32) -> isize {
    let (and_mask, xor_mask) = compile_cursor_masks(rows);
    let Ok(cur) = (unsafe {
        CreateCursor(
            None,
            hotspot_x,
            hotspot_y,
            32,
            32,
            and_mask.as_ptr() as *const _,
            xor_mask.as_ptr() as *const _,
        )
    }) else {
        return 0;
    };
    cur.0 as isize
}

pub(super) fn open_hand_cursor() -> Option<HCURSOR> {
    static OPEN: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    const ROWS: &[&str] = &[
        ".......##.......",
        "......#WW#.#....",
        "....##WWWW#W#...",
        "...#WW#WWW#W#...",
        "...#WW#WWW#W##..",
        "...#WW#WWW#W#W#.",
        "....#W#WWW#W#W#.",
        ".##.#WWWWWWWW#W#",
        "#WW##WWWWWWWWW#.",
        "#WWW#WWWWWWWWW#.",
        ".#WWWWWWWWWWWW#.",
        "..#WWWWWWWWWW#..",
        "...#WWWWWWWWW#..",
        "...#WWWWWWWW#...",
        "....#WWWWWWW#...",
        "....#WWWWWW#....",
        ".....######.....",
    ];
    let raw = *OPEN.get_or_init(|| create_ascii_cursor(ROWS, 15, 15));
    (raw != 0).then_some(HCURSOR(raw as *mut _))
}

pub(super) fn closed_hand_cursor() -> Option<HCURSOR> {
    static CLOSED: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
    const ROWS: &[&str] = &[
        "....##.##.##....",
        "...#WW#WW#WW##..",
        "...#WW#WW#WW#W#.",
        ".##WWWWWWWWWWW#.",
        "#WW#WWWWWWWWWW#.",
        "#WWW#WWWWWWWWW#.",
        ".#WWWWWWWWWWWW#.",
        "..#WWWWWWWWWW#..",
        "...#WWWWWWWWW#..",
        "...#WWWWWWWW#...",
        "....#WWWWWWW#...",
        "....#WWWWWW#....",
        ".....######.....",
    ];
    let raw = *CLOSED.get_or_init(|| create_ascii_cursor(ROWS, 15, 15));
    (raw != 0).then_some(HCURSOR(raw as *mut _))
}

pub(super) fn apply_grab_cursor_now(mode: u8) {
    let cur = match mode {
        GRAB_CURSOR_OPEN => open_hand_cursor(),
        GRAB_CURSOR_CLOSED => closed_hand_cursor(),
        _ => unsafe { LoadCursorW(None, IDC_ARROW).ok() },
    };
    if let Some(c) = cur {
        unsafe {
            SetCursor(Some(c));
        }
    }
}

pub(super) fn set_grab_cursor_mode(mode: u8) {
    GRAB_CURSOR_STATE.store(mode, Ordering::Release);
    apply_grab_cursor_now(mode);
}

unsafe extern "system" fn grab_cursor_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE && NO_ACTIVATE_POPUP.load(Ordering::Acquire) {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if msg == WM_SETCURSOR && (lparam.0 as u32 & 0xFFFF) == HTCLIENT {
        match GRAB_CURSOR_STATE.load(Ordering::Acquire) {
            GRAB_CURSOR_OPEN => {
                if let Some(c) = open_hand_cursor() {
                    unsafe { SetCursor(Some(c)) };
                    return LRESULT(1);
                }
            }
            GRAB_CURSOR_CLOSED => {
                if let Some(c) = closed_hand_cursor() {
                    unsafe { SetCursor(Some(c)) };
                    return LRESULT(1);
                }
            }
            _ => {}
        }
    }
    let prev = prev_wndprocs()
        .lock()
        .ok()
        .and_then(|m| m.get(&(hwnd.0 as isize)).copied())
        .unwrap_or(0);
    if prev != 0 {
        let proc: WNDPROC = unsafe { std::mem::transmute(prev) };
        unsafe { CallWindowProcW(proc, hwnd, msg, wparam, lparam) }
    } else {
        LRESULT(0)
    }
}

pub(super) fn install_grab_cursor_subclass(hwnd: HWND) {
    let key = hwnd.0 as isize;
    if let Ok(mut map) = prev_wndprocs().lock()
        && !map.contains_key(&key)
    {
        let prev = unsafe {
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, grab_cursor_wndproc as *const () as isize)
        };
        if prev != 0 {
            map.insert(key, prev);
        }
    }
}

