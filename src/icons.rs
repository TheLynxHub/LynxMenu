use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::assets::{AllAssets, IconName};
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    AnyElement, App, AssetSource, DevicePixels, Hsla, IntoElement as _, ObjectFit,
    ParentElement as _, Pixels, RenderImage, Result, SharedString, Styled as _, StyledImage as _,
    SvgSize, div, img, size as gpui_size,
};

use crate::config::{IconPack, SolarDuotoneColor, SolarIconStyle};

macro_rules! embedded_pack_assets {
    (
        solar: [$($solar_slug:literal),* $(,)?],
        packs: {
            $($dir:literal: [$($slug:literal),* $(,)?]),* $(,)?
        }
    ) => {
        const ALL_PACK_PATHS: &[&str] = &[
            $(concat!("icons/solar/bold/", $solar_slug, ".svg"),)*
            $(concat!("icons/solar/bold-duotone/", $solar_slug, ".svg"),)*
            $(concat!("icons/solar/linear/", $solar_slug, ".svg"),)*
            $(concat!("icons/solar/line-duotone/", $solar_slug, ".svg"),)*
            $($(concat!("icons/", $dir, "/", $slug, ".svg"),)*)*
        ];

        fn lookup_pack_svg(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/solar/bold/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../assets/icons/packs/solar/bold/", $solar_slug, ".svg"))),)*
                $(concat!("icons/solar/bold-duotone/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../assets/icons/packs/solar/bold-duotone/", $solar_slug, ".svg"))),)*
                $(concat!("icons/solar/linear/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../assets/icons/packs/solar/linear/", $solar_slug, ".svg"))),)*
                $(concat!("icons/solar/line-duotone/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../assets/icons/packs/solar/line-duotone/", $solar_slug, ".svg"))),)*
                $($(concat!("icons/", $dir, "/", $slug, ".svg") => Some(include_bytes!(concat!("../assets/icons/packs/", $dir, "/", $slug, ".svg"))),)*)*
                _ => None,
            }
        }
    };
}

embedded_pack_assets!(
    solar: [
        "add",
        "add-circle",
        "add-folder",
        "alt-arrow-left",
        "alt-arrow-right",
        "bell",
        "blocks",
        "check",
        "clipboard-paste",
        "clock-circle",
        "close",
        "copy",
        "crop",
        "danger-circle",
        "display",
        "document-text",
        "file",
        "file-zip",
        "folder",
        "folder-open",
        "folder-zip",
        "forbidden-circle",
        "forward",
        "frame",
        "gallery-circle",
        "keyboard",
        "link-minimalistic-2",
        "list",
        "maximize",
        "menu-dots",
        "minimize",
        "minus",
        "monitor",
        "monitor-check",
        "monitor-cog",
        "move",
        "paint-brush",
        "palette",
        "pen",
        "pin",
        "programming",
        "refresh",
        "rows-3",
        "scissors",
        "settings",
        "share",
        "shield",
        "sort-vertical",
        "speedometer-middle",
        "square-bottom-up",
        "square-top-down",
        "star",
        "stop",
        "table-properties",
        "text-field-focus",
        "trash-bin-minimalistic",
        "tuning-2",
        "undo-left-round",
        "volume-loud",
        "wi-fi",
        "widget-2",
        "widget-5",
        "window-frame",
        "wrench",
    ],
    packs: {
        "solar/linear": [
            "align-right",
            "alt-arrow-down",
            "alt-arrow-up",
            "bolt",
            "checklist-minimalistic",
            "clipboard-list",
            "cloud-download",
            "compass",
            "cursor",
            "export",
            "eye",
            "eye-closed",
            "global",
            "hashtag",
            "import",
            "layers-minimalistic",
            "lock-keyhole-unlocked",
            "minimalistic-magnifier",
            "moon",
            "pie-chart-2",
            "pipette",
            "power",
            "rocket-2",
            "sparkles",
            "ssd-round",
            "sun-2",
            "tag-horizontal",
            "text-square",
        ],
        "solar/bold-duotone": [
            "cloud-download",
            "compass",
            "cursor",
        ],
        "brands": [
            "discord",
            "patreon",
        ],
        "pixelarticons": [
            "add-box",
            "app-windows",
            "archive",
            "blocks",
            "check",
            "checkbox-on",
            "chevron-left",
            "chevron-right",
            "clipboard",
            "clock",
            "close",
            "collapse",
            "colors-swatch",
            "command",
            "copy",
            "crop",
            "cut",
            "dashboard",
            "device-tv",
            "edit",
            "edit-box",
            "external-link",
            "file",
            "file-text",
            "folder",
            "folder-plus",
            "forward",
            "frame",
            "grid",
            "image",
            "link",
            "list",
            "menu",
            "minus",
            "monitor",
            "more-horizontal",
            "move",
            "notification",
            "open",
            "paint-bucket",
            "pin",
            "plus",
            "reload",
            "scale",
            "settings-cog",
            "share",
            "sliders",
            "sort",
            "star",
            "table",
            "tools",
            "trash",
            "undo",
            "volume-2",
            "wifi",
        ],
    }
);

/// Combined GPUI `AssetSource` serving LynxMenu's embedded Solar & Pixelarticons icon packs
/// while delegating all standard Lucide icons to `gpui_kit::assets::AllAssets`.
#[derive(Clone, Copy, Debug, Default)]
pub struct IconAssets;

impl AssetSource for IconAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = lookup_pack_svg(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = AllAssets.list(path)?;
        items.extend(
            ALL_PACK_PATHS
                .iter()
                .copied()
                .filter(|p| p.starts_with(path))
                .map(SharedString::from),
        );
        Ok(items)
    }
}

/// Returns an embedded Solar UI icon (`linear` at rest, `bold-duotone` when active).
pub fn solar_ui_icon(slug: &'static str, active: bool) -> Icon {
    let path = if active {
        format!("icons/solar/bold-duotone/{slug}.svg")
    } else {
        format!("icons/solar/linear/{slug}.svg")
    };
    Icon::default().path(path)
}

/// Returns an embedded linear Solar UI chrome icon (`icons/solar/linear/{slug}.svg`).
pub fn solar_linear_icon(slug: &'static str) -> Icon {
    Icon::default().path(format!("icons/solar/linear/{slug}.svg"))
}

/// Returns an embedded monochrome brand icon (`icons/brands/{slug}.svg`).
pub fn brand_icon(slug: &'static str) -> Icon {
    Icon::default().path(format!("icons/brands/{slug}.svg"))
}

/// Canonical built-in menu icon identifiers shared across every icon pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuIconKind {
    LayoutGrid,
    ArrowUpDown,
    ImagePlay,
    CirclePlus,
    MonitorCog,
    Paintbrush,
    Blocks,
    SquareArrowOutUpRight,
    TextCursorInput,
    Share,
    AppWindow,
    Forward,
    FolderArchive,
    FileArchive,
    Pin,
    Star,
    Wrench,
    FolderOpen,
    ExternalLink,
    SquareTerminal,
    Scissors,
    Copy,
    Link,
    ClipboardPaste,
    Undo2,
    RestoreItem,
    Pencil,
    Trash,
    RefreshCw,
    SlidersHorizontal,
    Plus,
    FolderPlus,
    FileText,
    Monitor,
    MonitorDot,
    TvMinimal,
    Square,
    Maximize,
    Frame,
    Crop,
    List,
    TableProperties,
    LayoutDashboard,
    Rows3,
    Palette,
    Ellipsis,
    Folder,
    File,
    Settings,
    Clock,
    Bell,
    Wifi,
    Volume2,
    Gauge,
    Check,
    Minimize2,
    Move,
    Scaling,
    Minus,
    X,
    ChevronRight,
    ChevronLeft,
    DiskFormat,
    Eject,
    DisconnectDrive,
    Ban,
    Important,
    RunAsAdmin,
}

/// Representative menu icons shown in the Appearance settings live preview strip.
pub const PREVIEW_ICONS: [MenuIconKind; 8] = [
    MenuIconKind::Scissors,
    MenuIconKind::Copy,
    MenuIconKind::ClipboardPaste,
    MenuIconKind::TextCursorInput,
    MenuIconKind::Share,
    MenuIconKind::Trash,
    MenuIconKind::FolderPlus,
    MenuIconKind::Wrench,
];

macro_rules! solar_path_for_style {
    ($style:expr, $slug:literal) => {
        match $style {
            SolarIconStyle::Bold => concat!("icons/solar/bold/", $slug, ".svg"),
            SolarIconStyle::BoldDuotone => concat!("icons/solar/bold-duotone/", $slug, ".svg"),
            SolarIconStyle::Linear => concat!("icons/solar/linear/", $slug, ".svg"),
            SolarIconStyle::LineDuotone => concat!("icons/solar/line-duotone/", $slug, ".svg"),
        }
    };
}

impl MenuIconKind {
    #[cfg(test)]
    pub const ALL: [Self; 68] = [
        Self::LayoutGrid,
        Self::ArrowUpDown,
        Self::ImagePlay,
        Self::CirclePlus,
        Self::MonitorCog,
        Self::Paintbrush,
        Self::Blocks,
        Self::SquareArrowOutUpRight,
        Self::TextCursorInput,
        Self::Share,
        Self::AppWindow,
        Self::Forward,
        Self::FolderArchive,
        Self::FileArchive,
        Self::Pin,
        Self::Star,
        Self::Wrench,
        Self::FolderOpen,
        Self::ExternalLink,
        Self::SquareTerminal,
        Self::Scissors,
        Self::Copy,
        Self::Link,
        Self::ClipboardPaste,
        Self::Undo2,
        Self::RestoreItem,
        Self::Pencil,
        Self::Trash,
        Self::RefreshCw,
        Self::SlidersHorizontal,
        Self::Plus,
        Self::FolderPlus,
        Self::FileText,
        Self::Monitor,
        Self::MonitorDot,
        Self::TvMinimal,
        Self::Square,
        Self::Maximize,
        Self::Frame,
        Self::Crop,
        Self::List,
        Self::TableProperties,
        Self::LayoutDashboard,
        Self::Rows3,
        Self::Palette,
        Self::Ellipsis,
        Self::Folder,
        Self::File,
        Self::Settings,
        Self::Clock,
        Self::Bell,
        Self::Wifi,
        Self::Volume2,
        Self::Gauge,
        Self::Check,
        Self::Minimize2,
        Self::Move,
        Self::Scaling,
        Self::Minus,
        Self::X,
        Self::ChevronRight,
        Self::ChevronLeft,
        Self::DiskFormat,
        Self::Eject,
        Self::DisconnectDrive,
        Self::Ban,
        Self::Important,
        Self::RunAsAdmin,
    ];

    /// Maps a `MenuIcon::Named` wire key to a canonical `MenuIconKind`.
    pub fn from_named(name: &str) -> Option<Self> {
        Some(match name {
            "layout-grid" => Self::LayoutGrid,
            "arrow-up-down" => Self::ArrowUpDown,
            "image-play" => Self::ImagePlay,
            "circle-plus" => Self::CirclePlus,
            "monitor-cog" => Self::MonitorCog,
            "paintbrush" => Self::Paintbrush,
            "blocks" => Self::Blocks,
            "square-arrow-out-up-right" => Self::SquareArrowOutUpRight,
            "text-cursor-input" => Self::TextCursorInput,
            "share" => Self::Share,
            "app-window" => Self::AppWindow,
            "forward" => Self::Forward,
            "folder-archive" => Self::FolderArchive,
            "file-archive" => Self::FileArchive,
            "pin" => Self::Pin,
            "star" => Self::Star,
            "wrench" => Self::Wrench,
            "folder-open" => Self::FolderOpen,
            "external-link" => Self::ExternalLink,
            "square-terminal" | "terminal" => Self::SquareTerminal,
            "scissors" => Self::Scissors,
            "copy" => Self::Copy,
            "link" => Self::Link,
            "clipboard-paste" => Self::ClipboardPaste,
            "undo-2" => Self::Undo2,
            "restore-item" => Self::RestoreItem,
            "pencil" | "file-pen" => Self::Pencil,
            "trash" => Self::Trash,
            "refresh-cw" => Self::RefreshCw,
            "sliders-horizontal" => Self::SlidersHorizontal,
            "plus" => Self::Plus,
            "folder-plus" => Self::FolderPlus,
            "file-text" => Self::FileText,
            "monitor" => Self::Monitor,
            "monitor-dot" => Self::MonitorDot,
            "tv-minimal" => Self::TvMinimal,
            "square" => Self::Square,
            "maximize" => Self::Maximize,
            "frame" => Self::Frame,
            "crop" => Self::Crop,
            "list" => Self::List,
            "table-properties" => Self::TableProperties,
            "layout-dashboard" => Self::LayoutDashboard,
            "rows-3" => Self::Rows3,
            "palette" => Self::Palette,
            "ellipsis" => Self::Ellipsis,
            "folder" => Self::Folder,
            "file" => Self::File,
            "settings" => Self::Settings,
            "clock" => Self::Clock,
            "bell" => Self::Bell,
            "wifi" => Self::Wifi,
            "volume-2" => Self::Volume2,
            "gauge" | "circle-gauge" => Self::Gauge,
            "check" => Self::Check,
            "minimize-2" => Self::Minimize2,
            "move" => Self::Move,
            "scaling" => Self::Scaling,
            "minus" => Self::Minus,
            "x" => Self::X,
            "chevron-right" => Self::ChevronRight,
            "chevron-left" => Self::ChevronLeft,
            "disk-format" | "hard-drive" => Self::DiskFormat,
            "eject" => Self::Eject,
            "disconnect-drive" => Self::DisconnectDrive,
            "ban" => Self::Ban,
            "important" | "circle-alert" => Self::Important,
            "run-as-admin" | "shield" => Self::RunAsAdmin,
            _ => return None,
        })
    }

    /// Infers a canonical icon from built-in Win32 / Explorer menu labels across Windows locales.
    pub fn from_label(label: &str) -> Option<Self> {
        if crate::mui::is_undo_label(label) {
            return Some(Self::Undo2);
        }
        let lower;
        let base = if let Some(canon) = crate::mui::canonical_key(label) {
            canon
        } else {
            lower = label.trim().to_lowercase();
            lower.trim_end_matches("...").trim_end_matches('…').trim()
        };
        if base == "undo" || base.starts_with("undo ") {
            return Some(Self::Undo2);
        }
        Some(match base {
            "view" => Self::LayoutGrid,
            "sort by" => Self::ArrowUpDown,
            "group by" => Self::Rows3,
            "select" => Self::Check,
            "next desktop background" => Self::ImagePlay,
            "open" | "open in new window" => Self::ExternalLink,
            "run as administrator" => Self::RunAsAdmin,
            "open in new tab" | "show more options" => Self::SquareArrowOutUpRight,
            "open with" => Self::AppWindow,
            "send to" => Self::Forward,
            "compress to" => Self::FolderArchive,
            "pin to quick access"
            | "unpin from quick access"
            | "pin to start"
            | "unpin from start" => Self::Pin,
            "add to favorites" | "remove from favorites" => Self::Star,
            "share" => Self::Share,
            "edit" => Self::Pencil,
            "rename" => Self::TextCursorInput,
            "cut" => Self::Scissors,
            "copy" => Self::Copy,
            "copy as path" | "copy folder path" | "create shortcut" | "shortcut" => Self::Link,
            "paste" | "paste shortcut" => Self::ClipboardPaste,
            "delete" | "empty recycle bin" => Self::Trash,
            "refresh" => Self::RefreshCw,
            "properties" => Self::Wrench,
            "new" => Self::CirclePlus,
            "folder" => Self::FolderPlus,
            "text document" => Self::FileText,
            "display settings" => Self::MonitorCog,
            "personalize" => Self::Paintbrush,
            "app extensions" => Self::Blocks,
            "more options" => Self::Ellipsis,
            "open in terminal" => Self::SquareTerminal,
            "restore" => Self::Minimize2,
            "move" => Self::Move,
            "size" => Self::Scaling,
            "minimize" => Self::Minus,
            "maximize" => Self::Maximize,
            "close" => Self::X,
            "format" => Self::DiskFormat,
            "eject" => Self::Eject,
            "disconnect" | "disconnect network drive" => Self::DisconnectDrive,
            _ => return None,
        })
    }

    pub const fn lucide(self) -> IconName {
        match self {
            Self::LayoutGrid => IconName::LayoutGrid,
            Self::ArrowUpDown => IconName::ArrowUpDown,
            Self::ImagePlay => IconName::ImagePlay,
            Self::CirclePlus => IconName::CirclePlus,
            Self::MonitorCog => IconName::MonitorCog,
            Self::Paintbrush => IconName::Paintbrush,
            Self::Blocks => IconName::Blocks,
            Self::SquareArrowOutUpRight => IconName::SquareArrowOutUpRight,
            Self::TextCursorInput => IconName::TextCursorInput,
            Self::Share => IconName::Share,
            Self::AppWindow => IconName::AppWindow,
            Self::Forward => IconName::Forward,
            Self::FolderArchive => IconName::FolderArchive,
            Self::FileArchive => IconName::FileArchive,
            Self::Pin => IconName::Pin,
            Self::Star => IconName::Star,
            Self::Wrench => IconName::Wrench,
            Self::FolderOpen => IconName::FolderOpen,
            Self::ExternalLink => IconName::ExternalLink,
            Self::SquareTerminal => IconName::SquareTerminal,
            Self::Scissors => IconName::Scissors,
            Self::Copy => IconName::Copy,
            Self::Link => IconName::Link,
            Self::ClipboardPaste => IconName::ClipboardPaste,
            Self::Undo2 => IconName::Undo2,
            Self::RestoreItem => IconName::RotateCcw,
            Self::Pencil => IconName::Pencil,
            Self::Trash => IconName::Trash,
            Self::RefreshCw => IconName::RefreshCw,
            Self::SlidersHorizontal => IconName::SlidersHorizontal,
            Self::Plus => IconName::Plus,
            Self::FolderPlus => IconName::FolderPlus,
            Self::FileText => IconName::FileText,
            Self::Monitor => IconName::Monitor,
            Self::MonitorDot => IconName::MonitorDot,
            Self::TvMinimal => IconName::TvMinimal,
            Self::Square | Self::Maximize => IconName::Square,
            Self::Frame => IconName::Frame,
            Self::Crop => IconName::Crop,
            Self::List => IconName::List,
            Self::TableProperties => IconName::TableProperties,
            Self::LayoutDashboard => IconName::LayoutDashboard,
            Self::Rows3 => IconName::Rows3,
            Self::Palette => IconName::Palette,
            Self::Ellipsis => IconName::Ellipsis,
            Self::Folder => IconName::Folder,
            Self::File => IconName::File,
            Self::Settings => IconName::Settings,
            Self::Clock => IconName::Clock,
            Self::Bell => IconName::Bell,
            Self::Wifi => IconName::Wifi,
            Self::Volume2 => IconName::Volume2,
            Self::Gauge => IconName::CircleGauge,
            Self::Check => IconName::Check,
            Self::Minimize2 => IconName::Minimize2,
            Self::Move => IconName::Move,
            Self::Scaling => IconName::Scaling,
            Self::Minus => IconName::Minus,
            Self::X => IconName::X,
            Self::ChevronRight => IconName::ChevronRight,
            Self::ChevronLeft => IconName::ChevronLeft,
            Self::DiskFormat => IconName::HardDrive,
            Self::Eject => IconName::ExternalLink,
            Self::DisconnectDrive => IconName::Link,
            Self::Ban => IconName::Ban,
            Self::Important => IconName::CircleAlert,
            Self::RunAsAdmin => IconName::Shield,
        }
    }

    pub const fn solar_path(self, style: SolarIconStyle) -> &'static str {
        match self {
            Self::LayoutGrid => solar_path_for_style!(style, "widget-2"),
            Self::ArrowUpDown => solar_path_for_style!(style, "sort-vertical"),
            Self::ImagePlay => solar_path_for_style!(style, "gallery-circle"),
            Self::CirclePlus => solar_path_for_style!(style, "add-circle"),
            Self::MonitorCog => solar_path_for_style!(style, "monitor-cog"),
            Self::Paintbrush => solar_path_for_style!(style, "paint-brush"),
            Self::Blocks => solar_path_for_style!(style, "blocks"),
            Self::SquareArrowOutUpRight => solar_path_for_style!(style, "square-bottom-up"),
            Self::TextCursorInput => solar_path_for_style!(style, "text-field-focus"),
            Self::Share => solar_path_for_style!(style, "share"),
            Self::AppWindow => solar_path_for_style!(style, "window-frame"),
            Self::Forward => solar_path_for_style!(style, "forward"),
            Self::FolderArchive => solar_path_for_style!(style, "folder-zip"),
            Self::FileArchive => solar_path_for_style!(style, "file-zip"),
            Self::Pin => solar_path_for_style!(style, "pin"),
            Self::Star => solar_path_for_style!(style, "star"),
            Self::Wrench => solar_path_for_style!(style, "wrench"),
            Self::FolderOpen => solar_path_for_style!(style, "folder-open"),
            Self::ExternalLink => solar_path_for_style!(style, "square-top-down"),
            Self::SquareTerminal => solar_path_for_style!(style, "programming"),
            Self::Scissors => solar_path_for_style!(style, "scissors"),
            Self::Copy => solar_path_for_style!(style, "copy"),
            Self::Link => solar_path_for_style!(style, "link-minimalistic-2"),
            Self::ClipboardPaste => solar_path_for_style!(style, "clipboard-paste"),
            Self::Undo2 | Self::RestoreItem => solar_path_for_style!(style, "undo-left-round"),
            Self::Pencil => solar_path_for_style!(style, "pen"),
            Self::Trash => solar_path_for_style!(style, "trash-bin-minimalistic"),
            Self::RefreshCw => solar_path_for_style!(style, "refresh"),
            Self::SlidersHorizontal => solar_path_for_style!(style, "tuning-2"),
            Self::Plus => solar_path_for_style!(style, "add"),
            Self::FolderPlus => solar_path_for_style!(style, "add-folder"),
            Self::FileText => solar_path_for_style!(style, "document-text"),
            Self::Monitor => solar_path_for_style!(style, "monitor"),
            Self::MonitorDot => solar_path_for_style!(style, "monitor-check"),
            Self::TvMinimal => solar_path_for_style!(style, "display"),
            Self::Square | Self::Maximize => solar_path_for_style!(style, "stop"),
            Self::Frame => solar_path_for_style!(style, "frame"),
            Self::Crop => solar_path_for_style!(style, "crop"),
            Self::List => solar_path_for_style!(style, "list"),
            Self::TableProperties => solar_path_for_style!(style, "table-properties"),
            Self::LayoutDashboard => solar_path_for_style!(style, "widget-5"),
            Self::Rows3 => solar_path_for_style!(style, "rows-3"),
            Self::Palette => solar_path_for_style!(style, "palette"),
            Self::Ellipsis => solar_path_for_style!(style, "menu-dots"),
            Self::Folder => solar_path_for_style!(style, "folder"),
            Self::File => solar_path_for_style!(style, "file"),
            Self::Settings => solar_path_for_style!(style, "settings"),
            Self::Clock => solar_path_for_style!(style, "clock-circle"),
            Self::Bell => solar_path_for_style!(style, "bell"),
            Self::Wifi => solar_path_for_style!(style, "wi-fi"),
            Self::Volume2 => solar_path_for_style!(style, "volume-loud"),
            Self::Gauge => solar_path_for_style!(style, "speedometer-middle"),
            Self::Check => solar_path_for_style!(style, "check"),
            Self::Minimize2 => solar_path_for_style!(style, "minimize"),
            Self::Move => solar_path_for_style!(style, "move"),
            Self::Scaling => solar_path_for_style!(style, "maximize"),
            Self::Minus => solar_path_for_style!(style, "minus"),
            Self::X => solar_path_for_style!(style, "close"),
            Self::ChevronRight => solar_path_for_style!(style, "alt-arrow-right"),
            Self::ChevronLeft => solar_path_for_style!(style, "alt-arrow-left"),
            Self::DiskFormat => solar_path_for_style!(style, "refresh"),
            Self::Eject => solar_path_for_style!(style, "square-bottom-up"),
            Self::DisconnectDrive => solar_path_for_style!(style, "link-minimalistic-2"),
            Self::Ban => solar_path_for_style!(style, "forbidden-circle"),
            Self::Important => solar_path_for_style!(style, "danger-circle"),
            Self::RunAsAdmin => solar_path_for_style!(style, "shield"),
        }
    }


    pub const fn pixelarticons_path(self) -> &'static str {
        match self {
            Self::LayoutGrid => "icons/pixelarticons/grid.svg",
            Self::ArrowUpDown => "icons/pixelarticons/sort.svg",
            Self::ImagePlay => "icons/pixelarticons/image.svg",
            Self::CirclePlus => "icons/pixelarticons/add-box.svg",
            Self::MonitorCog => "icons/pixelarticons/monitor.svg",
            Self::Paintbrush => "icons/pixelarticons/paint-bucket.svg",
            Self::Blocks => "icons/pixelarticons/blocks.svg",
            Self::SquareArrowOutUpRight => "icons/pixelarticons/external-link.svg",
            Self::TextCursorInput => "icons/pixelarticons/edit-box.svg",
            Self::Share => "icons/pixelarticons/share.svg",
            Self::AppWindow => "icons/pixelarticons/app-windows.svg",
            Self::Forward => "icons/pixelarticons/forward.svg",
            Self::FolderArchive => "icons/pixelarticons/archive.svg",
            Self::FileArchive => "icons/pixelarticons/archive.svg",
            Self::Pin => "icons/pixelarticons/pin.svg",
            Self::Star => "icons/pixelarticons/star.svg",
            Self::Wrench => "icons/pixelarticons/tools.svg",
            Self::FolderOpen => "icons/pixelarticons/folder.svg",
            Self::ExternalLink => "icons/pixelarticons/open.svg",
            Self::SquareTerminal => "icons/pixelarticons/command.svg",
            Self::Scissors => "icons/pixelarticons/cut.svg",
            Self::Copy => "icons/pixelarticons/copy.svg",
            Self::Link => "icons/pixelarticons/link.svg",
            Self::ClipboardPaste => "icons/pixelarticons/clipboard.svg",
            Self::Undo2 | Self::RestoreItem => "icons/pixelarticons/undo.svg",
            Self::Pencil => "icons/pixelarticons/edit.svg",
            Self::Trash => "icons/pixelarticons/trash.svg",
            Self::RefreshCw => "icons/pixelarticons/reload.svg",
            Self::SlidersHorizontal => "icons/pixelarticons/sliders.svg",
            Self::Plus => "icons/pixelarticons/plus.svg",
            Self::FolderPlus => "icons/pixelarticons/folder-plus.svg",
            Self::FileText => "icons/pixelarticons/file-text.svg",
            Self::Monitor => "icons/pixelarticons/monitor.svg",
            Self::MonitorDot => "icons/pixelarticons/monitor.svg",
            Self::TvMinimal => "icons/pixelarticons/device-tv.svg",
            Self::Square => "icons/pixelarticons/checkbox-on.svg",
            Self::Maximize => "icons/pixelarticons/app-windows.svg",
            Self::Frame => "icons/pixelarticons/frame.svg",
            Self::Crop => "icons/pixelarticons/crop.svg",
            Self::List => "icons/pixelarticons/list.svg",
            Self::TableProperties => "icons/pixelarticons/table.svg",
            Self::LayoutDashboard => "icons/pixelarticons/dashboard.svg",
            Self::Rows3 => "icons/pixelarticons/menu.svg",
            Self::Palette => "icons/pixelarticons/colors-swatch.svg",
            Self::Ellipsis => "icons/pixelarticons/more-horizontal.svg",
            Self::Folder => "icons/pixelarticons/folder.svg",
            Self::File => "icons/pixelarticons/file.svg",
            Self::Settings => "icons/pixelarticons/settings-cog.svg",
            Self::Clock => "icons/pixelarticons/clock.svg",
            Self::Bell => "icons/pixelarticons/notification.svg",
            Self::Wifi => "icons/pixelarticons/wifi.svg",
            Self::Volume2 => "icons/pixelarticons/volume-2.svg",
            Self::Gauge => "icons/pixelarticons/dashboard.svg",
            Self::Check => "icons/pixelarticons/check.svg",
            Self::Minimize2 => "icons/pixelarticons/collapse.svg",
            Self::Move => "icons/pixelarticons/move.svg",
            Self::Scaling => "icons/pixelarticons/scale.svg",
            Self::Minus => "icons/pixelarticons/minus.svg",
            Self::X => "icons/pixelarticons/close.svg",
            Self::ChevronRight => "icons/pixelarticons/chevron-right.svg",
            Self::ChevronLeft => "icons/pixelarticons/chevron-left.svg",
            Self::DiskFormat => "icons/pixelarticons/reload.svg",
            Self::Eject => "icons/pixelarticons/external-link.svg",
            Self::DisconnectDrive => "icons/pixelarticons/link.svg",
            Self::Ban => "icons/pixelarticons/close.svg",
            Self::Important => "icons/pixelarticons/notification.svg",
            Self::RunAsAdmin => "icons/pixelarticons/blocks.svg",
        }
    }





    /// Exact Windows 11 File Explorer modern context menu SVG filename inside
    /// `%SystemRoot%\SystemApps\MicrosoftWindows.Client.FileExp_*\FileExplorerExtensions\Assets\images\contrast-standard\{theme-dark|theme-light}\`.
    pub const fn windows_explorer_svg_name(self) -> Option<&'static str> {
        Some(match self {
            Self::LayoutGrid => "View.svg",
            Self::ArrowUpDown => "SortBy.svg",
            Self::ImagePlay => "windows.nextdesktopimage.svg",
            Self::CirclePlus | Self::Plus => "windows.newitem.svg",
            Self::MonitorCog => "DisplaySettings.svg",
            Self::Paintbrush | Self::Palette => "Personalize.svg",
            Self::Blocks => "windows.extensionsflyout.svg",
            Self::SquareArrowOutUpRight => "expandtoclassic.svg",
            Self::TextCursorInput => "windows.rename.svg",
            Self::Share => "Windows.ModernShare.svg",
            Self::AppWindow => "windows.openwith.svg",
            Self::Forward => "windows.sendto.svg",
            Self::FolderArchive | Self::FileArchive => "Windows.Zip.Action.svg",
            Self::Pin => "windows.pintohome.svg",
            Self::Star => "windows.pintohomefile.svg",
            Self::RunAsAdmin => "RunAsAdmin.svg",
            Self::Wrench => "windows.properties.svg",
            Self::FolderOpen => "windows.openfolder.svg",
            Self::ExternalLink => "windows.openinnewwindow.svg",
            Self::SquareTerminal => "windows.powershell.run.svg",
            Self::Scissors => "windows.cut.svg",
            Self::Copy => "windows.copy.svg",
            Self::Link => "windows.copyaspath.svg",
            Self::ClipboardPaste => "windows.paste.svg",
            Self::Undo2 => "windows.undo.svg",
            Self::RestoreItem => "windows.recyclebin.restoreitems.svg",
            Self::Trash => "windows.ribbondelete.svg",
            Self::RefreshCw => "windows.refresh.svg",
            Self::FolderPlus => "newfolder.svg",
            Self::FileText => "windows.searchfilterkind.documents.svg",
            Self::Monitor => "windows.iconsize.extralarge.svg",
            Self::MonitorDot => "windows.showdesktop.svg",
            Self::TvMinimal => "windows.iconsize.large.svg",
            Self::Square => "windows.iconsize.medium.svg",
            Self::Frame => "windows.autoarrange.svg",
            Self::Crop => "windows.aligngrid.svg",
            Self::List => "windows.iconsize.list.svg",
            Self::TableProperties => "windows.iconsize.details.svg",
            Self::LayoutDashboard => "windows.iconsize.tile.svg",
            Self::Rows3 => "windows.iconsize.content.svg",
            Self::Ellipsis => "windows.otheractionsflyout.svg",
            Self::Folder => "FolderWithLines.svg",
            Self::DiskFormat => "windows.diskformat.svg",
            Self::Eject => "windows.eject.svg",
            Self::DisconnectDrive => "windows.disconnectnetworkdrive.svg",
            _ => return None,
        })
    }

    /// Native Windows 11 `Segoe Fluent Icons` (and Windows 10 `Segoe MDL2 Assets`) PUA codepoint.
    pub const fn windows_fluent_glyph(self) -> &'static str {
        match self {
            Self::LayoutGrid => "\u{F0E2}",
            Self::ArrowUpDown => "\u{E8CB}",
            Self::ImagePlay => "\u{EB9F}",
            Self::CirclePlus => "\u{ECC8}",
            Self::MonitorCog => "\u{E7F4}",
            Self::Paintbrush => "\u{E771}",
            Self::Blocks => "\u{EA86}",
            Self::SquareArrowOutUpRight => "\u{E8A7}",
            Self::TextCursorInput => "\u{E8AC}",
            Self::Share => "\u{E72D}",
            Self::AppWindow => "\u{E7AC}",
            Self::Forward => "\u{E724}",
            Self::FolderArchive | Self::FileArchive => "\u{F012}",
            Self::Pin => "\u{E718}",
            Self::Star => "\u{E734}",
            Self::Wrench => "\u{E90F}",
            Self::FolderOpen => "\u{E838}",
            Self::ExternalLink => "\u{E8E5}",
            Self::SquareTerminal => "\u{E756}",
            Self::Scissors => "\u{E8C6}",
            Self::Copy => "\u{E8C8}",
            Self::Link => "\u{E71B}",
            Self::ClipboardPaste => "\u{E77F}",
            Self::Undo2 => "\u{E7A7}",
            Self::RestoreItem => "\u{E777}",
            Self::Pencil => "\u{E70F}",
            Self::Trash => "\u{E74D}",
            Self::RefreshCw => "\u{E72C}",
            Self::SlidersHorizontal => "\u{E9E9}",
            Self::Plus => "\u{E710}",
            Self::FolderPlus => "\u{E8F4}",
            Self::FileText => "\u{E8A5}",
            Self::Monitor | Self::MonitorDot | Self::TvMinimal => "\u{E7F4}",
            Self::Square | Self::Maximize => "\u{E922}",
            Self::Frame => "\u{E80A}",
            Self::Crop => "\u{E7A8}",
            Self::List => "\u{EA37}",
            Self::TableProperties => "\u{E8FD}",
            Self::LayoutDashboard => "\u{ECA5}",
            Self::Rows3 => "\u{E8B3}",
            Self::Palette => "\u{E790}",
            Self::Ellipsis => "\u{E712}",
            Self::Folder => "\u{E8B7}",
            Self::File => "\u{E7C3}",
            Self::Settings => "\u{E713}",
            Self::Clock => "\u{E823}",
            Self::Bell => "\u{EA8F}",
            Self::Wifi => "\u{E701}",
            Self::Volume2 => "\u{E767}",
            Self::Gauge => "\u{EC4A}",
            Self::Check => "\u{E73E}",
            Self::Minimize2 => "\u{E923}",
            Self::Move => "\u{E7C2}",
            Self::Scaling => "\u{E740}",
            Self::Minus => "\u{E921}",
            Self::X => "\u{E8BB}",
            Self::ChevronRight => "\u{E76C}",
            Self::ChevronLeft => "\u{E76B}",
            Self::DiskFormat => "\u{EDA2}",
            Self::Eject => "\u{E836}",
            Self::DisconnectDrive => "\u{E8CD}",
            Self::Ban => "\u{F140}",
            Self::Important => "\u{E8C9}",
            Self::RunAsAdmin => "\u{EA18}",
        }
    }

    /// Optical scale factor for `Segoe Fluent Icons` glyphs that fill the entire em box
    /// (window caption icons like `ChromeClose`/`ChromeMaximize` are authored for ~0.75× em).
    pub const fn windows_fluent_glyph_scale(self) -> f32 {
        match self {
            Self::Minimize2 | Self::Move | Self::Scaling | Self::Minus | Self::Maximize | Self::X => {
                0.75
            }
            _ => 1.0,
        }
    }
}

static WINDOWS_FLUENT_FONT: OnceLock<Option<SharedString>> = OnceLock::new();
static WINDOWS_EXPLORER_ICON_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
static WINDOWS_EXPLORER_SVG_CACHE: OnceLock<Mutex<HashMap<(MenuIconKind, bool), Option<Arc<RenderImage>>>>> =
    OnceLock::new();

type DuotoneCacheKey = (MenuIconKind, SolarIconStyle, (u8, u8, u8), (u8, u8, u8));
static SOLAR_DUOTONE_SVG_CACHE: OnceLock<Mutex<HashMap<DuotoneCacheKey, Option<Arc<RenderImage>>>>> =
    OnceLock::new();

/// Clears cached rasterized Explorer and Solar duotone icon textures from memory.
pub(crate) fn clear_icon_caches() {
    if let Some(cache) = WINDOWS_EXPLORER_SVG_CACHE.get()
        && let Ok(mut guard) = cache.lock()
    {
        guard.clear();
    }
    if let Some(cache) = SOLAR_DUOTONE_SVG_CACHE.get()
        && let Ok(mut guard) = cache.lock()
    {
        guard.clear();
    }
}

const WINDOWS_BLUE_DARK: (u8, u8, u8) = (0x4C, 0xC2, 0xFF);
const WINDOWS_BLUE_LIGHT: (u8, u8, u8) = (0x00, 0x78, 0xD4);
const MAX_DUOTONE_CACHE: usize = 256;

fn hsla_to_rgb8(color: Hsla) -> (u8, u8, u8) {
    let rgba = gpui_kit::Rgba::from(color);
    (
        (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn rgb8_to_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Resolves the secondary layer color for Solar duotone icons, or `None` for classic monochrome.
pub fn resolve_solar_duotone_secondary(
    mode: SolarDuotoneColor,
    custom_rgb: [u8; 3],
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    is_dark: bool,
    fallback_accent: Hsla,
) -> Option<Hsla> {
    let rgb = match mode {
        SolarDuotoneColor::CurrentColor => return None,
        SolarDuotoneColor::Accent => {
            if let Some(palette) = accent_palette {
                if is_dark {
                    palette.hint_light
                } else {
                    palette.hint_dark
                }
            } else {
                return Some(fallback_accent);
            }
        }
        SolarDuotoneColor::WindowsBlue => {
            if is_dark {
                WINDOWS_BLUE_DARK
            } else {
                WINDOWS_BLUE_LIGHT
            }
        }
        SolarDuotoneColor::Custom => (custom_rgb[0], custom_rgb[1], custom_rgb[2]),
    };
    Some(
        gpui_kit::Rgba {
            r: f32::from(rgb.0) / 255.0,
            g: f32::from(rgb.1) / 255.0,
            b: f32::from(rgb.2) / 255.0,
            a: 1.0,
        }
        .into(),
    )
}

/// Recolors Solar duotone SVGs by routing `opacity="0.5"` elements (and `<g opacity="0.5">`
/// subtrees) to `secondary_hex` while mapping remaining `currentColor` references to `primary_hex`.
fn recolor_solar_duotone_svg(
    svg: &str,
    primary_hex: &str,
    secondary_hex: &str,
    keep_secondary_opacity: bool,
) -> String {
    const OPACITY_ATTR: &str = " opacity=\"0.5\"";
    let mut out = String::with_capacity(svg.len() + 64);
    let mut rest = svg;
    let mut secondary_group_depth: usize = 0;

    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        rest = &rest[lt..];
        let Some(gt) = rest.find('>') else {
            out.push_str(rest);
            return out;
        };
        let tag = &rest[..=gt];
        rest = &rest[gt + 1..];

        if tag.starts_with("</g") {
            out.push_str(tag);
            secondary_group_depth = secondary_group_depth.saturating_sub(1);
            continue;
        }

        let is_g_open = tag.starts_with("<g ") || tag.starts_with("<g>");
        let is_secondary_tag = tag.contains(OPACITY_ATTR);
        let in_secondary = secondary_group_depth > 0 || is_secondary_tag;

        let color = if in_secondary {
            secondary_hex
        } else {
            primary_hex
        };
        let mut rewritten = tag.replace("currentColor", color);
        if is_secondary_tag && !keep_secondary_opacity {
            rewritten = rewritten.replace(OPACITY_ATTR, "");
        }
        out.push_str(&rewritten);

        if is_g_open && (secondary_group_depth > 0 || is_secondary_tag) && !tag.ends_with("/>") {
            secondary_group_depth += 1;
        }
    }

    out.push_str(rest);
    out
}

fn load_solar_duotone_icon(
    kind: MenuIconKind,
    solar_style: SolarIconStyle,
    primary_rgb: (u8, u8, u8),
    secondary_rgb: (u8, u8, u8),
    cx: &App,
) -> Option<Arc<RenderImage>> {
    let key = (kind, solar_style, primary_rgb, secondary_rgb);
    let cache = SOLAR_DUOTONE_SVG_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.get(&key)
    {
        return cached.clone();
    }

    let path = kind.solar_path(solar_style);
    let raw = lookup_pack_svg(path)?;
    let svg = std::str::from_utf8(raw).ok()?;
    // Keep 0.5 alpha on filled BoldDuotone backdrops so primary strokes stay legible inside them;
    // draw LineDuotone secondary strokes at full opacity like Windows 11 Explorer icons.
    let keep_secondary_opacity = solar_style == SolarIconStyle::BoldDuotone;
    let recolored = recolor_solar_duotone_svg(
        svg,
        &rgb8_to_hex(primary_rgb),
        &rgb8_to_hex(secondary_rgb),
        keep_secondary_opacity,
    );
    let parsed = cx.svg_renderer().parse_svg(recolored.as_bytes()).ok()?;
    let rendered = cx
        .svg_renderer()
        .render_parsed(&parsed, SvgSize::ExactSize(gpui_size(DevicePixels(64), DevicePixels(64))))
        .ok();

    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= MAX_DUOTONE_CACHE {
            guard.clear();
        }
        guard.insert(key, rendered.clone());
    }
    rendered
}

/// Locates Windows 11's built-in `FileExplorerExtensions\Assets\images\contrast-standard` directory.
fn windows_explorer_icon_dir() -> Option<&'static PathBuf> {
    WINDOWS_EXPLORER_ICON_DIR
        .get_or_init(|| {
            let sys_root = std::env::var_os("SystemRoot")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
            let apps_dir = sys_root.join("SystemApps");
            let entries = std::fs::read_dir(apps_dir).ok()?;
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name_str) = name.to_str() else {
                    continue;
                };
                if !name_str.starts_with("MicrosoftWindows.Client.FileExp_") {
                    continue;
                }
                let candidate = entry
                    .path()
                    .join("FileExplorerExtensions")
                    .join("Assets")
                    .join("images")
                    .join("contrast-standard");
                if candidate.is_dir() {
                    return Some(candidate);
                }
            }
            None
        })
        .as_ref()
}

/// Loads and rasterizes a native multi-color Windows 11 Explorer SVG into a cached `RenderImage`.
fn load_windows_explorer_icon(
    kind: MenuIconKind,
    is_dark: bool,
    cx: &App,
) -> Option<Arc<RenderImage>> {
    let filename = kind.windows_explorer_svg_name()?;
    let cache = WINDOWS_EXPLORER_SVG_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(cached) = guard.get(&(kind, is_dark))
    {
        return cached.clone();
    }

    let rendered = windows_explorer_icon_dir().and_then(|dir| {
        let theme_dir = if is_dark { "theme-dark" } else { "theme-light" };
        let path = dir.join(theme_dir).join(filename);
        let bytes = std::fs::read(path).ok()?;
        let parsed = cx.svg_renderer().parse_svg(&bytes).ok()?;
        // Rasterize at 64x64 device px so 16px icons stay crisp up to 400% DPI scaling.
        cx.svg_renderer()
            .render_parsed(&parsed, SvgSize::ExactSize(gpui_size(DevicePixels(64), DevicePixels(64))))
            .ok()
    });

    if let Ok(mut guard) = cache.lock() {
        guard.insert((kind, is_dark), rendered.clone());
    }
    rendered
}

/// Resolves the installed native Windows icon font (`Segoe Fluent Icons` on Windows 11,
/// falling back to `Segoe MDL2 Assets` on Windows 10).
pub fn windows_fluent_font_family(cx: &App) -> Option<SharedString> {
    WINDOWS_FLUENT_FONT
        .get_or_init(|| {
            let names = cx.text_system().all_font_names();
            for candidate in ["Segoe Fluent Icons", "Segoe MDL2 Assets"] {
                if let Some(found) = names.iter().find(|n| n.eq_ignore_ascii_case(candidate)) {
                    return Some(SharedString::from(found.clone()));
                }
            }
            None
        })
        .clone()
}

/// Renders a built-in menu icon using the active [`IconPack`], [`SolarIconStyle`], and
/// optional secondary tint for Solar duotone icons.
pub fn render_menu_icon(
    kind: MenuIconKind,
    pack: IconPack,
    solar_style: SolarIconStyle,
    size: Pixels,
    color: Hsla,
    secondary_color: Option<Hsla>,
    cx: &App,
) -> AnyElement {
    match pack {
        IconPack::Lucide => Icon::new(kind.lucide())
            .size(size)
            .text_color(color)
            .into_any_element(),
        IconPack::Solar => {
            if solar_style.is_duotone()
                && let Some(secondary) = secondary_color
                && let Some(image) = load_solar_duotone_icon(
                    kind,
                    solar_style,
                    hsla_to_rgb8(color),
                    hsla_to_rgb8(secondary),
                    cx,
                )
            {
                let el = img(image)
                    .size(size)
                    .flex_shrink_0()
                    .object_fit(ObjectFit::Contain);
                return if color.a < 0.99 {
                    el.opacity(color.a).into_any_element()
                } else {
                    el.into_any_element()
                };
            }
            Icon::default()
                .path(kind.solar_path(solar_style))
                .size(size)
                .text_color(color)
                .into_any_element()
        }
        IconPack::Pixelarticons => Icon::default()
            .path(kind.pixelarticons_path())
            .size(size)
            .text_color(color)
            .into_any_element(),
        IconPack::WindowsFluent => {
            if let Some(image) = load_windows_explorer_icon(kind, cx.theme().is_dark(), cx) {
                let el = img(image)
                    .size(size)
                    .flex_shrink_0()
                    .object_fit(ObjectFit::Contain);
                if color.a < 0.6 {
                    el.opacity(0.42).into_any_element()
                } else {
                    el.into_any_element()
                }
            } else if let Some(font) = windows_fluent_font_family(cx) {
                let glyph_size = size * kind.windows_fluent_glyph_scale();
                div()
                    .size(size)
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .font_family(font)
                    .text_size(glyph_size)
                    .line_height(glyph_size)
                    .text_color(color)
                    .child(kind.windows_fluent_glyph())
                    .into_any_element()
            } else {
                Icon::new(kind.lucide())
                    .size(size)
                    .text_color(color)
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit::{DevicePixels, SvgRenderer, SvgSize, size};

    use super::*;

    #[test]
    fn all_menu_icons_have_embedded_svgs_and_rasterize_cleanly() {
        let renderer = SvgRenderer::new(Arc::new(IconAssets));
        let target = SvgSize::ExactSize(size(DevicePixels(32), DevicePixels(32)));

        for kind in MenuIconKind::ALL {
            for style in SolarIconStyle::ALL {
                let path = kind.solar_path(style);
                let bytes = IconAssets
                    .load(path)
                    .expect("asset load should not error")
                    .unwrap_or_else(|| panic!("missing Solar SVG: {path}"));
                let parsed = renderer
                    .parse_svg(&bytes)
                    .unwrap_or_else(|err| panic!("failed to parse {path}: {err}"));
                let img = renderer
                    .render_parsed(&parsed, target)
                    .unwrap_or_else(|err| panic!("failed to rasterize {path}: {err}"));
                let pixels = img.as_bytes(0).expect("rendered frame bytes");
                assert!(
                    pixels.chunks_exact(4).any(|px| px[3] > 0),
                    "Solar SVG rasterized blank: {path}"
                );
            }

            for pack_path in [kind.pixelarticons_path()] {
                let bytes = IconAssets
                    .load(pack_path)
                    .expect("asset load should not error")
                    .unwrap_or_else(|| panic!("missing pack SVG: {pack_path}"));
                let parsed = renderer
                    .parse_svg(&bytes)
                    .unwrap_or_else(|err| panic!("failed to parse {pack_path}: {err}"));
                let img = renderer
                    .render_parsed(&parsed, target)
                    .unwrap_or_else(|err| panic!("failed to rasterize {pack_path}: {err}"));
                let pixels = img.as_bytes(0).expect("rendered frame bytes");
                assert!(
                    pixels.chunks_exact(4).any(|px| px[3] > 0),
                    "Pack SVG rasterized blank: {pack_path}"
                );
            }

            let glyph = kind.windows_fluent_glyph();
            assert!(!glyph.is_empty());
            let cp = glyph.chars().next().unwrap() as u32;
            assert!(
                (0xE000..=0xF8FF).contains(&cp),
                "Windows Fluent glyph for {kind:?} should be in PUA range"
            );
        }
    }

    #[test]
    fn solar_duotone_svgs_preserve_two_tone_alpha_levels() {
        let renderer = SvgRenderer::new(Arc::new(IconAssets));
        let target = SvgSize::ExactSize(size(DevicePixels(64), DevicePixels(64)));

        for style in [SolarIconStyle::BoldDuotone, SolarIconStyle::LineDuotone] {
            let path = MenuIconKind::Trash.solar_path(style);
            let bytes = IconAssets.load(path).unwrap().unwrap();
            let parsed = renderer.parse_svg(&bytes).unwrap();
            let img = renderer.render_parsed(&parsed, target).unwrap();
            let pixels = img.as_bytes(0).unwrap();

            let has_full = pixels.chunks_exact(4).any(|px| px[3] >= 240);
            let has_half = pixels
                .chunks_exact(4)
                .any(|px| (100..=155).contains(&px[3]));
            assert!(has_full, "{path} should contain full-opacity primary layer");
            assert!(
                has_half,
                "{path} should contain ~50% opacity duotone secondary layer"
            );
        }
    }

    #[test]
    fn solar_duotone_recoloring_tints_secondary_layers_for_all_icons() {
        let renderer = SvgRenderer::new(Arc::new(IconAssets));
        let target = SvgSize::ExactSize(size(DevicePixels(32), DevicePixels(32)));

        for kind in MenuIconKind::ALL {
            for style in [SolarIconStyle::BoldDuotone, SolarIconStyle::LineDuotone] {
                let path = kind.solar_path(style);
                let bytes = IconAssets.load(path).unwrap().unwrap();
                let raw = std::str::from_utf8(&bytes).unwrap();
                let recolored = recolor_solar_duotone_svg(
                    raw,
                    "#FFFFFF",
                    "#0078D4",
                    style == SolarIconStyle::BoldDuotone,
                );
                assert!(
                    !recolored.contains("currentColor"),
                    "{path} still contains currentColor after recoloring"
                );
                assert!(
                    recolored.contains("#0078D4"),
                    "{path} should route secondary layer to #0078D4"
                );
                if style == SolarIconStyle::LineDuotone {
                    assert!(
                        !recolored.contains("opacity=\"0.5\""),
                        "{path} should strip secondary opacity for crisp LineDuotone strokes"
                    );
                }
                let parsed = renderer
                    .parse_svg(recolored.as_bytes())
                    .unwrap_or_else(|err| panic!("failed to parse recolored {path}: {err}"));
                let img = renderer
                    .render_parsed(&parsed, target)
                    .unwrap_or_else(|err| panic!("failed to rasterize recolored {path}: {err}"));
                let pixels = img.as_bytes(0).unwrap();
                assert!(
                    pixels.chunks_exact(4).any(|px| px[3] > 0),
                    "recolored {path} rasterized blank"
                );
            }
        }
    }

    #[test]
    fn windows_explorer_svgs_load_and_preserve_multicolor_when_present() {
        let Some(dir) = windows_explorer_icon_dir() else {
            return;
        };
        let renderer = SvgRenderer::new(Arc::new(IconAssets));
        let target = SvgSize::ExactSize(size(DevicePixels(64), DevicePixels(64)));

        for kind in MenuIconKind::ALL {
            let Some(filename) = kind.windows_explorer_svg_name() else {
                continue;
            };
            for theme_dir in ["theme-dark", "theme-light"] {
                let path = dir.join(theme_dir).join(filename);
                // Some Windows builds (e.g. Server 2025 CI runners) ship only a subset of Explorer SVGs.
                let bytes = match std::fs::read(&path) {
                    Ok(bytes) => bytes,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(err) => panic!("failed to read Windows 11 SVG {}: {err}", path.display()),
                };
                let parsed = renderer
                    .parse_svg(&bytes)
                    .unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));
                let img = renderer
                    .render_parsed(&parsed, target)
                    .unwrap_or_else(|err| panic!("failed to rasterize {}: {err}", path.display()));
                let pixels = img.as_bytes(0).expect("rendered frame bytes");
                assert!(
                    pixels.chunks_exact(4).any(|px| px[3] > 0),
                    "Windows 11 SVG rasterized blank: {}",
                    path.display()
                );
            }
        }

        // Verify DisplaySettings.svg dark theme actually preserves colored blue accent pixels (BGRA: B > R).
        let bytes = match std::fs::read(dir.join("theme-dark").join("DisplaySettings.svg")) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(err) => panic!("failed to read DisplaySettings.svg: {err}"),
        };
        let parsed = renderer.parse_svg(&bytes).unwrap();
        let img = renderer.render_parsed(&parsed, target).unwrap();
        let pixels = img.as_bytes(0).unwrap();
        let has_blue_accent = pixels
            .chunks_exact(4)
            .any(|px| px[3] > 200 && px[0] > px[2].saturating_add(40));
        assert!(
            has_blue_accent,
            "Windows 11 DisplaySettings.svg should preserve blue accent pixels in BGRA buffer"
        );
    }

    #[test]
    fn named_and_label_lookups_match_expected_icons() {
        assert_eq!(MenuIconKind::from_named("scissors"), Some(MenuIconKind::Scissors));
        assert_eq!(MenuIconKind::from_named("terminal"), Some(MenuIconKind::SquareTerminal));
        assert_eq!(MenuIconKind::from_named("unknown-icon"), None);
        assert_eq!(MenuIconKind::from_label("Undo Rename"), Some(MenuIconKind::Undo2));
        assert_eq!(MenuIconKind::from_label("Properties..."), Some(MenuIconKind::Wrench));
        assert_eq!(MenuIconKind::from_label("Close"), Some(MenuIconKind::X));
        assert_eq!(MenuIconKind::from_label("Maximize"), Some(MenuIconKind::Maximize));
        assert_eq!(MenuIconKind::Maximize.windows_explorer_svg_name(), None);
        assert_eq!(MenuIconKind::X.windows_explorer_svg_name(), None);
        assert_eq!(
            MenuIconKind::Square.windows_explorer_svg_name(),
            Some("windows.iconsize.medium.svg")
        );
        for kind in [
            MenuIconKind::Minimize2,
            MenuIconKind::Move,
            MenuIconKind::Scaling,
            MenuIconKind::Minus,
            MenuIconKind::Maximize,
            MenuIconKind::X,
        ] {
            assert!(kind.windows_fluent_glyph_scale() < 1.0);
        }
    }
}
