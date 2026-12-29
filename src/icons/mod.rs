use std::borrow::Cow;

use gpui_kit::assets::AllAssets;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{
    AnyElement, App, AssetSource, Hsla, IntoElement as _, ObjectFit, ParentElement as _, Pixels,
    Result, SharedString, Styled as _, StyledImage as _, div, img,
};

use crate::config::{IconPack, SolarIconStyle};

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
                $(concat!("icons/solar/bold/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../../assets/icons/packs/solar/bold/", $solar_slug, ".svg"))),)*
                $(concat!("icons/solar/bold-duotone/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../../assets/icons/packs/solar/bold-duotone/", $solar_slug, ".svg"))),)*
                $(concat!("icons/solar/linear/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../../assets/icons/packs/solar/linear/", $solar_slug, ".svg"))),)*
                $(concat!("icons/solar/line-duotone/", $solar_slug, ".svg") => Some(include_bytes!(concat!("../../assets/icons/packs/solar/line-duotone/", $solar_slug, ".svg"))),)*
                $($(concat!("icons/", $dir, "/", $slug, ".svg") => Some(include_bytes!(concat!("../../assets/icons/packs/", $dir, "/", $slug, ".svg"))),)*)*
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

mod assets;
mod kind;
#[cfg(test)]
mod tests;

pub(crate) use assets::clear_icon_caches;
pub use assets::{resolve_solar_duotone_secondary, windows_fluent_font_family};
use assets::{hsla_to_rgb8, load_solar_duotone_icon, load_windows_explorer_icon};
pub use kind::{MenuIconKind, PREVIEW_ICONS};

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
