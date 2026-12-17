use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, kbd::Kbd};
use gpui_kit::{
    App, IntoElement, Keystroke, ParentElement as _, SharedString, StyleRefinement, Styled, Window,
    px, relative,
};

use super::tokens::HeroTokens;

/// Variant matching HeroUI v3 `kbd.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroKbdVariant {
    #[default]
    Default,
    Light,
}

/// Reusable HeroUI v3 `Kbd` (`kbd.css`):
/// `h-6`, `rounded-lg` (8px), `bg-default`, `px-2`, `text-xs/sm font-medium text-muted`.
#[derive(IntoElement)]
pub struct HeroKbd {
    style: StyleRefinement,
    variant: HeroKbdVariant,
    label: SharedString,
}

#[allow(dead_code)]
impl HeroKbd {
    pub fn label(label: impl Into<SharedString>) -> Self {
        Self {
            style: StyleRefinement::default(),
            variant: HeroKbdVariant::Default,
            label: label.into(),
        }
    }

    pub fn from_stroke(stroke: &'static str) -> Self {
        let label = match Keystroke::parse(stroke) {
            Ok(ks) => Kbd::format(&ks),
            Err(_) => stroke.to_string(),
        };
        Self::label(label)
    }

    pub fn variant(mut self, variant: HeroKbdVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn light(self) -> Self {
        self.variant(HeroKbdVariant::Light)
    }
}

impl Styled for HeroKbd {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroKbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let bg = match self.variant {
            HeroKbdVariant::Default => tokens.default,
            HeroKbdVariant::Light => gpui_kit::transparent_black(),
        };

        h_flex()
            .h(px(24.)) // h-6
            .min_w(px(24.))
            .items_center()
            .justify_center()
            .rounded(tokens.radius.lg) // rounded-lg (8px)
            .bg(bg)
            .px_2()
            .text_xs()
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .line_height(relative(1.))
            .text_color(tokens.muted)
            .whitespace_nowrap()
            .flex_shrink_0()
            .child(self.label)
            .refine_style(&self.style)
    }
}
