use std::rc::Rc;

use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Switch as BaseSwitch, SwitchThumb, SwitchTrack,
    motion::transition, spring,
};
use gpui_kit::component::{ActiveTheme as _, Side, StyledExt as _, tooltip::Tooltip, v_flex};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::button::HeroSize;
use super::tokens::{HeroMotion, HeroTokens, mix_weighted};

/// Reusable HeroUI v3 `Switch` with HeroUI's signature wide rectangular-pill thumb (`1.375:1`),
/// spring travel animation, and semantic tokens.
#[derive(IntoElement)]
pub struct HeroSwitch {
    id: ElementId,
    style: StyleRefinement,
    size: HeroSize,
    checked: bool,
    disabled: bool,
    label: Option<SharedString>,
    description: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    label_side: Side,
    tooltip: Option<SharedString>,
    tab_stop: bool,
    tab_index: isize,
    on_change: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroSwitch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            size: HeroSize::Md,
            checked: false,
            disabled: false,
            label: None,
            description: None,
            accessibility_label: None,
            label_side: Side::Right,
            tooltip: None,
            tab_stop: true,
            tab_index: 0,
            on_change: None,
        }
    }

    pub fn with_size(mut self, size: HeroSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.with_size(HeroSize::Sm)
    }

    pub fn md(self) -> Self {
        self.with_size(HeroSize::Md)
    }

    pub fn lg(self) -> Self {
        self.with_size(HeroSize::Lg)
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn label_side(mut self, side: Side) -> Self {
        self.label_side = side;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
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

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub(crate) fn unchecked_track_bg(tokens: &HeroTokens, active: bool) -> gpui_kit::Hsla {
        if tokens.is_dark {
            if active {
                tokens.default.opacity(0.80)
            } else {
                tokens.default
            }
        } else if active {
            mix_weighted(tokens.default, 52.0, tokens.default_foreground, 48.0)
        } else {
            mix_weighted(tokens.default, 60.0, tokens.default_foreground, 40.0)
        }
    }
}

impl Styled for HeroSwitch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroSwitch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let checked = self.checked;
        let disabled = self.disabled;

        let hovered_state =
            window.use_keyed_state((self.id.clone(), "hero-switch-hover"), cx, |_, _| false);
        let pressed_state =
            window.use_keyed_state((self.id.clone(), "hero-switch-press"), cx, |_, _| false);
        let is_hovered = !disabled && *hovered_state.read(cx);
        let is_pressed = !disabled && *pressed_state.read(cx);

        let focus_handle = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focus_visible =
            focus_handle.is_focused(window) && window.last_input_was_keyboard() && focus_ring_enabled;

        // Exact HeroUI v3 `switch.css` dimensions (`rem` = 16px):
        // sm: 32x16 track (rounded-lg 8px), thumb 16.5x12 (rounded-md 6px)
        // md: 40x20 track (rounded-xl 12px), thumb 22x16 (rounded-lg 8px)
        // lg: 48x24 track (rounded-xl 12px), thumb 27.5x20 (rounded-xl 12px)
        let (track_w, track_h, track_radius, thumb_w, thumb_h, thumb_radius) = match self.size {
            HeroSize::Sm => (
                px(32.),
                px(16.),
                tokens.radius.lg,
                px(16.5),
                px(12.),
                tokens.radius.md,
            ),
            HeroSize::Md => (
                px(40.),
                px(20.),
                tokens.radius.xl,
                px(22.),
                px(16.),
                tokens.radius.lg,
            ),
            HeroSize::Lg => (
                px(48.),
                px(24.),
                tokens.radius.xl,
                px(27.5),
                px(20.),
                tokens.radius.xl,
            ),
        };
        let inset = px(2.);
        let press_stretch_t = transition(
            (self.id.clone(), "hero-switch-stretch"),
            if is_pressed { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::press_quart(140),
            window,
            cx,
        );
        let thumb_stretch = px(2.0 * press_stretch_t);
        let eff_thumb_w = thumb_w + thumb_stretch;
        let travel = track_w - eff_thumb_w - inset * 2.0;

        let thumb_x = spring(
            (self.id.clone(), "hero-switch-thumb"),
            if checked { travel } else { px(0.) },
            HeroMotion::switch_spring().with_travel(!disabled),
            window,
            cx,
        );

        let target_track_bg = if checked {
            if is_hovered || is_pressed {
                tokens.accent_hover
            } else {
                tokens.accent
            }
        } else {
            Self::unchecked_track_bg(&tokens, is_hovered || is_pressed)
        };
        let track_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-switch-track-bg"),
            target_track_bg,
            HeroMotion::color_smooth(250),
            window,
            cx,
        );

        let target_thumb_bg = if disabled && !checked {
            tokens.default_foreground.opacity(0.20)
        } else if checked {
            tokens.accent_foreground
        } else {
            tokens.white
        };
        let thumb_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-switch-thumb-bg"),
            target_thumb_bg,
            HeroMotion::hover_bg(),
            window,
            cx,
        );

        let rtl = LayoutDirection::global(cx).is_rtl();
        let accessibility_label = self.accessibility_label.or_else(|| self.label.clone());
        let desc_indent = track_w + px(12.);

        let control = BaseSwitch::new(self.id.clone())
            .checked(checked)
            .disabled(disabled)
            .tab_stop(self.tab_stop)
            .tab_index(self.tab_index)
            .track_focus(&focus_handle)
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(self.on_change, |this, handler| {
                this.on_change(move |next, _, window, cx| handler(&next, window, cx))
            })
            .when(!disabled, |this| {
                let hs = hovered_state.clone();
                let ps1 = pressed_state.clone();
                let ps2 = pressed_state.clone();
                let ps3 = pressed_state.clone();
                this.on_hover(move |hovered, _, cx| {
                    hs.update(cx, |h, cx| {
                        if *h != *hovered {
                            *h = *hovered;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    ps1.update(cx, |p, cx| {
                        if !*p {
                            *p = true;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    ps2.update(cx, |p, cx| {
                        if *p {
                            *p = false;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    ps3.update(cx, |p, cx| {
                        if *p {
                            *p = false;
                            cx.notify();
                        }
                    });
                })
            })
            .h_flex()
            .gap_3()
            .items_center()
            .when(!disabled, |this| this.cursor_pointer())
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when(self.label_side.is_left() != rtl, |this| {
                this.flex_row_reverse()
            })
            .when_some(self.tooltip, |this, tip| {
                let shaped = SharedString::from(crate::i18n::rtl_text(tip.as_ref(), rtl));
                this.tooltip(move |window, cx| Tooltip::new(shaped.clone()).build(window, cx))
            })
            .child(
                SwitchTrack::new((self.id.clone(), "track"))
                    .checked(checked)
                    .disabled(disabled)
                    .w(track_w)
                    .h(track_h)
                    .flex_shrink_0()
                    .rounded(track_radius)
                    .flex_row_dir(cx)
                    .items_center()
                    .px(inset)
                    .bg(track_bg)
                    .when(focus_visible, |this| {
                        this.shadow(tokens.focus_ring_shadows())
                    })
                    .child(
                        SwitchThumb::new(checked)
                            .w(eff_thumb_w)
                            .h(thumb_h)
                            .rounded(thumb_radius)
                            .inset_s(thumb_x, cx)
                            .bg(thumb_bg)
                            .when(!disabled, |this| {
                                if checked {
                                    this.shadow(HeroTokens::switch_checked_thumb_shadow())
                                } else {
                                    this.shadow(tokens.field_shadow())
                                }
                            })
                            .when(disabled && checked, |this| this.opacity(0.40)),
                    ),
            )
            .when_some(self.label, |this, label| {
                this.child(
                    div()
                        .min_w_0()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .line_height(relative(1.25))
                        .text_color(tokens.foreground)
                        .child(crate::i18n::rtl_text(label.as_ref(), rtl)),
                )
            });

        v_flex()
            .items_start()
            .gap_1()
            .refine_style(&self.style)
            .child(control)
            .when_some(self.description, |this, desc| {
                this.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .ps(desc_indent, cx)
                        .text_xs()
                        .text_color(tokens.muted)
                        .when(disabled, |this| this.opacity(tokens.disabled_opacity))
                        .child(desc),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(c: gpui_kit::Hsla) -> f32 {
        let rgba: gpui_kit::Rgba = c.into();
        let lin = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(rgba.r) + 0.7152 * lin(rgba.g) + 0.0722 * lin(rgba.b)
    }

    #[test]
    fn light_unchecked_switch_track_clears_non_text_contrast() {
        let tokens = HeroTokens::light();
        let track = HeroSwitch::unchecked_track_bg(&tokens, false);
        let hovered = HeroSwitch::unchecked_track_bg(&tokens, true);
        let l_card = relative_luminance(tokens.surface);
        let l_track = relative_luminance(track);
        let l_hover = relative_luminance(hovered);
        let ratio = (l_card + 0.05) / (l_track + 0.05);
        assert!(ratio >= 3.0, "expected >= 3.0:1 contrast, got {ratio:.2}:1");
        assert!(l_hover < l_track, "light hover should darken track");
    }
}
