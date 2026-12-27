use std::rc::Rc;

use gpui_kit::base::{Button as BaseButton, motion::transition};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, StyledExt as _};
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use super::button::HeroSize;
use super::tokens::{HeroMotion, HeroTokens};

/// Visual style matching HeroUI v3 `close-button.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroCloseButtonVariant {
    #[default]
    Default,
    Ghost,
}

/// Reusable HeroUI v3 `CloseButton` (`close-button.css`) built on `gpui_kit::base::Button`.
///
/// Used as the clear button inside `HeroSearchField` and dismiss affordance on overlays/alerts.
#[derive(IntoElement)]
pub struct HeroCloseButton {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroCloseButtonVariant,
    size: HeroSize,
    disabled: bool,
    accessibility_label: SharedString,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroCloseButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroCloseButtonVariant::Default,
            size: HeroSize::Md,
            disabled: false,
            accessibility_label: SharedString::from("Close"),
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: HeroCloseButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn ghost(self) -> Self {
        self.variant(HeroCloseButtonVariant::Ghost)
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

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = label.into();
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub(crate) fn resolve_bg(&self, tokens: &HeroTokens, hovered: bool) -> gpui_kit::Hsla {
        match self.variant {
            HeroCloseButtonVariant::Default => {
                if hovered {
                    tokens.default_hover
                } else {
                    tokens.default
                }
            }
            HeroCloseButtonVariant::Ghost => {
                if hovered {
                    tokens.default
                } else {
                    tokens.default.opacity(0.0)
                }
            }
        }
    }
}

impl Styled for HeroCloseButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroCloseButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };

        let focus_handle = window
            .use_keyed_state((self.id.clone(), "hero-close-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let focus_visible = focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled;

        let hovered_state =
            window.use_keyed_state((self.id.clone(), "hero-close-hover"), cx, |_, _| false);
        let pressed_state =
            window.use_keyed_state((self.id.clone(), "hero-close-press"), cx, |_, _| false);
        let is_hovered = !self.disabled && *hovered_state.read(cx);
        let is_pressed = !self.disabled && *pressed_state.read(cx);

        let target_bg = self.resolve_bg(&tokens, is_hovered || is_pressed);
        let target_fg = if is_hovered || is_pressed {
            tokens.foreground
        } else {
            tokens.muted
        };

        let animated_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-close-bg"),
            target_bg,
            HeroMotion::out(100),
            window,
            cx,
        );
        let animated_fg = HeroMotion::transition_color(
            (self.id.clone(), "hero-close-fg"),
            target_fg,
            HeroMotion::out(150),
            window,
            cx,
        );
        let press_t = transition(
            (self.id.clone(), "hero-close-press-t"),
            if is_pressed { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::press_quart(160),
            window,
            cx,
        );

        let (outer_px, icon_px) = match self.size {
            HeroSize::Sm => (20.0_f32, 12.0_f32),
            HeroSize::Md => (24.0_f32, 14.0_f32),
            HeroSize::Lg => (28.0_f32, 16.0_f32),
        };
        let inset = px(0.9 * press_t);

        let mut btn = BaseButton::new(self.id.clone())
            .aria_label(self.accessibility_label)
            .disabled(self.disabled)
            .flex_shrink_0()
            .size(px(outer_px))
            .flex()
            .items_center()
            .justify_center()
            .when(!self.disabled, |this| {
                let hs = hovered_state.clone();
                let ps1 = pressed_state.clone();
                let ps2 = pressed_state.clone();
                let ps3 = pressed_state.clone();
                this.track_focus(&focus_handle.tab_stop(true))
                    .cursor_pointer()
                    .on_hover(move |hovered, _, cx| {
                        hs.update(cx, |h, cx| {
                            if *h != *hovered {
                                *h = *hovered;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.stop_propagation();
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
            .when(self.disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .refine_style(&self.style);

        if let Some(on_click) = self.on_click {
            btn = btn.on_click(move |ev, window, cx| {
                cx.stop_propagation();
                on_click(ev, window, cx);
            });
        }

        btn.child(
            div()
                .size(px(outer_px) - inset * 2.0)
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(animated_bg)
                .when(focus_visible, |this| {
                    this.shadow(tokens.focus_ring_shadows())
                })
                .child(
                    Icon::new(IconName::Close)
                        .size(px(icon_px))
                        .text_color(animated_fg),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_button_ghost_starts_transparent_and_highlights_on_hover() {
        let tokens = HeroTokens::dark();
        let btn = HeroCloseButton::new("clear").ghost();
        assert_eq!(btn.resolve_bg(&tokens, false).a, 0.0);
        assert_eq!(btn.resolve_bg(&tokens, true), tokens.default);
    }
}
