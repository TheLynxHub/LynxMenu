use super::*;

pub(super) fn go_to_enabled_groups_count(ef: &crate::config::ExtraFeatures) -> usize {
    usize::from(ef.go_to_folders)
        + usize::from(ef.go_to_drives)
        + usize::from(ef.go_to_quick_access)
        + usize::from(ef.go_to_settings)
        + usize::from(ef.go_to_tools)
}

pub(super) fn go_to_format_item_count(count: usize, s: &'static Strings) -> String {
    match count {
        0 => s.go_to_custom_none.to_string(),
        1 => s.go_to_item_singular.to_string(),
        n => s.go_to_items_tpl.replace("{count}", &n.to_string()),
    }
}

pub(super) fn go_to_group_hidden_count(defs: &[crate::shell_go_to::BuiltinDef], hidden: &[String]) -> usize {
    defs.iter()
        .filter(|def| hidden.iter().any(|k| k.eq_ignore_ascii_case(def.key)))
        .count()
}

pub(super) fn render_go_to_page(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    match app.go_to_subpage {
        None => render_go_to_root(app, window, cx),
        Some(GoToSubPage::CustomItems) => render_go_to_custom_subpage(app, window, cx),
        Some(GoToSubPage::BuiltIn) => render_go_to_builtin_subpage(app, window, cx),
    }
}

pub(super) fn render_go_to_root(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let go_to_on = app.extra_features.go_to;
    let body_reveal_t = transition(
        "go-to-root-body-reveal",
        if go_to_on { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::fluid(crate::ui_tweaks::DISCLOSURE_ANIM_MS),
        window,
        cx,
    );

    let (hero, card_alpha) = {
        let theme = cx.theme();
        (
            HeroTokens::for_theme(theme),
            card_surface_alpha(theme, app.window_opacity),
        )
    };

    let custom_count = app.extra_features.go_to_custom_items.len();
    let missing_count = if custom_count > 0 {
        let missing = crate::shell_go_to::missing_custom_keys();
        app.extra_features
            .go_to_custom_items
            .iter()
            .filter(|e| missing.contains(&crate::config::GoToCustomItem::normalized_key(&e.path)))
            .count()
    } else {
        0
    };
    let custom_meta = h_flex()
        .flex_row_dir(cx)
        .items_center()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(if custom_count > 0 {
                    hero.accent_soft_foreground
                } else {
                    hero.muted
                })
                .whitespace_nowrap()
                .child(crate::i18n::rtl_text(
                    go_to_format_item_count(custom_count, s),
                    rtl,
                )),
        )
        .when(missing_count > 0, |this| {
            this.child(div().text_xs().text_color(hero.muted).child("·")).child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(hero.warning_soft_foreground)
                    .whitespace_nowrap()
                    .child(crate::i18n::rtl_text(
                        format!("{missing_count} {}", s.extra_go_to_missing_badge),
                        rtl,
                    )),
            )
        })
        .into_any_element();

    let enabled_groups = go_to_enabled_groups_count(&app.extra_features);
    let hidden_builtins_count = app.extra_features.go_to_hidden_builtins.len();
    let builtins_meta = h_flex()
        .flex_row_dir(cx)
        .items_center()
        .gap_1p5()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(if enabled_groups > 0 {
                    hero.accent_soft_foreground
                } else {
                    hero.muted
                })
                .whitespace_nowrap()
                .child(format!("{enabled_groups} / 5")),
        )
        .when(hidden_builtins_count > 0, |this| {
            this.child(div().text_xs().text_color(hero.muted).child("·")).child(
                div()
                    .text_xs()
                    .text_color(hero.muted)
                    .whitespace_nowrap()
                    .child(crate::i18n::rtl_text(
                        format!("{hidden_builtins_count} {}", s.extra_go_to_hidden_suffix),
                        rtl,
                    )),
            )
        })
        .into_any_element();

    let custom_nav_row = nav_setting_row(
        "nav-go-to-custom",
        "pin",
        custom_count > 0,
        s.extra_go_to_custom_title,
        s.extra_go_to_custom_desc,
        with_new_dot(
            Some(custom_meta),
            app.has_new_in_location(NewItemLocation::GoToSub(GoToSubPage::CustomItems)),
            cx,
        ),
        Some(mod_dot("mod-go-to-custom", go_to_custom_modified(&app.extra_features), s)),
        true,
        false,
        cx.listener(|this, _, window, cx| {
            this.select_go_to_subpage(Some(GoToSubPage::CustomItems), window, cx);
        }),
        window,
        cx,
    );
    let builtins_nav_row = nav_setting_row(
        "nav-go-to-builtins",
        "folder-open",
        enabled_groups > 0,
        s.extra_go_to_builtins_title,
        s.go_to_builtins_nav_desc,
        with_new_dot(
            Some(builtins_meta),
            app.has_new_in_location(NewItemLocation::GoToSub(GoToSubPage::BuiltIn)),
            cx,
        ),
        Some(mod_bar_reset(
            "mod-go-to-builtins",
            go_to_builtins_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_go_to_builtins(cx);
            }),
        )),
        false,
        true,
        cx.listener(|this, _, window, cx| {
            this.select_go_to_subpage(Some(GoToSubPage::BuiltIn), window, cx);
        }),
        window,
        cx,
    );

    let d = crate::config::ExtraFeatures::default();
    let theme = cx.theme();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(
        hero_setting_row(
            icons::solar_linear_icon("compass"),
            go_to_on,
            s.extra_go_to_title,
            s.extra_go_to_desc,
            Some(mod_bar_reset(
                "mod-go-to-master",
                go_to_on != d.go_to,
                s,
                cx.listener(|this, _, _, cx| {
                    this.toggle_extra_go_to(crate::config::ExtraFeatures::default().go_to, cx);
                }),
            )),
            HeroSwitch::new("extra-go-to")
                .checked(go_to_on)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_go_to(*next, cx);
                })),
            theme,
            rtl,
        ),
    );

    let content_section = section_block(
        s.go_to_section_content,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .flush_row(custom_nav_row)
            .flush_row(builtins_nav_row),
        theme,
        rtl,
    );

    let surfaces_grid = HeroCheckboxGroup::new("go-to-surfaces-grid")
        .columns(2)
        .child(
            HeroCheckboxCard::new("go-to-surface-explorer", s.go_to_surface_explorer)
                .description(s.extra_go_to_explorer_desc)
                .icon(icons::solar_linear_icon("folder"))
                .checked(app.extra_features.go_to_explorer)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_go_to_explorer(*next, cx);
                })),
        )
        .child(
            HeroCheckboxCard::new("go-to-surface-desktop", s.go_to_surface_desktop)
                .description(s.extra_go_to_desktop_desc)
                .icon(icons::solar_linear_icon("monitor"))
                .checked(app.extra_features.go_to_desktop)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_go_to_desktop(*next, cx);
                })),
        )
        .child(
            HeroCheckboxCard::new("go-to-surface-taskbar", s.go_to_surface_taskbar)
                .description(s.extra_go_to_taskbar_desc)
                .icon(icons::solar_linear_icon("layers-minimalistic"))
                .checked(app.extra_features.go_to_taskbar)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_go_to_taskbar(*next, cx);
                })),
        )
        .child(
            HeroCheckboxCard::new("go-to-surface-items", s.go_to_surface_items)
                .description(s.extra_go_to_items_desc)
                .icon(icons::solar_linear_icon("document-text"))
                .checked(app.extra_features.go_to_items)
                .surface_opacity(card_alpha)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_go_to_items(*next, cx);
                })),
        );

    let mut surfaces_content = v_flex().w_full().gap_2p5().child(surfaces_grid);
    if app.extra_features.go_to_taskbar && !app.taskbar_menus {
        surfaces_content = surfaces_content.child(
            HeroCard::new()
                .surface_opacity(card_alpha)
                .compact(true)
                .row(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            h_flex()
                                .flex_row_dir(cx)
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    icons::solar_linear_icon("danger-circle")
                                        .size(px(15.))
                                        .flex_shrink_0()
                                        .text_color(hero.warning),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .text_start(cx)
                                        .child(crate::i18n::rtl_paragraph(
                                            s.extra_tb_requires_taskbar_note,
                                            rtl,
                                        )),
                                ),
                        )
                        .child(
                            HeroButton::new("go-to-taskbar-open-general")
                                .outline()
                                .sm()
                                .label(s.extra_tb_open_general)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_general_surfaces(cx);
                                })),
                        ),
                ),
        );
    }
    let surfaces_section = section_block_mod(
        s.go_to_section_surfaces,
        Some(mod_inline_reset(
            "mod-go-to-surfaces",
            go_to_surfaces_modified(&app.extra_features),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_go_to_surfaces(cx);
            }),
        )),
        surfaces_content,
        theme,
        rtl,
    );

    let behavior_section = settings_card(
        s.go_to_section_behavior,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("window-frame"),
                app.extra_features.go_to_current_window,
                s.extra_go_to_current_window_title,
                s.extra_go_to_current_window_desc,
                Some(mod_bar_reset(
                    "mod-go-to-current-window",
                    app.extra_features.go_to_current_window != d.go_to_current_window,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_current_window(
                            crate::config::ExtraFeatures::default().go_to_current_window,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-current-window")
                    .checked(app.extra_features.go_to_current_window)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_current_window(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            hero_setting_row(
                icons::solar_linear_icon("pin"),
                app.extra_features.go_to_pin_action,
                s.extra_go_to_pin_action_title,
                s.extra_go_to_pin_action_desc,
                Some(mod_bar_reset(
                    "mod-go-to-pin-action",
                    app.extra_features.go_to_pin_action != d.go_to_pin_action,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_pin_action(
                            crate::config::ExtraFeatures::default().go_to_pin_action,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-pin-action")
                    .checked(app.extra_features.go_to_pin_action)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_pin_action(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            hero_setting_row(
                icons::solar_linear_icon("add-folder"),
                app.extra_features.go_to_show_add_current,
                s.extra_go_to_add_current_title,
                s.extra_go_to_add_current_desc,
                Some(mod_bar_reset(
                    "mod-go-to-add-current",
                    app.extra_features.go_to_show_add_current != d.go_to_show_add_current,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_show_add_current(
                            crate::config::ExtraFeatures::default().go_to_show_add_current,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-show-add-current")
                    .checked(app.extra_features.go_to_show_add_current)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_show_add_current(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            hero_setting_row(
                icons::solar_linear_icon("settings"),
                app.extra_features.go_to_show_manage,
                s.extra_go_to_show_manage_title,
                s.extra_go_to_show_manage_desc,
                Some(mod_bar_reset(
                    "mod-go-to-show-manage",
                    app.extra_features.go_to_show_manage != d.go_to_show_manage,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_show_manage(
                            crate::config::ExtraFeatures::default().go_to_show_manage,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-show-manage")
                    .checked(app.extra_features.go_to_show_manage)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_show_manage(*next, cx);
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

    Collapsible::new()
        .open(go_to_on)
        .reveal("go-to-root-body", body_reveal_t)
        .w_full()
        .child(master_card)
        .content(
            v_flex()
                .w_full()
                .pt_5()
                .gap_5()
                .opacity(body_reveal_t.clamp(0.0, 1.0))
                .child(content_section)
                .child(surfaces_section)
                .child(behavior_section),
        )
        .into_any_element()
}

pub(super) fn render_go_to_custom_subpage(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let add_link_open = app.go_to_adding_link;
    let add_link_reveal_t = transition(
        "go-to-add-link-reveal",
        if add_link_open { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::fluid(crate::ui_tweaks::DISCLOSURE_ANIM_MS),
        window,
        cx,
    );
    let link_path_empty = app.go_to_link_path_input.read(cx).value().trim().is_empty();

    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let card_radius = px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX);
    let missing_keys = crate::shell_go_to::missing_custom_keys();
    let total = app.extra_features.go_to_custom_items.len();
    let missing_count = app
        .extra_features
        .go_to_custom_items
        .iter()
        .filter(|e| missing_keys.contains(&crate::config::GoToCustomItem::normalized_key(&e.path)))
        .count();

    let inset_wash = hero
        .default
        .opacity(if theme.is_dark() { 0.24 } else { 0.36 });

    let toolbar_row = h_flex()
        .flex_row_dir(cx)
        .w_full()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap_3()
        .px_4()
        .py_3()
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
                            go_to_format_item_count(total, s),
                            rtl,
                        )),
                )
                .when(missing_count > 0, |this| {
                    this.child(
                        HeroChip::new(format!(
                            "{missing_count} {}",
                            s.extra_go_to_missing_badge
                        ))
                        .sm()
                        .color(HeroChipColor::Warning)
                        .variant(HeroChipVariant::Soft),
                    )
                }),
        )
        .child(
            h_flex()
                .flex_row_dir(cx)
                .items_center()
                .flex_wrap()
                .gap_1p5()
                .child(
                    HeroButton::new("go-to-add-folder")
                        .outline()
                        .sm()
                        .icon(icons::solar_linear_icon("add-folder"))
                        .label(s.extra_go_to_add_folder)
                        .disabled(app.go_to_picking_item)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pick_go_to_folder(cx);
                        })),
                )
                .child(
                    HeroButton::new("go-to-add-file")
                        .outline()
                        .sm()
                        .icon(icons::solar_linear_icon("file"))
                        .label(s.extra_go_to_add_file)
                        .disabled(app.go_to_picking_item)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pick_go_to_file(cx);
                        })),
                )
                .child({
                    let btn = HeroButton::new("go-to-add-link")
                        .sm()
                        .icon(icons::solar_linear_icon("link-minimalistic-2"))
                        .label(s.extra_go_to_add_link)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_go_to_add_link(window, cx);
                        }));
                    if add_link_open {
                        btn.secondary()
                    } else {
                        btn.outline()
                    }
                }),
        );

    let add_link_form = v_flex()
        .w_full()
        .child(HeroSeparator::horizontal())
        .child(
            v_flex()
                .w_full()
                .px_4()
                .py_3p5()
                .gap_3()
                .bg(inset_wash)
                .child(
                    HeroTextField::new("go-to-link-path-field", &app.go_to_link_path_input)
                        .secondary()
                        .sm()
                        .required(true)
                        .clearable(true)
                        .icon(icons::solar_linear_icon("link-minimalistic-2"))
                        .label(s.go_to_field_target)
                        .placeholder(s.extra_go_to_link_path_placeholder)
                        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.key == "escape" {
                                this.toggle_go_to_add_link(window, cx);
                                cx.stop_propagation();
                            }
                        })),
                )
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .flex_wrap()
                        .gap_2p5()
                        .child(
                            div().flex_1().min_w(rems(11.)).child(
                                HeroTextField::new(
                                    "go-to-link-label-field",
                                    &app.go_to_link_label_input,
                                )
                                .secondary()
                                .sm()
                                .label(s.go_to_field_label)
                                .placeholder(s.extra_go_to_label_placeholder)
                                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                                    if ev.keystroke.key == "escape" {
                                        this.toggle_go_to_add_link(window, cx);
                                        cx.stop_propagation();
                                    }
                                })),
                            ),
                        )
                        .child(
                            div().flex_1().min_w(rems(11.)).child(
                                HeroTextField::new(
                                    "go-to-link-group-field",
                                    &app.go_to_link_group_input,
                                )
                                .secondary()
                                .sm()
                                .label(s.go_to_field_group)
                                .placeholder(s.extra_go_to_group_placeholder)
                                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                                    if ev.keystroke.key == "escape" {
                                        this.toggle_go_to_add_link(window, cx);
                                        cx.stop_propagation();
                                    }
                                })),
                            ),
                        ),
                )
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .justify_end()
                        .gap_2()
                        .child(
                            HeroButton::new("go-to-link-cancel")
                                .ghost()
                                .sm()
                                .label(s.extra_go_to_cancel)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_go_to_add_link(window, cx);
                                })),
                        )
                        .child(
                            HeroButton::new("go-to-link-save")
                                .primary()
                                .sm()
                                .label(s.extra_go_to_save)
                                .disabled(link_path_empty)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_go_to_link(window, cx);
                                })),
                        ),
                ),
        );

    let mut list_card = HeroCard::new().surface_opacity(card_alpha).flush_row(
        Collapsible::new()
            .open(add_link_open)
            .reveal("go-to-add-link", add_link_reveal_t)
            .w_full()
            .child(toolbar_row)
            .content(
                div()
                    .w_full()
                    .opacity(add_link_reveal_t.clamp(0.0, 1.0))
                    .child(add_link_form),
            ),
    );

    if total == 0 {
        list_card = list_card.row(
            v_flex()
                .w_full()
                .py_6()
                .px_4()
                .items_center()
                .gap_2p5()
                .child(
                    div()
                        .size(px(40.))
                        .rounded(hero.radius.xl)
                        .bg(hero.default.opacity(if theme.is_dark() { 0.45 } else { 0.65 }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::solar_linear_icon("pin")
                                .size(px(19.))
                                .text_color(hero.muted),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .max_w(rems(28.))
                        .text_xs()
                        .line_height(relative(1.45))
                        .text_color(hero.muted)
                        .text_center()
                        .child(crate::i18n::rtl_paragraph(s.extra_go_to_custom_empty, rtl)),
                ),
        );
    } else {
        for (idx, entry) in app.extra_features.go_to_custom_items.iter().enumerate() {
            let key = crate::config::GoToCustomItem::normalized_key(&entry.path);
            let is_missing = missing_keys.contains(&key);
            let is_last = idx + 1 == total;
            let kind_slug = match entry.kind {
                crate::config::GoToCustomKind::Folder => "folder",
                crate::config::GoToCustomKind::File => "document-text",
                crate::config::GoToCustomKind::Link => "link-minimalistic-2",
            };

            if app.go_to_editing_idx == Some(idx) {
                list_card = list_card.flush_row(
                    v_flex()
                        .w_full()
                        .px_4()
                        .py_3p5()
                        .gap_3()
                        .bg(inset_wash)
                        .when(is_last, |this| {
                            this.rounded_bl(card_radius).rounded_br(card_radius)
                        })
                        .child(
                            h_flex()
                                .flex_row_dir(cx)
                                .w_full()
                                .items_center()
                                .gap_2()
                                .child(
                                    icons::solar_linear_icon(kind_slug)
                                        .size(px(14.))
                                        .flex_shrink_0()
                                        .text_color(hero.muted),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .truncate()
                                        .child(entry.path.clone()),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_row_dir(cx)
                                .w_full()
                                .flex_wrap()
                                .gap_2p5()
                                .child(
                                    div().flex_1().min_w(rems(11.)).child(
                                        HeroTextField::new(
                                            ("go-to-edit-label-field", idx),
                                            &app.go_to_edit_label_input,
                                        )
                                        .secondary()
                                        .sm()
                                        .label(s.go_to_field_label)
                                        .placeholder(s.extra_go_to_label_placeholder)
                                        .on_key_down(cx.listener(
                                            |this, ev: &KeyDownEvent, window, cx| {
                                                if ev.keystroke.key == "escape" {
                                                    this.cancel_edit_go_to_item(window, cx);
                                                    cx.stop_propagation();
                                                }
                                            },
                                        )),
                                    ),
                                )
                                .child(
                                    div().flex_1().min_w(rems(11.)).child(
                                        HeroTextField::new(
                                            ("go-to-edit-group-field", idx),
                                            &app.go_to_edit_group_input,
                                        )
                                        .secondary()
                                        .sm()
                                        .label(s.go_to_field_group)
                                        .placeholder(s.extra_go_to_group_placeholder)
                                        .on_key_down(cx.listener(
                                            |this, ev: &KeyDownEvent, window, cx| {
                                                if ev.keystroke.key == "escape" {
                                                    this.cancel_edit_go_to_item(window, cx);
                                                    cx.stop_propagation();
                                                }
                                            },
                                        )),
                                    ),
                                ),
                        )
                        .child(
                            h_flex()
                                .flex_row_dir(cx)
                                .w_full()
                                .justify_end()
                                .gap_2()
                                .child(
                                    HeroButton::new(("go-to-edit-cancel", idx))
                                        .ghost()
                                        .sm()
                                        .label(s.extra_go_to_cancel)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.cancel_edit_go_to_item(window, cx);
                                        })),
                                )
                                .child(
                                    HeroButton::new(("go-to-edit-save", idx))
                                        .primary()
                                        .sm()
                                        .label(s.extra_go_to_save)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save_edit_go_to_item(window, cx);
                                        })),
                                ),
                        ),
                );
                continue;
            }

            let group_trim = entry.group.trim();
            let (badge_bg, badge_fg) = if is_missing {
                (hero.warning_soft, hero.warning_soft_foreground)
            } else {
                (
                    hero.default.opacity(if theme.is_dark() { 0.55 } else { 0.65 }),
                    hero.muted,
                )
            };

            list_card = list_card.row(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_3()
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
                                        icons::solar_linear_icon(kind_slug)
                                            .size(px(16.))
                                            .text_color(badge_fg),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .when(rtl, |d| d.items_end())
                                    .child(
                                        h_flex()
                                            .flex_row_dir(cx)
                                            .items_center()
                                            .gap_1p5()
                                            .min_w_0()
                                            .max_w_full()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .text_sm()
                                                    .font_medium()
                                                    .line_height(relative(1.35))
                                                    .text_color(hero.foreground)
                                                    .truncate()
                                                    .child(crate::i18n::rtl_text(
                                                        entry.display_label(),
                                                        rtl,
                                                    )),
                                            )
                                            .when(!group_trim.is_empty(), |r| {
                                                r.child(
                                                    HeroChip::new(group_trim.to_string())
                                                        .sm()
                                                        .color(HeroChipColor::Accent)
                                                        .variant(HeroChipVariant::Soft),
                                                )
                                            })
                                            .when(is_missing, |r| {
                                                r.child(
                                                    HeroChip::new(s.extra_go_to_missing_badge)
                                                        .sm()
                                                        .color(HeroChipColor::Warning)
                                                        .variant(HeroChipVariant::Soft),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(hero.muted)
                                            .text_start(cx)
                                            .truncate()
                                            .child(entry.path.clone()),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .gap_0p5()
                            .flex_shrink_0()
                            .child(
                                HeroButton::new(("go-to-item-edit", idx))
                                    .ghost()
                                    .sm()
                                    .icon_only()
                                    .icon(icons::solar_linear_icon("pen"))
                                    .accessibility_label(s.go_to_action_edit)
                                    .tooltip(s.go_to_action_edit)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.start_edit_go_to_item(idx, window, cx);
                                    })),
                            )
                            .child(
                                HeroButton::new(("go-to-item-up", idx))
                                    .ghost()
                                    .sm()
                                    .icon_only()
                                    .icon(icons::solar_linear_icon("alt-arrow-up"))
                                    .accessibility_label(s.go_to_action_move_up)
                                    .tooltip(s.go_to_action_move_up)
                                    .disabled(idx == 0)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.move_go_to_item(idx, -1, cx);
                                    })),
                            )
                            .child(
                                HeroButton::new(("go-to-item-down", idx))
                                    .ghost()
                                    .sm()
                                    .icon_only()
                                    .icon(icons::solar_linear_icon("alt-arrow-down"))
                                    .accessibility_label(s.go_to_action_move_down)
                                    .tooltip(s.go_to_action_move_down)
                                    .disabled(idx + 1 >= total)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.move_go_to_item(idx, 1, cx);
                                    })),
                            )
                            .child(
                                HeroButton::new(("go-to-item-remove", idx))
                                    .ghost()
                                    .sm()
                                    .icon_only()
                                    .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                                    .accessibility_label(s.go_to_action_remove)
                                    .tooltip(s.go_to_action_remove)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_go_to_item(idx, cx);
                                    })),
                            ),
                    ),
            );
        }
    }

    let d = crate::config::ExtraFeatures::default();
    let options_card = settings_card(
        s.menu_tools_options,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("eye-closed"),
                app.extra_features.go_to_hide_missing,
                s.extra_go_to_hide_missing_title,
                s.extra_go_to_hide_missing_desc,
                Some(mod_bar_reset(
                    "mod-go-to-hide-missing",
                    app.extra_features.go_to_hide_missing != d.go_to_hide_missing,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_hide_missing(
                            crate::config::ExtraFeatures::default().go_to_hide_missing,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-hide-missing")
                    .checked(app.extra_features.go_to_hide_missing)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_hide_missing(*next, cx);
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
        .child(list_card)
        .child(options_card)
        .into_any_element()
}

pub(super) fn render_go_to_builtin_subpage(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let cols = if window.viewport_size().width >= px(900.) {
        3
    } else {
        2
    };

    let folders_on = app.extra_features.go_to_folders;
    let settings_on = app.extra_features.go_to_settings;
    let tools_on = app.extra_features.go_to_tools;

    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let card_radius = px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX);
    let hidden = &app.extra_features.go_to_hidden_builtins;

    let d = crate::config::ExtraFeatures::default();
    let dynamic_section = settings_card(
        s.go_to_section_dynamic,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("ssd-round"),
                app.extra_features.go_to_drives,
                s.extra_go_to_drives_title,
                s.extra_go_to_drives_desc,
                Some(mod_bar_reset(
                    "mod-go-to-drives",
                    app.extra_features.go_to_drives != d.go_to_drives,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_drives(
                            crate::config::ExtraFeatures::default().go_to_drives,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-drives")
                    .checked(app.extra_features.go_to_drives)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_drives(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            hero_setting_row(
                icons::solar_linear_icon("star"),
                app.extra_features.go_to_quick_access,
                s.extra_go_to_quick_access_title,
                s.extra_go_to_quick_access_desc,
                Some(mod_bar_reset(
                    "mod-go-to-quick-access",
                    app.extra_features.go_to_quick_access != d.go_to_quick_access,
                    s,
                    cx.listener(|this, _, _, cx| {
                        this.toggle_extra_go_to_quick_access(
                            crate::config::ExtraFeatures::default().go_to_quick_access,
                            cx,
                        );
                    }),
                )),
                HeroSwitch::new("extra-go-to-quick-access")
                    .checked(app.extra_features.go_to_quick_access)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_quick_access(*next, cx);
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

    let group_specs: [(
        usize,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        bool,
        &'static [crate::shell_go_to::BuiltinDef],
    ); 3] = [
        (
            0,
            "folder",
            s.extra_go_to_folders_title,
            s.extra_go_to_folders_desc,
            "extra-go-to-folders",
            folders_on,
            crate::shell_go_to::BUILTIN_FOLDERS,
        ),
        (
            1,
            "settings",
            s.extra_go_to_settings_title,
            s.extra_go_to_settings_desc,
            "extra-go-to-settings",
            settings_on,
            crate::shell_go_to::BUILTIN_SETTINGS,
        ),
        (
            2,
            "wrench",
            s.extra_go_to_tools_title,
            s.extra_go_to_tools_desc,
            "extra-go-to-tools",
            tools_on,
            crate::shell_go_to::BUILTIN_TOOLS,
        ),
    ];

    let mut groups_col = v_flex().w_full().gap_3();
    for (group_idx, icon_slug, title, desc, switch_id, group_on, defs) in group_specs {
        let total_items = defs.len();
        let hidden_in_group = go_to_group_hidden_count(defs, hidden);
        let visible_in_group = total_items.saturating_sub(hidden_in_group);
        let expanded = app
            .go_to_builtin_groups_expanded
            .get(group_idx)
            .copied()
            .unwrap_or(false);
        let meta = if hidden_in_group > 0 {
            format!(
                "{visible_in_group} / {total_items} · {hidden_in_group} {}",
                s.extra_go_to_hidden_suffix
            )
        } else {
            format!("{visible_in_group} / {total_items}")
        };

        let mut grid = v_flex().w_full().gap_2p5();
        if hidden_in_group > 0 {
            grid = grid.child(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .pb_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(hero.muted)
                            .child(crate::i18n::rtl_text(
                                format!("{hidden_in_group} {}", s.extra_go_to_hidden_suffix),
                                rtl,
                            )),
                    )
                    .child(
                        HeroButton::new(("go-to-group-show-all", group_idx))
                            .ghost()
                            .sm()
                            .label(s.go_to_show_all)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.show_all_go_to_builtins_in_group(defs, cx);
                            })),
                    ),
            );
        }

        for chunk in defs.chunks(cols) {
            let mut row = h_flex().flex_row_dir(cx).w_full().items_center().gap_3();
            for def in chunk {
                let key = def.key;
                let visible = !hidden.iter().any(|k| k.eq_ignore_ascii_case(key));
                row = row.child(
                    div().flex_1().min_w_0().child(
                        HeroCheckbox::new(("go-to-builtin", def.id as usize))
                            .checked(visible)
                            .label((def.label)(s))
                            .on_change(cx.listener(move |this, _, _, cx| {
                                this.toggle_go_to_hidden_builtin(key, cx);
                            })),
                    ),
                );
            }
            for _ in chunk.len()..cols {
                row = row.child(div().flex_1().min_w_0());
            }
            grid = grid.child(row);
        }

        let switch = HeroSwitch::new(switch_id)
            .checked(group_on)
            .on_change(cx.listener(move |this, next, _, cx| match group_idx {
                0 => this.toggle_extra_go_to_folders(*next, cx),
                1 => this.toggle_extra_go_to_settings(*next, cx),
                _ => this.toggle_extra_go_to_tools(*next, cx),
            }));

        let group_modified = match group_idx {
            0 => group_on != d.go_to_folders || hidden_in_group > 0,
            1 => group_on != d.go_to_settings || hidden_in_group > 0,
            _ => group_on != d.go_to_tools || hidden_in_group > 0,
        };
        let mut group_card = HeroCard::new().surface_opacity(card_alpha).row(
            hero_setting_row(
                icons::solar_linear_icon(icon_slug),
                group_on,
                title,
                desc,
                Some(mod_bar_reset(
                    ("mod-go-to-group", group_idx),
                    group_modified,
                    s,
                    cx.listener(move |this, _, _, cx| {
                        this.reset_go_to_group(group_idx, defs, cx);
                    }),
                )),
                switch,
                theme,
                rtl,
            ),
        );
        if group_on {
            group_card = group_card.flush_row(
                HeroDisclosure::new(("go-to-group-disclosure", group_idx))
                    .expanded(expanded)
                    .accessibility_label(s.go_to_customize_items)
                    .trailing_meta(crate::i18n::rtl_text(meta, rtl))
                    .rounded_bottom(card_radius)
                    .trigger(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(hero.muted)
                            .child(crate::i18n::rtl_text(s.go_to_customize_items, rtl)),
                    )
                    .on_toggle(cx.listener(move |this, next, _, cx| {
                        this.set_go_to_builtin_group_expanded(group_idx, *next, cx);
                    }))
                    .content(div().w_full().px_4().pt_1().pb_4().child(grid)),
            );
        }

        groups_col = groups_col.child(group_card);
    }

    let groups_section = section_block(s.go_to_section_groups, groups_col, theme, rtl);

    v_flex()
        .w_full()
        .gap_5()
        .child(dynamic_section)
        .child(groups_section)
        .into_any_element()
}
