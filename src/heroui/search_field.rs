use std::rc::Rc;

use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size, StyledExt as _, h_flex};
use gpui_kit::{
    App, ElementId, Entity, Focusable as _, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use super::close_button::HeroCloseButton;
use super::kbd::HeroKbd;
use super::tokens::{HeroMotion, HeroTokens};

/// Visual variant matching HeroUI v3 `search-field.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSearchFieldVariant {
    /// Standard elevated field with `--field-shadow`.
    #[default]
    Primary,
    /// Lower-emphasis translucent `--fill` field designed for sidebars and surfaces.
    Secondary,
}

/// Reusable HeroUI v3 `SearchField` (`search-field.css`) backed by a real GPUI `InputState`.
///
/// Features:
/// - HeroUI `rounded-field` (`12px`), `h-9` (`36px`) frame
/// - Leading search icon (defaults to Solar `minimalistic-magnifier`)
/// - Smooth `150ms --ease-smooth` hover/focus fill & border transitions
/// - Optional trailing shortcut hint (`HeroKbd`) when empty and unfocused
/// - Animated `HeroCloseButton` clear action when text is entered
/// - Full RTL mirroring and keyboard focus ring
#[derive(IntoElement)]
pub struct HeroSearchField {
    id: ElementId,
    state: Entity<InputState>,
    style: StyleRefinement,
    variant: HeroSearchFieldVariant,
    placeholder: Option<SharedString>,
    shortcut_hint: Option<SharedString>,
    clear_label: SharedString,
    icon: Option<Icon>,
    disabled: bool,
    on_clear: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    on_key_down: Option<Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroSearchField {
    pub fn new(id: impl Into<ElementId>, state: &Entity<InputState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            variant: HeroSearchFieldVariant::Primary,
            placeholder: None,
            shortcut_hint: None,
            clear_label: SharedString::from("Clear search"),
            icon: None,
            disabled: false,
            on_clear: None,
            on_key_down: None,
        }
    }

    pub fn variant(mut self, variant: HeroSearchFieldVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(HeroSearchFieldVariant::Primary)
    }

    pub fn secondary(self) -> Self {
        self.variant(HeroSearchFieldVariant::Secondary)
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn shortcut_hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.shortcut_hint = Some(hint.into());
        self
    }

    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = label.into();
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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
}

impl Styled for HeroSearchField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroSearchField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };

        // Guard `set_placeholder` behind keyed state because `InputState::set_placeholder`
        // calls `cx.notify()` unconditionally.
        if let Some(placeholder) = self.placeholder.clone() {
            let last_placeholder = window.use_keyed_state(
                (self.id.clone(), "hero-sf-placeholder"),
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
            window.use_keyed_state((self.id.clone(), "hero-sf-hover"), cx, |_, _| false);
        let is_hovered = !self.disabled && *hovered_state.read(cx);

        let (target_bg, target_border) = match self.variant {
            HeroSearchFieldVariant::Primary => {
                let bg = if is_focused {
                    tokens.field_focus
                } else if is_hovered {
                    tokens.field_hover
                } else {
                    tokens.field_background
                };
                let border = if is_focused {
                    tokens.focus
                } else if is_hovered {
                    tokens.field_border_hover
                } else {
                    tokens.border.opacity(0.65)
                };
                (bg, border)
            }
            HeroSearchFieldVariant::Secondary => {
                let bg = if is_focused {
                    tokens.field_focus
                } else if is_hovered {
                    tokens.fill_hover
                } else {
                    tokens.fill
                };
                let border = if is_focused {
                    tokens.focus.opacity(0.90)
                } else if is_hovered {
                    tokens.border.opacity(0.95)
                } else {
                    tokens.border.opacity(0.55)
                };
                (bg, border)
            }
        };

        let animated_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-sf-bg"),
            target_bg,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );
        let animated_border = HeroMotion::transition_color(
            (self.id.clone(), "hero-sf-border"),
            target_border,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );
        let icon_color = HeroMotion::transition_color(
            (self.id.clone(), "hero-sf-icon"),
            if is_focused {
                tokens.foreground.opacity(0.85)
            } else {
                tokens.field_placeholder
            },
            HeroMotion::color_smooth(150),
            window,
            cx,
        );

        let search_icon = self
            .icon
            .unwrap_or_else(|| crate::icons::solar_linear_icon("minimalistic-magnifier"));
        let state_for_clear = self.state.clone();
        let on_clear = self.on_clear.clone();
        let clear_id = (self.id.clone(), "clear");

        h_flex()
            .id(self.id)
            .flex_row_dir(cx)
            .w_full()
            .h(px(36.))
            .px(px(10.))
            .gap_2()
            .items_center()
            .rounded(tokens.radius.field) // rounded-field (12px)
            .bg(animated_bg)
            .border_1()
            .border_color(animated_border)
            .when(
                self.variant == HeroSearchFieldVariant::Primary && !is_focused,
                |this| this.shadow(tokens.field_shadow()),
            )
            .when(is_focused && focus_ring_enabled, |this| {
                // Use an opaque field_focus fill above so the outer focus ring never bleeds inside.
                this.shadow(vec![
                    gpui_kit::BoxShadow::new(px(0.), px(0.), tokens.focus.opacity(0.24))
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
            .child(
                search_icon
                    .size(px(15.))
                    .text_color(icon_color)
                    .flex_shrink_0(),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.state)
                        .with_size(Size::Small)
                        .disabled(self.disabled)
                        .cleanable(false)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .p_0()
                        .w_full()
                        .text_size(px(13.))
                        .text_color(tokens.field_foreground),
                ),
            )
            .when(!is_empty && !self.disabled, |this| {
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
            })
            .when(is_empty && !is_focused, |this| {
                this.when_some(self.shortcut_hint, |this, hint| {
                    this.child(
                        HeroKbd::label(hint)
                            .h(px(20.))
                            .min_w(px(20.))
                            .px_1p5()
                            .rounded(tokens.radius.md)
                            .bg(tokens.default.opacity(0.65))
                            .text_size(px(11.)),
                    )
                })
            })
            .refine_style(&self.style)
    }
}
