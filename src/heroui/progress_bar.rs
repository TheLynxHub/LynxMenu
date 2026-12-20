//! Reusable HeroUI v3 `ProgressBar` matching `@heroui/styles` `progress-bar.css`.

use gpui_kit::base::{LayoutDirection, StyledExt as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    App, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::tokens::HeroTokens;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroProgressColor {
    #[default]
    Accent,
    Default,
    Success,
    Warning,
    Danger,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroProgressSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Determinate or indeterminate HeroUI v3 progress bar with optional label and trailing output.
#[derive(IntoElement)]
pub struct HeroProgressBar {
    style: StyleRefinement,
    value: Option<f32>,
    label: Option<SharedString>,
    output: Option<SharedString>,
    color: HeroProgressColor,
    size: HeroProgressSize,
}

#[allow(dead_code)]
impl HeroProgressBar {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            value: None,
            label: None,
            output: None,
            color: HeroProgressColor::Accent,
            size: HeroProgressSize::Md,
        }
    }

    /// Sets a normalized progress value in `0.0..=1.0`. Pass `None` for an indeterminate bar.
    pub fn value(mut self, value: Option<f32>) -> Self {
        self.value = value.map(|v| v.clamp(0.0, 1.0));
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn output(mut self, output: impl Into<SharedString>) -> Self {
        self.output = Some(output.into());
        self
    }

    pub fn color(mut self, color: HeroProgressColor) -> Self {
        self.color = color;
        self
    }

    pub fn size(mut self, size: HeroProgressSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.size(HeroProgressSize::Sm)
    }

    pub fn lg(self) -> Self {
        self.size(HeroProgressSize::Lg)
    }

    fn resolve_fill(&self, tokens: &HeroTokens) -> Hsla {
        match self.color {
            HeroProgressColor::Accent => tokens.accent,
            HeroProgressColor::Default => tokens.default_foreground,
            HeroProgressColor::Success => tokens.success,
            HeroProgressColor::Warning => tokens.warning,
            HeroProgressColor::Danger => tokens.danger,
        }
    }
}

impl Default for HeroProgressBar {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for HeroProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroProgressBar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let rtl = LayoutDirection::global(cx).is_rtl();
        let fill_color = self.resolve_fill(&tokens);

        let (height_px, radius_px) = match self.size {
            HeroProgressSize::Sm => (px(4.), px(2.)),
            HeroProgressSize::Md => (px(8.), px(4.)),
            HeroProgressSize::Lg => (px(12.), px(6.)),
        };

        let pct = self.value.unwrap_or(0.35);
        let show_header = self.label.is_some() || self.output.is_some();

        v_flex()
            .w_full()
            .gap_1()
            .refine_style(&self.style)
            .when(show_header, |this| {
                this.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .when(rtl, |row| row.flex_row_reverse())
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(tokens.foreground)
                                .when_some(self.label, |d, lbl| d.child(lbl)),
                        )
                        .when_some(self.output, |row, out| {
                            row.child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(tokens.muted)
                                    .child(out),
                            )
                        }),
                )
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(height_px)
                    .rounded(radius_px)
                    .overflow_hidden()
                    .bg(tokens.default)
                    .when(pct > 0.001 || self.value.is_none(), |track| {
                        track.child(
                            div()
                                .absolute()
                                .top_0()
                                .h_full()
                                .rounded(radius_px)
                                .bg(fill_color)
                                .when(self.value.is_some(), |bar| {
                                    bar.w(relative(pct))
                                        .when(rtl, |b| b.right_0())
                                        .when(!rtl, |b| b.left_0())
                                })
                                .when(self.value.is_none(), |bar| {
                                    bar.w(relative(0.45))
                                        .when(rtl, |b| b.right_0())
                                        .when(!rtl, |b| b.left_0())
                                        .opacity(0.75)
                                }),
                        )
                    }),
            )
    }
}
