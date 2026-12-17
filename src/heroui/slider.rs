use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Slider as BaseSlider, SliderIndicator, SliderThumb,
    SliderTrack, motion::transition, slider::SliderState,
};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::{
    App, Axis, Entity, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::tokens::{HeroMotion, HeroTokens};

/// Reusable HeroUI v3 `Slider` matching `slider.css`:
/// 20px-tall rounded-xl track in `--default`, `--accent` fill, and signature 24×16 rounded-lg pill thumb.
#[derive(IntoElement)]
pub struct HeroSlider {
    state: Entity<SliderState>,
    style: StyleRefinement,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    tab_stop: bool,
    tab_index: isize,
}

#[allow(dead_code)]
impl HeroSlider {
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            state: state.clone(),
            style: StyleRefinement::default(),
            disabled: false,
            accessibility_label: None,
            tab_stop: true,
            tab_index: 0,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }
}

impl Styled for HeroSlider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled, pct) = {
            let theme = cx.theme();
            let state = self.state.read(cx);
            (
                HeroTokens::for_theme(theme),
                theme.focus_ring,
                state.percentage().end.clamp(0.0, 1.0),
            )
        };

        let entity_id = self.state.entity_id();
        let focus_handle = window
            .use_keyed_state(("hero-slider-focus", entity_id), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let focus_visible =
            focus_handle.is_focused(window) && window.last_input_was_keyboard() && focus_ring_enabled;

        let dragging_state =
            window.use_keyed_state(("hero-slider-drag", entity_id), cx, |_, _| false);
        let is_dragging = *dragging_state.read(cx);
        let hovered_state =
            window.use_keyed_state(("hero-slider-hover", entity_id), cx, |_, _| false);
        let is_hovered = *hovered_state.read(cx);

        // HeroUI `slider.css`: track h-5 (20px), rounded-xl (12px), thumb sleeve 28×20,
        // inner pill 24×16 rounded-lg (8px), scaling smoothly to 0.90 while dragging.
        let rtl = LayoutDirection::global(cx).is_rtl();
        let thumb_scale = transition(
            format!("hero-slider-thumb-scale-{:?}", entity_id),
            if is_dragging { 0.90_f32 } else { 1.0_f32 },
            HeroMotion::color_smooth(150),
            window,
            cx,
        );
        let track_h = px(20.);
        let sleeve_w = px(28.);
        let half_sleeve = px(14.);
        let inner_w = px(24. * thumb_scale);
        let inner_h = px(16. * thumb_scale);
        let sleeve_bg = transition(
            format!("hero-slider-sleeve-bg-{:?}", entity_id),
            if (is_hovered || is_dragging) && !self.disabled {
                tokens.accent_hover
            } else {
                tokens.accent
            },
            HeroMotion::color_smooth(180),
            window,
            cx,
        );

        BaseSlider::new(&self.state)
            .axis(Axis::Horizontal)
            .disabled(self.disabled)
            .when(!self.disabled || focus_handle.is_focused(window), |this| {
                this.track_focus(
                    &focus_handle
                        .tab_index(self.tab_index)
                        .tab_stop(self.tab_stop && !self.disabled),
                )
            })
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .flex()
            .items_center()
            .w_full()
            .when(self.disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .refine_style(&self.style)
            .child(
                SliderTrack::new(&self.state)
                    .axis(Axis::Horizontal)
                    .disabled(self.disabled)
                    .relative()
                    .w_full()
                    .h(track_h)
                    .rounded(tokens.radius.xl)
                    .bg(tokens.default)
                    .overflow_hidden()
                    .flex_shrink_0()
                    .when(pct > 0.001, |this| {
                        // Leading cap with rounded start corners (`sleeve_w` avoids GPUI clamping radius to half-width).
                        this.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .inset_s(px(0.), cx)
                                .w(sleeve_w)
                                .when(!rtl, |d| {
                                    d.rounded_tl(tokens.radius.xl).rounded_bl(tokens.radius.xl)
                                })
                                .when(rtl, |d| {
                                    d.rounded_tr(tokens.radius.xl).rounded_br(tokens.radius.xl)
                                })
                                .bg(sleeve_bg),
                        )
                    })
                    .child(
                        h_flex()
                            .size_full()
                            .px(half_sleeve)
                            .child(
                                SliderIndicator::new(&self.state)
                                    .relative()
                                    .size_full()
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .inset_s(px(0.), cx)
                                            .inset_e(relative(1.0 - pct), cx)
                                            .bg(sleeve_bg),
                                    )
                                    .child(
                                        SliderThumb::new(&self.state)
                                            .axis(Axis::Horizontal)
                                            .start(false)
                                            .disabled(self.disabled)
                                            .absolute()
                                            .top_0()
                                            .inset_s(relative(pct), cx)
                                            .ms(-half_sleeve, cx)
                                            .w(sleeve_w)
                                            .h(track_h)
                                            .rounded(tokens.radius.xl)
                                            .bg(sleeve_bg)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(!self.disabled, |this| {
                                                let hs = hovered_state.clone();
                                                let ds1 = dragging_state.clone();
                                                let ds2 = dragging_state.clone();
                                                let ds3 = dragging_state.clone();
                                                this.cursor_pointer()
                                                    .on_hover(move |hovered, _, cx| {
                                                        hs.update(cx, |h, cx| {
                                                            if *h != *hovered {
                                                                *h = *hovered;
                                                                cx.notify();
                                                            }
                                                        });
                                                    })
                                                    .capture_any_mouse_down(move |_, _, cx| {
                                                        ds1.update(cx, |d, cx| {
                                                            if !*d {
                                                                *d = true;
                                                                cx.notify();
                                                            }
                                                        });
                                                    })
                                                    .capture_any_mouse_up(move |_, _, cx| {
                                                        ds2.update(cx, |d, cx| {
                                                            if *d {
                                                                *d = false;
                                                                cx.notify();
                                                            }
                                                        });
                                                    })
                                                    .on_mouse_up_out(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            ds3.update(cx, |d, cx| {
                                                                if *d {
                                                                    *d = false;
                                                                    cx.notify();
                                                                }
                                                            });
                                                        },
                                                    )
                                            })
                                            .when(focus_visible, |this| {
                                                this.shadow(tokens.focus_ring_shadows())
                                            })
                                            .child(
                                                div()
                                                    .w(inner_w)
                                                    .h(inner_h)
                                                    .rounded(tokens.radius.lg)
                                                    .bg(tokens.accent_foreground)
                                                    .shadow(tokens.field_shadow()),
                                            ),
                                    ),
                            ),
                    ),
            )
    }
}
