//! Reusable HeroUI v3 `ProgressBar` matching `@heroui/styles` `progress-bar.css`.

use std::time::Duration;

use gpui_kit::base::{LayoutDirection, StyledExt as _, motion::transition};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::{
    Animation, AnimationExt as _, App, ElementId, Hsla, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
    relative,
};

use super::tokens::{HeroMotion, HeroTokens};

/// Indeterminate indicator bar width fraction matching `progress-bar.css` (`w-2/5`).
const INDETERMINATE_FILL_WIDTH: f32 = 0.40;
/// Indeterminate sweep cycle matching `progress-bar.css` (`1.5s`).
const INDETERMINATE_CYCLE_MS: u64 = 1500;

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

/// Determinate or indeterminate HeroUI v3 progress bar with optional label, trailing output,
/// smooth determinate fill transitions (`300ms --ease-out`), and animated indeterminate sweep.
#[derive(IntoElement)]
pub struct HeroProgressBar {
    id: ElementId,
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
            id: "hero-progress-bar".into(),
            style: StyleRefinement::default(),
            value: None,
            label: None,
            output: None,
            color: HeroProgressColor::Accent,
            size: HeroProgressSize::Md,
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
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

    /// Inline-start offset fraction (`-0.40..=1.00`) for the 40%-wide indeterminate pill.
    pub(crate) fn indeterminate_offset(delta: f32) -> f32 {
        let d = delta.clamp(0.0, 1.0);
        -INDETERMINATE_FILL_WIDTH + d * (1.0 + INDETERMINATE_FILL_WIDTH)
    }
}

fn cubic_ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let rtl = LayoutDirection::global(cx).is_rtl();
        let reduce_motion = cx.reduce_motion();
        let fill_color = self.resolve_fill(&tokens);

        let (height_px, radius_px) = match self.size {
            HeroProgressSize::Sm => (px(4.), px(2.)),
            HeroProgressSize::Md => (px(8.), px(4.)),
            HeroProgressSize::Lg => (px(12.), px(6.)),
        };

        let show_header = self.label.is_some() || self.output.is_some();

        let track_child = match self.value {
            Some(target_pct) => {
                let pct = transition(
                    (self.id.clone(), "fill"),
                    target_pct,
                    HeroMotion::out(300),
                    window,
                    cx,
                )
                .clamp(0.0, 1.0);
                (pct > 0.001).then(|| {
                    div()
                        .absolute()
                        .top_0()
                        .h_full()
                        .rounded(radius_px)
                        .bg(fill_color)
                        .w(relative(pct))
                        .when(rtl, |b| b.right_0())
                        .when(!rtl, |b| b.left_0())
                        .into_any_element()
                })
            }
            None => {
                let bar = div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .w(relative(INDETERMINATE_FILL_WIDTH))
                    .rounded(radius_px)
                    .bg(fill_color);
                if reduce_motion {
                    Some(
                        bar.opacity(0.8)
                            .when(rtl, |b| b.right(relative(0.30)))
                            .when(!rtl, |b| b.left(relative(0.30)))
                            .into_any_element(),
                    )
                } else {
                    Some(
                        bar.with_animation(
                            (self.id, "indeterminate"),
                            Animation::new(Duration::from_millis(INDETERMINATE_CYCLE_MS))
                                .repeat()
                                .with_easing(cubic_ease_in_out),
                            move |el, delta| {
                                let offset = Self::indeterminate_offset(delta);
                                if rtl {
                                    el.right(relative(offset))
                                } else {
                                    el.left(relative(offset))
                                }
                            },
                        )
                        .into_any_element(),
                    )
                }
            }
        };

        v_flex()
            .w_full()
            .gap_1p5()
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
                                    d.child(crate::i18n::rtl_text(lbl, rtl))
                                }),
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
                    .when_some(track_child, |track, bar| track.child(bar)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indeterminate_sweep_runs_from_inline_start_to_end() {
        let start = HeroProgressBar::indeterminate_offset(0.0);
        let mid = HeroProgressBar::indeterminate_offset(0.5);
        let end = HeroProgressBar::indeterminate_offset(1.0);
        assert!((start - (-INDETERMINATE_FILL_WIDTH)).abs() < 1e-5);
        assert!(mid > start && mid < end);
        assert!((end - 1.0).abs() < 1e-5);
    }
}
