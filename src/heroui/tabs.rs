use std::{cell::RefCell, rc::Rc};

use gpui_kit::base::{
    ElementExt as _, LogicalStyledExt as _, Tab as BaseTab, Tabs as BaseTabs, motion::transition,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size, StyledExt as _, h_flex, tooltip::Tooltip,
};
use gpui_kit::{
    App, Axis, Bounds, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::tokens::{HeroMotion, HeroTokens};

#[derive(Default)]
struct HeroTabsBounds {
    container: Bounds<Pixels>,
    tabs: Vec<Bounds<Pixels>>,
}

/// Visual variant matching HeroUI v3 `tabs.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroTabsVariant {
    /// Pill track (`bg-fill`) with raised `--segment` active pill.
    #[default]
    Default,
    /// Flat underline track with `--accent` active line indicator.
    Secondary,
}

/// Individual tab item inside [`HeroTabs`].
pub struct HeroTabItem {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    tooltip: Option<SharedString>,
    selected: bool,
    disabled: bool,
}

#[allow(dead_code)]
impl HeroTabItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            tooltip: None,
            selected: false,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Reusable HeroUI v3 `Tabs` segmented control built on `gpui_kit::base::Tabs`.
/// Includes a measured, fluid sliding indicator (`250ms --ease-out-fluid`) matching `tabs.css`.
#[derive(IntoElement)]
pub struct HeroTabs {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroTabsVariant,
    items: Vec<HeroTabItem>,
    compact: bool,
    full_width: bool,
    on_select: Option<Rc<dyn Fn(&usize, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroTabs {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroTabsVariant::Default,
            items: Vec::new(),
            compact: false,
            full_width: false,
            on_select: None,
        }
    }

    pub fn variant(mut self, variant: HeroTabsVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn full_width(mut self, full_width: bool) -> Self {
        self.full_width = full_width;
        self
    }

    pub fn child(mut self, item: HeroTabItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn children(mut self, items: impl IntoIterator<Item = HeroTabItem>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroTabs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroTabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let len = self.items.len();
        let selected_ix = self.items.iter().position(|item| item.selected);
        let is_secondary = self.variant == HeroTabsVariant::Secondary;

        let tab_h = if self.compact { px(28.) } else { px(32.) };
        let tab_px = if self.compact { px(12.) } else { px(14.) };
        let text_px = if self.compact { px(13.) } else { px(14.) };
        // `tabs.css`: border-radius: calc(var(--radius) * 2.5) = 20px
        let list_radius = px(20.);
        let tab_radius = tokens.radius.xxxl; // rounded-3xl

        let bounds_rc = window
            .use_keyed_state((self.id.clone(), "hero-tabs-bounds"), cx, |_, _| {
                Rc::new(RefCell::new(HeroTabsBounds::default()))
            })
            .read(cx)
            .clone();
        {
            let mut bounds = bounds_rc.borrow_mut();
            if bounds.tabs.len() != len {
                bounds.tabs.resize(len, Bounds::default());
            }
        }

        // Measure-first: if tabs haven't painted yet, request one frame so the sliding
        // indicator obtains its initial target without animating in from `0px`.
        let measured_target = selected_ix.and_then(|sel| {
            let bounds = bounds_rc.borrow();
            let list_bounds = bounds.container;
            let tab_bounds = bounds.tabs.get(sel).copied()?;
            if list_bounds.size.width > px(0.) && tab_bounds.size.width > px(0.) {
                Some((
                    tab_bounds.origin.x - list_bounds.origin.x,
                    tab_bounds.size.width,
                ))
            } else {
                None
            }
        });

        let initialized = window.use_keyed_state((self.id.clone(), "hero-tabs-init"), cx, |_, _| {
            false
        });
        if measured_target.is_none() && selected_ix.is_some() && !*initialized.read(cx) {
            initialized.update(cx, |v, _| *v = true);
            window.request_animation_frame();
        }

        let has_sliding_indicator = measured_target.is_some();
        let animated_indicator = measured_target.map(|(target_x, target_w)| {
            let ind_x = transition(
                (self.id.clone(), "hero-tab-ind-x"),
                target_x,
                HeroMotion::fluid(250),
                window,
                cx,
            );
            let ind_w = transition(
                (self.id.clone(), "hero-tab-ind-w"),
                target_w,
                HeroMotion::fluid(250),
                window,
                cx,
            );
            (ind_x, ind_w)
        });

        let bounds_for_list = bounds_rc.clone();
        let mut list = BaseTabs::new(self.id.clone())
            .axis(Axis::Horizontal)
            .relative()
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .on_prepaint(move |bounds, _, _| {
                bounds_for_list.borrow_mut().container = bounds;
            })
            .when(self.full_width, |this| this.w_full())
            .when(!is_secondary, |this| {
                this.bg(tokens.fill).rounded(list_radius).p_1()
            })
            .when(is_secondary, |this| {
                this.border_b_1().border_color(tokens.border)
            });

        // Paint sliding indicator behind tab labels (z-index -1 semantics in `tabs.css`).
        if let Some((ind_x, ind_w)) = animated_indicator {
            if is_secondary {
                list = list.child(
                    div()
                        .absolute()
                        .left(ind_x)
                        .w(ind_w)
                        .bottom_0()
                        .h(px(2.))
                        .bg(tokens.accent),
                );
            } else {
                list = list.child(
                    div()
                        .absolute()
                        .left(ind_x)
                        .top_1()
                        .w(ind_w)
                        .h(tab_h)
                        .rounded(tab_radius)
                        .bg(tokens.segment)
                        .shadow(tokens.surface_shadow()),
                );
            }
        }

        for (ix, item) in self.items.into_iter().enumerate() {
            let show_sep = !is_secondary
                && ix > 0
                && selected_ix != Some(ix)
                && selected_ix != Some(ix - 1);

            let on_select = self.on_select.clone();
            let selected = item.selected;
            let disabled = item.disabled;
            let target_fg = if selected {
                if is_secondary {
                    tokens.foreground
                } else {
                    tokens.segment_foreground
                }
            } else {
                tokens.muted
            };
            let animated_fg = HeroMotion::transition_color(
                format!("hero-tab-{:?}-{ix}-fg", self.id),
                target_fg,
                HeroMotion::color_smooth(150),
                window,
                cx,
            );
            let bounds_for_tab = bounds_rc.clone();

            let has_label = !item.label.is_empty();
            let tab = BaseTab::new(item.id)
                .selected(selected)
                .disabled(disabled)
                .set_position(ix + 1, len)
                .on_prepaint(move |bounds, _, _| {
                    let mut all = bounds_for_tab.borrow_mut();
                    if ix < all.tabs.len() {
                        all.tabs[ix] = bounds;
                    }
                })
                .relative()
                .h(tab_h)
                .when(has_label, |this| this.px(tab_px))
                .when(!has_label, |this| this.px_2())
                .text_size(text_px)
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .line_height(relative(1.1))
                .whitespace_nowrap()
                .when(self.full_width, |this| this.flex_1())
                .when(!disabled, |this| this.cursor_pointer())
                .when(disabled, |this| {
                    this.cursor_not_allowed().opacity(tokens.disabled_opacity)
                })
                .when(!is_secondary, |this| this.rounded(tab_radius))
                .text_color(animated_fg)
                // First-frame fallback before `on_prepaint` populates sliding bounds.
                .when(selected && !is_secondary && !has_sliding_indicator, |this| {
                    this.bg(tokens.segment).shadow(tokens.surface_shadow())
                })
                .when(!selected && !disabled, |this| {
                    this.hover(|s| s.opacity(0.75))
                })
                .when_some(item.tooltip, |this, tip| {
                    this.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                })
                .when_some(on_select, |this, handler| {
                    this.on_click(move |_, window, cx| handler(&ix, window, cx))
                })
                .when(show_sep, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_s(px(0.), cx)
                            .top(px(7.))
                            .h(px(14.))
                            .w(px(1.))
                            .rounded(tokens.radius.sm)
                            .bg(tokens.muted.opacity(0.25)),
                    )
                })
                .when(selected && is_secondary && !has_sliding_indicator, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(2.))
                            .bg(tokens.accent),
                    )
                })
                .child(
                    h_flex()
                        .when(self.full_width, |this| this.w_full())
                        .flex_row_dir(cx)
                        .items_center()
                        .justify_center()
                        .when(has_label, |this| this.gap_1p5())
                        .when_some(item.icon, |this, icon| {
                            this.child(icon.with_size(Size::Small).flex_shrink_0())
                        })
                        .when(has_label, |this| this.child(item.label)),
                );

            list = list.child(tab);
        }

        h_flex()
            .flex_shrink_0()
            .when(self.full_width, |this| this.w_full())
            .refine_style(&self.style)
            .child(list)
    }
}
