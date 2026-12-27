use std::time::Duration;

use gpui_kit::base::{
    Align, LayoutDirection, LogicalStyledExt as _, POPUP_PRIORITY, Placement, Positioner,
    Tooltip as BaseTooltip,
};
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, AnyView, App, AppContext as _, Bounds, Context,
    ElementId, FontWeight, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    Styled as _, Window, deferred, div, prelude::FluentBuilder as _, px,
};

use super::kbd::HeroKbd;
use super::tokens::{HeroMotion, HeroTokens};

/// Reusable HeroUI v3 `Tooltip` (`tooltip.css`) built on `gpui_kit::base::Tooltip`.
///
/// Renders with `--overlay` surface, `rounded-xl` (`12px`), `--overlay-shadow`, optional
/// shortcut keycap, and smooth HeroUI enter transition.
pub struct HeroTooltip {
    label: SharedString,
    shortcut: Option<SharedString>,
}

fn render_tooltip_pill(
    id: impl Into<ElementId>,
    label: SharedString,
    shortcut: Option<SharedString>,
    with_margin: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let tokens = HeroTokens::for_theme(theme);
    let reduce_motion = cx.reduce_motion();
    let anim_id = (id.into(), "enter");

    let content = BaseTooltip::new("hero-tooltip")
        .when(with_margin, |this| this.m_2())
        .px_2p5()
        .py_1p5()
        .rounded(tokens.radius.xl) // rounded-xl (12px)
        .bg(tokens.overlay)
        .text_color(tokens.overlay_foreground)
        .border_1()
        .border_color(tokens.border.opacity(0.75))
        .shadow(tokens.overlay_shadow())
        .font_family(theme.font_family.clone())
        .child(
            h_flex()
                .flex_row_dir(cx)
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .child(label),
                )
                .when_some(shortcut, |this, sc| {
                    this.child(
                        HeroKbd::label(sc)
                            .h(px(18.))
                            .min_w(px(18.))
                            .px_1p5()
                            .rounded(tokens.radius.md)
                            .text_size(px(10.)),
                    )
                }),
        );

    if reduce_motion {
        div().child(content).into_any_element()
    } else {
        div()
            .child(content.with_animation(
                anim_id,
                Animation::new(Duration::from_millis(140))
                    .with_easing(HeroMotion::ease_out_fluid_fn()),
                |this, delta| this.opacity(delta),
            ))
            .into_any_element()
    }
}

#[allow(dead_code)]
impl HeroTooltip {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
        }
    }

    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn build(self, _: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }

    /// Renders a side-anchored HeroUI v3 tooltip vertically centered beside `trigger_bounds`
    /// (`Placement::Right` in LTR, `Placement::Left` in RTL) so rail tooltips never cover
    /// adjacent buttons.
    pub fn side_anchored(
        id: impl Into<ElementId>,
        trigger_bounds: Bounds<Pixels>,
        label: impl Into<SharedString>,
        shortcut: Option<SharedString>,
        cx: &App,
    ) -> AnyElement {
        if trigger_bounds.size.width <= px(0.) || trigger_bounds.size.height <= px(0.) {
            return div().into_any_element();
        }
        let placement = if LayoutDirection::global(cx).is_rtl() {
            Placement::Left
        } else {
            Placement::Right
        };
        let pill = render_tooltip_pill(id, label.into(), shortcut, false, cx);
        deferred(
            Positioner::side(trigger_bounds)
                .placement(placement)
                .align(Align::Center)
                .offset(px(10.))
                .margin(px(8.))
                .child(pill),
        )
        .with_priority(POPUP_PRIORITY + 100)
        .into_any_element()
    }
}

impl Render for HeroTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        render_tooltip_pill(
            "hero-tooltip-cursor",
            self.label.clone(),
            self.shortcut.clone(),
            true,
            cx,
        )
    }
}
