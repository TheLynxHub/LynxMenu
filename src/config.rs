use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::registry;

/// Current on-disk `config.json` schema version.
pub const CURRENT_VERSION: u32 = 1;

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

    /// Transparent outer padding `(pad_x, pad_top, pad_bottom)` in logical px reserved for custom
    /// elevation shadows on transparent-canvas themes.
    pub const fn shadow_padding(self) -> Option<(f32, f32, f32)> {
        match self {
            Self::LiquidGlass => Some((20.0, 14.0, 28.0)),
            Self::SpatialUi => Some((22.0, 16.0, 34.0)),
            Self::Material3Expressive => Some((18.0, 12.0, 28.0)),
            Self::BentoGrid => Some((16.0, 10.0, 24.0)),
            Self::Minimalist => Some((12.0, 8.0, 18.0)),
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Language-aware default (Google Sans for English & Latin languages, with system fallback).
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

/// Named menu customization profile (ordering, hidden entries, and custom shortcuts).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuProfile {
    pub hidden_items: Vec<String>,
    pub item_order: Vec<String>,
    pub shortcuts: BTreeMap<String, String>,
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub version: u32,
    pub language: crate::i18n::LanguagePreference,
    pub rtl_layout: bool,
    pub font: FontPreference,
    pub icon_pack: IconPack,
    pub solar_icon_style: SolarIconStyle,
    pub theme: ThemePreference,
    pub menu_theme: MenuTheme,
    pub adapt_accent: bool,
    pub window_opacity: u8,
    pub menu_opacity: u8,
    pub menu_density: MenuDensity,
    pub hotkey_hint_style: HotkeyHintStyle,
    pub menu_animation: MenuAnimation,
    pub animation_speed: AnimationSpeed,
    pub taskbar_menus: bool,
    pub auto_startup: bool,
    pub start_in_tray: bool,
    pub close_to_tray: bool,
    pub debug_logging: bool,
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
            theme: ThemePreference::System,
            menu_theme: MenuTheme::Windows11,
            adapt_accent: false,
            window_opacity: 84,
            menu_opacity: 65,
            menu_density: MenuDensity::Standard,
            hotkey_hint_style: HotkeyHintStyle::Underline,
            menu_animation: MenuAnimation::None,
            animation_speed: AnimationSpeed::Snappy,
            taskbar_menus: true,
            auto_startup: true,
            start_in_tray: true,
            close_to_tray: true,
            debug_logging: false,
            active_profile: "default".to_string(),
            profiles: BTreeMap::new(),
            exclusions: ExclusionRules::default(),
        }
    }
}

/// Resolves the `config.json` path: portable file next to the executable if present,
/// otherwise `%APPDATA%\LynxMenu\config.json`.
pub fn config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let portable = dir.join("config.json");
        if portable.exists() {
            return portable;
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA").or_else(|| std::env::var_os("LOCALAPPDATA")) {
        return PathBuf::from(appdata).join("LynxMenu").join("config.json");
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("config.json")))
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
        self.theme = defaults.theme;
        self.menu_theme = defaults.menu_theme;
        self.adapt_accent = defaults.adapt_accent;
        self.window_opacity = defaults.window_opacity;
        self.menu_opacity = defaults.menu_opacity;
        self.menu_density = defaults.menu_density;
        self.hotkey_hint_style = defaults.hotkey_hint_style;
        self.menu_animation = defaults.menu_animation;
        self.animation_speed = defaults.animation_speed;
        self.taskbar_menus = defaults.taskbar_menus;
        self.start_in_tray = defaults.start_in_tray;
        self.close_to_tray = defaults.close_to_tray;
        self.debug_logging = defaults.debug_logging;
        self.save()
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "lynxmenu_cfg_test_{}_{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("config.json")
    }

    #[test]
    fn theme_and_density_from_reg_dword() {
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        assert_eq!(ThemePreference::from_reg_dword(0), ThemePreference::System);
        assert_eq!(ThemePreference::from_reg_dword(1), ThemePreference::Light);
        assert_eq!(ThemePreference::from_reg_dword(2), ThemePreference::Dark);
        assert_eq!(ThemePreference::from_reg_dword(99), ThemePreference::System);

        assert_eq!(MenuDensity::default(), MenuDensity::Standard);
        assert_eq!(MenuDensity::from_reg_dword(0), MenuDensity::Standard);
        assert_eq!(MenuDensity::from_reg_dword(1), MenuDensity::Compact);
        assert_eq!(MenuDensity::from_reg_dword(99), MenuDensity::Standard);
        assert!(!MenuDensity::Standard.is_compact());
        assert!(MenuDensity::Compact.is_compact());
    }

    #[test]
    fn roundtrip_save_and_load_preserves_all_fields() {
        let path = temp_config_path("roundtrip");
        let mut cfg = Config {
            theme: ThemePreference::Dark,
            menu_theme: MenuTheme::Lynx,
            icon_pack: IconPack::WindowsFluent,
            solar_icon_style: SolarIconStyle::Bold,
            adapt_accent: true,
            menu_density: MenuDensity::Compact,
            menu_animation: MenuAnimation::Windows,
            animation_speed: AnimationSpeed::Smooth,
            taskbar_menus: false,
            auto_startup: false,
            start_in_tray: false,
            close_to_tray: false,
            debug_logging: true,
            active_profile: "work".to_string(),
            ..Config::default()
        };
        cfg.exclusions.paths.push(r"C:\Temp".to_string());
        cfg.exclusions.processes.push("notepad.exe".to_string());
        let mut profile = MenuProfile::default();
        profile.hidden_items.push("Share".to_string());
        profile.item_order.push("Open".to_string());
        profile
            .shortcuts
            .insert("Copy path".to_string(), "Ctrl+Shift+C".to_string());
        cfg.profiles.insert("work".to_string(), profile);

        cfg.save_to_path(&path).expect("save config");
        let loaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
        assert_eq!(loaded, cfg);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn migrates_from_legacy_registry_when_file_missing() {
        let path = temp_config_path("legacy");
        let loaded = Config::load_from_path(&path, || LegacyRegistryPrefs {
            theme: Some(ThemePreference::Light),
            adapt_accent: Some(true),
            menu_density: Some(MenuDensity::Compact),
            taskbar_menus: Some(false),
            auto_startup: Some(false),
            start_in_tray: Some(false),
            close_to_tray: Some(false),
            debug_logging: Some(true),
        });

        assert_eq!(loaded.version, CURRENT_VERSION);
        assert_eq!(loaded.theme, ThemePreference::Light);
        assert!(loaded.adapt_accent);
        assert_eq!(loaded.menu_density, MenuDensity::Compact);
        assert!(!loaded.taskbar_menus);
        assert!(!loaded.auto_startup);
        assert!(!loaded.start_in_tray);
        assert!(!loaded.close_to_tray);
        assert!(loaded.debug_logging);
        assert!(path.exists());

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn migrates_v0_to_current_version_and_persists() {
        let path = temp_config_path("v0");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"version": 0, "theme": "dark", "active_profile": ""}"#).unwrap();

        let loaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
        assert_eq!(loaded.version, CURRENT_VERSION);
        assert_eq!(loaded.theme, ThemePreference::Dark);
        assert_eq!(loaded.active_profile, "default");

        let re_read: Config =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(re_read.version, CURRENT_VERSION);

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn corrupt_json_is_backed_up_and_falls_back_to_defaults() {
        let path = temp_config_path("corrupt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not valid json").unwrap();

        let loaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
        assert_eq!(loaded, Config::default());
        assert!(path.with_extension("json.bak").exists());

        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn font_preference_roundtrips_and_defaults_on_older_config() {
        let legacy: Config = serde_json::from_str(r#"{"version": 1}"#).unwrap();
        assert_eq!(legacy.font, FontPreference::SystemUi);
        assert_eq!(legacy.icon_pack, IconPack::WindowsFluent);
        assert_eq!(legacy.solar_icon_style, SolarIconStyle::LineDuotone);

        for pref in [
            FontPreference::Default,
            FontPreference::SystemUi,
            FontPreference::System {
                family: "Inter".into(),
            },
            FontPreference::File {
                path: r"C:\Fonts\Custom-Regular.ttf".into(),
                family: "Custom".into(),
            },
        ] {
            let mut cfg = Config::default();
            cfg.font = pref.clone();
            let raw = serde_json::to_string(&cfg).unwrap();
            let decoded: Config = serde_json::from_str(&raw).unwrap();
            assert_eq!(decoded.font, pref);
        }
    }
}
