use std::rc::Rc;

use gpui_kit::base::{
    Button as BaseButton, Collapsible, LogicalStyledExt as _, StyledExt as _, motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, Pixels, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, radians,
};

use super::modified_bar::HeroModifiedBar;
use super::tokens::{HeroMotion, HeroTokens};

/// Reusable HeroUI v3 `Disclosure` (`disclosure.css` / `accordion.css`) built on
/// `gpui_kit::base::Collapsible` (`MotionReveal`) and `gpui_kit::base::Button`.
///
/// Animates content height & opacity smoothly (`200ms` fluid) and rotates its
/// trailing chevron `-180°` (`250ms`), honoring `cx.reduce_motion()` and RTL.
#[derive(IntoElement)]
pub struct HeroDisclosure {
    id: ElementId,
    style: StyleRefinement,
    expanded: bool,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    trailing_meta: Option<SharedString>,
    edge_indicator: Option<HeroModifiedBar>,
    rounded_bottom: Option<Pixels>,
    trigger: Option<AnyElement>,
    content: Option<AnyElement>,
    on_toggle: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroDisclosure {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            expanded: false,
            disabled: false,
            accessibility_label: None,
            trailing_meta: None,
            edge_indicator: None,
            rounded_bottom: None,
            trigger: None,
            content: None,
            on_toggle: None,
        }
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Quiet trailing summary text rendered just before the disclosure chevron (e.g. `"3 of 4"`).
    pub fn trailing_meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.trailing_meta = Some(meta.into());
        self
    }

    pub fn edge_indicator(mut self, indicator: HeroModifiedBar) -> Self {
        self.edge_indicator = Some(indicator);
        self
    }

    /// Rounds the trigger's bottom corners when collapsed so a flush disclosure inside
    /// a rounded `HeroCard` stays concentric without bleeding outside the card's bottom curve.
    pub fn rounded_bottom(mut self, radius: Pixels) -> Self {
        self.rounded_bottom = Some(radius);
        self
    }

    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    pub fn on_toggle(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    pub(crate) fn trigger_bg(tokens: &HeroTokens, hovered: bool) -> gpui_kit::Hsla {
        let base = if tokens.is_dark {
            tokens.surface_secondary
        } else {
            tokens.default
        };
        if hovered {
            base.opacity(if tokens.is_dark { 0.55 } else { 0.45 })
        } else {
            base.opacity(0.0)
        }
    }
}

impl Styled for HeroDisclosure {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroDisclosure {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };

        let expanded = self.expanded;
        let disabled = self.disabled;
        let anim_ms = crate::ui_tweaks::DISCLOSURE_ANIM_MS;

        let focus_handle = window
            .use_keyed_state((self.id.clone(), "disclosure-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let hovered_state =
            window.use_keyed_state((self.id.clone(), "disclosure-hover"), cx, |_, _| false);

        let is_hovered = !disabled && *hovered_state.read(cx);
        let focus_visible = focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled
            && !disabled;

        let reveal_t = transition(
            (self.id.clone(), "disclosure-reveal"),
            if expanded { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::fluid(anim_ms),
            window,
            cx,
        );
        let chevron_t = transition(
            (self.id.clone(), "disclosure-chevron"),
            if expanded { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::color_smooth(250),
            window,
            cx,
        );
        let trigger_bg = HeroMotion::transition_color(
            (self.id.clone(), "disclosure-bg"),
            Self::trigger_bg(&tokens, is_hovered),
            HeroMotion::hover_bg(),
            window,
            cx,
        );

        let on_toggle = self.on_toggle;
        let mut trigger_btn = BaseButton::new((self.id.clone(), "trigger"))
            .relative()
            .disabled(disabled)
            .w_full()
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .justify_between()
            .gap_3()
            .px_4()
            .py_3()
            .bg(trigger_bg)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .when_some(self.rounded_bottom, |this, radius| {
                this.when(!expanded && reveal_t < 0.02, |this| this.rounded_b(radius))
            })
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when(!disabled, |this| {
                let hs = hovered_state.clone();
                this.cursor_pointer()
                    .track_focus(&focus_handle.tab_stop(true))
                    .on_hover(move |hovered, _, cx| {
                        hs.update(cx, |h, cx| {
                            if *h != *hovered {
                                *h = *hovered;
                                cx.notify();
                            }
                        });
                    })
            });

        if !disabled {
            if let Some(cb) = on_toggle {
                trigger_btn = trigger_btn.on_click(move |_, window, cx| {
                    let next = !expanded;
                    cb(&next, window, cx);
                });
            }
        }

        let trigger_btn = trigger_btn
            .when_some(self.edge_indicator, |this, indicator| this.child(indicator))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when_some(self.trigger, |this, el| this.child(el)),
            )
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .when_some(self.trailing_meta, |this, meta| {
                        this.child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(tokens.muted)
                                .whitespace_nowrap()
                                .child(meta),
                        )
                    })
                    .child(
                        crate::icons::solar_linear_icon("alt-arrow-down")
                            .size(px(15.))
                            .text_color(if is_hovered {
                                tokens.foreground
                            } else {
                                tokens.muted
                            })
                            .rotate(radians(std::f32::consts::PI * chevron_t))
                            .flex_shrink_0(),
                    ),
            );

        let mut collapsible = Collapsible::new()
            .open(expanded)
            .reveal((self.id.clone(), "reveal"), reveal_t)
            .w_full()
            .child(trigger_btn);

        if let Some(content) = self.content {
            collapsible = collapsible.content(
                v_flex()
                    .w_full()
                    .opacity(reveal_t.clamp(0.0, 1.0))
                    .child(content),
            );
        }

        v_flex()
            .w_full()
            .child(collapsible)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disclosure_trigger_starts_transparent_and_highlights_on_hover() {
        for tokens in [HeroTokens::dark(), HeroTokens::light()] {
            assert_eq!(HeroDisclosure::trigger_bg(&tokens, false).a, 0.0);
            assert!(HeroDisclosure::trigger_bg(&tokens, true).a > 0.0);
        }
    }
}
