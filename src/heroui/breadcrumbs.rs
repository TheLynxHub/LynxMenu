//! HeroUI v3 Breadcrumbs (`breadcrumbs.css`) built on `gpui_kit::base::Button`.

use std::rc::Rc;

use gpui_kit::base::{
    Button as BaseButton, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{
    App, ClickEvent, ElementId, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::tokens::{HeroMotion, HeroTokens};

/// Individual breadcrumb item inside [`HeroBreadcrumbs`].
pub struct HeroBreadcrumbItem {
    id: ElementId,
    label: SharedString,
    current: bool,
    disabled: bool,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroBreadcrumbItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            current: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// Reusable HeroUI v3 Breadcrumbs (`breadcrumbs.css`) showing a page's position inside a
/// hierarchy with keyboard-focusable ancestor buttons, RTL-mirrored chevron separators, and
/// automatic `i18n::rtl_text` BiDi shaping.
#[derive(IntoElement)]
pub struct HeroBreadcrumbs {
    style: StyleRefinement,
    items: Vec<HeroBreadcrumbItem>,
    disabled: bool,
}

#[allow(dead_code)]
impl HeroBreadcrumbs {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            items: Vec::new(),
            disabled: false,
        }
    }

    pub fn item(mut self, item: HeroBreadcrumbItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub(crate) fn item_color(
        tokens: &HeroTokens,
        current: bool,
        hovered: bool,
    ) -> gpui_kit::Hsla {
        if current || hovered {
            tokens.foreground
        } else {
            tokens.muted
        }
    }
}

impl Default for HeroBreadcrumbs {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for HeroBreadcrumbs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroBreadcrumbs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let chevron_slug = if rtl {
            "alt-arrow-left"
        } else {
            "alt-arrow-right"
        };
        let total = self.items.len();
        let group_disabled = self.disabled;

        let mut row = h_flex()
            .flex_row_dir(cx)
            .items_center()
            .gap_1p5()
            .min_w_0();

        for (ix, item) in self.items.into_iter().enumerate() {
            let is_last = ix + 1 == total;
            let is_current = item.current || is_last || item.on_click.is_none();
            let is_disabled = group_disabled || item.disabled;
            let display_label = crate::i18n::rtl_text(item.label, rtl);

            if ix > 0 {
                row = row.child(
                    crate::icons::solar_linear_icon(chevron_slug)
                        .size(px(13.))
                        .flex_shrink_0()
                        .text_color(tokens.muted.opacity(0.8)),
                );
            }

            if is_current {
                row = row.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xl()
                        .font_semibold()
                        .text_color(Self::item_color(&tokens, true, false))
                        .child(display_label),
                );
            } else {
                let id = item.id;
                let hover_state =
                    window.use_keyed_state((id.clone(), "crumb-hover"), cx, |_, _| false);
                let focus_handle =
                    window.use_keyed_state((id.clone(), "crumb-focus"), cx, |_, cx| {
                        cx.focus_handle()
                    });
                let focus_handle = focus_handle.read(cx).clone();
                let is_hovered = *hover_state.read(cx) && !is_disabled;
                let focus_visible = focus_ring_enabled
                    && focus_handle.is_focused(window)
                    && window.last_input_was_keyboard()
                    && !is_disabled;

                let fg = HeroMotion::transition_color(
                    (id.clone(), "crumb-fg"),
                    Self::item_color(&tokens, false, is_hovered),
                    HeroMotion::color_smooth(120),
                    window,
                    cx,
                );
                let hover_t = transition(
                    (id.clone(), "crumb-bg"),
                    if is_hovered { 1.0_f32 } else { 0.0_f32 },
                    HeroMotion::color_smooth(120),
                    window,
                    cx,
                );
                let hover_bg = if tokens.is_dark {
                    tokens.surface_secondary.opacity(0.55 * hover_t)
                } else {
                    tokens.default.opacity(0.55 * hover_t)
                };

                let on_click = item.on_click;
                let mut btn = BaseButton::new(id)
                    .disabled(is_disabled)
                    .track_focus(&focus_handle)
                    .accessibility_label(display_label.clone())
                    .flex_shrink_0()
                    .px_1p5()
                    .py_0p5()
                    .mx(px(-6.))
                    .rounded(tokens.radius.lg)
                    .bg(hover_bg)
                    .text_xl()
                    .font_semibold()
                    .text_color(fg)
                    .when(focus_visible, |this| {
                        this.shadow(tokens.focus_ring_shadows())
                    })
                    .when(is_disabled, |this| {
                        this.cursor_not_allowed().opacity(tokens.disabled_opacity)
                    })
                    .when(!is_disabled, |this| {
                        let hover_state = hover_state.clone();
                        this.cursor_pointer().on_hover(move |hovered, _, cx| {
                            hover_state.update(cx, |s, cx| {
                                if *s != *hovered {
                                    *s = *hovered;
                                    cx.notify();
                                }
                            });
                        })
                    })
                    .child(display_label);

                if let Some(handler) = on_click {
                    btn = btn.on_click(move |event, window, cx| handler(event, window, cx));
                }

                row = row.child(btn);
            }
        }

        row.refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumbs_distinguish_muted_ancestors_from_current_item() {
        for tokens in [HeroTokens::dark(), HeroTokens::light()] {
            let ancestor = HeroBreadcrumbs::item_color(&tokens, false, false);
            let hovered = HeroBreadcrumbs::item_color(&tokens, false, true);
            let current = HeroBreadcrumbs::item_color(&tokens, true, false);
            assert_eq!(ancestor, tokens.muted);
            assert_eq!(hovered, tokens.foreground);
            assert_eq!(current, tokens.foreground);
            assert_ne!(ancestor, current);
        }
    }
}
