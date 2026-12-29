//! HeroUI v3 `Toast` (`toast.css`) built on `gpui_kit::base::{Toast, ToastManager, ToastStack}`.
//!
//! Matches HeroUI v3 anatomy: `rounded-3xl` overlay card, semantic indicator & title,
//! muted description, hover-expanded stacking, and a bordered circular close button floating
//! at `-top-1 -end-1` outside the card corner.

use std::time::Duration;

use gpui_kit::base::{
    Button as BaseButton, LogicalStyledExt as _, Toast as BaseToast, ToastManager, ToastMotion,
    ToastOptions, ToastStack, ToastStackState, ToastTransitionStatus, motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, Size, h_flex, v_flex};
use gpui_kit::{
    Anchor, Animation, AnimationExt as _, BoxShadow, Context, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, Window, div, prelude::FluentBuilder as _,
    px, relative,
};

use super::tokens::{HeroMotion, HeroTokens};

const TOAST_WIDTH_PX: f32 = 382.0;
/// Space reserved above and at the end edge so the floating `-top-1 -end-1` close button
/// stays 100% inside both `BaseToast` and `ToastStack` hover/hit bounds with zero clipping.
const CLOSE_OVERHANG_PX: f32 = 4.0;
const CLOSE_BUTTON_PX: f32 = 20.0;
const CLOSE_ICON_PX: f32 = 12.0;
const TITLE_BAR_HEIGHT_PX: f32 = 34.0;
const VIEWPORT_MARGIN_PX: f32 = 16.0;
const ENTER_MS: u64 = 350;
const EXIT_MS: u64 = 250;
const TICK_INTERVAL_MS: u64 = 50;
const DEFAULT_TIMEOUT_SECS: u64 = 5;
const SLIDE_OFFSET_PX: f32 = 24.0;
const MAX_VISIBLE_TOASTS: usize = 5;

/// Semantic variants matching HeroUI v3 `toast.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroToastVariant {
    #[default]
    Default,
    Accent,
    Success,
    Warning,
    Danger,
}

impl HeroToastVariant {
    fn icon(self) -> IconName {
        match self {
            Self::Default | Self::Accent => IconName::Info,
            Self::Success => IconName::CircleCheck,
            Self::Warning => IconName::TriangleAlert,
            Self::Danger => IconName::CircleX,
        }
    }

    fn semantic_fg(self, tokens: &HeroTokens) -> Hsla {
        match self {
            Self::Default => tokens.overlay_foreground,
            Self::Accent => tokens.accent_soft_foreground,
            Self::Success => tokens.success_soft_foreground,
            Self::Warning => tokens.warning_soft_foreground,
            Self::Danger => tokens.danger_soft_foreground,
        }
    }
}

/// Data payload for a single HeroUI v3 toast notification.
#[derive(Clone, Debug)]
pub struct HeroToast {
    variant: HeroToastVariant,
    title: Option<SharedString>,
    message: SharedString,
    timeout: Option<Duration>,
}

#[allow(dead_code)]
impl HeroToast {
    pub fn new(variant: HeroToastVariant, message: impl Into<SharedString>) -> Self {
        Self {
            variant,
            title: None,
            message: message.into(),
            timeout: Some(Duration::from_secs(DEFAULT_TIMEOUT_SECS)),
        }
    }

    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::new(HeroToastVariant::Accent, message)
    }

    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::new(HeroToastVariant::Success, message)
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(HeroToastVariant::Warning, message)
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(HeroToastVariant::Danger, message)
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }
}

fn toast_motion() -> ToastMotion {
    ToastMotion {
        duration: Duration::from_millis(ENTER_MS),
        exit_duration: Duration::from_millis(EXIT_MS),
        collapsed_peek: px(12.0),
        expanded_gap: px(10.0),
        collapsed_scale_step: 0.05,
        collapsed_visible: 3,
    }
}

/// Scales shadow alpha so translucent entering/exiting cards do not reveal a dark slab underneath.
fn scale_shadow_alpha(shadows: &[BoxShadow], factor: f32) -> Vec<BoxShadow> {
    let f = factor.clamp(0.0, 1.0);
    shadows
        .iter()
        .map(|s| {
            let mut color = s.color;
            color.a *= f;
            BoxShadow::new(s.offset.x, s.offset.y, color)
                .blur_radius(s.blur_radius)
                .spread_radius(s.spread_radius)
        })
        .collect()
}

/// Window-scoped HeroUI v3 toast stack controller rendered as a single overlay layer.
pub struct HeroToastHost {
    manager: ToastManager<u64, HeroToast>,
    stack_state: ToastStackState,
    next_id: u64,
    tick_task: Option<Task<()>>,
}

impl HeroToastHost {
    pub fn new() -> Self {
        Self {
            manager: ToastManager::new(toast_motion()),
            stack_state: ToastStackState::default(),
            next_id: 1,
            tick_task: None,
        }
    }

    pub fn push(&mut self, toast: HeroToast, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let options = ToastOptions {
            timeout: toast.timeout,
        };
        let now = cx.background_executor().now();
        self.manager.push(id, toast, options, now);
        self.ensure_ticking(cx);
        cx.notify();
    }

    pub fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        if self.manager.dismiss(&id, now) {
            self.ensure_ticking(cx);
            cx.notify();
        }
    }

    fn ensure_ticking(&mut self, cx: &mut Context<Self>) {
        if self.tick_task.is_some() || self.manager.is_empty() {
            return;
        }
        self.tick_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(TICK_INTERVAL_MS))
                    .await;
                let keep_going = this
                    .update(cx, |host, cx| {
                        let now = cx.background_executor().now();
                        let paused = host.stack_state.is_expanded();
                        let advance = host.manager.advance(now, paused);
                        if advance.changed {
                            cx.notify();
                        }
                        if host.manager.is_empty() {
                            host.tick_task = None;
                            false
                        } else {
                            true
                        }
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    fn render_toast_item(
        &self,
        id: u64,
        toast: &HeroToast,
        status: ToastTransitionStatus,
        is_frontmost: bool,
        expanded: bool,
        rtl: bool,
        close_label: &'static str,
        tokens: &HeroTokens,
        focus_ring_enabled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let exiting = status == ToastTransitionStatus::Ending;
        let accent_fg = toast.variant.semantic_fg(tokens);
        let has_title = toast.title.is_some();
        let reduce_motion = cx.reduce_motion();

        let card_hovered_state =
            window.use_keyed_state(("hero-toast-hover", id), cx, |_, _| false);
        let close_hovered_state =
            window.use_keyed_state(("hero-toast-close-hover", id), cx, |_, _| false);
        let close_focus_handle = window
            .use_keyed_state(("hero-toast-close-focus", id), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();

        let card_hovered = *card_hovered_state.read(cx);
        let close_hovered = *close_hovered_state.read(cx);
        let close_focus_visible = close_focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled;

        let show_close =
            !exiting && (is_frontmost || expanded) && (card_hovered || close_hovered || close_focus_visible);
        let close_opacity = transition(
            format!("hero-toast-close-opacity-{id}"),
            if show_close { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::color_smooth(150),
            window,
            cx,
        );
        let close_bg = HeroMotion::transition_color(
            format!("hero-toast-close-bg-{id}"),
            if close_hovered {
                tokens.default
            } else {
                tokens.overlay
            },
            HeroMotion::out(100),
            window,
            cx,
        );
        let close_fg = HeroMotion::transition_color(
            format!("hero-toast-close-fg-{id}"),
            if close_hovered {
                tokens.foreground
            } else {
                tokens.muted
            },
            HeroMotion::out(150),
            window,
            cx,
        );

        let base_shadows = tokens.overlay_shadow();
        let animate_card = !reduce_motion && status != ToastTransitionStatus::Present;
        let title_el = toast.title.as_ref().map(|title| {
            div()
                .w_full()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .line_height(relative(1.4))
                .text_color(accent_fg)
                .text_start(cx)
                .child(crate::i18n::rtl_text(title.clone(), rtl))
        });

        let desc_el = div()
            .w_full()
            .text_sm()
            .line_height(relative(1.4))
            .text_color(tokens.muted)
            .text_start(cx)
            .child(crate::i18n::rtl_paragraph(toast.message.as_ref(), rtl));

        let card_hs = card_hovered_state.clone();
        let card = h_flex()
            .id(("hero-toast-card", id))
            .flex_row_dir(cx)
            .occlude()
            .w_full()
            .when(has_title, |d| d.items_start())
            .when(!has_title, |d| d.items_center())
            .gap_1p5()
            .rounded(tokens.radius.xxxl)
            .bg(tokens.overlay)
            .border_1()
            .border_color(tokens.border.opacity(0.65))
            .when(!animate_card, |d| d.shadow(base_shadows.clone()))
            .px_4()
            .py_3()
            .on_hover(move |hovered, _, cx| {
                card_hs.update(cx, |h, cx| {
                    if *h != *hovered {
                        *h = *hovered;
                        cx.notify();
                    }
                });
            })
            .on_aux_click(cx.listener(move |host, event: &gpui_kit::ClickEvent, _, cx| {
                if event.is_middle_click() {
                    host.dismiss(id, cx);
                }
            }))
            .child(
                div()
                    .p_1()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(toast.variant.icon())
                            .with_size(Size::Small)
                            .text_color(accent_fg),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .when_some(title_el, |this, el| this.child(el))
                    .child(desc_el),
            );

        let card_el = if animate_card {
            let anim_id = (
                if exiting {
                    "hero-toast-card-exit"
                } else {
                    "hero-toast-card-enter"
                },
                id,
            );
            let duration = if exiting { EXIT_MS } else { ENTER_MS };
            let shadows = base_shadows;
            card.with_animation(
                anim_id,
                Animation::new(Duration::from_millis(duration))
                    .with_easing(HeroMotion::ease_out_fluid_fn()),
                move |el, t| {
                    let opacity = if exiting { 1.0 - t } else { t };
                    el.opacity(opacity)
                        .shadow(scale_shadow_alpha(&shadows, opacity.powi(3)))
                },
            )
            .into_any_element()
        } else {
            card.into_any_element()
        };

        let close_btn = (!exiting).then(|| {
            let close_hs = close_hovered_state.clone();
            div()
                .absolute()
                .top(px(0.0))
                .inset_e(px(0.0), cx)
                .opacity(close_opacity)
                .child(
                    BaseButton::new(("hero-toast-close", id))
                        .aria_label(close_label)
                        .track_focus(&close_focus_handle.tab_stop(is_frontmost || expanded))
                        .size(px(CLOSE_BUTTON_PX))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(tokens.border)
                        .bg(close_bg)
                        .cursor_pointer()
                        .when(close_focus_visible, |this| {
                            this.shadow(tokens.focus_ring_shadows())
                        })
                        .on_hover(move |hovered, _, cx| {
                            close_hs.update(cx, |h, cx| {
                                if *h != *hovered {
                                    *h = *hovered;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |host, _, _, cx| {
                            cx.stop_propagation();
                            host.dismiss(id, cx);
                        }))
                        .child(
                            Icon::new(IconName::Close)
                                .size(px(CLOSE_ICON_PX))
                                .text_color(close_fg),
                        ),
                )
        });

        let root = BaseToast::new(("hero-toast", id))
            .transition_status(status)
            .relative()
            .w_full()
            .pt(px(CLOSE_OVERHANG_PX))
            .when(rtl, |this| this.pl(px(CLOSE_OVERHANG_PX)))
            .when(!rtl, |this| this.pr(px(CLOSE_OVERHANG_PX)))
            .child(card_el)
            .when_some(close_btn, |this, btn| this.child(btn));

        if !animate_card {
            root.into_any_element()
        } else {
            let anim_id = (
                if exiting {
                    "hero-toast-exit"
                } else {
                    "hero-toast-enter"
                },
                id,
            );
            let duration = if exiting { EXIT_MS } else { ENTER_MS };
            root.with_animation(
                anim_id,
                Animation::new(Duration::from_millis(duration))
                    .with_easing(HeroMotion::ease_out_fluid_fn()),
                move |el, t| {
                    let y = if exiting {
                        -SLIDE_OFFSET_PX * t
                    } else {
                        -SLIDE_OFFSET_PX * (1.0 - t)
                    };
                    el.top(px(y))
                },
            )
            .into_any_element()
        }
    }
}

impl Default for HeroToastHost {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for HeroToastHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.manager.is_empty() {
            return div().into_any_element();
        }

        let lang = crate::i18n::active_language();
        let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
        let close_label = lang.strings().key_close;
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let expanded = self.stack_state.is_expanded();
        let placement = if rtl {
            Anchor::TopLeft
        } else {
            Anchor::TopRight
        };

        let visible: Vec<(u64, HeroToast, ToastTransitionStatus)> = self
            .manager
            .visible(MAX_VISIBLE_TOASTS)
            .map(|(id, toast, status)| (*id, toast.clone(), status))
            .collect();
        let frontmost_id = visible
            .iter()
            .rev()
            .find(|(_, _, status)| *status != ToastTransitionStatus::Ending)
            .map(|(id, _, _)| *id);

        let mut stack = ToastStack::new("hero-toast-stack", self.stack_state.clone())
            .motion(toast_motion())
            .placement(placement)
            .w_full();
        for (id, toast, status) in visible {
            let is_frontmost = frontmost_id == Some(id);
            let el = self.render_toast_item(
                id,
                &toast,
                status,
                is_frontmost,
                expanded,
                rtl,
                close_label,
                &tokens,
                focus_ring_enabled,
                window,
                cx,
            );
            stack = stack.item(("hero-toast-item", id), el);
        }

        div()
            .absolute()
            .top(px(TITLE_BAR_HEIGHT_PX + VIEWPORT_MARGIN_PX - CLOSE_OVERHANG_PX))
            .when(rtl, |d| d.left(px(VIEWPORT_MARGIN_PX - CLOSE_OVERHANG_PX)))
            .when(!rtl, |d| {
                d.right(px(VIEWPORT_MARGIN_PX - CLOSE_OVERHANG_PX))
            })
            .w(px(TOAST_WIDTH_PX + CLOSE_OVERHANG_PX))
            .child(stack)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_variant_colors_match_semantic_tokens() {
        let dark = HeroTokens::dark();
        assert_eq!(
            HeroToastVariant::Success.semantic_fg(&dark),
            dark.success_soft_foreground
        );
        assert_eq!(
            HeroToastVariant::Accent.semantic_fg(&dark),
            dark.accent_soft_foreground
        );
        assert_eq!(
            HeroToastVariant::Warning.semantic_fg(&dark),
            dark.warning_soft_foreground
        );
        assert_eq!(
            HeroToastVariant::Danger.semantic_fg(&dark),
            dark.danger_soft_foreground
        );
        assert_eq!(
            HeroToastVariant::Default.semantic_fg(&dark),
            dark.overlay_foreground
        );
    }

    #[test]
    fn scale_shadow_alpha_clamps_and_multiplies_alpha() {
        let dark = HeroTokens::dark();
        let src = dark.overlay_shadow();
        let half = scale_shadow_alpha(&src, 0.5);
        assert_eq!(half.len(), src.len());
        assert!((half[0].color.a - src[0].color.a * 0.5).abs() < 1e-4);

        let zero = scale_shadow_alpha(&src, -1.0);
        assert!(zero.iter().all(|s| s.color.a == 0.0));
    }
}
