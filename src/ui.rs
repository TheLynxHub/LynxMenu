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
    sidebar::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem},
    status_bar::StatusBar,
    switch::Switch,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::{
    AnyElement, Context, Half as _, InteractiveElement as _, IntoElement, Keystroke, ObjectFit,
    ParentElement as _, Rgba, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, img, prelude::FluentBuilder as _, px, relative, rems,
};

use crate::{LynxMenuApp, NavAppearance, NavGeneral, NavShortcuts, NavSystem, QuitApp, registry};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AppPage {
    #[default]
    General,
    Appearance,
    Shortcuts,
    Integration,
}

impl AppPage {
    fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Shortcuts => "Shortcuts",
            Self::Integration => "Integration",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::General => "Context menu replacement, startup, and system tray behavior",
            Self::Appearance => "Theme, Windows accent glass tint, and menu spacing",
            Self::Shortcuts => "Shell triggers, bypass modifiers, and keyboard navigation",
            Self::Integration => "Per-user Explorer hook, live diagnostics, and trace logs",
        }
    }
}

pub(crate) fn render_app(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();

    v_flex()
        .size_full()
        .bg(theme.background)
        .text_color(theme.foreground)
        .track_focus(&app.focus_handle)
        .key_context("LynxMenuApp")
        .on_action(cx.listener(|this, _: &NavGeneral, _, cx| this.select_page(AppPage::General, cx)))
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
                .child(render_sidebar(app, cx))
                .child(render_main_pane(app, window, cx)),
        )
        .child(render_status_bar(app, cx))
}

fn render_title_bar(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();

    // Keep TitleBar strictly non-interactive so Windows HTCAPTION dragging works across the bar.
    TitleBar::new().child(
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
                    .text_color(theme.muted_foreground)
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            ),
    )
}

fn render_sidebar(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let page = app.active_page;

    let settings_menu = SidebarMenu::new()
        .child(
            SidebarMenuItem::new("General")
                .icon(Icon::new(IconName::SlidersHorizontal))
                .active(page == AppPage::General)
                .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::General, cx))),
        )
        .child(
            SidebarMenuItem::new("Appearance")
                .icon(Icon::new(IconName::Palette))
                .active(page == AppPage::Appearance)
                .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::Appearance, cx))),
        )
        .child(
            SidebarMenuItem::new("Shortcuts")
                .icon(Icon::new(IconName::Keyboard))
                .active(page == AppPage::Shortcuts)
                .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::Shortcuts, cx))),
        );

    let system_menu = SidebarMenu::new().child(
        SidebarMenuItem::new("Integration")
            .icon(Icon::new(IconName::Activity))
            .active(page == AppPage::Integration)
            .on_click(cx.listener(|this, _, _, cx| this.select_page(AppPage::Integration, cx))),
    );

    Sidebar::new("lynxmenu-sidebar")
        .w(rems(13.5))
        .collapsible(false)
        .child(SidebarGroup::new("Settings").child(settings_menu))
        .child(SidebarGroup::new("System").child(system_menu))
}

fn render_main_pane(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let page = app.active_page;

    let header_action = (page == AppPage::Integration).then(|| {
        Button::new("refresh-diagnostics")
            .small()
            .outline()
            .icon(IconName::RefreshCw)
            .label("Refresh")
            .on_click(cx.listener(|this, _, window, cx| {
                this.refresh_diagnostics(cx);
                window.push_notification(
                    Notification::info("Diagnostics updated").title("Integration"),
                    cx,
                );
            }))
    });

    let page_body = match page {
        AppPage::General => render_general_page(app, cx).into_any_element(),
        AppPage::Appearance => render_appearance_page(app, cx).into_any_element(),
        AppPage::Shortcuts => render_shortcuts_page(cx).into_any_element(),
        AppPage::Integration => render_integration_page(app, window, cx).into_any_element(),
    };

    let theme = cx.theme();
    v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(theme.background)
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
                .child(
                    v_flex()
                        .gap_0p5()
                        .min_w_0()
                        .child(div().text_lg().font_semibold().child(page.title()))
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(page.subtitle()),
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
    let (status_text, dot_color) = if !app.installed {
        ("Not installed", theme.muted_foreground)
    } else if !app.enabled {
        ("Paused · Using default Windows 11 menu", theme.warning)
    } else if app.diagnostics.explorer_hook_loaded {
        ("Active · Explorer hooked", theme.success)
    } else {
        ("Active · Waiting for Explorer", theme.info)
    };

    StatusBar::new()
        .px_3()
        .py_1p5()
        .left(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().size_2().rounded_full().bg(dot_color))
                .child(status_text),
        )
        .right(
            h_flex()
                .gap_1p5()
                .items_center()
                .child("Hold")
                .child(key_cap("Ctrl", theme))
                .child("+ right-click to bypass"),
        )
}

fn render_general_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let active = app.installed && app.enabled;

    v_flex()
        .w_full()
        .gap_6()
        .when(!app.installed, |this| {
            this.child(
                v_flex()
                    .gap_3()
                    .child(
                        Alert::warning(
                            "hook-not-installed",
                            "Install the per-user shell hook so File Explorer and the Desktop use LynxMenu. No administrator elevation is required.",
                        )
                        .title("Shell hook not installed")
                        .small(),
                    )
                    .child(
                        h_flex().gap_2().child(
                            Button::new("general-install-hook")
                                .primary()
                                .small()
                                .icon(IconName::PlugZap)
                                .label("Install hook")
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
                    .title("Action failed")
                    .small()
                    .on_close(cx.listener(|this, _, _, cx| {
                        this.hook_error = None;
                        cx.notify();
                    })),
            )
        })
        .child(settings_card(
            "Context menu",
            vec![
                setting_row(
                    "Replace Windows 11 right-click menu",
                    if app.installed {
                        "Covers File Explorer, Desktop, file pickers, and Explorer title-bar menus"
                    } else {
                        "Install the shell hook first to enable context menu replacement"
                    },
                    Switch::new("enable-lynxmenu")
                        .checked(app.enabled)
                        .disabled(!app.installed)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_enabled(*next, cx);
                        })),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Replace Taskbar & Win+X menus",
                    "Use LynxMenu for Start button right-clicks, Win+X, and empty taskbar space",
                    Switch::new("taskbar-menus")
                        .checked(app.taskbar_menus)
                        .disabled(!active)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_taskbar_menus(*next, cx);
                        })),
                    theme,
                )
                .into_any_element(),
            ],
            theme,
        ))
        .child(settings_card(
            "Startup & tray",
            vec![
                setting_row(
                    "Launch on Windows startup",
                    "Start LynxMenu automatically when you sign in to Windows",
                    Switch::new("auto-startup")
                        .checked(app.auto_startup)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_auto_startup(*next, cx);
                        })),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Start minimized to tray",
                    "Keep this window hidden in the system tray on launch",
                    Switch::new("start-in-tray")
                        .checked(app.start_in_tray)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_start_in_tray(*next, cx);
                        })),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Close button hides to tray",
                    "Hide to the system tray on close; hold Ctrl while closing to exit",
                    Switch::new("close-to-tray")
                        .checked(app.close_to_tray)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_close_to_tray(*next, cx);
                        })),
                    theme,
                )
                .into_any_element(),
            ],
            theme,
        ))
}

fn render_appearance_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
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
            "Theme & glass",
            vec![
                setting_row(
                    "Color theme",
                    "Follow Windows appearance or lock LynxMenu to Light or Dark",
                    ButtonGroup::new("theme-mode")
                        .small()
                        .outline()
                        .child(
                            Button::new("theme-system")
                                .label("System")
                                .selected(app.theme_pref == registry::ThemePreference::System),
                        )
                        .child(
                            Button::new("theme-light")
                                .label("Light")
                                .selected(app.theme_pref == registry::ThemePreference::Light),
                        )
                        .child(
                            Button::new("theme-dark")
                                .label("Dark")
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
                )
                .into_any_element(),
                setting_row(
                    "Adapt to Windows accent color",
                    "Tint Acrylic context menus with your current Windows accent palette",
                    h_flex()
                        .gap_2p5()
                        .items_center()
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
                )
                .into_any_element(),
            ],
            theme,
        ))
        .child(settings_card(
            "Menu layout",
            vec![
                setting_row(
                    "Menu density",
                    "Standard matches Windows 11 spacing; Compact fits more items on screen",
                    ButtonGroup::new("menu-density")
                        .small()
                        .outline()
                        .child(
                            Button::new("density-standard")
                                .label("Standard")
                                .selected(app.menu_density == registry::MenuDensity::Standard),
                        )
                        .child(
                            Button::new("density-compact")
                                .label("Compact")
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
                )
                .into_any_element(),
                setting_row(
                    "Hotkey hints",
                    "Choose how keyboard access keys appear: hidden, underlined, accent-tinted, or keycap pills",
                    ButtonGroup::new("hotkey-hint-style")
                        .small()
                        .outline()
                        .child(
                            Button::new("hotkey-off")
                                .label("Off")
                                .selected(app.hotkey_hint_style == crate::config::HotkeyHintStyle::Off),
                        )
                        .child(
                            Button::new("hotkey-underline")
                                .label("Underline")
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Underline,
                                ),
                        )
                        .child(
                            Button::new("hotkey-accent")
                                .label("Accent")
                                .selected(
                                    app.hotkey_hint_style
                                        == crate::config::HotkeyHintStyle::Accent,
                                ),
                        )
                        .child(
                            Button::new("hotkey-keycaps")
                                .label("Keycaps")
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
                )
                .into_any_element(),
                {
                    let anim_desc = match app.menu_animation {
                        crate::config::MenuAnimation::None => "Opens immediately with no animation",
                        crate::config::MenuAnimation::Windows => "Slides from the cursor and fades in like Windows 11",
                        crate::config::MenuAnimation::Fade => "Softly fades menu contents in",
                        crate::config::MenuAnimation::Slide => "Slides from the direction the menu or submenu opens",
                        crate::config::MenuAnimation::Staggered => "Cascades menu items in one after another",
                    };
                    v_flex()
                        .w_full()
                        .gap_2p5()
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(div().text_sm().font_medium().child("Open animation"))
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
                                .child(
                                    Button::new("anim-none")
                                        .label("None")
                                        .selected(app.menu_animation == crate::config::MenuAnimation::None),
                                )
                                .child(
                                    Button::new("anim-windows")
                                        .label("Windows")
                                        .selected(app.menu_animation == crate::config::MenuAnimation::Windows),
                                )
                                .child(
                                    Button::new("anim-fade")
                                        .label("Fade")
                                        .selected(app.menu_animation == crate::config::MenuAnimation::Fade),
                                )
                                .child(
                                    Button::new("anim-slide")
                                        .label("Slide")
                                        .selected(app.menu_animation == crate::config::MenuAnimation::Slide),
                                )
                                .child(
                                    Button::new("anim-staggered")
                                        .label("Staggered")
                                        .selected(app.menu_animation == crate::config::MenuAnimation::Staggered),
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
                    "Animation speed",
                    "Snappy is the crisp default; Smooth and Relaxed slow the motion down",
                    ButtonGroup::new("animation-speed")
                        .small()
                        .outline()
                        .child(
                            Button::new("speed-snappy")
                                .label("Snappy")
                                .selected(app.animation_speed == crate::config::AnimationSpeed::Snappy),
                        )
                        .child(
                            Button::new("speed-smooth")
                                .label("Smooth")
                                .selected(app.animation_speed == crate::config::AnimationSpeed::Smooth),
                        )
                        .child(
                            Button::new("speed-relaxed")
                                .label("Relaxed")
                                .selected(app.animation_speed == crate::config::AnimationSpeed::Relaxed),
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
                )
                .into_any_element(),
            ],
            theme,
        ))
}

fn render_shortcuts_page(cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();

    v_flex()
        .w_full()
        .gap_6()
        .child(settings_card(
            "Shell triggers",
            vec![
                setting_row(
                    "Bypass LynxMenu once",
                    "Open the default Windows 11 menu for a single right-click",
                    combo_hint("Ctrl", "Right-click", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Extended Explorer menu",
                    "Request extended shell verbs such as Copy as path in File Explorer",
                    combo_hint("Shift", "Right-click", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Power-user menu",
                    "Open LynxMenu's Win+X menu when Taskbar & Win+X replacement is enabled",
                    kbd_hint("cmd-x", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Exit from window close",
                    "Quit LynxMenu instead of hiding to the system tray",
                    combo_hint("Ctrl", "Close", theme),
                    theme,
                )
                .into_any_element(),
            ],
            theme,
        ))
        .child(settings_card(
            "Application shortcuts",
            vec![
                setting_row(
                    "General",
                    "Switch to context menu and startup settings",
                    kbd_hint("ctrl-1", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Appearance",
                    "Switch to theme, accent glass tint, and density settings",
                    kbd_hint("ctrl-2", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Shortcuts",
                    "Switch to shell triggers and keyboard shortcuts",
                    kbd_hint("ctrl-3", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Integration",
                    "Switch to shell hook controls, diagnostics, and logs",
                    kbd_hint("ctrl-4", theme),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Quit LynxMenu",
                    "Shut down the tray icon and background server cleanly",
                    kbd_hint("ctrl-q", theme),
                    theme,
                )
                .into_any_element(),
            ],
            theme,
        ))
}

fn render_integration_page(
    app: &LynxMenuApp,
    _window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let diag = &app.diagnostics;

    let dll_status = if diag.hook_dll_exists {
        format!("Found · {}", diag.hook_dll_path.display())
    } else {
        format!("Missing · {}", diag.hook_dll_path.display())
    };
    let handler_status = match diag.registered_dll_path.as_deref() {
        Some(path) if diag.registered_path_matches => format!("Registered · {path}"),
        Some(path) => format!("Path mismatch · {path}"),
        None => "Not registered".to_string(),
    };
    let win11_status = if diag.win11_override_active {
        "Active (2 Windows 11 CLSIDs)".to_string()
    } else {
        "Inactive (default Windows 11 menu)".to_string()
    };
    let explorer_status = if diag.explorer_hook_loaded {
        "Loaded in explorer.exe".to_string()
    } else if app.installed && app.enabled {
        "Not loaded yet (right-click a file or click Re-attach Explorer)".to_string()
    } else {
        "Not loaded".to_string()
    };
    let log_summary = match diag.debug_log_bytes {
        Some(bytes) if bytes > 0 => format!("{} · %TEMP%\\lynxmenu_hook.log", format_bytes(bytes)),
        _ => "Empty · %TEMP%\\lynxmenu_hook.log".to_string(),
    };

    let entity_uninstall = cx.entity().clone();
    let entity_restart = cx.entity().clone();
    let entity_reset = cx.entity().clone();

    v_flex()
        .w_full()
        .gap_6()
        .when(app.installed && !diag.registered_path_matches, |this| {
            this.child(
                Alert::warning(
                    "dll-path-mismatch",
                    "The registered hook DLL points to a different folder than this executable. Reinstall the hook to update it.",
                )
                .title("Registered DLL path differs")
                .small(),
            )
        })
        .when(
            app.installed && app.enabled && !diag.explorer_hook_loaded,
            |this| {
                this.child(
                    Alert::info(
                        "explorer-not-loaded",
                        "Explorer has not loaded lynxmenu_hook.dll yet. Click Re-attach Explorer, right-click any file, or restart File Explorer.",
                    )
                    .title("Waiting for File Explorer")
                    .small(),
                )
            },
        )
        .when_some(app.hook_error.clone(), |this, err| {
            this.child(
                Alert::error("system-hook-error", err)
                    .title("Action failed")
                    .small()
                    .on_close(cx.listener(|this, _, _, cx| {
                        this.hook_error = None;
                        cx.notify();
                    })),
            )
        })
        .child(settings_card(
            "Shell hook",
            vec![
                v_flex()
                    .w_full()
                    .gap_3()
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(div().text_sm().font_medium().child("Per-user Explorer registration"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Registers LynxMenu under HKCU without administrator rights. Restart File Explorer only when replacing or unloading the hook DLL."),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .when(!app.installed || !diag.registered_path_matches, |this| {
                                this.child(
                                    Button::new("install-hook")
                                        .primary()
                                        .small()
                                        .icon(IconName::PlugZap)
                                        .label(if app.installed {
                                            "Reinstall hook"
                                        } else {
                                            "Install hook"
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
                                        .label("Re-attach Explorer")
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
                                        "Restarting Explorer…"
                                    } else {
                                        "Restart Explorer…"
                                    })
                                    .on_click(move |_, window, cx| {
                                        let entity = entity_restart.clone();
                                        window.open_alert_dialog(cx, move |alert, _, _| {
                                            let entity = entity.clone();
                                            alert
                                                .centered()
                                                .title("Restart File Explorer?")
                                                .description("Your taskbar and open File Explorer windows will briefly close and reopen.")
                                                .confirm()
                                                .ok_text("Restart Explorer")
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
                                        .label("Uninstall hook…")
                                        .on_click(move |_, window, cx| {
                                            let entity = entity_uninstall.clone();
                                            window.open_alert_dialog(cx, move |alert, _, _| {
                                                let entity = entity.clone();
                                                alert
                                                    .centered()
                                                    .title("Uninstall shell hook?")
                                                    .description("Removes LynxMenu's per-user registry keys and restores the default Windows 11 right-click menu.")
                                                    .confirm()
                                                    .ok_text("Uninstall")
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
        ))
        .child(section_block(
            "System diagnostics",
            DescriptionList::horizontal()
                .columns(1)
                .label_width(rems(10.5))
                .small()
                .child(
                    DescriptionItem::new("Hook DLL")
                        .value(mono_value("diag-dll", dll_status, theme)),
                )
                .child(
                    DescriptionItem::new("COM handler")
                        .value(mono_value("diag-handler", handler_status, theme)),
                )
                .child(DescriptionItem::new("Win11 override").value(win11_status))
                .child(DescriptionItem::new("Explorer module").value(explorer_status))
                .child(
                    DescriptionItem::new("Named pipe")
                        .value(mono_value("diag-pipe", diag.pipe_name.to_string(), theme)),
                ),
            theme,
        ))
        .child(settings_card(
            "Troubleshooting",
            vec![
                setting_row(
                    "Hook trace logging",
                    "Write per-click hook timings to the temp log file (off by default)",
                    Switch::new("debug-logging")
                        .checked(app.debug_logging)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_debug_logging(*next, cx);
                        })),
                    theme,
                )
                .into_any_element(),
                setting_row_owned(
                    "Hook log file",
                    log_summary,
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("open-debug-log")
                                .outline()
                                .small()
                                .icon(IconName::ExternalLink)
                                .label("Open log")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_debug_log(window, cx);
                                })),
                        )
                        .child(
                            Button::new("clear-debug-log")
                                .ghost()
                                .small()
                                .label("Clear")
                                .disabled(diag.debug_log_bytes.unwrap_or(0) == 0)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_debug_log(window, cx);
                                })),
                        ),
                    theme,
                )
                .into_any_element(),
                setting_row(
                    "Reset preferences",
                    "Restore appearance, density, tray, taskbar, and logging options to defaults",
                    Button::new("reset-preferences")
                        .outline()
                        .small()
                        .icon(IconName::RotateCcw)
                        .label("Reset…")
                        .on_click(move |_, window, cx| {
                            let entity = entity_reset.clone();
                            window.open_alert_dialog(cx, move |alert, _, _| {
                                let entity = entity.clone();
                                alert
                                    .centered()
                                    .title("Reset preferences?")
                                    .description("Restores theme, accent tint, menu density, tray, taskbar, and logging settings to defaults. Your shell hook stays installed.")
                                    .confirm()
                                    .ok_text("Reset")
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
                )
                .into_any_element(),
            ],
            theme,
        ))
}

fn section_block(title: &'static str, content: impl IntoElement, theme: &Theme) -> impl IntoElement {
    v_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(theme.muted_foreground)
                .child(title),
        )
        .child(content)
}

fn settings_card(title: &'static str, rows: Vec<AnyElement>, theme: &Theme) -> impl IntoElement {
    let border = theme.border;
    let card = v_flex()
        .w_full()
        .rounded(theme.radius)
        .bg(theme.group_box)
        .text_color(theme.group_box_foreground)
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

    section_block(title, card, theme)
}

fn setting_row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    setting_row_owned(title, description.to_string(), control, theme)
}

fn setting_row_owned(
    title: &'static str,
    description: String,
    control: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_4()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(div().text_sm().font_medium().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(description),
                ),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
}

fn combo_hint(modifier: &'static str, action: &'static str, theme: &Theme) -> impl IntoElement {
    h_flex()
        .gap_1()
        .items_center()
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
        .text_color(theme.muted_foreground)
        .bg(theme.background)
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
}
