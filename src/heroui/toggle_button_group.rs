//! HeroUI v3 ToggleButtonGroup & ToggleButton (`toggle-button.css`, `toggle-button-group.css`)
//! built on `gpui_kit::base::{ToggleGroup, Toggle}`.

use std::rc::Rc;

use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, StyledExt as _, Toggle as BaseToggle,
    ToggleGroup as BaseToggleGroup,
};
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex};
use gpui_kit::{
    App, Axis, ClickEvent, ElementId, Hsla, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::button::HeroSize;
use super::tokens::{HeroMotion, HeroTokens};

/// Individual toggle option inside [`HeroToggleButtonGroup`].
pub struct HeroToggleButton {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    selected: bool,
    disabled: bool,
    on_select: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroToggleButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            selected: false,
            disabled: false,
            on_select: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

/// Reusable HeroUI v3 `ToggleButtonGroup` (`toggle-button-group.css`) for mutually exclusive or
/// independent toggle options.
///
/// Renders a unified attached silhouette (`rounded-xl` outer caps, square inner joints, subtle
/// vertical separators that hide next to selected items) with smooth `bg-accent-soft` selected
/// state, RTL mirroring, keyboard focus-visible rings, and disabled states.
#[derive(IntoElement)]
pub struct HeroToggleButtonGroup {
    id: ElementId,
    style: StyleRefinement,
    size: HeroSize,
    full_width: bool,
    detached: bool,
    disabled: bool,
    items: Vec<HeroToggleButton>,
}

#[allow(dead_code)]
impl HeroToggleButtonGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            size: HeroSize::Sm,
            full_width: false,
            detached: false,
            disabled: false,
            items: Vec::new(),
        }
    }

    pub fn sm(mut self) -> Self {
        self.size = HeroSize::Sm;
        self
    }

    pub fn md(mut self) -> Self {
        self.size = HeroSize::Md;
        self
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    pub fn detached(mut self, detached: bool) -> Self {
        self.detached = detached;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn item(mut self, item: HeroToggleButton) -> Self {
        self.items.push(item);
        self
    }

    pub(crate) fn resolve_colors(
        tokens: &HeroTokens,
        selected: bool,
        hovered: bool,
    ) -> (Hsla, Hsla) {
        if selected {
            let bg = if hovered {
                tokens.accent_soft_hover
            } else {
                tokens.accent_soft
            };
            (bg, tokens.accent_soft_foreground)
        } else {
            let bg = if hovered {
                tokens.default_hover
            } else {
                tokens.default
            };
            let fg = if hovered {
                tokens.foreground
            } else {
                tokens.default_foreground
            };
            (bg, fg)
        }
    }

    pub(crate) fn show_separator(prev_selected: bool, curr_selected: bool, detached: bool) -> bool {
        !detached && !prev_selected && !curr_selected
    }
}

impl Styled for HeroToggleButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroToggleButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let total = self.items.len();
        let group_disabled = self.disabled;
        let full_width = self.full_width;
        let detached = self.detached;
        let radius = tokens.radius.xl;
        let anim_ms = crate::ui_tweaks::TOGGLE_GROUP_ANIM_MS;

        let (height, pad_x, icon_px) = match self.size {
            HeroSize::Sm => (px(30.), px(11.), px(14.)),
            HeroSize::Md => (px(34.), px(14.), px(15.)),
            HeroSize::Lg => (px(38.), px(16.), px(16.)),
        };

        let selected_flags: Vec<bool> = self.items.iter().map(|it| it.selected).collect();

        let mut group = BaseToggleGroup::new(self.id)
            .axis(Axis::Horizontal)
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .when(full_width, |this| this.w_full())
            .when(detached, |this| this.gap_1p5())
            .when(!detached, |this| {
                this.rounded(radius)
                    .border_1()
                    .border_color(tokens.border.opacity(if tokens.is_dark { 0.55 } else { 0.70 }))
            });

        for (ix, item) in self.items.into_iter().enumerate() {
            let id = item.id;
            let selected = item.selected;
            let disabled = group_disabled || item.disabled;
            let is_first = ix == 0;
            let is_last = ix + 1 == total;
            let show_sep = ix > 0
                && Self::show_separator(
                    selected_flags.get(ix - 1).copied().unwrap_or(false),
                    selected,
                    detached,
                );

            let hover_state =
                window.use_keyed_state((id.clone(), "tbg-hover"), cx, |_, _| false);
            let focus_handle =
                window.use_keyed_state((id.clone(), "tbg-focus"), cx, |_, cx| cx.focus_handle());
            let focus_handle = focus_handle.read(cx).clone();
            let is_hovered = *hover_state.read(cx) && !disabled;
            let focus_visible = focus_ring_enabled
                && focus_handle.is_focused(window)
                && window.last_input_was_keyboard()
                && !disabled;

            let (target_bg, target_fg) = Self::resolve_colors(&tokens, selected, is_hovered);
            let bg = HeroMotion::transition_color(
                (id.clone(), "tbg-bg"),
                target_bg,
                HeroMotion::color_smooth(anim_ms),
                window,
                cx,
            );
            let fg = HeroMotion::transition_color(
                (id.clone(), "tbg-fg"),
                target_fg,
                HeroMotion::color_smooth(anim_ms),
                window,
                cx,
            );

            // Physical corners must mirror in RTL because flex_row_dir puts index 0 on the right.
            let round_left = detached || (!rtl && is_first) || (rtl && is_last);
            let round_right = detached || (!rtl && is_last) || (rtl && is_first);
            let inner_radius = if detached {
                radius
            } else {
                px((f32::from(radius) - 1.0).max(0.0))
            };

            let display_label = crate::i18n::rtl_text(item.label, rtl);
            let on_select = item.on_select;

            let mut toggle = BaseToggle::new(id)
                .pressed(selected)
                .disabled(disabled)
                .track_focus(&focus_handle)
                .accessibility_label(display_label.clone())
                .relative()
                .h(height)
                .px(pad_x)
                .when(full_width, |this| this.flex_1().min_w_0())
                .when(round_left, |this| {
                    this.rounded_tl(inner_radius).rounded_bl(inner_radius)
                })
                .when(round_right, |this| {
                    this.rounded_tr(inner_radius).rounded_br(inner_radius)
                })
                .bg(bg)
                .text_xs()
                .font_medium()
                .text_color(fg)
                .when(focus_visible, |this| {
                    this.shadow(tokens.focus_ring_shadows())
                })
                .when(disabled, |this| {
                    this.cursor_not_allowed().opacity(tokens.disabled_opacity)
                })
                .when(!disabled, |this| {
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
                .when(show_sep, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_s(px(0.), cx)
                            .top(px(7.))
                            .bottom(px(7.))
                            .w(px(1.))
                            .rounded_full()
                            .bg(tokens.foreground.opacity(0.14)),
                    )
                })
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .min_w_0()
                        .when_some(item.icon, |this, icon| {
                            this.child(icon.size(icon_px).flex_shrink_0().text_color(fg))
                        })
                        .child(
                            div()
                                .truncate()
                                .line_height(relative(1.35))
                                .child(display_label),
                        ),
                );

            if let Some(handler) = on_select {
                toggle = toggle.on_change(move |_, event, window, cx| handler(event, window, cx));
            }

            group = group.child(toggle);
        }

        group.refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_group_selected_uses_accent_soft_and_hides_adjacent_separators() {
        for tokens in [HeroTokens::dark(), HeroTokens::light()] {
            let (sel_bg, sel_fg) = HeroToggleButtonGroup::resolve_colors(&tokens, true, false);
            let (rest_bg, rest_fg) = HeroToggleButtonGroup::resolve_colors(&tokens, false, false);
            assert_eq!(sel_bg, tokens.accent_soft);
            assert_eq!(sel_fg, tokens.accent_soft_foreground);
            assert_eq!(rest_bg, tokens.default);
            assert_eq!(rest_fg, tokens.default_foreground);
            assert_ne!(sel_bg, rest_bg);
        }

        assert!(HeroToggleButtonGroup::show_separator(false, false, false));
        assert!(!HeroToggleButtonGroup::show_separator(true, false, false));
        assert!(!HeroToggleButtonGroup::show_separator(false, true, false));
        assert!(!HeroToggleButtonGroup::show_separator(false, false, true));
    }
}
