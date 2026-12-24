//! Sleek floating HeroUI toast window showing live progress and completion for Copy file hash.

use std::sync::{OnceLock, atomic::{AtomicU64, Ordering}};
use std::time::Duration;

use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Animation, AnimationExt as _, AnyWindowHandle, AppContext as _, AsyncApp, Bounds,
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, div, point, prelude::FluentBuilder as _, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
};

use crate::heroui::{HeroMotion, HeroProgressBar, HeroTokens};

const CARD_WIDTH: f32 = 320.0;
const CARD_HEIGHT: f32 = 76.0;
const SHADOW_PAD: f32 = 16.0;
const SCREEN_MARGIN: f32 = 16.0;
const ENTER_MS: u64 = 240;
const EXIT_MS: u64 = 180;
const DONE_AUTO_CLOSE_MS: u64 = 1800;
const ERROR_AUTO_CLOSE_MS: u64 = 2800;

#[derive(Clone, Debug)]
pub enum ToastEvent {
    Progress {
        job_id: u64,
        algorithm: &'static str,
        subtitle: String,
        progress: Option<f32>,
    },
    Done {
        job_id: u64,
        algorithm: &'static str,
        subtitle: String,
    },
    Error {
        job_id: u64,
        subtitle: String,
    },
    Notice {
        title: String,
        subtitle: String,
        is_error: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ToastPhase {
    Hashing,
    Done,
    Error,
    Notice { title: String, is_error: bool },
}

static TOAST_TX: OnceLock<async_channel::Sender<ToastEvent>> = OnceLock::new();
static ACTIVE_CLOSE_GEN: AtomicU64 = AtomicU64::new(0);

/// Initializes the toast event channel and returns the receiver for the GPUI main loop.
pub fn init() -> async_channel::Receiver<ToastEvent> {
    let (tx, rx) = async_channel::unbounded();
    let _ = TOAST_TX.set(tx);
    rx
}

/// Sends a toast update from any background thread (no-op before `init()`).
pub fn send(event: ToastEvent) {
    if let Some(tx) = TOAST_TX.get() {
        let _ = tx.try_send(event);
    }
}

/// Consumes toast updates on the GPUI main loop, reusing one floating window at a time.
pub async fn run_loop(rx: async_channel::Receiver<ToastEvent>, cx: &mut AsyncApp) {
    let mut handle: Option<AnyWindowHandle> = None;
    let mut view_entity: Option<gpui_kit::WeakEntity<HashToastView>> = None;

    while let Ok(event) = rx.recv().await {
        let mut updated_existing = false;
        if let (Some(win_handle), Some(weak)) = (handle, view_entity.as_ref()) {
            let ev = event.clone();
            let res = cx.update_window(win_handle, |_, _, cx| {
                weak.update(cx, |view, cx| view.apply_event(ev, cx)).is_ok()
            });
            if matches!(res, Ok(true)) {
                updated_existing = true;
            }
        }
        if updated_existing {
            continue;
        }

        handle = None;
        view_entity = None;

        let opened = open_toast_window(event, cx).await;
        if let Some((h, weak)) = opened {
            handle = Some(h);
            view_entity = Some(weak);
        }
    }
}

async fn open_toast_window(
    event: ToastEvent,
    cx: &mut AsyncApp,
) -> Option<(AnyWindowHandle, gpui_kit::WeakEntity<HashToastView>)> {
    let mut cursor = POINT::default();
    unsafe {
        let _ = GetCursorPos(&raw mut cursor);
    }
    let (work, _full, scale) = crate::popup_menu::monitor_bounds_and_scale(cursor.x, cursor.y);
    let win_w_logical = CARD_WIDTH + SHADOW_PAD * 2.0;
    let win_h_logical = CARD_HEIGHT + SHADOW_PAD * 2.0;
    let win_w = (win_w_logical * scale).round() as i32;
    let win_h = (win_h_logical * scale).round() as i32;
    let margin = (SCREEN_MARGIN * scale).round() as i32;
    let pad = (SHADOW_PAD * scale).round() as i32;
    let rtl = crate::i18n::active_language().is_rtl();
    let pos_x = if rtl {
        (work.left + margin - pad).max(work.left - pad)
    } else {
        (work.right - win_w - margin + pad).max(work.left - pad)
    };
    let pos_y = (work.bottom - win_h - margin + pad).max(work.top - pad);

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(-10000.), px(-10000.)),
            size: size(px(win_w_logical), px(win_h_logical)),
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

    let hwnd_box = std::sync::Arc::new(std::sync::atomic::AtomicIsize::new(0));
    let hwnd_for_cb = std::sync::Arc::clone(&hwnd_box);
    let task = cx.update(|cx| {
        cx.open_window(options, move |window, cx| {
            if let Ok(wh) = HasWindowHandle::window_handle(window)
                && let RawWindowHandle::Win32(raw) = wh.as_raw()
            {
                let hwnd = HWND(raw.hwnd.get() as *mut _);
                crate::popup_menu::configure_floating_transparent_hwnd(hwnd);
                hwnd_for_cb.store(hwnd.0 as isize, Ordering::Release);
            }
            cx.new(|cx| {
                let v = HashToastView::new(event.clone());
                v.schedule_after_event(&event, cx);
                v
            })
        })
    });
    let opened = task.await.ok()?;
    let any_handle: AnyWindowHandle = opened.into();
    let weak = cx
        .update_window(any_handle, |root, _, cx| {
            let entity = root.downcast::<HashToastView>().ok()?;
            entity.update(cx, |view, _| view.win_handle = Some(any_handle));
            Some(entity.downgrade())
        })
        .ok()??;
    // Show strictly after GPUI finishes creating the window so `options.show = false` doesn't re-hide it.
    let raw_hwnd = hwnd_box.load(Ordering::Acquire);
    if raw_hwnd != 0 {
        unsafe {
            let _ = SetWindowPos(
                HWND(raw_hwnd as *mut _),
                Some(HWND_TOPMOST),
                pos_x,
                pos_y,
                win_w,
                win_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    Some((any_handle, weak))
}

struct HashToastView {
    win_handle: Option<AnyWindowHandle>,
    job_id: u64,
    phase: ToastPhase,
    algorithm: &'static str,
    subtitle: String,
    progress: Option<f32>,
    exiting: bool,
    enter_seq: u64,
    exit_seq: u64,
}

impl HashToastView {
    fn new(event: ToastEvent) -> Self {
        let mut view = Self {
            win_handle: None,
            job_id: 0,
            phase: ToastPhase::Hashing,
            algorithm: "SHA-256",
            subtitle: String::new(),
            progress: None,
            exiting: false,
            enter_seq: 1,
            exit_seq: 0,
        };
        view.set_fields(&event);
        view
    }

    fn set_fields(&mut self, event: &ToastEvent) {
        match event {
            ToastEvent::Progress {
                job_id,
                algorithm,
                subtitle,
                progress,
            } => {
                self.job_id = *job_id;
                self.phase = ToastPhase::Hashing;
                self.algorithm = algorithm;
                self.subtitle = subtitle.clone();
                self.progress = progress.map(|p| p.clamp(0.0, 1.0));
            }
            ToastEvent::Done {
                job_id,
                algorithm,
                subtitle,
            } => {
                self.job_id = *job_id;
                self.phase = ToastPhase::Done;
                self.algorithm = algorithm;
                self.subtitle = subtitle.clone();
                self.progress = Some(1.0);
            }
            ToastEvent::Error { job_id, subtitle } => {
                self.job_id = *job_id;
                self.phase = ToastPhase::Error;
                self.subtitle = subtitle.clone();
                self.progress = None;
            }
            ToastEvent::Notice {
                title,
                subtitle,
                is_error,
            } => {
                self.phase = ToastPhase::Notice {
                    title: title.clone(),
                    is_error: *is_error,
                };
                self.subtitle = subtitle.clone();
                self.progress = None;
            }
        }
    }

    fn apply_event(&mut self, event: ToastEvent, cx: &mut Context<Self>) {
        // Don't let a standalone notice clobber an active hash progress bar, and ignore stale hash jobs.
        match &event {
            ToastEvent::Notice { .. } => {
                if self.phase == ToastPhase::Hashing && !self.exiting {
                    return;
                }
            }
            ToastEvent::Progress { job_id, .. }
            | ToastEvent::Done { job_id, .. }
            | ToastEvent::Error { job_id, .. } => {
                if *job_id < self.job_id {
                    return;
                }
            }
        }
        if self.exiting {
            self.exiting = false;
            self.enter_seq = self.enter_seq.wrapping_add(1);
        }
        self.set_fields(&event);
        self.schedule_after_event(&event, cx);
        cx.notify();
    }

    fn schedule_after_event(&self, event: &ToastEvent, cx: &mut Context<Self>) {
        let close_gen = ACTIVE_CLOSE_GEN.fetch_add(1, Ordering::AcqRel) + 1;
        let delay_ms = match event {
            ToastEvent::Progress { .. } => return,
            ToastEvent::Done { .. } | ToastEvent::Notice { is_error: false, .. } => {
                DONE_AUTO_CLOSE_MS
            }
            ToastEvent::Error { .. } | ToastEvent::Notice { is_error: true, .. } => {
                ERROR_AUTO_CLOSE_MS
            }
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(delay_ms))
                .await;
            if ACTIVE_CLOSE_GEN.load(Ordering::Acquire) != close_gen {
                return;
            }
            let _ = this.update(cx, |view, cx| view.begin_exit(close_gen, cx));
        })
        .detach();
    }

    fn begin_exit(&mut self, close_gen: u64, cx: &mut Context<Self>) {
        if self.exiting {
            return;
        }
        self.exiting = true;
        self.exit_seq = self.exit_seq.wrapping_add(1);
        cx.notify();
        let exit_wait = if cx.reduce_motion() { 0 } else { EXIT_MS };
        let Some(win_handle) = self.win_handle else {
            return;
        };
        cx.spawn(async move |_this, cx| {
            if exit_wait > 0 {
                cx.background_executor()
                    .timer(Duration::from_millis(exit_wait))
                    .await;
            }
            if ACTIVE_CLOSE_GEN.load(Ordering::Acquire) != close_gen {
                return;
            }
            let _ = cx.update_window(win_handle, |_, window, _| {
                window.remove_window();
            });
        })
        .detach();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        crate::shell_menu::cancel_active_hash();
        let close_gen = ACTIVE_CLOSE_GEN.fetch_add(1, Ordering::AcqRel) + 1;
        self.begin_exit(close_gen, cx);
    }
}

impl gpui_kit::Render for HashToastView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = crate::i18n::active_language();
        let s = lang.strings();
        let rtl = lang.is_rtl();
        let tokens = HeroTokens::for_theme(cx.theme());

        let (title, badge_bg, badge_fg, icon_name) = match self.phase {
            ToastPhase::Hashing => (
                s.copy_hash_calculating_tpl.replace("{alg}", self.algorithm),
                tokens.accent_soft,
                tokens.accent_soft_foreground,
                IconName::Copy,
            ),
            ToastPhase::Done => (
                s.copy_hash_copied_tpl.replace("{alg}", self.algorithm),
                tokens.success_soft,
                tokens.success_soft_foreground,
                IconName::Check,
            ),
            ToastPhase::Error => (
                s.copy_hash_failed.to_string(),
                tokens.danger_soft,
                tokens.danger_soft_foreground,
                IconName::TriangleAlert,
            ),
            ToastPhase::Notice { ref title, is_error } => (
                title.clone(),
                if is_error {
                    tokens.danger_soft
                } else {
                    tokens.success_soft
                },
                if is_error {
                    tokens.danger_soft_foreground
                } else {
                    tokens.success_soft_foreground
                },
                if is_error {
                    IconName::TriangleAlert
                } else {
                    IconName::Check
                },
            ),
        };

        let pct_label = self
            .progress
            .map(|p| format!("{}%", (p * 100.0).round().clamp(0.0, 100.0) as u32));

        let badge = div()
            .flex_shrink_0()
            .w(px(28.0))
            .h(px(28.0))
            .rounded_full()
            .bg(badge_bg)
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(icon_name).xsmall().text_color(badge_fg));

        let text_col = v_flex()
            .flex_1()
            .min_w_0()
            .when(rtl, |c| c.items_end())
            .when(!rtl, |c| c.items_start())
            .child(
                div()
                    .w_full()
                    .text_xs()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(tokens.overlay_foreground)
                    .truncate()
                    .child(title),
            )
            .child(
                div()
                    .w_full()
                    .text_xs()
                    .text_color(tokens.muted)
                    .truncate()
                    .child(self.subtitle.clone()),
            );

        let top_row = h_flex()
            .w_full()
            .items_center()
            .gap(px(10.0))
            .when(rtl, |r| r.flex_row_reverse())
            .child(badge)
            .child(text_col)
            .when(self.phase == ToastPhase::Hashing, |row| {
                row.when_some(pct_label, |r, pct| {
                    r.child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(tokens.muted)
                            .child(pct),
                    )
                })
                .child(
                    div()
                        .id("hash-toast-cancel")
                        .flex_shrink_0()
                        .w(px(22.0))
                        .h(px(22.0))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|st| st.bg(tokens.default_hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cancel(cx);
                        }))
                        .child(
                            Icon::new(IconName::Close)
                                .xsmall()
                                .text_color(tokens.muted),
                        ),
                )
            });

        let card = v_flex()
            .w(px(CARD_WIDTH))
            .min_h(px(if self.phase == ToastPhase::Hashing {
                CARD_HEIGHT
            } else {
                58.0
            }))
            .px(px(12.0))
            .py(px(10.0))
            .gap(px(8.0))
            .justify_center()
            .rounded(px(16.0))
            .bg(tokens.overlay)
            .border_1()
            .border_color(tokens.border)
            .shadow(tokens.overlay_shadow())
            .child(top_row)
            .when(self.phase == ToastPhase::Hashing, |c| {
                c.child(HeroProgressBar::new().sm().value(self.progress))
            });

        let reduce = cx.reduce_motion();
        let animated = if reduce {
            div().child(card).into_any_element()
        } else if self.exiting {
            div()
                .relative()
                .child(card)
                .with_animation(
                    ("hash-toast-exit", self.exit_seq),
                    Animation::new(Duration::from_millis(EXIT_MS))
                        .with_easing(HeroMotion::ease_out_fluid_fn()),
                    |el, t| el.opacity(1.0 - t).top(px(10.0 * t)),
                )
                .into_any_element()
        } else {
            div()
                .relative()
                .child(card)
                .with_animation(
                    ("hash-toast-enter", self.enter_seq),
                    Animation::new(Duration::from_millis(ENTER_MS))
                        .with_easing(HeroMotion::ease_out_fluid_fn()),
                    |el, t| el.opacity(t).top(px(14.0 * (1.0 - t))),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .p(px(SHADOW_PAD))
            .flex()
            .items_end()
            .justify_center()
            .child(animated)
    }
}
