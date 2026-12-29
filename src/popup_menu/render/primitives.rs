use super::*;

pub(super) fn render_drag_grip(id: (&'static str, u64), color: Hsla, is_grabbing: bool) -> AnyElement {
    let dot = || div().size(px(2.5)).rounded_full().bg(color);
    let col = || v_flex().gap(px(2.5)).child(dot()).child(dot()).child(dot());
    h_flex()
        .id(id)
        .w(px(14.))
        .h(px(16.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(2.5))
        .cursor(if is_grabbing {
            CursorStyle::ClosedHand
        } else {
            CursorStyle::OpenHand
        })
        .on_hover(|hovered, _, _| {
            GRIP_HOVERED.store(*hovered, Ordering::Release);
            let cur = GRAB_CURSOR_STATE.load(Ordering::Acquire);
            if cur != GRAB_CURSOR_CLOSED {
                set_grab_cursor_mode(if *hovered {
                    GRAB_CURSOR_OPEN
                } else {
                    GRAB_CURSOR_DEFAULT
                });
            }
        })
        .child(col())
        .child(col())
        .into_any_element()
}

/// Synchronously decodes `.ico` bytes into a cached `Arc<RenderImage>` so `img(...)` paints on
/// Frame 0 with zero async-decode blank flash and reuses the same GPU texture across updates.
pub(in crate::popup_menu) fn decode_ico_cached(
    cache: &mut HashMap<u64, Arc<RenderImage>>,
    bytes: &[u8],
    cx: &App,
) -> Option<Arc<RenderImage>> {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(cached) = cache.get(&key) {
        return Some(Arc::clone(cached));
    }
    let decoded = Image::from_bytes(ImageFormat::Ico, bytes.to_vec())
        .to_image_data(cx.svg_renderer())
        .ok()?;
    if cache.len() >= MAX_ICON_CACHE {
        cache.clear();
    }
    cache.insert(key, Arc::clone(&decoded));
    Some(decoded)
}

pub(in crate::popup_menu) fn build_top_images(
    cache: &mut HashMap<u64, Arc<RenderImage>>,
    actions: &[TopAction],
    cx: &App,
) -> Vec<Option<Arc<RenderImage>>> {
    actions
        .iter()
        .map(|a| match &a.icon {
            Some(MenuIcon::Ico(bytes)) => decode_ico_cached(cache, bytes, cx),
            _ => None,
        })
        .collect()
}

pub(in crate::popup_menu) fn sync_panel_glass_layer(
    hwnd_raw: isize,
    backdrop: Option<&crate::liquid_glass::ScreenBackdrop>,
    menu_theme: crate::config::MenuTheme,
    adapt_accent: bool,
    accent_palette: Option<crate::registry::WindowsAccentPalette>,
    menu_opacity: u8,
    rect: (i32, i32, i32, i32),
    scale: f32,
    cx: &App,
) {
    if hwnd_raw == 0 {
        return;
    }
    let Some(style) = crate::liquid_glass::GlassStyle::from_menu_theme(menu_theme) else {
        crate::liquid_glass::clear_panel_glass_layer(hwnd_raw);
        return;
    };
    let Some(backdrop) = backdrop else {
        crate::liquid_glass::clear_panel_glass_layer(hwnd_raw);
        return;
    };
    let is_dark = cx.theme().is_dark();
    let tint_rgb = if adapt_accent
        && let Some(palette) = accent_palette
    {
        let (r, g, b) = if is_dark { palette.dark } else { palette.light };
        Some([
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
        ])
    } else {
        None
    };
    crate::liquid_glass::set_panel_glass_layer(
        hwnd_raw,
        backdrop,
        rect,
        scale,
        crate::liquid_glass::GlassParams {
            style,
            is_dark,
            menu_opacity,
            tint_rgb,
        },
    );
}

pub(in crate::popup_menu) fn build_level_images(
    cache: &mut HashMap<u64, Arc<RenderImage>>,
    items: &[MenuEntry],
    cx: &App,
) -> Vec<Option<Arc<RenderImage>>> {
    items
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item {
                icon: Some(MenuIcon::Ico(bytes)),
                ..
            }
            | MenuEntry::Submenu {
                icon: Some(MenuIcon::Ico(bytes)),
                ..
            } => decode_ico_cached(cache, bytes, cx),
            _ => None,
        })
        .collect()
}

pub(super) fn render_check_indicator(
    checked: bool,
    radio: bool,
    icon_color: gpui_kit::Hsla,
    icon_pack: crate::config::IconPack,
    solar_icon_style: crate::config::SolarIconStyle,
    cx: &App,
) -> AnyElement {
    let inner = if checked && radio {
        div()
            .size(px(5.))
            .rounded_full()
            .bg(icon_color)
            .into_any_element()
    } else if checked {
        crate::icons::render_menu_icon(
            crate::icons::MenuIconKind::Check,
            icon_pack,
            solar_icon_style,
            px(13.),
            icon_color,
            None,
            cx,
        )
    } else {
        div().size(px(16.)).into_any_element()
    };

    h_flex()
        .w(px(16.))
        .h(px(16.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_icon_slot(
    icon: Option<&MenuIcon>,
    cached_image: Option<&Arc<RenderImage>>,
    label: &str,
    checked: bool,
    radio: bool,
    separate_check_gutter: bool,
    disabled: bool,
    icon_color: gpui_kit::Hsla,
    solar_secondary_color: Option<gpui_kit::Hsla>,
    icon_pack: crate::config::IconPack,
    solar_icon_style: crate::config::SolarIconStyle,
    cx: &App,
) -> AnyElement {
    let inner = if let Some(image) = cached_image {
        let el = img(Arc::clone(image))
            .size(px(16.))
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain);
        if disabled {
            el.opacity(0.42).into_any_element()
        } else {
            el.into_any_element()
        }
    } else if let Some(MenuIcon::Named(name)) = icon
        && let Some(kind) = crate::icons::MenuIconKind::from_named(name)
    {
        crate::icons::render_menu_icon(
            kind,
            icon_pack,
            solar_icon_style,
            px(16.),
            icon_color,
            solar_secondary_color,
            cx,
        )
    } else if !separate_check_gutter && checked {
        return render_check_indicator(checked, radio, icon_color, icon_pack, solar_icon_style, cx);
    } else if !radio && let Some(kind) = crate::icons::MenuIconKind::from_label(label) {
        crate::icons::render_menu_icon(
            kind,
            icon_pack,
            solar_icon_style,
            px(16.),
            icon_color,
            solar_secondary_color,
            cx,
        )
    } else {
        div().size(px(16.)).into_any_element()
    };

    h_flex()
        .w(px(16.))
        .h(px(16.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

pub(super) fn render_menu_separator(
    metrics: MenuMetrics,
    divider_bg: Hsla,
    menu_theme: crate::config::MenuTheme,
) -> AnyElement {
    let my = px(((metrics.sep_height - 1.0) * 0.5).max(1.0));
    match menu_theme {
        crate::config::MenuTheme::Windows11 => {
            // Full-bleed edge-to-edge separator matching Windows 11 MenuFlyout.
            div()
                .w_full()
                .h(px(1.))
                .my(my)
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::Lynx => {
            // HeroUI Dropdown inset separator (`ms-[3%] w-[94%] rounded-sm bg-separator`).
            div()
                .mx(px(10.))
                .h(px(1.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::LiquidGlass => {
            // Glossy inset hairline centered inside the glass frame.
            div()
                .mx(px(14.))
                .h(px(1.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::SpatialUi => {
            // Wide-inset floating hairline matching visionOS spatial depth.
            div()
                .mx(px(18.))
                .h(px(1.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::Material3Expressive => {
            // Bold, friendly 2px pill divider matching Material 3 Expressive geometry.
            let my = px(((metrics.sep_height - 2.0) * 0.5).max(1.0));
            div()
                .mx(px(20.))
                .h(px(2.))
                .my(my)
                .rounded_full()
                .bg(divider_bg)
                .into_any_element()
        }
        crate::config::MenuTheme::BentoGrid => {
            // Bento Grid splits sections into distinct cards; keep an empty spacer for fallback slots.
            div().h(px(metrics.sep_height)).into_any_element()
        }
        crate::config::MenuTheme::Minimalist | crate::config::MenuTheme::TerminalMono => {
            // Crisp full-width 1px hairline joining the outer border cleanly.
            div()
                .w_full()
                .h(px(1.))
                .my(my)
                .bg(divider_bg)
                .into_any_element()
        }
    }
}

pub(super) fn render_hotkey_keycap(
    mnemonic: char,
    disabled: bool,
    fg: Hsla,
    is_dark: bool,
    menu_theme: crate::config::MenuTheme,
    hero: &crate::heroui::HeroTokens,
    palettes: &ResolvedThemePalettes,
) -> AnyElement {
    let label: String = mnemonic.to_uppercase().collect();
    let (bg, border, text_color, radius) = match menu_theme {
        crate::config::MenuTheme::Lynx => (
            fg.opacity(if disabled {
                0.04
            } else if is_dark {
                0.10
            } else {
                0.06
            }),
            fg.opacity(if disabled {
                0.08
            } else if is_dark {
                0.18
            } else {
                0.14
            }),
            fg.opacity(if disabled {
                hero.disabled_opacity * 0.72
            } else {
                0.70
            }),
            hero.radius.md,
        ),
        crate::config::MenuTheme::LiquidGlass | crate::config::MenuTheme::SpatialUi => (
            if is_dark {
                hsla(0.0, 0.0, 1.0, if disabled { 0.05 } else { 0.12 })
            } else {
                fg.opacity(if disabled { 0.03 } else { 0.065 })
            },
            if is_dark {
                hsla(0.0, 0.0, 1.0, if disabled { 0.10 } else { 0.24 })
            } else {
                fg.opacity(if disabled { 0.08 } else { 0.16 })
            },
            fg.opacity(if disabled { 0.34 } else { 0.76 }),
            px(9999.),
        ),
        crate::config::MenuTheme::Material3Expressive => {
            let m3 = &palettes.m3;
            (
                if is_dark { m3.surface_high } else { m3.surface }.opacity(if disabled {
                    0.45
                } else {
                    1.0
                }),
                m3.outline.opacity(if disabled { 0.30 } else { 0.85 }),
                m3.fg.opacity(if disabled { 0.35 } else { 0.84 }),
                px(9999.),
            )
        }
        crate::config::MenuTheme::BentoGrid => {
            let bento = &palettes.bento;
            (
                bento.chip_bg.opacity(if disabled { 0.45 } else { 1.0 }),
                bento.card_border.opacity(if disabled { 0.35 } else { 0.90 }),
                bento.fg.opacity(if disabled { 0.35 } else { 0.78 }),
                px(6.),
            )
        }
        crate::config::MenuTheme::Minimalist => (
            hsla(
                0.0,
                0.0,
                if is_dark { 1.0 } else { 0.0 },
                if disabled { 0.02 } else { 0.045 },
            ),
            hsla(
                0.0,
                0.0,
                if is_dark { 1.0 } else { 0.0 },
                if disabled { 0.06 } else { 0.14 },
            ),
            fg.opacity(if disabled { 0.30 } else { 0.64 }),
            px(3.),
        ),
        crate::config::MenuTheme::TerminalMono => {
            let term = &palettes.term;
            (
                term.hover_bg.opacity(if disabled { 0.25 } else { 0.90 }),
                term.border.opacity(if disabled { 0.30 } else { 0.90 }),
                term.fg.opacity(if disabled { 0.32 } else { 0.88 }),
                px(0.),
            )
        }
        crate::config::MenuTheme::Windows11 => (
            fg.opacity(if disabled {
                0.04
            } else if is_dark {
                0.09
            } else {
                0.06
            }),
            fg.opacity(if disabled {
                0.07
            } else if is_dark {
                0.15
            } else {
                0.12
            }),
            fg.opacity(if disabled { 0.32 } else { 0.68 }),
            px(crate::ui_tweaks::POPUP_ITEM_RADIUS_PX),
        ),
    };
    h_flex()
        .flex_shrink_0()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .items_center()
        .justify_center()
        .rounded(radius)
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(10.5))
        .font_medium()
        .text_color(text_color)
        .child(label)
        .into_any_element()
}

pub(super) fn render_menu_label(
    label: &str,
    mnemonic: Option<char>,
    accent_color: Option<Hsla>,
    rtl: bool,
) -> AnyElement {
    if let Some(m) = mnemonic {
        let target = lowercase_char(m);
        if let Some((byte_idx, ch)) = label
            .char_indices()
            .find(|(_, c)| lowercase_char(*c) == target)
        {
            let range = byte_idx..(byte_idx + ch.len_utf8());
            let style = if let Some(color) = accent_color {
                HighlightStyle {
                    color: Some(color),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                }
            } else {
                HighlightStyle {
                    underline: Some(UnderlineStyle {
                        thickness: px(1.0),
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            };
            return div()
                .truncate()
                .min_w_0()
                .when(rtl, |this| this.text_right())
                .child(
                    StyledText::new(SharedString::from(label.to_owned()))
                        .with_highlights([(range, style)]),
                )
                .into_any_element();
        }
    }
    div()
        .truncate()
        .min_w_0()
        .when(rtl, |this| this.text_right())
        .child(SharedString::from(label.to_owned()))
        .into_any_element()
}

pub(super) fn wrap_staggered(
    el: AnyElement,
    row_idx: usize,
    total_rows: usize,
    anim_id: u64,
    anim_dir: (f32, f32),
    duration: Duration,
) -> AnyElement {
    let order_idx = if anim_dir.1 > 0.0 {
        total_rows.saturating_sub(1).saturating_sub(row_idx)
    } else {
        row_idx
    };
    let delay = (order_idx.min(10) as f32) * 0.055;
    div()
        .w_full()
        .child(el)
        .with_animation(
            ("menu-row-stagger", anim_id ^ ((row_idx as u64) << 48)),
            Animation::new(duration),
            move |wrapper, delta| {
                let local = ((delta - delay) / (1.0 - delay)).clamp(0.0, 1.0);
                let eased = 1.0 - (1.0 - local).powi(3);
                let rem = 1.0 - eased;
                wrapper
                    .opacity(eased)
                    .ml(px(anim_dir.0 * 6.0 * rem))
                    .mt(px(anim_dir.1 * 8.0 * rem))
            },
        )
        .into_any_element()
}
