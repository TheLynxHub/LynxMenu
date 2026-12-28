use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use lynxmenu_protocol::{MenuEntry, tidy_entries};
use serde::{Deserialize, Serialize};

use crate::registry;

/// Current on-disk `config.json` schema version.
pub const CURRENT_VERSION: u32 = 1;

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

/// User-created submenu folder inside a menu profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSubmenu {
    pub label: String,
    /// Normalized parent submenu path (`""` for the root context menu).
    pub parent: String,
}

/// Optional separator attached to a menu item or submenu (dropped when the item is hidden/pruned).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeparatorPlacement {
    Before,
    After,
    Both,
}

/// How the Edit menu button is exposed on normal (non-editing) context menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditButtonMode {
    /// Compact floating pill shown over the bottom corner only while holding Ctrl.
    #[default]
    HoldCtrl,
    /// Always show the Edit menu row at the bottom of the root menu.
    Always,
    /// Never show an Edit button; press Ctrl+E to enter Edit mode.
    HotkeyOnly,
    /// Disable Edit button and Ctrl+E completely.
    Disabled,
}

/// Named menu customization profile (ordering, moved items, custom submenus, hidden entries, renames, and shortcuts).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuProfile {
    pub hidden_items: Vec<String>,
    pub item_order: Vec<String>,
    /// Per-context root item order (e.g. `"drive"`, `"desktop_bg"`, `"folder_bg"`, `"virtual_bg"`, `"file"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub context_orders: BTreeMap<String, Vec<String>>,
    pub submenu_orders: BTreeMap<String, Vec<String>>,
    /// Maps normalized item/submenu label -> target menu path (`""` = root, `"view"` = submenu).
    pub item_moves: BTreeMap<String, String>,
    /// User-created submenus for organizing items.
    pub custom_submenus: Vec<CustomSubmenu>,
    /// Maps normalized original item/submenu label -> custom display label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_renames: BTreeMap<String, String>,
    /// Maps normalized item/submenu key -> attached separator placement (`before` / `after` / `both`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_separators: BTreeMap<String, SeparatorPlacement>,
    pub shortcuts: BTreeMap<String, String>,
    /// Third-party shell extension CLSIDs blocked before COM instantiation in `--shell-host`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_extensions: Vec<String>,
}

impl MenuProfile {
    pub fn has_layout_customizations(&self) -> bool {
        !self.hidden_items.is_empty()
            || !self.item_order.is_empty()
            || !self.context_orders.is_empty()
            || !self.submenu_orders.is_empty()
            || !self.item_moves.is_empty()
            || !self.custom_submenus.is_empty()
            || !self.item_renames.is_empty()
            || !self.item_separators.is_empty()
    }

    pub fn clear_layout(&mut self) {
        self.hidden_items.clear();
        self.item_order.clear();
        self.context_orders.clear();
        self.submenu_orders.clear();
        self.item_moves.clear();
        self.custom_submenus.clear();
        self.item_renames.clear();
        self.item_separators.clear();
    }

    pub fn root_order(&self, context: &str) -> &[String] {
        if !context.is_empty()
            && let Some(order) = self.context_orders.get(context)
        {
            return order.as_slice();
        }
        self.item_order.as_slice()
    }

    pub fn save_root_order(&mut self, context: &str, menu_keys: &[String]) {
        if context.is_empty() {
            self.item_order = merge_item_order(&self.item_order, menu_keys);
        } else {
            let existing = self
                .context_orders
                .get(context)
                .map_or(&[] as &[String], Vec::as_slice);
            let merged = merge_item_order(existing, menu_keys);
            self.context_orders.insert(context.to_string(), merged);
        }
    }

    pub fn is_item_hidden(&self, label: &str) -> bool {
        let key = normalize_item_key(label);
        !key.is_empty()
            && self
                .hidden_items
                .iter()
                .any(|h| normalize_item_key(h) == key)
    }

    /// Toggles visibility of a menu entry by label. Returns `true` if the item is now hidden.
    pub fn toggle_hidden_item(&mut self, label: &str) -> bool {
        let key = normalize_item_key(label);
        if key.is_empty() {
            return false;
        }
        let before = self.hidden_items.len();
        self.hidden_items.retain(|h| normalize_item_key(h) != key);
        if self.hidden_items.len() == before {
            self.hidden_items.push(key);
            true
        } else {
            false
        }
    }

    pub fn is_custom_submenu(&self, parent_path: &str, label: &str) -> bool {
        let p = normalize_item_key(parent_path);
        let l = normalize_item_key(label);
        self.custom_submenus
            .iter()
            .any(|s| normalize_item_key(&s.parent) == p && normalize_item_key(&s.label) == l)
    }

    pub fn display_label<'a>(&'a self, label: &'a str) -> &'a str {
        display_label_from(&self.item_renames, label)
    }

    /// Sets or clears a custom display label for `orig_label`. Returns `true` if changed.
    pub fn set_item_rename(&mut self, orig_label: &str, new_label: &str) -> bool {
        let key = normalize_item_key(orig_label);
        if key.is_empty() {
            return false;
        }
        let trimmed = new_label.trim();
        if trimmed.is_empty() || trimmed == orig_label.trim() {
            self.item_renames.remove(&key).is_some()
        } else {
            let prev = self.item_renames.insert(key, trimmed.to_string());
            prev.as_deref() != Some(trimmed)
        }
    }
    /// Returns the attached separator placement for `label`, if any.
    #[cfg(test)]
    pub fn separator_for(&self, label: &str) -> Option<SeparatorPlacement> {
        separator_for_map(&self.item_separators, label)
    }

    /// Sets or clears an item-attached separator for `label`. Returns `true` if changed.
    #[cfg(test)]
    pub fn set_item_separator(
        &mut self,
        label: &str,
        placement: Option<SeparatorPlacement>,
    ) -> bool {
        let key = normalize_item_key(label);
        if key.is_empty() {
            return false;
        }
        match placement {
            Some(p) => self.item_separators.insert(key, p) != Some(p),
            None => self.item_separators.remove(&key).is_some(),
        }
    }
}

fn separator_for_map(
    separators: &BTreeMap<String, SeparatorPlacement>,
    label: &str,
) -> Option<SeparatorPlacement> {
    if separators.is_empty() {
        return None;
    }
    let key = normalize_item_key(label);
    if let Some(&p) = separators.get(&key) {
        return Some(p);
    }
    let raw = label.trim().to_lowercase();
    if raw != key {
        return separators.get(&raw).copied();
    }
    None
}

fn apply_item_separators(
    entries: Vec<MenuEntry>,
    separators: &BTreeMap<String, SeparatorPlacement>,
) -> Vec<MenuEntry> {
    if separators.is_empty() {
        return entries;
    }
    let mut out = Vec::with_capacity(entries.len() * 2);
    for entry in entries {
        let placement = match &entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                separator_for_map(separators, label)
            }
            MenuEntry::Separator => None,
        };
        if matches!(
            placement,
            Some(SeparatorPlacement::Before | SeparatorPlacement::Both)
        ) {
            out.push(MenuEntry::Separator);
        }
        out.push(entry);
        if matches!(
            placement,
            Some(SeparatorPlacement::After | SeparatorPlacement::Both)
        ) {
            out.push(MenuEntry::Separator);
        }
    }
    tidy_entries(out)
}

fn has_empty_submenu(entries: &[MenuEntry]) -> bool {
    entries.iter().any(|entry| match entry {
        MenuEntry::Submenu { children, .. } => {
            children.iter().all(|c| matches!(c, MenuEntry::Separator))
                || has_empty_submenu(children)
        }
        _ => false,
    })
}

fn prune_empty_submenus(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            } => {
                let pruned = prune_empty_submenus(children);
                if pruned.is_empty() {
                    continue;
                }
                out.push(MenuEntry::Submenu {
                    label,
                    disabled,
                    children: pruned,
                    icon,
                    mnemonic,
                });
            }
            other => out.push(other),
        }
    }
    tidy_entries(out)
}

/// Resolves an item's display label from a rename map without allocating when empty.
pub fn display_label_from<'a>(renames: &'a BTreeMap<String, String>, label: &'a str) -> &'a str {
    if renames.is_empty() {
        return label;
    }
    let key = normalize_item_key(label);
    if let Some(renamed) = renames.get(&key) {
        return renamed.as_str();
    }
    let raw = label.trim().to_lowercase();
    if raw != key
        && let Some(renamed) = renames.get(&raw)
    {
        return renamed.as_str();
    }
    label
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
    pub menu_density: MenuDensity,
    pub quick_bar_icon_only: bool,
    pub hotkey_hint_style: HotkeyHintStyle,
    pub menu_animation: MenuAnimation,
    pub animation_speed: AnimationSpeed,
    pub edit_button_mode: EditButtonMode,
    pub taskbar_menus: bool,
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
            menu_density: MenuDensity::Standard,
            quick_bar_icon_only: false,
            hotkey_hint_style: HotkeyHintStyle::Underline,
            menu_animation: MenuAnimation::None,
            animation_speed: AnimationSpeed::Snappy,
            edit_button_mode: EditButtonMode::HoldCtrl,
            taskbar_menus: true,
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

fn resolve_config_path(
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
        self.menu_density = defaults.menu_density;
        self.quick_bar_icon_only = defaults.quick_bar_icon_only;
        self.hotkey_hint_style = defaults.hotkey_hint_style;
        self.menu_animation = defaults.menu_animation;
        self.animation_speed = defaults.animation_speed;
        self.edit_button_mode = defaults.edit_button_mode;
        self.taskbar_menus = defaults.taskbar_menus;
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

/// Canonical comparison key for matching menu entries across sessions, file types, and Windows locales.
pub fn normalize_item_key(label: &str) -> String {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(canon) = crate::mui::canonical_key(trimmed) {
        return canon.to_owned();
    }
    if let Some(canon) = crate::i18n::canonical_menu_key(trimmed) {
        return canon.to_owned();
    }
    trimmed.to_lowercase()
}

/// Joins a parent submenu path (`""` for root) and a child label into a normalized path key.
pub fn join_menu_path(parent: &str, label: &str) -> String {
    let p = parent.trim();
    let c = normalize_item_key(label);
    if p.is_empty() {
        c
    } else if c.is_empty() {
        p.to_string()
    } else {
        format!("{p} > {c}")
    }
}

/// Returns true if `target_path` equals `submenu_path` or sits inside it.
pub fn is_same_or_descendant_path(submenu_path: &str, target_path: &str) -> bool {
    let s = submenu_path.trim();
    let t = target_path.trim();
    if s.is_empty() {
        return false;
    }
    t == s || t.starts_with(&format!("{s} > "))
}

/// Checks whether a normalized item key can safely move into `target_path` without cycles.
pub fn can_move_item(item_path: Option<&str>, target_path: &str) -> bool {
    match item_path {
        Some(sub_path) => !is_same_or_descendant_path(sub_path, target_path),
        None => true,
    }
}

/// Splits a normalized menu path into `(parent_path, label_key)`.
fn split_menu_path(path: &str) -> (&str, &str) {
    match path.rsplit_once(" > ") {
        Some((parent, leaf)) => (parent, leaf),
        None => ("", path),
    }
}

/// Returns the target path for a moved entry at `item_path` with normalized label `label_key`.
/// Exact path-qualified keys (`"parent > label"`) take precedence over legacy unqualified keys
/// (`"label"`). Legacy unqualified keys skip `"open with"` so moving an app submenu never pulls
/// its same-named `Open with` twin.
pub fn item_move_target<'a>(
    item_moves: &'a BTreeMap<String, String>,
    item_path: &str,
    label_key: &str,
) -> Option<&'a str> {
    if let Some(dest) = item_moves.get(item_path) {
        return Some(dest.trim());
    }
    if item_path != label_key && !is_same_or_descendant_path("open with", item_path) {
        return item_moves.get(label_key).map(|s| s.trim());
    }
    None
}

/// Records moving `key` from `src_parent` into `dest_path` using a path-qualified source key.
/// If an existing move already placed `key` at `src_parent`, that rule is updated (or removed
/// when returning the entry to its original parent).
pub fn record_item_move(profile: &mut MenuProfile, src_parent: &str, key: &str, dest_path: &str) {
    let src_p = normalize_item_key(src_parent);
    let dest_p = normalize_item_key(dest_path);
    let k_norm = normalize_item_key(key);
    if k_norm.is_empty() {
        return;
    }

    let existing_key = profile.item_moves.iter().find_map(|(k, dest)| {
        let (_, leaf) = split_menu_path(k);
        (leaf == k_norm && normalize_item_key(dest) == src_p).then(|| k.clone())
    });
    if let Some(orig_key) = existing_key {
        let (orig_parent, _) = split_menu_path(&orig_key);
        if orig_key.contains(" > ") && orig_parent == dest_p {
            profile.item_moves.remove(&orig_key);
        } else {
            profile.item_moves.insert(orig_key, dest_p);
        }
        return;
    }

    let src_path = join_menu_path(&src_p, &k_norm);
    if src_p == dest_p {
        profile.item_moves.remove(&src_path);
    } else {
        profile.item_moves.insert(src_path, dest_p);
    }
}

/// Replaces `old_prefix` at the start of a normalized menu path with `new_prefix`.
fn remap_path_prefix(path: &str, old_prefix: &str, new_prefix: &str) -> Option<String> {
    let p = path.trim();
    if p == old_prefix {
        Some(new_prefix.to_string())
    } else if let Some(rest) = p.strip_prefix(&format!("{old_prefix} > ")) {
        Some(if new_prefix.is_empty() {
            rest.to_string()
        } else {
            format!("{new_prefix} > {rest}")
        })
    } else {
        None
    }
}

/// Moves a custom submenu from `old_parent` into `new_parent`, remapping nested paths.
/// Returns `true` if a matching custom submenu was found and moved.
pub fn move_custom_submenu(
    profile: &mut MenuProfile,
    old_parent: &str,
    key: &str,
    new_parent: &str,
) -> bool {
    let old_p = normalize_item_key(old_parent);
    let new_p = normalize_item_key(new_parent);
    let k_norm = normalize_item_key(key);
    let Some(idx) = profile.custom_submenus.iter().position(|s| {
        normalize_item_key(&s.parent) == old_p && normalize_item_key(&s.label) == k_norm
    }) else {
        return false;
    };
    if old_p == new_p {
        return true;
    }
    let old_sub_path = join_menu_path(&old_p, &k_norm);
    if is_same_or_descendant_path(&old_sub_path, &new_p) {
        return false;
    }
    let new_sub_path = join_menu_path(&new_p, &k_norm);
    profile.custom_submenus[idx].parent = new_p.clone();
    profile.item_moves.remove(&k_norm);
    profile.item_moves.remove(&old_sub_path);

    let conflict = profile.custom_submenus.iter().enumerate().any(|(i, s)| {
        i != idx && normalize_item_key(&s.parent) == new_p && normalize_item_key(&s.label) == k_norm
    });
    if conflict {
        profile.custom_submenus.remove(idx);
    }

    for (i, sub) in profile.custom_submenus.iter_mut().enumerate() {
        if i == idx && !conflict {
            continue;
        }
        let parent_norm = normalize_item_key(&sub.parent);
        if let Some(remapped) = remap_path_prefix(&parent_norm, &old_sub_path, &new_sub_path) {
            sub.parent = remapped;
        }
    }
    for dest in profile.item_moves.values_mut() {
        let dest_norm = normalize_item_key(dest);
        if let Some(remapped) = remap_path_prefix(&dest_norm, &old_sub_path, &new_sub_path) {
            *dest = remapped;
        }
    }
    let old_orders = std::mem::take(&mut profile.submenu_orders);
    for (k, v) in old_orders {
        let k_low = normalize_item_key(&k);
        let new_k = remap_path_prefix(&k_low, &old_sub_path, &new_sub_path).unwrap_or(k);
        profile.submenu_orders.insert(new_k, v);
    }
    true
}

/// Applies the full profile layout: custom submenus, cross-menu moves, hidden items, and ordering.
/// When `include_empty_custom` is `false` (normal mode), hidden items and empty custom submenus stay hidden.
#[cfg(test)]
pub fn apply_menu_layout(
    entries: Vec<MenuEntry>,
    profile: &MenuProfile,
    include_empty_custom: bool,
) -> Vec<MenuEntry> {
    apply_menu_layout_for_context(entries, profile, "", include_empty_custom)
}

/// Applies the full profile layout using the root order scoped to `menu_context`.
pub fn apply_menu_layout_for_context(
    entries: Vec<MenuEntry>,
    profile: &MenuProfile,
    menu_context: &str,
    include_empty_custom: bool,
) -> Vec<MenuEntry> {
    if !profile.has_layout_customizations() {
        return if !include_empty_custom && has_empty_submenu(&entries) {
            prune_empty_submenus(entries)
        } else {
            entries
        };
    }

    // Track submenus matched by legacy unqualified move keys so an Item twin (e.g. Open with >
    // WinRAR) isn't pulled alongside its submenu (App extensions > WinRAR), even on non-English OS.
    let legacy_submenus: HashSet<String> = if profile.item_moves.keys().any(|k| !k.contains(" > ")) {
        fn collect_legacy_submenus(
            entries: &[MenuEntry],
            current_path: &str,
            item_moves: &BTreeMap<String, String>,
            found: &mut HashSet<String>,
        ) {
            for entry in entries {
                if let MenuEntry::Submenu {
                    label, children, ..
                } = entry
                {
                    let key = normalize_item_key(label);
                    let sub_path = join_menu_path(current_path, label);
                    if !item_moves.contains_key(&sub_path) && item_moves.contains_key(&key) {
                        found.insert(key);
                    }
                    collect_legacy_submenus(children, &sub_path, item_moves, found);
                }
            }
        }
        let mut found = HashSet::new();
        collect_legacy_submenus(&entries, "", &profile.item_moves, &mut found);
        found
    } else {
        HashSet::new()
    };

    let mut moved_buckets: HashMap<String, Vec<MenuEntry>> = HashMap::new();

    fn extract_moves(
        entries: Vec<MenuEntry>,
        current_path: &str,
        item_moves: &BTreeMap<String, String>,
        legacy_submenus: &HashSet<String>,
        moved_buckets: &mut HashMap<String, Vec<MenuEntry>>,
    ) -> Vec<MenuEntry> {
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            match entry {
                MenuEntry::Separator => out.push(MenuEntry::Separator),
                MenuEntry::Item {
                    id,
                    label,
                    shortcut,
                    disabled,
                    checked,
                    radio,
                    icon,
                    mnemonic,
                } => {
                    let key = normalize_item_key(&label);
                    let item_path = join_menu_path(current_path, &label);
                    let target = match item_moves.get(&item_path) {
                        Some(dest) => Some(dest.trim()),
                        None if !legacy_submenus.contains(&key) => {
                            item_move_target(item_moves, &item_path, &key)
                        }
                        None => None,
                    };
                    let entry_full = MenuEntry::Item {
                        id,
                        label,
                        shortcut,
                        disabled,
                        checked,
                        radio,
                        icon,
                        mnemonic,
                    };
                    if let Some(dest) = target
                        && dest != current_path
                    {
                        moved_buckets
                            .entry(dest.to_string())
                            .or_default()
                            .push(entry_full);
                    } else {
                        out.push(entry_full);
                    }
                }
                MenuEntry::Submenu {
                    label,
                    disabled,
                    children,
                    icon,
                    mnemonic,
                } => {
                    let sub_path = join_menu_path(current_path, &label);
                    let new_children = extract_moves(
                        children,
                        &sub_path,
                        item_moves,
                        legacy_submenus,
                        moved_buckets,
                    );
                    let sub_key = normalize_item_key(&label);
                    let target = item_move_target(item_moves, &sub_path, &sub_key);
                    let sub_entry = MenuEntry::Submenu {
                        label,
                        disabled,
                        children: new_children,
                        icon,
                        mnemonic,
                    };
                    if let Some(dest) = target
                        && dest != current_path
                        && can_move_item(Some(&sub_path), dest)
                    {
                        moved_buckets
                            .entry(dest.to_string())
                            .or_default()
                            .push(sub_entry);
                    } else {
                        out.push(sub_entry);
                    }
                }
            }
        }
        out
    }

    let root_entries = extract_moves(
        entries,
        "",
        &profile.item_moves,
        &legacy_submenus,
        &mut moved_buckets,
    );

    fn finalize_level(
        mut entries: Vec<MenuEntry>,
        current_path: &str,
        menu_context: &str,
        profile: &MenuProfile,
        moved_buckets: &mut HashMap<String, Vec<MenuEntry>>,
        include_empty_custom: bool,
        depth: usize,
    ) -> Vec<MenuEntry> {
        // Attach custom submenus belonging to this level if not already present.
        for custom in &profile.custom_submenus {
            let parent = custom.parent.trim();
            if normalize_item_key(parent) != current_path {
                continue;
            }
            let c_norm = normalize_item_key(&custom.label);
            if c_norm.is_empty() {
                continue;
            }
            let exists = entries.iter().any(|e| {
                matches!(e, MenuEntry::Submenu { label, .. } if normalize_item_key(label) == c_norm)
            });
            if !exists {
                entries.push(MenuEntry::Submenu {
                    label: custom.label.clone(),
                    disabled: false,
                    children: Vec::new(),
                    icon: Some(lynxmenu_protocol::MenuIcon::Named("folder".into())),
                    mnemonic: None,
                });
            }
        }

        // Attach items/submenus moved into this level (deduplicating against existing labels).
        if let Some(arrived) = moved_buckets.remove(current_path) {
            for item in arrived {
                entries.push(item);
            }
        }

        if !include_empty_custom && !profile.hidden_items.is_empty() {
            entries.retain(|entry| match entry {
                MenuEntry::Separator => true,
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    !profile.is_item_hidden(label)
                }
            });
        }

        // Recurse into submenus (bounded depth prevents any malformed-config cycles).
        if depth < 4 {
            let mut processed = Vec::with_capacity(entries.len());
            for entry in entries {
                match entry {
                    MenuEntry::Submenu {
                        label,
                        disabled,
                        children,
                        icon,
                        mnemonic,
                    } => {
                        let sub_path = join_menu_path(current_path, &label);
                        let final_children = finalize_level(
                            children,
                            &sub_path,
                            menu_context,
                            profile,
                            moved_buckets,
                            include_empty_custom,
                            depth + 1,
                        );
                        if !include_empty_custom && final_children.is_empty() {
                            continue;
                        }
                        processed.push(MenuEntry::Submenu {
                            label,
                            disabled,
                            children: final_children,
                            icon,
                            mnemonic,
                        });
                    }
                    other => processed.push(other),
                }
            }
            entries = processed;
        } else if !include_empty_custom {
            entries = prune_empty_submenus(entries);
        }

        let order: &[String] = if current_path.is_empty() {
            profile.root_order(menu_context)
        } else {
            profile
                .submenu_orders
                .get(current_path)
                .map_or(&[], Vec::as_slice)
        };
        let ordered = apply_item_order(tidy_entries(entries), order);
        apply_item_separators(ordered, &profile.item_separators)
    }

    finalize_level(
        root_entries,
        "",
        menu_context,
        profile,
        &mut moved_buckets,
        include_empty_custom,
        0,
    )
}

/// Updates ordering for keys present in `menu_keys` while keeping unseen keys from `existing`
/// in place so edits to one variant don't push unrelated items to the bottom.
pub fn merge_item_order(existing: &[String], menu_keys: &[String]) -> Vec<String> {
    let mut menu_norm = Vec::with_capacity(menu_keys.len());
    let mut menu_set = HashSet::with_capacity(menu_keys.len());
    for key in menu_keys {
        let norm = normalize_item_key(key);
        if !norm.is_empty() && menu_set.insert(norm.clone()) {
            menu_norm.push(norm);
        }
    }
    let mut existing_norm = Vec::with_capacity(existing.len());
    let mut existing_set = HashSet::with_capacity(existing.len());
    for key in existing {
        let norm = normalize_item_key(key);
        if !norm.is_empty() && existing_set.insert(norm.clone()) {
            existing_norm.push(norm);
        }
    }

    let mut out = Vec::with_capacity(existing_norm.len() + menu_norm.len());
    let mut mi = 0usize;
    for ek in existing_norm {
        if !menu_set.contains(&ek) {
            out.push(ek);
            continue;
        }
        while mi < menu_norm.len() && !existing_set.contains(&menu_norm[mi]) {
            out.push(menu_norm[mi].clone());
            mi += 1;
        }
        if mi < menu_norm.len() {
            out.push(menu_norm[mi].clone());
            mi += 1;
        }
    }
    while mi < menu_norm.len() {
        out.push(menu_norm[mi].clone());
        mi += 1;
    }
    out
}

/// Applies saved `item_order` to a menu while preserving clean group separators and keeping
/// unmatched items in their original slots.
pub fn apply_item_order(entries: Vec<MenuEntry>, order: &[String]) -> Vec<MenuEntry> {
    if order.is_empty() {
        return entries;
    }
    let mut rank: HashMap<String, usize> = HashMap::with_capacity(order.len());
    for (i, key) in order.iter().enumerate() {
        let norm = normalize_item_key(key);
        if !norm.is_empty() {
            rank.entry(norm).or_insert(i);
        }
    }

    let mut slots: Vec<(bool, Option<MenuEntry>)> = Vec::with_capacity(entries.len());
    let mut matched_slots: Vec<usize> = Vec::new();
    let mut matched_items: Vec<(usize, usize, bool, MenuEntry)> = Vec::new();
    let mut had_sep_before = false;
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                had_sep_before = true;
            }
            item => {
                let key = match &item {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        normalize_item_key(label)
                    }
                    MenuEntry::Separator => unreachable!(),
                };
                let slot_idx = slots.len();
                if let Some(&r) = rank.get(&key) {
                    matched_slots.push(slot_idx);
                    matched_items.push((r, slot_idx, had_sep_before, item));
                    slots.push((false, None));
                } else {
                    slots.push((had_sep_before, Some(item)));
                }
                had_sep_before = false;
            }
        }
    }

    // Require at least two matching items so an unrelated menu sharing one generic label
    // (such as "Properties") never gets scrambled by another context's saved order.
    if matched_items.len() < 2 {
        for (_, slot_idx, sep, item) in matched_items {
            slots[slot_idx] = (sep, Some(item));
        }
    } else {
        matched_items.sort_by_key(|(r, orig_idx, _, _)| (*r, *orig_idx));
        for (slot_idx, (_, _, sep, item)) in matched_slots.into_iter().zip(matched_items) {
            slots[slot_idx] = (sep, Some(item));
        }
    }

    let mut out = Vec::with_capacity(slots.len() * 2);
    for (sep, item) in slots {
        let Some(item) = item else { continue };
        if sep && !out.is_empty() {
            out.push(MenuEntry::Separator);
        }
        out.push(item);
    }
    tidy_entries(out)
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

/// Opens a native Windows Save dialog for exporting LynxMenu settings as JSON.
/// Call from a background thread so the GPUI event loop stays responsive.
pub fn pick_settings_save_dialog(
    owner_hwnd_raw: isize,
    title: &str,
    filter_json_label: &str,
    filter_all_label: &str,
) -> Option<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
        FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(
                FOS_OVERWRITEPROMPT | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR,
            )?;
            dialog.SetTitle(&HSTRING::from(title))?;
            dialog.SetDefaultExtension(&HSTRING::from("json"))?;
            dialog.SetFileName(&HSTRING::from("lynxmenu-settings.json"))?;

            let json_name = HSTRING::from(filter_json_label);
            let json_spec = HSTRING::from("*.json");
            let all_name = HSTRING::from(filter_all_label);
            let all_spec = HSTRING::from("*.*");
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(json_name.as_ptr()),
                    pszSpec: PCWSTR(json_spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(all_name.as_ptr()),
                    pszSpec: PCWSTR(all_spec.as_ptr()),
                },
            ];
            dialog.SetFileTypes(&filters)?;
            dialog.SetFileTypeIndex(1)?;

            let owner = (owner_hwnd_raw != 0).then(|| HWND(owner_hwnd_raw as *mut _));
            if let Err(err) = dialog.Show(owner) {
                if err.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(err);
            }

            let item = dialog.GetResult()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?.to_string()?;
            Ok(Some(PathBuf::from(path)))
        })();

        if coinit_ok {
            CoUninitialize();
        }
        result.ok().flatten()
    }
}

/// Opens a native Windows Open dialog for importing a LynxMenu settings JSON file.
/// Call from a background thread so the GPUI event loop stays responsive.
pub fn pick_settings_open_dialog(
    owner_hwnd_raw: isize,
    title: &str,
    filter_json_label: &str,
    filter_all_label: &str,
) -> Option<PathBuf> {
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST,
        FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(
                FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR,
            )?;
            dialog.SetTitle(&HSTRING::from(title))?;

            let json_name = HSTRING::from(filter_json_label);
            let json_spec = HSTRING::from("*.json");
            let all_name = HSTRING::from(filter_all_label);
            let all_spec = HSTRING::from("*.*");
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(json_name.as_ptr()),
                    pszSpec: PCWSTR(json_spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(all_name.as_ptr()),
                    pszSpec: PCWSTR(all_spec.as_ptr()),
                },
            ];
            dialog.SetFileTypes(&filters)?;
            dialog.SetFileTypeIndex(1)?;

            let owner = (owner_hwnd_raw != 0).then(|| HWND(owner_hwnd_raw as *mut _));
            if let Err(err) = dialog.Show(owner) {
                if err.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(err);
            }

            let item = dialog.GetResult()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?.to_string()?;
            Ok(Some(PathBuf::from(path)))
        })();

        if coinit_ok {
            CoUninitialize();
        }
        result.ok().flatten()
    }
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

        assert!(MenuTheme::Windows11.supports_menu_opacity());
        assert!(MenuTheme::Lynx.supports_menu_opacity());
        assert!(MenuTheme::LiquidGlass.supports_menu_opacity());
        assert!(MenuTheme::SpatialUi.supports_menu_opacity());
        assert!(!MenuTheme::BentoGrid.supports_menu_opacity());
        assert!(!MenuTheme::Material3Expressive.supports_menu_opacity());
        assert!(!MenuTheme::Minimalist.supports_menu_opacity());
        assert!(!MenuTheme::TerminalMono.supports_menu_opacity());
    }

    #[test]
    fn roundtrip_save_and_load_preserves_all_fields() {
        let path = temp_config_path("roundtrip");
        let mut cfg = Config {
            theme: ThemePreference::Dark,
            menu_theme: MenuTheme::Lynx,
            icon_pack: IconPack::WindowsFluent,
            solar_icon_style: SolarIconStyle::Bold,
            solar_duotone_color: SolarDuotoneColor::Custom,
            solar_duotone_custom_color: [0xFF, 0x5F, 0x00],
            adapt_accent: true,
            adapt_accent_custom_color: Some([0xAA, 0x00, 0xFF]),
            menu_density: MenuDensity::Compact,
            menu_animation: MenuAnimation::Windows,
            animation_speed: AnimationSpeed::Smooth,
            taskbar_menus: false,
            notification_center_menus: true,
            edit_box_menus: false,
            extra_features: ExtraFeatures {
                view_toggles: true,
                view_toggles_system_files: true,
                view_toggles_desktop: true,
                view_toggles_checkboxes: true,
                copy_path_submenu: true,
                copy_path_default: CopyPathFormat::ForwardSlashes,
                copy_path_dev_formats: true,
                copy_relative_path: true,
                copy_file_hash: true,
                copy_file_contents: true,
                quick_select: true,
                quick_select_style: SelectMenuStyle::Inline,
                quick_select_same_type: true,
                quick_select_desktop: true,
                file_attributes: true,
                file_attributes_dates: true,
                file_attributes_touch: true,
                file_attributes_size: true,
                folder_size: true,
                folder_size_style: SelectMenuStyle::Submenu,
                folder_size_show_size: true,
                folder_size_show_files: true,
                folder_size_show_folders: true,
                folder_size_show_items: true,
                quick_utilities: true,
                util_change_ext: true,
                util_new_templates: true,
                util_folder_options: true,
                util_take_ownership: true,
                util_reg_dll: true,
                util_unblock_file: true,
                go_to: true,
                go_to_folders: true,
                go_to_settings: true,
                go_to_tools: true,
                go_to_explorer: true,
                go_to_desktop: true,
                go_to_taskbar: true,
                go_to_current_window: true,
                go_to_drives: true,
                go_to_quick_access: true,
                go_to_items: true,
                go_to_pin_action: true,
                go_to_show_add_current: true,
                go_to_show_manage: true,
                go_to_hide_missing: true,
                go_to_hidden_builtins: vec!["startup".into()],
                go_to_custom_items: vec![GoToCustomItem {
                    path: r"C:\Projects".into(),
                    label: "Projects".into(),
                    group: "Work".into(),
                    kind: GoToCustomKind::Folder,
                }],
                taskbar_power_actions: true,
                taskbar_window_actions: true,
                taskbar_window_submenu: true,
                taskbar_restart_explorer: true,
                taskbar_restart_explorer_always: true,
                taskbar_power_group: true,
            },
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
            .context_orders
            .insert("drive".to_string(), vec!["open".into(), "properties".into()]);
        profile
            .submenu_orders
            .insert("view".to_string(), vec!["details".into(), "list".into()]);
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
        assert!(!loaded.notification_center_menus);
        assert!(loaded.edit_box_menus);
        assert!(!loaded.extra_features.view_toggles);
        assert!(!loaded.extra_features.view_toggles_system_files);
        assert!(!loaded.extra_features.view_toggles_desktop);
        assert!(!loaded.extra_features.view_toggles_checkboxes);
        assert!(!loaded.extra_features.copy_path_submenu);
        assert_eq!(loaded.extra_features.copy_path_default, CopyPathFormat::Quoted);
        assert!(!loaded.extra_features.copy_path_dev_formats);
        assert!(!loaded.extra_features.copy_relative_path);
        assert!(!loaded.extra_features.copy_file_hash);
        assert!(!loaded.extra_features.copy_file_contents);
        assert!(!loaded.extra_features.folder_size);
        assert_eq!(loaded.extra_features.folder_size_style, SelectMenuStyle::Submenu);
        assert!(loaded.extra_features.folder_size_show_size);
        assert!(loaded.extra_features.folder_size_show_files);
        assert!(loaded.extra_features.folder_size_show_folders);
        assert!(loaded.extra_features.folder_size_show_items);
        assert!(!loaded.extra_features.quick_select);
        assert_eq!(loaded.extra_features.quick_select_style, SelectMenuStyle::Submenu);
        assert!(!loaded.extra_features.quick_select_same_type);
        assert!(!loaded.extra_features.quick_select_desktop);
        assert!(!loaded.extra_features.go_to);
        assert!(!loaded.extra_features.go_to_folders);
        assert!(!loaded.extra_features.go_to_settings);
        assert!(!loaded.extra_features.go_to_tools);
        assert!(!loaded.extra_features.go_to_explorer);
        assert!(!loaded.extra_features.go_to_desktop);
        assert!(!loaded.extra_features.go_to_taskbar);
        assert!(!loaded.extra_features.go_to_current_window);
        assert!(!loaded.extra_features.taskbar_power_actions);
        assert!(!loaded.extra_features.taskbar_window_actions);
        assert!(!loaded.extra_features.taskbar_window_submenu);
        assert!(!loaded.extra_features.taskbar_restart_explorer);
        assert!(!loaded.extra_features.taskbar_restart_explorer_always);
        assert!(!loaded.extra_features.taskbar_power_group);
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
        assert_eq!(legacy.solar_duotone_color, SolarDuotoneColor::CurrentColor);
        assert_eq!(
            legacy.solar_duotone_custom_color,
            crate::ui_tweaks::LYNX_BLUE_RGB
        );
        assert_eq!(legacy.adapt_accent_custom_color, None);
        assert_eq!(legacy.edit_button_mode, EditButtonMode::HoldCtrl);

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

    #[test]
    fn item_order_reorders_preserves_separators_and_keeps_new_items_last() {
        fn item(id: u32, label: &str) -> MenuEntry {
            MenuEntry::Item {
                id,
                label: label.into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }
        }
        fn labels(entries: &[MenuEntry]) -> Vec<&str> {
            entries
                .iter()
                .map(|e| match e {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        label.as_str()
                    }
                    MenuEntry::Separator => "---",
                })
                .collect()
        }

        let raw = vec![
            item(1, "Open"),
            item(2, "Edit"),
            MenuEntry::Separator,
            item(3, "Copy"),
            item(4, "Properties"),
        ];

        // Single match must not scramble an unrelated menu.
        let one_match = apply_item_order(raw.clone(), &["properties".into()]);
        assert_eq!(labels(&one_match), vec!["Open", "Edit", "---", "Copy", "Properties"]);

        // Reorder Properties to top, keep new item ("Extra") after ordered ones.
        let mut with_extra = raw.clone();
        with_extra.push(item(5, "Extra"));
        let ordered = apply_item_order(
            with_extra,
            &["properties".into(), "edit".into(), "open".into(), "copy".into()],
        );
        assert_eq!(labels(&ordered), vec!["Properties", "Edit", "Open", "---", "Copy", "Extra"]);

        // Merging preserves unseen keys in place without pulling later keys ahead of them.
        let merged = merge_item_order(
            &["view".into(), "copy".into(), "refresh".into()],
            &["Properties".into(), "Copy".into()],
        );
        assert_eq!(merged, vec!["view", "properties", "copy", "refresh"]);

        // Reordering a drive menu must NOT push unmatched background items to the bottom
        // even under a shared/legacy order, and per-context orders isolate menus completely.
        let empty_space = vec![
            item(10, "View"),
            item(11, "Sort by"),
            item(12, "Group by"),
            item(13, "Refresh"),
            MenuEntry::Separator,
            item(14, "Open in Terminal"),
            item(15, "App extensions"),
            MenuEntry::Separator,
            item(16, "Properties"),
            item(17, "Show more options"),
        ];
        let drive_order: Vec<String> = [
            "pin to quick access",
            "open",
            "open in terminal",
            "app extensions",
            "properties",
            "show more options",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let after_legacy = apply_item_order(empty_space.clone(), &drive_order);
        assert_eq!(
            labels(&after_legacy),
            vec![
                "View",
                "Sort by",
                "Group by",
                "Refresh",
                "---",
                "Open in Terminal",
                "App extensions",
                "---",
                "Properties",
                "Show more options",
            ]
        );

        // Moving Properties to the very top of a Drive menu must not affect This PC empty space.
        let mut profile = MenuProfile::default();
        profile.save_root_order(
            "drive",
            &[
                "properties".into(),
                "open".into(),
                "open in terminal".into(),
                "app extensions".into(),
                "show more options".into(),
            ],
        );
        let empty_after_drive =
            apply_menu_layout_for_context(empty_space.clone(), &profile, "virtual_bg", false);
        assert_eq!(labels(&empty_after_drive), labels(&empty_space));

        // While the Drive menu itself DOES apply its saved order.
        let drive_raw = vec![
            item(20, "Open"),
            item(21, "Open in Terminal"),
            item(22, "App extensions"),
            item(23, "Properties"),
            item(24, "Show more options"),
        ];
        let drive_after = apply_menu_layout_for_context(drive_raw, &profile, "drive", false);
        assert_eq!(
            labels(&drive_after),
            vec![
                "Properties",
                "Open",
                "Open in Terminal",
                "App extensions",
                "Show more options",
            ]
        );

        // Editing Desktop after Drive keeps both contexts completely independent, and editing
        // one file variant (.txt) keeps extra items from another (.png) in their original slots.
        profile.save_root_order(
            "desktop_bg",
            &[
                "refresh".into(),
                "view".into(),
                "sort by".into(),
                "properties".into(),
                "show more options".into(),
            ],
        );
        let drive_still = apply_menu_layout_for_context(
            vec![
                item(20, "Open"),
                item(21, "Open in Terminal"),
                item(22, "App extensions"),
                item(23, "Properties"),
                item(24, "Show more options"),
            ],
            &profile,
            "drive",
            false,
        );
        assert_eq!(
            labels(&drive_still),
            vec![
                "Properties",
                "Open",
                "Open in Terminal",
                "App extensions",
                "Show more options",
            ]
        );

        profile.save_root_order(
            "file",
            &[
                "open with".into(),
                "open".into(),
                "properties".into(),
                "show more options".into(),
            ],
        );
        let png_menu = vec![
            item(30, "Open"),
            item(31, "Set as desktop background"),
            item(32, "Rotate right"),
            MenuEntry::Separator,
            item(33, "Open with"),
            item(34, "Properties"),
            item(35, "Show more options"),
        ];
        let png_after = apply_menu_layout_for_context(png_menu, &profile, "file", false);
        assert_eq!(
            labels(&png_after),
            vec![
                "Open with",
                "Set as desktop background",
                "Rotate right",
                "Open",
                "Properties",
                "Show more options",
            ]
        );
    }

    #[test]
    fn menu_layout_moves_items_across_menus_and_creates_custom_submenus() {
        fn item(id: u32, label: &str) -> MenuEntry {
            MenuEntry::Item {
                id,
                label: label.into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }
        }
        let raw = vec![
            item(1, "Open"),
            MenuEntry::Submenu {
                label: "App extensions".into(),
                disabled: false,
                children: vec![item(10, "7-Zip"), item(11, "VS Code")],
                icon: None,
                mnemonic: None,
            },
            item(2, "Properties"),
        ];

        let mut profile = MenuProfile::default();
        // Move "7-Zip" from submenu -> root, "Properties" from root -> new custom submenu "Tools",
        // and create an empty custom submenu "Empty".
        profile.item_moves.insert("7-zip".into(), "".into());
        profile
            .item_moves
            .insert("properties".into(), "tools".into());
        profile.custom_submenus.push(CustomSubmenu {
            label: "Tools".into(),
            parent: "".into(),
        });
        profile.custom_submenus.push(CustomSubmenu {
            label: "Empty".into(),
            parent: "".into(),
        });

        let normal = apply_menu_layout(raw.clone(), &profile, false);
        let root_labels: Vec<&str> = normal
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    Some(label.as_str())
                }
                MenuEntry::Separator => None,
            })
            .collect();
        // "Empty" hidden in normal mode; "7-Zip" promoted to root; "Properties" moved into "Tools".
        assert!(root_labels.contains(&"7-Zip"));
        assert!(root_labels.contains(&"Tools"));
        assert!(!root_labels.contains(&"Properties"));
        assert!(!root_labels.contains(&"Empty"));

        let tools = normal.iter().find_map(|e| match e {
            MenuEntry::Submenu {
                label, children, ..
            } if label == "Tools" => Some(children),
            _ => None,
        });
        assert!(matches!(
            tools.and_then(|c| c.first()),
            Some(MenuEntry::Item { id: 2, label, .. }) if label == "Properties"
        ));

        // In edit mode, empty custom submenu is visible so items can be dragged into it.
        let editing = apply_menu_layout(raw, &profile, true);
        assert!(editing.iter().any(|e| matches!(
            e,
            MenuEntry::Submenu { label, .. } if label == "Empty"
        )));

        // Cycle check blocks moving a submenu into itself or its descendant.
        assert!(!can_move_item(Some("tools"), "tools"));
        assert!(!can_move_item(Some("tools"), "tools > inner"));
        assert!(can_move_item(Some("tools"), ""));

        // Moving a custom submenu into another submenu updates its parent and nested children.
        profile.custom_submenus.push(CustomSubmenu {
            label: "Nested".into(),
            parent: "tools".into(),
        });
        profile.item_moves.insert("open".into(), "tools > nested".into());
        profile
            .submenu_orders
            .insert("tools".into(), vec!["properties".into()]);
        assert!(!move_custom_submenu(&mut profile, "", "tools", "tools > nested"));
        assert!(move_custom_submenu(&mut profile, "", "tools", "app extensions"));
        assert!(!profile.item_moves.contains_key("tools"));
        assert_eq!(
            profile.item_moves.get("open").map(String::as_str),
            Some("app extensions > tools > nested")
        );
        assert!(
            profile
                .submenu_orders
                .contains_key("app extensions > tools")
        );
        // Return to App extensions removes the rule cleanly; moving Open with > WinRAR is separate.
        let mut p = MenuProfile::default();
        record_item_move(&mut p, "app extensions", "winrar", "");
        assert_eq!(
            p.item_moves.get("app extensions > winrar").map(String::as_str),
            Some("")
        );
        let moved_qualified = apply_menu_layout(
            vec![
                MenuEntry::Submenu {
                    label: "Open with".into(),
                    disabled: false,
                    children: vec![item(10, "WinRAR")],
                    icon: None,
                    mnemonic: None,
                },
                MenuEntry::Submenu {
                    label: "App extensions".into(),
                    disabled: false,
                    children: vec![MenuEntry::Submenu {
                        label: "WinRAR".into(),
                        disabled: false,
                        children: vec![item(20, "Extract Here")],
                        icon: None,
                        mnemonic: None,
                    }],
                    icon: None,
                    mnemonic: None,
                },
            ],
            &p,
            false,
        );
        let root_winrar: Vec<&MenuEntry> = moved_qualified
            .iter()
            .filter(|e| matches!(e, MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } if label == "WinRAR"))
            .collect();
        assert_eq!(root_winrar.len(), 1);
        assert!(matches!(root_winrar[0], MenuEntry::Submenu { label, .. } if label == "WinRAR"));
        let open_with_children = moved_qualified.iter().find_map(|e| match e {
            MenuEntry::Submenu { label, children, .. } if label == "Open with" => Some(children),
            _ => None,
        });
        assert!(matches!(
            open_with_children.and_then(|c| c.first()),
            Some(MenuEntry::Item { id: 10, label, .. }) if label == "WinRAR"
        ));

        // Legacy unqualified key ("winrar": "") also leaves Open with > WinRAR untouched.
        let mut legacy = MenuProfile::default();
        legacy.item_moves.insert("winrar".into(), "".into());
        let moved_legacy = apply_menu_layout(
            vec![
                MenuEntry::Submenu {
                    label: "Open with".into(),
                    disabled: false,
                    children: vec![item(10, "WinRAR")],
                    icon: None,
                    mnemonic: None,
                },
                MenuEntry::Submenu {
                    label: "App extensions".into(),
                    disabled: false,
                    children: vec![MenuEntry::Submenu {
                        label: "WinRAR".into(),
                        disabled: false,
                        children: vec![item(20, "Extract Here")],
                        icon: None,
                        mnemonic: None,
                    }],
                    icon: None,
                    mnemonic: None,
                },
            ],
            &legacy,
            false,
        );
        assert_eq!(
            moved_legacy
                .iter()
                .filter(|e| matches!(e, MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } if label == "WinRAR"))
                .count(),
            1
        );
        assert!(moved_legacy.iter().any(|e| matches!(
            e,
            MenuEntry::Submenu { label, children, .. }
                if label == "Open with" && children.len() == 1
        )));

        // Non-English Open with twin (Item) is also skipped when legacy key matches a Submenu.
        let moved_i18n_legacy = apply_menu_layout(
            vec![
                MenuEntry::Submenu {
                    label: "Abrir con".into(),
                    disabled: false,
                    children: vec![item(10, "WinRAR")],
                    icon: None,
                    mnemonic: None,
                },
                MenuEntry::Submenu {
                    label: "App extensions".into(),
                    disabled: false,
                    children: vec![MenuEntry::Submenu {
                        label: "WinRAR".into(),
                        disabled: false,
                        children: vec![item(20, "Extract Here")],
                        icon: None,
                        mnemonic: None,
                    }],
                    icon: None,
                    mnemonic: None,
                },
            ],
            &legacy,
            false,
        );
        assert_eq!(
            moved_i18n_legacy
                .iter()
                .filter(|e| matches!(e, MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } if label == "WinRAR"))
                .count(),
            1
        );
        assert!(moved_i18n_legacy.iter().any(|e| matches!(
            e,
            MenuEntry::Submenu { label, children, .. }
                if label == "Abrir con" && children.len() == 1
        )));

        // Moving WinRAR from root -> Tools updates its original source key; moving back removes it.
        record_item_move(&mut p, "", "winrar", "tools");
        assert_eq!(
            p.item_moves.get("app extensions > winrar").map(String::as_str),
            Some("tools")
        );
        assert!(!p.item_moves.contains_key("winrar"));
        record_item_move(&mut p, "tools", "winrar", "app extensions");
        assert!(p.item_moves.is_empty());

        let nested_after = apply_menu_layout(
            vec![MenuEntry::Submenu {
                label: "App extensions".into(),
                disabled: false,
                children: vec![item(1, "Open"), item(2, "Properties")],
                icon: None,
                mnemonic: None,
            }],
            &profile,
            true,
        );
        let MenuEntry::Submenu { children: ext, .. } = &nested_after[0] else {
            panic!("expected App extensions submenu");
        };
        assert!(ext.iter().any(|e| matches!(
            e,
            MenuEntry::Submenu { label, children, .. }
                if label == "Tools" && children.len() == 2
        )));
    }

    #[test]
    fn hidden_items_filter_entries_submenus_and_tidy_separators() {
        fn item(id: u32, label: &str) -> MenuEntry {
            MenuEntry::Item {
                id,
                label: label.into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }
        }
        fn labels(entries: &[MenuEntry]) -> Vec<&str> {
            entries
                .iter()
                .map(|e| match e {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        label.as_str()
                    }
                    MenuEntry::Separator => "---",
                })
                .collect()
        }

        let raw = vec![
            item(1, "Open"),
            MenuEntry::Separator,
            item(2, "Share"),
            MenuEntry::Separator,
            MenuEntry::Submenu {
                label: "Send to".into(),
                disabled: false,
                children: vec![item(3, "Desktop")],
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Submenu {
                label: "More".into(),
                disabled: false,
                children: vec![item(4, "Keep"), item(5, "Hide me")],
                icon: None,
                mnemonic: None,
            },
            item(6, "Properties"),
        ];

        let mut profile = MenuProfile::default();
        assert!(!profile.has_layout_customizations());
        assert!(profile.toggle_hidden_item("  SHARE "));
        assert!(profile.is_item_hidden("Share"));
        assert!(profile.has_layout_customizations());
        // Hiding the sole child empties "Send to" so normal mode drops it too.
        assert!(profile.toggle_hidden_item("Desktop"));
        assert!(profile.toggle_hidden_item("Hide me"));

        let normal = apply_menu_layout(raw.clone(), &profile, false);
        assert_eq!(labels(&normal), vec!["Open", "---", "More", "Properties"]);
        let MenuEntry::Submenu { children, .. } = &normal[2] else {
            panic!("expected More submenu");
        };
        assert_eq!(labels(children), vec!["Keep"]);

        // Edit mode keeps all hidden items and submenus visible so they can be unhidden.
        let editing = apply_menu_layout(raw.clone(), &profile, true);
        assert_eq!(
            labels(&editing),
            vec!["Open", "---", "Share", "---", "Send to", "More", "Properties"]
        );

        // Toggle off restores visibility; clear_layout clears hidden items as well.
        assert!(!profile.toggle_hidden_item("Share"));
        assert!(!profile.is_item_hidden("share"));
        profile.clear_layout();
        assert!(!profile.has_layout_customizations());
        assert_eq!(labels(&apply_menu_layout(raw, &profile, false)).len(), 7);
    }

    #[test]
    fn menu_profile_renames_items_and_clears_on_reset() {
        let mut profile = MenuProfile::default();
        assert_eq!(profile.display_label("Copy"), "Copy");
        assert!(!profile.has_layout_customizations());

        assert!(profile.set_item_rename("  Copy ", "Duplicate"));
        assert_eq!(profile.display_label("Copy"), "Duplicate");
        assert_eq!(profile.display_label("copy"), "Duplicate");
        assert_eq!(profile.display_label("Paste"), "Paste");
        assert!(profile.has_layout_customizations());

        // Repeating the same value is a no-op; casing change is allowed.
        assert!(!profile.set_item_rename("Copy", "Duplicate"));
        assert!(profile.set_item_rename("Copy", "COPY"));
        assert_eq!(profile.display_label("Copy"), "COPY");

        // Clearing or matching the original label restores the default name.
        assert!(profile.set_item_rename("Copy", "   "));
        assert_eq!(profile.display_label("Copy"), "Copy");
        assert!(!profile.has_layout_customizations());

        assert!(profile.set_item_rename("Properties", "Info"));
        assert!(profile.set_item_rename("Properties", "Properties"));
        assert_eq!(profile.display_label("Properties"), "Properties");
        assert!(!profile.has_layout_customizations());

        // Reset restores renamed labels.
        assert!(profile.set_item_rename("Delete", "Trash"));
        profile.clear_layout();
        assert_eq!(profile.display_label("Delete"), "Delete");
        assert!(!profile.has_layout_customizations());
    }

    #[test]
    fn item_attached_separators_and_empty_submenu_pruning() {
        fn item(id: u32, label: &str) -> MenuEntry {
            MenuEntry::Item {
                id,
                label: label.into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }
        }
        fn labels(entries: &[MenuEntry]) -> Vec<&str> {
            entries
                .iter()
                .map(|e| match e {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        label.as_str()
                    }
                    MenuEntry::Separator => "---",
                })
                .collect()
        }

        // Even with no profile customizations, empty/separator-only submenus (including nested)
        // are pruned in normal mode along with dangling separators.
        let raw_with_empty = vec![
            item(1, "Open"),
            MenuEntry::Separator,
            MenuEntry::Submenu {
                label: "Dead".into(),
                disabled: false,
                children: Vec::new(),
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Submenu {
                label: "Outer".into(),
                disabled: false,
                children: vec![MenuEntry::Submenu {
                    label: "SepOnly".into(),
                    disabled: false,
                    children: vec![MenuEntry::Separator],
                    icon: None,
                    mnemonic: None,
                }],
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Separator,
            item(2, "Properties"),
        ];
        let default_profile = MenuProfile::default();
        assert_eq!(
            labels(&apply_menu_layout(raw_with_empty, &default_profile, false)),
            vec!["Open", "---", "Properties"]
        );

        // Item-attached separators follow reorders/moves and vanish when the item is hidden or pruned.
        let raw = vec![
            item(1, "Open"),
            item(2, "Edit"),
            MenuEntry::Submenu {
                label: "Tools".into(),
                disabled: false,
                children: vec![item(3, "Format")],
                icon: None,
                mnemonic: None,
            },
            item(4, "Properties"),
        ];
        let mut profile = MenuProfile::default();
        assert!(profile.set_item_separator("Edit", Some(SeparatorPlacement::After)));
        assert!(profile.set_item_separator("Tools", Some(SeparatorPlacement::Both)));
        assert_eq!(profile.separator_for("edit"), Some(SeparatorPlacement::After));
        assert!(profile.has_layout_customizations());

        // Adjacent after/before collapse cleanly into a single separator.
        assert_eq!(
            labels(&apply_menu_layout(raw.clone(), &profile, false)),
            vec!["Open", "Edit", "---", "Tools", "---", "Properties"]
        );

        // Hiding the sole child prunes "Tools" and both of its attached separators.
        // Only "Edit"'s `after` separator remains between Edit and Properties.
        profile.toggle_hidden_item("Format");
        assert_eq!(
            labels(&apply_menu_layout(raw.clone(), &profile, false)),
            vec!["Open", "Edit", "---", "Properties"]
        );

        // Hiding "Edit" too removes its attached separator, leaving zero dangling dividers.
        profile.toggle_hidden_item("Edit");
        assert_eq!(
            labels(&apply_menu_layout(raw.clone(), &profile, false)),
            vec!["Open", "Properties"]
        );

        // Moving an item with `sep = before` carries its separator into the destination submenu
        // (and drops it if it becomes the sole/leading item there).
        profile.clear_layout();
        assert!(!profile.has_layout_customizations());
        profile.set_item_separator("Properties", Some(SeparatorPlacement::Before));
        profile.item_moves.insert("properties".into(), "tools".into());
        let moved = apply_menu_layout(raw, &profile, false);
        assert_eq!(labels(&moved), vec!["Open", "Edit", "Tools"]);
        let MenuEntry::Submenu { children, .. } = &moved[2] else {
            panic!("expected Tools submenu");
        };
        assert_eq!(labels(children), vec!["Format", "---", "Properties"]);
    }

    #[test]
    fn resolve_config_path_auto_detects_portable_without_marker() {
        let base = std::env::temp_dir().join(format!("lynxmenu-cfg-test-{}", std::process::id()));
        let appdata = base.join("AppData");
        let installed = base.join("InstalledApp");
        let portable_dir = base.join("PortableApp");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::create_dir_all(&portable_dir).unwrap();

        // Debug mode (auto_portable = false) without local config -> %APPDATA%\LynxMenu\config.json
        assert_eq!(
            resolve_config_path(
                Some(&portable_dir),
                Some(appdata.as_os_str()),
                Some(&installed),
                false,
            ),
            appdata.join("LynxMenu").join("config.json")
        );

        // Release mode matching the registered install folder -> %APPDATA%\LynxMenu\config.json
        assert_eq!(
            resolve_config_path(
                Some(&installed),
                Some(appdata.as_os_str()),
                Some(&installed),
                true,
            ),
            appdata.join("LynxMenu").join("config.json")
        );

        // Release mode outside the registered install folder -> local config.json (zero extra files)
        assert_eq!(
            resolve_config_path(
                Some(&portable_dir),
                Some(appdata.as_os_str()),
                Some(&installed),
                true,
            ),
            portable_dir.join("config.json")
        );

        // Existing local config.json always wins even in debug mode or installed folder
        std::fs::write(installed.join("config.json"), "{}").unwrap();
        assert_eq!(
            resolve_config_path(
                Some(&installed),
                Some(appdata.as_os_str()),
                Some(&installed),
                false,
            ),
            installed.join("config.json")
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_settings_window_size_clamps_and_round_trips() {
        assert_eq!(
            resolve_settings_window_size(None, None),
            DEFAULT_SETTINGS_WINDOW_SIZE
        );
        assert_eq!(
            resolve_settings_window_size(Some([400, 300]), Some([1920, 1080])),
            MIN_SETTINGS_WINDOW_SIZE
        );
        assert_eq!(
            resolve_settings_window_size(Some([2560, 1600]), Some([1280, 720])),
            [1280, 720]
        );
        assert_eq!(
            resolve_settings_window_size(Some([1024, 700]), Some([1280, 720])),
            [1024, 700]
        );
        assert_eq!(
            resolve_settings_window_size(Some([900, 650]), Some([600, 400])),
            MIN_SETTINGS_WINDOW_SIZE
        );

        let cfg: Config = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.settings_window_size, None);
        assert!(!cfg.quick_bar_icon_only);

        let mut cfg = Config::default();
        cfg.settings_window_size = Some([1040, 760]);
        cfg.quick_bar_icon_only = true;
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.settings_window_size, Some([1040, 760]));
        assert!(decoded.quick_bar_icon_only);
    }

    #[test]
    fn export_and_import_roundtrip_and_rejects_invalid_files() {
        let path = temp_config_path("export_import");
        let mut cfg = Config::default();
        cfg.theme = ThemePreference::Dark;
        cfg.menu_theme = MenuTheme::Lynx;
        cfg.window_opacity = 72;
        cfg.menu_opacity = 48;
        cfg.adapt_accent = true;
        cfg.adapt_accent_custom_color = Some([0x12, 0x34, 0x56]);
        cfg.exclusions.paths.push(r"C:\Temp".into());
        let mut profile = MenuProfile::default();
        profile.hidden_items.push("share".into());
        profile.item_renames.insert("copy".into(), "Duplicate".into());
        profile
            .blocked_extensions
            .push("{11111111-2222-3333-4444-555555555555}".into());
        cfg.profiles.insert("default".into(), profile);

        cfg.export_to_path(&path).unwrap();
        let imported = Config::import_from_path(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(imported, cfg);

        // Migrates version 0 and clamps opacity values.
        let migrated = Config::parse_import_json(
            r#"{"version":0,"active_profile":"","window_opacity":250,"menu_opacity":120}"#,
        )
        .unwrap();
        assert_eq!(migrated.version, CURRENT_VERSION);
        assert_eq!(migrated.active_profile, "default");
        assert_eq!(migrated.window_opacity, 100);
        assert_eq!(migrated.menu_opacity, 100);

        // Rejects empty/unrelated JSON, arrays, invalid versions, and wrong field types.
        assert!(Config::parse_import_json("{}").is_err());
        assert!(Config::parse_import_json(r#"{"foo":"bar"}"#).is_err());
        assert!(Config::parse_import_json("[]").is_err());
        assert!(Config::parse_import_json(r#"{"version":"one"}"#).is_err());
        assert!(Config::parse_import_json(r#"{"version":999}"#).is_err());
        assert!(Config::parse_import_json(r#"{"version":1,"window_opacity":"loud"}"#).is_err());
    }
}
