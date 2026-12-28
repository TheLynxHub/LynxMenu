use std::{rc::Rc, time::Duration};

use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, Size, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::button::{HeroButton, HeroSize};
use super::tokens::{HeroMotion, HeroTokens};

/// Semantic variants matching HeroUI v3 `alert.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroAlertVariant {
    #[default]
    Default,
    Accent,
    Success,
    Warning,
    Danger,
}

impl HeroAlertVariant {
    fn default_icon(self) -> IconName {
        match self {
            Self::Default | Self::Accent => IconName::Info,
            Self::Success => IconName::CircleCheck,
            Self::Warning => IconName::TriangleAlert,
            Self::Danger => IconName::CircleX,
        }
    }

    fn accent_fg(self, tokens: &HeroTokens) -> Hsla {
        match self {
            Self::Default => tokens.foreground,
            Self::Accent => tokens.accent_soft_foreground,
            Self::Success => tokens.success_soft_foreground,
            Self::Warning => tokens.warning_soft_foreground,
            Self::Danger => tokens.danger_soft_foreground,
        }
    }
}

/// Reusable HeroUI v3 `Alert` (`alert.css`):
/// `rounded-3xl`, `--surface`, `--surface-shadow`, colored indicator & title, `text-muted` description.
#[derive(IntoElement)]
pub struct HeroAlert {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroAlertVariant,
    icon: Option<Icon>,
    title: Option<SharedString>,
    description: SharedString,
    surface_opacity: Option<f32>,
    action: Option<AnyElement>,
    on_close: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroAlert {
    pub fn new(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroAlertVariant::Default,
            icon: None,
            title: None,
            description: description.into(),
            surface_opacity: None,
            action: None,
            on_close: None,
        }
    }

    pub fn accent(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Self {
        Self::new(id, description).variant(HeroAlertVariant::Accent)
    }

    pub fn success(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Self {
        Self::new(id, description).variant(HeroAlertVariant::Success)
    }

    pub fn warning(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Self {
        Self::new(id, description).variant(HeroAlertVariant::Warning)
    }

    pub fn danger(id: impl Into<ElementId>, description: impl Into<SharedString>) -> Self {
        Self::new(id, description).variant(HeroAlertVariant::Danger)
    }

    pub fn variant(mut self, variant: HeroAlertVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn surface_opacity(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl Styled for HeroAlert {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl gpui_kit::RenderOnce for HeroAlert {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());
        let indicator_fg = self.variant.accent_fg(&tokens);
        let icon = self
            .icon
            .unwrap_or_else(|| Icon::new(self.variant.default_icon()));
        let mut bg = tokens.surface;
        if let Some(alpha) = self.surface_opacity {
            bg = bg.opacity(alpha);
        }

        let reduce_motion = cx.reduce_motion();
        let enter_id = (self.id.clone(), "hero-alert-enter");
        let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
        let has_title = self.title.is_some();
        let raw_title = self.title;
        let raw_desc = self.description;

        let alert = h_flex()
            .id(self.id)
            .role(Role::Alert)
            .flex_row_dir(cx)
            .w_full()
            .when(has_title, |d| d.items_start())
            .when(!has_title, |d| d.items_center())
            .justify_between()
            .gap_4()
            .rounded(tokens.radius.xxxl) // rounded-3xl (24px)
            .bg(bg)
            .border_1()
            .border_color(tokens.border.opacity(0.65))
            .shadow(tokens.surface_shadow())
            .px_4()
            .py_3()
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .flex_1()
                    .min_w_0()
                    .when(has_title, |d| d.items_start())
                    .when(!has_title, |d| d.items_center())
                    .gap_3()
                    .child(
                        div()
                            .p_1()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon.with_size(Size::Small).text_color(indicator_fg)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .when_some(raw_title, |this, title| {
                                this.child(
                                    div()
                                        .w_full()
                                        .text_sm()
                                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                                        .line_height(relative(1.4))
                                        .text_color(indicator_fg)
                                        .text_start(cx)
                                        .child(crate::i18n::rtl_paragraph(title, rtl)),
                                )
                            })
                            .child(
                                div()
                                    .w_full()
                                    .text_sm()
                                    .line_height(relative(1.4))
                                    .text_color(tokens.muted)
                                    .text_start(cx)
                                    .child(crate::i18n::rtl_paragraph(raw_desc, rtl)),
                            ),
                    ),
            )
            .when_some(self.action, |this, action| {
                this.child(div().flex_shrink_0().self_center().child(action))
            })
            .when_some(self.on_close, |this, on_close| {
                this.child(
                    HeroButton::new("hero-alert-close")
                        .ghost()
                        .with_size(HeroSize::Sm)
                        .icon(IconName::Close)
                        .icon_only()
                        .accessibility_label("Close")
                        .on_click(move |ev, window, cx| on_close(ev, window, cx)),
                )
            })
            .refine_style(&self.style);

        if !reduce_motion {
            alert
                .with_animation(
                    enter_id,
                    Animation::new(Duration::from_millis(200))
                        .with_easing(HeroMotion::ease_out_fluid_fn()),
                    |this, delta| this.opacity(delta).mt(px(4.0 * (1.0 - delta))),
                )
                .into_any_element()
        } else {
            alert.into_any_element()
        }
    }
}
