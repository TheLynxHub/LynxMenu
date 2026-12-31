use super::*;

pub(super) fn appearance_menu_theme_desc(
    menu_theme: crate::config::MenuTheme,
    s: &'static Strings,
) -> &'static str {
    match menu_theme {
        crate::config::MenuTheme::Windows11 => s.menu_theme_windows11_desc,
        crate::config::MenuTheme::Lynx => s.menu_theme_lynx_desc,
        crate::config::MenuTheme::LiquidGlass => s.menu_theme_liquid_glass_desc,
        crate::config::MenuTheme::SpatialUi => s.menu_theme_spatial_ui_desc,
        crate::config::MenuTheme::Material3Expressive => s.menu_theme_material3_desc,
        crate::config::MenuTheme::BentoGrid => s.menu_theme_bento_grid_desc,
        crate::config::MenuTheme::Minimalist => s.menu_theme_minimalist_desc,
        crate::config::MenuTheme::TerminalMono => s.menu_theme_terminal_mono_desc,
    }
}

pub(super) fn solar_style_label(style: crate::config::SolarIconStyle, s: &'static Strings) -> &'static str {
    match style {
        crate::config::SolarIconStyle::Bold => s.solar_style_bold,
        crate::config::SolarIconStyle::BoldDuotone => s.solar_style_bold_duotone,
        crate::config::SolarIconStyle::Linear => s.solar_style_linear,
        crate::config::SolarIconStyle::LineDuotone => s.solar_style_line_duotone,
    }
}

pub(super) fn appearance_icons_summary(
    pack: crate::config::IconPack,
    solar_style: crate::config::SolarIconStyle,
    s: &'static Strings,
) -> String {
    match pack {
        crate::config::IconPack::Solar => format!("Solar · {}", solar_style_label(solar_style, s)),
        _ => pack.display_label(s).to_string(),
    }
}

pub(super) fn appearance_layout_summary(
    density: registry::MenuDensity,
    animation: crate::config::MenuAnimation,
    speed: crate::config::AnimationSpeed,
    s: &'static Strings,
) -> String {
    let density_label = match density {
        registry::MenuDensity::Standard => s.density_standard,
        registry::MenuDensity::Compact => s.density_compact,
    };
    let anim_label = match animation {
        crate::config::MenuAnimation::None => s.anim_none,
        crate::config::MenuAnimation::Windows => s.anim_windows,
        crate::config::MenuAnimation::Fade => s.anim_fade,
        crate::config::MenuAnimation::Slide => s.anim_slide,
        crate::config::MenuAnimation::Staggered => s.anim_staggered,
    };
    if animation == crate::config::MenuAnimation::None {
        format!("{density_label} · {anim_label}")
    } else {
        let speed_label = match speed {
            crate::config::AnimationSpeed::Snappy => s.speed_snappy,
            crate::config::AnimationSpeed::Smooth => s.speed_smooth,
            crate::config::AnimationSpeed::Relaxed => s.speed_relaxed,
        };
        format!("{density_label} · {anim_label} · {speed_label}")
    }
}


pub(super) fn color_theme_swatch_thumb(pref: registry::ThemePreference, theme: &Theme) -> AnyElement {
    let light = HeroTokens::light();
    let dark = HeroTokens::dark();
    let hero = HeroTokens::for_theme(theme);
    let dot = |color: Hsla| div().size(px(2.5)).rounded_full().bg(color);

    let inner = match pref {
        registry::ThemePreference::Light => div()
            .size_full()
            .rounded(px(5.))
            .bg(light.surface)
            .p(px(4.))
            .flex()
            .items_start()
            .gap(px(2.))
            .child(dot(light.muted.opacity(0.65)))
            .child(dot(light.muted.opacity(0.45)))
            .child(dot(light.muted.opacity(0.30)))
            .into_any_element(),
        registry::ThemePreference::Dark => div()
            .size_full()
            .rounded(px(5.))
            .bg(dark.background)
            .p(px(4.))
            .flex()
            .items_start()
            .gap(px(2.))
            .child(dot(dark.muted.opacity(0.80)))
            .child(dot(dark.muted.opacity(0.50)))
            .child(dot(dark.muted.opacity(0.35)))
            .into_any_element(),
        registry::ThemePreference::System => h_flex()
            .size_full()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .rounded_tl(px(5.))
                    .rounded_bl(px(5.))
                    .bg(light.surface)
                    .p(px(4.))
                    .flex()
                    .items_start()
                    .gap(px(2.))
                    .child(dot(light.muted.opacity(0.70)))
                    .child(dot(light.muted.opacity(0.45))),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .rounded_tr(px(5.))
                    .rounded_br(px(5.))
                    .bg(dark.background),
            )
            .into_any_element(),
    };

    div()
        .w(px(28.))
        .h(px(20.))
        .flex_shrink_0()
        .rounded(px(5.))
        .border_1()
        .border_color(hero.border_secondary.opacity(if theme.is_dark() { 0.9 } else { 0.85 }))
        .child(inner)
        .into_any_element()
}

pub(super) fn menu_theme_mini_thumb(
    menu_theme: crate::config::MenuTheme,
    theme: &Theme,
    accent: Hsla,
) -> AnyElement {
    let is_dark = theme.is_dark();
    let hero = HeroTokens::for_theme(theme);
    let stage_bg = if is_dark {
        hero.background.opacity(0.68)
    } else {
        hero.default.opacity(0.55)
    };
    let bar = |w_px: f32, color: Hsla| div().w(px(w_px)).h(px(3.)).rounded_full().bg(color);

    let miniature = match menu_theme {
        crate::config::MenuTheme::BentoGrid => {
            let tile_bg = if is_dark { hero.surface } else { hero.overlay };
            v_flex()
                .w(px(86.))
                .p(px(3.))
                .gap(px(3.))
                .rounded(px(8.))
                .bg(if is_dark { hero.background } else { hero.default })
                .border_1()
                .border_color(hero.border_secondary.opacity(0.8))
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .px(px(5.))
                        .py(px(3.))
                        .rounded(px(5.))
                        .bg(tile_bg)
                        .border_1()
                        .border_color(hero.border.opacity(0.65))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted)),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(3.))
                        .p(px(4.))
                        .rounded(px(5.))
                        .bg(tile_bg)
                        .border_1()
                        .border_color(hero.border.opacity(0.65))
                        .child(bar(44., hero.foreground.opacity(0.65)))
                        .child(bar(34., accent.opacity(0.80))),
                )
                .into_any_element()
        }
        crate::config::MenuTheme::TerminalMono => {
            let surface = if is_dark {
                hsla(0.0, 0.0, 0.05, 1.0)
            } else {
                hsla(0.0, 0.0, 0.98, 1.0)
            };
            v_flex()
                .w(px(86.))
                .p(px(5.))
                .gap(px(4.))
                .rounded(px(0.))
                .bg(surface)
                .border_1()
                .border_color(hero.foreground.opacity(0.55))
                .shadow(vec![BoxShadow::new(
                    px(3.),
                    px(3.),
                    hsla(0.0, 0.0, 0.0, if is_dark { 0.55 } else { 0.20 }),
                )
                .blur_radius(px(0.))])
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(9.))
                        .line_height(relative(1.0))
                        .text_color(accent)
                        .child(">_ OPEN"),
                )
                .child(div().w_full().h(px(1.)).bg(hero.foreground.opacity(0.28)))
                .child(div().w(px(48.)).h(px(3.)).bg(hero.foreground.opacity(0.55)))
                .into_any_element()
        }
        _ => {
            let (radius, bg, border, active_bg, active_radius) = match menu_theme {
                crate::config::MenuTheme::Windows11 => (
                    px(6.),
                    if is_dark { hero.surface } else { hero.overlay },
                    hero.border_secondary.opacity(0.85),
                    hero.foreground.opacity(0.10),
                    px(3.),
                ),
                crate::config::MenuTheme::Lynx => (
                    px(9.),
                    hero.overlay,
                    hero.border,
                    accent.opacity(0.24),
                    px(5.),
                ),
                crate::config::MenuTheme::LiquidGlass => (
                    px(11.),
                    if is_dark {
                        hero.surface_secondary.opacity(0.85)
                    } else {
                        hero.overlay.opacity(0.85)
                    },
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.34)
                    } else {
                        hsla(0.0, 0.0, 1.0, 0.95)
                    },
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.18)
                    } else {
                        hero.foreground.opacity(0.10)
                    },
                    px(6.),
                ),
                crate::config::MenuTheme::SpatialUi => (
                    px(12.),
                    if is_dark {
                        hero.surface_tertiary.opacity(0.82)
                    } else {
                        hero.overlay.opacity(0.88)
                    },
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.22)
                    } else {
                        hero.border_secondary.opacity(0.75)
                    },
                    hero.foreground.opacity(0.12),
                    px(8.),
                ),
                crate::config::MenuTheme::Material3Expressive => (
                    px(11.),
                    crate::heroui::tokens::mix_weighted(
                        hero.surface,
                        if is_dark { 84.0 } else { 90.0 },
                        accent,
                        if is_dark { 16.0 } else { 10.0 },
                    ),
                    accent.opacity(0.28),
                    accent.opacity(0.26),
                    px(999.),
                ),
                crate::config::MenuTheme::Minimalist => (
                    px(4.),
                    if is_dark {
                        hsla(0.0, 0.0, 0.07, 1.0)
                    } else {
                        hsla(0.0, 0.0, 1.0, 1.0)
                    },
                    hero.border_secondary,
                    hero.foreground.opacity(0.10),
                    px(3.),
                ),
                crate::config::MenuTheme::BentoGrid | crate::config::MenuTheme::TerminalMono => {
                    unreachable!()
                }
            };
            v_flex()
                .w(px(86.))
                .p(px(5.))
                .gap(px(3.))
                .rounded(radius)
                .bg(bg)
                .border_1()
                .border_color(border)
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .px(px(3.))
                        .pb(px(2.))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted))
                        .child(div().size(px(4.)).rounded_full().bg(hero.muted)),
                )
                .child(div().w_full().h(px(1.)).bg(hero.separator.opacity(0.55)))
                .child(
                    div()
                        .w_full()
                        .px(px(4.))
                        .py(px(3.))
                        .rounded(active_radius)
                        .bg(active_bg)
                        .child(bar(44., hero.foreground.opacity(0.75))),
                )
                .child(
                    div()
                        .px(px(4.))
                        .child(bar(34., hero.muted.opacity(0.75))),
                )
                .into_any_element()
        }
    };

    div()
        .w_full()
        .h(px(68.))
        .rounded(hero.radius.lg)
        .bg(stage_bg)
        .border_1()
        .border_color(hero.border.opacity(0.45))
        .flex()
        .items_center()
        .justify_center()
        .child(miniature)
        .into_any_element()
}

pub(super) fn render_appearance_page(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    match app.appearance_subpage {
        None => render_appearance_root(app, window, cx),
        Some(AppearanceSubPage::MenuTheme) => render_appearance_menu_theme_subpage(app, cx),
        Some(AppearanceSubPage::Icons) => render_appearance_icons_subpage(app, cx),
        Some(AppearanceSubPage::LayoutMotion) => render_appearance_layout_motion_subpage(app, cx),
    }
}

pub(super) fn render_appearance_root(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let (hero, is_dark, theme_primary, card_alpha) = {
        let theme = cx.theme();
        (
            HeroTokens::for_theme(theme),
            theme.is_dark(),
            theme.primary,
            card_surface_alpha(theme, app.window_opacity),
        )
    };
    let accent_swatch = app.diagnostics.accent_palette.map(|p| {
        let (r, g, b) = if is_dark { p.dark } else { p.light };
        // Audited data color: directly displays the user's Windows AccentPalette stop.
        Rgba {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: 1.0,
        }
    });
    let solar_secondary = crate::icons::resolve_solar_duotone_secondary(
        app.solar_duotone_color,
        app.solar_duotone_custom_color,
        app.diagnostics.accent_palette,
        is_dark,
        theme_primary,
    );

    let mini_icons_preview = h_flex()
        .items_center()
        .gap_1p5()
        .when(rtl, |this| this.flex_row_reverse())
        .children(
            [
                icons::MenuIconKind::Scissors,
                icons::MenuIconKind::Copy,
                icons::MenuIconKind::FolderPlus,
                icons::MenuIconKind::Wrench,
            ]
            .into_iter()
            .map(|kind| {
                icons::render_menu_icon(
                    kind,
                    app.icon_pack,
                    app.solar_icon_style,
                    px(14.),
                    hero.muted,
                    solar_secondary,
                    cx,
                )
            }),
        )
        .into_any_element();

    let menu_theme_value = div()
        .max_w(rems(10.5))
        .truncate()
        .text_xs()
        .font_medium()
        .text_color(hero.muted)
        .child(crate::i18n::rtl_text(app.menu_theme.display_label(s), rtl))
        .into_any_element();

    let d = default_cfg();
    let menu_theme_nav = nav_setting_row(
        "nav-appearance-menu-theme",
        "palette",
        false,
        s.menu_theme_title,
        s.menu_theme_desc,
        with_new_dot(
            Some(menu_theme_value),
            app.has_new_in_location(NewItemLocation::AppearanceSub(AppearanceSubPage::MenuTheme)),
            cx,
        ),
        Some(mod_bar_reset(
            "mod-menu-theme-nav",
            app.menu_theme != d.menu_theme,
            s,
            cx.listener(move |this, _, _, cx| {
                this.set_menu_theme(d.menu_theme, cx);
            }),
        )),
        true,
        false,
        cx.listener(|this, _, window, cx| {
            this.select_appearance_subpage(Some(AppearanceSubPage::MenuTheme), window, cx);
        }),
        window,
        cx,
    );
    let icons_nav = nav_setting_row(
        "nav-appearance-icons",
        "paint-brush",
        false,
        s.card_icons,
        appearance_icons_summary(app.icon_pack, app.solar_icon_style, s),
        with_new_dot(
            Some(mini_icons_preview),
            app.has_new_in_location(NewItemLocation::AppearanceSub(AppearanceSubPage::Icons)),
            cx,
        ),
        Some(mod_bar_reset(
            "mod-icons-nav",
            appearance_icons_modified(app),
            s,
            cx.listener(|this, _, window, cx| {
                this.reset_appearance_icons(window, cx);
            }),
        )),
        false,
        false,
        cx.listener(|this, _, window, cx| {
            this.select_appearance_subpage(Some(AppearanceSubPage::Icons), window, cx);
        }),
        window,
        cx,
    );
    let layout_nav = nav_setting_row(
        "nav-appearance-layout-motion",
        "tuning-2",
        false,
        s.layout_motion_title,
        appearance_layout_summary(app.menu_density, app.menu_animation, app.animation_speed, s),
        with_new_dot(
            None,
            app.has_new_in_location(NewItemLocation::AppearanceSub(AppearanceSubPage::LayoutMotion)),
            cx,
        ),
        Some(mod_bar_reset(
            "mod-layout-nav",
            appearance_layout_modified(app),
            s,
            cx.listener(|this, _, _, cx| {
                this.reset_appearance_layout(cx);
            }),
        )),
        false,
        true,
        cx.listener(|this, _, window, cx| {
            this.select_appearance_subpage(Some(AppearanceSubPage::LayoutMotion), window, cx);
        }),
        window,
        cx,
    );

    let accent_reveal_t = transition(
        "appearance-accent-swatches-reveal",
        if app.adapt_accent { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::fluid(crate::ui_tweaks::DISCLOSURE_ANIM_MS),
        window,
        cx,
    );

    let theme = cx.theme();

    let color_theme_section = section_block_mod(
        s.color_theme_title,
        Some(mod_inline_reset(
            "mod-color-theme",
            app.theme_pref != d.theme,
            s,
            cx.listener(move |this, _, window, cx| {
                this.set_theme_preference(d.theme, window, cx);
            }),
        )),
        HeroRadioGroup::new("color-theme-cards")
            .columns(3)
            .child(
                HeroRadioCard::new("theme-card-system", s.theme_system)
                    .leading(color_theme_swatch_thumb(
                        registry::ThemePreference::System,
                        theme,
                    ))
                    .selected(app.theme_pref == registry::ThemePreference::System)
                    .surface_opacity(card_alpha)
                    .px_2p5()
                    .py_2p5()
                    .on_select(cx.listener(|this, _, window, cx| {
                        this.set_theme_preference(registry::ThemePreference::System, window, cx);
                    })),
            )
            .child(
                HeroRadioCard::new("theme-card-light", s.theme_light)
                    .leading(color_theme_swatch_thumb(
                        registry::ThemePreference::Light,
                        theme,
                    ))
                    .selected(app.theme_pref == registry::ThemePreference::Light)
                    .surface_opacity(card_alpha)
                    .px_2p5()
                    .py_2p5()
                    .on_select(cx.listener(|this, _, window, cx| {
                        this.set_theme_preference(registry::ThemePreference::Light, window, cx);
                    })),
            )
            .child(
                HeroRadioCard::new("theme-card-dark", s.theme_dark)
                    .leading(color_theme_swatch_thumb(
                        registry::ThemePreference::Dark,
                        theme,
                    ))
                    .selected(app.theme_pref == registry::ThemePreference::Dark)
                    .surface_opacity(card_alpha)
                    .px_2p5()
                    .py_2p5()
                    .on_select(cx.listener(|this, _, window, cx| {
                        this.set_theme_preference(registry::ThemePreference::Dark, window, cx);
                    })),
            ),
        theme,
        rtl,
    );

    let menu_style_card = section_block(
        s.card_menu_style,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .flush_row(menu_theme_nav)
            .flush_row(icons_nav)
            .flush_row(layout_nav),
        theme,
        rtl,
    );

    let colors_glass_rows = {
        let presets = crate::ui_tweaks::DEFAULT_PRESET_COLORS;
        let selected_custom_accent = app.adapt_accent_custom_color;
        let is_custom_non_preset =
            selected_custom_accent.is_some_and(|rgb| !presets.contains(&rgb));
        let system_accent_dot = registry::windows_accent_palette().map(|p| {
            let (r, g, b) = if theme.is_dark() { p.dark } else { p.light };
            Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            }
        });

        let swatch_bar = h_flex()
            .w_full()
            .pt_3()
            .when(!rtl, |d| d.pl(px(46.)))
            .when(rtl, |d| d.pr(px(46.)))
            .flex_wrap()
            .gap_2p5()
            .items_center()
            .justify_between()
            .when(rtl, |this| this.flex_row_reverse())
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(hero.muted)
                    .child(crate::i18n::rtl_text(s.adapt_accent_color_label, rtl)),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .when(rtl, |this| this.flex_row_reverse())
                    .child(
                        HeroButton::new("adapt-accent-system")
                            .sm()
                            .outline()
                            .selected(selected_custom_accent.is_none())
                            .when_some(system_accent_dot, |btn, dot| {
                                btn.child(
                                    div()
                                        .size_3()
                                        .rounded_full()
                                        .bg(dot)
                                        .border_1()
                                        .border_color(hero.border),
                                )
                            })
                            .label(s.adapt_accent_system)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_adapt_accent_custom_color(None, cx);
                            })),
                    )
                    .child(
                        HeroColorSwatchPicker::new("adapt-accent-swatches")
                            .colors(presets)
                            .selected(selected_custom_accent)
                            .with_size(HeroSwatchSize::Sm)
                            .on_change(cx.listener(|this, rgb, window, cx| {
                                this.adapt_accent_picker
                                    .update(cx, |p, cx| p.set_color(*rgb, window, cx));
                                this.set_adapt_accent_custom_color(Some(*rgb), cx);
                            }))
                            .trailing(
                                HeroColorPicker::new(
                                    "adapt-accent-picker",
                                    &app.adapt_accent_picker,
                                )
                                .presets(presets)
                                .swatch_size(HeroSwatchSize::Sm)
                                .trigger_label(s.color_custom)
                                .hue_label(s.color_hue)
                                .custom_active(is_custom_non_preset),
                            ),
                    ),
            );

        let accent_row = Collapsible::new()
            .open(app.adapt_accent)
            .reveal("appearance-accent-swatches", accent_reveal_t)
            .w_full()
            .child(icon_setting_row(
                "pipette",
                s.adapt_accent_title,
                s.adapt_accent_desc,
                Some(mod_bar_reset(
                    "mod-adapt-accent",
                    app.adapt_accent != d.adapt_accent
                        || app.adapt_accent_custom_color != d.adapt_accent_custom_color,
                    s,
                    cx.listener(|this, _, window, cx| {
                        this.reset_adapt_accent(window, cx);
                    }),
                )),
                h_flex()
                    .gap_2p5()
                    .items_center()
                    .when(rtl, |this| this.flex_row_reverse())
                    .when_some(accent_swatch, |this, swatch| {
                        this.child(
                            div()
                                .size_3p5()
                                .rounded_full()
                                .bg(swatch)
                                .border_1()
                                .border_color(hero.border)
                                .when(!app.adapt_accent, |s| s.opacity(0.45)),
                        )
                    })
                    .child(
                        HeroSwitch::new("adapt-accent")
                            .checked(app.adapt_accent)
                            .on_change(cx.listener(|this, next, _, cx| {
                                this.toggle_adapt_accent(*next, cx);
                            })),
                    ),
                theme,
                rtl,
            ))
            .content(
                div()
                    .w_full()
                    .opacity(accent_reveal_t.clamp(0.0, 1.0))
                    .child(swatch_bar),
            )
            .into_any_element();

        let mut rows = vec![
            accent_row,
            icon_setting_row(
                "layers-minimalistic",
                s.window_opacity_title,
                s.window_opacity_desc,
                Some(mod_bar_reset(
                    "mod-window-opacity",
                    app.window_opacity != d.window_opacity,
                    s,
                    cx.listener(move |this, _, window, cx| {
                        this.window_opacity_slider.update(cx, |slider, cx| {
                            slider.set_value(f32::from(d.window_opacity), window, cx);
                        });
                        this.set_window_opacity(d.window_opacity, true, cx);
                    }),
                )),
                opacity_slider_control(&app.window_opacity_slider, app.window_opacity, theme, rtl),
                theme,
                rtl,
            )
            .into_any_element(),
        ];
        if app.menu_theme.supports_menu_opacity() {
            rows.push(
                icon_setting_row(
                    "sparkles",
                    s.menu_opacity_title,
                    s.menu_opacity_desc,
                    Some(mod_bar_reset(
                        "mod-menu-opacity",
                        app.menu_opacity != d.menu_opacity,
                        s,
                        cx.listener(move |this, _, window, cx| {
                            this.menu_opacity_slider.update(cx, |slider, cx| {
                                slider.set_value(f32::from(d.menu_opacity), window, cx);
                            });
                            this.set_menu_opacity(d.menu_opacity, true, cx);
                        }),
                    )),
                    opacity_slider_control(&app.menu_opacity_slider, app.menu_opacity, theme, rtl),
                    theme,
                    rtl,
                )
                .into_any_element(),
            );
        }
        rows
    };

    let typography_card = {
        let (file_desc, has_custom_file): (String, bool) = match &app.font_pref {
            crate::config::FontPreference::File { path, family } => {
                let file_name = std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path.as_str());
                let label = if family.trim().is_empty() {
                    file_name.to_string()
                } else {
                    format!("{family} · {file_name}")
                };
                (label, true)
            }
            _ => (s.font_file_desc.to_string(), false),
        };

        settings_card(
            s.card_font,
            vec![
                icon_setting_row(
                    "text-square",
                    s.font_title,
                    s.font_desc,
                    Some(mod_bar_reset(
                        "mod-font",
                        app.font_pref != d.font,
                        s,
                        cx.listener(|this, _, window, cx| {
                            this.set_font_preference(
                                default_cfg().font,
                                Some(window),
                                cx,
                            );
                        }),
                    )),
                    HeroSelect::new(&app.font_select)
                        .searchable(true)
                        .search_placeholder(s.font_search_placeholder)
                        .empty_label(s.font_no_results)
                        .w(rems(14.5))
                        .menu_max_h(px(300.)),
                    theme,
                    rtl,
                )
                .into_any_element(),
                hero_setting_row_owned(
                    icons::solar_linear_icon("folder-open"),
                    false,
                    s.font_file_title,
                    file_desc,
                    Some(mod_bar_reset(
                        "mod-font-file",
                        has_custom_file,
                        s,
                        cx.listener(|this, _, window, cx| {
                            this.set_font_preference(
                                crate::config::FontPreference::Default,
                                Some(window),
                                cx,
                            );
                        }),
                    )),
                    h_flex()
                        .gap_2()
                        .items_center()
                        .when(rtl, |this| this.flex_row_reverse())
                        .when(has_custom_file, |this| {
                            this.child(
                                HeroButton::new("reset-font-file")
                                    .sm()
                                    .ghost()
                                    .icon(IconName::RotateCcw)
                                    .label(s.font_reset_default)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_font_preference(
                                            crate::config::FontPreference::Default,
                                            Some(window),
                                            cx,
                                        );
                                    })),
                            )
                        })
                        .child(
                            HeroButton::new("choose-font-file")
                                .sm()
                                .outline()
                                .icon(IconName::FolderOpen)
                                .label(s.font_choose_file)
                                .disabled(app.picking_font_file)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.choose_font_file(window, cx);
                                })),
                        ),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        )
    };

    let content_width_card = {
        let width_value = match app.settings_content_width.max_width_rems() {
            Some(r) => format!(
                "{} px",
                (r * crate::ui_tweaks::BASE_FONT_SIZE_PX).round() as u32
            ),
            None => s.content_width_full.to_string(),
        };
        let mut width_group =
            HeroToggleButtonGroup::new("settings-content-width-group").full_width(true);
        for (ix, &width) in crate::config::SettingsContentWidth::ALL.iter().enumerate() {
            width_group = width_group.item(
                HeroToggleButton::new(("content-width", ix), width.display_label(s))
                    .selected(app.settings_content_width == width)
                    .on_select(cx.listener(move |this, _, _, cx| {
                        this.set_settings_content_width(width, cx);
                    })),
            );
        }
        HeroCard::new().surface_opacity(card_alpha).row(
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(setting_icon_badge(
                            icons::solar_linear_icon("maximize"),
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
                                        .child(title_with_mod(
                                            div()
                                                .text_sm()
                                                .font_medium()
                                                .text_color(hero.foreground)
                                                .child(crate::i18n::rtl_text(
                                                    s.content_width_title,
                                                    rtl,
                                                )),
                                            Some(mod_inline_reset(
                                                "mod-content-width",
                                                app.settings_content_width
                                                    != d.settings_content_width,
                                                s,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.set_settings_content_width(
                                                        d.settings_content_width,
                                                        cx,
                                                    );
                                                }),
                                            )),
                                            rtl,
                                        ))
                                        .when(
                                            app.is_setting_new("settings_content_width"),
                                            |row| row.child(new_item_chip(s)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_text(s.content_width_desc, rtl)),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(hero.muted)
                                .child(width_value),
                        ),
                )
                .child(width_group),
        )
    };

    v_flex()
        .w_full()
        .gap_5()
        .child(color_theme_section)
        .child(content_width_card)
        .child(menu_style_card)
        .child(settings_card(
            s.card_colors_glass,
            colors_glass_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(typography_card)
        .into_any_element()
}

pub(super) fn render_appearance_menu_theme_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let accent = if app.adapt_accent {
        app.diagnostics
            .accent_palette
            .map(|p| {
                let (r, g, b) = if theme.is_dark() {
                    p.hint_light
                } else {
                    p.hint_dark
                };
                Hsla::from(Rgba {
                    r: f32::from(r) / 255.0,
                    g: f32::from(g) / 255.0,
                    b: f32::from(b) / 255.0,
                    a: 1.0,
                })
            })
            .unwrap_or(hero.accent)
    } else {
        hero.accent
    };

    let mut group = HeroRadioGroup::new("menu-theme-grid").columns(2);
    for (ix, &menu_theme) in crate::config::MenuTheme::ALL.iter().enumerate() {
        group = group.child(
            HeroRadioCard::new(("menu-theme-card", ix), menu_theme.display_label(s))
                .description(appearance_menu_theme_desc(menu_theme, s))
                .preview(menu_theme_mini_thumb(menu_theme, theme, accent))
                .selected(app.menu_theme == menu_theme)
                .surface_opacity(card_alpha)
                .on_select(cx.listener(move |this, _, _, cx| {
                    this.set_menu_theme(menu_theme, cx);
                })),
        );
    }

    let d = default_cfg();
    v_flex()
        .w_full()
        .gap_5()
        .child(section_block_mod(
            s.menu_theme_title,
            Some(mod_inline_reset(
                "mod-menu-theme",
                app.menu_theme != d.menu_theme,
                s,
                cx.listener(move |this, _, _, cx| {
                    this.set_menu_theme(d.menu_theme, cx);
                }),
            )),
            group,
            theme,
            rtl,
        ))
        .into_any_element()
}

pub(super) fn render_appearance_icons_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let solar_secondary = crate::icons::resolve_solar_duotone_secondary(
        app.solar_duotone_color,
        app.solar_duotone_custom_color,
        app.diagnostics.accent_palette,
        theme.is_dark(),
        theme.primary,
    );

    let pack_preview_icons = [
        icons::MenuIconKind::Scissors,
        icons::MenuIconKind::Copy,
        icons::MenuIconKind::FolderPlus,
        icons::MenuIconKind::Wrench,
    ];
    let stage_bg = if theme.is_dark() {
        hero.background.opacity(0.62)
    } else {
        hero.default.opacity(0.50)
    };

    let mut pack_group = HeroRadioGroup::new("icon-pack-grid").columns(2);
    for (ix, &pack) in crate::config::IconPack::ALL.iter().enumerate() {
        let title = if pack == crate::config::IconPack::Solar {
            "Solar"
        } else {
            pack.display_label(s)
        };
        let preview = h_flex()
            .w_full()
            .h(px(48.))
            .rounded(hero.radius.lg)
            .bg(stage_bg)
            .border_1()
            .border_color(hero.border.opacity(0.45))
            .items_center()
            .justify_center()
            .gap_4()
            .when(rtl, |this| this.flex_row_reverse())
            .children(pack_preview_icons.into_iter().map(|kind| {
                icons::render_menu_icon(
                    kind,
                    pack,
                    app.solar_icon_style,
                    px(18.),
                    hero.foreground,
                    if pack == crate::config::IconPack::Solar {
                        solar_secondary
                    } else {
                        None
                    },
                    cx,
                )
            }));
        pack_group = pack_group.child(
            HeroRadioCard::new(("icon-pack-card", ix), title)
                .preview(preview)
                .selected(app.icon_pack == pack)
                .surface_opacity(card_alpha)
                .on_select(cx.listener(move |this, _, _, cx| {
                    this.set_icon_pack(pack, cx);
                })),
        );
    }

    let full_preview_strip = h_flex()
        .w_full()
        .justify_around()
        .items_center()
        .px_3()
        .py_3()
        .rounded(hero.radius.xl)
        .bg(stage_bg)
        .border_1()
        .border_color(hero.border.opacity(0.55))
        .when(rtl, |this| this.flex_row_reverse())
        .children(crate::icons::PREVIEW_ICONS.into_iter().map(|kind| {
            icons::render_menu_icon(
                kind,
                app.icon_pack,
                app.solar_icon_style,
                px(18.),
                hero.foreground,
                solar_secondary,
                cx,
            )
        }));

    let preview_card = settings_card(
        s.icon_preview_title,
        vec![
            v_flex()
                .w_full()
                .gap_2p5()
                .when(rtl, |this| this.items_end())
                .child(
                    div()
                        .text_xs()
                        .text_color(hero.muted)
                        .when(rtl, |this| this.text_right())
                        .child(crate::i18n::rtl_text(s.icon_preview_desc, rtl)),
                )
                .child(full_preview_strip)
                .into_any_element(),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    let solar_style_section = (app.icon_pack == crate::config::IconPack::Solar).then(|| {
        let mut style_group = HeroRadioGroup::new("solar-style-grid").columns(2);
        let style_icons = [
            icons::MenuIconKind::Scissors,
            icons::MenuIconKind::FolderPlus,
            icons::MenuIconKind::Wrench,
        ];
        for (ix, &style) in crate::config::SolarIconStyle::ALL.iter().enumerate() {
            let preview = h_flex()
                .w_full()
                .h(px(44.))
                .rounded(hero.radius.lg)
                .bg(stage_bg)
                .border_1()
                .border_color(hero.border.opacity(0.45))
                .items_center()
                .justify_center()
                .gap_4()
                .when(rtl, |this| this.flex_row_reverse())
                .children(style_icons.into_iter().map(|kind| {
                    icons::render_menu_icon(
                        kind,
                        crate::config::IconPack::Solar,
                        style,
                        px(18.),
                        hero.foreground,
                        if style.is_duotone() {
                            solar_secondary
                        } else {
                            None
                        },
                        cx,
                    )
                }));
            style_group = style_group.child(
                HeroRadioCard::new(("solar-style-card", ix), solar_style_label(style, s))
                    .preview(preview)
                    .selected(app.solar_icon_style == style)
                    .surface_opacity(card_alpha)
                    .on_select(cx.listener(move |this, _, _, cx| {
                        this.set_solar_icon_style(style, cx);
                    })),
            );
        }
        section_block_mod(
            s.solar_icon_style_title,
            Some(mod_inline_reset(
                "mod-solar-style",
                app.solar_icon_style != default_cfg().solar_icon_style,
                s,
                cx.listener(|this, _, _, cx| {
                    this.set_solar_icon_style(default_cfg().solar_icon_style, cx);
                }),
            )),
            style_group,
            theme,
            rtl,
        )
    });

    let solar_duotone_section = (app.icon_pack == crate::config::IconPack::Solar
        && app.solar_icon_style.is_duotone())
    .then(|| {
        let presets = crate::ui_tweaks::DEFAULT_PRESET_COLORS;
        let is_custom_mode = app.solar_duotone_color == crate::config::SolarDuotoneColor::Custom;
        let selected_duotone_preset = is_custom_mode.then_some(app.solar_duotone_custom_color);
        let duotone_custom_non_preset =
            is_custom_mode && !presets.contains(&app.solar_duotone_custom_color);

        let mut mode_toggle = HeroToggleButtonGroup::new("solar-duotone-color").full_width(true);
        for (ix, color_mode) in [
            crate::config::SolarDuotoneColor::CurrentColor,
            crate::config::SolarDuotoneColor::Accent,
            crate::config::SolarDuotoneColor::WindowsBlue,
        ]
        .into_iter()
        .enumerate()
        {
            let label = match color_mode {
                crate::config::SolarDuotoneColor::CurrentColor => s.solar_duotone_current,
                crate::config::SolarDuotoneColor::Accent => s.solar_duotone_accent,
                crate::config::SolarDuotoneColor::WindowsBlue => s.solar_duotone_windows_blue,
                crate::config::SolarDuotoneColor::Custom => unreachable!(),
            };
            mode_toggle = mode_toggle.item(
                HeroToggleButton::new(("duotone-mode", ix), label)
                    .selected(app.solar_duotone_color == color_mode)
                    .on_select(cx.listener(move |this, _, _, cx| {
                        this.set_solar_duotone_color(color_mode, cx);
                    })),
            );
        }

        let d_duotone = default_cfg();
        let duotone_modified = app.solar_duotone_color != d_duotone.solar_duotone_color
            || app.solar_duotone_custom_color != d_duotone.solar_duotone_custom_color;
        section_block_mod(
            s.solar_duotone_color_title,
            Some(mod_inline_reset(
                "mod-solar-duotone",
                duotone_modified,
                s,
                cx.listener(|this, _, window, cx| {
                    this.reset_solar_duotone(window, cx);
                }),
            )),
            HeroCard::new()
                .surface_opacity(card_alpha)
                .row(
                    v_flex()
                        .w_full()
                        .gap_3()
                        .when(rtl, |this| this.items_end())
                        .child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(hero.muted)
                                .when(rtl, |this| this.text_right())
                                .child(crate::i18n::rtl_text(s.solar_duotone_color_desc, rtl)),
                        )
                        .child(mode_toggle)
                        .child(
                            HeroColorSwatchPicker::new("solar-duotone-swatches")
                                .colors(presets)
                                .selected(selected_duotone_preset)
                                .with_size(HeroSwatchSize::Sm)
                                .on_change(cx.listener(|this, rgb, window, cx| {
                                    this.solar_duotone_picker
                                        .update(cx, |p, cx| p.set_color(*rgb, window, cx));
                                    this.set_solar_duotone_custom_color(*rgb, cx);
                                }))
                                .trailing(
                                    HeroColorPicker::new(
                                        "solar-duotone-picker",
                                        &app.solar_duotone_picker,
                                    )
                                    .presets(presets)
                                    .swatch_size(HeroSwatchSize::Sm)
                                    .trigger_label(s.color_custom)
                                    .hue_label(s.color_hue)
                                    .custom_active(duotone_custom_non_preset),
                                ),
                        ),
                ),
            theme,
            rtl,
        )
    });

    v_flex()
        .w_full()
        .gap_5()
        .child(section_block_mod(
            s.icon_pack_title,
            Some(mod_inline_reset(
                "mod-icon-pack",
                app.icon_pack != default_cfg().icon_pack,
                s,
                cx.listener(|this, _, _, cx| {
                    this.set_icon_pack(default_cfg().icon_pack, cx);
                }),
            )),
            pack_group,
            theme,
            rtl,
        ))
        .child(preview_card)
        .when_some(solar_style_section, |this, sec| this.child(sec))
        .when_some(solar_duotone_section, |this, sec| this.child(sec))
        .into_any_element()
}

pub(super) fn render_appearance_layout_motion_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let anim_disabled = app.menu_animation == crate::config::MenuAnimation::None;

    let anim_desc = match app.menu_animation {
        crate::config::MenuAnimation::None => s.anim_desc_none,
        crate::config::MenuAnimation::Windows => s.anim_desc_windows,
        crate::config::MenuAnimation::Fade => s.anim_desc_fade,
        crate::config::MenuAnimation::Slide => s.anim_desc_slide,
        crate::config::MenuAnimation::Staggered => s.anim_desc_staggered,
    };

    let d = default_cfg();
    let layout_card = settings_card(
        s.card_menu_layout,
        vec![
            icon_setting_row(
                "rows-3",
                s.menu_density_title,
                s.menu_density_desc,
                Some(mod_bar_reset(
                    "mod-menu-density",
                    app.menu_density != d.menu_density,
                    s,
                    cx.listener(move |this, _, _, cx| {
                        this.set_menu_density(d.menu_density, cx);
                    }),
                )),
                HeroToggleButtonGroup::new("menu-density-group")
                    .item(
                        HeroToggleButton::new("density-standard", s.density_standard)
                            .selected(app.menu_density == registry::MenuDensity::Standard)
                            .on_select(cx.listener(|this, _, _, cx| {
                                this.set_menu_density(registry::MenuDensity::Standard, cx);
                            })),
                    )
                    .item(
                        HeroToggleButton::new("density-compact", s.density_compact)
                            .selected(app.menu_density == registry::MenuDensity::Compact)
                            .on_select(cx.listener(|this, _, _, cx| {
                                this.set_menu_density(registry::MenuDensity::Compact, cx);
                            })),
                    ),
                theme,
                rtl,
            )
            .into_any_element(),
            icon_setting_row(
                "widget-2",
                s.quick_bar_icon_only_title,
                s.quick_bar_icon_only_desc,
                Some(mod_bar_reset(
                    "mod-quick-bar-icon-only",
                    app.quick_bar_icon_only != d.quick_bar_icon_only,
                    s,
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_quick_bar_icon_only(d.quick_bar_icon_only, cx);
                    }),
                )),
                HeroSwitch::new("quick-bar-icon-only")
                    .checked(app.quick_bar_icon_only)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_quick_bar_icon_only(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(setting_icon_badge(
                            icons::solar_linear_icon("keyboard"),
                            false,
                            theme,
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(title_with_mod(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(s.hotkey_hints_title, rtl)),
                                    Some(mod_inline_reset(
                                        "mod-hotkey-hint",
                                        app.hotkey_hint_style != d.hotkey_hint_style,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_hotkey_hint_style(d.hotkey_hint_style, cx);
                                        }),
                                    )),
                                    rtl,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_text(s.hotkey_hints_desc, rtl)),
                                ),
                        ),
                )
                .child(
                    HeroToggleButtonGroup::new("hotkey-hint-group")
                        .full_width(true)
                        .item(
                            HeroToggleButton::new("hotkey-off", s.hotkey_off)
                                .selected(
                                    app.hotkey_hint_style == crate::config::HotkeyHintStyle::Off,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_hotkey_hint_style(
                                        crate::config::HotkeyHintStyle::Off,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("hotkey-underline", s.hotkey_underline)
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Underline,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_hotkey_hint_style(
                                        crate::config::HotkeyHintStyle::Underline,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("hotkey-accent", s.hotkey_accent)
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Accent,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_hotkey_hint_style(
                                        crate::config::HotkeyHintStyle::Accent,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("hotkey-keycaps", s.hotkey_keycaps)
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Keycaps,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_hotkey_hint_style(
                                        crate::config::HotkeyHintStyle::Keycaps,
                                        cx,
                                    );
                                })),
                        ),
                )
                .into_any_element(),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    let motion_card = settings_card(
        s.card_motion,
        vec![
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap_3()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(setting_icon_badge(
                            icons::solar_linear_icon("sparkles"),
                            false,
                            theme,
                        ))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(title_with_mod(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(s.open_animation_title, rtl)),
                                    Some(mod_inline_reset(
                                        "mod-menu-animation",
                                        app.menu_animation != d.menu_animation,
                                        s,
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_menu_animation(d.menu_animation, cx);
                                        }),
                                    )),
                                    rtl,
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_text(anim_desc, rtl)),
                                ),
                        ),
                )
                .child(
                    HeroToggleButtonGroup::new("menu-animation-group")
                        .full_width(true)
                        .item(
                            HeroToggleButton::new("anim-none", s.anim_none)
                                .selected(app.menu_animation == crate::config::MenuAnimation::None)
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_menu_animation(
                                        crate::config::MenuAnimation::None,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("anim-windows", s.anim_windows)
                                .selected(
                                    app.menu_animation == crate::config::MenuAnimation::Windows,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_menu_animation(
                                        crate::config::MenuAnimation::Windows,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("anim-fade", s.anim_fade)
                                .selected(app.menu_animation == crate::config::MenuAnimation::Fade)
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_menu_animation(
                                        crate::config::MenuAnimation::Fade,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("anim-slide", s.anim_slide)
                                .selected(app.menu_animation == crate::config::MenuAnimation::Slide)
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_menu_animation(
                                        crate::config::MenuAnimation::Slide,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("anim-staggered", s.anim_staggered)
                                .selected(
                                    app.menu_animation == crate::config::MenuAnimation::Staggered,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_menu_animation(
                                        crate::config::MenuAnimation::Staggered,
                                        cx,
                                    );
                                })),
                        ),
                )
                .into_any_element(),
            div()
                .w_full()
                .when(anim_disabled, |this| this.opacity(hero.disabled_opacity))
                .child(icon_setting_row(
                    "speedometer-middle",
                    s.animation_speed_title,
                    s.animation_speed_desc,
                    Some(mod_bar_reset(
                        "mod-animation-speed",
                        app.animation_speed != d.animation_speed,
                        s,
                        cx.listener(move |this, _, _, cx| {
                            this.set_animation_speed(d.animation_speed, cx);
                        }),
                    )),
                    HeroToggleButtonGroup::new("animation-speed-group")
                        .disabled(anim_disabled)
                        .item(
                            HeroToggleButton::new("speed-snappy", s.speed_snappy)
                                .selected(
                                    app.animation_speed == crate::config::AnimationSpeed::Snappy,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_animation_speed(
                                        crate::config::AnimationSpeed::Snappy,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("speed-smooth", s.speed_smooth)
                                .selected(
                                    app.animation_speed == crate::config::AnimationSpeed::Smooth,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_animation_speed(
                                        crate::config::AnimationSpeed::Smooth,
                                        cx,
                                    );
                                })),
                        )
                        .item(
                            HeroToggleButton::new("speed-relaxed", s.speed_relaxed)
                                .selected(
                                    app.animation_speed == crate::config::AnimationSpeed::Relaxed,
                                )
                                .on_select(cx.listener(|this, _, _, cx| {
                                    this.set_animation_speed(
                                        crate::config::AnimationSpeed::Relaxed,
                                        cx,
                                    );
                                })),
                        ),
                    theme,
                    rtl,
                ))
                .into_any_element(),
        ],
        theme,
        rtl,
        app.window_opacity,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(layout_card)
        .child(motion_card)
        .into_any_element()
}
