use std::rc::Rc;

use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, Radio as BaseRadio, RadioGroup as BaseRadioGroup,
    StyledExt as _, motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Axis, ClickEvent, ElementId, Hsla, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::tokens::{HeroMotion, HeroTokens, mix_weighted};

/// Reusable HeroUI v3 `RadioGroup` (`radio-group.css`) built on `gpui_kit::base::RadioGroup`.
///
/// Preserves full WAI-ARIA radio-group semantics: single tab stop landing on the selected
/// option and RTL-aware Arrow-key navigation that moves focus and selection together.
#[derive(IntoElement)]
pub struct HeroRadioGroup {
    id: ElementId,
    style: StyleRefinement,
    axis: Axis,
    columns: Option<usize>,
    children: Vec<AnyElement>,
}

#[allow(dead_code)]
impl HeroRadioGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            axis: Axis::Horizontal,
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

impl Styled for HeroRadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroRadioGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut group = BaseRadioGroup::new(self.id)
            .axis(self.axis)
            .w_full()
            .flex();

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

/// Selectable HeroUI v3 card-style `Radio` (`radio-group.css` card pattern) built on
/// `gpui_kit::base::Radio`, featuring `rounded-xl` corners, OKLab soft-accent selection
/// fill, crisp accent border, and animated circular `Radio.Control` indicator.
#[derive(IntoElement)]
pub struct HeroRadioCard {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    description: Option<SharedString>,
    leading_icon: Option<Icon>,
    leading: Option<AnyElement>,
    preview: Option<AnyElement>,
    selected: bool,
    disabled: bool,
    surface_opacity: Option<f32>,
    on_select: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroRadioCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            description: None,
            leading_icon: None,
            leading: None,
            preview: None,
            selected: false,
            disabled: false,
            surface_opacity: None,
            on_select: None,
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

    /// Custom leading visual element rendered before the title (e.g. a mini theme thumbnail).
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    /// Optional top preview block rendered above the title/radio indicator row (e.g. a visual
    /// menu theme or icon pack preview).
    pub fn preview(mut self, preview: impl IntoElement) -> Self {
        self.preview = Some(preview.into_any_element());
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

    pub fn surface_opacity(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub(crate) fn resolve_colors(
        tokens: &HeroTokens,
        selected: bool,
        hovered: bool,
        surface_opacity: Option<f32>,
    ) -> (Hsla, Hsla) {
        let alpha = surface_opacity.unwrap_or(1.0);
        let bg = if selected {
            let tinted = if tokens.is_dark {
                mix_weighted(tokens.surface, 88.0, tokens.accent, 12.0)
            } else {
                mix_weighted(tokens.surface, 93.0, tokens.accent, 7.0)
            };
            tinted.opacity(alpha.max(if tokens.is_dark { 0.80 } else { 0.92 }))
        } else if hovered {
            tokens.surface_hover.opacity(alpha)
        } else {
            tokens.surface.opacity(alpha)
        };

        let border = if selected {
            tokens.accent.opacity(if tokens.is_dark { 0.82 } else { 0.88 })
        } else if hovered {
            tokens.border_secondary.opacity(0.90)
        } else {
            tokens.border.opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY)
        };

        (bg, border)
    }
}

impl Styled for HeroRadioCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroRadioCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };

        let selected = self.selected;
        let disabled = self.disabled;
        let anim_ms = crate::ui_tweaks::RADIO_CARD_ANIM_MS;

        let focus_handle = window
            .use_keyed_state((self.id.clone(), "radio-card-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let hovered_state =
            window.use_keyed_state((self.id.clone(), "radio-card-hover"), cx, |_, _| false);

        let is_hovered = !disabled && *hovered_state.read(cx);
        let focus_visible = focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled
            && !disabled;

        let (target_bg, target_border) =
            Self::resolve_colors(&tokens, selected, is_hovered, self.surface_opacity);

        let bg = HeroMotion::transition_color(
            (self.id.clone(), "radio-card-bg"),
            target_bg,
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );
        let border = HeroMotion::transition_color(
            (self.id.clone(), "radio-card-border"),
            target_border,
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );
        let dot_t = transition(
            (self.id.clone(), "radio-card-dot"),
            if selected { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::fluid(160),
            window,
            cx,
        );
        let ring_bg = HeroMotion::transition_color(
            (self.id.clone(), "radio-ring-bg"),
            if selected {
                tokens.accent
            } else {
                tokens.accent.opacity(0.0)
            },
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );
        let ring_border = HeroMotion::transition_color(
            (self.id.clone(), "radio-ring-border"),
            if selected {
                tokens.accent
            } else if is_hovered {
                tokens.muted
            } else {
                tokens.border_secondary
            },
            HeroMotion::color_smooth(anim_ms),
            window,
            cx,
        );

        let a11y_label = match &self.description {
            Some(desc) if !desc.is_empty() => {
                SharedString::from(format!("{}, {}", self.title, desc))
            }
            _ => self.title.clone(),
        };

        let has_preview = self.preview.is_some();
        let has_desc = self
            .description
            .as_ref()
            .is_some_and(|d| !d.is_empty());

        let on_select = self.on_select;
        let mut radio = BaseRadio::new(self.id.clone())
            .checked(selected)
            .disabled(disabled)
            .track_focus(&focus_handle)
            .accessibility_label(a11y_label)
            .w_full()
            .flex()
            .when(has_preview, |this| this.flex_col().gap_2p5())
            .when(!has_preview, |this| {
                this.flex_row_dir(cx)
                    .when(has_desc, |r| r.items_start().gap_3())
                    .when(!has_desc, |r| r.items_center().gap_2())
                    .justify_between()
            })
            .px_3p5()
            .py_3()
            .rounded(tokens.radius.xl)
            .bg(bg)
            .border_1()
            .border_color(border)
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when(!focus_visible && !tokens.is_dark && !selected, |this| {
                this.shadow(tokens.surface_shadow())
            })
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when(!disabled, |this| {
                let hs = hovered_state.clone();
                this.cursor_pointer().on_hover(move |hovered, _, cx| {
                    hs.update(cx, |h, cx| {
                        if *h != *hovered {
                            *h = *hovered;
                            cx.notify();
                        }
                    });
                })
            });

        if !disabled {
            if let Some(cb) = on_select {
                radio = radio.on_change(move |checked, ev, window, cx| {
                    if checked {
                        cb(ev, window, cx);
                    }
                });
            }
        }

        let dot_size = px(7.0 * dot_t);
        let indicator = div()
            .size(px(18.))
            .when(has_desc, |this| this.mt(px(1.)))
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .border_color(ring_border)
            .bg(ring_bg)
            .flex()
            .items_center()
            .justify_center()
            .when(dot_t > 0.02, |this| {
                this.child(
                    div()
                        .size(dot_size)
                        .rounded_full()
                        .bg(tokens.accent_foreground),
                )
            });

        let rtl = LayoutDirection::global(cx).is_rtl();
        let raw_title = self.title.clone();
        let raw_desc = self
            .description
            .as_ref()
            .filter(|d| !d.is_empty())
            .cloned();

        let label_block = h_flex()
            .flex_row_dir(cx)
            .flex_1()
            .min_w_0()
            .when(has_desc, |this| this.items_start())
            .when(!has_desc, |this| this.items_center())
            .gap_2p5()
            .when_some(self.leading, |this, leading| this.child(leading))
            .when_some(self.leading_icon, |this, icon| {
                this.child(
                    icon.size(px(16.))
                        .when(has_desc, |i| i.mt(px(2.)))
                        .flex_shrink_0()
                        .text_color(if selected {
                            tokens.accent
                        } else {
                            tokens.muted
                        }),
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

        if let Some(preview) = self.preview {
            radio
                .child(preview)
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .when(has_desc, |this| this.items_start())
                        .when(!has_desc, |this| this.items_center())
                        .justify_between()
                        .gap_3()
                        .child(label_block)
                        .child(indicator),
                )
                .refine_style(&self.style)
        } else {
            radio
                .child(label_block)
                .child(indicator)
                .refine_style(&self.style)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_card_selected_uses_accent_border_and_tinted_surface() {
        for tokens in [HeroTokens::dark(), HeroTokens::light()] {
            let (sel_bg, sel_border) = HeroRadioCard::resolve_colors(&tokens, true, false, Some(0.8));
            let (rest_bg, rest_border) =
                HeroRadioCard::resolve_colors(&tokens, false, false, Some(0.8));
            assert_ne!(sel_bg, rest_bg);
            assert_ne!(sel_border, rest_border);
            assert!((sel_border.h - tokens.accent.h).abs() < 0.02);
        }
    }
}
