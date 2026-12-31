use super::*;

/// One-look live health summary for the per-user shell hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SystemHookHealth {
    Active,
    Waiting,
    Mismatch,
    Paused,
    NotInstalled,
}

impl SystemHookHealth {
    pub(super) fn from_state(
        installed: bool,
        enabled: bool,
        registered_path_matches: bool,
        explorer_hook_loaded: bool,
    ) -> Self {
        if !installed {
            Self::NotInstalled
        } else if !registered_path_matches {
            Self::Mismatch
        } else if !enabled {
            Self::Paused
        } else if explorer_hook_loaded {
            Self::Active
        } else {
            Self::Waiting
        }
    }

    pub(super) fn chip_label(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Active => s.tray_active,
            Self::Waiting => s.sys_status_waiting,
            Self::Mismatch => s.sys_status_mismatch,
            Self::Paused => s.tray_paused,
            Self::NotInstalled => s.status_not_installed,
        }
    }

    pub(super) fn chip_color(self) -> HeroChipColor {
        match self {
            Self::Active => HeroChipColor::Success,
            Self::Waiting => HeroChipColor::Accent,
            Self::Mismatch => HeroChipColor::Warning,
            Self::Paused | Self::NotInstalled => HeroChipColor::Default,
        }
    }

    pub(super) fn dot_color(self, hero: &HeroTokens) -> Hsla {
        match self {
            Self::Active => hero.success,
            Self::Waiting => hero.accent,
            Self::Mismatch => hero.warning,
            Self::Paused | Self::NotInstalled => hero.muted,
        }
    }

    pub(super) fn icon_slug(self) -> &'static str {
        match self {
            Self::Active => "monitor-check",
            Self::Mismatch => "danger-circle",
            Self::Waiting | Self::Paused | Self::NotInstalled => "monitor-cog",
        }
    }

    pub(super) fn badge_colors(self, hero: &HeroTokens, is_dark: bool) -> (Hsla, Hsla) {
        match self {
            Self::Active => (hero.success_soft, hero.success_soft_foreground),
            Self::Waiting => (hero.accent_soft, hero.accent),
            Self::Mismatch => (hero.warning_soft, hero.warning_soft_foreground),
            Self::Paused | Self::NotInstalled => (
                hero.default.opacity(if is_dark { 0.55 } else { 0.65 }),
                hero.muted,
            ),
        }
    }

    pub(super) fn diag_summary(self, hook_dll_exists: bool, s: &'static Strings) -> (&'static str, bool) {
        if !hook_dll_exists || self == Self::Mismatch {
            (s.sys_diag_attention, true)
        } else {
            match self {
                Self::Active => (s.sys_diag_healthy, false),
                Self::Waiting => (s.sys_status_waiting, false),
                Self::Paused => (s.tray_paused, false),
                Self::NotInstalled => (s.status_not_installed, false),
                Self::Mismatch => (s.sys_diag_attention, true),
            }
        }
    }
}

pub(super) fn render_system_page(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    match app.system_subpage {
        None => render_system_root(app, window, cx),
        Some(SystemSubPage::Cache) => render_system_cache_subpage(app, cx),
        Some(SystemSubPage::Diagnostics) => render_system_diagnostics_subpage(app, cx),
    }
}

pub(super) fn render_system_alerts(
    app: &LynxMenuApp,
    card_alpha: f32,
    cx: &Context<LynxMenuApp>,
) -> Vec<AnyElement> {
    let s = app.language.strings();
    let diag = &app.diagnostics;
    let mut alerts = Vec::new();

    if app.installed && !diag.registered_path_matches {
        alerts.push(
            HeroAlert::warning("dll-path-mismatch", s.dll_mismatch_body)
                .title(s.dll_mismatch_title)
                .icon(icons::solar_linear_icon("danger-circle"))
                .surface_opacity(card_alpha)
                .action(
                    HeroButton::new("alert-reinstall-hook")
                        .primary()
                        .sm()
                        .icon(icons::solar_linear_icon("bolt"))
                        .label(s.reinstall_hook)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.install_hook(Some(window), cx);
                        })),
                )
                .into_any_element(),
        );
    }

    if app.installed && app.enabled && !diag.explorer_hook_loaded {
        alerts.push(
            HeroAlert::accent("explorer-not-loaded", s.waiting_explorer_body)
                .title(s.waiting_explorer_title)
                .icon(icons::solar_linear_icon("monitor-cog"))
                .surface_opacity(card_alpha)
                .action(
                    HeroButton::new("alert-reattach-explorer")
                        .outline()
                        .sm()
                        .icon(icons::solar_linear_icon("link-minimalistic-2"))
                        .label(s.reattach_explorer)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reattach_explorer(window, cx);
                        })),
                )
                .into_any_element(),
        );
    }

    if let Some(err) = app.hook_error.clone() {
        alerts.push(
            HeroAlert::danger("system-hook-error", err)
                .title(s.action_failed_title)
                .icon(icons::solar_linear_icon("danger-circle"))
                .surface_opacity(card_alpha)
                .on_close(cx.listener(|this, _, _, cx| {
                    this.hook_error = None;
                    cx.notify();
                }))
                .into_any_element(),
        );
    }

    alerts
}

pub(super) fn render_system_root(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let lang = app.language;
    let s = lang.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(cx.theme(), app.window_opacity);
    let diag = &app.diagnostics;
    let health = SystemHookHealth::from_state(
        app.installed,
        app.enabled,
        diag.registered_path_matches,
        diag.explorer_hook_loaded,
    );

    let total_cache_bytes = app.cache_sizes.total_bytes();
    let cache_summary = if total_cache_bytes > 0 {
        format_bytes(total_cache_bytes)
    } else {
        s.cache_empty.to_string()
    };
    let (diag_label, diag_attention) = health.diag_summary(diag.hook_dll_exists, s);
    let log_summary = match diag.debug_log_bytes {
        Some(bytes) if bytes > 0 => lang.fmt_log_size(&format_bytes(bytes)),
        _ => lang.fmt_log_empty(),
    };

    let alerts = render_system_alerts(app, card_alpha, cx);
    let cache_nav = {
        let hero = HeroTokens::for_theme(cx.theme());
        let trailing = div()
            .text_xs()
            .text_color(hero.muted)
            .child(rtl_safe_text(cache_summary, rtl))
            .into_any_element();
        let on_open = cx.listener(|this, _, window, cx| {
            this.select_system_subpage(Some(SystemSubPage::Cache), window, cx);
        });
        nav_setting_row_styled(
            "nav-system-cache",
            SystemSubPage::Cache.solar_icon_slug(),
            false,
            s.card_cache,
            s.sys_cache_nav_desc,
            with_new_dot(
                Some(trailing),
                app.has_new_in_location(NewItemLocation::SystemSub(SystemSubPage::Cache)),
                cx,
            ),
            None,
            true,
            false,
            true,
            on_open,
            window,
            cx,
        )
    };
    let diag_nav = {
        let hero = HeroTokens::for_theme(cx.theme());
        let dot_color = if diag_attention {
            hero.warning
        } else {
            health.dot_color(&hero)
        };
        let label_color = if diag_attention {
            hero.warning_soft_foreground
        } else {
            hero.muted
        };
        let trailing = h_flex()
            .flex_row_dir(cx)
            .items_center()
            .gap_1p5()
            .child(div().size_2().rounded_full().bg(dot_color).flex_shrink_0())
            .child(
                div()
                    .text_xs()
                    .text_color(label_color)
                    .child(crate::i18n::rtl_text(diag_label, rtl)),
            )
            .into_any_element();
        let on_open = cx.listener(|this, _, window, cx| {
            this.select_system_subpage(Some(SystemSubPage::Diagnostics), window, cx);
        });
        nav_setting_row_styled(
            "nav-system-diagnostics",
            SystemSubPage::Diagnostics.solar_icon_slug(),
            false,
            s.section_diagnostics,
            s.sys_diagnostics_nav_desc,
            with_new_dot(
                Some(trailing),
                app.has_new_in_location(NewItemLocation::SystemSub(SystemSubPage::Diagnostics)),
                cx,
            ),
            None,
            false,
            true,
            true,
            on_open,
            window,
            cx,
        )
    };

    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let (badge_bg, badge_fg) = health.badge_colors(&hero, theme.is_dark());
    let status_chip = HeroChip::new(health.chip_label(s))
        .color(health.chip_color())
        .variant(HeroChipVariant::Soft)
        .dot(health.dot_color(&hero))
        .sm();

    let entity_restart = cx.entity().clone();
    let entity_uninstall = cx.entity().clone();
    let entity_reset = cx.entity().clone();

    let hook_status_row = h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_4()
        .when(rtl, |this| this.flex_row_reverse())
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_3()
                .when(rtl, |this| this.flex_row_reverse())
                .child(
                    div()
                        .size(px(34.))
                        .flex_shrink_0()
                        .rounded(hero.radius.lg)
                        .bg(badge_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::solar_linear_icon(health.icon_slug())
                                .size(px(17.))
                                .text_color(badge_fg),
                        ),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .when(rtl, |this| this.items_end().text_right())
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(hero.foreground)
                                .child(crate::i18n::rtl_paragraph(s.per_user_reg_title, rtl)),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(hero.muted)
                                .child(crate::i18n::rtl_paragraph(s.per_user_reg_desc, rtl)),
                        ),
                ),
        )
        .child(status_chip);

    let hook_actions_row = h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap_2()
        .when(rtl, |this| this.flex_row_reverse())
        .child(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .when(rtl, |this| this.flex_row_reverse())
                .when(!app.installed || !diag.registered_path_matches, |this| {
                    this.child(
                        HeroButton::new("install-hook")
                            .primary()
                            .sm()
                            .icon(icons::solar_linear_icon("bolt"))
                            .label(if app.installed {
                                s.reinstall_hook
                            } else {
                                s.install_hook
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.install_hook(Some(window), cx);
                            })),
                    )
                })
                .when(app.installed, |this| {
                    this.child(
                        HeroButton::new("reattach-explorer")
                            .outline()
                            .sm()
                            .icon(icons::solar_linear_icon("link-minimalistic-2"))
                            .label(s.reattach_explorer)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reattach_explorer(window, cx);
                            })),
                    )
                })
                .child(
                    HeroButton::new("restart-explorer")
                        .outline()
                        .sm()
                        .icon(icons::solar_linear_icon("refresh"))
                        .loading(app.restarting_explorer)
                        .label(if app.restarting_explorer {
                            s.restarting_explorer
                        } else {
                            s.restart_explorer_ellipsis
                        })
                        .on_click(move |_, window, cx| {
                            let entity = entity_restart.clone();
                            let focus_entity = entity_restart.clone();
                            HeroAlertDialog::warning(
                                "restart-explorer-dialog",
                                s.restart_explorer_confirm_title,
                                s.restart_explorer_confirm_body,
                            )
                            .icon(icons::solar_linear_icon("refresh"))
                            .cancel_label(s.extra_go_to_cancel)
                            .confirm_label(s.restart_explorer_confirm_ok)
                            .on_confirm(move |window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.restart_explorer(Some(window), cx);
                                });
                            })
                            .on_close(move |window, cx| {
                                focus_entity.update(cx, |this, cx| {
                                    this.focus_handle.focus(window, cx);
                                });
                            })
                            .open(window, cx);
                        }),
                ),
        )
        .when(app.installed, |this| {
            this.child(
                HeroButton::new("uninstall-hook")
                    .danger_soft()
                    .sm()
                    .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                    .label(s.uninstall_hook_ellipsis)
                    .on_click(move |_, window, cx| {
                        let entity = entity_uninstall.clone();
                        let focus_entity = entity_uninstall.clone();
                        HeroAlertDialog::danger(
                            "uninstall-hook-dialog",
                            s.uninstall_confirm_title,
                            s.uninstall_confirm_body,
                        )
                        .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                        .cancel_label(s.extra_go_to_cancel)
                        .confirm_label(s.uninstall_confirm_ok)
                        .on_confirm(move |window, cx| {
                            entity.update(cx, |this, cx| {
                                this.uninstall_hook(Some(window), cx);
                            });
                        })
                        .on_close(move |window, cx| {
                            focus_entity.update(cx, |this, cx| {
                                this.focus_handle.focus(window, cx);
                            });
                        })
                        .open(window, cx);
                    }),
            )
        });

    let shell_hook_card = section_block(
        s.card_shell_hook,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .flush_row(div().w_full().px_4().py_2().child(hook_status_row))
            .flush_row(div().w_full().px_4().py_2().child(hook_actions_row)),
        theme,
        rtl,
    );

    let maintenance_card = section_block(
        s.sys_section_maintenance,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .flush_row(cache_nav)
            .flush_row(diag_nav),
        theme,
        rtl,
    );

    let d = default_cfg();
    let troubleshooting_card = section_block(
        s.card_troubleshooting,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .flush_row(
                div().w_full().px_4().py_2().child(icon_setting_row(
                    "programming",
                    s.trace_logging_title,
                    s.trace_logging_desc,
                    Some(mod_bar_reset(
                        "mod-debug-logging",
                        app.debug_logging != d.debug_logging,
                        s,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_debug_logging(d.debug_logging, cx);
                        }),
                    )),
                    HeroSwitch::new("debug-logging")
                        .checked(app.debug_logging)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_debug_logging(*next, cx);
                        })),
                    theme,
                    rtl,
                )),
            )
            .flush_row(
                div().w_full().px_4().py_2().child(hero_setting_row_owned(
                    icons::solar_linear_icon("document-text"),
                    false,
                    s.hook_log_file_title,
                    log_summary,
                    None,
                    h_flex()
                        .gap_2()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(
                            HeroButton::new("open-debug-log")
                                .outline()
                                .sm()
                                .icon(icons::solar_linear_icon("square-top-down"))
                                .label(s.open_log)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_debug_log(window, cx);
                                })),
                        )
                        .child(
                            HeroButton::new("clear-debug-log")
                                .ghost()
                                .sm()
                                .label(s.clear_log)
                                .disabled(diag.debug_log_bytes.unwrap_or(0) == 0)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_debug_log(window, cx);
                                })),
                        ),
                    theme,
                    rtl,
                )),
            )
            .flush_row(
                div().w_full().px_4().py_2().child(icon_setting_row(
                    "export",
                    s.settings_backup_title,
                    s.settings_backup_desc,
                    None,
                    h_flex()
                        .gap_2()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(
                            HeroButton::new("export-settings")
                                .outline()
                                .sm()
                                .icon(icons::solar_linear_icon("export"))
                                .label(s.export_ellipsis)
                                .disabled(app.settings_io_busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.export_settings(window, cx);
                                })),
                        )
                        .child(
                            HeroButton::new("import-settings")
                                .outline()
                                .sm()
                                .icon(icons::solar_linear_icon("import"))
                                .label(s.import_ellipsis)
                                .disabled(app.settings_io_busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_settings(window, cx);
                                })),
                        ),
                    theme,
                    rtl,
                )),
            )
            .flush_row(
                div().w_full().px_4().py_2().child(icon_setting_row(
                    "undo-left-round",
                    s.reset_prefs_title,
                    s.reset_prefs_desc,
                    None,
                    HeroButton::new("reset-preferences")
                        .outline()
                        .sm()
                        .label(s.reset_ellipsis)
                        .on_click(move |_, window, cx| {
                            let entity = entity_reset.clone();
                            let focus_entity = entity_reset.clone();
                            HeroAlertDialog::danger(
                                "reset-preferences-dialog",
                                s.reset_confirm_title,
                                s.reset_confirm_body,
                            )
                            .icon(icons::solar_linear_icon("undo-left-round"))
                            .cancel_label(s.extra_go_to_cancel)
                            .confirm_label(s.reset_confirm_ok)
                            .on_confirm(move |window, cx| {
                                entity.update(cx, |this, cx| {
                                    this.reset_preferences(window, cx);
                                });
                            })
                            .on_close(move |window, cx| {
                                focus_entity.update(cx, |this, cx| {
                                    this.focus_handle.focus(window, cx);
                                });
                            })
                            .open(window, cx);
                        }),
                    theme,
                    rtl,
                )),
            ),
        theme,
        rtl,
    );

    v_flex()
        .w_full()
        .gap_3()
        .children(alerts)
        .child(shell_hook_card)
        .child(maintenance_card)
        .child(troubleshooting_card)
        .into_any_element()
}

pub(super) fn render_system_cache_subpage(
    app: &LynxMenuApp,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let sel = app.cache_selection;
    let sizes = app.cache_sizes;
    let selected_count = sel.selected_count();
    let all_selected = sel.all();
    let some_selected = selected_count > 0 && !all_selected;
    let total_bytes = sizes.total_bytes();
    let total_label = if total_bytes > 0 {
        format_bytes(total_bytes)
    } else {
        s.cache_empty.to_string()
    };

    let fmt_size = |bytes: u64| {
        if bytes > 0 {
            format_bytes(bytes)
        } else {
            s.cache_empty.to_string()
        }
    };

    #[derive(Clone, Copy)]
    enum CacheKind {
        MenuSnapshots,
        Learned,
        Icons,
        WarmFiles,
        SystemLists,
    }

    let items = [
        (
            CacheKind::MenuSnapshots,
            "cache-menu-snapshots",
            s.cache_menu_snapshots_title,
            s.cache_menu_snapshots_desc,
            sel.menu_snapshots,
            fmt_size(sizes.menu_snapshots),
        ),
        (
            CacheKind::Learned,
            "cache-learned",
            s.cache_learned_title,
            s.cache_learned_desc,
            sel.learned,
            fmt_size(sizes.learned),
        ),
        (
            CacheKind::Icons,
            "cache-icons",
            s.cache_icons_title,
            s.cache_icons_desc,
            sel.icons,
            fmt_size(sizes.icons),
        ),
        (
            CacheKind::WarmFiles,
            "cache-warm-files",
            s.cache_warm_title,
            s.cache_warm_desc,
            sel.warm_files,
            fmt_size(sizes.warm_files),
        ),
        (
            CacheKind::SystemLists,
            "cache-system-lists",
            s.cache_system_lists_title,
            s.cache_system_lists_desc,
            sel.system_lists,
            s.cache_in_memory.to_string(),
        ),
    ];

    let single_selection = |kind: CacheKind| match kind {
        CacheKind::MenuSnapshots => crate::CacheSelection {
            menu_snapshots: true,
            ..Default::default()
        },
        CacheKind::Learned => crate::CacheSelection {
            learned: true,
            ..Default::default()
        },
        CacheKind::Icons => crate::CacheSelection {
            icons: true,
            ..Default::default()
        },
        CacheKind::WarmFiles => crate::CacheSelection {
            warm_files: true,
            ..Default::default()
        },
        CacheKind::SystemLists => crate::CacheSelection {
            system_lists: true,
            ..Default::default()
        },
    };

    let header_row = h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_3()
        .when(rtl, |r| r.flex_row_reverse())
        .child(
            HeroCheckbox::new("cache-select-all")
                .checked(all_selected)
                .indeterminate(some_selected)
                .label(s.cache_select_all)
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.cache_selection.set_all(!all_selected);
                    cx.notify();
                })),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .when(rtl, |r| r.flex_row_reverse())
                .when(selected_count > 0, |r| {
                    r.child(
                        HeroChip::new(format!(
                            "{selected_count}/{}",
                            crate::CacheSelection::TOTAL_KINDS
                        ))
                        .color(HeroChipColor::Accent)
                        .variant(HeroChipVariant::Soft)
                        .sm(),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(hero.muted)
                        .child(rtl_safe_text(total_label, rtl)),
                ),
        );

    let mut card = HeroCard::new()
        .surface_opacity(card_alpha)
        .row(header_row);

    for (kind, id, title, desc, checked, size_label) in items {
        let one_sel = single_selection(kind);
        let clear_tip = format!("{} · {}", s.cache_clear_one, title);
        let row = h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .when(rtl, |r| r.flex_row_reverse())
            .child(
                div().flex_1().min_w_0().child(
                    HeroCheckbox::new(id)
                        .checked(checked)
                        .label(title)
                        .description(desc)
                        .on_change(cx.listener(move |this, next, _, cx| {
                            match kind {
                                CacheKind::MenuSnapshots => {
                                    this.cache_selection.menu_snapshots = *next
                                }
                                CacheKind::Learned => this.cache_selection.learned = *next,
                                CacheKind::Icons => this.cache_selection.icons = *next,
                                CacheKind::WarmFiles => this.cache_selection.warm_files = *next,
                                CacheKind::SystemLists => this.cache_selection.system_lists = *next,
                            }
                            cx.notify();
                        })),
                ),
            )
            .child(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(
                        div()
                            .min_w(px(68.))
                            .text_xs()
                            .text_color(hero.muted)
                            .when(rtl, |d| d.text_left())
                            .when(!rtl, |d| d.text_right())
                            .child(rtl_safe_text(size_label, rtl)),
                    )
                    .child(
                        HeroButton::new(SharedString::from(format!("cache-clear-{id}")))
                            .ghost()
                            .sm()
                            .icon_only()
                            .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                            .accessibility_label(clear_tip.clone())
                            .tooltip(clear_tip)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.clear_caches(one_sel, window, cx);
                            })),
                    ),
            );
        card = card.row(row);
    }

    let footer = h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap_3()
        .when(rtl, |r| r.flex_row_reverse())
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .text_xs()
                .text_color(hero.muted)
                .when(rtl, |d| d.text_right())
                .child(crate::i18n::rtl_paragraph(s.cache_hint, rtl)),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    HeroButton::new("clear-selected-caches")
                        .outline()
                        .sm()
                        .label(s.cache_clear_selected)
                        .disabled(!sel.any())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.clear_caches(sel, window, cx);
                        })),
                )
                .child(
                    HeroButton::new("clear-all-caches")
                        .danger_soft()
                        .sm()
                        .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                        .label(s.cache_clear_all)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.clear_caches(crate::CacheSelection::ALL, window, cx);
                        })),
                ),
        );

    card.footer(footer).into_any_element()
}

pub(super) fn diag_status_value(dot_color: Hsla, text: AnyElement, rtl: bool) -> AnyElement {
    h_flex()
        .w_full()
        .min_w_0()
        .items_center()
        .gap_2()
        .when(rtl, |r| r.flex_row_reverse())
        .child(div().size_2().rounded_full().bg(dot_color).flex_shrink_0())
        .child(div().flex_1().min_w_0().child(text))
        .into_any_element()
}

pub(super) fn render_system_diagnostics_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let lang = app.language;
    let s = lang.strings();
    let rtl = app.is_rtl();
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let diag = &app.diagnostics;

    let dll_path_str = diag.hook_dll_path.display().to_string();
    let (dll_dot, dll_status) = if diag.hook_dll_exists {
        (hero.success, lang.fmt_found_path(&dll_path_str))
    } else {
        (hero.danger, lang.fmt_missing_path(&dll_path_str))
    };
    let (handler_dot, handler_status) = match diag.registered_dll_path.as_deref() {
        Some(path) if diag.registered_path_matches => (hero.success, lang.fmt_registered_path(path)),
        Some(path) => (hero.warning, lang.fmt_mismatch_path(path)),
        None => (hero.muted, s.diag_not_registered.to_string()),
    };
    let (win11_dot, win11_status) = if diag.win11_override_active {
        (hero.accent, s.diag_win11_active)
    } else {
        (hero.muted, s.diag_win11_inactive)
    };
    let (explorer_dot, explorer_status) = if diag.explorer_hook_loaded {
        (hero.success, s.diag_explorer_loaded)
    } else if app.installed && app.enabled {
        (hero.accent, s.diag_explorer_pending)
    } else {
        (hero.muted, s.diag_explorer_not_loaded)
    };

    let alerts = render_system_alerts(app, card_alpha, cx);
    let list = HeroDescriptionList::new()
        .surface_opacity(card_alpha)
        .label_width(rems(10.5).to_pixels(px(16.)))
        .item(
            s.diag_hook_dll,
            diag_status_value(dll_dot, mono_value("diag-dll", dll_status, theme, rtl), rtl),
        )
        .item(
            s.diag_com_handler,
            diag_status_value(
                handler_dot,
                mono_value("diag-handler", handler_status, theme, rtl),
                rtl,
            ),
        )
        .item(
            s.diag_explorer_module,
            diag_status_value(
                explorer_dot,
                div()
                    .w_full()
                    .text_xs()
                    .text_color(hero.foreground)
                    .when(rtl, |d| d.text_right())
                    .child(crate::i18n::rtl_paragraph(explorer_status, rtl))
                    .into_any_element(),
                rtl,
            ),
        )
        .item(
            s.diag_win11_override,
            diag_status_value(
                win11_dot,
                div()
                    .w_full()
                    .text_xs()
                    .text_color(hero.foreground)
                    .when(rtl, |d| d.text_right())
                    .child(crate::i18n::rtl_paragraph(win11_status, rtl))
                    .into_any_element(),
                rtl,
            ),
        )
        .item(
            s.diag_named_pipe,
            mono_value("diag-pipe", diag.pipe_name.to_string(), theme, rtl),
        );

    v_flex()
        .w_full()
        .gap_5()
        .children(alerts)
        .child(list)
        .into_any_element()
}
