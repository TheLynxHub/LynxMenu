use std::rc::Rc;

use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::{ActiveTheme as _, Icon, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    App, ElementId, Hsla, ParentElement as _, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::button::{HeroButton, HeroButtonVariant};
use super::close_button::HeroCloseButton;
use super::tokens::HeroTokens;

/// Semantic status tone matching HeroUI v3 `alert-dialog.css` (`AlertDialog.Icon`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroAlertDialogStatus {
    #[default]
    Default,
    Accent,
    Success,
    Warning,
    Danger,
}

impl HeroAlertDialogStatus {
    pub(super) fn resolve_colors(self, tokens: &HeroTokens) -> (Hsla, Hsla) {
        match self {
            Self::Default => (tokens.default, tokens.foreground),
            Self::Accent => (tokens.accent_soft, tokens.accent_soft_foreground),
            Self::Success => (tokens.success_soft, tokens.success_soft_foreground),
            Self::Warning => (tokens.warning_soft, tokens.warning_soft_foreground),
            Self::Danger => (tokens.danger_soft, tokens.danger_soft_foreground),
        }
    }

    pub(super) const fn default_icon_slug(self) -> &'static str {
        match self {
            Self::Default | Self::Accent => "monitor-cog",
            Self::Success => "check",
            Self::Warning | Self::Danger => "danger-circle",
        }
    }
}

/// Reusable HeroUI v3 `AlertDialog` (`alert-dialog.css`) hosted on `gpui_kit::component::Dialog`.
///
/// Renders a centered `24px`-rounded `--overlay` confirmation dialog with a `40px` semantic
/// status icon badge, top-end `HeroCloseButton`, RTL-safe heading and body paragraphs,
/// Escape dismissal, and HeroUI `tertiary` Cancel + `primary`/`danger` confirm actions.
#[allow(dead_code)]
pub struct HeroAlertDialog {
    id: ElementId,
    status: HeroAlertDialogStatus,
    icon: Option<Icon>,
    heading: SharedString,
    body: SharedString,
    cancel_label: SharedString,
    confirm_label: SharedString,
    dismissable: bool,
    on_confirm: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    on_close: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroAlertDialog {
    pub fn new(
        id: impl Into<ElementId>,
        heading: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            status: HeroAlertDialogStatus::Default,
            icon: None,
            heading: heading.into(),
            body: body.into(),
            cancel_label: SharedString::from("Cancel"),
            confirm_label: SharedString::from("Confirm"),
            dismissable: false,
            on_confirm: None,
            on_close: None,
        }
    }

    pub fn accent(
        id: impl Into<ElementId>,
        heading: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, heading, body).status(HeroAlertDialogStatus::Accent)
    }

    pub fn warning(
        id: impl Into<ElementId>,
        heading: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, heading, body).status(HeroAlertDialogStatus::Warning)
    }

    pub fn danger(
        id: impl Into<ElementId>,
        heading: impl Into<SharedString>,
        body: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, heading, body).status(HeroAlertDialogStatus::Danger)
    }

    pub fn status(mut self, status: HeroAlertDialogStatus) -> Self {
        self.status = status;
        self
    }

    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn cancel_label(mut self, label: impl Into<SharedString>) -> Self {
        self.cancel_label = label.into();
        self
    }

    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn dismissable(mut self, dismissable: bool) -> Self {
        self.dismissable = dismissable;
        self
    }

    pub fn on_confirm(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(handler));
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    pub fn open(self, window: &mut Window, cx: &mut App) -> DialogId {
        let id = self.id;
        let status = self.status;
        let custom_icon = self.icon;
        let heading = self.heading;
        let body = self.body;
        let cancel_label = self.cancel_label;
        let confirm_label = self.confirm_label;
        let dismissable = self.dismissable;
        let on_confirm = self.on_confirm;
        let on_close = self.on_close;

        window.open_dialog(cx, move |dialog, _window, cx| {
            let tokens = HeroTokens::for_theme(cx.theme());
            let rtl = gpui_kit::base::LayoutDirection::global(cx).is_rtl();
            let (icon_bg, icon_fg) = status.resolve_colors(&tokens);
            let icon = custom_icon
                .clone()
                .unwrap_or_else(|| crate::icons::solar_linear_icon(status.default_icon_slug()));
            let confirm_variant = if status == HeroAlertDialogStatus::Danger {
                HeroButtonVariant::Danger
            } else {
                HeroButtonVariant::Primary
            };

            let close_for_x = on_close.clone();
            let close_for_cancel = on_close.clone();
            let close_for_dialog = on_close.clone();
            let confirm_cb = on_confirm.clone();
            let close_for_confirm = on_close.clone();

            let content = v_flex()
                .w_full()
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .justify_between()
                        .items_start()
                        .child(
                            div()
                                .size_10()
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(icon_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon.size(px(20.)).text_color(icon_fg)),
                        )
                        .child(
                            HeroCloseButton::new((id.clone(), "close"))
                                .ghost()
                                .sm()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    if let Some(cb) = close_for_x.as_ref() {
                                        cb(window, cx);
                                    }
                                }),
                        ),
                )
                .child(
                    div()
                        .mt_3()
                        .w_full()
                        .text_base()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .line_height(relative(1.4))
                        .text_color(tokens.foreground)
                        .text_start(cx)
                        .child(crate::i18n::rtl_paragraph(heading.clone(), rtl)),
                )
                .when(!body.is_empty(), |this| {
                    this.child(
                        div()
                            .mt_2()
                            .w_full()
                            .text_sm()
                            .line_height(relative(1.45))
                            .text_color(tokens.muted)
                            .text_start(cx)
                            .child(crate::i18n::rtl_paragraph(body.clone(), rtl)),
                    )
                })
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .mt_5()
                        .pb_1()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .justify_flex_end()
                        .gap_2()
                        .child(
                            HeroButton::new((id.clone(), "cancel"))
                                .tertiary()
                                .md()
                                .label(cancel_label.clone())
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    if let Some(cb) = close_for_cancel.as_ref() {
                                        cb(window, cx);
                                    }
                                }),
                        )
                        .child(
                            HeroButton::new((id.clone(), "confirm"))
                                .variant(confirm_variant)
                                .md()
                                .label(confirm_label.clone())
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    if let Some(cb) = confirm_cb.as_ref() {
                                        cb(window, cx);
                                    }
                                    if let Some(cb) = close_for_confirm.as_ref() {
                                        cb(window, cx);
                                    }
                                }),
                        ),
                );

            dialog
                .centered()
                .w(px(400.))
                .bg(tokens.overlay)
                .rounded(tokens.radius.xxxl)
                .border_color(tokens.border.opacity(0.65))
                .pt_6()
                .pb_5()
                .px_6()
                .close_button(false)
                .overlay_closable(dismissable)
                .keyboard(true)
                .on_close(move |_, window, cx| {
                    if let Some(cb) = close_for_dialog.as_ref() {
                        cb(window, cx);
                    }
                })
                .child(content)
        })
    }
}
