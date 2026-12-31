use super::*;
use crate::config;

pub(super) fn general_surfaces_summary(
    active: bool,
    taskbar: bool,
    taskbar_apps: bool,
    taskbar_preview: bool,
    notif: bool,
    edit_box: bool,
    explorer_bar: bool,
    rtl: bool,
    s: &'static Strings,
) -> (usize, String) {
    let mut names = Vec::with_capacity(6);
    if taskbar {
        names.push(s.surface_taskbar_title);
    }
    if taskbar_apps {
        names.push(s.surface_taskbar_apps_title);
    }
    if taskbar_preview {
        names.push(s.surface_taskbar_preview_title);
    }
    if notif {
        names.push(s.surface_notif_title);
    }
    if edit_box {
        names.push(s.surface_edit_box_title);
    }
    if explorer_bar {
        names.push(s.surface_explorer_bar_title);
    }
    let enabled_count = names.len();
    let sep = if rtl { "، " } else { ", " };
    let summary = if !active {
        s.additional_surfaces_paused.to_string()
    } else if names.is_empty() {
        s.additional_surfaces_none.to_string()
    } else {
        names.join(sep)
    };
    (enabled_count, summary)
}

pub(super) fn render_general_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let active = app.installed && app.enabled;
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let (enabled_surfaces, surfaces_summary) = general_surfaces_summary(
        active,
        app.taskbar_menus,
        app.taskbar_app_menus,
        app.taskbar_hover_preview,
        app.notification_center_menus,
        app.edit_box_menus,
        app.explorer_bar_menus,
        rtl,
        s,
    );

    let d = default_cfg();
    let sub_surface_row = |icon_slug: &'static str,
                           title: &'static str,
                           desc: &'static str,
                           is_new: bool,
                           bar: HeroModifiedBar,
                           control: AnyElement|
     -> AnyElement {
        h_flex()
            .relative()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .py_2p5()
            .when(rtl, |this| this.flex_row_reverse())
            .when(!active, |this| this.opacity(hero.disabled_opacity))
            .child(bar.edge_offset(px(-10.)))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2p5()
                    .when(rtl, |this| this.flex_row_reverse())
                    .child(
                        icons::solar_linear_icon(icon_slug)
                            .size(px(15.))
                            .flex_shrink_0()
                            .text_color(hero.muted),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .when(rtl, |this| this.items_end().text_right())
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_medium()
                                            .text_color(hero.foreground)
                                            .child(crate::i18n::rtl_text(title, rtl)),
                                    )
                                    .when(is_new, |row| row.child(new_item_chip(s))),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(hero.muted)
                                    .child(crate::i18n::rtl_text(desc, rtl)),
                            ),
                    ),
            )
            .child(h_flex().flex_shrink_0().items_center().child(control))
            .into_any_element()
    };

    let surface_rows = vec![
        sub_surface_row(
            "monitor",
            s.surface_taskbar_title,
            s.replace_taskbar_menu_desc,
            false,
            mod_bar_reset(
                "mod-taskbar-menus",
                app.taskbar_menus != d.taskbar_menus,
                s,
                cx.listener(move |this, _, _, cx| {
                    this.toggle_taskbar_menus(d.taskbar_menus, cx);
                }),
            ),
            HeroSwitch::new("taskbar-menus")
                .sm()
                .checked(app.taskbar_menus)
                .disabled(!active)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_taskbar_menus(*next, cx);
                }))
                .into_any_element(),
        ),
        sub_surface_row(
            "app-window",
            s.surface_taskbar_apps_title,
            s.replace_taskbar_apps_menu_desc,
            app.is_setting_new("taskbar_app_menus"),
            mod_bar_reset(
                "mod-taskbar-app-menus",
                app.taskbar_app_menus != d.taskbar_app_menus,
                s,
                cx.listener(move |this, _, _, cx| {
                    this.toggle_taskbar_app_menus(d.taskbar_app_menus, cx);
                }),
            ),
            HeroSwitch::new("taskbar-app-menus")
                .sm()
                .checked(app.taskbar_app_menus)
                .disabled(!active)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_taskbar_app_menus(*next, cx);
                }))
                .into_any_element(),
        ),
        v_flex()
            .w_full()
            .child(sub_surface_row(
                "gallery-wide",
                s.surface_taskbar_preview_title,
                s.replace_taskbar_preview_desc,
                app.is_setting_new("taskbar_hover_preview"),
                mod_bar_reset(
                    "mod-taskbar-preview",
                    taskbar_preview_modified(app),
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.reset_taskbar_preview(cx);
                    }),
                ),
                HeroSwitch::new("taskbar-hover-preview")
                    .sm()
                    .checked(app.taskbar_hover_preview)
                    .disabled(!active)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_taskbar_hover_preview(*next, cx);
                    }))
                    .into_any_element(),
            ))
            .when(active && app.taskbar_hover_preview, |d_el| {
                let option_row = |title: &'static str, bar: HeroModifiedBar, control: AnyElement| {
                    h_flex()
                        .relative()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap_3()
                        .py_2()
                        .when(rtl, |r| r.flex_row_reverse())
                        .child(bar.edge_offset(px(-12.)))
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(hero.foreground.opacity(0.88))
                                .child(crate::i18n::rtl_text(title, rtl)),
                        )
                        .child(control)
                };
                d_el.child(
                    v_flex()
                        .w_full()
                        .when(!rtl, |p| p.pl(px(26.)))
                        .when(rtl, |p| p.pr(px(26.)))
                        .pb_2p5()
                        .child(
                            v_flex()
                                .w_full()
                                .px_3()
                                .py_0p5()
                                .rounded(hero.radius.xl)
                                .bg(hero.default.opacity(if theme.is_dark() { 0.34 } else { 0.45 }))
                                .border_1()
                                .border_color(hero.separator.opacity(0.50))
                                .child(option_row(
                                    s.preview_layout_title,
                                    mod_bar_reset(
                                        "mod-preview-layout",
                                        app.taskbar_preview_layout != d.taskbar_preview_layout,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_taskbar_preview_layout(
                                                d.taskbar_preview_layout,
                                                cx,
                                            );
                                        }),
                                    ),
                                    HeroToggleButtonGroup::new("preview-layout-group")
                                        .sm()
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-layout-auto",
                                                s.preview_layout_auto,
                                            )
                                            .selected(
                                                app.taskbar_preview_layout
                                                    == config::TaskbarPreviewLayout::Auto,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_layout(
                                                    config::TaskbarPreviewLayout::Auto,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-layout-cards",
                                                s.preview_layout_cards,
                                            )
                                            .selected(
                                                app.taskbar_preview_layout
                                                    == config::TaskbarPreviewLayout::Cards,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_layout(
                                                    config::TaskbarPreviewLayout::Cards,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-layout-list",
                                                s.preview_layout_list,
                                            )
                                            .selected(
                                                app.taskbar_preview_layout
                                                    == config::TaskbarPreviewLayout::List,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_layout(
                                                    config::TaskbarPreviewLayout::List,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .into_any_element(),
                                ))
                                .child(HeroSeparator::horizontal().opacity(0.45))
                                .child(option_row(
                                    s.preview_size_title,
                                    mod_bar_reset(
                                        "mod-preview-size",
                                        app.taskbar_preview_size != d.taskbar_preview_size,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_taskbar_preview_size(
                                                d.taskbar_preview_size,
                                                cx,
                                            );
                                        }),
                                    ),
                                    HeroToggleButtonGroup::new("preview-size-group")
                                        .sm()
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-size-default",
                                                s.preview_size_windows_default,
                                            )
                                            .selected(
                                                app.taskbar_preview_size
                                                    == config::TaskbarPreviewSize::WindowsDefault,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_size(
                                                    config::TaskbarPreviewSize::WindowsDefault,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-size-medium",
                                                s.preview_size_medium,
                                            )
                                            .selected(
                                                app.taskbar_preview_size
                                                    == config::TaskbarPreviewSize::Medium,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_size(
                                                    config::TaskbarPreviewSize::Medium,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-size-large",
                                                s.preview_size_large,
                                            )
                                            .selected(
                                                app.taskbar_preview_size
                                                    == config::TaskbarPreviewSize::Large,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_size(
                                                    config::TaskbarPreviewSize::Large,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-size-xl",
                                                s.preview_size_xl,
                                            )
                                            .selected(
                                                app.taskbar_preview_size
                                                    == config::TaskbarPreviewSize::ExtraLarge,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_size(
                                                    config::TaskbarPreviewSize::ExtraLarge,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .into_any_element(),
                                ))
                                .child(HeroSeparator::horizontal().opacity(0.45))
                                .child(option_row(
                                    s.preview_delay_title,
                                    mod_bar_reset(
                                        "mod-preview-delay",
                                        app.taskbar_preview_delay != d.taskbar_preview_delay,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_taskbar_preview_delay(
                                                d.taskbar_preview_delay,
                                                cx,
                                            );
                                        }),
                                    ),
                                    HeroToggleButtonGroup::new("preview-delay-group")
                                        .sm()
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-delay-fast",
                                                s.preview_delay_fast,
                                            )
                                            .selected(
                                                app.taskbar_preview_delay
                                                    == config::TaskbarPreviewDelay::Fast,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_delay(
                                                    config::TaskbarPreviewDelay::Fast,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-delay-normal",
                                                s.preview_delay_normal,
                                            )
                                            .selected(
                                                app.taskbar_preview_delay
                                                    == config::TaskbarPreviewDelay::Normal,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_delay(
                                                    config::TaskbarPreviewDelay::Normal,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .item(
                                            HeroToggleButton::new(
                                                "prev-delay-slow",
                                                s.preview_delay_slow,
                                            )
                                            .selected(
                                                app.taskbar_preview_delay
                                                    == config::TaskbarPreviewDelay::Slow,
                                            )
                                            .on_select(cx.listener(|this, _, _, cx| {
                                                this.set_taskbar_preview_delay(
                                                    config::TaskbarPreviewDelay::Slow,
                                                    cx,
                                                );
                                            })),
                                        )
                                        .into_any_element(),
                                ))
                                .child(HeroSeparator::horizontal().opacity(0.45))
                                .child(option_row(
                                    s.preview_media_title,
                                    mod_bar_reset(
                                        "mod-preview-media",
                                        app.taskbar_preview_media != d.taskbar_preview_media,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.toggle_taskbar_preview_media(
                                                d.taskbar_preview_media,
                                                cx,
                                            );
                                        }),
                                    ),
                                    HeroSwitch::new("taskbar-preview-media")
                                        .sm()
                                        .checked(app.taskbar_preview_media)
                                        .on_change(cx.listener(|this, next, _, cx| {
                                            this.toggle_taskbar_preview_media(*next, cx);
                                        }))
                                        .into_any_element(),
                                ))
                                .child(HeroSeparator::horizontal().opacity(0.45))
                                .child(option_row(
                                    s.preview_pin_button_title,
                                    mod_bar_reset(
                                        "mod-preview-pin",
                                        app.taskbar_preview_pin_button != d.taskbar_preview_pin_button,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.toggle_taskbar_preview_pin_button(
                                                d.taskbar_preview_pin_button,
                                                cx,
                                            );
                                        }),
                                    ),
                                    HeroSwitch::new("taskbar-preview-pin")
                                        .sm()
                                        .checked(app.taskbar_preview_pin_button)
                                        .on_change(cx.listener(|this, next, _, cx| {
                                            this.toggle_taskbar_preview_pin_button(*next, cx);
                                        }))
                                        .into_any_element(),
                                ))
                                .child(HeroSeparator::horizontal().opacity(0.45))
                                .child(option_row(
                                    s.preview_animate_title,
                                    mod_bar_reset(
                                        "mod-preview-animate",
                                        app.taskbar_preview_animate != d.taskbar_preview_animate,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.toggle_taskbar_preview_animate(
                                                d.taskbar_preview_animate,
                                                cx,
                                            );
                                        }),
                                    ),
                                    HeroSwitch::new("taskbar-preview-animate")
                                        .sm()
                                        .checked(app.taskbar_preview_animate)
                                        .on_change(cx.listener(|this, next, _, cx| {
                                            this.toggle_taskbar_preview_animate(*next, cx);
                                        }))
                                        .into_any_element(),
                                )),
                        ),
                )
            })
            .into_any_element(),
        sub_surface_row(
            "bell",
            s.surface_notif_title,
            s.replace_notif_menu_desc,
            false,
            mod_bar_reset(
                "mod-notif-menus",
                app.notification_center_menus != d.notification_center_menus,
                s,
                cx.listener(move |this, _, _, cx| {
                    this.toggle_notification_center_menus(d.notification_center_menus, cx);
                }),
            ),
            HeroSwitch::new("notification-center-menus")
                .sm()
                .checked(app.notification_center_menus)
                .disabled(!active)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_notification_center_menus(*next, cx);
                }))
                .into_any_element(),
        ),
        sub_surface_row(
            "text-field-focus",
            s.surface_edit_box_title,
            s.replace_edit_box_menu_desc,
            false,
            mod_bar_reset(
                "mod-edit-box-menus",
                app.edit_box_menus != d.edit_box_menus,
                s,
                cx.listener(move |this, _, _, cx| {
                    this.toggle_edit_box_menus(d.edit_box_menus, cx);
                }),
            ),
            HeroSwitch::new("edit-box-menus")
                .sm()
                .checked(app.edit_box_menus)
                .disabled(!active)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_edit_box_menus(*next, cx);
                }))
                .into_any_element(),
        ),
        sub_surface_row(
            "window-frame",
            s.surface_explorer_bar_title,
            s.replace_explorer_bar_menu_desc,
            false,
            mod_bar_reset(
                "mod-explorer-bar-menus",
                app.explorer_bar_menus != d.explorer_bar_menus,
                s,
                cx.listener(move |this, _, _, cx| {
                    this.toggle_explorer_bar_menus(d.explorer_bar_menus, cx);
                }),
            ),
            HeroSwitch::new("explorer-bar-menus")
                .sm()
                .checked(app.explorer_bar_menus)
                .disabled(!active)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_explorer_bar_menus(*next, cx);
                }))
                .into_any_element(),
        ),
    ];

    let surfaces_panel = v_flex()
        .w_full()
        .when(!rtl, |d| d.pl(px(62.)).pr_4())
        .when(rtl, |d| d.pr(px(62.)).pl_4())
        .pb_2()
        .children(surface_rows.into_iter().enumerate().map(|(ix, row)| {
            v_flex()
                .w_full()
                .when(ix > 0, |this| {
                    this.child(HeroSeparator::horizontal().opacity(0.6))
                })
                .child(row)
        }));

    let context_menu_card = HeroCard::new()
        .surface_opacity(card_alpha)
        .row(
            hero_setting_row(
                icons::solar_ui_icon("cursor", active),
                active,
                s.replace_win11_menu_title,
                if app.installed {
                    s.replace_win11_menu_desc_installed
                } else {
                    s.replace_win11_menu_desc_uninstalled
                },
                None,
                HeroSwitch::new("enable-lynxmenu")
                    .checked(app.enabled)
                    .disabled(!app.installed)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_enabled(*next, cx);
                    })),
                theme,
                rtl,
            ),
        )
        .flush_row(
            HeroDisclosure::new("general-additional-surfaces")
                .expanded(app.general_surfaces_expanded)
                .accessibility_label(s.additional_surfaces_title)
                .trailing_meta(format!("{enabled_surfaces} / 6"))
                .edge_indicator(mod_bar_reset(
                    "mod-general-surfaces",
                    general_surfaces_modified(app),
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.reset_general_surfaces(cx);
                    }),
                ))
                .rounded_bottom(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
                .on_toggle(cx.listener(|this, next, _, cx| {
                    this.toggle_general_surfaces_expanded(*next, cx);
                }))
                .trigger(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(setting_icon_badge(
                            icons::solar_linear_icon("layers-minimalistic"),
                            false,
                            theme,
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(
                                    h_flex()
                                        .flex_row_dir(cx)
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_medium()
                                                .text_color(hero.foreground)
                                                .child(crate::i18n::rtl_text(
                                                    s.additional_surfaces_title,
                                                    rtl,
                                                )),
                                        )
                                        .when(
                                            !app.general_surfaces_expanded
                                                && app.has_new_in_location(
                                                    NewItemLocation::GeneralSurfaces,
                                                ),
                                            |row| row.child(new_item_dot()),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .line_height(relative(1.45))
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_text(surfaces_summary, rtl)),
                                ),
                        ),
                )
                .content(surfaces_panel),
        );

    let edit_mode_section = section_block_mod(
        s.show_edit_button_title,
        Some(mod_inline_reset(
            "mod-edit-button-mode",
            app.edit_button_mode != d.edit_button_mode,
            s,
            cx.listener(move |this, _, _, cx| {
                this.set_edit_button_mode(d.edit_button_mode, cx);
            }),
        )),
        HeroRadioGroup::new("edit-button-mode")
            .columns(2)
            .child(
                HeroRadioCard::new("edit-hold-ctrl", s.edit_mode_hold_ctrl)
                    .description(s.edit_mode_hold_ctrl_desc)
                    .selected(app.edit_button_mode == crate::config::EditButtonMode::HoldCtrl)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_edit_button_mode(crate::config::EditButtonMode::HoldCtrl, cx);
                    })),
            )
            .child(
                HeroRadioCard::new("edit-always", s.edit_mode_always)
                    .description(s.edit_mode_always_desc)
                    .selected(app.edit_button_mode == crate::config::EditButtonMode::Always)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_edit_button_mode(crate::config::EditButtonMode::Always, cx);
                    })),
            )
            .child(
                HeroRadioCard::new("edit-hotkey", s.edit_mode_hotkey)
                    .description(s.edit_mode_hotkey_desc)
                    .selected(app.edit_button_mode == crate::config::EditButtonMode::HotkeyOnly)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_edit_button_mode(crate::config::EditButtonMode::HotkeyOnly, cx);
                    })),
            )
            .child(
                HeroRadioCard::new("edit-disabled", s.edit_mode_disabled)
                    .description(s.edit_mode_disabled_desc)
                    .selected(app.edit_button_mode == crate::config::EditButtonMode::Disabled)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_edit_button_mode(crate::config::EditButtonMode::Disabled, cx);
                    })),
            ),
        theme,
        rtl,
    );

    v_flex()
        .w_full()
        .gap_5()
        .when(!app.installed, |this| {
            this.child(
                HeroAlert::warning("hook-not-installed", s.hook_not_installed_body)
                    .title(s.hook_not_installed_title)
                    .surface_opacity(card_alpha)
                    .action(
                        HeroButton::new("general-install-hook")
                            .primary()
                            .sm()
                            .icon(IconName::PlugZap)
                            .label(s.install_hook)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.install_hook(Some(window), cx);
                            })),
                    ),
            )
        })
        .when_some(app.hook_error.clone(), |this, err| {
            this.child(
                HeroAlert::danger("general-hook-error", err)
                    .title(s.action_failed_title)
                    .surface_opacity(card_alpha)
                    .on_close(cx.listener(|this, _, _, cx| {
                        this.hook_error = None;
                        cx.notify();
                    })),
            )
        })
        .child(section_block(
            s.card_context_menu,
            context_menu_card,
            theme,
            rtl,
        ))
        .child(edit_mode_section)
        .child(settings_card(
            s.card_startup_tray,
            vec![
                icon_setting_row(
                    "rocket-2",
                    s.auto_startup_title,
                    s.auto_startup_desc,
                    Some(mod_bar_reset(
                        "mod-auto-startup",
                        app.auto_startup != d.auto_startup,
                        s,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_auto_startup(d.auto_startup, cx);
                        }),
                    )),
                    HeroSwitch::new("auto-startup")
                        .checked(app.auto_startup)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_auto_startup(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                icon_setting_row(
                    "minimize",
                    s.start_in_tray_title,
                    s.start_in_tray_desc,
                    Some(mod_bar_reset(
                        "mod-start-in-tray",
                        app.start_in_tray != d.start_in_tray,
                        s,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_start_in_tray(d.start_in_tray, cx);
                        }),
                    )),
                    HeroSwitch::new("start-in-tray")
                        .checked(app.start_in_tray)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_start_in_tray(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                icon_setting_row(
                    "square-top-down",
                    s.close_to_tray_title,
                    s.close_to_tray_desc,
                    Some(mod_bar_reset(
                        "mod-close-to-tray",
                        app.close_to_tray != d.close_to_tray,
                        s,
                        cx.listener(move |this, _, _, cx| {
                            this.toggle_close_to_tray(d.close_to_tray, cx);
                        }),
                    )),
                    HeroSwitch::new("close-to-tray")
                        .checked(app.close_to_tray)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_close_to_tray(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        ))
        .child({
            let mut language_rows = vec![
                icon_setting_row(
                    "global",
                    s.language_title,
                    s.language_desc,
                    Some(mod_bar_reset(
                        "mod-language",
                        app.language_pref != d.language,
                        s,
                        cx.listener(move |this, _, window, cx| {
                            this.set_language_preference(d.language, window, cx);
                        }),
                    )),
                    HeroSelect::new(&app.language_select).w(rems(13.5)),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ];
            if app.language.is_rtl() {
                language_rows.push(
                    icon_setting_row(
                        "align-right",
                        s.rtl_layout_title,
                        s.rtl_layout_desc,
                        Some(mod_bar_reset(
                            "mod-rtl-layout",
                            app.rtl_layout != d.rtl_layout,
                            s,
                            cx.listener(move |this, _, _, cx| {
                                this.toggle_rtl_layout(d.rtl_layout, cx);
                            }),
                        )),
                        HeroSwitch::new("rtl-layout")
                            .checked(app.rtl_layout)
                            .on_change(cx.listener(|this, next, _, cx| {
                                this.toggle_rtl_layout(*next, cx);
                            })),
                        theme,
                        rtl,
                    )
                    .into_any_element(),
                );
            }
            settings_card(s.card_language, language_rows, theme, rtl, app.window_opacity)
        })
}
