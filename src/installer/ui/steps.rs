use super::*;

impl InstallerView {
    pub(super) fn render_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let rtl = self.is_rtl();

        let body = match self.step {
            WizardStep::Welcome => self.render_welcome(cx).into_any_element(),
            WizardStep::Options => self.render_options(cx).into_any_element(),
            WizardStep::Installing => self.render_progress(false, window, cx).into_any_element(),
            WizardStep::Done => self.render_done(false, cx).into_any_element(),
            WizardStep::UninstallConfirm => self.render_uninstall_confirm(cx).into_any_element(),
            WizardStep::Uninstalling => self.render_progress(true, window, cx).into_any_element(),
            WizardStep::UninstallDone => self.render_done(true, cx).into_any_element(),
        };

        let centered_body = h_flex()
            .w_full()
            .justify_center()
            .child(div().w_full().max_w(px(560.)).child(body));

        let animated_body = if cx.reduce_motion() {
            centered_body.into_any_element()
        } else {
            div()
                .w_full()
                .child(centered_body)
                .with_animation(
                    SharedString::from(format!("inst-step-{}", self.step.key())),
                    Animation::new(Duration::from_millis(200))
                        .with_easing(HeroMotion::ease_out_fluid_fn()),
                    |this, t| this.opacity(t).mt(px((1.0 - t) * 6.0)),
                )
                .into_any_element()
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(Self::stage_bg(&hero))
            .justify_between()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("inst-body-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.body_scroll)
                            .px_8()
                            .py_5()
                            .child(animated_body),
                    )
                    .child(
                        HeroScrollShadow::vertical(&self.body_scroll)
                            .size(px(28.))
                            .alpha_mask(true),
                    )
                    .child(
                        Scrollbar::vertical(&self.body_scroll)
                            .id(("inst-body-scrollbar", self.step.index()))
                            .placement(if rtl {
                                ScrollbarPlacement::BottomLeft
                            } else {
                                ScrollbarPlacement::BottomRight
                            }),
                    ),
            )
            .child(self.render_footer(cx))
    }

    fn render_welcome(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let rtl = self.is_rtl();

        v_flex()
            .w_full()
            .pt_4()
            .gap_5()
            .child(
                v_flex()
                    .gap_4()
                    .when_some(self.brand_icon.clone(), |this, icon| {
                        this.child(
                            h_flex().flex_row_dir(cx).child(
                                img(icon)
                                    .size(px(52.))
                                    .object_fit(ObjectFit::Contain)
                                    .flex_shrink_0(),
                            ),
                        )
                    })
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_baseline()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_semibold()
                                            .text_color(hero.foreground)
                                            .text_start(cx)
                                            .child(s.inst_welcome_heading),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(muted)
                                            .child(format!("v{APP_VERSION}")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .line_height(relative(1.5))
                                    .text_start(cx)
                                    .child(s.inst_welcome_subtitle),
                            ),
                    ),
            )
            .when_some(self.existing.as_ref(), |this, ex| {
                let detail = format!(
                    "{} · {}",
                    ex.version
                        .as_deref()
                        .map(|v| format!("v{v}"))
                        .unwrap_or_else(|| format!("v{APP_VERSION}")),
                    ex.install_dir.display()
                );
                this.child(
                    HeroAlert::accent("inst-existing-alert", detail)
                        .title(s.inst_existing_detected)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl)
                        .action(
                            HeroButton::new("inst-goto-uninstall")
                                .danger_soft()
                                .sm()
                                .icon(IconName::Trash)
                                .label(s.inst_uninstall)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.switch_to_uninstall(cx);
                                })),
                        ),
                )
            })
            .child(HeroSeparator::horizontal().bg(Self::hairline(&hero)))
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                crate::heroui::HeroCheckbox::new("inst-accept-license")
                                    .checked(self.license_accepted)
                                    .label(s.inst_accept_license)
                                    .on_change(cx.listener(|this, checked, _, cx| {
                                        this.license_accepted = *checked;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                HeroButton::new("inst-toggle-license")
                                    .ghost()
                                    .sm()
                                    .label(if self.show_license {
                                        s.inst_hide_license
                                    } else {
                                        s.inst_view_license
                                    })
                                    .icon(if self.show_license {
                                        IconName::ChevronUp
                                    } else {
                                        IconName::ChevronDown
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_license = !this.show_license;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(self.show_license, |this| {
                        this.child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(210.))
                                .rounded(hero.radius.xl)
                                .bg(hero.surface.opacity(alpha))
                                .border_1()
                                .border_color(Self::hairline(&hero))
                                .when(!hero.is_dark, |this| this.shadow(hero.surface_shadow()))
                                .child(
                                    div()
                                        .id("inst-license-scroll")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.license_scroll)
                                        .p_4()
                                        .text_xs()
                                        .text_color(muted)
                                        .line_height(relative(1.5))
                                        .child(LICENSE_TEXT),
                                )
                                .child(
                                    HeroScrollShadow::vertical(&self.license_scroll)
                                        .size(px(18.))
                                        .alpha_mask(true),
                                )
                                .child(
                                    Scrollbar::vertical(&self.license_scroll)
                                        .id("inst-license-scrollbar")
                                        .placement(if rtl {
                                            ScrollbarPlacement::BottomLeft
                                        } else {
                                            ScrollbarPlacement::BottomRight
                                        }),
                                ),
                        )
                    }),
            )
    }

    fn render_scope_card(
        &self,
        id: &'static str,
        scope: InstallScope,
        title: &'static str,
        desc: &'static str,
        tag: &'static str,
        is_admin_tag: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let selected = self.opts.scope == scope;
        let alpha = self.card_alpha(cx);
        let bg = if selected {
            if hero.is_dark {
                hero.accent_soft.opacity(0.32)
            } else {
                hero.surface.opacity(alpha)
            }
        } else {
            hero.surface.opacity(alpha)
        };
        let border = if selected {
            hero.accent
        } else {
            hero.border.opacity(0.85)
        };
        let tag_fg = if is_admin_tag {
            hero.warning_soft_foreground
        } else {
            hero.accent_soft_foreground
        };

        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .p_4()
            .rounded(hero.radius.xl)
            .bg(bg)
            .border_1()
            .border_color(border)
            .when(!hero.is_dark, |this| this.shadow(hero.surface_shadow()))
            .cursor_pointer()
            .hover(|s| s.border_color(hero.accent.opacity(0.85)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.select_scope(scope, window, cx);
            }))
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(hero.foreground)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(tag_fg)
                                            .child(tag),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(16.))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .border_1()
                                    .border_color(if selected {
                                        hero.accent
                                    } else {
                                        hero.border_tertiary
                                    })
                                    .bg(if selected {
                                        hero.accent
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(selected, |this| {
                                        this.child(
                                            div()
                                                .size(px(6.))
                                                .rounded_full()
                                                .bg(hero.accent_foreground),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .line_height(relative(1.4))
                            .text_start(cx)
                            .child(desc),
                    ),
            )
    }

    fn render_options(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let dir_err_text = self.dir_error.map(|e| match e {
            DirError::Empty => s.inst_err_dir_empty,
            DirError::Invalid => s.inst_err_dir_invalid,
            DirError::NotEnoughSpace => s.inst_err_space,
        });
        let space_line = match self.available_bytes {
            Some(avail) => format!(
                "{}: {}  ·  {}: {}",
                s.inst_space_required,
                format_bytes(self.required_bytes),
                s.inst_space_available,
                format_bytes(avail)
            ),
            None => format!(
                "{}: {}",
                s.inst_space_required,
                format_bytes(self.required_bytes)
            ),
        };

        v_flex()
            .w_full()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_semibold()
                    .text_color(hero.foreground)
                    .text_start(cx)
                    .child(s.inst_step_options),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted)
                            .text_start(cx)
                            .child(s.inst_scope_title),
                    )
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .w_full()
                            .gap_3()
                            .child(self.render_scope_card(
                                "scope-user",
                                InstallScope::CurrentUser,
                                s.inst_scope_user,
                                s.inst_scope_user_desc,
                                s.inst_recommended,
                                false,
                                cx,
                            ))
                            .child(self.render_scope_card(
                                "scope-all",
                                InstallScope::AllUsers,
                                s.inst_scope_all,
                                s.inst_scope_all_desc,
                                s.inst_admin_badge,
                                true,
                                cx,
                            )),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted)
                            .text_start(cx)
                            .child(s.inst_dir_title),
                    )
                    .child(
                        HeroCard::new()
                            .compact(true)
                            .surface_opacity(alpha)
                            .rounded(hero.radius.xl)
                            .row(
                                v_flex()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .flex_row_dir(cx)
                                            .w_full()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        Input::new(&self.dir_input)
                                                            .with_size(Size::Small),
                                                    ),
                                            )
                                            .child(
                                                HeroButton::new("inst-browse-dir")
                                                    .secondary()
                                                    .sm()
                                                    .loading(self.browsing_folder)
                                                    .icon(IconName::FolderOpen)
                                                    .label(s.inst_browse)
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.browse_folder(window, cx);
                                                    })),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_row_dir(cx)
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                h_flex()
                                                    .flex_row_dir(cx)
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        Icon::new(IconName::HardDrive)
                                                            .with_size(Size::XSmall)
                                                            .text_color(
                                                                if self.dir_error
                                                                    == Some(DirError::NotEnoughSpace)
                                                                {
                                                                    hero.danger
                                                                } else {
                                                                    muted
                                                                },
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(
                                                                if self.dir_error
                                                                    == Some(DirError::NotEnoughSpace)
                                                                {
                                                                    hero.danger
                                                                } else {
                                                                    muted
                                                                },
                                                            )
                                                            .child(space_line),
                                                    ),
                                            )
                                            .when(self.dir_customized, |this| {
                                                this.child(
                                                    HeroButton::new("inst-reset-dir")
                                                        .ghost()
                                                        .sm()
                                                        .icon(IconName::RotateCcw)
                                                        .label(s.inst_reset_dir)
                                                        .on_click(cx.listener(
                                                            |this, _, window, cx| {
                                                                this.reset_dir(window, cx);
                                                            },
                                                        )),
                                                )
                                            }),
                                    )
                                    .when_some(dir_err_text, |this, msg| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(hero.danger)
                                                .text_start(cx)
                                                .child(msg),
                                        )
                                    }),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted)
                            .text_start(cx)
                            .child(s.inst_options_title),
                    )
                    .child(
                        HeroCard::new()
                            .compact(true)
                            .surface_opacity(alpha)
                            .rounded(hero.radius.xl)
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-hook")
                                    .checked(self.opts.register_hook)
                                    .label(s.inst_opt_hook)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.register_hook = *v;
                                        cx.notify();
                                    })),
                            )
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-start-menu")
                                    .checked(self.opts.start_menu_shortcut)
                                    .label(s.inst_opt_start_menu)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.start_menu_shortcut = *v;
                                        cx.notify();
                                    })),
                            )
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-desktop")
                                    .checked(self.opts.desktop_shortcut)
                                    .label(s.inst_opt_desktop)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.desktop_shortcut = *v;
                                        cx.notify();
                                    })),
                            )
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-startup")
                                    .checked(self.opts.auto_startup)
                                    .label(s.inst_opt_startup)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.auto_startup = *v;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when_some(self.error_message.as_ref(), |this, err| {
                this.child(
                    HeroAlert::danger("inst-opt-err", err.clone())
                        .title(s.inst_failed_title)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl),
                )
            })
    }

    fn render_progress(
        &self,
        uninstalling: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let smooth_progress = transition(
            if uninstalling {
                "inst-progress-uninstall"
            } else {
                "inst-progress-install"
            },
            self.progress,
            HeroMotion::fluid(220),
            window,
            cx,
        );
        let pct = (self.progress * 100.0).round().clamp(0.0, 100.0);

        let mut tasks = if uninstalling {
            vec![TaskKey::Stop, TaskKey::RemoveReg, TaskKey::RemoveFiles]
        } else {
            let mut list = vec![TaskKey::Stop, TaskKey::Copy];
            if self.opts.start_menu_shortcut || self.opts.desktop_shortcut {
                list.push(TaskKey::Shortcuts);
            }
            list.push(TaskKey::Registry);
            if self.opts.register_hook {
                list.push(TaskKey::Hook);
            }
            list
        };
        if uninstalling && self.opts.remove_data {
            tasks.push(TaskKey::RemoveData);
        }

        v_flex()
            .w_full()
            .gap_5()
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .items_baseline()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .text_color(hero.foreground)
                            .child(if uninstalling {
                                s.inst_uninstalling_title
                            } else {
                                s.inst_installing_title
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(if self.error_message.is_some() {
                                hero.danger
                            } else {
                                muted
                            })
                            .child(format!("{pct:.0}%")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(hero.fill)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(if self.error_message.is_some() {
                                hero.danger
                            } else {
                                hero.accent
                            })
                            .w(relative(smooth_progress.clamp(0.02, 1.0))),
                    ),
            )
            .child(
                HeroCard::new()
                    .compact(true)
                    .surface_opacity(alpha)
                    .rounded(hero.radius.xl)
                    .rows(tasks.into_iter().map(|task| {
                        let done = self.completed_tasks.contains(&task);
                        let active = self.active_task == Some(task) && self.error_message.is_none();
                        let icon_el = if done {
                            Icon::new(IconName::CircleCheck)
                                .with_size(Size::Small)
                                .text_color(hero.success)
                                .into_any_element()
                        } else if active {
                            Spinner::new()
                                .with_size(Size::Small)
                                .color(hero.accent)
                                .into_any_element()
                        } else {
                            div()
                                .size(px(14.))
                                .rounded_full()
                                .border_1()
                                .border_color(hero.border)
                                .into_any_element()
                        };

                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .gap_2p5()
                            .child(div().w(px(18.)).flex().justify_center().child(icon_el))
                            .child(
                                div()
                                    .text_sm()
                                    .when(active, |this| this.font_medium())
                                    .text_color(if done || active {
                                        hero.foreground
                                    } else {
                                        muted
                                    })
                                    .child(self.task_label(task)),
                            )
                            .into_any_element()
                    })),
            )
            .when_some(self.error_message.as_ref(), |this, err| {
                this.child(
                    HeroAlert::danger("inst-err-alert", err.clone())
                        .title(s.inst_failed_title)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl),
                )
            })
            .child(
                v_flex()
                    .gap_2()
                    .items_start()
                    .child(
                        HeroButton::new("inst-toggle-details")
                            .ghost()
                            .sm()
                            .icon(if self.show_details {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .label(if self.show_details {
                                s.inst_hide_details
                            } else {
                                s.inst_show_details
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_details = !this.show_details;
                                cx.notify();
                            })),
                    )
                    .when(self.show_details, |this| {
                        this.child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(140.))
                                .rounded(hero.radius.xl)
                                .bg(hero.surface.opacity(alpha))
                                .border_1()
                                .border_color(hero.border.opacity(0.8))
                                .child(
                                    div()
                                        .id("inst-log-scroll")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.log_scroll)
                                        .p_3()
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .font_family(cx.theme().mono_font_family.clone())
                                                .children(self.logs.iter().map(|line| {
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(line.clone())
                                                })),
                                        ),
                                )
                                .child(
                                    HeroScrollShadow::vertical(&self.log_scroll)
                                        .size(px(18.))
                                        .alpha_mask(true),
                                ),
                        )
                    }),
            )
    }

    fn render_uninstall_confirm(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let dir = self
            .existing
            .as_ref()
            .map(|e| e.install_dir.clone())
            .or_else(|| self.opts.custom_dir.clone())
            .unwrap_or_else(|| default_install_dir(self.opts.scope));
        let version = self
            .existing
            .as_ref()
            .and_then(|e| e.version.clone())
            .unwrap_or_else(|| APP_VERSION.to_string());

        v_flex()
            .w_full()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .text_color(hero.foreground)
                            .text_start(cx)
                            .child(s.inst_uninstall_title),
                    ),
            )
            .child(
                HeroAlert::warning("inst-uninstall-warn", s.inst_uninstall_warning)
                    .rounded(hero.radius.xl)
                    .bg(hero.warning_soft.opacity(if hero.is_dark { 0.22 } else { 0.48 }))
                    .border_color(hero.warning.opacity(if hero.is_dark { 0.35 } else { 0.55 })),
            )
            .child(
                HeroDescriptionList::new()
                    .surface_opacity(alpha)
                    .label_width(px(120.))
                    .rounded(hero.radius.xl)
                    .item(s.inst_summary_version, format!("v{version}"))
                    .item(s.inst_summary_scope, self.scope_display())
                    .item(s.inst_summary_folder, dir.to_string_lossy().into_owned()),
            )
            .child(
                HeroCard::new()
                    .compact(true)
                    .surface_opacity(alpha)
                    .rounded(hero.radius.xl)
                    .row(
                        crate::heroui::HeroCheckbox::new("opt-remove-data")
                            .checked(self.opts.remove_data)
                            .label(s.inst_remove_data)
                            .on_change(cx.listener(|this, v, _, cx| {
                                this.opts.remove_data = *v;
                                cx.notify();
                            })),
                    ),
            )
            .when_some(self.error_message.as_ref(), |this, err| {
                this.child(
                    HeroAlert::danger("inst-u-err", err.clone())
                        .title(s.inst_failed_title)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl),
                )
            })
    }

    fn render_done(&self, uninstalled: bool, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let locked_note = if uninstalled {
            self.uninstall_done
                .as_ref()
                .is_some_and(|d| d.dll_locked_pending_restart)
        } else {
            self.install_done
                .as_ref()
                .is_some_and(|d| d.dll_locked_pending_restart)
        };

        v_flex()
            .w_full()
            .gap_5()
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .items_center()
                    .gap_3p5()
                    .child(
                        div()
                            .size(px(44.))
                            .rounded_full()
                            .bg(hero.success_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(
                                Icon::new(IconName::CircleCheck)
                                    .with_size(Size::Large)
                                    .text_color(hero.success_soft_foreground),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xl()
                                    .font_semibold()
                                    .text_color(hero.foreground)
                                    .text_start(cx)
                                    .child(if uninstalled {
                                        s.inst_removed_title
                                    } else {
                                        s.inst_done_title
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .text_start(cx)
                                    .child(if uninstalled {
                                        s.inst_removed_subtitle
                                    } else {
                                        s.inst_done_subtitle
                                    }),
                            ),
                    ),
            )
            .when(locked_note, |this| {
                this.child(
                    HeroAlert::warning("inst-locked-warn", s.inst_dll_locked_note)
                        .rounded(hero.radius.xl)
                        .bg(hero.warning_soft.opacity(if hero.is_dark { 0.22 } else { 0.48 }))
                        .border_color(hero.warning.opacity(if hero.is_dark { 0.35 } else { 0.55 })),
                )
            })
            .when_some(self.install_done.as_ref(), |this, done| {
                this.child(
                    HeroDescriptionList::new()
                        .surface_opacity(alpha)
                        .label_width(px(120.))
                        .rounded(hero.radius.xl)
                        .item(s.inst_summary_version, format!("v{APP_VERSION}"))
                        .item(s.inst_summary_scope, self.scope_display())
                        .item(
                            s.inst_summary_folder,
                            done.install_dir.to_string_lossy().into_owned(),
                        ),
                )
            })
            .child(
                HeroCard::new()
                    .compact(true)
                    .surface_opacity(alpha)
                    .rounded(hero.radius.xl)
                    .when(!uninstalled, |this| {
                        this.row(
                            crate::heroui::HeroCheckbox::new("done-launch")
                                .checked(self.opts.launch_after)
                                .label(s.inst_launch_now)
                                .on_change(cx.listener(|this, v, _, cx| {
                                    this.opts.launch_after = *v;
                                    cx.notify();
                                })),
                        )
                    })
                    .row(
                        crate::heroui::HeroCheckbox::new("done-restart-explorer")
                            .checked(self.opts.restart_explorer)
                            .label(s.inst_restart_explorer)
                            .description(s.inst_restart_explorer_hint)
                            .on_change(cx.listener(|this, v, _, cx| {
                                this.opts.restart_explorer = *v;
                                cx.notify();
                            })),
                    ),
            )
    }

}
