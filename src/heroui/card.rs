use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Hsla, IntoElement, ParentElement, SharedString, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::tokens::HeroTokens;

/// Surface elevation/tone variant matching HeroUI v3 `surface.css` and `card.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSurfaceVariant {
    #[default]
    Default,
    Secondary,
    Tertiary,
    Transparent,
}

impl HeroSurfaceVariant {
    fn bg_and_fg(self, tokens: &HeroTokens) -> (Hsla, Hsla) {
        match self {
            Self::Default => (tokens.surface, tokens.surface_foreground),
            Self::Secondary => (tokens.surface_secondary, tokens.surface_secondary_foreground),
            Self::Tertiary => (tokens.surface_tertiary, tokens.surface_tertiary_foreground),
            Self::Transparent => (gpui_kit::transparent_black(), tokens.foreground),
        }
    }
}

/// Reusable HeroUI v3 `Surface` container.
#[derive(IntoElement)]
pub struct HeroSurface {
    style: StyleRefinement,
    variant: HeroSurfaceVariant,
    surface_opacity: Option<f32>,
    shadow: bool,
    rounded_xxxl: bool,
    children: Vec<AnyElement>,
}

#[allow(dead_code)]
impl HeroSurface {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            variant: HeroSurfaceVariant::Default,
            surface_opacity: None,
            shadow: false,
            rounded_xxxl: false,
            children: Vec::new(),
        }
    }

    pub fn variant(mut self, variant: HeroSurfaceVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn opacity_override(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = shadow;
        self
    }

    pub fn rounded_xxxl(mut self) -> Self {
        self.rounded_xxxl = true;
        self
    }
}

impl Styled for HeroSurface {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for HeroSurface {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui_kit::RenderOnce for HeroSurface {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let (mut bg, fg) = self.variant.bg_and_fg(&tokens);
        if let Some(alpha) = self.surface_opacity {
            bg = bg.opacity(alpha);
        }

        div()
            .bg(bg)
            .text_color(fg)
            .when(self.rounded_xxxl, |this| this.rounded(tokens.radius.xxxl))
            .when(
                self.shadow && self.variant == HeroSurfaceVariant::Default,
                |this| this.shadow(tokens.surface_shadow()),
            )
            .children(self.children)
            .refine_style(&self.style)
    }
}

/// Reusable HeroUI v3 `Separator` (`separator.css`).
#[derive(IntoElement)]
pub struct HeroSeparator {
    vertical: bool,
    style: StyleRefinement,
}

#[allow(dead_code)]
impl HeroSeparator {
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            style: StyleRefinement::default(),
        }
    }

    pub fn vertical() -> Self {
        Self {
            vertical: true,
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for HeroSeparator {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroSeparator {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        div()
            .flex_shrink_0()
            .rounded(tokens.radius.sm)
            .bg(tokens.separator)
            .when(!self.vertical, |this| this.h(px(1.)).w_full())
            .when(self.vertical, |this| this.w(px(1.)).min_h_2().self_stretch())
            .refine_style(&self.style)
    }
}

struct CardRow {
    element: AnyElement,
    flush: bool,
}

/// Reusable HeroUI v3 `Card` (`card.css`): `rounded-2xl` (via `SETTINGS_CARD_RADIUS_PX`),
/// `--surface`, `--surface-shadow`, optional header (`title` + `description`),
/// content/rows with `HeroSeparator`, and footer.
#[derive(IntoElement)]
pub struct HeroCard {
    style: StyleRefinement,
    variant: HeroSurfaceVariant,
    surface_opacity: Option<f32>,
    compact: bool,
    title: Option<SharedString>,
    description: Option<SharedString>,
    rows: Vec<CardRow>,
    footer: Option<AnyElement>,
}

#[allow(dead_code)]
impl HeroCard {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            variant: HeroSurfaceVariant::Default,
            surface_opacity: None,
            compact: false,
            title: None,
            description: None,
            rows: Vec::new(),
            footer: None,
        }
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn variant(mut self, variant: HeroSurfaceVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn surface_opacity(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(CardRow {
            element: row.into_any_element(),
            flush: false,
        });
        self
    }

    /// Adds a full-bleed row without outer row padding (for edge-to-edge interactive disclosures).
    pub fn flush_row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(CardRow {
            element: row.into_any_element(),
            flush: true,
        });
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = AnyElement>) -> Self {
        self.rows.extend(rows.into_iter().map(|element| CardRow {
            element,
            flush: false,
        }));
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }
}

impl Styled for HeroCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let (mut bg, fg) = self.variant.bg_and_fg(&tokens);
        if let Some(alpha) = self.surface_opacity {
            bg = bg.opacity(alpha);
        }

        let has_header = self.title.is_some() || self.description.is_some();

        v_flex()
            .w_full()
            .rounded(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
            .bg(bg)
            .text_color(fg)
            .border_1()
            .border_color(tokens.border.opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY))
            .when(self.variant == HeroSurfaceVariant::Default, |this| {
                this.shadow(tokens.surface_shadow())
            })
            .when(has_header, |this| {
                this.child(
                    v_flex()
                        .w_full()
                        .px_4()
                        .pt_4()
                        .pb_2()
                        .gap_0p5()
                        .when_some(self.title, |this, title| {
                            this.child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                                    .line_height(relative(1.5))
                                    .text_color(fg)
                                    .text_start(cx)
                                    .child(title),
                            )
                        })
                        .when_some(self.description, |this, desc| {
                            this.child(
                                div()
                                    .text_sm()
                                    .line_height(relative(1.4))
                                    .text_color(tokens.muted)
                                    .text_start(cx)
                                    .child(desc),
                            )
                        }),
                )
            })
            .children(self.rows.into_iter().enumerate().map(|(ix, row)| {
                v_flex()
                    .w_full()
                    .when(ix > 0 || has_header, |this| {
                        this.child(div().w_full().px_4().child(HeroSeparator::horizontal()))
                    })
                    .child(if row.flush {
                        div().w_full().child(row.element)
                    } else {
                        div()
                            .w_full()
                            .px_4()
                            .when(self.compact, |this| this.py_2p5())
                            .when(!self.compact, |this| this.py_3())
                            .child(row.element)
                    })
            }))
            .when_some(self.footer, |this, footer| {
                this.child(
                    v_flex()
                        .w_full()
                        .child(div().w_full().px_4().child(HeroSeparator::horizontal()))
                        .child(h_flex().flex_row_dir(cx).w_full().px_4().py_3().child(footer)),
                )
            })
            .refine_style(&self.style)
    }
}

/// A clean HeroUI key-value item for [`HeroDescriptionList`].
pub struct HeroDescriptionItem {
    label: SharedString,
    value: AnyElement,
}

impl HeroDescriptionItem {
    pub fn new(label: impl Into<SharedString>, value: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            value: value.into_any_element(),
        }
    }
}

/// HeroUI-styled key-value list inside a [`HeroCard`] surface.
#[derive(IntoElement)]
pub struct HeroDescriptionList {
    style: StyleRefinement,
    items: Vec<HeroDescriptionItem>,
    surface_opacity: Option<f32>,
    label_width: gpui_kit::Pixels,
}

impl HeroDescriptionList {
    pub fn new() -> Self {
        Self {
            style: StyleRefinement::default(),
            items: Vec::new(),
            surface_opacity: None,
            label_width: px(168.),
        }
    }

    pub fn surface_opacity(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn label_width(mut self, width: gpui_kit::Pixels) -> Self {
        self.label_width = width;
        self
    }

    pub fn item(mut self, label: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.items.push(HeroDescriptionItem::new(label, value));
        self
    }
}

impl Styled for HeroDescriptionList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroDescriptionList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
        let label_width = self.label_width;

        let mut card = HeroCard::new().compact(true);
        if let Some(alpha) = self.surface_opacity {
            card = card.surface_opacity(alpha);
        }
        *card.style() = self.style;

        for item in self.items {
            card = card.row(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .w(label_width)
                            .flex_shrink_0()
                            .text_xs()
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(tokens.muted)
                            .text_start(cx)
                            .child(crate::i18n::rtl_text(item.label, rtl)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(tokens.foreground)
                            .text_start(cx)
                            .child(item.value),
                    ),
            );
        }

        card
    }
}
