use super::*;

impl InstallerView {
    pub(super) fn card_alpha(&self, cx: &Context<Self>) -> f32 {
        if cx.theme().is_dark() { 0.78 } else { 0.98 }
    }

    pub(super) fn stage_bg(hero: &HeroTokens) -> Hsla {
        hero.background
            .opacity(if hero.is_dark { 0.84 } else { 0.93 })
    }

    fn sidebar_bg(hero: &HeroTokens) -> Hsla {
        if hero.is_dark {
            hero.background.opacity(0.76)
        } else {
            hero.surface_secondary.opacity(0.88)
        }
    }

    fn titlebar_bg(hero: &HeroTokens) -> Hsla {
        hero.background
            .opacity(if hero.is_dark { 0.80 } else { 0.90 })
    }

    pub(super) fn muted_fg(hero: &HeroTokens) -> Hsla {
        if hero.is_dark {
            hero.muted
        } else {
            // Darker than raw `hero.muted` so secondary copy stays >= 5.5:1 on translucent Light Acrylic.
            hero.foreground.opacity(0.66)
        }
    }

    pub(super) fn hairline(hero: &HeroTokens) -> Hsla {
        if hero.is_dark {
            hero.border.opacity(0.85)
        } else {
            hero.foreground.opacity(0.11)
        }
    }

    pub(super) fn scope_display(&self) -> &'static str {
        let s = self.language.strings();
        match self.opts.scope {
            InstallScope::CurrentUser => s.inst_scope_user,
            InstallScope::AllUsers => s.inst_scope_all,
        }
    }

    pub(super) fn task_label(&self, task: TaskKey) -> &'static str {
        let s = self.language.strings();
        match task {
            TaskKey::Stop => s.inst_task_stop,
            TaskKey::Copy => s.inst_task_copy,
            TaskKey::Shortcuts => s.inst_task_shortcuts,
            TaskKey::Registry => s.inst_task_registry,
            TaskKey::Hook => s.inst_task_hook,
            TaskKey::RemoveFiles => s.inst_task_remove_files,
            TaskKey::RemoveReg => s.inst_task_remove_reg,
            TaskKey::RemoveData => s.inst_task_remove_data,
        }
    }

    pub(super) fn render_title_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let s = self.language.strings();
        let title = match self.mode {
            InstallMode::Install => s.inst_setup_title,
            InstallMode::Uninstall => s.inst_uninstall_title,
        };

        // Keep TitleBar strictly non-interactive so native Windows HTCAPTION dragging works smoothly.
        TitleBar::new()
            .bg(Self::titlebar_bg(&hero))
            .text_color(hero.foreground)
            .border_b_1()
            .border_color(Self::hairline(&hero))
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(Self::muted_fg(&hero))
                    .child(title),
            )
    }

    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let current_idx = self.step.index();

        let steps: Vec<(&'static str, &'static str)> = match self.mode {
            InstallMode::Install => vec![
                ("step-welcome", s.inst_step_welcome),
                ("step-options", s.inst_step_options),
                ("step-install", s.inst_step_install),
                ("step-done", s.inst_step_done),
            ],
            InstallMode::Uninstall => vec![
                ("step-u-confirm", s.inst_uninstall),
                ("step-u-remove", s.inst_step_remove),
                ("step-u-done", s.inst_step_done),
            ],
        };
        let total = steps.len();

        v_flex()
            .w(px(216.))
            .flex_shrink_0()
            .h_full()
            .bg(Self::sidebar_bg(&hero))
            .border_e(px(1.), cx)
            .border_color(Self::hairline(&hero))
            .px_4()
            .py_5()
            .justify_between()
            .child(
                v_flex()
                    .pt_2()
                    .gap_0()
                    .children(steps.into_iter().enumerate().map(|(ix, (id, label))| {
                        let is_done = ix < current_idx
                            || (ix == total - 1
                                && matches!(
                                    self.step,
                                    WizardStep::Done | WizardStep::UninstallDone
                                ));
                        let is_active = ix == current_idx && !is_done;
                        let is_last = ix + 1 == total;
                        let can_jump_back =
                            self.step == WizardStep::Options && ix == 0 && self.mode == InstallMode::Install;

                        let circle_bg = if is_done {
                            hero.success_soft
                        } else if is_active {
                            hero.accent
                        } else {
                            gpui_kit::transparent_black()
                        };
                        let circle_border = if is_done || is_active {
                            gpui_kit::transparent_black()
                        } else {
                            Self::hairline(&hero)
                        };
                        let circle_fg = if is_done {
                            hero.success_soft_foreground
                        } else if is_active {
                            hero.accent_foreground
                        } else {
                            muted
                        };
                        let label_fg = if is_active {
                            hero.foreground
                        } else if is_done {
                            hero.foreground.opacity(0.85)
                        } else {
                            muted
                        };

                        v_flex()
                            .id(id)
                            .when(can_jump_back, |this| {
                                this.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                                    this.step = WizardStep::Welcome;
                                    this.error_message = None;
                                    cx.notify();
                                }))
                            })
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .size(px(22.))
                                            .rounded_full()
                                            .bg(circle_bg)
                                            .border_1()
                                            .border_color(circle_border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(circle_fg)
                                            .child(if is_done {
                                                Icon::new(IconName::Check)
                                                    .with_size(Size::XSmall)
                                                    .text_color(circle_fg)
                                                    .into_any_element()
                                            } else {
                                                format!("{}", ix + 1).into_any_element()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .when(is_active, |this| this.font_semibold())
                                            .when(!is_active, |this| this.font_normal())
                                            .text_color(label_fg)
                                            .child(label),
                                    ),
                            )
                            .when(!is_last, |this| {
                                this.child(
                                    h_flex().flex_row_dir(cx).h(px(22.)).child(
                                        div()
                                            .w(px(22.))
                                            .flex()
                                            .justify_center()
                                            .py_1()
                                            .child(
                                                div()
                                                    .w(px(1.))
                                                    .h_full()
                                                    .bg(if is_done {
                                                        hero.success.opacity(0.55)
                                                    } else {
                                                        Self::hairline(&hero)
                                                    }),
                                            ),
                                    ),
                                )
                            })
                    })),
            )
            .child(
                v_flex()
                    .gap_2p5()
                    .when(self.elevated, |this| {
                        this.child(
                            HeroChip::new(s.inst_admin_badge)
                                .icon(IconName::Shield)
                                .color(HeroChipColor::Warning)
                                .variant(HeroChipVariant::Soft)
                                .sm(),
                        )
                    })
                    .child(self.render_theme_switcher(cx))
                    .child(HeroSelect::new(&self.language_select).w_full()),
            )
    }

    fn render_theme_switcher(&self, cx: &Context<Self>) -> impl IntoElement {
        let s = self.language.strings();
        HeroTabs::new("inst-theme-tabs")
            .compact(true)
            .full_width(true)
            .child(
                HeroTabItem::new("inst-theme-system", "")
                    .icon(IconName::Monitor)
                    .tooltip(s.theme_system)
                    .selected(self.theme_pref == registry::ThemePreference::System),
            )
            .child(
                HeroTabItem::new("inst-theme-light", "")
                    .icon(IconName::Sun)
                    .tooltip(s.theme_light)
                    .selected(self.theme_pref == registry::ThemePreference::Light),
            )
            .child(
                HeroTabItem::new("inst-theme-dark", "")
                    .icon(IconName::Moon)
                    .tooltip(s.theme_dark)
                    .selected(self.theme_pref == registry::ThemePreference::Dark),
            )
            .on_select(cx.listener(|this, ix, window, cx| {
                let pref = match ix {
                    1 => registry::ThemePreference::Light,
                    2 => registry::ThemePreference::Dark,
                    _ => registry::ThemePreference::System,
                };
                this.set_theme_pref(pref, window, cx);
            }))
    }

    pub(super) fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let needs_uac = self.opts.scope == InstallScope::AllUsers && !self.elevated;
        let next_icon = if self.is_rtl() {
            IconName::ArrowLeft
        } else {
            IconName::ArrowRight
        };
        let back_icon = if self.is_rtl() {
            IconName::ArrowRight
        } else {
            IconName::ArrowLeft
        };

        let left: Vec<_> = match self.step {
            WizardStep::Welcome | WizardStep::UninstallConfirm => vec![
                HeroButton::new("inst-cancel")
                    .ghost()
                    .ms(px(-14.), cx)
                    .label(s.inst_cancel)
                    .on_click(cx.listener(|_, _, _, cx| cx.quit()))
                    .into_any_element(),
            ],
            WizardStep::Options => vec![
                HeroButton::new("inst-back")
                    .outline()
                    .icon(back_icon)
                    .label(s.inst_back)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = WizardStep::Welcome;
                        this.error_message = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            ],
            WizardStep::Installing | WizardStep::Uninstalling => {
                if self.error_message.is_some() {
                    vec![
                        HeroButton::new("inst-err-back")
                            .outline()
                            .icon(back_icon)
                            .label(s.inst_back)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.error_message = None;
                                this.step = if this.mode == InstallMode::Install {
                                    WizardStep::Options
                                } else {
                                    WizardStep::UninstallConfirm
                                };
                                cx.notify();
                            }))
                            .into_any_element(),
                    ]
                } else {
                    vec![]
                }
            }
            WizardStep::Done | WizardStep::UninstallDone => vec![],
        };

        let right: gpui_kit::AnyElement = match self.step {
            WizardStep::Welcome => HeroButton::new("inst-next")
                .variant(if self.license_accepted {
                    crate::heroui::button::HeroButtonVariant::Primary
                } else {
                    crate::heroui::button::HeroButtonVariant::Secondary
                })
                .disabled(!self.license_accepted)
                .icon(next_icon)
                .label(s.inst_next)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.step = WizardStep::Options;
                    cx.notify();
                }))
                .into_any_element(),
            WizardStep::Options => h_flex()
                .flex_row_dir(cx)
                .items_center()
                .gap_3()
                .when(needs_uac, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(s.inst_elevate_hint),
                    )
                })
                .child(
                    HeroButton::new("inst-start")
                        .primary()
                        .disabled(self.dir_error.is_some())
                        .icon(if needs_uac {
                            IconName::Shield
                        } else {
                            IconName::Download
                        })
                        .label(s.inst_install)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_install(window, cx);
                        })),
                )
                .into_any_element(),
            WizardStep::Installing => {
                if self.error_message.is_some() {
                    HeroButton::new("inst-retry")
                        .primary()
                        .icon(IconName::RefreshCw)
                        .label(s.inst_retry)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_install(window, cx);
                        }))
                        .into_any_element()
                } else {
                    HeroButton::new("inst-working")
                        .secondary()
                        .disabled(true)
                        .loading(true)
                        .label(s.inst_step_install)
                        .into_any_element()
                }
            }
            WizardStep::UninstallConfirm => h_flex()
                .flex_row_dir(cx)
                .items_center()
                .gap_3()
                .when(needs_uac, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(s.inst_elevate_hint),
                    )
                })
                .child(
                    HeroButton::new("inst-start-uninstall")
                        .danger()
                        .icon(if needs_uac {
                            IconName::Shield
                        } else {
                            IconName::Trash
                        })
                        .label(s.inst_uninstall)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_uninstall(cx);
                        })),
                )
                .into_any_element(),
            WizardStep::Uninstalling => {
                if self.error_message.is_some() {
                    HeroButton::new("inst-retry-u")
                        .danger()
                        .icon(IconName::RefreshCw)
                        .label(s.inst_retry)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_uninstall(cx);
                        }))
                        .into_any_element()
                } else {
                    HeroButton::new("inst-removing")
                        .secondary()
                        .disabled(true)
                        .loading(true)
                        .label(s.inst_step_remove)
                        .into_any_element()
                }
            }
            WizardStep::Done => HeroButton::new("inst-finish")
                .primary()
                .icon(IconName::Check)
                .label(s.inst_finish)
                .on_click(cx.listener(|this, _, _, cx| this.finish_and_close(cx)))
                .into_any_element(),
            WizardStep::UninstallDone => HeroButton::new("inst-close")
                .primary()
                .label(s.inst_close)
                .on_click(cx.listener(|this, _, _, cx| this.finish_and_close(cx)))
                .into_any_element(),
        };

        h_flex()
            .w_full()
            .justify_center()
            .px_8()
            .py_4()
            .border_t_1()
            .border_color(Self::hairline(&hero))
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .max_w(px(560.))
                    .items_center()
                    .justify_between()
                    .child(h_flex().flex_row_dir(cx).items_center().gap_2().children(left))
                    .child(right),
            )
    }
}
