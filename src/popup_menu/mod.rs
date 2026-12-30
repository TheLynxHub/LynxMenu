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

mod coordinator;
mod coordinator_nav;
mod edit;
mod hotkeys;
mod layout;
mod render;
mod theme;
mod win32;
#[cfg(test)]
mod tests;

use edit::*;
pub use coordinator::PopupCoordinator;
use hotkeys::*;
use layout::*;
use render::*;
use theme::*;
use win32::*;
pub(crate) use win32::{
    apply_dwm_theme, configure_floating_transparent_hwnd, configure_persistent_dwm,
    disable_accent_blur, keep_backdrop_active, nc_frame_size, set_cloaked,
};
pub use layout::PopupWindow;
pub(crate) use layout::monitor_bounds_and_scale;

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
pub(super) fn clear_window_hover(window: &mut Window, cx: &mut App) {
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
pub(super) fn hover_surface_id(tag: &'static str, appear_seq: u64, slot: u64) -> (&'static str, u64) {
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


pub(in crate::popup_menu) struct OpenLevel {
    pub(super) parent_row: Option<usize>,
    pub(super) submenu_label: Option<String>,
    /// Full unfiltered quick-bar actions (populated only on level 0).
    pub(super) raw_top_actions: Vec<TopAction>,
    pub(super) top_actions: Vec<TopAction>,
    pub(super) top_images: Vec<Option<Arc<RenderImage>>>,
    /// Full un-reorganized tree (populated only on level 0 as the single source of truth).
    pub(super) raw_items: Vec<MenuEntry>,
    pub(super) items: Vec<MenuEntry>,
    pub(in crate::popup_menu) edit_items: Vec<EditRow>,
    pub(super) images: Vec<Option<Arc<RenderImage>>>,
    pub(super) backdrop: Option<crate::liquid_glass::ScreenBackdrop>,
    pub(super) highlighted: Option<usize>,
    pub(super) rect: (i32, i32, i32, i32),
    pub(super) scale: f32,
    pub(super) work: RECT,
    pub(super) version: u64,
}


pub(super) fn is_placeholder_only(children: &[MenuEntry]) -> bool {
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

pub(super) fn find_submenu_children_with_path<'a>(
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

pub(super) fn contains_moved_key(
    entries: &[MenuEntry],
    current_path: &str,
    item_moves: &std::collections::BTreeMap<String, String>,
) -> bool {
    entries.iter().any(|entry| match entry {
        MenuEntry::Separator | MenuEntry::Header { .. } => false,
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

pub(super) fn replace_placeholder_submenu_children(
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
pub(super) fn hydrate_lazy_submenus_for_moves(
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


pub(in crate::popup_menu) enum SessionMode {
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

