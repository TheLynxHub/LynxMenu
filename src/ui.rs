use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::{
    ElementExt as _, InteractiveElementExt as _, LogicalStyledExt as _, Scrollbar,
    ScrollbarPlacement, StyledExt as _, motion::transition,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size, Theme, TitleBar, WindowExt as _,
    button::ButtonVariant, dialog::Dialog, h_flex, input::Input, notification::Notification,
    slider::SliderState, tooltip::Tooltip, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, Context, ElementId, Entity, FontStyle,
    FontWeight, HighlightStyle, Hsla, InteractiveElement as _, InteractiveText, IntoElement,
    KeyDownEvent, ObjectFit, ParentElement as _, Pixels, Rgba, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StrikethroughStyle, Styled as _, StyledImage as _,
    StyledText, UnderlineStyle, Window, div, img, prelude::FluentBuilder as _, px, relative, rems,
};

use crate::heroui::{
    HeroAlert, HeroBadge, HeroBadgeAnchor, HeroBadgeColor, HeroButton, HeroCard, HeroCheckbox,
    HeroChip, HeroChipColor, HeroChipVariant, HeroColorPicker, HeroColorSwatchPicker,
    HeroDescriptionList, HeroDisclosure, HeroKbd, HeroListBox, HeroListBoxItem,
    HeroListBoxSection, HeroMotion, HeroProgressBar, HeroProgressColor, HeroRadioCard,
    HeroRadioGroup, HeroScrollShadow, HeroSearchField, HeroSelect, HeroSeparator, HeroSize,
    HeroSlider, HeroSwatchSize, HeroSwitch, HeroTabItem, HeroTabs, HeroTokens, HeroTooltip,
};
use crate::{
    FocusSearch, LynxMenuApp, NavAppearance, NavExtensions, NavGeneral, NavGoTo, NavMenuTools,
    NavSystem, NavUpdates, OpenShortcuts, QuitApp, ToggleSidebar,
    i18n::{Language, Strings},
    icons, registry, updater,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum AppPage {
    #[default]
    General,
    Appearance,
    MenuTools,
    GoTo,
    Extensions,
    System,
    Updates,
}

impl AppPage {
    fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::General => s.page_general_title,
            Self::Appearance => s.page_appearance_title,
            Self::MenuTools => s.page_menu_tools_title,
            Self::GoTo => s.page_go_to_title,
            Self::Extensions => s.page_extensions_title,
            Self::System => s.page_system_title,
            Self::Updates => s.page_updates_title,
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::General => s.page_general_subtitle,
            Self::Appearance => s.page_appearance_subtitle,
            Self::MenuTools => s.page_menu_tools_subtitle,
            Self::GoTo => s.page_go_to_subtitle,
            Self::Extensions => s.page_extensions_subtitle,
            Self::System => s.page_system_subtitle,
            Self::Updates => s.page_updates_subtitle,
        }
    }

    fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::General => "tuning-2",
            Self::Appearance => "palette",
            Self::MenuTools => "widget-2",
            Self::GoTo => "compass",
            Self::Extensions => "blocks",
            Self::System => "monitor-cog",
            Self::Updates => "cloud-download",
        }
    }

    fn shortcut_label(self) -> &'static str {
        match self {
            Self::General => "Ctrl+1",
            Self::Appearance => "Ctrl+2",
            Self::MenuTools => "Ctrl+3",
            Self::GoTo => "Ctrl+4",
            Self::Extensions => "Ctrl+5",
            Self::System => "Ctrl+6",
            Self::Updates => "Ctrl+7",
        }
    }
}

/// Destination opened when selecting a sidebar search hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchTarget {
    Page(AppPage),
    GeneralSurfaces,
    ShortcutsDialog,
}

impl SearchTarget {
    fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::Page(page) => page.solar_icon_slug(),
            Self::GeneralSurfaces => "layers-minimalistic",
            Self::ShortcutsDialog => "keyboard",
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Page(page) => page.title(s),
            Self::GeneralSurfaces => s.page_general_title,
            Self::ShortcutsDialog => s.page_shortcuts_title,
        }
    }
}

/// A searchable settings destination displayed in the sidebar when filtering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SearchSettingHit {
    pub(crate) id: &'static str,
    pub(crate) target: SearchTarget,
    pub(crate) label: &'static str,
}

/// Filters settings sections & controls across every page in both the active language and English keywords.
pub(crate) fn search_settings_entries(query: &str, lang: Language) -> Vec<SearchSettingHit> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let needle = trimmed.to_lowercase();
    let s = lang.strings();

    let catalog: [(&'static str, SearchTarget, &'static str, &[&'static str], &'static str); 23] = [
        (
            "hit-context-menu",
            SearchTarget::Page(AppPage::General),
            s.card_context_menu,
            &[s.page_general_title, s.replace_win11_menu_title],
            "general context menu windows 11 right click explorer desktop",
        ),
        (
            "hit-additional-surfaces",
            SearchTarget::GeneralSurfaces,
            s.additional_surfaces_title,
            &[
                s.surface_taskbar_title,
                s.surface_notif_title,
                s.surface_edit_box_title,
                s.surface_explorer_bar_title,
                s.replace_taskbar_menu_title,
                s.replace_notif_menu_title,
                s.replace_edit_box_menu_title,
                s.replace_explorer_bar_menu_title,
            ],
            "additional windows surfaces taskbar win+x notification center explorer address bar text box tabs",
        ),
        (
            "hit-edit-mode",
            SearchTarget::Page(AppPage::General),
            s.show_edit_button_title,
            &[
                s.edit_mode_hold_ctrl,
                s.edit_mode_always,
                s.edit_mode_hotkey,
                s.edit_mode_disabled,
            ],
            "edit menu button mode hold ctrl hotkey ctrl+e customize reorder",
        ),
        (
            "hit-startup-tray",
            SearchTarget::Page(AppPage::General),
            s.card_startup_tray,
            &[
                s.auto_startup_title,
                s.start_in_tray_title,
                s.close_to_tray_title,
            ],
            "startup boot autostart tray minimize close background",
        ),
        (
            "hit-language",
            SearchTarget::Page(AppPage::General),
            s.card_language,
            &[s.language_title, s.rtl_layout_title],
            "language locale rtl persian arabic english chinese spanish french german japanese korean",
        ),
        (
            "hit-theme-glass",
            SearchTarget::Page(AppPage::Appearance),
            s.card_theme_glass,
            &[
                s.page_appearance_title,
                s.color_theme_title,
                s.menu_theme_title,
                s.adapt_accent_title,
                s.window_opacity_title,
                s.menu_opacity_title,
            ],
            "appearance theme dark light system acrylic glass liquid spatial bento material minimalist terminal accent color opacity transparency",
        ),
        (
            "hit-icons",
            SearchTarget::Page(AppPage::Appearance),
            s.card_icons,
            &[
                s.icon_pack_title,
                s.solar_icon_style_title,
                s.solar_duotone_color_title,
            ],
            "icons pack solar duotone fluent lucide pixelarticons",
        ),
        (
            "hit-font",
            SearchTarget::Page(AppPage::Appearance),
            s.card_font,
            &[s.font_title, s.font_file_title],
            "font typography typeface ttf otf custom font",
        ),
        (
            "hit-menu-layout",
            SearchTarget::Page(AppPage::Appearance),
            s.card_menu_layout,
            &[
                s.menu_density_title,
                s.quick_bar_icon_only_title,
                s.hotkey_hints_title,
                s.open_animation_title,
                s.animation_speed_title,
            ],
            "layout density compact standard quick bar icons only hotkey hints keycaps underline animation fade slide staggered speed",
        ),
        (
            "hit-clipboard",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_clipboard,
            &[
                s.page_menu_tools_title,
                s.extra_copy_path_title,
                s.extra_copy_relative_title,
                s.extra_copy_hash_title,
                s.extra_copy_contents_title,
            ],
            "menu tools extra clipboard copy path quoted unquoted forward uri wsl relative path developer hash checksum md5 sha1 sha256 sha512 crc32 file contents text image",
        ),
        (
            "hit-view-menu",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_view_menu,
            &[
                s.extra_view_toggles_title,
                s.extra_view_system_files_title,
                s.extra_view_checkboxes_title,
            ],
            "view hidden files extensions protected system files checkboxes desktop",
        ),
        (
            "hit-selection",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_select,
            &[s.extra_select_title, s.extra_select_same_type_title],
            "select all invert none same type extension",
        ),
        (
            "hit-attributes",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_attr,
            &[
                s.extra_attr_title,
                s.extra_attr_dates_title,
                s.extra_attr_touch_title,
            ],
            "attributes hidden readonly system archive dates modified created accessed touch",
        ),
        (
            "hit-folder-size",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_folder_size,
            &[s.extra_folder_size_title],
            "folder size file count item count scan",
        ),
        (
            "hit-utilities",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_utils,
            &[
                s.extra_utils_title,
                s.extra_util_change_ext_title,
                s.extra_util_take_ownership_title,
                s.extra_util_unblock_file_title,
            ],
            "utilities change extension templates folder options take ownership register dll unblock",
        ),
        (
            "hit-taskbar-power",
            SearchTarget::Page(AppPage::MenuTools),
            s.card_extra_taskbar_power,
            &[s.extra_tb_power_title, s.extra_tb_restart_explorer_title],
            "taskbar power cascade tile minimize restart explorer lock end unresponsive",
        ),
        (
            "hit-go-to",
            SearchTarget::Page(AppPage::GoTo),
            s.page_go_to_title,
            &[s.extra_go_to_title, s.extra_go_to_custom_title, s.extra_go_to_builtins_title],
            "go to navigate folders drives quick access pin shortcuts links bookmarks",
        ),
        (
            "hit-shell-extensions",
            SearchTarget::Page(AppPage::Extensions),
            s.page_extensions_title,
            &[s.section_shell_extensions, s.ext_status_slow, s.ext_status_blocked],
            "shell extensions profiler timing slow block disable enable com uwp",
        ),
        (
            "hit-shell-hook",
            SearchTarget::Page(AppPage::System),
            s.card_shell_hook,
            &[s.page_system_title, s.per_user_reg_title, s.section_diagnostics],
            "system integration shell hook install uninstall reattach restart explorer diagnostics dll com pipe",
        ),
        (
            "hit-cache-troubleshooting",
            SearchTarget::Page(AppPage::System),
            s.card_cache,
            &[
                s.card_troubleshooting,
                s.trace_logging_title,
                s.reset_prefs_title,
            ],
            "cache clear snapshots icons troubleshooting debug trace log reset preferences",
        ),
        (
            "hit-updates",
            SearchTarget::Page(AppPage::Updates),
            s.page_updates_title,
            &[
                s.card_updates,
                s.update_auto_check_title,
                s.update_auto_download_title,
                s.update_release_notes_title,
            ],
            "updates version check download install github release notes changelog",
        ),
        (
            "hit-shell-triggers",
            SearchTarget::ShortcutsDialog,
            s.card_shell_triggers,
            &[
                s.page_shortcuts_title,
                s.bypass_once_title,
                s.extended_menu_title,
                s.power_user_menu_title,
            ],
            "shortcuts triggers ctrl shift right click bypass extended win+x",
        ),
        (
            "hit-app-shortcuts",
            SearchTarget::ShortcutsDialog,
            s.card_app_shortcuts,
            &[s.shortcut_search_title, s.shortcut_sidebar_title, s.shortcut_quit_title],
            "keyboard shortcuts hotkeys keybindings ctrl+k ctrl+b ctrl+/ quit",
        ),
    ];

    let mut matches = Vec::new();
    for (id, target, label, extras, keywords) in catalog {
        let hit = label.to_lowercase().contains(&needle)
            || keywords.contains(&needle)
            || extras.iter().any(|t| t.to_lowercase().contains(&needle));
        if hit {
            matches.push(SearchSettingHit { id, target, label });
        }
    }
    matches
}

fn split_status_parts(full: &'static str, fallback_sub: &'static str) -> (&'static str, &'static str) {
    full.split_once(" · ").unwrap_or((full, fallback_sub))
}

pub(crate) fn render_app(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let inactive_t = transition(
        "lynx-window-inactive",
        if window.is_window_active() {
            0.0_f32
        } else {
            1.0_f32
        },
        HeroMotion::color_smooth(180),
        window,
        cx,
    );
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let rtl = app.is_rtl();
    let chrome_bg = chrome_surface_bg(theme, app.window_opacity);

    v_flex()
        .size_full()
        .bg(chrome_bg)
        .font_family(theme.font_family.clone())
        .text_color(hero.foreground)
        .track_focus(&app.focus_handle)
        .key_context("LynxMenuApp")
        .on_action(
            cx.listener(|this, _: &NavGeneral, _, cx| this.select_page(AppPage::General, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavAppearance, _, cx| this.select_page(AppPage::Appearance, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavMenuTools, _, cx| this.select_page(AppPage::MenuTools, cx)),
        )
        .on_action(cx.listener(|this, _: &NavGoTo, _, cx| this.select_page(AppPage::GoTo, cx)))
        .on_action(cx.listener(|this, _: &NavExtensions, _, cx| {
            this.select_page(AppPage::Extensions, cx);
        }))
        .on_action(
            cx.listener(|this, _: &NavSystem, _, cx| this.select_page(AppPage::System, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavUpdates, _, cx| this.select_page(AppPage::Updates, cx)),
        )
        .on_action(cx.listener(|this, _: &OpenShortcuts, window, cx| {
            this.open_shortcuts_dialog(window, cx);
        }))
        .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
            this.focus_sidebar_search(window, cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| {
            this.toggle_sidebar_collapsed(window, cx);
        }))
        .on_action(cx.listener(|this, _: &QuitApp, _, cx| this.quit_app(cx)))
        .child(render_title_bar(app, inactive_t, cx))
        .child(
            h_flex()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .opacity(1.0 - 0.03 * inactive_t)
                .when(rtl, |this| this.flex_row_reverse())
                .child(render_sidebar(app, window, cx))
                .child(render_main_pane(app, window, cx)),
        )
}

fn scaled_surface_opacity(window_opacity: u8, default_layer: f32) -> f32 {
    let base = f32::from(window_opacity.min(100)) / 100.0;
    (base * (default_layer / 0.84)).clamp(0.0, 1.0)
}

fn chrome_surface_bg(theme: &Theme, window_opacity: u8) -> Hsla {
    let hero = HeroTokens::for_theme(theme);
    if theme.is_dark() {
        hero.background
            .opacity(scaled_surface_opacity(window_opacity, 0.66))
    } else {
        hero.surface_secondary
            .opacity(scaled_surface_opacity(window_opacity, 0.72))
    }
}

fn window_surface_bg(theme: &Theme, window_opacity: u8, default_layer: f32) -> Hsla {
    let hero = HeroTokens::for_theme(theme);
    let alpha = scaled_surface_opacity(window_opacity, default_layer);
    hero.background.opacity(alpha)
}

fn card_surface_alpha(theme: &Theme, window_opacity: u8) -> f32 {
    let base = if theme.is_dark() {
        crate::ui_tweaks::SETTINGS_CARD_OPACITY_DARK
    } else {
        crate::ui_tweaks::SETTINGS_CARD_OPACITY_LIGHT
    };
    scaled_surface_opacity(window_opacity, base)
}

fn render_title_bar(
    app: &LynxMenuApp,
    inactive_t: f32,
    cx: &Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let title_alpha = 1.0 - 0.45 * inactive_t;

    // Keep TitleBar strictly non-interactive so Windows HTCAPTION dragging works across the bar.
    TitleBar::new()
        .bg(gpui_kit::transparent_black())
        .border_b_0()
        .text_color(hero.foreground.opacity(title_alpha))
        .child(
            h_flex()
                .w_full()
                .flex_row_dir(cx)
                .gap_2()
                .items_center()
                .opacity(title_alpha)
                .when_some(app.brand_icon.clone(), |this, icon| {
                    this.child(
                        img(icon)
                            // Raster brand icon boundary (18x18 DIP matches native Win11 caption icon).
                            .size(px(18.))
                            .object_fit(ObjectFit::Contain)
                            .flex_shrink_0(),
                    )
                })
                .child(div().text_sm().font_semibold().child("LynxMenu")),
        )
}

fn sidebar_icon_btn(
    id: impl Into<ElementId>,
    icon: Icon,
    tooltip: SharedString,
    shortcut: Option<&'static str>,
    framed: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> AnyElement {
    let id = id.into();
    let (hero, focus_ring_enabled) = {
        let theme = cx.theme();
        (HeroTokens::for_theme(theme), theme.focus_ring)
    };
    let focus_handle = window
        .use_keyed_state((id.clone(), "sb-btn-focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let focus_visible = focus_handle.is_focused(window)
        && window.last_input_was_keyboard()
        && focus_ring_enabled;
    let hovered_state =
        window.use_keyed_state((id.clone(), "sb-btn-hover"), cx, |_, _| false);
    let bounds_state = window.use_keyed_state((id.clone(), "sb-btn-bounds"), cx, |_, _| {
        Bounds::<Pixels>::default()
    });
    let is_hovered = *hovered_state.read(cx);
    let btn_bounds = *bounds_state.read(cx);

    let target_bg = if is_hovered {
        hero.fill_hover
    } else if framed {
        hero.fill
    } else {
        hero.fill_hover.opacity(0.0)
    };
    let target_border = if framed {
        if is_hovered {
            hero.border.opacity(0.90)
        } else {
            hero.border.opacity(0.55)
        }
    } else {
        hero.border.opacity(0.0)
    };
    let target_fg = if is_hovered {
        hero.foreground
    } else {
        hero.muted
    };

    let bg = HeroMotion::transition_color(
        (id.clone(), "sb-btn-bg"),
        target_bg,
        HeroMotion::color_smooth(140),
        window,
        cx,
    );
    let border = HeroMotion::transition_color(
        (id.clone(), "sb-btn-border"),
        target_border,
        HeroMotion::color_smooth(140),
        window,
        cx,
    );
    let fg = HeroMotion::transition_color(
        (id.clone(), "sb-btn-fg"),
        target_fg,
        HeroMotion::color_smooth(140),
        window,
        cx,
    );

    let hs = hovered_state.clone();
    let bs = bounds_state.clone();
    let sc = shortcut.map(SharedString::from);
    let side_tip = is_hovered.then(|| {
        HeroTooltip::side_anchored((id.clone(), "side-tip"), btn_bounds, tooltip, sc, cx)
    });

    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(36.))
        .rounded(hero.radius.xl)
        .bg(bg)
        .when(framed, |this| this.border_1().border_color(border))
        .when(focus_visible, |this| this.shadow(hero.focus_ring_shadows()))
        .track_focus(&focus_handle.tab_stop(true))
        .cursor_pointer()
        .on_prepaint(move |bounds, _, cx| {
            if *bs.read(cx) != bounds {
                bs.update(cx, |b, _| *b = bounds);
            }
        })
        .on_hover(move |hovered, _, cx| {
            hs.update(cx, |h, cx| {
                if *h != *hovered {
                    *h = *hovered;
                    cx.notify();
                }
            });
        })
        .on_click(on_click)
        .when_some(side_tip, |this, tip| this.child(tip))
        .child(icon.size(px(17.)).text_color(fg))
        .into_any_element()
}

fn render_sidebar(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let page = app.active_page;
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let hero = HeroTokens::for_theme(cx.theme());

    let target_w = if app.sidebar_collapsed {
        crate::ui_tweaks::SIDEBAR_COLLAPSED_WIDTH_PX
    } else {
        crate::ui_tweaks::SIDEBAR_WIDTH_PX
    };
    let sidebar_w = transition(
        "lynx-sidebar-width",
        target_w,
        HeroMotion::fluid(crate::ui_tweaks::SIDEBAR_COLLAPSE_ANIM_MS),
        window,
        cx,
    );
    let is_rail =
        app.sidebar_collapsed || sidebar_w < crate::ui_tweaks::SIDEBAR_COLLAPSED_WIDTH_PX + 56.0;

    let has_update = app.update_state.available_info().is_some();
    let has_ready_update = app.update_state.ready_info().is_some();
    let is_searching = !is_rail && !app.sidebar_search_query.trim().is_empty();

    let collapse_slug = match (rtl, app.sidebar_collapsed) {
        (false, false) => "panel-left-close",
        (false, true) => "panel-left-open",
        (true, false) => "panel-right-close",
        (true, true) => "panel-right-open",
    };
    let collapse_tip = if app.sidebar_collapsed {
        s.sidebar_expand
    } else {
        s.sidebar_collapse
    };

    let collapse_btn = sidebar_icon_btn(
        "sidebar-collapse-toggle",
        icons::solar_linear_icon(collapse_slug),
        SharedString::from(collapse_tip),
        Some("Ctrl+B"),
        !is_rail,
        cx.listener(|this, _, window, cx| {
            this.toggle_sidebar_collapsed(window, cx);
        }),
        window,
        cx,
    );

    let top_bar = if is_rail {
        let search_btn = sidebar_icon_btn(
            "sidebar-rail-search",
            icons::solar_linear_icon("minimalistic-magnifier"),
            SharedString::from(s.shortcut_search_title),
            Some("Ctrl+K"),
            false,
            cx.listener(|this, _, window, cx| {
                this.focus_sidebar_search(window, cx);
            }),
            window,
            cx,
        );
        v_flex()
            .w_full()
            .items_center()
            .px_2()
            .pt_1p5()
            .pb_2p5()
            .gap_1()
            .child(collapse_btn)
            .child(search_btn)
            .into_any_element()
    } else {
        let entity_key = cx.entity().clone();
        let entity_clear = cx.entity().clone();
        h_flex()
            .flex_row_dir(cx)
            .w_full()
            .items_center()
            .px_3()
            .pt_1p5()
            .pb_3()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(
                    HeroSearchField::new("lynx-sidebar-search", &app.sidebar_search_input)
                        .secondary()
                        .placeholder(s.sidebar_search_placeholder)
                        .shortcut_hint("Ctrl K")
                        .on_clear(move |window, cx| {
                            entity_clear.update(cx, |this, cx| {
                                this.clear_sidebar_search(window, cx);
                            });
                        })
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            match ev.keystroke.key.as_str() {
                                "down" => {
                                    cx.stop_propagation();
                                    entity_key.update(cx, |this, cx| {
                                        this.move_sidebar_search_highlight(1, cx);
                                    });
                                }
                                "up" => {
                                    cx.stop_propagation();
                                    entity_key.update(cx, |this, cx| {
                                        this.move_sidebar_search_highlight(-1, cx);
                                    });
                                }
                                "escape" => {
                                    cx.stop_propagation();
                                    entity_key.update(cx, |this, cx| {
                                        this.clear_sidebar_search(window, cx);
                                    });
                                }
                                _ => {}
                            }
                        }),
                ),
            )
            .child(collapse_btn)
            .into_any_element()
    };

    let list_group = if is_rail {
        "lynxmenu-sidebar-rail"
    } else {
        "lynxmenu-sidebar-list"
    };

    let nav_item = |id: &'static str,
                    target: AppPage,
                    show_update_dot: bool,
                    cx: &mut Context<LynxMenuApp>| {
        let selected = page == target;
        let label = target.title(s);
        let icon = icons::solar_ui_icon(target.solar_icon_slug(), selected);

        let mut item = HeroListBoxItem::new(id, label)
            .layout_group(list_group)
            .selected(selected)
            .icon_only(is_rail)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_page(target, cx);
            }));

        if is_rail {
            item = item
                .tooltip(label)
                .tooltip_shortcut(target.shortcut_label());
            if show_update_dot {
                let icon_color = if selected {
                    hero.accent_soft_foreground
                } else {
                    hero.muted
                };
                item = item.leading(
                    HeroBadgeAnchor::new(icon.size(px(18.)).text_color(icon_color))
                        .badge(HeroBadge::dot().color(HeroBadgeColor::Accent).dot_size(px(7.))),
                );
            } else {
                item = item.icon(icon);
            }
        } else {
            item = item.icon(icon);
            if show_update_dot {
                item = item.trailing(
                    HeroBadge::dot()
                        .color(HeroBadgeColor::Accent)
                        .dot_size(px(7.)),
                );
            }
        }
        item
    };

    let nav_body = if is_searching {
        let hits = search_settings_entries(&app.sidebar_search_query, app.language);
        if hits.is_empty() {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .px_3()
                .py_8()
                .gap_2()
                .child(
                    icons::solar_linear_icon("minimalistic-magnifier")
                        .size(px(20.))
                        .text_color(hero.muted.opacity(0.65)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .text_color(hero.muted)
                        .child(s.sidebar_search_empty),
                )
                .into_any_element()
        } else {
            let highlighted_ix = app.sidebar_search_highlight.min(hits.len() - 1);
            let mut results = HeroListBox::new("lynxmenu-sidebar-search-results");
            for (ix, hit) in hits.into_iter().enumerate() {
                let target = hit.target;
                results = results.child(
                    HeroListBoxItem::new(hit.id, hit.label)
                        .icon(icons::solar_ui_icon(target.solar_icon_slug(), false))
                        .description(target.subtitle(s))
                        .highlighted(ix == highlighted_ix)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.commit_sidebar_search_result(target, window, cx);
                        })),
                );
            }
            div().w_full().px_3().child(results).into_any_element()
        }
    } else {
        let primary_section = HeroListBoxSection::new()
            .child(nav_item("nav-general", AppPage::General, false, cx))
            .child(nav_item("nav-appearance", AppPage::Appearance, false, cx))
            .child(nav_item("nav-menu-tools", AppPage::MenuTools, false, cx))
            .child(nav_item("nav-go-to", AppPage::GoTo, false, cx));

        let utility_section = HeroListBoxSection::new()
            .separator_before(true)
            .child(nav_item("nav-extensions", AppPage::Extensions, false, cx))
            .child(nav_item("nav-system", AppPage::System, false, cx))
            .child(nav_item("nav-updates", AppPage::Updates, has_update, cx));

        div()
            .w_full()
            .when(is_rail, |this| this.px_2())
            .when(!is_rail, |this| this.px_3())
            .child(
                HeroListBox::new(list_group)
                    .sliding_indicator(true)
                    .child(primary_section)
                    .child(utility_section),
            )
            .into_any_element()
    };

    // Interactive Hook Status Footer + quiet version
    let (status_title, status_sub, status_full, badge_color, show_halo) = if !app.installed {
        (
            s.status_not_installed,
            s.install_hook,
            s.status_not_installed,
            HeroBadgeColor::Default,
            false,
        )
    } else if !app.enabled {
        let (head, sub) = split_status_parts(s.status_paused, s.tray_paused);
        (head, sub, s.status_paused, HeroBadgeColor::Warning, true)
    } else if app.diagnostics.explorer_hook_loaded {
        let (head, sub) = split_status_parts(s.status_active_hooked, s.tray_active);
        (
            head,
            sub,
            s.status_active_hooked,
            HeroBadgeColor::Success,
            true,
        )
    } else {
        let (head, sub) = split_status_parts(s.status_active_waiting, s.tray_active);
        (
            head,
            sub,
            s.status_active_waiting,
            HeroBadgeColor::Accent,
            true,
        )
    };

    let status_hover =
        window.use_keyed_state("sidebar-status-hover", cx, |_, _| false);
    let is_status_hovered = *status_hover.read(cx);
    let status_bg = HeroMotion::transition_color(
        "sidebar-status-bg",
        if is_status_hovered {
            hero.fill_hover
        } else {
            hero.fill
        },
        HeroMotion::color_smooth(140),
        window,
        cx,
    );
    let status_border = HeroMotion::transition_color(
        "sidebar-status-border",
        if is_status_hovered {
            hero.border.opacity(0.90)
        } else {
            hero.border.opacity(0.55)
        },
        HeroMotion::color_smooth(140),
        window,
        cx,
    );
    let status_focus = window
        .use_keyed_state("sidebar-status-focus", cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let status_focus_visible = status_focus.is_focused(window)
        && window.last_input_was_keyboard()
        && cx.theme().focus_ring;
    let status_hover_cb = status_hover.clone();

    let footer = if is_rail {
        let tip = SharedString::from(status_full);
        let rail_bounds_state =
            window.use_keyed_state("sidebar-status-rail-bounds", cx, |_, _| {
                Bounds::<Pixels>::default()
            });
        let rail_bounds = *rail_bounds_state.read(cx);
        let rail_bs = rail_bounds_state.clone();
        let rail_side_tip = is_status_hovered.then(|| {
            HeroTooltip::side_anchored("sidebar-status-rail-tip", rail_bounds, tip, None, cx)
        });
        let shortcuts_rail_btn = sidebar_icon_btn(
            "sidebar-shortcuts-rail",
            icons::solar_linear_icon("keyboard"),
            SharedString::from(s.page_shortcuts_title),
            Some("Ctrl+/"),
            false,
            cx.listener(|this, _, window, cx| {
                this.open_shortcuts_dialog(window, cx);
            }),
            window,
            cx,
        );
        v_flex()
            .flex_shrink_0()
            .w_full()
            .items_center()
            .px_2()
            .pt_2()
            .pb_3()
            .gap_1p5()
            .child(
                div()
                    .w_full()
                    .px_1()
                    .child(HeroSeparator::horizontal().opacity(0.65)),
            )
            .child(shortcuts_rail_btn)
            .child(
                div()
                    .id("sidebar-status-rail")
                    .size(px(38.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(hero.radius.xl)
                    .bg(status_bg)
                    .border_1()
                    .border_color(status_border)
                    .when(status_focus_visible, |this| {
                        this.shadow(hero.focus_ring_shadows())
                    })
                    .track_focus(&status_focus.tab_stop(true))
                    .cursor_pointer()
                    .on_prepaint(move |bounds, _, cx| {
                        if *rail_bs.read(cx) != bounds {
                            rail_bs.update(cx, |b, _| *b = bounds);
                        }
                    })
                    .on_hover(move |hovered, _, cx| {
                        status_hover_cb.update(cx, |h, cx| {
                            if *h != *hovered {
                                *h = *hovered;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.select_page(AppPage::System, cx);
                    }))
                    .when_some(rail_side_tip, |this, tip| this.child(tip))
                    .child(
                        HeroBadge::dot()
                            .color(badge_color)
                            .dot_size(px(7.))
                            .halo(show_halo),
                    ),
            )
            .into_any_element()
    } else {
        let chevron = if rtl {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        };
        let update_hint = if has_ready_update {
            Some(s.update_status_ready)
        } else if has_update {
            Some(s.update_status_available)
        } else {
            None
        };
        let shortcuts_hover = window.use_keyed_state("sidebar-shortcuts-hover", cx, |_, _| false);
        let shortcuts_hovered = *shortcuts_hover.read(cx);
        let shortcuts_bounds_state =
            window.use_keyed_state("sidebar-shortcuts-bounds", cx, |_, _| {
                Bounds::<Pixels>::default()
            });
        let shortcuts_bounds = *shortcuts_bounds_state.read(cx);
        let shortcuts_bs = shortcuts_bounds_state.clone();
        let shortcuts_hs = shortcuts_hover.clone();
        let shortcuts_bg = HeroMotion::transition_color(
            "sidebar-shortcuts-bg",
            if shortcuts_hovered {
                hero.fill_hover
            } else {
                gpui_kit::transparent_black()
            },
            HeroMotion::color_smooth(120),
            window,
            cx,
        );
        let shortcuts_fg = if shortcuts_hovered {
            hero.foreground
        } else {
            hero.muted
        };
        let shortcuts_tip = shortcuts_hovered.then(|| {
            HeroTooltip::side_anchored(
                "sidebar-shortcuts-tip",
                shortcuts_bounds,
                SharedString::from(s.page_shortcuts_title),
                Some(SharedString::from("Ctrl+/")),
                cx,
            )
        });
        let shortcuts_focus = window
            .use_keyed_state("sidebar-shortcuts-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let shortcuts_focus_visible = shortcuts_focus.is_focused(window)
            && window.last_input_was_keyboard()
            && cx.theme().focus_ring;

        v_flex()
            .flex_shrink_0()
            .w_full()
            .px_3()
            .pt_2()
            .pb_3()
            .gap_2()
            .child(HeroSeparator::horizontal().opacity(0.65))
            .child(
                h_flex()
                    .id("sidebar-status-card")
                    .flex_row_dir(cx)
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2p5()
                    .px_3()
                    .py_2p5()
                    .rounded(hero.radius.xl)
                    .bg(status_bg)
                    .border_1()
                    .border_color(status_border)
                    .when(status_focus_visible, |this| {
                        this.shadow(hero.focus_ring_shadows())
                    })
                    .track_focus(&status_focus.tab_stop(true))
                    .cursor_pointer()
                    .on_hover(move |hovered, _, cx| {
                        status_hover_cb.update(cx, |h, cx| {
                            if *h != *hovered {
                                *h = *hovered;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.select_page(AppPage::System, cx);
                    }))
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2p5()
                            .child(
                                HeroBadge::dot()
                                    .color(badge_color)
                                    .dot_size(px(7.))
                                    .halo(show_halo),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .font_semibold()
                                            .line_height(relative(1.2))
                                            .text_color(hero.foreground)
                                            .text_start(cx)
                                            .child(status_title),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(11.))
                                            .line_height(relative(1.2))
                                            .text_color(hero.muted)
                                            .text_start(cx)
                                            .child(status_sub),
                                    ),
                            ),
                    )
                    .child(
                        Icon::new(chevron)
                            .size(px(14.))
                            .text_color(hero.muted.opacity(0.75))
                            .flex_shrink_0(),
                    ),
            )
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .items_center()
                    .justify_between()
                    .px_1()
                    .child(
                        h_flex()
                            .id("sidebar-footer-version")
                            .flex_row_dir(cx)
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .hover(|st| st.opacity(0.8))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.select_page(AppPage::Updates, cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(hero.muted.opacity(0.78))
                                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                            )
                            .when_some(update_hint, |this, label| {
                                this.child(
                                    h_flex()
                                        .flex_row_dir(cx)
                                        .items_center()
                                        .gap_1p5()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(hero.accent_soft_foreground)
                                        .child(
                                            HeroBadge::dot()
                                                .color(HeroBadgeColor::Accent)
                                                .dot_size(px(6.)),
                                        )
                                        .child(label),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("sidebar-shortcuts-btn")
                            .size(px(28.))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .rounded(hero.radius.lg)
                            .bg(shortcuts_bg)
                            .when(shortcuts_focus_visible, |this| {
                                this.shadow(hero.focus_ring_shadows())
                            })
                            .track_focus(&shortcuts_focus.tab_stop(true))
                            .cursor_pointer()
                            .on_prepaint(move |bounds, _, cx| {
                                if *shortcuts_bs.read(cx) != bounds {
                                    shortcuts_bs.update(cx, |b, _| *b = bounds);
                                }
                            })
                            .on_hover(move |hovered, _, cx| {
                                shortcuts_hs.update(cx, |h, cx| {
                                    if *h != *hovered {
                                        *h = *hovered;
                                        cx.notify();
                                    }
                                });
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_shortcuts_dialog(window, cx);
                            }))
                            .when_some(shortcuts_tip, |this, tip| this.child(tip))
                            .child(
                                icons::solar_linear_icon("keyboard")
                                    .size(px(15.))
                                    .text_color(shortcuts_fg),
                            ),
                    ),
            )
            .into_any_element()
    };

    v_flex()
        .w(px(sidebar_w))
        .flex_shrink_0()
        .h_full()
        .min_h_0()
        .overflow_hidden()
        .child(top_bar)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    v_flex()
                        .id("lynxmenu-sidebar-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .lock_scroll_axis()
                        .track_scroll(&app.sidebar_scroll)
                        .pb_2()
                        .child(nav_body),
                )
                .child(
                    HeroScrollShadow::vertical(&app.sidebar_scroll)
                        .size(px(28.))
                        .alpha_mask(true),
                ),
        )
        .child(footer)
}

fn render_main_pane(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let page = app.active_page;
    let s = app.language.strings();
    let rtl = app.is_rtl();

    let header_action = (page == AppPage::System).then(|| {
        HeroButton::new("refresh-diagnostics")
            .sm()
            .outline()
            .icon(IconName::RefreshCw)
            .label(s.refresh)
            .on_click(cx.listener(|this, _, window, cx| {
                this.refresh_diagnostics(cx);
                let s = this.language.strings();
                window.push_notification(
                    Notification::info(s.diagnostics_updated).title(s.page_system_title),
                    cx,
                );
            }))
    });

    let page_body = match page {
        AppPage::General => render_general_page(app, cx).into_any_element(),
        AppPage::Appearance => render_appearance_page(app, cx).into_any_element(),
        AppPage::MenuTools => render_menu_tools_page(app, cx).into_any_element(),
        AppPage::GoTo => render_go_to_page(app, cx).into_any_element(),
        AppPage::Extensions => render_extensions_page(app, cx).into_any_element(),
        AppPage::System => render_system_page(app, window, cx).into_any_element(),
        AppPage::Updates => render_updates_page(app, cx).into_any_element(),
    };

    let reduce_motion = cx.reduce_motion();
    let page_epoch = window.use_keyed_state("lynx-page-epoch", cx, |_, _| (page, 0u64));
    let anim_epoch = {
        let current = *page_epoch.read(cx);
        if current.0 != page {
            let next_epoch = current.1.wrapping_add(1);
            page_epoch.update(cx, |v, _| *v = (page, next_epoch));
            next_epoch
        } else {
            current.1
        }
    };
    let page_scroll = window
        .use_keyed_state(("lynx-page-scroll", page as usize), cx, |_, _| {
            ScrollHandle::new()
        })
        .read(cx)
        .clone();
    let ready_update_banner = (page != AppPage::Updates)
        .then(|| {
            app.update_state
                .ready_info()
                .filter(|info| {
                    app.config.skipped_update_version.as_deref() != Some(info.version.as_str())
                })
                .map(|info| info.version.clone())
        })
        .flatten();
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let pane_bg = window_surface_bg(
        theme,
        app.window_opacity,
        if theme.is_dark() { 0.86 } else { 0.94 },
    );
    let pane_corner = px(crate::ui_tweaks::MAIN_PANE_CORNER_RADIUS_PX);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let ready_banner_el = ready_update_banner.map(|ver| {
        HeroAlert::accent(
            "settings-update-ready-banner",
            format!("v{} → v{ver} · {}", updater::APP_VERSION, s.update_ready_desc),
        )
        .title(s.update_ready_title)
        .icon(IconName::Download)
        .surface_opacity(card_alpha)
        .action(
            h_flex()
                .gap_2()
                .items_center()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    HeroButton::new("banner-view-update")
                        .ghost()
                        .sm()
                        .label(s.update_release_notes_title)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_page(AppPage::Updates, cx);
                        })),
                )
                .child(
                    HeroButton::new("banner-install-update")
                        .primary()
                        .sm()
                        .icon(IconName::RefreshCw)
                        .label(s.update_install_now_btn)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.install_ready_update(cx);
                        })),
                ),
        )
        .into_any_element()
    });
    v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(pane_bg)
        .border_t_1()
        .border_s(px(1.), cx)
        .border_color(hero.separator.opacity(0.65))
        .when(!rtl, |this| this.rounded_tl(pane_corner))
        .when(rtl, |this| this.rounded_tr(pane_corner))
        .overflow_hidden()
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .justify_center()
                .border_b_1()
                .border_color(hero.separator.opacity(0.40))
                .child(
                    h_flex()
                        .w_full()
                        .max_w(rems(46.))
                        .justify_between()
                        .items_center()
                        .gap_4()
                        .px_6()
                        .py_3p5()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(
                            v_flex()
                                .gap_0p5()
                                .min_w_0()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(
                                    div()
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(hero.foreground)
                                        .child(page.title(s)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(page.subtitle(s)),
                                ),
                        )
                        .when_some(header_action, |this, btn| this.child(btn)),
                ),
        )
        .child(
            v_flex()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    v_flex()
                        .id(("page-scroll", page as usize))
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_y_scroll()
                        .lock_scroll_axis()
                        .track_scroll(&page_scroll)
                        .child(h_flex().w_full().justify_center().child({
                            let page_container = v_flex()
                                .w_full()
                                .max_w(rems(46.))
                                .px_6()
                                .py_5()
                                .gap_5()
                                .when_some(ready_banner_el, |col, banner| col.child(banner))
                                .child(page_body);
                            if !reduce_motion {
                                page_container
                                    .with_animation(
                                        ElementId::NamedInteger("lynx-page-enter".into(), anim_epoch),
                                        Animation::new(Duration::from_millis(200))
                                            .with_easing(HeroMotion::ease_out_fluid_fn()),
                                        |this, delta| this.opacity(delta).mt(px(6.0 * (1.0 - delta))),
                                    )
                                    .into_any_element()
                            } else {
                                page_container.into_any_element()
                            }
                        })),
                )
                .child(
                    HeroScrollShadow::vertical(&page_scroll)
                        .size(px(48.))
                        .alpha_mask(true),
                )
                .child(
                    Scrollbar::vertical(&page_scroll)
                        .id(("page-scrollbar", page as usize))
                        .placement(if rtl {
                            ScrollbarPlacement::BottomLeft
                        } else {
                            ScrollbarPlacement::BottomRight
                        }),
                ),
        )
}

fn general_surfaces_summary(
    active: bool,
    taskbar: bool,
    notif: bool,
    edit_box: bool,
    explorer_bar: bool,
    rtl: bool,
    s: &'static Strings,
) -> (usize, String) {
    let mut names = Vec::with_capacity(4);
    if taskbar {
        names.push(s.surface_taskbar_title);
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

fn render_general_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let active = app.installed && app.enabled;
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let (enabled_surfaces, surfaces_summary) = general_surfaces_summary(
        active,
        app.taskbar_menus,
        app.notification_center_menus,
        app.edit_box_menus,
        app.explorer_bar_menus,
        rtl,
        s,
    );

    let sub_surface_row = |icon_slug: &'static str,
                           title: &'static str,
                           desc: &'static str,
                           control: AnyElement|
     -> AnyElement {
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .py_2p5()
            .when(rtl, |this| this.flex_row_reverse())
            .when(!active, |this| this.opacity(hero.disabled_opacity))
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
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(hero.foreground)
                                    .child(crate::i18n::rtl_text(title, rtl)),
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
            "bell",
            s.surface_notif_title,
            s.replace_notif_menu_desc,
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
                .trailing_meta(format!("{enabled_surfaces} / 4"))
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
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(
                                            s.additional_surfaces_title,
                                            rtl,
                                        )),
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

    let edit_mode_section = section_block(
        s.show_edit_button_title,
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

fn render_appearance_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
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
            {
                let mut rows = vec![
                    setting_row(
                        s.color_theme_title,
                        s.color_theme_desc,
                    HeroTabs::new("theme-mode")
                        .compact(true)
                        .child(
                            HeroTabItem::new("theme-system", s.theme_system)
                                .selected(app.theme_pref == registry::ThemePreference::System),
                        )
                        .child(
                            HeroTabItem::new("theme-light", s.theme_light)
                                .selected(app.theme_pref == registry::ThemePreference::Light),
                        )
                        .child(
                            HeroTabItem::new("theme-dark", s.theme_dark)
                                .selected(app.theme_pref == registry::ThemePreference::Dark),
                        )
                        .on_select(cx.listener(|this, idx, window, cx| {
                            let pref = match idx {
                                0 => registry::ThemePreference::System,
                                1 => registry::ThemePreference::Light,
                                2 => registry::ThemePreference::Dark,
                                _ => return,
                            };
                            this.set_theme_preference(pref, window, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.menu_theme_title,
                    s.menu_theme_desc,
                    HeroSelect::new(&app.menu_theme_select)
                        .w(rems(13.5))
                        .menu_max_h(px(350.)),
                    theme,
                    rtl,
                )
                .into_any_element(),
                {
                    let presets = crate::ui_tweaks::DEFAULT_PRESET_COLORS;
                    let selected_custom_accent = app.adapt_accent_custom_color;
                    let is_custom_non_preset = selected_custom_accent
                        .is_some_and(|rgb| !presets.contains(&rgb));
                    let system_accent_dot = registry::windows_accent_palette().map(|p| {
                        let (r, g, b) = if theme.is_dark() { p.dark } else { p.light };
                        Rgba {
                            r: f32::from(r) / 255.0,
                            g: f32::from(g) / 255.0,
                            b: f32::from(b) / 255.0,
                            a: 1.0,
                        }
                    });
                    v_flex()
                        .w_full()
                        .gap_3()
                        .child(setting_row(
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
                        .when(app.adapt_accent, |this| {
                            this.child(
                                h_flex()
                                    .w_full()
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
                                            .child(s.adapt_accent_color_label),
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
                                                    .on_change(cx.listener(
                                                        |this, rgb, window, cx| {
                                                            this.adapt_accent_picker.update(
                                                                cx,
                                                                |p, cx| p.set_color(*rgb, window, cx),
                                                            );
                                                            this.set_adapt_accent_custom_color(
                                                                Some(*rgb),
                                                                cx,
                                                            );
                                                        },
                                                    ))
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
                                    ),
                            )
                        })
                        .into_any_element()
                },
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
            ];
            if app.menu_theme.supports_menu_opacity() {
                rows.push(
                    setting_row(
                        s.menu_opacity_title,
                        s.menu_opacity_desc,
                        opacity_slider_control(
                            &app.menu_opacity_slider,
                            app.menu_opacity,
                            theme,
                            rtl,
                        ),
                        theme,
                        rtl,
                    )
                    .into_any_element(),
                );
            }
            rows
            },
            theme,
            rtl,
            app.window_opacity,
        ))
        .child({
            let mut icon_rows = vec![
                setting_row(
                    s.icon_pack_title,
                    s.icon_pack_desc,
                    HeroSelect::new(&app.icon_pack_select).w(rems(15.0)),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ];

            if app.icon_pack == crate::config::IconPack::Solar {
                icon_rows.push(
                    v_flex()
                        .w_full()
                        .gap_2p5()
                        .when(!rtl, |this| this.items_start())
                        .when(rtl, |this| this.items_end())
                        .child(
                            v_flex()
                                .w_full()
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(s.solar_icon_style_title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(s.solar_icon_style_desc),
                                ),
                        )
                        .child(
                            HeroTabs::new("solar-icon-style")
                                .compact(true)
                                .child(
                                    HeroTabItem::new("solar-bold", s.solar_style_bold).selected(
                                        app.solar_icon_style == crate::config::SolarIconStyle::Bold,
                                    ),
                                )
                                .child(
                                    HeroTabItem::new(
                                        "solar-bold-duotone",
                                        s.solar_style_bold_duotone,
                                    )
                                    .selected(
                                        app.solar_icon_style
                                            == crate::config::SolarIconStyle::BoldDuotone,
                                    ),
                                )
                                .child(
                                    HeroTabItem::new("solar-linear", s.solar_style_linear)
                                        .selected(
                                            app.solar_icon_style
                                                == crate::config::SolarIconStyle::Linear,
                                        ),
                                )
                                .child(
                                    HeroTabItem::new(
                                        "solar-line-duotone",
                                        s.solar_style_line_duotone,
                                    )
                                    .selected(
                                        app.solar_icon_style
                                            == crate::config::SolarIconStyle::LineDuotone,
                                    ),
                                )
                                .on_select(cx.listener(|this, idx, _, cx| {
                                    if let Some(&style) = crate::config::SolarIconStyle::ALL.get(*idx)
                                    {
                                        this.set_solar_icon_style(style, cx);
                                    }
                                })),
                        )
                        .into_any_element(),
                );

                if app.solar_icon_style.is_duotone() {
                    let presets = crate::ui_tweaks::DEFAULT_PRESET_COLORS;
                    let is_custom_mode =
                        app.solar_duotone_color == crate::config::SolarDuotoneColor::Custom;
                    let selected_duotone_preset =
                        is_custom_mode.then_some(app.solar_duotone_custom_color);
                    let duotone_custom_non_preset =
                        is_custom_mode && !presets.contains(&app.solar_duotone_custom_color);
                    icon_rows.push(
                        v_flex()
                            .w_full()
                            .gap_2p5()
                            .when(!rtl, |this| this.items_start())
                            .when(rtl, |this| this.items_end())
                            .child(
                                v_flex()
                                    .w_full()
                                    .gap_0p5()
                                    .when(rtl, |this| this.items_end().text_right())
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_medium()
                                            .text_color(hero.foreground)
                                            .child(s.solar_duotone_color_title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(hero.muted)
                                            .child(s.solar_duotone_color_desc),
                                    ),
                            )
                            .child(
                                HeroTabs::new("solar-duotone-color")
                                    .compact(true)
                                    .child(
                                        HeroTabItem::new(
                                            "solar-duotone-current",
                                            s.solar_duotone_current,
                                        )
                                        .selected(
                                            app.solar_duotone_color
                                                == crate::config::SolarDuotoneColor::CurrentColor,
                                        ),
                                    )
                                    .child(
                                        HeroTabItem::new(
                                            "solar-duotone-accent",
                                            s.solar_duotone_accent,
                                        )
                                        .selected(
                                            app.solar_duotone_color
                                                == crate::config::SolarDuotoneColor::Accent,
                                        ),
                                    )
                                    .child(
                                        HeroTabItem::new(
                                            "solar-duotone-windows-blue",
                                            s.solar_duotone_windows_blue,
                                        )
                                        .selected(
                                            app.solar_duotone_color
                                                == crate::config::SolarDuotoneColor::WindowsBlue,
                                        ),
                                    )
                                    .child(
                                        HeroTabItem::new("solar-duotone-custom", s.color_custom)
                                            .selected(is_custom_mode),
                                    )
                                    .on_select(cx.listener(|this, idx, _, cx| {
                                        if let Some(&color) =
                                            crate::config::SolarDuotoneColor::ALL.get(*idx)
                                        {
                                            this.set_solar_duotone_color(color, cx);
                                        }
                                    })),
                            )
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
                            )
                            .into_any_element(),
                    );
                }
            }

            let solar_secondary_color = crate::icons::resolve_solar_duotone_secondary(
                app.solar_duotone_color,
                app.solar_duotone_custom_color,
                app.diagnostics.accent_palette,
                theme.is_dark(),
                theme.primary,
            );
            let preview_strip = h_flex()
                .gap_2p5()
                .px_3()
                .py_2()
                .rounded(hero.radius.xl)
                .bg(hero.surface_secondary)
                .border_1()
                .border_color(hero.border)
                .items_center()
                .when(rtl, |this| this.flex_row_reverse())
                .children(crate::icons::PREVIEW_ICONS.into_iter().map(|kind| {
                    crate::icons::render_menu_icon(
                        kind,
                        app.icon_pack,
                        app.solar_icon_style,
                        px(16.),
                        hero.foreground,
                        solar_secondary_color,
                        cx,
                    )
                }));

            icon_rows.push(
                setting_row(
                    s.icon_preview_title,
                    s.icon_preview_desc,
                    preview_strip,
                    theme,
                    rtl,
                )
                .into_any_element(),
            );

            settings_card(s.card_icons, icon_rows, theme, rtl, app.window_opacity)
        })
        .child(settings_card(
            s.card_font,
            vec![
                setting_row(
                    s.font_title,
                    s.font_desc,
                    HeroSelect::new(&app.font_select)
                        .searchable(true)
                        .search_placeholder(s.font_search_placeholder)
                        .empty_label(s.font_no_results)
                        .w(rems(15.0))
                        .menu_max_h(px(300.)),
                    theme,
                    rtl,
                )
                .into_any_element(),
                {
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
                    setting_row_owned(
                        s.font_file_title,
                        file_desc,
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
                    .into_any_element()
                },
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
                    HeroTabs::new("menu-density")
                        .compact(true)
                        .child(
                            HeroTabItem::new("density-standard", s.density_standard)
                                .selected(app.menu_density == registry::MenuDensity::Standard),
                        )
                        .child(
                            HeroTabItem::new("density-compact", s.density_compact)
                                .selected(app.menu_density == registry::MenuDensity::Compact),
                        )
                        .on_select(cx.listener(|this, idx, _, cx| {
                            let density = match idx {
                                0 => registry::MenuDensity::Standard,
                                1 => registry::MenuDensity::Compact,
                                _ => return,
                            };
                            this.set_menu_density(density, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.quick_bar_icon_only_title,
                    s.quick_bar_icon_only_desc,
                    HeroSwitch::new("quick-bar-icon-only")
                        .checked(app.quick_bar_icon_only)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_quick_bar_icon_only(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.hotkey_hints_title,
                    s.hotkey_hints_desc,
                    HeroTabs::new("hotkey-hint-style")
                        .compact(true)
                        .child(
                            HeroTabItem::new("hotkey-off", s.hotkey_off).selected(
                                app.hotkey_hint_style == crate::config::HotkeyHintStyle::Off,
                            ),
                        )
                        .child(
                            HeroTabItem::new("hotkey-underline", s.hotkey_underline).selected(
                                app.hotkey_hint_style == crate::config::HotkeyHintStyle::Underline,
                            ),
                        )
                        .child(
                            HeroTabItem::new("hotkey-accent", s.hotkey_accent).selected(
                                app.hotkey_hint_style == crate::config::HotkeyHintStyle::Accent,
                            ),
                        )
                        .child(
                            HeroTabItem::new("hotkey-keycaps", s.hotkey_keycaps).selected(
                                app.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps,
                            ),
                        )
                        .on_select(cx.listener(|this, idx, _, cx| {
                            let style = match idx {
                                0 => crate::config::HotkeyHintStyle::Off,
                                1 => crate::config::HotkeyHintStyle::Underline,
                                2 => crate::config::HotkeyHintStyle::Accent,
                                3 => crate::config::HotkeyHintStyle::Keycaps,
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
                        .when(!rtl, |this| this.items_start())
                        .when(rtl, |this| this.items_end())
                        .child(
                            v_flex()
                                .w_full()
                                .gap_0p5()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(s.open_animation_title),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(anim_desc),
                                ),
                        )
                        .child(
                            HeroTabs::new("menu-animation")
                                .compact(true)
                                .child(
                                    HeroTabItem::new("anim-none", s.anim_none).selected(
                                        app.menu_animation == crate::config::MenuAnimation::None,
                                    ),
                                )
                                .child(
                                    HeroTabItem::new("anim-windows", s.anim_windows).selected(
                                        app.menu_animation == crate::config::MenuAnimation::Windows,
                                    ),
                                )
                                .child(
                                    HeroTabItem::new("anim-fade", s.anim_fade).selected(
                                        app.menu_animation == crate::config::MenuAnimation::Fade,
                                    ),
                                )
                                .child(
                                    HeroTabItem::new("anim-slide", s.anim_slide).selected(
                                        app.menu_animation == crate::config::MenuAnimation::Slide,
                                    ),
                                )
                                .child(
                                    HeroTabItem::new("anim-staggered", s.anim_staggered).selected(
                                        app.menu_animation
                                            == crate::config::MenuAnimation::Staggered,
                                    ),
                                )
                                .on_select(cx.listener(|this, idx, _, cx| {
                                    let animation = match idx {
                                        0 => crate::config::MenuAnimation::None,
                                        1 => crate::config::MenuAnimation::Windows,
                                        2 => crate::config::MenuAnimation::Fade,
                                        3 => crate::config::MenuAnimation::Slide,
                                        4 => crate::config::MenuAnimation::Staggered,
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
                    HeroTabs::new("animation-speed")
                        .compact(true)
                        .child(
                            HeroTabItem::new("speed-snappy", s.speed_snappy).selected(
                                app.animation_speed == crate::config::AnimationSpeed::Snappy,
                            ),
                        )
                        .child(
                            HeroTabItem::new("speed-smooth", s.speed_smooth).selected(
                                app.animation_speed == crate::config::AnimationSpeed::Smooth,
                            ),
                        )
                        .child(
                            HeroTabItem::new("speed-relaxed", s.speed_relaxed).selected(
                                app.animation_speed == crate::config::AnimationSpeed::Relaxed,
                            ),
                        )
                        .on_select(cx.listener(|this, idx, _, cx| {
                            let speed = match idx {
                                0 => crate::config::AnimationSpeed::Snappy,
                                1 => crate::config::AnimationSpeed::Smooth,
                                2 => crate::config::AnimationSpeed::Relaxed,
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

pub(crate) fn build_shortcuts_dialog(
    dialog: Dialog,
    app_entity: Entity<LynxMenuApp>,
    _window: &mut Window,
    cx: &mut App,
) -> Dialog {
    let (s, rtl, window_opacity) = {
        let app = app_entity.read(cx);
        (app.language.strings(), app.is_rtl(), app.window_opacity)
    };
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);

    let body = v_flex()
        .w_full()
        .gap_5()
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
                    HeroKbd::from_stroke("cmd-x"),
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
            window_opacity,
        ))
        .child(settings_card(
            s.card_app_shortcuts,
            vec![
                setting_row(
                    s.page_general_title,
                    s.shortcut_general_desc,
                    HeroKbd::from_stroke("ctrl-1"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_appearance_title,
                    s.shortcut_appearance_desc,
                    HeroKbd::from_stroke("ctrl-2"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_menu_tools_title,
                    s.shortcut_menu_tools_desc,
                    HeroKbd::from_stroke("ctrl-3"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_go_to_title,
                    s.shortcut_go_to_desc,
                    HeroKbd::from_stroke("ctrl-4"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_extensions_title,
                    s.shortcut_extensions_desc,
                    HeroKbd::from_stroke("ctrl-5"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_system_title,
                    s.shortcut_system_desc,
                    HeroKbd::from_stroke("ctrl-6"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_updates_title,
                    s.shortcut_updates_desc,
                    HeroKbd::from_stroke("ctrl-7"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.shortcut_search_title,
                    s.shortcut_search_desc,
                    HeroKbd::from_stroke("ctrl-k"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.shortcut_sidebar_title,
                    s.shortcut_sidebar_desc,
                    HeroKbd::from_stroke("ctrl-b"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.page_shortcuts_title,
                    s.shortcut_shortcuts_desc,
                    HeroKbd::from_stroke("ctrl-/"),
                    theme,
                    rtl,
                )
                .into_any_element(),
                setting_row(
                    s.shortcut_quit_title,
                    s.shortcut_quit_desc,
                    HeroKbd::from_stroke("ctrl-q"),
                    theme,
                    rtl,
                )
                .into_any_element(),
            ],
            theme,
            rtl,
            window_opacity,
        ));

    dialog
        .centered()
        .w(px(580.))
        .bg(hero.overlay)
        .rounded(hero.radius.xxxl)
        .title(s.page_shortcuts_title)
        .child(body)
}

fn render_menu_tools_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();

    let mut clipboard_rows = vec![
        setting_row(
            s.extra_copy_path_title,
            s.extra_copy_path_desc,
            HeroSwitch::new("extra-copy-path-submenu")
                .checked(app.extra_features.copy_path_submenu)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_copy_path_submenu(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.copy_path_submenu {
        clipboard_rows.push(
            setting_row(
                s.extra_copy_path_default_title,
                s.extra_copy_path_default_desc,
                HeroTabs::new("extra-copy-path-default")
                    .compact(true)
                    .child(
                        HeroTabItem::new("copy-path-quoted", s.copy_path_quoted).selected(
                            app.extra_features.copy_path_default
                                == crate::config::CopyPathFormat::Quoted,
                        ),
                    )
                    .child(
                        HeroTabItem::new("copy-path-unquoted", s.copy_path_unquoted).selected(
                            app.extra_features.copy_path_default
                                == crate::config::CopyPathFormat::Unquoted,
                        ),
                    )
                    .child(
                        HeroTabItem::new("copy-path-forward", s.copy_path_forward).selected(
                            app.extra_features.copy_path_default
                                == crate::config::CopyPathFormat::ForwardSlashes,
                        ),
                    )
                    .on_select(cx.listener(|this, idx, _, cx| {
                        let fmt = match idx {
                            0 => crate::config::CopyPathFormat::Quoted,
                            1 => crate::config::CopyPathFormat::Unquoted,
                            2 => crate::config::CopyPathFormat::ForwardSlashes,
                            _ => return,
                        };
                        this.set_extra_copy_path_default(fmt, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        clipboard_rows.push(
            setting_row(
                s.extra_copy_path_dev_title,
                s.extra_copy_path_dev_desc,
                HeroSwitch::new("extra-copy-path-dev")
                    .checked(app.extra_features.copy_path_dev_formats)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_copy_path_dev_formats(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }
    clipboard_rows.push(
        setting_row(
            s.extra_copy_relative_title,
            s.extra_copy_relative_desc,
            HeroSwitch::new("extra-copy-relative-path")
                .checked(app.extra_features.copy_relative_path)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_copy_relative_path(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    );
    clipboard_rows.push(
        setting_row(
            s.extra_copy_hash_title,
            s.extra_copy_hash_desc,
            HeroSwitch::new("extra-copy-file-hash")
                .checked(app.extra_features.copy_file_hash)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_copy_file_hash(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    );
    clipboard_rows.push(
        setting_row(
            s.extra_copy_contents_title,
            s.extra_copy_contents_desc,
            HeroSwitch::new("extra-copy-file-contents")
                .checked(app.extra_features.copy_file_contents)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_copy_file_contents(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    );

    let mut view_menu_rows = vec![
        setting_row(
            s.extra_view_toggles_title,
            s.extra_view_toggles_desc,
            HeroSwitch::new("extra-view-toggles")
                .checked(app.extra_features.view_toggles)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_view_toggles(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.view_toggles {
        view_menu_rows.push(
            setting_row(
                s.extra_view_system_files_title,
                s.extra_view_system_files_desc,
                HeroSwitch::new("extra-view-system-files")
                    .checked(app.extra_features.view_toggles_system_files)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_view_system_files(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        view_menu_rows.push(
            setting_row(
                s.extra_view_desktop_title,
                s.extra_view_desktop_desc,
                HeroSwitch::new("extra-view-desktop")
                    .checked(app.extra_features.view_toggles_desktop)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_view_desktop(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        view_menu_rows.push(
            setting_row(
                s.extra_view_checkboxes_title,
                s.extra_view_checkboxes_desc,
                HeroSwitch::new("extra-view-checkboxes")
                    .checked(app.extra_features.view_toggles_checkboxes)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_view_checkboxes(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }

    let mut select_rows = vec![
        setting_row(
            s.extra_select_title,
            s.extra_select_desc,
            HeroSwitch::new("extra-quick-select")
                .checked(app.extra_features.quick_select)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_quick_select(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.quick_select {
        select_rows.push(
            setting_row(
                s.extra_select_style_title,
                s.extra_select_style_desc,
                HeroTabs::new("extra-quick-select-style")
                    .compact(true)
                    .child(
                        HeroTabItem::new("select-style-submenu", s.select_style_submenu).selected(
                            app.extra_features.quick_select_style
                                == crate::config::SelectMenuStyle::Submenu,
                        ),
                    )
                    .child(
                        HeroTabItem::new("select-style-inline", s.select_style_inline).selected(
                            app.extra_features.quick_select_style
                                == crate::config::SelectMenuStyle::Inline,
                        ),
                    )
                    .on_select(cx.listener(|this, idx, _, cx| {
                        let style = match idx {
                            0 => crate::config::SelectMenuStyle::Submenu,
                            1 => crate::config::SelectMenuStyle::Inline,
                            _ => return,
                        };
                        this.set_extra_quick_select_style(style, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        select_rows.push(
            setting_row(
                s.extra_select_same_type_title,
                s.extra_select_same_type_desc,
                HeroSwitch::new("extra-quick-select-same-type")
                    .checked(app.extra_features.quick_select_same_type)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_quick_select_same_type(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        select_rows.push(
            setting_row(
                s.extra_select_desktop_title,
                s.extra_select_desktop_desc,
                HeroSwitch::new("extra-quick-select-desktop")
                    .checked(app.extra_features.quick_select_desktop)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_quick_select_desktop(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }

    let mut attr_rows = vec![
        setting_row(
            s.extra_attr_title,
            s.extra_attr_desc,
            HeroSwitch::new("extra-file-attributes")
                .checked(app.extra_features.file_attributes)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_file_attributes(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.file_attributes {
        attr_rows.push(
            setting_row(
                s.extra_attr_dates_title,
                s.extra_attr_dates_desc,
                HeroSwitch::new("extra-file-attributes-dates")
                    .checked(app.extra_features.file_attributes_dates)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_file_attributes_dates(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        attr_rows.push(
            setting_row(
                s.extra_attr_touch_title,
                s.extra_attr_touch_desc,
                HeroSwitch::new("extra-file-attributes-touch")
                    .checked(app.extra_features.file_attributes_touch)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_file_attributes_touch(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        attr_rows.push(
            setting_row(
                s.extra_attr_size_title,
                s.extra_attr_size_desc,
                HeroSwitch::new("extra-file-attributes-size")
                    .checked(app.extra_features.file_attributes_size)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_file_attributes_size(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }

    let mut folder_size_rows = vec![
        setting_row(
            s.extra_folder_size_title,
            s.extra_folder_size_desc,
            HeroSwitch::new("extra-folder-size")
                .checked(app.extra_features.folder_size)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_folder_size(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.folder_size {
        folder_size_rows.push(
            setting_row(
                s.extra_select_style_title,
                s.extra_folder_size_style_desc,
                HeroTabs::new("extra-folder-size-style")
                    .compact(true)
                    .child(
                        HeroTabItem::new("folder-size-style-submenu", s.select_style_submenu)
                            .selected(
                                app.extra_features.folder_size_style
                                    == crate::config::SelectMenuStyle::Submenu,
                            ),
                    )
                    .child(
                        HeroTabItem::new("folder-size-style-inline", s.select_style_inline)
                            .selected(
                                app.extra_features.folder_size_style
                                    == crate::config::SelectMenuStyle::Inline,
                            ),
                    )
                    .on_select(cx.listener(|this, idx, _, cx| {
                        let style = match idx {
                            0 => crate::config::SelectMenuStyle::Submenu,
                            1 => crate::config::SelectMenuStyle::Inline,
                            _ => return,
                        };
                        this.set_extra_folder_size_style(style, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        folder_size_rows.push(
            setting_row(
                s.extra_folder_size_show_size_title,
                "",
                HeroSwitch::new("extra-folder-size-show-size")
                    .checked(app.extra_features.folder_size_show_size)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_folder_size_show_size(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        folder_size_rows.push(
            setting_row(
                s.extra_folder_size_show_files_title,
                "",
                HeroSwitch::new("extra-folder-size-show-files")
                    .checked(app.extra_features.folder_size_show_files)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_folder_size_show_files(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        folder_size_rows.push(
            setting_row(
                s.extra_folder_size_show_folders_title,
                "",
                HeroSwitch::new("extra-folder-size-show-folders")
                    .checked(app.extra_features.folder_size_show_folders)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_folder_size_show_folders(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        folder_size_rows.push(
            setting_row(
                s.extra_folder_size_show_items_title,
                "",
                HeroSwitch::new("extra-folder-size-show-items")
                    .checked(app.extra_features.folder_size_show_items)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_folder_size_show_items(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }

    let mut util_rows = vec![
        setting_row(
            s.extra_utils_title,
            s.extra_utils_desc,
            HeroSwitch::new("extra-quick-utilities")
                .checked(app.extra_features.quick_utilities)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_quick_utilities(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.quick_utilities {
        util_rows.push(
            setting_row(
                s.extra_util_change_ext_title,
                s.extra_util_change_ext_desc,
                HeroSwitch::new("extra-util-change-ext")
                    .checked(app.extra_features.util_change_ext)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_change_ext(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        util_rows.push(
            setting_row(
                s.extra_util_new_templates_title,
                s.extra_util_new_templates_desc,
                HeroSwitch::new("extra-util-new-templates")
                    .checked(app.extra_features.util_new_templates)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_new_templates(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        util_rows.push(
            setting_row(
                s.extra_util_folder_options_title,
                s.extra_util_folder_options_desc,
                HeroSwitch::new("extra-util-folder-options")
                    .checked(app.extra_features.util_folder_options)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_folder_options(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        util_rows.push(
            setting_row(
                s.extra_util_take_ownership_title,
                s.extra_util_take_ownership_desc,
                HeroSwitch::new("extra-util-take-ownership")
                    .checked(app.extra_features.util_take_ownership)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_take_ownership(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        util_rows.push(
            setting_row(
                s.extra_util_reg_dll_title,
                s.extra_util_reg_dll_desc,
                HeroSwitch::new("extra-util-reg-dll")
                    .checked(app.extra_features.util_reg_dll)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_reg_dll(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        util_rows.push(
            setting_row(
                s.extra_util_unblock_file_title,
                s.extra_util_unblock_file_desc,
                HeroSwitch::new("extra-util-unblock-file")
                    .checked(app.extra_features.util_unblock_file)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_util_unblock_file(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }

    let mut tb_power_rows = vec![
        setting_row(
            s.extra_tb_power_title,
            s.extra_tb_power_desc,
            HeroSwitch::new("extra-taskbar-power-actions")
                .checked(app.extra_features.taskbar_power_actions)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_taskbar_power_actions(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if !app.taskbar_menus {
        let hero = HeroTokens::for_theme(theme);
        tb_power_rows.push(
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
                        .child(s.extra_tb_requires_taskbar_note),
                )
                .child(
                    HeroButton::new("taskbar-power-open-general")
                        .ghost()
                        .sm()
                        .label(s.extra_tb_open_general)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_general_surfaces(cx);
                        })),
                )
                .into_any_element(),
        );
    }
    if app.extra_features.taskbar_power_actions {
        tb_power_rows.push(
            setting_row(
                s.extra_tb_window_actions_title,
                s.extra_tb_window_actions_desc,
                HeroSwitch::new("extra-taskbar-window-actions")
                    .checked(app.extra_features.taskbar_window_actions)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_taskbar_window_actions(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        if app.extra_features.taskbar_window_actions {
            tb_power_rows.push(
                setting_row(
                    s.extra_tb_window_submenu_title,
                    s.extra_tb_window_submenu_desc,
                    HeroSwitch::new("extra-taskbar-window-submenu")
                        .checked(app.extra_features.taskbar_window_submenu)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_extra_taskbar_window_submenu(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
            );
        }
        tb_power_rows.push(
            setting_row(
                s.extra_tb_restart_explorer_title,
                s.extra_tb_restart_explorer_desc,
                HeroSwitch::new("extra-taskbar-restart-explorer")
                    .checked(app.extra_features.taskbar_restart_explorer)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_taskbar_restart_explorer(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        if app.extra_features.taskbar_restart_explorer {
            tb_power_rows.push(
                setting_row(
                    s.extra_tb_restart_always_title,
                    s.extra_tb_restart_always_desc,
                    HeroSwitch::new("extra-taskbar-restart-explorer-always")
                        .checked(app.extra_features.taskbar_restart_explorer_always)
                        .on_change(cx.listener(|this, next, _, cx| {
                            this.toggle_extra_taskbar_restart_explorer_always(*next, cx);
                        })),
                    theme,
                    rtl,
                )
                .into_any_element(),
            );
        }
        tb_power_rows.push(
            setting_row(
                s.extra_tb_power_group_title,
                s.extra_tb_power_group_desc,
                HeroSwitch::new("extra-taskbar-power-group")
                    .checked(app.extra_features.taskbar_power_group)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_taskbar_power_group(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
    }

    v_flex()
        .w_full()
        .gap_6()
        .child(settings_card(
            s.card_extra_clipboard,
            clipboard_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_extra_view_menu,
            view_menu_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_extra_select,
            select_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_extra_attr,
            attr_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_extra_folder_size,
            folder_size_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_extra_utils,
            util_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
        .child(settings_card(
            s.card_extra_taskbar_power,
            tb_power_rows,
            theme,
            rtl,
            app.window_opacity,
        ))
}

fn render_go_to_page(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();

    let mut go_to_rows = vec![
        setting_row(
            s.extra_go_to_title,
            s.extra_go_to_desc,
            HeroSwitch::new("extra-go-to")
                .checked(app.extra_features.go_to)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_extra_go_to(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];
    if app.extra_features.go_to {
        go_to_rows.push(
            setting_row(
                s.extra_go_to_folders_title,
                s.extra_go_to_folders_desc,
                HeroSwitch::new("extra-go-to-folders")
                    .checked(app.extra_features.go_to_folders)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_folders(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_drives_title,
                s.extra_go_to_drives_desc,
                HeroSwitch::new("extra-go-to-drives")
                    .checked(app.extra_features.go_to_drives)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_drives(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_quick_access_title,
                s.extra_go_to_quick_access_desc,
                HeroSwitch::new("extra-go-to-quick-access")
                    .checked(app.extra_features.go_to_quick_access)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_quick_access(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_settings_title,
                s.extra_go_to_settings_desc,
                HeroSwitch::new("extra-go-to-settings")
                    .checked(app.extra_features.go_to_settings)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_settings(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_tools_title,
                s.extra_go_to_tools_desc,
                HeroSwitch::new("extra-go-to-tools")
                    .checked(app.extra_features.go_to_tools)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_tools(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_explorer_title,
                s.extra_go_to_explorer_desc,
                HeroSwitch::new("extra-go-to-explorer")
                    .checked(app.extra_features.go_to_explorer)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_explorer(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_desktop_title,
                s.extra_go_to_desktop_desc,
                HeroSwitch::new("extra-go-to-desktop")
                    .checked(app.extra_features.go_to_desktop)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_desktop(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_taskbar_title,
                s.extra_go_to_taskbar_desc,
                HeroSwitch::new("extra-go-to-taskbar")
                    .checked(app.extra_features.go_to_taskbar)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_taskbar(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_items_title,
                s.extra_go_to_items_desc,
                HeroSwitch::new("extra-go-to-items")
                    .checked(app.extra_features.go_to_items)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_items(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_pin_action_title,
                s.extra_go_to_pin_action_desc,
                HeroSwitch::new("extra-go-to-pin-action")
                    .checked(app.extra_features.go_to_pin_action)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_pin_action(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_add_current_title,
                s.extra_go_to_add_current_desc,
                HeroSwitch::new("extra-go-to-show-add-current")
                    .checked(app.extra_features.go_to_show_add_current)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_show_add_current(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_show_manage_title,
                s.extra_go_to_show_manage_desc,
                HeroSwitch::new("extra-go-to-show-manage")
                    .checked(app.extra_features.go_to_show_manage)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_show_manage(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_current_window_title,
                s.extra_go_to_current_window_desc,
                HeroSwitch::new("extra-go-to-current-window")
                    .checked(app.extra_features.go_to_current_window)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_current_window(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );
        go_to_rows.push(
            setting_row(
                s.extra_go_to_hide_missing_title,
                s.extra_go_to_hide_missing_desc,
                HeroSwitch::new("extra-go-to-hide-missing")
                    .checked(app.extra_features.go_to_hide_missing)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_extra_go_to_hide_missing(*next, cx);
                    })),
                theme,
                rtl,
            )
            .into_any_element(),
        );

        let hero = HeroTokens::for_theme(theme);
        let missing_keys = crate::shell_go_to::missing_custom_keys();
        let mut custom_list = v_flex().w_full().gap_2();

        // Action bar: Add folder / Add file / Add link
        custom_list = custom_list.child(
            h_flex()
                .flex_row_dir(cx)
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .flex_wrap()
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_0p5()
                        .when(rtl, |d| d.items_end())
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(s.extra_go_to_custom_title),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(s.extra_go_to_custom_desc),
                        ),
                )
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .gap_1p5()
                        .flex_shrink_0()
                        .child(
                            HeroButton::new("go-to-add-folder")
                                .outline()
                                .with_size(HeroSize::Sm)
                                .icon(IconName::FolderOpen)
                                .label(s.extra_go_to_add_folder)
                                .disabled(app.go_to_picking_item)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.pick_go_to_folder(cx);
                                })),
                        )
                        .child(
                            HeroButton::new("go-to-add-file")
                                .outline()
                                .with_size(HeroSize::Sm)
                                .icon(IconName::FileText)
                                .label(s.extra_go_to_add_file)
                                .disabled(app.go_to_picking_item)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.pick_go_to_file(cx);
                                })),
                        )
                        .child(
                            HeroButton::new("go-to-add-link")
                                .outline()
                                .with_size(HeroSize::Sm)
                                .icon(IconName::ExternalLink)
                                .label(s.extra_go_to_add_link)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_go_to_add_link(window, cx);
                                })),
                        ),
                ),
        );

        if app.go_to_adding_link {
            custom_list = custom_list.child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .p_3()
                    .rounded(hero.radius.lg)
                    .bg(hero.default.opacity(0.45))
                    .border_1()
                    .border_color(hero.border)
                    .child(Input::new(&app.go_to_link_path_input).with_size(Size::Small))
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .w_full()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&app.go_to_link_label_input).with_size(Size::Small)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Input::new(&app.go_to_link_group_input).with_size(Size::Small)),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .justify_end()
                            .gap_1p5()
                            .child(
                                HeroButton::new("go-to-link-cancel")
                                    .ghost()
                                    .with_size(HeroSize::Sm)
                                    .label(s.extra_go_to_cancel)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_go_to_add_link(window, cx);
                                    })),
                            )
                            .child(
                                HeroButton::new("go-to-link-save")
                                    .with_size(HeroSize::Sm)
                                    .label(s.extra_go_to_save)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_go_to_link(cx);
                                    })),
                            ),
                    ),
            );
        }

        if app.extra_features.go_to_custom_items.is_empty() {
            custom_list = custom_list.child(
                div()
                    .w_full()
                    .py_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .when(rtl, |d| d.text_right())
                    .child(s.extra_go_to_custom_empty),
            );
        } else {
            let total = app.extra_features.go_to_custom_items.len();
            for (idx, entry) in app.extra_features.go_to_custom_items.iter().enumerate() {
                let key = crate::config::GoToCustomItem::normalized_key(&entry.path);
                let is_missing = missing_keys.contains(&key);
                let kind_icon = match entry.kind {
                    crate::config::GoToCustomKind::Folder => IconName::Folder,
                    crate::config::GoToCustomKind::File => IconName::FileText,
                    crate::config::GoToCustomKind::Link => IconName::ExternalLink,
                };
                if app.go_to_editing_idx == Some(idx) {
                    custom_list = custom_list.child(
                        v_flex()
                            .w_full()
                            .gap_2()
                            .p_2p5()
                            .rounded(hero.radius.lg)
                            .bg(hero.default.opacity(0.45))
                            .border_1()
                            .border_color(hero.border)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(entry.path.clone()),
                            )
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .w_full()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(Input::new(&app.go_to_edit_label_input).with_size(Size::Small)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .child(Input::new(&app.go_to_edit_group_input).with_size(Size::Small)),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .justify_end()
                                    .gap_1p5()
                                    .child(
                                        HeroButton::new(("go-to-edit-cancel", idx))
                                            .ghost()
                                            .with_size(HeroSize::Sm)
                                            .label(s.extra_go_to_cancel)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.cancel_edit_go_to_item(cx);
                                            })),
                                    )
                                    .child(
                                        HeroButton::new(("go-to-edit-save", idx))
                                            .with_size(HeroSize::Sm)
                                            .label(s.extra_go_to_save)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.save_edit_go_to_item(cx);
                                            })),
                                    ),
                            ),
                    );
                    continue;
                }

                let group_trim = entry.group.trim();
                custom_list = custom_list.child(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2p5()
                        .py_1p5()
                        .rounded(hero.radius.lg)
                        .bg(hero.default.opacity(0.32))
                        .border_1()
                        .border_color(hero.border)
                        .child(
                            h_flex()
                                .flex_row_dir(cx)
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(kind_icon)
                                        .with_size(Size::Small)
                                        .text_color(if is_missing {
                                            hero.warning
                                        } else {
                                            theme.muted_foreground
                                        })
                                        .flex_shrink_0(),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .when(rtl, |d| d.items_end())
                                        .child(
                                            h_flex()
                                                .flex_row_dir(cx)
                                                .items_center()
                                                .gap_1p5()
                                                .min_w_0()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(theme.foreground)
                                                        .truncate()
                                                        .child(entry.display_label()),
                                                )
                                                .when(!group_trim.is_empty(), |r| {
                                                    r.child(
                                                        HeroChip::new(group_trim.to_string())
                                                            .with_size(HeroSize::Sm)
                                                            .color(HeroChipColor::Accent)
                                                            .variant(HeroChipVariant::Soft),
                                                    )
                                                })
                                                .when(is_missing, |r| {
                                                    r.child(
                                                        HeroChip::new(s.extra_go_to_missing_badge)
                                                            .with_size(HeroSize::Sm)
                                                            .color(HeroChipColor::Warning)
                                                            .variant(HeroChipVariant::Soft),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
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
                                        .with_size(HeroSize::Sm)
                                        .icon(IconName::SlidersHorizontal)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.start_edit_go_to_item(idx, window, cx);
                                        })),
                                )
                                .child(
                                    HeroButton::new(("go-to-item-up", idx))
                                        .ghost()
                                        .with_size(HeroSize::Sm)
                                        .icon(IconName::ArrowUp)
                                        .disabled(idx == 0)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.move_go_to_item(idx, -1, cx);
                                        })),
                                )
                                .child(
                                    HeroButton::new(("go-to-item-down", idx))
                                        .ghost()
                                        .with_size(HeroSize::Sm)
                                        .icon(IconName::ArrowDown)
                                        .disabled(idx + 1 >= total)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.move_go_to_item(idx, 1, cx);
                                        })),
                                )
                                .child(
                                    HeroButton::new(("go-to-item-remove", idx))
                                        .ghost()
                                        .with_size(HeroSize::Sm)
                                        .icon(IconName::Trash)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.remove_go_to_item(idx, cx);
                                        })),
                                ),
                        ),
                );
            }
        }
        go_to_rows.push(custom_list.into_any_element());

        // Collapsible per-item built-in visibility picker
        let hidden_count = app.extra_features.go_to_hidden_builtins.len();
        let mut builtins_box = v_flex().w_full().gap_2p5().child(
            h_flex()
                .flex_row_dir(cx)
                .w_full()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_0p5()
                        .when(rtl, |d| d.items_end())
                        .child(
                            h_flex()
                                .flex_row_dir(cx)
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.foreground)
                                        .child(s.extra_go_to_builtins_title),
                                )
                                .when(hidden_count > 0, |r| {
                                    r.child(
                                        HeroChip::new(format!(
                                            "{} {}",
                                            hidden_count, s.extra_go_to_hidden_suffix
                                        ))
                                        .with_size(HeroSize::Sm)
                                        .color(HeroChipColor::Default)
                                        .variant(HeroChipVariant::Soft),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(s.extra_go_to_builtins_desc),
                        ),
                )
                .child(
                    HeroButton::new("go-to-builtins-toggle")
                        .outline()
                        .with_size(HeroSize::Sm)
                        .label(if app.go_to_builtins_expanded {
                            s.extra_go_to_builtins_hide
                        } else {
                            s.extra_go_to_builtins_customize
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_go_to_builtins_expanded(cx);
                        })),
                ),
        );

        if app.go_to_builtins_expanded {
            let hidden = &app.extra_features.go_to_hidden_builtins;
            let groups: &[(&'static str, &[crate::shell_go_to::BuiltinDef])] = &[
                (s.extra_go_to_folders_title, crate::shell_go_to::BUILTIN_FOLDERS),
                (s.extra_go_to_settings_title, crate::shell_go_to::BUILTIN_SETTINGS),
                (s.extra_go_to_tools_title, crate::shell_go_to::BUILTIN_TOOLS),
            ];
            for (group_title, defs) in groups {
                let mut grid = h_flex().flex_row_dir(cx).flex_wrap().gap_3().w_full();
                for def in *defs {
                    let key = def.key;
                    let visible = !hidden.iter().any(|k| k.eq_ignore_ascii_case(key));
                    grid = grid.child(
                        HeroCheckbox::new(("go-to-builtin", def.id as usize))
                            .checked(visible)
                            .label((def.label)(s))
                            .on_change(cx.listener(move |this, _, _, cx| {
                                this.toggle_go_to_hidden_builtin(key, cx);
                            })),
                    );
                }
                builtins_box = builtins_box.child(
                    v_flex()
                        .w_full()
                        .gap_1p5()
                        .when(rtl, |d| d.items_end())
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.muted_foreground)
                                .child(*group_title),
                        )
                        .child(grid),
                );
            }
        }
        go_to_rows.push(builtins_box.into_any_element());
    }

    v_flex().w_full().gap_6().child(settings_card(
        s.card_extra_go_to,
        go_to_rows,
        theme,
        rtl,
        app.window_opacity,
    ))
}

fn render_extensions_page(app: &LynxMenuApp, cx: &mut Context<LynxMenuApp>) -> impl IntoElement {
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(cx.theme(), app.window_opacity);
    v_flex()
        .w_full()
        .gap_6()
        .child(render_shell_extensions_section(app, card_alpha, rtl, cx))
}

fn render_updates_page(app: &LynxMenuApp, cx: &mut Context<LynxMenuApp>) -> impl IntoElement {
    let rtl = app.is_rtl();
    v_flex()
        .w_full()
        .gap_6()
        .child(render_updates_card(app, rtl, cx))
}

fn render_system_page(
    app: &LynxMenuApp,
    _window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let lang = app.language;
    let s = lang.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(cx.theme(), app.window_opacity);
    let cache_section = render_cache_section(app, card_alpha, rtl, cx).into_any_element();
    let theme = cx.theme();
    let diag = &app.diagnostics;
    let hero = HeroTokens::for_theme(theme);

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
                HeroAlert::warning("dll-path-mismatch", s.dll_mismatch_body)
                    .title(s.dll_mismatch_title)
                    .surface_opacity(card_alpha),
            )
        })
        .when(
            app.installed && app.enabled && !diag.explorer_hook_loaded,
            |this| {
                this.child(
                    HeroAlert::accent("explorer-not-loaded", s.waiting_explorer_body)
                        .title(s.waiting_explorer_title)
                        .surface_opacity(card_alpha),
                )
            },
        )
        .when_some(app.hook_error.clone(), |this, err| {
            this.child(
                HeroAlert::danger("system-hook-error", err)
                    .title(s.action_failed_title)
                    .surface_opacity(card_alpha)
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
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(hero.foreground)
                                    .child(s.per_user_reg_title),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(hero.muted)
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
                                    HeroButton::new("install-hook")
                                        .primary()
                                        .sm()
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
                                    HeroButton::new("reattach-explorer")
                                        .outline()
                                        .sm()
                                        .icon(IconName::Plug)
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
                                    .icon(IconName::RefreshCw)
                                    .loading(app.restarting_explorer)
                                    .label(if app.restarting_explorer {
                                        s.restarting_explorer
                                    } else {
                                        s.restart_explorer_ellipsis
                                    })
                                    .on_click(move |_, window, cx| {
                                        let entity = entity_restart.clone();
                                        window.open_alert_dialog(cx, move |alert, _, cx| {
                                            let entity = entity.clone();
                                            alert
                                                .centered()
                                                .bg(HeroTokens::for_theme(cx.theme()).overlay)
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
                                    HeroButton::new("uninstall-hook")
                                        .danger()
                                        .sm()
                                        .icon(IconName::Trash)
                                        .label(s.uninstall_hook_ellipsis)
                                        .on_click(move |_, window, cx| {
                                            let entity = entity_uninstall.clone();
                                            window.open_alert_dialog(cx, move |alert, _, cx| {
                                                let entity = entity.clone();
                                                alert
                                                    .centered()
                                                    .bg(HeroTokens::for_theme(cx.theme()).overlay)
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
            HeroDescriptionList::new()
                .surface_opacity(card_alpha)
                .label_width(rems(10.5).to_pixels(px(16.)))
                .item(s.diag_hook_dll, mono_value("diag-dll", dll_status, theme))
                .item(
                    s.diag_com_handler,
                    mono_value("diag-handler", handler_status, theme),
                )
                .item(s.diag_win11_override, win11_status)
                .item(s.diag_explorer_module, explorer_status)
                .item(
                    s.diag_named_pipe,
                    mono_value("diag-pipe", diag.pipe_name.to_string(), theme),
                ),
            theme,
            rtl,
        ))
        .child(cache_section)
        .child(settings_card(
            s.card_troubleshooting,
            vec![
                setting_row(
                    s.trace_logging_title,
                    s.trace_logging_desc,
                    HeroSwitch::new("debug-logging")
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
                            HeroButton::new("open-debug-log")
                                .outline()
                                .sm()
                                .icon(IconName::ExternalLink)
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
                )
                .into_any_element(),
                setting_row(
                    s.reset_prefs_title,
                    s.reset_prefs_desc,
                    HeroButton::new("reset-preferences")
                        .outline()
                        .sm()
                        .icon(IconName::RotateCcw)
                        .label(s.reset_ellipsis)
                        .on_click(move |_, window, cx| {
                            let entity = entity_reset.clone();
                            window.open_alert_dialog(cx, move |alert, _, cx| {
                                let entity = entity.clone();
                                alert
                                    .centered()
                                    .bg(HeroTokens::for_theme(cx.theme()).overlay)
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

fn render_updates_card(
    app: &LynxMenuApp,
    rtl: bool,
    cx: &mut Context<LynxMenuApp>,
) -> gpui_kit::AnyElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let is_checking = matches!(app.update_state, updater::UpdateState::Checking);
    let is_busy = app.update_state.is_busy();

    let status_text = match &app.update_state {
        updater::UpdateState::Idle => s.update_status_idle.to_string(),
        updater::UpdateState::Checking => s.update_status_checking.to_string(),
        updater::UpdateState::UpToDate => s.update_status_up_to_date.to_string(),
        updater::UpdateState::Available(_) => s.update_status_available.to_string(),
        updater::UpdateState::Downloading { .. } => s.update_status_downloading.to_string(),
        updater::UpdateState::Verifying { .. } => s.update_status_verifying.to_string(),
        updater::UpdateState::ReadyToInstall { .. } => s.update_status_ready.to_string(),
        updater::UpdateState::Error { .. } => s.update_error_title.to_string(),
    };

    let mut rows: Vec<AnyElement> = vec![
        setting_row_owned(
            s.update_current_version_title,
            format!("v{} · {status_text}", updater::APP_VERSION),
            HeroButton::new("check-updates")
                .outline()
                .sm()
                .icon(IconName::RefreshCw)
                .loading(is_checking)
                .disabled(is_busy)
                .label(if is_checking {
                    s.update_checking_btn
                } else {
                    s.update_check_btn
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.check_for_updates(true, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    ];

    if let Some(info) = app.update_state.available_info().cloned() {
        let can_auto_install = info.can_auto_install();
        let is_downloading = matches!(app.update_state, updater::UpdateState::Downloading { .. });
        let is_verifying = matches!(app.update_state, updater::UpdateState::Verifying { .. });
        let is_ready = matches!(app.update_state, updater::UpdateState::ReadyToInstall { .. });
        let mut meta_parts = Vec::new();
        if let Some(date) = &info.published_date {
            meta_parts.push(date.clone());
        }
        if let Some(size) = info.setup_size {
            meta_parts.push(format_bytes(size));
        }
        let meta_line = meta_parts.join(" · ");

        let categorized = updater::categorize_release_notes(&info.body);
        let notes_content = if categorized.sections.is_empty()
            && categorized.intro.is_empty()
            && categorized.source.is_empty()
        {
            div()
                .text_size(px(13.))
                .text_color(hero.muted)
                .child(s.update_release_notes_empty)
                .into_any_element()
        } else {
            render_release_notes_categories(categorized, s, &hero, theme, rtl).into_any_element()
        };

        let progress_el = match &app.update_state {
            updater::UpdateState::Downloading { downloaded, total, .. } => {
                let (val, output) = match total {
                    Some(t) if *t > 0 => {
                        let frac = (*downloaded as f64 / *t as f64).clamp(0.0, 1.0) as f32;
                        let pct = (frac * 100.0).round() as u32;
                        (
                            Some(frac),
                            format!(
                                "{pct}% ({} / {})",
                                format_bytes(*downloaded),
                                format_bytes(*t)
                            ),
                        )
                    }
                    _ => (None, format_bytes(*downloaded)),
                };
                Some(
                    HeroProgressBar::new()
                        .value(val)
                        .color(HeroProgressColor::Accent)
                        .label(s.update_status_downloading)
                        .output(output)
                        .sm()
                        .into_any_element(),
                )
            }
            updater::UpdateState::Verifying { .. } => Some(
                HeroProgressBar::new()
                    .value(None)
                    .color(HeroProgressColor::Success)
                    .label(s.update_status_verifying)
                    .sm()
                    .into_any_element(),
            ),
            updater::UpdateState::ReadyToInstall { .. } => Some(
                HeroAlert::success("update-ready-card-alert", s.update_ready_desc)
                    .title(s.update_ready_title)
                    .surface_opacity(card_surface_alpha(theme, app.window_opacity))
                    .into_any_element(),
            ),
            _ => None,
        };

        let info_install = info.clone();
        let ver_skip = info.version.clone();
        let gh_url = info.html_url.clone();

        let (update_kind, ver_prefix, ver_changed) =
            updater::compare_version_change(updater::APP_VERSION, &info.version);
        let (kind_chip_color, kind_bg, kind_fg, kind_label) = match update_kind {
            updater::UpdateKind::Major => (
                HeroChipColor::Danger,
                hero.danger_soft,
                hero.danger_soft_foreground,
                s.update_kind_major,
            ),
            updater::UpdateKind::Minor => (
                HeroChipColor::Accent,
                hero.accent_soft,
                hero.accent_soft_foreground,
                s.update_kind_minor,
            ),
            updater::UpdateKind::Patch => (
                HeroChipColor::Success,
                hero.success_soft,
                hero.success_soft_foreground,
                s.update_kind_patch,
            ),
            updater::UpdateKind::PreRelease => (
                HeroChipColor::Warning,
                hero.warning_soft,
                hero.warning_soft_foreground,
                s.update_kind_prerelease,
            ),
        };
        // Keep the version transition pill LTR even in RTL locales so dotted numbers read cleanly.
        let version_diff_pill = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap_1p5()
            .rounded(hero.radius.xxl)
            .border_1()
            .border_color(kind_fg.opacity(0.22))
            .bg(kind_bg)
            .px_2p5()
            .py_0p5()
            .text_xs()
            .line_height(relative(1.35))
            .child(
                div()
                    .font_medium()
                    .text_color(hero.muted)
                    .child(format!("v{}", updater::APP_VERSION)),
            )
            .child(
                Icon::new(IconName::ArrowRight)
                    .with_size(Size::XSmall)
                    .text_color(kind_fg.opacity(0.8)),
            )
            .child(
                h_flex()
                    .items_center()
                    .child(
                        div()
                            .font_medium()
                            .text_color(hero.foreground.opacity(0.75))
                            .child(format!("v{ver_prefix}")),
                    )
                    .child(div().font_bold().text_color(kind_fg).child(ver_changed)),
            );

        rows.push(
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .when(rtl, |r| r.flex_row_reverse())
                        .child(
                            h_flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .when(rtl, |r| r.flex_row_reverse())
                                .child(version_diff_pill)
                                .child(
                                    HeroChip::new(kind_label)
                                        .color(kind_chip_color)
                                        .variant(HeroChipVariant::Soft)
                                        .sm(),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(s.update_release_notes_title),
                                ),
                        )
                        .when(!meta_line.is_empty(), |r| {
                            r.child(div().text_xs().text_color(hero.muted).child(meta_line))
                        }),
                )
                .when_some(progress_el, |col, bar| col.child(bar))
                .when(!can_auto_install, |col| {
                    col.child(
                        div()
                            .text_xs()
                            .text_color(hero.muted)
                            .when(rtl, |d| d.text_right())
                            .child(s.update_sha256_required_note),
                    )
                })
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .when(rtl, |r| r.flex_row_reverse())
                        .when(can_auto_install || is_ready, |r| {
                            r.child(
                                HeroButton::new("download-install-update")
                                    .primary()
                                    .sm()
                                    .icon(if is_ready {
                                        IconName::RefreshCw
                                    } else {
                                        IconName::Download
                                    })
                                    .loading(is_downloading || is_verifying)
                                    .disabled(is_downloading || is_verifying)
                                    .label(if is_ready {
                                        s.update_install_now_btn
                                    } else {
                                        s.update_download_install_btn
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if is_ready {
                                            this.install_ready_update(cx);
                                        } else {
                                            this.download_and_install_update(
                                                info_install.clone(),
                                                cx,
                                            );
                                        }
                                    })),
                            )
                        })
                        .child(
                            HeroButton::new("open-release-github")
                                .sm()
                                .when(!can_auto_install, |b| b.primary())
                                .when(can_auto_install, |b| b.outline())
                                .icon(IconName::ExternalLink)
                                .label(s.update_open_github_btn)
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.open_releases_page(Some(&gh_url));
                                })),
                        )
                        .child(
                            HeroButton::new("skip-update-version")
                                .ghost()
                                .sm()
                                .disabled(is_downloading || is_verifying)
                                .label(s.update_skip_btn)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.skip_update_version(ver_skip.clone(), cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .rounded(hero.radius.lg)
                        .border_1()
                        .border_color(hero.separator.opacity(0.6))
                        .bg(hero.surface.opacity(0.45))
                        .p_4()
                        .child(notes_content),
                )
                .into_any_element(),
        );
    }

    if app.post_update_restart_prompt {
        rows.push(
            HeroAlert::warning("update-restart-explorer-alert", s.update_restart_explorer_desc)
                .title(s.update_restart_explorer_title)
                .surface_opacity(card_surface_alpha(theme, app.window_opacity))
                .action(
                    HeroButton::new("update-restart-explorer-btn")
                        .outline()
                        .sm()
                        .icon(IconName::RefreshCw)
                        .loading(app.restarting_explorer)
                        .disabled(app.restarting_explorer)
                        .label(s.restart_explorer_confirm_ok)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.restart_explorer(Some(window), cx);
                        })),
                )
                .into_any_element(),
        );
    }

    if let updater::UpdateState::Error {
        message,
        release_url,
    } = &app.update_state
    {
        let msg = message.clone();
        let url_opt = release_url.clone();
        rows.push(
            HeroAlert::danger("update-error-alert", msg)
                .title(s.update_error_title)
                .surface_opacity(card_surface_alpha(theme, app.window_opacity))
                .action(
                    HeroButton::new("update-error-github")
                        .outline()
                        .sm()
                        .icon(IconName::ExternalLink)
                        .label(s.update_open_github_btn)
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.open_releases_page(url_opt.as_deref());
                        })),
                )
                .into_any_element(),
        );
    }

    rows.push(
        setting_row(
            s.update_auto_check_title,
            s.update_auto_check_desc,
            HeroSwitch::new("auto-check-updates")
                .checked(app.auto_check_updates)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_auto_check_updates(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    );

    rows.push(
        setting_row(
            s.update_auto_download_title,
            s.update_auto_download_desc,
            HeroSwitch::new("auto-download-updates")
                .checked(app.auto_download_updates)
                .on_change(cx.listener(|this, next, _, cx| {
                    this.toggle_auto_download_updates(*next, cx);
                })),
            theme,
            rtl,
        )
        .into_any_element(),
    );

    settings_card(s.card_updates, rows, theme, rtl, app.window_opacity).into_any_element()
}

fn build_rich_highlights(
    rt: &updater::ReleaseRichText,
    hero: &HeroTokens,
    _base_color: Hsla,
) -> (
    Vec<(std::ops::Range<usize>, HighlightStyle)>,
    Vec<std::ops::Range<usize>>,
    Vec<String>,
) {
    let mut link_ranges = Vec::new();
    let mut link_urls = Vec::new();
    let mut boundaries = vec![0usize, rt.text.len()];
    for sp in &rt.spans {
        let s = sp.range.start.min(rt.text.len());
        let e = sp.range.end.min(rt.text.len());
        if e > s {
            boundaries.push(s);
            boundaries.push(e);
            if let updater::RichSpanKind::Link(url) = &sp.kind {
                link_ranges.push(s..e);
                link_urls.push(url.clone());
            }
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut highlights = Vec::new();
    for pair in boundaries.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b <= a {
            continue;
        }
        let mut style = HighlightStyle::default();
        let mut any = false;
        for sp in &rt.spans {
            if sp.range.start <= a && sp.range.end >= b {
                any = true;
                match &sp.kind {
                    updater::RichSpanKind::Bold => {
                        style.font_weight = Some(FontWeight::SEMIBOLD);
                        if style.color.is_none() {
                            style.color = Some(hero.foreground);
                        }
                    }
                    updater::RichSpanKind::Italic => {
                        style.font_style = Some(FontStyle::Italic);
                    }
                    updater::RichSpanKind::Strikethrough => {
                        style.strikethrough = Some(StrikethroughStyle {
                            thickness: px(1.),
                            color: None,
                        });
                    }
                    updater::RichSpanKind::Code => {
                        style.background_color = Some(hero.default);
                        style.color = Some(hero.foreground);
                        style.font_weight = Some(FontWeight::MEDIUM);
                    }
                    updater::RichSpanKind::Link(_) => {
                        style.color = Some(hero.accent_soft_foreground);
                        style.underline = Some(UnderlineStyle {
                            thickness: px(1.),
                            color: Some(hero.accent_soft_foreground),
                            wavy: false,
                        });
                    }
                }
            }
        }
        if any {
            highlights.push((a..b, style));
        }
    }

    (highlights, link_ranges, link_urls)
}

fn render_rich_text(
    id: ElementId,
    rt: updater::ReleaseRichText,
    hero: &HeroTokens,
    base_color: Hsla,
    rtl: bool,
) -> gpui_kit::AnyElement {
    let (highlights, link_ranges, link_urls) = build_rich_highlights(&rt, hero, base_color);
    let styled = StyledText::new(SharedString::from(rt.text)).with_highlights(highlights);
    let content = if link_ranges.is_empty() {
        styled.into_any_element()
    } else {
        InteractiveText::new(id, styled)
            .on_click(link_ranges, move |ix, _, _| {
                if let Some(url) = link_urls.get(ix) {
                    updater::open_url(url);
                }
            })
            .into_any_element()
    };
    div()
        .w_full()
        .text_size(px(13.))
        .line_height(relative(1.45))
        .text_color(base_color)
        .when(rtl, |d| d.text_right())
        .child(content)
        .into_any_element()
}

fn render_release_entry(
    entry: updater::ReleaseEntry,
    id_seed: usize,
    s: &'static Strings,
    hero: &HeroTokens,
    mono_family: &SharedString,
    rtl: bool,
) -> gpui_kit::AnyElement {
    match entry {
        updater::ReleaseEntry::Paragraph(rt) => render_rich_text(
            ("rn-para", id_seed).into(),
            rt,
            hero,
            hero.foreground.opacity(0.88),
            rtl,
        ),
        updater::ReleaseEntry::Bullet { depth, content } => {
            let marker = match depth {
                0 => "•",
                1 => "◦",
                _ => "▪",
            };
            let indent = px(f32::from(depth) * 16.0);
            h_flex()
                .w_full()
                .items_start()
                .gap_2()
                .when(rtl, |r| r.flex_row_reverse().pr(indent))
                .when(!rtl, |r| r.pl(indent))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(relative(1.45))
                        .text_color(hero.muted)
                        .flex_shrink_0()
                        .child(marker),
                )
                .child(div().flex_1().min_w_0().child(render_rich_text(
                    ("rn-bullet", id_seed).into(),
                    content,
                    hero,
                    hero.muted,
                    rtl,
                )))
                .into_any_element()
        }
        updater::ReleaseEntry::Callout { kind, paragraphs } => {
            let (bar, bg, title_fg, header) = match kind {
                updater::CalloutKind::Note => (
                    hero.accent,
                    hero.accent_soft.opacity(0.55),
                    hero.accent_soft_foreground,
                    Some((IconName::Info, s.update_callout_note)),
                ),
                updater::CalloutKind::Tip => (
                    hero.success,
                    hero.success_soft.opacity(0.55),
                    hero.success_soft_foreground,
                    Some((IconName::Star, s.update_callout_tip)),
                ),
                updater::CalloutKind::Important => (
                    hero.accent,
                    hero.accent_soft.opacity(0.65),
                    hero.accent_soft_foreground,
                    Some((IconName::Bell, s.update_callout_important)),
                ),
                updater::CalloutKind::Warning => (
                    hero.warning,
                    hero.warning_soft.opacity(0.55),
                    hero.warning_soft_foreground,
                    Some((IconName::TriangleAlert, s.update_callout_warning)),
                ),
                updater::CalloutKind::Caution => (
                    hero.danger,
                    hero.danger_soft.opacity(0.55),
                    hero.danger_soft_foreground,
                    Some((IconName::CircleX, s.update_callout_caution)),
                ),
                updater::CalloutKind::Quote => (
                    hero.separator,
                    hero.default.opacity(0.45),
                    hero.foreground,
                    None,
                ),
            };
            h_flex()
                .w_full()
                .items_stretch()
                .rounded(hero.radius.md)
                .bg(bg)
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    div()
                        .w(px(3.5))
                        .flex_shrink_0()
                        .when(rtl, |d| d.rounded_r(hero.radius.md))
                        .when(!rtl, |d| d.rounded_l(hero.radius.md))
                        .bg(bar),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .px_3p5()
                        .py_2p5()
                        .gap_1p5()
                        .when(rtl, |c| c.items_end())
                        .when_some(header, |col, (icon, label)| {
                            col.child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .when(rtl, |r| r.flex_row_reverse())
                                    .text_color(title_fg)
                                    .child(Icon::new(icon).with_size(Size::Small))
                                    .child(div().text_size(px(13.)).font_semibold().child(label)),
                            )
                        })
                        .children(paragraphs.into_iter().enumerate().map(|(pi, rt)| {
                            render_rich_text(
                                ("rn-callout", id_seed * 100 + pi).into(),
                                rt,
                                hero,
                                hero.foreground.opacity(0.9),
                                rtl,
                            )
                        })),
                )
                .into_any_element()
        }
        updater::ReleaseEntry::CodeBlock(code) => div()
            .w_full()
            .rounded(hero.radius.md)
            .border_1()
            .border_color(hero.separator.opacity(0.6))
            .bg(hero.default.opacity(0.7))
            .px_3()
            .py_2()
            .font_family(mono_family.clone())
            .text_xs()
            .text_color(hero.foreground)
            .child(code)
            .into_any_element(),
    }
}

fn render_release_notes_categories(
    categorized: updater::CategorizedReleaseNotes,
    s: &'static Strings,
    hero: &HeroTokens,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let mono_family = theme.mono_font_family.clone();
    let mut seed = 1usize;

    let mut container = v_flex().w_full().gap_3().when(rtl, |c| c.items_end());

    if !categorized.intro.is_empty() {
        let mut intro_col = v_flex().w_full().gap_2().when(rtl, |c| c.items_end());
        for entry in categorized.intro {
            seed += 1;
            intro_col = intro_col.child(render_release_entry(
                entry,
                seed,
                s,
                hero,
                &mono_family,
                rtl,
            ));
        }
        container = container.child(intro_col);
    }

    for (cat, entries) in categorized.sections {
        let (label, color, icon) = match cat {
            updater::ReleaseCategory::NewFeatures => (
                s.update_cat_new_features,
                HeroChipColor::Accent,
                IconName::Star,
            ),
            updater::ReleaseCategory::Improvements => (
                s.update_cat_improvements,
                HeroChipColor::Success,
                IconName::SlidersHorizontal,
            ),
            updater::ReleaseCategory::BugFixes => (
                s.update_cat_bug_fixes,
                HeroChipColor::Warning,
                IconName::Wrench,
            ),
            updater::ReleaseCategory::MinorChanges => (
                s.update_cat_minor_changes,
                HeroChipColor::Default,
                IconName::List,
            ),
        };
        let top_count = entries
            .iter()
            .filter(|e| matches!(e, updater::ReleaseEntry::Bullet { depth: 0, .. }))
            .count();
        let display_count = if top_count > 0 {
            top_count
        } else {
            entries
                .iter()
                .filter(|e| matches!(e, updater::ReleaseEntry::Bullet { .. }))
                .count()
        };

        let mut sec = v_flex().w_full().gap_1p5().when(rtl, |c| c.items_end()).child(
            h_flex()
                .items_center()
                .gap_2()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    HeroChip::new(label)
                        .color(color)
                        .variant(HeroChipVariant::Soft)
                        .icon(icon)
                        .sm(),
                )
                .when(display_count > 0, |r| {
                    r.child(
                        div()
                            .text_xs()
                            .text_color(hero.muted)
                            .child(format!("{display_count}")),
                    )
                }),
        );
        for entry in entries {
            seed += 1;
            sec = sec.child(render_release_entry(
                entry,
                seed,
                s,
                hero,
                &mono_family,
                rtl,
            ));
        }
        container = container.child(sec);
    }

    if !categorized.source.is_empty() {
        let mut source_sec = v_flex()
            .w_full()
            .gap_1p5()
            .when(rtl, |c| c.items_end())
            .child(HeroSeparator::horizontal().opacity(0.6).my_1())
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .when(rtl, |r| r.flex_row_reverse())
                    .text_color(hero.muted)
                    .child(Icon::new(IconName::GitBranch).with_size(Size::XSmall))
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .child(s.update_cat_source),
                    ),
            );
        for entry in categorized.source {
            seed += 1;
            let row = match entry {
                updater::ReleaseEntry::Bullet { depth: 0, content } => render_rich_text(
                    ("rn-source", seed).into(),
                    content,
                    hero,
                    hero.muted,
                    rtl,
                ),
                other => render_release_entry(other, seed, s, hero, &mono_family, rtl),
            };
            source_sec = source_sec.child(row);
        }
        container = container.child(source_sec);
    }

    container
}

fn section_block(
    title: &'static str,
    content: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let hero = HeroTokens::for_theme(theme);
    v_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .text_xs()
                .font_medium()
                .text_color(hero.muted)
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
    let hero = HeroTokens::for_theme(theme);
    h_flex()
        .gap_3()
        .items_center()
        .when(rtl, |this| this.flex_row_reverse())
        .child(HeroSlider::new(state).w(rems(9.5)))
        .child(
            div()
                .w(rems(2.5))
                .text_xs()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(hero.muted)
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
    let card = HeroCard::new()
        .surface_opacity(card_surface_alpha(theme, window_opacity))
        .rows(rows);
    section_block(title, card, theme, rtl)
}

fn setting_icon_badge(icon: Icon, accent: bool, theme: &Theme) -> impl IntoElement {
    let hero = HeroTokens::for_theme(theme);
    let (bg, fg) = if accent {
        (hero.accent_soft, hero.accent)
    } else {
        (
            hero.default.opacity(if theme.is_dark() { 0.55 } else { 0.65 }),
            hero.muted,
        )
    };
    div()
        .size(px(34.))
        .flex_shrink_0()
        .rounded(hero.radius.lg)
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(icon.size(px(17.)).text_color(fg))
}

fn hero_setting_row(
    icon: Icon,
    accent: bool,
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let hero = HeroTokens::for_theme(theme);
    h_flex()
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
                .child(setting_icon_badge(icon, accent, theme))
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
                                .child(crate::i18n::rtl_text(title, rtl)),
                        )
                        .when(!description.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_xs()
                                    .text_color(hero.muted)
                                    .child(crate::i18n::rtl_text(description, rtl)),
                            )
                        }),
                ),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
}

fn icon_setting_row(
    icon_slug: &'static str,
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    hero_setting_row(
        icons::solar_linear_icon(icon_slug),
        false,
        title,
        description,
        control,
        theme,
        rtl,
    )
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
    let hero = HeroTokens::for_theme(theme);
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
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(hero.foreground)
                        .child(crate::i18n::rtl_text(title, rtl)),
                )
                .when(!description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(hero.muted)
                            .child(crate::i18n::rtl_text(description, rtl)),
                    )
                }),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
}

fn combo_hint(
    modifier: &'static str,
    action: &'static str,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let hero = HeroTokens::for_theme(theme);
    h_flex()
        .gap_1p5()
        .items_center()
        .when(rtl, |this| this.flex_row_reverse())
        .child(HeroKbd::label(modifier))
        .child(
            div()
                .text_xs()
                .text_color(hero.muted)
                .child(format!("+ {action}")),
        )
}

fn mono_value(id: &'static str, value: String, theme: &Theme) -> AnyElement {
    let hero = HeroTokens::for_theme(theme);
    let text = SharedString::from(value);
    let tooltip_text = text.clone();
    div()
        .id(id)
        .min_w_0()
        .truncate()
        .text_xs()
        .font_family(theme.mono_font_family.clone())
        .text_color(hero.foreground)
        .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
        .child(text)
        .into_any_element()
}

fn format_elapsed_us(us: u64) -> String {
    let ms = us as f64 / 1000.0;
    if ms < 10.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

fn render_shell_extensions_section(
    app: &LynxMenuApp,
    card_alpha: f32,
    rtl: bool,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let hero = HeroTokens::for_theme(theme);
    let mono_font = theme.mono_font_family.clone();
    let has_measured = app.ext_timings.iter().any(|r| r.last_elapsed_us.is_some());
    let rows = app.ext_timings.clone();
    let scroll_handle = app.ext_timings_scroll.clone();
    let scroll_for_wheel = scroll_handle.clone();
    let card_bg = hero.surface.opacity(card_alpha);

    let header = h_flex()
        .w_full()
        .px_4()
        .py_2p5()
        .gap_3()
        .items_center()
        .when(rtl, |r| r.flex_row_reverse())
        .text_xs()
        .font_medium()
        .text_color(hero.muted)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(rtl, |d| d.text_right())
                .child(s.ext_col_name),
        )
        .child(
            div()
                .w(px(76.))
                .flex_shrink_0()
                .when(!rtl, |d| d.text_right())
                .when(rtl, |d| d.text_left())
                .child(s.ext_col_load_time),
        )
        .child(
            div()
                .w(px(86.))
                .flex_shrink_0()
                .text_center()
                .child(s.ext_col_status),
        )
        .child(div().w(px(88.)).flex_shrink_0());

    let body: AnyElement = if rows.is_empty() {
        div()
            .w_full()
            .px_4()
            .py_5()
            .text_xs()
            .text_color(hero.muted)
            .text_center()
            .child(s.ext_empty_hint)
            .into_any_element()
    } else {
        let list = v_flex()
            .w_full()
            .children(rows.into_iter().enumerate().map(|(ix, row)| {
                let clsid_for_btn = row.clsid.clone();
                let show_clsid_sub = row.name != row.clsid;
                let clsid_for_tip = SharedString::from(row.clsid.clone());
                let name_for_tip = SharedString::from(row.name.clone());
                let is_blocked = row.blocked;
                let time_label = row
                    .last_elapsed_us
                    .map(format_elapsed_us)
                    .unwrap_or_else(|| "—".to_string());
                let (badge_label, badge_color) = if is_blocked {
                    (s.ext_status_blocked, HeroChipColor::Default)
                } else if row
                    .last_elapsed_us
                    .is_some_and(|us| us >= crate::ui_tweaks::EXT_TIMING_VERY_SLOW_US)
                {
                    (s.ext_status_slow, HeroChipColor::Danger)
                } else if row
                    .last_elapsed_us
                    .is_some_and(|us| us >= crate::ui_tweaks::EXT_TIMING_SLOW_US)
                {
                    (s.ext_status_slow, HeroChipColor::Warning)
                } else {
                    (s.ext_status_fast, HeroChipColor::Success)
                };

                v_flex()
                    .w_full()
                    .when(ix > 0, |this| {
                        this.child(div().w_full().px_4().child(HeroSeparator::horizontal()))
                    })
                    .child(
                        h_flex()
                            .id(("ext-row", ix))
                            .w_full()
                            .px_4()
                            .py_2p5()
                            .gap_3()
                            .items_center()
                            .when(rtl, |r| r.flex_row_reverse())
                            .hover(|st| st.bg(hero.default.opacity(0.45)))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .when(rtl, |c| c.items_end())
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .min_w_0()
                                            .gap_1p5()
                                            .items_center()
                                            .when(rtl, |r| r.flex_row_reverse())
                                            .child(
                                                div()
                                                    .id(("ext-name", ix))
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_sm()
                                                    .font_medium()
                                                    .text_color(if is_blocked {
                                                        hero.muted
                                                    } else {
                                                        hero.foreground
                                                    })
                                                    .tooltip(move |w, cx| {
                                                        Tooltip::new(name_for_tip.clone())
                                                            .build(w, cx)
                                                    })
                                                    .child(row.name),
                                            )
                                            .when(row.is_local_server, |r| {
                                                r.child(
                                                    HeroChip::new(s.ext_tag_uwp)
                                                        .color(HeroChipColor::Accent)
                                                        .variant(HeroChipVariant::Soft)
                                                        .sm(),
                                                )
                                            }),
                                    )
                                    .when(show_clsid_sub, |col| {
                                        col.child(
                                            div()
                                                .id(("ext-clsid", ix))
                                                .min_w_0()
                                                .truncate()
                                                .text_xs()
                                                .font_family(mono_font.clone())
                                                .text_color(hero.muted)
                                                .tooltip(move |w, cx| {
                                                    Tooltip::new(clsid_for_tip.clone())
                                                        .build(w, cx)
                                                })
                                                .child(row.clsid),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(76.))
                                    .flex_shrink_0()
                                    .font_family(mono_font.clone())
                                    .text_xs()
                                    .text_color(if is_blocked {
                                        hero.muted
                                    } else {
                                        hero.foreground
                                    })
                                    .when(!rtl, |d| d.text_right())
                                    .when(rtl, |d| d.text_left())
                                    .child(time_label),
                            )
                            .child(
                                h_flex()
                                    .w(px(86.))
                                    .flex_shrink_0()
                                    .justify_center()
                                    .child(
                                        HeroChip::new(badge_label)
                                            .color(badge_color)
                                            .variant(HeroChipVariant::Soft)
                                            .sm(),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .w(px(88.))
                                    .flex_shrink_0()
                                    .justify_end()
                                    .when(rtl, |r| r.justify_start())
                                    .child(
                                        HeroButton::new(("ext-toggle", ix))
                                            .sm()
                                            .outline()
                                            .label(if is_blocked {
                                                s.ext_action_enable
                                            } else {
                                                s.ext_action_disable
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_extension_blocked(
                                                    clsid_for_btn.clone(),
                                                    !is_blocked,
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    )
            }));

        div()
            .relative()
            .w_full()
            .on_scroll(move |_, _, cx| {
                if scroll_for_wheel.max_offset().y > px(0.5) {
                    cx.stop_propagation();
                }
            })
            .child(
                div()
                    .id("ext-timings-scroll")
                    .w_full()
                    .max_h(px(crate::ui_tweaks::EXT_TIMING_LIST_MAX_HEIGHT_PX))
                    .overflow_y_scroll()
                    .lock_scroll_axis()
                    .track_scroll(&scroll_handle)
                    .child(list),
            )
            .child(HeroScrollShadow::vertical(&scroll_handle).alpha_mask(true))
            .child(
                Scrollbar::vertical(&scroll_handle).placement(if rtl {
                    ScrollbarPlacement::BottomLeft
                } else {
                    ScrollbarPlacement::BottomRight
                }),
            )
            .into_any_element()
    };

    let card = v_flex()
        .w_full()
        .rounded(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
        .bg(card_bg)
        .border_1()
        .border_color(hero.border.opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY))
        .shadow(hero.surface_shadow())
        .child(header)
        .child(div().w_full().px_4().child(HeroSeparator::horizontal()))
        .child(body)
        .child(div().w_full().px_4().child(HeroSeparator::horizontal()))
        .child(
            h_flex()
                .w_full()
                .px_4()
                .py_2p5()
                .justify_between()
                .items_center()
                .gap_3()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    div()
                        .text_xs()
                        .text_color(hero.muted)
                        .when(rtl, |d| d.text_right())
                        .child(s.ext_profiling_hint),
                )
                .when(has_measured, |r| {
                    r.child(
                        HeroButton::new("clear-ext-timings")
                            .ghost()
                            .sm()
                            .label(s.ext_action_clear)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_extension_timings(cx);
                            })),
                    )
                }),
        );

    section_block(s.section_shell_extensions, card, cx.theme(), rtl)
}

fn render_cache_section(
    app: &LynxMenuApp,
    card_alpha: f32,
    rtl: bool,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let s = app.language.strings();
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let card_bg = if theme.is_dark() {
        hero.surface.opacity(card_alpha)
    } else {
        theme.popover.opacity(card_alpha)
    };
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

    let header = h_flex()
        .w_full()
        .px_4()
        .py_3()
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
                        .text_color(hero.muted)
                        .child(total_label),
                ),
        );

    let mut rows = v_flex().w_full();
    for (ix, (kind, id, title, desc, checked, size_label)) in items.into_iter().enumerate() {
        let one_sel = single_selection(kind);
        let row = h_flex()
            .w_full()
            .px_4()
            .py_2p5()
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
                            .min_w(px(64.))
                            .text_xs()
                            .text_color(hero.muted)
                            .when(rtl, |d| d.text_left())
                            .when(!rtl, |d| d.text_right())
                            .child(size_label),
                    )
                    .child(
                        HeroButton::new(("cache-clear", ix))
                            .ghost()
                            .sm()
                            .label(s.cache_clear_one)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.clear_caches(one_sel, window, cx);
                            })),
                    ),
            );
        if ix > 0 {
            rows = rows.child(div().w_full().px_4().child(HeroSeparator::horizontal()));
        }
        rows = rows.child(row);
    }

    let footer = h_flex()
        .w_full()
        .px_4()
        .py_3()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap_3()
        .when(rtl, |r| r.flex_row_reverse())
        .child(
            div()
                .text_xs()
                .text_color(hero.muted)
                .when(rtl, |d| d.text_right())
                .child(s.cache_hint),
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
                        .icon(IconName::Trash)
                        .label(s.cache_clear_all)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.clear_caches(crate::CacheSelection::ALL, window, cx);
                        })),
                ),
        );

    let card = v_flex()
        .w_full()
        .rounded(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
        .bg(card_bg)
        .border_1()
        .border_color(hero.border.opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY))
        .shadow(hero.surface_shadow())
        .child(header)
        .child(div().w_full().px_4().child(HeroSeparator::horizontal()))
        .child(rows)
        .child(div().w_full().px_4().child(HeroSeparator::horizontal()))
        .child(footer);

    section_block(s.card_cache, card, theme, rtl)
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
    fn formats_extension_timings_cleanly() {
        assert_eq!(super::format_elapsed_us(420), "0.4 ms");
        assert_eq!(super::format_elapsed_us(3_250), "3.2 ms");
        assert_eq!(super::format_elapsed_us(42_800), "43 ms");
        assert_eq!(super::format_elapsed_us(185_000), "185 ms");
    }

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

    #[test]
    fn sidebar_search_matches_english_and_localized_queries() {
        use crate::i18n::Language;
        use super::{AppPage, SearchTarget};
        assert!(super::search_settings_entries("   ", Language::English).is_empty());

        let font_hits = super::search_settings_entries("font", Language::English);
        assert!(
            font_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::Appearance))
        );

        let hash_hits = super::search_settings_entries("sha256", Language::Persian);
        assert!(
            hash_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::MenuTools))
        );

        let go_to_hits = super::search_settings_entries("go to", Language::English);
        assert!(
            go_to_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::GoTo))
        );

        let ext_hits = super::search_settings_entries("profiler", Language::English);
        assert!(
            ext_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::Extensions))
        );

        let upd_hits = super::search_settings_entries("updates", Language::English);
        assert!(
            upd_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::Updates))
        );

        let sc_hits = super::search_settings_entries("bypass", Language::English);
        assert!(
            sc_hits
                .iter()
                .any(|h| h.target == SearchTarget::ShortcutsDialog)
        );

        let surfaces_hits = super::search_settings_entries("taskbar", Language::English);
        assert!(
            surfaces_hits
                .iter()
                .any(|h| h.target == SearchTarget::GeneralSurfaces)
        );

        let fa_hits = super::search_settings_entries("زبان", Language::Persian);
        assert!(
            fa_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::General))
        );

        assert!(super::search_settings_entries("zzznomatch999", Language::English).is_empty());
    }

    #[test]
    fn general_surfaces_summary_tracks_active_and_enabled_counts() {
        let s = crate::i18n::Language::English.strings();
        let (count, text) = super::general_surfaces_summary(true, true, false, true, true, false, s);
        assert_eq!(count, 3);
        assert!(text.contains(s.surface_taskbar_title));
        assert!(!text.contains(s.surface_notif_title));
        assert!(text.contains(", "));

        let s_fa = crate::i18n::Language::Persian.strings();
        let (_, fa_text) = super::general_surfaces_summary(true, true, false, true, false, true, s_fa);
        assert!(fa_text.contains("، "));

        let (zero, none_text) =
            super::general_surfaces_summary(true, false, false, false, false, false, s);
        assert_eq!(zero, 0);
        assert_eq!(none_text, s.additional_surfaces_none);

        let (paused_count, paused_text) =
            super::general_surfaces_summary(false, true, true, false, false, false, s);
        assert_eq!(paused_count, 2);
        assert_eq!(paused_text, s.additional_surfaces_paused);
    }

    #[test]
    fn split_status_parts_extracts_headline_and_detail() {
        assert_eq!(
            super::split_status_parts("Active · Explorer hooked", "fallback"),
            ("Active", "Explorer hooked")
        );
        assert_eq!(
            super::split_status_parts("Not installed", "Install hook"),
            ("Not installed", "Install hook")
        );
    }
}
