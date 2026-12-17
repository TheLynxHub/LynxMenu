use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Selectable as _, Sizable as _, Theme, TitleBar,
    WindowExt as _,
    alert::Alert,
    button::{Button, ButtonGroup, ButtonVariant, ButtonVariants as _},
    description_list::{DescriptionItem, DescriptionList},
    h_flex,
    kbd::Kbd,
    notification::Notification,
    scroll::ScrollableElement as _,
    select::Select,
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem},
    slider::{Slider, SliderState},
    status_bar::StatusBar,
    switch::Switch,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::{
    AnyElement, Context, Entity, Half as _, Hsla, InteractiveElement as _, IntoElement, Keystroke,
    ObjectFit, ParentElement as _, Rgba, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px, relative,
    rems,
};

use crate::{
    LynxMenuApp, NavAppearance, NavGeneral, NavShortcuts, NavSystem, QuitApp, i18n::Strings,
    registry,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AppPage {
    #[default]
    General,
    Appearance,
    Shortcuts,
    Integration,
}

impl AppPage {
    fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::General => s.page_general_title,
            Self::Appearance => s.page_appearance_title,
            Self::Shortcuts => s.page_shortcuts_title,
            Self::Integration => s.page_integration_title,
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::General => s.page_general_subtitle,
            Self::Appearance => s.page_appearance_subtitle,
            Self::Shortcuts => s.page_shortcuts_subtitle,
            Self::Integration => s.page_integration_subtitle,
        }
    }
}

pub(crate) fn render_app(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let rtl = app.is_rtl();

    v_flex()
        .size_full()
        .font_family(theme.font_family.clone())
        .text_color(theme.foreground)
        .track_focus(&app.focus_handle)
        .key_context("LynxMenuApp")
        .on_action(
            cx.listener(|this, _: &NavGeneral, _, cx| this.select_page(AppPage::General, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavAppearance, _, cx| this.select_page(AppPage::Appearance, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavShortcuts, _, cx| this.select_page(AppPage::Shortcuts, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavSystem, _, cx| this.select_page(AppPage::Integration, cx)),
        )
        .on_action(cx.listener(|this, _: &QuitApp, _, cx| this.quit_app(cx)))
        .child(render_title_bar(app, cx))
        .child(
            h_flex()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .when(rtl, |this| this.flex_row_reverse())
                .child(render_sidebar(app, cx))
                .child(render_main_pane(app, window, cx)),
        )
        .child(render_status_bar(app, cx))
}

fn scaled_surface_opacity(window_opacity: u8, default_layer: f32) -> f32 {
    let base = f32::from(window_opacity.min(100)) / 100.0;
    (base * (default_layer / 0.84)).clamp(0.0, 1.0)
}

fn window_surface_bg(theme: &Theme, window_opacity: u8, default_layer: f32) -> Hsla {
    let alpha = scaled_surface_opacity(window_opacity, default_layer);
    if theme.is_dark() {
        theme.group_box.opacity(alpha)
    } else {
        theme.popover.opacity(alpha)
    }
}

fn render_title_bar(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let bar_bg = window_surface_bg(theme, app.window_opacity, 0.65);

    // Keep TitleBar strictly non-interactive so Windows HTCAPTION dragging works across the bar.
    TitleBar::new()
        .bg(bar_bg)
        .text_color(theme.foreground)
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .when_some(app.brand_icon.clone(), |this, icon| {
                    this.child(
                        img(icon)
                            // Raster brand icon boundary (18x18 DIP matches native Win11 caption icon).
                            .size(px(18.))
                            .object_fit(ObjectFit::Contain)
                            .flex_shrink_0(),
                    )
                })
                .child(div().text_xs().font_semibold().child("LynxMenu"))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.foreground.opacity(0.72))
                        .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                ),
        )
}

fn render_sidebar(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let page = app.active_page;
    let s = app.language.strings();

    let settings_menu = SidebarMenu::new()
        .child(
            SidebarMenuItem::new(s.page_general_title)
                .icon(Icon::new(IconName::SlidersHorizontal))
                .active(page == AppPage::General)
                .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::General, cx))),
        )
        .child(
            SidebarMenuItem::new(s.page_appearance_title)
                .icon(Icon::new(IconName::Palette))
                .active(page == AppPage::Appearance)
                .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::Appearance, cx))),
        )
        .child(
            SidebarMenuItem::new(s.page_shortcuts_title)
                .icon(Icon::new(IconName::Keyboard))
                .active(page == AppPage::Shortcuts)
                .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::Shortcuts, cx))),
        );

    let system_menu = SidebarMenu::new().child(
        SidebarMenuItem::new(s.page_integration_title)
            .icon(Icon::new(IconName::Activity))
            .active(page == AppPage::Integration)
            .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::Integration, cx))),
    );

    let theme = cx.theme();
    let sidebar_bg = window_surface_bg(theme, app.window_opacity, 0.77);
    Sidebar::new("lynxmenu-sidebar")
        .w(rems(13.5))
        .bg(sidebar_bg)
        .collapsible(false)
        .child(SidebarGroup::new(s.sidebar_settings).child(settings_menu))
        .child(SidebarGroup::new(s.sidebar_system).child(system_menu))
}

fn render_main_pane(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let page = app.active_page;
    let s = app.language.strings();
    let rtl = app.is_rtl();

    let header_action = (page == AppPage::Integration).then(|| {
        Button::new("refresh-diagnostics")
            .small()
            .outline()
            .icon(IconName::RefreshCw)
            .label(s.refresh)
            .on_click(cx.listener(|this, _, window, cx| {
                this.refresh_diagnostics(cx);
                let s = this.language.strings();
                window.push_notification(
                    Notification::info(s.diagnostics_updated).title(s.page_integration_title),
                    cx,
                );
            }))
    });

    let page_body = match page {
        AppPage::General => render_general_page(app, cx).into_any_element(),
        AppPage::Appearance => render_appearance_page(app, cx).into_any_element(),
        AppPage::Shortcuts => render_shortcuts_page(app, cx).into_any_element(),
        AppPage::Integration => render_integration_page(app, window, cx).into_any_element(),
    };

    let theme = cx.theme();
    let pane_bg = window_surface_bg(theme, app.window_opacity, 0.84);
    v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(pane_bg)
        .child(
            h_flex()
                .flex_shrink_0()
                .justify_between()
                .items_center()
                .gap_4()
                .px_6()
                .py_4()
                .border_b_1()
                .border_color(theme.border)
                .when(rtl, |this| this.flex_row_reverse())
                .child(
                    v_flex()
                        .gap_0p5()
                        .min_w_0()
                        .when(rtl, |this| this.items_end().text_right())
                        .child(div().text_lg().font_semibold().child(page.title(s)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.foreground.opacity(0.82))
                                .child(page.subtitle(s)),
                        ),
                )
                .when_some(header_action, |this, btn| this.child(btn)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .id(("page-scroll", page as usize))
                .child(
                    v_flex()
                        .w_full()
                        .max_w(rems(46.))
                        .px_6()
                        .py_5()
                        .gap_6()
                        .child(page_body),
                ),
        )
}

fn render_status_bar(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let (status_text, dot_color) = if !app.installed {
        (s.status_not_installed, theme.muted_foreground)
    } else if !app.enabled {
        (s.status_paused, theme.warning)
    } else if app.diagnostics.explorer_hook_loaded {
        (s.status_active_hooked, theme.success)
    } else {
        (s.status_active_waiting, theme.info)
    };

    let status_el = h_flex()
        .gap_2()
        .items_center()
        .when(rtl, |this| this.flex_row_reverse())
        .child(div().size_2().rounded_full().bg(dot_color))
        .child(status_text);

    let bypass_el = h_flex()
        .gap_1p5()
        .items_center()
        .when(rtl, |this| this.flex_row_reverse())
        .child(s.status_bypass_prefix)
        .child(key_cap("Ctrl", theme))
        .child(s.status_bypass_suffix);

    let status_bg = window_surface_bg(theme, app.window_opacity, 0.65);
    let bar = StatusBar::new()
        .bg(status_bg)
        .text_color(theme.foreground.opacity(0.84))
        .px_3()
        .py_1p5();
    if rtl {
        bar.left(bypass_el).right(status_el)
    } else {
        bar.left(status_el).right(bypass_el)
    }
}

fn render_general_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let active = app.installed && app.enabled;

    v_flex()
        .w_full()
        .gap_6()
        .when(!app.installed, |this| {
            this.child(
                v_flex()
                    .gap_3()
                    .when(rtl, |this| this.items_end())
                    .child(
                        Alert::warning("hook-not-installed", s.hook_not_installed_body)
                            .title(s.hook_not_installed_title)
                            .small(),
                    )
                    .child(
                        h_flex().gap_2().child(
                            Button::new("general-install-hook")
                                .primary()
                                .small()
                                .icon(IconName::PlugZap)
                                .label(s.install_hook)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.install_hook(Some(window), cx);
                                })),
                        ),
                    ),
            )
        })
        .when_some(app.hook_error.clone(), |this, err| {
            this.child(
                Alert::error("general-hook-error", err)
                    .title(s.action_failed_title)
                    .small()
                    .on_close(cx.listener(|this, _, _, cx| {
                        this.hook_error = None;
                        cx.notify();
                    })),
            )
        })
        .child(settings_card(
            s.card_context_menu,
            vec![
                setting_row(
                    s.replace_win11_menu_title,
                    if app.installed {
                        s.replace_win11_menu_desc_installed
                    } else {
                        s.replace_win11_menu_desc_uninstalled
                    },
                    Switch::new("enable-lynxmenu")
                        .checked(app.enabled)
                        .disabled(!app.installed)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_enabled(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.replace_taskbar_menu_title,
                    s.replace_taskbar_menu_desc,
                    Switch::new("taskbar-menus")
                        .checked(app.taskbar_menus)
                        .disabled(!active)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_taskbar_menus(*next, cx);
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
        .child(settings_card(
            s.card_startup_tray,
            vec![
                setting_row(
                    s.auto_startup_title,
                    s.auto_startup_desc,
                    Switch::new("auto-startup")
                        .checked(app.auto_startup)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_auto_startup(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.start_in_tray_title,
                    s.start_in_tray_desc,
                    Switch::new("start-in-tray")
                        .checked(app.start_in_tray)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_start_in_tray(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.close_to_tray_title,
                    s.close_to_tray_desc,
                    Switch::new("close-to-tray")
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
                setting_row(
                    s.language_title,
                    s.language_desc,
                    Select::new(&app.language_select).small().w(rems(13.5)),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ];
            if app.language.is_rtl() {
                language_rows.push(
                    setting_row(
                        s.rtl_layout_title,
                        s.rtl_layout_desc,
                        Switch::new("rtl-layout")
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

fn render_appearance_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let accent_swatch = app.diagnostics.accent_palette.map(|p| {
        let (r, g, b) = if theme.is_dark() { p.dark } else { p.light };
        // Audited data color: directly displays the user's Windows AccentPalette stop.
        Rgba {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: 1.0,
        }
    });

    v_flex()
        .w_full()
        .gap_6()
        .child(settings_card(
            s.card_theme_glass,
            vec![
                setting_row(
                    s.color_theme_title,
                    s.color_theme_desc,
                    ButtonGroup::new("theme-mode")
                        .small()
                        .outline()
                        .child(
                            Button::new("theme-system")
                                .label(s.theme_system)
                                .selected(app.theme_pref == registry::ThemePreference::System),
                        )
                        .child(
                            Button::new("theme-light")
                                .label(s.theme_light)
                                .selected(app.theme_pref == registry::ThemePreference::Light),
                        )
                        .child(
                            Button::new("theme-dark")
                                .label(s.theme_dark)
                                .selected(app.theme_pref == registry::ThemePreference::Dark),
                        )
                        .on_click(cx.listener(|this, indices: &Vec<usize>, window, cx| {
                            let pref = match indices.first().copied() {
                                Some(0) => registry::ThemePreference::System,
                                Some(1) => registry::ThemePreference::Light,
                                Some(2) => registry::ThemePreference::Dark,
                                _ => return,
                            };
                            this.set_theme_preference(pref, window, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.adapt_accent_title,
                    s.adapt_accent_desc,
                    h_flex()
                        .gap_2p5()
                        .items_center()
                        .when(rtl, |this| this.flex_row_reverse())
                        .when_some(accent_swatch, |this, swatch| {
                            this.child(
                                div()
                                    .size_4()
                                    .rounded_full()
                                    .bg(swatch)
                                    .border_1()
                                    .border_color(theme.border)
                                    .when(!app.adapt_accent, |s| s.opacity(0.45)),
                            )
                        })
                        .child(
                            Switch::new("adapt-accent")
                                .checked(app.adapt_accent)
                                .on_change(cx.listener(|this, next, _, cx| {
                                    this.toggle_adapt_accent(*next, cx);
                                })),
                        ),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.window_opacity_title,
                    s.window_opacity_desc,
                    opacity_slider_control(
                        &app.window_opacity_slider,
                        app.window_opacity,
                        theme,
                        rtl,
                    ),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.menu_opacity_title,
                    s.menu_opacity_desc,
                    opacity_slider_control(&app.menu_opacity_slider, app.menu_opacity, theme, rtl),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_menu_layout,
            vec![
                setting_row(
                    s.menu_density_title,
                    s.menu_density_desc,
                    ButtonGroup::new("menu-density")
                        .small()
                        .outline()
                        .child(
                            Button::new("density-standard")
                                .label(s.density_standard)
                                .selected(app.menu_density == registry::MenuDensity::Standard),
                        )
                        .child(
                            Button::new("density-compact")
                                .label(s.density_compact)
                                .selected(app.menu_density == registry::MenuDensity::Compact),
                        )
                        .on_click(cx.listener(|this, indices: &Vec<usize>, _, cx| {
                            let density = match indices.first().copied() {
                                Some(0) => registry::MenuDensity::Standard,
                                Some(1) => registry::MenuDensity::Compact,
                                _ => return,
                            };
                            this.set_menu_density(density, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.hotkey_hints_title,
                    s.hotkey_hints_desc,
                    ButtonGroup::new("hotkey-hint-style")
                        .small()
                        .outline()
                        .child(
                            Button::new("hotkey-off").label(s.hotkey_off).selected(
                                app.hotkey_hint_style == crate::config::HotkeyHintStyle::Off,
                            ),
                        )
                        .child(
                            Button::new("hotkey-underline")
                                .label(s.hotkey_underline)
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Underline,
                                ),
                        )
                        .child(
                            Button::new("hotkey-accent")
                                .label(s.hotkey_accent)
                                .selected(
                                    app.hotkey_hint_style == crate::config::HotkeyHintStyle::Accent,
                                ),
                        )
                        .child(
                            Button::new("hotkey-keycaps")
                                .label(s.hotkey_keycaps)
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Keycaps,
                                ),
                        )
                        .on_click(cx.listener(|this, indices: &Vec<usize>, _, cx| {
                            let style = match indices.first().copied() {
                                Some(0) => crate::config::HotkeyHintStyle::Off,
                                Some(1) => crate::config::HotkeyHintStyle::Underline,
                                Some(2) => crate::config::HotkeyHintStyle::Accent,
                                Some(3) => crate::config::HotkeyHintStyle::Keycaps,
                                _ => return,
                            };
                            this.set_hotkey_hint_style(style, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                {
                    let anim_desc = match app.menu_animation {
                        crate::config::MenuAnimation::None => s.anim_desc_none,
                        crate::config::MenuAnimation::Windows => s.anim_desc_windows,
                        crate::config::MenuAnimation::Fade => s.anim_desc_fade,
                        crate::config::MenuAnimation::Slide => s.anim_desc_slide,
                        crate::config::MenuAnimation::Staggered => s.anim_desc_staggered,
                    };
                    v_flex()
                        .w_full()
                        .gap_2p5()
                        .when(rtl, |this| this.items_end())
                        .child(
                            v_flex()
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(div().text_sm().font_medium().child(s.open_animation_title))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(anim_desc),
                                ),
                        )
                        .child(
                            ButtonGroup::new("menu-animation")
                                .small()
                                .outline()
                                .child(Button::new("anim-none").label(s.anim_none).selected(
                                    app.menu_animation == crate::config::MenuAnimation::None,
                                ))
                                .child(Button::new("anim-windows").label(s.anim_windows).selected(
                                    app.menu_animation == crate::config::MenuAnimation::Windows,
                                ))
                                .child(Button::new("anim-fade").label(s.anim_fade).selected(
                                    app.menu_animation == crate::config::MenuAnimation::Fade,
                                ))
                                .child(Button::new("anim-slide").label(s.anim_slide).selected(
                                    app.menu_animation == crate::config::MenuAnimation::Slide,
                                ))
                                .child(
                                    Button::new("anim-staggered")
                                        .label(s.anim_staggered)
                                        .selected(
                                            app.menu_animation
                                                == crate::config::MenuAnimation::Staggered,
                                        ),
                                )
                                .on_click(cx.listener(|this, indices: &Vec<usize>, _, cx| {
                                    let animation = match indices.first().copied() {
                                        Some(0) => crate::config::MenuAnimation::None,
                                        Some(1) => crate::config::MenuAnimation::Windows,
                                        Some(2) => crate::config::MenuAnimation::Fade,
                                        Some(3) => crate::config::MenuAnimation::Slide,
                                        Some(4) => crate::config::MenuAnimation::Staggered,
                                        _ => return,
                                    };
                                    this.set_menu_animation(animation, cx);
                                })),
                        )
                        .into_any_element()
                },
                setting_row(
                    s.animation_speed_title,
                    s.animation_speed_desc,
                    ButtonGroup::new("animation-speed")
                        .small()
                        .outline()
                        .child(
                            Button::new("speed-snappy").label(s.speed_snappy).selected(
                                app.animation_speed == crate::config::AnimationSpeed::Snappy,
                            ),
                        )
                        .child(
                            Button::new("speed-smooth").label(s.speed_smooth).selected(
                                app.animation_speed == crate::config::AnimationSpeed::Smooth,
                            ),
                        )
                        .child(
                            Button::new("speed-relaxed")
                                .label(s.speed_relaxed)
                                .selected(
                                    app.animation_speed == crate::config::AnimationSpeed::Relaxed,
                                ),
                        )
                        .on_click(cx.listener(|this, indices: &Vec<usize>, _, cx| {
                            let speed = match indices.first().copied() {
                                Some(0) => crate::config::AnimationSpeed::Snappy,
                                Some(1) => crate::config::AnimationSpeed::Smooth,
                                Some(2) => crate::config::AnimationSpeed::Relaxed,
                                _ => return,
                            };
                            this.set_animation_speed(speed, cx);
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
}

fn render_shortcuts_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();

    v_flex()
        .w_full()
        .gap_6()
        .child(settings_card(
            s.card_shell_triggers,
            vec![
                setting_row(
                    s.bypass_once_title,
                    s.bypass_once_desc,
                    combo_hint("Ctrl", s.key_right_click, theme, rtl),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.extended_menu_title,
                    s.extended_menu_desc,
                    combo_hint("Shift", s.key_right_click, theme, rtl),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.power_user_menu_title,
                    s.power_user_menu_desc,
                    kbd_hint("cmd-x", theme),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.exit_on_close_title,
                    s.exit_on_close_desc,
                    combo_hint("Ctrl", s.key_close, theme, rtl),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_app_shortcuts,
            vec![
                setting_row(
                    s.page_general_title,
                    s.shortcut_general_desc,
                    kbd_hint("ctrl-1", theme),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_appearance_title,
                    s.shortcut_appearance_desc,
                    kbd_hint("ctrl-2", theme),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_shortcuts_title,
                    s.shortcut_shortcuts_desc,
                    kbd_hint("ctrl-3", theme),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_integration_title,
                    s.shortcut_integration_desc,
                    kbd_hint("ctrl-4", theme),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.shortcut_quit_title,
                    s.shortcut_quit_desc,
                    kbd_hint("ctrl-q", theme),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        ))
}

fn render_integration_page(
    app: &LynxMenuApp,
    _window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let lang = app.language;
    let s = lang.strings();
    let rtl = app.is_rtl();
    let diag = &app.diagnostics;

    let dll_path_str = diag.hook_dll_path.display().to_string();
    let dll_status = if diag.hook_dll_exists {
        lang.fmt_found_path(&dll_path_str)
    } else {
        lang.fmt_missing_path(&dll_path_str)
    };
    let handler_status = match diag.registered_dll_path.as_deref() {
        Some(path) if diag.registered_path_matches => lang.fmt_registered_path(path),
        Some(path) => lang.fmt_mismatch_path(path),
        None => s.diag_not_registered.to_string(),
    };
    let win11_status = if diag.win11_override_active {
        s.diag_win11_active.to_string()
    } else {
        s.diag_win11_inactive.to_string()
    };
    let explorer_status = if diag.explorer_hook_loaded {
        s.diag_explorer_loaded.to_string()
    } else if app.installed && app.enabled {
        s.diag_explorer_pending.to_string()
    } else {
        s.diag_explorer_not_loaded.to_string()
    };
    let log_summary = match diag.debug_log_bytes {
        Some(bytes) if bytes > 0 => lang.fmt_log_size(&format_bytes(bytes)),
        _ => lang.fmt_log_empty(),
    };

    let entity_uninstall = cx.entity().clone();
    let entity_restart = cx.entity().clone();
    let entity_reset = cx.entity().clone();

    v_flex()
        .w_full()
        .gap_6()
        .when(app.installed && !diag.registered_path_matches, |this| {
            this.child(
                Alert::warning("dll-path-mismatch", s.dll_mismatch_body)
                    .title(s.dll_mismatch_title)
                    .small(),
            )
        })
        .when(
            app.installed && app.enabled && !diag.explorer_hook_loaded,
            |this| {
                this.child(
                    Alert::info("explorer-not-loaded", s.waiting_explorer_body)
                        .title(s.waiting_explorer_title)
                        .small(),
                )
            },
        )
        .when_some(app.hook_error.clone(), |this, err| {
            this.child(
                Alert::error("system-hook-error", err)
                    .title(s.action_failed_title)
                    .small()
                    .on_close(cx.listener(|this, _, _, cx| {
                        this.hook_error = None;
                        cx.notify();
                    })),
            )
        })
        .child(settings_card(
            s.card_shell_hook,
            vec![
                v_flex()
                    .w_full()
                    .gap_3()
                    .when(rtl, |this| this.items_end())
                    .child(
                        v_flex()
                            .gap_0p5()
                            .when(rtl, |this| this.items_end().text_right())
                            .child(div().text_sm().font_medium().child(s.per_user_reg_title))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(s.per_user_reg_desc),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .when(rtl, |this| this.flex_row_reverse())
                            .when(!app.installed || !diag.registered_path_matches, |this| {
                                this.child(
                                    Button::new("install-hook")
                                        .primary()
                                        .small()
                                        .icon(IconName::PlugZap)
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
                                    Button::new("reattach-explorer")
                                        .outline()
                                        .small()
                                        .icon(IconName::Plug)
                                        .label(s.reattach_explorer)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.reattach_explorer(window, cx);
                                        })),
                                )
                            })
                            .child(
                                Button::new("restart-explorer")
                                    .outline()
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .loading(app.restarting_explorer)
                                    .label(if app.restarting_explorer {
                                        s.restarting_explorer
                                    } else {
                                        s.restart_explorer_ellipsis
                                    })
                                    .on_click(move |_, window, cx| {
                                        let entity = entity_restart.clone();
                                        window.open_alert_dialog(cx, move |alert, _, _| {
                                            let entity = entity.clone();
                                            alert
                                                .centered()
                                                .title(s.restart_explorer_confirm_title)
                                                .description(s.restart_explorer_confirm_body)
                                                .confirm()
                                                .ok_text(s.restart_explorer_confirm_ok)
                                                .ok_variant(ButtonVariant::Primary)
                                                .on_ok(move |_, window, cx| {
                                                    entity.update(cx, |this, cx| {
                                                        this.restart_explorer(Some(window), cx);
                                                    });
                                                    true
                                                })
                                        });
                                    }),
                            )
                            .when(app.installed, |this| {
                                this.child(
                                    Button::new("uninstall-hook")
                                        .danger()
                                        .small()
                                        .icon(IconName::Trash)
                                        .label(s.uninstall_hook_ellipsis)
                                        .on_click(move |_, window, cx| {
                                            let entity = entity_uninstall.clone();
                                            window.open_alert_dialog(cx, move |alert, _, _| {
                                                let entity = entity.clone();
                                                alert
                                                    .centered()
                                                    .title(s.uninstall_confirm_title)
                                                    .description(s.uninstall_confirm_body)
                                                    .confirm()
                                                    .ok_text(s.uninstall_confirm_ok)
                                                    .ok_variant(ButtonVariant::Danger)
                                                    .on_ok(move |_, window, cx| {
                                                        entity.update(cx, |this, cx| {
                                                            this.uninstall_hook(Some(window), cx);
                                                        });
                                                        true
                                                    })
                                            });
                                        }),
                                )
                            }),
                    )
                    .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(section_block(
            s.section_diagnostics,
            DescriptionList::horizontal()
                .columns(1)
                .label_width(rems(10.5))
                .small()
                .child(
                    DescriptionItem::new(s.diag_hook_dll)
                        .value(mono_value("diag-dll", dll_status, theme)),
                )
                .child(DescriptionItem::new(s.diag_com_handler).value(mono_value(
                    "diag-handler",
                    handler_status,
                    theme,
                )))
                .child(DescriptionItem::new(s.diag_win11_override).value(win11_status))
                .child(DescriptionItem::new(s.diag_explorer_module).value(explorer_status))
                .child(DescriptionItem::new(s.diag_named_pipe).value(mono_value(
                    "diag-pipe",
                    diag.pipe_name.to_string(),
                    theme,
                ))),
            theme,
            rtl,
        ))
        .child(settings_card(
            s.card_troubleshooting,
            vec![
                setting_row(
                    s.trace_logging_title,
                    s.trace_logging_desc,
                    Switch::new("debug-logging")
                        .checked(app.debug_logging)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_debug_logging(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row_owned(
                    s.hook_log_file_title,
                    log_summary,
                    h_flex()
                        .gap_2()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(
                            Button::new("open-debug-log")
                                .outline()
                                .small()
                                .icon(IconName::ExternalLink)
                                .label(s.open_log)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_debug_log(window, cx);
                                })),
                        )
                        .child(
                            Button::new("clear-debug-log")
                                .ghost()
                                .small()
                                .label(s.clear_log)
                                .disabled(diag.debug_log_bytes.unwrap_or(0) == 0)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_debug_log(window, cx);
                                })),
                        ),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.reset_prefs_title,
                    s.reset_prefs_desc,
                    Button::new("reset-preferences")
                        .outline()
                        .small()
                        .icon(IconName::RotateCcw)
                        .label(s.reset_ellipsis)
                        .on_click(move |_, window, cx| {
                            let entity = entity_reset.clone();
                            window.open_alert_dialog(cx, move |alert, _, _| {
                                let entity = entity.clone();
                                alert
                                    .centered()
                                    .title(s.reset_confirm_title)
                                    .description(s.reset_confirm_body)
                                    .confirm()
                                    .ok_text(s.reset_confirm_ok)
                                    .ok_variant(ButtonVariant::Danger)
                                    .on_ok(move |_, window, cx| {
                                        entity.update(cx, |this, cx| {
                                            this.reset_preferences(window, cx);
                                        });
                                        true
                                    })
                            });
                        }),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        ))
}

fn section_block(
    title: &'static str,
    content: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    v_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(theme.foreground.opacity(0.82))
                .when(rtl, |this| this.text_right())
                .child(title),
        )
        .child(content)
}

fn opacity_slider_control(
    state: &Entity<SliderState>,
    value: u8,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    h_flex()
        .gap_3()
        .items_center()
        .when(rtl, |this| this.flex_row_reverse())
        .child(Slider::new(state).w(rems(9.5)))
        .child(
            div()
                .w(rems(2.5))
                .text_xs()
                .text_color(theme.muted_foreground)
                .when(!rtl, |this| this.text_right())
                .child(format!("{value}%")),
        )
}

fn settings_card(
    title: &'static str,
    rows: Vec<AnyElement>,
    theme: &Theme,
    rtl: bool,
    window_opacity: u8,
) -> impl IntoElement {
    let border = theme.border.opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY);
    let card_bg = if theme.is_dark() {
        theme.secondary.opacity(scaled_surface_opacity(
            window_opacity,
            crate::ui_tweaks::SETTINGS_CARD_OPACITY_DARK,
        ))
    } else {
        theme.popover.opacity(scaled_surface_opacity(
            window_opacity,
            crate::ui_tweaks::SETTINGS_CARD_OPACITY_LIGHT,
        ))
    };
    let card = v_flex()
        .w_full()
        .rounded(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
        .bg(card_bg)
        .text_color(theme.foreground)
        .border_1()
        .border_color(border)
        .children(rows.into_iter().enumerate().map(move |(ix, row)| {
            div()
                .w_full()
                .px_4()
                .py_3p5()
                .when(ix > 0, |this| this.border_t_1().border_color(border))
                .child(row)
        }));

    section_block(title, card, theme, rtl)
}

fn setting_row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    setting_row_owned(title, description.to_string(), control, theme, rtl)
}

fn setting_row_owned(
    title: &'static str,
    description: String,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_4()
        .when(rtl, |this| this.flex_row_reverse())
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .when(rtl, |this| this.items_end().text_right())
                .child(div().text_sm().font_medium().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.foreground.opacity(0.82))
                        .child(description),
                ),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
}

fn combo_hint(
    modifier: &'static str,
    action: &'static str,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    h_flex()
        .gap_1()
        .items_center()
        .when(rtl, |this| this.flex_row_reverse())
        .child(key_cap(modifier, theme))
        .child(
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("+ {action}")),
        )
}

fn key_cap(label: &'static str, theme: &Theme) -> impl IntoElement {
    div()
        .text_color(theme.foreground.opacity(0.85))
        .bg(theme.secondary.opacity(0.55))
        .border_1()
        .border_color(theme.border)
        .py_0p5()
        .px_1p5()
        .min_w_5()
        .text_center()
        .rounded(theme.radius.half())
        .line_height(relative(1.))
        .text_xs()
        .flex_shrink_0()
        .child(label)
}

fn kbd_hint(stroke: &'static str, theme: &Theme) -> impl IntoElement {
    match Keystroke::parse(stroke) {
        Ok(ks) => Kbd::new(ks).outline().into_any_element(),
        Err(_) => key_cap(stroke, theme).into_any_element(),
    }
}

fn mono_value(id: &'static str, value: String, theme: &Theme) -> AnyElement {
    let text = SharedString::from(value);
    let tooltip_text = text.clone();
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .text_xs()
        .font_family(theme.mono_font_family.clone())
        .text_color(theme.foreground)
        .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
        .child(text)
        .into_any_element()
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::Keystroke;
    use gpui_kit::component::kbd::Kbd;

    use super::format_bytes;

    #[test]
    fn formats_log_sizes_cleanly() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn windows_shortcuts_format_consistently() {
        assert_eq!(Kbd::format(&Keystroke::parse("ctrl-1").unwrap()), "Ctrl+1");
        assert_eq!(Kbd::format(&Keystroke::parse("ctrl-q").unwrap()), "Ctrl+Q");
        assert_eq!(Kbd::format(&Keystroke::parse("cmd-x").unwrap()), "Win+X");
    }

    #[test]
    fn window_opacity_scales_all_surfaces_proportionally() {
        assert!((super::scaled_surface_opacity(84, 0.84) - 0.84).abs() < 1e-5);
        assert!((super::scaled_surface_opacity(84, 0.77) - 0.77).abs() < 1e-5);
        assert!((super::scaled_surface_opacity(84, 0.65) - 0.65).abs() < 1e-5);
        assert_eq!(super::scaled_surface_opacity(0, 0.84), 0.0);
        assert_eq!(super::scaled_surface_opacity(100, 0.92), 1.0);
    }
}
