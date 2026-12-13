use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, div, point, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rustclick_protocol::{MenuEntry, MenuRequest};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HWND_TOPMOST, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos,
};

const MENU_WIDTH: f32 = 256.0;
const ROW_HEIGHT: f32 = 30.0;
const SEP_HEIGHT: f32 = 9.0;
const ROW_GAP: f32 = 1.0;
const MENU_PADDING: f32 = 16.0;
const MAX_MENU_HEIGHT: f32 = 520.0;

/// Opens a native borderless GPUI popup window at `(req.x, req.y)` and sends the chosen Win32
/// command ID (or `0` on dismiss) back through `reply`.
pub fn open_popup(
    req: MenuRequest,
    reply: mpsc::SyncSender<u32>,
    on_opened: impl FnOnce(gpui_kit::AnyWindowHandle, &mut App) + 'static,
    cx: &mut App,
) {
    let logical_height = estimate_height(&req.items);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(MENU_WIDTH), px(logical_height)),
        })),
        titlebar: None,
        focus: true,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        ..Default::default()
    };

    let anchor_x = req.x;
    let anchor_y = req.y;
    let open_task = cx.open_window(options, move |window, cx| {
        let scale = window.scale_factor();
        configure_native_popup(
            window,
            anchor_x,
            anchor_y,
            (MENU_WIDTH * scale).ceil() as i32,
            (logical_height * scale).ceil() as i32,
        );
        cx.new(|cx| ContextPopupView::new(req.items, reply, window, cx))
    });

    cx.spawn(async move |cx| {
        if let Ok(handle) = open_task.await {
            let _ = cx.update(|cx| on_opened(handle.into(), cx));
        }
    })
    .detach();
}

/// Returns the current cursor position in physical screen pixels (used by the Preview button).
pub fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    let _ = unsafe { GetCursorPos(&raw mut pt) };
    (pt.x, pt.y)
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

/// Places the popup at physical `(anchor_x, anchor_y)` clamped to the monitor's work area,
/// enables Windows 11 rounded corners, and takes foreground focus.
fn configure_native_popup(
    window: &Window,
    anchor_x: i32,
    anchor_y: i32,
    width_px: i32,
    height_px: i32,
) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut _);

    let (x, y) = clamp_to_monitor(anchor_x, anchor_y, width_px, height_px);
    let corner = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            width_px,
            height_px,
            SWP_SHOWWINDOW,
        );
        let _ = SetForegroundWindow(hwnd);
    }
}

fn clamp_to_monitor(anchor_x: i32, anchor_y: i32, width: i32, height: i32) -> (i32, i32) {
    let pt = POINT {
        x: anchor_x,
        y: anchor_y,
    };
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        return (anchor_x, anchor_y);
    }
    let work = info.rcWork;
    let x = if anchor_x + width > work.right {
        (anchor_x - width).max(work.left)
    } else {
        anchor_x.max(work.left)
    };
    let y = if anchor_y + height > work.bottom {
        (anchor_y - height).max(work.top)
    } else {
        anchor_y.max(work.top)
    };
    (x, y)
}

struct SubmenuFrame {
    title: String,
    items: Vec<MenuEntry>,
}

struct ContextPopupView {
    /// Stack of menu levels; bottom is root, top is currently displayed submenu (if any).
    stack: Vec<SubmenuFrame>,
    highlighted: Option<usize>,
    reply: Option<mpsc::SyncSender<u32>>,
    focus: FocusHandle,
    opened_at: Instant,
    was_active: bool,
    _subscriptions: Vec<Subscription>,
}

impl Drop for ContextPopupView {
    fn drop(&mut self) {
        // Safety net: always unblock Explorer even if the window is force-closed.
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }
}

impl ContextPopupView {
    fn new(
        items: Vec<MenuEntry>,
        reply: mpsc::SyncSender<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        let sub = cx.observe_window_activation(window, |this, window, _cx| {
            if window.is_window_active() {
                this.was_active = true;
            } else if this.was_active || this.opened_at.elapsed() > Duration::from_millis(120) {
                this.finish(0, window);
            }
        });

        Self {
            stack: vec![SubmenuFrame {
                title: String::new(),
                items,
            }],
            highlighted: None,
            reply: Some(reply),
            focus,
            opened_at: Instant::now(),
            was_active: window.is_window_active(),
            _subscriptions: vec![sub],
        }
    }

    fn current_items(&self) -> &[MenuEntry] {
        self.stack
            .last()
            .map(|f| f.items.as_slice())
            .unwrap_or(&[])
    }

    fn finish(&mut self, id: u32, window: &mut Window) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(id);
        }
        window.remove_window();
    }

    fn enter_submenu(&mut self, title: String, children: Vec<MenuEntry>, cx: &mut Context<Self>) {
        if children.is_empty() {
            return;
        }
        self.stack.push(SubmenuFrame {
            title,
            items: children,
        });
        self.highlighted = None;
        cx.notify();
    }

    fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.stack.len() > 1 {
            self.stack.pop();
            self.highlighted = None;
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
        let next_pos = match self.highlighted.and_then(|h| selectable.iter().position(|&i| i == h))
        {
            Some(pos) => (pos as isize + delta).rem_euclid(selectable.len() as isize) as usize,
            None if delta > 0 => 0,
            None => selectable.len() - 1,
        };
        self.highlighted = Some(selectable[next_pos]);
        cx.notify();
    }

    fn activate_highlighted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.highlighted else {
            return;
        };
        match self.current_items().get(idx).cloned() {
            Some(MenuEntry::Item {
                id,
                disabled: false,
                ..
            }) => self.finish(id, window),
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
            "escape" => self.finish(0, window),
            "up" => self.move_highlight(-1, cx),
            "down" => self.move_highlight(1, cx),
            "enter" => self.activate_highlighted(window, cx),
            "right" => {
                if let Some(idx) = self.highlighted
                    && let Some(MenuEntry::Submenu {
                        label,
                        disabled: false,
                        children,
                    }) = self.current_items().get(idx).cloned()
                {
                    self.enter_submenu(label, children, cx);
                }
            }
            "left" | "backspace" => self.go_back(cx),
            _ => {}
        }
    }
}

impl Render for ContextPopupView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let in_submenu = self.stack.len() > 1;
        let submenu_title = self
            .stack
            .last()
            .map(|f| f.title.clone())
            .unwrap_or_default();
        let items: Vec<MenuEntry> = self.current_items().to_vec();
        let highlighted = self.highlighted;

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
                                if this.highlighted != Some(idx) {
                                    this.highlighted = Some(idx);
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, _cx| {
                                this.finish(id, window);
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
                                if this.highlighted != Some(idx) {
                                    this.highlighted = Some(idx);
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.enter_submenu(title_for_click.clone(), children.clone(), cx);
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
                                .child(div().truncate().min_w_0().child(SharedString::from(label))),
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
            .child(list)
    }
}
