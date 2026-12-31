use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size, StyledExt as _, h_flex};
use gpui_kit::{
    App, Hsla, IntoElement, ParentElement as _, SharedString, StyleRefinement, Styled, Window,
    div, prelude::FluentBuilder as _, px, relative,
};

use super::button::HeroSize;
use super::tokens::HeroTokens;

/// Color tone matching HeroUI v3 `chip.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroChipColor {
    #[default]
    Default,
    Accent,
    Success,
    Warning,
    Danger,
    New,
}

/// Fill style matching HeroUI v3 `chip.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroChipVariant {
    Primary,
    Secondary,
    Tertiary,
    #[default]
    Soft,
}

/// Reusable HeroUI v3 `Chip` (`chip.css`).
#[derive(IntoElement)]
pub struct HeroChip {
    style: StyleRefinement,
    color: HeroChipColor,
    variant: HeroChipVariant,
    size: HeroSize,
    label: SharedString,
    dot_color: Option<Hsla>,
    icon: Option<Icon>,
}

#[allow(dead_code)]
impl HeroChip {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            style: StyleRefinement::default(),
            color: HeroChipColor::Default,
            variant: HeroChipVariant::Soft,
            size: HeroSize::Md,
            label: label.into(),
            dot_color: None,
            icon: None,
        }
    }

    pub fn color(mut self, color: HeroChipColor) -> Self {
        self.color = color;
        self
    }

    pub fn variant(mut self, variant: HeroChipVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn with_size(mut self, size: HeroSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.with_size(HeroSize::Sm)
    }

    pub fn dot(mut self, color: Hsla) -> Self {
        self.dot_color = Some(color);
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub(super) fn resolve_colors(&self, tokens: &HeroTokens) -> (Hsla, Hsla) {
        match (self.variant, self.color) {
            (HeroChipVariant::Primary, HeroChipColor::Accent) => {
                (tokens.accent, tokens.accent_foreground)
            }
            (HeroChipVariant::Primary, HeroChipColor::Success) => {
                (tokens.success, tokens.success_foreground)
            }
            (HeroChipVariant::Primary, HeroChipColor::Warning) => {
                (tokens.warning, tokens.warning_foreground)
            }
            (HeroChipVariant::Primary, HeroChipColor::Danger) => {
                (tokens.danger, tokens.danger_foreground)
            }
            (HeroChipVariant::Primary, HeroChipColor::Default) => {
                (tokens.default, tokens.default_foreground)
            }
            (HeroChipVariant::Primary, HeroChipColor::New) => {
                (tokens.new_item, tokens.new_item_foreground)
            }
            (HeroChipVariant::Soft, HeroChipColor::Accent) => {
                (tokens.accent_soft, tokens.accent_soft_foreground)
            }
            (HeroChipVariant::Soft, HeroChipColor::Success) => {
                (tokens.success_soft, tokens.success_soft_foreground)
            }
            (HeroChipVariant::Soft, HeroChipColor::Warning) => {
                (tokens.warning_soft, tokens.warning_soft_foreground)
            }
            (HeroChipVariant::Soft, HeroChipColor::Danger) => {
                (tokens.danger_soft, tokens.danger_soft_foreground)
            }
            (HeroChipVariant::Soft, HeroChipColor::Default) => {
                (tokens.default_soft, tokens.default_soft_foreground)
            }
            (HeroChipVariant::Soft, HeroChipColor::New) => {
                (tokens.new_item_soft, tokens.new_item_soft_foreground)
            }
            (HeroChipVariant::Secondary, c) => {
                let fg = match c {
                    HeroChipColor::Default => tokens.default_foreground,
                    HeroChipColor::Accent => tokens.accent_soft_foreground,
                    HeroChipColor::Success => tokens.success_soft_foreground,
                    HeroChipColor::Warning => tokens.warning_soft_foreground,
                    HeroChipColor::Danger => tokens.danger_soft_foreground,
                    HeroChipColor::New => tokens.new_item_soft_foreground,
                };
                (tokens.default, fg)
            }
            (HeroChipVariant::Tertiary, c) => {
                let fg = match c {
                    HeroChipColor::Default => tokens.default_foreground,
                    HeroChipColor::Accent => tokens.accent_soft_foreground,
                    HeroChipColor::Success => tokens.success_soft_foreground,
                    HeroChipColor::Warning => tokens.warning_soft_foreground,
                    HeroChipColor::Danger => tokens.danger_soft_foreground,
                    HeroChipColor::New => tokens.new_item_soft_foreground,
                };
                (gpui_kit::transparent_black(), fg)
            }
        }
    }
}

impl Styled for HeroChip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroChip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
        let (bg, fg) = self.resolve_colors(&tokens);

        let (pad_x, pad_y, text_px) = match self.size {
            HeroSize::Sm => (px(6.), px(1.), px(12.)),
            HeroSize::Md => (px(8.), px(2.), px(12.)),
            HeroSize::Lg => (px(12.), px(4.), px(14.)),
        };

        h_flex()
            .flex_row_dir(cx)
            .flex_shrink_0()
            .items_center()
            .gap_1p5()
            .rounded(tokens.radius.xxl) // rounded-2xl (16px)
            .bg(bg)
            .text_color(fg)
            .px(pad_x)
            .py(pad_y)
            .text_size(text_px)
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .line_height(relative(1.35))
            .when_some(self.dot_color, |this, dot| {
                this.child(div().size_2().rounded_full().bg(dot).flex_shrink_0())
            })
            .when_some(self.icon, |this, icon| {
                this.child(icon.with_size(Size::XSmall).flex_shrink_0())
            })
            .child(div().px_0p5().child(crate::i18n::rtl_text(self.label, rtl)))
            .refine_style(&self.style)
    }
}
