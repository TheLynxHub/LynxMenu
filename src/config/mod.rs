use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::registry;

mod dialog;
mod layout;
#[cfg(test)]
mod tests;

pub use dialog::{pick_settings_open_dialog, pick_settings_save_dialog};
pub use layout::{
    CustomSubmenu, EditButtonMode, MenuProfile, apply_menu_layout_for_context, can_move_item,
    display_label_from, is_same_or_descendant_path, item_move_target, join_menu_path,
    merge_item_order, move_custom_submenu, normalize_item_key, record_item_move,
};
#[cfg(test)]
pub use layout::{SeparatorPlacement, apply_item_order, apply_menu_layout};

/// Current on-disk `config.json` schema version.
pub const CURRENT_VERSION: u32 = 1;

/// Maximum width of the main content area on the right side of the Settings window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsContentWidth {
    Narrow,
    #[default]
    Standard,
    Wide,
    ExtraWide,
    Full,
}

impl SettingsContentWidth {
    pub const ALL: [Self; 5] = [
        Self::Narrow,
        Self::Standard,
        Self::Wide,
        Self::ExtraWide,
        Self::Full,
    ];

    /// Maximum content width in `rem` (`None` fills the entire pane).
    pub const fn max_width_rems(self) -> Option<f32> {
        match self {
            Self::Narrow => Some(38.0),
            Self::Standard => Some(46.0),
            Self::Wide => Some(56.0),
            Self::ExtraWide => Some(68.0),
            Self::Full => None,
        }
    }

    pub const fn display_label(self, s: &'static crate::i18n::Strings) -> &'static str {
        match self {
            Self::Narrow => s.content_width_narrow,
            Self::Standard => s.content_width_standard,
            Self::Wide => s.content_width_wide,
            Self::ExtraWide => s.content_width_extra_wide,
            Self::Full => s.content_width_full,
        }
    }
}

/// Default and minimum logical pixel dimensions for the Settings window.
pub const DEFAULT_SETTINGS_WINDOW_SIZE: [u32; 2] = [880, 620];
pub const MIN_SETTINGS_WINDOW_SIZE: [u32; 2] = [740, 520];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn from_reg_dword(value: u32) -> Self {
        match value {
            1 => Self::Light,
            2 => Self::Dark,
            _ => Self::System,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuTheme {
    #[default]
    Windows11,
    Lynx,
    LiquidGlass,
    SpatialUi,
    Material3Expressive,
    BentoGrid,
    Minimalist,
    TerminalMono,
}

impl MenuTheme {
    pub const ALL: [Self; 8] = [
        Self::Windows11,
        Self::Lynx,
        Self::LiquidGlass,
        Self::SpatialUi,
        Self::BentoGrid,
        Self::Material3Expressive,
        Self::Minimalist,
        Self::TerminalMono,
    ];

    pub const fn display_label(self, s: &'static crate::i18n::Strings) -> &'static str {
        match self {
            Self::Windows11 => s.menu_theme_windows11,
            Self::Lynx => s.menu_theme_lynx,
            Self::LiquidGlass => s.menu_theme_liquid_glass,
            Self::SpatialUi => s.menu_theme_spatial_ui,
            Self::Material3Expressive => s.menu_theme_material3_expressive,
            Self::BentoGrid => s.menu_theme_bento_grid,
            Self::Minimalist => s.menu_theme_minimalist,
            Self::TerminalMono => s.menu_theme_terminal_mono,
        }
    }

    /// Whether this theme renders via the custom optical glass pixel shader (`src/liquid_glass.rs`).
    pub const fn uses_optical_glass(self) -> bool {
        matches!(self, Self::LiquidGlass | Self::SpatialUi)
    }

    /// Whether this theme uses a pure-alpha transparent HWND canvas (custom corners & drop shadow)
    /// instead of Windows 11 DWM Acrylic.
    pub const fn uses_transparent_canvas(self) -> bool {
        matches!(
            self,
            Self::LiquidGlass
                | Self::SpatialUi
                | Self::Material3Expressive
                | Self::BentoGrid
                | Self::Minimalist
                | Self::TerminalMono
        )
    }

    /// Whether this theme renders a live blur or optical glass backdrop controlled by Menu Opacity.
    pub const fn supports_menu_opacity(self) -> bool {
        matches!(
            self,
            Self::Windows11 | Self::Lynx | Self::LiquidGlass | Self::SpatialUi
        )
    }

    /// Transparent outer padding `(pad_x, pad_top, pad_bottom)` in logical px reserved for custom
    /// elevation shadows on transparent-canvas themes.
    pub const fn shadow_padding(self) -> Option<(f32, f32, f32)> {
        match self {
            Self::LiquidGlass => Some((20.0, 14.0, 28.0)),
            Self::SpatialUi => Some((22.0, 16.0, 34.0)),
            Self::Material3Expressive => Some((22.0, 16.0, 28.0)),
            Self::BentoGrid => Some((22.0, 16.0, 28.0)),
            Self::Minimalist => Some((18.0, 14.0, 22.0)),
            Self::TerminalMono => Some((12.0, 8.0, 16.0)),
            Self::Windows11 | Self::Lynx => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconPack {
    #[default]
    WindowsFluent,
    Solar,
    Lucide,
    Pixelarticons,
}

impl IconPack {
    pub const ALL: [Self; 4] = [
        Self::WindowsFluent,
        Self::Solar,
        Self::Lucide,
        Self::Pixelarticons,
    ];

    pub const fn display_label(self, s: &'static crate::i18n::Strings) -> &'static str {
        match self {
            Self::Solar => s.icon_pack_solar,
            Self::WindowsFluent => s.icon_pack_windows_fluent,
            Self::Lucide => s.icon_pack_lucide,
            Self::Pixelarticons => s.icon_pack_pixelarticons,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolarIconStyle {
    Bold,
    BoldDuotone,
    Linear,
    #[default]
    LineDuotone,
}

impl SolarIconStyle {
    pub const ALL: [Self; 4] = [
        Self::Bold,
        Self::BoldDuotone,
        Self::Linear,
        Self::LineDuotone,
    ];

    pub const fn is_duotone(self) -> bool {
        matches!(self, Self::BoldDuotone | Self::LineDuotone)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolarDuotoneColor {
    /// Keep the monochrome foreground color at reduced opacity for the secondary layer.
    #[default]
    CurrentColor,
    /// Tint the secondary layer with the active accent color.
    Accent,
    /// Tint the secondary layer with Windows 11 Explorer blue (`#4CC2FF` dark / `#0078D4` light).
    WindowsBlue,
    /// Tint the secondary layer with a user-selected preset or custom RGB color.
    Custom,
}

fn default_solar_duotone_custom_color() -> [u8; 3] {
    crate::ui_tweaks::LYNX_BLUE_RGB
}

fn default_auto_check_updates() -> bool {
    true
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuDensity {
    #[default]
    Standard,
    Compact,
}

impl MenuDensity {
    pub fn from_reg_dword(value: u32) -> Self {
        match value {
            1 => Self::Compact,
            _ => Self::Standard,
        }
    }

    pub fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyHintStyle {
    Off,
    #[default]
    Underline,
    Accent,
    Keycaps,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MenuAnimation {
    #[default]
    None,
    Windows,
    Fade,
    Slide,
    Staggered,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationSpeed {
    #[default]
    Snappy,
    Smooth,
    Relaxed,
}

impl AnimationSpeed {
    pub fn multiplier(self) -> f32 {
        match self {
            Self::Snappy => 1.0,
            Self::Smooth => 1.6,
            Self::Relaxed => 2.4,
        }
    }
}

/// Per-folder and per-app exclusions where LynxMenu falls back to the native Windows menu.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum FontPreference {
    /// Language-aware default (with Windows system UI fallback).
    #[default]
    Default,
    /// Previous Windows 11 system UI default (`Segoe UI Variable` -> `Segoe UI`).
    SystemUi,
    /// User-selected installed system font family.
    System { family: String },
    /// Custom font loaded from a `.ttf`, `.otf`, or `.ttc` file on disk.
    File {
        path: String,
        #[serde(default)]
        family: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExclusionRules {
    pub paths: Vec<String>,
    pub processes: Vec<String>,
}

/// Partial values read from legacy `HKCU\Software\LynxMenu` DWORDs during first-run migration.
#[derive(Clone, Debug, Default)]
pub struct LegacyRegistryPrefs {
    pub theme: Option<ThemePreference>,
    pub adapt_accent: Option<bool>,
    pub menu_density: Option<MenuDensity>,
    pub taskbar_menus: Option<bool>,
    pub auto_startup: Option<bool>,
    pub start_in_tray: Option<bool>,
    pub close_to_tray: Option<bool>,
    pub debug_logging: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyPathFormat {
    #[default]
    Quoted,
    Unquoted,
    ForwardSlashes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarPreviewLayout {
    /// Cards when few windows are open, switching to a compact vertical list above 6 windows.
    #[default]
    Auto,
    Cards,
    List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarPreviewSize {
    /// Exact Windows 11 taskbar thumbnail box (`200 × 120` max, `112` min width).
    #[default]
    #[serde(alias = "compact")]
    WindowsDefault,
    Medium,
    Large,
    ExtraLarge,
}

impl TaskbarPreviewSize {
    /// `(min_width, max_width, max_height)` thumbnail bounds in logical px.
    pub const fn thumb_bounds(self) -> (f32, f32, f32) {
        match self {
            Self::WindowsDefault => (112.0, 200.0, 120.0),
            Self::Medium => (160.0, 276.0, 160.0),
            Self::Large => (200.0, 344.0, 200.0),
            Self::ExtraLarge => (240.0, 420.0, 244.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarPreviewDelay {
    Fast,
    #[default]
    Normal,
    Slow,
}

impl TaskbarPreviewDelay {
    pub const fn millis(self) -> u64 {
        match self {
            Self::Fast => 150,
            Self::Normal => 350,
            Self::Slow => 600,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectMenuStyle {
    #[default]
    Submenu,
    Inline,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoToCustomKind {
    #[default]
    Folder,
    File,
    Link,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GoToCustomItem {
    pub path: String,
    pub label: String,
    pub group: String,
    pub kind: GoToCustomKind,
}

impl GoToCustomItem {
    pub fn display_label(&self) -> String {
        let custom = self.label.trim();
        if !custom.is_empty() {
            return custom.to_string();
        }
        let raw = self.path.trim().trim_end_matches(['\\', '/']);
        if raw.is_empty() {
            return String::new();
        }
        if matches!(self.kind, GoToCustomKind::Link) {
            return raw
                .strip_prefix("https://")
                .or_else(|| raw.strip_prefix("http://"))
                .or_else(|| raw.strip_prefix("ms-settings:"))
                .or_else(|| raw.strip_prefix("shell:"))
                .unwrap_or(raw)
                .to_string();
        }
        // Drive roots like "C:" after trimming trailing slash.
        if raw.len() == 2 && raw.as_bytes()[1] == b':' {
            return format!("{raw}\\");
        }
        Path::new(raw)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| raw.to_string())
    }

    pub fn normalized_key(path: &str) -> String {
        let trimmed = path.trim();
        if trimmed.len() == 3 && trimmed.as_bytes()[1] == b':' {
            trimmed.to_ascii_lowercase()
        } else {
            trimmed.trim_end_matches(['\\', '/']).to_ascii_lowercase()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtraFeatures {
    pub view_toggles: bool,
    pub view_toggles_system_files: bool,
    pub view_toggles_desktop: bool,
    pub view_toggles_checkboxes: bool,
    pub copy_path_submenu: bool,
    pub copy_path_default: CopyPathFormat,
    pub copy_path_dev_formats: bool,
    pub copy_relative_path: bool,
    pub copy_file_hash: bool,
    pub copy_file_contents: bool,
    pub quick_select: bool,
    pub quick_select_style: SelectMenuStyle,
    pub quick_select_same_type: bool,
    pub quick_select_desktop: bool,
    pub file_attributes: bool,
    pub file_attributes_dates: bool,
    pub file_attributes_touch: bool,
    pub file_attributes_size: bool,
    pub folder_size: bool,
    pub folder_size_style: SelectMenuStyle,
    #[serde(default = "default_true")]
    pub folder_size_show_size: bool,
    #[serde(default = "default_true")]
    pub folder_size_show_files: bool,
    #[serde(default = "default_true")]
    pub folder_size_show_folders: bool,
    #[serde(default = "default_true")]
    pub folder_size_show_items: bool,
    pub quick_utilities: bool,
    pub util_change_ext: bool,
    pub util_new_templates: bool,
    pub util_folder_options: bool,
    pub util_take_ownership: bool,
    pub util_reg_dll: bool,
    pub util_unblock_file: bool,
    pub go_to: bool,
    pub go_to_folders: bool,
    pub go_to_settings: bool,
    pub go_to_tools: bool,
    pub go_to_explorer: bool,
    pub go_to_desktop: bool,
    pub go_to_taskbar: bool,
    pub go_to_current_window: bool,
    pub go_to_drives: bool,
    pub go_to_quick_access: bool,
    pub go_to_items: bool,
    pub go_to_pin_action: bool,
    pub go_to_show_add_current: bool,
    pub go_to_show_manage: bool,
    pub go_to_hide_missing: bool,
    pub go_to_hidden_builtins: Vec<String>,
    pub go_to_custom_items: Vec<GoToCustomItem>,
    pub taskbar_power_actions: bool,
    pub taskbar_window_actions: bool,
    pub taskbar_window_submenu: bool,
    pub taskbar_restart_explorer: bool,
    pub taskbar_restart_explorer_always: bool,
    pub taskbar_power_group: bool,
}

impl Default for ExtraFeatures {
    fn default() -> Self {
        Self {
            view_toggles: false,
            view_toggles_system_files: false,
            view_toggles_desktop: false,
            view_toggles_checkboxes: false,
            copy_path_submenu: false,
            copy_path_default: CopyPathFormat::default(),
            copy_path_dev_formats: false,
            copy_relative_path: false,
            copy_file_hash: false,
            copy_file_contents: false,
            quick_select: false,
            quick_select_style: SelectMenuStyle::default(),
            quick_select_same_type: false,
            quick_select_desktop: false,
            file_attributes: false,
            file_attributes_dates: false,
            file_attributes_touch: false,
            file_attributes_size: false,
            folder_size: false,
            folder_size_style: SelectMenuStyle::default(),
            folder_size_show_size: true,
            folder_size_show_files: true,
            folder_size_show_folders: true,
            folder_size_show_items: true,
            quick_utilities: false,
            util_change_ext: false,
            util_new_templates: false,
            util_folder_options: false,
            util_take_ownership: false,
            util_reg_dll: false,
            util_unblock_file: false,
            go_to: false,
            go_to_folders: false,
            go_to_settings: false,
            go_to_tools: false,
            go_to_explorer: false,
            go_to_desktop: false,
            go_to_taskbar: false,
            go_to_current_window: false,
            go_to_drives: false,
            go_to_quick_access: false,
            go_to_items: false,
            go_to_pin_action: false,
            go_to_show_add_current: false,
            go_to_show_manage: false,
            go_to_hide_missing: false,
            go_to_hidden_builtins: Vec::new(),
            go_to_custom_items: Vec::new(),
            taskbar_power_actions: false,
            taskbar_window_actions: false,
            taskbar_window_submenu: false,
            taskbar_restart_explorer: false,
            taskbar_restart_explorer_always: false,
            taskbar_power_group: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub language: crate::i18n::LanguagePreference,
    pub rtl_layout: bool,
    pub font: FontPreference,
    pub icon_pack: IconPack,
    pub solar_icon_style: SolarIconStyle,
    pub solar_duotone_color: SolarDuotoneColor,
    #[serde(default = "default_solar_duotone_custom_color")]
    pub solar_duotone_custom_color: [u8; 3],
    pub theme: ThemePreference,
    pub menu_theme: MenuTheme,
    pub adapt_accent: bool,
    pub adapt_accent_custom_color: Option<[u8; 3]>,
    pub window_opacity: u8,
    pub menu_opacity: u8,
    #[serde(default)]
    pub settings_content_width: SettingsContentWidth,
    pub menu_density: MenuDensity,
    pub quick_bar_icon_only: bool,
    pub hotkey_hint_style: HotkeyHintStyle,
    pub menu_animation: MenuAnimation,
    pub animation_speed: AnimationSpeed,
    pub edit_button_mode: EditButtonMode,
    pub taskbar_menus: bool,
    #[serde(default = "default_true")]
    pub taskbar_app_menus: bool,
    #[serde(default)]
    pub taskbar_hover_preview: bool,
    #[serde(default)]
    pub taskbar_preview_layout: TaskbarPreviewLayout,
    #[serde(default)]
    pub taskbar_preview_size: TaskbarPreviewSize,
    #[serde(default)]
    pub taskbar_preview_delay: TaskbarPreviewDelay,
    #[serde(default = "default_true")]
    pub taskbar_preview_media: bool,
    #[serde(default = "default_true")]
    pub taskbar_preview_pin_button: bool,
    #[serde(default = "default_true")]
    pub taskbar_preview_animate: bool,
    #[serde(default)]
    pub notification_center_menus: bool,
    #[serde(default)]
    pub edit_box_menus: bool,
    #[serde(default = "default_true")]
    pub explorer_bar_menus: bool,
    #[serde(default)]
    pub extra_features: ExtraFeatures,
    pub auto_startup: bool,
    pub start_in_tray: bool,
    pub close_to_tray: bool,
    pub debug_logging: bool,
    #[serde(default = "default_auto_check_updates")]
    pub auto_check_updates: bool,
    #[serde(default = "default_true")]
    pub auto_download_updates: bool,
    #[serde(default)]
    pub skipped_update_version: Option<String>,
    #[serde(default)]
    pub settings_window_size: Option<[u32; 2]>,
    pub active_profile: String,
    pub profiles: BTreeMap<String, MenuProfile>,
    pub exclusions: ExclusionRules,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            language: crate::i18n::LanguagePreference::System,
            rtl_layout: true,
            font: FontPreference::SystemUi,
            icon_pack: IconPack::WindowsFluent,
            solar_icon_style: SolarIconStyle::LineDuotone,
            solar_duotone_color: SolarDuotoneColor::CurrentColor,
            solar_duotone_custom_color: default_solar_duotone_custom_color(),
            theme: ThemePreference::System,
            menu_theme: MenuTheme::Windows11,
            adapt_accent: false,
            adapt_accent_custom_color: None,
            window_opacity: 84,
            menu_opacity: 65,
            settings_content_width: SettingsContentWidth::Standard,
            menu_density: MenuDensity::Standard,
            quick_bar_icon_only: false,
            hotkey_hint_style: HotkeyHintStyle::Underline,
            menu_animation: MenuAnimation::None,
            animation_speed: AnimationSpeed::Snappy,
            edit_button_mode: EditButtonMode::HoldCtrl,
            taskbar_menus: true,
            taskbar_app_menus: true,
            taskbar_hover_preview: false,
            taskbar_preview_layout: TaskbarPreviewLayout::Auto,
            taskbar_preview_size: TaskbarPreviewSize::WindowsDefault,
            taskbar_preview_delay: TaskbarPreviewDelay::Normal,
            taskbar_preview_media: true,
            taskbar_preview_pin_button: true,
            taskbar_preview_animate: true,
            notification_center_menus: false,
            edit_box_menus: true,
            explorer_bar_menus: true,
            extra_features: ExtraFeatures::default(),
            auto_startup: true,
            start_in_tray: true,
            close_to_tray: true,
            debug_logging: false,
            auto_check_updates: true,
            auto_download_updates: true,
            skipped_update_version: None,
            settings_window_size: None,
            active_profile: "default".to_string(),
            profiles: BTreeMap::new(),
            exclusions: ExclusionRules::default(),
        }
    }
}

/// Resolves the `config.json` path:
/// 1. Next to the executable if `config.json` already exists there.
/// 2. Next to the executable in release builds when running outside the registered install folder
///    (and the folder is writable), so portable/copied copies need no extra marker file.
/// 3. Otherwise `%APPDATA%\LynxMenu\config.json`.
pub fn config_path() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let appdata = std::env::var_os("APPDATA").or_else(|| std::env::var_os("LOCALAPPDATA"));
    if let Some(dir) = exe_dir.as_deref() {
        let local = dir.join("config.json");
        if local.exists() {
            return local;
        }
    }
    let auto_portable = !cfg!(debug_assertions);
    let installed_dir = auto_portable
        .then(crate::installer::ops::detect_existing_install)
        .flatten()
        .map(|e| e.install_dir);
    resolve_config_path(
        exe_dir.as_deref(),
        appdata.as_deref(),
        installed_dir.as_deref(),
        auto_portable,
    )
}

fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".lynxmenu-write-test-{}", std::process::id()));
    if std::fs::File::create(&probe).is_ok() {
        let _ = std::fs::remove_file(&probe);
        true
    } else {
        false
    }
}

pub(super) fn resolve_config_path(
    exe_dir: Option<&Path>,
    appdata: Option<&std::ffi::OsStr>,
    installed_dir: Option<&Path>,
    auto_portable: bool,
) -> PathBuf {
    if let Some(dir) = exe_dir {
        let portable = dir.join("config.json");
        if portable.exists() {
            return portable;
        }
        if auto_portable {
            let matches_installed = installed_dir.is_some_and(|inst| {
                std::fs::canonicalize(dir).ok() == std::fs::canonicalize(inst).ok()
            });
            if !matches_installed && is_dir_writable(dir) {
                return portable;
            }
        }
    }
    if let Some(appdata) = appdata {
        return PathBuf::from(appdata).join("LynxMenu").join("config.json");
    }
    exe_dir
        .map(|d| d.join("config.json"))
        .unwrap_or_else(|| PathBuf::from("config.json"))
}

impl Config {
    /// Loads `config.json`, migrating legacy HKCU settings on first run or upgrading older schemas.
    pub fn load() -> Self {
        Self::load_from_path(&config_path(), registry::read_legacy_preferences)
    }

    pub fn load_from_path(path: &Path, legacy_reader: impl FnOnce() -> LegacyRegistryPrefs) -> Self {
        if path.exists() {
            match std::fs::read_to_string(path) {
                Ok(raw) => match serde_json::from_str::<Config>(&raw) {
                    Ok(mut cfg) => {
                        if cfg.version < CURRENT_VERSION {
                            migrate_schema(&mut cfg);
                            let _ = cfg.save_to_path(path);
                        }
                        return cfg;
                    }
                    Err(_) => {
                        // Preserve hand-edited or corrupt config before falling back to defaults.
                        let backup = path.with_extension("json.bak");
                        let _ = std::fs::copy(path, backup);
                        return Self::default();
                    }
                },
                Err(_) => return Self::default(),
            }
        }

        let mut cfg = Self::default();
        apply_legacy_prefs(&mut cfg, legacy_reader());
        let _ = cfg.save_to_path(path);
        cfg
    }

    /// Atomically writes `config.json` via a `.tmp` sibling and rename.
    pub fn save(&self) -> Result<(), String> {
        self.save_to_path(&config_path())
    }

    /// Exports the current configuration to a user-chosen JSON file.
    pub fn export_to_path(&self, path: &Path) -> Result<(), String> {
        self.save_to_path(path)
    }

    /// Reads, validates, and migrates a LynxMenu settings JSON file.
    pub fn import_from_path(path: &Path) -> Result<Self, String> {
        const MAX_IMPORT_FILE_BYTES: u64 = 5 * 1024 * 1024;
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Could not read '{}': {e}", path.display()))?;
        if !meta.is_file() {
            return Err("Selected path is not a file.".to_string());
        }
        if meta.len() > MAX_IMPORT_FILE_BYTES {
            return Err("Settings file exceeds the 5 MB size limit.".to_string());
        }
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        Self::parse_import_json(&raw)
    }

    /// Parses and validates imported settings JSON before applying it over active config.
    pub fn parse_import_json(raw: &str) -> Result<Self, String> {
        const KNOWN_KEYS: &[&str] = &[
            "version",
            "language",
            "theme",
            "menu_theme",
            "icon_pack",
            "menu_density",
            "profiles",
            "extra_features",
            "taskbar_menus",
            "exclusions",
            "font",
        ];
        let value: serde_json::Value =
            serde_json::from_str(raw).map_err(|e| format!("Invalid JSON file: {e}"))?;
        let obj = value
            .as_object()
            .ok_or_else(|| "Settings file must contain a JSON object.".to_string())?;
        if !KNOWN_KEYS.iter().any(|k| obj.contains_key(*k)) {
            return Err("Selected file does not contain LynxMenu settings.".to_string());
        }
        if let Some(version) = obj.get("version") {
            let ver = version
                .as_u64()
                .ok_or_else(|| "Invalid settings file version.".to_string())?;
            if ver > u64::from(CURRENT_VERSION) {
                return Err(format!(
                    "Settings file uses a newer format (v{ver}). Update LynxMenu first."
                ));
            }
        }
        let mut cfg: Self = serde_json::from_value(value)
            .map_err(|e| format!("Invalid settings format: {e}"))?;
        migrate_schema(&mut cfg);
        if cfg.active_profile.trim().is_empty() {
            cfg.active_profile = "default".to_string();
        }
        Ok(cfg)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, format!("{json}\n"))
            .map_err(|e| format!("Failed to write temp config: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("Failed to replace {}: {e}", path.display())
        })
    }

    /// Restores user preferences to defaults while keeping profiles and exclusions intact.
    pub fn reset_preferences(&mut self) -> Result<(), String> {
        let defaults = Self::default();
        self.language = defaults.language;
        self.rtl_layout = defaults.rtl_layout;
        self.font = defaults.font;
        self.icon_pack = defaults.icon_pack;
        self.solar_icon_style = defaults.solar_icon_style;
        self.solar_duotone_color = defaults.solar_duotone_color;
        self.solar_duotone_custom_color = defaults.solar_duotone_custom_color;
        self.theme = defaults.theme;
        self.menu_theme = defaults.menu_theme;
        self.adapt_accent = defaults.adapt_accent;
        self.adapt_accent_custom_color = defaults.adapt_accent_custom_color;
        self.window_opacity = defaults.window_opacity;
        self.menu_opacity = defaults.menu_opacity;
        self.settings_content_width = defaults.settings_content_width;
        self.menu_density = defaults.menu_density;
        self.quick_bar_icon_only = defaults.quick_bar_icon_only;
        self.hotkey_hint_style = defaults.hotkey_hint_style;
        self.menu_animation = defaults.menu_animation;
        self.animation_speed = defaults.animation_speed;
        self.edit_button_mode = defaults.edit_button_mode;
        self.taskbar_menus = defaults.taskbar_menus;
        self.taskbar_app_menus = defaults.taskbar_app_menus;
        self.notification_center_menus = defaults.notification_center_menus;
        self.edit_box_menus = defaults.edit_box_menus;
        self.explorer_bar_menus = defaults.explorer_bar_menus;
        self.extra_features = defaults.extra_features;
        self.start_in_tray = defaults.start_in_tray;
        self.close_to_tray = defaults.close_to_tray;
        self.debug_logging = defaults.debug_logging;
        self.auto_check_updates = defaults.auto_check_updates;
        self.auto_download_updates = defaults.auto_download_updates;
        self.skipped_update_version = defaults.skipped_update_version;
        self.save()
    }

    pub fn active_menu_profile(&self) -> MenuProfile {
        self.profiles
            .get(&self.active_profile)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_active_menu_profile(&mut self, profile: MenuProfile) -> Result<(), String> {
        let key = if self.active_profile.is_empty() {
            "default".to_string()
        } else {
            self.active_profile.clone()
        };
        self.profiles.insert(key, profile);
        self.save()
    }
}

/// Clamps a saved Settings window size to the minimum and optional display bounds.
pub fn resolve_settings_window_size(
    saved: Option<[u32; 2]>,
    max_size: Option<[u32; 2]>,
) -> [u32; 2] {
    let [w, h] = saved.unwrap_or(DEFAULT_SETTINGS_WINDOW_SIZE);
    let [min_w, min_h] = MIN_SETTINGS_WINDOW_SIZE;
    let [max_w, max_h] = max_size
        .map(|[mw, mh]| [mw.max(min_w), mh.max(min_h)])
        .unwrap_or([u32::MAX, u32::MAX]);
    [w.clamp(min_w, max_w), h.clamp(min_h, max_h)]
}

fn apply_legacy_prefs(cfg: &mut Config, legacy: LegacyRegistryPrefs) {
    if let Some(v) = legacy.theme {
        cfg.theme = v;
    }
    if let Some(v) = legacy.adapt_accent {
        cfg.adapt_accent = v;
    }
    if let Some(v) = legacy.menu_density {
        cfg.menu_density = v;
    }
    if let Some(v) = legacy.taskbar_menus {
        cfg.taskbar_menus = v;
    }
    if let Some(v) = legacy.auto_startup {
        cfg.auto_startup = v;
    }
    if let Some(v) = legacy.start_in_tray {
        cfg.start_in_tray = v;
    }
    if let Some(v) = legacy.close_to_tray {
        cfg.close_to_tray = v;
    }
    if let Some(v) = legacy.debug_logging {
        cfg.debug_logging = v;
    }
}

fn migrate_schema(cfg: &mut Config) {
    if cfg.version == 0 {
        if cfg.active_profile.is_empty() {
            cfg.active_profile = "default".to_string();
        }
        cfg.version = 1;
    }
    cfg.window_opacity = cfg.window_opacity.min(100);
    cfg.menu_opacity = cfg.menu_opacity.min(100);
}

