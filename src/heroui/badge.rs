use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::{
    AnyElement, App, Hsla, IntoElement, ParentElement as _, Pixels, SharedString, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::button::HeroSize;
use super::tokens::HeroTokens;

/// Semantic color matching HeroUI v3 `badge.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroBadgeColor {
    #[default]
    Default,
    Accent,
    Success,
    Warning,
    Danger,
    New,
}

/// Fill style matching HeroUI v3 `badge.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroBadgeVariant {
    #[default]
    Primary,
    Secondary,
    Soft,
}

/// Logical corner placement for [`HeroBadgeAnchor`] (RTL-aware).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroBadgePlacement {
    #[default]
    TopEnd,
    TopStart,
    BottomEnd,
    BottomStart,
}

/// Reusable HeroUI v3 `Badge` (`badge.css`).
///
/// Supports both compact semantic status dots (`HeroBadge::dot()`) and small labeled counts
/// (`HeroBadge::new("3")`), with optional soft halo or surface cutout ring when anchored.
#[derive(IntoElement)]
pub struct HeroBadge {
    style: StyleRefinement,
    label: Option<SharedString>,
    color: HeroBadgeColor,
    variant: HeroBadgeVariant,
    size: HeroSize,
    dot_size: Pixels,
    halo: bool,
    cutout_border: bool,
}

#[allow(dead_code)]
impl HeroBadge {
    /// Creates a labeled HeroUI badge (`badge.css`).
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            style: StyleRefinement::default(),
            label: Some(label.into()),
            color: HeroBadgeColor::Accent,
            variant: HeroBadgeVariant::Primary,
            size: HeroSize::Sm,
            dot_size: px(7.),
            halo: false,
            cutout_border: false,
        }
    }

    /// Creates a compact circular status dot badge.
    pub fn dot() -> Self {
        Self {
            style: StyleRefinement::default(),
            label: None,
            color: HeroBadgeColor::Accent,
            variant: HeroBadgeVariant::Primary,
            size: HeroSize::Sm,
            dot_size: px(7.),
            halo: false,
            cutout_border: false,
        }
    }

    pub fn color(mut self, color: HeroBadgeColor) -> Self {
        self.color = color;
        self
    }

    pub fn variant(mut self, variant: HeroBadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn with_size(mut self, size: HeroSize) -> Self {
        self.size = size;
        self
    }

    pub fn dot_size(mut self, size: Pixels) -> Self {
        self.dot_size = size;
        self
    }

    /// Adds a soft circular translucent halo around a dot badge (safe for GPUI without square shadow bleed).
    pub fn halo(mut self, halo: bool) -> Self {
        self.halo = halo;
        self
    }

    /// Draws the HeroUI `1px solid var(--background)` cutout edge when overlaid on icons/avatars.
    pub fn cutout_border(mut self, cutout: bool) -> Self {
        self.cutout_border = cutout;
        self
    }

    pub(crate) fn resolve_colors(&self, tokens: &HeroTokens) -> (Hsla, Hsla) {
        match (self.variant, self.color) {
            (HeroBadgeVariant::Primary, HeroBadgeColor::Default) => {
                (tokens.muted, tokens.background)
            }
            (HeroBadgeVariant::Primary, HeroBadgeColor::Accent) => {
                (tokens.accent, tokens.accent_foreground)
            }
            (HeroBadgeVariant::Primary, HeroBadgeColor::Success) => {
                (tokens.success, tokens.success_foreground)
            }
            (HeroBadgeVariant::Primary, HeroBadgeColor::Warning) => {
                (tokens.warning, tokens.warning_foreground)
            }
            (HeroBadgeVariant::Primary, HeroBadgeColor::Danger) => {
                (tokens.danger, tokens.danger_foreground)
            }
            (HeroBadgeVariant::Primary, HeroBadgeColor::New) => {
                (tokens.new_item, tokens.new_item_foreground)
            }
            (HeroBadgeVariant::Secondary, HeroBadgeColor::Default) => {
                (tokens.default, tokens.default_foreground)
            }
            (HeroBadgeVariant::Secondary, HeroBadgeColor::Accent) => {
                (tokens.default, tokens.accent_soft_foreground)
            }
            (HeroBadgeVariant::Secondary, HeroBadgeColor::Success) => {
                (tokens.default, tokens.success_soft_foreground)
            }
            (HeroBadgeVariant::Secondary, HeroBadgeColor::Warning) => {
                (tokens.default, tokens.warning_soft_foreground)
            }
            (HeroBadgeVariant::Secondary, HeroBadgeColor::Danger) => {
                (tokens.default, tokens.danger_soft_foreground)
            }
            (HeroBadgeVariant::Secondary, HeroBadgeColor::New) => {
                (tokens.default, tokens.new_item_soft_foreground)
            }
            (HeroBadgeVariant::Soft, HeroBadgeColor::Default) => {
                (tokens.default_soft, tokens.default_soft_foreground)
            }
            (HeroBadgeVariant::Soft, HeroBadgeColor::Accent) => {
                (tokens.accent_soft, tokens.accent_soft_foreground)
            }
            (HeroBadgeVariant::Soft, HeroBadgeColor::Success) => {
                (tokens.success_soft, tokens.success_soft_foreground)
            }
            (HeroBadgeVariant::Soft, HeroBadgeColor::Warning) => {
                (tokens.warning_soft, tokens.warning_soft_foreground)
            }
            (HeroBadgeVariant::Soft, HeroBadgeColor::Danger) => {
                (tokens.danger_soft, tokens.danger_soft_foreground)
            }
            (HeroBadgeVariant::Soft, HeroBadgeColor::New) => {
                (tokens.new_item_soft, tokens.new_item_soft_foreground)
            }
        }
    }
}

impl Styled for HeroBadge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroBadge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let (bg, fg) = self.resolve_colors(&tokens);

        let Some(label) = self.label else {
            let dot = div()
                .size(self.dot_size)
                .rounded_full()
                .bg(bg)
                .flex_shrink_0()
                .when(self.cutout_border, |this| {
                    this.border_1().border_color(tokens.background)
                });

            if self.halo {
                let outer = self.dot_size + px(6.);
                return div()
                    .size(outer)
                    .rounded_full()
                    .bg(bg.opacity(0.22))
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .child(dot)
                    .refine_style(&self.style)
                    .into_any_element();
            }

            return dot.refine_style(&self.style).into_any_element();
        };

        let (min_h, radius, text_px, pad_x) = match self.size {
            HeroSize::Sm => (px(16.), tokens.radius.xl, px(10.), px(5.)),
            HeroSize::Md => (px(20.), tokens.radius.xxxl, px(11.), px(6.)),
            HeroSize::Lg => (px(24.), tokens.radius.xxl, px(12.), px(8.)),
        };

        h_flex()
            .flex_shrink_0()
            .min_h(min_h)
            .min_w(min_h)
            .px(pad_x)
            .items_center()
            .justify_center()
            .rounded(radius)
            .bg(bg)
            .text_color(fg)
            .text_size(text_px)
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .line_height(relative(1.2))
            .when(self.cutout_border, |this| {
                this.border_1().border_color(tokens.background)
            })
            .child(label)
            .refine_style(&self.style)
            .into_any_element()
    }
}

/// Anchors a [`HeroBadge`] onto the corner of an icon or control (`badge-anchor` in `badge.css`).
#[derive(IntoElement)]
pub struct HeroBadgeAnchor {
    child: AnyElement,
    badge: Option<HeroBadge>,
    placement: HeroBadgePlacement,
}

#[allow(dead_code)]
impl HeroBadgeAnchor {
    pub fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
            badge: None,
            placement: HeroBadgePlacement::TopEnd,
        }
    }

    pub fn badge(mut self, badge: HeroBadge) -> Self {
        self.badge = Some(badge.cutout_border(true));
        self
    }

    pub fn placement(mut self, placement: HeroBadgePlacement) -> Self {
        self.placement = placement;
        self
    }
}

impl gpui_kit::RenderOnce for HeroBadgeAnchor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let placement = self.placement;
        div()
            .relative()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .child(self.child)
            .when_some(self.badge, |this, badge| {
                let offset = px(-2.);
                let badge_wrap = match placement {
                    HeroBadgePlacement::TopEnd => div().absolute().top(offset).inset_e(offset, cx),
                    HeroBadgePlacement::TopStart => {
                        div().absolute().top(offset).inset_s(offset, cx)
                    }
                    HeroBadgePlacement::BottomEnd => {
                        div().absolute().bottom(offset).inset_e(offset, cx)
                    }
                    HeroBadgePlacement::BottomStart => {
                        div().absolute().bottom(offset).inset_s(offset, cx)
                    }
                };
                this.child(badge_wrap.child(badge))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_primary_and_soft_resolve_distinct_colors() {
        let tokens = HeroTokens::dark();
        let primary = HeroBadge::dot()
            .color(HeroBadgeColor::Success)
            .variant(HeroBadgeVariant::Primary);
        let soft = HeroBadge::dot()
            .color(HeroBadgeColor::Success)
            .variant(HeroBadgeVariant::Soft);
        assert_eq!(primary.resolve_colors(&tokens).0, tokens.success);
        assert_eq!(soft.resolve_colors(&tokens).0, tokens.success_soft);
        assert_ne!(
            primary.resolve_colors(&tokens).0,
            soft.resolve_colors(&tokens).0
        );
    }
}
