use std::sync::Arc;

use gpui_kit::{AssetSource as _, DevicePixels, SvgRenderer, SvgSize, size};

use super::assets::{recolor_solar_duotone_svg, windows_explorer_icon_dir};
use super::{IconAssets, MenuIconKind};
use crate::config::SolarIconStyle;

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
