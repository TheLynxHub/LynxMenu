use std::rc::Rc;

use gpui_kit::base::{Button as BaseButton, LogicalStyledExt as _, motion::transition};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size, StyledExt as _, h_flex, tooltip::Tooltip,
};
use gpui_kit::{
    AnyElement, App, Axis, ClickEvent, Corners, Edges, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::spinner::{HeroSpinner, HeroSpinnerSize};
use super::tokens::{HeroMotion, HeroTokens};

/// Shared size ladder matching HeroUI v3 (`sm`, `md`, `lg`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeroSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// Semantic variants matching HeroUI v3 `button.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroButtonVariant {
    #[default]
    Primary,
    Secondary,
    Tertiary,
    Outline,
    Ghost,
    Danger,
    DangerSoft,
}

#[derive(Clone, Copy)]
struct ButtonColors {
    bg: Hsla,
    bg_hover: Hsla,
    bg_pressed: Hsla,
    fg: Hsla,
    border: Option<Hsla>,
}

impl HeroButtonVariant {
    fn colors(self, tokens: &HeroTokens) -> ButtonColors {
        match self {
            Self::Primary => ButtonColors {
                bg: tokens.accent,
                bg_hover: tokens.accent_hover,
                bg_pressed: tokens.accent_hover,
                fg: tokens.accent_foreground,
                border: None,
            },
            Self::Secondary => ButtonColors {
                bg: tokens.default,
                bg_hover: tokens.default_hover,
                bg_pressed: tokens.default_hover,
                fg: tokens.accent_soft_foreground,
                border: None,
            },
            Self::Tertiary => ButtonColors {
                bg: tokens.default,
                bg_hover: tokens.default_hover,
                bg_pressed: tokens.default_hover,
                fg: tokens.default_foreground,
                border: None,
            },
            Self::Outline => ButtonColors {
                bg: tokens.default.opacity(0.0),
                bg_hover: tokens.default.opacity(0.60),
                bg_pressed: tokens.default,
                fg: tokens.default_foreground,
                border: Some(tokens.border),
            },
            Self::Ghost => ButtonColors {
                bg: tokens.default.opacity(0.0),
                bg_hover: tokens.default,
                bg_pressed: tokens.default,
                fg: tokens.default_foreground,
                border: None,
            },
            Self::Danger => ButtonColors {
                bg: tokens.danger,
                bg_hover: tokens.danger_hover,
                bg_pressed: tokens.danger_hover,
                fg: tokens.danger_foreground,
                border: None,
            },
            Self::DangerSoft => ButtonColors {
                bg: tokens.danger_soft,
                bg_hover: tokens.danger_soft_hover,
                bg_pressed: tokens.danger_soft_hover,
                fg: tokens.danger_soft_foreground,
                border: None,
            },
        }
    }
}

/// Reusable HeroUI v3 Button built on `gpui_kit::base::Button`.
#[derive(IntoElement)]
pub struct HeroButton {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroButtonVariant,
    size: HeroSize,
    label: Option<SharedString>,
    icon: Option<Icon>,
    icon_only: bool,
    full_width: bool,
    disabled: bool,
    loading: bool,
    selected: bool,
    accessibility_label: Option<SharedString>,
    tooltip: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    tab_stop: bool,
    tab_index: isize,
    corners: Corners<bool>,
    edges: Edges<bool>,
    children: Vec<AnyElement>,
    on_click: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroButtonVariant::Primary,
            size: HeroSize::Md,
            label: None,
            icon: None,
            icon_only: false,
            full_width: false,
            disabled: false,
            loading: false,
            selected: false,
            accessibility_label: None,
            tooltip: None,
            focus_handle: None,
            tab_stop: true,
            tab_index: 0,
            corners: Corners {
                top_left: true,
                top_right: true,
                bottom_left: true,
                bottom_right: true,
            },
            edges: Edges::all(true),
            children: Vec::new(),
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: HeroButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(HeroButtonVariant::Primary)
    }

    pub fn secondary(self) -> Self {
        self.variant(HeroButtonVariant::Secondary)
    }

    pub fn tertiary(self) -> Self {
        self.variant(HeroButtonVariant::Tertiary)
    }

    pub fn outline(self) -> Self {
        self.variant(HeroButtonVariant::Outline)
    }

    pub fn ghost(self) -> Self {
        self.variant(HeroButtonVariant::Ghost)
    }

    pub fn danger(self) -> Self {
        self.variant(HeroButtonVariant::Danger)
    }

    pub fn danger_soft(self) -> Self {
        self.variant(HeroButtonVariant::DangerSoft)
    }

    pub fn with_size(mut self, size: HeroSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.with_size(HeroSize::Sm)
    }

    pub fn md(self) -> Self {
        self.with_size(HeroSize::Md)
    }

    pub fn lg(self) -> Self {
        self.with_size(HeroSize::Lg)
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn icon_only(mut self) -> Self {
        self.icon_only = true;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub(crate) fn border_corners(mut self, corners: Corners<bool>) -> Self {
        self.corners = corners;
        self
    }

    pub(crate) fn border_edges(mut self, edges: Edges<bool>) -> Self {
        self.edges = edges;
        self
    }
}

impl Styled for HeroButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for HeroButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui_kit::RenderOnce for HeroButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let interactive = !(self.disabled || self.loading);
        let colors = self.variant.colors(&tokens);

        let focus_handle = self.focus_handle.unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let focus_visible =
            focus_handle.is_focused(window) && window.last_input_was_keyboard() && focus_ring_enabled;

        let radius = tokens.radius.xxxl; // rounded-3xl (24px)
        let is_icon_only = self.icon_only || (self.label.is_none() && self.children.is_empty());

        let (height, pad_x, text_px, icon_size, press_shrink) = match self.size {
            HeroSize::Sm => (px(32.), px(12.), px(14.), Size::Small, 0.8_f32),
            HeroSize::Md => (px(36.), px(16.), px(14.), Size::Small, 1.1_f32),
            HeroSize::Lg => (px(40.), px(16.), px(16.), Size::Medium, 1.5_f32),
        };

        let hovered_state =
            window.use_keyed_state((self.id.clone(), "hero-btn-hover"), cx, |_, _| false);
        let pressed_state =
            window.use_keyed_state((self.id.clone(), "hero-btn-press"), cx, |_, _| false);
        let is_hovered = interactive && *hovered_state.read(cx);
        let is_pressed = interactive && *pressed_state.read(cx);

        let base_bg = if self.selected {
            tokens.accent_soft
        } else {
            colors.bg
        };
        let target_bg = if !interactive {
            base_bg
        } else if is_pressed && !self.selected {
            colors.bg_pressed
        } else if is_hovered && !self.selected {
            colors.bg_hover
        } else {
            base_bg
        };
        let animated_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-btn-bg"),
            target_bg,
            HeroMotion::hover_bg(),
            window,
            cx,
        );

        let press_t = transition(
            (self.id.clone(), "hero-btn-press-t"),
            if is_pressed { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::press_quart(160),
            window,
            cx,
        );
        let shrink = px(press_shrink * press_t);

        let mut base = BaseButton::new(self.id)
            .disabled(!interactive)
            .selected(self.selected)
            .tab_stop(self.tab_stop)
            .tab_index(self.tab_index)
            .track_focus(&focus_handle)
            .when_some(
                self.accessibility_label
                    .or_else(|| self.label.clone())
                    .or_else(|| self.tooltip.clone()),
                |this, label| this.accessibility_label(label),
            )
            .when_some(self.on_click, |this, handler| {
                this.on_click(move |ev, window, cx| handler(ev, window, cx))
            })
            .when(interactive, |this| {
                let hs = hovered_state.clone();
                let ps1 = pressed_state.clone();
                let ps2 = pressed_state.clone();
                let ps3 = pressed_state.clone();
                this.on_hover(move |hovered, _, cx| {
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
            .h(height - shrink * 2.0)
            .when(is_icon_only, |this| {
                this.w(height - shrink * 2.0).px_0()
            })
            .when(!is_icon_only, |this| this.px(pad_x - shrink))
            .when(self.full_width, |this| this.w_full())
            .flex_shrink_0()
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_size(text_px)
            .line_height(relative(1.2))
            .whitespace_nowrap()
            .when(interactive, |this| this.cursor_pointer())
            .when(!interactive, |this| {
                this.cursor_not_allowed()
                    .when(self.disabled, |this| this.opacity(tokens.disabled_opacity))
            })
            .when(self.corners.top_left, |this| this.rounded_tl(radius))
            .when(self.corners.top_right, |this| this.rounded_tr(radius))
            .when(self.corners.bottom_left, |this| this.rounded_bl(radius))
            .when(self.corners.bottom_right, |this| this.rounded_br(radius))
            .when_some(colors.border, |this, border_color| {
                this.border_color(border_color)
                    .when(self.edges.left, |this| this.border_l_1())
                    .when(self.edges.right, |this| this.border_r_1())
                    .when(self.edges.top, |this| this.border_t_1())
                    .when(self.edges.bottom, |this| this.border_b_1())
            })
            .bg(animated_bg)
            .text_color(if self.selected {
                tokens.accent_soft_foreground
            } else {
                colors.fg
            })
            .when(self.selected && colors.border.is_some(), |this| {
                this.border_color(tokens.accent)
            })
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when_some(self.tooltip, |this, tip| {
                let rtl_tip = crate::i18n::rtl_text(tip, gpui_kit::base::LayoutDirection::global(cx).is_rtl());
                this.tooltip(move |window, cx| Tooltip::new(rtl_tip.clone()).build(window, cx))
            });

        let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
        base = base.child(
            h_flex()
                .flex_row_dir(cx)
                .items_center()
                .justify_center()
                .gap_2()
                .when(self.loading, |this| {
                    let spinner_size = match self.size {
                        HeroSize::Lg => HeroSpinnerSize::Md,
                        HeroSize::Sm | HeroSize::Md => HeroSpinnerSize::Sm,
                    };
                    this.child(HeroSpinner::new().current().with_size(spinner_size))
                })
                .when(!self.loading, |this| {
                    this.when_some(self.icon, |this, icon| {
                        this.child(icon.with_size(icon_size).flex_shrink_0())
                    })
                })
                .when_some(self.label, |this, label| {
                    this.child(crate::i18n::rtl_text(label, rtl))
                })
                .children(self.children),
        );

        h_flex()
            .h(height)
            .when(is_icon_only, |this| this.w(height))
            .items_center()
            .justify_center()
            .when(self.full_width, |this| this.w_full())
            .refine_style(&self.style)
            .child(base)
    }
}

/// HeroUI v3 `ButtonGroup` — joins related buttons along an axis with shared outer pill corners.
#[derive(IntoElement)]
#[allow(dead_code)]
pub struct HeroButtonGroup {
    id: ElementId,
    style: StyleRefinement,
    children: Vec<HeroButton>,
    variant: Option<HeroButtonVariant>,
    size: Option<HeroSize>,
    layout: Axis,
    full_width: bool,
    disabled: bool,
    on_click: Option<Rc<dyn Fn(&Vec<usize>, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroButtonGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            children: Vec::new(),
            variant: None,
            size: None,
            layout: Axis::Horizontal,
            full_width: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: HeroButtonVariant) -> Self {
        self.variant = Some(variant);
        self
    }

    pub fn outline(self) -> Self {
        self.variant(HeroButtonVariant::Outline)
    }

    pub fn with_size(mut self, size: HeroSize) -> Self {
        self.size = Some(size);
        self
    }

    pub fn sm(self) -> Self {
        self.with_size(HeroSize::Sm)
    }

    pub fn layout(mut self, layout: Axis) -> Self {
        self.layout = layout;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn child(mut self, button: HeroButton) -> Self {
        self.children.push(button);
        self
    }

    pub fn children(mut self, buttons: impl IntoIterator<Item = HeroButton>) -> Self {
        self.children.extend(buttons);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&Vec<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroButtonGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let len = self.children.len();
        let vertical = self.layout == Axis::Vertical;
        let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
        let on_click = self.on_click;

        div()
            .id(self.id)
            .flex()
            .items_center()
            .when(vertical, |this| this.flex_col())
            .when(!vertical, |this| this.flex_row_dir(cx))
            .when(self.full_width, |this| this.w_full())
            .refine_style(&self.style)
            .children(self.children.into_iter().enumerate().map(|(ix, mut btn)| {
                if let Some(variant) = self.variant {
                    btn = btn.variant(variant);
                }
                if let Some(size) = self.size {
                    btn = btn.with_size(size);
                }
                if self.disabled {
                    btn = btn.disabled(true);
                }
                if len > 1 {
                    let (corners, edges) = if vertical {
                        if ix == 0 {
                            (
                                Corners {
                                    top_left: true,
                                    top_right: true,
                                    bottom_left: false,
                                    bottom_right: false,
                                },
                                Edges::all(true),
                            )
                        } else if ix + 1 == len {
                            (
                                Corners {
                                    top_left: false,
                                    top_right: false,
                                    bottom_left: true,
                                    bottom_right: true,
                                },
                                Edges {
                                    top: false,
                                    left: true,
                                    right: true,
                                    bottom: true,
                                },
                            )
                        } else {
                            (
                                Corners {
                                    top_left: false,
                                    top_right: false,
                                    bottom_left: false,
                                    bottom_right: false,
                                },
                                Edges {
                                    top: false,
                                    left: true,
                                    right: true,
                                    bottom: true,
                                },
                            )
                        }
                    } else {
                        let is_left_cap = (!rtl && ix == 0) || (rtl && ix + 1 == len);
                        let is_right_cap = (!rtl && ix + 1 == len) || (rtl && ix == 0);
                        let corners = Corners {
                            top_left: is_left_cap,
                            bottom_left: is_left_cap,
                            top_right: is_right_cap,
                            bottom_right: is_right_cap,
                        };
                        let edges = Edges {
                            left: is_left_cap,
                            right: true,
                            top: true,
                            bottom: true,
                        };
                        (corners, edges)
                    };
                    btn = btn.border_corners(corners).border_edges(edges);
                }
                if let Some(ref handler) = on_click {
                    let handler = handler.clone();
                    btn = btn.on_click(move |_, window, cx| {
                        handler(&vec![ix], window, cx);
                    });
                }
                btn
            }))
    }
}
