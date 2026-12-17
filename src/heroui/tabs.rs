use std::rc::Rc;

use gpui_kit::base::{LogicalStyledExt as _, Tab as BaseTab, Tabs as BaseTabs};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, Size, StyledExt as _, h_flex};
use gpui_kit::{
    App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, relative,
};

use super::tokens::HeroTokens;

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
            selected: false,
            disabled: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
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

        let mut list = BaseTabs::new(self.id.clone())
            .axis(Axis::Horizontal)
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .when(self.full_width, |this| this.w_full())
            .when(!is_secondary, |this| {
                this.bg(tokens.fill).rounded(list_radius).p_1()
            })
            .when(is_secondary, |this| {
                this.border_b_1().border_color(tokens.border)
            });

        for (ix, item) in self.items.into_iter().enumerate() {
            let show_sep = !is_secondary
                && ix > 0
                && selected_ix != Some(ix)
                && selected_ix != Some(ix - 1);

            let on_select = self.on_select.clone();
            let selected = item.selected;
            let disabled = item.disabled;

            let tab = BaseTab::new(item.id)
                .selected(selected)
                .disabled(disabled)
                .set_position(ix + 1, len)
                .relative()
                .h(tab_h)
                .px(tab_px)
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
                .when(selected && !is_secondary, |this| {
                    this.bg(tokens.segment)
                        .text_color(tokens.segment_foreground)
                        .shadow(tokens.surface_shadow())
                })
                .when(selected && is_secondary, |this| {
                    this.text_color(tokens.foreground)
                })
                .when(!selected, |this| {
                    this.text_color(tokens.muted)
                        .when(!disabled, |this| this.hover(|s| s.opacity(0.75)))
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
                .when(selected && is_secondary, |this| {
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
                        .flex_row_dir(cx)
                        .items_center()
                        .justify_center()
                        .gap_1p5()
                        .when_some(item.icon, |this, icon| {
                            this.child(icon.with_size(Size::Small).flex_shrink_0())
                        })
                        .child(item.label),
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
