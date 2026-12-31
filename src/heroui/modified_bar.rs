use std::rc::Rc;

use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, motion::transition};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::tokens::{HeroMotion, HeroTokens};
use super::tooltip::HeroTooltip;
use crate::{icons, ui_tweaks};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModifiedBarMode {
    /// Positioned vertically centered along the logical start edge of a row.
    RowEdge,
    /// Compact inline bar placed directly before a section header or multi-line title.
    Inline,
}

/// Calm, non-distracting vertical accent bar marking a setting changed from its default value.
///
/// Mirrors automatically to the right edge in RTL layouts, animates height and opacity smoothly
/// on change (`190ms` in / `140ms` out `--ease-out`), and when `.on_reset(...)` is supplied,
/// morphs into a compact floating circular reset button on hover.
#[derive(IntoElement)]
pub struct HeroModifiedBar {
    id: ElementId,
    style: StyleRefinement,
    mode: ModifiedBarMode,
    active: bool,
    tooltip: SharedString,
    edge_offset: Pixels,
    height_px: f32,
    on_reset: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl HeroModifiedBar {
    /// Vertical bar centered along the logical start edge of a settings row.
    pub fn row(
        id: impl Into<ElementId>,
        active: bool,
        tooltip: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            mode: ModifiedBarMode::RowEdge,
            active,
            tooltip: tooltip.into(),
            edge_offset: px(0.),
            height_px: ui_tweaks::MODIFIED_BAR_ROW_HEIGHT_PX,
            on_reset: None,
        }
    }

    /// Compact inline vertical bar placed before a section header or block title.
    pub fn inline(
        id: impl Into<ElementId>,
        active: bool,
        tooltip: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            mode: ModifiedBarMode::Inline,
            active,
            tooltip: tooltip.into(),
            edge_offset: px(0.),
            height_px: ui_tweaks::MODIFIED_BAR_HEADER_HEIGHT_PX,
            on_reset: None,
        }
    }

    /// Offsets a `row()` bar outward/inward from the row's logical start edge (e.g. `-16px`
    /// inside a `HeroCard::row` padded with `px_4` so it aligns with the outer card edge).
    pub fn edge_offset(mut self, offset: Pixels) -> Self {
        self.edge_offset = offset;
        self
    }

    /// Enables one-click reset to default by morphing the bar into a compact reset chip on hover.
    pub fn on_reset(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }

    pub(crate) fn geometry(t: f32, target_height: f32, inline: bool) -> (f32, f32, f32) {
        let t = t.clamp(0.0, 1.0);
        let min_h = (target_height * 0.25).max(3.0);
        let height = min_h + (target_height - min_h) * t;
        let width = ui_tweaks::MODIFIED_BAR_WIDTH_PX * if inline { t } else { 1.0 };
        let gap = if inline { 9.0 * t } else { 0.0 };
        (width, height, gap)
    }

    /// Computes the `(bar_alpha, btn_alpha, btn_size)` morph frame for hover transition `hover_t`.
    pub(crate) fn hover_morph(
        is_dark: bool,
        t: f32,
        hover_t: f32,
        resettable: bool,
    ) -> (f32, f32, f32) {
        let rest = if is_dark {
            ui_tweaks::MODIFIED_BAR_REST_OPACITY_DARK
        } else {
            ui_tweaks::MODIFIED_BAR_REST_OPACITY_LIGHT
        };
        let t = t.clamp(0.0, 1.0);
        let h = hover_t.clamp(0.0, 1.0);
        if !resettable {
            let alpha = (rest + (ui_tweaks::MODIFIED_BAR_HOVER_OPACITY - rest) * h) * t;
            return (alpha, 0.0, 0.0);
        }
        let bar_alpha = rest * (1.0 - h) * t;
        let btn_alpha = h * t;
        let target_sz = ui_tweaks::MODIFIED_BAR_RESET_SIZE_PX;
        let min_sz = target_sz * 0.72;
        let btn_sz = min_sz + (target_sz - min_sz) * h;
        (bar_alpha, btn_alpha, btn_sz)
    }

    /// Horizontal offset aligning the `reset_size` container centered on the resting `2.5px` bar.
    pub(crate) fn centered_edge_offset_px(edge_offset_px: f32) -> f32 {
        edge_offset_px + (ui_tweaks::MODIFIED_BAR_WIDTH_PX - ui_tweaks::MODIFIED_BAR_RESET_SIZE_PX) * 0.5
    }
}

impl Styled for HeroModifiedBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroModifiedBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let id = self.id;
        let active = self.active;
        let inline = self.mode == ModifiedBarMode::Inline;
        let resettable = self.on_reset.is_some();

        let hover_state = window.use_keyed_state((id.clone(), "mod-hover"), cx, |_, _| false);
        let is_hovered = active && *hover_state.read(cx);

        let t = transition(
            (id.clone(), "mod-t"),
            if active { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::out(if active {
                ui_tweaks::MODIFIED_BAR_ENTER_MS
            } else {
                ui_tweaks::MODIFIED_BAR_EXIT_MS
            }),
            window,
            cx,
        );

        if t <= 0.005 && !active {
            // Keep inactive RowEdge bars out of flex flow so parent `gap_*` never shifts icons/text.
            return if inline {
                div().size(px(0.)).flex_shrink_0().into_any_element()
            } else {
                div().absolute().size(px(0.)).into_any_element()
            };
        }

        let hover_t = transition(
            (id.clone(), "mod-hover-t"),
            if is_hovered { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::out(140),
            window,
            cx,
        );

        let (bar_w, bar_h, gap_e) = Self::geometry(t, self.height_px, inline);
        let (bar_alpha, btn_alpha, btn_sz) = Self::hover_morph(tokens.is_dark, t, hover_t, resettable);
        let tip = self.tooltip;
        let hs = hover_state;
        let on_reset = self.on_reset;
        let reset_size = ui_tweaks::MODIFIED_BAR_RESET_SIZE_PX;

        let pill = div()
            .w(px(bar_w))
            .h(px(bar_h))
            .rounded_full()
            .bg(tokens.accent.opacity(bar_alpha))
            .flex_shrink_0();

        let reset_chip = (resettable && btn_alpha > 0.01).then(|| {
            div()
                .absolute()
                .size(px(btn_sz))
                .rounded_full()
                .bg(tokens.overlay.opacity(btn_alpha))
                .border_1()
                .border_color(tokens.accent.opacity(0.45 * btn_alpha))
                .shadow(tokens.surface_shadow())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icons::solar_linear_icon("undo-left-round")
                        .size(px(11.))
                        .text_color(tokens.accent.opacity(btn_alpha)),
                )
        });

        let wire_interactions = |el: gpui_kit::Stateful<gpui_kit::Div>| {
            el.on_hover(move |hovered, _, cx| {
                hs.update(cx, |s, cx| {
                    if *s != *hovered {
                        *s = *hovered;
                        cx.notify();
                    }
                });
            })
            .when(active, |this| {
                this.tooltip(move |window, cx| HeroTooltip::new(tip.clone()).build(window, cx))
            })
            .when_some(on_reset, |this, handler| {
                this.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(move |ev, window, cx| {
                        cx.stop_propagation();
                        handler(ev, window, cx);
                    })
            })
        };

        if inline {
            let centered_start = Self::centered_edge_offset_px(0.0);
            let centered_top = (self.height_px - reset_size) * 0.5;
            // Fixed layout footprint so hovering/expanding the reset chip never shifts text or cards.
            let hit = wire_interactions(
                div()
                    .id(id)
                    .absolute()
                    .top(px(centered_top))
                    .inset_s(px(centered_start), cx)
                    .size(px(reset_size))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!resettable, |this| this.cursor_default())
                    .when_some(reset_chip, |this, chip| this.child(chip)),
            );
            return div()
                .relative()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .w(px(bar_w))
                .h(px(self.height_px))
                .me(px(gap_e), cx)
                .child(pill)
                .child(hit)
                .refine_style(&self.style)
                .into_any_element();
        }

        let centered_start = Self::centered_edge_offset_px(f32::from(self.edge_offset));
        wire_interactions(
            div()
                .id(id)
                .absolute()
                .top_0()
                .bottom_0()
                .inset_s(px(centered_start), cx)
                .w(px(reset_size))
                .flex()
                .items_center()
                .justify_center()
                .when(!resettable, |this| this.cursor_default())
                .when_some(reset_chip, |this, chip| this.child(chip))
                .child(pill),
        )
        .refine_style(&self.style)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modified_bar_grows_smoothly_without_zero_height_seed() {
        let (w0, h0, g0) = HeroModifiedBar::geometry(0.0, ui_tweaks::MODIFIED_BAR_ROW_HEIGHT_PX, false);
        let (w1, h1, g1) = HeroModifiedBar::geometry(1.0, ui_tweaks::MODIFIED_BAR_ROW_HEIGHT_PX, false);
        assert_eq!(w0, ui_tweaks::MODIFIED_BAR_WIDTH_PX);
        assert_eq!(w1, ui_tweaks::MODIFIED_BAR_WIDTH_PX);
        assert!(h0 > 0.0 && h1 > h0);
        assert_eq!(h1, ui_tweaks::MODIFIED_BAR_ROW_HEIGHT_PX);
        assert_eq!(g0, 0.0);
        assert_eq!(g1, 0.0);

        let (iw0, ih0, ig0) =
            HeroModifiedBar::geometry(0.0, ui_tweaks::MODIFIED_BAR_HEADER_HEIGHT_PX, true);
        let (iw1, ih1, ig1) =
            HeroModifiedBar::geometry(1.0, ui_tweaks::MODIFIED_BAR_HEADER_HEIGHT_PX, true);
        assert_eq!(iw0, 0.0);
        assert_eq!(ig0, 0.0);
        assert!(ih0 > 0.0 && ih1 > ih0);
        assert_eq!(iw1, ui_tweaks::MODIFIED_BAR_WIDTH_PX);
        assert!(ig1 > 0.0);
    }

    #[test]
    fn modified_bar_morphs_to_reset_button_only_when_resettable() {
        let (ro_rest, ro_btn, _) = HeroModifiedBar::hover_morph(true, 1.0, 0.0, false);
        let (ro_hover, ro_btn_hover, _) = HeroModifiedBar::hover_morph(true, 1.0, 1.0, false);
        assert!(ro_hover > ro_rest);
        assert_eq!(ro_btn, 0.0);
        assert_eq!(ro_btn_hover, 0.0);

        let (rs_rest, rs_btn_rest, _) = HeroModifiedBar::hover_morph(true, 1.0, 0.0, true);
        let (rs_bar_hover, rs_btn_hover, rs_sz) = HeroModifiedBar::hover_morph(true, 1.0, 1.0, true);
        assert!(rs_rest > 0.4 && rs_rest < 0.7);
        assert_eq!(rs_btn_rest, 0.0);
        assert_eq!(rs_bar_hover, 0.0);
        assert_eq!(rs_btn_hover, 1.0);
        assert_eq!(rs_sz, ui_tweaks::MODIFIED_BAR_RESET_SIZE_PX);

        // Resting bar center stays identical before and after hover expansion.
        let center_offset = HeroModifiedBar::centered_edge_offset_px(0.0);
        let chip_center = center_offset + ui_tweaks::MODIFIED_BAR_RESET_SIZE_PX * 0.5;
        assert!((chip_center - ui_tweaks::MODIFIED_BAR_WIDTH_PX * 0.5).abs() < 1e-4);

        // Inline reset chip clears the label gap without shifting layout width.
        let (inline_w, _, inline_gap) =
            HeroModifiedBar::geometry(1.0, ui_tweaks::MODIFIED_BAR_HEADER_HEIGHT_PX, true);
        let chip_end = center_offset + ui_tweaks::MODIFIED_BAR_RESET_SIZE_PX;
        assert!(inline_w + inline_gap > chip_end);
    }
}
