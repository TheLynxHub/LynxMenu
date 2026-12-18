use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, Background, Bounds, BoxShadow,
    Context, Entity, FocusHandle, FontWeight, HighlightStyle, Hsla, Image, ImageFormat,
    InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke, MouseButton, ObjectFit,
    ParentElement as _, Render, RenderImage, Rgba, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, StyledText, Subscription, Task,
    UnderlineStyle, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, div, ease_out_quint, hsla, img, point,
    prelude::FluentBuilder as _, px, size, transparent_black,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use lynxmenu_protocol::{
    MenuEntry, MenuIcon, MenuRequest, TPM_ALIGN_BOTTOM, TPM_ALIGN_CENTER, TPM_ALIGN_RIGHT,
    TPM_ALIGN_VCENTER, TopAction,
};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE, DWMNCRP_DISABLED,
    DWMNCRP_USEWINDOWSTYLE, DWMSBT_AUTO, DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR, DWMWA_CLOAK,
    DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, RDW_INVALIDATE,
    RDW_UPDATENOW, RedrawWindow,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetWindowRect, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE,
    SWP_SHOWWINDOW, SendMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, WM_NCACTIVATE,
};
use windows::core::{BOOL, w};
use windows::Win32::Foundation::{LPARAM, WPARAM};

use crate::shell_menu::CMD_SHOW_MORE_OPTIONS;

const MAX_LEVELS: usize = 4;
const BASE_MENU_WIDTH: f32 = 220.0;
const MIN_SUBMENU_WIDTH: f32 = 120.0;
const MAX_MENU_WIDTH: f32 = 328.0;
const TOP_BAR_HEIGHT: f32 = 54.0;
const ROW_HEIGHT: f32 = 30.0;
const SEP_HEIGHT: f32 = 7.0;
const ROW_GAP: f32 = 2.0;
const MENU_PAD_Y: f32 = 4.0;
const ROW_MARGIN_X: f32 = 4.0;
const SCREEN_MARGIN_Y: f32 = 16.0;
const DEFAULT_LOADING_HEIGHT: f32 = 280.0;

#[derive(Clone, Copy, Debug)]
struct MenuMetrics {
    top_bar_height: f32,
    row_height: f32,
    sep_height: f32,
    row_gap: f32,
    menu_pad_y: f32,
    row_margin_x: f32,
    font_size: f32,
    item_radius: f32,
    tile_radius: f32,
    submenu_overlap: f32,
}

impl MenuMetrics {
    const STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        submenu_overlap: SUBMENU_OVERLAP,
    };

    const COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        submenu_overlap: SUBMENU_OVERLAP,
    };

    const LYNX_STANDARD: Self = Self {
        top_bar_height: 56.0,
        row_height: 34.0,
        sep_height: 9.0,
        row_gap: 2.0,
        menu_pad_y: 6.0,
        row_margin_x: 6.0,
        font_size: 13.5,
        item_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_PX,
        submenu_overlap: -4.0,
    };

    const LYNX_COMPACT: Self = Self {
        top_bar_height: 48.0,
        row_height: 28.0,
        sep_height: 7.0,
        row_gap: 1.0,
        menu_pad_y: 4.0,
        row_margin_x: 4.0,
        font_size: 12.5,
        item_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_COMPACT_PX,
        tile_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_COMPACT_PX,
        submenu_overlap: -4.0,
    };

    const LIQUID_GLASS_STANDARD: Self = Self {
        top_bar_height: 56.0,
        row_height: 34.0,
        sep_height: 9.0,
        row_gap: 2.0,
        menu_pad_y: 8.0,
        row_margin_x: 8.0,
        font_size: 13.5,
        item_radius: 9999.0,
        tile_radius: 14.0,
        submenu_overlap: -6.0,
    };

    const LIQUID_GLASS_COMPACT: Self = Self {
        top_bar_height: 48.0,
        row_height: 28.0,
        sep_height: 7.0,
        row_gap: 1.0,
        menu_pad_y: 6.0,
        row_margin_x: 6.0,
        font_size: 12.5,
        item_radius: 9999.0,
        tile_radius: 11.0,
        submenu_overlap: -6.0,
    };

    const SPATIAL_UI_STANDARD: Self = Self {
        top_bar_height: 58.0,
        row_height: 35.0,
        sep_height: 9.0,
        row_gap: 2.0,
        menu_pad_y: 8.0,
        row_margin_x: 8.0,
        font_size: 13.5,
        item_radius: 9999.0,
        tile_radius: 15.0,
        submenu_overlap: -7.0,
    };

    const SPATIAL_UI_COMPACT: Self = Self {
        top_bar_height: 48.0,
        row_height: 29.0,
        sep_height: 7.0,
        row_gap: 1.0,
        menu_pad_y: 6.0,
        row_margin_x: 6.0,
        font_size: 12.5,
        item_radius: 9999.0,
        tile_radius: 12.0,
        submenu_overlap: -6.0,
    };

    const M3_EXPRESSIVE_STANDARD: Self = Self {
        top_bar_height: 60.0,
        row_height: 35.0,
        sep_height: 10.0,
        row_gap: 2.0,
        menu_pad_y: 8.0,
        row_margin_x: 8.0,
        font_size: 14.0,
        item_radius: 18.0,
        tile_radius: 16.0,
        submenu_overlap: -7.0,
    };

    const M3_EXPRESSIVE_COMPACT: Self = Self {
        top_bar_height: 50.0,
        row_height: 29.0,
        sep_height: 8.0,
        row_gap: 1.0,
        menu_pad_y: 6.0,
        row_margin_x: 6.0,
        font_size: 13.0,
        item_radius: 15.0,
        tile_radius: 13.0,
        submenu_overlap: -6.0,
    };

    const BENTO_GRID_STANDARD: Self = Self {
        top_bar_height: 54.0,
        row_height: 32.0,
        sep_height: 10.0,
        row_gap: 2.0,
        menu_pad_y: 11.0,
        row_margin_x: 7.0,
        font_size: 13.5,
        item_radius: 8.0,
        tile_radius: crate::ui_tweaks::BENTO_CARD_RADIUS_PX,
        submenu_overlap: -7.0,
    };

    const BENTO_GRID_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 27.0,
        sep_height: 8.0,
        row_gap: 1.0,
        menu_pad_y: 8.0,
        row_margin_x: 5.0,
        font_size: 12.5,
        item_radius: 7.0,
        tile_radius: 9.0,
        submenu_overlap: -6.0,
    };

    const MINIMALIST_STANDARD: Self = Self {
        top_bar_height: 50.0,
        row_height: 31.0,
        sep_height: 9.0,
        row_gap: 1.0,
        menu_pad_y: 5.0,
        row_margin_x: 5.0,
        font_size: 13.5,
        item_radius: 4.0,
        tile_radius: 4.0,
        submenu_overlap: -2.0,
    };

    const MINIMALIST_COMPACT: Self = Self {
        top_bar_height: 44.0,
        row_height: 26.0,
        sep_height: 7.0,
        row_gap: 1.0,
        menu_pad_y: 4.0,
        row_margin_x: 4.0,
        font_size: 12.5,
        item_radius: 3.0,
        tile_radius: 3.0,
        submenu_overlap: -2.0,
    };

    const TERMINAL_MONO_STANDARD: Self = Self {
        top_bar_height: 50.0,
        row_height: 31.0,
        sep_height: 9.0,
        row_gap: 1.0,
        menu_pad_y: 5.0,
        row_margin_x: 5.0,
        font_size: 12.5,
        item_radius: 0.0,
        tile_radius: 0.0,
        submenu_overlap: -2.0,
    };

    const TERMINAL_MONO_COMPACT: Self = Self {
        top_bar_height: 44.0,
        row_height: 26.0,
        sep_height: 7.0,
        row_gap: 1.0,
        menu_pad_y: 4.0,
        row_margin_x: 4.0,
        font_size: 11.5,
        item_radius: 0.0,
        tile_radius: 0.0,
        submenu_overlap: -2.0,
    };

    const fn for_style(compact: bool, menu_theme: crate::config::MenuTheme) -> Self {
        match (menu_theme, compact) {
            (crate::config::MenuTheme::Windows11, false) => Self::STANDARD,
            (crate::config::MenuTheme::Windows11, true) => Self::COMPACT,
            (crate::config::MenuTheme::Lynx, false) => Self::LYNX_STANDARD,
            (crate::config::MenuTheme::Lynx, true) => Self::LYNX_COMPACT,
            (crate::config::MenuTheme::LiquidGlass, false) => Self::LIQUID_GLASS_STANDARD,
            (crate::config::MenuTheme::LiquidGlass, true) => Self::LIQUID_GLASS_COMPACT,
            (crate::config::MenuTheme::SpatialUi, false) => Self::SPATIAL_UI_STANDARD,
            (crate::config::MenuTheme::SpatialUi, true) => Self::SPATIAL_UI_COMPACT,
            (crate::config::MenuTheme::Material3Expressive, false) => Self::M3_EXPRESSIVE_STANDARD,
            (crate::config::MenuTheme::Material3Expressive, true) => Self::M3_EXPRESSIVE_COMPACT,
            (crate::config::MenuTheme::BentoGrid, false) => Self::BENTO_GRID_STANDARD,
            (crate::config::MenuTheme::BentoGrid, true) => Self::BENTO_GRID_COMPACT,
            (crate::config::MenuTheme::Minimalist, false) => Self::MINIMALIST_STANDARD,
            (crate::config::MenuTheme::Minimalist, true) => Self::MINIMALIST_COMPACT,
            (crate::config::MenuTheme::TerminalMono, false) => Self::TERMINAL_MONO_STANDARD,
            (crate::config::MenuTheme::TerminalMono, true) => Self::TERMINAL_MONO_COMPACT,
        }
    }
}
const SUBMENU_OVERLAP: f32 = 2.0;
const PRESHOW_WATCHDOG_MS: u64 = 900;
const SUBMENU_OPEN_DELAY_MS: u64 = crate::ui_tweaks::POPUP_SUBMENU_OPEN_DELAY_MS;
const SUBMENU_CLOSE_DELAY_MS: u64 = crate::ui_tweaks::POPUP_SUBMENU_CLOSE_DELAY_MS;
const MAX_ICON_CACHE: usize = 256;

/// Handle to the pre-warmed cascading popup window pool (root + up to 3 nested submenu levels).
pub type PopupWindow = Entity<PopupCoordinator>;

/// Opens a small pool of hidden `WindowKind::PopUp` windows at startup so root and cascading
/// submenu windows already have hot HWNDs, Direct3D11 swapchains, and Windows 11 Acrylic DWM.
pub fn warm_up_popup(
    on_ready: impl FnOnce(PopupWindow, &mut App) + 'static,
    cx: &mut App,
) {
    let coordinator = cx.new(|_| PopupCoordinator::new());

    let mut open_tasks = Vec::with_capacity(MAX_LEVELS);
    for level in 0..MAX_LEVELS {
        let weak_coord = coordinator.downgrade();
        let coord_for_view = coordinator.clone();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(-10000.), px(-10000.)),
                size: size(px(BASE_MENU_WIDTH), px(DEFAULT_LOADING_HEIGHT)),
            })),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            // Kept for its transparent D3D clear; `configure_persistent_dwm` swaps the accent blur
            // for the native DWMSBT_TRANSIENTWINDOW Acrylic.
            window_background: WindowBackgroundAppearance::Blurred,
            ..Default::default()
        };

        let task = cx.open_window(options, move |window, cx| {
            let hwnd_raw = extract_hwnd_raw(window);
            if hwnd_raw != 0 {
                let hwnd = HWND(hwnd_raw as *mut _);
                configure_persistent_dwm(hwnd);
                apply_dwm_theme(hwnd, cx.theme().is_dark(), crate::config::MenuTheme::Windows11);
            }
            cx.new(|cx| MenuPanelView::new(level, hwnd_raw, coord_for_view, weak_coord, window, cx))
        });
        open_tasks.push((level, task));
    }

    cx.spawn(async move |cx| {
        for (level, task) in open_tasks {
            if let Ok(handle) = task.await {
                let _ = cx.update(|cx| {
                    let (hwnd_raw, scroll, win_gen, rendered_version, pending_uncloak, pending_activate) =
                        handle
                            .read_with(cx, |view, _| {
                                (
                                    view.hwnd_raw,
                                    Some(view.scroll.clone()),
                                    Arc::clone(&view.win_gen),
                                    Arc::clone(&view.rendered_version),
                                    Arc::clone(&view.pending_uncloak),
                                    Arc::clone(&view.pending_activate),
                                )
                            })
                            .unwrap_or_else(|_| {
                                (
                                    0,
                                    None,
                                    Arc::new(AtomicU64::new(0)),
                                    Arc::new(AtomicU64::new(0)),
                                    Arc::new(AtomicU64::new(0)),
                                    Arc::new(AtomicBool::new(false)),
                                )
                            });
                    coordinator.update(cx, |coord, _| {
                        coord.register_panel(
                            level,
                            handle,
                            hwnd_raw,
                            scroll,
                            win_gen,
                            rendered_version,
                            pending_uncloak,
                            pending_activate,
                        );
                    });
                });
            }
        }
        let _ = cx.update(|cx| on_ready(coordinator, cx));
    })
    .detach();
}

/// Immediately reveals the pre-warmed root popup in a clean loading state at `t = 0 ms`
/// (without stealing foreground focus while Explorer finishes `QueryContextMenu`).
pub fn pre_show_popup(handle: &PopupWindow, seq: u64, x: i32, y: i32, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.begin_pre_show(seq, x, y, cx);
    });
}

/// Dismisses any currently visible popup menu (returning `0` to any pending reply).
pub fn dismiss_popup(handle: &PopupWindow, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.finish(0, cx);
    });
}

/// Populates (or hydrates in-place) the pre-warmed root popup with real Explorer menu items
/// and takes foreground keyboard focus.
pub fn show_menu_popup(
    handle: &PopupWindow,
    seq: u64,
    req: MenuRequest,
    classic_items: Option<Vec<MenuEntry>>,
    reply: mpsc::SyncSender<u32>,
    cx: &mut App,
) {
    let root_handle =
        handle.update(cx, |coord, cx| coord.show_menu(seq, req, classic_items, reply, cx));
    if let Some(root) = root_handle {
        let _ = root.update(cx, |view, window, cx| {
            window.focus(&view.focus, cx);
        });
    }
}

/// Live-hydrates the active root menu with hoisted Windows `IContextMenu` items, deduplicated
/// `App extensions`, and preloaded `classic_items` for 0 ms `"Show more options"`.
pub fn apply_shell_update(
    handle: &PopupWindow,
    seq: u64,
    top_actions: Vec<TopAction>,
    items: Vec<MenuEntry>,
    classic_items: Vec<MenuEntry>,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.apply_shell_update(seq, top_actions, items, classic_items, cx);
    });
}

/// Updates DWM dark-mode Acrylic tint and popup border on all pre-warmed popup windows.
pub fn sync_popup_theme(handle: &PopupWindow, cx: &mut App) {
    let is_dark = cx.theme().is_dark();
    let accent_palette = crate::registry::windows_accent_palette();
    let menu_theme = handle.update(cx, |coord, cx| {
        coord.accent_palette = accent_palette;
        cx.notify();
        coord.menu_theme
    });
    for slot in handle.read(cx).panels.iter().flatten() {
        if slot.hwnd_raw != 0 {
            apply_dwm_theme(HWND(slot.hwnd_raw as *mut _), is_dark, menu_theme);
        }
    }
}

/// Switches the popup context menu visual theme (`Windows11` or `Lynx`).
pub fn set_menu_theme(handle: &PopupWindow, menu_theme: crate::config::MenuTheme, cx: &mut App) {
    let is_dark = cx.theme().is_dark();
    handle.update(cx, |coord, cx| {
        coord.menu_theme = menu_theme;
        cx.notify();
    });
    for slot in handle.read(cx).panels.iter().flatten() {
        if slot.hwnd_raw != 0 {
            apply_dwm_theme(HWND(slot.hwnd_raw as *mut _), is_dark, menu_theme);
        }
    }
}

/// Enables or disables tinting the popup glass with the Windows accent color.
pub fn set_adapt_accent(handle: &PopupWindow, adapt: bool, cx: &mut App) {
    let accent_palette = adapt
        .then(crate::registry::windows_accent_palette)
        .flatten();
    handle.update(cx, |coord, cx| {
        coord.adapt_accent = adapt;
        coord.accent_palette = accent_palette;
        cx.notify();
    });
}

/// Sets the popup menu background tint opacity (`0..=100`).
pub fn set_menu_opacity(handle: &PopupWindow, opacity: u8, cx: &mut App) {
    let opacity = opacity.min(100);
    handle.update(cx, |coord, cx| {
        coord.menu_opacity = opacity;
        cx.notify();
    });
}

/// Switches popup menus between Standard (Windows 11 default) and Compact row spacing.
pub fn set_compact(handle: &PopupWindow, compact: bool, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.compact = compact;
        cx.notify();
    });
}

/// Enables or disables right-to-left (RTL) layout for popup menus.
pub fn set_rtl(handle: &PopupWindow, rtl: bool, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.rtl = rtl;
        cx.notify();
    });
}

/// Sets the font family used by popup menus.
pub fn set_font_family(handle: &PopupWindow, font_family: SharedString, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.font_family = font_family;
        cx.notify();
    });
}

/// Sets how menu hotkey mnemonics are visually hinted (`Off`, `Underline`, `Accent`, or `Keycaps`).
pub fn set_hotkey_hint_style(
    handle: &PopupWindow,
    style: crate::config::HotkeyHintStyle,
    cx: &mut App,
) {
    let accent_palette = (style == crate::config::HotkeyHintStyle::Accent)
        .then(crate::registry::windows_accent_palette)
        .flatten();
    handle.update(cx, |coord, cx| {
        coord.hotkey_hint_style = style;
        if let Some(palette) = accent_palette {
            coord.accent_palette = Some(palette);
        }
        cx.notify();
    });
}

/// Sets the appear-in animation used when a menu or submenu opens.
pub fn set_menu_animation(
    handle: &PopupWindow,
    animation: crate::config::MenuAnimation,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.menu_animation = animation;
        cx.notify();
    });
}

/// Sets the duration speed multiplier for menu open animations.
pub fn set_animation_speed(
    handle: &PopupWindow,
    speed: crate::config::AnimationSpeed,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.animation_speed = speed;
        cx.notify();
    });
}

fn extract_hwnd_raw(window: &Window) -> isize {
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
fn configure_persistent_dwm(hwnd: HWND) {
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
fn set_accent_policy(hwnd: HWND, state: u32, flags: u32) {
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

fn disable_accent_blur(hwnd: HWND) {
    set_accent_policy(hwnd, 0, 0);
}

/// DWM renders system backdrops flat grey on inactive windows; `SWP_NOACTIVATE` popups are never
/// active, so mark the frame active (like native menus) to keep Acrylic on.
fn keep_backdrop_active(hwnd: HWND) {
    unsafe {
        let _ = SendMessageW(hwnd, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(0)));
    }
}

fn set_cloaked(hwnd: HWND, cloaked: bool) {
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

fn activate_hwnd(hwnd: HWND) {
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
    }
}

fn hsla_to_colorref(color: Hsla) -> u32 {
    let rgba: Rgba = color.into();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    r | (g << 8) | (b << 16)
}

/// Applies DWM dark/light mode, backdrop material, corner rounding, and border color for the active theme.
fn apply_dwm_theme(hwnd: HWND, is_dark: bool, menu_theme: crate::config::MenuTheme) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LeadingLayout {
    /// No icons and no checked items (e.g. Desktop `Sort by`): zero wasted left gutter.
    None,
    /// Either icons or check/radio indicators, but not both.
    Single,
    /// Both check/radio indicators and icons (e.g. `View` submenu).
    CheckAndIcon,
}

fn panel_leading_layout(entries: &[MenuEntry]) -> LeadingLayout {
    let mut has_icon = false;
    let mut has_checked = false;
    let mut has_radio = false;
    for entry in entries {
        match entry {
            MenuEntry::Item {
                checked,
                radio,
                icon,
                label,
                ..
            } => {
                if *checked {
                    has_checked = true;
                }
                if *radio {
                    has_radio = true;
                }
                if icon.is_some() || (!*radio && fallback_icon_for_label(label).is_some()) {
                    has_icon = true;
                }
            }
            MenuEntry::Submenu { icon, label, .. } => {
                if icon.is_some() || fallback_icon_for_label(label).is_some() {
                    has_icon = true;
                }
            }
            MenuEntry::Separator => {}
        }
    }
    if has_icon && (has_checked || has_radio) {
        LeadingLayout::CheckAndIcon
    } else if has_icon || has_checked {
        LeadingLayout::Single
    } else {
        LeadingLayout::None
    }
}

#[derive(Clone, Copy, Debug)]
struct M3ExpressivePalette {
    hue: f32,
    is_dark: bool,
    surface: Hsla,
    surface_high: Hsla,
    outline: Hsla,
    fg: Hsla,
    disabled_fg: Hsla,
    secondary_fg: Hsla,
    icon_fg: Hsla,
    check_fg: Hsla,
    hover_bg: Hsla,
    hover_rim: Hsla,
    danger_fg: Hsla,
    danger_hover_bg: Hsla,
    danger_hover_rim: Hsla,
    divider_bg: Hsla,
}

impl M3ExpressivePalette {
    fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        // Default Material 3 Expressive Electric Iris seed hue, or dynamic Windows accent hue.
        let hue = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let accent_hsla = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            if accent_hsla.s > 0.08 {
                accent_hsla.h
            } else {
                0.725
            }
        } else {
            0.725
        };

        let surf_a = (0.84 + 0.16 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.84, 1.0);
        if is_dark {
            Self {
                hue,
                is_dark: true,
                surface: hsla(hue, 0.24, 0.13, surf_a),
                surface_high: hsla(hue, 0.26, 0.19, 1.0),
                outline: hsla(hue, 0.28, 0.34, 0.65),
                fg: hsla(hue, 0.14, 0.95, 1.0),
                disabled_fg: hsla(hue, 0.10, 0.90, 0.36),
                secondary_fg: hsla(hue, 0.22, 0.76, 1.0),
                icon_fg: hsla(hue, 0.36, 0.84, 1.0),
                check_fg: hsla(hue, 0.92, 0.80, 1.0),
                hover_bg: hsla(hue, 0.48, 0.30, 1.0),
                hover_rim: hsla(hue, 0.65, 0.72, 0.32),
                danger_fg: hsla(0.985, 0.94, 0.78, 1.0),
                danger_hover_bg: hsla(0.985, 0.56, 0.26, 1.0),
                danger_hover_rim: hsla(0.985, 0.85, 0.68, 0.38),
                divider_bg: hsla(hue, 0.28, 0.34, 0.65),
            }
        } else {
            Self {
                hue,
                is_dark: false,
                surface: hsla(hue, 0.44, 0.96, surf_a),
                surface_high: hsla(hue, 0.42, 0.91, 1.0),
                outline: hsla(hue, 0.30, 0.78, 0.85),
                fg: hsla(hue, 0.28, 0.12, 1.0),
                disabled_fg: hsla(hue, 0.14, 0.16, 0.36),
                secondary_fg: hsla(hue, 0.22, 0.36, 1.0),
                icon_fg: hsla(hue, 0.42, 0.34, 1.0),
                check_fg: hsla(hue, 0.68, 0.44, 1.0),
                hover_bg: hsla(hue, 0.72, 0.85, 1.0),
                hover_rim: hsla(hue, 0.58, 0.62, 0.30),
                danger_fg: hsla(0.985, 0.74, 0.42, 1.0),
                danger_hover_bg: hsla(0.985, 0.88, 0.90, 1.0),
                danger_hover_rim: hsla(0.985, 0.70, 0.62, 0.36),
                divider_bg: hsla(hue, 0.28, 0.80, 0.80),
            }
        }
    }

    fn shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(9.), hsla(0., 0., 0., 0.44)).blur_radius(px(14.)),
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.32)).blur_radius(px(4.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(9.), hsla(self.hue, 0.35, 0.18, 0.18))
                    .blur_radius(px(14.)),
                BoxShadow::new(px(0.), px(2.), hsla(self.hue, 0.30, 0.18, 0.10))
                    .blur_radius(px(4.)),
            ]
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BentoGridPalette {
    is_dark: bool,
    tray: Hsla,
    tray_border: Hsla,
    card: Hsla,
    card_border: Hsla,
    chip_bg: Hsla,
    fg: Hsla,
    disabled_fg: Hsla,
    secondary_fg: Hsla,
    icon_fg: Hsla,
    check_fg: Hsla,
    hover_bg: Hsla,
    hover_rim: Hsla,
    danger_fg: Hsla,
    danger_hover_bg: Hsla,
    danger_hover_rim: Hsla,
}

impl BentoGridPalette {
    fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        let (hue, tinted) = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let accent_hsla = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            if accent_hsla.s > 0.08 {
                (accent_hsla.h, true)
            } else {
                (0.61, false)
            }
        } else {
            (0.61, false)
        };
        let surf_a = (0.86 + 0.14 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.86, 1.0);
        let sat = if tinted { 0.18 } else { 0.10 };

        if is_dark {
            Self {
                is_dark: true,
                tray: hsla(hue, sat, 0.065, surf_a),
                tray_border: hsla(hue, sat + 0.04, 0.24, 0.85),
                card: hsla(hue, sat, 0.125, 1.0),
                card_border: hsla(hue, sat + 0.02, 0.22, 0.72),
                chip_bg: hsla(hue, sat, 0.085, 1.0),
                fg: hsla(0.0, 0.0, 0.96, 1.0),
                disabled_fg: hsla(0.0, 0.0, 1.0, 0.34),
                secondary_fg: hsla(hue, 0.10, 0.68, 1.0),
                icon_fg: hsla(hue, 0.14, 0.84, 1.0),
                check_fg: if tinted {
                    hsla(hue, 0.88, 0.70, 1.0)
                } else {
                    hsla(0.59, 0.92, 0.66, 1.0)
                },
                hover_bg: hsla(hue, sat + 0.04, 0.21, 1.0),
                hover_rim: hsla(hue, sat + 0.08, 0.34, 0.55),
                danger_fg: hsla(0.985, 0.90, 0.70, 1.0),
                danger_hover_bg: hsla(0.985, 0.55, 0.22, 1.0),
                danger_hover_rim: hsla(0.985, 0.82, 0.56, 0.45),
            }
        } else {
            Self {
                is_dark: false,
                tray: hsla(hue, sat + 0.02, 0.915, surf_a),
                tray_border: hsla(hue, sat + 0.02, 0.78, 0.90),
                card: hsla(0.0, 0.0, 1.0, 1.0),
                card_border: hsla(hue, sat + 0.02, 0.84, 0.90),
                chip_bg: hsla(hue, sat + 0.02, 0.945, 1.0),
                fg: hsla(hue, 0.18, 0.11, 1.0),
                disabled_fg: hsla(hue, 0.10, 0.16, 0.34),
                secondary_fg: hsla(hue, 0.10, 0.44, 1.0),
                icon_fg: hsla(hue, 0.14, 0.28, 1.0),
                check_fg: if tinted {
                    hsla(hue, 0.76, 0.44, 1.0)
                } else {
                    hsla(0.60, 0.82, 0.48, 1.0)
                },
                hover_bg: hsla(hue, sat + 0.06, 0.94, 1.0),
                hover_rim: hsla(hue, sat + 0.08, 0.82, 0.75),
                danger_fg: hsla(0.985, 0.74, 0.44, 1.0),
                danger_hover_bg: hsla(0.985, 0.86, 0.94, 1.0),
                danger_hover_rim: hsla(0.985, 0.72, 0.78, 0.65),
            }
        }
    }

    fn tray_shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(8.), hsla(0., 0., 0., 0.46)).blur_radius(px(14.)),
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.30)).blur_radius(px(4.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(8.), hsla(0.60, 0.18, 0.16, 0.14)).blur_radius(px(14.)),
                BoxShadow::new(px(0.), px(2.), hsla(0.60, 0.16, 0.16, 0.08)).blur_radius(px(4.)),
            ]
        }
    }

    fn card_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow::new(px(0.), px(1.), hsla(0.60, 0.16, 0.16, 0.05)).blur_radius(px(2.))]
    }
}

#[derive(Clone, Copy, Debug)]
struct MinimalistPalette {
    is_dark: bool,
    surface: Hsla,
    border: Hsla,
    fg: Hsla,
    disabled_fg: Hsla,
    secondary_fg: Hsla,
    icon_fg: Hsla,
    check_fg: Hsla,
    hover_bg: Hsla,
    danger_fg: Hsla,
    danger_hover_bg: Hsla,
    divider_bg: Hsla,
}

impl MinimalistPalette {
    fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        let accent_hue = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let c = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            (c.s > 0.08).then_some(c.h)
        } else {
            None
        };
        let surf_a = (0.90 + 0.10 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.90, 1.0);

        if is_dark {
            Self {
                is_dark: true,
                surface: hsla(0.0, 0.0, 0.055, surf_a),
                border: match accent_hue {
                    Some(h) => hsla(h, 0.24, 0.44, 0.34),
                    None => hsla(0.0, 0.0, 1.0, 0.11),
                },
                fg: hsla(0.0, 0.0, 0.96, 1.0),
                disabled_fg: hsla(0.0, 0.0, 1.0, 0.30),
                secondary_fg: hsla(0.0, 0.0, 0.56, 1.0),
                icon_fg: hsla(0.0, 0.0, 0.72, 1.0),
                check_fg: match accent_hue {
                    Some(h) => hsla(h, 0.80, 0.72, 1.0),
                    None => hsla(0.0, 0.0, 0.96, 1.0),
                },
                hover_bg: hsla(0.0, 0.0, 1.0, 0.09),
                danger_fg: hsla(0.985, 0.78, 0.66, 1.0),
                danger_hover_bg: hsla(0.985, 0.60, 0.50, 0.12),
                divider_bg: hsla(0.0, 0.0, 1.0, 0.075),
            }
        } else {
            Self {
                is_dark: false,
                surface: hsla(0.0, 0.0, 0.99, surf_a),
                border: match accent_hue {
                    Some(h) => hsla(h, 0.22, 0.60, 0.36),
                    None => hsla(0.0, 0.0, 0.0, 0.11),
                },
                fg: hsla(0.0, 0.0, 0.07, 1.0),
                disabled_fg: hsla(0.0, 0.0, 0.0, 0.30),
                secondary_fg: hsla(0.0, 0.0, 0.48, 1.0),
                icon_fg: hsla(0.0, 0.0, 0.34, 1.0),
                check_fg: match accent_hue {
                    Some(h) => hsla(h, 0.72, 0.42, 1.0),
                    None => hsla(0.0, 0.0, 0.10, 1.0),
                },
                hover_bg: hsla(0.0, 0.0, 0.0, 0.06),
                danger_fg: hsla(0.985, 0.68, 0.42, 1.0),
                danger_hover_bg: hsla(0.985, 0.70, 0.50, 0.09),
                divider_bg: hsla(0.0, 0.0, 0.0, 0.07),
            }
        }
    }

    fn shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(6.), hsla(0., 0., 0., 0.34)).blur_radius(px(10.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.24)).blur_radius(px(2.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(6.), hsla(0., 0., 0., 0.08)).blur_radius(px(10.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.05)).blur_radius(px(2.)),
            ]
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct TerminalMonoPalette {
    is_dark: bool,
    surface: Hsla,
    border: Hsla,
    fg: Hsla,
    disabled_fg: Hsla,
    secondary_fg: Hsla,
    icon_fg: Hsla,
    check_fg: Hsla,
    hover_bg: Hsla,
    hover_rim: Hsla,
    danger_fg: Hsla,
    danger_hover_bg: Hsla,
    danger_hover_rim: Hsla,
    divider_bg: Hsla,
}

impl TerminalMonoPalette {
    fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        // Default phosphor emerald-mint terminal accent, or dynamic Windows accent hue.
        let hue = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let c = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            if c.s > 0.08 { c.h } else { 0.425 }
        } else {
            0.425
        };
        let surf_a = (0.90 + 0.10 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.90, 1.0);

        if is_dark {
            Self {
                is_dark: true,
                surface: hsla(0.58, 0.22, 0.06, surf_a),
                border: hsla(hue, 0.72, 0.56, 0.58),
                fg: hsla(0.55, 0.16, 0.94, 1.0),
                disabled_fg: hsla(0.58, 0.12, 0.52, 0.45),
                secondary_fg: hsla(0.53, 0.78, 0.70, 1.0),
                icon_fg: hsla(hue, 0.62, 0.72, 1.0),
                check_fg: hsla(hue, 0.88, 0.64, 1.0),
                hover_bg: hsla(hue, 0.68, 0.50, 0.18),
                hover_rim: hsla(hue, 0.82, 0.60, 0.68),
                danger_fg: hsla(0.985, 0.90, 0.68, 1.0),
                danger_hover_bg: hsla(0.985, 0.75, 0.50, 0.20),
                danger_hover_rim: hsla(0.985, 0.88, 0.64, 0.70),
                divider_bg: hsla(hue, 0.40, 0.46, 0.30),
            }
        } else {
            Self {
                is_dark: false,
                surface: hsla(0.13, 0.22, 0.96, surf_a),
                border: hsla(hue, 0.55, 0.34, 0.68),
                fg: hsla(0.58, 0.24, 0.12, 1.0),
                disabled_fg: hsla(0.58, 0.12, 0.38, 0.42),
                secondary_fg: hsla(0.56, 0.72, 0.30, 1.0),
                icon_fg: hsla(hue, 0.58, 0.34, 1.0),
                check_fg: hsla(hue, 0.72, 0.36, 1.0),
                hover_bg: hsla(hue, 0.65, 0.42, 0.13),
                hover_rim: hsla(hue, 0.65, 0.38, 0.58),
                danger_fg: hsla(0.985, 0.74, 0.42, 1.0),
                danger_hover_bg: hsla(0.985, 0.72, 0.48, 0.13),
                danger_hover_rim: hsla(0.985, 0.74, 0.44, 0.58),
                divider_bg: hsla(hue, 0.32, 0.40, 0.24),
            }
        }
    }

    fn shadow(&self) -> Vec<BoxShadow> {
        // Crisp zero-blur TUI block drop shadow.
        if self.is_dark {
            vec![BoxShadow::new(px(4.), px(4.), hsla(0., 0., 0., 0.58)).blur_radius(px(0.))]
        } else {
            vec![BoxShadow::new(px(4.), px(4.), hsla(0.58, 0.24, 0.12, 0.22)).blur_radius(px(0.))]
        }
    }
}

fn compute_surface_bg(
    is_dark: bool,
    menu_theme: crate::config::MenuTheme,
    adapt_accent: bool,
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    menu_opacity: u8,
    theme: &gpui_kit::component::Theme,
) -> Background {
    if menu_theme.uses_transparent_canvas() {
        // Transparent-canvas themes paint their rounded surface & elevation shadow inside the inner frame.
        return transparent_black().into();
    }

    let alpha = f32::from(menu_opacity.min(100)) / 100.0;
    if adapt_accent && let Some(palette) = accent_palette {
        if is_dark {
            // Deep Dark2 stop (~42% brightness) keeps Win11's rich accent hue while letting the
            // blurred wallpaper shine through according to `menu_opacity`.
            let (r, g, b) = palette.dark;
            return Hsla::from(Rgba {
                r: f32::from(r) * 0.42 / 255.0,
                g: f32::from(g) * 0.42 / 255.0,
                b: f32::from(b) * 0.42 / 255.0,
                a: alpha,
            })
            .into();
        }
        let (r, g, b) = palette.light;
        return Hsla::from(Rgba {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: alpha,
        })
        .into();
    }

    if menu_opacity == 0 {
        // Pure system Acrylic backdrop with no extra surface wash.
        return transparent_black().into();
    }

    if menu_theme == crate::config::MenuTheme::Lynx {
        return crate::heroui::HeroTokens::for_theme(theme)
            .overlay
            .opacity(alpha)
            .into();
    }

    if is_dark {
        theme.group_box.opacity(alpha).into()
    } else {
        theme.popover.opacity(alpha).into()
    }
}

fn estimate_width(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    is_root: bool,
    show_keycaps: bool,
    menu_theme: crate::config::MenuTheme,
) -> f32 {
    let mut w = if is_root {
        BASE_MENU_WIDTH
    } else {
        MIN_SUBMENU_WIDTH
    };

    if top_actions.len() >= 2 {
        w = w.max(top_actions.len() as f32 * 64.0 + 8.0);
    }

    let (theme_extra_x, char_w) = match menu_theme {
        crate::config::MenuTheme::Windows11 => (0.0, 6.6),
        crate::config::MenuTheme::Lynx => (8.0, 6.6),
        crate::config::MenuTheme::LiquidGlass => (20.0, 6.6),
        crate::config::MenuTheme::SpatialUi => (24.0, 6.7),
        crate::config::MenuTheme::Material3Expressive => (28.0, 7.3),
        crate::config::MenuTheme::BentoGrid => (24.0, 6.7),
        crate::config::MenuTheme::Minimalist => (10.0, 6.6),
        crate::config::MenuTheme::TerminalMono => (16.0, 7.9),
    };
    let leading_chrome = theme_extra_x
        + match panel_leading_layout(entries) {
            LeadingLayout::None => 32.0,
            LeadingLayout::Single => 56.0,
            LeadingLayout::CheckAndIcon => 82.0,
        };

    for entry in entries {
        let needed = match entry {
            MenuEntry::Item {
                label,
                shortcut,
                mnemonic,
                ..
            } => {
                let sc_w = shortcut
                    .as_deref()
                    .map_or(0.0, |s| s.chars().count() as f32 * 6.5 + 24.0);
                let cap_w = if show_keycaps && mnemonic.is_some() {
                    24.0
                } else {
                    0.0
                };
                leading_chrome + label.chars().count() as f32 * char_w + sc_w + cap_w
            }
            MenuEntry::Submenu {
                label, mnemonic, ..
            } => {
                // Extra 20px for right chevron.
                let cap_w = if show_keycaps && mnemonic.is_some() {
                    24.0
                } else {
                    0.0
                };
                leading_chrome + 20.0 + label.chars().count() as f32 * char_w + cap_w
            }
            MenuEntry::Separator => 0.0,
        };
        if needed > w {
            w = needed;
        }
    }

    let max_w = match menu_theme {
        crate::config::MenuTheme::LiquidGlass => MAX_MENU_WIDTH + 16.0,
        crate::config::MenuTheme::SpatialUi | crate::config::MenuTheme::BentoGrid => {
            MAX_MENU_WIDTH + 24.0
        }
        crate::config::MenuTheme::Material3Expressive => MAX_MENU_WIDTH + 40.0,
        crate::config::MenuTheme::TerminalMono => MAX_MENU_WIDTH + 48.0,
        _ => MAX_MENU_WIDTH,
    };
    w.clamp(MIN_SUBMENU_WIDTH, max_w).ceil()
}

fn top_bar_total_height(top_actions: &[TopAction], metrics: MenuMetrics) -> f32 {
    if top_actions.is_empty() {
        0.0
    } else {
        metrics.top_bar_height + metrics.sep_height
    }
}

fn content_height(top_actions: &[TopAction], entries: &[MenuEntry], metrics: MenuMetrics) -> f32 {
    let inner: f32 = entries
        .iter()
        .map(|e| match e {
            MenuEntry::Separator => metrics.sep_height,
            MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => metrics.row_height,
        })
        .sum();
    let gaps = entries.len().saturating_sub(1) as f32 * metrics.row_gap;
    let bar = top_bar_total_height(top_actions, metrics);
    let bar_gap = if bar > 0.0 && !entries.is_empty() {
        metrics.row_gap
    } else {
        0.0
    };
    bar + bar_gap + inner + gaps + metrics.menu_pad_y * 2.0
}

fn max_menu_height(work: RECT, scale: f32) -> f32 {
    let work_h = (work.bottom - work.top).max(200) as f32 / scale.max(0.5);
    (work_h - SCREEN_MARGIN_Y).max(200.0)
}

fn estimate_height(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    max_height: f32,
    metrics: MenuMetrics,
) -> f32 {
    content_height(top_actions, entries, metrics)
        .clamp(metrics.row_height + metrics.menu_pad_y * 2.0, max_height)
}

fn row_logical_y(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    row_idx: usize,
    metrics: MenuMetrics,
    bar_at_bottom: bool,
) -> f32 {
    let mut y = metrics.menu_pad_y;
    if !bar_at_bottom && !top_actions.is_empty() {
        y += top_bar_total_height(top_actions, metrics) + metrics.row_gap;
    }
    for (i, entry) in entries.iter().enumerate() {
        if i == row_idx {
            break;
        }
        y += match entry {
            MenuEntry::Separator => metrics.sep_height,
            MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => metrics.row_height,
        };
        y += metrics.row_gap;
    }
    y
}

fn monitor_bounds_and_scale(anchor_x: i32, anchor_y: i32) -> (RECT, RECT, f32) {
    let pt = POINT {
        x: anchor_x,
        y: anchor_y,
    };
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (work, full) = if unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        (info.rcWork, info.rcMonitor)
    } else {
        let fallback = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        (fallback, fallback)
    };

    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let scale = if unsafe {
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y)
    }
    .is_ok()
        && dpi_x > 0
    {
        dpi_x as f32 / 96.0
    } else {
        1.0
    };
    (work, full, scale)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FlipLock {
    flip_x: bool,
    flip_y: bool,
}

fn place_axis(
    anchor: i32,
    size: i32,
    min: i32,
    max: i32,
    align_end: bool,
    align_center: bool,
    locked_flip: Option<bool>,
) -> (i32, bool) {
    let clamped_max = (max - size).max(min);
    if let Some(flip) = locked_flip {
        let pos = if flip { anchor - size } else { anchor }.clamp(min, clamped_max);
        return (pos, flip);
    }
    if align_end {
        let flip = anchor - size >= min || anchor + size > max;
        let pos = if flip { anchor - size } else { anchor }.clamp(min, clamped_max);
        return (pos, flip);
    }
    if align_center {
        return ((anchor - size / 2).clamp(min, clamped_max), false);
    }
    let flip = anchor + size > max;
    let pos = if flip { anchor - size } else { anchor }.clamp(min, clamped_max);
    (pos, flip)
}

fn place_rect(
    anchor_x: i32,
    anchor_y: i32,
    width: i32,
    height: i32,
    work: RECT,
    tpm_align: u32,
    lock: Option<FlipLock>,
) -> (i32, i32, FlipLock) {
    let (x, flip_x) = place_axis(
        anchor_x,
        width,
        work.left,
        work.right,
        (tpm_align & TPM_ALIGN_RIGHT) != 0,
        (tpm_align & TPM_ALIGN_CENTER) != 0,
        lock.map(|l| l.flip_x),
    );
    let (y, flip_y) = place_axis(
        anchor_y,
        height,
        work.top,
        work.bottom,
        (tpm_align & TPM_ALIGN_BOTTOM) != 0,
        (tpm_align & TPM_ALIGN_VCENTER) != 0,
        lock.map(|l| l.flip_y),
    );

    (x, y, FlipLock { flip_x, flip_y })
}

fn place_submenu_rect(
    parent_rect: (i32, i32, i32, i32),
    row_top_px: i32,
    child_w: i32,
    child_h: i32,
    overlap_px: i32,
    pad_top_px: i32,
    work: RECT,
    rtl: bool,
) -> (i32, i32) {
    let (px, _py, pw, _ph) = parent_rect;
    let right_x = px + pw - overlap_px;
    let left_x = px - child_w + overlap_px;
    let x = if rtl {
        if left_x >= work.left {
            left_x
        } else if right_x + child_w <= work.right {
            right_x
        } else {
            let max_x = (work.right - child_w).max(work.left);
            if (px - work.left) >= (work.right - (px + pw)) {
                left_x.clamp(work.left, max_x)
            } else {
                right_x.clamp(work.left, max_x)
            }
        }
    } else if right_x + child_w <= work.right {
        right_x
    } else if left_x >= work.left {
        left_x
    } else {
        let max_x = (work.right - child_w).max(work.left);
        if (work.right - (px + pw)) >= (px - work.left) {
            right_x.clamp(work.left, max_x)
        } else {
            left_x.clamp(work.left, max_x)
        }
    };
    let max_y = (work.bottom - child_h).max(work.top);
    let y = (row_top_px - pad_top_px).clamp(work.top, max_y);
    (x, y)
}

fn first_selectable(items: &[MenuEntry]) -> Option<usize> {
    items.iter().position(|e| match e {
        MenuEntry::Item {
            disabled: false, ..
        } => true,
        MenuEntry::Submenu {
            disabled: false,
            children,
            ..
        } => !children.is_empty(),
        _ => false,
    })
}

fn entry_label(entry: &MenuEntry) -> Option<&str> {
    match entry {
        MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => Some(label.as_str()),
        MenuEntry::Separator => None,
    }
}

struct PanelSlot {
    handle: WindowHandle<MenuPanelView>,
    hwnd_raw: isize,
    win_gen: Arc<AtomicU64>,
    rendered_version: Arc<AtomicU64>,
    pending_uncloak: Arc<AtomicU64>,
    pending_activate: Arc<AtomicBool>,
    scroll: Option<ScrollHandle>,
}

struct OpenLevel {
    parent_row: Option<usize>,
    submenu_label: Option<String>,
    top_actions: Vec<TopAction>,
    top_images: Vec<Option<Arc<RenderImage>>>,
    items: Vec<MenuEntry>,
    images: Vec<Option<Arc<RenderImage>>>,
    glass_image: Option<Arc<RenderImage>>,
    highlighted: Option<usize>,
    rect: (i32, i32, i32, i32),
    scale: f32,
    work: RECT,
    version: u64,
}

/// Synchronously decodes `.ico` bytes into a cached `Arc<RenderImage>` so `img(...)` paints on
/// Frame 0 with zero async-decode blank flash and reuses the same GPU texture across updates.
fn decode_ico_cached(
    cache: &mut HashMap<u64, Arc<RenderImage>>,
    bytes: &[u8],
    cx: &App,
) -> Option<Arc<RenderImage>> {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(cached) = cache.get(&key) {
        return Some(Arc::clone(cached));
    }
    let decoded = Image::from_bytes(ImageFormat::Ico, bytes.to_vec())
        .to_image_data(cx.svg_renderer())
        .ok()?;
    if cache.len() >= MAX_ICON_CACHE {
        cache.clear();
    }
    cache.insert(key, Arc::clone(&decoded));
    Some(decoded)
}

fn build_top_images(
    cache: &mut HashMap<u64, Arc<RenderImage>>,
    actions: &[TopAction],
    cx: &App,
) -> Vec<Option<Arc<RenderImage>>> {
    actions
        .iter()
        .map(|a| match &a.icon {
            Some(MenuIcon::Ico(bytes)) => decode_ico_cached(cache, bytes, cx),
            _ => None,
        })
        .collect()
}

fn render_panel_glass(
    backdrop: Option<&crate::liquid_glass::ScreenBackdrop>,
    menu_theme: crate::config::MenuTheme,
    adapt_accent: bool,
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    menu_opacity: u8,
    rect: (i32, i32, i32, i32),
    scale: f32,
    cx: &App,
) -> Option<Arc<RenderImage>> {
    let style = crate::liquid_glass::GlassStyle::from_menu_theme(menu_theme)?;
    let backdrop = backdrop?;
    let is_dark = cx.theme().is_dark();
    let tint_rgb = if adapt_accent
        && let Some(palette) = accent_palette
    {
        let (r, g, b) = if is_dark { palette.dark } else { palette.light };
        Some([
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
        ])
    } else {
        None
    };
    crate::liquid_glass::render_glass_image(
        backdrop,
        rect,
        scale,
        crate::liquid_glass::GlassParams {
            style,
            is_dark,
            menu_opacity,
            tint_rgb,
        },
        cx,
    )
}

fn build_level_images(
    cache: &mut HashMap<u64, Arc<RenderImage>>,
    items: &[MenuEntry],
    cx: &App,
) -> Vec<Option<Arc<RenderImage>>> {
    items
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item {
                icon: Some(MenuIcon::Ico(bytes)),
                ..
            }
            | MenuEntry::Submenu {
                icon: Some(MenuIcon::Ico(bytes)),
                ..
            } => decode_ico_cached(cache, bytes, cx),
            _ => None,
        })
        .collect()
}

fn resolve_named_icon(name: &str) -> Option<IconName> {
    Some(match name {
        "layout-grid" => IconName::LayoutGrid,
        "arrow-up-down" => IconName::ArrowUpDown,
        "image-play" => IconName::ImagePlay,
        "circle-plus" => IconName::CirclePlus,
        "monitor-cog" => IconName::MonitorCog,
        "paintbrush" => IconName::Paintbrush,
        "blocks" => IconName::Blocks,
        "square-arrow-out-up-right" => IconName::SquareArrowOutUpRight,
        "text-cursor-input" => IconName::TextCursorInput,
        "share" => IconName::Share,
        "app-window" => IconName::AppWindow,
        "forward" => IconName::Forward,
        "folder-archive" => IconName::FolderArchive,
        "file-archive" => IconName::FileArchive,
        "pin" => IconName::Pin,
        "star" => IconName::Star,
        "wrench" => IconName::Wrench,
        "folder-open" => IconName::FolderOpen,
        "external-link" => IconName::ExternalLink,
        "square-terminal" => IconName::SquareTerminal,
        "scissors" => IconName::Scissors,
        "copy" => IconName::Copy,
        "link" => IconName::Link,
        "clipboard-paste" => IconName::ClipboardPaste,
        "undo-2" => IconName::Undo2,
        "pencil" => IconName::Pencil,
        "trash" => IconName::Trash,
        "refresh-cw" => IconName::RefreshCw,
        "sliders-horizontal" => IconName::SlidersHorizontal,
        "plus" => IconName::Plus,
        "folder-plus" => IconName::FolderPlus,
        "file-text" => IconName::FileText,
        "monitor" => IconName::Monitor,
        "monitor-dot" => IconName::MonitorDot,
        "tv-minimal" => IconName::TvMinimal,
        "square" => IconName::Square,
        "frame" => IconName::Frame,
        "crop" => IconName::Crop,
        "list" => IconName::List,
        "table-properties" => IconName::TableProperties,
        "layout-dashboard" => IconName::LayoutDashboard,
        "rows-3" => IconName::Rows3,
        "palette" => IconName::Palette,
        "ellipsis" => IconName::Ellipsis,
        "folder" => IconName::Folder,
        "file" => IconName::File,
        "settings" => IconName::Settings,
        "clock" => IconName::Clock,
        "bell" => IconName::Bell,
        "wifi" => IconName::Wifi,
        "volume-2" => IconName::Volume2,
        _ => return None,
    })
}

fn fallback_icon_for_label(label: &str) -> Option<IconName> {
    let lower = label.trim().to_ascii_lowercase();
    let base = lower.trim_end_matches("...").trim_end_matches('…').trim();
    if base == "undo" || base.starts_with("undo ") {
        return Some(IconName::Undo2);
    }
    Some(match base {
        "view" => IconName::LayoutGrid,
        "sort by" => IconName::ArrowUpDown,
        "group by" => IconName::Rows3,
        "select" => IconName::Check,
        "next desktop background" => IconName::ImagePlay,
        "open" | "open in new window" => IconName::ExternalLink,
        "open in new tab" | "show more options" => IconName::SquareArrowOutUpRight,
        "open with" => IconName::AppWindow,
        "send to" => IconName::Forward,
        "compress to" => IconName::FolderArchive,
        "pin to quick access" | "unpin from quick access" | "pin to start" | "unpin from start" => {
            IconName::Pin
        }
        "add to favorites" | "remove from favorites" => IconName::Star,
        "share" => IconName::Share,
        "edit" => IconName::Pencil,
        "rename" => IconName::TextCursorInput,
        "cut" => IconName::Scissors,
        "copy" => IconName::Copy,
        "copy as path" | "copy folder path" | "create shortcut" | "shortcut" => IconName::Link,
        "paste" | "paste shortcut" => IconName::ClipboardPaste,
        "delete" | "empty recycle bin" => IconName::Trash,
        "refresh" => IconName::RefreshCw,
        "properties" => IconName::Wrench,
        "new" => IconName::CirclePlus,
        "folder" => IconName::FolderPlus,
        "text document" => IconName::FileText,
        "display settings" => IconName::MonitorCog,
        "personalize" => IconName::Paintbrush,
        "app extensions" => IconName::Blocks,
        "more options" => IconName::Ellipsis,
        "open in terminal" => IconName::SquareTerminal,
        "restore" => IconName::Minimize2,
        "move" => IconName::Move,
        "size" => IconName::Scaling,
        "minimize" => IconName::Minus,
        "maximize" => IconName::Square,
        "close" => IconName::X,
        _ => return None,
    })
}

fn render_check_indicator(checked: bool, radio: bool, icon_color: gpui_kit::Hsla) -> AnyElement {
    let inner = if checked && radio {
        div()
            .size(px(5.))
            .rounded_full()
            .bg(icon_color)
            .into_any_element()
    } else if checked {
        Icon::new(IconName::Check)
            .size(px(13.))
            .text_color(icon_color)
            .into_any_element()
    } else {
        div().size(px(16.)).into_any_element()
    };

    h_flex()
        .w(px(16.))
        .h(px(16.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

fn render_icon_slot(
    icon: Option<&MenuIcon>,
    cached_image: Option<&Arc<RenderImage>>,
    label: &str,
    checked: bool,
    radio: bool,
    separate_check_gutter: bool,
    disabled: bool,
    icon_color: gpui_kit::Hsla,
) -> AnyElement {
    let inner = if let Some(image) = cached_image {
        let el = img(Arc::clone(image))
            .size(px(16.))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain);
        if disabled {
            el.opacity(0.42).into_any_element()
        } else {
            el.into_any_element()
        }
    } else if let Some(MenuIcon::Named(name)) = icon
        && let Some(icon_name) = resolve_named_icon(name)
    {
        Icon::new(icon_name)
            .size(px(16.))
            .text_color(icon_color)
            .into_any_element()
    } else if !separate_check_gutter && checked {
        return render_check_indicator(checked, radio, icon_color);
    } else if !radio && let Some(icon_name) = fallback_icon_for_label(label) {
        Icon::new(icon_name)
            .size(px(16.))
            .text_color(icon_color)
            .into_any_element()
    } else {
        div().size(px(16.)).into_any_element()
    };

    h_flex()
        .w(px(16.))
        .h(px(16.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

enum SessionMode {
    Hidden,
    Loading {
        seq: u64,
        version: u64,
        anchor: (i32, i32),
        flip: FlipLock,
    },
    Ready {
        seq: u64,
        anchor: (i32, i32),
        flip: FlipLock,
        levels: Vec<OpenLevel>,
        classic_items: Option<Vec<MenuEntry>>,
        active_level: usize,
        opened_at: Instant,
        was_active: bool,
    },
}

pub struct PopupCoordinator {
    panels: [Option<PanelSlot>; MAX_LEVELS],
    mode: SessionMode,
    reply: Option<mpsc::SyncSender<u32>>,
    last_logical_height: f32,
    next_version: u64,
    icon_cache: HashMap<u64, Arc<RenderImage>>,
    backdrop: Option<crate::liquid_glass::ScreenBackdrop>,
    loading_glass: Option<Arc<RenderImage>>,
    adapt_accent: bool,
    menu_theme: crate::config::MenuTheme,
    menu_opacity: u8,
    compact: bool,
    rtl: bool,
    font_family: SharedString,
    hotkey_hint_style: crate::config::HotkeyHintStyle,
    menu_animation: crate::config::MenuAnimation,
    animation_speed: crate::config::AnimationSpeed,
    open_seqs: [u64; MAX_LEVELS],
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    _watchdog: Option<Task<()>>,
    _hover_task: Option<Task<()>>,
    _blur_task: Option<Task<()>>,
}

impl Drop for PopupCoordinator {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }
}

impl PopupCoordinator {
    fn new() -> Self {
        Self {
            panels: std::array::from_fn(|_| None),
            mode: SessionMode::Hidden,
            reply: None,
            last_logical_height: DEFAULT_LOADING_HEIGHT,
            next_version: 1,
            icon_cache: HashMap::new(),
            backdrop: None,
            loading_glass: None,
            adapt_accent: false,
            menu_theme: crate::config::MenuTheme::Windows11,
            menu_opacity: 65,
            compact: false,
            rtl: false,
            font_family: "Segoe UI Variable".into(),
            hotkey_hint_style: crate::config::HotkeyHintStyle::Underline,
            menu_animation: crate::config::MenuAnimation::None,
            animation_speed: crate::config::AnimationSpeed::Snappy,
            open_seqs: [0; MAX_LEVELS],
            accent_palette: None,
            _watchdog: None,
            _hover_task: None,
            _blur_task: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn register_panel(
        &mut self,
        level: usize,
        handle: WindowHandle<MenuPanelView>,
        hwnd_raw: isize,
        scroll: Option<ScrollHandle>,
        win_gen: Arc<AtomicU64>,
        rendered_version: Arc<AtomicU64>,
        pending_uncloak: Arc<AtomicU64>,
        pending_activate: Arc<AtomicBool>,
    ) {
        if level < MAX_LEVELS {
            self.panels[level] = Some(PanelSlot {
                handle,
                hwnd_raw,
                win_gen,
                rendered_version,
                pending_uncloak,
                pending_activate,
                scroll,
            });
        }
    }

    fn next_panel_version(&mut self) -> u64 {
        let v = self.next_version;
        self.next_version = self.next_version.wrapping_add(1).max(1);
        v
    }

    fn is_level_visible(&self, level: usize) -> bool {
        match &self.mode {
            SessionMode::Hidden => false,
            SessionMode::Loading { .. } => level == 0,
            SessionMode::Ready { levels, .. } => level < levels.len(),
        }
    }

    fn panel_version(&self, level: usize) -> u64 {
        match &self.mode {
            SessionMode::Loading { version, .. } if level == 0 => *version,
            SessionMode::Ready { levels, .. } => levels.get(level).map_or(0, |l| l.version),
            _ => 0,
        }
    }

    fn is_own_hwnd(&self, hwnd_raw: isize) -> bool {
        hwnd_raw != 0
            && self
                .panels
                .iter()
                .flatten()
                .any(|slot| slot.hwnd_raw == hwnd_raw)
    }

    fn cancel_pending_reply(&mut self) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }

    fn begin_pre_show(&mut self, seq: u64, anchor_x: i32, anchor_y: i32, cx: &mut Context<Self>) {
        self.cancel_pending_reply();
        self._hover_task = None;
        self._blur_task = None;
        self.hide_panels_from(1, cx);

        let logical_height = self.last_logical_height.clamp(180.0, 380.0);
        let (work, full, scale) = monitor_bounds_and_scale(anchor_x, anchor_y);
        if self.menu_theme.uses_optical_glass()
            && matches!(self.mode, SessionMode::Hidden)
        {
            self.backdrop =
                crate::liquid_glass::ScreenBackdrop::capture_around(anchor_x, anchor_y, full);
        }
        let width_px = (BASE_MENU_WIDTH * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, flip) = place_rect(anchor_x, anchor_y, width_px, height_px, work, 0, None);
        self.loading_glass = render_panel_glass(
            self.backdrop.as_ref(),
            self.menu_theme,
            self.adapt_accent,
            self.accent_palette,
            self.menu_opacity,
            (x, y, width_px, height_px),
            scale,
            cx,
        );

        let version = self.next_panel_version();
        self.open_seqs[0] = self.open_seqs[0].wrapping_add(1).max(1);
        self.mode = SessionMode::Loading {
            seq,
            version,
            anchor: (anchor_x, anchor_y),
            flip,
        };
        crate::taskbar_menu::set_popup_open(true);
        cx.notify();

        // Reveal instantly without activating so Explorer finishes QueryContextMenu uninterrupted.
        self.queue_show_panel(0, x, y, width_px, height_px, scale, false, cx);

        self._watchdog = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(PRESHOW_WATCHDOG_MS))
                .await;
            let _ = this.update(cx, |coord, cx| {
                if matches!(coord.mode, SessionMode::Loading { seq: s, .. } if s == seq) {
                    coord.hide_all(cx);
                }
            });
        }));
    }

    fn show_menu(
        &mut self,
        seq: u64,
        req: MenuRequest,
        classic_items: Option<Vec<MenuEntry>>,
        reply: mpsc::SyncSender<u32>,
        cx: &mut Context<Self>,
    ) -> Option<WindowHandle<MenuPanelView>> {
        self.cancel_pending_reply();
        self._watchdog = None;
        self._hover_task = None;
        self._blur_task = None;
        self.hide_panels_from(1, cx);

        // Refresh Windows accent palette on each menu open when adaptation is enabled
        // (covers slideshow wallpaper auto-accent changes automatically).
        if self.adapt_accent {
            self.accent_palette = crate::registry::windows_accent_palette();
        }

        // Preserve PreShow's flip direction when hydrating the same click so the popup never jumps.
        let (anchor_x, anchor_y, lock) = match self.mode {
            SessionMode::Loading {
                seq: prev_seq,
                anchor: (px_x, px_y),
                flip,
                ..
            } if req.tpm_align == 0
                && ((seq != 0 && prev_seq == seq)
                    || ((req.x - px_x).abs() <= 16 && (req.y - px_y).abs() <= 16)) =>
            {
                (px_x, px_y, Some(flip))
            }
            _ => (req.x, req.y, None),
        };

        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme);
        let (mut work, full, scale) = monitor_bounds_and_scale(anchor_x, anchor_y);
        if self.menu_theme.uses_optical_glass() && self.backdrop.is_none() {
            self.backdrop =
                crate::liquid_glass::ScreenBackdrop::capture_around(anchor_x, anchor_y, full);
        }
        // Allow menus anchored inside the taskbar (e.g. tray icon right-click) to place their
        // bottom edge at the cursor instead of clamping up to the taskbar's top edge.
        if anchor_y > work.bottom && (req.tpm_align & TPM_ALIGN_BOTTOM) != 0 {
            work.bottom = full.bottom;
        }
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let logical_width =
            estimate_width(&req.top_actions, &req.items, true, show_keycaps, self.menu_theme);
        let logical_height = estimate_height(
            &req.top_actions,
            &req.items,
            max_menu_height(work, scale),
            metrics,
        );
        self.last_logical_height = logical_height;

        let width_px = (logical_width * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, flip) = place_rect(anchor_x, anchor_y, width_px, height_px, work, req.tpm_align, lock);
        let version = self.next_panel_version();
        if lock.is_none() {
            self.open_seqs[0] = self.open_seqs[0].wrapping_add(1).max(1);
        }
        let top_images = build_top_images(&mut self.icon_cache, &req.top_actions, cx);
        let images = build_level_images(&mut self.icon_cache, &req.items, cx);
        let glass_image = render_panel_glass(
            self.backdrop.as_ref(),
            self.menu_theme,
            self.adapt_accent,
            self.accent_palette,
            self.menu_opacity,
            (x, y, width_px, height_px),
            scale,
            cx,
        );

        self.reply = Some(reply);
        crate::taskbar_menu::set_popup_open(true);
        self.mode = SessionMode::Ready {
            seq,
            anchor: (anchor_x, anchor_y),
            flip,
            levels: vec![OpenLevel {
                parent_row: None,
                submenu_label: None,
                top_actions: req.top_actions,
                top_images,
                items: req.items,
                images,
                glass_image,
                highlighted: None,
                rect: (x, y, width_px, height_px),
                scale,
                work,
                version,
            }],
            classic_items,
            active_level: 0,
            opened_at: Instant::now(),
            was_active: false,
        };
        cx.notify();

        self.queue_show_panel(0, x, y, width_px, height_px, scale, true, cx);
        self.panels[0].as_ref().map(|slot| slot.handle)
    }

    fn apply_shell_update(
        &mut self,
        seq: u64,
        top_actions: Vec<TopAction>,
        items: Vec<MenuEntry>,
        classic_items: Vec<MenuEntry>,
        cx: &mut Context<Self>,
    ) {
        let next_ver_child = self.next_panel_version();
        let scroll_y = self.panel_scroll_y(0);
        let mut reposition_level0: Option<(i32, i32, i32, i32, f32)> = None;
        let mut reposition_level1: Option<(i32, i32, i32, i32, f32)> = None;
        let mut hide_from: Option<usize> = None;

        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme);
        let menu_theme = self.menu_theme;
        let adapt_accent = self.adapt_accent;
        let accent_palette = self.accent_palette;
        let menu_opacity = self.menu_opacity;
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        {
            let Self {
                mode,
                icon_cache,
                backdrop,
                ..
            } = self;
            let SessionMode::Ready {
                seq: current_seq,
                anchor,
                flip,
                levels,
                classic_items: stored_classic,
                active_level,
                ..
            } = mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }

            if !classic_items.is_empty() {
                *stored_classic = Some(classic_items);
            }

            let Some(root) = levels.first_mut() else {
                return;
            };

            let prev_highlight_label = root
                .highlighted
                .and_then(|i| root.items.get(i))
                .and_then(entry_label)
                .map(str::to_owned);

            let new_w =
                (estimate_width(&top_actions, &items, true, show_keycaps, menu_theme) * root.scale)
                    .ceil() as i32;
            let new_h = (estimate_height(
                &top_actions,
                &items,
                max_menu_height(root.work, root.scale),
                metrics,
            ) * root.scale)
                .ceil() as i32;
            let (rx, ry, _) =
                place_rect(anchor.0, anchor.1, new_w, new_h, root.work, 0, Some(*flip));
            let new_rect = (rx, ry, new_w, new_h);
            if new_rect != root.rect {
                root.rect = new_rect;
                root.glass_image = render_panel_glass(
                    backdrop.as_ref(),
                    menu_theme,
                    adapt_accent,
                    accent_palette,
                    menu_opacity,
                    new_rect,
                    root.scale,
                    cx,
                );
                reposition_level0 = Some((rx, ry, new_w, new_h, root.scale));
            }

            root.top_images = build_top_images(icon_cache, &top_actions, cx);
            root.top_actions = top_actions;
            root.images = build_level_images(icon_cache, &items, cx);
            root.items = items;
            root.highlighted = prev_highlight_label.and_then(|lbl| {
                root.items
                    .iter()
                    .position(|e| entry_label(e) == Some(lbl.as_str()))
            });

            // If a level-1 submenu was already hovered open while loading, refresh it in-place.
            if levels.len() > 1
                && let Some(open_lbl) = levels[1].submenu_label.clone()
            {
                let found = levels[0].items.iter().enumerate().find_map(|(i, e)| {
                    if let MenuEntry::Submenu {
                        label, children, ..
                    } = e
                        && label == &open_lbl
                    {
                        Some((i, children.clone()))
                    } else {
                        None
                    }
                });

                match found {
                    Some((new_parent_row, children)) if !children.is_empty() => {
                        if levels.len() > 2 {
                            levels.truncate(2);
                            *active_level = (*active_level).min(1);
                            hide_from = Some(2);
                        }
                        let parent_rect = levels[0].rect;
                        let parent_scale = levels[0].scale;
                        let parent_work = levels[0].work;
                        let row_y = (row_logical_y(
                            &levels[0].top_actions,
                            &levels[0].items,
                            new_parent_row,
                            metrics,
                            flip.flip_y,
                        ) + scroll_y)
                            .max(0.0);
                        let row_top_px = parent_rect.1 + (row_y * parent_scale).round() as i32;
                        let child_w =
                            (estimate_width(&[], &children, false, show_keycaps, menu_theme)
                                * parent_scale)
                                .ceil() as i32;
                        let child_h = (estimate_height(
                            &[],
                            &children,
                            max_menu_height(parent_work, parent_scale),
                            metrics,
                        ) * parent_scale)
                            .ceil() as i32;
                        let overlap_px =
                            (metrics.submenu_overlap * parent_scale).round() as i32;
                        let pad_top_px = (metrics.menu_pad_y * parent_scale).round() as i32;
                        let (cx_pos, cy_pos) = place_submenu_rect(
                            parent_rect,
                            row_top_px,
                            child_w,
                            child_h,
                            overlap_px,
                            pad_top_px,
                            parent_work,
                            self.rtl,
                        );
                        levels[1].parent_row = Some(new_parent_row);
                        levels[1].images = build_level_images(icon_cache, &children, cx);
                        levels[1].items = children;
                        levels[1].highlighted = None;
                        levels[1].rect = (cx_pos, cy_pos, child_w, child_h);
                        levels[1].glass_image = render_panel_glass(
                            backdrop.as_ref(),
                            menu_theme,
                            adapt_accent,
                            accent_palette,
                            menu_opacity,
                            (cx_pos, cy_pos, child_w, child_h),
                            parent_scale,
                            cx,
                        );
                        levels[1].version = next_ver_child;
                        reposition_level1 = Some((cx_pos, cy_pos, child_w, child_h, parent_scale));
                    }
                    _ => {
                        levels.truncate(1);
                        *active_level = 0;
                        hide_from = Some(1);
                    }
                }
            }
        }

        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        if let Some((x, y, w, h, s)) = reposition_level0 {
            self.queue_show_panel(0, x, y, w, h, s, false, cx);
        }
        if let Some((x, y, w, h, s)) = reposition_level1 {
            self.queue_show_panel(1, x, y, w, h, s, false, cx);
        }
        cx.notify();
    }

    /// Handles clicking or pressing Enter on an item. `"Show more options"` swaps the popup
    /// in-place in 0 ms when the classic `IContextMenu` items are already loaded.
    fn activate_item(&mut self, id: u32, cx: &mut Context<Self>) {
        if id == CMD_SHOW_MORE_OPTIONS && self.switch_to_classic_in_place(cx) {
            return;
        }
        self.finish(id, cx);
    }

    fn switch_to_classic_in_place(&mut self, cx: &mut Context<Self>) -> bool {
        let next_ver = self.next_panel_version();
        let rect_to_show = {
            let Self {
                mode,
                icon_cache,
                backdrop,
                menu_theme,
                adapt_accent,
                accent_palette,
                menu_opacity,
                compact,
                hotkey_hint_style,
                ..
            } = self;
            let SessionMode::Ready {
                anchor,
                flip,
                levels,
                classic_items,
                active_level,
                ..
            } = mode
            else {
                return false;
            };
            let Some(classic) = classic_items.take() else {
                return false;
            };
            if classic.is_empty() {
                return false;
            }
            let Some(root) = levels.first() else {
                return false;
            };
            let scale = root.scale;
            let work = root.work;
            let metrics = MenuMetrics::for_style(*compact, *menu_theme);
            let show_keycaps = *hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
            let w_px = (estimate_width(&[], &classic, true, show_keycaps, *menu_theme) * scale)
                .ceil() as i32;
            let h_px =
                (estimate_height(&[], &classic, max_menu_height(work, scale), metrics) * scale)
                    .ceil() as i32;
            let (x, y, _) = place_rect(anchor.0, anchor.1, w_px, h_px, work, 0, Some(*flip));
            let images = build_level_images(icon_cache, &classic, cx);
            let glass_image = render_panel_glass(
                backdrop.as_ref(),
                *menu_theme,
                *adapt_accent,
                *accent_palette,
                *menu_opacity,
                (x, y, w_px, h_px),
                scale,
                cx,
            );

            levels.clear();
            levels.push(OpenLevel {
                parent_row: None,
                submenu_label: None,
                top_actions: Vec::new(),
                top_images: Vec::new(),
                items: classic,
                images,
                glass_image,
                highlighted: None,
                rect: (x, y, w_px, h_px),
                scale,
                work,
                version: next_ver,
            });
            *active_level = 0;
            (x, y, w_px, h_px, scale)
        };

        self._hover_task = None;
        self.hide_panels_from(1, cx);
        self.queue_show_panel(
            0,
            rect_to_show.0,
            rect_to_show.1,
            rect_to_show.2,
            rect_to_show.3,
            rect_to_show.4,
            true,
            cx,
        );
        cx.notify();
        true
    }

    fn panel_scroll_y(&self, level: usize) -> f32 {
        self.panels
            .get(level)
            .and_then(|slot| slot.as_ref())
            .and_then(|slot| slot.scroll.as_ref())
            .map(|scroll| f32::from(scroll.offset().y))
            .unwrap_or(0.0)
    }

    fn mark_active(&mut self) {
        if let SessionMode::Ready { was_active, .. } = &mut self.mode {
            *was_active = true;
        }
        self._blur_task = None;
    }

    fn on_panel_deactivated(&mut self, cx: &mut Context<Self>) {
        let SessionMode::Ready {
            seq,
            was_active,
            opened_at,
            ..
        } = &self.mode
        else {
            return;
        };
        if !*was_active && opened_at.elapsed() <= Duration::from_millis(180) {
            return;
        }
        let seq = *seq;

        // Wait one UI-loop turn so Windows finishes transferring foreground activation when
        // clicking from a parent popup into one of our cascading submenu popup windows.
        self._blur_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(15))
                .await;
            let _ = this.update(cx, |coord, cx| {
                if !matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                    return;
                }
                let fg = unsafe { GetForegroundWindow() }.0 as isize;
                if !coord.is_own_hwnd(fg) {
                    coord.finish(0, cx);
                }
            });
        }));
    }

    fn on_hover_top_bar(&mut self, cx: &mut Context<Self>) {
        let (seq, has_child) = match &mut self.mode {
            SessionMode::Ready {
                seq,
                levels,
                active_level,
                ..
            } => {
                if let Some(root) = levels.first_mut() {
                    root.highlighted = None;
                }
                *active_level = 0;
                (*seq, levels.len() > 1)
            }
            _ => return,
        };
        self._hover_task = None;
        cx.notify();
        if has_child {
            self._hover_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(SUBMENU_CLOSE_DELAY_MS))
                    .await;
                let _ = this.update(cx, |coord, cx| {
                    if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                        coord.close_levels_from(1, cx);
                    }
                });
            }));
        }
    }

    fn on_hover_row(&mut self, level: usize, idx: usize, cx: &mut Context<Self>) {
        let (seq, is_submenu, same_open_child, has_open_child) = match &mut self.mode {
            SessionMode::Ready {
                seq,
                levels,
                active_level,
                ..
            } => {
                let Some(panel) = levels.get_mut(level) else {
                    return;
                };
                let changed = panel.highlighted != Some(idx) || *active_level != level;
                panel.highlighted = Some(idx);
                *active_level = level;
                let is_sub = matches!(
                    panel.items.get(idx),
                    Some(MenuEntry::Submenu {
                        disabled: false,
                        children,
                        ..
                    }) if !children.is_empty()
                );
                let has_child = levels.len() > level + 1;
                let same_child = levels
                    .get(level + 1)
                    .is_some_and(|child| child.parent_row == Some(idx));
                if !changed && ((is_sub && same_child) || (!is_sub && !has_child)) {
                    return;
                }
                (*seq, is_sub, same_child, has_child)
            }
            _ => return,
        };

        self._hover_task = None;
        cx.notify();

        if is_submenu {
            if !same_open_child && level + 1 < MAX_LEVELS {
                self._hover_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(SUBMENU_OPEN_DELAY_MS))
                        .await;
                    let _ = this.update(cx, |coord, cx| {
                        if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                            coord.open_submenu_at(level, idx, false, cx);
                        }
                    });
                }));
            }
        } else if has_open_child {
            self._hover_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(SUBMENU_CLOSE_DELAY_MS))
                    .await;
                let _ = this.update(cx, |coord, cx| {
                    if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                        coord.close_levels_from(level + 1, cx);
                    }
                });
            }));
        }
    }

    fn open_submenu_at(
        &mut self,
        parent_level: usize,
        row_idx: usize,
        focus_first_child: bool,
        cx: &mut Context<Self>,
    ) {
        if parent_level + 1 >= MAX_LEVELS {
            return;
        }
        self._hover_task = None;

        let scroll_y = self.panel_scroll_y(parent_level);
        let version = self.next_panel_version();

        let (child_level, rect_to_show, hide_from) = {
            let Self {
                mode,
                icon_cache,
                backdrop,
                menu_theme,
                adapt_accent,
                accent_palette,
                menu_opacity,
                compact,
                rtl,
                hotkey_hint_style,
                ..
            } = self;
            let SessionMode::Ready {
                flip,
                levels,
                active_level,
                ..
            } = mode
            else {
                return;
            };
            let Some(parent) = levels.get(parent_level) else {
                return;
            };
            let Some(MenuEntry::Submenu {
                label,
                disabled: false,
                children,
                ..
            }) = parent.items.get(row_idx).cloned()
            else {
                return;
            };
            if children.is_empty() {
                return;
            }

            let metrics = MenuMetrics::for_style(*compact, *menu_theme);
            let parent_rect = parent.rect;
            let parent_scale = parent.scale;
            let parent_work = parent.work;
            let bar_at_bottom = parent_level == 0 && flip.flip_y;
            let visible_row_y = (row_logical_y(
                &parent.top_actions,
                &parent.items,
                row_idx,
                metrics,
                bar_at_bottom,
            ) + scroll_y)
                .max(0.0);
            let row_top_px = parent_rect.1 + (visible_row_y * parent_scale).round() as i32;

            let show_keycaps = *hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
            let child_w =
                (estimate_width(&[], &children, false, show_keycaps, *menu_theme)
                    * parent_scale)
                    .ceil() as i32;
            let child_h = (estimate_height(
                &[],
                &children,
                max_menu_height(parent_work, parent_scale),
                metrics,
            ) * parent_scale)
                .ceil() as i32;
            let overlap_px = (metrics.submenu_overlap * parent_scale).round() as i32;
            let pad_top_px = (metrics.menu_pad_y * parent_scale).round() as i32;
            let (x, y) = place_submenu_rect(
                parent_rect,
                row_top_px,
                child_w,
                child_h,
                overlap_px,
                pad_top_px,
                parent_work,
                *rtl,
            );

            let child_level = parent_level + 1;
            let highlighted = if focus_first_child {
                first_selectable(&children)
            } else {
                None
            };

            let had_deeper = levels.len() > child_level + 1;
            let images = build_level_images(icon_cache, &children, cx);
            let glass_image = render_panel_glass(
                backdrop.as_ref(),
                *menu_theme,
                *adapt_accent,
                *accent_palette,
                *menu_opacity,
                (x, y, child_w, child_h),
                parent_scale,
                cx,
            );
            levels.truncate(child_level);
            levels.push(OpenLevel {
                parent_row: Some(row_idx),
                submenu_label: Some(label),
                top_actions: Vec::new(),
                top_images: Vec::new(),
                items: children,
                images,
                glass_image,
                highlighted,
                rect: (x, y, child_w, child_h),
                scale: parent_scale,
                work: parent_work,
                version,
            });
            if focus_first_child {
                *active_level = child_level;
            }

            (
                child_level,
                (x, y, child_w, child_h, parent_scale),
                if had_deeper {
                    Some(child_level + 1)
                } else {
                    None
                },
            )
        };

        if child_level < MAX_LEVELS {
            self.open_seqs[child_level] = self.open_seqs[child_level].wrapping_add(1).max(1);
        }

        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        self.queue_show_panel(
            child_level,
            rect_to_show.0,
            rect_to_show.1,
            rect_to_show.2,
            rect_to_show.3,
            rect_to_show.4,
            false,
            cx,
        );
        cx.notify();
    }

    fn close_levels_from(&mut self, from_level: usize, cx: &mut Context<Self>) {
        if let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &mut self.mode
        {
            if levels.len() <= from_level {
                return;
            }
            levels.truncate(from_level);
            if !levels.is_empty() {
                *active_level = (*active_level).min(levels.len() - 1);
            }
        } else {
            return;
        }
        self.hide_panels_from(from_level, cx);
        cx.notify();
    }

    fn finish(&mut self, id: u32, cx: &mut Context<Self>) {
        let reply = self.reply.take();
        self._watchdog = None;
        self._hover_task = None;
        self._blur_task = None;
        self.backdrop = None;
        self.loading_glass = None;
        self.mode = SessionMode::Hidden;
        crate::taskbar_menu::set_popup_open(false);
        cx.notify();

        let panels: Vec<(isize, Arc<AtomicU64>, Arc<AtomicU64>, u64)> = self
            .panels
            .iter()
            .flatten()
            .filter(|slot| slot.hwnd_raw != 0)
            .map(|slot| {
                let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
                slot.pending_uncloak.store(0, Ordering::Release);
                (
                    slot.hwnd_raw,
                    Arc::clone(&slot.win_gen),
                    Arc::clone(&slot.pending_uncloak),
                    generation,
                )
            })
            .collect();

        // Hide all popup windows BEFORE firing `reply` so Explorer regains foreground focus
        // cleanly without our hiding popup cancelling inline rename or stealing activation.
        struct ReplyOnDrop(Option<(mpsc::SyncSender<u32>, u32)>);
        impl Drop for ReplyOnDrop {
            fn drop(&mut self) {
                if let Some((tx, id)) = self.0.take() {
                    let _ = tx.send(id);
                }
            }
        }
        let guard = ReplyOnDrop(reply.map(|tx| (tx, id)));

        cx.foreground_executor()
            .spawn(async move {
                for (hwnd_raw, win_gen, pending_uncloak, generation) in panels {
                    if win_gen.load(Ordering::Acquire) == generation {
                        pending_uncloak.store(0, Ordering::Release);
                        let hwnd = HWND(hwnd_raw as *mut _);
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        set_cloaked(hwnd, false);
                    }
                }
                drop(guard);
            })
            .detach();
    }

    fn hide_all(&mut self, cx: &mut Context<Self>) {
        self._watchdog = None;
        self._hover_task = None;
        self._blur_task = None;
        self.backdrop = None;
        self.loading_glass = None;
        self.mode = SessionMode::Hidden;
        crate::taskbar_menu::set_popup_open(false);
        cx.notify();
        self.hide_panels_from(0, cx);
    }

    fn hide_panels_from(&self, from_level: usize, cx: &Context<Self>) {
        for level in from_level..MAX_LEVELS {
            self.queue_hide_panel(level, cx);
        }
    }

    /// Dispatches `SetWindowPos` / `SetForegroundWindow` on the main-thread foreground executor
    /// outside GPUI's `App`/`Window` borrow so synchronous `WM_SIZE` / `WM_ACTIVATE` never re-enter.
    #[allow(clippy::too_many_arguments)]
    fn queue_show_panel(
        &self,
        level: usize,
        x: i32,
        y: i32,
        width_px: i32,
        height_px: i32,
        scale: f32,
        activate: bool,
        cx: &Context<Self>,
    ) {
        let Some(slot) = self.panels.get(level).and_then(|s| s.as_ref()) else {
            return;
        };
        let hwnd_raw = slot.hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let shadow_pad = self.menu_theme.shadow_padding();
        let is_transparent = shadow_pad.is_some();
        let (x, y, width_px, height_px) = if let Some((px_pad, pt_pad, pb_pad)) = shadow_pad {
            let pad_x = (px_pad * scale).round() as i32;
            let pad_top = (pt_pad * scale).round() as i32;
            let pad_bottom = (pb_pad * scale).round() as i32;
            (
                x - pad_x,
                y - pad_top,
                width_px + pad_x * 2,
                height_px + pad_top + pad_bottom,
            )
        } else {
            (x, y, width_px, height_px)
        };
        let target_version = self.panel_version(level);
        let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let win_gen = Arc::clone(&slot.win_gen);
        let rendered_version = Arc::clone(&slot.rendered_version);
        let pending_uncloak = Arc::clone(&slot.pending_uncloak);
        let pending_activate = Arc::clone(&slot.pending_activate);
        cx.foreground_executor()
            .spawn(async move {
                if win_gen.load(Ordering::Acquire) != generation {
                    return;
                }
                let hwnd = HWND(hwnd_raw as *mut _);
                let mut wr = RECT::default();
                let mut cr = RECT::default();
                let (nc_w, nc_h) = if unsafe {
                    GetWindowRect(hwnd, &raw mut wr).is_ok()
                        && GetClientRect(hwnd, &raw mut cr).is_ok()
                } {
                    (
                        ((wr.right - wr.left) - (cr.right - cr.left)).max(0),
                        ((wr.bottom - wr.top) - (cr.bottom - cr.top)).max(0),
                    )
                } else {
                    (0, 0)
                };
                let flags = if activate {
                    SWP_SHOWWINDOW
                } else {
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                };
                let needs_paint =
                    target_version != 0 && rendered_version.load(Ordering::Acquire) < target_version;
                if needs_paint {
                    // Cloak while moving/resizing/painting so DWM never flashes the previous menu's frame.
                    set_cloaked(hwnd, true);
                }
                if !is_transparent {
                    // Flip to active *before* showing; flipping after makes DWM crossfade grey -> Acrylic.
                    keep_backdrop_active(hwnd);
                }
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        x,
                        y,
                        width_px + nc_w,
                        height_px + nc_h,
                        flags,
                    );
                }
                if needs_paint {
                    unsafe {
                        let _ =
                            RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
                    }
                    if rendered_version.load(Ordering::Acquire) >= target_version {
                        pending_uncloak.store(0, Ordering::Release);
                        if activate {
                            activate_hwnd(hwnd);
                        }
                        if !is_transparent {
                            keep_backdrop_active(hwnd);
                        }
                        set_cloaked(hwnd, false);
                    } else {
                        pending_activate.store(activate, Ordering::Release);
                        pending_uncloak.store(generation, Ordering::Release);
                    }
                } else {
                    if activate {
                        activate_hwnd(hwnd);
                    }
                    if !is_transparent {
                        keep_backdrop_active(hwnd);
                    }
                }
            })
            .detach();
    }

    fn queue_hide_panel(&self, level: usize, cx: &Context<Self>) {
        let Some(slot) = self.panels.get(level).and_then(|s| s.as_ref()) else {
            return;
        };
        let hwnd_raw = slot.hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        slot.pending_uncloak.store(0, Ordering::Release);
        let win_gen = Arc::clone(&slot.win_gen);
        let pending_uncloak = Arc::clone(&slot.pending_uncloak);
        cx.foreground_executor()
            .spawn(async move {
                if win_gen.load(Ordering::Acquire) != generation {
                    return;
                }
                pending_uncloak.store(0, Ordering::Release);
                let hwnd = HWND(hwnd_raw as *mut _);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                set_cloaked(hwnd, false);
            })
            .detach();
    }

    fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let Some(panel) = levels.get_mut(*active_level) else {
            return;
        };
        let selectable: Vec<usize> = panel
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                MenuEntry::Item {
                    disabled: false, ..
                } => Some(i),
                MenuEntry::Submenu {
                    disabled: false,
                    children,
                    ..
                } if !children.is_empty() => Some(i),
                _ => None,
            })
            .collect();
        if selectable.is_empty() {
            return;
        }
        let next_pos = match panel
            .highlighted
            .and_then(|h| selectable.iter().position(|&i| i == h))
        {
            Some(pos) => (pos as isize + delta).rem_euclid(selectable.len() as isize) as usize,
            None if delta > 0 => 0,
            None => selectable.len() - 1,
        };
        panel.highlighted = Some(selectable[next_pos]);
        cx.notify();
    }

    fn set_highlight_edge(&mut self, first: bool, cx: &mut Context<Self>) {
        let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let Some(panel) = levels.get_mut(*active_level) else {
            return;
        };
        let target = if first {
            first_selectable(&panel.items)
        } else {
            panel.items.iter().rposition(|e| match e {
                MenuEntry::Item {
                    disabled: false, ..
                } => true,
                MenuEntry::Submenu {
                    disabled: false,
                    children,
                    ..
                } => !children.is_empty(),
                _ => false,
            })
        };
        if let Some(idx) = target {
            panel.highlighted = Some(idx);
            cx.notify();
        }
    }

    fn handle_key_down(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let key = keystroke.key.as_str();
        let mods = keystroke.modifiers;

        if !mods.control && !mods.alt && !mods.platform {
            match key {
                "escape" => {
                    if let SessionMode::Ready { active_level, .. } = &self.mode
                        && *active_level > 0
                    {
                        let target = *active_level;
                        self.close_levels_from(target, cx);
                    } else {
                        self.finish(0, cx);
                    }
                    return;
                }
                "up" => {
                    self.move_highlight(-1, cx);
                    return;
                }
                "down" => {
                    self.move_highlight(1, cx);
                    return;
                }
                "home" => {
                    self.set_highlight_edge(true, cx);
                    return;
                }
                "end" => {
                    self.set_highlight_edge(false, cx);
                    return;
                }
                "right" | "left" => {
                    let is_open_key = (key == "right" && !self.rtl) || (key == "left" && self.rtl);
                    if is_open_key {
                        if let SessionMode::Ready {
                            levels,
                            active_level,
                            ..
                        } = &self.mode
                            && let Some(panel) = levels.get(*active_level)
                            && let Some(idx) = panel.highlighted
                            && matches!(
                                panel.items.get(idx),
                                Some(MenuEntry::Submenu {
                                    disabled: false,
                                    children,
                                    ..
                                }) if !children.is_empty()
                            )
                        {
                            self.open_submenu_at(*active_level, idx, true, cx);
                        }
                    } else if let SessionMode::Ready { active_level, .. } = &self.mode
                        && *active_level > 0
                    {
                        let target = *active_level;
                        self.close_levels_from(target, cx);
                    }
                    return;
                }
                "backspace" => {
                    if let SessionMode::Ready { active_level, .. } = &self.mode
                        && *active_level > 0
                    {
                        let target = *active_level;
                        self.close_levels_from(target, cx);
                    }
                    return;
                }
                "enter" | "space" => {
                    let action = if let SessionMode::Ready {
                        levels,
                        active_level,
                        ..
                    } = &self.mode
                        && let Some(panel) = levels.get(*active_level)
                        && let Some(idx) = panel.highlighted
                    {
                        match panel.items.get(idx) {
                            Some(MenuEntry::Item {
                                id,
                                disabled: false,
                                ..
                            }) => Some((*active_level, idx, Some(*id))),
                            Some(MenuEntry::Submenu {
                                disabled: false,
                                children,
                                ..
                            }) if !children.is_empty() => Some((*active_level, idx, None)),
                            _ => None,
                        }
                    } else {
                        None
                    };

                    if let Some((lvl, idx, maybe_id)) = action {
                        match maybe_id {
                            Some(id) => self.activate_item(id, cx),
                            None => self.open_submenu_at(lvl, idx, true, cx),
                        }
                    }
                    return;
                }
                _ => {}
            }
        }

        let shortcut_id = if let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &self.mode
            && let Some(panel) = levels.get(*active_level)
        {
            match_shortcut_action(
                &panel.top_actions,
                &panel.items,
                keystroke,
                *active_level == 0,
            )
        } else {
            None
        };
        if let Some(id) = shortcut_id {
            self.activate_item(id, cx);
            return;
        }

        if !mods.control
            && !mods.platform
            && let Some(ch) = extract_hotkey_char(keystroke)
        {
            let hotkey_action = if let SessionMode::Ready {
                levels,
                active_level,
                ..
            } = &self.mode
                && let Some(panel) = levels.get(*active_level)
            {
                find_hotkey_action(
                    &panel.top_actions,
                    &panel.items,
                    panel.highlighted,
                    ch,
                    *active_level == 0,
                )
                .map(|act| (*active_level, act))
            } else {
                None
            };

            if let Some((lvl, act)) = hotkey_action {
                match act {
                    HotkeyAction::ActivateItem(id) => self.activate_item(id, cx),
                    HotkeyAction::OpenSubmenu(idx) => self.open_submenu_at(lvl, idx, true, cx),
                    HotkeyAction::HighlightItem(idx) => {
                        if let SessionMode::Ready { levels, .. } = &mut self.mode
                            && let Some(panel) = levels.get_mut(lvl)
                        {
                            panel.highlighted = Some(idx);
                            cx.notify();
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HotkeyTarget {
    Item(usize),
    Submenu(usize),
    TopAction(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HotkeyAction {
    ActivateItem(u32),
    OpenSubmenu(usize),
    HighlightItem(usize),
}

fn lowercase_char(ch: char) -> char {
    ch.to_lowercase().next().unwrap_or(ch)
}

fn extract_hotkey_char(keystroke: &Keystroke) -> Option<char> {
    if let Some(kc) = keystroke.key_char.as_deref() {
        let mut chars = kc.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && c.is_alphanumeric()
        {
            return Some(lowercase_char(c));
        }
    }
    let mut chars = keystroke.key.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_alphanumeric()
    {
        return Some(lowercase_char(c));
    }
    None
}

fn find_hotkey_action(
    top_actions: &[TopAction],
    items: &[MenuEntry],
    highlighted: Option<usize>,
    ch: char,
    is_root: bool,
) -> Option<HotkeyAction> {
    let target_ch = lowercase_char(ch);

    let collect_matches = |explicit_only: bool| -> Vec<HotkeyTarget> {
        let mut out = Vec::new();
        if is_root {
            for action in top_actions {
                if action.disabled {
                    continue;
                }
                let matched = if explicit_only {
                    action.mnemonic.map(lowercase_char) == Some(target_ch)
                } else {
                    action
                        .label
                        .chars()
                        .find(|c| c.is_alphanumeric())
                        .is_some_and(|c| lowercase_char(c) == target_ch)
                };
                if matched {
                    out.push(HotkeyTarget::TopAction(action.id));
                }
            }
        }
        for (idx, entry) in items.iter().enumerate() {
            match entry {
                MenuEntry::Item {
                    disabled: false,
                    label,
                    mnemonic,
                    ..
                } => {
                    let matched = if explicit_only {
                        mnemonic.map(lowercase_char) == Some(target_ch)
                    } else {
                        label
                            .chars()
                            .find(|c| c.is_alphanumeric())
                            .is_some_and(|c| lowercase_char(c) == target_ch)
                    };
                    if matched {
                        out.push(HotkeyTarget::Item(idx));
                    }
                }
                MenuEntry::Submenu {
                    disabled: false,
                    children,
                    label,
                    mnemonic,
                    ..
                } if !children.is_empty() => {
                    let matched = if explicit_only {
                        mnemonic.map(lowercase_char) == Some(target_ch)
                    } else {
                        label
                            .chars()
                            .find(|c| c.is_alphanumeric())
                            .is_some_and(|c| lowercase_char(c) == target_ch)
                    };
                    if matched {
                        out.push(HotkeyTarget::Submenu(idx));
                    }
                }
                _ => {}
            }
        }
        out
    };

    let mut matches = collect_matches(true);
    if matches.is_empty() {
        matches = collect_matches(false);
    }
    if matches.is_empty() {
        return None;
    }

    if matches.len() == 1 {
        return match matches[0] {
            HotkeyTarget::TopAction(id) => Some(HotkeyAction::ActivateItem(id)),
            HotkeyTarget::Item(idx) => match items.get(idx) {
                Some(MenuEntry::Item { id, .. }) => Some(HotkeyAction::ActivateItem(*id)),
                _ => None,
            },
            HotkeyTarget::Submenu(idx) => Some(HotkeyAction::OpenSubmenu(idx)),
        };
    }

    let row_indices: Vec<usize> = matches
        .iter()
        .filter_map(|m| match m {
            HotkeyTarget::Item(idx) | HotkeyTarget::Submenu(idx) => Some(*idx),
            HotkeyTarget::TopAction(_) => None,
        })
        .collect();
    if !row_indices.is_empty() {
        let next_idx = match highlighted {
            Some(curr) => row_indices
                .iter()
                .copied()
                .find(|&idx| idx > curr)
                .unwrap_or(row_indices[0]),
            None => row_indices[0],
        };
        return Some(HotkeyAction::HighlightItem(next_idx));
    }

    matches.iter().find_map(|m| match m {
        HotkeyTarget::TopAction(id) => Some(HotkeyAction::ActivateItem(*id)),
        _ => None,
    })
}

fn keystroke_matches_shortcut(keystroke: &Keystroke, shortcut: &str) -> bool {
    let mut need_ctrl = false;
    let mut need_alt = false;
    let mut need_shift = false;
    let mut target_key: Option<&str> = None;

    for raw_part in shortcut.split('+') {
        let part = raw_part.trim();
        if part.eq_ignore_ascii_case("ctrl") || part.eq_ignore_ascii_case("control") {
            need_ctrl = true;
        } else if part.eq_ignore_ascii_case("alt") {
            need_alt = true;
        } else if part.eq_ignore_ascii_case("shift") {
            need_shift = true;
        } else if !part.is_empty() {
            target_key = Some(part);
        }
    }

    let Some(target) = target_key else {
        return false;
    };
    let mods = keystroke.modifiers;
    if mods.platform
        || mods.control != need_ctrl
        || mods.alt != need_alt
        || mods.shift != need_shift
    {
        return false;
    }

    let k = keystroke.key.as_str();
    if k.eq_ignore_ascii_case(target) {
        return true;
    }
    matches!(
        (target.to_ascii_lowercase().as_str(), k),
        ("del", "delete") | ("esc", "escape") | ("return", "enter")
    )
}

fn match_shortcut_action(
    top_actions: &[TopAction],
    items: &[MenuEntry],
    keystroke: &Keystroke,
    is_root: bool,
) -> Option<u32> {
    for entry in items {
        if let MenuEntry::Item {
            id,
            disabled: false,
            shortcut: Some(sc),
            ..
        } = entry
            && keystroke_matches_shortcut(keystroke, sc)
        {
            return Some(*id);
        }
    }
    if is_root {
        for action in top_actions {
            if action.disabled {
                continue;
            }
            let sc = match action.label.as_str() {
                "Cut" => Some("Ctrl+X"),
                "Copy" => Some("Ctrl+C"),
                "Paste" => Some("Ctrl+V"),
                "Rename" => Some("F2"),
                "Delete" => Some("Delete"),
                _ => None,
            };
            if let Some(sc) = sc
                && keystroke_matches_shortcut(keystroke, sc)
            {
                return Some(action.id);
            }
        }
    }
    None
}

fn is_danger_menu_label(label: &str) -> bool {
    let lower = label.trim().to_ascii_lowercase();
    let base = lower.trim_end_matches("...").trim_end_matches('…').trim();
    matches!(
        base,
        "delete" | "permanently delete" | "empty recycle bin" | "uninstall"
    )
}

#[derive(Clone, Copy, Debug)]
struct ResolvedThemePalettes {
    m3: M3ExpressivePalette,
    bento: BentoGridPalette,
    calm: MinimalistPalette,
    term: TerminalMonoPalette,
}

#[derive(Clone, Copy, Debug)]
struct MenuPalette {
    fg: Hsla,
    disabled_fg: Hsla,
    secondary_fg: Hsla,
    icon_fg: Hsla,
    check_fg: Hsla,
    hover_bg: Hsla,
    hover_rim: Option<Hsla>,
    danger_fg: Hsla,
    danger_hover_bg: Hsla,
    danger_hover_rim: Option<Hsla>,
    divider_bg: Hsla,
}

impl MenuPalette {
    fn resolve(
        menu_theme: crate::config::MenuTheme,
        is_dark: bool,
        theme_fg: Hsla,
        hero: &crate::heroui::HeroTokens,
        palettes: &ResolvedThemePalettes,
    ) -> Self {
        match menu_theme {
            crate::config::MenuTheme::Lynx => {
                // Lynx renders over DWM Acrylic (`--overlay` wash + blurred wallpaper). Use
                // foreground-tinted translucent hover/separator layers so highlights always read
                // cleanly over dark, warm, or accent-tinted Acrylic without opaque grey muddiness.
                let fg = hero.overlay_foreground;
                Self {
                    fg,
                    disabled_fg: fg.opacity(hero.disabled_opacity),
                    secondary_fg: fg.opacity(if is_dark { 0.66 } else { 0.64 }),
                    icon_fg: fg.opacity(if is_dark { 0.88 } else { 0.85 }),
                    check_fg: hero.accent_soft_foreground,
                    hover_bg: fg.opacity(if is_dark {
                        crate::ui_tweaks::LYNX_POPUP_HOVER_OPACITY_DARK
                    } else {
                        crate::ui_tweaks::LYNX_POPUP_HOVER_OPACITY_LIGHT
                    }),
                    hover_rim: None,
                    danger_fg: hero.danger_soft_foreground,
                    danger_hover_bg: hero.danger.opacity(if is_dark { 0.22 } else { 0.14 }),
                    danger_hover_rim: None,
                    divider_bg: fg.opacity(if is_dark {
                        crate::ui_tweaks::LYNX_POPUP_SEPARATOR_OPACITY_DARK
                    } else {
                        crate::ui_tweaks::LYNX_POPUP_SEPARATOR_OPACITY_LIGHT
                    }),
                }
            }
            crate::config::MenuTheme::LiquidGlass => {
                let fg = if is_dark {
                    hsla(0.0, 0.0, 0.99, 1.0)
                } else {
                    hsla(0.0, 0.0, 0.04, 1.0)
                };
                Self {
                    fg,
                    disabled_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.36)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.32)
                    },
                    secondary_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.64)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.56)
                    },
                    icon_fg: if is_dark {
                        hsla(0.0, 0.0, 0.96, 0.90)
                    } else {
                        hsla(0.0, 0.0, 0.08, 0.85)
                    },
                    check_fg: hero.accent_soft_foreground,
                    hover_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.15)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.09)
                    },
                    hover_rim: None,
                    danger_fg: hero.danger_soft_foreground,
                    danger_hover_bg: hero.danger.opacity(if is_dark { 0.24 } else { 0.14 }),
                    danger_hover_rim: None,
                    divider_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.14)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.10)
                    },
                }
            }
            crate::config::MenuTheme::SpatialUi => {
                let fg = if is_dark {
                    hsla(0.0, 0.0, 1.0, 0.96)
                } else {
                    hsla(0.61, 0.16, 0.08, 0.94)
                };
                Self {
                    fg,
                    disabled_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.34)
                    } else {
                        hsla(0.61, 0.12, 0.12, 0.32)
                    },
                    secondary_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.60)
                    } else {
                        hsla(0.61, 0.12, 0.16, 0.60)
                    },
                    icon_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.92)
                    } else {
                        hsla(0.61, 0.14, 0.12, 0.86)
                    },
                    check_fg: if is_dark {
                        hsla(0.58, 0.95, 0.72, 1.0)
                    } else {
                        hero.accent_soft_foreground
                    },
                    hover_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.16)
                    } else {
                        hsla(0.61, 0.18, 0.12, 0.095)
                    },
                    hover_rim: Some(if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.26)
                    } else {
                        hsla(0.61, 0.18, 0.18, 0.18)
                    }),
                    danger_fg: if is_dark {
                        hsla(0.985, 0.92, 0.68, 1.0)
                    } else {
                        hero.danger_soft_foreground
                    },
                    danger_hover_bg: if is_dark {
                        hsla(0.985, 0.86, 0.58, 0.24)
                    } else {
                        hero.danger.opacity(0.14)
                    },
                    danger_hover_rim: Some(if is_dark {
                        hsla(0.985, 0.92, 0.72, 0.36)
                    } else {
                        hero.danger.opacity(0.28)
                    }),
                    divider_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.14)
                    } else {
                        hsla(0.61, 0.12, 0.18, 0.10)
                    },
                }
            }
            crate::config::MenuTheme::Material3Expressive => {
                let m3 = &palettes.m3;
                Self {
                    fg: m3.fg,
                    disabled_fg: m3.disabled_fg,
                    secondary_fg: m3.secondary_fg,
                    icon_fg: m3.icon_fg,
                    check_fg: m3.check_fg,
                    hover_bg: m3.hover_bg,
                    hover_rim: Some(m3.hover_rim),
                    danger_fg: m3.danger_fg,
                    danger_hover_bg: m3.danger_hover_bg,
                    danger_hover_rim: Some(m3.danger_hover_rim),
                    divider_bg: m3.divider_bg,
                }
            }
            crate::config::MenuTheme::BentoGrid => {
                let bento = &palettes.bento;
                Self {
                    fg: bento.fg,
                    disabled_fg: bento.disabled_fg,
                    secondary_fg: bento.secondary_fg,
                    icon_fg: bento.icon_fg,
                    check_fg: bento.check_fg,
                    hover_bg: bento.hover_bg,
                    hover_rim: Some(bento.hover_rim),
                    danger_fg: bento.danger_fg,
                    danger_hover_bg: bento.danger_hover_bg,
                    danger_hover_rim: Some(bento.danger_hover_rim),
                    divider_bg: bento.card_border,
                }
            }
            crate::config::MenuTheme::Minimalist => {
                let calm = &palettes.calm;
                Self {
                    fg: calm.fg,
                    disabled_fg: calm.disabled_fg,
                    secondary_fg: calm.secondary_fg,
                    icon_fg: calm.icon_fg,
                    check_fg: calm.check_fg,
                    hover_bg: calm.hover_bg,
                    hover_rim: None,
                    danger_fg: calm.danger_fg,
                    danger_hover_bg: calm.danger_hover_bg,
                    danger_hover_rim: None,
                    divider_bg: calm.divider_bg,
                }
            }
            crate::config::MenuTheme::TerminalMono => {
                let term = &palettes.term;
                Self {
                    fg: term.fg,
                    disabled_fg: term.disabled_fg,
                    secondary_fg: term.secondary_fg,
                    icon_fg: term.icon_fg,
                    check_fg: term.check_fg,
                    hover_bg: term.hover_bg,
                    hover_rim: Some(term.hover_rim),
                    danger_fg: term.danger_fg,
                    danger_hover_bg: term.danger_hover_bg,
                    danger_hover_rim: Some(term.danger_hover_rim),
                    divider_bg: term.divider_bg,
                }
            }
            crate::config::MenuTheme::Windows11 => {
                let hover = theme_fg.opacity(if is_dark {
                    crate::ui_tweaks::POPUP_HOVER_OPACITY_DARK
                } else {
                    crate::ui_tweaks::POPUP_HOVER_OPACITY_LIGHT
                });
                Self {
                    fg: theme_fg,
                    disabled_fg: theme_fg.opacity(0.38),
                    secondary_fg: theme_fg.opacity(0.62),
                    icon_fg: theme_fg.opacity(0.90),
                    check_fg: theme_fg.opacity(0.90),
                    hover_bg: hover,
                    hover_rim: None,
                    danger_fg: theme_fg,
                    danger_hover_bg: hover,
                    danger_hover_rim: None,
                    divider_bg: theme_fg.opacity(if is_dark {
                        crate::ui_tweaks::POPUP_DIVIDER_OPACITY_DARK
                    } else {
                        crate::ui_tweaks::POPUP_DIVIDER_OPACITY_LIGHT
                    }),
                }
            }
        }
    }
}

fn render_menu_separator(
    metrics: MenuMetrics,
    divider_bg: Hsla,
    menu_theme: crate::config::MenuTheme,
) -> AnyElement {
    let my = px(((metrics.sep_height - 1.0) * 0.5).max(1.0));
    match menu_theme {
        crate::config::MenuTheme::Windows11 => {
            // Full-bleed edge-to-edge separator matching Windows 11 MenuFlyout.
            div()
                .w_full()
                .h(px(1.))
                .my(my)
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::Lynx => {
            // HeroUI Dropdown inset separator (`ms-[3%] w-[94%] rounded-sm bg-separator`).
            div()
                .mx(px(10.))
                .h(px(1.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::LiquidGlass => {
            // Glossy inset hairline centered inside the glass frame.
            div()
                .mx(px(14.))
                .h(px(1.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::SpatialUi => {
            // Wide-inset floating hairline matching visionOS spatial depth.
            div()
                .mx(px(18.))
                .h(px(1.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::Material3Expressive => {
            // Bold, friendly 2px pill divider matching Material 3 Expressive geometry.
            let my = px(((metrics.sep_height - 2.0) * 0.5).max(1.0));
            div()
                .mx(px(20.))
                .h(px(2.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::BentoGrid => {
            // Bento Grid splits sections into distinct cards; keep an empty spacer for fallback slots.
            div().h(px(metrics.sep_height)).into_any_element()
        }
        crate::config::MenuTheme::Minimalist | crate::config::MenuTheme::TerminalMono => {
            // Crisp full-width 1px hairline joining the outer border cleanly.
            div()
                .w_full()
                .h(px(1.))
                .my(my)
                .bg(divider_bg)
                .into_any_element()
        }
    }
}

fn render_hotkey_keycap(
    mnemonic: char,
    disabled: bool,
    fg: Hsla,
    is_dark: bool,
    menu_theme: crate::config::MenuTheme,
    hero: &crate::heroui::HeroTokens,
    palettes: &ResolvedThemePalettes,
) -> AnyElement {
    let label: String = mnemonic.to_uppercase().collect();
    let (bg, border, text_color, radius) = match menu_theme {
        crate::config::MenuTheme::Lynx => (
            fg.opacity(if disabled {
                0.04
            } else if is_dark {
                0.10
            } else {
                0.06
            }),
            fg.opacity(if disabled {
                0.08
            } else if is_dark {
                0.18
            } else {
                0.14
            }),
            fg.opacity(if disabled {
                hero.disabled_opacity * 0.72
            } else {
                0.70
            }),
            hero.radius.md,
        ),
        crate::config::MenuTheme::LiquidGlass | crate::config::MenuTheme::SpatialUi => (
            if is_dark {
                hsla(0.0, 0.0, 1.0, if disabled { 0.05 } else { 0.12 })
            } else {
                fg.opacity(if disabled { 0.03 } else { 0.065 })
            },
            if is_dark {
                hsla(0.0, 0.0, 1.0, if disabled { 0.10 } else { 0.24 })
            } else {
                fg.opacity(if disabled { 0.08 } else { 0.16 })
            },
            fg.opacity(if disabled { 0.34 } else { 0.76 }),
            px(9999.),
        ),
        crate::config::MenuTheme::Material3Expressive => {
            let m3 = &palettes.m3;
            (
                if is_dark { m3.surface_high } else { m3.surface }.opacity(if disabled {
                    0.45
                } else {
                    1.0
                }),
                m3.outline.opacity(if disabled { 0.30 } else { 0.85 }),
                m3.fg.opacity(if disabled { 0.35 } else { 0.84 }),
                px(9999.),
            )
        }
        crate::config::MenuTheme::BentoGrid => {
            let bento = &palettes.bento;
            (
                bento.chip_bg.opacity(if disabled { 0.45 } else { 1.0 }),
                bento.card_border.opacity(if disabled { 0.35 } else { 0.90 }),
                bento.fg.opacity(if disabled { 0.35 } else { 0.78 }),
                px(6.),
            )
        }
        crate::config::MenuTheme::Minimalist => (
            hsla(
                0.0,
                0.0,
                if is_dark { 1.0 } else { 0.0 },
                if disabled { 0.02 } else { 0.045 },
            ),
            hsla(
                0.0,
                0.0,
                if is_dark { 1.0 } else { 0.0 },
                if disabled { 0.06 } else { 0.14 },
            ),
            fg.opacity(if disabled { 0.30 } else { 0.64 }),
            px(3.),
        ),
        crate::config::MenuTheme::TerminalMono => {
            let term = &palettes.term;
            (
                term.hover_bg.opacity(if disabled { 0.25 } else { 0.90 }),
                term.border.opacity(if disabled { 0.30 } else { 0.90 }),
                term.fg.opacity(if disabled { 0.32 } else { 0.88 }),
                px(0.),
            )
        }
        crate::config::MenuTheme::Windows11 => (
            fg.opacity(if disabled {
                0.04
            } else if is_dark {
                0.09
            } else {
                0.06
            }),
            fg.opacity(if disabled {
                0.07
            } else if is_dark {
                0.15
            } else {
                0.12
            }),
            fg.opacity(if disabled { 0.32 } else { 0.68 }),
            px(crate::ui_tweaks::POPUP_ITEM_RADIUS_PX),
        ),
    };
    h_flex()
        .flex_shrink_0()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .items_center()
        .justify_center()
        .rounded(radius)
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(10.5))
        .font_medium()
        .text_color(text_color)
        .child(label)
        .into_any_element()
}

fn render_menu_label(
    label: &str,
    mnemonic: Option<char>,
    accent_color: Option<Hsla>,
    rtl: bool,
) -> AnyElement {
    if let Some(m) = mnemonic {
        let target = lowercase_char(m);
        if let Some((byte_idx, ch)) = label
            .char_indices()
            .find(|(_, c)| lowercase_char(*c) == target)
        {
            let range = byte_idx..(byte_idx + ch.len_utf8());
            let style = if let Some(color) = accent_color {
                HighlightStyle {
                    color: Some(color),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                }
            } else {
                HighlightStyle {
                    underline: Some(UnderlineStyle {
                        thickness: px(1.0),
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            };
            return div()
                .truncate()
                .min_w_0()
                .when(rtl, |this| this.text_right())
                .child(StyledText::new(SharedString::from(label.to_owned())).with_highlights([(range, style)]))
                .into_any_element();
        }
    }
    div()
        .truncate()
        .min_w_0()
        .when(rtl, |this| this.text_right())
        .child(SharedString::from(label.to_owned()))
        .into_any_element()
}

pub struct MenuPanelView {
    level: usize,
    hwnd_raw: isize,
    coordinator: Entity<PopupCoordinator>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    win_gen: Arc<AtomicU64>,
    rendered_version: Arc<AtomicU64>,
    pending_uncloak: Arc<AtomicU64>,
    pending_activate: Arc<AtomicBool>,
    was_visible: bool,
    last_version: u64,
    _subscriptions: Vec<Subscription>,
}

impl MenuPanelView {
    fn new(
        level: usize,
        hwnd_raw: isize,
        coordinator: Entity<PopupCoordinator>,
        weak_coord: WeakEntity<PopupCoordinator>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let scroll = ScrollHandle::new();

        let observe_sub = cx.observe(&coordinator, |this, coord, cx| {
            let coord_ref = coord.read(cx);
            let visible = coord_ref.is_level_visible(this.level);
            let version = coord_ref.panel_version(this.level);
            if version != this.last_version {
                this.last_version = version;
                this.scroll.set_offset(point(px(0.), px(0.)));
            }
            if visible || this.was_visible {
                this.was_visible = visible;
                cx.notify();
            }
        });

        let active_sub = cx.observe_window_activation(window, move |_this, window, cx| {
            let is_active = window.is_window_active();
            let _ = weak_coord.update(cx, |coord, cx| {
                if is_active {
                    coord.mark_active();
                } else {
                    coord.on_panel_deactivated(cx);
                }
            });
        });

        Self {
            level,
            hwnd_raw,
            coordinator,
            focus,
            scroll,
            win_gen: Arc::new(AtomicU64::new(0)),
            rendered_version: Arc::new(AtomicU64::new(0)),
            pending_uncloak: Arc::new(AtomicU64::new(0)),
            pending_activate: Arc::new(AtomicBool::new(false)),
            was_visible: false,
            last_version: 0,
            _subscriptions: vec![observe_sub, active_sub],
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = event.keystroke.clone();
        self.coordinator.update(cx, |coord, cx| {
            coord.handle_key_down(&keystroke, cx);
        });
    }

    fn render_loading(
        &self,
        metrics: MenuMetrics,
        menu_theme: crate::config::MenuTheme,
        palette: &MenuPalette,
        palettes: &ResolvedThemePalettes,
        hero: &crate::heroui::HeroTokens,
        is_dark: bool,
    ) -> impl IntoElement {
        let divider = palette.divider_bg;
        let (skel, skel_radius, row_px) = match menu_theme {
            crate::config::MenuTheme::Lynx => (palette.hover_bg, hero.radius.md, px(10.)),
            crate::config::MenuTheme::LiquidGlass => (palette.hover_bg, px(9999.), px(12.)),
            crate::config::MenuTheme::SpatialUi => (palette.hover_bg, px(9999.), px(14.)),
            crate::config::MenuTheme::Material3Expressive => {
                (palettes.m3.hover_bg.opacity(0.65), px(9999.), px(16.))
            }
            crate::config::MenuTheme::BentoGrid => (
                palettes.bento.hover_bg.opacity(0.85),
                px(8.),
                px(14.),
            ),
            crate::config::MenuTheme::Minimalist => (
                hsla(
                    0.0,
                    0.0,
                    if is_dark { 1.0 } else { 0.0 },
                    if is_dark { 0.09 } else { 0.07 },
                ),
                px(3.),
                px(10.),
            ),
            crate::config::MenuTheme::TerminalMono => (palettes.term.hover_bg, px(0.), px(10.)),
            crate::config::MenuTheme::Windows11 => (
                palette.fg.opacity(if is_dark { 0.12 } else { 0.10 }),
                px(metrics.item_radius),
                px(8.),
            ),
        };
        let widths: &[Option<f32>] = &[
            Some(96.0),
            Some(142.0),
            None,
            Some(72.0),
            Some(118.0),
            Some(154.0),
            None,
            Some(104.0),
        ];

        let mut list = v_flex()
            .w_full()
            .py(px(metrics.menu_pad_y))
            .gap(px(metrics.row_gap));
        for (i, width) in widths.iter().enumerate() {
            match width {
                None => {
                    list = list.child(render_menu_separator(metrics, divider, menu_theme));
                }
                Some(w) => {
                    list = list.child(
                        h_flex()
                            .id(("skel-row", i))
                            .mx(px(metrics.row_margin_x))
                            .h(px(metrics.row_height))
                            .px(row_px)
                            .gap(px(12.))
                            .items_center()
                            .child(
                                div()
                                    .w(px(16.))
                                    .h(px(16.))
                                    .rounded(skel_radius)
                                    .bg(skel)
                                    .flex_shrink_0(),
                            )
                            .child(
                                div()
                                    .w(px(*w))
                                    .h(px(10.))
                                    .rounded(skel_radius)
                                    .bg(skel),
                            ),
                    );
                }
            }
        }
        list
    }
}

fn wrap_staggered(
    el: AnyElement,
    row_idx: usize,
    total_rows: usize,
    anim_id: u64,
    anim_dir: (f32, f32),
    duration: Duration,
) -> AnyElement {
    let order_idx = if anim_dir.1 > 0.0 {
        total_rows.saturating_sub(1).saturating_sub(row_idx)
    } else {
        row_idx
    };
    let delay = (order_idx.min(10) as f32) * 0.055;
    div()
        .w_full()
        .child(el)
        .with_animation(
            ("menu-row-stagger", anim_id ^ ((row_idx as u64) << 48)),
            Animation::new(duration),
            move |wrapper, delta| {
                let local = ((delta - delay) / (1.0 - delay)).clamp(0.0, 1.0);
                let eased = 1.0 - (1.0 - local).powi(3);
                let rem = 1.0 - eased;
                wrapper
                    .opacity(eased)
                    .ml(px(anim_dir.0 * 6.0 * rem))
                    .mt(px(anim_dir.1 * 8.0 * rem))
            },
        )
        .into_any_element()
}

impl Render for MenuPanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let is_dark = theme.is_dark();
        let level = self.level;

        // Windows 11 WinUI 3 Acrylic tint & subtle surface tokens from `cx.theme()` semantic colors.
        let (
            adapt_accent,
            menu_theme,
            menu_opacity,
            compact,
            rtl,
            font_family,
            hotkey_hint_style,
            menu_animation,
            animation_speed,
            appear_seq,
            anim_dir,
            accent_palette,
            target_version,
        ) = {
            let coord = self.coordinator.read(cx);
            let anim_dir = match &coord.mode {
                SessionMode::Loading { flip, .. } if level == 0 => {
                    (0.0_f32, if flip.flip_y { 1.0_f32 } else { -1.0_f32 })
                }
                SessionMode::Ready { flip, levels, .. } => {
                    if level == 0 {
                        (0.0_f32, if flip.flip_y { 1.0_f32 } else { -1.0_f32 })
                    } else if let (Some(child), Some(parent)) =
                        (levels.get(level), levels.get(level - 1))
                    {
                        (
                            if child.rect.0 >= parent.rect.0 {
                                -1.0_f32
                            } else {
                                1.0_f32
                            },
                            0.0_f32,
                        )
                    } else {
                        (-1.0_f32, 0.0_f32)
                    }
                }
                _ => (0.0_f32, -1.0_f32),
            };
            (
                coord.adapt_accent,
                coord.menu_theme,
                coord.menu_opacity,
                coord.compact,
                coord.rtl,
                coord.font_family.clone(),
                coord.hotkey_hint_style,
                coord.menu_animation,
                coord.animation_speed,
                coord.open_seqs.get(level).copied().unwrap_or(0),
                anim_dir,
                coord.accent_palette,
                coord.panel_version(level),
            )
        };
        let speed_mult = animation_speed.multiplier();
        let anim_duration =
            |base_ms: u64| Duration::from_millis(((base_ms as f32) * speed_mult).round() as u64);
        let show_underline = hotkey_hint_style == crate::config::HotkeyHintStyle::Underline;
        let show_accent = hotkey_hint_style == crate::config::HotkeyHintStyle::Accent;
        let show_keycap = hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let accent_hint_color = show_accent.then(|| {
            if let Some(palette) = accent_palette {
                let (r, g, b) = if is_dark {
                    palette.hint_light
                } else {
                    palette.hint_dark
                };
                Rgba {
                    r: f32::from(r) / 255.0,
                    g: f32::from(g) / 255.0,
                    b: f32::from(b) / 255.0,
                    a: 1.0,
                }
                .into()
            } else {
                theme.primary
            }
        });
        let glass_style = crate::liquid_glass::GlassStyle::from_menu_theme(menu_theme);
        let is_m3_expressive = menu_theme == crate::config::MenuTheme::Material3Expressive;
        let is_bento = menu_theme == crate::config::MenuTheme::BentoGrid;
        let is_minimalist = menu_theme == crate::config::MenuTheme::Minimalist;
        let is_terminal = menu_theme == crate::config::MenuTheme::TerminalMono;
        let is_transparent_canvas = menu_theme.uses_transparent_canvas();
        let is_modern = menu_theme != crate::config::MenuTheme::Windows11;
        let use_medium_font = is_modern && !is_m3_expressive && !is_minimalist && !is_terminal;
        let m3 = M3ExpressivePalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let bento = BentoGridPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let calm = MinimalistPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let term =
            TerminalMonoPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let palettes = ResolvedThemePalettes {
            m3,
            bento,
            calm,
            term,
        };
        let hero = crate::heroui::HeroTokens::for_theme(theme);
        let active_font = if is_terminal {
            theme.mono_font_family.clone()
        } else {
            font_family
        };
        let metrics = MenuMetrics::for_style(compact, menu_theme);
        let row_morph = is_m3_expressive.then_some((9.0_f32, metrics.item_radius));
        let tile_morph = is_m3_expressive.then_some((9.0_f32, metrics.tile_radius));
        let surface_bg = compute_surface_bg(
            is_dark,
            menu_theme,
            adapt_accent,
            accent_palette,
            menu_opacity,
            theme,
        );
        let palette =
            MenuPalette::resolve(menu_theme, is_dark, theme.foreground, &hero, &palettes);
        let MenuPalette {
            fg,
            disabled_fg,
            secondary_fg,
            icon_fg,
            check_fg,
            hover_bg,
            hover_rim,
            danger_fg,
            danger_hover_bg,
            danger_hover_rim,
            divider_bg,
        } = palette;

        enum PanelSnapshot {
            Hidden,
            Loading {
                glass_image: Option<Arc<RenderImage>>,
            },
            Ready {
                top_actions: Vec<TopAction>,
                top_images: Vec<Option<Arc<RenderImage>>>,
                top_bar_at_bottom: bool,
                items: Vec<MenuEntry>,
                images: Vec<Option<Arc<RenderImage>>>,
                glass_image: Option<Arc<RenderImage>>,
                highlighted: Option<usize>,
                open_child_row: Option<usize>,
                needs_scroll: bool,
            },
        }

        let snapshot = {
            let coord = self.coordinator.read(cx);
            match &coord.mode {
                SessionMode::Hidden => PanelSnapshot::Hidden,
                SessionMode::Loading { .. } if level == 0 => PanelSnapshot::Loading {
                    glass_image: coord.loading_glass.clone(),
                },
                SessionMode::Loading { .. } => PanelSnapshot::Hidden,
                SessionMode::Ready { flip, levels, .. } => match levels.get(level) {
                    Some(panel) => PanelSnapshot::Ready {
                        needs_scroll: content_height(&panel.top_actions, &panel.items, metrics)
                            > max_menu_height(panel.work, panel.scale),
                        top_actions: panel.top_actions.clone(),
                        top_images: panel.top_images.clone(),
                        top_bar_at_bottom: level == 0 && flip.flip_y,
                        items: panel.items.clone(),
                        images: panel.images.clone(),
                        glass_image: panel.glass_image.clone(),
                        highlighted: panel.highlighted,
                        open_child_row: levels.get(level + 1).and_then(|child| child.parent_row),
                    },
                    None => PanelSnapshot::Hidden,
                },
            }
        };

        let is_hidden = matches!(snapshot, PanelSnapshot::Hidden);
        let needs_scroll = matches!(snapshot, PanelSnapshot::Ready { needs_scroll: true, .. });
        let glass_image = match &snapshot {
            PanelSnapshot::Loading { glass_image } | PanelSnapshot::Ready { glass_image, .. } => {
                glass_image.clone()
            }
            PanelSnapshot::Hidden => None,
        };

        let body = match snapshot {
            PanelSnapshot::Hidden => div().size_full().into_any_element(),
            PanelSnapshot::Loading { .. } => self
                .render_loading(metrics, menu_theme, &palette, &palettes, &hero, is_dark)
                .into_any_element(),
            PanelSnapshot::Ready {
                top_actions,
                top_images,
                top_bar_at_bottom,
                items,
                images,
                highlighted,
                open_child_row,
                ..
            } => {
                let anim_id = (level as u64) << 32 | appear_seq;
                let stagger = menu_animation == crate::config::MenuAnimation::Staggered
                    && appear_seq != 0;
                let stagger_duration = anim_duration(220);
                let total_stagger_rows = usize::from(!top_actions.is_empty())
                    + items
                        .iter()
                        .filter(|e| !matches!(e, MenuEntry::Separator))
                        .count();
                let mut stagger_ix = 0usize;

                let bento_tray_pad_y = if compact { 4.0 } else { 6.0 };
                let bento_card_gap = if compact { 4.0 } else { 6.0 };
                let bento_card_pad_y = if compact { 2.0 } else { 3.0 };
                let mut list = if is_bento {
                    v_flex()
                        .w_full()
                        .py(px(bento_tray_pad_y))
                        .gap(px(bento_card_gap))
                } else {
                    v_flex()
                        .w_full()
                        .py(px(metrics.menu_pad_y))
                        .gap(px(metrics.row_gap))
                };

                // Windows 11 24H2+ quick command bar (icon above label + vertical dividers).
                // Placed at the top when opening below the cursor, or at the bottom when opening above.
                let quick_bar = if !top_actions.is_empty() {
                    let count = top_actions.len();
                    let mut bar = if is_bento {
                        h_flex()
                            .mx(px(metrics.row_margin_x))
                            .h(px(if compact { 51.0 } else { 60.0 }))
                            .gap(px(5.))
                            .items_center()
                            .when(rtl, |this| this.flex_row_reverse())
                    } else if is_m3_expressive {
                        h_flex()
                            .mx(px(metrics.row_margin_x))
                            .my(px(3.))
                            .h(px(metrics.top_bar_height - 6.0))
                            .px(px(5.))
                            .py(px(4.))
                            .gap(px(4.))
                            .rounded(px(20.))
                            .bg(m3.surface_high)
                            .items_center()
                            .when(rtl, |this| this.flex_row_reverse())
                    } else {
                        h_flex()
                            .w_full()
                            .h(px(metrics.top_bar_height))
                            .px(px(metrics.row_margin_x))
                            .py(px(3.))
                            .when(is_modern, |this| this.gap(px(4.)))
                            .items_center()
                            .when(rtl, |this| this.flex_row_reverse())
                    };

                    for (idx, action) in top_actions.into_iter().enumerate() {
                        let cached_img = top_images.get(idx).and_then(|i| i.as_ref());
                        let is_danger = is_modern && is_danger_menu_label(&action.label);
                        let btn_icon_color = if action.disabled {
                            disabled_fg
                        } else if is_danger {
                            danger_fg
                        } else {
                            icon_fg
                        };
                        let btn_text_color = if action.disabled {
                            disabled_fg
                        } else if is_danger {
                            danger_fg
                        } else {
                            fg
                        };
                        let btn_hover_bg = if is_danger { danger_hover_bg } else { hover_bg };
                        let btn_hover_rim = if is_danger { danger_hover_rim } else { hover_rim };
                        let action_id = action.id;
                        let icon_el = render_icon_slot(
                            action.icon.as_ref(),
                            cached_img,
                            &action.label,
                            false,
                            false,
                            false,
                            action.disabled,
                            btn_icon_color,
                        );

                        let top_id = ("top-action", (idx as u64) << 32 | u64::from(action_id));
                        let btn = v_flex()
                            .id(top_id)
                            .flex_1()
                            .h_full()
                            .items_center()
                            .justify_center()
                            .gap(px(4.))
                            .rounded(px(metrics.tile_radius))
                            .bg(transparent_black())
                            .child(icon_el)
                            .child(
                                div()
                                    .text_size(if is_m3_expressive { px(11.5) } else { px(11.) })
                                    .line_height(px(13.))
                                    .when(is_m3_expressive, |this| this.font_semibold())
                                    .when(use_medium_font, |this| this.font_medium())
                                    .text_color(btn_text_color)
                                    .child(SharedString::from(action.label)),
                            );

                        let btn = if !action.disabled {
                            let btn = btn
                                .on_mouse_move(cx.listener(|this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.on_hover_top_bar(cx);
                                    });
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.activate_item(action_id, cx);
                                    });
                                }));
                            crate::ui_tweaks::animated_hover_surface(
                                btn,
                                ("top-action-hover", (idx as u64) << 32 | u64::from(action_id)),
                                btn_hover_bg,
                                btn_hover_rim,
                                tile_morph,
                                false,
                                window,
                                cx,
                            )
                        } else {
                            btn.into_any_element()
                        };

                        let btn = if is_bento {
                            h_flex()
                                .flex_1()
                                .h_full()
                                .rounded(px(metrics.tile_radius))
                                .bg(bento.card)
                                .border_1()
                                .border_color(bento.card_border)
                                .overflow_hidden()
                                .when(!bento.is_dark, |this| this.shadow(bento.card_shadow()))
                                .child(btn)
                                .into_any_element()
                        } else {
                            btn
                        };

                        bar = bar.child(btn);
                        if (!is_modern || is_terminal) && idx + 1 < count {
                            bar = bar.child(
                                div()
                                    .w(px(1.))
                                    .h(px(30.))
                                    .mx(px(1.))
                                    .flex_shrink_0()
                                    .bg(divider_bg),
                            );
                        }
                    }

                    Some(bar.into_any_element())
                } else {
                    None
                };

                let has_items = !items.is_empty();
                let mut quick_bar = if !top_bar_at_bottom {
                    if let Some(bar) = quick_bar {
                        list = list.child(if stagger {
                            let el = wrap_staggered(
                                bar,
                                stagger_ix,
                                total_stagger_rows,
                                anim_id,
                                anim_dir,
                                stagger_duration,
                            );
                            stagger_ix += 1;
                            el
                        } else {
                            bar
                        });
                        if has_items && !is_bento {
                            list = list.child(render_menu_separator(metrics, divider_bg, menu_theme));
                        }
                    }
                    None
                } else {
                    quick_bar
                };

                let leading_layout = panel_leading_layout(&items);
                let separate_check_gutter = leading_layout == LeadingLayout::CheckAndIcon;
                let row_px = if leading_layout == LeadingLayout::None {
                    if is_bento || is_minimalist || is_terminal {
                        px(10.)
                    } else if is_transparent_canvas {
                        px(14.)
                    } else {
                        px(12.)
                    }
                } else if is_bento {
                    px(8.)
                } else if is_minimalist || is_terminal {
                    px(9.)
                } else if is_transparent_canvas {
                    px(12.)
                } else if is_modern {
                    px(10.)
                } else {
                    px(8.)
                };
                let row_mx = if is_bento {
                    px(0.)
                } else {
                    px(metrics.row_margin_x)
                };
                let mut bento_group: Vec<AnyElement> = Vec::new();
                let flush_bento_card =
                    |list: gpui_kit::Div, group: &mut Vec<AnyElement>| -> gpui_kit::Div {
                        if group.is_empty() {
                            return list;
                        }
                        let card = v_flex()
                            .mx(px(metrics.row_margin_x))
                            .px(px(4.))
                            .py(px(bento_card_pad_y))
                            .gap(px(metrics.row_gap))
                            .rounded(px(crate::ui_tweaks::BENTO_CARD_RADIUS_PX))
                            .bg(bento.card)
                            .border_1()
                            .border_color(bento.card_border)
                            .when(!bento.is_dark, |this| this.shadow(bento.card_shadow()))
                            .children(group.drain(..));
                        list.child(card)
                    };

                for (idx, entry) in items.into_iter().enumerate() {
                    let cached_image = images.get(idx).and_then(|img| img.as_ref());
                    match entry {
                        MenuEntry::Separator => {
                            if is_bento {
                                list = flush_bento_card(list, &mut bento_group);
                            } else {
                                list = list
                                    .child(render_menu_separator(metrics, divider_bg, menu_theme));
                            }
                        }
                        MenuEntry::Item {
                            id,
                            label,
                            shortcut,
                            disabled,
                            checked,
                            radio,
                            icon,
                            mnemonic,
                        } => {
                            let is_highlighted = highlighted == Some(idx);
                            let is_danger = is_modern && is_danger_menu_label(&label);
                            let icon_color = if disabled {
                                disabled_fg
                            } else if is_danger {
                                danger_fg
                            } else if !separate_check_gutter && checked {
                                check_fg
                            } else {
                                icon_fg
                            };
                            let row_check_color = if disabled { disabled_fg } else { check_fg };
                            let row_text_color = if disabled {
                                disabled_fg
                            } else if is_danger {
                                danger_fg
                            } else {
                                fg
                            };
                            let row_hover_bg = if is_danger { danger_hover_bg } else { hover_bg };
                            let row_hover_rim = if is_danger { danger_hover_rim } else { hover_rim };
                            let row = h_flex()
                                .id(("menu-item", (idx as u64) << 32 | u64::from(id)))
                                .mx(row_mx)
                                .h(px(metrics.row_height))
                                .px(row_px)
                                .gap(px(12.))
                                .items_center()
                                .justify_between()
                                .when(rtl, |this| this.flex_row_reverse())
                                .rounded(px(metrics.item_radius))
                                .text_size(px(metrics.font_size))
                                .when(is_m3_expressive, |this| this.font_semibold())
                                .when(use_medium_font, |this| this.font_medium())
                                .text_color(row_text_color);

                            let row = if !disabled {
                                row.on_mouse_move(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.on_hover_row(level, idx, cx);
                                    });
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.activate_item(id, cx);
                                    });
                                }))
                            } else {
                                row.bg(transparent_black())
                            };

                            let display_mnemonic = (show_underline || show_accent).then_some(mnemonic).flatten();
                            let row_accent = accent_hint_color.map(|c| if disabled { c.opacity(0.38) } else { c });
                            let mut left = h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .when(rtl, |this| this.flex_row_reverse());
                            match leading_layout {
                                LeadingLayout::None => {
                                    left = left.child(render_menu_label(&label, display_mnemonic, row_accent, rtl));
                                }
                                LeadingLayout::Single => {
                                    let icon_el = render_icon_slot(
                                        icon.as_ref(),
                                        cached_image,
                                        &label,
                                        checked,
                                        radio,
                                        false,
                                        disabled,
                                        icon_color,
                                    );
                                    left = left
                                        .gap(px(12.))
                                        .child(icon_el)
                                        .child(render_menu_label(&label, display_mnemonic, row_accent, rtl));
                                }
                                LeadingLayout::CheckAndIcon => {
                                    let icon_el = render_icon_slot(
                                        icon.as_ref(),
                                        cached_image,
                                        &label,
                                        checked,
                                        radio,
                                        true,
                                        disabled,
                                        icon_color,
                                    );
                                    left = left
                                        .child(
                                            h_flex()
                                                .gap(px(10.))
                                                .items_center()
                                                .flex_shrink_0()
                                                .when(rtl, |this| this.flex_row_reverse().ml(px(12.)))
                                                .when(!rtl, |this| this.mr(px(12.)))
                                                .child(render_check_indicator(
                                                    checked,
                                                    radio,
                                                    row_check_color,
                                                ))
                                                .child(icon_el),
                                        )
                                        .child(render_menu_label(&label, display_mnemonic, row_accent, rtl));
                                }
                            }

                            let row = row.child(left);
                            let keycap_mnemonic = show_keycap.then_some(mnemonic).flatten();
                            let row = if shortcut.is_some() || keycap_mnemonic.is_some() {
                                let mut right = h_flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(rtl, |this| this.flex_row_reverse());
                                if let Some(shortcut) = shortcut {
                                    let shortcut_text = if is_terminal {
                                        format!("[{shortcut}]")
                                    } else {
                                        shortcut
                                    };
                                    right = right.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(if is_bento || is_terminal {
                                                px(11.)
                                            } else if is_modern {
                                                px(11.5)
                                            } else {
                                                px(12.)
                                            })
                                            .when(use_medium_font || is_m3_expressive, |this| {
                                                this.font_medium()
                                            })
                                            .when(is_bento, |this| {
                                                this.px(px(6.))
                                                    .py(px(1.5))
                                                    .rounded(px(6.))
                                                    .bg(bento.chip_bg)
                                                    .border_1()
                                                    .border_color(bento.card_border)
                                            })
                                            .text_color(if disabled { disabled_fg } else { secondary_fg })
                                            .child(shortcut_text),
                                    );
                                }
                                if let Some(m) = keycap_mnemonic {
                                    right = right.child(render_hotkey_keycap(
                                        m, disabled, fg, is_dark, menu_theme, &hero, &palettes,
                                    ));
                                }
                                row.child(right)
                            } else {
                                row
                            };
                            let row = if !disabled {
                                crate::ui_tweaks::animated_hover_surface(
                                    row,
                                    ("menu-item-hover", (idx as u64) << 32 | u64::from(id)),
                                    row_hover_bg,
                                    row_hover_rim,
                                    row_morph,
                                    is_highlighted,
                                    window,
                                    cx,
                                )
                            } else {
                                row.into_any_element()
                            };
                            let item_el = if stagger {
                                let el = wrap_staggered(
                                    row,
                                    stagger_ix,
                                    total_stagger_rows,
                                    anim_id,
                                    anim_dir,
                                    stagger_duration,
                                );
                                stagger_ix += 1;
                                el
                            } else {
                                row
                            };
                            if is_bento {
                                bento_group.push(item_el);
                            } else {
                                list = list.child(item_el);
                            }
                        }
                        MenuEntry::Submenu {
                            label,
                            disabled,
                            children,
                            icon,
                            mnemonic,
                        } => {
                            let is_highlighted =
                                highlighted == Some(idx) || open_child_row == Some(idx);
                            let can_open = !disabled && !children.is_empty();
                            let icon_color = if !can_open { disabled_fg } else { icon_fg };

                            let row = h_flex()
                                .id(("menu-sub", idx))
                                .mx(row_mx)
                                .h(px(metrics.row_height))
                                .px(row_px)
                                .gap(px(12.))
                                .items_center()
                                .justify_between()
                                .when(rtl, |this| this.flex_row_reverse())
                                .rounded(px(metrics.item_radius))
                                .text_size(px(metrics.font_size))
                                .when(is_m3_expressive, |this| this.font_semibold())
                                .when(use_medium_font, |this| this.font_medium())
                                .text_color(if !can_open { disabled_fg } else { fg });

                            let row = if can_open {
                                row.on_mouse_move(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.on_hover_row(level, idx, cx);
                                    });
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.open_submenu_at(level, idx, false, cx);
                                    });
                                }))
                            } else {
                                row.bg(transparent_black())
                            };

                            let display_mnemonic = (show_underline || show_accent).then_some(mnemonic).flatten();
                            let row_accent = accent_hint_color.map(|c| if !can_open { c.opacity(0.38) } else { c });
                            let mut sub_left = h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .when(rtl, |this| this.flex_row_reverse());
                            match leading_layout {
                                LeadingLayout::None => {
                                    sub_left = sub_left.child(render_menu_label(&label, display_mnemonic, row_accent, rtl));
                                }
                                LeadingLayout::Single => {
                                    let icon_el = render_icon_slot(
                                        icon.as_ref(),
                                        cached_image,
                                        &label,
                                        false,
                                        false,
                                        false,
                                        !can_open,
                                        icon_color,
                                    );
                                    sub_left = sub_left
                                        .gap(px(12.))
                                        .child(icon_el)
                                        .child(render_menu_label(&label, display_mnemonic, row_accent, rtl));
                                }
                                LeadingLayout::CheckAndIcon => {
                                    let icon_el = render_icon_slot(
                                        icon.as_ref(),
                                        cached_image,
                                        &label,
                                        false,
                                        false,
                                        separate_check_gutter,
                                        !can_open,
                                        icon_color,
                                    );
                                    sub_left = sub_left
                                        .child(
                                            h_flex()
                                                .gap(px(10.))
                                                .items_center()
                                                .flex_shrink_0()
                                                .when(rtl, |this| this.flex_row_reverse().ml(px(12.)))
                                                .when(!rtl, |this| this.mr(px(12.)))
                                                .child(render_check_indicator(
                                                    false, false, icon_color,
                                                ))
                                                .child(icon_el),
                                        )
                                        .child(render_menu_label(&label, display_mnemonic, row_accent, rtl));
                                }
                            }

                            let keycap_mnemonic = show_keycap.then_some(mnemonic).flatten();
                            let mut sub_right = h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(6.))
                                .when(rtl, |this| this.flex_row_reverse());
                            if let Some(m) = keycap_mnemonic {
                                sub_right = sub_right.child(render_hotkey_keycap(
                                    m, !can_open, fg, is_dark, menu_theme, &hero, &palettes,
                                ));
                            }
                            sub_right = if is_terminal {
                                sub_right.child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(if !can_open {
                                            disabled_fg
                                        } else {
                                            term.check_fg
                                        })
                                        .child(if rtl { "«" } else { "»" }),
                                )
                            } else {
                                sub_right.child(
                                    Icon::new(if rtl {
                                        IconName::ChevronLeft
                                    } else {
                                        IconName::ChevronRight
                                    })
                                    .size(if is_modern { px(13.) } else { px(12.) })
                                    .text_color(if !can_open { disabled_fg } else { secondary_fg }),
                                )
                            };
                            let row = row.child(sub_left).child(sub_right);
                            let row = if can_open {
                                crate::ui_tweaks::animated_hover_surface(
                                    row,
                                    ("menu-sub-hover", idx),
                                    hover_bg,
                                    hover_rim,
                                    row_morph,
                                    is_highlighted,
                                    window,
                                    cx,
                                )
                            } else {
                                row.into_any_element()
                            };
                            let sub_el = if stagger {
                                let el = wrap_staggered(
                                    row,
                                    stagger_ix,
                                    total_stagger_rows,
                                    anim_id,
                                    anim_dir,
                                    stagger_duration,
                                );
                                stagger_ix += 1;
                                el
                            } else {
                                row
                            };
                            if is_bento {
                                bento_group.push(sub_el);
                            } else {
                                list = list.child(sub_el);
                            }
                        }
                    }
                }
                if is_bento {
                    list = flush_bento_card(list, &mut bento_group);
                }
                if let Some(bar) = quick_bar.take() {
                    if has_items && !is_bento {
                        list = list.child(render_menu_separator(metrics, divider_bg, menu_theme));
                    }
                    list = list.child(if stagger {
                        wrap_staggered(
                            bar,
                            stagger_ix,
                            total_stagger_rows,
                            anim_id,
                            anim_dir,
                            stagger_duration,
                        )
                    } else {
                        bar
                    });
                }
                list.into_any_element()
            }
        };

        // Paint Acrylic tint over DWMSBT_TRANSIENTWINDOW, or leave transparent for custom-canvas themes.
        let root = div()
            .id(("lynxmenu-popup-root", level))
            .relative()
            .size_full()
            .font_family(active_font)
            .bg(surface_bg);

        if target_version != 0 {
            self.rendered_version.store(target_version, Ordering::Release);
            let pending_gen = self.pending_uncloak.swap(0, Ordering::AcqRel);
            if pending_gen != 0 && self.hwnd_raw != 0 {
                let hwnd_raw = self.hwnd_raw;
                let win_gen = Arc::clone(&self.win_gen);
                let activate = self.pending_activate.load(Ordering::Acquire);
                let restore_acrylic = !is_transparent_canvas;
                cx.foreground_executor()
                    .spawn(async move {
                        if win_gen.load(Ordering::Acquire) == pending_gen {
                            let hwnd = HWND(hwnd_raw as *mut _);
                            if activate {
                                activate_hwnd(hwnd);
                            }
                            if restore_acrylic {
                                keep_backdrop_active(hwnd);
                            }
                            set_cloaked(hwnd, false);
                        }
                    })
                    .detach();
            }
        }

        let body = if !is_hidden && appear_seq != 0 {
            let anim_id = (level as u64) << 32 | appear_seq;
            match menu_animation {
                crate::config::MenuAnimation::None
                | crate::config::MenuAnimation::Staggered => body,
                crate::config::MenuAnimation::Windows => div()
                    .w_full()
                    .child(body)
                    .with_animation(
                        ("menu-appear-win", anim_id),
                        Animation::new(anim_duration(150)).with_easing(ease_out_quint()),
                        move |el, delta| {
                            let rem = 1.0 - delta;
                            el.opacity(delta)
                                .ml(px(anim_dir.0 * 8.0 * rem))
                                .mt(px(anim_dir.1 * 8.0 * rem))
                        },
                    )
                    .into_any_element(),
                crate::config::MenuAnimation::Fade => div()
                    .w_full()
                    .child(body)
                    .with_animation(
                        ("menu-appear-fade", anim_id),
                        Animation::new(anim_duration(140)).with_easing(ease_out_quint()),
                        |el, delta| el.opacity(delta),
                    )
                    .into_any_element(),
                crate::config::MenuAnimation::Slide => div()
                    .w_full()
                    .child(body)
                    .with_animation(
                        ("menu-appear-slide", anim_id),
                        Animation::new(anim_duration(150)).with_easing(ease_out_quint()),
                        move |el, delta| {
                            let rem = 1.0 - delta;
                            el.opacity(delta)
                                .ml(px(anim_dir.0 * 12.0 * rem))
                                .mt(px(anim_dir.1 * 12.0 * rem))
                        },
                    )
                    .into_any_element(),
            }
        } else {
            body
        };

        if let Some((pad_x, pad_top, pad_bottom)) = menu_theme.shadow_padding() {
            let corner_radius = glass_style
                .map(crate::liquid_glass::GlassStyle::corner_radius)
                .unwrap_or(if is_bento {
                    crate::ui_tweaks::BENTO_TRAY_RADIUS_PX
                } else if is_minimalist {
                    crate::ui_tweaks::MINIMALIST_PANEL_RADIUS_PX
                } else if is_terminal {
                    0.0
                } else {
                    crate::ui_tweaks::M3_EXPRESSIVE_PANEL_RADIUS_PX
                });
            let inner = div()
                .id(("lynxmenu-floating-inner", level))
                .size_full()
                .rounded(px(corner_radius))
                .when(is_m3_expressive, |this| {
                    this.bg(m3.surface)
                        .border_1()
                        .border_color(m3.outline)
                        .shadow(m3.shadow())
                })
                .when(is_bento, |this| {
                    this.bg(bento.tray)
                        .border_1()
                        .border_color(bento.tray_border)
                        .shadow(bento.tray_shadow())
                })
                .when(is_minimalist, |this| {
                    this.bg(calm.surface)
                        .border_1()
                        .border_color(calm.border)
                        .shadow(calm.shadow())
                })
                .when(is_terminal, |this| {
                    this.bg(term.surface)
                        .border_1()
                        .border_color(term.border)
                        .shadow(term.shadow())
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                });
            let inner = if needs_scroll {
                inner.overflow_y_scroll().track_scroll(&self.scroll)
            } else {
                inner.overflow_hidden()
            };

            return root
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::on_key_down))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.coordinator.update(cx, |coord, cx| {
                            coord.finish(0, cx);
                        });
                    }),
                )
                .when_some(glass_image, |this, glass| {
                    this.child(
                        img(glass)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Fill),
                    )
                })
                .child(
                    div()
                        .size_full()
                        .pl(px(pad_x))
                        .pr(px(pad_x))
                        .pt(px(pad_top))
                        .pb(px(pad_bottom))
                        .child(inner.child(body)),
                )
                .into_any_element();
        }

        let root = if needs_scroll {
            root.overflow_y_scroll().track_scroll(&self.scroll)
        } else {
            root.overflow_hidden()
        };

        root.track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(body)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn row_logical_y_accounts_for_bottom_quick_bar() {
        let metrics = MenuMetrics::for_style(false, crate::config::MenuTheme::Windows11);
        let top_actions = vec![TopAction {
            id: 1,
            label: "Cut".into(),
            icon: None,
            mnemonic: None,
            disabled: false,
        }];
        let items = vec![MenuEntry::Item {
            id: 2,
            label: "Open".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }];

        let y_top = row_logical_y(&top_actions, &items, 0, metrics, false);
        let y_bottom = row_logical_y(&top_actions, &items, 0, metrics, true);
        assert_eq!(y_bottom, metrics.menu_pad_y);
        assert!(y_top > y_bottom);
    }

    #[test]
    fn place_rect_locks_flip_direction_on_hydration() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let (x1, y1, flip) = place_rect(500, 950, 272, 260, work, 0, None);
        assert!(!flip.flip_x && flip.flip_y);
        assert_eq!((x1, y1), (500, 690));

        let (x2, y2, _) = place_rect(500, 950, 272, 120, work, 0, Some(flip));
        assert_eq!((x2, y2), (500, 830));
    }

    #[test]
    fn m3_expressive_palette_uses_iris_default_and_adapts_windows_accent() {
        let default_dark = M3ExpressivePalette::resolve(true, false, None, 65);
        let default_light = M3ExpressivePalette::resolve(false, false, None, 65);
        assert!((default_dark.hue - 0.725).abs() < 1e-4);
        assert!(default_dark.surface.l < 0.25 && default_dark.fg.l > 0.85);
        assert!(default_light.surface.l > 0.90 && default_light.fg.l < 0.25);

        let green_accent = crate::registry::WindowsAccentPalette {
            dark: (20, 140, 60),
            light: (60, 200, 100),
            hint_dark: (110, 230, 150),
            hint_light: (15, 110, 45),
        };
        let adapted = M3ExpressivePalette::resolve(true, true, Some(green_accent), 80);
        assert!((adapted.hue - 0.725).abs() > 0.15);
    }

    #[test]
    fn bento_grid_palette_distinguishes_tray_and_cards_with_exact_card_gap_math() {
        let dark = BentoGridPalette::resolve(true, false, None, 65);
        let light = BentoGridPalette::resolve(false, false, None, 65);
        assert!(dark.card.l > dark.tray.l);
        assert!(light.card.l > light.tray.l);

        // Card-to-card chrome (4px + 6px gap + 4px) must match sep_height + 2 * row_gap.
        let std = MenuMetrics::for_style(false, crate::config::MenuTheme::BentoGrid);
        assert_eq!(std.sep_height + 2.0 * std.row_gap, 14.0);
        let cmp = MenuMetrics::for_style(true, crate::config::MenuTheme::BentoGrid);
        assert_eq!(cmp.sep_height + 2.0 * cmp.row_gap, 10.0);
    }

    #[test]
    fn minimalist_palette_keeps_high_contrast_neutral_surface_in_dark_and_light() {
        let dark = MinimalistPalette::resolve(true, false, None, 65);
        let light = MinimalistPalette::resolve(false, false, None, 65);
        assert!(dark.surface.l < 0.10 && dark.fg.l > 0.90 && dark.icon_fg.l < dark.fg.l);
        assert!(light.surface.l > 0.95 && light.fg.l < 0.12 && light.icon_fg.l > light.fg.l);
    }

    #[test]
    fn terminal_mono_uses_sharp_zero_radius_and_high_contrast_tui_palette() {
        let dark = TerminalMonoPalette::resolve(true, false, None, 65);
        let light = TerminalMonoPalette::resolve(false, false, None, 65);
        assert!(dark.surface.l < 0.10 && dark.fg.l > 0.90);
        assert!(light.surface.l > 0.90 && light.fg.l < 0.20);
        let m = MenuMetrics::for_style(false, crate::config::MenuTheme::TerminalMono);
        assert_eq!(m.item_radius, 0.0);
        assert_eq!(m.tile_radius, 0.0);
    }

    #[test]
    fn lynx_and_glass_palettes_maintain_hover_and_danger_contrast_in_dark_and_light() {
        for is_dark in [true, false] {
            let hero = if is_dark {
                crate::heroui::HeroTokens::dark()
            } else {
                crate::heroui::HeroTokens::light()
            };
            let palettes = ResolvedThemePalettes {
                m3: M3ExpressivePalette::resolve(is_dark, false, None, 65),
                bento: BentoGridPalette::resolve(is_dark, false, None, 65),
                calm: MinimalistPalette::resolve(is_dark, false, None, 65),
                term: TerminalMonoPalette::resolve(is_dark, false, None, 65),
            };
            let theme_fg = hero.foreground;

            let lynx = MenuPalette::resolve(
                crate::config::MenuTheme::Lynx,
                is_dark,
                theme_fg,
                &hero,
                &palettes,
            );
            assert!(lynx.hover_bg.a > 0.05 && lynx.hover_bg.a < 0.20);
            assert!(lynx.divider_bg.a > 0.05 && lynx.divider_bg.a < 0.20);
            if is_dark {
                assert!(lynx.hover_bg.l > 0.90);
                assert!(lynx.danger_fg.l > 0.55);
            } else {
                assert!(lynx.hover_bg.l < 0.25);
                assert!(lynx.danger_fg.l < 0.50);
            }

            let spatial = MenuPalette::resolve(
                crate::config::MenuTheme::SpatialUi,
                is_dark,
                theme_fg,
                &hero,
                &palettes,
            );
            if !is_dark {
                assert!(spatial.hover_bg.l < 0.25 && spatial.hover_bg.a > 0.05);
            }

            let glass = MenuPalette::resolve(
                crate::config::MenuTheme::LiquidGlass,
                is_dark,
                theme_fg,
                &hero,
                &palettes,
            );
            if is_dark {
                assert!(glass.danger_fg.l > 0.55);
                assert!(glass.check_fg.l > 0.55);
            }
        }
    }

    #[test]
    fn place_rect_honors_win32_tpm_alignment_flags() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        // Bottom-right aligned tray menu above taskbar.
        let (x, y, _) = place_rect(
            1800,
            1032,
            220,
            240,
            work,
            TPM_ALIGN_RIGHT | TPM_ALIGN_BOTTOM,
            None,
        );
        assert_eq!((x, y), (1580, 792));

        // Centered + bottom-aligned Win+X menu above Start button.
        let (cx, cy, _) = place_rect(
            960,
            1032,
            220,
            300,
            work,
            TPM_ALIGN_CENTER | TPM_ALIGN_BOTTOM,
            None,
        );
        assert_eq!((cx, cy), (850, 732));
    }

    #[test]
    fn place_submenu_opens_right_or_flips_left_near_edge() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let (x, y) = place_submenu_rect((400, 200, 272, 300), 310, 256, 180, 2, 4, work, false);
        assert_eq!((x, y), (670, 306));

        let (x_left, y_clamped) =
            place_submenu_rect((1700, 800, 272, 260), 980, 256, 240, 2, 4, work, false);
        assert_eq!(x_left, 1446);
        assert_eq!(y_clamped, 840);

        let (x_rtl, _) =
            place_submenu_rect((400, 200, 272, 300), 310, 256, 180, 2, 4, work, true);
        assert_eq!(x_rtl, 146);

        let (x_rtl_flip, _) =
            place_submenu_rect((50, 200, 272, 300), 310, 256, 180, 2, 4, work, true);
        assert_eq!(x_rtl_flip, 320);
    }

    #[test]
    fn width_and_row_y_account_for_top_command_bar() {
        let actions: Vec<TopAction> = ["Cut", "Copy", "Rename", "Share", "Delete"]
            .iter()
            .enumerate()
            .map(|(i, lbl)| TopAction {
                id: i as u32 + 1,
                label: (*lbl).into(),
                disabled: false,
                icon: None,
                mnemonic: None,
            })
            .collect();
        let items = vec![MenuEntry::Item {
            id: 10,
            label: "Open".into(),
            shortcut: Some("Enter".into()),
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }];
        assert_eq!(
            estimate_width(&actions, &items, true, false, crate::config::MenuTheme::Windows11),
            328.0
        );
        assert_eq!(
            row_logical_y(&actions, &items, 0, MenuMetrics::STANDARD, false),
            MENU_PAD_Y + TOP_BAR_HEIGHT + SEP_HEIGHT + ROW_GAP
        );
        assert_eq!(
            row_logical_y(&actions, &items, 0, MenuMetrics::COMPACT, false),
            MenuMetrics::COMPACT.menu_pad_y
                + MenuMetrics::COMPACT.top_bar_height
                + SEP_HEIGHT
                + MenuMetrics::COMPACT.row_gap
        );
    }

    #[test]
    fn view_submenu_uses_separate_check_gutter_and_fits_shortcuts() {
        let view_items = vec![
            MenuEntry::Item {
                id: 1,
                label: "Medium icons".into(),
                shortcut: Some("Ctrl+Shift+3".into()),
                disabled: false,
                checked: true,
                radio: true,
                icon: Some(MenuIcon::Named("square".into())),
                mnemonic: None,
            },
            MenuEntry::Item {
                id: 2,
                label: "Show desktop icons".into(),
                shortcut: None,
                disabled: false,
                checked: true,
                radio: false,
                icon: Some(MenuIcon::Named("monitor-dot".into())),
                mnemonic: None,
            },
        ];
        assert_eq!(
            panel_leading_layout(&view_items),
            LeadingLayout::CheckAndIcon
        );
        let w = estimate_width(&[], &view_items, false, false, crate::config::MenuTheme::Windows11);
        assert!(w >= 260.0 && w <= MAX_MENU_WIDTH, "unexpected width {w}");

        let explorer_sort_items = vec![MenuEntry::Item {
            id: 3,
            label: "Name".into(),
            shortcut: None,
            disabled: false,
            checked: true,
            radio: true,
            icon: None,
            mnemonic: None,
        }];
        assert_eq!(
            panel_leading_layout(&explorer_sort_items),
            LeadingLayout::Single
        );

        let desktop_sort_items = vec![
            MenuEntry::Item {
                id: 4,
                label: "Name".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: true,
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Item {
                id: 5,
                label: "Size".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: true,
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Item {
                id: 6,
                label: "Date modified".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: true,
                icon: None,
                mnemonic: None,
            },
        ];
        assert_eq!(
            panel_leading_layout(&desktop_sort_items),
            LeadingLayout::None
        );
        assert_eq!(
            estimate_width(
                &[],
                &desktop_sort_items,
                false,
                false,
                crate::config::MenuTheme::Windows11
            ),
            120.0
        );

        let single_submenu = vec![MenuEntry::Item {
            id: 7,
            label: "ZIP file".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: Some(MenuIcon::Named("file-archive".into())),
            mnemonic: None,
        }];
        assert_eq!(
            estimate_height(&[], &single_submenu, 500.0, MenuMetrics::STANDARD),
            38.0
        );
        assert_eq!(
            estimate_height(&[], &single_submenu, 500.0, MenuMetrics::COMPACT),
            31.0
        );
        assert_eq!(
            estimate_height(&[], &single_submenu, 500.0, MenuMetrics::LYNX_STANDARD),
            46.0
        );
        assert_eq!(
            estimate_height(&[], &single_submenu, 500.0, MenuMetrics::LYNX_COMPACT),
            36.0
        );
        assert_eq!(
            estimate_height(
                &[],
                &single_submenu,
                500.0,
                MenuMetrics::LIQUID_GLASS_STANDARD
            ),
            50.0
        );
    }

    #[test]
    fn lynx_menu_theme_helpers_classify_danger_and_colorref() {
        assert!(is_danger_menu_label("Delete"));
        assert!(is_danger_menu_label("Empty Recycle Bin..."));
        assert!(is_danger_menu_label("Permanently delete"));
        assert!(!is_danger_menu_label("Open"));
        assert!(!is_danger_menu_label("Rename"));

        let red = Rgba {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        assert_eq!(hsla_to_colorref(red.into()), 0x0000_00FF);
        let blue = Rgba {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        };
        assert_eq!(hsla_to_colorref(blue.into()), 0x00FF_0000);
    }

    #[test]
    fn hotkey_activates_unique_mnemonic_and_cycles_duplicates() {
        let items = vec![
            MenuEntry::Item {
                id: 1,
                label: "Installed apps".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Item {
                id: 2,
                label: "Terminal".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('i'),
            },
            MenuEntry::Item {
                id: 3,
                label: "Task Manager".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('t'),
            },
            MenuEntry::Submenu {
                label: "Shut down or sign out".into(),
                disabled: false,
                children: vec![MenuEntry::Item {
                    id: 4,
                    label: "Restart".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: Some('r'),
                }],
                icon: None,
                mnemonic: Some('u'),
            },
            MenuEntry::Item {
                id: 5,
                label: "Disabled".into(),
                shortcut: None,
                disabled: true,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('d'),
            },
            MenuEntry::Item {
                id: 6,
                label: "Extra A".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('z'),
            },
            MenuEntry::Item {
                id: 7,
                label: "Extra B".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('z'),
            },
        ];

        // Pressing 'i' opens Terminal even though "Installed apps" starts with 'I'.
        assert_eq!(
            find_hotkey_action(&[], &items, None, 'i', true),
            Some(HotkeyAction::ActivateItem(2))
        );
        // Pressing 't' matches explicit mnemonic on Task Manager rather than Terminal.
        assert_eq!(
            find_hotkey_action(&[], &items, None, 't', true),
            Some(HotkeyAction::ActivateItem(3))
        );
        // Pressing 'u' opens the submenu.
        assert_eq!(
            find_hotkey_action(&[], &items, None, 'u', true),
            Some(HotkeyAction::OpenSubmenu(3))
        );
        // Disabled items are ignored.
        assert_eq!(find_hotkey_action(&[], &items, None, 'd', true), None);
        // Multiple matches cycle highlight without activating.
        assert_eq!(
            find_hotkey_action(&[], &items, None, 'z', true),
            Some(HotkeyAction::HighlightItem(5))
        );
        assert_eq!(
            find_hotkey_action(&[], &items, Some(5), 'z', true),
            Some(HotkeyAction::HighlightItem(6))
        );
        assert_eq!(
            find_hotkey_action(&[], &items, Some(6), 'z', true),
            Some(HotkeyAction::HighlightItem(5))
        );
    }

    #[test]
    fn shortcut_matching_covers_items_and_top_actions() {
        let top_actions = vec![
            TopAction {
                id: 100,
                label: "Copy".into(),
                disabled: false,
                icon: None,
                mnemonic: Some('c'),
            },
            TopAction {
                id: 101,
                label: "Delete".into(),
                disabled: false,
                icon: None,
                mnemonic: Some('d'),
            },
        ];
        let items = vec![MenuEntry::Item {
            id: 200,
            label: "Properties".into(),
            shortcut: Some("Alt+Enter".into()),
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('r'),
        }];

        let ctrl_c = Keystroke::parse("ctrl-c").unwrap();
        assert_eq!(
            match_shortcut_action(&top_actions, &items, &ctrl_c, true),
            Some(100)
        );
        let del = Keystroke::parse("delete").unwrap();
        assert_eq!(
            match_shortcut_action(&top_actions, &items, &del, true),
            Some(101)
        );
        let alt_enter = Keystroke::parse("alt-enter").unwrap();
        assert_eq!(
            match_shortcut_action(&top_actions, &items, &alt_enter, true),
            Some(200)
        );
    }
}
