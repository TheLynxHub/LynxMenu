use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use gpui_kit::{App, DevicePixels, Hsla, RenderImage, SharedString, SvgSize, size as gpui_size};

use super::{MenuIconKind, lookup_pack_svg};
use crate::config::{SolarDuotoneColor, SolarIconStyle};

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

pub(super) fn hsla_to_rgb8(color: Hsla) -> (u8, u8, u8) {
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
pub(super) fn recolor_solar_duotone_svg(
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

pub(super) fn load_solar_duotone_icon(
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
pub(super) fn windows_explorer_icon_dir() -> Option<&'static PathBuf> {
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
pub(super) fn load_windows_explorer_icon(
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
