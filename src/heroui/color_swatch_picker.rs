use std::rc::Rc;

use gpui_kit::base::{
    ColorSwatch as BaseColorSwatch, LogicalStyledExt as _, motion::transition,
};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, StyledExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ElementId, Hsla, IntoElement, ParentElement as _,
    Pixels, RenderOnce, Rgba, SharedString, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::tokens::{HeroMotion, HeroTokens};

/// Converts an `[r, g, b]` 8-bit sRGB color to opaque GPUI [`Hsla`].
pub fn rgb8_to_hsla([r, g, b]: [u8; 3]) -> Hsla {
    Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    }
    .into()
}

/// Converts a GPUI [`Hsla`] color to clamped `[r, g, b]` 8-bit sRGB bytes.
#[cfg(test)]
pub fn hsla_to_rgb8(color: Hsla) -> [u8; 3] {
    let rgba = color.to_rgb();
    let ch = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [ch(rgba.r), ch(rgba.g), ch(rgba.b)]
}

/// Formats `[r, g, b]` as uppercase `#RRGGBB`.
pub fn format_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Returns `true` when `color` is perceptually light and needs a dark checkmark (`color-swatch-picker.css`).
pub fn is_light_color(color: Hsla) -> bool {
    let rgb = color.to_rgb();
    let lin = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * lin(rgb.r) + 0.7152 * lin(rgb.g) + 0.0722 * lin(rgb.b);
    luminance > 0.42
}

/// Size ladder matching `@heroui/styles` `color-swatch.css` / `color-swatch-picker.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSwatchSize {
    Xs,
    Sm,
    #[default]
    Md,
    Lg,
    Xl,
}

impl HeroSwatchSize {
    pub(super) fn dims(self, variant: HeroSwatchVariant) -> (f32, Pixels, Pixels, Pixels) {
        // (outer_px, radius, inner_radius, border_width)
        match (self, variant) {
            (Self::Xs, HeroSwatchVariant::Circle) => (16.0, px(8.), px(8.), px(1.)),
            (Self::Sm, HeroSwatchVariant::Circle) => (24.0, px(12.), px(12.), px(2.)),
            (Self::Md, HeroSwatchVariant::Circle) => (32.0, px(16.), px(16.), px(2.)),
            (Self::Lg, HeroSwatchVariant::Circle) => (36.0, px(24.), px(24.), px(3.)),
            (Self::Xl, HeroSwatchVariant::Circle) => (40.0, px(24.), px(24.), px(3.)),
            (Self::Xs, HeroSwatchVariant::Square) => (16.0, px(6.), px(5.), px(1.)),
            (Self::Sm, HeroSwatchVariant::Square) => (24.0, px(8.), px(6.), px(2.)),
            (Self::Md, HeroSwatchVariant::Square) => (32.0, px(12.), px(8.), px(2.)),
            (Self::Lg, HeroSwatchVariant::Square) => (36.0, px(12.), px(8.), px(3.)),
            (Self::Xl, HeroSwatchVariant::Square) => (40.0, px(12.), px(8.), px(3.)),
        }
    }
}

/// Shape variant matching `@heroui/styles` `color-swatch-picker.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSwatchVariant {
    #[default]
    Circle,
    Square,
}

/// Layout direction matching `@heroui/styles` `color-swatch-picker.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroSwatchLayout {
    #[default]
    Grid,
    Stack,
}

/// Standalone HeroUI v3 `ColorSwatch` preview chip (`color-swatch.css`).
#[derive(IntoElement)]
pub struct HeroColorSwatch {
    color: Hsla,
    size: HeroSwatchSize,
    variant: HeroSwatchVariant,
    style: StyleRefinement,
}

#[allow(dead_code)]
impl HeroColorSwatch {
    pub fn new(color: Hsla) -> Self {
        Self {
            color,
            size: HeroSwatchSize::Md,
            variant: HeroSwatchVariant::Circle,
            style: StyleRefinement::default(),
        }
    }

    pub fn from_rgb(rgb: [u8; 3]) -> Self {
        Self::new(rgb8_to_hsla(rgb))
    }

    pub fn with_size(mut self, size: HeroSwatchSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: HeroSwatchVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn square(self) -> Self {
        self.variant(HeroSwatchVariant::Square)
    }
}

impl Styled for HeroColorSwatch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroColorSwatch {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let (outer_px, radius, _, _) = self.size.dims(self.variant);
        let inset_border = if tokens.is_dark {
            tokens.white.opacity(0.14)
        } else {
            tokens.black.opacity(0.10)
        };

        div()
            .flex_shrink_0()
            .size(px(outer_px))
            .rounded(radius)
            .bg(self.color)
            .border_1()
            .border_color(inset_border)
            .refine_style(&self.style)
    }
}

/// Single swatch item entry for [`HeroColorSwatchPicker`].
#[derive(Clone, Debug)]
pub struct HeroColorSwatchItem {
    pub color: [u8; 3],
    pub label: Option<SharedString>,
    pub disabled: bool,
}

impl HeroColorSwatchItem {
    pub fn new(color: [u8; 3]) -> Self {
        Self {
            color,
            label: None,
            disabled: false,
        }
    }

    #[allow(dead_code)]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[allow(dead_code)]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type SwatchChangeHandler = Rc<dyn Fn(&[u8; 3], &mut Window, &mut App)>;

/// Reusable HeroUI v3 `ColorSwatchPicker` (`color-swatch-picker.css`) built on `gpui_kit::base::ColorSwatch`.
#[derive(IntoElement)]
pub struct HeroColorSwatchPicker {
    id: ElementId,
    style: StyleRefinement,
    items: Vec<HeroColorSwatchItem>,
    selected: Option<[u8; 3]>,
    size: HeroSwatchSize,
    variant: HeroSwatchVariant,
    layout: HeroSwatchLayout,
    disabled: bool,
    on_change: Option<SwatchChangeHandler>,
    trailing: Option<AnyElement>,
}

#[allow(dead_code)]
impl HeroColorSwatchPicker {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            items: Vec::new(),
            selected: None,
            size: HeroSwatchSize::Md,
            variant: HeroSwatchVariant::Circle,
            layout: HeroSwatchLayout::Grid,
            disabled: false,
            on_change: None,
            trailing: None,
        }
    }

    pub fn colors(mut self, colors: impl IntoIterator<Item = [u8; 3]>) -> Self {
        self.items = colors.into_iter().map(HeroColorSwatchItem::new).collect();
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = HeroColorSwatchItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    pub fn selected(mut self, color: Option<[u8; 3]>) -> Self {
        self.selected = color;
        self
    }

    pub fn with_size(mut self, size: HeroSwatchSize) -> Self {
        self.size = size;
        self
    }

    pub fn variant(mut self, variant: HeroSwatchVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn square(self) -> Self {
        self.variant(HeroSwatchVariant::Square)
    }

    pub fn layout(mut self, layout: HeroSwatchLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Places a trailing control (e.g. a custom [`super::color_picker::HeroColorPicker`] trigger)
    /// aligned cleanly on the same swatch row.
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    pub fn on_change(
        mut self,
        handler: impl Fn(&[u8; 3], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroColorSwatchPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroColorSwatchPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let (outer_px, radius, inner_radius, border_w) = self.size.dims(self.variant);
        let gap_px = match self.size {
            HeroSwatchSize::Xs => px(6.),
            _ => px(8.),
        };
        let check_px = px((outer_px / 3.0).clamp(8.0, 14.0));
        let inset_border = if tokens.is_dark {
            tokens.white.opacity(0.14)
        } else {
            tokens.black.opacity(0.10)
        };

        let items: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(ix, item)| {
            let item_id = ElementId::Name(format!("{}-swatch-{ix}", self.id).into());
            let hsla = rgb8_to_hsla(item.color);
            let is_selected = self.selected == Some(item.color);
            let is_disabled = self.disabled || item.disabled;
            let label = item
                .label
                .unwrap_or_else(|| format_hex(item.color).into());

            let focus_handle = window
                .use_keyed_state(item_id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let focus_visible = focus_handle.is_focused(window)
                && window.last_input_was_keyboard()
                && focus_ring_enabled;

            let hover_state =
                window.use_keyed_state((item_id.clone(), "swatch-hover"), cx, |_, _| false);
            let is_hovered = !is_disabled && !is_selected && *hover_state.read(cx);

            // Fixed outer slot avoids neighbor layout jitter while animating hover grow & select shrink.
            // Keep the ring on an absolute overlay so its border never squeezes the circle into an oval.
            let target_fill = if is_selected {
                0.68_f32
            } else if is_hovered {
                1.0_f32
            } else {
                0.90_f32
            };
            let fill_ratio = transition(
                (item_id.clone(), "swatch-fill"),
                target_fill,
                HeroMotion::out(100),
                window,
                cx,
            );
            let swatch_px = px((outer_px * fill_ratio).max(6.0));
            let check_t = transition(
                (item_id.clone(), "swatch-check"),
                if is_selected { 1.0_f32 } else { 0.0_f32 },
                HeroMotion::out(150),
                window,
                cx,
            );
            let ring_color = if is_selected {
                hsla
            } else {
                hsla.opacity(0.0)
            };
            let animated_ring = HeroMotion::transition_color(
                (item_id.clone(), "swatch-ring"),
                ring_color,
                HeroMotion::out(100),
                window,
                cx,
            );

            let check_color = if is_light_color(hsla) {
                tokens.black
            } else {
                tokens.white
            };
            let on_change = self.on_change.clone();
            let hover_set = hover_state.clone();
            let rgb = item.color;

            BaseColorSwatch::new(item_id, hsla)
                .selected(is_selected)
                .disabled(is_disabled)
                .accessibility_label(label)
                .track_focus(&focus_handle)
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .relative()
                .size(px(outer_px))
                .rounded(radius)
                .when(is_selected, |this| this.shadow(tokens.field_shadow()))
                .when(focus_visible, |this| {
                    this.shadow(tokens.focus_ring_shadows())
                })
                .when(!is_disabled, |this| this.cursor_pointer())
                .when(is_disabled, |this| {
                    this.cursor_not_allowed().opacity(tokens.disabled_opacity)
                })
                .when(!is_disabled, |this| {
                    this.on_hover(move |_, entered, _, cx| {
                        hover_set.update(cx, |h, cx| {
                            if *h != entered {
                                *h = entered;
                                cx.notify();
                            }
                        });
                    })
                    .when_some(on_change, |this, handler| {
                        this.on_click(move |_, _, window, cx| {
                            handler(&rgb, window, cx);
                        })
                    })
                })
                .child(
                    div()
                        .flex_shrink_0()
                        .size(swatch_px)
                        .rounded(inner_radius)
                        .bg(hsla)
                        .border_1()
                        .border_color(inset_border),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(radius)
                        .border(border_w)
                        .border_color(animated_ring),
                )
                .when(check_t > 0.02, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .opacity(check_t)
                            .child(
                                Icon::new(IconName::Check)
                                    .size(check_px * check_t.clamp(0.4, 1.0))
                                    .text_color(check_color),
                            ),
                    )
                })
            })
            .collect();

        match self.layout {
            HeroSwatchLayout::Grid => h_flex()
                .flex_row_dir(cx)
                .flex_wrap()
                .items_center()
                .gap(gap_px)
                .refine_style(&self.style)
                .children(items)
                .when_some(self.trailing, |this, el| this.child(el)),
            HeroSwatchLayout::Stack => v_flex()
                .items_center()
                .gap(gap_px)
                .refine_style(&self.style)
                .children(items)
                .when_some(self.trailing, |this, el| this.child(el)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hex_and_luminance_helpers_work() {
        assert_eq!(format_hex([0x00, 0xA9, 0xFF]), "#00A9FF");
        assert_eq!(format_hex([0xFF, 0x5F, 0x00]), "#FF5F00");
        assert!(is_light_color(rgb8_to_hsla([0xFF, 0xFF, 0xFF])));
        assert!(is_light_color(rgb8_to_hsla([0xEA, 0xB3, 0x08])));
        assert!(is_light_color(rgb8_to_hsla([0x84, 0xCC, 0x16])));
        assert!(!is_light_color(rgb8_to_hsla([0x00, 0xA9, 0xFF])));
        assert!(!is_light_color(rgb8_to_hsla([0xAA, 0x00, 0xFF])));
        assert!(!is_light_color(rgb8_to_hsla([0x00, 0x00, 0x00])));
        for rgb in [[0, 169, 255], [170, 0, 255], [255, 95, 0], [16, 185, 129]] {
            assert_eq!(hsla_to_rgb8(rgb8_to_hsla(rgb)), rgb);
        }
    }
}
