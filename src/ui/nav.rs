use super::*;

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
    pub(super) fn title(self, s: &'static Strings) -> &'static str {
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

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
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

    pub(super) fn solar_icon_slug(self) -> &'static str {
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

    pub(super) fn shortcut_label(self) -> &'static str {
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

/// Focused drill-down sub-pages nested inside [`AppPage::Appearance`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum AppearanceSubPage {
    MenuTheme,
    Icons,
    LayoutMotion,
}

impl AppearanceSubPage {
    pub(super) fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::MenuTheme => s.menu_theme_title,
            Self::Icons => s.card_icons,
            Self::LayoutMotion => s.layout_motion_title,
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::MenuTheme => s.menu_theme_desc,
            Self::Icons => s.icon_pack_desc,
            Self::LayoutMotion => s.layout_motion_subtitle,
        }
    }

    pub(super) fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::MenuTheme => "palette",
            Self::Icons => "paint-brush",
            Self::LayoutMotion => "tuning-2",
        }
    }

    pub(super) fn scroll_key(self) -> usize {
        match self {
            Self::MenuTheme => 1,
            Self::Icons => 2,
            Self::LayoutMotion => 3,
        }
    }
}

/// Focused drill-down sub-pages nested inside [`AppPage::MenuTools`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum MenuToolsSubPage {
    Clipboard,
    ViewMenu,
    Selection,
    Attributes,
    FolderSize,
    QuickUtilities,
    TaskbarPower,
}

impl MenuToolsSubPage {
    pub(super) fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Clipboard => s.card_extra_clipboard,
            Self::ViewMenu => s.card_extra_view_menu,
            Self::Selection => s.card_extra_select,
            Self::Attributes => s.card_extra_attr,
            Self::FolderSize => s.card_extra_folder_size,
            Self::QuickUtilities => s.card_extra_utils,
            Self::TaskbarPower => s.card_extra_taskbar_power,
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Clipboard => s.menu_tools_clipboard_summary,
            Self::ViewMenu => s.menu_tools_view_summary,
            Self::Selection => s.menu_tools_select_summary,
            Self::Attributes => s.menu_tools_attr_summary,
            Self::FolderSize => s.menu_tools_folder_size_summary,
            Self::QuickUtilities => s.menu_tools_utils_summary,
            Self::TaskbarPower => s.menu_tools_taskbar_summary,
        }
    }

    pub(super) fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::Clipboard => "clipboard-list",
            Self::ViewMenu => "eye",
            Self::Selection => "checklist-minimalistic",
            Self::Attributes => "tag-horizontal",
            Self::FolderSize => "pie-chart-2",
            Self::QuickUtilities => "wrench",
            Self::TaskbarPower => "bolt",
        }
    }

    pub(super) fn scroll_key(self) -> usize {
        match self {
            Self::Clipboard => 1,
            Self::ViewMenu => 2,
            Self::Selection => 3,
            Self::Attributes => 4,
            Self::FolderSize => 5,
            Self::QuickUtilities => 6,
            Self::TaskbarPower => 7,
        }
    }
}

/// Focused drill-down sub-pages nested inside [`AppPage::GoTo`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum GoToSubPage {
    CustomItems,
    BuiltIn,
}

impl GoToSubPage {
    pub(super) fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::CustomItems => s.extra_go_to_custom_title,
            Self::BuiltIn => s.extra_go_to_builtins_title,
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::CustomItems => s.extra_go_to_custom_desc,
            Self::BuiltIn => s.go_to_builtins_nav_desc,
        }
    }

    pub(super) fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::CustomItems => "pin",
            Self::BuiltIn => "folder-open",
        }
    }

    pub(super) fn scroll_key(self) -> usize {
        match self {
            Self::CustomItems => 1,
            Self::BuiltIn => 2,
        }
    }
}

/// Focused drill-down sub-pages nested inside [`AppPage::System`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SystemSubPage {
    Cache,
    Diagnostics,
}

impl SystemSubPage {
    pub(super) fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Cache => s.card_cache,
            Self::Diagnostics => s.section_diagnostics,
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Cache => s.sys_cache_nav_desc,
            Self::Diagnostics => s.sys_diagnostics_nav_desc,
        }
    }

    pub(super) fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::Cache => "ssd-round",
            Self::Diagnostics => "clipboard-list",
        }
    }

    pub(super) fn scroll_key(self) -> usize {
        match self {
            Self::Cache => 1,
            Self::Diagnostics => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ActiveSubPage {
    Appearance(AppearanceSubPage),
    MenuTools(MenuToolsSubPage),
    GoTo(GoToSubPage),
    System(SystemSubPage),
}

impl ActiveSubPage {
    pub(super) fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Appearance(sub) => sub.title(s),
            Self::MenuTools(sub) => sub.title(s),
            Self::GoTo(sub) => sub.title(s),
            Self::System(sub) => sub.title(s),
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Appearance(sub) => sub.subtitle(s),
            Self::MenuTools(sub) => sub.subtitle(s),
            Self::GoTo(sub) => sub.subtitle(s),
            Self::System(sub) => sub.subtitle(s),
        }
    }

    pub(super) fn scroll_key(self) -> usize {
        match self {
            Self::Appearance(sub) => sub.scroll_key(),
            Self::MenuTools(sub) => sub.scroll_key(),
            Self::GoTo(sub) => sub.scroll_key(),
            Self::System(sub) => sub.scroll_key(),
        }
    }
}


/// Destination opened when selecting a sidebar search hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SearchTarget {
    Page(AppPage),
    GeneralSurfaces,
    AppearanceSub(AppearanceSubPage),
    MenuToolsSub(MenuToolsSubPage),
    GoToSub(GoToSubPage),
    SystemSub(SystemSubPage),
    ShortcutsDialog,
}

impl SearchTarget {
    pub(super) fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::Page(page) => page.solar_icon_slug(),
            Self::GeneralSurfaces => "layers-minimalistic",
            Self::AppearanceSub(sub) => sub.solar_icon_slug(),
            Self::MenuToolsSub(sub) => sub.solar_icon_slug(),
            Self::GoToSub(sub) => sub.solar_icon_slug(),
            Self::SystemSub(sub) => sub.solar_icon_slug(),
            Self::ShortcutsDialog => "keyboard",
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Page(page) => page.title(s),
            Self::GeneralSurfaces => s.page_general_title,
            Self::AppearanceSub(_) => s.page_appearance_title,
            Self::MenuToolsSub(_) => s.page_menu_tools_title,
            Self::GoToSub(_) => s.page_go_to_title,
            Self::SystemSub(_) => s.page_system_title,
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

    let catalog: &[(&'static str, SearchTarget, &'static str, &[&'static str], &'static str)] = &[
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
                s.surface_taskbar_apps_title,
                s.surface_taskbar_preview_title,
                s.surface_notif_title,
                s.surface_edit_box_title,
                s.surface_explorer_bar_title,
                s.replace_taskbar_menu_title,
                s.replace_notif_menu_title,
                s.replace_edit_box_menu_title,
                s.replace_explorer_bar_menu_title,
            ],
            "additional windows surfaces taskbar jump list app menu win+x notification center explorer address bar text box tabs",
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
            s.card_colors_glass,
            &[
                s.page_appearance_title,
                s.color_theme_title,
                s.adapt_accent_title,
                s.window_opacity_title,
                s.menu_opacity_title,
                s.content_width_title,
                s.content_width_narrow,
                s.content_width_standard,
                s.content_width_wide,
                s.content_width_extra_wide,
                s.content_width_full,
            ],
            "appearance theme dark light system acrylic glass accent color opacity transparency width max width narrow standard wide full",
        ),
        (
            "hit-menu-theme",
            SearchTarget::AppearanceSub(AppearanceSubPage::MenuTheme),
            s.menu_theme_title,
            &[
                s.menu_theme_windows11,
                s.menu_theme_lynx,
                s.menu_theme_liquid_glass,
                s.menu_theme_spatial_ui,
                s.menu_theme_material3_expressive,
                s.menu_theme_bento_grid,
                s.menu_theme_minimalist,
                s.menu_theme_terminal_mono,
            ],
            "menu theme style windows 11 lynx liquid glass spatial ui material 3 expressive bento grid minimalist terminal mono",
        ),
        (
            "hit-icons",
            SearchTarget::AppearanceSub(AppearanceSubPage::Icons),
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
            SearchTarget::AppearanceSub(AppearanceSubPage::LayoutMotion),
            s.layout_motion_title,
            &[
                s.card_menu_layout,
                s.menu_density_title,
                s.quick_bar_icon_only_title,
                s.hotkey_hints_title,
                s.open_animation_title,
                s.animation_speed_title,
            ],
            "layout motion density compact standard quick bar icons only hotkey hints keycaps underline animation fade slide staggered speed",
        ),
        (
            "hit-menu-tools",
            SearchTarget::Page(AppPage::MenuTools),
            s.page_menu_tools_title,
            &[s.page_menu_tools_subtitle, s.menu_tools_group_files],
            "menu tools extra helpers context menu tools",
        ),
        (
            "hit-clipboard",
            SearchTarget::MenuToolsSub(MenuToolsSubPage::Clipboard),
            s.card_extra_clipboard,
            &[
                s.extra_copy_path_title,
                s.extra_copy_relative_title,
                s.extra_copy_hash_title,
                s.extra_copy_contents_title,
            ],
            "clipboard copy path quoted unquoted forward uri wsl relative path developer hash checksum md5 sha1 sha256 sha512 crc32 file contents text image",
        ),
        (
            "hit-view-menu",
            SearchTarget::MenuToolsSub(MenuToolsSubPage::ViewMenu),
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
            SearchTarget::MenuToolsSub(MenuToolsSubPage::Selection),
            s.card_extra_select,
            &[s.extra_select_title, s.extra_select_same_type_title],
            "select all invert none same type extension",
        ),
        (
            "hit-attributes",
            SearchTarget::MenuToolsSub(MenuToolsSubPage::Attributes),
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
            SearchTarget::MenuToolsSub(MenuToolsSubPage::FolderSize),
            s.card_extra_folder_size,
            &[s.extra_folder_size_title, s.folder_size_details_title],
            "folder size file count item count scan",
        ),
        (
            "hit-utilities",
            SearchTarget::MenuToolsSub(MenuToolsSubPage::QuickUtilities),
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
            SearchTarget::MenuToolsSub(MenuToolsSubPage::TaskbarPower),
            s.card_extra_taskbar_power,
            &[s.extra_tb_power_title, s.extra_tb_restart_explorer_title],
            "taskbar power cascade tile minimize restart explorer lock end unresponsive",
        ),
        (
            "hit-go-to",
            SearchTarget::Page(AppPage::GoTo),
            s.page_go_to_title,
            &[
                s.extra_go_to_title,
                s.go_to_section_surfaces,
                s.extra_go_to_current_window_title,
            ],
            "go to navigate submenu explorer desktop taskbar current tab pin",
        ),
        (
            "hit-go-to-custom",
            SearchTarget::GoToSub(GoToSubPage::CustomItems),
            s.extra_go_to_custom_title,
            &[
                s.extra_go_to_add_folder,
                s.extra_go_to_add_file,
                s.extra_go_to_add_link,
                s.extra_go_to_hide_missing_title,
            ],
            "go to custom items pinned folders files links bookmarks url ms-settings missing",
        ),
        (
            "hit-go-to-builtins",
            SearchTarget::GoToSub(GoToSubPage::BuiltIn),
            s.extra_go_to_builtins_title,
            &[
                s.extra_go_to_folders_title,
                s.extra_go_to_drives_title,
                s.extra_go_to_quick_access_title,
                s.extra_go_to_settings_title,
                s.extra_go_to_tools_title,
            ],
            "go to built-in destinations common folders drives quick access windows settings tools recycle bin regedit",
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
            &[s.page_system_title, s.per_user_reg_title, s.reattach_explorer],
            "system integration shell hook install uninstall reattach restart explorer hkcu",
        ),
        (
            "hit-cache",
            SearchTarget::SystemSub(SystemSubPage::Cache),
            s.card_cache,
            &[
                s.sys_cache_nav_desc,
                s.cache_menu_snapshots_title,
                s.cache_learned_title,
                s.cache_icons_title,
                s.cache_warm_title,
                s.cache_system_lists_title,
            ],
            "cache clear storage snapshots icons warm up temp system lists",
        ),
        (
            "hit-diagnostics",
            SearchTarget::SystemSub(SystemSubPage::Diagnostics),
            s.section_diagnostics,
            &[
                s.sys_diagnostics_nav_desc,
                s.diag_hook_dll,
                s.diag_com_handler,
                s.diag_explorer_module,
                s.diag_named_pipe,
            ],
            "diagnostics health check dll com handler win11 override explorer module named pipe",
        ),
        (
            "hit-troubleshooting",
            SearchTarget::Page(AppPage::System),
            s.card_troubleshooting,
            &[
                s.trace_logging_title,
                s.hook_log_file_title,
                s.settings_backup_title,
                s.reset_prefs_title,
            ],
            "troubleshooting debug trace log file open clear backup export import restore json config reset preferences defaults",
        ),
        (
            "hit-updates",
            SearchTarget::Page(AppPage::Updates),
            s.page_updates_title,
            &[
                s.card_updates,
                s.update_section_auto,
                s.update_auto_check_title,
                s.update_auto_download_title,
                s.update_release_notes_title,
            ],
            "updates version check download install github release notes changelog automatic",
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
    for &(id, target, label, extras, keywords) in catalog {
        let hit = label.to_lowercase().contains(&needle)
            || keywords.contains(&needle)
            || extras.iter().any(|t| t.to_lowercase().contains(&needle));
        if hit {
            matches.push(SearchSettingHit { id, target, label });
        }
    }
    matches
}
