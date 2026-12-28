//! HeroUI v3 CheckboxGroup & card-style Checkbox (`checkbox-group.css`, `checkbox.css`)
//! built on `gpui_kit::base::Checkbox`.

use std::rc::Rc;

use gpui_kit::base::{
    Checkbox as BaseCheckbox, CheckboxIndicator, CheckboxState, LayoutDirection,
    LogicalStyledExt as _, StyledExt as _, motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, IconNamed as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, svg,
};

use super::radio_group::HeroRadioCard;
use super::tokens::{HeroMotion, HeroTokens};

/// Reusable HeroUI v3 `CheckboxGroup` (`checkbox-group.css`) arranging selectable
/// multi-choice [`HeroCheckboxCard`] items into a balanced column grid or stack.
#[derive(IntoElement)]
pub struct HeroCheckboxGroup {
    id: ElementId,
    style: StyleRefinement,
    axis: Axis,
    columns: Option<usize>,
    children: Vec<AnyElement>,
}

#[allow(dead_code)]
impl HeroCheckboxGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            axis: Axis::Vertical,
            columns: None,
            children: Vec::new(),
        }
    }

    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Arranges child cards into a balanced multi-column grid (e.g. `2` for a 2×2 grid).
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = Some(columns.max(1));
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = AnyElement>) -> Self {
        self.children.extend(children);
        self
    }
}

impl Styled for HeroCheckboxGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroCheckboxGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut group = div().id(self.id).w_full().flex();

        if let Some(cols) = self.columns {
            let mut rows = v_flex().w_full().gap_2p5();
            let mut iter = self.children.into_iter().peekable();
            while iter.peek().is_some() {
                let mut row = h_flex().flex_row_dir(cx).w_full().items_stretch().gap_2p5();
                let mut count = 0usize;
                for item in iter.by_ref().take(cols) {
                    row = row.child(div().flex_1().min_w_0().flex().child(item));
                    count += 1;
                }
                while count < cols {
                    row = row.child(div().flex_1().min_w_0());
                    count += 1;
                }
                rows = rows.child(row);
            }
            group = group.flex_col().child(rows);
        } else if self.axis == Axis::Vertical {
            group = group.flex_col().gap_2p5().children(self.children);
        } else {
            group = group
                .flex_row_dir(cx)
                .items_stretch()
                .gap_2p5()
                .children(self.children);
        }

        group.refine_style(&self.style)
    }
}

/// Selectable HeroUI v3 card-style `Checkbox` (`checkbox-group.mdx` Features & Add-ons pattern)
/// built on `gpui_kit::base::Checkbox`, featuring `rounded-xl` corners, OKLab soft-accent
/// selected surface, crisp accent border, and animated square `Checkbox.Control` indicator.
#[derive(IntoElement)]
pub struct HeroCheckboxCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    description: Option<SharedString>,
    leading_icon: Option<Icon>,
    checked: bool,
    disabled: bool,
    surface_opacity: Option<f32>,
    on_change: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroCheckboxCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            description: None,
            leading_icon: None,
            checked: false,
            disabled: false,
            surface_opacity: None,
            on_change: None,
        }
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn surface_opacity(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroCheckboxCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroCheckboxCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };

        let checked = self.checked;
        let disabled = self.disabled;
        let state = if checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let anim_ms = crate::ui_tweaks::RADIO_CARD_ANIM_MS;

        let focus_handle = window
            .use_keyed_state((self.id.clone(), "cb-card-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let hovered_state =
            window.use_keyed_state((self.id.clone(), "cb-card-hover"), cx, |_, _| false);

        let is_hovered = !disabled && *hovered_state.read(cx);
        let focus_visible = focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled
            && !disabled;

        let (target_bg, target_border) =
            HeroRadioCard::resolve_colors(&tokens, checked, is_hovered, self.surface_opacity);

        let bg = HeroMotion::transition_color(
            (self.id.clone(), "cb-card-bg"),
            target_bg,
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );
        let border = HeroMotion::transition_color(
            (self.id.clone(), "cb-card-border"),
            target_border,
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );

        let fill_progress = transition(
            (self.id.clone(), "cb-card-fill"),
            if checked { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::color_smooth(180),
            window,
            cx,
        );
        let mark_opacity = transition(
            (self.id.clone(), "cb-card-mark"),
            if checked { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::color_smooth(200),
            window,
            cx,
        );
        let box_border = HeroMotion::transition_color(
            (self.id.clone(), "cb-card-box-border"),
            if checked {
                tokens.accent
            } else if is_hovered {
                tokens.field_border_focus
            } else {
                tokens.border_secondary
            },
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );
        let fill_scale = 0.70 + 0.30 * fill_progress;

        let has_desc = self.description.as_ref().is_some_and(|d| !d.is_empty());
        let rtl = LayoutDirection::global(cx).is_rtl();
        let raw_title = self.title.clone();
        let raw_desc = self
            .description
            .as_ref()
            .filter(|d| !d.is_empty())
            .cloned();
        let a11y_label = match &self.description {
            Some(desc) if !desc.is_empty() => {
                SharedString::from(format!("{}, {}", self.title, desc))
            }
            _ => self.title.clone(),
        };

        let on_change = self.on_change;
        let mut checkbox = BaseCheckbox::new(self.id.clone())
            .state(state)
            .disabled(disabled)
            .track_focus(&focus_handle)
            .accessibility_label(a11y_label)
            .w_full()
            .flex()
            .flex_row_dir(cx)
            .when(has_desc, |r| r.items_start().gap_3())
            .when(!has_desc, |r| r.items_center().gap_2p5())
            .justify_between()
            .px_3p5()
            .py_3()
            .rounded(tokens.radius.xl)
            .bg(bg)
            .border_1()
            .border_color(border)
            .when(!disabled, |this| this.cursor_pointer())
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when(!focus_visible && !tokens.is_dark && !checked, |this| {
                this.shadow(tokens.surface_shadow())
            })
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when(!disabled, |this| {
                let hs = hovered_state.clone();
                this.on_hover(move |hovered, _, cx| {
                    hs.update(cx, |h, cx| {
                        if *h != *hovered {
                            *h = *hovered;
                            cx.notify();
                        }
                    });
                })
            });

        if !disabled {
            if let Some(handler) = on_change {
                checkbox = checkbox.on_change(move |next, _, window, cx| {
                    window.prevent_default();
                    handler(&(next == CheckboxState::Checked), window, cx);
                });
            }
        }

        let indicator = CheckboxIndicator::new()
            .state(state)
            .disabled(disabled)
            .relative()
            .size(px(16.))
            .when(has_desc, |this| this.mt(px(2.)))
            .flex_shrink_0()
            .rounded(tokens.radius.md)
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .rounded(tokens.radius.md)
                    .bg(tokens.default)
                    .border_1()
                    .border_color(box_border)
                    .when(fill_progress > 0.01, |this| {
                        this.child(
                            div()
                                .absolute()
                                .size(px(16. * fill_scale))
                                .rounded(px(6. * fill_scale))
                                .bg(tokens.accent.opacity(fill_progress)),
                        )
                    })
                    .child(
                        svg()
                            .relative()
                            .size(px(11.))
                            .text_color(tokens.accent_foreground)
                            .when(mark_opacity > 0.01, |this| {
                                this.path(IconName::Check.path()).opacity(mark_opacity)
                            }),
                    ),
            );

        let label_block = h_flex()
            .flex_row_dir(cx)
            .flex_1()
            .min_w_0()
            .when(has_desc, |this| this.items_start())
            .when(!has_desc, |this| this.items_center())
            .gap_2p5()
            .when_some(self.leading_icon, |this, icon| {
                this.child(
                    icon.size(px(16.))
                        .when(has_desc, |i| i.mt(px(2.)))
                        .flex_shrink_0()
                        .text_color(if checked { tokens.accent } else { tokens.muted }),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .w_full()
                            .text_sm()
                            .font_medium()
                            .text_color(tokens.foreground)
                            .text_start(cx)
                            .child(crate::i18n::rtl_paragraph(raw_title, rtl)),
                    )
                    .when_some(raw_desc, |this, desc| {
                        this.child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(tokens.muted)
                                .text_start(cx)
                                .child(crate::i18n::rtl_paragraph(desc, rtl)),
                        )
                    }),
            );

        checkbox
            .child(label_block)
            .child(indicator)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_card_reuses_accent_surface_tokens_when_checked() {
        for tokens in [HeroTokens::dark(), HeroTokens::light()] {
            let (checked_bg, checked_border) =
                HeroRadioCard::resolve_colors(&tokens, true, false, Some(0.8));
            let (rest_bg, rest_border) =
                HeroRadioCard::resolve_colors(&tokens, false, false, Some(0.8));
            assert_ne!(checked_bg, rest_bg);
            assert_ne!(checked_border, rest_border);
            assert!((checked_border.h - tokens.accent.h).abs() < 0.02);
        }
    }
}
