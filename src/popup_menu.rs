use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Image, ImageFormat,
    InteractiveElement as _, IntoElement, KeyDownEvent, ObjectFit, ParentElement as _, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    Subscription, Task,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, div, img, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rustclick_protocol::{MenuEntry, MenuIcon, MenuRequest};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetCursorPos, GetForegroundWindow, GetWindowRect, HWND_TOPMOST, SW_HIDE,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos, ShowWindow,
};
use windows::core::BOOL;

const MAX_LEVELS: usize = 4;
const MENU_WIDTH: f32 = 256.0;
const ROW_HEIGHT: f32 = 30.0;
const SEP_HEIGHT: f32 = 9.0;
const ROW_GAP: f32 = 1.0;
const MENU_PAD: f32 = 5.0;
const MENU_BORDER: f32 = 0.0; // Windows 11 DWM (`DWMWCP_ROUND` + `DWMWA_BORDER_COLOR`) draws the 1px border.
const MAX_MENU_HEIGHT: f32 = 520.0;
const DEFAULT_LOADING_HEIGHT: f32 = 264.0;
const SUBMENU_OVERLAP: f32 = 2.0;
const PRESHOW_WATCHDOG_MS: u64 = 900;
const SUBMENU_OPEN_DELAY_MS: u64 = 120;
const SUBMENU_CLOSE_DELAY_MS: u64 = 160;

/// Handle to the pre-warmed cascading popup window pool (root + up to 3 nested submenu levels).
pub type PopupWindow = Entity<PopupCoordinator>;

/// Opens a small pool of hidden `WindowKind::PopUp` windows at startup so root and cascading
/// submenu windows already have hot HWNDs, Direct3D11 swapchains, and DWM attributes.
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
                size: size(px(MENU_WIDTH), px(DEFAULT_LOADING_HEIGHT)),
            })),
            titlebar: None,
            focus: false,
            show: false,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };

        let task = cx.open_window(options, move |window, cx| {
            let hwnd_raw = extract_hwnd_raw(window);
            if hwnd_raw != 0 {
                let hwnd = HWND(hwnd_raw as *mut _);
                configure_persistent_dwm(hwnd);
                apply_dwm_theme(hwnd, cx.theme().is_dark(), cx.theme().border);
            }
            cx.new(|cx| MenuPanelView::new(level, hwnd_raw, coord_for_view, weak_coord, window, cx))
        });
        open_tasks.push((level, task));
    }

    cx.spawn(async move |cx| {
        for (level, task) in open_tasks {
            if let Ok(handle) = task.await {
                let _ = cx.update(|cx| {
                    let hwnd_raw = handle
                        .read_with(cx, |view, _| view.hwnd_raw)
                        .unwrap_or(0);
                    let scroll = handle
                        .read_with(cx, |view, _| view.scroll.clone())
                        .ok();
                    coordinator.update(cx, |coord, _| {
                        coord.register_panel(level, handle, hwnd_raw, scroll);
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

/// Populates (or hydrates in-place) the pre-warmed root popup with real Explorer menu items
/// and takes foreground keyboard focus.
pub fn show_menu_popup(
    handle: &PopupWindow,
    seq: u64,
    req: MenuRequest,
    reply: mpsc::SyncSender<u32>,
    cx: &mut App,
) {
    let root_handle = handle.update(cx, |coord, cx| coord.show_menu(seq, req, reply, cx));
    if let Some(root) = root_handle {
        let _ = root.update(cx, |view, window, cx| {
            window.focus(&view.focus, cx);
        });
    }
}

/// Live-updates a named submenu (such as `"More options"`) once asynchronous Windows shell
/// extensions finish loading in the background.
pub fn update_submenu_items(
    handle: &PopupWindow,
    seq: u64,
    submenu_label: &'static str,
    children: Vec<MenuEntry>,
    cx: &mut App,
) {
    handle.update(cx, |coord, cx| {
        coord.update_submenu(seq, submenu_label, children, cx);
    });
}

/// Updates DWM dark-mode and 1px rounded border color on all pre-warmed popup windows.
pub fn sync_popup_theme(handle: &PopupWindow, cx: &mut App) {
    let is_dark = cx.theme().is_dark();
    let border = cx.theme().border;
    for slot in handle.read(cx).panels.iter().flatten() {
        if slot.hwnd_raw != 0 {
            apply_dwm_theme(HWND(slot.hwnd_raw as *mut _), is_dark, border);
        }
    }
}

/// Returns the current cursor position in physical screen pixels (used by the Preview button).
pub fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&raw mut pt) };
    (pt.x, pt.y)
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

/// Configures rounded corners and disables DWM's slow ~150ms open/close fade transition once.
fn configure_persistent_dwm(hwnd: HWND) {
    let corner = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
    let disable_transitions = BOOL(1);
    unsafe {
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

/// Applies DWM dark mode and exact `theme.border` color to the native Windows 11 rounded border.
fn apply_dwm_theme(hwnd: HWND, is_dark: bool, border: gpui_kit::Hsla) {
    let use_dark = BOOL::from(is_dark);
    let rgba = border.to_rgb();
    let r = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    let colorref: u32 = r | (g << 8) | (b << 16);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const use_dark).cast(),
            size_of::<BOOL>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const colorref).cast(),
            size_of::<u32>() as u32,
        );
    }
}

fn content_height(entries: &[MenuEntry]) -> f32 {
    let inner: f32 = entries
        .iter()
        .map(|e| match e {
            MenuEntry::Separator => SEP_HEIGHT,
            MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => ROW_HEIGHT,
        })
        .sum();
    let gaps = entries.len().saturating_sub(1) as f32 * ROW_GAP;
    inner + gaps + MENU_PAD * 2.0 + MENU_BORDER
}

fn estimate_height(entries: &[MenuEntry]) -> f32 {
    // Add 2px rounding cushion for fractional DPI scales (e.g. 125% / 150%) so the bottom border never clips.
    (content_height(entries) + 2.0).clamp(48.0, MAX_MENU_HEIGHT)
}

fn row_logical_y(entries: &[MenuEntry], row_idx: usize) -> f32 {
    let mut y = MENU_PAD;
    for (i, entry) in entries.iter().enumerate() {
        if i == row_idx {
            break;
        }
        y += match entry {
            MenuEntry::Separator => SEP_HEIGHT,
            MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => ROW_HEIGHT,
        };
        y += ROW_GAP;
    }
    y
}

fn monitor_work_and_scale(anchor_x: i32, anchor_y: i32) -> (RECT, f32) {
    let pt = POINT {
        x: anchor_x,
        y: anchor_y,
    };
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        info.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    };

    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let scale = if unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y) }.is_ok()
        && dpi_x > 0
    {
        dpi_x as f32 / 96.0
    } else {
        1.0
    };
    (work, scale)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FlipLock {
    flip_x: bool,
    flip_y: bool,
}

fn place_rect(
    anchor_x: i32,
    anchor_y: i32,
    width: i32,
    height: i32,
    work: RECT,
    lock: Option<FlipLock>,
) -> (i32, i32, FlipLock) {
    let flip_x = lock
        .map(|l| l.flip_x)
        .unwrap_or_else(|| anchor_x + width > work.right);
    let flip_y = lock
        .map(|l| l.flip_y)
        .unwrap_or_else(|| anchor_y + height > work.bottom);

    let max_x = (work.right - width).max(work.left);
    let max_y = (work.bottom - height).max(work.top);

    let x = if flip_x { anchor_x - width } else { anchor_x }.clamp(work.left, max_x);
    let y = if flip_y { anchor_y - height } else { anchor_y }.clamp(work.top, max_y);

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
) -> (i32, i32) {
    let (px, _py, pw, _ph) = parent_rect;
    let right_x = px + pw - overlap_px;
    let left_x = px - child_w + overlap_px;
    let x = if right_x + child_w <= work.right {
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

struct PanelSlot {
    handle: WindowHandle<MenuPanelView>,
    hwnd_raw: isize,
    win_gen: Arc<AtomicU64>,
    scroll: Option<ScrollHandle>,
}

struct OpenLevel {
    parent_row: Option<usize>,
    submenu_label: Option<String>,
    items: Vec<MenuEntry>,
    images: Vec<Option<Arc<Image>>>,
    highlighted: Option<usize>,
    rect: (i32, i32, i32, i32),
    scale: f32,
    work: RECT,
    version: u64,
}

fn build_level_images(items: &[MenuEntry]) -> Vec<Option<Arc<Image>>> {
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
            } => Some(Arc::new(Image::from_bytes(ImageFormat::Ico, bytes.clone()))),
            _ => None,
        })
        .collect()
}

fn resolve_named_icon(name: &str) -> Option<IconName> {
    Some(match name {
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
        "palette" => IconName::Palette,
        "ellipsis" => IconName::Ellipsis,
        "folder" => IconName::Folder,
        "file" => IconName::File,
        "settings" => IconName::Settings,
        _ => return None,
    })
}

fn fallback_icon_for_label(label: &str) -> Option<IconName> {
    let lower = label.trim().to_ascii_lowercase();
    let base = lower.trim_end_matches("...").trim_end_matches('…').trim();
    Some(match base {
        "open" | "open in new window" | "open in new tab" => IconName::ExternalLink,
        "open with" => IconName::FolderOpen,
        "edit" | "rename" => IconName::Pencil,
        "cut" => IconName::Scissors,
        "copy" => IconName::Copy,
        "copy as path" | "copy folder path" | "create shortcut" | "shortcut" => IconName::Link,
        "paste" | "paste shortcut" => IconName::ClipboardPaste,
        "undo" | "undo delete" | "undo rename" | "undo move" | "undo copy" => IconName::Undo2,
        "delete" | "empty recycle bin" => IconName::Trash,
        "refresh" => IconName::RefreshCw,
        "properties" => IconName::SlidersHorizontal,
        "new" => IconName::Plus,
        "folder" => IconName::FolderPlus,
        "text document" => IconName::FileText,
        "display settings" => IconName::Monitor,
        "personalize" => IconName::Palette,
        "more options" | "show more options" => IconName::Ellipsis,
        "open in terminal" => IconName::SquareTerminal,
        _ => return None,
    })
}

fn render_icon_slot(
    icon: Option<&MenuIcon>,
    cached_image: Option<&Arc<Image>>,
    label: &str,
    checked: bool,
    disabled: bool,
    icon_color: gpui_kit::Hsla,
) -> AnyElement {
    let inner = if let Some(image) = cached_image {
        let el = img(Arc::clone(image))
            .size(px(16.))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain);
        if disabled {
            el.opacity(0.45).into_any_element()
        } else {
            el.into_any_element()
        }
    } else if let Some(MenuIcon::Named(name)) = icon
        && let Some(icon_name) = resolve_named_icon(name)
    {
        Icon::new(icon_name)
            .size(px(15.))
            .text_color(icon_color)
            .into_any_element()
    } else if checked {
        Icon::new(IconName::Check)
            .size(px(14.))
            .text_color(icon_color)
            .into_any_element()
    } else if let Some(icon_name) = fallback_icon_for_label(label) {
        Icon::new(icon_name)
            .size(px(15.))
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
        anchor: (i32, i32),
        flip: FlipLock,
    },
    Ready {
        seq: u64,
        levels: Vec<OpenLevel>,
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
            _watchdog: None,
            _hover_task: None,
            _blur_task: None,
        }
    }

    fn register_panel(
        &mut self,
        level: usize,
        handle: WindowHandle<MenuPanelView>,
        hwnd_raw: isize,
        scroll: Option<ScrollHandle>,
    ) {
        if level < MAX_LEVELS {
            self.panels[level] = Some(PanelSlot {
                handle,
                hwnd_raw,
                win_gen: Arc::new(AtomicU64::new(0)),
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

        let logical_height = self.last_logical_height.clamp(180.0, 360.0);
        let (work, scale) = monitor_work_and_scale(anchor_x, anchor_y);
        let width_px = (MENU_WIDTH * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, flip) = place_rect(anchor_x, anchor_y, width_px, height_px, work, None);

        self.mode = SessionMode::Loading {
            seq,
            anchor: (anchor_x, anchor_y),
            flip,
        };
        cx.notify();

        // Reveal instantly without activating so Explorer finishes QueryContextMenu uninterrupted.
        self.queue_show_panel(0, x, y, width_px, height_px, false, cx);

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
        reply: mpsc::SyncSender<u32>,
        cx: &mut Context<Self>,
    ) -> Option<WindowHandle<MenuPanelView>> {
        self.cancel_pending_reply();
        self._watchdog = None;
        self._hover_task = None;
        self._blur_task = None;
        self.hide_panels_from(1, cx);

        // Preserve PreShow's flip direction when hydrating the same click so the popup never jumps.
        let (anchor_x, anchor_y, lock) = match self.mode {
            SessionMode::Loading {
                seq: prev_seq,
                anchor: (px_x, px_y),
                flip,
            } if (seq != 0 && prev_seq == seq)
                || ((req.x - px_x).abs() <= 16 && (req.y - px_y).abs() <= 16) =>
            {
                (px_x, px_y, Some(flip))
            }
            _ => (req.x, req.y, None),
        };

        let logical_height = estimate_height(&req.items);
        self.last_logical_height = logical_height;

        let (work, scale) = monitor_work_and_scale(anchor_x, anchor_y);
        let width_px = (MENU_WIDTH * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, _) = place_rect(anchor_x, anchor_y, width_px, height_px, work, lock);
        let version = self.next_panel_version();
        let images = build_level_images(&req.items);

        self.reply = Some(reply);
        self.mode = SessionMode::Ready {
            seq,
            levels: vec![OpenLevel {
                parent_row: None,
                submenu_label: None,
                items: req.items,
                images,
                highlighted: None,
                rect: (x, y, width_px, height_px),
                scale,
                work,
                version,
            }],
            active_level: 0,
            opened_at: Instant::now(),
            was_active: false,
        };
        cx.notify();

        self.queue_show_panel(0, x, y, width_px, height_px, true, cx);
        self.panels[0].as_ref().map(|slot| slot.handle)
    }

    fn update_submenu(
        &mut self,
        seq: u64,
        submenu_label: &str,
        children: Vec<MenuEntry>,
        cx: &mut Context<Self>,
    ) {
        let resolved = if children.is_empty() {
            vec![MenuEntry::Item {
                id: 0,
                label: "No additional options".into(),
                shortcut: None,
                disabled: true,
                checked: false,
                icon: None,
            }]
        } else {
            children
        };

        let next_ver = self.next_panel_version();
        let scroll_y = self.panel_scroll_y(0);
        let mut reposition_level1: Option<(i32, i32, i32, i32)> = None;
        let mut truncated_deeper = false;

        {
            let SessionMode::Ready {
                seq: current_seq,
                levels,
                active_level,
                ..
            } = &mut self.mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }

            if let Some(root) = levels.first_mut() {
                for entry in &mut root.items {
                    if let MenuEntry::Submenu {
                        label,
                        children: existing,
                        ..
                    } = entry
                        && label == submenu_label
                    {
                        *existing = resolved.clone();
                    }
                }
            }

            if levels.len() > 1 && levels[1].submenu_label.as_deref() == Some(submenu_label) {
                if levels.len() > 2 {
                    levels.truncate(2);
                    *active_level = (*active_level).min(1);
                    truncated_deeper = true;
                }
                let parent_rect = levels[0].rect;
                let parent_scale = levels[0].scale;
                let parent_work = levels[0].work;
                let parent_row = levels[1].parent_row.unwrap_or(0);
                let row_y = (row_logical_y(&levels[0].items, parent_row) + scroll_y).max(0.0);
                let row_top_px = parent_rect.1 + (row_y * parent_scale).round() as i32;

                let child_h = (estimate_height(&resolved) * parent_scale).ceil() as i32;
                let child_w = (MENU_WIDTH * parent_scale).ceil() as i32;
                let overlap_px = (SUBMENU_OVERLAP * parent_scale).round() as i32;
                let pad_top_px = (MENU_PAD * parent_scale).round() as i32;
                let (cx_pos, cy_pos) = place_submenu_rect(
                    parent_rect,
                    row_top_px,
                    child_w,
                    child_h,
                    overlap_px,
                    pad_top_px,
                    parent_work,
                );

                levels[1].images = build_level_images(&resolved);
                levels[1].items = resolved;
                levels[1].highlighted = None;
                levels[1].rect = (cx_pos, cy_pos, child_w, child_h);
                levels[1].version = next_ver;
                reposition_level1 = Some((cx_pos, cy_pos, child_w, child_h));
            }
        }

        if truncated_deeper {
            self.hide_panels_from(2, cx);
        }
        if let Some((x, y, w, h)) = reposition_level1 {
            self.queue_show_panel(1, x, y, w, h, false, cx);
        }
        cx.notify();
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
            let SessionMode::Ready {
                levels,
                active_level,
                ..
            } = &mut self.mode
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

            let parent_rect = parent.rect;
            let parent_scale = parent.scale;
            let parent_work = parent.work;
            let visible_row_y = (row_logical_y(&parent.items, row_idx) + scroll_y).max(0.0);
            let row_top_px = parent_rect.1 + (visible_row_y * parent_scale).round() as i32;

            let child_w = (MENU_WIDTH * parent_scale).ceil() as i32;
            let child_h = (estimate_height(&children) * parent_scale).ceil() as i32;
            let overlap_px = (SUBMENU_OVERLAP * parent_scale).round() as i32;
            let pad_top_px = (MENU_PAD * parent_scale).round() as i32;
            let (x, y) = place_submenu_rect(
                parent_rect,
                row_top_px,
                child_w,
                child_h,
                overlap_px,
                pad_top_px,
                parent_work,
            );

            let child_level = parent_level + 1;
            let highlighted = if focus_first_child {
                first_selectable(&children)
            } else {
                None
            };

            let had_deeper = levels.len() > child_level + 1;
            let images = build_level_images(&children);
            levels.truncate(child_level);
            levels.push(OpenLevel {
                parent_row: Some(row_idx),
                submenu_label: Some(label),
                items: children,
                images,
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
                (x, y, child_w, child_h),
                if had_deeper {
                    Some(child_level + 1)
                } else {
                    None
                },
            )
        };

        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        self.queue_show_panel(
            child_level,
            rect_to_show.0,
            rect_to_show.1,
            rect_to_show.2,
            rect_to_show.3,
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
        self.mode = SessionMode::Hidden;
        cx.notify();

        let panels: Vec<(isize, Arc<AtomicU64>, u64)> = self
            .panels
            .iter()
            .flatten()
            .filter(|slot| slot.hwnd_raw != 0)
            .map(|slot| {
                let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
                (slot.hwnd_raw, Arc::clone(&slot.win_gen), generation)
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
                for (hwnd_raw, win_gen, generation) in panels {
                    if win_gen.load(Ordering::Acquire) == generation {
                        unsafe {
                            let _ = ShowWindow(HWND(hwnd_raw as *mut _), SW_HIDE);
                        }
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
        self.mode = SessionMode::Hidden;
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
    fn queue_show_panel(
        &self,
        level: usize,
        x: i32,
        y: i32,
        width_px: i32,
        height_px: i32,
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
        let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let win_gen = Arc::clone(&slot.win_gen);
        cx.foreground_executor()
            .spawn(async move {
                if win_gen.load(Ordering::Acquire) != generation {
                    return;
                }
                let hwnd = HWND(hwnd_raw as *mut _);
                // Add Win32 non-client frame delta so client area matches (width_px, height_px)
                // exactly and short menus never clip or trigger spurious scrolling.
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
                    if activate {
                        let _ = SetForegroundWindow(hwnd);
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
        let win_gen = Arc::clone(&slot.win_gen);
        cx.foreground_executor()
            .spawn(async move {
                if win_gen.load(Ordering::Acquire) != generation {
                    return;
                }
                unsafe {
                    let _ = ShowWindow(HWND(hwnd_raw as *mut _), SW_HIDE);
                }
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

    fn handle_key_down(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "escape" => self.finish(0, cx),
            "up" => self.move_highlight(-1, cx),
            "down" => self.move_highlight(1, cx),
            "right" => {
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
            }
            "left" | "backspace" => {
                if let SessionMode::Ready { active_level, .. } = &self.mode
                    && *active_level > 0
                {
                    let target = *active_level;
                    self.close_levels_from(target, cx);
                }
            }
            "enter" => {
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
                        Some(id) => self.finish(id, cx),
                        None => self.open_submenu_at(lvl, idx, true, cx),
                    }
                }
            }
            _ => {}
        }
    }
}

pub struct MenuPanelView {
    level: usize,
    hwnd_raw: isize,
    coordinator: Entity<PopupCoordinator>,
    focus: FocusHandle,
    scroll: ScrollHandle,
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
            was_visible: false,
            last_version: 0,
            _subscriptions: vec![observe_sub, active_sub],
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.clone();
        self.coordinator.update(cx, |coord, cx| {
            coord.handle_key_down(&key, cx);
        });
    }

    fn render_loading(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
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

        let mut list = v_flex().w_full().p(px(MENU_PAD)).gap(px(ROW_GAP));
        for (i, width) in widths.iter().enumerate() {
            match width {
                None => {
                    list = list.child(div().w_full().h(px(1.)).my(px(4.)).bg(theme.border));
                }
                Some(w) => {
                    list = list.child(
                        h_flex()
                            .id(("skel-row", i))
                            .w_full()
                            .h(px(ROW_HEIGHT))
                            .px(px(10.))
                            .gap(px(8.))
                            .items_center()
                            .child(div().w(px(16.)).h(px(16.)).rounded(px(4.)).bg(theme.muted).flex_shrink_0())
                            .child(div().w(px(*w)).h(px(10.)).rounded(px(4.)).bg(theme.muted)),
                    );
                }
            }
        }
        list
    }
}

impl Render for MenuPanelView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let level = self.level;

        enum PanelSnapshot {
            Hidden,
            Loading,
            Ready {
                items: Vec<MenuEntry>,
                images: Vec<Option<Arc<Image>>>,
                highlighted: Option<usize>,
                open_child_row: Option<usize>,
            },
        }

        let snapshot = match &self.coordinator.read(cx).mode {
            SessionMode::Hidden => PanelSnapshot::Hidden,
            SessionMode::Loading { .. } if level == 0 => PanelSnapshot::Loading,
            SessionMode::Loading { .. } => PanelSnapshot::Hidden,
            SessionMode::Ready { levels, .. } => match levels.get(level) {
                Some(panel) => PanelSnapshot::Ready {
                    items: panel.items.clone(),
                    images: panel.images.clone(),
                    highlighted: panel.highlighted,
                    open_child_row: levels.get(level + 1).and_then(|child| child.parent_row),
                },
                None => PanelSnapshot::Hidden,
            },
        };

        let needs_scroll = match &snapshot {
            PanelSnapshot::Ready { items, .. } => content_height(items) > MAX_MENU_HEIGHT,
            _ => false,
        };

        let body = match snapshot {
            PanelSnapshot::Hidden => div().size_full().bg(theme.popover).into_any_element(),
            PanelSnapshot::Loading => self.render_loading(cx).into_any_element(),
            PanelSnapshot::Ready {
                items,
                images,
                highlighted,
                open_child_row,
            } => {
                let mut list = v_flex().w_full().p(px(MENU_PAD)).gap(px(ROW_GAP));

                for (idx, entry) in items.into_iter().enumerate() {
                    let cached_image = images.get(idx).and_then(|img| img.as_ref());
                    match entry {
                        MenuEntry::Separator => {
                            list = list.child(div().w_full().h(px(1.)).my(px(4.)).bg(theme.border));
                        }
                        MenuEntry::Item {
                            id,
                            label,
                            shortcut,
                            disabled,
                            checked,
                            icon,
                        } => {
                            let is_highlighted = highlighted == Some(idx);
                            let icon_color = if disabled {
                                theme.muted_foreground.opacity(0.5)
                            } else if is_highlighted {
                                theme.popover_foreground
                            } else {
                                theme.muted_foreground
                            };
                            let row = h_flex()
                                .id(("menu-item", (idx as u64) << 32 | u64::from(id)))
                                .w_full()
                                .h(px(ROW_HEIGHT))
                                .px(px(10.))
                                .gap(px(8.))
                                .items_center()
                                .justify_between()
                                .rounded(px(5.))
                                .text_sm()
                                .text_color(if disabled {
                                    theme.muted_foreground
                                } else {
                                    theme.popover_foreground
                                })
                                .bg(if is_highlighted && !disabled {
                                    theme.accent
                                } else {
                                    theme.popover
                                });

                            let row = if !disabled {
                                row.hover(|s| s.bg(theme.accent))
                                    .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.on_hover_row(level, idx, cx);
                                        });
                                    }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.finish(id, cx);
                                        });
                                    }))
                            } else {
                                row
                            };

                            let icon_el = render_icon_slot(
                                icon.as_ref(),
                                cached_image,
                                &label,
                                checked,
                                disabled,
                                icon_color,
                            );
                            let left = h_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(8.))
                                .items_center()
                                .child(icon_el)
                                .child(div().truncate().min_w_0().child(SharedString::from(label)));

                            let row = row.child(left);
                            let row = if let Some(shortcut) = shortcut {
                                row.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(shortcut),
                                )
                            } else {
                                row
                            };
                            list = list.child(row);
                        }
                        MenuEntry::Submenu {
                            label,
                            disabled,
                            children,
                            icon,
                        } => {
                            let is_highlighted =
                                highlighted == Some(idx) || open_child_row == Some(idx);
                            let can_open = !disabled && !children.is_empty();
                            let icon_color = if !can_open {
                                theme.muted_foreground.opacity(0.5)
                            } else if is_highlighted {
                                theme.popover_foreground
                            } else {
                                theme.muted_foreground
                            };

                            let row = h_flex()
                                .id(("menu-sub", idx))
                                .w_full()
                                .h(px(ROW_HEIGHT))
                                .px(px(10.))
                                .gap(px(8.))
                                .items_center()
                                .justify_between()
                                .rounded(px(5.))
                                .text_sm()
                                .text_color(if !can_open {
                                    theme.muted_foreground
                                } else {
                                    theme.popover_foreground
                                })
                                .bg(if is_highlighted && can_open {
                                    theme.accent
                                } else {
                                    theme.popover
                                });

                            let row = if can_open {
                                row.hover(|s| s.bg(theme.accent))
                                    .on_mouse_move(cx.listener(move |this, _, _, cx| {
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
                                row
                            };

                            let icon_el = render_icon_slot(
                                icon.as_ref(),
                                cached_image,
                                &label,
                                false,
                                !can_open,
                                icon_color,
                            );

                            list = list.child(
                                row.child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(8.))
                                        .items_center()
                                        .child(icon_el)
                                        .child(
                                            div()
                                                .truncate()
                                                .min_w_0()
                                                .child(SharedString::from(label)),
                                        ),
                                )
                                .child(
                                    Icon::new(IconName::ChevronRight)
                                        .size(px(14.))
                                        .text_color(theme.muted_foreground),
                                ),
                            );
                        }
                    }
                }
                list.into_any_element()
            }
        };

        // Let Windows 11 DWM (`DWMWCP_ROUND` + `DWMWA_BORDER_COLOR`) own the rounded corners and
        // 1px border so the opaque swapchain fills edge-to-edge with no unpainted corner pixels.
        let root = div()
            .id(("rustclick-popup-root", level))
            .size_full()
            .bg(theme.popover);

        let root = if needs_scroll {
            root.overflow_y_scroll().track_scroll(&self.scroll)
        } else {
            root.overflow_hidden()
        };

        root.track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_rect_locks_flip_direction_on_hydration() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let (x1, y1, flip) = place_rect(500, 950, 256, 260, work, None);
        assert!(!flip.flip_x && flip.flip_y);
        assert_eq!((x1, y1), (500, 690));

        let (x2, y2, _) = place_rect(500, 950, 256, 120, work, Some(flip));
        assert_eq!((x2, y2), (500, 830));
    }

    #[test]
    fn place_submenu_opens_right_or_flips_left_near_edge() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        // Normal case: opens to the right of parent with 2px overlap, aligned to row top.
        let (x, y) = place_submenu_rect((400, 200, 256, 300), 310, 256, 180, 2, 5, work);
        assert_eq!((x, y), (654, 305));

        // Near right edge: flips to the left side of parent.
        let (x_left, y_clamped) =
            place_submenu_rect((1700, 800, 256, 260), 980, 256, 240, 2, 5, work);
        assert_eq!(x_left, 1446);
        assert_eq!(y_clamped, 840);
    }
}
