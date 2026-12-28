//! Reusable HeroUI v3 `Meter` matching `@heroui/styles` `meter.css`.
//!
//! Displays a quantity within a known range (e.g., load-time impact or quota usage)
//! with semantic status fills, optional label/output header, animated width transitions,
//! and full RTL support.

use gpui_kit::base::motion::transition;
use gpui_kit::base::{LayoutDirection, StyledExt as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    App, ElementId, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::tokens::{HeroMotion, HeroTokens};

/// Semantic fill color matching HeroUI v3 `meter.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroMeterColor {
    Default,
    #[default]
    Accent,
    Success,
    Warning,
    Danger,
}

/// Track thickness matching HeroUI v3 `meter.css` (`sm` = 4px, `md` = 8px, `lg` = 12px).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroMeterSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Reusable HeroUI v3 `Meter` (`meter.css`).
#[derive(IntoElement)]
pub struct HeroMeter {
    id: Option<ElementId>,
    style: StyleRefinement,
    value: f32,
    label: Option<SharedString>,
    output: Option<SharedString>,
    color: HeroMeterColor,
    size: HeroMeterSize,
    disabled: bool,
}

#[allow(dead_code)]
impl HeroMeter {
    pub fn new() -> Self {
        Self {
            id: None,
            style: StyleRefinement::default(),
            value: 0.0,
            label: None,
            output: None,
            color: HeroMeterColor::Accent,
            size: HeroMeterSize::Md,
            disabled: false,
        }
    }

    /// Supplies a stable transition ID so fill-width updates animate smoothly (`300ms --ease-out`).
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets a normalized meter ratio in `0.0..=1.0`.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }

    /// Normalizes `value` within `[min, max]` into `0.0..=1.0`.
    pub fn range(mut self, value: f32, min: f32, max: f32) -> Self {
        self.value = Self::normalize_range(value, min, max);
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

    pub fn color(mut self, color: HeroMeterColor) -> Self {
        self.color = color;
        self
    }

    pub fn size(mut self, size: HeroMeterSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.size(HeroMeterSize::Sm)
    }

    pub fn md(self) -> Self {
        self.size(HeroMeterSize::Md)
    }

    pub fn lg(self) -> Self {
        self.size(HeroMeterSize::Lg)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub(crate) fn normalize_range(value: f32, min: f32, max: f32) -> f32 {
        let span = max - min;
        if span <= f32::EPSILON {
            return 0.0;
        }
        ((value - min) / span).clamp(0.0, 1.0)
    }

    pub(crate) fn resolve_fill(&self, tokens: &HeroTokens) -> Hsla {
        match self.color {
            HeroMeterColor::Default => tokens.default_foreground,
            HeroMeterColor::Accent => tokens.accent,
            HeroMeterColor::Success => tokens.success,
            HeroMeterColor::Warning => tokens.warning,
            HeroMeterColor::Danger => tokens.danger,
        }
    }
}

impl Default for HeroMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for HeroMeter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroMeter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let rtl = LayoutDirection::global(cx).is_rtl();
        let fill_color = self.resolve_fill(&tokens);

        let (height_px, radius_px) = match self.size {
            HeroMeterSize::Sm => (px(4.), px(2.)),
            HeroMeterSize::Md => (px(8.), px(4.)),
            HeroMeterSize::Lg => (px(12.), px(6.)),
        };

        let animated_pct = if let Some(id) = self.id {
            transition(
                (id, "hero-meter-fill"),
                self.value,
                HeroMotion::out(300),
                window,
                cx,
            )
            .clamp(0.0, 1.0)
        } else {
            self.value
        };

        let show_header = self.label.is_some() || self.output.is_some();

        v_flex()
            .w_full()
            .gap_1()
            .when(self.disabled, |this| this.opacity(tokens.disabled_opacity))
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
                                .when_some(self.label, |d, lbl| {
                                    d.child(crate::i18n::rtl_text(lbl.as_ref(), rtl))
                                }),
                        )
                        .when_some(self.output, |row, out| {
                            row.child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(tokens.muted)
                                    .child(crate::i18n::rtl_text(out.as_ref(), rtl)),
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
                    .when(animated_pct > 0.001, |track| {
                        track.child(
                            div()
                                .absolute()
                                .top_0()
                                .h_full()
                                .rounded(radius_px)
                                .bg(fill_color)
                                .w(relative(animated_pct))
                                .when(rtl, |b| b.right_0())
                                .when(!rtl, |b| b.left_0()),
                        )
                    }),
            )
    }
}
