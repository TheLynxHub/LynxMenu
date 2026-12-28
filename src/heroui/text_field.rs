use std::rc::Rc;

use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::{
    App, ElementId, Entity, Focusable as _, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::button::HeroSize;
use super::close_button::HeroCloseButton;
use super::tokens::{HeroMotion, HeroTokens};

/// Visual variant matching HeroUI v3 `input.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroTextFieldVariant {
    /// Elevated field surface (`--field-background`, `--field-shadow`) for base canvas backgrounds.
    #[default]
    Primary,
    /// Subtle translucent `--fill` field designed to sit inside elevated `HeroCard` surfaces.
    Secondary,
}

/// Reusable HeroUI v3 `TextField` (`textfield.css` + `input.css` + `label.css` +
/// `description.css` + `field-error.css`) backed by a real GPUI `InputState`.
#[derive(IntoElement)]
pub struct HeroTextField {
    id: ElementId,
    state: Entity<InputState>,
    style: StyleRefinement,
    variant: HeroTextFieldVariant,
    size: HeroSize,
    label: Option<SharedString>,
    placeholder: Option<SharedString>,
    description: Option<SharedString>,
    error_message: Option<SharedString>,
    icon: Option<Icon>,
    required: bool,
    invalid: bool,
    disabled: bool,
    clearable: bool,
    clear_label: SharedString,
    on_clear: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    on_key_down: Option<Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroTextField {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            variant: HeroTextFieldVariant::Primary,
            size: HeroSize::Md,
            label: None,
            placeholder: None,
            description: None,
            error_message: None,
            icon: None,
            required: false,
            invalid: false,
            disabled: false,
            clearable: false,
            clear_label: SharedString::from("Clear"),
            on_clear: None,
            on_key_down: None,
        }
    }

    pub fn variant(mut self, variant: HeroTextFieldVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(HeroTextFieldVariant::Primary)
    }

    pub fn secondary(self) -> Self {
        self.variant(HeroTextFieldVariant::Secondary)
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

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn error_message(mut self, error: impl Into<SharedString>) -> Self {
        self.error_message = Some(error.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = label.into();
        self
    }

    pub fn on_clear(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }

    pub fn on_key_down(
        mut self,
        handler: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_key_down = Some(Rc::new(handler));
        self
    }

    /// Resolves `(background, border)` matching HeroUI v3 `input.css` state tokens.
    pub(crate) fn resolve_colors(
        tokens: &HeroTokens,
        variant: HeroTextFieldVariant,
        hovered: bool,
        focused: bool,
        invalid: bool,
    ) -> (Hsla, Hsla) {
        let bg = match variant {
            HeroTextFieldVariant::Primary => {
                if focused {
                    tokens.field_focus
                } else if hovered {
                    tokens.field_hover
                } else {
                    tokens.field_background
                }
            }
            HeroTextFieldVariant::Secondary => {
                // Switch to opaque `field_focus` while focused so the outer focus ring never bleeds inside.
                if focused {
                    tokens.field_focus
                } else if hovered {
                    tokens.fill_hover
                } else {
                    tokens.fill
                }
            }
        };
        let border = if invalid {
            tokens.danger
        } else if focused {
            tokens.field_border_focus
        } else if hovered {
            tokens.field_border_hover
        } else if variant == HeroTextFieldVariant::Secondary {
            tokens.border.opacity(if tokens.is_dark { 0.85 } else { 0.90 })
        } else {
            tokens.border
        };
        (bg, border)
    }
}

impl Styled for HeroTextField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroTextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled, rtl) = {
            let theme = cx.theme();
            (
                HeroTokens::for_theme(theme),
                theme.focus_ring,
                LayoutDirection::global(cx).is_rtl(),
            )
        };

        // Guard `set_placeholder` behind keyed state because `InputState::set_placeholder`
        // notifies unconditionally.
        if let Some(placeholder) = self.placeholder.clone() {
            let last_placeholder = window.use_keyed_state(
                (self.id.clone(), "hero-tf-placeholder"),
                cx,
                |_, _| Option::<SharedString>::None,
            );
            if last_placeholder.read(cx).as_ref() != Some(&placeholder) {
                last_placeholder.update(cx, |p, _| *p = Some(placeholder.clone()));
                self.state.update(cx, |input, cx| {
                    input.set_placeholder(placeholder.clone(), window, cx);
                });
            }
        }

        let (is_empty, is_focused) = {
            let input = self.state.read(cx);
            (
                input.value().is_empty(),
                input.focus_handle(cx).is_focused(window),
            )
        };

        let hovered_state =
            window.use_keyed_state((self.id.clone(), "hero-tf-hover"), cx, |_, _| false);
        let is_hovered = !self.disabled && *hovered_state.read(cx);

        let (target_bg, target_border) =
            Self::resolve_colors(&tokens, self.variant, is_hovered, is_focused, self.invalid);

        let animated_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-tf-bg"),
            target_bg,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );
        let animated_border = HeroMotion::transition_color(
            (self.id.clone(), "hero-tf-border"),
            target_border,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );
        let icon_color = HeroMotion::transition_color(
            (self.id.clone(), "hero-tf-icon"),
            if self.invalid {
                tokens.danger
            } else if is_focused {
                tokens.foreground.opacity(0.85)
            } else {
                tokens.field_placeholder
            },
            HeroMotion::color_smooth(150),
            window,
            cx,
        );

        let (height, text_px, input_size, icon_px) = match self.size {
            HeroSize::Sm => (px(34.), px(13.), Size::Small, px(14.)),
            HeroSize::Md => (px(38.), px(13.5), Size::Medium, px(15.)),
            HeroSize::Lg => (px(42.), px(14.), Size::Medium, px(16.)),
        };

        let state_for_clear = self.state.clone();
        let on_clear = self.on_clear.clone();
        let clear_id = (self.id.clone(), "clear");

        let focus_ring_color = if self.invalid {
            tokens.danger.opacity(0.22)
        } else {
            tokens.focus.opacity(0.24)
        };

        let field_shell = h_flex()
            .id(self.id)
            .flex_row_dir(cx)
            .w_full()
            .h(height)
            .items_center()
            .gap_2()
            .px_2p5()
            .rounded(tokens.radius.field)
            .bg(animated_bg)
            .border_1()
            .border_color(animated_border)
            .when(
                self.variant == HeroTextFieldVariant::Primary && !is_focused && !self.invalid,
                |this| this.shadow(tokens.field_shadow()),
            )
            .when(is_focused && focus_ring_enabled, |this| {
                this.shadow(vec![
                    gpui_kit::BoxShadow::new(px(0.), px(0.), focus_ring_color)
                        .blur_radius(px(0.))
                        .spread_radius(px(2.)),
                ])
            })
            .when(!self.disabled, |this| {
                let hs = hovered_state.clone();
                this.on_hover(move |hovered, _, cx| {
                    hs.update(cx, |h, cx| {
                        if *h != *hovered {
                            *h = *hovered;
                            cx.notify();
                        }
                    });
                })
            })
            .when(self.disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when_some(self.on_key_down, |this, handler| {
                this.on_key_down(move |ev, window, cx| handler(ev, window, cx))
            })
            .when_some(self.icon, |this, icon| {
                this.child(icon.size(icon_px).text_color(icon_color).flex_shrink_0())
            })
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.state)
                        .with_size(input_size)
                        .disabled(self.disabled)
                        .cleanable(false)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .p_0()
                        .w_full()
                        .text_size(text_px)
                        .text_color(tokens.field_foreground),
                ),
            )
            .when(self.clearable && !is_empty && !self.disabled, |this| {
                this.child(
                    HeroCloseButton::new(clear_id)
                        .ghost()
                        .sm()
                        .accessibility_label(self.clear_label)
                        .on_click(move |_, window, cx| {
                            state_for_clear.update(cx, |input, cx| {
                                input.set_value("", window, cx);
                            });
                            if let Some(cb) = &on_clear {
                                cb(window, cx);
                            }
                        }),
                )
            });

        v_flex()
            .w_full()
            .gap_1()
            .when(rtl, |this| this.items_end())
            .refine_style(&self.style)
            .when_some(self.label, |this, label| {
                let label_color = if self.invalid {
                    tokens.danger
                } else {
                    tokens.foreground
                };
                this.child(
                    h_flex()
                        .flex_row_dir(cx)
                        .items_center()
                        .gap_0p5()
                        .when(self.disabled, |d| d.opacity(tokens.disabled_opacity))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(label_color)
                                .child(crate::i18n::rtl_text(label, rtl)),
                        )
                        .when(self.required, |d| {
                            d.child(div().text_xs().font_medium().text_color(tokens.danger).child("*"))
                        }),
                )
            })
            .child(field_shell)
            .when(self.invalid, |this| {
                this.when_some(self.error_message.clone(), |this, err| {
                    this.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .px_0p5()
                            .text_xs()
                            .line_height(relative(1.4))
                            .text_color(tokens.danger)
                            .text_start(cx)
                            .child(crate::i18n::rtl_paragraph(err, rtl)),
                    )
                })
            })
            .when(!self.invalid, |this| {
                this.when_some(self.description, |this, desc| {
                    this.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .px_0p5()
                            .text_xs()
                            .line_height(relative(1.4))
                            .text_color(tokens.muted)
                            .text_start(cx)
                            .child(crate::i18n::rtl_paragraph(desc, rtl)),
                    )
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_field_resolves_distinct_states_and_opaque_focus_fill() {
        for tokens in [HeroTokens::light(), HeroTokens::dark()] {
            let (rest_bg, rest_border) = HeroTextField::resolve_colors(
                &tokens,
                HeroTextFieldVariant::Secondary,
                false,
                false,
                false,
            );
            let (focus_bg, focus_border) = HeroTextField::resolve_colors(
                &tokens,
                HeroTextFieldVariant::Secondary,
                false,
                true,
                false,
            );
            let (_, invalid_border) = HeroTextField::resolve_colors(
                &tokens,
                HeroTextFieldVariant::Secondary,
                false,
                false,
                true,
            );

            assert_ne!(rest_bg, focus_bg);
            assert_eq!(focus_bg, tokens.field_focus);
            assert_eq!(focus_border, tokens.field_border_focus);
            assert_ne!(rest_border, focus_border);
            assert_eq!(invalid_border, tokens.danger);
        }
    }
}
