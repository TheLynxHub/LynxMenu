use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::{
    Button as BaseButton, Collapsible, ElementExt as _, InteractiveElementExt as _,
    LogicalStyledExt as _, Scrollbar, ScrollbarPlacement, StyledExt as _, motion::transition,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Theme, TitleBar, WindowExt as _, dialog::Dialog, h_flex,
    notification::Notification, slider::SliderState, tooltip::Tooltip, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, Context, ElementId, Entity,
    FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, InteractiveText,
    IntoElement, KeyDownEvent, ObjectFit, ParentElement as _, Pixels, Rgba, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, StrikethroughStyle, Styled as _,
    StyledImage as _, StyledText, UnderlineStyle, Window, div, hsla, img,
    prelude::FluentBuilder as _, px, relative, rems,
};

use crate::heroui::{
    HeroAlert, HeroAlertDialog, HeroBadge, HeroBadgeAnchor, HeroBadgeColor, HeroBreadcrumbItem, HeroBreadcrumbs, HeroButton, HeroCard, HeroCheckbox, HeroCheckboxCard,
    HeroCheckboxGroup, HeroChip, HeroChipColor, HeroChipVariant, HeroColorPicker,
    HeroColorSwatchPicker, HeroDescriptionList, HeroDisclosure, HeroKbd, HeroLink, HeroListBox,
    HeroListBoxItem, HeroListBoxSection, HeroMeter, HeroMeterColor, HeroMotion, HeroProgressBar,
    HeroProgressColor, HeroRadioCard, HeroRadioGroup, HeroScrollShadow, HeroSearchField,
    HeroSelect, HeroSeparator, HeroSlider, HeroSpinner, HeroSwatchSize, HeroSwitch, HeroTable,
    HeroTableAlign, HeroTableColumn, HeroTableRow, HeroTableSortDirection, HeroTextField,
    HeroToggleButton, HeroToggleButtonGroup, HeroTokens, HeroTooltip,
};
use crate::{
    FocusSearch, LynxMenuApp, NavAppearance, NavBack, NavExtensions, NavGeneral, NavGoTo,
    NavMenuTools, NavSystem, NavUpdates, OpenShortcuts, QuitApp, ToggleSidebar,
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

/// Focused drill-down sub-pages nested inside [`AppPage::Appearance`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum AppearanceSubPage {
    MenuTheme,
    Icons,
    LayoutMotion,
}

impl AppearanceSubPage {
    fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::MenuTheme => s.menu_theme_title,
            Self::Icons => s.card_icons,
            Self::LayoutMotion => s.layout_motion_title,
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::MenuTheme => s.menu_theme_desc,
            Self::Icons => s.icon_pack_desc,
            Self::LayoutMotion => s.layout_motion_subtitle,
        }
    }

    fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::MenuTheme => "palette",
            Self::Icons => "paint-brush",
            Self::LayoutMotion => "tuning-2",
        }
    }

    fn scroll_key(self) -> usize {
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
    fn title(self, s: &'static Strings) -> &'static str {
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

    fn subtitle(self, s: &'static Strings) -> &'static str {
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

    fn solar_icon_slug(self) -> &'static str {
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

    fn scroll_key(self) -> usize {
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
    fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::CustomItems => s.extra_go_to_custom_title,
            Self::BuiltIn => s.extra_go_to_builtins_title,
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::CustomItems => s.extra_go_to_custom_desc,
            Self::BuiltIn => s.go_to_builtins_nav_desc,
        }
    }

    fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::CustomItems => "pin",
            Self::BuiltIn => "folder-open",
        }
    }

    fn scroll_key(self) -> usize {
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
    fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Cache => s.card_cache,
            Self::Diagnostics => s.section_diagnostics,
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Cache => s.sys_cache_nav_desc,
            Self::Diagnostics => s.sys_diagnostics_nav_desc,
        }
    }

    fn solar_icon_slug(self) -> &'static str {
        match self {
            Self::Cache => "ssd-round",
            Self::Diagnostics => "clipboard-list",
        }
    }

    fn scroll_key(self) -> usize {
        match self {
            Self::Cache => 1,
            Self::Diagnostics => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ActiveSubPage {
    Appearance(AppearanceSubPage),
    MenuTools(MenuToolsSubPage),
    GoTo(GoToSubPage),
    System(SystemSubPage),
}

impl ActiveSubPage {
    fn title(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Appearance(sub) => sub.title(s),
            Self::MenuTools(sub) => sub.title(s),
            Self::GoTo(sub) => sub.title(s),
            Self::System(sub) => sub.title(s),
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Appearance(sub) => sub.subtitle(s),
            Self::MenuTools(sub) => sub.subtitle(s),
            Self::GoTo(sub) => sub.subtitle(s),
            Self::System(sub) => sub.subtitle(s),
        }
    }

    fn scroll_key(self) -> usize {
        match self {
            Self::Appearance(sub) => sub.scroll_key(),
            Self::MenuTools(sub) => sub.scroll_key(),
            Self::GoTo(sub) => sub.scroll_key(),
            Self::System(sub) => sub.scroll_key(),
        }
    }
}

/// Active filter pill on the Extensions page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ExtensionFilter {
    #[default]
    All,
    Slow,
    Blocked,
}

/// Active sort column on the Extensions table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ExtensionSortColumn {
    Name,
    #[default]
    LoadTime,
    Status,
}

impl ExtensionSortColumn {
    pub(crate) fn default_direction(self) -> HeroTableSortDirection {
        match self {
            Self::Name => HeroTableSortDirection::Ascending,
            Self::LoadTime | Self::Status => HeroTableSortDirection::Descending,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExtensionRowStatus {
    VerySlow,
    Slow,
    Fast,
    Pending,
    Blocked,
}

fn rounded_display_ms(us: u64) -> u64 {
    (us.saturating_add(500)) / 1000
}

impl ExtensionRowStatus {
    fn from_row(row: &crate::ExtensionDiagRow) -> Self {
        if row.blocked {
            Self::Blocked
        } else if let Some(us) = row.last_elapsed_us {
            let ms = rounded_display_ms(us);
            if ms >= crate::ui_tweaks::EXT_TIMING_VERY_SLOW_US / 1000 {
                Self::VerySlow
            } else if ms >= crate::ui_tweaks::EXT_TIMING_SLOW_US / 1000 {
                Self::Slow
            } else {
                Self::Fast
            }
        } else {
            Self::Pending
        }
    }

    /// Higher rank sorts first in Descending status order (worst offenders at the top).
    fn sort_rank(self) -> u8 {
        match self {
            Self::VerySlow => 4,
            Self::Slow => 3,
            Self::Fast => 2,
            Self::Pending => 1,
            Self::Blocked => 0,
        }
    }

    fn is_slow(self) -> bool {
        matches!(self, Self::Slow | Self::VerySlow)
    }
}

fn has_rtl_script(s: &str) -> bool {
    s.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0590..=0x05FF // Hebrew
                | 0x0600..=0x06FF // Arabic / Persian
                | 0x0750..=0x077F // Arabic Supplement
                | 0x08A0..=0x08FF // Arabic Extended-A
                | 0xFB50..=0xFDFF // Arabic Presentation Forms-A
                | 0xFE70..=0xFEFF // Arabic Presentation Forms-B
        )
    })
}

fn ext_clsid_hash(clsid: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in clsid.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn filter_and_sort_extensions(
    rows: &[crate::ExtensionDiagRow],
    filter: ExtensionFilter,
    query: &str,
    sort_col: ExtensionSortColumn,
    sort_dir: HeroTableSortDirection,
) -> Vec<crate::ExtensionDiagRow> {
    let needle = query.trim().to_lowercase();
    let mut out: Vec<crate::ExtensionDiagRow> = rows
        .iter()
        .filter(|row| match filter {
            ExtensionFilter::All => true,
            ExtensionFilter::Slow => ExtensionRowStatus::from_row(row).is_slow(),
            ExtensionFilter::Blocked => row.blocked,
        })
        .filter(|row| {
            needle.is_empty()
                || row.name.to_lowercase().contains(&needle)
                || row.clsid.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect();

    out.sort_by(|a, b| {
        let ord = match sort_col {
            ExtensionSortColumn::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.clsid.cmp(&b.clsid)),
            ExtensionSortColumn::LoadTime => a
                .last_elapsed_us
                .unwrap_or(0)
                .cmp(&b.last_elapsed_us.unwrap_or(0))
                .then_with(|| a.blocked.cmp(&b.blocked))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase())),
            ExtensionSortColumn::Status => ExtensionRowStatus::from_row(a)
                .sort_rank()
                .cmp(&ExtensionRowStatus::from_row(b).sort_rank())
                .then_with(|| {
                    a.last_elapsed_us
                        .unwrap_or(0)
                        .cmp(&b.last_elapsed_us.unwrap_or(0))
                })
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase())),
        };
        match sort_dir {
            HeroTableSortDirection::Ascending => ord,
            HeroTableSortDirection::Descending => ord.reverse(),
        }
    });

    out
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
    fn solar_icon_slug(self) -> &'static str {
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

    fn subtitle(self, s: &'static Strings) -> &'static str {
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
            s.card_colors_glass,
            &[
                s.page_appearance_title,
                s.color_theme_title,
                s.adapt_accent_title,
                s.window_opacity_title,
                s.menu_opacity_title,
            ],
            "appearance theme dark light system acrylic glass accent color opacity transparency",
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
                s.reset_prefs_title,
            ],
            "troubleshooting debug trace log file open clear reset preferences defaults",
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
        .on_action(cx.listener(|this, _: &NavBack, window, cx| this.navigate_back(window, cx)))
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
    let subpage = match page {
        AppPage::Appearance => app.appearance_subpage.map(ActiveSubPage::Appearance),
        AppPage::MenuTools => app.menu_tools_subpage.map(ActiveSubPage::MenuTools),
        AppPage::GoTo => app.go_to_subpage.map(ActiveSubPage::GoTo),
        AppPage::System => app.system_subpage.map(ActiveSubPage::System),
        _ => None,
    };
    let s = app.language.strings();
    let rtl = app.is_rtl();

    let header_action: Option<AnyElement> = match page {
        AppPage::System => Some(
            HeroButton::new("refresh-diagnostics")
                .sm()
                .outline()
                .icon(icons::solar_linear_icon("refresh"))
                .label(s.refresh)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.refresh_diagnostics(cx);
                    let s = this.language.strings();
                    window.push_notification(
                        Notification::info(s.diagnostics_updated).title(s.page_system_title),
                        cx,
                    );
                }))
                .into_any_element(),
        ),
        AppPage::Extensions
            if app
                .ext_timings
                .iter()
                .any(|r| r.last_elapsed_us.is_some()) =>
        {
            Some(
                HeroButton::new("clear-ext-timings")
                    .sm()
                    .outline()
                    .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                    .label(s.ext_action_clear)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clear_extension_timings(cx);
                    }))
                    .into_any_element(),
            )
        }
        AppPage::Updates => {
            let github_is_primary = matches!(
                app.update_state,
                updater::UpdateState::Available(ref info) if !info.can_auto_install()
            );
            if github_is_primary {
                None
            } else {
                let gh_url = match &app.update_state {
                    updater::UpdateState::Error { release_url, .. } => release_url.clone(),
                    state => state.available_info().map(|info| info.html_url.clone()),
                };
                let tip = gh_url
                    .clone()
                    .unwrap_or_else(|| updater::RELEASES_PAGE_URL.to_string());
                Some(
                    HeroLink::new("updates-header-github", s.update_open_github_btn)
                        .muted()
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.open_releases_page(gh_url.as_deref());
                        }))
                        .into_any_element(),
                )
            }
        }
        _ => None,
    };

    let page_body = match page {
        AppPage::General => render_general_page(app, cx).into_any_element(),
        AppPage::Appearance => render_appearance_page(app, window, cx),
        AppPage::MenuTools => render_menu_tools_page(app, window, cx),
        AppPage::GoTo => render_go_to_page(app, window, cx),
        AppPage::Extensions => render_extensions_page(app, window, cx),
        AppPage::System => render_system_page(app, window, cx),
        AppPage::Updates => render_updates_page(app, cx).into_any_element(),
    };

    let reduce_motion = cx.reduce_motion();
    let route_key = (page, subpage);
    // Direction: 0 = top-level page switch (vertical), +1 = drill-in to sub-page, -1 = pop back.
    let page_epoch = window.use_keyed_state("lynx-page-epoch", cx, |_, _| (route_key, 0u64, 0i8));
    let (anim_epoch, anim_dir) = {
        let current = *page_epoch.read(cx);
        if current.0 != route_key {
            let dir = if current.0.0 == route_key.0 {
                match (current.0.1, route_key.1) {
                    (None, Some(_)) => 1i8,
                    (Some(_), None) => -1i8,
                    _ => 1i8,
                }
            } else {
                0i8
            };
            let next_epoch = current.1.wrapping_add(1);
            page_epoch.update(cx, |v, _| *v = (route_key, next_epoch, dir));
            (next_epoch, dir)
        } else {
            (current.1, current.2)
        }
    };
    let scroll_slot = (page as usize) * 8 + subpage.map_or(0, ActiveSubPage::scroll_key);
    let page_scroll = window
        .use_keyed_state(("lynx-page-scroll", scroll_slot), cx, |_, _| {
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
        .icon(icons::solar_linear_icon("cloud-download"))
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
                        .icon(icons::solar_linear_icon("refresh"))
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
                        .child(if let Some(sub) = subpage {
                            let back_slug = if rtl {
                                "alt-arrow-right"
                            } else {
                                "alt-arrow-left"
                            };
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2p5()
                                .when(rtl, |this| this.flex_row_reverse())
                                .child(
                                    HeroButton::new("subpage-back-btn")
                                        .ghost()
                                        .sm()
                                        .icon_only()
                                        .icon(icons::solar_linear_icon(back_slug))
                                        .accessibility_label(s.nav_back)
                                        .tooltip(s.nav_back)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.navigate_back(window, cx);
                                        })),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .gap_0p5()
                                        .min_w_0()
                                        .when(rtl, |this| this.items_end().text_right())
                                        .child(
                                            HeroBreadcrumbs::new()
                                                .item(
                                                    HeroBreadcrumbItem::new(
                                                        "crumb-page-root",
                                                        page.title(s),
                                                    )
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.navigate_back(window, cx);
                                                    })),
                                                )
                                                .item(
                                                    HeroBreadcrumbItem::new(
                                                        "crumb-page-sub",
                                                        sub.title(s),
                                                    )
                                                    .current(true),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .text_xs()
                                                .text_color(hero.muted)
                                                .child(crate::i18n::rtl_paragraph(
                                                    sub.subtitle(s),
                                                    rtl,
                                                )),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            v_flex()
                                .flex_1()
                                .gap_0p5()
                                .min_w_0()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(
                                    div()
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(page.title(s), rtl)),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_paragraph(page.subtitle(s), rtl)),
                                )
                                .into_any_element()
                        })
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
                        .id(("page-scroll", scroll_slot))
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
                                let duration_ms = if anim_dir == 0 {
                                    200
                                } else {
                                    crate::ui_tweaks::SUBPAGE_TRANSITION_MS
                                };
                                let slide_sign = if rtl { -1.0_f32 } else { 1.0_f32 };
                                page_container
                                    .with_animation(
                                        ElementId::NamedInteger("lynx-page-enter".into(), anim_epoch),
                                        Animation::new(Duration::from_millis(duration_ms))
                                            .with_easing(HeroMotion::ease_out_fluid_fn()),
                                        move |this, delta| {
                                            if anim_dir == 0 {
                                                this.opacity(delta).mt(px(6.0 * (1.0 - delta)))
                                            } else {
                                                let dx = 12.0
                                                    * f32::from(anim_dir)
                                                    * slide_sign
                                                    * (1.0 - delta);
                                                this.relative().left(px(dx)).opacity(delta)
                                            }
                                        },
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
                        .id(("page-scrollbar", scroll_slot))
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

fn appearance_menu_theme_desc(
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

fn solar_style_label(style: crate::config::SolarIconStyle, s: &'static Strings) -> &'static str {
    match style {
        crate::config::SolarIconStyle::Bold => s.solar_style_bold,
        crate::config::SolarIconStyle::BoldDuotone => s.solar_style_bold_duotone,
        crate::config::SolarIconStyle::Linear => s.solar_style_linear,
        crate::config::SolarIconStyle::LineDuotone => s.solar_style_line_duotone,
    }
}

fn appearance_icons_summary(
    pack: crate::config::IconPack,
    solar_style: crate::config::SolarIconStyle,
    s: &'static Strings,
) -> String {
    match pack {
        crate::config::IconPack::Solar => format!("Solar · {}", solar_style_label(solar_style, s)),
        _ => pack.display_label(s).to_string(),
    }
}

fn appearance_layout_summary(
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

#[allow(clippy::too_many_arguments)]
fn nav_setting_row(
    id: impl Into<ElementId>,
    icon_slug: &'static str,
    accent: bool,
    title: &'static str,
    description: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    round_top: bool,
    round_bottom: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    nav_setting_row_styled(
        id,
        icon_slug,
        accent,
        title,
        description,
        trailing,
        round_top,
        round_bottom,
        false,
        on_click,
        window,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn nav_setting_row_styled(
    id: impl Into<ElementId>,
    icon_slug: &'static str,
    accent: bool,
    title: &'static str,
    description: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    round_top: bool,
    round_bottom: bool,
    compact: bool,
    on_click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let (tokens, focus_ring_enabled, rtl) = {
        let theme = cx.theme();
        (
            HeroTokens::for_theme(theme),
            theme.focus_ring,
            gpui_kit::base::LayoutDirection::global(cx).is_rtl(),
        )
    };
    let hover_state = window.use_keyed_state((id.clone(), "nav-row-hover"), cx, |_, _| false);
    let focus_handle = window
        .use_keyed_state((id.clone(), "nav-row-focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let is_hovered = *hover_state.read(cx);
    let focus_visible =
        focus_ring_enabled && focus_handle.is_focused(window) && window.last_input_was_keyboard();

    let bg = HeroMotion::transition_color(
        (id.clone(), "nav-row-bg"),
        HeroDisclosure::trigger_bg(&tokens, is_hovered),
        HeroMotion::color_smooth(120),
        window,
        cx,
    );
    let chevron_slug = if rtl {
        "alt-arrow-left"
    } else {
        "alt-arrow-right"
    };
    let card_radius = px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX);
    let desc_text: SharedString = description.into();

    BaseButton::new(id)
        .track_focus(&focus_handle)
        .accessibility_label(title)
        .w_full()
        .flex()
        .flex_row_dir(cx)
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .when(compact, |this| this.py_2())
        .when(!compact, |this| this.py_3())
        .bg(bg)
        .when(round_top, |this| {
            this.rounded_tl(card_radius).rounded_tr(card_radius)
        })
        .when(round_bottom, |this| {
            this.rounded_bl(card_radius).rounded_br(card_radius)
        })
        .when(focus_visible, |this| {
            this.shadow(tokens.focus_ring_shadows())
        })
        .on_hover(move |hovered, _, cx| {
            hover_state.update(cx, |s, cx| {
                if *s != *hovered {
                    *s = *hovered;
                    cx.notify();
                }
            });
        })
        .on_click(on_click)
        .child(
            h_flex()
                .flex_row_dir(cx)
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_3()
                .child(setting_icon_badge(
                    icons::solar_linear_icon(icon_slug),
                    accent,
                    cx.theme(),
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
                                .text_color(tokens.foreground)
                                .child(crate::i18n::rtl_text(title, rtl)),
                        )
                        .when(!desc_text.is_empty(), |this| {
                            this.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_xs()
                                    .line_height(relative(1.4))
                                    .text_color(tokens.muted)
                                    .text_start(cx)
                                    .child(crate::i18n::rtl_paragraph(desc_text, rtl)),
                            )
                        }),
                ),
        )
        .child(
            h_flex()
                .flex_row_dir(cx)
                .flex_shrink_0()
                .items_center()
                .gap_3()
                .when_some(trailing, |this, el| this.child(el))
                .child(
                    icons::solar_linear_icon(chevron_slug)
                        .size(px(15.))
                        .flex_shrink_0()
                        .text_color(if is_hovered {
                            tokens.foreground
                        } else {
                            tokens.muted
                        }),
                ),
        )
        .into_any_element()
}

/// Two-target split-action row for a toggleable Menu tool: clicking the row (or chevron) opens
/// the tool's focused sub-page, while the sibling `HeroSwitch` toggles the tool immediately.
#[allow(clippy::too_many_arguments)]
fn tool_switch_nav_row(
    id: impl Into<ElementId>,
    switch_id: impl Into<ElementId>,
    icon_slug: &'static str,
    title: &'static str,
    description: impl Into<SharedString>,
    checked: bool,
    round_top: bool,
    round_bottom: bool,
    on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
    on_open: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let (tokens, focus_ring_enabled, rtl) = {
        let theme = cx.theme();
        (
            HeroTokens::for_theme(theme),
            theme.focus_ring,
            gpui_kit::base::LayoutDirection::global(cx).is_rtl(),
        )
    };
    let hover_state = window.use_keyed_state((id.clone(), "tool-row-hover"), cx, |_, _| false);
    let focus_handle = window
        .use_keyed_state((id.clone(), "tool-row-focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let is_hovered = *hover_state.read(cx);
    let focus_visible =
        focus_ring_enabled && focus_handle.is_focused(window) && window.last_input_was_keyboard();

    let bg = HeroMotion::transition_color(
        (id.clone(), "tool-row-bg"),
        HeroDisclosure::trigger_bg(&tokens, is_hovered),
        HeroMotion::color_smooth(120),
        window,
        cx,
    );
    let chevron_slug = if rtl {
        "alt-arrow-left"
    } else {
        "alt-arrow-right"
    };
    let card_radius = px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX);
    let desc_text: SharedString = description.into();
    let on_open = Rc::new(on_open);
    let on_open_main = Rc::clone(&on_open);
    let on_open_chevron = on_open;
    let hover_main = hover_state.clone();
    let hover_chevron = hover_state;

    h_flex()
        .flex_row_dir(cx)
        .w_full()
        .items_center()
        .bg(bg)
        .when(round_top, |this| {
            this.rounded_tl(card_radius).rounded_tr(card_radius)
        })
        .when(round_bottom, |this| {
            this.rounded_bl(card_radius).rounded_br(card_radius)
        })
        .child(
            BaseButton::new(id.clone())
                .track_focus(&focus_handle)
                .accessibility_label(title)
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row_dir(cx)
                .items_center()
                .gap_3()
                .ps(px(16.), cx)
                .pe(px(12.), cx)
                .py_3()
                .when(round_top, |this| {
                    this.when(!rtl, |d| d.rounded_tl(card_radius))
                        .when(rtl, |d| d.rounded_tr(card_radius))
                })
                .when(round_bottom, |this| {
                    this.when(!rtl, |d| d.rounded_bl(card_radius))
                        .when(rtl, |d| d.rounded_br(card_radius))
                })
                .when(focus_visible, |this| {
                    this.shadow(tokens.focus_ring_shadows())
                })
                .on_hover(move |hovered, _, cx| {
                    hover_main.update(cx, |s, cx| {
                        if *s != *hovered {
                            *s = *hovered;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |ev, window, cx| on_open_main(ev, window, cx))
                .child(setting_icon_badge(
                    icons::solar_linear_icon(icon_slug),
                    checked,
                    cx.theme(),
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
                                .text_color(tokens.foreground)
                                .child(crate::i18n::rtl_text(title, rtl)),
                        )
                        .when(!desc_text.is_empty(), |this| {
                            this.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .text_xs()
                                    .line_height(relative(1.4))
                                    .text_color(tokens.muted)
                                    .text_start(cx)
                                    .child(crate::i18n::rtl_paragraph(desc_text, rtl)),
                            )
                        }),
                ),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .items_center()
                .py_2()
                .child(
                    HeroSwitch::new(switch_id)
                        .checked(checked)
                        .accessibility_label(title)
                        .on_change(on_toggle),
                ),
        )
        .child(
            BaseButton::new((id, "chevron"))
                .tab_stop(false)
                .accessibility_label(title)
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .ps(px(12.), cx)
                .pe(px(16.), cx)
                .py_3()
                .on_hover(move |hovered, _, cx| {
                    hover_chevron.update(cx, |s, cx| {
                        if *s != *hovered {
                            *s = *hovered;
                            cx.notify();
                        }
                    });
                })
                .on_click(move |ev, window, cx| on_open_chevron(ev, window, cx))
                .child(
                    icons::solar_linear_icon(chevron_slug)
                        .size(px(15.))
                        .flex_shrink_0()
                        .text_color(if is_hovered {
                            tokens.foreground
                        } else {
                            tokens.muted
                        }),
                ),
        )
        .into_any_element()
}

fn color_theme_swatch_thumb(pref: registry::ThemePreference, theme: &Theme) -> AnyElement {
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

fn preview_hotkey_label(
    label: &'static str,
    mnemonic: char,
    style: crate::config::HotkeyHintStyle,
    accent: Hsla,
    rtl: bool,
) -> AnyElement {
    let display = crate::i18n::rtl_text(label, rtl);
    match style {
        crate::config::HotkeyHintStyle::Underline | crate::config::HotkeyHintStyle::Accent => {
            let text_str = display.to_string();
            let hit = text_str
                .char_indices()
                .find(|&(_, c)| c.eq_ignore_ascii_case(&mnemonic))
                .or_else(|| {
                    text_str
                        .char_indices()
                        .find(|&(_, c)| !matches!(c, '\u{202B}' | '\u{202C}') && !c.is_whitespace())
                });
            if let Some((start, ch)) = hit {
                let range = start..(start + ch.len_utf8());
                let hl = if style == crate::config::HotkeyHintStyle::Underline {
                    HighlightStyle {
                        underline: Some(UnderlineStyle {
                            thickness: px(1.),
                            color: None,
                            wavy: false,
                        }),
                        ..Default::default()
                    }
                } else {
                    HighlightStyle {
                        color: Some(accent),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    }
                };
                StyledText::new(display)
                    .with_highlights([(range, hl)])
                    .into_any_element()
            } else {
                div().child(display).into_any_element()
            }
        }
        crate::config::HotkeyHintStyle::Off | crate::config::HotkeyHintStyle::Keycaps => {
            div().child(display).into_any_element()
        }
    }
}

fn render_menu_preview(app: &LynxMenuApp, cx: &Context<LynxMenuApp>) -> AnyElement {
    let theme = cx.theme();
    let is_dark = theme.is_dark();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let compact = app.menu_density.is_compact();
    let menu_theme = app.menu_theme;
    let (surface_accent, effective_accent) = if app.adapt_accent {
        let to_hsla = |(r, g, b): (u8, u8, u8)| {
            Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            })
        };
        app.diagnostics
            .accent_palette
            .map(|p| {
                let glass_tint = to_hsla(if is_dark { p.dark } else { p.light });
                let fg_accent = to_hsla(if is_dark { p.hint_light } else { p.hint_dark });
                (glass_tint, fg_accent)
            })
            .unwrap_or((hero.accent, hero.accent))
    } else {
        (hero.accent, hero.accent)
    };
    let solar_secondary = crate::icons::resolve_solar_duotone_secondary(
        app.solar_duotone_color,
        app.solar_duotone_custom_color,
        app.diagnostics.accent_palette,
        is_dark,
        theme.primary,
    );

    let opacity_alpha = if menu_theme.supports_menu_opacity() {
        (0.55 + 0.45 * (f32::from(app.menu_opacity.min(100)) / 100.0)).clamp(0.55, 1.0)
    } else {
        1.0
    };

    let (menu_radius, item_radius, menu_bg, menu_border, hover_bg, hover_rim, divider_bg, shadows) =
        match menu_theme {
            crate::config::MenuTheme::Windows11 => {
                let base = if is_dark {
                    hero.surface
                } else {
                    hero.overlay
                };
                let bg = if app.adapt_accent {
                    crate::heroui::tokens::mix_weighted(base, 88.0, surface_accent, 12.0)
                } else {
                    base
                }
                .opacity(opacity_alpha);
                (
                    px(8.),
                    px(4.),
                    bg,
                    hero.border_secondary.opacity(if is_dark { 0.85 } else { 0.90 }),
                    hero.foreground.opacity(if is_dark { 0.08 } else { 0.06 }),
                    None,
                    hero.separator.opacity(0.65),
                    hero.overlay_shadow(),
                )
            }
            crate::config::MenuTheme::Lynx => {
                let base = hero.overlay;
                let bg = if app.adapt_accent {
                    crate::heroui::tokens::mix_weighted(base, 90.0, surface_accent, 10.0)
                } else {
                    base
                }
                .opacity(opacity_alpha);
                (
                    px(14.),
                    px(8.),
                    bg,
                    hero.border.opacity(0.90),
                    effective_accent.opacity(if is_dark { 0.20 } else { 0.14 }),
                    Some(effective_accent.opacity(if is_dark { 0.32 } else { 0.24 })),
                    hero.separator.opacity(0.55),
                    hero.overlay_shadow(),
                )
            }
            crate::config::MenuTheme::LiquidGlass => {
                let base = if is_dark {
                    hero.surface_secondary
                } else {
                    hero.overlay
                };
                let bg = if app.adapt_accent {
                    crate::heroui::tokens::mix_weighted(base, 84.0, surface_accent, 16.0)
                } else {
                    base
                }
                .opacity((opacity_alpha * 0.84).clamp(0.45, 0.92));
                (
                    px(16.),
                    px(10.),
                    bg,
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.26)
                    } else {
                        hsla(0.0, 0.0, 1.0, 0.92)
                    },
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.14)
                    } else {
                        hsla(0.0, 0.0, 0.10, 0.08)
                    },
                    Some(if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.24)
                    } else {
                        hsla(0.0, 0.0, 1.0, 0.85)
                    }),
                    hero.foreground.opacity(0.12),
                    vec![
                        BoxShadow::new(px(0.), px(8.), hsla(0., 0., 0., if is_dark { 0.42 } else { 0.14 }))
                            .blur_radius(px(14.)),
                    ],
                )
            }
            crate::config::MenuTheme::SpatialUi => {
                let base = if is_dark {
                    hero.surface_tertiary
                } else {
                    hero.overlay
                };
                let bg = base.opacity((opacity_alpha * 0.80).clamp(0.42, 0.88));
                (
                    px(18.),
                    px(12.),
                    bg,
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.20)
                    } else {
                        hero.border_secondary.opacity(0.75)
                    },
                    if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.12)
                    } else {
                        hero.foreground.opacity(0.07)
                    },
                    Some(hero.foreground.opacity(if is_dark { 0.16 } else { 0.10 })),
                    hero.foreground.opacity(0.10),
                    vec![
                        BoxShadow::new(px(0.), px(10.), hsla(0., 0., 0., if is_dark { 0.45 } else { 0.16 }))
                            .blur_radius(px(16.)),
                    ],
                )
            }
            crate::config::MenuTheme::Material3Expressive => {
                let bg = crate::heroui::tokens::mix_weighted(
                    hero.surface,
                    if is_dark { 86.0 } else { 91.0 },
                    effective_accent,
                    if is_dark { 14.0 } else { 9.0 },
                );
                (
                    px(18.),
                    px(999.),
                    bg,
                    effective_accent.opacity(if is_dark { 0.28 } else { 0.22 }),
                    effective_accent.opacity(if is_dark { 0.24 } else { 0.16 }),
                    None,
                    effective_accent.opacity(0.28),
                    hero.overlay_shadow(),
                )
            }
            crate::config::MenuTheme::BentoGrid => {
                let tray = if is_dark {
                    hero.background
                } else {
                    hero.default
                };
                (
                    px(14.),
                    px(7.),
                    tray,
                    hero.border_secondary.opacity(0.80),
                    effective_accent.opacity(if is_dark { 0.16 } else { 0.12 }),
                    Some(effective_accent.opacity(0.26)),
                    hero.separator.opacity(0.0),
                    hero.overlay_shadow(),
                )
            }
            crate::config::MenuTheme::Minimalist => {
                let bg = if is_dark {
                    hsla(0.0, 0.0, 0.07, 1.0)
                } else {
                    hsla(0.0, 0.0, 1.0, 1.0)
                };
                (
                    px(6.),
                    px(4.),
                    bg,
                    hero.border_secondary,
                    hero.foreground.opacity(if is_dark { 0.09 } else { 0.06 }),
                    None,
                    hero.border,
                    vec![
                        BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., if is_dark { 0.30 } else { 0.08 }))
                            .blur_radius(px(8.)),
                    ],
                )
            }
            crate::config::MenuTheme::TerminalMono => {
                let bg = if is_dark {
                    hsla(0.0, 0.0, 0.05, 1.0)
                } else {
                    hsla(0.0, 0.0, 0.98, 1.0)
                };
                (
                    px(0.),
                    px(0.),
                    bg,
                    hero.foreground.opacity(if is_dark { 0.50 } else { 0.55 }),
                    effective_accent.opacity(if is_dark { 0.22 } else { 0.15 }),
                    Some(effective_accent.opacity(0.70)),
                    hero.foreground.opacity(0.30),
                    vec![BoxShadow::new(
                        px(4.),
                        px(4.),
                        hsla(0., 0., 0., if is_dark { 0.55 } else { 0.22 }),
                    )
                    .blur_radius(px(0.))],
                )
            }
        };

    let quick_actions: [(icons::MenuIconKind, &'static str); 5] = [
        (icons::MenuIconKind::Scissors, s.preview_cut),
        (icons::MenuIconKind::Copy, s.preview_copy),
        (icons::MenuIconKind::ClipboardPaste, s.preview_paste),
        (icons::MenuIconKind::TextCursorInput, s.preview_rename),
        (icons::MenuIconKind::Trash, s.preview_delete),
    ];

    let quick_bar = h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_1()
        .px_1()
        .py(if compact { px(3.) } else { px(4.) })
        .when(rtl, |this| this.flex_row_reverse())
        .children(quick_actions.into_iter().map(|(kind, label)| {
            v_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_center()
                .gap(px(2.))
                .py(if compact { px(3.) } else { px(4.) })
                .rounded(item_radius)
                .child(icons::render_menu_icon(
                    kind,
                    app.icon_pack,
                    app.solar_icon_style,
                    px(if compact { 13. } else { 14. }),
                    hero.foreground,
                    solar_secondary,
                    cx,
                ))
                .when(!app.quick_bar_icon_only, |this| {
                    this.child(
                        div()
                            .w_full()
                            .truncate()
                            .text_center()
                            .text_size(px(9.5))
                            .line_height(relative(1.25))
                            .text_color(hero.muted)
                            .child(crate::i18n::rtl_text(label, rtl)),
                    )
                })
        }));

    let preview_rows: [(icons::MenuIconKind, &'static str, char, bool); 3] = [
        (icons::MenuIconKind::SquareArrowOutUpRight, s.preview_open, 'O', false),
        (icons::MenuIconKind::SquareTerminal, s.preview_open_terminal, 'T', true),
        (icons::MenuIconKind::SlidersHorizontal, s.preview_properties, 'P', false),
    ];

    let row_pad_y = if compact { px(3.) } else { px(5.) };
    let row_font_px = if compact { px(11.5) } else { px(12.5) };
    let is_terminal = menu_theme == crate::config::MenuTheme::TerminalMono;

    let items_list = v_flex()
        .w_full()
        .gap(px(2.))
        .children(preview_rows.into_iter().map(|(kind, label, mnemonic, active)| {
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2p5()
                .py(row_pad_y)
                .rounded(item_radius)
                .when(active, |this| {
                    this.bg(hover_bg)
                        .when_some(hover_rim, |r, rim| r.border_1().border_color(rim))
                })
                .when(rtl, |this| this.flex_row_reverse())
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(icons::render_menu_icon(
                            kind,
                            app.icon_pack,
                            app.solar_icon_style,
                            px(if compact { 13. } else { 14. }),
                            if active {
                                hero.foreground
                            } else {
                                hero.foreground.opacity(0.88)
                            },
                            solar_secondary,
                            cx,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(row_font_px)
                                .line_height(relative(1.35))
                                .text_color(hero.foreground)
                                .when(rtl, |this| this.text_right())
                                .child(preview_hotkey_label(
                                    label,
                                    mnemonic,
                                    app.hotkey_hint_style,
                                    effective_accent,
                                    rtl,
                                )),
                        ),
                )
                .when(
                    app.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps,
                    |this| {
                        this.child(
                            HeroKbd::label(mnemonic.to_string())
                                .h(px(18.))
                                .min_w(px(18.))
                                .px(px(5.))
                                .text_size(px(10.5))
                                .border_1()
                                .border_color(
                                    hero.foreground.opacity(if is_dark { 0.16 } else { 0.12 }),
                                )
                                .when(is_terminal, |k| k.rounded(px(0.))),
                        )
                    },
                )
        }));

    let menu_card = if menu_theme == crate::config::MenuTheme::BentoGrid {
        let bento_tile_bg = if is_dark { hero.surface } else { hero.overlay };
        let bento_tile_border = hero.border.opacity(0.75);
        v_flex()
            .w(px(248.))
            .p_1p5()
            .gap_1p5()
            .rounded(menu_radius)
            .bg(menu_bg)
            .border_1()
            .border_color(menu_border)
            .shadow(shadows)
            .child(
                div()
                    .w_full()
                    .rounded(px(10.))
                    .bg(bento_tile_bg)
                    .border_1()
                    .border_color(bento_tile_border)
                    .p_1()
                    .child(quick_bar),
            )
            .child(
                div()
                    .w_full()
                    .rounded(px(10.))
                    .bg(bento_tile_bg)
                    .border_1()
                    .border_color(bento_tile_border)
                    .p_1()
                    .child(items_list),
            )
            .into_any_element()
    } else {
        let divider = match menu_theme {
            crate::config::MenuTheme::Material3Expressive => div()
                .mx(px(18.))
                .h(px(2.))
                .my_1()
                .rounded_full()
                .bg(divider_bg),
            crate::config::MenuTheme::Lynx
            | crate::config::MenuTheme::LiquidGlass
            | crate::config::MenuTheme::SpatialUi => div()
                .mx(px(10.))
                .h(px(1.))
                .my_1()
                .rounded_full()
                .bg(divider_bg),
            _ => div().w_full().h(px(1.)).my_1().bg(divider_bg),
        };
        v_flex()
            .w(px(248.))
            .p_1p5()
            .rounded(menu_radius)
            .bg(menu_bg)
            .border_1()
            .border_color(menu_border)
            .shadow(shadows)
            .when(is_terminal, |this| {
                this.font_family(theme.mono_font_family.clone())
            })
            .child(quick_bar)
            .child(divider)
            .child(items_list)
            .into_any_element()
    };

    let stage_bg = if is_dark {
        hero.surface_secondary
            .opacity(scaled_surface_opacity(app.window_opacity, 0.72))
    } else {
        hero.default
            .opacity(scaled_surface_opacity(app.window_opacity, 0.42))
    };

    div()
        .relative()
        .w_full()
        .min_h(px(136.))
        .px_5()
        .py_3p5()
        .rounded(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
        .bg(stage_bg)
        .border_1()
        .border_color(hero.border.opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(menu_card)
        .into_any_element()
}

fn menu_theme_mini_thumb(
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

fn render_appearance_page(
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

fn render_appearance_root(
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

    let menu_theme_nav = nav_setting_row(
        "nav-appearance-menu-theme",
        "palette",
        false,
        s.menu_theme_title,
        s.menu_theme_desc,
        Some(menu_theme_value),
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
        Some(mini_icons_preview),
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
        None,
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

    let preview_el = render_menu_preview(app, cx);
    let theme = cx.theme();

    let color_theme_section = section_block(
        s.color_theme_title,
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

    v_flex()
        .w_full()
        .gap_5()
        .child(preview_el)
        .child(color_theme_section)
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

fn render_appearance_menu_theme_subpage(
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

    v_flex()
        .w_full()
        .gap_5()
        .child(render_menu_preview(app, cx))
        .child(section_block(s.menu_theme_title, group, theme, rtl))
        .into_any_element()
}

fn render_appearance_icons_subpage(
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
        section_block(s.solar_icon_style_title, style_group, theme, rtl)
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

        settings_card(
            s.solar_duotone_color_title,
            vec![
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
                    )
                    .into_any_element(),
            ],
            theme,
            rtl,
            app.window_opacity,
        )
    });

    v_flex()
        .w_full()
        .gap_5()
        .child(section_block(s.icon_pack_title, pack_group, theme, rtl))
        .child(preview_card)
        .when_some(solar_style_section, |this, sec| this.child(sec))
        .when_some(solar_duotone_section, |this, sec| this.child(sec))
        .into_any_element()
}

fn render_appearance_layout_motion_subpage(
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

    let layout_card = settings_card(
        s.card_menu_layout,
        vec![
            icon_setting_row(
                "rows-3",
                s.menu_density_title,
                s.menu_density_desc,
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
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(s.hotkey_hints_title, rtl)),
                                )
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
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(s.open_animation_title, rtl)),
                                )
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
        .child(render_menu_preview(app, cx))
        .child(layout_card)
        .child(motion_card)
        .into_any_element()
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

fn clipboard_active_count(extra: &crate::config::ExtraFeatures) -> usize {
    usize::from(extra.copy_path_submenu)
        + usize::from(extra.copy_relative_path)
        + usize::from(extra.copy_file_hash)
        + usize::from(extra.copy_file_contents)
}

fn copy_path_format_example(fmt: crate::config::CopyPathFormat) -> &'static str {
    match fmt {
        crate::config::CopyPathFormat::Quoted => "\"C:\\Folder\\file.txt\"",
        crate::config::CopyPathFormat::Unquoted => "C:\\Folder\\file.txt",
        crate::config::CopyPathFormat::ForwardSlashes => "C:/Folder/file.txt",
    }
}

fn menu_layout_style_preview(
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

fn optional_icon_setting_row(
    icon_slug: &'static str,
    title: &'static str,
    description: &'static str,
    enabled: bool,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> AnyElement {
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
                .when(!enabled, |this| this.opacity(hero.disabled_opacity))
                .child(setting_icon_badge(
                    icons::solar_linear_icon(icon_slug),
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
                                .child(crate::i18n::rtl_paragraph(title, rtl)),
                        )
                        .when(!description.is_empty(), |this| {
                            let use_rtl_wrap = rtl && has_rtl_script(&description);
                            this.child(
                                div()
                                    .w_full()
                                    .text_xs()
                                    .text_color(hero.muted)
                                    .when(rtl, |d| d.text_right())
                                    .child(if use_rtl_wrap {
                                        crate::i18n::rtl_paragraph(description, true)
                                            .into_any_element()
                                    } else {
                                        SharedString::from(description).into_any_element()
                                    }),
                            )
                        }),
                ),
        )
        .child(h_flex().flex_shrink_0().items_center().child(control))
        .into_any_element()
}

fn render_menu_tools_page(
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

fn render_menu_tools_root(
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
        Some(clipboard_meta),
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

fn render_menu_tools_clipboard_subpage(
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
                                .child(
                                    div()
                                        .text_sm()
                                        .font_medium()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(
                                            s.extra_copy_path_default_title,
                                            rtl,
                                        )),
                                )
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

fn render_menu_tools_view_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.view_toggles;

    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("eye"),
        enabled,
        s.extra_view_toggles_title,
        s.extra_view_toggles_desc,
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

fn render_menu_tools_selection_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.quick_select;
    let style = app.extra_features.quick_select_style;

    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("checklist-minimalistic"),
        enabled,
        s.extra_select_title,
        s.extra_select_desc,
        HeroSwitch::new("extra-quick-select-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_quick_select(*next, cx);
            })),
        theme,
        rtl,
    ));

    let layout_section = section_block(
        s.extra_select_style_title,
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

fn render_menu_tools_attributes_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.file_attributes;

    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("tag-horizontal"),
        enabled,
        s.extra_attr_title,
        s.extra_attr_desc,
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

fn render_menu_tools_folder_size_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.folder_size;
    let style = app.extra_features.folder_size_style;

    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("pie-chart-2"),
        enabled,
        s.extra_folder_size_title,
        s.extra_folder_size_desc,
        HeroSwitch::new("extra-folder-size-sub")
            .checked(enabled)
            .on_change(cx.listener(|this, next, _, cx| {
                this.toggle_extra_folder_size(*next, cx);
            })),
        theme,
        rtl,
    ));

    let layout_section = section_block(
        s.extra_select_style_title,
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

    let details_section = section_block(
        s.folder_size_details_title,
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

fn render_menu_tools_utilities_subpage(
    app: &LynxMenuApp,
    cx: &Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let enabled = app.extra_features.quick_utilities;

    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("wrench"),
        enabled,
        s.extra_utils_title,
        s.extra_utils_desc,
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

fn render_menu_tools_taskbar_subpage(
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

    let master_card = HeroCard::new().surface_opacity(card_alpha).row(hero_setting_row(
        icons::solar_linear_icon("bolt"),
        enabled,
        s.extra_tb_power_title,
        s.extra_tb_power_desc,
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

fn go_to_enabled_groups_count(ef: &crate::config::ExtraFeatures) -> usize {
    usize::from(ef.go_to_folders)
        + usize::from(ef.go_to_drives)
        + usize::from(ef.go_to_quick_access)
        + usize::from(ef.go_to_settings)
        + usize::from(ef.go_to_tools)
}

fn go_to_format_item_count(count: usize, s: &'static Strings) -> String {
    match count {
        0 => s.go_to_custom_none.to_string(),
        1 => s.go_to_item_singular.to_string(),
        n => s.go_to_items_tpl.replace("{count}", &n.to_string()),
    }
}

fn go_to_group_hidden_count(defs: &[crate::shell_go_to::BuiltinDef], hidden: &[String]) -> usize {
    defs.iter()
        .filter(|def| hidden.iter().any(|k| k.eq_ignore_ascii_case(def.key)))
        .count()
}

fn render_go_to_page(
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

fn render_go_to_root(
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
        Some(custom_meta),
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
        Some(builtins_meta),
        false,
        true,
        cx.listener(|this, _, window, cx| {
            this.select_go_to_subpage(Some(GoToSubPage::BuiltIn), window, cx);
        }),
        window,
        cx,
    );

    let theme = cx.theme();
    let master_card = HeroCard::new().surface_opacity(card_alpha).row(
        hero_setting_row(
            icons::solar_linear_icon("compass"),
            go_to_on,
            s.extra_go_to_title,
            s.extra_go_to_desc,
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
    let surfaces_section = section_block(s.go_to_section_surfaces, surfaces_content, theme, rtl);

    let behavior_section = settings_card(
        s.go_to_section_behavior,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("window-frame"),
                app.extra_features.go_to_current_window,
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
            hero_setting_row(
                icons::solar_linear_icon("pin"),
                app.extra_features.go_to_pin_action,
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
            hero_setting_row(
                icons::solar_linear_icon("add-folder"),
                app.extra_features.go_to_show_add_current,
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
            hero_setting_row(
                icons::solar_linear_icon("settings"),
                app.extra_features.go_to_show_manage,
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

fn render_go_to_custom_subpage(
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

    let options_card = settings_card(
        s.menu_tools_options,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("eye-closed"),
                app.extra_features.go_to_hide_missing,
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

fn render_go_to_builtin_subpage(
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

    let dynamic_section = settings_card(
        s.go_to_section_dynamic,
        vec![
            hero_setting_row(
                icons::solar_linear_icon("ssd-round"),
                app.extra_features.go_to_drives,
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
            hero_setting_row(
                icons::solar_linear_icon("star"),
                app.extra_features.go_to_quick_access,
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

        let mut group_card = HeroCard::new().surface_opacity(card_alpha).row(
            hero_setting_row(
                icons::solar_linear_icon(icon_slug),
                group_on,
                title,
                desc,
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

fn render_extensions_page(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let hero = HeroTokens::for_theme(theme);
    let mono_font = theme.mono_font_family.clone();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let viewport = window.viewport_size();
    let viewport_w = viewport.width;
    let viewport_h = viewport.height;
    let narrow_toolbar = viewport_w < px(880.);
    let compact_table = viewport_w < px(840.);

    let total_count = app.ext_timings.len();
    let slow_count = app
        .ext_timings
        .iter()
        .filter(|r| ExtensionRowStatus::from_row(r).is_slow())
        .count();
    let blocked_count = app.ext_timings.iter().filter(|r| r.blocked).count();
    let has_rows = total_count > 0;
    let is_filtered =
        app.ext_filter != ExtensionFilter::All || !app.ext_search_query.trim().is_empty();

    let visible_rows = filter_and_sort_extensions(
        &app.ext_timings,
        app.ext_filter,
        &app.ext_search_query,
        app.ext_sort_col,
        app.ext_sort_dir,
    );
    let shown_count = visible_rows.len();

    let max_measured_us = app
        .ext_timings
        .iter()
        .filter_map(|r| r.last_elapsed_us)
        .max()
        .unwrap_or(0)
        .max(crate::ui_tweaks::EXT_TIMING_VERY_SLOW_US);

    // Conditional prerequisite alert only when live profiling cannot capture right-clicks.
    let hook_alert = (!app.installed || !app.enabled).then(|| {
        let (desc, action_label, target_page) = if !app.installed {
            (s.ext_hook_not_installed_desc, s.ext_open_system, AppPage::System)
        } else {
            (s.ext_hook_paused_desc, s.extra_tb_open_general, AppPage::General)
        };
        HeroAlert::warning("ext-hook-required-alert", desc)
            .title(s.ext_hook_required_title)
            .icon(icons::solar_linear_icon("danger-circle"))
            .surface_opacity(card_alpha)
            .action(
                HeroButton::new("ext-hook-required-action")
                    .sm()
                    .outline()
                    .label(action_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_page(target_page, cx);
                    })),
            )
    });

    // Responsive filter & search toolbar (shown once extensions are present).
    let toolbar = has_rows.then(|| {
        let filter_label = |base: &str, count: usize, always_count: bool| -> String {
            if always_count || count > 0 {
                format!("{base} ({count})")
            } else {
                base.to_string()
            }
        };

        let filter_group = HeroToggleButtonGroup::new("ext-filter-group")
            .md()
            .full_width(narrow_toolbar)
            .item(
                HeroToggleButton::new("ext-filter-all", filter_label(s.ext_filter_all, total_count, true))
                    .selected(app.ext_filter == ExtensionFilter::All)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_ext_filter(ExtensionFilter::All, cx);
                    })),
            )
            .item(
                HeroToggleButton::new("ext-filter-slow", filter_label(s.ext_filter_slow, slow_count, false))
                    .selected(app.ext_filter == ExtensionFilter::Slow)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_ext_filter(ExtensionFilter::Slow, cx);
                    })),
            )
            .item(
                HeroToggleButton::new(
                    "ext-filter-blocked",
                    filter_label(s.ext_filter_blocked, blocked_count, false),
                )
                .selected(app.ext_filter == ExtensionFilter::Blocked)
                .on_select(cx.listener(|this, _, _, cx| {
                    this.set_ext_filter(ExtensionFilter::Blocked, cx);
                })),
            );

        let clear_entity = cx.entity().clone();
        let search_field = HeroSearchField::new("ext-search-field", &app.ext_search_input)
            .secondary()
            .placeholder(s.ext_search_placeholder)
            .clear_label(s.ext_action_clear)
            .on_clear(move |window, cx| {
                clear_entity.update(cx, |this, cx| {
                    this.clear_ext_search(window, cx);
                });
            })
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    this.clear_ext_search(window, cx);
                    cx.stop_propagation();
                }
            }));

        if narrow_toolbar {
            v_flex()
                .w_full()
                .gap_2p5()
                .child(search_field.w_full())
                .child(filter_group)
                .into_any_element()
        } else {
            h_flex()
                .flex_row_dir(cx)
                .w_full()
                .justify_between()
                .items_center()
                .gap_3()
                .child(filter_group)
                .child(search_field.w(px(220.)))
                .into_any_element()
        }
    });

    let load_col_w = if compact_table { px(84.) } else { px(112.) };
    let status_col_w = if compact_table { px(78.) } else { px(96.) };
    let switch_col_w = if compact_table { px(42.) } else { px(48.) };

    let sort_dir_for = |col: ExtensionSortColumn| -> Option<HeroTableSortDirection> {
        (app.ext_sort_col == col).then_some(app.ext_sort_dir)
    };

    let mut table = HeroTable::new("ext-diagnostics-table")
        .primary()
        .surface_opacity(card_alpha)
        .compact(compact_table)
        .column(
            HeroTableColumn::new("col-name", s.ext_col_name)
                .align(HeroTableAlign::Start)
                .sort_direction(sort_dir_for(ExtensionSortColumn::Name))
                .on_sort(cx.listener(|this, _, _, cx| {
                    this.toggle_ext_sort(ExtensionSortColumn::Name, cx);
                })),
        )
        .column(
            HeroTableColumn::new("col-load-time", s.ext_col_load_time)
                .width(load_col_w)
                .align(HeroTableAlign::End)
                .sort_direction(sort_dir_for(ExtensionSortColumn::LoadTime))
                .on_sort(cx.listener(|this, _, _, cx| {
                    this.toggle_ext_sort(ExtensionSortColumn::LoadTime, cx);
                })),
        )
        .column(
            HeroTableColumn::new("col-status", s.ext_col_status)
                .width(status_col_w)
                .align(HeroTableAlign::Center)
                .sort_direction(sort_dir_for(ExtensionSortColumn::Status))
                .on_sort(cx.listener(|this, _, _, cx| {
                    this.toggle_ext_sort(ExtensionSortColumn::Status, cx);
                })),
        )
        .column(
            HeroTableColumn::new("col-toggle", "")
                .width(switch_col_w)
                .align(HeroTableAlign::End),
        );

    if has_rows {
        // Fit the full table (including its footer) inside the viewport so only the table body
        // scrolls instead of creating a double vertical scroll with the outer settings pane.
        let mut chrome_h = if narrow_toolbar { 354.0_f32 } else { 306.0_f32 };
        if !app.installed || !app.enabled {
            chrome_h += 84.0;
        }
        let body_max_h = (f32::from(viewport_h) - chrome_h)
            .clamp(168.0, crate::ui_tweaks::EXT_TIMING_LIST_MAX_HEIGHT_PX);
        table = table.scrollable(app.ext_timings_scroll.clone(), px(body_max_h));
    }

    for row in visible_rows {
        let row_hash = ext_clsid_hash(&row.clsid);
        let status = ExtensionRowStatus::from_row(&row);
        let is_blocked = row.blocked;
        let show_clsid_sub = row.name != row.clsid;
        let shape_name_rtl = rtl && has_rtl_script(&row.name);
        let name_display = crate::i18n::rtl_text(&row.name, shape_name_rtl);
        let name_for_tip = name_display.clone();
        let subline_tip = if show_clsid_sub && row.is_local_server {
            SharedString::from(format!("{} · {}", row.clsid, s.ext_tag_uwp))
        } else {
            SharedString::from(row.clsid.clone())
        };
        let clsid_for_switch = row.clsid.clone();
        let switch_tip = if is_blocked {
            s.ext_action_enable
        } else {
            s.ext_action_disable
        };
        let switch_aria = format!("{switch_tip} {}", row.name);

        let subline_el: Option<AnyElement> = if show_clsid_sub && row.is_local_server {
            let tip = subline_tip.clone();
            Some(
                h_flex()
                    .id(("ext-clsid", row_hash))
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .when(rtl, |r| r.justify_end())
                    .gap_1()
                    .text_xs()
                    .font_family(mono_font.clone())
                    .text_color(hero.muted)
                    .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    .child(div().min_w_0().truncate().child(row.clsid.clone()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .child(format!("· {}", s.ext_tag_uwp)),
                    )
                    .into_any_element(),
            )
        } else if show_clsid_sub {
            let tip = subline_tip.clone();
            Some(
                div()
                    .id(("ext-clsid", row_hash))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_family(mono_font.clone())
                    .text_color(hero.muted)
                    .text_start(cx)
                    .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    .child(row.clsid.clone())
                    .into_any_element(),
            )
        } else if row.is_local_server {
            Some(
                div()
                    .id(("ext-clsid", row_hash))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_family(mono_font.clone())
                    .text_color(hero.muted)
                    .text_start(cx)
                    .child(s.ext_tag_uwp)
                    .into_any_element(),
            )
        } else {
            None
        };

        let name_cell = v_flex()
            .w_full()
            .min_w_0()
            .gap_0p5()
            .when(rtl, |col| col.items_end())
            .child(
                div()
                    .id(("ext-name", row_hash))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_medium()
                    .line_height(relative(1.35))
                    .when(!show_clsid_sub, |d| d.font_family(mono_font.clone()))
                    .text_color(if is_blocked {
                        hero.muted
                    } else {
                        hero.foreground
                    })
                    .text_start(cx)
                    .tooltip(move |w, cx| Tooltip::new(name_for_tip.clone()).build(w, cx))
                    .child(name_display),
            )
            .when_some(subline_el, |col, sub| col.child(sub));

        let time_label = row
            .last_elapsed_us
            .map(format_elapsed_us)
            .unwrap_or_else(|| "—".to_string());
        let meter_ratio = row
            .last_elapsed_us
            .map(|us| (us as f32 / max_measured_us as f32).clamp(0.06, 1.0))
            .unwrap_or(0.0);
        let meter_color = match status {
            ExtensionRowStatus::VerySlow => HeroMeterColor::Danger,
            ExtensionRowStatus::Slow => HeroMeterColor::Warning,
            ExtensionRowStatus::Fast => HeroMeterColor::Success,
            ExtensionRowStatus::Pending | ExtensionRowStatus::Blocked => HeroMeterColor::Default,
        };

        let load_cell = v_flex()
            .w_full()
            .gap_1()
            .child(
                div()
                    .w_full()
                    .font_family(mono_font.clone())
                    .text_xs()
                    .font_medium()
                    .text_color(if is_blocked || row.last_elapsed_us.is_none() {
                        hero.muted
                    } else {
                        hero.foreground
                    })
                    .when(!rtl, |d| d.text_right())
                    .when(rtl, |d| d.text_left())
                    .child(time_label),
            )
            .child(
                HeroMeter::new()
                    .id(("ext-meter", row_hash))
                    .sm()
                    .color(meter_color)
                    .value(if is_blocked { 0.0 } else { meter_ratio }),
            );

        let (badge_label, badge_color) = match status {
            ExtensionRowStatus::VerySlow => (s.ext_status_very_slow, HeroChipColor::Danger),
            ExtensionRowStatus::Slow => (s.ext_status_slow, HeroChipColor::Warning),
            ExtensionRowStatus::Fast => (s.ext_status_fast, HeroChipColor::Success),
            ExtensionRowStatus::Pending => (s.ext_status_pending, HeroChipColor::Default),
            ExtensionRowStatus::Blocked => (s.ext_status_blocked, HeroChipColor::Default),
        };

        let status_cell = HeroChip::new(badge_label)
            .color(badge_color)
            .variant(HeroChipVariant::Soft)
            .sm();

        let switch_cell = HeroSwitch::new(("ext-switch", row_hash))
            .sm()
            .checked(!is_blocked)
            .accessibility_label(switch_aria)
            .tooltip(switch_tip)
            .on_change(cx.listener(move |this, next_enabled, _, cx| {
                this.set_extension_blocked(clsid_for_switch.clone(), !*next_enabled, cx);
            }));

        table = table.row(
            HeroTableRow::new(("ext-row", row_hash))
                .cell(name_cell)
                .cell(load_cell)
                .cell(status_cell)
                .cell(switch_cell),
        );
    }

    if shown_count == 0 {
        let empty: AnyElement = if !has_rows {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .px_6()
                .py_10()
                .gap_3()
                .child(
                    div()
                        .size(px(40.))
                        .rounded_full()
                        .bg(hero.fill)
                        .border_1()
                        .border_color(hero.border.opacity(0.55))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::solar_linear_icon("speedometer-middle")
                                .size(px(20.))
                                .text_color(hero.muted),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .max_w(px(380.))
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(hero.foreground)
                                .text_center()
                                .child(crate::i18n::rtl_text(s.ext_empty_title, rtl)),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(hero.muted)
                                .text_center()
                                .child(crate::i18n::rtl_paragraph_centered(s.ext_empty_hint, rtl)),
                        ),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .px_6()
                .py_8()
                .gap_3()
                .child(
                    div()
                        .size(px(36.))
                        .rounded_full()
                        .bg(hero.fill)
                        .border_1()
                        .border_color(hero.border.opacity(0.55))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::solar_linear_icon("minimalistic-magnifier")
                                .size(px(18.))
                                .text_color(hero.muted),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(hero.foreground)
                        .text_center()
                        .child(crate::i18n::rtl_text(s.ext_no_matches_title, rtl)),
                )
                .child(
                    HeroButton::new("ext-reset-filters")
                        .sm()
                        .outline()
                        .label(s.ext_reset_filters)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reset_ext_filters(window, cx);
                        })),
                )
                .into_any_element()
        };
        table = table.empty_state(empty);
    }

    let profiling_active = app.installed && app.enabled;
    let (dot_color, dot_halo, profiling_text) = if profiling_active {
        (HeroBadgeColor::Success, true, s.ext_profiling_live)
    } else if app.installed {
        (HeroBadgeColor::Warning, true, s.ext_profiling_paused)
    } else {
        (HeroBadgeColor::Default, false, s.ext_profiling_paused)
    };

    let count_text = if !has_rows {
        None
    } else if is_filtered {
        Some(
            s.ext_showing_tpl
                .replace("{shown}", &shown_count.to_string())
                .replace("{total}", &total_count.to_string()),
        )
    } else if total_count == 1 {
        Some(s.ext_count_singular.to_string())
    } else {
        Some(s.ext_count_tpl.replace("{count}", &total_count.to_string()))
    };

    let footer = h_flex()
        .flex_row_dir(cx)
        .w_full()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            h_flex()
                .flex_row_dir(cx)
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    HeroBadge::dot()
                        .color(dot_color)
                        .dot_size(px(6.))
                        .halo(dot_halo),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .line_height(relative(1.35))
                        .text_color(hero.muted)
                        .text_start(cx)
                        .child(crate::i18n::rtl_text(profiling_text, rtl)),
                ),
        )
        .when_some(count_text, |row, label| {
            row.child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(hero.muted)
                    .child(crate::i18n::rtl_text(&label, rtl)),
            )
        });

    table = table.footer(footer);

    v_flex()
        .w_full()
        .gap_4()
        .when_some(hook_alert, |this, alert| this.child(alert))
        .when_some(toolbar, |this, bar| this.child(bar))
        .child(table)
        .into_any_element()
}

/// Visual presentation state for the Updates status card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpdatesStatusView {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Verifying,
    Ready,
    Error,
}

impl UpdatesStatusView {
    fn from_state(state: &updater::UpdateState) -> Self {
        match state {
            updater::UpdateState::Idle => Self::Idle,
            updater::UpdateState::Checking => Self::Checking,
            updater::UpdateState::UpToDate => Self::UpToDate,
            updater::UpdateState::Available(_) => Self::Available,
            updater::UpdateState::Downloading { .. } => Self::Downloading,
            updater::UpdateState::Verifying { .. } => Self::Verifying,
            updater::UpdateState::ReadyToInstall { .. } => Self::Ready,
            updater::UpdateState::Error { .. } => Self::Error,
        }
    }

    fn icon_slug(self) -> &'static str {
        match self {
            Self::Idle | Self::Available | Self::Downloading => "cloud-download",
            Self::Checking => "refresh",
            Self::UpToDate | Self::Ready => "check",
            Self::Verifying => "shield",
            Self::Error => "danger-circle",
        }
    }

    fn badge_colors(self, hero: &HeroTokens, is_dark: bool) -> (Hsla, Hsla) {
        match self {
            Self::Idle => {
                let bg = if is_dark {
                    hero.surface_secondary
                } else {
                    hero.default.opacity(0.75)
                };
                (bg, hero.muted)
            }
            Self::Checking | Self::Available | Self::Downloading | Self::Verifying => {
                (hero.accent_soft, hero.accent_soft_foreground)
            }
            Self::UpToDate | Self::Ready => {
                (hero.success_soft, hero.success_soft_foreground)
            }
            Self::Error => (hero.danger_soft, hero.danger_soft_foreground),
        }
    }

    fn chip(self, s: &'static Strings) -> Option<(&'static str, HeroChipColor)> {
        match self {
            Self::Idle | Self::Checking | Self::Downloading | Self::Verifying => None,
            Self::UpToDate => Some((s.update_status_up_to_date, HeroChipColor::Success)),
            Self::Available => Some((s.update_status_available, HeroChipColor::Accent)),
            Self::Ready => Some((s.update_status_ready, HeroChipColor::Success)),
            Self::Error => Some((s.update_error_title, HeroChipColor::Danger)),
        }
    }

    fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Idle => s.update_status_idle,
            Self::Checking => s.update_status_checking,
            Self::UpToDate | Self::Downloading | Self::Verifying | Self::Error => {
                s.update_current_version_title
            }
            Self::Available => s.notif_update_available,
            Self::Ready => s.update_ready_desc,
        }
    }
}

fn render_updates_page(app: &LynxMenuApp, cx: &mut Context<LynxMenuApp>) -> impl IntoElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(cx.theme(), app.window_opacity);
    let available_info = app.update_state.available_info().cloned();
    let has_release_card = available_info.is_some();
    let release_card = available_info
        .map(|info| render_updates_release_card(app, info, card_alpha, rtl, cx));

    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);

    let status_view = UpdatesStatusView::from_state(&app.update_state);
    let is_checking = matches!(app.update_state, updater::UpdateState::Checking);
    let is_busy = app.update_state.is_busy();

    let (badge_bg, badge_fg) = status_view.badge_colors(&hero, theme.is_dark());
    let status_badge = div()
        .size(px(38.))
        .flex_shrink_0()
        .rounded(hero.radius.xl)
        .bg(badge_bg)
        .flex()
        .items_center()
        .justify_center()
        .child(if is_checking {
            HeroSpinner::new()
                .id("updates-status-spinner")
                .accent()
                .sm()
                .into_any_element()
        } else {
            icons::solar_linear_icon(status_view.icon_slug())
                .size(px(18.))
                .text_color(badge_fg)
                .into_any_element()
        });

    let check_btn = HeroButton::new("check-updates")
        .sm()
        .when(has_release_card, |b| b.outline())
        .when(!has_release_card, |b| b.primary())
        .icon(icons::solar_linear_icon("refresh"))
        .loading(is_checking)
        .disabled(is_busy)
        .label(if is_checking {
            s.update_checking_btn
        } else {
            s.update_check_btn
        })
        .on_click(cx.listener(|this, _, _, cx| {
            this.check_for_updates(true, cx);
        }));

    let status_subtitle: AnyElement = match &app.update_state {
        updater::UpdateState::Error { message, .. } => {
            if rtl && has_rtl_script(message) {
                crate::i18n::rtl_paragraph(message.clone(), true).into_any_element()
            } else {
                SharedString::from(message.clone()).into_any_element()
            }
        }
        _ => crate::i18n::rtl_paragraph(status_view.subtitle(s), rtl).into_any_element(),
    };

    let status_card = HeroCard::new().surface_opacity(card_alpha).row(
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_4()
            .when(rtl, |r| r.flex_row_reverse())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_3p5()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(status_badge)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .when(rtl, |c| c.items_end().text_right())
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .when(rtl, |r| r.flex_row_reverse())
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(hero.foreground)
                                            .whitespace_nowrap()
                                            .child(format!("LynxMenu v{}", updater::APP_VERSION)),
                                    )
                                    .when_some(status_view.chip(s), |row, (label, color)| {
                                        row.child(
                                            HeroChip::new(label)
                                                .color(color)
                                                .variant(HeroChipVariant::Soft)
                                                .sm(),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_xs()
                                    .text_color(if status_view == UpdatesStatusView::Error {
                                        hero.foreground.opacity(0.84)
                                    } else {
                                        hero.muted
                                    })
                                    .when(rtl, |d| d.text_right())
                                    .child(status_subtitle),
                            ),
                    ),
            )
            .child(h_flex().flex_shrink_0().items_center().child(check_btn)),
    );

    let restart_alert = app.post_update_restart_prompt.then(|| {
        HeroAlert::warning(
            "update-restart-explorer-alert",
            s.update_restart_explorer_desc,
        )
        .title(s.update_restart_explorer_title)
        .icon(icons::solar_linear_icon("danger-circle"))
        .surface_opacity(card_alpha)
        .action(
            HeroButton::new("update-restart-explorer-btn")
                .outline()
                .sm()
                .icon(icons::solar_linear_icon("refresh"))
                .loading(app.restarting_explorer)
                .disabled(app.restarting_explorer)
                .label(s.restart_explorer_confirm_ok)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.restart_explorer(Some(window), cx);
                })),
        )
        .into_any_element()
    });

    let auto_card = section_block(
        s.update_section_auto,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .row(hero_setting_row(
                icons::solar_linear_icon("clock-circle"),
                app.auto_check_updates,
                s.update_auto_check_title,
                s.update_auto_check_desc,
                HeroSwitch::new("auto-check-updates")
                    .checked(app.auto_check_updates)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_auto_check_updates(*next, cx);
                    })),
                theme,
                rtl,
            ))
            .row(hero_setting_row(
                icons::solar_linear_icon("cloud-download"),
                app.auto_download_updates,
                s.update_auto_download_title,
                s.update_auto_download_desc,
                HeroSwitch::new("auto-download-updates")
                    .checked(app.auto_download_updates)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_auto_download_updates(*next, cx);
                    })),
                theme,
                rtl,
            )),
        theme,
        rtl,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(status_card)
        .when_some(restart_alert, |col, alert| col.child(alert))
        .when_some(release_card, |col, card| col.child(card))
        .child(auto_card)
}

/// One-look live health summary for the per-user shell hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SystemHookHealth {
    Active,
    Waiting,
    Mismatch,
    Paused,
    NotInstalled,
}

impl SystemHookHealth {
    fn from_state(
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

    fn chip_label(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Active => s.tray_active,
            Self::Waiting => s.sys_status_waiting,
            Self::Mismatch => s.sys_status_mismatch,
            Self::Paused => s.tray_paused,
            Self::NotInstalled => s.status_not_installed,
        }
    }

    fn chip_color(self) -> HeroChipColor {
        match self {
            Self::Active => HeroChipColor::Success,
            Self::Waiting => HeroChipColor::Accent,
            Self::Mismatch => HeroChipColor::Warning,
            Self::Paused | Self::NotInstalled => HeroChipColor::Default,
        }
    }

    fn dot_color(self, hero: &HeroTokens) -> Hsla {
        match self {
            Self::Active => hero.success,
            Self::Waiting => hero.accent,
            Self::Mismatch => hero.warning,
            Self::Paused | Self::NotInstalled => hero.muted,
        }
    }

    fn icon_slug(self) -> &'static str {
        match self {
            Self::Active => "monitor-check",
            Self::Mismatch => "danger-circle",
            Self::Waiting | Self::Paused | Self::NotInstalled => "monitor-cog",
        }
    }

    fn badge_colors(self, hero: &HeroTokens, is_dark: bool) -> (Hsla, Hsla) {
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

    fn diag_summary(self, hook_dll_exists: bool, s: &'static Strings) -> (&'static str, bool) {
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

fn render_system_page(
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

fn render_system_alerts(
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

fn render_system_root(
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
            Some(trailing),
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
            Some(trailing),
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

    let troubleshooting_card = section_block(
        s.card_troubleshooting,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .flush_row(
                div().w_full().px_4().py_2().child(icon_setting_row(
                    "programming",
                    s.trace_logging_title,
                    s.trace_logging_desc,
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
                    "undo-left-round",
                    s.reset_prefs_title,
                    s.reset_prefs_desc,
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

fn render_system_cache_subpage(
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

fn diag_status_value(dot_color: Hsla, text: AnyElement, rtl: bool) -> AnyElement {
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

fn render_system_diagnostics_subpage(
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

fn render_updates_release_card(
    app: &LynxMenuApp,
    info: updater::ReleaseInfo,
    card_alpha: f32,
    rtl: bool,
    cx: &mut Context<LynxMenuApp>,
) -> gpui_kit::AnyElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();

    let can_auto_install = info.can_auto_install();
    let is_downloading = matches!(app.update_state, updater::UpdateState::Downloading { .. });
    let is_verifying = matches!(app.update_state, updater::UpdateState::Verifying { .. });
    let is_ready = matches!(app.update_state, updater::UpdateState::ReadyToInstall { .. });
    let is_transferring = is_downloading || is_verifying;

    let mut meta_parts = Vec::new();
    if let Some(date) = &info.published_date {
        meta_parts.push(date.clone());
    }
    if let Some(size) = info.setup_size {
        meta_parts.push(format_bytes(size));
    }
    let meta_line = meta_parts.join(" · ");

    let (update_kind, ver_prefix, ver_changed) =
        updater::compare_version_change(updater::APP_VERSION, &info.version);
    let (kind_chip_color, kind_fg, kind_label) = match update_kind {
        updater::UpdateKind::Major => (
            HeroChipColor::Danger,
            hero.danger_soft_foreground,
            s.update_kind_major,
        ),
        updater::UpdateKind::Minor => (
            HeroChipColor::Accent,
            hero.accent_soft_foreground,
            s.update_kind_minor,
        ),
        updater::UpdateKind::Patch => (
            HeroChipColor::Success,
            hero.success_soft_foreground,
            s.update_kind_patch,
        ),
        updater::UpdateKind::PreRelease => (
            HeroChipColor::Warning,
            hero.warning_soft_foreground,
            s.update_kind_prerelease,
        ),
    };

    // Keep dotted semver transitions strictly LTR even in RTL locales.
    let version_diff_pill = h_flex()
        .flex_shrink_0()
        .items_center()
        .gap_1p5()
        .rounded(hero.radius.lg)
        .border_1()
        .border_color(hero.border.opacity(0.8))
        .bg(if theme.is_dark() {
            hero.surface_secondary
        } else {
            hero.default.opacity(0.75)
        })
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
            icons::solar_linear_icon("alt-arrow-right")
                .size(px(12.))
                .text_color(hero.muted.opacity(0.8)),
        )
        .child(
            h_flex()
                .items_center()
                .child(
                    div()
                        .font_medium()
                        .text_color(hero.foreground.opacity(0.82))
                        .child(format!("v{ver_prefix}")),
                )
                .child(div().font_bold().text_color(kind_fg).child(ver_changed)),
        );

    let info_install = info.clone();
    let ver_skip = info.version.clone();
    let gh_url = info.html_url.clone();

    let primary_cta = if can_auto_install || is_ready {
        HeroButton::new("download-install-update")
            .primary()
            .sm()
            .icon(icons::solar_linear_icon(if is_ready {
                "refresh"
            } else {
                "cloud-download"
            }))
            .loading(is_transferring)
            .disabled(is_transferring)
            .label(if is_ready {
                s.update_install_now_btn
            } else {
                s.update_download_install_btn
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if is_ready {
                    this.install_ready_update(cx);
                } else {
                    this.download_and_install_update(info_install.clone(), cx);
                }
            }))
    } else {
        HeroButton::new("open-release-github")
            .primary()
            .sm()
            .icon(icons::solar_linear_icon("square-top-down"))
            .label(s.update_open_github_btn)
            .on_click(cx.listener(move |this, _, _, _| {
                this.open_releases_page(Some(&gh_url));
            }))
    };

    let skip_btn = HeroButton::new("skip-update-version")
        .ghost()
        .sm()
        .disabled(is_transferring)
        .label(s.update_skip_btn)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.skip_update_version(ver_skip.clone(), cx);
        }));

    let header_row = h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap_3()
        .when(rtl, |r| r.flex_row_reverse())
        .child(
            v_flex()
                .gap_1()
                .min_w_0()
                .when(rtl, |c| c.items_end().text_right())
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
                        ),
                )
                .when(!meta_line.is_empty(), |col| {
                    col.child(
                        div()
                            .text_xs()
                            .text_color(hero.muted)
                            .child(meta_line),
                    )
                }),
        )
        .when(!is_transferring, |row| {
            row.child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(primary_cta)
                    .child(skip_btn),
            )
        });

    let progress_row = match &app.update_state {
        updater::UpdateState::Downloading {
            downloaded, total, ..
        } => {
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
                    .id("update-download-progress")
                    .value(val)
                    .color(HeroProgressColor::Accent)
                    .label(s.update_status_downloading)
                    .output(output)
                    .into_any_element(),
            )
        }
        updater::UpdateState::Verifying { .. } => Some(
            HeroProgressBar::new()
                .id("update-verify-progress")
                .value(None)
                .color(HeroProgressColor::Accent)
                .label(s.update_status_verifying)
                .into_any_element(),
        ),
        _ => None,
    };

    let checksum_note = (!can_auto_install && !is_ready).then(|| {
        h_flex()
            .w_full()
            .items_start()
            .gap_2p5()
            .rounded(hero.radius.md)
            .bg(hero.warning_soft.opacity(0.45))
            .px_3()
            .py_2()
            .when(rtl, |r| r.flex_row_reverse())
            .child(
                icons::solar_linear_icon("shield")
                    .size(px(15.))
                    .mt(px(1.))
                    .flex_shrink_0()
                    .text_color(hero.warning_soft_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(hero.foreground.opacity(0.86))
                    .child(crate::i18n::rtl_paragraph(
                        s.update_sha256_required_note,
                        rtl,
                    )),
            )
            .into_any_element()
    });

    let categorized = updater::categorize_release_notes(&info.body);
    let notes_body = if categorized.sections.is_empty()
        && categorized.intro.is_empty()
        && categorized.source.is_empty()
    {
        div()
            .w_full()
            .text_xs()
            .text_color(hero.muted)
            .child(crate::i18n::rtl_paragraph(
                s.update_release_notes_empty,
                rtl,
            ))
            .into_any_element()
    } else {
        render_release_notes_categories(categorized, s, &hero, theme, rtl).into_any_element()
    };

    let notes_section = v_flex()
        .w_full()
        .gap_3()
        .when(rtl, |c| c.items_end())
        .child(
            h_flex()
                .items_center()
                .gap_1p5()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    icons::solar_linear_icon("document-text")
                        .size(px(14.))
                        .flex_shrink_0()
                        .text_color(hero.muted),
                )
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(hero.muted)
                        .child(crate::i18n::rtl_text(s.update_release_notes_title, rtl)),
                ),
        )
        .child(notes_body);

    let mut card = HeroCard::new().surface_opacity(card_alpha).row(header_row);
    if let Some(progress) = progress_row {
        card = card.row(progress);
    }
    if let Some(note) = checksum_note {
        card = card.row(note);
    }
    card = card.row(notes_section);
    card.into_any_element()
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
                    Some(("document-text", s.update_callout_note)),
                ),
                updater::CalloutKind::Tip => (
                    hero.success,
                    hero.success_soft.opacity(0.55),
                    hero.success_soft_foreground,
                    Some(("star", s.update_callout_tip)),
                ),
                updater::CalloutKind::Important => (
                    hero.accent,
                    hero.accent_soft.opacity(0.65),
                    hero.accent_soft_foreground,
                    Some(("bell", s.update_callout_important)),
                ),
                updater::CalloutKind::Warning => (
                    hero.warning,
                    hero.warning_soft.opacity(0.55),
                    hero.warning_soft_foreground,
                    Some(("danger-circle", s.update_callout_warning)),
                ),
                updater::CalloutKind::Caution => (
                    hero.danger,
                    hero.danger_soft.opacity(0.55),
                    hero.danger_soft_foreground,
                    Some(("danger-circle", s.update_callout_caution)),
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
                        .when_some(header, |col, (icon_slug, label)| {
                            col.child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .when(rtl, |r| r.flex_row_reverse())
                                    .text_color(title_fg)
                                    .child(icons::solar_linear_icon(icon_slug).size(px(14.)))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .child(crate::i18n::rtl_text(label, rtl)),
                                    ),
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
        let (label, icon_slug, icon_color) = match cat {
            updater::ReleaseCategory::NewFeatures => (
                s.update_cat_new_features,
                "sparkles",
                hero.accent_soft_foreground,
            ),
            updater::ReleaseCategory::Improvements => (
                s.update_cat_improvements,
                "tuning-2",
                hero.success_soft_foreground,
            ),
            updater::ReleaseCategory::BugFixes => (
                s.update_cat_bug_fixes,
                "wrench",
                hero.warning_soft_foreground,
            ),
            updater::ReleaseCategory::MinorChanges => (
                s.update_cat_minor_changes,
                "list",
                hero.muted,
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

        let mut sec = v_flex()
            .w_full()
            .gap_1p5()
            .when(rtl, |c| c.items_end())
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(
                        icons::solar_linear_icon(icon_slug)
                            .size(px(15.))
                            .flex_shrink_0()
                            .text_color(icon_color),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(hero.foreground)
                            .child(crate::i18n::rtl_text(label, rtl)),
                    )
                    .when(display_count > 0, |r| {
                        r.child(
                            div()
                                .rounded_full()
                                .bg(hero.default.opacity(0.8))
                                .px_1p5()
                                .py(px(1.))
                                .text_size(px(11.))
                                .font_medium()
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
                    .child(icons::solar_linear_icon("programming").size(px(13.)))
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .child(crate::i18n::rtl_text(s.update_cat_source, rtl)),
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
    hero_setting_row_owned(icon, accent, title, description.to_string(), control, theme, rtl)
}

fn hero_setting_row_owned(
    icon: Icon,
    accent: bool,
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
                                .child(crate::i18n::rtl_paragraph(title, rtl)),
                        )
                        .when(!description.is_empty(), |this| {
                            let use_rtl_wrap = rtl && has_rtl_script(&description);
                            this.child(
                                div()
                                    .w_full()
                                    .text_xs()
                                    .text_color(hero.muted)
                                    .when(rtl, |d| d.text_right())
                                    .child(if use_rtl_wrap {
                                        crate::i18n::rtl_paragraph(description, true)
                                            .into_any_element()
                                    } else {
                                        SharedString::from(description).into_any_element()
                                    }),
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

/// Applies RLE BiDi shaping only when `rtl` is enabled and `text` actually contains RTL script,
/// preventing pure-Latin values like `"32.6 KB"` or file paths from visually reversing.
fn rtl_safe_text(text: impl Into<SharedString>, rtl: bool) -> SharedString {
    let text = text.into();
    if rtl && has_rtl_script(text.as_ref()) {
        crate::i18n::rtl_text(text, true)
    } else {
        text
    }
}

fn mono_value(id: &'static str, value: String, theme: &Theme, rtl: bool) -> AnyElement {
    let hero = HeroTokens::for_theme(theme);
    let display = rtl_safe_text(value.clone(), rtl);
    let tooltip_text = SharedString::from(value);
    div()
        .id(id)
        .w_full()
        .min_w_0()
        .truncate()
        .text_xs()
        .line_height(relative(1.4))
        .font_family(theme.mono_font_family.clone())
        .text_color(hero.foreground)
        .when(rtl, |d| d.text_right())
        .tooltip(move |window, cx| HeroTooltip::new(tooltip_text.clone()).build(window, cx))
        .child(display)
        .into_any_element()
}

fn format_elapsed_us(us: u64) -> String {
    if us < 9_950 {
        format!("{:.1} ms", us as f64 / 1000.0)
    } else {
        format!("{} ms", rounded_display_ms(us))
    }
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
        assert!(hash_hits.iter().any(|h| {
            h.target == SearchTarget::MenuToolsSub(super::MenuToolsSubPage::Clipboard)
        }));

        let folder_size_hits = super::search_settings_entries("folder size", Language::English);
        assert!(folder_size_hits.iter().any(|h| {
            h.target == SearchTarget::MenuToolsSub(super::MenuToolsSubPage::FolderSize)
        }));

        let ownership_hits = super::search_settings_entries("ownership", Language::English);
        assert!(ownership_hits.iter().any(|h| {
            h.target == SearchTarget::MenuToolsSub(super::MenuToolsSubPage::QuickUtilities)
        }));

        let menu_tools_hits = super::search_settings_entries("menu tools", Language::English);
        assert!(
            menu_tools_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::MenuTools))
        );

        let go_to_hits = super::search_settings_entries("go to", Language::English);
        assert!(
            go_to_hits
                .iter()
                .any(|h| h.target == SearchTarget::Page(AppPage::GoTo))
        );
        assert!(
            go_to_hits
                .iter()
                .any(|h| h.target == SearchTarget::GoToSub(super::GoToSubPage::CustomItems))
        );
        assert!(
            go_to_hits
                .iter()
                .any(|h| h.target == SearchTarget::GoToSub(super::GoToSubPage::BuiltIn))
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

        let liquid_hits = super::search_settings_entries("liquid glass", Language::English);
        assert!(liquid_hits.iter().any(|h| {
            h.target == SearchTarget::AppearanceSub(super::AppearanceSubPage::MenuTheme)
        }));

        let solar_hits = super::search_settings_entries("solar", Language::English);
        assert!(
            solar_hits
                .iter()
                .any(|h| h.target == SearchTarget::AppearanceSub(super::AppearanceSubPage::Icons))
        );

        let compact_hits = super::search_settings_entries("compact", Language::English);
        assert!(compact_hits.iter().any(|h| {
            h.target == SearchTarget::AppearanceSub(super::AppearanceSubPage::LayoutMotion)
        }));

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
    fn appearance_summaries_stay_concise_across_modes() {
        let s = crate::i18n::Language::English.strings();
        assert_eq!(
            super::appearance_icons_summary(
                crate::config::IconPack::Solar,
                crate::config::SolarIconStyle::LineDuotone,
                s,
            ),
            "Solar · Linear Duotone"
        );
        assert_eq!(
            super::appearance_icons_summary(
                crate::config::IconPack::Lucide,
                crate::config::SolarIconStyle::Bold,
                s,
            ),
            s.icon_pack_lucide
        );
        assert_eq!(
            super::appearance_layout_summary(
                crate::registry::MenuDensity::Standard,
                crate::config::MenuAnimation::None,
                crate::config::AnimationSpeed::Snappy,
                s,
            ),
            "Standard · None"
        );
        assert_eq!(
            super::appearance_layout_summary(
                crate::registry::MenuDensity::Compact,
                crate::config::MenuAnimation::Windows,
                crate::config::AnimationSpeed::Smooth,
                s,
            ),
            "Compact · Windows · Smooth"
        );
    }

    #[test]
    fn menu_tools_helpers_count_clipboard_and_format_examples() {
        let mut extra = crate::config::ExtraFeatures::default();
        assert_eq!(super::clipboard_active_count(&extra), 0);
        extra.copy_path_submenu = true;
        extra.copy_file_hash = true;
        assert_eq!(super::clipboard_active_count(&extra), 2);
        extra.copy_relative_path = true;
        extra.copy_file_contents = true;
        assert_eq!(super::clipboard_active_count(&extra), 4);

        assert!(super::copy_path_format_example(crate::config::CopyPathFormat::Quoted).starts_with('"'));
        assert!(!super::copy_path_format_example(crate::config::CopyPathFormat::Unquoted).contains('"'));
        assert!(super::copy_path_format_example(crate::config::CopyPathFormat::ForwardSlashes).contains('/'));
    }

    #[test]
    fn go_to_helpers_count_groups_items_and_hidden_builtins() {
        let s = crate::i18n::Language::English.strings();
        let mut extra = crate::config::ExtraFeatures::default();
        extra.go_to_folders = false;
        extra.go_to_drives = false;
        extra.go_to_quick_access = false;
        extra.go_to_settings = false;
        extra.go_to_tools = false;
        assert_eq!(super::go_to_enabled_groups_count(&extra), 0);

        extra.go_to_folders = true;
        extra.go_to_drives = true;
        extra.go_to_settings = true;
        assert_eq!(super::go_to_enabled_groups_count(&extra), 3);

        assert_eq!(super::go_to_format_item_count(0, s), "None");
        assert_eq!(super::go_to_format_item_count(1, s), "1 item");
        assert_eq!(super::go_to_format_item_count(4, s), "4 items");

        let hidden = vec!["downloads".to_string(), "TEMP".to_string(), "set_power".to_string()];
        assert_eq!(
            super::go_to_group_hidden_count(crate::shell_go_to::BUILTIN_FOLDERS, &hidden),
            2
        );
        assert_eq!(
            super::go_to_group_hidden_count(crate::shell_go_to::BUILTIN_SETTINGS, &hidden),
            1
        );
        assert_eq!(
            super::go_to_group_hidden_count(crate::shell_go_to::BUILTIN_TOOLS, &hidden),
            0
        );
    }

    #[test]
    fn extensions_filter_sort_and_status_classification_work() {
        let rows = vec![
            crate::ExtensionDiagRow {
                clsid: "{AAAA}".into(),
                name: "Alpha Fast".into(),
                last_elapsed_us: Some(4_200),
                is_local_server: false,
                blocked: false,
            },
            crate::ExtensionDiagRow {
                clsid: "{BBBB}".into(),
                name: "Beta Slow".into(),
                last_elapsed_us: Some(48_000),
                is_local_server: true,
                blocked: false,
            },
            crate::ExtensionDiagRow {
                clsid: "{CCCC}".into(),
                name: "Gamma Very Slow".into(),
                last_elapsed_us: Some(142_000),
                is_local_server: false,
                blocked: false,
            },
            crate::ExtensionDiagRow {
                clsid: "{DDDD}".into(),
                name: "Delta Blocked".into(),
                last_elapsed_us: None,
                is_local_server: false,
                blocked: true,
            },
            crate::ExtensionDiagRow {
                clsid: "{EEEE}".into(),
                name: "Epsilon Pending".into(),
                last_elapsed_us: None,
                is_local_server: false,
                blocked: false,
            },
        ];

        assert_eq!(
            super::ExtensionRowStatus::from_row(&rows[0]),
            super::ExtensionRowStatus::Fast
        );
        assert_eq!(
            super::ExtensionRowStatus::from_row(&rows[1]),
            super::ExtensionRowStatus::Slow
        );
        assert_eq!(
            super::ExtensionRowStatus::from_row(&rows[2]),
            super::ExtensionRowStatus::VerySlow
        );
        assert_eq!(
            super::ExtensionRowStatus::from_row(&rows[3]),
            super::ExtensionRowStatus::Blocked
        );
        assert_eq!(
            super::ExtensionRowStatus::from_row(&rows[4]),
            super::ExtensionRowStatus::Pending
        );

        let slowest_first = super::filter_and_sort_extensions(
            &rows,
            super::ExtensionFilter::All,
            "",
            super::ExtensionSortColumn::LoadTime,
            crate::heroui::HeroTableSortDirection::Descending,
        );
        assert_eq!(slowest_first[0].name, "Gamma Very Slow");
        assert_eq!(slowest_first[1].name, "Beta Slow");
        assert_eq!(slowest_first[2].name, "Alpha Fast");

        let slow_only = super::filter_and_sort_extensions(
            &rows,
            super::ExtensionFilter::Slow,
            "",
            super::ExtensionSortColumn::LoadTime,
            crate::heroui::HeroTableSortDirection::Descending,
        );
        assert_eq!(slow_only.len(), 2);

        let blocked_only = super::filter_and_sort_extensions(
            &rows,
            super::ExtensionFilter::Blocked,
            "",
            super::ExtensionSortColumn::Name,
            crate::heroui::HeroTableSortDirection::Ascending,
        );
        assert_eq!(blocked_only.len(), 1);
        assert_eq!(blocked_only[0].name, "Delta Blocked");

        let by_clsid = super::filter_and_sort_extensions(
            &rows,
            super::ExtensionFilter::All,
            "bbbb",
            super::ExtensionSortColumn::Name,
            crate::heroui::HeroTableSortDirection::Ascending,
        );
        assert_eq!(by_clsid.len(), 1);
        assert_eq!(by_clsid[0].name, "Beta Slow");
        assert!(!super::has_rtl_script("Notepad++"));
        assert!(super::has_rtl_script("افزونه Notepad++"));

        // Rounded display thresholds agree between readout and status classification.
        let make_row = |us: u64| crate::ExtensionDiagRow {
            clsid: "{TEST}".into(),
            name: "Boundary".into(),
            last_elapsed_us: Some(us),
            is_local_server: false,
            blocked: false,
        };
        assert_eq!(super::format_elapsed_us(29_499), "29 ms");
        assert_eq!(
            super::ExtensionRowStatus::from_row(&make_row(29_499)),
            super::ExtensionRowStatus::Fast
        );
        assert_eq!(super::format_elapsed_us(29_500), "30 ms");
        assert_eq!(
            super::ExtensionRowStatus::from_row(&make_row(29_500)),
            super::ExtensionRowStatus::Slow
        );
        assert_eq!(super::format_elapsed_us(99_499), "99 ms");
        assert_eq!(
            super::ExtensionRowStatus::from_row(&make_row(99_499)),
            super::ExtensionRowStatus::Slow
        );
        assert_eq!(super::format_elapsed_us(99_500), "100 ms");
        assert_eq!(
            super::ExtensionRowStatus::from_row(&make_row(99_500)),
            super::ExtensionRowStatus::VerySlow
        );
        assert_eq!(super::format_elapsed_us(99_999), "100 ms");
        assert_eq!(
            super::ExtensionRowStatus::from_row(&make_row(99_999)),
            super::ExtensionRowStatus::VerySlow
        );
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

    #[test]
    fn system_hook_health_and_search_deep_links_work() {
        use super::{SearchTarget, SystemHookHealth, SystemSubPage};
        use crate::i18n::Language;

        assert_eq!(
            SystemHookHealth::from_state(false, false, false, false),
            SystemHookHealth::NotInstalled
        );
        assert_eq!(
            SystemHookHealth::from_state(true, true, false, true),
            SystemHookHealth::Mismatch
        );
        assert_eq!(
            SystemHookHealth::from_state(true, false, true, true),
            SystemHookHealth::Paused
        );
        assert_eq!(
            SystemHookHealth::from_state(true, true, true, false),
            SystemHookHealth::Waiting
        );
        assert_eq!(
            SystemHookHealth::from_state(true, true, true, true),
            SystemHookHealth::Active
        );

        let s = Language::English.strings();
        assert_eq!(
            SystemHookHealth::Active.diag_summary(true, s),
            (s.sys_diag_healthy, false)
        );
        assert_eq!(
            SystemHookHealth::Active.diag_summary(false, s),
            (s.sys_diag_attention, true)
        );
        assert_eq!(
            SystemHookHealth::Mismatch.diag_summary(true, s),
            (s.sys_diag_attention, true)
        );

        let cache_hits = super::search_settings_entries("cache", Language::English);
        assert!(
            cache_hits
                .iter()
                .any(|h| h.target == SearchTarget::SystemSub(SystemSubPage::Cache))
        );
        let diag_hits = super::search_settings_entries("named pipe", Language::English);
        assert!(
            diag_hits
                .iter()
                .any(|h| h.target == SearchTarget::SystemSub(SystemSubPage::Diagnostics))
        );
    }

    #[test]
    fn updates_page_status_and_search_cover_all_states() {
        use super::{AppPage, SearchTarget, UpdatesStatusView};
        use crate::i18n::Language;
        use crate::updater::{ReleaseInfo, UpdateState};

        let sample = ReleaseInfo {
            version: "0.3.0".into(),
            tag_name: "v0.3.0".into(),
            html_url: "https://github.com/TheLynxHub/LynxMenu/releases".into(),
            published_date: Some("2026-12-28".into()),
            body: String::new(),
            setup_url: None,
            setup_size: None,
            sha256: None,
            sha256_url: None,
        };
        let s = Language::English.strings();

        assert_eq!(UpdatesStatusView::from_state(&UpdateState::Idle), UpdatesStatusView::Idle);
        assert!(UpdatesStatusView::Idle.chip(s).is_none());
        assert!(UpdatesStatusView::Checking.chip(s).is_none());
        assert!(UpdatesStatusView::Downloading.chip(s).is_none());
        assert!(UpdatesStatusView::Verifying.chip(s).is_none());
        assert!(UpdatesStatusView::UpToDate.chip(s).is_some());
        let dark_hero = crate::heroui::HeroTokens::dark();
        assert_eq!(
            UpdatesStatusView::Verifying.badge_colors(&dark_hero, true),
            (dark_hero.accent_soft, dark_hero.accent_soft_foreground)
        );
        assert_eq!(
            UpdatesStatusView::from_state(&UpdateState::Available(sample.clone())),
            UpdatesStatusView::Available
        );
        assert_eq!(
            UpdatesStatusView::from_state(&UpdateState::Verifying { info: sample.clone() }),
            UpdatesStatusView::Verifying
        );
        assert_eq!(
            UpdatesStatusView::from_state(&UpdateState::Error {
                message: "net".into(),
                release_url: None,
            }),
            UpdatesStatusView::Error
        );
        // Ensure chip label and subtitle never duplicate the exact same text.
        for view in [
            UpdatesStatusView::Idle,
            UpdatesStatusView::Checking,
            UpdatesStatusView::UpToDate,
            UpdatesStatusView::Available,
            UpdatesStatusView::Downloading,
            UpdatesStatusView::Verifying,
            UpdatesStatusView::Ready,
            UpdatesStatusView::Error,
        ] {
            if let Some((chip, _)) = view.chip(s) {
                assert_ne!(chip, view.subtitle(s));
            }
        }

        let hits = super::search_settings_entries("automatic", Language::English);
        assert!(hits.iter().any(|h| h.target == SearchTarget::Page(AppPage::Updates)));
    }
}
