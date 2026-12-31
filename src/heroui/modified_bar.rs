use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, motion::transition};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::tokens::{HeroMotion, HeroTokens};
use super::tooltip::HeroTooltip;
use crate::ui_tweaks;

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
/// on change (`190ms` in / `140ms` out `--ease-out`), and shows a localized tooltip on hover.
#[derive(IntoElement)]
pub struct HeroModifiedBar {
    id: ElementId,
    style: StyleRefinement,
    mode: ModifiedBarMode,
    active: bool,
    tooltip: SharedString,
    edge_offset: Pixels,
    height_px: f32,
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
        }
    }

    /// Offsets a `row()` bar outward/inward from the row's logical start edge (e.g. `-16px`
    /// inside a `HeroCard::row` padded with `px_4` so it aligns with the outer card edge).
    pub fn edge_offset(mut self, offset: Pixels) -> Self {
        self.edge_offset = offset;
        self
    }

    pub(crate) fn geometry(t: f32, target_height: f32, inline: bool) -> (f32, f32, f32) {
        let t = t.clamp(0.0, 1.0);
        let min_h = (target_height * 0.25).max(3.0);
        let height = min_h + (target_height - min_h) * t;
        let width = ui_tweaks::MODIFIED_BAR_WIDTH_PX * if inline { t } else { 1.0 };
        let gap = if inline { 7.0 * t } else { 0.0 };
        (width, height, gap)
    }

    pub(crate) fn opacity_for(is_dark: bool, t: f32, hover_t: f32) -> f32 {
        let rest = if is_dark {
            ui_tweaks::MODIFIED_BAR_REST_OPACITY_DARK
        } else {
            ui_tweaks::MODIFIED_BAR_REST_OPACITY_LIGHT
        };
        let t = t.clamp(0.0, 1.0);
        let hover_t = hover_t.clamp(0.0, 1.0);
        (rest + (ui_tweaks::MODIFIED_BAR_HOVER_OPACITY - rest) * hover_t) * t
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
            return div().size(px(0.)).flex_shrink_0().into_any_element();
        }

        let hover_t = transition(
            (id.clone(), "mod-hover-t"),
            if is_hovered { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::out(120),
            window,
            cx,
        );

        let (bar_w, bar_h, gap_e) = Self::geometry(t, self.height_px, inline);
        let alpha = Self::opacity_for(tokens.is_dark, t, hover_t);
        let tip = self.tooltip;
        let hs = hover_state;

        let pill = div()
            .w(px(bar_w))
            .h(px(bar_h))
            .rounded_full()
            .bg(tokens.accent.opacity(alpha))
            .flex_shrink_0();

        if inline {
            return div()
                .id(id)
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .w(px(bar_w))
                .h(px(self.height_px))
                .me(px(gap_e), cx)
                .cursor_default()
                .on_hover(move |hovered, _, cx| {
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
                .child(pill)
                .refine_style(&self.style)
                .into_any_element();
        }

        div()
            .id(id)
            .absolute()
            .top_0()
            .bottom_0()
            .inset_s(self.edge_offset, cx)
            .w(px(10.))
            .flex()
            .items_center()
            .cursor_default()
            .on_hover(move |hovered, _, cx| {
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
            .child(pill)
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
    fn modified_bar_opacity_stays_calm_at_rest_and_brightens_on_hover() {
        let dark_rest = HeroModifiedBar::opacity_for(true, 1.0, 0.0);
        let dark_hover = HeroModifiedBar::opacity_for(true, 1.0, 1.0);
        assert!(dark_rest < 0.7 && dark_rest > 0.4);
        assert!(dark_hover > dark_rest);
        assert_eq!(HeroModifiedBar::opacity_for(true, 0.0, 1.0), 0.0);

        let light_rest = HeroModifiedBar::opacity_for(false, 1.0, 0.0);
        let light_hover = HeroModifiedBar::opacity_for(false, 1.0, 1.0);
        assert!(light_rest < 0.7 && light_rest > 0.4);
        assert!(light_hover > light_rest);
    }
}
