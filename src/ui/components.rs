use super::*;

pub(super) fn scaled_surface_opacity(window_opacity: u8, default_layer: f32) -> f32 {
    let base = f32::from(window_opacity.min(100)) / 100.0;
    (base * (default_layer / 0.84)).clamp(0.0, 1.0)
}

pub(super) fn chrome_surface_bg(theme: &Theme, window_opacity: u8) -> Hsla {
    let hero = HeroTokens::for_theme(theme);
    if theme.is_dark() {
        hero.background
            .opacity(scaled_surface_opacity(window_opacity, 0.66))
    } else {
        hero.surface_secondary
            .opacity(scaled_surface_opacity(window_opacity, 0.72))
    }
}

pub(super) fn window_surface_bg(theme: &Theme, window_opacity: u8, default_layer: f32) -> Hsla {
    let hero = HeroTokens::for_theme(theme);
    let alpha = scaled_surface_opacity(window_opacity, default_layer);
    hero.background.opacity(alpha)
}

pub(super) fn card_surface_alpha(theme: &Theme, window_opacity: u8) -> f32 {
    let base = if theme.is_dark() {
        crate::ui_tweaks::SETTINGS_CARD_OPACITY_DARK
    } else {
        crate::ui_tweaks::SETTINGS_CARD_OPACITY_LIGHT
    };
    scaled_surface_opacity(window_opacity, base)
}


pub(super) fn sidebar_icon_btn(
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

pub(super) const DISCORD_INVITE_URL: &str = "https://discord.gg/e8rBzhtcnK";
pub(super) const PATREON_URL: &str = "https://www.patreon.com/LynxHub";

pub(super) fn rgb_to_hsla([r, g, b]: [u8; 3]) -> Hsla {
    Hsla::from(gpui_kit::Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    })
}

pub(super) fn sidebar_social_btn(
    id: impl Into<ElementId>,
    slug: &'static str,
    tooltip: &'static str,
    hover_rgb: [u8; 3],
    url: &'static str,
    btn_px: f32,
    icon_px: f32,
    use_side_tooltip: bool,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> AnyElement {
    let id = id.into();
    let (hero, focus_ring_enabled) = {
        let theme = cx.theme();
        (HeroTokens::for_theme(theme), theme.focus_ring)
    };
    let focus_handle = window
        .use_keyed_state((id.clone(), "sb-soc-focus"), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let focus_visible = focus_handle.is_focused(window)
        && window.last_input_was_keyboard()
        && focus_ring_enabled;
    let hovered_state =
        window.use_keyed_state((id.clone(), "sb-soc-hover"), cx, |_, _| false);
    let bounds_state = window.use_keyed_state((id.clone(), "sb-soc-bounds"), cx, |_, _| {
        Bounds::<Pixels>::default()
    });
    let is_hovered = *hovered_state.read(cx);
    let btn_bounds = *bounds_state.read(cx);

    let bg = HeroMotion::transition_color(
        (id.clone(), "sb-soc-bg"),
        if is_hovered {
            hero.fill_hover
        } else {
            hero.fill_hover.opacity(0.0)
        },
        HeroMotion::color_smooth(140),
        window,
        cx,
    );
    let fg = HeroMotion::transition_color(
        (id.clone(), "sb-soc-fg"),
        if is_hovered {
            rgb_to_hsla(hover_rgb)
        } else {
            hero.muted
        },
        HeroMotion::color_smooth(140),
        window,
        cx,
    );

    let hs = hovered_state.clone();
    let bs = bounds_state.clone();
    let side_tip = (use_side_tooltip && is_hovered).then(|| {
        HeroTooltip::side_anchored((id.clone(), "side-tip"), btn_bounds, tooltip, None, cx)
    });

    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(btn_px))
        .rounded_full()
        .bg(bg)
        .when(focus_visible, |this| this.shadow(hero.focus_ring_shadows()))
        .track_focus(&focus_handle.tab_stop(true))
        .cursor_pointer()
        .when(use_side_tooltip, |this| {
            this.on_prepaint(move |bounds, _, cx| {
                if *bs.read(cx) != bounds {
                    bs.update(cx, |b, _| *b = bounds);
                }
            })
        })
        .on_hover(move |hovered, _, cx| {
            hs.update(cx, |h, cx| {
                if *h != *hovered {
                    *h = *hovered;
                    cx.notify();
                }
            });
        })
        .on_click(move |_, _, _| updater::open_url(url))
        .when(!use_side_tooltip, |this| {
            this.tooltip(move |window, cx| HeroTooltip::new(tooltip).build(window, cx))
        })
        .when_some(side_tip, |this, tip| this.child(tip))
        .child(icons::brand_icon(slug).size(px(icon_px)).text_color(fg))
        .into_any_element()
}


/// Creates a calm vertical modified-from-default bar aligned to a row's logical start edge.
pub(super) fn mod_dot(
    id: impl Into<ElementId>,
    modified: bool,
    s: &'static Strings,
) -> HeroModifiedBar {
    HeroModifiedBar::row(id, modified, s.modified_from_default)
}

/// Creates a resettable vertical modified-from-default bar for a settings row.
pub(super) fn mod_bar_reset(
    id: impl Into<ElementId>,
    modified: bool,
    s: &'static Strings,
    on_reset: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> HeroModifiedBar {
    HeroModifiedBar::row(id, modified, s.reset_to_default).on_reset(on_reset)
}

/// Creates a resettable inline vertical modified-from-default bar before a section/block title.
pub(super) fn mod_inline_reset(
    id: impl Into<ElementId>,
    modified: bool,
    s: &'static Strings,
    on_reset: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> HeroModifiedBar {
    HeroModifiedBar::inline(id, modified, s.reset_to_default).on_reset(on_reset)
}

/// Renders a title element preceded inline (RTL-aware) by an optional [`HeroModifiedBar`].
pub(super) fn title_with_mod(
    title: impl IntoElement,
    bar: Option<HeroModifiedBar>,
    rtl: bool,
) -> AnyElement {
    let Some(bar) = bar else {
        return title.into_any_element();
    };
    h_flex()
        .w_full()
        .min_w_0()
        .items_center()
        .when(rtl, |r| r.flex_row_reverse())
        .child(bar)
        .child(div().min_w_0().child(title))
        .into_any_element()
}

pub(super) fn new_item_dot() -> AnyElement {
    HeroBadge::dot()
        .color(HeroBadgeColor::New)
        .dot_size(px(7.))
        .into_any_element()
}

pub(super) fn new_item_chip(s: &'static Strings) -> AnyElement {
    HeroChip::new(s.badge_new)
        .color(HeroChipColor::New)
        .variant(HeroChipVariant::Soft)
        .sm()
        .into_any_element()
}

pub(super) fn with_new_dot(
    trailing: Option<AnyElement>,
    is_new: bool,
    cx: &App,
) -> Option<AnyElement> {
    if !is_new {
        return trailing;
    }
    Some(match trailing {
        Some(el) => h_flex()
            .flex_row_dir(cx)
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .child(el)
            .child(new_item_dot())
            .into_any_element(),
        None => new_item_dot(),
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn nav_setting_row(
    id: impl Into<ElementId>,
    icon_slug: &'static str,
    accent: bool,
    title: &'static str,
    description: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    mod_dot: Option<HeroModifiedBar>,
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
        mod_dot,
        round_top,
        round_bottom,
        false,
        on_click,
        window,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn nav_setting_row_styled(
    id: impl Into<ElementId>,
    icon_slug: &'static str,
    accent: bool,
    title: &'static str,
    description: impl Into<SharedString>,
    trailing: Option<AnyElement>,
    mod_dot: Option<HeroModifiedBar>,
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
        .relative()
        .track_focus(&focus_handle)
        .accessibility_label(title)
        .cursor_pointer()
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
        .when_some(mod_dot, |this, bar| this.child(bar))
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
pub(super) fn tool_switch_nav_row(
    id: impl Into<ElementId>,
    switch_id: impl Into<ElementId>,
    icon_slug: &'static str,
    title: &'static str,
    description: impl Into<SharedString>,
    checked: bool,
    new_dot: bool,
    mod_dot: Option<HeroModifiedBar>,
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
        .relative()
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
        .when_some(mod_dot, |this, bar| this.child(bar))
        .child(
            BaseButton::new(id.clone())
                .track_focus(&focus_handle)
                .accessibility_label(title)
                .cursor_pointer()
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
                .flex_row_dir(cx)
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .py_2()
                .when(new_dot, |this| this.child(new_item_dot()))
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
                .cursor_pointer()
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

    let close_entity = app_entity.clone();
    let header = h_flex()
        .flex_row_dir(cx)
        .w_full()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_base()
                .font_weight(FontWeight::MEDIUM)
                .line_height(relative(1.4))
                .text_color(hero.foreground)
                .text_start(cx)
                .child(crate::i18n::rtl_text(s.page_shortcuts_title, rtl)),
        )
        .child(
            HeroCloseButton::new("shortcuts-dialog-close")
                .md()
                .on_click(move |_, window, cx| {
                    window.close_dialog(cx);
                    close_entity.update(cx, |this, cx| {
                        this.shortcuts_dialog_id = None;
                        this.focus_handle.focus(window, cx);
                    });
                }),
        );

    dialog
        .centered()
        .w(px(580.))
        .bg(hero.overlay)
        .rounded(hero.radius.xxxl)
        .border_0()
        .shadow(hero.overlay_shadow())
        .p_6()
        .close_button(false)
        .title(header)
        .child(body)
}


pub(super) fn optional_icon_setting_row(
    icon_slug: &'static str,
    title: &'static str,
    description: &'static str,
    enabled: bool,
    mod_dot: Option<HeroModifiedBar>,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> AnyElement {
    let hero = HeroTokens::for_theme(theme);
    h_flex()
        .relative()
        .w_full()
        .justify_between()
        .items_center()
        .gap_4()
        .when(rtl, |this| this.flex_row_reverse())
        .when_some(mod_dot, |this, bar| {
            this.child(bar.edge_offset(px(-16.)))
        })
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


pub(super) fn section_block_mod(
    title: &'static str,
    mod_dot: Option<HeroModifiedBar>,
    content: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let hero = HeroTokens::for_theme(theme);
    v_flex()
        .w_full()
        .gap_2()
        .child(title_with_mod(
            div()
                .text_xs()
                .font_medium()
                .text_color(hero.muted)
                .when(rtl, |this| this.text_right())
                .child(title),
            mod_dot,
            rtl,
        ))
        .child(content)
}

pub(super) fn section_block(
    title: &'static str,
    content: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    section_block_mod(title, None, content, theme, rtl)
}

pub(super) fn opacity_slider_control(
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

pub(super) fn settings_card(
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

pub(super) fn setting_icon_badge(icon: Icon, accent: bool, theme: &Theme) -> impl IntoElement {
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

pub(super) fn hero_setting_row(
    icon: Icon,
    accent: bool,
    title: &'static str,
    description: &'static str,
    mod_dot: Option<HeroModifiedBar>,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    hero_setting_row_owned(
        icon,
        accent,
        title,
        description.to_string(),
        mod_dot,
        control,
        theme,
        rtl,
    )
}

pub(super) fn hero_setting_row_owned(
    icon: Icon,
    accent: bool,
    title: &'static str,
    description: String,
    mod_dot: Option<HeroModifiedBar>,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let hero = HeroTokens::for_theme(theme);
    h_flex()
        .relative()
        .w_full()
        .justify_between()
        .items_center()
        .gap_4()
        .when(rtl, |this| this.flex_row_reverse())
        .when_some(mod_dot, |this, bar| {
            this.child(bar.edge_offset(px(-16.)))
        })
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

pub(super) fn icon_setting_row(
    icon_slug: &'static str,
    title: &'static str,
    description: &'static str,
    mod_dot: Option<HeroModifiedBar>,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    hero_setting_row(
        icons::solar_linear_icon(icon_slug),
        false,
        title,
        description,
        mod_dot,
        control,
        theme,
        rtl,
    )
}

pub(super) fn setting_row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    setting_row_owned(title, description.to_string(), control, theme, rtl)
}

pub(super) fn setting_row_owned(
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

pub(super) fn combo_hint(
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
pub(super) fn rtl_safe_text(text: impl Into<SharedString>, rtl: bool) -> SharedString {
    let text = text.into();
    if rtl && has_rtl_script(text.as_ref()) {
        crate::i18n::rtl_text(text, true)
    } else {
        text
    }
}

pub(super) fn mono_value(id: &'static str, value: String, theme: &Theme, rtl: bool) -> AnyElement {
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

pub(super) fn format_elapsed_us(us: u64) -> String {
    if us < 9_950 {
        format!("{:.1} ms", us as f64 / 1000.0)
    } else {
        format!("{} ms", rounded_display_ms(us))
    }
}

pub(super) fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
