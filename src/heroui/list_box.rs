use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui_kit::base::{ElementExt as _, LogicalStyledExt as _, motion::transition};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, Size, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, ElementId, Global, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement, Pixels, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, WindowId, div, prelude::FluentBuilder as _, px, relative,
};

use super::card::{HeroSeparator, HeroSurface};
use super::tokens::{HeroMotion, HeroTokens};
use super::tooltip::HeroTooltip;

#[derive(Default)]
struct HeroListBoxBounds {
    container: Bounds<Pixels>,
    selected_id: Option<ElementId>,
    selected_item: Option<Bounds<Pixels>>,
    sliding_enabled: bool,
}

#[derive(Default)]
struct HeroListBoxLayoutRegistry(HashMap<(WindowId, ElementId), Rc<RefCell<HeroListBoxBounds>>>);

impl Global for HeroListBoxLayoutRegistry {}

fn shared_list_box_bounds(
    window: &Window,
    cx: &mut App,
    group_id: ElementId,
) -> Rc<RefCell<HeroListBoxBounds>> {
    cx.default_global::<HeroListBoxLayoutRegistry>()
        .0
        .entry((window.window_handle().window_id(), group_id))
        .or_default()
        .clone()
}

/// Variant matching HeroUI v3 `list-box-item.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroListBoxItemVariant {
    #[default]
    Default,
    Danger,
}

/// Reusable HeroUI v3 `ListBox` container matching `list-box.css`.
#[derive(IntoElement)]
pub struct HeroListBox {
    id: ElementId,
    style: StyleRefinement,
    in_surface: bool,
    sliding_indicator: bool,
    children: Vec<AnyElement>,
}

#[allow(dead_code)]
impl HeroListBox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            in_surface: false,
            sliding_indicator: false,
            children: Vec::new(),
        }
    }

    /// Wraps the list box in a HeroUI `Surface` (`rounded-3xl bg-surface shadow-surface p-2`).
    pub fn surface(mut self, in_surface: bool) -> Self {
        self.in_surface = in_surface;
        self
    }

    /// Enables a Framer Motion `layoutId`-style sliding active pill behind the selected item.
    /// Items inside must opt in with [`HeroListBoxItem::layout_group`] matching this list box's id.
    pub fn sliding_indicator(mut self, sliding: bool) -> Self {
        self.sliding_indicator = sliding;
        self
    }
}

impl Styled for HeroListBox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for HeroListBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

fn active_pill_bg(tokens: &HeroTokens) -> gpui_kit::Hsla {
    if tokens.is_dark {
        tokens.surface_secondary
    } else {
        tokens.segment
    }
}

/// Soft translucent press tint matching `fill_hover` so clicks never flash an opaque slab.
fn item_press_bg(tokens: &HeroTokens) -> gpui_kit::Hsla {
    if tokens.is_dark {
        tokens.foreground.opacity(0.16)
    } else {
        tokens.foreground.opacity(0.105)
    }
}

fn active_pill_shadow(tokens: &HeroTokens) -> Vec<gpui_kit::BoxShadow> {
    if tokens.is_dark {
        vec![
            gpui_kit::BoxShadow::new(px(0.), px(1.), gpui_kit::hsla(0., 0., 0., 0.32))
                .blur_radius(px(2.))
                .spread_radius(px(0.)),
        ]
    } else {
        tokens.surface_shadow()
    }
}

impl gpui_kit::RenderOnce for HeroListBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());

        let bounds_rc = if self.sliding_indicator {
            let rc = shared_list_box_bounds(window, cx, self.id.clone());
            rc.borrow_mut().sliding_enabled = true;
            Some(rc)
        } else {
            None
        };

        let measured_target = bounds_rc.as_ref().and_then(|rc| {
            let bounds = rc.borrow();
            let container = bounds.container;
            bounds.selected_item.and_then(|item| {
                if container.size.width > px(0.) && item.size.width > px(0.) {
                    Some((
                        item.origin.x - container.origin.x,
                        item.origin.y - container.origin.y,
                        item.size.width,
                        item.size.height,
                    ))
                } else {
                    None
                }
            })
        });

        if self.sliding_indicator && measured_target.is_none() {
            let initialized =
                window.use_keyed_state((self.id.clone(), "hero-lb-init"), cx, |_, _| false);
            if !*initialized.read(cx) {
                initialized.update(cx, |v, _| *v = true);
                window.request_animation_frame();
            }
        }

        let animated_indicator = measured_target.map(|(target_x, target_y, target_w, target_h)| {
            let ind_x = transition(
                (self.id.clone(), "hero-lb-ind-x"),
                target_x,
                HeroMotion::fluid(220),
                window,
                cx,
            );
            let ind_y = transition(
                (self.id.clone(), "hero-lb-ind-y"),
                target_y,
                HeroMotion::fluid(220),
                window,
                cx,
            );
            let ind_w = transition(
                (self.id.clone(), "hero-lb-ind-w"),
                target_w,
                HeroMotion::fluid(220),
                window,
                cx,
            );
            let ind_h = transition(
                (self.id.clone(), "hero-lb-ind-h"),
                target_h,
                HeroMotion::fluid(220),
                window,
                cx,
            );
            (ind_x, ind_y, ind_w, ind_h)
        });

        let pill_bg = active_pill_bg(&tokens);

        let list = div()
            .id(self.id)
            .relative()
            .w_full()
            .when_some(bounds_rc, |this, bounds_for_list| {
                this.on_prepaint(move |bounds, _, _| {
                    bounds_for_list.borrow_mut().container = bounds;
                })
            })
            .when_some(animated_indicator, |this, (ind_x, ind_y, ind_w, ind_h)| {
                this.child(
                    div()
                        .absolute()
                        .left(ind_x)
                        .top(ind_y)
                        .w(ind_w)
                        .h(ind_h)
                        .rounded(tokens.radius.xl) // rounded-xl (12px) concentric with sidebar chrome
                        .bg(pill_bg)
                        .when(tokens.is_dark, |this| {
                            this.border_1().border_color(tokens.foreground.opacity(0.07))
                        })
                        .shadow(active_pill_shadow(&tokens)),
                )
            })
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .when(self.in_surface, |this| this.p(px(8.)))
                    .children(self.children),
            )
            .refine_style(&self.style);

        if self.in_surface {
            HeroSurface::new()
                .rounded_xxxl()
                .shadow(true)
                .child(list)
                .into_any_element()
        } else {
            list.into_any_element()
        }
    }
}

/// Grouped section inside a [`HeroListBox`], matching `list-box-section.css`.
#[derive(IntoElement)]
pub struct HeroListBoxSection {
    title: Option<SharedString>,
    separator_before: bool,
    children: Vec<AnyElement>,
}

#[allow(dead_code)]
impl HeroListBoxSection {
    pub fn new() -> Self {
        Self {
            title: None,
            separator_before: false,
            children: Vec::new(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn separator_before(mut self, show: bool) -> Self {
        self.separator_before = show;
        self
    }
}

impl ParentElement for HeroListBoxSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui_kit::RenderOnce for HeroListBoxSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());

        v_flex()
            .w_full()
            .gap_1()
            .when(self.separator_before, |this| {
                this.child(
                    div()
                        .w_full()
                        .px(px(6.))
                        .py_1p5()
                        .child(HeroSeparator::horizontal().opacity(0.75)),
                )
            })
            .when_some(self.title, |this, title| {
                this.child(
                    div()
                        .w_full()
                        .px(px(10.))
                        .pt_1p5()
                        .pb_0p5()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(tokens.muted)
                        .text_start(cx)
                        .child(title),
                )
            })
            .children(self.children)
    }
}

/// Individual row inside [`HeroListBox`], matching `list-box-item.css`.
#[derive(IntoElement)]
pub struct HeroListBoxItem {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroListBoxItemVariant,
    icon: Option<Icon>,
    leading: Option<AnyElement>,
    label: SharedString,
    description: Option<SharedString>,
    trailing: Option<AnyElement>,
    tooltip_label: Option<SharedString>,
    tooltip_shortcut: Option<SharedString>,
    selected: bool,
    highlighted: bool,
    icon_only: bool,
    show_check_indicator: bool,
    disabled: bool,
    layout_group: Option<ElementId>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroListBoxItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroListBoxItemVariant::Default,
            icon: None,
            leading: None,
            label: label.into(),
            description: None,
            trailing: None,
            tooltip_label: None,
            tooltip_shortcut: None,
            selected: false,
            highlighted: false,
            icon_only: false,
            show_check_indicator: false,
            disabled: false,
            layout_group: None,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: HeroListBoxItemVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn danger(self) -> Self {
        self.variant(HeroListBoxItemVariant::Danger)
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Custom leading element (e.g. a [`HeroBadgeAnchor`] wrapping an icon in icon-rail mode).
    pub fn leading(mut self, el: impl IntoElement) -> Self {
        self.leading = Some(el.into_any_element());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    /// Displays a HeroUI v3 [`HeroTooltip`] on hover (used in compact/icon-rail layouts).
    pub fn tooltip(mut self, label: impl Into<SharedString>) -> Self {
        self.tooltip_label = Some(label.into());
        self
    }

    /// Optional shortcut badge displayed beside the tooltip label.
    pub fn tooltip_shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.tooltip_shortcut = Some(shortcut.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Keyboard highlight state (e.g. active search result before Enter).
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// Centers the icon and hides label/description/trailing for collapsed icon-rail navigation.
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// Shows HeroUI's trailing checkmark indicator when `selected` is true.
    pub fn show_check_indicator(mut self, show: bool) -> Self {
        self.show_check_indicator = show;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn layout_group(mut self, group: impl Into<ElementId>) -> Self {
        self.layout_group = Some(group.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroListBoxItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroListBoxItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let is_danger = self.variant == HeroListBoxItemVariant::Danger;

        let focus_handle = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focus_visible = focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled;

        let bounds_rc = self
            .layout_group
            .map(|group_id| shared_list_box_bounds(window, cx, group_id));
        let (has_sliding_indicator, sliding_enabled) =
            bounds_rc.as_ref().map_or((false, false), |rc| {
                let b = rc.borrow();
                (
                    b.container.size.width > px(0.) && b.selected_item.is_some(),
                    b.sliding_enabled,
                )
            });

        let hovered_state =
            window.use_keyed_state((self.id.clone(), "hero-lbi-hover"), cx, |_, _| false);
        let pressed_state =
            window.use_keyed_state((self.id.clone(), "hero-lbi-press"), cx, |_, _| false);
        let is_hovered = !self.disabled && *hovered_state.read(cx);
        let is_pressed = !self.disabled && *pressed_state.read(cx);

        let target_label_color = if is_danger {
            tokens.danger_soft_foreground
        } else if self.selected || is_hovered || self.highlighted {
            tokens.foreground
        } else {
            tokens.foreground.opacity(0.80)
        };
        let label_color = HeroMotion::transition_color(
            (self.id.clone(), "hero-lbi-label"),
            target_label_color,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );

        let target_icon_color = if is_danger {
            tokens.danger_soft_foreground
        } else if self.selected {
            tokens.accent_soft_foreground
        } else if is_hovered || self.highlighted {
            tokens.foreground.opacity(0.85)
        } else {
            tokens.muted
        };
        let icon_color = HeroMotion::transition_color(
            (self.id.clone(), "hero-lbi-icon"),
            target_icon_color,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );

        let show_static_pill = self.selected && !has_sliding_indicator;
        let hover_bg = if (has_sliding_indicator || sliding_enabled) && self.selected {
            tokens.fill_hover.opacity(0.0)
        } else if is_danger {
            tokens.danger_soft
        } else if is_pressed {
            item_press_bg(&tokens)
        } else {
            tokens.fill_hover
        };
        let idle_bg = if show_static_pill && !sliding_enabled {
            active_pill_bg(&tokens)
        } else if self.highlighted {
            tokens.fill_hover
        } else {
            tokens.fill_hover.opacity(0.0)
        };

        let target_bg = if is_hovered || is_pressed {
            hover_bg
        } else {
            idle_bg
        };
        let animated_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-lbi-bg"),
            target_bg,
            HeroMotion::color_smooth(140),
            window,
            cx,
        );
        // Paint the first-frame fallback pill directly so opaque pill colors never pollute transition_color.
        let row_bg = if show_static_pill && sliding_enabled {
            active_pill_bg(&tokens)
        } else {
            animated_bg
        };

        let item_id = self.id.clone();
        let is_selected = self.selected;
        let icon_only = self.icon_only;
        let tip_label = self.tooltip_label;
        let tip_shortcut = self.tooltip_shortcut;
        let item_bounds_state = (icon_only && tip_label.is_some()).then(|| {
            window.use_keyed_state((self.id.clone(), "hero-lbi-bounds"), cx, |_, _| {
                Bounds::<Pixels>::default()
            })
        });
        let hovered_side_tooltip = if icon_only && is_hovered {
            tip_label.as_ref().and_then(|tip| {
                let bounds = item_bounds_state.as_ref().map(|s| *s.read(cx))?;
                Some(HeroTooltip::side_anchored(
                    (self.id.clone(), "rail-tip"),
                    bounds,
                    tip.clone(),
                    tip_shortcut.clone(),
                    cx,
                ))
            })
        } else {
            None
        };

        let row = h_flex()
            .id(self.id.clone())
            .flex_row_dir(cx)
            .w_full()
            .min_h(px(38.))
            .rounded(tokens.radius.xl) // rounded-xl (12px)
            .when(icon_only, |this| this.justify_center().px_0().py(px(6.)))
            .when(!icon_only, |this| {
                this.px(px(10.))
                    .py(px(6.))
                    .gap_3()
                    .justify_between()
            })
            .items_center()
            .when(!self.disabled, |this| {
                let hs = hovered_state.clone();
                let ps1 = pressed_state.clone();
                let ps2 = pressed_state.clone();
                let ps3 = pressed_state.clone();
                this.track_focus(&focus_handle.tab_stop(true))
                    .cursor_pointer()
                    .on_hover(move |hovered, _, cx| {
                        hs.update(cx, |h, cx| {
                            if *h != *hovered {
                                *h = *hovered;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        ps1.update(cx, |p, cx| {
                            if !*p {
                                *p = true;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        ps2.update(cx, |p, cx| {
                            if *p {
                                *p = false;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                        ps3.update(cx, |p, cx| {
                            if *p {
                                *p = false;
                                cx.notify();
                            }
                        });
                    })
            })
            .when(self.disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .bg(row_bg)
            .when(show_static_pill, |this| {
                this.when(tokens.is_dark, |this| {
                    this.border_1().border_color(tokens.foreground.opacity(0.07))
                })
                .shadow(active_pill_shadow(&tokens))
            })
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when(!icon_only, |this| {
                this.when_some(tip_label, |this, tip| {
                    let sc = tip_shortcut.clone();
                    this.tooltip(move |window, cx| {
                        let mut tt = HeroTooltip::new(tip.clone());
                        if let Some(sc) = sc.clone() {
                            tt = tt.shortcut(sc);
                        }
                        tt.build(window, cx)
                    })
                })
            })
            .when_some(hovered_side_tooltip, |this, tip| this.child(tip))
            .when_some(
                (!self.disabled).then_some(self.on_click).flatten(),
                |this, cb| this.on_click(move |ev, window, cx| cb(ev, window, cx)),
            );
        let row = if icon_only {
            row.when_some(self.leading, |this, el| this.child(el))
                .when_some(self.icon, |this, icon| {
                    this.child(
                        icon.size(px(18.))
                            .text_color(icon_color)
                            .flex_shrink_0(),
                    )
                })
        } else {
            row.child(
                h_flex()
                    .flex_row_dir(cx)
                    .flex_1()
                    .min_w_0()
                    .gap_3()
                    .items_center()
                    .when_some(self.leading, |this, el| this.child(el))
                    .when_some(self.icon, |this, icon| {
                        this.child(
                            icon.size(px(18.))
                                .text_color(icon_color)
                                .flex_shrink_0(),
                        )
                    })
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(if self.selected {
                                        gpui_kit::FontWeight::SEMIBOLD
                                    } else {
                                        gpui_kit::FontWeight::MEDIUM
                                    })
                                    .line_height(relative(1.25))
                                    .text_color(label_color)
                                    .text_start(cx)
                                    .child(self.label),
                            )
                            .when_some(self.description, |this, desc| {
                                this.child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .text_color(tokens.muted)
                                        .text_start(cx)
                                        .child(desc),
                                )
                            }),
                    ),
            )
            .when_some(self.trailing, |this, trailing| {
                this.child(div().flex_shrink_0().child(trailing))
            })
            .when(self.show_check_indicator && self.selected, |this| {
                this.child(
                    Icon::new(IconName::Check)
                        .with_size(Size::Small)
                        .text_color(if is_danger {
                            tokens.danger
                        } else {
                            tokens.accent_soft_foreground
                        })
                        .flex_shrink_0(),
                )
            })
        }
        .refine_style(&self.style);

        if bounds_rc.is_some() || item_bounds_state.is_some() {
            div()
                .w_full()
                .on_prepaint(move |bounds, window, cx| {
                    if let Some(ref b_state) = item_bounds_state
                        && *b_state.read(cx) != bounds
                    {
                        b_state.update(cx, |b, _| *b = bounds);
                    }
                    if let Some(ref bounds_for_item) = bounds_rc
                        && is_selected
                    {
                        let mut state = bounds_for_item.borrow_mut();
                        let changed = state.selected_id.as_ref() != Some(&item_id)
                            || state.selected_item != Some(bounds);
                        if changed {
                            state.selected_id = Some(item_id.clone());
                            state.selected_item = Some(bounds);
                            window.on_next_frame(|window, _| window.refresh());
                        }
                    }
                })
                .child(row)
                .into_any_element()
        } else {
            row.into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_press_bg_stays_translucent_and_slightly_stronger_than_hover() {
        for tokens in [HeroTokens::light(), HeroTokens::dark()] {
            let press = item_press_bg(&tokens);
            assert!(press.a > tokens.fill_hover.a);
            assert!(press.a < 0.25);
        }
    }
}
