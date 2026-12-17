use std::rc::Rc;

use gpui_kit::base::{
    Checkbox as BaseCheckbox, CheckboxIndicator, CheckboxState, LogicalStyledExt as _, spring,
};
use gpui_kit::component::{
    ActiveTheme as _, IconName, IconNamed as _, StyledExt as _, tooltip::Tooltip, v_flex,
};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative, svg,
};

use super::tokens::HeroTokens;

/// Variant matching HeroUI v3 `checkbox.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroCheckboxVariant {
    #[default]
    Primary,
    Secondary,
}

/// Reusable HeroUI v3 `Checkbox` built on `gpui_kit::base::Checkbox`.
#[derive(IntoElement)]
pub struct HeroCheckbox {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroCheckboxVariant,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    invalid: bool,
    label: Option<SharedString>,
    description: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    tooltip: Option<SharedString>,
    tab_stop: bool,
    tab_index: isize,
    on_change: Option<Rc<dyn Fn(&bool, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroCheckbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroCheckboxVariant::Primary,
            checked: false,
            indeterminate: false,
            disabled: false,
            invalid: false,
            label: None,
            description: None,
            accessibility_label: None,
            tooltip: None,
            tab_stop: true,
            tab_index: 0,
            on_change: None,
        }
    }

    pub fn variant(mut self, variant: HeroCheckboxVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn secondary(self) -> Self {
        self.variant(HeroCheckboxVariant::Secondary)
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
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

    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroCheckbox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroCheckbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled, spring_control) = {
            let theme = cx.theme();
            (
                HeroTokens::for_theme(theme),
                theme.focus_ring,
                theme.motion_tokens().spring_control,
            )
        };

        let state = if self.indeterminate {
            CheckboxState::Indeterminate
        } else if self.checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let filled = state != CheckboxState::Unchecked;

        let focus_handle = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focus_visible =
            focus_handle.is_focused(window) && window.last_input_was_keyboard() && focus_ring_enabled;

        let mark_opacity = spring(
            (self.id.clone(), "hero-checkbox-mark"),
            if filled { 1.0 } else { 0.0 },
            spring_control,
            window,
            cx,
        );

        let unchecked_bg = match self.variant {
            HeroCheckboxVariant::Primary => tokens.field_background,
            HeroCheckboxVariant::Secondary => tokens.default,
        };
        let fill_bg = if self.invalid {
            tokens.danger
        } else {
            tokens.accent
        };
        let fill_hover_bg = if self.invalid {
            tokens.danger_hover
        } else {
            tokens.accent_hover
        };
        let mark_fg = if self.invalid {
            tokens.danger_foreground
        } else {
            tokens.accent_foreground
        };

        let icon_path = match state {
            CheckboxState::Indeterminate => IconName::Minus.path(),
            _ => IconName::Check.path(),
        };

        let accessibility_label = self.accessibility_label.or_else(|| self.label.clone());
        let has_label = self.label.is_some();

        let control_row = BaseCheckbox::new(self.id.clone())
            .group("hero-checkbox")
            .state(state)
            .disabled(self.disabled)
            .tab_stop(self.tab_stop)
            .tab_index(self.tab_index)
            .track_focus(&focus_handle)
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(self.on_change, |this, handler| {
                this.on_change(move |next, _, window, cx| {
                    window.prevent_default();
                    handler(&(next == CheckboxState::Checked), window, cx);
                })
            })
            .h_flex()
            .flex_row_dir(cx)
            .gap_3()
            .items_center()
            .when(!self.disabled, |this| this.cursor_pointer())
            .when(self.disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when_some(self.tooltip, |this, tip| {
                this.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            })
            .child(
                CheckboxIndicator::new()
                    .state(state)
                    .disabled(self.disabled)
                    .relative()
                    .size(px(16.))
                    .flex_shrink_0()
                    .rounded(tokens.radius.md)
                    .when(focus_visible, |this| {
                        this.shadow(tokens.focus_ring_shadows())
                    })
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(tokens.radius.md) // rounded-md (6px)
                            .when(!filled, |this| {
                                this.bg(unchecked_bg)
                                    .when(self.variant == HeroCheckboxVariant::Primary, |this| {
                                        this.shadow(tokens.field_shadow())
                                    })
                                    .when(self.invalid, |this| {
                                        this.border_1().border_color(tokens.danger)
                                    })
                                    .when(!self.invalid && !self.disabled, |this| {
                                        this.group_hover("hero-checkbox", |style| {
                                            style.border_1().border_color(tokens.field_border_hover)
                                        })
                                    })
                            })
                            .when(filled, |this| {
                                this.bg(fill_bg).when(!self.disabled, |this| {
                                    this.group_hover("hero-checkbox", move |style| {
                                        style.bg(fill_hover_bg)
                                    })
                                })
                            })
                            .child(
                                svg()
                                    .size(px(11.))
                                    .text_color(mark_fg)
                                    .when(mark_opacity > 0.01, |this| {
                                        this.path(icon_path).opacity(mark_opacity)
                                    }),
                            ),
                    ),
            )
            .when_some(self.label, |this, label| {
                this.child(
                    div()
                        .min_w_0()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .line_height(relative(1.25))
                        .text_color(tokens.foreground)
                        .child(label),
                )
            });

        v_flex()
            .items_start()
            .gap_1()
            .refine_style(&self.style)
            .child(control_row)
            .when_some(self.description, |this, desc| {
                this.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .when(has_label, |this| this.ps(px(28.), cx)) // ps-7
                        .text_xs()
                        .text_color(tokens.muted)
                        .when(self.disabled, |this| this.opacity(tokens.disabled_opacity))
                        .child(desc),
                )
            })
    }
}
