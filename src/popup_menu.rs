use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rustclick_protocol::{MenuEntry, MenuRequest};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HWND_TOPMOST, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetForegroundWindow,
    SetWindowPos, ShowWindow,
};
use windows::core::BOOL;

const MENU_WIDTH: f32 = 256.0;
const ROW_HEIGHT: f32 = 30.0;
const SEP_HEIGHT: f32 = 9.0;
const ROW_GAP: f32 = 1.0;
const MENU_PADDING: f32 = 16.0;
const MAX_MENU_HEIGHT: f32 = 520.0;
const DEFAULT_LOADING_HEIGHT: f32 = 264.0;
const PRESHOW_WATCHDOG_MS: u64 = 900;

/// Persistent handle to the single pre-warmed GPUI popup window.
pub type PopupWindow = WindowHandle<ContextPopupView>;

/// Opens one hidden `WindowKind::PopUp` window at startup so its Win32 HWND, Direct3D11 swapchain,
/// DirectComposition visual, and DWM attributes are already hot before the first right-click.
pub fn warm_up_popup(
    on_ready: impl FnOnce(PopupWindow, &mut App) + 'static,
    cx: &mut App,
) {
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

    let open_task = cx.open_window(options, |window, cx| {
        let hwnd_raw = extract_hwnd_raw(window);
        if hwnd_raw != 0 {
            configure_persistent_dwm(HWND(hwnd_raw as *mut _));
        }
        cx.new(|cx| ContextPopupView::new(hwnd_raw, window, cx))
    });

    cx.spawn(async move |cx| {
        if let Ok(handle) = open_task.await {
            let _ = cx.update(|cx| on_ready(handle, cx));
        }
    })
    .detach();
}

/// Immediately reveals the pre-warmed popup in a clean loading state at `t = 0 ms`
/// (without stealing foreground focus while Explorer finishes `QueryContextMenu`).
pub fn pre_show_popup(handle: PopupWindow, seq: u64, x: i32, y: i32, cx: &mut App) {
    let _ = handle.update(cx, |view, window, cx| {
        view.begin_pre_show(seq, x, y, window, cx);
    });
}

/// Populates (or hydrates in-place) the pre-warmed popup with real Explorer menu items and takes
/// foreground keyboard focus.
pub fn show_menu_popup(
    handle: PopupWindow,
    seq: u64,
    req: MenuRequest,
    reply: mpsc::SyncSender<u32>,
    cx: &mut App,
) {
    let _ = handle.update(cx, |view, window, cx| {
        view.show_menu(seq, req, reply, window, cx);
    });
}

/// Live-updates a named submenu (such as `"More options"`) once asynchronous Windows shell
/// extensions finish loading in the background.
pub fn update_submenu_items(
    handle: PopupWindow,
    seq: u64,
    submenu_label: &'static str,
    children: Vec<MenuEntry>,
    cx: &mut App,
) {
    let _ = handle.update(cx, |view, _window, cx| {
        view.update_submenu(seq, submenu_label, children, cx);
    });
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

fn estimate_height(entries: &[MenuEntry]) -> f32 {
    let inner: f32 = entries
        .iter()
        .map(|e| match e {
            MenuEntry::Separator => SEP_HEIGHT,
            MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => ROW_HEIGHT,
        })
        .sum();
    let gaps = entries.len().saturating_sub(1) as f32 * ROW_GAP;
    (inner + gaps + MENU_PADDING).clamp(48.0, MAX_MENU_HEIGHT)
}

fn monitor_work_and_scale(anchor_x: i32, anchor_y: i32, fallback_scale: f32) -> (RECT, f32) {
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
        fallback_scale.max(1.0)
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

struct SubmenuFrame {
    title: String,
    items: Vec<MenuEntry>,
}

enum PopupMode {
    Hidden,
    Loading {
        seq: u64,
        anchor: (i32, i32),
        flip: FlipLock,
    },
    Ready {
        seq: u64,
        stack: Vec<SubmenuFrame>,
        highlighted: Option<usize>,
        opened_at: Instant,
        was_active: bool,
    },
}

pub struct ContextPopupView {
    hwnd_raw: isize,
    win_gen: Arc<AtomicU64>,
    mode: PopupMode,
    reply: Option<mpsc::SyncSender<u32>>,
    last_logical_height: f32,
    focus: FocusHandle,
    _watchdog: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Drop for ContextPopupView {
    fn drop(&mut self) {
        // Safety net: always unblock Explorer even if the app exits while a menu is open.
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }
}

impl ContextPopupView {
    fn new(hwnd_raw: isize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();

        let sub = cx.observe_window_activation(window, |this, window, cx| {
            let should_dismiss = match &mut this.mode {
                PopupMode::Ready {
                    was_active,
                    opened_at,
                    ..
                } => {
                    if window.is_window_active() {
                        *was_active = true;
                        false
                    } else {
                        *was_active || opened_at.elapsed() > Duration::from_millis(180)
                    }
                }
                PopupMode::Hidden | PopupMode::Loading { .. } => false,
            };
            if should_dismiss {
                this.finish(0, window, cx);
            }
        });

        Self {
            hwnd_raw,
            win_gen: Arc::new(AtomicU64::new(0)),
            mode: PopupMode::Hidden,
            reply: None,
            last_logical_height: DEFAULT_LOADING_HEIGHT,
            focus,
            _watchdog: None,
            _subscriptions: vec![sub],
        }
    }

    fn cancel_pending_reply(&mut self) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }

    fn begin_pre_show(
        &mut self,
        seq: u64,
        anchor_x: i32,
        anchor_y: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_pending_reply();

        let logical_height = self.last_logical_height.clamp(180.0, 360.0);
        let (work, scale) = monitor_work_and_scale(anchor_x, anchor_y, window.scale_factor());
        let width_px = (MENU_WIDTH * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, flip) = place_rect(anchor_x, anchor_y, width_px, height_px, work, None);

        self.mode = PopupMode::Loading {
            seq,
            anchor: (anchor_x, anchor_y),
            flip,
        };
        cx.notify();

        // Reveal instantly without activating so Explorer finishes QueryContextMenu uninterrupted.
        self.queue_show_native(x, y, width_px, height_px, false, cx);

        // Auto-hide if Explorer aborts the menu before TrackPopupMenuEx arrives.
        self._watchdog = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(PRESHOW_WATCHDOG_MS))
                .await;
            let _ = this.update(cx, |view, cx| {
                if matches!(view.mode, PopupMode::Loading { seq: s, .. } if s == seq) {
                    view.hide_native(cx);
                }
            });
        }));
    }

    fn show_menu(
        &mut self,
        seq: u64,
        req: MenuRequest,
        reply: mpsc::SyncSender<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_pending_reply();
        self._watchdog = None;

        // Preserve PreShow's flip direction when hydrating the same click so the popup never jumps.
        let (anchor_x, anchor_y, lock) = match self.mode {
            PopupMode::Loading {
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

        let (work, scale) = monitor_work_and_scale(anchor_x, anchor_y, window.scale_factor());
        let width_px = (MENU_WIDTH * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, _) = place_rect(anchor_x, anchor_y, width_px, height_px, work, lock);

        self.reply = Some(reply);
        self.mode = PopupMode::Ready {
            seq,
            stack: vec![SubmenuFrame {
                title: String::new(),
                items: req.items,
            }],
            highlighted: None,
            opened_at: Instant::now(),
            was_active: false,
        };
        window.focus(&self.focus, cx);
        cx.notify();

        self.queue_show_native(x, y, width_px, height_px, true, cx);
    }

    fn update_submenu(
        &mut self,
        seq: u64,
        submenu_label: &str,
        children: Vec<MenuEntry>,
        cx: &mut Context<Self>,
    ) {
        let PopupMode::Ready {
            seq: current_seq,
            stack,
            ..
        } = &mut self.mode
        else {
            return;
        };
        if *current_seq != seq {
            return;
        }

        let resolved = if children.is_empty() {
            vec![MenuEntry::Item {
                id: 0,
                label: "No additional options".into(),
                shortcut: None,
                disabled: true,
                checked: false,
            }]
        } else {
            children
        };

        if let Some(root) = stack.first_mut() {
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
        if stack.len() > 1 && stack[1].title == submenu_label {
            stack[1].items = resolved;
        }
        cx.notify();
    }

    /// Dispatches `SetWindowPos` / `SetForegroundWindow` on the main-thread foreground executor
    /// outside GPUI's `App`/`Window` borrow so synchronous `WM_SIZE` / `WM_ACTIVATE` never re-enter.
    fn queue_show_native(
        &self,
        x: i32,
        y: i32,
        width_px: i32,
        height_px: i32,
        activate: bool,
        cx: &Context<Self>,
    ) {
        let hwnd_raw = self.hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let generation = self.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let win_gen = Arc::clone(&self.win_gen);
        cx.foreground_executor()
            .spawn(async move {
                if win_gen.load(Ordering::Acquire) != generation {
                    return;
                }
                let hwnd = HWND(hwnd_raw as *mut _);
                let flags = if activate {
                    SWP_SHOWWINDOW
                } else {
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                };
                unsafe {
                    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, width_px, height_px, flags);
                    if activate {
                        let _ = SetForegroundWindow(hwnd);
                    }
                }
            })
            .detach();
    }

    fn hide_native(&mut self, cx: &mut Context<Self>) {
        self._watchdog = None;
        self.mode = PopupMode::Hidden;
        cx.notify();

        let hwnd_raw = self.hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let generation = self.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let win_gen = Arc::clone(&self.win_gen);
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

    fn finish(&mut self, id: u32, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(id);
        }
        self.hide_native(cx);
    }

    fn current_items(&self) -> &[MenuEntry] {
        match &self.mode {
            PopupMode::Ready { stack, .. } => stack.last().map(|f| f.items.as_slice()).unwrap_or(&[]),
            _ => &[],
        }
    }

    fn enter_submenu(&mut self, title: String, children: Vec<MenuEntry>, cx: &mut Context<Self>) {
        if children.is_empty() {
            return;
        }
        if let PopupMode::Ready {
            stack, highlighted, ..
        } = &mut self.mode
        {
            stack.push(SubmenuFrame {
                title,
                items: children,
            });
            *highlighted = None;
            cx.notify();
        }
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if let PopupMode::Ready {
            stack, highlighted, ..
        } = &mut self.mode
            && stack.len() > 1
        {
            stack.pop();
            *highlighted = None;
            cx.notify();
        }
    }

    fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let selectable: Vec<usize> = self
            .current_items()
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                MenuEntry::Item { disabled: false, .. }
                | MenuEntry::Submenu {
                    disabled: false, ..
                } => Some(i),
                _ => None,
            })
            .collect();
        if selectable.is_empty() {
            return;
        }
        if let PopupMode::Ready { highlighted, .. } = &mut self.mode {
            let next_pos = match highlighted.and_then(|h| selectable.iter().position(|&i| i == h)) {
                Some(pos) => (pos as isize + delta).rem_euclid(selectable.len() as isize) as usize,
                None if delta > 0 => 0,
                None => selectable.len() - 1,
            };
            *highlighted = Some(selectable[next_pos]);
            cx.notify();
        }
    }

    fn activate_highlighted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let idx = match &self.mode {
            PopupMode::Ready {
                highlighted: Some(idx),
                ..
            } => *idx,
            _ => return,
        };
        match self.current_items().get(idx).cloned() {
            Some(MenuEntry::Item {
                id,
                disabled: false,
                ..
            }) => self.finish(id, window, cx),
            Some(MenuEntry::Submenu {
                label,
                disabled: false,
                children,
            }) => self.enter_submenu(label, children, cx),
            _ => {}
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.finish(0, window, cx),
            "up" => self.move_highlight(-1, cx),
            "down" => self.move_highlight(1, cx),
            "enter" => self.activate_highlighted(window, cx),
            "right" => {
                if let PopupMode::Ready {
                    highlighted: Some(idx),
                    ..
                } = &self.mode
                    && let Some(MenuEntry::Submenu {
                        label,
                        disabled: false,
                        children,
                    }) = self.current_items().get(*idx).cloned()
                {
                    self.enter_submenu(label, children, cx);
                }
            }
            "left" | "backspace" => self.go_back(cx),
            _ => {}
        }
    }

    fn render_loading(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        // Realistic row bar proportions matching standard Explorer menu rhythm.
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

        let mut list = v_flex().w_full().p(px(5.)).gap(px(1.));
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
                            .child(div().w(px(12.)).flex_shrink_0())
                            .child(div().w(px(*w)).h(px(10.)).rounded(px(4.)).bg(theme.muted)),
                    );
                }
            }
        }
        list
    }
}

impl Render for ContextPopupView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();

        let body = match &self.mode {
            PopupMode::Hidden => div().size_full().bg(theme.popover).into_any_element(),
            PopupMode::Loading { .. } => self.render_loading(cx).into_any_element(),
            PopupMode::Ready {
                stack, highlighted, ..
            } => {
                let in_submenu = stack.len() > 1;
                let submenu_title = stack.last().map(|f| f.title.clone()).unwrap_or_default();
                let items: Vec<MenuEntry> = stack
                    .last()
                    .map(|f| f.items.clone())
                    .unwrap_or_default();
                let highlighted = *highlighted;

                let mut list = v_flex().w_full().p(px(5.)).gap(px(1.));

                if in_submenu {
                    list = list
                        .child(
                            h_flex()
                                .id("submenu-back")
                                .w_full()
                                .h(px(ROW_HEIGHT))
                                .px(px(10.))
                                .gap(px(8.))
                                .items_center()
                                .rounded(px(5.))
                                .text_sm()
                                .text_color(theme.foreground)
                                .hover(|s| s.bg(theme.accent))
                                .on_click(cx.listener(|this, _, _, cx| this.go_back(cx)))
                                .child(div().text_color(theme.muted_foreground).child("‹"))
                                .child(div().truncate().min_w_0().child(submenu_title)),
                        )
                        .child(div().w_full().h(px(1.)).my(px(4.)).bg(theme.border));
                }

                for (idx, entry) in items.into_iter().enumerate() {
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
                        } => {
                            let is_highlighted = highlighted == Some(idx);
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
                                        if let PopupMode::Ready { highlighted, .. } =
                                            &mut this.mode
                                            && *highlighted != Some(idx)
                                        {
                                            *highlighted = Some(idx);
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.finish(id, window, cx);
                                    }))
                            } else {
                                row
                            };

                            let left = h_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(8.))
                                .items_center()
                                .child(
                                    div()
                                        .w(px(12.))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(if checked { "✓" } else { "" }),
                                )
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
                        } => {
                            let is_highlighted = highlighted == Some(idx);
                            let is_empty = children.is_empty();
                            let can_open = !disabled && !is_empty;
                            let title_for_click = label.clone();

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
                                        if let PopupMode::Ready { highlighted, .. } =
                                            &mut this.mode
                                            && *highlighted != Some(idx)
                                        {
                                            *highlighted = Some(idx);
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.enter_submenu(
                                            title_for_click.clone(),
                                            children.clone(),
                                            cx,
                                        );
                                    }))
                            } else {
                                row
                            };

                            list = list.child(
                                row.child(
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(8.))
                                        .items_center()
                                        .child(div().w(px(12.)).flex_shrink_0())
                                        .child(
                                            div()
                                                .truncate()
                                                .min_w_0()
                                                .child(SharedString::from(label)),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("›"),
                                ),
                            );
                        }
                    }
                }
                list.into_any_element()
            }
        };

        div()
            .id("rustclick-popup-root")
            .size_full()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .rounded(px(8.))
            .overflow_y_scroll()
            .track_focus(&self.focus)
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
        // Near bottom edge: PreShow flips upward.
        let (x1, y1, flip) = place_rect(500, 950, 256, 260, work, None);
        assert!(!flip.flip_x && flip.flip_y);
        assert_eq!((x1, y1), (500, 690));

        // Hydrating with a shorter menu keeps opening upward from the same cursor anchor.
        let (x2, y2, _) = place_rect(500, 950, 256, 120, work, Some(flip));
        assert_eq!((x2, y2), (500, 830));
    }
}
