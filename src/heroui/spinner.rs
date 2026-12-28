//! Reusable HeroUI v3 `Spinner` matching `@heroui/styles` `spinner.css`.

use std::time::Duration;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::{
    Animation, AnimationExt as _, App, ElementId, Hsla, IntoElement, ParentElement as _,
    RenderOnce, StyleRefinement, Styled, Transformation, Window, div, percentage,
    prelude::FluentBuilder as _, px,
};

use super::tokens::HeroTokens;

/// Size scale matching `@heroui/styles` `spinner.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSpinnerSize {
    /// `size-4` (16px) — inline buttons and compact badges.
    Sm,
    /// `size-6` (24px, default).
    #[default]
    Md,
    /// `size-8` (32px).
    Lg,
    /// `size-10` (40px).
    Xl,
}

impl HeroSpinnerSize {
    pub(crate) fn px(self) -> f32 {
        match self {
            Self::Sm => 16.0,
            Self::Md => 24.0,
            Self::Lg => 32.0,
            Self::Xl => 40.0,
        }
    }
}

/// Color variant matching `@heroui/styles` `spinner.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSpinnerColor {
    /// Inherits the current text color (ideal inside buttons).
    Current,
    /// HeroUI `--accent` (default).
    #[default]
    Accent,
    Success,
    Warning,
    Danger,
}

/// Reusable HeroUI v3 loading spinner (`spinner.css`) with semantic sizes/colors
/// and automatic `reduce_motion` support.
#[derive(IntoElement)]
pub struct HeroSpinner {
    id: ElementId,
    style: StyleRefinement,
    size: HeroSpinnerSize,
    color: HeroSpinnerColor,
    duration_ms: u64,
    icon: Option<Icon>,
}

#[allow(dead_code)]
impl HeroSpinner {
    pub fn new() -> Self {
        Self {
            id: "hero-spinner".into(),
            style: StyleRefinement::default(),
            size: HeroSpinnerSize::Md,
            color: HeroSpinnerColor::Accent,
            duration_ms: 750,
            icon: None,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    pub fn with_size(mut self, size: HeroSpinnerSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.with_size(HeroSpinnerSize::Sm)
    }

    pub fn md(self) -> Self {
        self.with_size(HeroSpinnerSize::Md)
    }

    pub fn lg(self) -> Self {
        self.with_size(HeroSpinnerSize::Lg)
    }

    pub fn xl(self) -> Self {
        self.with_size(HeroSpinnerSize::Xl)
    }

    pub fn color(mut self, color: HeroSpinnerColor) -> Self {
        self.color = color;
        self
    }

    pub fn current(self) -> Self {
        self.color(HeroSpinnerColor::Current)
    }

    pub fn accent(self) -> Self {
        self.color(HeroSpinnerColor::Accent)
    }

    pub fn success(self) -> Self {
        self.color(HeroSpinnerColor::Success)
    }

    pub fn warning(self) -> Self {
        self.color(HeroSpinnerColor::Warning)
    }

    pub fn danger(self) -> Self {
        self.color(HeroSpinnerColor::Danger)
    }

    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration_ms = ms.max(100);
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub(crate) fn resolve_color(color: HeroSpinnerColor, tokens: &HeroTokens) -> Option<Hsla> {
        match color {
            HeroSpinnerColor::Current => None,
            HeroSpinnerColor::Accent => Some(tokens.accent),
            HeroSpinnerColor::Success => Some(tokens.success),
            HeroSpinnerColor::Warning => Some(tokens.warning),
            HeroSpinnerColor::Danger => Some(tokens.danger),
        }
    }
}

impl Default for HeroSpinner {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for HeroSpinner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroSpinner {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let color = Self::resolve_color(self.color, &tokens);
        let size = px(self.size.px());
        let icon = self
            .icon
            .unwrap_or_else(|| Icon::new(IconName::Loader))
            .size(size)
            .when_some(color, |this, c| this.text_color(c));

        let visual = if cx.reduce_motion() {
            icon.into_any_element()
        } else {
            icon.with_animation(
                self.id,
                Animation::new(Duration::from_millis(self.duration_ms))
                    .repeat()
                    .with_easing(|t| t),
                |this, delta| this.transform(Transformation::rotate(percentage(delta))),
            )
            .into_any_element()
        };

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .size(size)
            .child(visual)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_sizes_and_colors_match_heroui_scale() {
        assert_eq!(HeroSpinnerSize::Sm.px(), 16.0);
        assert_eq!(HeroSpinnerSize::Md.px(), 24.0);
        assert_eq!(HeroSpinnerSize::Lg.px(), 32.0);
        assert_eq!(HeroSpinnerSize::Xl.px(), 40.0);

        for tokens in [HeroTokens::light(), HeroTokens::dark()] {
            assert_eq!(
                HeroSpinner::resolve_color(HeroSpinnerColor::Current, &tokens),
                None
            );
            assert_eq!(
                HeroSpinner::resolve_color(HeroSpinnerColor::Accent, &tokens),
                Some(tokens.accent)
            );
            assert_eq!(
                HeroSpinner::resolve_color(HeroSpinnerColor::Success, &tokens),
                Some(tokens.success)
            );
            assert_eq!(
                HeroSpinner::resolve_color(HeroSpinnerColor::Warning, &tokens),
                Some(tokens.warning)
            );
            assert_eq!(
                HeroSpinner::resolve_color(HeroSpinnerColor::Danger, &tokens),
                Some(tokens.danger)
            );
        }
    }
}
