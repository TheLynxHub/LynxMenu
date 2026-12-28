use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui_kit::base::StyledExt as _;
use gpui_kit::base::motion::Spring;
use gpui_kit::base::spring;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, Size, h_flex, v_flex};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, AppContext as _, Background, Bounds, BoxShadow,
    Context, CursorStyle, Entity, FocusHandle, FontWeight, HighlightStyle, Hsla, Image,
    ImageFormat, InteractiveElement as _, IntoElement, KeyDownEvent, Keystroke,
    Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ObjectFit, ParentElement as _, PlatformInput, Render, RenderImage, Rgba, ScrollHandle,
    SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, StyledText, Subscription,
    Task, UnderlineStyle, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, ease_out_quint, hsla, img, point,
    prelude::FluentBuilder as _, px, size, transparent_black,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use lynxmenu_protocol::{
    MenuEntry, MenuIcon, MenuRequest, TPM_ALIGN_BOTTOM, TPM_ALIGN_CENTER, TPM_ALIGN_RIGHT,
    TPM_ALIGN_VCENTER, TopAction,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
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
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_MOUSE, SendInput, VK_LBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, CallWindowProcW, CreateCursor, GA_ROOT, GWL_EXSTYLE,
    GWLP_WNDPROC, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowRect, HCURSOR, HTCLIENT, HWND_TOPMOST, IDC_ARROW, IsWindow, IsWindowVisible,
    LoadCursorW, MA_NOACTIVATE, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SendMessageW, SetCursor,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_MOUSEACTIVATE,
    WM_NCACTIVATE, WM_SETCURSOR, WNDPROC, WS_EX_NOACTIVATE,
};
use windows::core::{BOOL, w};

use crate::shell_menu::{
    CMD_CHANGE_EXT, CMD_GOTO_ADD_CURRENT, CMD_GOTO_MANAGE, CMD_GOTO_PIN_TOGGLE,
    CMD_SHOW_MORE_OPTIONS,
};

const MAX_LEVELS: usize = 4;
const BASE_MENU_WIDTH: f32 = 220.0;
const MIN_SUBMENU_WIDTH: f32 = 120.0;
const MIN_EDIT_SUBMENU_WIDTH: f32 = 176.0;
const MIN_EDIT_ROOT_WIDTH: f32 = 248.0;
const MAX_MENU_WIDTH: f32 = 440.0;
const TOP_BAR_HEIGHT: f32 = 54.0;
const TOP_BAR_HEIGHT_ICON_ONLY: f32 = 38.0;
const TOP_BAR_HEIGHT_COMPACT_ICON_ONLY: f32 = 32.0;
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
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_PX,
        submenu_overlap: -4.0,
    };

    const LYNX_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_COMPACT_PX,
        tile_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_COMPACT_PX,
        submenu_overlap: -4.0,
    };

    const LIQUID_GLASS_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 9999.0,
        tile_radius: 14.0,
        submenu_overlap: -6.0,
    };

    const LIQUID_GLASS_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 9999.0,
        tile_radius: 11.0,
        submenu_overlap: -6.0,
    };

    const SPATIAL_UI_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        // Extra 2px clears the 24px rounded visionOS specular rim.
        menu_pad_y: 6.0,
        row_margin_x: 6.0,
        font_size: 14.0,
        item_radius: 9999.0,
        tile_radius: 15.0,
        submenu_overlap: -7.0,
    };

    const SPATIAL_UI_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 5.0,
        row_margin_x: 5.0,
        font_size: 13.0,
        item_radius: 9999.0,
        tile_radius: 12.0,
        submenu_overlap: -6.0,
    };

    const M3_EXPRESSIVE_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 15.0,
        tile_radius: 14.0,
        submenu_overlap: -7.0,
    };

    const M3_EXPRESSIVE_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 12.5,
        tile_radius: 12.0,
        submenu_overlap: -6.0,
    };

    const BENTO_GRID_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        // Extra 2px per side accounts for Bento's outer tray and card 1px borders.
        menu_pad_y: 6.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 8.0,
        tile_radius: crate::ui_tweaks::BENTO_CARD_RADIUS_PX,
        submenu_overlap: -7.0,
    };

    const BENTO_GRID_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 5.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 7.0,
        tile_radius: 9.0,
        submenu_overlap: -6.0,
    };

    const MINIMALIST_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 4.0,
        tile_radius: 4.0,
        submenu_overlap: -2.0,
    };

    const MINIMALIST_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 3.0,
        tile_radius: 3.0,
        submenu_overlap: -2.0,
    };

    const TERMINAL_MONO_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        // Monospace glyphs match Segoe UI 14px optical height at 12.5px.
        font_size: 12.5,
        item_radius: 0.0,
        tile_radius: 0.0,
        submenu_overlap: -2.0,
    };

    const TERMINAL_MONO_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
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

    const fn with_quick_bar_icon_only(mut self, compact: bool, icon_only: bool) -> Self {
        if icon_only {
            self.top_bar_height = if compact {
                TOP_BAR_HEIGHT_COMPACT_ICON_ONLY
            } else {
                TOP_BAR_HEIGHT_ICON_ONLY
            };
        }
        self
    }
}
const SUBMENU_OVERLAP: f32 = 2.0;

/// `(tray_pad_y, card_gap, card_pad_y, quick_bar_h)` for Bento Grid cards.
/// Keeps `2 * (card_pad_y + 1px border) + card_gap == sep_height + 2 * row_gap`.
const fn bento_geometry(compact: bool) -> (f32, f32, f32, f32) {
    if compact {
        (3.0, 4.0, 1.5, 46.0)
    } else {
        (4.0, 5.0, 2.0, TOP_BAR_HEIGHT)
    }
}
const SUBMENU_OPEN_DELAY_MS: u64 = crate::ui_tweaks::POPUP_SUBMENU_OPEN_DELAY_MS;
const SUBMENU_CLOSE_DELAY_MS: u64 = crate::ui_tweaks::POPUP_SUBMENU_CLOSE_DELAY_MS;
const MAX_ICON_CACHE: usize = 256;
const EDIT_FOOTER_HEIGHT: f32 = 30.0;
const EDIT_FOOTER_HEIGHT_COMPACT: f32 = 26.0;
const EDIT_CREATE_ROW_HEIGHT: f32 = 32.0;
const EDIT_EMPTY_SUBMENU_HEIGHT: f32 = 44.0;
const EDIT_RELEASE_Z_MS: u64 = 320;
const DRAG_THRESHOLD_PX: f32 = 4.0;
const HOLD_DRAG_DELAY_MS: u64 = crate::ui_tweaks::POPUP_HOLD_DRAG_DELAY_MS;
const HOLD_DRAG_CANCEL_PX: f32 = 8.0;
const DRAG_SUBMENU_OPEN_DELAY_MS: u64 = crate::ui_tweaks::POPUP_DRAG_SUBMENU_OPEN_DELAY_MS;
const CLICK_SUPPRESS_MS: u64 = 160;
const EDIT_PILL_H: f32 = 26.0;
const EDIT_PILL_PAD: f32 = 12.0;

fn edit_pill_width(label: &str) -> f32 {
    (78.0 + label.chars().count() as f32 * 6.5).clamp(102.0, 168.0)
}

fn place_edit_pill_rect(
    root_rect: (i32, i32, i32, i32),
    scale: f32,
    work: RECT,
    rtl: bool,
    flip_y: bool,
    pill_w_logical: f32,
) -> (i32, i32, i32, i32) {
    let (rx, ry, rw, rh) = root_rect;
    let vis_w = (pill_w_logical * scale).ceil() as i32;
    let vis_h = (EDIT_PILL_H * scale).ceil() as i32;
    let pad_px = (EDIT_PILL_PAD * scale).round() as i32;
    let half_w = vis_w / 2;
    let half_h = vis_h / 2;

    // Center the visible pill directly on the outer right corner (left corner in RTL).
    let mut vis_x = if rtl {
        rx - half_w
    } else {
        rx + rw - half_w
    };
    let max_x = (work.right - vis_w).max(work.left);
    vis_x = vis_x.clamp(work.left, max_x);

    // Menu above cursor (`flip_y`) -> bottom corner; menu below cursor -> upper corner.
    let top_corner_y = ry - half_h;
    let bottom_corner_y = ry + rh - half_h;
    let vis_y = if flip_y {
        if bottom_corner_y + vis_h <= work.bottom {
            bottom_corner_y
        } else {
            top_corner_y.max(work.top)
        }
    } else if top_corner_y >= work.top {
        top_corner_y
    } else {
        bottom_corner_y.min((work.bottom - vis_h).max(work.top))
    };

    (
        vis_x - pad_px,
        vis_y - pad_px,
        vis_w + pad_px * 2,
        vis_h + pad_px * 2,
    )
}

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
                install_grab_cursor_subclass(hwnd);
            }
            cx.new(|cx| MenuPanelView::new(level, hwnd_raw, coord_for_view, weak_coord, window, cx))
        });
        open_tasks.push((level, task));
    }

    let pill_coord = coordinator.clone();
    let pill_options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(-10000.), px(-10000.)),
            size: size(
                px(108.0 + EDIT_PILL_PAD * 2.0),
                px(EDIT_PILL_H + EDIT_PILL_PAD * 2.0),
            ),
        })),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };
    let pill_task = cx.open_window(pill_options, move |window, cx| {
        let hwnd_raw = extract_hwnd_raw(window);
        if hwnd_raw != 0 {
            let hwnd = HWND(hwnd_raw as *mut _);
            configure_persistent_dwm(hwnd);
            // Transparent DirectComposition canvas so the pill floats with a clean drop shadow.
            apply_dwm_theme(hwnd, cx.theme().is_dark(), crate::config::MenuTheme::Minimalist);
        }
        cx.new(|_| EditPillView {
            hwnd_raw,
            coordinator: pill_coord,
        })
    });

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
        if let Ok(pill_handle) = pill_task.await {
            let _ = cx.update(|cx| {
                let hwnd_raw = pill_handle.read_with(cx, |v, _| v.hwnd_raw).unwrap_or(0);
                coordinator.update(cx, |coord, _| {
                    coord.edit_pill = Some((pill_handle, hwnd_raw));
                });
            });
        }
        let _ = cx.update(|cx| on_ready(coordinator, cx));
    })
    .detach();
}

/// Dismisses any currently visible popup menu (returning `0` to any pending reply).
pub fn dismiss_popup(handle: &PopupWindow, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.finish(0, cx);
    });
}

/// Moves GPUI's cached cursor position off-screen so a reused hidden popup window
/// does not report the previously clicked row as hovered when reopened at the same size.
fn clear_window_hover(window: &mut Window, cx: &mut App) {
    let _ = window.dispatch_event(
        PlatformInput::MouseMove(MouseMoveEvent {
            position: point(px(-10_000.), px(-10_000.)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        }),
        cx,
    );
}

/// Keys hover/spring element state per open so stale highlights cannot survive reuse,
/// while GPUI automatically drops previous opens' element state on the next frame.
#[inline]
fn hover_surface_id(tag: &'static str, appear_seq: u64, slot: u64) -> (&'static str, u64) {
    (tag, appear_seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ slot)
}

/// Populates (or hydrates in-place) the pre-warmed root popup with real Explorer menu items
/// and takes foreground keyboard focus.
pub fn show_menu_popup(
    handle: &PopupWindow,
    seq: u64,
    menu_context: impl Into<String>,
    req: MenuRequest,
    classic_items: Option<Vec<MenuEntry>>,
    reply: mpsc::SyncSender<u32>,
    cx: &mut App,
) {
    let menu_context = menu_context.into();
    let root_handle = handle.update(cx, |coord, cx| {
        coord.show_menu(seq, menu_context, req, classic_items, reply, cx)
    });
    if let Some(root) = root_handle {
        let _ = root.update(cx, |view, window, cx| {
            clear_window_hover(window, cx);
            window.focus(&view.focus, cx);
        });
    }
}

/// Registers the callback invoked when the user hovers/opens a deferred slow submenu.
pub fn set_fill_submenu_callback(
    handle: &PopupWindow,
    cb: impl Fn(u64, String, &mut App) + 'static,
    cx: &mut App,
) {
    handle.update(cx, |coord, _| {
        coord.on_fill_submenu = Some(Rc::new(cb));
    });
}

/// Fills a deferred slow submenu's children in-place without closing the menu tree.
pub fn apply_lazy_submenu(
    handle: &PopupWindow,
    seq: u64,
    norm_label: String,
    children: Vec<MenuEntry>,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.apply_submenu_children(seq, &norm_label, children, true, cx);
    });
}

/// Replaces inline folder-size placeholder rows in the active root menu in-place.
pub fn apply_folder_size_inline(
    handle: &PopupWindow,
    seq: u64,
    entries: Vec<MenuEntry>,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.apply_folder_size_inline(seq, entries, cx);
    });
}

/// Replaces the `Send to` (and optional `Compress to › ZIP file`) submenu once parallel discovery answers.
pub fn apply_send_to_update(
    handle: &PopupWindow,
    seq: u64,
    send_to_entry: MenuEntry,
    zip_cmd_id: Option<u32>,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        if let MenuEntry::Submenu { children, .. } = send_to_entry {
            coord.apply_submenu_children(seq, "send to", children, false, cx);
        }
        if let Some(zip_id) = zip_cmd_id {
            let zip_children = vec![MenuEntry::Item {
                id: zip_id,
                label: "ZIP file".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("file-archive".into())),
                mnemonic: Some('z'),
            }];
            coord.apply_submenu_children(seq, "compress to", zip_children, false, cx);
        }
    });
}

/// Live-hydrates the active root menu with hoisted Windows `IContextMenu` items, deduplicated
/// `App extensions`, and preloaded `classic_items` for 0 ms `"Show more options"`.
pub fn apply_shell_update(
    handle: &PopupWindow,
    seq: u64,
    top_actions: Vec<TopAction>,
    items: Vec<MenuEntry>,
    classic_items: Vec<MenuEntry>,
    lazy_submenus: Vec<String>,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.apply_shell_update(seq, top_actions, items, classic_items, lazy_submenus, cx);
    });
}

fn effective_accent_palette(
    custom_rgb: Option<[u8; 3]>,
) -> Option<crate::registry::WindowsAccentPalette> {
    match custom_rgb {
        Some(rgb) => Some(crate::registry::WindowsAccentPalette::from_rgb(rgb)),
        None => crate::registry::windows_accent_palette(),
    }
}

/// Updates DWM dark-mode Acrylic tint and popup border on all pre-warmed popup windows.
pub fn sync_popup_theme(handle: &PopupWindow, cx: &mut App) {
    let is_dark = cx.theme().is_dark();
    let custom_rgb = handle.read(cx).adapt_accent_custom_color;
    let accent_palette = effective_accent_palette(custom_rgb);
    let menu_theme = handle.update(cx, |coord, cx| {
        coord.accent_palette = accent_palette;
        cx.notify();
        coord.menu_theme
    });
    for slot in handle.read(cx).panels.iter().flatten() {
        if slot.hwnd_raw != 0 {
            if !menu_theme.uses_optical_glass() {
                crate::liquid_glass::clear_panel_glass_layer(slot.hwnd_raw);
            }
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
            if !menu_theme.uses_optical_glass() {
                crate::liquid_glass::clear_panel_glass_layer(slot.hwnd_raw);
            }
            apply_dwm_theme(HWND(slot.hwnd_raw as *mut _), is_dark, menu_theme);
        }
    }
}

/// Enables or disables tinting the popup glass with the Windows accent color (or custom override).
pub fn set_adapt_accent(handle: &PopupWindow, adapt: bool, cx: &mut App) {
    let custom_rgb = handle.read(cx).adapt_accent_custom_color;
    let accent_palette = adapt
        .then(|| effective_accent_palette(custom_rgb))
        .flatten();
    handle.update(cx, |coord, cx| {
        coord.adapt_accent = adapt;
        coord.accent_palette = accent_palette;
        cx.notify();
    });
}

/// Sets a custom accent tint override (`None` falls back to the live Windows accent palette).
pub fn set_adapt_accent_custom_color(
    handle: &PopupWindow,
    custom_rgb: Option<[u8; 3]>,
    cx: &mut App,
) {
    let accent_palette = effective_accent_palette(custom_rgb);
    handle.update(cx, |coord, cx| {
        coord.adapt_accent_custom_color = custom_rgb;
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

/// Hides or shows text labels under icons in the quick action bar.
pub fn set_quick_bar_icon_only(handle: &PopupWindow, icon_only: bool, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.quick_bar_icon_only = icon_only;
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
    let custom_rgb = handle.read(cx).adapt_accent_custom_color;
    let accent_palette = (style == crate::config::HotkeyHintStyle::Accent)
        .then(|| effective_accent_palette(custom_rgb))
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

/// Sets the icon pack used for built-in menu actions.
pub fn set_icon_pack(handle: &PopupWindow, pack: crate::config::IconPack, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.icon_pack = pack;
        cx.notify();
    });
}

/// Sets the Solar Icons variant (`Bold`, `BoldDuotone`, `Linear`, `LineDuotone`).
pub fn set_solar_icon_style(
    handle: &PopupWindow,
    style: crate::config::SolarIconStyle,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.solar_icon_style = style;
        cx.notify();
    });
}

/// Sets the secondary color mode for Solar duotone icons (`CurrentColor`, `Accent`, `WindowsBlue`, `Custom`).
pub fn set_solar_duotone_color(
    handle: &PopupWindow,
    color: crate::config::SolarDuotoneColor,
    cx: &mut App,
) {
    let custom_rgb = handle.read(cx).adapt_accent_custom_color;
    let accent_palette = (color == crate::config::SolarDuotoneColor::Accent)
        .then(|| effective_accent_palette(custom_rgb))
        .flatten();
    handle.update(cx, |coord, cx| {
        coord.solar_duotone_color = color;
        if let Some(palette) = accent_palette {
            coord.accent_palette = Some(palette);
        }
        cx.notify();
    });
}

/// Sets the custom RGB color used when `SolarDuotoneColor::Custom` is active.
pub fn set_solar_duotone_custom_color(handle: &PopupWindow, rgb: [u8; 3], cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.solar_duotone_custom_color = rgb;
        cx.notify();
    });
}

/// Loads the saved menu customization profile (ordering, moved items, custom submenus).
pub fn set_menu_profile(handle: &PopupWindow, profile: crate::config::MenuProfile, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        coord.profile = profile;
        cx.notify();
    });
}

/// Controls how the Edit menu trigger is shown on normal context menus.
pub fn set_edit_button_mode(
    handle: &PopupWindow,
    mode: crate::config::EditButtonMode,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.edit_button_mode = mode;
        if mode == crate::config::EditButtonMode::Disabled && coord.edit_mode {
            coord.edit_mode = false;
            coord.creating_submenu = false;
            coord.renaming_item = None;
            coord.drag_state = None;
            coord.last_released = None;
            coord.last_drag_end = None;
            coord._drag_task = None;
            coord._hold_drag_task = None;
            coord._drag_open_task = None;
            coord.drag_open_target = None;
            GRIP_HOVERED.store(false, Ordering::Release);
            set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
            coord.sync_edit_pill(cx);
            coord.rebuild_levels_from_raw(cx);
            return;
        }
        coord.sync_edit_pill(cx);
        cx.notify();
    });
}

/// Shows or hides the one-click update footer on root context menus (outside the tray menu).
pub fn set_ready_update(handle: &PopupWindow, version: Option<String>, cx: &mut App) {
    handle.update(cx, |coord, cx| {
        if coord.ready_update_version != version {
            coord.ready_update_version = version;
            cx.notify();
        }
    });
}

/// Registers the callback invoked when the user clicks the one-click update footer row.
pub fn set_install_update_callback(
    handle: &PopupWindow,
    cb: impl Fn(&mut App) + 'static,
    cx: &mut App,
) {
    handle.update(cx, |coord, _| {
        coord.on_install_update = Some(Rc::new(cb));
    });
}

/// Registers the callback invoked whenever edit mode changes the active `MenuProfile`.
pub fn set_profile_callback(
    handle: &PopupWindow,
    cb: impl Fn(crate::config::MenuProfile, &mut App) + 'static,
    cx: &mut App,
) {
    handle.update(cx, |coord, _| {
        coord.on_profile_changed = Some(Rc::new(cb));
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
        if GetForegroundWindow() != hwnd {
            // Elevated-band UWP shell surfaces (e.g. Start menu / Power flyout) can refuse
            // foreground handoff; fall back to global Esc / outside-click dismissal.
            crate::taskbar_menu::set_global_dismiss(true);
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

fn nc_frame_size(hwnd: HWND) -> (i32, i32) {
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
                if icon.is_some()
                    || (!*radio && crate::icons::MenuIconKind::from_label(label).is_some())
                {
                    has_icon = true;
                }
            }
            MenuEntry::Submenu { icon, label, .. } => {
                if icon.is_some() || crate::icons::MenuIconKind::from_label(label).is_some() {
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
        // GPUI's D3D11 shader treats `blur_radius` as Gaussian sigma, so keep it <= ~1/2.5 of padding.
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(0., 0., 0., 0.42)).blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.30)).blur_radius(px(3.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(self.hue, 0.35, 0.18, 0.18))
                    .blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(self.hue, 0.30, 0.18, 0.10))
                    .blur_radius(px(3.)),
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
                BoxShadow::new(px(0.), px(5.), hsla(0., 0., 0., 0.44)).blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.28)).blur_radius(px(3.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(0.60, 0.18, 0.16, 0.14)).blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(0.60, 0.16, 0.16, 0.08)).blur_radius(px(3.)),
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
                BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., 0.32)).blur_radius(px(6.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.22)).blur_radius(px(2.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., 0.08)).blur_radius(px(6.)),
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
    edit_mode: bool,
    quick_bar_icon_only: bool,
    renames: &BTreeMap<String, String>,
) -> f32 {
    let mut w = if edit_mode {
        if is_root {
            MIN_EDIT_ROOT_WIDTH
        } else {
            MIN_EDIT_SUBMENU_WIDTH
        }
    } else if is_root {
        BASE_MENU_WIDTH
    } else {
        MIN_SUBMENU_WIDTH
    };

    if top_actions.len() >= 2 {
        let per_action_w = if quick_bar_icon_only { 42.0 } else { 64.0 };
        w = w.max(top_actions.len() as f32 * per_action_w + 8.0);
    }

    // Card wrappers in Bento need room for border + inner padding + chip; monospace glyphs are wider.
    let (theme_extra_x, base_char_w) = match menu_theme {
        crate::config::MenuTheme::BentoGrid => (12.0, 7.5),
        crate::config::MenuTheme::TerminalMono => (8.0, 8.2),
        _ => (0.0, 7.5),
    };
    let char_w = if edit_mode { base_char_w + 0.5 } else { base_char_w };
    let leading_chrome = theme_extra_x
        + if edit_mode {
            // Grip (14 + 10) + guaranteed icon slot (16 + 10) + row padding/margins/border.
            88.0
        } else {
            match panel_leading_layout(entries) {
                LeadingLayout::None => 32.0,
                LeadingLayout::Single => 56.0,
                LeadingLayout::CheckAndIcon => 82.0,
            }
        };

    for entry in entries {
        let needed = match entry {
            MenuEntry::Item {
                id,
                label,
                shortcut,
                mnemonic,
                ..
            } => {
                let shown = crate::config::display_label_from(renames, label);
                let rename_reset_w = if shown != label { 22.0 } else { 0.0 };
                let trailing_w = if edit_mode { 44.0 + rename_reset_w } else { 0.0 };
                let indent_w = if edit_mode {
                    0.0
                } else {
                    crate::shell_menu::copy_relative_indent_px(*id)
                };
                let sc_w = if edit_mode {
                    0.0
                } else {
                    shortcut
                        .as_deref()
                        .map_or(0.0, |s| s.chars().count() as f32 * 6.5 + 24.0)
                };
                let cap_w = if !edit_mode && show_keycaps && mnemonic.is_some() && shown == label {
                    24.0
                } else {
                    0.0
                };
                leading_chrome
                    + indent_w
                    + trailing_w
                    + shown.chars().count() as f32 * char_w
                    + sc_w
                    + cap_w
            }
            MenuEntry::Submenu {
                label, mnemonic, ..
            } => {
                let shown = crate::config::display_label_from(renames, label);
                let rename_reset_w = if shown != label { 22.0 } else { 0.0 };
                // Extra 20px for chevron, or 64px in edit mode to fit rename + hide/delete + chevron.
                let trailing_w = if edit_mode { 64.0 + rename_reset_w } else { 20.0 };
                let cap_w = if !edit_mode && show_keycaps && mnemonic.is_some() && shown == label {
                    24.0
                } else {
                    0.0
                };
                leading_chrome + trailing_w + shown.chars().count() as f32 * char_w + cap_w
            }
            MenuEntry::Separator => 0.0,
        };
        if needed > w {
            w = needed;
        }
    }

    let base_max_w = match menu_theme {
        crate::config::MenuTheme::BentoGrid => MAX_MENU_WIDTH + 12.0,
        crate::config::MenuTheme::TerminalMono => MAX_MENU_WIDTH + 16.0,
        _ => MAX_MENU_WIDTH,
    };
    let max_w = if edit_mode { base_max_w + 48.0 } else { base_max_w };
    let min_w = if edit_mode && !is_root {
        MIN_EDIT_SUBMENU_WIDTH
    } else if edit_mode {
        MIN_EDIT_ROOT_WIDTH
    } else {
        MIN_SUBMENU_WIDTH
    };
    w.clamp(min_w, max_w).ceil()
}

fn top_bar_total_height(top_actions: &[TopAction], metrics: MenuMetrics) -> f32 {
    if top_actions.is_empty() {
        0.0
    } else {
        metrics.top_bar_height + metrics.sep_height
    }
}

fn can_edit_entries(entries: &[MenuEntry]) -> bool {
    entries
        .iter()
        .filter(|e| !matches!(e, MenuEntry::Separator))
        .count()
        >= 2
}

fn can_open_edit_mode(
    raw_items: &[MenuEntry],
    raw_top_actions: &[TopAction],
    profile: &crate::config::MenuProfile,
) -> bool {
    can_edit_entries(raw_items)
        || !raw_top_actions.is_empty()
        || !profile.custom_submenus.is_empty()
        || !profile.hidden_items.is_empty()
        || !profile.item_renames.is_empty()
}

fn visible_top_actions(
    raw: &[TopAction],
    profile: &crate::config::MenuProfile,
    edit_mode: bool,
) -> Vec<TopAction> {
    if edit_mode || profile.hidden_items.is_empty() {
        raw.to_vec()
    } else {
        raw.iter()
            .filter(|a| !profile.is_item_hidden(&a.label))
            .cloned()
            .collect()
    }
}

fn edit_footer_height(compact: bool) -> f32 {
    if compact {
        EDIT_FOOTER_HEIGHT_COMPACT
    } else {
        EDIT_FOOTER_HEIGHT
    }
}

fn update_footer_min_width(version: &str) -> f32 {
    let s = crate::i18n::active_language().strings();
    let label_chars = s.tray_update_ready.chars().count()
        + version.chars().count()
        + 4
        + s.update_install_now_btn.chars().count();
    (label_chars as f32 * 7.2 + 64.0).clamp(BASE_MENU_WIDTH, MAX_MENU_WIDTH)
}

fn edit_footer_total_height(
    show_footer: bool,
    creating_submenu: bool,
    metrics: MenuMetrics,
    compact: bool,
) -> f32 {
    if show_footer {
        metrics.sep_height
            + edit_footer_height(compact)
            + metrics.row_gap
            + if creating_submenu {
                EDIT_CREATE_ROW_HEIGHT + metrics.row_gap
            } else {
                0.0
            }
    } else {
        0.0
    }
}

fn update_footer_total_height(show_update_footer: bool, metrics: MenuMetrics, compact: bool) -> f32 {
    if show_update_footer {
        metrics.sep_height + edit_footer_height(compact) + metrics.row_gap
    } else {
        0.0
    }
}

fn edit_list_height(count: usize, metrics: MenuMetrics) -> f32 {
    if count == 0 {
        return EDIT_EMPTY_SUBMENU_HEIGHT;
    }
    count as f32 * metrics.row_height + count.saturating_sub(1) as f32 * metrics.row_gap
}

#[allow(clippy::too_many_arguments)]
fn content_height_for_mode(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    metrics: MenuMetrics,
    show_footer: bool,
    show_update_footer: bool,
    edit_mode: bool,
    creating_submenu: bool,
    compact: bool,
) -> f32 {
    let inner: f32 = if edit_mode {
        let count = entries
            .iter()
            .filter(|e| !matches!(e, MenuEntry::Separator))
            .count();
        edit_list_height(count, metrics)
    } else {
        let items_h: f32 = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Separator => metrics.sep_height,
                MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => metrics.row_height,
            })
            .sum();
        items_h + entries.len().saturating_sub(1) as f32 * metrics.row_gap
    };
    let bar = top_bar_total_height(top_actions, metrics);
    let bar_gap = if bar > 0.0 && !entries.is_empty() {
        metrics.row_gap
    } else {
        0.0
    };
    let footer = edit_footer_total_height(show_footer, creating_submenu, metrics, compact)
        + update_footer_total_height(show_update_footer, metrics, compact);
    bar + bar_gap + inner + footer + metrics.menu_pad_y * 2.0
}

fn max_menu_height(work: RECT, scale: f32) -> f32 {
    let work_h = (work.bottom - work.top).max(200) as f32 / scale.max(0.5);
    (work_h - SCREEN_MARGIN_Y).max(200.0)
}

#[allow(clippy::too_many_arguments)]
fn estimate_height_for_mode(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    max_height: f32,
    metrics: MenuMetrics,
    show_footer: bool,
    show_update_footer: bool,
    edit_mode: bool,
    creating_submenu: bool,
    compact: bool,
) -> f32 {
    content_height_for_mode(
        top_actions,
        entries,
        metrics,
        show_footer,
        show_update_footer,
        edit_mode,
        creating_submenu,
        compact,
    )
    .clamp(metrics.row_height + metrics.menu_pad_y * 2.0, max_height)
}

#[cfg(test)]
fn estimate_height(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    max_height: f32,
    metrics: MenuMetrics,
) -> f32 {
    estimate_height_for_mode(
        top_actions,
        entries,
        max_height,
        metrics,
        false,
        false,
        false,
        false,
        false,
    )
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

pub(crate) fn monitor_bounds_and_scale(anchor_x: i32, anchor_y: i32) -> (RECT, RECT, f32) {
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

#[derive(Clone)]
struct EditRow {
    uid: u64,
    key: String,
    label: String,
    display_label: String,
    is_submenu: bool,
    hidden: bool,
    entry: MenuEntry,
    image: Option<Arc<RenderImage>>,
}

#[derive(Clone)]
struct DragReorderState {
    source_level: usize,
    uid: u64,
    key: String,
    is_submenu: bool,
    current_idx: usize,
    start_screen: (i32, i32),
    current_screen: (i32, i32),
    origin_slot_y: f32,
    moved: bool,
    target_level: usize,
    insert_idx: usize,
    /// `(panel_level, target_submenu_path)` when hovering the middle 50% of a submenu row.
    drop_into_submenu: Option<(usize, String)>,
}

#[derive(Clone, Debug, PartialEq)]
struct NormalRowSlot {
    /// Index into `panel.items`.
    item_idx: usize,
    /// Index among non-separator entries (matches `menu_keys` order).
    logical_idx: usize,
    key: String,
    /// Top offset (logical px) relative to the scrollable `list` container's top edge.
    y: f32,
    h: f32,
    is_submenu: bool,
}

fn normal_row_slots(
    top_actions: &[TopAction],
    items: &[MenuEntry],
    metrics: MenuMetrics,
    bar_at_bottom: bool,
    menu_theme: crate::config::MenuTheme,
    compact: bool,
) -> (Vec<NormalRowSlot>, f32) {
    let mut slots = Vec::with_capacity(items.len());
    let mut logical_idx = 0usize;

    if menu_theme == crate::config::MenuTheme::BentoGrid {
        let (tray_pad_y, card_gap, card_pad_y, _) = bento_geometry(compact);
        let quick_bar_h = metrics.top_bar_height;
        let mut y = tray_pad_y;
        if !bar_at_bottom && !top_actions.is_empty() {
            y += quick_bar_h + card_gap;
        }
        let mut in_card = false;
        for (i, entry) in items.iter().enumerate() {
            match entry {
                MenuEntry::Separator => {
                    if in_card {
                        y += card_pad_y + 1.0 + card_gap;
                        in_card = false;
                    }
                }
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    if !in_card {
                        y += 1.0 + card_pad_y;
                        in_card = true;
                    } else {
                        y += metrics.row_gap;
                    }
                    slots.push(NormalRowSlot {
                        item_idx: i,
                        logical_idx,
                        key: crate::config::normalize_item_key(label),
                        y,
                        h: metrics.row_height,
                        is_submenu: matches!(entry, MenuEntry::Submenu { .. }),
                    });
                    logical_idx += 1;
                    y += metrics.row_height;
                }
            }
        }
        if in_card {
            y += card_pad_y + 1.0;
        }
        if bar_at_bottom && !top_actions.is_empty() {
            y += card_gap + quick_bar_h;
        }
        return (slots, y + tray_pad_y);
    }

    let mut y = metrics.menu_pad_y;
    if !bar_at_bottom && !top_actions.is_empty() {
        y += metrics.top_bar_height + metrics.row_gap;
        if !items.is_empty() {
            y += metrics.sep_height + metrics.row_gap;
        }
    }
    for (i, entry) in items.iter().enumerate() {
        if i > 0 {
            y += metrics.row_gap;
        }
        match entry {
            MenuEntry::Separator => {
                y += metrics.sep_height;
            }
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                slots.push(NormalRowSlot {
                    item_idx: i,
                    logical_idx,
                    key: crate::config::normalize_item_key(label),
                    y,
                    h: metrics.row_height,
                    is_submenu: matches!(entry, MenuEntry::Submenu { .. }),
                });
                logical_idx += 1;
                y += metrics.row_height;
            }
        }
    }
    if bar_at_bottom && !top_actions.is_empty() {
        if !items.is_empty() {
            y += metrics.row_gap + metrics.sep_height;
        }
        y += metrics.row_gap + metrics.top_bar_height;
    }
    (slots, y + metrics.menu_pad_y)
}

fn insert_slot_from_y(slots: &[NormalRowSlot], local_y: f32) -> usize {
    for slot in slots {
        if local_y < slot.y + slot.h * 0.5 {
            return slot.logical_idx;
        }
    }
    slots.len()
}

fn insert_line_y(slots: &[NormalRowSlot], insert_idx: usize) -> Option<f32> {
    if slots.is_empty() {
        return None;
    }
    if insert_idx == 0 {
        return Some((slots[0].y - 1.0).max(1.0));
    }
    if insert_idx >= slots.len() {
        let last = &slots[slots.len() - 1];
        return Some(last.y + last.h + 1.0);
    }
    let prev = &slots[insert_idx - 1];
    let next = &slots[insert_idx];
    Some((prev.y + prev.h + next.y) * 0.5 - 1.0)
}

/// Moves the element at `from` so it sits immediately before `insert_before` (in pre-removal indices).
/// Returns `false` if the move is a no-op or out of range.
fn apply_insert_move<T>(items: &mut Vec<T>, from: usize, insert_before: usize) -> bool {
    if from >= items.len() {
        return false;
    }
    let target = insert_before.min(items.len());
    if target == from || target == from + 1 {
        return false;
    }
    let item = items.remove(from);
    let dst = if from < target { target - 1 } else { target };
    items.insert(dst, item);
    true
}

fn build_edit_rows(
    items: &[MenuEntry],
    images: &[Option<Arc<RenderImage>>],
    profile: &crate::config::MenuProfile,
) -> Vec<EditRow> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut rows = Vec::with_capacity(items.len());
    for (i, entry) in items.iter().enumerate() {
        if matches!(entry, MenuEntry::Separator) {
            continue;
        }
        let label = entry_label(entry).unwrap_or_default().to_string();
        let display_label = profile.display_label(&label).to_string();
        let key = crate::config::normalize_item_key(&label);
        let is_submenu = matches!(entry, MenuEntry::Submenu { .. });
        let hidden = profile.is_item_hidden(&label);
        let occ = counts.entry(key.clone()).or_insert(0);
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        occ.hash(&mut hasher);
        *occ += 1;
        rows.push(EditRow {
            uid: hasher.finish(),
            key,
            label,
            display_label,
            is_submenu,
            hidden,
            entry: entry.clone(),
            image: images.get(i).and_then(|img| img.clone()),
        });
    }
    rows
}

const GRAB_CURSOR_DEFAULT: u8 = 0;
const GRAB_CURSOR_OPEN: u8 = 1;
const GRAB_CURSOR_CLOSED: u8 = 2;

static GRAB_CURSOR_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static NO_ACTIVATE_POPUP: AtomicBool = AtomicBool::new(false);
static GRIP_HOVERED: AtomicBool = AtomicBool::new(false);

fn prev_wndprocs() -> &'static std::sync::Mutex<HashMap<isize, isize>> {
    static MAP: std::sync::OnceLock<std::sync::Mutex<HashMap<isize, isize>>> =
        std::sync::OnceLock::new();
    MAP.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

fn compile_cursor_masks(rows: &[&str]) -> ([u8; 128], [u8; 128]) {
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

fn create_ascii_cursor(rows: &[&str], hotspot_x: i32, hotspot_y: i32) -> isize {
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

fn open_hand_cursor() -> Option<HCURSOR> {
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

fn closed_hand_cursor() -> Option<HCURSOR> {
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

fn apply_grab_cursor_now(mode: u8) {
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

fn set_grab_cursor_mode(mode: u8) {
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

fn install_grab_cursor_subclass(hwnd: HWND) {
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

fn render_drag_grip(id: (&'static str, u64), color: Hsla, is_grabbing: bool) -> AnyElement {
    let dot = || div().size(px(2.5)).rounded_full().bg(color);
    let col = || v_flex().gap(px(2.5)).child(dot()).child(dot()).child(dot());
    h_flex()
        .id(id)
        .w(px(14.))
        .h(px(16.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(2.5))
        .cursor(if is_grabbing {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        })
        .on_hover(|hovered, _, _| {
            GRIP_HOVERED.store(*hovered, Ordering::Release);
            let cur = GRAB_CURSOR_STATE.load(Ordering::Acquire);
            if cur != GRAB_CURSOR_CLOSED {
                set_grab_cursor_mode(if *hovered {
                    GRAB_CURSOR_OPEN
                } else {
                    GRAB_CURSOR_DEFAULT
                });
            }
        })
        .child(col())
        .child(col())
        .into_any_element()
}

fn submenu_path_key(levels: &[OpenLevel], level: usize) -> Option<String> {
    if level == 0 {
        return None;
    }
    let parts: Vec<String> = levels
        .iter()
        .skip(1)
        .take(level)
        .filter_map(|lvl| lvl.submenu_label.as_deref())
        .map(crate::config::normalize_item_key)
        .filter(|s| !s.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" > "))
}

struct OpenLevel {
    parent_row: Option<usize>,
    submenu_label: Option<String>,
    /// Full unfiltered quick-bar actions (populated only on level 0).
    raw_top_actions: Vec<TopAction>,
    top_actions: Vec<TopAction>,
    top_images: Vec<Option<Arc<RenderImage>>>,
    /// Full un-reorganized tree (populated only on level 0 as the single source of truth).
    raw_items: Vec<MenuEntry>,
    items: Vec<MenuEntry>,
    edit_items: Vec<EditRow>,
    images: Vec<Option<Arc<RenderImage>>>,
    backdrop: Option<crate::liquid_glass::ScreenBackdrop>,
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

fn sync_panel_glass_layer(
    hwnd_raw: isize,
    backdrop: Option<&crate::liquid_glass::ScreenBackdrop>,
    menu_theme: crate::config::MenuTheme,
    adapt_accent: bool,
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    menu_opacity: u8,
    rect: (i32, i32, i32, i32),
    scale: f32,
    cx: &App,
) {
    if hwnd_raw == 0 {
        return;
    }
    let Some(style) = crate::liquid_glass::GlassStyle::from_menu_theme(menu_theme) else {
        crate::liquid_glass::clear_panel_glass_layer(hwnd_raw);
        return;
    };
    let Some(backdrop) = backdrop else {
        crate::liquid_glass::clear_panel_glass_layer(hwnd_raw);
        return;
    };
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
    crate::liquid_glass::set_panel_glass_layer(
        hwnd_raw,
        backdrop,
        rect,
        scale,
        crate::liquid_glass::GlassParams {
            style,
            is_dark,
            menu_opacity,
            tint_rgb,
        },
    );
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

fn render_check_indicator(
    checked: bool,
    radio: bool,
    icon_color: gpui_kit::Hsla,
    icon_pack: crate::config::IconPack,
    solar_icon_style: crate::config::SolarIconStyle,
    cx: &App,
) -> AnyElement {
    let inner = if checked && radio {
        div()
            .size(px(5.))
            .rounded_full()
            .bg(icon_color)
            .into_any_element()
    } else if checked {
        crate::icons::render_menu_icon(
            crate::icons::MenuIconKind::Check,
            icon_pack,
            solar_icon_style,
            px(13.),
            icon_color,
            None,
            cx,
        )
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

#[allow(clippy::too_many_arguments)]
fn render_icon_slot(
    icon: Option<&MenuIcon>,
    cached_image: Option<&Arc<RenderImage>>,
    label: &str,
    checked: bool,
    radio: bool,
    separate_check_gutter: bool,
    disabled: bool,
    icon_color: gpui_kit::Hsla,
    solar_secondary_color: Option<gpui_kit::Hsla>,
    icon_pack: crate::config::IconPack,
    solar_icon_style: crate::config::SolarIconStyle,
    cx: &App,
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
        && let Some(kind) = crate::icons::MenuIconKind::from_named(name)
    {
        crate::icons::render_menu_icon(
            kind,
            icon_pack,
            solar_icon_style,
            px(16.),
            icon_color,
            solar_secondary_color,
            cx,
        )
    } else if !separate_check_gutter && checked {
        return render_check_indicator(checked, radio, icon_color, icon_pack, solar_icon_style, cx);
    } else if !radio && let Some(kind) = crate::icons::MenuIconKind::from_label(label) {
        crate::icons::render_menu_icon(
            kind,
            icon_pack,
            solar_icon_style,
            px(16.),
            icon_color,
            solar_secondary_color,
            cx,
        )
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

fn is_placeholder_only(children: &[MenuEntry]) -> bool {
    children.is_empty()
        || (children.len() == 1
            && matches!(
                children[0],
                MenuEntry::Item {
                    id: 0,
                    disabled: true,
                    ..
                }
            ))
}

fn find_submenu_children_with_path<'a>(
    entries: &'a [MenuEntry],
    current_path: &str,
    norm_label: &str,
) -> Option<(String, &'a [MenuEntry])> {
    for entry in entries {
        if let MenuEntry::Submenu {
            label, children, ..
        } = entry
        {
            let sub_path = crate::config::join_menu_path(current_path, label);
            if crate::shell_menu::normalize_label(label) == norm_label {
                return Some((sub_path, children.as_slice()));
            }
            if let Some(found) = find_submenu_children_with_path(children, &sub_path, norm_label) {
                return Some(found);
            }
        }
    }
    None
}

fn contains_moved_key(
    entries: &[MenuEntry],
    current_path: &str,
    item_moves: &std::collections::BTreeMap<String, String>,
) -> bool {
    entries.iter().any(|entry| match entry {
        MenuEntry::Separator => false,
        MenuEntry::Item { label, .. } => {
            let key = crate::config::normalize_item_key(label);
            let item_path = crate::config::join_menu_path(current_path, label);
            crate::config::item_move_target(item_moves, &item_path, &key)
                .is_some_and(|dest| dest != current_path)
        }
        MenuEntry::Submenu {
            label, children, ..
        } => {
            let key = crate::config::normalize_item_key(label);
            let sub_path = crate::config::join_menu_path(current_path, label);
            crate::config::item_move_target(item_moves, &sub_path, &key)
                .is_some_and(|dest| dest != current_path)
                || contains_moved_key(children, &sub_path, item_moves)
        }
    })
}

fn replace_placeholder_submenu_children(
    entries: &mut [MenuEntry],
    norm_label: &str,
    cached_children: &[MenuEntry],
) -> bool {
    for entry in entries.iter_mut() {
        if let MenuEntry::Submenu {
            label, children, ..
        } = entry
        {
            if crate::shell_menu::normalize_label(label) == norm_label {
                if is_placeholder_only(children) {
                    *children = cached_children.to_vec();
                    return true;
                }
                return false;
            }
            if replace_placeholder_submenu_children(children, norm_label, cached_children) {
                return true;
            }
        }
    }
    false
}

/// Preserves cached children of deferred lazy submenus when they contain items moved by the user
/// and returns those submenu labels so the caller can hydrate live Win32 IDs in the background.
fn hydrate_lazy_submenus_for_moves(
    raw_items: &mut [MenuEntry],
    prev_raw: &[MenuEntry],
    lazy_submenus: &std::collections::HashSet<String>,
    item_moves: &std::collections::BTreeMap<String, String>,
) -> Vec<String> {
    if item_moves.is_empty() || lazy_submenus.is_empty() {
        return Vec::new();
    }
    let mut to_fill = Vec::new();
    for norm in lazy_submenus {
        let Some((sub_path, cached)) = find_submenu_children_with_path(prev_raw, "", norm) else {
            continue;
        };
        if is_placeholder_only(cached) || !contains_moved_key(cached, &sub_path, item_moves) {
            continue;
        }
        if replace_placeholder_submenu_children(raw_items, norm, cached) {
            to_fill.push(norm.clone());
        }
    }
    to_fill
}

enum SessionMode {
    Hidden,
    Ready {
        seq: u64,
        menu_context: String,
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
    edit_pill: Option<(WindowHandle<EditPillView>, isize)>,
    mode: SessionMode,
    reply: Option<mpsc::SyncSender<u32>>,
    owner_hwnd: isize,
    next_version: u64,
    icon_cache: HashMap<u64, Arc<RenderImage>>,
    backdrop: Option<crate::liquid_glass::ScreenBackdrop>,
    adapt_accent: bool,
    adapt_accent_custom_color: Option<[u8; 3]>,
    menu_theme: crate::config::MenuTheme,
    menu_opacity: u8,
    compact: bool,
    quick_bar_icon_only: bool,
    rtl: bool,
    font_family: SharedString,
    hotkey_hint_style: crate::config::HotkeyHintStyle,
    menu_animation: crate::config::MenuAnimation,
    animation_speed: crate::config::AnimationSpeed,
    icon_pack: crate::config::IconPack,
    solar_icon_style: crate::config::SolarIconStyle,
    solar_duotone_color: crate::config::SolarDuotoneColor,
    solar_duotone_custom_color: [u8; 3],
    open_seqs: [u64; MAX_LEVELS],
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    profile: crate::config::MenuProfile,
    edit_button_mode: crate::config::EditButtonMode,
    ready_update_version: Option<String>,
    on_install_update: Option<Rc<dyn Fn(&mut App)>>,
    on_profile_changed: Option<Rc<dyn Fn(crate::config::MenuProfile, &mut App)>>,
    on_fill_submenu: Option<Rc<dyn Fn(u64, String, &mut App)>>,
    lazy_submenus: std::collections::HashSet<String>,
    lazy_requested: std::collections::HashSet<String>,
    edit_mode: bool,
    ctrl_held: bool,
    creating_submenu: bool,
    renaming_item: Option<(usize, u64, String)>,
    drag_state: Option<DragReorderState>,
    last_released: Option<(usize, u64, Instant)>,
    last_drag_end: Option<Instant>,
    _drag_task: Option<Task<()>>,
    _hold_drag_task: Option<Task<()>>,
    _drag_open_task: Option<Task<()>>,
    drag_open_target: Option<(usize, usize)>,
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
            edit_pill: None,
            mode: SessionMode::Hidden,
            reply: None,
            owner_hwnd: 0,
            next_version: 1,
            icon_cache: HashMap::new(),
            backdrop: None,
            adapt_accent: false,
            adapt_accent_custom_color: None,
            menu_theme: crate::config::MenuTheme::Windows11,
            menu_opacity: 65,
            compact: false,
            quick_bar_icon_only: false,
            rtl: false,
            font_family: "Segoe UI Variable".into(),
            hotkey_hint_style: crate::config::HotkeyHintStyle::Underline,
            menu_animation: crate::config::MenuAnimation::None,
            animation_speed: crate::config::AnimationSpeed::Snappy,
            icon_pack: crate::config::IconPack::Solar,
            solar_icon_style: crate::config::SolarIconStyle::LineDuotone,
            solar_duotone_color: crate::config::SolarDuotoneColor::CurrentColor,
            solar_duotone_custom_color: crate::ui_tweaks::LYNX_BLUE_RGB,
            open_seqs: [0; MAX_LEVELS],
            accent_palette: None,
            profile: crate::config::MenuProfile::default(),
            edit_button_mode: crate::config::EditButtonMode::HoldCtrl,
            ready_update_version: None,
            on_install_update: None,
            on_profile_changed: None,
            on_fill_submenu: None,
            lazy_submenus: std::collections::HashSet::new(),
            lazy_requested: std::collections::HashSet::new(),
            edit_mode: false,
            ctrl_held: false,
            creating_submenu: false,
            renaming_item: None,
            drag_state: None,
            last_released: None,
            last_drag_end: None,
            _drag_task: None,
            _hold_drag_task: None,
            _drag_open_task: None,
            drag_open_target: None,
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
            SessionMode::Ready { levels, .. } => level < levels.len(),
        }
    }

    fn levels_scale(&self, level: usize) -> Option<f32> {
        match &self.mode {
            SessionMode::Ready { levels, .. } => levels.get(level).map(|l| l.scale),
            _ => None,
        }
    }

    fn panel_version(&self, level: usize) -> u64 {
        match &self.mode {
            SessionMode::Ready { levels, .. } => levels.get(level).map_or(0, |l| l.version),
            _ => 0,
        }
    }

    fn is_own_hwnd(&self, hwnd_raw: isize) -> bool {
        if hwnd_raw == 0 {
            return false;
        }
        if self
            .edit_pill
            .as_ref()
            .is_some_and(|(_, h)| *h == hwnd_raw)
        {
            return true;
        }
        self.panels
            .iter()
            .flatten()
            .any(|slot| slot.hwnd_raw == hwnd_raw)
    }

    fn sync_edit_pill(&self, cx: &Context<Self>) {
        let Some((_, hwnd_raw)) = self.edit_pill.as_ref() else {
            return;
        };
        let hwnd_raw = *hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let target = if self.edit_button_mode == crate::config::EditButtonMode::HoldCtrl
            && !self.edit_mode
            && self.ctrl_held
            && let SessionMode::Ready { flip, levels, .. } = &self.mode
            && let Some(root) = levels.first()
            && can_open_edit_mode(&root.raw_items, &root.raw_top_actions, &self.profile)
        {
            let s = crate::i18n::active_language().strings();
            let pill_w = edit_pill_width(s.edit_pill_label);
            Some(place_edit_pill_rect(
                root.rect,
                root.scale,
                root.work,
                self.rtl,
                flip.flip_y,
                pill_w,
            ))
        } else {
            None
        };
        cx.foreground_executor()
            .spawn(async move {
                let hwnd = HWND(hwnd_raw as *mut _);
                match target {
                    Some((x, y, w, h)) => {
                        let (nc_w, nc_h) = nc_frame_size(hwnd);
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                Some(HWND_TOPMOST),
                                x,
                                y,
                                w + nc_w,
                                h + nc_h,
                                SWP_NOACTIVATE | SWP_SHOWWINDOW,
                            );
                        }
                    }
                    None => unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    },
                }
            })
            .detach();
    }

    fn cancel_pending_reply(&mut self) {
        if let SessionMode::Ready { seq, .. } = &self.mode {
            crate::shell_menu::cancel_folder_size_scan(*seq);
        }
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }

    fn show_menu(
        &mut self,
        seq: u64,
        menu_context: String,
        req: MenuRequest,
        classic_items: Option<Vec<MenuEntry>>,
        reply: mpsc::SyncSender<u32>,
        cx: &mut Context<Self>,
    ) -> Option<WindowHandle<MenuPanelView>> {
        self.cancel_pending_reply();
        self._hover_task = None;
        self._blur_task = None;
        self.hide_panels_from(1, cx);

        // Refresh Windows accent palette on each menu open when adaptation is enabled
        // (covers slideshow wallpaper auto-accent changes automatically).
        if self.adapt_accent
            || self.solar_duotone_color == crate::config::SolarDuotoneColor::Accent
        {
            self.accent_palette = effective_accent_palette(self.adapt_accent_custom_color);
        }

        let preserve_focus = req.preserve_focus;
        NO_ACTIVATE_POPUP.store(preserve_focus, Ordering::Release);
        crate::taskbar_menu::set_global_dismiss(preserve_focus);
        let (anchor_x, anchor_y) = (req.x, req.y);

        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let (mut work, full, scale) = monitor_bounds_and_scale(anchor_x, anchor_y);
        // Allow menus anchored inside the taskbar (e.g. tray icon right-click) to place their
        // bottom edge at the cursor instead of clamping up to the taskbar's top edge.
        if anchor_y > work.bottom && (req.tpm_align & TPM_ALIGN_BOTTOM) != 0 {
            work.bottom = full.bottom;
        }
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let raw_top_actions = req.top_actions;
        let top_actions = visible_top_actions(&raw_top_actions, &self.profile, false);
        let raw_items = req.items;
        let ordered_items = crate::config::apply_menu_layout_for_context(
            raw_items.clone(),
            &self.profile,
            &menu_context,
            false,
        );
        let ready_ver = self
            .ready_update_version
            .as_deref()
            .filter(|_| menu_context != "lynx_tray");
        let logical_width = estimate_width(
            &top_actions,
            &ordered_items,
            true,
            show_keycaps,
            self.menu_theme,
            false,
            self.quick_bar_icon_only,
            &self.profile.item_renames,
        )
        .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0));
        let logical_height = estimate_height_for_mode(
            &top_actions,
            &ordered_items,
            max_menu_height(work, scale),
            metrics,
            self.edit_button_mode == crate::config::EditButtonMode::Always
                && can_open_edit_mode(&raw_items, &raw_top_actions, &self.profile),
            ready_ver.is_some(),
            false,
            false,
            self.compact,
        );

        let width_px = (logical_width * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, flip) = place_rect(anchor_x, anchor_y, width_px, height_px, work, req.tpm_align, None);
        if let Some(style) = crate::liquid_glass::GlassStyle::from_menu_theme(self.menu_theme) {
            let needs_capture = self.backdrop.as_ref().is_none_or(|b| {
                !b.covers_panel((x, y, width_px, height_px), style, scale, full)
            });
            if needs_capture {
                // Hide root panel synchronously before capturing if a previous menu was still visible.
                if let Some(slot) = self.panels.first().and_then(|s| s.as_ref())
                    && slot.hwnd_raw != 0
                {
                    let hwnd = HWND(slot.hwnd_raw as *mut _);
                    if unsafe { IsWindowVisible(hwnd).as_bool() } {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                }
                self.backdrop = crate::liquid_glass::ScreenBackdrop::capture_for_panel(
                    (x, y, width_px, height_px),
                    style,
                    scale,
                    full,
                    true,
                );
            }
        }
        let version = self.next_panel_version();
        self.open_seqs[0] = self.open_seqs[0].wrapping_add(1).max(1);
        let top_images = build_top_images(&mut self.icon_cache, &top_actions, cx);
        let images = build_level_images(&mut self.icon_cache, &ordered_items, cx);

        self.lazy_submenus.clear();
        self.lazy_requested.clear();
        if let Some(norm) = crate::shell_menu::folder_size_lazy_label_in(&raw_items) {
            self.lazy_submenus.insert(norm);
        }
        self.edit_mode = false;
        self.ctrl_held = false;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        GRIP_HOVERED.store(false, Ordering::Release);
        set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
        self.sync_edit_pill(cx);
        self.reply = Some(reply);
        self.owner_hwnd = req.owner_hwnd;
        crate::taskbar_menu::set_popup_open(true);
        self.mode = SessionMode::Ready {
            seq,
            menu_context,
            anchor: (anchor_x, anchor_y),
            flip,
            levels: vec![OpenLevel {
                parent_row: None,
                submenu_label: None,
                raw_top_actions,
                top_actions,
                top_images,
                raw_items,
                items: ordered_items,
                edit_items: Vec::new(),
                images,
                backdrop: self.backdrop.clone(),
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

        self.queue_show_panel(0, x, y, width_px, height_px, scale, !preserve_focus, cx);
        self.panels[0].as_ref().map(|slot| slot.handle)
    }

    fn apply_shell_update(
        &mut self,
        seq: u64,
        top_actions: Vec<TopAction>,
        items: Vec<MenuEntry>,
        classic_items: Vec<MenuEntry>,
        lazy_submenus: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let local_lazy_norm = crate::shell_menu::folder_size_lazy_label_in(&items);
        let local_lazy_requested = local_lazy_norm
            .as_deref()
            .is_some_and(|n| self.lazy_requested.contains(n));
        let local_lazy_children = if local_lazy_requested
            && let Some(norm) = local_lazy_norm.as_deref()
            && let SessionMode::Ready {
                seq: current_seq,
                levels,
                ..
            } = &self.mode
            && *current_seq == seq
            && let Some(root) = levels.first()
        {
            find_submenu_children_with_path(&root.raw_items, "", norm)
                .map(|(_, c)| c.to_vec())
                .filter(|c| !is_placeholder_only(c))
        } else {
            None
        };
        self.lazy_submenus = lazy_submenus.into_iter().collect();
        self.lazy_requested.clear();
        if let Some(norm) = local_lazy_norm.clone() {
            if local_lazy_requested {
                self.lazy_requested.insert(norm);
            } else {
                self.lazy_submenus.insert(norm);
            }
        }
        let next_ver_child = self.next_panel_version();
        let scroll_y = self.panel_scroll_y(0);
        let mut reposition_level0: Option<(i32, i32, i32, i32, f32)> = None;
        let mut reposition_level1: Option<(i32, i32, i32, i32, f32)> = None;
        let mut hide_from: Option<usize> = None;

        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let menu_theme = self.menu_theme;
        let compact = self.compact;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let edit_button_mode = self.edit_button_mode;
        let edit_mode = self.edit_mode;
        let creating_submenu = self.creating_submenu;
        let is_dragging = self.drag_state.is_some();
        let ready_update_version = self.ready_update_version.clone();
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let profile = self.profile.clone();
        let raw_top_actions = top_actions;
        let top_actions = visible_top_actions(&raw_top_actions, &profile, edit_mode);
        let mut raw_items = items;
        if let (Some(norm), Some(children)) = (local_lazy_norm.as_deref(), local_lazy_children.as_deref()) {
            replace_placeholder_submenu_children(&mut raw_items, norm, children);
        }
        // Preserve already-resolved inline Folder size rows when shell hydration arrives.
        if let SessionMode::Ready {
            seq: current_seq,
            levels,
            ..
        } = &self.mode
            && *current_seq == seq
            && let Some(root) = levels.first()
        {
            for existing in &root.raw_items {
                if let MenuEntry::Item {
                    id,
                    disabled: false,
                    ..
                } = existing
                    && (crate::shell_menu::CMD_FOLDER_SIZE_BYTES
                        ..=crate::shell_menu::CMD_FOLDER_SIZE_ITEMS)
                        .contains(id)
                {
                    for incoming in &mut raw_items {
                        if let MenuEntry::Item { id: inc_id, .. } = incoming
                            && *inc_id == *id
                        {
                            *incoming = existing.clone();
                        }
                    }
                }
            }
        }
        // `--shell-host` skips scanning ShellNew (`is_host() == true`), so keep cached
        // file types visible inside `New ›` while Explorer's native submenu loads lazily.
        if self.lazy_submenus.contains("new") {
            let direct_new = crate::shell_new::cached_or_refresh();
            if !direct_new.types.is_empty() {
                let mut children = crate::shell_new::build_submenu_children(&direct_new);
                crate::shell_menu::append_quick_new_templates_if_enabled(&mut children);
                for entry in &mut raw_items {
                    if let MenuEntry::Submenu { label, children: existing, .. } = entry
                        && crate::shell_menu::normalize_label(label) == "new"
                        && existing.len() <= 2
                    {
                        *existing = children.clone();
                    }
                }
            }
        }
        let menu_context = match &self.mode {
            SessionMode::Ready { menu_context, .. } => menu_context.clone(),
            _ => String::new(),
        };
        let auto_fill_lazy = match &self.mode {
            SessionMode::Ready {
                seq: current_seq,
                levels,
                ..
            } if *current_seq == seq => levels
                .first()
                .map(|r| {
                    hydrate_lazy_submenus_for_moves(
                        &mut raw_items,
                        &r.raw_items,
                        &self.lazy_submenus,
                        &profile.item_moves,
                    )
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let items = crate::config::apply_menu_layout_for_context(
            raw_items.clone(),
            &profile,
            &menu_context,
            edit_mode,
        );
        let mut rebuilt_edit_items: Option<Vec<EditRow>> = None;
        let mut rebuilt_l1_edit_items: Option<Vec<EditRow>> = None;
        {
            let Self {
                mode,
                icon_cache,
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

            root.raw_top_actions = raw_top_actions;
            root.raw_items = raw_items;
            if is_dragging {
                return;
            }

            let prev_highlight_label = root
                .highlighted
                .and_then(|i| root.items.get(i))
                .and_then(entry_label)
                .map(str::to_owned);

            let ready_ver = ready_update_version
                .as_deref()
                .filter(|_| !edit_mode && menu_context != "lynx_tray");
            let new_w = (estimate_width(
                &top_actions,
                &items,
                true,
                show_keycaps,
                menu_theme,
                edit_mode,
                quick_bar_icon_only,
                &profile.item_renames,
            )
            .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0))
                * root.scale)
                .ceil() as i32;
            let new_h = (estimate_height_for_mode(
                &top_actions,
                &items,
                max_menu_height(root.work, root.scale),
                metrics,
                edit_mode
                    || (edit_button_mode == crate::config::EditButtonMode::Always
                        && can_open_edit_mode(&root.raw_items, &root.raw_top_actions, &profile)),
                ready_ver.is_some(),
                edit_mode,
                creating_submenu,
                compact,
            ) * root.scale)
                .ceil() as i32;
            let (rx, ry, _) =
                place_rect(anchor.0, anchor.1, new_w, new_h, root.work, 0, Some(*flip));
            let new_rect = (rx, ry, new_w, new_h);
            if new_rect != root.rect {
                root.rect = new_rect;
                reposition_level0 = Some((rx, ry, new_w, new_h, root.scale));
            }

            root.top_images = build_top_images(icon_cache, &top_actions, cx);
            root.top_actions = top_actions;
            root.images = build_level_images(icon_cache, &items, cx);
            if edit_mode {
                rebuilt_edit_items = Some(build_edit_rows(&items, &root.images, &profile));
            }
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
                    Some((new_parent_row, children)) if edit_mode || !children.is_empty() => {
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
                        let child_w = (estimate_width(
                            &[],
                            &children,
                            false,
                            show_keycaps,
                            menu_theme,
                            edit_mode,
                            quick_bar_icon_only,
                            &profile.item_renames,
                        ) * parent_scale)
                            .ceil() as i32;
                        let child_h = (estimate_height_for_mode(
                            &[],
                            &children,
                            max_menu_height(parent_work, parent_scale),
                            metrics,
                            false,
                            false,
                            edit_mode,
                            false,
                            compact,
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
                        let children_changed = levels[1].items != children;
                        if children_changed {
                            levels[1].images = build_level_images(icon_cache, &children, cx);
                            if edit_mode {
                                rebuilt_l1_edit_items =
                                    Some(build_edit_rows(&children, &levels[1].images, &profile));
                            }
                            levels[1].items = children;
                            levels[1].highlighted = None;
                            levels[1].version = next_ver_child;
                        }
                        let new_child_rect = (cx_pos, cy_pos, child_w, child_h);
                        if new_child_rect != levels[1].rect {
                            levels[1].rect = new_child_rect;
                            reposition_level1 =
                                Some((cx_pos, cy_pos, child_w, child_h, parent_scale));
                        }
                    }
                    _ => {
                        levels.truncate(1);
                        *active_level = 0;
                        hide_from = Some(1);
                    }
                }
            }
        }

        if let SessionMode::Ready { levels, .. } = &mut self.mode {
            if let Some(rows) = rebuilt_edit_items
                && let Some(root) = levels.get_mut(0)
            {
                root.edit_items = rows;
            }
            if let Some(rows) = rebuilt_l1_edit_items
                && let Some(l1) = levels.get_mut(1)
            {
                l1.edit_items = rows;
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
        for norm in auto_fill_lazy {
            if self.lazy_requested.insert(norm.clone())
                && let Some(cb) = self.on_fill_submenu.clone()
            {
                cb(seq, norm, cx);
            }
        }
        cx.notify();
    }

    /// Handles clicking or pressing Enter on an item. `"Show more options"` swaps the popup
    /// in-place in 0 ms when the classic `IContextMenu` items are already loaded.
    fn try_activate_direct_submenu(
        &mut self,
        level: usize,
        idx: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        let SessionMode::Ready {
            menu_context,
            levels,
            ..
        } = &self.mode
        else {
            return false;
        };
        let is_explorer_item = matches!(
            menu_context.as_str(),
            "file" | "folder" | "drive" | "multi_file" | "multi_folder"
        );
        if !is_explorer_item || !crate::shell_menu::is_copy_path_submenu_enabled() {
            return false;
        }
        let Some(MenuEntry::Submenu { label, .. }) =
            levels.get(level).and_then(|l| l.items.get(idx))
        else {
            return false;
        };
        if !crate::shell_menu::is_copy_path_submenu_label(label) {
            return false;
        }
        self.activate_item(crate::shell_menu::CMD_COPY_PATH, cx);
        true
    }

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
                compact,
                quick_bar_icon_only,
                hotkey_hint_style,
                ..
            } = self;
            let SessionMode::Ready {
                menu_context,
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
            let metrics = MenuMetrics::for_style(*compact, *menu_theme)
                .with_quick_bar_icon_only(*compact, *quick_bar_icon_only);
            let show_keycaps = *hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
            let classic_ctx = if menu_context.is_empty() {
                "classic".to_string()
            } else if menu_context.starts_with("classic:") {
                menu_context.clone()
            } else {
                format!("classic:{menu_context}")
            };
            let raw_classic = classic;
            let ordered_classic = crate::config::apply_menu_layout_for_context(
                raw_classic.clone(),
                &self.profile,
                &classic_ctx,
                false,
            );
            *menu_context = classic_ctx;
            let ready_ver = self
                .ready_update_version
                .as_deref()
                .filter(|_| menu_context != "lynx_tray");
            let w_px = (estimate_width(
                &[],
                &ordered_classic,
                true,
                show_keycaps,
                *menu_theme,
                false,
                *quick_bar_icon_only,
                &self.profile.item_renames,
            )
            .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0))
                * scale)
                .ceil() as i32;
            let h_px = (estimate_height_for_mode(
                &[],
                &ordered_classic,
                max_menu_height(work, scale),
                metrics,
                self.edit_button_mode == crate::config::EditButtonMode::Always
                    && can_open_edit_mode(&raw_classic, &[], &self.profile),
                ready_ver.is_some(),
                false,
                false,
                *compact,
            ) * scale)
                .ceil() as i32;
            let (x, y, _) = place_rect(anchor.0, anchor.1, w_px, h_px, work, 0, Some(*flip));
            let images = build_level_images(icon_cache, &ordered_classic, cx);

            levels.clear();
            levels.push(OpenLevel {
                parent_row: None,
                submenu_label: None,
                raw_top_actions: Vec::new(),
                top_actions: Vec::new(),
                top_images: Vec::new(),
                raw_items: raw_classic,
                items: ordered_classic,
                edit_items: Vec::new(),
                images,
                backdrop: backdrop.clone(),
                highlighted: None,
                rect: (x, y, w_px, h_px),
                scale,
                work,
                version: next_ver,
            });
            *active_level = 0;
            (x, y, w_px, h_px, scale)
        };

        self.edit_mode = false;
        self.ctrl_held = false;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        self._hover_task = None;
        self.sync_edit_pill(cx);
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

    fn apply_submenu_children(
        &mut self,
        seq: u64,
        norm_label: &str,
        children: Vec<MenuEntry>,
        clear_lazy: bool,
        cx: &mut Context<Self>,
    ) {
        let mut children = children;
        if norm_label == "new" && !children.is_empty() {
            crate::shell_menu::append_quick_new_templates_if_enabled(&mut children);
        }
        if clear_lazy {
            self.lazy_submenus.remove(norm_label);
            self.lazy_requested.remove(norm_label);
        }
        let next_ver = self.next_panel_version();
        let menu_theme = self.menu_theme;
        let compact = self.compact;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let edit_mode = self.edit_mode;
        let mut updated_open_child: Option<(usize, i32, i32, i32, i32, f32)> = None;
        let rebuild_for_layout =
            (self.profile.has_layout_customizations() || children.is_empty())
                && self.drag_state.is_none();
        let mut updated_raw = false;
        let mut any_changed = false;
        {
            let Self {
                mode,
                icon_cache,
                profile,
                ..
            } = self;
            let SessionMode::Ready {
                seq: current_seq,
                levels,
                ..
            } = mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }
            fn replace_submenu_children(
                entries: &mut [MenuEntry],
                norm_label: &str,
                children: &[MenuEntry],
            ) -> bool {
                let mut changed = false;
                for entry in entries.iter_mut() {
                    if let MenuEntry::Submenu {
                        label,
                        children: existing,
                        ..
                    } = entry
                    {
                        if crate::shell_menu::normalize_label(label) == norm_label {
                            if existing.as_slice() != children {
                                *existing = children.to_vec();
                                changed = true;
                            }
                        } else if replace_submenu_children(existing, norm_label, children) {
                            changed = true;
                        }
                    }
                }
                changed
            }

            if rebuild_for_layout {
                for lvl in levels.iter_mut() {
                    updated_raw |= replace_submenu_children(&mut lvl.raw_items, norm_label, &children);
                }
            } else {
                for lvl in levels.iter_mut() {
                    let mut changed = replace_submenu_children(&mut lvl.raw_items, norm_label, &children);
                    changed |= replace_submenu_children(&mut lvl.items, norm_label, &children);
                    if changed {
                        lvl.images = build_level_images(icon_cache, &lvl.items, cx);
                        lvl.version = next_ver;
                        any_changed = true;
                    }
                }
                for (lvl_idx, child) in levels.iter_mut().enumerate().skip(1) {
                    if child
                        .submenu_label
                        .as_deref()
                        .is_some_and(|l| crate::shell_menu::normalize_label(l) == norm_label)
                    {
                        let children_changed = child.items != children;
                        if children_changed {
                            child.items = children;
                            child.images = build_level_images(icon_cache, &child.items, cx);
                            child.version = next_ver;
                            any_changed = true;
                        }
                        let metrics = MenuMetrics::for_style(compact, menu_theme)
                            .with_quick_bar_icon_only(compact, quick_bar_icon_only);
                        let w = (estimate_width(
                            &[],
                            &child.items,
                            false,
                            show_keycaps,
                            menu_theme,
                            edit_mode,
                            quick_bar_icon_only,
                            &profile.item_renames,
                        ) * child.scale)
                            .ceil() as i32;
                        let h = (estimate_height_for_mode(
                            &[],
                            &child.items,
                            max_menu_height(child.work, child.scale),
                            metrics,
                            false,
                            false,
                            false,
                            false,
                            compact,
                        ) * child.scale)
                            .ceil() as i32;
                        let (rx, ry, _) =
                            place_rect(child.rect.0, child.rect.1, w, h, child.work, 0, None);
                        let new_rect = (rx, ry, w, h);
                        if new_rect != child.rect {
                            child.rect = new_rect;
                            updated_open_child = Some((lvl_idx, rx, ry, w, h, child.scale));
                        }
                        break;
                    }
                }
            }
        }
        if updated_raw {
            self.rebuild_levels_from_raw(cx);
            return;
        }
        if any_changed || updated_open_child.is_some() {
            cx.notify();
        }
        if let Some((lvl, x, y, w, h, scale)) = updated_open_child {
            self.queue_show_panel(lvl, x, y, w, h, scale, false, cx);
        }
    }

    fn apply_folder_size_inline(
        &mut self,
        seq: u64,
        updates: Vec<MenuEntry>,
        cx: &mut Context<Self>,
    ) {
        if updates.is_empty() {
            return;
        }
        fn replace_matching_items(target: &mut [MenuEntry], updates: &[MenuEntry]) -> bool {
            let mut changed = false;
            for entry in target.iter_mut() {
                if let MenuEntry::Item { id, .. } = entry
                    && let Some(next) = updates.iter().find(|u| {
                        matches!(u, MenuEntry::Item { id: uid, .. } if uid == id)
                    })
                    && entry != next
                {
                    *entry = next.clone();
                    changed = true;
                }
            }
            changed
        }
        let next_ver = self.next_panel_version();
        let menu_theme = self.menu_theme;
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let edit_mode = self.edit_mode;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let rebuild_for_layout = self.profile.has_layout_customizations() && self.drag_state.is_none();
        let updated_raw;
        let mut reposition_root: Option<(i32, i32, i32, i32, f32)> = None;
        let mut changed = false;
        {
            let Self {
                mode,
                icon_cache,
                profile,
                ..
            } = self;
            let SessionMode::Ready {
                seq: current_seq,
                levels,
                anchor,
                ..
            } = mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }
            let Some(root) = levels.first_mut() else {
                return;
            };
            updated_raw = replace_matching_items(&mut root.raw_items, &updates);
            if !rebuild_for_layout {
                changed = replace_matching_items(&mut root.items, &updates) || updated_raw;
                if changed {
                    root.images = build_level_images(icon_cache, &root.items, cx);
                    root.version = next_ver;
                    let w = (estimate_width(
                        &root.top_actions,
                        &root.items,
                        true,
                        show_keycaps,
                        menu_theme,
                        edit_mode,
                        quick_bar_icon_only,
                        &profile.item_renames,
                    ) * root.scale)
                        .ceil() as i32;
                    if w > root.rect.2 {
                        let (rx, ry, _) =
                            place_rect(anchor.0, anchor.1, w, root.rect.3, root.work, 0, None);
                        root.rect = (rx, ry, w, root.rect.3);
                        reposition_root = Some((rx, ry, w, root.rect.3, root.scale));
                    }
                }
            }
        }
        if rebuild_for_layout && updated_raw {
            self.rebuild_levels_from_raw(cx);
            return;
        }
        if changed {
            cx.notify();
        }
        if let Some((x, y, w, h, scale)) = reposition_root {
            self.queue_show_panel(0, x, y, w, h, scale, false, cx);
        }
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
        if self.edit_mode || self.drag_state.is_some() {
            return;
        }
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
        if self.edit_mode || self.drag_state.is_some() {
            return;
        }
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

        // Keep an already-open submenu in place instead of rebuilding and replaying its appear animation.
        if !self.edit_mode
            && let SessionMode::Ready {
                levels,
                active_level,
                ..
            } = &mut self.mode
            && let Some(parent_label) = levels
                .get(parent_level)
                .and_then(|p| p.items.get(row_idx))
                .and_then(|e| match e {
                    MenuEntry::Submenu {
                        label,
                        disabled: false,
                        ..
                    } => Some(label.as_str()),
                    _ => None,
                })
            && levels.get(parent_level + 1).is_some_and(|existing| {
                existing.parent_row == Some(row_idx)
                    && existing.submenu_label.as_deref() == Some(parent_label)
            })
        {
            if focus_first_child {
                let child_level = parent_level + 1;
                let mut changed = *active_level != child_level;
                *active_level = child_level;
                if let Some(child) = levels.get_mut(child_level)
                    && child.highlighted.is_none()
                {
                    child.highlighted = first_selectable(&child.items);
                    changed |= child.highlighted.is_some();
                }
                if changed {
                    cx.notify();
                }
            }
            return;
        }

        // Hide an already-open sibling submenu before populating the next one so the new items
        // never paint inside the old sibling's window rect before `SetWindowPos` moves it.
        if let SessionMode::Ready { seq, levels, .. } = &mut self.mode
            && levels
                .get(parent_level + 1)
                .is_some_and(|existing| existing.parent_row != Some(row_idx))
        {
            let seq = *seq;
            let child_level = parent_level + 1;
            levels.truncate(child_level);
            self.hide_panels_from(child_level, cx);
            cx.notify();
            self._hover_task = Some(cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |coord, cx| {
                    if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                        coord.open_submenu_at(parent_level, row_idx, focus_first_child, cx);
                    }
                });
            }));
            return;
        }

        let scroll_y = self.panel_scroll_y(parent_level);
        let version = self.next_panel_version();

        let edit_mode = self.edit_mode;
        let (child_level, rect_to_show, hide_from) = {
            let Self {
                mode,
                icon_cache,
                backdrop,
                menu_theme,
                compact,
                quick_bar_icon_only,
                rtl,
                hotkey_hint_style,
                profile,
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
            if children.is_empty() && !edit_mode {
                return;
            }

            let metrics = MenuMetrics::for_style(*compact, *menu_theme)
                .with_quick_bar_icon_only(*compact, *quick_bar_icon_only);
            let parent_rect = parent.rect;
            let parent_scale = parent.scale;
            let parent_work = parent.work;
            let bar_at_bottom = parent_level == 0 && flip.flip_y;
            let visible_row_y = if edit_mode {
                let mut y = metrics.menu_pad_y;
                if !bar_at_bottom && !parent.top_actions.is_empty() {
                    y += top_bar_total_height(&parent.top_actions, metrics) + metrics.row_gap;
                }
                let edit_idx = parent
                    .items
                    .iter()
                    .take(row_idx)
                    .filter(|e| !matches!(e, MenuEntry::Separator))
                    .count();
                y + edit_idx as f32 * (metrics.row_height + metrics.row_gap) + scroll_y
            } else {
                row_logical_y(
                    &parent.top_actions,
                    &parent.items,
                    row_idx,
                    metrics,
                    bar_at_bottom,
                ) + scroll_y
            }
            .max(0.0);
            let row_top_px = parent_rect.1 + (visible_row_y * parent_scale).round() as i32;

            let show_keycaps = *hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
            let child_w = (estimate_width(
                &[],
                &children,
                false,
                show_keycaps,
                *menu_theme,
                edit_mode,
                *quick_bar_icon_only,
                &profile.item_renames,
            ) * parent_scale)
                .ceil() as i32;
            let child_h = (estimate_height_for_mode(
                &[],
                &children,
                max_menu_height(parent_work, parent_scale),
                metrics,
                false,
                false,
                edit_mode,
                false,
                *compact,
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
            let highlighted = if focus_first_child && !edit_mode {
                first_selectable(&children)
            } else {
                None
            };

            let had_deeper = levels.len() > child_level + 1;
            let images = build_level_images(icon_cache, &children, cx);
            let edit_items = if edit_mode {
                build_edit_rows(&children, &images, profile)
            } else {
                Vec::new()
            };
            let child_backdrop = if let Some(style) =
                crate::liquid_glass::GlassStyle::from_menu_theme(*menu_theme)
            {
                let (_, full_bounds, _) = monitor_bounds_and_scale(x, y);
                if let Some(existing) = backdrop.as_ref()
                    && existing.covers_panel((x, y, child_w, child_h), style, parent_scale, full_bounds)
                {
                    Some(existing.clone())
                } else {
                    crate::liquid_glass::ScreenBackdrop::capture_for_panel(
                        (x, y, child_w, child_h),
                        style,
                        parent_scale,
                        full_bounds,
                        false,
                    )
                    .or_else(|| backdrop.clone())
                }
            } else {
                None
            };
            levels.truncate(child_level);
            levels.push(OpenLevel {
                parent_row: Some(row_idx),
                submenu_label: Some(label),
                raw_top_actions: Vec::new(),
                top_actions: Vec::new(),
                top_images: Vec::new(),
                raw_items: Vec::new(),
                items: children,
                edit_items,
                images,
                backdrop: child_backdrop,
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
        // If this submenu was deferred as slow, trigger its lazy load on first open.
        if let SessionMode::Ready { seq, levels, .. } = &self.mode
            && let Some(label) = levels
                .get(child_level)
                .and_then(|l| l.submenu_label.as_deref())
        {
            let norm = crate::shell_menu::normalize_label(label);
            if self.lazy_submenus.contains(&norm) && self.lazy_requested.insert(norm.clone()) {
                let seq = *seq;
                if let Some(cb) = self.on_fill_submenu.clone() {
                    cb(seq, norm, cx);
                }
            }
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
        if self.drag_state.as_ref().is_some_and(|d| d.source_level >= from_level) {
            self.drag_state = None;
            self._drag_task = None;
            self._hold_drag_task = None;
            self._drag_open_task = None;
            self.drag_open_target = None;
        }
        if self.renaming_item.as_ref().is_some_and(|(lvl, _, _)| *lvl >= from_level) {
            self.renaming_item = None;
        }
        self.hide_panels_from(from_level, cx);
        cx.notify();
    }

    fn finish(&mut self, id: u32, cx: &mut Context<Self>) {
        let reply = self.reply.take();
        self._hover_task = None;
        self._blur_task = None;
        self.backdrop = None;
        self.edit_mode = false;
        self.ctrl_held = false;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        GRIP_HOVERED.store(false, Ordering::Release);
        set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
        let owner_hwnd_raw = std::mem::take(&mut self.owner_hwnd);
        let was_activating = !NO_ACTIVATE_POPUP.swap(false, Ordering::AcqRel);
        let is_internal_ui = matches!(
            id,
            CMD_CHANGE_EXT | CMD_GOTO_ADD_CURRENT | CMD_GOTO_PIN_TOGGLE | CMD_GOTO_MANAGE
        );
        let grant_foreground = id != 0 && was_activating;
        let restore_owner = grant_foreground && !is_internal_ui && owner_hwnd_raw != 0;
        crate::taskbar_menu::set_global_dismiss(false);
        self.mode = SessionMode::Hidden;
        crate::taskbar_menu::set_popup_open(false);
        cx.notify();

        let edit_pill_hwnd = self
            .edit_pill
            .as_ref()
            .map(|(_, hwnd_raw)| *hwnd_raw)
            .filter(|&hwnd_raw| hwnd_raw != 0);
        let panels: Vec<(
            isize,
            WindowHandle<MenuPanelView>,
            Arc<AtomicU64>,
            Arc<AtomicU64>,
            u64,
        )> = self
            .panels
            .iter()
            .flatten()
            .filter(|slot| slot.hwnd_raw != 0)
            .map(|slot| {
                crate::liquid_glass::clear_panel_glass_layer(slot.hwnd_raw);
                let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
                slot.pending_uncloak.store(0, Ordering::Release);
                (
                    slot.hwnd_raw,
                    slot.handle,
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

        cx.spawn(async move |_, cx| {
            if grant_foreground {
                // Hand foreground permission back before hiding so dialogs opened by Explorer or
                // `--shell-host` (e.g. Empty Recycle Bin confirmation) come to the front instead of
                // flashing behind another open window.
                unsafe {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                }
                if restore_owner {
                    let owner = HWND(owner_hwnd_raw as *mut _);
                    let root = unsafe { GetAncestor(owner, GA_ROOT) };
                    let target = if root.is_invalid() { owner } else { root };
                    if unsafe { IsWindow(Some(target)) }.as_bool() {
                        unsafe {
                            let _ = SetForegroundWindow(target);
                        }
                    }
                }
            }
            if let Some(hwnd_raw) = edit_pill_hwnd {
                unsafe {
                    let _ = ShowWindow(HWND(hwnd_raw as *mut _), SW_HIDE);
                }
            }
            for (hwnd_raw, handle, win_gen, pending_uncloak, generation) in panels {
                if win_gen.load(Ordering::Acquire) == generation {
                    pending_uncloak.store(0, Ordering::Release);
                    let hwnd = HWND(hwnd_raw as *mut _);
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    set_cloaked(hwnd, false);
                    let _ = handle.update(cx, |_, window, cx| {
                        clear_window_hover(window, cx);
                    });
                }
            }
            drop(guard);
        })
        .detach();
    }

    fn hide_panels_from(&self, from_level: usize, cx: &Context<Self>) {
        if from_level == 0 {
            self.sync_edit_pill(cx);
        }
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
        let level_backdrop = match &self.mode {
            SessionMode::Ready { levels, .. } => levels
                .get(level)
                .and_then(|lvl| lvl.backdrop.as_ref())
                .or(self.backdrop.as_ref()),
            SessionMode::Hidden => self.backdrop.as_ref(),
        };
        sync_panel_glass_layer(
            hwnd_raw,
            level_backdrop,
            self.menu_theme,
            self.adapt_accent,
            self.accent_palette,
            self.menu_opacity,
            (x, y, width_px, height_px),
            scale,
            cx,
        );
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
                let no_activate = NO_ACTIVATE_POPUP.load(Ordering::Acquire);
                let cur_ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
                let desired_ex = if no_activate {
                    cur_ex | WS_EX_NOACTIVATE.0 as isize
                } else {
                    cur_ex & !(WS_EX_NOACTIVATE.0 as isize)
                };
                if desired_ex != cur_ex {
                    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired_ex) };
                }
                let (nc_w, nc_h) = nc_frame_size(hwnd);
                let flags = if activate {
                    SWP_SHOWWINDOW
                } else {
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                };
                let was_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
                let was_pending_uncloak = pending_uncloak.load(Ordering::Acquire) != 0;
                let needs_paint =
                    target_version != 0 && rendered_version.load(Ordering::Acquire) < target_version;
                // Only cloak hidden windows transitioning to visible; cloaking an already-visible
                // submenu during live updates blinks it off and back on.
                let needs_cloak = needs_paint && !was_visible;
                let needs_uncloak = needs_cloak || was_pending_uncloak;
                if needs_cloak {
                    set_cloaked(hwnd, true);
                }
                if !is_transparent && (!was_visible || activate) {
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
                    // `SetWindowPos(SWP_SHOWWINDOW)` delivers `WM_SHOWWINDOW` -> synchronous draw.
                    if rendered_version.load(Ordering::Acquire) < target_version {
                        unsafe {
                            let _ = RedrawWindow(
                                Some(hwnd),
                                None,
                                None,
                                RDW_INVALIDATE | RDW_UPDATENOW,
                            );
                        }
                    }
                    if rendered_version.load(Ordering::Acquire) >= target_version {
                        pending_uncloak.store(0, Ordering::Release);
                        if activate {
                            activate_hwnd(hwnd);
                        }
                        if !is_transparent && (!was_visible || activate) {
                            keep_backdrop_active(hwnd);
                        }
                        if needs_uncloak {
                            set_cloaked(hwnd, false);
                        }
                    } else if needs_uncloak {
                        pending_activate.store(activate, Ordering::Release);
                        pending_uncloak.store(generation, Ordering::Release);
                    } else if activate {
                        activate_hwnd(hwnd);
                    }
                } else {
                    if activate {
                        activate_hwnd(hwnd);
                    }
                    if !is_transparent && (!was_visible || activate) {
                        keep_backdrop_active(hwnd);
                    }
                    if needs_uncloak {
                        pending_uncloak.store(0, Ordering::Release);
                        set_cloaked(hwnd, false);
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
        crate::liquid_glass::clear_panel_glass_layer(hwnd_raw);
        let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        slot.pending_uncloak.store(0, Ordering::Release);
        let handle = slot.handle;
        let win_gen = Arc::clone(&slot.win_gen);
        let pending_uncloak = Arc::clone(&slot.pending_uncloak);
        cx.spawn(async move |_, cx| {
            if win_gen.load(Ordering::Acquire) != generation {
                return;
            }
            pending_uncloak.store(0, Ordering::Release);
            let hwnd = HWND(hwnd_raw as *mut _);
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            set_cloaked(hwnd, false);
            let _ = handle.update(cx, |_, window, cx| {
                clear_window_hover(window, cx);
            });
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

    fn persist_profile(&self, cx: &mut App) {
        if let Some(cb) = self.on_profile_changed.clone() {
            cb(self.profile.clone(), cx);
        }
    }

    fn rebuild_levels_from_raw(&mut self, cx: &mut Context<Self>) {
        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let edit_mode = self.edit_mode;
        let creating_submenu = self.creating_submenu;
        let edit_button_mode = self.edit_button_mode;
        let compact = self.compact;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let menu_theme = self.menu_theme;
        let ready_update_version = self.ready_update_version.clone();
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let profile = self.profile.clone();

        let mut to_show: Vec<(usize, i32, i32, i32, i32, f32)> = Vec::new();
        let mut hide_from: Option<usize> = None;
        {
            let Self {
                mode,
                icon_cache,
                ..
            } = self;
            let SessionMode::Ready {
                menu_context,
                anchor,
                flip,
                levels,
                active_level,
                ..
            } = mode
            else {
                return;
            };
            let Some(raw_root) = levels.first().map(|r| r.raw_items.clone()) else {
                return;
            };
            let laid_out = crate::config::apply_menu_layout_for_context(
                raw_root,
                &profile,
                menu_context,
                edit_mode,
            );

            // Walk down open levels and re-sync each one from the rebuilt tree.
            let mut cur_items = laid_out;
            let mut keep_len = levels.len();
            for lvl in 0..levels.len() {
                if lvl > 0 {
                    let Some(open_lbl) = levels[lvl].submenu_label.clone() else {
                        keep_len = lvl;
                        break;
                    };
                    let found = levels[lvl - 1].items.iter().enumerate().find_map(|(i, e)| {
                        if let MenuEntry::Submenu {
                            label, children, ..
                        } = e
                            && label.eq_ignore_ascii_case(&open_lbl)
                        {
                            Some((i, children.clone()))
                        } else {
                            None
                        }
                    });
                    match found {
                        Some((new_parent_row, children)) if edit_mode || !children.is_empty() => {
                            levels[lvl].parent_row = Some(new_parent_row);
                            cur_items = children;
                        }
                        _ => {
                            keep_len = lvl;
                            break;
                        }
                    }
                }

                let panel = &mut levels[lvl];
                let is_root = lvl == 0;
                if is_root {
                    let top_actions =
                        visible_top_actions(&panel.raw_top_actions, &profile, edit_mode);
                    panel.top_images = build_top_images(icon_cache, &top_actions, cx);
                    panel.top_actions = top_actions;
                }
                let images = build_level_images(icon_cache, &cur_items, cx);
                let edit_items = if edit_mode {
                    build_edit_rows(&cur_items, &images, &profile)
                } else {
                    Vec::new()
                };
                let show_footer = is_root
                    && (edit_mode
                        || (edit_button_mode == crate::config::EditButtonMode::Always
                            && can_open_edit_mode(
                                &panel.raw_items,
                                &panel.raw_top_actions,
                                &profile,
                            )));
                let ready_ver = ready_update_version
                    .as_deref()
                    .filter(|_| is_root && !edit_mode && menu_context != "lynx_tray");
                let new_w = (estimate_width(
                    &panel.top_actions,
                    &cur_items,
                    is_root,
                    show_keycaps,
                    menu_theme,
                    edit_mode,
                    quick_bar_icon_only,
                    &profile.item_renames,
                )
                .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0))
                    * panel.scale)
                    .ceil() as i32;
                let new_h = (estimate_height_for_mode(
                    &panel.top_actions,
                    &cur_items,
                    max_menu_height(panel.work, panel.scale),
                    metrics,
                    show_footer,
                    ready_ver.is_some(),
                    edit_mode,
                    is_root && creating_submenu,
                    compact,
                ) * panel.scale)
                    .ceil() as i32;
                let (rx, ry) = if is_root {
                    let (x, y, _) =
                        place_rect(anchor.0, anchor.1, new_w, new_h, panel.work, 0, Some(*flip));
                    (x, y)
                } else {
                    let max_x = (panel.work.right - new_w).max(panel.work.left);
                    let max_y = (panel.work.bottom - new_h).max(panel.work.top);
                    (
                        panel.rect.0.clamp(panel.work.left, max_x),
                        panel.rect.1.clamp(panel.work.top, max_y),
                    )
                };
                let new_rect = (rx, ry, new_w, new_h);
                if new_rect != panel.rect {
                    panel.rect = new_rect;
                    to_show.push((lvl, rx, ry, new_w, new_h, panel.scale));
                }
                panel.items = cur_items.clone();
                panel.images = images;
                panel.edit_items = edit_items;
                panel.highlighted = None;
            }
            if keep_len < levels.len() {
                levels.truncate(keep_len);
                *active_level = (*active_level).min(keep_len.saturating_sub(1));
                hide_from = Some(keep_len);
            }
        }

        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        for (lvl, x, y, w, h, s) in to_show {
            self.queue_show_panel(lvl, x, y, w, h, s, false, cx);
        }
        cx.notify();
    }

    fn set_ctrl_held(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.ctrl_held == held {
            return;
        }
        self.ctrl_held = held;
        if self.edit_button_mode == crate::config::EditButtonMode::HoldCtrl && !self.edit_mode {
            self.sync_edit_pill(cx);
            cx.notify();
        }
    }

    fn toggle_edit_mode(&mut self, cx: &mut Context<Self>) {
        if !self.edit_mode {
            if self.edit_button_mode == crate::config::EditButtonMode::Disabled {
                return;
            }
            let can_open = match &self.mode {
                SessionMode::Ready { levels, .. } => levels.first().is_some_and(|r| {
                    can_open_edit_mode(&r.raw_items, &r.raw_top_actions, &self.profile)
                }),
                _ => false,
            };
            if !can_open {
                return;
            }
        }
        self._hover_task = None;
        self.edit_mode = !self.edit_mode;
        self.ctrl_held = false;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        if !self.edit_mode {
            GRIP_HOVERED.store(false, Ordering::Release);
            set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
        }
        self.sync_edit_pill(cx);
        self.rebuild_levels_from_raw(cx);
    }

    fn set_creating_submenu(&mut self, creating: bool, cx: &mut Context<Self>) {
        if self.creating_submenu == creating {
            return;
        }
        self.creating_submenu = creating;
        if creating {
            self.renaming_item = None;
        }
        self.rebuild_levels_from_raw(cx);
    }

    fn start_rename_item(
        &mut self,
        level: usize,
        uid: u64,
        orig_label: String,
        cx: &mut Context<Self>,
    ) {
        if !self.edit_mode || orig_label.trim().is_empty() {
            return;
        }
        let was_creating = std::mem::replace(&mut self.creating_submenu, false);
        self.renaming_item = Some((level, uid, orig_label));
        if was_creating {
            self.rebuild_levels_from_raw(cx);
        } else {
            cx.notify();
        }
    }

    fn cancel_rename_item(&mut self, cx: &mut Context<Self>) {
        if self.renaming_item.take().is_some() {
            cx.notify();
        }
    }

    fn commit_rename_item(
        &mut self,
        orig_label: String,
        new_label: String,
        cx: &mut Context<Self>,
    ) {
        self.renaming_item = None;
        if self.profile.set_item_rename(&orig_label, &new_label) {
            self.persist_profile(cx);
            self.rebuild_levels_from_raw(cx);
        } else {
            cx.notify();
        }
    }

    fn create_custom_submenu(&mut self, raw_name: String, cx: &mut Context<Self>) {
        let label = raw_name.trim().to_string();
        if label.is_empty() {
            self.creating_submenu = false;
            self.rebuild_levels_from_raw(cx);
            return;
        }
        let norm = crate::config::normalize_item_key(&label);
        let already_exists = self.profile.custom_submenus.iter().any(|s| {
            crate::config::normalize_item_key(&s.parent).is_empty()
                && crate::config::normalize_item_key(&s.label) == norm
        });
        if !already_exists {
            self.profile.custom_submenus.push(crate::config::CustomSubmenu {
                label: label.clone(),
                parent: String::new(),
            });
            self.persist_profile(cx);
        }
        self.creating_submenu = false;
        self.rebuild_levels_from_raw(cx);

        // Auto-open the new custom submenu beside root so items can be dragged straight into it.
        let new_row = match &self.mode {
            SessionMode::Ready { levels, .. } => levels.first().and_then(|root| {
                root.items.iter().position(|e| {
                    matches!(e, MenuEntry::Submenu { label: l, .. } if crate::config::normalize_item_key(l) == norm)
                })
            }),
            _ => None,
        };
        if let Some(row_idx) = new_row {
            self.open_submenu_at(0, row_idx, false, cx);
        }
    }

    fn toggle_hidden_item(&mut self, label: String, cx: &mut Context<Self>) {
        if label.trim().is_empty() {
            return;
        }
        self.profile.toggle_hidden_item(&label);
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    fn delete_custom_submenu(&mut self, level: usize, label: String, cx: &mut Context<Self>) {
        let parent_path = match &self.mode {
            SessionMode::Ready { levels, .. } => submenu_path_key(levels, level).unwrap_or_default(),
            _ => return,
        };
        let sub_path = crate::config::join_menu_path(&parent_path, &label);
        let p_norm = crate::config::normalize_item_key(&parent_path);
        let l_norm = crate::config::normalize_item_key(&label);
        self.profile.custom_submenus.retain(|s| {
            !(crate::config::normalize_item_key(&s.parent) == p_norm
                && crate::config::normalize_item_key(&s.label) == l_norm)
        });
        // Return any items that were moved inside the deleted submenu back to its parent.
        for dest in self.profile.item_moves.values_mut() {
            if crate::config::is_same_or_descendant_path(&sub_path, dest) {
                *dest = parent_path.clone();
            }
        }
        self.profile
            .submenu_orders
            .retain(|k, _| !crate::config::is_same_or_descendant_path(&sub_path, k));
        let still_used = self
            .profile
            .custom_submenus
            .iter()
            .any(|s| crate::config::normalize_item_key(&s.label) == l_norm);
        if !still_used {
            self.profile.item_renames.remove(&l_norm);
        }
        self.renaming_item = None;
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    fn reset_layout(&mut self, cx: &mut Context<Self>) {
        if !self.profile.has_layout_customizations() {
            return;
        }
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.profile.clear_layout();
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    fn toggle_submenu_in_edit(&mut self, parent_level: usize, uid: u64, cx: &mut Context<Self>) {
        let action = match &self.mode {
            SessionMode::Ready { levels, .. } => {
                let Some(parent) = levels.get(parent_level) else {
                    return;
                };
                let Some(row) = parent.edit_items.iter().find(|r| r.uid == uid) else {
                    return;
                };
                if !row.is_submenu {
                    return;
                }
                let already_open = levels
                    .get(parent_level + 1)
                    .and_then(|c| c.submenu_label.as_deref())
                    .is_some_and(|l| l.eq_ignore_ascii_case(&row.label));
                let item_idx = parent
                    .items
                    .iter()
                    .position(|e| entry_label(e).is_some_and(|l| l == row.label));
                Some((already_open, item_idx))
            }
            _ => None,
        };
        match action {
            Some((true, _)) => self.close_levels_from(parent_level + 1, cx),
            Some((false, Some(idx))) => self.open_submenu_at(parent_level, idx, false, cx),
            _ => {}
        }
    }

    fn begin_hold_drag(&mut self, level: usize, item_idx: usize, cx: &mut Context<Self>) {
        self.last_drag_end = None;
        self._hold_drag_task = None;
        if self.edit_mode
            || self.edit_button_mode == crate::config::EditButtonMode::Disabled
            || self.drag_state.is_some()
        {
            return;
        }
        let seq = match &self.mode {
            SessionMode::Ready { seq, levels, .. } => {
                let Some(panel) = levels.get(level) else {
                    return;
                };
                let selectable = match panel.items.get(item_idx) {
                    Some(MenuEntry::Item { disabled: false, .. }) => true,
                    Some(MenuEntry::Submenu {
                        disabled: false,
                        children,
                        ..
                    }) => !children.is_empty(),
                    _ => false,
                };
                if !selectable {
                    return;
                }
                let item_count = panel
                    .items
                    .iter()
                    .filter(|e| !matches!(e, MenuEntry::Separator))
                    .count();
                if item_count < 2 && levels.len() < 2 {
                    return;
                }
                *seq
            }
            _ => return,
        };
        // Avoid popping a submenu open while the user is pressing and holding to grab it.
        self._hover_task = None;
        let mut start_pt = POINT::default();
        let _ = unsafe { GetCursorPos(&raw mut start_pt) };
        let start = (start_pt.x, start_pt.y);

        self._hold_drag_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(HOLD_DRAG_DELAY_MS))
                .await;
            let left_down =
                (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;
            if !left_down {
                return;
            }
            let mut pt = POINT::default();
            let _ = unsafe { GetCursorPos(&raw mut pt) };
            let dx = (pt.x - start.0) as f32;
            let dy = (pt.y - start.1) as f32;
            if (dx * dx + dy * dy).sqrt() > HOLD_DRAG_CANCEL_PX {
                return;
            }
            let _ = this.update(cx, |coord, cx| {
                if !coord.edit_mode
                    && coord.drag_state.is_none()
                    && matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq)
                {
                    coord.start_quick_drag(level, item_idx, start, cx);
                }
            });
        }));
    }

    fn cancel_hold_drag(&mut self) {
        self._hold_drag_task = None;
    }

    fn should_suppress_click(&self) -> bool {
        self.drag_state.is_some()
            || self
                .last_drag_end
                .is_some_and(|at| at.elapsed() < Duration::from_millis(CLICK_SUPPRESS_MS))
    }

    fn start_quick_drag(
        &mut self,
        level: usize,
        item_idx: usize,
        start_screen: (i32, i32),
        cx: &mut Context<Self>,
    ) {
        self._hold_drag_task = None;
        self._hover_task = None;
        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let (slot, close_child) = match &mut self.mode {
            SessionMode::Ready { flip, levels, .. } => {
                let Some(panel) = levels.get_mut(level) else {
                    return;
                };
                panel.highlighted = None;
                let bar_at_bottom = level == 0 && flip.flip_y;
                let (slots, _) = normal_row_slots(
                    &panel.top_actions,
                    &panel.items,
                    metrics,
                    bar_at_bottom,
                    self.menu_theme,
                    self.compact,
                );
                let Some(slot) = slots.into_iter().find(|s| s.item_idx == item_idx) else {
                    return;
                };
                let close_child = slot.is_submenu
                    && levels
                        .get(level + 1)
                        .is_some_and(|child| child.parent_row == Some(item_idx));
                (slot, close_child)
            }
            _ => return,
        };
        if close_child {
            self.close_levels_from(level + 1, cx);
        }
        let mut pt = POINT::default();
        let _ = unsafe { GetCursorPos(&raw mut pt) };
        self.last_released = None;
        self.drag_state = Some(DragReorderState {
            source_level: level,
            uid: slot.item_idx as u64,
            key: slot.key,
            is_submenu: slot.is_submenu,
            current_idx: slot.logical_idx,
            start_screen,
            current_screen: (pt.x, pt.y),
            origin_slot_y: slot.y,
            moved: false,
            target_level: level,
            insert_idx: slot.logical_idx,
            drop_into_submenu: None,
        });
        set_grab_cursor_mode(GRAB_CURSOR_CLOSED);
        cx.notify();
        self.spawn_drag_poll_task(cx);
    }

    fn spawn_drag_poll_task(&mut self, cx: &mut Context<Self>) {
        // Poll physical screen cursor only while dragging so cross-HWND drags work flawlessly.
        self._drag_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let left_down =
                    (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;
                let mut pt = POINT::default();
                let _ = unsafe { GetCursorPos(&raw mut pt) };
                let keep_going = this
                    .update(cx, |coord, cx| {
                        if coord.drag_state.is_none() {
                            return false;
                        }
                        if !left_down {
                            coord.end_drag_reorder(cx);
                            return false;
                        }
                        coord.update_drag_screen_pos(pt.x, pt.y, cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    fn start_drag_reorder(&mut self, level: usize, uid: u64, cx: &mut Context<Self>) {
        if !self.edit_mode {
            return;
        }
        self._hold_drag_task = None;
        self.renaming_item = None;
        let (idx, stride, key, is_submenu) = match &self.mode {
            SessionMode::Ready { levels, .. } => {
                let metrics = MenuMetrics::for_style(self.compact, self.menu_theme);
                let Some(panel) = levels.get(level) else {
                    return;
                };
                let Some(idx) = panel.edit_items.iter().position(|r| r.uid == uid) else {
                    return;
                };
                let row = &panel.edit_items[idx];
                (idx, metrics.row_height + metrics.row_gap, row.key.clone(), row.is_submenu)
            }
            _ => return,
        };
        let mut pt = POINT::default();
        let _ = unsafe { GetCursorPos(&raw mut pt) };
        self.last_released = None;
        self.drag_state = Some(DragReorderState {
            source_level: level,
            uid,
            key,
            is_submenu,
            current_idx: idx,
            start_screen: (pt.x, pt.y),
            current_screen: (pt.x, pt.y),
            origin_slot_y: idx as f32 * stride,
            moved: false,
            target_level: level,
            insert_idx: idx,
            drop_into_submenu: None,
        });
        set_grab_cursor_mode(GRAB_CURSOR_CLOSED);
        cx.notify();
        self.spawn_drag_poll_task(cx);
    }

    fn update_drag_screen_pos(&mut self, sx: i32, sy: i32, cx: &mut Context<Self>) {
        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let stride = metrics.row_height + metrics.row_gap;
        let edit_mode = self.edit_mode;
        let menu_theme = self.menu_theme;
        let compact = self.compact;
        let target_level = {
            let Some(drag) = self.drag_state.as_mut() else {
                return;
            };
            if drag.current_screen == (sx, sy) {
                return;
            }
            drag.current_screen = (sx, sy);
            let dx = (sx - drag.start_screen.0) as f32;
            let dy = (sy - drag.start_screen.1) as f32;
            if !drag.moved && (dx * dx + dy * dy).sqrt() >= DRAG_THRESHOLD_PX {
                drag.moved = true;
            }
            if !drag.moved {
                return;
            }
            let SessionMode::Ready { levels, .. } = &self.mode else {
                return;
            };
            // Determine which open panel is under the screen cursor (topmost first).
            levels
                .iter()
                .enumerate()
                .rev()
                .find_map(|(lvl, panel)| {
                    let (x, y, w, h) = panel.rect;
                    (sx >= x && sx <= x + w && sy >= y && sy <= y + h).then_some(lvl)
                })
                .unwrap_or(drag.source_level)
        };
        let scroll_y = self.panel_scroll_y(target_level);
        let Some(drag) = self.drag_state.as_mut() else {
            return;
        };

        let SessionMode::Ready { seq, flip, levels, .. } = &mut self.mode else {
            return;
        };
        let seq = *seq;
        drag.target_level = target_level;

        let drag_sub_path = drag.is_submenu.then(|| {
            let parent = submenu_path_key(levels, drag.source_level).unwrap_or_default();
            crate::config::join_menu_path(&parent, &drag.key)
        });

        let panel_rect = levels[target_level].rect;
        let panel_scale = levels[target_level].scale;
        let bar_at_bottom = target_level == 0 && flip.flip_y;

        if !edit_mode {
            let local_y = (sy - panel_rect.1) as f32 / panel_scale - scroll_y;
            let (slots, _) = normal_row_slots(
                &levels[target_level].top_actions,
                &levels[target_level].items,
                metrics,
                bar_at_bottom,
                menu_theme,
                compact,
            );
            let mut drop_into: Option<(usize, String)> = None;
            let mut spring_open_row: Option<(usize, usize)> = None;
            let parent_path = submenu_path_key(levels, target_level).unwrap_or_default();
            for slot in &slots {
                if !slot.is_submenu {
                    continue;
                }
                let is_self =
                    target_level == drag.source_level && slot.item_idx as u64 == drag.uid;
                if is_self {
                    continue;
                }
                if local_y >= slot.y + slot.h * 0.20 && local_y <= slot.y + slot.h * 0.80 {
                    let cand_path = crate::config::join_menu_path(&parent_path, &slot.key);
                    if crate::config::can_move_item(drag_sub_path.as_deref(), &cand_path) {
                        drop_into = Some((target_level, cand_path));
                        let already_open = levels
                            .get(target_level + 1)
                            .is_some_and(|c| c.parent_row == Some(slot.item_idx));
                        if !already_open && target_level + 1 < MAX_LEVELS {
                            spring_open_row = Some((target_level, slot.item_idx));
                        }
                    }
                    break;
                }
            }
            drag.drop_into_submenu = drop_into;
            drag.insert_idx = insert_slot_from_y(&slots, local_y);
            if spring_open_row != self.drag_open_target {
                self._drag_open_task = None;
                self.drag_open_target = spring_open_row;
                if let Some((lvl, row_idx)) = spring_open_row {
                    self._drag_open_task = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(DRAG_SUBMENU_OPEN_DELAY_MS))
                            .await;
                        let _ = this.update(cx, |coord, cx| {
                            if !coord.edit_mode
                                && coord.drag_state.is_some()
                                && coord.drag_open_target == Some((lvl, row_idx))
                                && matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq)
                            {
                                coord.open_submenu_at(lvl, row_idx, false, cx);
                            }
                        });
                    }));
                }
            }
            cx.notify();
            return;
        }

        let list_top_logical = metrics.menu_pad_y
            + if !bar_at_bottom && !levels[target_level].top_actions.is_empty() {
                top_bar_total_height(&levels[target_level].top_actions, metrics) + metrics.row_gap
            } else {
                0.0
            };
        let local_y = (sy - panel_rect.1) as f32 / panel_scale - list_top_logical;
        let target_len = levels[target_level].edit_items.len();

        // Check if hovering a submenu row (middle 60% = drop-INTO target; near edge waits so
        // same-panel swaps don't push the submenu away before the cursor reaches its middle).
        let mut drop_into: Option<(usize, String)> = None;
        let mut block_submenu_swap = false;
        if target_len > 0 && local_y >= 0.0 {
            let hover_idx = ((local_y / stride).floor() as isize).clamp(0, target_len as isize - 1)
                as usize;
            let in_row_y = local_y - hover_idx as f32 * stride;
            let in_middle =
                in_row_y >= metrics.row_height * 0.20 && in_row_y <= metrics.row_height * 0.80;
            let row = &levels[target_level].edit_items[hover_idx];
            let is_self = target_level == drag.source_level && row.uid == drag.uid;
            if row.is_submenu && !is_self {
                let parent_path = submenu_path_key(levels, target_level).unwrap_or_default();
                let cand_path = crate::config::join_menu_path(&parent_path, &row.key);
                if crate::config::can_move_item(drag_sub_path.as_deref(), &cand_path) {
                    if in_middle {
                        drop_into = Some((target_level, cand_path));
                    } else if target_level == drag.source_level {
                        // Entering near edge of a submenu: hold position instead of swapping early.
                        // Only swap past once the cursor crosses the far 20% edge.
                        let entering_near = (drag.current_idx < hover_idx
                            && in_row_y < metrics.row_height * 0.20)
                            || (drag.current_idx > hover_idx
                                && in_row_y > metrics.row_height * 0.80);
                        if entering_near {
                            block_submenu_swap = true;
                        }
                    }
                }
            }
        }
        drag.drop_into_submenu = drop_into;

        if target_level == drag.source_level {
            // Same-panel reorder (pause swaps while hovering/entering a submenu drop target).
            if drag.drop_into_submenu.is_none() && !block_submenu_swap && target_len >= 2 {
                let hover_idx = ((local_y / stride).floor() as isize)
                    .clamp(0, target_len as isize - 1) as usize;
                let max_y = edit_list_height(target_len, metrics) - metrics.row_height + 4.0;
                let drag_dy_logical = (sy - drag.start_screen.1) as f32 / panel_scale;
                let visual_y = (drag.origin_slot_y + drag_dy_logical).clamp(-4.0, max_y);
                let center_y = visual_y + metrics.row_height * 0.5;
                let mut desired_idx =
                    ((center_y / stride).floor() as isize).clamp(0, target_len as isize - 1)
                        as usize;
                // Don't swap across a submenu row while the cursor hasn't crossed past it yet.
                if desired_idx != drag.current_idx && desired_idx == hover_idx {
                    let hrow = &levels[target_level].edit_items[hover_idx];
                    if hrow.is_submenu && hrow.uid != drag.uid {
                        let in_row_y = local_y - hover_idx as f32 * stride;
                        let past_far = (drag.current_idx < hover_idx
                            && in_row_y > metrics.row_height * 0.80)
                            || (drag.current_idx > hover_idx
                                && in_row_y < metrics.row_height * 0.20);
                        if !past_far {
                            desired_idx = drag.current_idx;
                        }
                    }
                }
                if desired_idx != drag.current_idx {
                    let row = levels[target_level].edit_items.remove(drag.current_idx);
                    levels[target_level].edit_items.insert(desired_idx, row);
                    drag.current_idx = desired_idx;
                }
            }
            drag.insert_idx = drag.current_idx;
        } else {
            // Cross-panel drop insertion slot preview.
            drag.insert_idx = if local_y <= 0.0 {
                0
            } else {
                ((local_y / stride).round() as usize).min(target_len)
            };
        }
        cx.notify();
    }

    fn end_drag_reorder(&mut self, cx: &mut Context<Self>) {
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        let Some(drag) = self.drag_state.take() else {
            return;
        };
        if !self.edit_mode {
            self.last_drag_end = Some(Instant::now());
        }
        set_grab_cursor_mode(if self.edit_mode && GRIP_HOVERED.load(Ordering::Acquire) {
            GRAB_CURSOR_OPEN
        } else {
            GRAB_CURSOR_DEFAULT
        });

        // Click (no drag) on a submenu row toggles that submenu open/closed in Edit Mode.
        if self.edit_mode && !drag.moved && drag.is_submenu {
            self.toggle_submenu_in_edit(drag.source_level, drag.uid, cx);
            return;
        }
        if !drag.moved {
            cx.notify();
            return;
        }

        let (src_parent, menu_context) = match &self.mode {
            SessionMode::Ready {
                levels,
                menu_context,
                ..
            } => (
                submenu_path_key(levels, drag.source_level).unwrap_or_default(),
                menu_context.clone(),
            ),
            _ => (String::new(), String::new()),
        };

        // Case 1: Dropped INTO a submenu row.
        if let Some((_lvl, target_sub_path)) = drag.drop_into_submenu {
            let moved_custom = drag.is_submenu
                && crate::config::move_custom_submenu(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &target_sub_path,
                );
            if !moved_custom {
                crate::config::record_item_move(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &target_sub_path,
                );
            }
            // Append inside target submenu order if it already has an explicit order.
            if let Some(ord) = self.profile.submenu_orders.get_mut(&target_sub_path) {
                ord.retain(|k| crate::config::normalize_item_key(k) != drag.key);
                ord.push(drag.key);
            }
            self.persist_profile(cx);
            self.rebuild_levels_from_raw(cx);
            return;
        }

        // Case 2: Dropped onto a DIFFERENT open panel.
        if drag.target_level != drag.source_level {
            let edit_mode = self.edit_mode;
            let (dest_path, mut dest_keys, drag_sub_path) = match &self.mode {
                SessionMode::Ready { levels, .. } => {
                    let Some(target) = levels.get(drag.target_level) else {
                        cx.notify();
                        return;
                    };
                    let p = submenu_path_key(levels, drag.target_level).unwrap_or_default();
                    let sub_p = drag
                        .is_submenu
                        .then(|| crate::config::join_menu_path(&src_parent, &drag.key));
                    let keys: Vec<String> = if edit_mode {
                        target
                            .edit_items
                            .iter()
                            .map(|r| r.key.clone())
                            .filter(|k| k != &drag.key)
                            .collect()
                    } else {
                        target
                            .items
                            .iter()
                            .filter_map(entry_label)
                            .map(crate::config::normalize_item_key)
                            .filter(|k| k != &drag.key)
                            .collect()
                    };
                    (p, keys, sub_p)
                }
                _ => return,
            };
            if !crate::config::can_move_item(drag_sub_path.as_deref(), &dest_path) {
                cx.notify();
                return;
            }
            let ins = drag.insert_idx.min(dest_keys.len());
            dest_keys.insert(ins, drag.key.clone());
            let moved_custom = drag.is_submenu
                && crate::config::move_custom_submenu(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &dest_path,
                );
            if !moved_custom {
                crate::config::record_item_move(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &dest_path,
                );
            }
            if dest_path.is_empty() {
                self.profile.save_root_order(&menu_context, &dest_keys);
            } else {
                let existing = self
                    .profile
                    .submenu_orders
                    .get(&dest_path)
                    .map_or(&[] as &[String], Vec::as_slice);
                let merged = crate::config::merge_item_order(existing, &dest_keys);
                self.profile.submenu_orders.insert(dest_path, merged);
            }
            self.persist_profile(cx);
            self.rebuild_levels_from_raw(cx);
            return;
        }

        // Case 3: Reordered within the same panel.
        let edit_mode = self.edit_mode;
        if edit_mode {
            self.last_released = Some((drag.source_level, drag.uid, Instant::now()));
        }
        let (sub_key, mut menu_keys) = match &self.mode {
            SessionMode::Ready { levels, .. } => {
                let Some(panel) = levels.get(drag.source_level) else {
                    cx.notify();
                    return;
                };
                let keys = if edit_mode {
                    panel.edit_items.iter().map(|r| r.key.clone()).collect()
                } else {
                    panel
                        .items
                        .iter()
                        .filter_map(entry_label)
                        .map(crate::config::normalize_item_key)
                        .collect()
                };
                (submenu_path_key(levels, drag.source_level), keys)
            }
            _ => return,
        };
        if !edit_mode && !apply_insert_move(&mut menu_keys, drag.current_idx, drag.insert_idx) {
            cx.notify();
            return;
        }
        match sub_key {
            None => {
                self.profile.save_root_order(&menu_context, &menu_keys);
            }
            Some(key) => {
                let existing = self
                    .profile
                    .submenu_orders
                    .get(&key)
                    .map_or(&[] as &[String], Vec::as_slice);
                let merged = crate::config::merge_item_order(existing, &menu_keys);
                self.profile.submenu_orders.insert(key, merged);
            }
        }
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    fn handle_key_down(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let key = keystroke.key.as_str();
        let mods = keystroke.modifiers;

        if mods.control && !mods.alt && !mods.platform && key.eq_ignore_ascii_case("e") {
            self.toggle_edit_mode(cx);
            return;
        }

        if self.edit_mode {
            if !mods.control && !mods.alt && !mods.platform && key == "escape" {
                if self.renaming_item.is_some() {
                    self.cancel_rename_item(cx);
                } else if self.creating_submenu {
                    self.set_creating_submenu(false, cx);
                } else {
                    self.toggle_edit_mode(cx);
                }
            }
            return;
        }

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
            && !crate::shell_menu::is_copy_relative_cmd(*id)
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
            let sc = match crate::shell_menu::normalize_label(&action.label).as_str() {
                "cut" => Some("Ctrl+X"),
                "copy" => Some("Ctrl+C"),
                "paste" => Some("Ctrl+V"),
                "rename" => Some("F2"),
                "delete" => Some("Delete"),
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
    let norm = crate::shell_menu::normalize_label(label);
    matches!(
        norm.as_str(),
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
                        hsla(0.0, 0.0, 1.0, 0.09)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.055)
                    },
                    hover_rim: None,
                    danger_fg: hero.danger_soft_foreground,
                    danger_hover_bg: hero.danger.opacity(if is_dark { 0.22 } else { 0.14 }),
                    danger_hover_rim: Some(hero.danger.opacity(if is_dark { 0.34 } else { 0.28 })),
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

fn edit_pill_shadow(is_dark: bool) -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(
            px(0.),
            px(2.),
            hsla(0., 0., 0., if is_dark { 0.40 } else { 0.16 }),
        )
        .blur_radius(px(4.)),
        BoxShadow::new(
            px(0.),
            px(1.),
            hsla(0., 0., 0., if is_dark { 0.24 } else { 0.08 }),
        )
        .blur_radius(px(1.5)),
    ]
}

pub struct EditPillView {
    hwnd_raw: isize,
    coordinator: Entity<PopupCoordinator>,
}

impl Render for EditPillView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let is_dark = theme.is_dark();
        let hero = crate::heroui::HeroTokens::for_theme(theme);
        let (
            menu_theme,
            menu_opacity,
            adapt_accent,
            accent_palette,
            rtl,
            font_family,
            icon_pack,
            solar_icon_style,
            solar_duotone_color,
            solar_duotone_custom_color,
        ) = {
            let coord = self.coordinator.read(cx);
            (
                coord.menu_theme,
                coord.menu_opacity,
                coord.adapt_accent,
                coord.accent_palette,
                coord.rtl,
                coord.font_family.clone(),
                coord.icon_pack,
                coord.solar_icon_style,
                coord.solar_duotone_color,
                coord.solar_duotone_custom_color,
            )
        };
        let solar_secondary_color = crate::icons::resolve_solar_duotone_secondary(
            solar_duotone_color,
            solar_duotone_custom_color,
            accent_palette,
            is_dark,
            theme.primary,
        );
        let palettes = ResolvedThemePalettes {
            m3: M3ExpressivePalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
            bento: BentoGridPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
            calm: MinimalistPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
            term: TerminalMonoPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
        };
        let palette = MenuPalette::resolve(menu_theme, is_dark, theme.foreground, &hero, &palettes);
        let s = crate::i18n::active_language().strings();
        let pill_bg = match menu_theme {
            crate::config::MenuTheme::BentoGrid => palettes.bento.card,
            crate::config::MenuTheme::Material3Expressive => palettes.m3.surface_high,
            crate::config::MenuTheme::Minimalist => palettes.calm.surface,
            crate::config::MenuTheme::TerminalMono => palettes.term.surface,
            _ if is_dark => hero.overlay,
            _ => theme.popover,
        };
        let shadow = edit_pill_shadow(is_dark);
        let hover_bg = palette.hover_bg;
        let check_fg = palette.check_fg;
        let fg = palette.fg;
        let secondary_fg = palette.secondary_fg;
        let radius = if menu_theme == crate::config::MenuTheme::TerminalMono {
            px(0.)
        } else {
            px(9999.)
        };

        let pill = h_flex()
            .id("edit-ctrl-pill")
            .w_full()
            .h(px(EDIT_PILL_H))
            .px(px(10.))
            .gap(px(5.))
            .items_center()
            .justify_center()
            .rounded(radius)
            .bg(pill_bg.opacity(0.97))
            .border_1()
            .border_color(check_fg.opacity(if is_dark { 0.45 } else { 0.32 }))
            .shadow(shadow)
            .text_size(px(11.))
            .font_semibold()
            .text_color(fg)
            .cursor_pointer()
            .when(rtl, |this| this.flex_row_reverse())
            .hover(move |st| st.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.coordinator.update(cx, |coord, cx| {
                    coord.toggle_edit_mode(cx);
                });
            }))
            .child(crate::icons::render_menu_icon(
                crate::icons::MenuIconKind::Pencil,
                icon_pack,
                solar_icon_style,
                px(11.5),
                check_fg,
                solar_secondary_color,
                cx,
            ))
            .child(s.edit_pill_label)
            .child(
                div()
                    .text_size(px(10.))
                    .font_medium()
                    .text_color(secondary_fg)
                    .child("Ctrl+E"),
            );

        div()
            .size_full()
            .p(px(EDIT_PILL_PAD))
            .font_family(font_family)
            .bg(transparent_black())
            .on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
                let ctrl = event.modifiers.control && !event.modifiers.alt && !event.modifiers.platform;
                this.coordinator.update(cx, |coord, cx| {
                    coord.set_ctrl_held(ctrl, cx);
                });
            }))
            .child(pill)
    }
}

pub struct MenuPanelView {
    level: usize,
    hwnd_raw: isize,
    coordinator: Entity<PopupCoordinator>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    submenu_input: Option<Entity<InputState>>,
    was_creating_submenu: bool,
    rename_input: Entity<InputState>,
    was_renaming_key: Option<(u64, String)>,
    win_gen: Arc<AtomicU64>,
    rendered_version: Arc<AtomicU64>,
    pending_uncloak: Arc<AtomicU64>,
    pending_activate: Arc<AtomicBool>,
    was_visible: bool,
    last_version: u64,
    last_glass_cursor: Option<(f32, f32)>,
    last_glass_pill: Option<[f32; 5]>,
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
        let mut subscriptions = Vec::new();

        let submenu_input = if level == 0 {
            let input = cx.new(|cx| InputState::new(window, cx));
            let coord_for_input = weak_coord.clone();
            let input_sub = cx.subscribe_in(
                &input,
                window,
                move |_this, state, event: &InputEvent, _window, cx| match event {
                    InputEvent::PressEnter { .. } => {
                        let name = state.read(cx).value().to_string();
                        state.update(cx, |s, cx| s.set_value("", _window, cx));
                        let _ = coord_for_input.update(cx, |coord, cx| {
                            coord.create_custom_submenu(name, cx);
                        });
                    }
                    _ => {}
                },
            );
            subscriptions.push(input_sub);
            Some(input)
        } else {
            None
        };

        let rename_input = cx.new(|cx| InputState::new(window, cx));
        let coord_for_rename = weak_coord.clone();
        let rename_sub = cx.subscribe_in(
            &rename_input,
            window,
            move |_this, state, event: &InputEvent, _window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let name = state.read(cx).value().to_string();
                    let _ = coord_for_rename.update(cx, |coord, cx| {
                        if let Some((ren_lvl, _, orig_label)) = coord.renaming_item.clone()
                            && ren_lvl == level
                        {
                            coord.commit_rename_item(orig_label, name, cx);
                        }
                    });
                }
            },
        );
        subscriptions.push(rename_sub);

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
        subscriptions.push(observe_sub);
        subscriptions.push(active_sub);

        Self {
            level,
            hwnd_raw,
            coordinator,
            focus,
            scroll,
            submenu_input,
            was_creating_submenu: false,
            rename_input,
            was_renaming_key: None,
            win_gen: Arc::new(AtomicU64::new(0)),
            rendered_version: Arc::new(AtomicU64::new(0)),
            pending_uncloak: Arc::new(AtomicU64::new(0)),
            pending_activate: Arc::new(AtomicBool::new(false)),
            was_visible: false,
            last_version: 0,
            last_glass_cursor: None,
            last_glass_pill: None,
            _subscriptions: subscriptions,
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = event.keystroke.clone();
        self.coordinator.update(cx, |coord, cx| {
            coord.handle_key_down(&keystroke, cx);
        });
    }

    fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctrl = event.modifiers.control && !event.modifiers.alt && !event.modifiers.platform;
        self.coordinator.update(cx, |coord, cx| {
            coord.set_ctrl_held(ctrl, cx);
        });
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
            quick_bar_icon_only,
            rtl,
            font_family,
            hotkey_hint_style,
            menu_animation,
            animation_speed,
            icon_pack,
            solar_icon_style,
            solar_duotone_color,
            solar_duotone_custom_color,
            appear_seq,
            anim_dir,
            accent_palette,
            target_version,
        ) = {
            let coord = self.coordinator.read(cx);
            let anim_dir = match &coord.mode {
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
                coord.quick_bar_icon_only,
                coord.rtl,
                coord.font_family.clone(),
                coord.hotkey_hint_style,
                coord.menu_animation,
                coord.animation_speed,
                coord.icon_pack,
                coord.solar_icon_style,
                coord.solar_duotone_color,
                coord.solar_duotone_custom_color,
                coord.open_seqs.get(level).copied().unwrap_or(0),
                anim_dir,
                coord.accent_palette,
                coord.panel_version(level),
            )
        };
        let speed_mult = animation_speed.multiplier();
        let solar_secondary_color = crate::icons::resolve_solar_duotone_secondary(
            solar_duotone_color,
            solar_duotone_custom_color,
            accent_palette,
            is_dark,
            theme.primary,
        );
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
        let popover_bg = theme.popover;
        let active_font = if is_terminal {
            theme.mono_font_family.clone()
        } else {
            font_family
        };
        let metrics = MenuMetrics::for_style(compact, menu_theme)
            .with_quick_bar_icon_only(compact, quick_bar_icon_only);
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
            Ready {
                top_actions: Vec<TopAction>,
                top_images: Vec<Option<Arc<RenderImage>>>,
                top_bar_at_bottom: bool,
                items: Vec<MenuEntry>,
                images: Vec<Option<Arc<RenderImage>>>,
                panel_w_px: i32,
                highlighted: Option<usize>,
                open_child_row: Option<usize>,
                needs_scroll: bool,
                edit_mode: bool,
                creating_submenu: bool,
                renaming_row: Option<(u64, String, String)>,
                renames: BTreeMap<String, String>,
                edit_button_mode: crate::config::EditButtonMode,
                edit_items: Vec<EditRow>,
                custom_submenu_keys: Vec<String>,
                drag_state: Option<DragReorderState>,
                last_released_uid: Option<u64>,
                panel_path: String,
                has_custom_layout: bool,
                can_edit: bool,
                hidden_top_keys: Vec<String>,
                ready_update_version: Option<String>,
            },
        }

        let snapshot = {
            let coord = self.coordinator.read(cx);
            let is_edit = coord.edit_mode;
            let creating_submenu = level == 0 && is_edit && coord.creating_submenu;
            let edit_button_mode = coord.edit_button_mode;
            let last_released_uid = coord.last_released.and_then(|(lvl, uid, at)| {
                (lvl == level && at.elapsed() < Duration::from_millis(EDIT_RELEASE_Z_MS))
                    .then_some(uid)
            });
            match &coord.mode {
                SessionMode::Hidden => PanelSnapshot::Hidden,
                SessionMode::Ready {
                    menu_context,
                    flip,
                    levels,
                    ..
                } => match levels.get(level) {
                    Some(panel) => {
                        let panel_path = submenu_path_key(levels, level).unwrap_or_default();
                        let can_edit = level == 0
                            && can_open_edit_mode(
                                &panel.raw_items,
                                &panel.raw_top_actions,
                                &coord.profile,
                            );
                        let show_footer = level == 0
                            && (is_edit
                                || (edit_button_mode == crate::config::EditButtonMode::Always
                                    && can_edit));
                        let ready_update_version = (level == 0
                            && !is_edit
                            && menu_context != "lynx_tray")
                            .then(|| coord.ready_update_version.clone())
                            .flatten();
                        let hidden_top_keys = if is_edit && level == 0 {
                            panel
                                .top_actions
                                .iter()
                                .filter(|a| coord.profile.is_item_hidden(&a.label))
                                .map(|a| crate::config::normalize_item_key(&a.label))
                                .collect()
                        } else {
                            Vec::new()
                        };
                        let custom_submenu_keys = if is_edit {
                            panel
                                .edit_items
                                .iter()
                                .filter(|r| {
                                    r.is_submenu
                                        && coord.profile.is_custom_submenu(&panel_path, &r.label)
                                })
                                .map(|r| r.key.clone())
                                .collect()
                        } else {
                            Vec::new()
                        };
                        PanelSnapshot::Ready {
                            needs_scroll: content_height_for_mode(
                                &panel.top_actions,
                                &panel.items,
                                metrics,
                                show_footer,
                                ready_update_version.is_some(),
                                is_edit,
                                creating_submenu,
                                compact,
                            ) > max_menu_height(panel.work, panel.scale),
                            top_actions: panel.top_actions.clone(),
                            top_images: panel.top_images.clone(),
                            top_bar_at_bottom: level == 0 && flip.flip_y,
                            items: panel.items.clone(),
                            images: panel.images.clone(),
                            panel_w_px: panel.rect.2,
                            highlighted: panel.highlighted,
                            open_child_row: levels.get(level + 1).and_then(|child| child.parent_row),
                            edit_mode: is_edit,
                            creating_submenu,
                            renaming_row: is_edit
                                .then(|| {
                                    coord.renaming_item.as_ref().and_then(|(lvl, uid, orig)| {
                                        (*lvl == level).then(|| {
                                            (
                                                *uid,
                                                orig.clone(),
                                                coord.profile.display_label(orig).to_string(),
                                            )
                                        })
                                    })
                                })
                                .flatten(),
                            renames: coord.profile.item_renames.clone(),
                            edit_button_mode,
                            edit_items: if is_edit {
                                panel.edit_items.clone()
                            } else {
                                Vec::new()
                            },
                            custom_submenu_keys,
                            drag_state: coord.drag_state.clone(),
                            last_released_uid: if is_edit { last_released_uid } else { None },
                            panel_path,
                            has_custom_layout: coord.profile.has_layout_customizations(),
                            can_edit,
                            hidden_top_keys,
                            ready_update_version,
                        }
                    }
                    None => PanelSnapshot::Hidden,
                },
            }
        };

        let is_hidden = matches!(snapshot, PanelSnapshot::Hidden);
        let is_edit_mode = matches!(snapshot, PanelSnapshot::Ready { edit_mode: true, .. });
        let is_creating_submenu = matches!(
            snapshot,
            PanelSnapshot::Ready {
                creating_submenu: true,
                ..
            }
        );
        let is_any_dragging = matches!(
            &snapshot,
            PanelSnapshot::Ready {
                drag_state: Some(_),
                ..
            }
        );
        let is_cross_drop_target = matches!(
            &snapshot,
            PanelSnapshot::Ready {
                drag_state: Some(d),
                ..
            } if d.moved && d.target_level == level && d.source_level != level && d.drop_into_submenu.is_none()
        );
        if is_creating_submenu && !self.was_creating_submenu {
            if let Some(input) = self.submenu_input.as_ref() {
                let s = crate::i18n::active_language().strings();
                input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                    state.set_placeholder(s.menu_edit_submenu_placeholder, window, cx);
                    state.focus(window, cx);
                });
            }
        }
        self.was_creating_submenu = is_creating_submenu;
        let active_renaming = match &snapshot {
            PanelSnapshot::Ready {
                renaming_row: Some((uid, orig, current)),
                ..
            } => Some((*uid, orig.clone(), current.clone())),
            _ => None,
        };
        let next_renaming_key = active_renaming.as_ref().map(|(uid, orig, _)| (*uid, orig.clone()));
        if next_renaming_key != self.was_renaming_key {
            if let Some((_, orig, current)) = active_renaming {
                self.rename_input.update(cx, |state, cx| {
                    state.set_value(current, window, cx);
                    state.set_placeholder(orig, window, cx);
                    state.focus(window, cx);
                });
            }
            self.was_renaming_key = next_renaming_key;
        }
        let needs_scroll = matches!(snapshot, PanelSnapshot::Ready { needs_scroll: true, .. });
        let glass_hover_pill = if glass_style == Some(crate::liquid_glass::GlassStyle::LiquidGlass)
            && let PanelSnapshot::Ready {
                ref top_actions,
                top_bar_at_bottom,
                ref items,
                panel_w_px,
                highlighted: Some(row_idx),
                edit_mode: false,
                ..
            } = snapshot
        {
            let scale = window.scale_factor().max(0.5);
            let pad_x = crate::liquid_glass::GlassStyle::LiquidGlass.pad_x();
            let pad_top = crate::liquid_glass::GlassStyle::LiquidGlass.pad_top();
            let row_y = row_logical_y(top_actions, items, row_idx, metrics, top_bar_at_bottom);
            let scroll_y = f32::from(self.scroll.offset().y);
            let panel_logical_w = (panel_w_px as f32) / scale;
            let pill_x = (pad_x + metrics.row_margin_x) * scale;
            let pill_y = (pad_top + row_y + scroll_y) * scale;
            let pill_w = (panel_logical_w - metrics.row_margin_x * 2.0).max(0.0) * scale;
            let pill_h = metrics.row_height * scale;
            let pill_r = metrics.item_radius.min(metrics.row_height * 0.5) * scale;
            Some([pill_x, pill_y, pill_w, pill_h, pill_r])
        } else {
            None
        };
        if is_hidden {
            self.last_glass_cursor = None;
            self.last_glass_pill = None;
        } else if glass_style == Some(crate::liquid_glass::GlassStyle::LiquidGlass)
            && self.last_glass_pill != glass_hover_pill
        {
            self.last_glass_pill = glass_hover_pill;
            crate::liquid_glass::update_panel_glass_interaction(
                self.hwnd_raw,
                self.last_glass_cursor,
                self.last_glass_pill,
            );
        }

        let body = match snapshot {
            PanelSnapshot::Hidden => div().size_full().into_any_element(),
            PanelSnapshot::Ready {
                top_actions,
                top_images,
                top_bar_at_bottom,
                items,
                images,
                highlighted,
                open_child_row,
                edit_mode,
                creating_submenu,
                renaming_row,
                renames,
                edit_button_mode,
                edit_items,
                custom_submenu_keys,
                drag_state,
                last_released_uid,
                panel_path,
                has_custom_layout,
                can_edit,
                hidden_top_keys,
                ready_update_version,
                ..
            } => {
                let show_edit_footer = level == 0
                    && (edit_mode
                        || (edit_button_mode == crate::config::EditButtonMode::Always
                            && can_edit));
                let anim_id = (level as u64) << 32 | appear_seq;
                let stagger = !edit_mode
                    && menu_animation == crate::config::MenuAnimation::Staggered
                    && appear_seq != 0;
                let stagger_duration = anim_duration(220);
                let total_stagger_rows = usize::from(!top_actions.is_empty())
                    + items
                        .iter()
                        .filter(|e| !matches!(e, MenuEntry::Separator))
                        .count();
                let mut stagger_ix = 0usize;

                let (normal_slots, normal_total_h) = if !edit_mode && drag_state.is_some() {
                    normal_row_slots(
                        &top_actions,
                        &items,
                        metrics,
                        top_bar_at_bottom,
                        menu_theme,
                        compact,
                    )
                } else {
                    (Vec::new(), 0.0)
                };

                let (bento_tray_pad_y, bento_card_gap, bento_card_pad_y, _) =
                    bento_geometry(compact);
                let bento_quick_bar_h = metrics.top_bar_height;
                let mut list = if is_bento {
                    v_flex()
                        .relative()
                        .w_full()
                        .py(px(bento_tray_pad_y))
                        .gap(px(bento_card_gap))
                } else {
                    v_flex()
                        .relative()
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
                            .h(px(bento_quick_bar_h))
                            .gap(px(4.))
                            .items_center()
                            .when(rtl, |this| this.flex_row_reverse())
                    } else if is_m3_expressive {
                        h_flex()
                            .mx(px(metrics.row_margin_x))
                            .my(px(2.))
                            .h(px(metrics.top_bar_height - 4.0))
                            .px(px(4.))
                            .py(px(2.))
                            .gap(px(4.))
                            .rounded(px(16.))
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
                            solar_secondary_color,
                            icon_pack,
                            solar_icon_style,
                            cx,
                        );

                        let top_label = action.label.clone();
                        let top_display =
                            crate::config::display_label_from(&renames, &action.label).to_string();
                        let is_top_hidden = edit_mode
                            && hidden_top_keys
                                .iter()
                                .any(|k| k == &crate::config::normalize_item_key(&top_label));
                        let top_id = ("top-action", (idx as u64) << 32 | u64::from(action_id));
                        let btn = v_flex()
                            .id(top_id)
                            .relative()
                            .flex_1()
                            .h_full()
                            .items_center()
                            .justify_center()
                            .when(!quick_bar_icon_only, |this| this.gap(px(4.)))
                            .rounded(px(metrics.tile_radius))
                            .bg(transparent_black())
                            .child(
                                v_flex()
                                    .items_center()
                                    .justify_center()
                                    .when(!quick_bar_icon_only, |this| this.gap(px(4.)))
                                    .when(is_top_hidden, |this| this.opacity(0.35))
                                    .child(icon_el)
                                    .when(!quick_bar_icon_only, |this| {
                                        this.child(
                                            div()
                                                .text_size(px(11.))
                                                .line_height(px(13.))
                                                .when(is_m3_expressive, |this| this.font_semibold())
                                                .when(use_medium_font, |this| this.font_medium())
                                                .when(is_top_hidden, |this| this.line_through())
                                                .text_color(btn_text_color)
                                                .child(SharedString::from(top_display)),
                                        )
                                    }),
                            )
                            .when(is_top_hidden, |this| {
                                this.child(
                                    div()
                                        .absolute()
                                        .top(px(3.))
                                        .when(!rtl, |d| d.right(px(4.)))
                                        .when(rtl, |d| d.left(px(4.)))
                                        .child(
                                            Icon::new(IconName::EyeOff)
                                                .size(px(10.))
                                                .text_color(secondary_fg),
                                        ),
                                )
                            });

                        let btn = if edit_mode {
                            btn.cursor_pointer()
                                .hover(move |st| st.bg(hover_bg))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let lbl = top_label.clone();
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.toggle_hidden_item(lbl, cx);
                                    });
                                }))
                                .into_any_element()
                        } else if !action.disabled {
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
                                hover_surface_id(
                                    "top-action-hover",
                                    appear_seq,
                                    (idx as u64) << 32 | u64::from(action_id),
                                ),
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
                            let divider_h = if quick_bar_icon_only {
                                if compact { 18. } else { 20. }
                            } else {
                                30.
                            };
                            bar = bar.child(
                                div()
                                    .w(px(1.))
                                    .h(px(divider_h))
                                    .mx(px(1.))
                                    .flex_shrink_0()
                                    .bg(divider_bg),
                            );
                        }
                    }

                    Some(div().w_full().child(bar).into_any_element())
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
                        if has_items && (!is_bento || edit_mode) {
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
                    if is_bento { px(8.) } else { px(12.) }
                } else if is_bento {
                    px(4.)
                } else {
                    px(8.)
                };
                let row_mx = if is_bento && !edit_mode {
                    px(0.)
                } else {
                    px(metrics.row_margin_x)
                };
                let active_drag = drag_state.as_ref().filter(|d| d.moved);
                let pressed_uid = drag_state
                    .as_ref()
                    .filter(|d| d.source_level == level)
                    .map(|d| d.uid);
                let active_uid = active_drag
                    .filter(|d| d.source_level == level)
                    .map(|d| d.uid);
                let panel_scale = if drag_state.is_some() {
                    self.coordinator
                        .read(cx)
                        .levels_scale(level)
                        .unwrap_or(1.0)
                } else {
                    1.0
                };
                let elevated_bg = if is_bento {
                    bento.card
                } else if is_m3_expressive {
                    m3.surface_high
                } else if is_minimalist {
                    calm.surface
                } else if is_terminal {
                    term.surface
                } else if is_dark {
                    hero.overlay
                } else {
                    popover_bg
                };
                let lift_shadow = vec![
                    BoxShadow::new(px(0.), px(10.), hsla(0., 0., 0., if is_dark { 0.48 } else { 0.16 }))
                        .blur_radius(px(18.)),
                    BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., if is_dark { 0.28 } else { 0.08 }))
                        .blur_radius(px(5.)),
                ];
                let lift_rim = check_fg.opacity(if is_dark { 0.48 } else { 0.36 });
                let drop_into_path = active_drag
                    .and_then(|d| d.drop_into_submenu.as_ref())
                    .filter(|(lvl, _)| *lvl == level)
                    .map(|(_, path)| path.as_str());

                if edit_mode {
                    let s = crate::i18n::active_language().strings();
                    let stride = metrics.row_height + metrics.row_gap;
                    let total_h = edit_list_height(edit_items.len(), metrics);
                    let max_drag_y = (total_h - metrics.row_height + 4.0).max(-4.0);
                    let reorder_spring = Spring::new(Duration::from_millis(240))
                        .with_damping(0.82)
                        .with_epsilon(0.25);
                    let lift_spring = Spring::new(Duration::from_millis(160))
                        .with_damping(0.90)
                        .with_epsilon(0.01);
                    let leaving_panel = active_drag
                        .is_some_and(|d| d.source_level == level && d.target_level != level);
                    let top_uid = active_uid.or(last_released_uid);

                    let mut container = div().relative().w_full().h(px(total_h));
                    if edit_items.is_empty() {
                        container = container.child(
                            h_flex()
                                .mx(px(metrics.row_margin_x))
                                .h(px(EDIT_EMPTY_SUBMENU_HEIGHT))
                                .px(px(10.))
                                .items_center()
                                .justify_center()
                                .rounded(px(metrics.item_radius))
                                .border_1()
                                .border_color(if is_cross_drop_target {
                                    check_fg.opacity(0.65)
                                } else {
                                    divider_bg
                                })
                                .bg(if is_cross_drop_target {
                                    check_fg.opacity(if is_dark { 0.14 } else { 0.10 })
                                } else {
                                    hover_bg.opacity(0.25)
                                })
                                .text_size(px(11.5))
                                .text_color(secondary_fg)
                                .child(s.menu_edit_empty_submenu),
                        );
                    }
                    let mut deferred_top: Option<AnyElement> = None;

                    for (slot_idx, edit_row) in edit_items.into_iter().enumerate() {
                        let uid = edit_row.uid;
                        let row_key = edit_row.key.clone();
                        let row_label_owned = edit_row.label.clone();
                        let row_display_owned = edit_row.display_label.clone();
                        let is_renaming_row = renaming_row
                            .as_ref()
                            .is_some_and(|(ren_uid, _, _)| *ren_uid == uid);
                        let is_dragging_row = active_uid == Some(uid);
                        let is_pressing_row = pressed_uid == Some(uid);
                        let is_top_layer = top_uid == Some(uid);
                        let slot_y = slot_idx as f32 * stride;
                        let target_y = if is_dragging_row
                            && !leaving_panel
                            && let Some(drag) = active_drag
                        {
                            let dy = (drag.current_screen.1 - drag.start_screen.1) as f32 / panel_scale;
                            (drag.origin_slot_y + dy).clamp(-4.0, max_drag_y)
                        } else {
                            slot_y
                        };
                        let y_policy = if is_dragging_row && !leaving_panel {
                            reorder_spring.with_travel(false)
                        } else {
                            reorder_spring
                        };
                        let anim_y = spring(
                            format!("reorder-y-{level}-{uid}"),
                            target_y,
                            y_policy,
                            window,
                            cx,
                        );
                        let lift_t = spring(
                            format!("reorder-lift-{level}-{uid}"),
                            if is_dragging_row { 1.0_f32 } else { 0.0_f32 },
                            lift_spring,
                            window,
                            cx,
                        )
                        .clamp(0.0, 1.0);

                        let (label, icon, disabled, radio, is_submenu) = match &edit_row.entry {
                            MenuEntry::Item {
                                label,
                                icon,
                                disabled,
                                radio,
                                ..
                            } => (label.as_str(), icon.as_ref(), *disabled, *radio, false),
                            MenuEntry::Submenu {
                                label,
                                icon,
                                disabled,
                                ..
                            } => (label.as_str(), icon.as_ref(), *disabled, false, true),
                            MenuEntry::Separator => continue,
                        };
                        let is_open_sub = is_submenu
                            && open_child_row.is_some()
                            && items
                                .get(open_child_row.unwrap())
                                .and_then(entry_label)
                                .is_some_and(|l| l == label);
                        let is_drop_into = is_submenu
                            && drop_into_path.is_some_and(|p| {
                                p == crate::config::join_menu_path(&panel_path, &row_key)
                            });
                        let is_hidden = edit_row.hidden;
                        let is_renamed_row = row_display_owned != row_label_owned;
                        let is_custom = is_submenu
                            && custom_submenu_keys.iter().any(|k| k == &row_key);
                        let row_text_color = if disabled || is_hidden {
                            disabled_fg
                        } else if is_modern && is_danger_menu_label(label) {
                            danger_fg
                        } else {
                            fg
                        };
                        let icon_color = if disabled || is_hidden {
                            disabled_fg
                        } else if is_drop_into {
                            check_fg
                        } else if is_modern && is_danger_menu_label(label) {
                            danger_fg
                        } else {
                            icon_fg
                        };
                        let grip_color = if is_dragging_row || is_drop_into {
                            check_fg
                        } else {
                            secondary_fg.opacity(0.65)
                        };
                        let expand_x = 2.0 * lift_t;
                        let icon_el = div()
                            .flex_shrink_0()
                            .when(is_hidden, |this| this.opacity(0.45))
                            .child(render_icon_slot(
                                icon,
                                edit_row.image.as_ref(),
                                label,
                                false,
                                radio,
                                false,
                                disabled,
                                icon_color,
                                solar_secondary_color,
                                icon_pack,
                                solar_icon_style,
                                cx,
                            ));
                        let mut trailing = h_flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap(px(4.))
                            .when(rtl, |this| this.flex_row_reverse());
                        if is_drop_into {
                            trailing = trailing.child(
                                div()
                                    .px(px(6.))
                                    .py(px(1.))
                                    .rounded(px(9999.))
                                    .bg(check_fg.opacity(if is_dark { 0.24 } else { 0.16 }))
                                    .text_size(px(10.))
                                    .font_semibold()
                                    .text_color(if is_dark { fg } else { check_fg })
                                    .child(s.menu_edit_drop_into),
                            );
                        } else if !is_dragging_row {
                            if is_renamed_row {
                                let reset_label = row_label_owned.clone();
                                trailing = trailing.child(
                                    h_flex()
                                        .id(("edit-reset-name", (level as u64) << 48 ^ uid))
                                        .size(px(18.))
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(5.))
                                        .cursor_pointer()
                                        .text_color(secondary_fg.opacity(0.75))
                                        .hover(move |st| st.bg(hover_bg).text_color(fg))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            let orig = reset_label.clone();
                                            this.coordinator.update(cx, |coord, cx| {
                                                coord.commit_rename_item(orig, String::new(), cx);
                                            });
                                        }))
                                        .child(crate::icons::render_menu_icon(
                                            crate::icons::MenuIconKind::RestoreItem,
                                            icon_pack,
                                            solar_icon_style,
                                            px(11.),
                                            secondary_fg,
                                            None,
                                            cx,
                                        )),
                                );
                            }
                            let rename_label = row_label_owned.clone();
                            trailing = trailing.child(
                                h_flex()
                                    .id(("edit-rename-item", (level as u64) << 48 ^ uid))
                                    .size(px(18.))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .text_color(secondary_fg.opacity(0.65))
                                    .hover(move |st| st.bg(hover_bg).text_color(fg))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        let lbl = rename_label.clone();
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.start_rename_item(level, uid, lbl, cx);
                                        });
                                    }))
                                    .child(crate::icons::render_menu_icon(
                                        crate::icons::MenuIconKind::Pencil,
                                        icon_pack,
                                        solar_icon_style,
                                        px(11.),
                                        secondary_fg,
                                        None,
                                        cx,
                                    )),
                            );
                            if is_custom {
                                let del_label = row_label_owned.clone();
                                trailing = trailing.child(
                                    h_flex()
                                        .id(("edit-del-sub", uid))
                                        .size(px(18.))
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(5.))
                                        .hover(move |st| st.bg(danger_hover_bg))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            let lbl = del_label.clone();
                                            this.coordinator.update(cx, |coord, cx| {
                                                coord.delete_custom_submenu(level, lbl, cx);
                                            });
                                        }))
                                        .child(crate::icons::render_menu_icon(
                                            crate::icons::MenuIconKind::X,
                                            icon_pack,
                                            solar_icon_style,
                                            px(11.),
                                            secondary_fg,
                                            None,
                                            cx,
                                        )),
                                );
                            } else {
                                let hide_label = row_label_owned.clone();
                                trailing = trailing.child(
                                    h_flex()
                                        .id(("edit-hide-item", (level as u64) << 48 ^ uid))
                                        .size(px(18.))
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(5.))
                                        .cursor_pointer()
                                        .when(is_hidden, |this| this.bg(hover_bg.opacity(0.95)))
                                        .text_color(if is_hidden {
                                            fg
                                        } else {
                                            secondary_fg.opacity(0.65)
                                        })
                                        .hover(move |st| st.bg(hover_bg).text_color(fg))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            let lbl = hide_label.clone();
                                            this.coordinator.update(cx, |coord, cx| {
                                                coord.toggle_hidden_item(lbl, cx);
                                            });
                                        }))
                                        .child(
                                            Icon::new(if is_hidden {
                                                IconName::EyeOff
                                            } else {
                                                IconName::Eye
                                            })
                                            .size(px(12.)),
                                        ),
                                );
                            }
                        }
                        if is_submenu {
                            trailing = trailing.child(crate::icons::render_menu_icon(
                                if rtl {
                                    crate::icons::MenuIconKind::ChevronLeft
                                } else {
                                    crate::icons::MenuIconKind::ChevronRight
                                },
                                icon_pack,
                                solar_icon_style,
                                px(12.),
                                if is_open_sub || is_drop_into {
                                    check_fg
                                } else {
                                    secondary_fg.opacity(0.65)
                                },
                                None,
                                cx,
                            ));
                        }

                        let row = if is_renaming_row {
                            let save_input = self.rename_input.clone();
                            let save_orig = row_label_owned.clone();
                            let save_bg = check_fg.opacity(if is_dark { 0.24 } else { 0.16 });
                            let save_hover = check_fg.opacity(if is_dark { 0.36 } else { 0.24 });
                            let save_fg = if is_dark { fg } else { check_fg };
                            h_flex()
                                .id(("edit-reorder-row", (level as u64) << 48 ^ uid))
                                .mx(px(metrics.row_margin_x))
                                .h(px(metrics.row_height))
                                .px(row_px)
                                .gap(px(6.))
                                .items_center()
                                .when(rtl, |this| this.flex_row_reverse())
                                .rounded(px(metrics.item_radius))
                                .border_1()
                                .border_color(check_fg.opacity(0.55))
                                .bg(hover_bg.opacity(0.85))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .child(icon_el)
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .h(px((metrics.row_height - 8.0).max(20.0)))
                                        .px(px(6.))
                                        .items_center()
                                        .rounded(px(metrics.item_radius.min(6.0)))
                                        .bg(hover_bg.opacity(0.55))
                                        .child(
                                            Input::new(&self.rename_input)
                                                .with_size(Size::Small)
                                                .appearance(false)
                                                .bordered(false)
                                                .focus_bordered(false)
                                                .p_0()
                                                .w_full()
                                                .text_xs()
                                                .text_color(fg),
                                        ),
                                )
                                .when(is_renamed_row, |this| {
                                    let reset_orig = row_label_owned.clone();
                                    this.child(
                                        h_flex()
                                            .id(("edit-rename-reset", (level as u64) << 48 ^ uid))
                                            .flex_shrink_0()
                                            .size(px(20.))
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(5.))
                                            .cursor_pointer()
                                            .text_color(secondary_fg.opacity(0.8))
                                            .hover(move |st| st.bg(hover_bg).text_color(fg))
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let orig = reset_orig.clone();
                                                this.coordinator.update(cx, |coord, cx| {
                                                    coord.commit_rename_item(
                                                        orig,
                                                        String::new(),
                                                        cx,
                                                    );
                                                });
                                            }))
                                            .child(crate::icons::render_menu_icon(
                                                crate::icons::MenuIconKind::RestoreItem,
                                                icon_pack,
                                                solar_icon_style,
                                                px(11.),
                                                secondary_fg,
                                                None,
                                                cx,
                                            )),
                                    )
                                })
                                .child(
                                    h_flex()
                                        .id(("edit-rename-save", (level as u64) << 48 ^ uid))
                                        .flex_shrink_0()
                                        .size(px(20.))
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(5.))
                                        .cursor_pointer()
                                        .bg(save_bg)
                                        .hover(move |st| st.bg(save_hover))
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            let name = save_input.read(cx).value().to_string();
                                            let orig = save_orig.clone();
                                            this.coordinator.update(cx, |coord, cx| {
                                                coord.commit_rename_item(orig, name, cx);
                                            });
                                        }))
                                        .child(crate::icons::render_menu_icon(
                                            crate::icons::MenuIconKind::Check,
                                            icon_pack,
                                            solar_icon_style,
                                            px(12.),
                                            save_fg,
                                            None,
                                            cx,
                                        )),
                                )
                        } else {
                            h_flex()
                            .id(("edit-reorder-row", (level as u64) << 48 ^ uid))
                            .mx(px((metrics.row_margin_x - expand_x).max(1.0)))
                            .h(px(metrics.row_height))
                            .px(row_px)
                            .gap(px(8.))
                            .items_center()
                            .justify_between()
                            .when(rtl, |this| this.flex_row_reverse())
                            .rounded(px(metrics.item_radius))
                            .text_size(px(metrics.font_size))
                            .when(is_m3_expressive, |this| this.font_semibold())
                            .when(use_medium_font, |this| this.font_medium())
                            .text_color(row_text_color)
                            .when(is_pressing_row, |this| this.cursor(CursorStyle::ClosedHand))
                            .when(is_dragging_row && leaving_panel, |this| this.opacity(0.28))
                            .border_1()
                            .border_color(if is_drop_into {
                                check_fg.opacity(0.85)
                            } else if lift_t > 0.01 {
                                lift_rim.opacity(lift_rim.a * lift_t)
                            } else {
                                transparent_black()
                            })
                            .bg(if is_drop_into {
                                check_fg.opacity(if is_dark { 0.20 } else { 0.14 })
                            } else if lift_t > 0.01 {
                                elevated_bg.opacity(0.94 * lift_t)
                            } else if is_open_sub {
                                hover_bg.opacity(0.90)
                            } else {
                                hover_bg.opacity(0.45)
                            })
                            .when(lift_t > 0.02, |this| {
                                let scaled_shadow = lift_shadow
                                    .iter()
                                    .map(|s| {
                                        BoxShadow::new(
                                            s.offset.x,
                                            s.offset.y,
                                            s.color.opacity(s.color.a * lift_t),
                                        )
                                        .blur_radius(s.blur_radius)
                                    })
                                    .collect();
                                this.shadow(scaled_shadow)
                            })
                            .when(!is_dragging_row && !is_drop_into, |this| {
                                this.hover(|s| s.bg(hover_bg))
                            })
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.start_drag_reorder(level, uid, cx);
                                    });
                                }),
                            )
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(10.))
                                    .items_center()
                                    .when(rtl, |this| this.flex_row_reverse())
                                    .child(render_drag_grip(
                                        ("edit-grip", (level as u64) << 48 ^ uid),
                                        grip_color,
                                        is_pressing_row,
                                    ))
                                    .child(icon_el)
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .when(is_hidden, |this| {
                                                this.line_through().opacity(0.65)
                                            })
                                            .child(render_menu_label(&row_display_owned, None, None, rtl)),
                                    ),
                            )
                            .child(trailing)
                        };

                        let positioned = div()
                            .absolute()
                            .left(px(0.))
                            .right(px(0.))
                            .top(px(anim_y))
                            .child(row)
                            .into_any_element();

                        if is_top_layer {
                            deferred_top = Some(positioned);
                        } else {
                            container = container.child(positioned);
                        }
                    }

                    if is_cross_drop_target
                        && let Some(drag) = active_drag
                    {
                        let ins_y = (drag.insert_idx as f32 * stride - 1.0).clamp(0.0, total_h);
                        container = container.child(
                            div()
                                .absolute()
                                .left(px(metrics.row_margin_x + 4.0))
                                .right(px(metrics.row_margin_x + 4.0))
                                .top(px(ins_y))
                                .h(px(2.0))
                                .rounded_full()
                                .bg(check_fg),
                        );
                    }
                    if let Some(top) = deferred_top {
                        container = container.child(top);
                    }
                    list = list.child(container);
                } else {
                let mut quick_ghost: Option<(
                    String,
                    String,
                    Option<lynxmenu_protocol::MenuIcon>,
                    Option<Arc<RenderImage>>,
                    bool,
                    bool,
                    Option<String>,
                    bool,
                )> = None;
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
                            let is_quick_pressed =
                                pressed_uid == Some(idx as u64) && active_uid.is_none();
                            let is_quick_dragging = active_uid == Some(idx as u64);
                            if is_quick_dragging
                                && active_drag.is_some_and(|d| d.target_level == level)
                            {
                                let shown =
                                    crate::config::display_label_from(&renames, &label).to_string();
                                quick_ghost = Some((
                                    label.clone(),
                                    shown,
                                    icon.clone(),
                                    cached_image.cloned(),
                                    checked,
                                    radio,
                                    shortcut.clone(),
                                    false,
                                ));
                            }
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
                                .text_color(row_text_color)
                                .when(is_quick_dragging, |this| this.opacity(0.28))
                                .when(is_quick_pressed, |this| {
                                    this.cursor(CursorStyle::ClosedHand)
                                        .border_1()
                                        .border_color(lift_rim)
                                        .bg(elevated_bg.opacity(0.95))
                                        .shadow(lift_shadow.clone())
                                });

                            let row = if !disabled {
                                row.on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.begin_hold_drag(level, idx, cx);
                                        });
                                    }),
                                )
                                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.on_hover_row(level, idx, cx);
                                    });
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        if coord.should_suppress_click() {
                                            return;
                                        }
                                        coord.cancel_hold_drag();
                                        coord.activate_item(id, cx);
                                    });
                                }))
                            } else {
                                row.bg(transparent_black())
                            };

                            let is_rel_header = id == crate::shell_menu::CMD_COPY_RELATIVE_HEADER;
                            let rel_indent = crate::shell_menu::copy_relative_indent_px(id);
                            let shown_label = crate::config::display_label_from(&renames, &label);
                            let is_renamed = shown_label != label;
                            let display_mnemonic = (!is_renamed && (show_underline || show_accent))
                                .then_some(mnemonic)
                                .flatten();
                            let row_accent = accent_hint_color.map(|c| if disabled { c.opacity(0.38) } else { c });
                            let mut left = h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .when(rel_indent > 0.0 && !rtl, |this| this.pl(px(rel_indent)))
                                .when(rel_indent > 0.0 && rtl, |this| this.pr(px(rel_indent)))
                                .when(rtl, |this| this.flex_row_reverse());
                            if is_rel_header {
                                left = left
                                    .text_size(px(11.))
                                    .text_color(secondary_fg)
                                    .child(shown_label.to_string());
                            } else {
                                match leading_layout {
                                LeadingLayout::None => {
                                    left = left.child(render_menu_label(shown_label, display_mnemonic, row_accent, rtl));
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
                                        solar_secondary_color,
                                        icon_pack,
                                        solar_icon_style,
                                        cx,
                                    );
                                    left = left
                                        .gap(px(12.))
                                        .child(icon_el)
                                        .child(render_menu_label(shown_label, display_mnemonic, row_accent, rtl));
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
                                        solar_secondary_color,
                                        icon_pack,
                                        solar_icon_style,
                                        cx,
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
                                                    icon_pack,
                                                    solar_icon_style,
                                                    cx,
                                                ))
                                                .child(icon_el),
                                        )
                                        .child(render_menu_label(shown_label, display_mnemonic, row_accent, rtl));
                                }
                            }
                            }

                            let row = row.child(left);
                            let keycap_mnemonic = (!is_renamed && show_keycap).then_some(mnemonic).flatten();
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
                                            .text_size(if is_rel_header || is_terminal {
                                                px(11.)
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
                            let row = if !disabled && !is_quick_pressed && !is_quick_dragging {
                                crate::ui_tweaks::animated_hover_surface(
                                    row,
                                    hover_surface_id(
                                        "menu-item-hover",
                                        appear_seq,
                                        (idx as u64) << 32 | u64::from(id),
                                    ),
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
                            let is_quick_pressed =
                                pressed_uid == Some(idx as u64) && active_uid.is_none();
                            let is_quick_dragging = active_uid == Some(idx as u64);
                            let sub_key = crate::config::normalize_item_key(&label);
                            let is_drop_into = drop_into_path.is_some_and(|p| {
                                p == crate::config::join_menu_path(&panel_path, &sub_key)
                            });
                            if is_quick_dragging
                                && active_drag.is_some_and(|d| d.target_level == level)
                            {
                                let shown =
                                    crate::config::display_label_from(&renames, &label).to_string();
                                quick_ghost = Some((
                                    label.clone(),
                                    shown,
                                    icon.clone(),
                                    cached_image.cloned(),
                                    false,
                                    false,
                                    None,
                                    true,
                                ));
                            }
                            let can_open = !disabled && !children.is_empty();
                            let icon_color = if !can_open {
                                disabled_fg
                            } else if is_drop_into {
                                check_fg
                            } else {
                                icon_fg
                            };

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
                                .text_color(if !can_open { disabled_fg } else { fg })
                                .when(is_quick_dragging, |this| this.opacity(0.28))
                                .when(is_quick_pressed, |this| {
                                    this.cursor(CursorStyle::ClosedHand)
                                        .border_1()
                                        .border_color(lift_rim)
                                        .bg(elevated_bg.opacity(0.95))
                                        .shadow(lift_shadow.clone())
                                })
                                .when(is_drop_into, |this| {
                                    this.border_1()
                                        .border_color(check_fg.opacity(0.85))
                                        .bg(check_fg.opacity(if is_dark { 0.20 } else { 0.14 }))
                                });

                            let row = if can_open {
                                row.on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.begin_hold_drag(level, idx, cx);
                                        });
                                    }),
                                )
                                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.on_hover_row(level, idx, cx);
                                    });
                                }))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.coordinator.update(cx, |coord, cx| {
                                        if coord.should_suppress_click() {
                                            return;
                                        }
                                        coord.cancel_hold_drag();
                                        if !coord.try_activate_direct_submenu(level, idx, cx) {
                                            coord.open_submenu_at(level, idx, false, cx);
                                        }
                                    });
                                }))
                            } else {
                                row.bg(transparent_black())
                            };

                            let shown_label = crate::config::display_label_from(&renames, &label);
                            let is_renamed = shown_label != label;
                            let display_mnemonic = (!is_renamed && (show_underline || show_accent))
                                .then_some(mnemonic)
                                .flatten();
                            let row_accent = accent_hint_color.map(|c| if !can_open { c.opacity(0.38) } else { c });
                            let mut sub_left = h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .when(rtl, |this| this.flex_row_reverse());
                            match leading_layout {
                                LeadingLayout::None => {
                                    sub_left = sub_left.child(render_menu_label(shown_label, display_mnemonic, row_accent, rtl));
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
                                        solar_secondary_color,
                                        icon_pack,
                                        solar_icon_style,
                                        cx,
                                    );
                                    sub_left = sub_left
                                        .gap(px(12.))
                                        .child(icon_el)
                                        .child(render_menu_label(shown_label, display_mnemonic, row_accent, rtl));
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
                                        solar_secondary_color,
                                        icon_pack,
                                        solar_icon_style,
                                        cx,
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
                                                    false,
                                                    false,
                                                    icon_color,
                                                    icon_pack,
                                                    solar_icon_style,
                                                    cx,
                                                ))
                                                .child(icon_el),
                                        )
                                        .child(render_menu_label(shown_label, display_mnemonic, row_accent, rtl));
                                }
                            }

                            let keycap_mnemonic = (!is_renamed && show_keycap).then_some(mnemonic).flatten();
                            let mut sub_right = h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(6.))
                                .when(rtl, |this| this.flex_row_reverse());
                            if is_drop_into {
                                let s = crate::i18n::active_language().strings();
                                sub_right = sub_right.child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(9999.))
                                        .bg(check_fg.opacity(if is_dark { 0.24 } else { 0.16 }))
                                        .text_size(px(10.))
                                        .font_semibold()
                                        .text_color(if is_dark { fg } else { check_fg })
                                        .child(s.menu_edit_drop_into),
                                );
                            }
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
                                sub_right.child(crate::icons::render_menu_icon(
                                    if rtl {
                                        crate::icons::MenuIconKind::ChevronLeft
                                    } else {
                                        crate::icons::MenuIconKind::ChevronRight
                                    },
                                    icon_pack,
                                    solar_icon_style,
                                    px(12.),
                                    if !can_open { disabled_fg } else { secondary_fg },
                                    None,
                                    cx,
                                ))
                            };
                            let row = row.child(sub_left).child(sub_right);
                            let row = if can_open
                                && !is_quick_pressed
                                && !is_quick_dragging
                                && !is_drop_into
                            {
                                crate::ui_tweaks::animated_hover_surface(
                                    row,
                                    hover_surface_id("menu-sub-hover", appear_seq, idx as u64),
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
                if let Some(drag) = active_drag {
                    let show_line = drag.target_level == level
                        && drop_into_path.is_none()
                        && (drag.source_level != level
                            || (drag.insert_idx != drag.current_idx
                                && drag.insert_idx != drag.current_idx + 1));
                    if show_line
                        && let Some(ins_y) = insert_line_y(&normal_slots, drag.insert_idx)
                    {
                        let line_mx = metrics.row_margin_x + if is_bento { 9.0 } else { 4.0 };
                        list = list.child(
                            div()
                                .absolute()
                                .left(px(line_mx))
                                .right(px(line_mx))
                                .top(px(ins_y))
                                .h(px(2.0))
                                .rounded_full()
                                .bg(check_fg),
                        );
                    }
                    if drag.source_level == level
                        && drag.target_level == level
                        && drop_into_path.is_none()
                        && let Some((
                            g_label,
                            g_shown,
                            g_icon,
                            g_img,
                            g_checked,
                            g_radio,
                            g_shortcut,
                            g_is_sub,
                        )) = quick_ghost
                    {
                        let dy = (drag.current_screen.1 - drag.start_screen.1) as f32 / panel_scale;
                        let max_y = (normal_total_h - metrics.row_height - 2.0).max(2.0);
                        let float_y = (drag.origin_slot_y + dy).clamp(2.0, max_y);
                        let ghost_mx = metrics.row_margin_x + if is_bento { 5.0 } else { 0.0 };
                        let g_is_danger = is_modern && is_danger_menu_label(&g_label);
                        let g_text_fg = if g_is_danger { danger_fg } else { fg };
                        let g_icon_fg = if g_is_danger {
                            danger_fg
                        } else if !separate_check_gutter && g_checked {
                            check_fg
                        } else {
                            icon_fg
                        };
                        let mut g_left = h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .when(rtl, |this| this.flex_row_reverse());
                        match leading_layout {
                            LeadingLayout::None => {
                                g_left = g_left.child(render_menu_label(&g_shown, None, None, rtl));
                            }
                            LeadingLayout::Single => {
                                g_left = g_left
                                    .gap(px(12.))
                                    .child(render_icon_slot(
                                        g_icon.as_ref(),
                                        g_img.as_ref(),
                                        &g_label,
                                        g_checked,
                                        g_radio,
                                        false,
                                        false,
                                        g_icon_fg,
                                        solar_secondary_color,
                                        icon_pack,
                                        solar_icon_style,
                                        cx,
                                    ))
                                    .child(render_menu_label(&g_shown, None, None, rtl));
                            }
                            LeadingLayout::CheckAndIcon => {
                                g_left = g_left
                                    .child(
                                        h_flex()
                                            .gap(px(10.))
                                            .items_center()
                                            .flex_shrink_0()
                                            .when(rtl, |this| this.flex_row_reverse().ml(px(12.)))
                                            .when(!rtl, |this| this.mr(px(12.)))
                                            .child(render_check_indicator(
                                                g_checked,
                                                g_radio,
                                                check_fg,
                                                icon_pack,
                                                solar_icon_style,
                                                cx,
                                            ))
                                            .child(render_icon_slot(
                                                g_icon.as_ref(),
                                                g_img.as_ref(),
                                                &g_label,
                                                g_checked,
                                                g_radio,
                                                true,
                                                false,
                                                g_icon_fg,
                                                solar_secondary_color,
                                                icon_pack,
                                                solar_icon_style,
                                                cx,
                                            )),
                                    )
                                    .child(render_menu_label(&g_shown, None, None, rtl));
                            }
                        }
                        let mut ghost = h_flex()
                            .absolute()
                            .left(px(ghost_mx))
                            .right(px(ghost_mx))
                            .top(px(float_y))
                            .h(px(metrics.row_height))
                            .px(row_px)
                            .gap(px(12.))
                            .items_center()
                            .justify_between()
                            .when(rtl, |this| this.flex_row_reverse())
                            .rounded(px(metrics.item_radius))
                            .border_1()
                            .border_color(lift_rim)
                            .bg(elevated_bg.opacity(0.96))
                            .shadow(lift_shadow.clone())
                            .text_size(px(metrics.font_size))
                            .when(is_m3_expressive, |this| this.font_semibold())
                            .when(use_medium_font, |this| this.font_medium())
                            .text_color(g_text_fg)
                            .child(g_left);
                        if g_is_sub {
                            ghost = ghost.child(crate::icons::render_menu_icon(
                                if rtl {
                                    crate::icons::MenuIconKind::ChevronLeft
                                } else {
                                    crate::icons::MenuIconKind::ChevronRight
                                },
                                icon_pack,
                                solar_icon_style,
                                px(12.),
                                secondary_fg,
                                None,
                                cx,
                            ));
                        } else if let Some(sc) = g_shortcut {
                            ghost = ghost.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(if is_terminal {
                                        px(11.)
                                    } else {
                                        px(12.)
                                    })
                                    .text_color(secondary_fg)
                                    .child(sc),
                            );
                        }
                        list = list.child(ghost);
                    }
                }
                }
                if let Some(bar) = quick_bar.take() {
                    if has_items && (!is_bento || edit_mode) {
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
                if show_edit_footer {
                    let s = crate::i18n::active_language().strings();
                    let fh = edit_footer_height(compact);
                    list = list.child(render_menu_separator(metrics, divider_bg, menu_theme));
                    if edit_mode && creating_submenu {
                        if let Some(input) = self.submenu_input.clone() {
                            let input_for_btn = input.clone();
                            let done_bg = check_fg.opacity(if is_dark { 0.24 } else { 0.16 });
                            let done_hover = check_fg.opacity(if is_dark { 0.36 } else { 0.24 });
                            let done_fg = if is_dark { fg } else { check_fg };
                            list = list.child(
                                h_flex()
                                    .w_full()
                                    .h(px(EDIT_CREATE_ROW_HEIGHT))
                                    .px(px(metrics.row_margin_x + 2.0))
                                    .gap(px(4.))
                                    .items_center()
                                    .when(rtl, |this| this.flex_row_reverse())
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .h(px(26.))
                                            .px(px(8.))
                                            .items_center()
                                            .rounded(px(metrics.item_radius.min(8.0)))
                                            .bg(hover_bg.opacity(0.65))
                                            .border_1()
                                            .border_color(check_fg.opacity(0.45))
                                            .child(
                                                Input::new(&input)
                                                    .with_size(Size::Small)
                                                    .appearance(false)
                                                    .bordered(false)
                                                    .focus_bordered(false)
                                                    .p_0()
                                                    .w_full()
                                                    .text_xs()
                                                    .text_color(fg),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .id("edit-create-sub-btn")
                                            .flex_shrink_0()
                                            .h(px(26.))
                                            .px(px(8.))
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(metrics.item_radius.min(8.0)))
                                            .bg(done_bg)
                                            .text_size(px(11.))
                                            .font_semibold()
                                            .text_color(done_fg)
                                            .hover(move |st| st.bg(done_hover))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                let name =
                                                    input_for_btn.read(cx).value().to_string();
                                                input_for_btn.update(cx, |st, cx| {
                                                    st.set_value("", window, cx);
                                                });
                                                this.coordinator.update(cx, |coord, cx| {
                                                    coord.create_custom_submenu(name, cx);
                                                });
                                            }))
                                            .child(s.menu_edit_create),
                                    ),
                            );
                        }
                    }
                    let footer = if edit_mode {
                        let done_bg = check_fg.opacity(if is_dark { 0.22 } else { 0.16 });
                        let done_hover = check_fg.opacity(if is_dark { 0.34 } else { 0.24 });
                        let done_fg = if is_dark { fg } else { check_fg };
                        h_flex()
                            .w_full()
                            .h(px(fh))
                            .px(px(metrics.row_margin_x + 2.0))
                            .gap(px(4.))
                            .items_center()
                            .justify_between()
                            .when(rtl, |this| this.flex_row_reverse())
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .child(
                                h_flex()
                                    .id("edit-new-submenu-btn")
                                    .h(px(fh - 6.0))
                                    .px(px(6.))
                                    .gap(px(4.))
                                    .items_center()
                                    .rounded(px(metrics.item_radius.min(8.0)))
                                    .text_size(px(11.5))
                                    .text_color(if creating_submenu { fg } else { secondary_fg })
                                    .when(creating_submenu, |this| this.bg(hover_bg))
                                    .hover(move |st| st.bg(hover_bg).text_color(fg))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.set_creating_submenu(!coord.creating_submenu, cx);
                                        });
                                    }))
                                    .child(crate::icons::render_menu_icon(
                                        crate::icons::MenuIconKind::FolderPlus,
                                        icon_pack,
                                        solar_icon_style,
                                        px(13.),
                                        if creating_submenu { check_fg } else { secondary_fg },
                                        solar_secondary_color,
                                        cx,
                                    ))
                                    .child(s.menu_edit_new_submenu),
                            )
                            .child(
                                h_flex()
                                    .flex_shrink_0()
                                    .gap(px(4.))
                                    .items_center()
                                    .when(rtl, |this| this.flex_row_reverse())
                                    .when(has_custom_layout, |this| {
                                        this.child(
                                            h_flex()
                                                .id("edit-reset-btn")
                                                .h(px(fh - 6.0))
                                                .px(px(7.))
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(metrics.item_radius.min(8.0)))
                                                .text_size(px(11.5))
                                                .text_color(secondary_fg)
                                                .hover(move |st| st.bg(hover_bg).text_color(fg))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.coordinator.update(cx, |coord, cx| {
                                                        coord.reset_layout(cx);
                                                    });
                                                }))
                                                .child(s.menu_edit_reset),
                                        )
                                    })
                                    .child(
                                        h_flex()
                                            .id("edit-done-btn")
                                            .h(px(fh - 6.0))
                                            .px(px(9.))
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(metrics.item_radius.min(8.0)))
                                            .bg(done_bg)
                                            .text_size(px(11.5))
                                            .font_semibold()
                                            .text_color(done_fg)
                                            .hover(move |st| st.bg(done_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.coordinator.update(cx, |coord, cx| {
                                                    coord.toggle_edit_mode(cx);
                                                });
                                            }))
                                            .child(s.menu_edit_done),
                                    ),
                            )
                            .into_any_element()
                    } else {
                        h_flex()
                            .id("edit-mode-toggle")
                            .mx(px(metrics.row_margin_x))
                            .h(px(fh))
                            .px(row_px)
                            .gap(px(8.))
                            .items_center()
                            .justify_between()
                            .rounded(px(metrics.item_radius))
                            .text_size(px(12.))
                            .text_color(secondary_fg)
                            .when(rtl, |this| this.flex_row_reverse())
                            .hover(move |st| st.bg(hover_bg).text_color(fg))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.coordinator.update(cx, |coord, cx| {
                                    coord.toggle_edit_mode(cx);
                                });
                            }))
                            .child(
                                h_flex()
                                    .gap(px(8.))
                                    .items_center()
                                    .when(rtl, |this| this.flex_row_reverse())
                                    .child(crate::icons::render_menu_icon(
                                        crate::icons::MenuIconKind::Pencil,
                                        icon_pack,
                                        solar_icon_style,
                                        px(13.),
                                        secondary_fg,
                                        solar_secondary_color,
                                        cx,
                                    ))
                                    .child(s.menu_edit_mode),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(secondary_fg.opacity(0.65))
                                    .child("Ctrl+E"),
                            )
                            .into_any_element()
                    };
                    list = list.child(footer);
                }
                if let Some(ver) = ready_update_version {
                    let s = crate::i18n::active_language().strings();
                    let fh = edit_footer_height(compact);
                    let pill_bg = check_fg.opacity(if is_dark { 0.22 } else { 0.14 });
                    let pill_fg = if is_dark { fg } else { check_fg };
                    list = list.child(render_menu_separator(metrics, divider_bg, menu_theme));
                    list = list.child(
                        h_flex()
                            .id("ready-update-btn")
                            .mx(px(metrics.row_margin_x))
                            .h(px(fh))
                            .px(row_px)
                            .gap(px(8.))
                            .items_center()
                            .justify_between()
                            .rounded(px(metrics.item_radius.min(8.0)))
                            .text_size(px(12.))
                            .text_color(fg)
                            .when(rtl, |this| this.flex_row_reverse())
                            .hover(move |st| st.bg(hover_bg))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                let cb = this.coordinator.update(cx, |coord, cx| {
                                    let cb = coord.on_install_update.clone();
                                    coord.finish(0, cx);
                                    cb
                                });
                                if let Some(cb) = cb {
                                    cb(cx);
                                }
                            }))
                            .child(
                                h_flex()
                                    .gap(px(8.))
                                    .items_center()
                                    .min_w_0()
                                    .when(rtl, |this| this.flex_row_reverse())
                                    .child(crate::icons::render_menu_icon(
                                        crate::icons::MenuIconKind::RefreshCw,
                                        icon_pack,
                                        solar_icon_style,
                                        px(13.),
                                        check_fg,
                                        solar_secondary_color,
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .truncate()
                                            .font_medium()
                                            .child(format!("{} (v{ver})", s.tray_update_ready)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .rounded(px(metrics.item_radius.min(6.0)))
                                    .bg(pill_bg)
                                    .px(px(7.))
                                    .py(px(1.5))
                                    .text_size(px(10.5))
                                    .font_semibold()
                                    .text_color(pill_fg)
                                    .child(s.update_install_now_btn),
                            ),
                    );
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
            .bg(surface_bg)
            .when(is_any_dragging, |this| this.cursor(CursorStyle::ClosedHand))
            .when(is_cross_drop_target && !is_transparent_canvas, |this| {
                this.border_1().border_color(check_fg.opacity(0.75))
            })
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.coordinator.update(cx, |coord, cx| {
                        coord.cancel_hold_drag();
                        if coord.drag_state.is_some() {
                            coord.end_drag_reorder(cx);
                        }
                    });
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.coordinator.update(cx, |coord, cx| {
                        coord.cancel_hold_drag();
                        if coord.drag_state.is_some() {
                            coord.end_drag_reorder(cx);
                        }
                    });
                }),
            );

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

        let body = if !is_hidden && !is_edit_mode && appear_seq != 0 {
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
                .when(is_cross_drop_target, |this| {
                    this.border_1().border_color(check_fg.opacity(0.80))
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
                .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
                .when(
                    glass_style == Some(crate::liquid_glass::GlassStyle::LiquidGlass),
                    |this| {
                        this.on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, _cx| {
                            let scale = window.scale_factor().max(0.5);
                            let nx = f32::from(event.position.x) * scale;
                            let ny = f32::from(event.position.y) * scale;
                            let moved_enough = this.last_glass_cursor.is_none_or(|(ox, oy)| {
                                (nx - ox).abs() >= 3.0 || (ny - oy).abs() >= 3.0
                            });
                            if moved_enough {
                                this.last_glass_cursor = Some((nx, ny));
                                crate::liquid_glass::update_panel_glass_interaction(
                                    this.hwnd_raw,
                                    this.last_glass_cursor,
                                    this.last_glass_pill,
                                );
                                window.refresh();
                            }
                        }))
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.coordinator.update(cx, |coord, cx| {
                            coord.finish(0, cx);
                        });
                    }),
                )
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
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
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
    fn apply_insert_move_handles_forward_backward_and_noop() {
        let mut items = vec!["a", "b", "c", "d"];
        assert!(!apply_insert_move(&mut items, 1, 1));
        assert!(!apply_insert_move(&mut items, 1, 2));
        assert!(!apply_insert_move(&mut items, 9, 0));
        assert_eq!(items, vec!["a", "b", "c", "d"]);

        assert!(apply_insert_move(&mut items, 0, 3));
        assert_eq!(items, vec!["b", "c", "a", "d"]);

        assert!(apply_insert_move(&mut items, 3, 1));
        assert_eq!(items, vec!["b", "d", "c", "a"]);

        assert!(apply_insert_move(&mut items, 0, 4));
        assert_eq!(items, vec!["d", "c", "a", "b"]);
    }

    #[test]
    fn normal_row_slots_skips_separators_and_tracks_exact_y() {
        let metrics = MenuMetrics::for_style(false, crate::config::MenuTheme::Windows11);
        let mk_item = |id: u32, label: &str| MenuEntry::Item {
            id,
            label: label.into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        };
        let items = vec![mk_item(1, "Open"), MenuEntry::Separator, mk_item(2, "Delete")];
        let (slots, total_h) = normal_row_slots(
            &[],
            &items,
            metrics,
            false,
            crate::config::MenuTheme::Windows11,
            false,
        );
        assert_eq!(slots.len(), 2);
        assert_eq!((slots[0].item_idx, slots[0].logical_idx), (0, 0));
        assert_eq!((slots[1].item_idx, slots[1].logical_idx), (2, 1));
        assert_eq!(slots[0].y, metrics.menu_pad_y);
        assert_eq!(
            slots[1].y,
            metrics.menu_pad_y + metrics.row_height + metrics.row_gap + metrics.sep_height + metrics.row_gap
        );
        assert!(total_h > slots[1].y + slots[1].h);

        assert_eq!(insert_slot_from_y(&slots, slots[0].y + 1.0), 0);
        assert_eq!(insert_slot_from_y(&slots, slots[0].y + slots[0].h * 0.8), 1);
        assert_eq!(insert_slot_from_y(&slots, slots[1].y + slots[1].h * 0.8), 2);
        assert!(insert_line_y(&slots, 1).is_some_and(|y| y > slots[0].y + slots[0].h && y < slots[1].y));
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

        // Card-to-card chrome (card_pad_y + 1px border + card_gap + 1px border + card_pad_y)
        // must match sep_height + 2 * row_gap for both Standard and Compact densities.
        for compact in [false, true] {
            let m = MenuMetrics::for_style(compact, crate::config::MenuTheme::BentoGrid);
            let (_, card_gap, card_pad_y, _) = bento_geometry(compact);
            assert_eq!(card_pad_y * 2.0 + 2.0 + card_gap, m.sep_height + 2.0 * m.row_gap);
        }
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
            estimate_width(
                &actions,
                &items,
                true,
                false,
                crate::config::MenuTheme::Windows11,
                false,
                false,
                &BTreeMap::new(),
            ),
            328.0
        );
        assert_eq!(
            estimate_width(
                &actions,
                &items,
                true,
                false,
                crate::config::MenuTheme::Windows11,
                false,
                true,
                &BTreeMap::new(),
            ),
            BASE_MENU_WIDTH
        );
        let icon_only_std = MenuMetrics::STANDARD.with_quick_bar_icon_only(false, true);
        let icon_only_cmp = MenuMetrics::COMPACT.with_quick_bar_icon_only(true, true);
        assert_eq!(icon_only_std.top_bar_height, TOP_BAR_HEIGHT_ICON_ONLY);
        assert_eq!(icon_only_cmp.top_bar_height, TOP_BAR_HEIGHT_COMPACT_ICON_ONLY);
        assert_eq!(
            row_logical_y(&actions, &items, 0, icon_only_std, false),
            MENU_PAD_Y + TOP_BAR_HEIGHT_ICON_ONLY + SEP_HEIGHT + ROW_GAP
        );
        assert_eq!(
            row_logical_y(&actions, &items, 0, icon_only_cmp, false),
            MenuMetrics::COMPACT.menu_pad_y
                + TOP_BAR_HEIGHT_COMPACT_ICON_ONLY
                + SEP_HEIGHT
                + MenuMetrics::COMPACT.row_gap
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
        let w = estimate_width(
            &[],
            &view_items,
            false,
            false,
            crate::config::MenuTheme::Windows11,
            false,
            false,
            &BTreeMap::new(),
        );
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
        let sort_w = estimate_width(
            &[],
            &desktop_sort_items,
            false,
            false,
            crate::config::MenuTheme::Windows11,
            false,
            false,
            &BTreeMap::new(),
        );
        assert!(
            (MIN_SUBMENU_WIDTH..=140.0).contains(&sort_w),
            "unexpected desktop sort submenu width {sort_w}"
        );
        // Long shell labels like "Microsoft Word Document" must not clip at BASE_MENU_WIDTH.
        let long_new = vec![MenuEntry::Item {
            id: 7,
            label: "Microsoft Word Document".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: Some(MenuIcon::Named("file".into())),
            mnemonic: None,
        }];
        let long_w = estimate_width(
            &[],
            &long_new,
            false,
            false,
            crate::config::MenuTheme::Windows11,
            false,
            false,
            &BTreeMap::new(),
        );
        assert!(long_w >= 225.0 && long_w <= MAX_MENU_WIDTH, "unexpected width {long_w}");
        // Edit mode expands submenu width to fit drag grip, icon slot, rename + hide/delete, and full label.
        let edit_w = estimate_width(
            &[],
            &desktop_sort_items,
            false,
            false,
            crate::config::MenuTheme::Windows11,
            true,
            false,
            &BTreeMap::new(),
        );
        assert!(edit_w >= 176.0, "expected edit submenu width >= 176, got {edit_w}");

        let mut renames = BTreeMap::new();
        renames.insert("name".into(), "A very long custom item name".into());
        let renamed_w = estimate_width(
            &[],
            &desktop_sort_items,
            false,
            false,
            crate::config::MenuTheme::Windows11,
            false,
            false,
            &renames,
        );
        assert!(renamed_w > sort_w, "expected renamed width {renamed_w} > {sort_w}");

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
            38.0
        );
        assert_eq!(
            estimate_height(&[], &single_submenu, 500.0, MenuMetrics::LYNX_COMPACT),
            31.0
        );
        assert_eq!(
            estimate_height(
                &[],
                &single_submenu,
                500.0,
                MenuMetrics::LIQUID_GLASS_STANDARD
            ),
            38.0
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

    #[test]
    fn compile_cursor_masks_encodes_outline_fill_and_transparency() {
        let (and_mask, xor_mask) = compile_cursor_masks(&[".#W."]);
        // Centered vertically at y=15, horizontally at x=14..18 (byte 1 = x 8..15, byte 2 = x 16..23).
        let row_base = 15 * 4;
        // x=14 ('.') transparent: AND=1, XOR=0
        assert_ne!(and_mask[row_base + 1] & (1 << 1), 0);
        assert_eq!(xor_mask[row_base + 1] & (1 << 1), 0);
        // x=15 ('#') black outline: AND=0, XOR=0
        assert_eq!(and_mask[row_base + 1] & 1, 0);
        assert_eq!(xor_mask[row_base + 1] & 1, 0);
        // x=16 ('W') white fill: AND=0, XOR=1
        assert_eq!(and_mask[row_base + 2] & (1 << 7), 0);
        assert_ne!(xor_mask[row_base + 2] & (1 << 7), 0);
        // Top-left pixel remains transparent.
        assert_eq!(and_mask[0], 0xFF);
        assert_eq!(xor_mask[0], 0x00);
    }

    #[test]
    fn hidden_items_filter_top_actions_and_keep_edit_mode_accessible() {
        let raw_top = vec![
            TopAction {
                id: 1,
                label: "Copy".into(),
                disabled: false,
                icon: None,
                mnemonic: Some('c'),
            },
            TopAction {
                id: 2,
                label: "Share".into(),
                disabled: false,
                icon: None,
                mnemonic: Some('h'),
            },
        ];
        let mut profile = crate::config::MenuProfile::default();
        assert!(profile.toggle_hidden_item("share"));
        let normal = visible_top_actions(&raw_top, &profile, false);
        assert_eq!(normal.len(), 1);
        assert_eq!(normal[0].label, "Copy");
        assert_eq!(visible_top_actions(&raw_top, &profile, true).len(), 2);
        // Even with zero visible entries, edit mode remains accessible when items are hidden.
        assert!(can_open_edit_mode(&[], &[], &profile));
        assert!(can_open_edit_mode(&[], &raw_top, &crate::config::MenuProfile::default()));
    }

    #[test]
    fn place_edit_pill_positions_outside_corner_and_flips_above_bottom_edge() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        // Below cursor (flip_y = false): centered on upper-right corner (320, 100) (+12px shadow padding).
        let (x, y, w, h) =
            place_edit_pill_rect((100, 100, 220, 300), 1.0, work, false, false, 108.0);
        assert_eq!((w, h), (132, 50));
        assert_eq!(x + w / 2, 320); // pill center X == menu right edge
        assert_eq!(y + h / 2, 100); // pill center Y == menu top edge

        // Above cursor (flip_y = true): centered on bottom-right corner (320, 400).
        let (ax, ay, _, _) =
            place_edit_pill_rect((100, 100, 220, 300), 1.0, work, false, true, 108.0);
        assert_eq!(ax + w / 2, 320);
        assert_eq!(ay + h / 2, 400);

        // RTL below cursor centers on upper-left corner (100, 100).
        let (rx, ry, _, _) =
            place_edit_pill_rect((100, 100, 220, 300), 1.0, work, true, false, 108.0);
        assert_eq!(rx + w / 2, 100);
        assert_eq!(ry + h / 2, 100);

        // Below cursor near top edge flips down to bottom-right corner (320, 304).
        let (_tx, ty, _, _) =
            place_edit_pill_rect((100, 4, 220, 300), 1.0, work, false, false, 108.0);
        assert_eq!(ty + h / 2, 304);

        // Above cursor near bottom edge flips up to top-right corner (320, 735).
        let (_fx, fy, _, _) =
            place_edit_pill_rect((100, 735, 220, 300), 1.0, work, false, true, 108.0);
        assert_eq!(fy + h / 2, 735);
    }

    #[test]
    fn hydrate_lazy_submenus_preserves_moved_item_for_root_outside_edit_mode() {
        let mut profile = crate::config::MenuProfile::default();
        profile
            .item_moves
            .insert("downloadlist.txt".into(), String::new());

        let cached_raw = vec![MenuEntry::Submenu {
            label: "App extensions".into(),
            disabled: false,
            children: vec![MenuEntry::Submenu {
                label: "New+".into(),
                disabled: false,
                children: vec![MenuEntry::Item {
                    id: 0x20001,
                    label: "DownloadList.txt".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: None,
                    mnemonic: None,
                }],
                icon: None,
                mnemonic: None,
            }],
            icon: None,
            mnemonic: None,
        }];
        let mut live_raw = vec![MenuEntry::Submenu {
            label: "App extensions".into(),
            disabled: false,
            children: vec![MenuEntry::Submenu {
                label: "New+".into(),
                disabled: false,
                children: vec![crate::shell_menu::loading_placeholder()],
                icon: None,
                mnemonic: None,
            }],
            icon: None,
            mnemonic: None,
        }];
        let lazy: std::collections::HashSet<String> = ["new+".into()].into_iter().collect();

        let to_fill =
            hydrate_lazy_submenus_for_moves(&mut live_raw, &cached_raw, &lazy, &profile.item_moves);
        assert_eq!(to_fill, vec!["new+".to_string()]);

        let laid_out =
            crate::config::apply_menu_layout_for_context(live_raw, &profile, "desktop_bg", false);
        assert!(laid_out.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, .. } if label == "DownloadList.txt"
        )));
    }

    #[test]
    fn hover_surface_id_resets_across_opens_and_stays_unique_within_open() {
        let slot_a = (3u64 << 32) | 100;
        let slot_b = (4u64 << 32) | 100;
        assert_ne!(
            hover_surface_id("menu-item-hover", 1, slot_a),
            hover_surface_id("menu-item-hover", 2, slot_a)
        );
        assert_ne!(
            hover_surface_id("menu-item-hover", 7, slot_a),
            hover_surface_id("menu-item-hover", 7, slot_b)
        );
    }

    #[test]
    fn popup_and_edit_pill_shadows_fade_before_window_edges() {
        // Mirrors GPUI D3D11 `blurred_rounded_rect` where `s = blur_radius * sqrt(2)`.
        fn erfc(x: f32) -> f32 {
            let z = x.abs();
            let t = 1.0 / (1.0 + 0.327_591_1 * z);
            let poly = (((((1.061_405_4 * t - 1.453_152) * t) + 1.421_413_7) * t
                - 0.284_496_74)
                * t
                + 0.254_829_6)
                * t;
            let e = poly * (-z * z).exp();
            if x >= 0.0 { e } else { 2.0 - e }
        }
        fn edge_alpha(shadows: &[BoxShadow], pad_x: f32, pad_top: f32, pad_bottom: f32) -> [f32; 4] {
            let mut totals = [0.0_f32; 4];
            for s in shadows {
                let blur = f32::from(s.blur_radius);
                let ox = f32::from(s.offset.x);
                let oy = f32::from(s.offset.y);
                let dists = [pad_x + ox, pad_x - ox, pad_top + oy, pad_bottom - oy];
                for (i, d) in dists.into_iter().enumerate() {
                    let falloff = if blur == 0.0 {
                        if d <= 0.0 { 1.0 } else { 0.0 }
                    } else {
                        0.5 * erfc(d / (blur * std::f32::consts::SQRT_2))
                    };
                    totals[i] += s.color.a * falloff;
                }
            }
            totals
        }
        fn assert_unclipped(name: &str, shadows: &[BoxShadow], pad: (f32, f32, f32)) {
            let max_edge = edge_alpha(shadows, pad.0, pad.1, pad.2)
                .into_iter()
                .fold(0.0_f32, f32::max);
            assert!(
                max_edge * 255.0 < 1.0,
                "{name} shadow clips at edge: {:.2}/255",
                max_edge * 255.0
            );
        }

        for is_dark in [true, false] {
            let m3 = M3ExpressivePalette::resolve(is_dark, false, None, 100);
            assert_unclipped(
                "m3",
                &m3.shadow(),
                crate::config::MenuTheme::Material3Expressive
                    .shadow_padding()
                    .unwrap(),
            );
            let bento = BentoGridPalette::resolve(is_dark, false, None, 100);
            assert_unclipped(
                "bento",
                &bento.tray_shadow(),
                crate::config::MenuTheme::BentoGrid
                    .shadow_padding()
                    .unwrap(),
            );
            let calm = MinimalistPalette::resolve(is_dark, false, None, 100);
            assert_unclipped(
                "minimalist",
                &calm.shadow(),
                crate::config::MenuTheme::Minimalist
                    .shadow_padding()
                    .unwrap(),
            );
            let term = TerminalMonoPalette::resolve(is_dark, false, None, 100);
            assert_unclipped(
                "terminal",
                &term.shadow(),
                crate::config::MenuTheme::TerminalMono
                    .shadow_padding()
                    .unwrap(),
            );
            assert_unclipped(
                "edit_pill",
                &edit_pill_shadow(is_dark),
                (EDIT_PILL_PAD, EDIT_PILL_PAD, EDIT_PILL_PAD),
            );
        }
    }
}
