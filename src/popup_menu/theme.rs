use super::*;

pub(super) fn effective_accent_palette(
    custom_rgb: Option<[u8; 3]>,
) -> Option<crate::registry::WindowsAccentPalette> {
    match custom_rgb {
        Some(rgb) => Some(crate::registry::WindowsAccentPalette::from_rgb(rgb)),
        None => crate::registry::windows_accent_palette(),
    }
}


#[derive(Clone, Copy, Debug)]
pub(super) struct M3ExpressivePalette {
    pub(super) hue: f32,
    pub(super) is_dark: bool,
    pub(super) surface: Hsla,
    pub(super) surface_high: Hsla,
    pub(super) outline: Hsla,
    pub(super) fg: Hsla,
    pub(super) disabled_fg: Hsla,
    pub(super) secondary_fg: Hsla,
    pub(super) icon_fg: Hsla,
    pub(super) check_fg: Hsla,
    pub(super) hover_bg: Hsla,
    pub(super) hover_rim: Hsla,
    pub(super) danger_fg: Hsla,
    pub(super) danger_hover_bg: Hsla,
    pub(super) danger_hover_rim: Hsla,
    pub(super) divider_bg: Hsla,
}

impl M3ExpressivePalette {
    pub(super) fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        // Default Material 3 Expressive Electric Iris seed hue, or dynamic Windows accent hue.
        let hue = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let accent_hsla = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            if accent_hsla.s > 0.08 {
                accent_hsla.h
            } else {
                0.725
            }
        } else {
            0.725
        };

        let surf_a = (0.84 + 0.16 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.84, 1.0);
        if is_dark {
            Self {
                hue,
                is_dark: true,
                surface: hsla(hue, 0.24, 0.13, surf_a),
                surface_high: hsla(hue, 0.26, 0.19, 1.0),
                outline: hsla(hue, 0.28, 0.34, 0.65),
                fg: hsla(hue, 0.14, 0.95, 1.0),
                disabled_fg: hsla(hue, 0.10, 0.90, 0.36),
                secondary_fg: hsla(hue, 0.22, 0.76, 1.0),
                icon_fg: hsla(hue, 0.36, 0.84, 1.0),
                check_fg: hsla(hue, 0.92, 0.80, 1.0),
                hover_bg: hsla(hue, 0.48, 0.30, 1.0),
                hover_rim: hsla(hue, 0.65, 0.72, 0.32),
                danger_fg: hsla(0.985, 0.94, 0.78, 1.0),
                danger_hover_bg: hsla(0.985, 0.56, 0.26, 1.0),
                danger_hover_rim: hsla(0.985, 0.85, 0.68, 0.38),
                divider_bg: hsla(hue, 0.28, 0.34, 0.65),
            }
        } else {
            Self {
                hue,
                is_dark: false,
                surface: hsla(hue, 0.44, 0.96, surf_a),
                surface_high: hsla(hue, 0.42, 0.91, 1.0),
                outline: hsla(hue, 0.30, 0.78, 0.85),
                fg: hsla(hue, 0.28, 0.12, 1.0),
                disabled_fg: hsla(hue, 0.14, 0.16, 0.36),
                secondary_fg: hsla(hue, 0.22, 0.36, 1.0),
                icon_fg: hsla(hue, 0.42, 0.34, 1.0),
                check_fg: hsla(hue, 0.68, 0.44, 1.0),
                hover_bg: hsla(hue, 0.72, 0.85, 1.0),
                hover_rim: hsla(hue, 0.58, 0.62, 0.30),
                danger_fg: hsla(0.985, 0.74, 0.42, 1.0),
                danger_hover_bg: hsla(0.985, 0.88, 0.90, 1.0),
                danger_hover_rim: hsla(0.985, 0.70, 0.62, 0.36),
                divider_bg: hsla(hue, 0.28, 0.80, 0.80),
            }
        }
    }

    pub(super) fn shadow(&self) -> Vec<BoxShadow> {
        // GPUI's D3D11 shader treats `blur_radius` as Gaussian sigma, so keep it <= ~1/2.5 of padding.
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(0., 0., 0., 0.42)).blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.30)).blur_radius(px(3.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(self.hue, 0.35, 0.18, 0.18))
                    .blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(self.hue, 0.30, 0.18, 0.10))
                    .blur_radius(px(3.)),
            ]
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BentoGridPalette {
    pub(super) is_dark: bool,
    pub(super) tray: Hsla,
    pub(super) tray_border: Hsla,
    pub(super) card: Hsla,
    pub(super) card_border: Hsla,
    pub(super) chip_bg: Hsla,
    pub(super) fg: Hsla,
    pub(super) disabled_fg: Hsla,
    pub(super) secondary_fg: Hsla,
    pub(super) icon_fg: Hsla,
    pub(super) check_fg: Hsla,
    pub(super) hover_bg: Hsla,
    pub(super) hover_rim: Hsla,
    pub(super) danger_fg: Hsla,
    pub(super) danger_hover_bg: Hsla,
    pub(super) danger_hover_rim: Hsla,
}

impl BentoGridPalette {
    pub(super) fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        let (hue, tinted) = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let accent_hsla = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            if accent_hsla.s > 0.08 {
                (accent_hsla.h, true)
            } else {
                (0.61, false)
            }
        } else {
            (0.61, false)
        };
        let surf_a = (0.86 + 0.14 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.86, 1.0);
        let sat = if tinted { 0.18 } else { 0.10 };

        if is_dark {
            Self {
                is_dark: true,
                tray: hsla(hue, sat, 0.065, surf_a),
                tray_border: hsla(hue, sat + 0.04, 0.24, 0.85),
                card: hsla(hue, sat, 0.125, 1.0),
                card_border: hsla(hue, sat + 0.02, 0.22, 0.72),
                chip_bg: hsla(hue, sat, 0.085, 1.0),
                fg: hsla(0.0, 0.0, 0.96, 1.0),
                disabled_fg: hsla(0.0, 0.0, 1.0, 0.34),
                secondary_fg: hsla(hue, 0.10, 0.68, 1.0),
                icon_fg: hsla(hue, 0.14, 0.84, 1.0),
                check_fg: if tinted {
                    hsla(hue, 0.88, 0.70, 1.0)
                } else {
                    hsla(0.59, 0.92, 0.66, 1.0)
                },
                hover_bg: hsla(hue, sat + 0.04, 0.21, 1.0),
                hover_rim: hsla(hue, sat + 0.08, 0.34, 0.55),
                danger_fg: hsla(0.985, 0.90, 0.70, 1.0),
                danger_hover_bg: hsla(0.985, 0.55, 0.22, 1.0),
                danger_hover_rim: hsla(0.985, 0.82, 0.56, 0.45),
            }
        } else {
            Self {
                is_dark: false,
                tray: hsla(hue, sat + 0.02, 0.915, surf_a),
                tray_border: hsla(hue, sat + 0.02, 0.78, 0.90),
                card: hsla(0.0, 0.0, 1.0, 1.0),
                card_border: hsla(hue, sat + 0.02, 0.84, 0.90),
                chip_bg: hsla(hue, sat + 0.02, 0.945, 1.0),
                fg: hsla(hue, 0.18, 0.11, 1.0),
                disabled_fg: hsla(hue, 0.10, 0.16, 0.34),
                secondary_fg: hsla(hue, 0.10, 0.44, 1.0),
                icon_fg: hsla(hue, 0.14, 0.28, 1.0),
                check_fg: if tinted {
                    hsla(hue, 0.76, 0.44, 1.0)
                } else {
                    hsla(0.60, 0.82, 0.48, 1.0)
                },
                hover_bg: hsla(hue, sat + 0.06, 0.94, 1.0),
                hover_rim: hsla(hue, sat + 0.08, 0.82, 0.75),
                danger_fg: hsla(0.985, 0.74, 0.44, 1.0),
                danger_hover_bg: hsla(0.985, 0.86, 0.94, 1.0),
                danger_hover_rim: hsla(0.985, 0.72, 0.78, 0.65),
            }
        }
    }

    pub(super) fn tray_shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(0., 0., 0., 0.44)).blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.28)).blur_radius(px(3.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(5.), hsla(0.60, 0.18, 0.16, 0.14)).blur_radius(px(8.)),
                BoxShadow::new(px(0.), px(2.), hsla(0.60, 0.16, 0.16, 0.08)).blur_radius(px(3.)),
            ]
        }
    }

    pub(super) fn card_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow::new(px(0.), px(1.), hsla(0.60, 0.16, 0.16, 0.05)).blur_radius(px(2.))]
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct MinimalistPalette {
    pub(super) is_dark: bool,
    pub(super) surface: Hsla,
    pub(super) border: Hsla,
    pub(super) fg: Hsla,
    pub(super) disabled_fg: Hsla,
    pub(super) secondary_fg: Hsla,
    pub(super) icon_fg: Hsla,
    pub(super) check_fg: Hsla,
    pub(super) hover_bg: Hsla,
    pub(super) danger_fg: Hsla,
    pub(super) danger_hover_bg: Hsla,
    pub(super) divider_bg: Hsla,
}

impl MinimalistPalette {
    pub(super) fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        let accent_hue = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let c = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            (c.s > 0.08).then_some(c.h)
        } else {
            None
        };
        let surf_a = (0.90 + 0.10 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.90, 1.0);

        if is_dark {
            Self {
                is_dark: true,
                surface: hsla(0.0, 0.0, 0.055, surf_a),
                border: match accent_hue {
                    Some(h) => hsla(h, 0.24, 0.44, 0.34),
                    None => hsla(0.0, 0.0, 1.0, 0.11),
                },
                fg: hsla(0.0, 0.0, 0.96, 1.0),
                disabled_fg: hsla(0.0, 0.0, 1.0, 0.30),
                secondary_fg: hsla(0.0, 0.0, 0.56, 1.0),
                icon_fg: hsla(0.0, 0.0, 0.72, 1.0),
                check_fg: match accent_hue {
                    Some(h) => hsla(h, 0.80, 0.72, 1.0),
                    None => hsla(0.0, 0.0, 0.96, 1.0),
                },
                hover_bg: hsla(0.0, 0.0, 1.0, 0.09),
                danger_fg: hsla(0.985, 0.78, 0.66, 1.0),
                danger_hover_bg: hsla(0.985, 0.60, 0.50, 0.12),
                divider_bg: hsla(0.0, 0.0, 1.0, 0.075),
            }
        } else {
            Self {
                is_dark: false,
                surface: hsla(0.0, 0.0, 0.99, surf_a),
                border: match accent_hue {
                    Some(h) => hsla(h, 0.22, 0.60, 0.36),
                    None => hsla(0.0, 0.0, 0.0, 0.11),
                },
                fg: hsla(0.0, 0.0, 0.07, 1.0),
                disabled_fg: hsla(0.0, 0.0, 0.0, 0.30),
                secondary_fg: hsla(0.0, 0.0, 0.48, 1.0),
                icon_fg: hsla(0.0, 0.0, 0.34, 1.0),
                check_fg: match accent_hue {
                    Some(h) => hsla(h, 0.72, 0.42, 1.0),
                    None => hsla(0.0, 0.0, 0.10, 1.0),
                },
                hover_bg: hsla(0.0, 0.0, 0.0, 0.06),
                danger_fg: hsla(0.985, 0.68, 0.42, 1.0),
                danger_hover_bg: hsla(0.985, 0.70, 0.50, 0.09),
                divider_bg: hsla(0.0, 0.0, 0.0, 0.07),
            }
        }
    }

    pub(super) fn shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., 0.32)).blur_radius(px(6.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.22)).blur_radius(px(2.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(4.), hsla(0., 0., 0., 0.08)).blur_radius(px(6.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.05)).blur_radius(px(2.)),
            ]
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct TerminalMonoPalette {
    pub(super) is_dark: bool,
    pub(super) surface: Hsla,
    pub(super) border: Hsla,
    pub(super) fg: Hsla,
    pub(super) disabled_fg: Hsla,
    pub(super) secondary_fg: Hsla,
    pub(super) icon_fg: Hsla,
    pub(super) check_fg: Hsla,
    pub(super) hover_bg: Hsla,
    pub(super) hover_rim: Hsla,
    pub(super) danger_fg: Hsla,
    pub(super) danger_hover_bg: Hsla,
    pub(super) danger_hover_rim: Hsla,
    pub(super) divider_bg: Hsla,
}

impl TerminalMonoPalette {
    pub(super) fn resolve(
        is_dark: bool,
        adapt_accent: bool,
        accent_palette: Option<crate::registry::WindowsAccentPalette>,
        menu_opacity: u8,
    ) -> Self {
        // Default phosphor emerald-mint terminal accent, or dynamic Windows accent hue.
        let hue = if adapt_accent
            && let Some(palette) = accent_palette
        {
            let (r, g, b) = if is_dark { palette.light } else { palette.dark };
            let c = Hsla::from(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            });
            if c.s > 0.08 { c.h } else { 0.425 }
        } else {
            0.425
        };
        let surf_a = (0.90 + 0.10 * (f32::from(menu_opacity.min(100)) / 100.0)).clamp(0.90, 1.0);

        if is_dark {
            Self {
                is_dark: true,
                surface: hsla(0.58, 0.22, 0.06, surf_a),
                border: hsla(hue, 0.72, 0.56, 0.58),
                fg: hsla(0.55, 0.16, 0.94, 1.0),
                disabled_fg: hsla(0.58, 0.12, 0.52, 0.45),
                secondary_fg: hsla(0.53, 0.78, 0.70, 1.0),
                icon_fg: hsla(hue, 0.62, 0.72, 1.0),
                check_fg: hsla(hue, 0.88, 0.64, 1.0),
                hover_bg: hsla(hue, 0.68, 0.50, 0.18),
                hover_rim: hsla(hue, 0.82, 0.60, 0.68),
                danger_fg: hsla(0.985, 0.90, 0.68, 1.0),
                danger_hover_bg: hsla(0.985, 0.75, 0.50, 0.20),
                danger_hover_rim: hsla(0.985, 0.88, 0.64, 0.70),
                divider_bg: hsla(hue, 0.40, 0.46, 0.30),
            }
        } else {
            Self {
                is_dark: false,
                surface: hsla(0.13, 0.22, 0.96, surf_a),
                border: hsla(hue, 0.55, 0.34, 0.68),
                fg: hsla(0.58, 0.24, 0.12, 1.0),
                disabled_fg: hsla(0.58, 0.12, 0.38, 0.42),
                secondary_fg: hsla(0.56, 0.72, 0.30, 1.0),
                icon_fg: hsla(hue, 0.58, 0.34, 1.0),
                check_fg: hsla(hue, 0.72, 0.36, 1.0),
                hover_bg: hsla(hue, 0.65, 0.42, 0.13),
                hover_rim: hsla(hue, 0.65, 0.38, 0.58),
                danger_fg: hsla(0.985, 0.74, 0.42, 1.0),
                danger_hover_bg: hsla(0.985, 0.72, 0.48, 0.13),
                danger_hover_rim: hsla(0.985, 0.74, 0.44, 0.58),
                divider_bg: hsla(hue, 0.32, 0.40, 0.24),
            }
        }
    }

    pub(super) fn shadow(&self) -> Vec<BoxShadow> {
        // Crisp zero-blur TUI block drop shadow.
        if self.is_dark {
            vec![BoxShadow::new(px(4.), px(4.), hsla(0., 0., 0., 0.58)).blur_radius(px(0.))]
        } else {
            vec![BoxShadow::new(px(4.), px(4.), hsla(0.58, 0.24, 0.12, 0.22)).blur_radius(px(0.))]
        }
    }
}

pub(super) fn compute_surface_bg(
    is_dark: bool,
    menu_theme: crate::config::MenuTheme,
    adapt_accent: bool,
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    menu_opacity: u8,
    theme: &gpui_kit::component::Theme,
) -> Background {
    if menu_theme.uses_transparent_canvas() {
        // Transparent-canvas themes paint their rounded surface & elevation shadow inside the inner frame.
        return transparent_black().into();
    }

    let alpha = f32::from(menu_opacity.min(100)) / 100.0;
    if adapt_accent && let Some(palette) = accent_palette {
        if is_dark {
            // Deep Dark2 stop (~42% brightness) keeps Win11's rich accent hue while letting the
            // blurred wallpaper shine through according to `menu_opacity`.
            let (r, g, b) = palette.dark;
            return Hsla::from(Rgba {
                r: f32::from(r) * 0.42 / 255.0,
                g: f32::from(g) * 0.42 / 255.0,
                b: f32::from(b) * 0.42 / 255.0,
                a: alpha,
            })
            .into();
        }
        let (r, g, b) = palette.light;
        return Hsla::from(Rgba {
            r: f32::from(r) / 255.0,
            g: f32::from(g) / 255.0,
            b: f32::from(b) / 255.0,
            a: alpha,
        })
        .into();
    }

    if menu_opacity == 0 {
        // Pure system Acrylic backdrop with no extra surface wash.
        return transparent_black().into();
    }

    if menu_theme == crate::config::MenuTheme::Lynx {
        return crate::heroui::HeroTokens::for_theme(theme)
            .overlay
            .opacity(alpha)
            .into();
    }

    if is_dark {
        theme.group_box.opacity(alpha).into()
    } else {
        theme.popover.opacity(alpha).into()
    }
}


pub(super) fn is_danger_menu_label(label: &str) -> bool {
    let norm = crate::shell_menu::normalize_label(label);
    matches!(
        norm.as_str(),
        "delete" | "permanently delete" | "empty recycle bin" | "uninstall"
    )
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ResolvedThemePalettes {
    pub(super) m3: M3ExpressivePalette,
    pub(super) bento: BentoGridPalette,
    pub(super) calm: MinimalistPalette,
    pub(super) term: TerminalMonoPalette,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct MenuPalette {
    pub(super) fg: Hsla,
    pub(super) disabled_fg: Hsla,
    pub(super) secondary_fg: Hsla,
    pub(super) icon_fg: Hsla,
    pub(super) check_fg: Hsla,
    pub(super) hover_bg: Hsla,
    pub(super) hover_rim: Option<Hsla>,
    pub(super) danger_fg: Hsla,
    pub(super) danger_hover_bg: Hsla,
    pub(super) danger_hover_rim: Option<Hsla>,
    pub(super) divider_bg: Hsla,
}

impl MenuPalette {
    pub(super) fn resolve(
        menu_theme: crate::config::MenuTheme,
        is_dark: bool,
        theme_fg: Hsla,
        hero: &crate::heroui::HeroTokens,
        palettes: &ResolvedThemePalettes,
    ) -> Self {
        match menu_theme {
            crate::config::MenuTheme::Lynx => {
                // Lynx renders over DWM Acrylic (`--overlay` wash + blurred wallpaper). Use
                // foreground-tinted translucent hover/separator layers so highlights always read
                // cleanly over dark, warm, or accent-tinted Acrylic without opaque grey muddiness.
                let fg = hero.overlay_foreground;
                Self {
                    fg,
                    disabled_fg: fg.opacity(hero.disabled_opacity),
                    secondary_fg: fg.opacity(if is_dark { 0.66 } else { 0.64 }),
                    icon_fg: fg.opacity(if is_dark { 0.88 } else { 0.85 }),
                    check_fg: hero.accent_soft_foreground,
                    hover_bg: fg.opacity(if is_dark {
                        crate::ui_tweaks::LYNX_POPUP_HOVER_OPACITY_DARK
                    } else {
                        crate::ui_tweaks::LYNX_POPUP_HOVER_OPACITY_LIGHT
                    }),
                    hover_rim: None,
                    danger_fg: hero.danger_soft_foreground,
                    danger_hover_bg: hero.danger.opacity(if is_dark { 0.22 } else { 0.14 }),
                    danger_hover_rim: None,
                    divider_bg: fg.opacity(if is_dark {
                        crate::ui_tweaks::LYNX_POPUP_SEPARATOR_OPACITY_DARK
                    } else {
                        crate::ui_tweaks::LYNX_POPUP_SEPARATOR_OPACITY_LIGHT
                    }),
                }
            }
            crate::config::MenuTheme::LiquidGlass => {
                let fg = if is_dark {
                    hsla(0.0, 0.0, 0.99, 1.0)
                } else {
                    hsla(0.0, 0.0, 0.04, 1.0)
                };
                Self {
                    fg,
                    disabled_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.36)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.32)
                    },
                    secondary_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.64)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.56)
                    },
                    icon_fg: if is_dark {
                        hsla(0.0, 0.0, 0.96, 0.90)
                    } else {
                        hsla(0.0, 0.0, 0.08, 0.85)
                    },
                    check_fg: hero.accent_soft_foreground,
                    hover_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.09)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.055)
                    },
                    hover_rim: None,
                    danger_fg: hero.danger_soft_foreground,
                    danger_hover_bg: hero.danger.opacity(if is_dark { 0.22 } else { 0.14 }),
                    danger_hover_rim: Some(hero.danger.opacity(if is_dark { 0.34 } else { 0.28 })),
                    divider_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.14)
                    } else {
                        hsla(0.0, 0.0, 0.0, 0.10)
                    },
                }
            }
            crate::config::MenuTheme::SpatialUi => {
                let fg = if is_dark {
                    hsla(0.0, 0.0, 1.0, 0.96)
                } else {
                    hsla(0.61, 0.16, 0.08, 0.94)
                };
                Self {
                    fg,
                    disabled_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.34)
                    } else {
                        hsla(0.61, 0.12, 0.12, 0.32)
                    },
                    secondary_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.60)
                    } else {
                        hsla(0.61, 0.12, 0.16, 0.60)
                    },
                    icon_fg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.92)
                    } else {
                        hsla(0.61, 0.14, 0.12, 0.86)
                    },
                    check_fg: if is_dark {
                        hsla(0.58, 0.95, 0.72, 1.0)
                    } else {
                        hero.accent_soft_foreground
                    },
                    hover_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.16)
                    } else {
                        hsla(0.61, 0.18, 0.12, 0.095)
                    },
                    hover_rim: Some(if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.26)
                    } else {
                        hsla(0.61, 0.18, 0.18, 0.18)
                    }),
                    danger_fg: if is_dark {
                        hsla(0.985, 0.92, 0.68, 1.0)
                    } else {
                        hero.danger_soft_foreground
                    },
                    danger_hover_bg: if is_dark {
                        hsla(0.985, 0.86, 0.58, 0.24)
                    } else {
                        hero.danger.opacity(0.14)
                    },
                    danger_hover_rim: Some(if is_dark {
                        hsla(0.985, 0.92, 0.72, 0.36)
                    } else {
                        hero.danger.opacity(0.28)
                    }),
                    divider_bg: if is_dark {
                        hsla(0.0, 0.0, 1.0, 0.14)
                    } else {
                        hsla(0.61, 0.12, 0.18, 0.10)
                    },
                }
            }
            crate::config::MenuTheme::Material3Expressive => {
                let m3 = &palettes.m3;
                Self {
                    fg: m3.fg,
                    disabled_fg: m3.disabled_fg,
                    secondary_fg: m3.secondary_fg,
                    icon_fg: m3.icon_fg,
                    check_fg: m3.check_fg,
                    hover_bg: m3.hover_bg,
                    hover_rim: Some(m3.hover_rim),
                    danger_fg: m3.danger_fg,
                    danger_hover_bg: m3.danger_hover_bg,
                    danger_hover_rim: Some(m3.danger_hover_rim),
                    divider_bg: m3.divider_bg,
                }
            }
            crate::config::MenuTheme::BentoGrid => {
                let bento = &palettes.bento;
                Self {
                    fg: bento.fg,
                    disabled_fg: bento.disabled_fg,
                    secondary_fg: bento.secondary_fg,
                    icon_fg: bento.icon_fg,
                    check_fg: bento.check_fg,
                    hover_bg: bento.hover_bg,
                    hover_rim: Some(bento.hover_rim),
                    danger_fg: bento.danger_fg,
                    danger_hover_bg: bento.danger_hover_bg,
                    danger_hover_rim: Some(bento.danger_hover_rim),
                    divider_bg: bento.card_border,
                }
            }
            crate::config::MenuTheme::Minimalist => {
                let calm = &palettes.calm;
                Self {
                    fg: calm.fg,
                    disabled_fg: calm.disabled_fg,
                    secondary_fg: calm.secondary_fg,
                    icon_fg: calm.icon_fg,
                    check_fg: calm.check_fg,
                    hover_bg: calm.hover_bg,
                    hover_rim: None,
                    danger_fg: calm.danger_fg,
                    danger_hover_bg: calm.danger_hover_bg,
                    danger_hover_rim: None,
                    divider_bg: calm.divider_bg,
                }
            }
            crate::config::MenuTheme::TerminalMono => {
                let term = &palettes.term;
                Self {
                    fg: term.fg,
                    disabled_fg: term.disabled_fg,
                    secondary_fg: term.secondary_fg,
                    icon_fg: term.icon_fg,
                    check_fg: term.check_fg,
                    hover_bg: term.hover_bg,
                    hover_rim: Some(term.hover_rim),
                    danger_fg: term.danger_fg,
                    danger_hover_bg: term.danger_hover_bg,
                    danger_hover_rim: Some(term.danger_hover_rim),
                    divider_bg: term.divider_bg,
                }
            }
            crate::config::MenuTheme::Windows11 => {
                let hover = theme_fg.opacity(if is_dark {
                    crate::ui_tweaks::POPUP_HOVER_OPACITY_DARK
                } else {
                    crate::ui_tweaks::POPUP_HOVER_OPACITY_LIGHT
                });
                Self {
                    fg: theme_fg,
                    disabled_fg: theme_fg.opacity(0.38),
                    secondary_fg: theme_fg.opacity(0.62),
                    icon_fg: theme_fg.opacity(0.90),
                    check_fg: theme_fg.opacity(0.90),
                    hover_bg: hover,
                    hover_rim: None,
                    danger_fg: theme_fg,
                    danger_hover_bg: hover,
                    danger_hover_rim: None,
                    divider_bg: theme_fg.opacity(if is_dark {
                        crate::ui_tweaks::POPUP_DIVIDER_OPACITY_DARK
                    } else {
                        crate::ui_tweaks::POPUP_DIVIDER_OPACITY_LIGHT
                    }),
                }
            }
        }
    }
}


pub(super) fn edit_pill_shadow(is_dark: bool) -> Vec<BoxShadow> {
    vec![
        BoxShadow::new(
            px(0.),
            px(2.),
            hsla(0., 0., 0., if is_dark { 0.40 } else { 0.16 }),
        )
        .blur_radius(px(4.)),
        BoxShadow::new(
            px(0.),
            px(1.),
            hsla(0., 0., 0., if is_dark { 0.24 } else { 0.08 }),
        )
        .blur_radius(px(1.5)),
    ]
}

