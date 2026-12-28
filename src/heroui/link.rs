//! Reusable HeroUI v3 `Link` matching `@heroui/styles` `link.css`.

use std::rc::Rc;

use gpui_kit::base::{
    Button as BaseButton, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex};
use gpui_kit::{
    App, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::tokens::{HeroMotion, HeroTokens};
use super::tooltip::HeroTooltip;

/// Semantic foreground tone for [`HeroLink`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroLinkColor {
    /// Default HeroUI `--link` foreground (`tokens.link`).
    #[default]
    Default,
    /// Quiet muted link that brightens to `foreground` on hover (ideal for header/footer links).
    Muted,
    /// Emphasized accent link (`tokens.accent_soft_foreground`).
    Accent,
}

/// Reusable HeroUI v3 external/navigation link (`link.css`) with smooth hover underline,
/// animated external icon (`opacity 0.6 -> 1.0`), keyboard focus ring, and RTL support.
#[derive(IntoElement)]
pub struct HeroLink {
    id: ElementId,
    style: StyleRefinement,
    label: SharedString,
    color: HeroLinkColor,
    underline_always: bool,
    show_icon: bool,
    icon_start: bool,
    icon: Option<Icon>,
    disabled: bool,
    tooltip: Option<SharedString>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroLink {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            label: label.into(),
            color: HeroLinkColor::Default,
            underline_always: false,
            show_icon: true,
            icon_start: false,
            icon: None,
            disabled: false,
            tooltip: None,
            on_click: None,
        }
    }

    pub fn color(mut self, color: HeroLinkColor) -> Self {
        self.color = color;
        self
    }

    pub fn muted(self) -> Self {
        self.color(HeroLinkColor::Muted)
    }

    pub fn accent(self) -> Self {
        self.color(HeroLinkColor::Accent)
    }

    pub fn underline(mut self, always: bool) -> Self {
        self.underline_always = always;
        self
    }

    pub fn show_icon(mut self, show: bool) -> Self {
        self.show_icon = show;
        self
    }

    pub fn icon_start(mut self, start: bool) -> Self {
        self.icon_start = start;
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self.show_icon = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub(crate) fn resolve_colors(
        color: HeroLinkColor,
        tokens: &HeroTokens,
        hovered: bool,
        pressed: bool,
    ) -> (Hsla, Hsla) {
        let fg = match color {
            HeroLinkColor::Default => tokens.link,
            HeroLinkColor::Muted => {
                if hovered || pressed {
                    tokens.foreground
                } else {
                    tokens.muted
                }
            }
            HeroLinkColor::Accent => tokens.accent_soft_foreground,
        };
        let base_underline = match color {
            HeroLinkColor::Accent => tokens.accent_soft_foreground,
            HeroLinkColor::Default | HeroLinkColor::Muted => tokens.muted,
        };
        let underline = if pressed {
            base_underline
        } else if hovered {
            base_underline.opacity(0.55)
        } else {
            base_underline.opacity(0.0)
        };
        (fg, underline)
    }
}

impl Styled for HeroLink {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroLink {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let disabled = self.disabled;
        let id = self.id;

        let hover_state = window.use_keyed_state((id.clone(), "link-hover"), cx, |_, _| false);
        let press_state = window.use_keyed_state((id.clone(), "link-press"), cx, |_, _| false);
        let focus_handle = window
            .use_keyed_state((id.clone(), "link-focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();

        let is_hovered = *hover_state.read(cx) && !disabled;
        let is_pressed = *press_state.read(cx) && !disabled;
        let focus_visible = focus_ring_enabled
            && focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && !disabled;

        let (target_fg, mut target_underline) =
            Self::resolve_colors(self.color, &tokens, is_hovered, is_pressed);
        if self.underline_always && !is_hovered && !is_pressed {
            target_underline = tokens.separator_tertiary;
        }

        let fg = HeroMotion::transition_color(
            (id.clone(), "link-fg"),
            target_fg,
            HeroMotion::color_smooth(100),
            window,
            cx,
        );
        let underline = HeroMotion::transition_color(
            (id.clone(), "link-ul"),
            target_underline,
            HeroMotion::color_smooth(120),
            window,
            cx,
        );
        let icon_opacity = transition(
            (id.clone(), "link-icon-op"),
            if is_hovered || is_pressed || focus_visible {
                1.0_f32
            } else {
                0.62_f32
            },
            HeroMotion::out(150),
            window,
            cx,
        );

        let display_label = crate::i18n::rtl_text(self.label, rtl);
        let icon_el = self.show_icon.then(|| {
            let icon = self
                .icon
                .unwrap_or_else(|| crate::icons::solar_linear_icon("square-top-down"));
            icon.size(px(13.))
                .flex_shrink_0()
                .text_color(fg.opacity(icon_opacity))
                .into_any_element()
        });

        let label_el = div()
            .text_sm()
            .font_medium()
            .line_height(relative(1.35))
            .text_color(fg)
            .border_b_1()
            .border_color(underline)
            .pb(px(1.))
            .whitespace_nowrap()
            .child(display_label.clone())
            .into_any_element();

        let mut content = h_flex().flex_row_dir(cx).items_center().gap_1p5();
        if self.icon_start {
            if let Some(ic) = icon_el {
                content = content.child(ic);
            }
            content = content.child(label_el);
        } else {
            content = content.child(label_el);
            if let Some(ic) = icon_el {
                content = content.child(ic);
            }
        }

        let mut btn = BaseButton::new(id)
            .disabled(disabled)
            .track_focus(&focus_handle)
            .accessibility_label(display_label)
            .flex_shrink_0()
            .px_1p5()
            .py_0p5()
            .rounded(tokens.radius.lg)
            .when(!disabled, |this| this.cursor_pointer())
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when(!disabled, |this| {
                let hs = hover_state.clone();
                let ps1 = press_state.clone();
                let ps2 = press_state.clone();
                let ps3 = press_state.clone();
                this.on_hover(move |hovered, _, cx| {
                    hs.update(cx, |s, cx| {
                        if *s != *hovered {
                            *s = *hovered;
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
            .when_some(self.tooltip, |this, tip| {
                this.tooltip(move |window, cx| HeroTooltip::new(tip.clone()).build(window, cx))
            })
            .child(content)
            .refine_style(&self.style);

        if let Some(handler) = self.on_click {
            btn = btn.on_click(move |event, window, cx| handler(event, window, cx));
        }

        btn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_colors_resolve_distinct_rest_and_hover_tokens() {
        for tokens in [HeroTokens::light(), HeroTokens::dark()] {
            let (rest_fg, rest_ul) =
                HeroLink::resolve_colors(HeroLinkColor::Muted, &tokens, false, false);
            let (hover_fg, hover_ul) =
                HeroLink::resolve_colors(HeroLinkColor::Muted, &tokens, true, false);
            let (accent_fg, _) =
                HeroLink::resolve_colors(HeroLinkColor::Accent, &tokens, false, false);

            assert_eq!(rest_fg, tokens.muted);
            assert_eq!(rest_ul.a, 0.0);
            assert_eq!(hover_fg, tokens.foreground);
            assert!(hover_ul.a > 0.4);
            assert_eq!(accent_fg, tokens.accent_soft_foreground);
        }
    }
}
