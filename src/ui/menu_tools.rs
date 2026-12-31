use super::*;

pub(super) fn clipboard_active_count(extra: &crate::config::ExtraFeatures) -> usize {
    usize::from(extra.copy_path_submenu)
        + usize::from(extra.copy_relative_path)
        + usize::from(extra.copy_file_hash)
        + usize::from(extra.copy_file_contents)
}

pub(super) fn copy_path_format_example(fmt: crate::config::CopyPathFormat) -> &'static str {
    match fmt {
        crate::config::CopyPathFormat::Quoted => "\"C:\\Folder\\file.txt\"",
        crate::config::CopyPathFormat::Unquoted => "C:\\Folder\\file.txt",
        crate::config::CopyPathFormat::ForwardSlashes => "C:/Folder/file.txt",
    }
}

pub(super) fn menu_layout_style_preview(
    style: crate::config::SelectMenuStyle,
    theme: &Theme,
    rtl: bool,
) -> AnyElement {
    let hero = HeroTokens::for_theme(theme);
    let panel_bg = hero.overlay.opacity(if theme.is_dark() { 0.85 } else { 0.96 });
    let panel_border = hero.border.opacity(0.75);
    let muted_bar = hero.muted.opacity(0.32);
    let accent_bar = hero.accent.opacity(0.85);
    let accent_row = hero.accent_soft.opacity(if theme.is_dark() { 0.85 } else { 0.95 });
    let stage_bg = hero.default.opacity(if theme.is_dark() { 0.38 } else { 0.48 });

    let mini_row = |w: f32, color: Hsla| div().h(px(4.)).w(px(w)).rounded_full().bg(color);

    let stage = match style {
        crate::config::SelectMenuStyle::Submenu => {
            let main_panel = v_flex()
                .w(px(72.))
                .p_1p5()
                .gap_1()
                .rounded(hero.radius.md)
                .bg(panel_bg)
                .border_1()
                .border_color(panel_border)
                .child(div().px_1().py_0p5().child(mini_row(38., muted_bar)))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px_1()
                        .py_0p5()
                        .rounded(px(3.))
                        .bg(accent_row)
                        .when(rtl, |r| r.flex_row_reverse())
                        .child(mini_row(32., accent_bar))
                        .child(div().size(px(3.5)).rounded_full().bg(accent_bar)),
                )
                .child(div().px_1().py_0p5().child(mini_row(44., muted_bar)));

            let flyout_panel = v_flex()
                .w(px(62.))
                .p_1p5()
                .gap_1()
                .rounded(hero.radius.md)
                .bg(panel_bg)
                .border_1()
                .border_color(hero.accent.opacity(0.45))
                .child(div().px_1().py_0p5().child(mini_row(36., accent_bar)))
                .child(div().px_1().py_0p5().child(mini_row(42., muted_bar)))
                .child(div().px_1().py_0p5().child(mini_row(30., muted_bar)));

            h_flex()
                .items_center()
                .justify_center()
                .gap_1p5()
                .when(rtl, |r| r.flex_row_reverse())
                .child(main_panel)
                .child(flyout_panel)
                .into_any_element()
        }
        crate::config::SelectMenuStyle::Inline => v_flex()
            .w(px(116.))
            .p_1p5()
            .gap_1()
            .rounded(hero.radius.md)
            .bg(panel_bg)
            .border_1()
            .border_color(panel_border)
            .child(div().px_1().py_0p5().child(mini_row(46., muted_bar)))
            .child(div().w_full().h(px(1.)).bg(hero.separator.opacity(0.65)))
            .child(
                div()
                    .w_full()
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.))
                    .bg(accent_row)
                    .child(mini_row(62., accent_bar)),
            )
            .child(
                div()
                    .w_full()
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.))
                    .bg(accent_row.opacity(0.70))
                    .child(mini_row(50., accent_bar)),
            )
            .into_any_element(),
    };

    h_flex()
        .w_full()
        .h(px(64.))
        .items_center()
        .justify_center()
        .rounded(hero.radius.lg)
        .bg(stage_bg)
        .border_1()
        .border_color(hero.separator.opacity(0.45))
        .child(stage)
        .into_any_element()
}


pub(super) fn render_menu_tools_page(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    match app.menu_tools_subpage {
        None => render_menu_tools_root(app, window, cx),
        Some(MenuToolsSubPage::Clipboard) => render_menu_tools_clipboard_subpage(app, window, cx),
        Some(MenuToolsSubPage::ViewMenu) => render_menu_tools_view_subpage(app, cx),
        Some(MenuToolsSubPage::Selection) => render_menu_tools_selection_subpage(app, cx),
        Some(MenuToolsSubPage::Attributes) => render_menu_tools_attributes_subpage(app, cx),
        Some(MenuToolsSubPage::FolderSize) => render_menu_tools_folder_size_subpage(app, cx),
        Some(MenuToolsSubPage::QuickUtilities) => render_menu_tools_utilities_subpage(app, cx),
        Some(MenuToolsSubPage::TaskbarPower) => render_menu_tools_taskbar_subpage(app, window, cx),
    }
}

pub(super) fn render_menu_tools_root(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let (hero, card_alpha) = {
        let theme = cx.theme();
        (
            HeroTokens::for_theme(theme),
            card_surface_alpha(theme, app.window_opacity),
        )
    };
    let clipboard_count = clipboard_active_count(&app.extra_features);
    let clipboard_meta = div()
        .text_xs()
        .font_medium()
        .text_color(if clipboard_count > 0 {
            hero.accent_soft_foreground
        } else {
            hero.muted
        })
        .whitespace_nowrap()
        .child(format!("{clipboard_count} / 4"))
        .into_any_element();

    let clipboard_row = nav_setting_row(
        "nav-tools-clipboard",
        "clipboard-list",
        clipboard_count > 0,
        s.card_extra_clipboard,
        s.menu_tools_clipboard_summary,
        with_new_dot(
            Some(clipboard_meta),
            app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::Clipboard)),
            cx,
        ),
        Some(mod_bar_reset(
            "mod-tools-clipboard",
            extra_clipboard_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_clipboard(cx);
            }),
        )),
        true,
        false,
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::Clipboard), window, cx);
        }),
        window,
        cx,
    );
    let view_row = tool_switch_nav_row(
        "nav-tools-view",
        "extra-view-toggles",
        "eye",
        s.card_extra_view_menu,
        s.menu_tools_view_summary,
        app.extra_features.view_toggles,
        app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::ViewMenu)),
        Some(mod_bar_reset(
            "mod-tools-view",
            extra_view_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_view(cx);
            }),
        )),
        false,
        false,
        cx.listener(|this, next, _, cx| {
            this.toggle_extra_view_toggles(*next, cx);
        }),
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::ViewMenu), window, cx);
        }),
        window,
        cx,
    );
    let select_row = tool_switch_nav_row(
        "nav-tools-selection",
        "extra-quick-select",
        "checklist-minimalistic",
        s.card_extra_select,
        s.menu_tools_select_summary,
        app.extra_features.quick_select,
        app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::Selection)),
        Some(mod_bar_reset(
            "mod-tools-selection",
            extra_selection_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_selection(cx);
            }),
        )),
        false,
        false,
        cx.listener(|this, next, _, cx| {
            this.toggle_extra_quick_select(*next, cx);
        }),
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::Selection), window, cx);
        }),
        window,
        cx,
    );
    let attr_row = tool_switch_nav_row(
        "nav-tools-attributes",
        "extra-file-attributes",
        "tag-horizontal",
        s.card_extra_attr,
        s.menu_tools_attr_summary,
        app.extra_features.file_attributes,
        app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::Attributes)),
        Some(mod_bar_reset(
            "mod-tools-attributes",
            extra_attributes_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_attributes(cx);
            }),
        )),
        false,
        false,
        cx.listener(|this, next, _, cx| {
            this.toggle_extra_file_attributes(*next, cx);
        }),
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::Attributes), window, cx);
        }),
        window,
        cx,
    );
    let folder_size_row = tool_switch_nav_row(
        "nav-tools-folder-size",
        "extra-folder-size",
        "pie-chart-2",
        s.card_extra_folder_size,
        s.menu_tools_folder_size_summary,
        app.extra_features.folder_size,
        app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::FolderSize)),
        Some(mod_bar_reset(
            "mod-tools-folder-size",
            extra_folder_size_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_folder_size(cx);
            }),
        )),
        false,
        false,
        cx.listener(|this, next, _, cx| {
            this.toggle_extra_folder_size(*next, cx);
        }),
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::FolderSize), window, cx);
        }),
        window,
        cx,
    );
    let utils_row = tool_switch_nav_row(
        "nav-tools-utilities",
        "extra-quick-utilities",
        "wrench",
        s.card_extra_utils,
        s.menu_tools_utils_summary,
        app.extra_features.quick_utilities,
        app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::QuickUtilities)),
        Some(mod_bar_reset(
            "mod-tools-utilities",
            extra_utilities_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_utilities(cx);
            }),
        )),
        false,
        true,
        cx.listener(|this, next, _, cx| {
            this.toggle_extra_quick_utilities(*next, cx);
        }),
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::QuickUtilities), window, cx);
        }),
        window,
        cx,
    );
    let taskbar_row = tool_switch_nav_row(
        "nav-tools-taskbar",
        "extra-taskbar-power-actions",
        "bolt",
        s.card_extra_taskbar_power,
        s.menu_tools_taskbar_summary,
        app.extra_features.taskbar_power_actions,
        app.has_new_in_location(NewItemLocation::MenuToolsSub(MenuToolsSubPage::TaskbarPower)),
        Some(mod_bar_reset(
            "mod-tools-taskbar",
            extra_taskbar_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_taskbar(cx);
            }),
        )),
        true,
        app.taskbar_menus,
        cx.listener(|this, next, _, cx| {
            this.toggle_extra_taskbar_power_actions(*next, cx);
        }),
        cx.listener(|this, _, window, cx| {
            this.select_menu_tools_subpage(Some(MenuToolsSubPage::TaskbarPower), window, cx);
        }),
        window,
        cx,
    );

    let mut taskbar_card = HeroCard::new()
        .surface_opacity(card_alpha)
        .flush_row(taskbar_row);
    if !app.taskbar_menus {
        taskbar_card = taskbar_card.row(
            h_flex()
                .flex_row_dir(cx)
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(hero.muted)
                        .text_start(cx)
                        .child(crate::i18n::rtl_paragraph(s.extra_tb_requires_taskbar_note, rtl)),
                )
                .child(
                    HeroButton::new("taskbar-power-open-general")
                        .outline()
                        .sm()
                        .label(s.extra_tb_open_general)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_general_surfaces(cx);
                        })),
                ),
        );
    }

    let theme = cx.theme();
    v_flex()
        .w_full()
        .gap_5()
        .child(section_block(
            s.menu_tools_group_files,
            HeroCard::new()
                .surface_opacity(card_alpha)
                .flush_row(clipboard_row)
                .flush_row(view_row)
                .flush_row(select_row)
                .flush_row(attr_row)
                .flush_row(folder_size_row)
                .flush_row(utils_row),
            theme,
            rtl,
        ))
        .child(section_block(
            s.menu_tools_group_taskbar,
            taskbar_card,
            theme,
            rtl,
        ))
        .into_any_element()
}

pub(super) fn render_menu_tools_clipboard_subpage(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let copy_path_on = app.extra_features.copy_path_submenu;
    let copy_path_reveal_t = transition(
        "menu-tools-copy-path-reveal",
        if copy_path_on { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::fluid(crate::ui_tweaks::DISCLOSURE_ANIM_MS),
        window,
        cx,
    );

    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let mono_font = theme.mono_font_family.clone();
    let fmt = app.extra_features.copy_path_default;

    let d = crate::config::ExtraFeatures::default();
    let copy_path_options = v_flex()
        .w_full()
        .pt_3()
        .when(!rtl, |d| d.pl(px(46.)))
        .when(rtl, |d| d.pr(px(46.)))
        .gap_3p5()
        .child(HeroSeparator::horizontal().opacity(0.6))
        .child(
            v_flex()
                .w_full()
                .gap_2()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .flex_wrap()
                        .gap_3()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w(rems(10.))
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(title_with_mod(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(
                                            s.extra_copy_path_default_title,
                                            rtl,
                                        )),
                                    Some(mod_inline_reset(
                                        "mod-copy-path-default",
                                        fmt != d.copy_path_default,
                                        s,
                                        cx.listener(|this, _, _, cx| {
                                            this.set_extra_copy_path_default(
                                                crate::config::ExtraFeatures::default()
                                                    .copy_path_default,
                                                cx,
                                            );
                                        }),
                                    )),
                                    rtl,
                                ))
                                .child(
                                    div()
                                        .w_full()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_paragraph(
                                            s.extra_copy_path_default_desc,
                                            rtl,
                                        )),
                                ),
                        )
                        .child(
                            HeroToggleButtonGroup::new("extra-copy-path-default")
                                .sm()
                                .item(
                                    HeroToggleButton::new("copy-path-quoted", s.copy_path_quoted)
                                        .selected(fmt == crate::config::CopyPathFormat::Quoted)
                                        .on_select(cx.listener(|this, _, _, cx| {
                                            this.set_extra_copy_path_default(
                                                crate::config::CopyPathFormat::Quoted,
                                                cx,
                                            );
                                        })),
                                )
                                .item(
                                    HeroToggleButton::new(
                                        "copy-path-unquoted",
                                        s.copy_path_unquoted,
                                    )
                                    .selected(fmt == crate::config::CopyPathFormat::Unquoted)
                                    .on_select(cx.listener(|this, _, _, cx| {
                                        this.set_extra_copy_path_default(
                                            crate::config::CopyPathFormat::Unquoted,
                                            cx,
                                        );
                                    })),
                                )
                                .item(
                                    HeroToggleButton::new(
                                        "copy-path-forward",
                                        s.copy_path_forward,
                                    )
                                    .selected(fmt == crate::config::CopyPathFormat::ForwardSlashes)
                                    .on_select(cx.listener(|this, _, _, cx| {
                                        this.set_extra_copy_path_default(
                                            crate::config::CopyPathFormat::ForwardSlashes,
                                            cx,
                                        );
                                    })),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .when(rtl, |this| this.justify_end())
                        .child(
                            div()
                                .px_2p5()
                                .py_1()
                                .rounded(hero.radius.md)
                                .bg(hero.default.opacity(if theme.is_dark() { 0.45 } else { 0.55 }))
                                .font_family(mono_font)
                                .text_xs()
                                .text_color(hero.muted)
                                .child(copy_path_format_example(fmt)),
                        ),
                ),
        )
        .child(
            HeroCheckbox::new("extra-copy-path-dev")
                .checked(app.extra_features.copy_path_dev_formats)
                .label(s.extra_copy_path_dev_title)
                .description(s.extra_copy_path_dev_desc)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_copy_path_dev_formats(*next, cx);
                })),
        );

    let copy_path_card = HeroCard::new().surface_opacity(card_alpha).row(
        Collapsible::new()
            .open(copy_path_on)
            .reveal("menu-tools-copy-path", copy_path_reveal_t)
            .w_full()
            .child(hero_setting_row(
                icons::solar_linear_icon("copy"),
                copy_path_on,
                s.extra_copy_path_title,
                s.extra_copy_path_desc,
                Some(mod_bar_reset(
                    "mod-copy-path-submenu",
                    copy_path_on != d.copy_path_submenu
                        || fmt != d.copy_path_default
                        || app.extra_features.copy_path_dev_formats != d.copy_path_dev_formats,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.reset_extra_copy_path(cx);
                    }),
                )),
                HeroSwitch::new("extra-copy-path-submenu")
                    .checked(copy_path_on)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_copy_path_submenu(*next, cx);
                    })),
                theme,
                rtl,
            ))
            .content(
                div()
                    .w_full()
                    .opacity(copy_path_reveal_t.clamp(0.0, 1.0))
                    .child(copy_path_options),
            ),
    );

    let more_clipboard_card = settings_card(
        s.menu_tools_more_clipboard,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("folder-open"),
                app.extra_features.copy_relative_path,
                s.extra_copy_relative_title,
                s.extra_copy_relative_desc,
                Some(mod_bar_reset(
                    "mod-copy-relative-path",
                    app.extra_features.copy_relative_path != d.copy_relative_path,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_copy_relative_path(
                            crate::config::ExtraFeatures::default().copy_relative_path,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-copy-relative-path")
                    .checked(app.extra_features.copy_relative_path)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_copy_relative_path(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            hero_setting_row(
                icons::solar_linear_icon("hashtag"),
                app.extra_features.copy_file_hash,
                s.extra_copy_hash_title,
                s.extra_copy_hash_desc,
                Some(mod_bar_reset(
                    "mod-copy-file-hash",
                    app.extra_features.copy_file_hash != d.copy_file_hash,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_copy_file_hash(
                            crate::config::ExtraFeatures::default().copy_file_hash,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-copy-file-hash")
                    .checked(app.extra_features.copy_file_hash)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_copy_file_hash(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            hero_setting_row(
                icons::solar_linear_icon("document-text"),
                app.extra_features.copy_file_contents,
                s.extra_copy_contents_title,
                s.extra_copy_contents_desc,
                Some(mod_bar_reset(
                    "mod-copy-file-contents",
                    app.extra_features.copy_file_contents != d.copy_file_contents,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_copy_file_contents(
                            crate::config::ExtraFeatures::default().copy_file_contents,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-copy-file-contents")
                    .checked(app.extra_features.copy_file_contents)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_copy_file_contents(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(copy_path_card)
        .child(more_clipboard_card)
        .into_any_element()
}

pub(super) fn render_menu_tools_view_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.view_toggles;

    let d = crate::config::ExtraFeatures::default();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("eye"),
        enabled,
        s.extra_view_toggles_title,
        s.extra_view_toggles_desc,
        Some(mod_bar_reset(
            "mod-view-toggles",
            enabled != d.view_toggles,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_view_toggles(
                    crate::config::ExtraFeatures::default().view_toggles,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-view-toggles-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_view_toggles(*next, cx);
            })),
        theme,
        rtl,
    ));

    let options_card = settings_card(
        s.menu_tools_options,
        vec![
            optional_icon_setting_row(
                "shield",
                s.extra_view_system_files_title,
                s.extra_view_system_files_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-view-system-files",
                    app.extra_features.view_toggles_system_files != d.view_toggles_system_files,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_view_system_files(
                            crate::config::ExtraFeatures::default().view_toggles_system_files,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-view-system-files")
                    .checked(app.extra_features.view_toggles_system_files)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_view_system_files(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "monitor",
                s.extra_view_desktop_title,
                s.extra_view_desktop_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-view-desktop",
                    app.extra_features.view_toggles_desktop != d.view_toggles_desktop,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_view_desktop(
                            crate::config::ExtraFeatures::default().view_toggles_desktop,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-view-desktop")
                    .checked(app.extra_features.view_toggles_desktop)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_view_desktop(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "checklist-minimalistic",
                s.extra_view_checkboxes_title,
                s.extra_view_checkboxes_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-view-checkboxes",
                    app.extra_features.view_toggles_checkboxes != d.view_toggles_checkboxes,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_view_checkboxes(
                            crate::config::ExtraFeatures::default().view_toggles_checkboxes,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-view-checkboxes")
                    .checked(app.extra_features.view_toggles_checkboxes)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_view_checkboxes(*next, cx);
                    })),
                theme,
                rtl,
            ),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(master_card)
        .child(options_card)
        .into_any_element()
}

pub(super) fn render_menu_tools_selection_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.quick_select;
    let style = app.extra_features.quick_select_style;

    let d = crate::config::ExtraFeatures::default();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("checklist-minimalistic"),
        enabled,
        s.extra_select_title,
        s.extra_select_desc,
        Some(mod_bar_reset(
            "mod-quick-select",
            enabled != d.quick_select,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_quick_select(
                    crate::config::ExtraFeatures::default().quick_select,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-quick-select-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_quick_select(*next, cx);
            })),
        theme,
        rtl,
    ));

    let layout_section = section_block_mod(
        s.extra_select_style_title,
        Some(mod_inline_reset(
            "mod-quick-select-style",
            style != d.quick_select_style,
            s,
            cx.listener(|this, _, _, cx| {
                this.set_extra_quick_select_style(
                    crate::config::ExtraFeatures::default().quick_select_style,
                    cx,
                );
            }),
        )),
        HeroRadioGroup::new("extra-quick-select-style")
            .columns(2)
            .child(
                HeroRadioCard::new("select-style-submenu", s.select_style_submenu)
                    .description(s.select_style_submenu_desc)
                    .preview(menu_layout_style_preview(
                        crate::config::SelectMenuStyle::Submenu,
                        theme,
                        rtl,
                    ))
                    .selected(style == crate::config::SelectMenuStyle::Submenu)
                    .disabled(!enabled)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_extra_quick_select_style(
                            crate::config::SelectMenuStyle::Submenu,
                            cx,
                        );
                    })),
            )
            .child(
                HeroRadioCard::new("select-style-inline", s.select_style_inline)
                    .description(s.select_style_inline_desc)
                    .preview(menu_layout_style_preview(
                        crate::config::SelectMenuStyle::Inline,
                        theme,
                        rtl,
                    ))
                    .selected(style == crate::config::SelectMenuStyle::Inline)
                    .disabled(!enabled)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_extra_quick_select_style(
                            crate::config::SelectMenuStyle::Inline,
                            cx,
                        );
                    })),
            ),
        theme,
        rtl,
    );

    let options_card = settings_card(
        s.menu_tools_options,
        vec![
            optional_icon_setting_row(
                "document-text",
                s.extra_select_same_type_title,
                s.extra_select_same_type_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-quick-select-same-type",
                    app.extra_features.quick_select_same_type != d.quick_select_same_type,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_quick_select_same_type(
                            crate::config::ExtraFeatures::default().quick_select_same_type,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-quick-select-same-type")
                    .checked(app.extra_features.quick_select_same_type)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_quick_select_same_type(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "monitor",
                s.extra_select_desktop_title,
                s.extra_select_desktop_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-quick-select-desktop",
                    app.extra_features.quick_select_desktop != d.quick_select_desktop,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_quick_select_desktop(
                            crate::config::ExtraFeatures::default().quick_select_desktop,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-quick-select-desktop")
                    .checked(app.extra_features.quick_select_desktop)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_quick_select_desktop(*next, cx);
                    })),
                theme,
                rtl,
            ),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(master_card)
        .child(layout_section)
        .child(options_card)
        .into_any_element()
}

pub(super) fn render_menu_tools_attributes_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.file_attributes;

    let d = crate::config::ExtraFeatures::default();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("tag-horizontal"),
        enabled,
        s.extra_attr_title,
        s.extra_attr_desc,
        Some(mod_bar_reset(
            "mod-file-attributes",
            enabled != d.file_attributes,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_file_attributes(
                    crate::config::ExtraFeatures::default().file_attributes,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-file-attributes-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_file_attributes(*next, cx);
            })),
        theme,
        rtl,
    ));

    let options_card = settings_card(
        s.menu_tools_options,
        vec![
            optional_icon_setting_row(
                "clock-circle",
                s.extra_attr_dates_title,
                s.extra_attr_dates_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-attr-dates",
                    app.extra_features.file_attributes_dates != d.file_attributes_dates,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_file_attributes_dates(
                            crate::config::ExtraFeatures::default().file_attributes_dates,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-file-attributes-dates")
                    .checked(app.extra_features.file_attributes_dates)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_file_attributes_dates(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "refresh",
                s.extra_attr_touch_title,
                s.extra_attr_touch_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-attr-touch",
                    app.extra_features.file_attributes_touch != d.file_attributes_touch,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_file_attributes_touch(
                            crate::config::ExtraFeatures::default().file_attributes_touch,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-file-attributes-touch")
                    .checked(app.extra_features.file_attributes_touch)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_file_attributes_touch(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "file",
                s.extra_attr_size_title,
                s.extra_attr_size_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-attr-size",
                    app.extra_features.file_attributes_size != d.file_attributes_size,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_file_attributes_size(
                            crate::config::ExtraFeatures::default().file_attributes_size,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-file-attributes-size")
                    .checked(app.extra_features.file_attributes_size)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_file_attributes_size(*next, cx);
                    })),
                theme,
                rtl,
            ),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(master_card)
        .child(options_card)
        .into_any_element()
}

pub(super) fn render_menu_tools_folder_size_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.folder_size;
    let style = app.extra_features.folder_size_style;

    let d = crate::config::ExtraFeatures::default();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("pie-chart-2"),
        enabled,
        s.extra_folder_size_title,
        s.extra_folder_size_desc,
        Some(mod_bar_reset(
            "mod-folder-size",
            enabled != d.folder_size,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_folder_size(
                    crate::config::ExtraFeatures::default().folder_size,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-folder-size-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_folder_size(*next, cx);
            })),
        theme,
        rtl,
    ));

    let layout_section = section_block_mod(
        s.extra_select_style_title,
        Some(mod_inline_reset(
            "mod-folder-size-style",
            style != d.folder_size_style,
            s,
            cx.listener(|this, _, _, cx| {
                this.set_extra_folder_size_style(
                    crate::config::ExtraFeatures::default().folder_size_style,
                    cx,
                );
            }),
        )),
        HeroRadioGroup::new("extra-folder-size-style")
            .columns(2)
            .child(
                HeroRadioCard::new("folder-size-style-submenu", s.select_style_submenu)
                    .description(s.folder_size_submenu_desc)
                    .preview(menu_layout_style_preview(
                        crate::config::SelectMenuStyle::Submenu,
                        theme,
                        rtl,
                    ))
                    .selected(style == crate::config::SelectMenuStyle::Submenu)
                    .disabled(!enabled)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_extra_folder_size_style(
                            crate::config::SelectMenuStyle::Submenu,
                            cx,
                        );
                    })),
            )
            .child(
                HeroRadioCard::new("folder-size-style-inline", s.select_style_inline)
                    .description(s.folder_size_inline_desc)
                    .preview(menu_layout_style_preview(
                        crate::config::SelectMenuStyle::Inline,
                        theme,
                        rtl,
                    ))
                    .selected(style == crate::config::SelectMenuStyle::Inline)
                    .disabled(!enabled)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_extra_folder_size_style(
                            crate::config::SelectMenuStyle::Inline,
                            cx,
                        );
                    })),
            ),
        theme,
        rtl,
    );

    let details_section = section_block_mod(
        s.folder_size_details_title,
        Some(mod_inline_reset(
            "mod-folder-size-details",
            extra_folder_size_details_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_extra_folder_size_details(cx);
            }),
        )),
        HeroCheckboxGroup::new("extra-folder-size-details")
            .columns(2)
            .child(
                HeroCheckboxCard::new(
                    "extra-folder-size-show-size",
                    s.extra_folder_size_show_size_title,
                )
                .icon(icons::solar_linear_icon("pie-chart-2"))
                .checked(app.extra_features.folder_size_show_size)
                .disabled(!enabled)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_folder_size_show_size(*next, cx);
                })),
            )
            .child(
                HeroCheckboxCard::new(
                    "extra-folder-size-show-files",
                    s.extra_folder_size_show_files_title,
                )
                .icon(icons::solar_linear_icon("document-text"))
                .checked(app.extra_features.folder_size_show_files)
                .disabled(!enabled)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_folder_size_show_files(*next, cx);
                })),
            )
            .child(
                HeroCheckboxCard::new(
                    "extra-folder-size-show-folders",
                    s.extra_folder_size_show_folders_title,
                )
                .icon(icons::solar_linear_icon("folder-open"))
                .checked(app.extra_features.folder_size_show_folders)
                .disabled(!enabled)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_folder_size_show_folders(*next, cx);
                })),
            )
            .child(
                HeroCheckboxCard::new(
                    "extra-folder-size-show-items",
                    s.extra_folder_size_show_items_title,
                )
                .icon(icons::solar_linear_icon("list"))
                .checked(app.extra_features.folder_size_show_items)
                .disabled(!enabled)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_folder_size_show_items(*next, cx);
                })),
            ),
        theme,
        rtl,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(master_card)
        .child(layout_section)
        .child(details_section)
        .into_any_element()
}

pub(super) fn render_menu_tools_utilities_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.quick_utilities;

    let d = crate::config::ExtraFeatures::default();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("wrench"),
        enabled,
        s.extra_utils_title,
        s.extra_utils_desc,
        Some(mod_bar_reset(
            "mod-quick-utilities",
            enabled != d.quick_utilities,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_quick_utilities(
                    crate::config::ExtraFeatures::default().quick_utilities,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-quick-utilities-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_quick_utilities(*next, cx);
            })),
        theme,
        rtl,
    ));

    let file_tools_card = settings_card(
        s.menu_tools_file_utilities,
        vec![
            optional_icon_setting_row(
                "pen",
                s.extra_util_change_ext_title,
                s.extra_util_change_ext_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-util-change-ext",
                    app.extra_features.util_change_ext != d.util_change_ext,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_util_change_ext(
                            crate::config::ExtraFeatures::default().util_change_ext,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-util-change-ext")
                    .checked(app.extra_features.util_change_ext)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_change_ext(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "add-folder",
                s.extra_util_new_templates_title,
                s.extra_util_new_templates_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-util-new-templates",
                    app.extra_features.util_new_templates != d.util_new_templates,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_util_new_templates(
                            crate::config::ExtraFeatures::default().util_new_templates,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-util-new-templates")
                    .checked(app.extra_features.util_new_templates)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_new_templates(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "settings",
                s.extra_util_folder_options_title,
                s.extra_util_folder_options_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-util-folder-options",
                    app.extra_features.util_folder_options != d.util_folder_options,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_util_folder_options(
                            crate::config::ExtraFeatures::default().util_folder_options,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-util-folder-options")
                    .checked(app.extra_features.util_folder_options)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_folder_options(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "lock-keyhole-unlocked",
                s.extra_util_unblock_file_title,
                s.extra_util_unblock_file_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-util-unblock-file",
                    app.extra_features.util_unblock_file != d.util_unblock_file,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_util_unblock_file(
                            crate::config::ExtraFeatures::default().util_unblock_file,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-util-unblock-file")
                    .checked(app.extra_features.util_unblock_file)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_unblock_file(*next, cx);
                    })),
                theme,
                rtl,
            ),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    let admin_tools_card = settings_card(
        s.menu_tools_admin_utilities,
        vec![
            optional_icon_setting_row(
                "shield",
                s.extra_util_take_ownership_title,
                s.extra_util_take_ownership_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-util-take-ownership",
                    app.extra_features.util_take_ownership != d.util_take_ownership,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_util_take_ownership(
                            crate::config::ExtraFeatures::default().util_take_ownership,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-util-take-ownership")
                    .checked(app.extra_features.util_take_ownership)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_take_ownership(*next, cx);
                    })),
                theme,
                rtl,
            ),
            optional_icon_setting_row(
                "programming",
                s.extra_util_reg_dll_title,
                s.extra_util_reg_dll_desc,
                enabled,
                Some(mod_bar_reset(
                    "mod-util-reg-dll",
                    app.extra_features.util_reg_dll != d.util_reg_dll,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_util_reg_dll(
                            crate::config::ExtraFeatures::default().util_reg_dll,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-util-reg-dll")
                    .checked(app.extra_features.util_reg_dll)
                    .disabled(!enabled)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_reg_dll(*next, cx);
                    })),
                theme,
                rtl,
            ),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(master_card)
        .child(file_tools_card)
        .child(admin_tools_card)
        .into_any_element()
}

pub(super) fn render_menu_tools_taskbar_subpage(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let enabled = app.extra_features.taskbar_power_actions;
    let win_actions_open = enabled && app.extra_features.taskbar_window_actions;
    let restart_open = enabled && app.extra_features.taskbar_restart_explorer;

    let win_reveal_t = transition(
        "menu-tools-tb-window-reveal",
        if win_actions_open { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::fluid(crate::ui_tweaks::DISCLOSURE_ANIM_MS),
        window,
        cx,
    );
    let restart_reveal_t = transition(
        "menu-tools-tb-restart-reveal",
        if restart_open { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::fluid(crate::ui_tweaks::DISCLOSURE_ANIM_MS),
        window,
        cx,
    );

    let theme = cx.theme();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);

    let d = crate::config::ExtraFeatures::default();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("bolt"),
        enabled,
        s.extra_tb_power_title,
        s.extra_tb_power_desc,
        Some(mod_bar_reset(
            "mod-tb-power",
            enabled != d.taskbar_power_actions,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_taskbar_power_actions(
                    crate::config::ExtraFeatures::default().taskbar_power_actions,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-taskbar-power-actions-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_taskbar_power_actions(*next, cx);
            })),
        theme,
        rtl,
    ));

    let window_actions_row = Collapsible::new()
        .open(win_actions_open)
        .reveal("menu-tools-tb-window", win_reveal_t)
        .w_full()
        .child(optional_icon_setting_row(
            "window-frame",
            s.extra_tb_window_actions_title,
            s.extra_tb_window_actions_desc,
            enabled,
            Some(mod_bar_reset(
                "mod-tb-window-actions",
                app.extra_features.taskbar_window_actions != d.taskbar_window_actions
                    || app.extra_features.taskbar_window_submenu != d.taskbar_window_submenu,
                s,
                cx.listener(|this, _, _, cx| {
                    this.reset_extra_taskbar_window(cx);
                }),
            )),
            HeroSwitch::new("extra-taskbar-window-actions")
                .checked(app.extra_features.taskbar_window_actions)
                .disabled(!enabled)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_taskbar_window_actions(*next, cx);
                })),
            theme,
            rtl,
        ))
        .content(
            div()
                .w_full()
                .opacity(win_reveal_t.clamp(0.0, 1.0))
                .pt_3()
                .when(!rtl, |d| d.pl(px(46.)))
                .when(rtl, |d| d.pr(px(46.)))
                .child(
                    HeroCheckbox::new("extra-taskbar-window-submenu")
                        .checked(app.extra_features.taskbar_window_submenu)
                        .disabled(!enabled)
                        .label(s.extra_tb_window_submenu_title)
                        .description(s.extra_tb_window_submenu_desc)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_extra_taskbar_window_submenu(*next, cx);
                        })),
                ),
        )
        .into_any_element();

    let restart_explorer_row = Collapsible::new()
        .open(restart_open)
        .reveal("menu-tools-tb-restart", restart_reveal_t)
        .w_full()
        .child(optional_icon_setting_row(
            "refresh",
            s.extra_tb_restart_explorer_title,
            s.extra_tb_restart_explorer_desc,
            enabled,
            Some(mod_bar_reset(
                "mod-tb-restart-explorer",
                app.extra_features.taskbar_restart_explorer != d.taskbar_restart_explorer
                    || app.extra_features.taskbar_restart_explorer_always
                        != d.taskbar_restart_explorer_always,
                s,
                cx.listener(|this, _, _, cx| {
                    this.reset_extra_taskbar_restart(cx);
                }),
            )),
            HeroSwitch::new("extra-taskbar-restart-explorer")
                .checked(app.extra_features.taskbar_restart_explorer)
                .disabled(!enabled)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_taskbar_restart_explorer(*next, cx);
                })),
            theme,
            rtl,
        ))
        .content(
            div()
                .w_full()
                .opacity(restart_reveal_t.clamp(0.0, 1.0))
                .pt_3()
                .when(!rtl, |d| d.pl(px(46.)))
                .when(rtl, |d| d.pr(px(46.)))
                .child(
                    HeroCheckbox::new("extra-taskbar-restart-explorer-always")
                        .checked(app.extra_features.taskbar_restart_explorer_always)
                        .disabled(!enabled)
                        .label(s.extra_tb_restart_always_title)
                        .description(s.extra_tb_restart_always_desc)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_extra_taskbar_restart_explorer_always(*next, cx);
                        })),
                ),
        )
        .into_any_element();

    let power_group_row = optional_icon_setting_row(
        "power",
        s.extra_tb_power_group_title,
        s.extra_tb_power_group_desc,
        enabled,
        Some(mod_bar_reset(
            "mod-tb-power-group",
            app.extra_features.taskbar_power_group != d.taskbar_power_group,
            s,
            cx.listener(|this, _, _, cx| {
                this.toggle_extra_taskbar_power_group(
                    crate::config::ExtraFeatures::default().taskbar_power_group,
                    cx,
                );
            }),
        )),
        HeroSwitch::new("extra-taskbar-power-group")
            .checked(app.extra_features.taskbar_power_group)
            .disabled(!enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_taskbar_power_group(*next, cx);
            })),
        theme,
        rtl,
    );

    let options_card = settings_card(
        s.menu_tools_options,
        vec![window_actions_row, restart_explorer_row, power_group_row],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .when(!app.taskbar_menus, |this| {
            this.child(
                HeroAlert::warning("taskbar-power-requires-alert", s.extra_tb_requires_taskbar_note)
                    .surface_opacity(card_alpha)
                    .action(
                        HeroButton::new("taskbar-power-sub-open-general")
                            .outline()
                            .sm()
                            .label(s.extra_tb_open_general)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_general_surfaces(cx);
                            })),
                    ),
            )
        })
        .child(master_card)
        .child(options_card)
        .into_any_element()
}
