use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::{
    Button as BaseButton, Collapsible, ElementExt as _, InteractiveElementExt as _,
    LogicalStyledExt as _, Scrollbar, ScrollbarPlacement, StyledExt as _, motion::transition,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Theme, TitleBar, WindowExt as _, dialog::Dialog, h_flex,
    slider::SliderState, tooltip::Tooltip, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, BoxShadow, Context, ElementId, Entity,
    FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, InteractiveText,
    IntoElement, KeyDownEvent, ObjectFit, ParentElement as _, Pixels, Rgba, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, StrikethroughStyle, Styled as _,
    StyledImage as _, StyledText, UnderlineStyle, Window, div, hsla, img,
    prelude::FluentBuilder as _, px, relative, rems,
};

use crate::heroui::{
    HeroAlert, HeroAlertDialog, HeroBadge, HeroBadgeAnchor, HeroBadgeColor, HeroBreadcrumbItem, HeroBreadcrumbs, HeroButton, HeroCard, HeroCheckbox, HeroCheckboxCard,
    HeroCheckboxGroup, HeroChip, HeroChipColor, HeroChipVariant, HeroCloseButton, HeroColorPicker,
    HeroColorSwatchPicker, HeroDescriptionList, HeroDisclosure, HeroKbd, HeroLink, HeroListBox,
    HeroListBoxItem, HeroListBoxSection, HeroMeter, HeroMeterColor, HeroModifiedBar, HeroMotion, HeroProgressBar,
    HeroProgressColor, HeroRadioCard, HeroRadioGroup, HeroScrollShadow, HeroSearchField,
    HeroSelect, HeroSeparator, HeroSlider, HeroSpinner, HeroSwatchSize, HeroSwitch, HeroTable,
    HeroTableAlign, HeroTableColumn, HeroTableRow, HeroTableSortDirection, HeroTextField,
    HeroToast, HeroToggleButton, HeroToggleButtonGroup, HeroTokens, HeroTooltip,
};
use crate::{
    FocusSearch, LynxMenuApp, NavAppearance, NavBack, NavExtensions, NavGeneral, NavGoTo,
    NavMenuTools, NavSystem, NavUpdates, OpenShortcuts, QuitApp, ToggleSidebar,
    i18n::{Language, Strings},
    icons, registry, updater,
};

mod appearance;
mod components;
mod extensions;
mod general;
mod go_to;
mod menu_tools;
mod modified;
mod nav;
mod new_items;
mod system;
mod updates;
#[cfg(test)]
mod tests;

pub(crate) use components::build_shortcuts_dialog;
use components::*;
pub(crate) use extensions::{ExtensionFilter, ExtensionSortColumn};
use extensions::*;
use general::*;
use go_to::*;
use menu_tools::*;
use modified::*;
pub(crate) use nav::{
    AppPage, AppearanceSubPage, GoToSubPage, MenuToolsSubPage, SearchTarget,
    SystemSubPage, search_settings_entries,
};
use nav::*;
pub(crate) use new_items::{
    NewItemLocation, has_new_in_location, has_new_in_page,
    is_item_new as is_new_setting_item, mark_location_seen as mark_new_location_seen,
};
use appearance::*;
use system::*;
use updates::*;

pub(crate) fn render_app(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let inactive_t = transition(
        "lynx-window-inactive",
        if window.is_window_active() {
            0.0_f32
        } else {
            1.0_f32
        },
        HeroMotion::color_smooth(180),
        window,
        cx,
    );
    let dialog_open = window.has_active_dialog(cx);
    let backdrop_t = transition(
        "lynx-dialog-backdrop",
        if dialog_open { 1.0_f32 } else { 0.0_f32 },
        HeroMotion::out(if dialog_open { 150 } else { 100 }),
        window,
        cx,
    );
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let rtl = app.is_rtl();
    let chrome_bg = chrome_surface_bg(theme, app.window_opacity);

    v_flex()
        .relative()
        .size_full()
        .bg(chrome_bg)
        .font_family(theme.font_family.clone())
        .text_color(hero.foreground)
        .track_focus(&app.focus_handle)
        .key_context("LynxMenuApp")
        .on_action(
            cx.listener(|this, _: &NavGeneral, _, cx| this.select_page(AppPage::General, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavAppearance, _, cx| this.select_page(AppPage::Appearance, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavMenuTools, _, cx| this.select_page(AppPage::MenuTools, cx)),
        )
        .on_action(cx.listener(|this, _: &NavGoTo, _, cx| this.select_page(AppPage::GoTo, cx)))
        .on_action(cx.listener(|this, _: &NavExtensions, _, cx| {
            this.select_page(AppPage::Extensions, cx);
        }))
        .on_action(
            cx.listener(|this, _: &NavSystem, _, cx| this.select_page(AppPage::System, cx)),
        )
        .on_action(
            cx.listener(|this, _: &NavUpdates, _, cx| this.select_page(AppPage::Updates, cx)),
        )
        .on_action(cx.listener(|this, _: &NavBack, window, cx| this.navigate_back(window, cx)))
        .on_action(cx.listener(|this, _: &OpenShortcuts, window, cx| {
            this.open_shortcuts_dialog(window, cx);
        }))
        .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
            this.focus_sidebar_search(window, cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| {
            this.toggle_sidebar_collapsed(window, cx);
        }))
        .on_action(cx.listener(|this, _: &QuitApp, _, cx| this.quit_app(cx)))
        .child(render_title_bar(app, inactive_t, cx))
        .child(
            h_flex()
                .relative()
                .items_stretch()
                .flex_1()
                .min_h_0()
                .opacity(1.0 - 0.03 * inactive_t)
                .when(rtl, |this| this.flex_row_reverse())
                .child(render_sidebar(app, window, cx))
                .child(render_main_pane(app, window, cx))
                .when(backdrop_t > 0.001, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(hero.backdrop.opacity(hero.backdrop.a * backdrop_t)),
                    )
                }),
        )
        .child(app.toast_host.clone())
}


fn render_title_bar(
    app: &LynxMenuApp,
    inactive_t: f32,
    cx: &Context<LynxMenuApp>,
) -> impl IntoElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let title_alpha = 1.0 - 0.45 * inactive_t;

    // Keep TitleBar strictly non-interactive so Windows HTCAPTION dragging works across the bar.
    TitleBar::new()
        .bg(gpui_kit::transparent_black())
        .border_b_0()
        .text_color(hero.foreground.opacity(title_alpha))
        .child(
            h_flex()
                .w_full()
                .flex_row_dir(cx)
                .gap_2()
                .items_center()
                .opacity(title_alpha)
                .when_some(app.brand_icon.clone(), |this, icon| {
                    this.child(
                        img(icon)
                            // Raster brand icon boundary (18x18 DIP matches native Win11 caption icon).
                            .size(px(18.))
                            .object_fit(ObjectFit::Contain)
                            .flex_shrink_0(),
                    )
                })
                .child(div().text_sm().font_semibold().child("LynxMenu")),
        )
}


fn render_sidebar(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let page = app.active_page;
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let hero = HeroTokens::for_theme(cx.theme());

    let target_w = if app.sidebar_collapsed {
        crate::ui_tweaks::SIDEBAR_COLLAPSED_WIDTH_PX
    } else {
        crate::ui_tweaks::SIDEBAR_WIDTH_PX
    };
    let sidebar_w = transition(
        "lynx-sidebar-width",
        target_w,
        HeroMotion::fluid(crate::ui_tweaks::SIDEBAR_COLLAPSE_ANIM_MS),
        window,
        cx,
    );
    let is_rail =
        app.sidebar_collapsed || sidebar_w < crate::ui_tweaks::SIDEBAR_COLLAPSED_WIDTH_PX + 56.0;

    let has_update = app.update_state.available_info().is_some();
    let has_ready_update = app.update_state.ready_info().is_some();
    let is_searching = !is_rail && !app.sidebar_search_query.trim().is_empty();

    let collapse_slug = if rtl == app.sidebar_collapsed {
        "alt-arrow-left"
    } else {
        "alt-arrow-right"
    };
    let collapse_tip = if app.sidebar_collapsed {
        s.sidebar_expand
    } else {
        s.sidebar_collapse
    };

    let collapse_btn = sidebar_icon_btn(
        "sidebar-collapse-toggle",
        icons::solar_linear_icon(collapse_slug),
        SharedString::from(collapse_tip),
        Some("Ctrl+B"),
        !is_rail,
        cx.listener(|this, _, window, cx| {
            this.toggle_sidebar_collapsed(window, cx);
        }),
        window,
        cx,
    );

    let top_bar = if is_rail {
        let search_btn = sidebar_icon_btn(
            "sidebar-rail-search",
            icons::solar_linear_icon("minimalistic-magnifier"),
            SharedString::from(s.shortcut_search_title),
            Some("Ctrl+K"),
            false,
            cx.listener(|this, _, window, cx| {
                this.focus_sidebar_search(window, cx);
            }),
            window,
            cx,
        );
        v_flex()
            .w_full()
            .items_center()
            .px_2()
            .pt_1p5()
            .pb_2p5()
            .gap_1()
            .child(collapse_btn)
            .child(search_btn)
            .into_any_element()
    } else {
        let entity_key = cx.entity().clone();
        let entity_clear = cx.entity().clone();
        h_flex()
            .flex_row_dir(cx)
            .w_full()
            .items_center()
            .px_3()
            .pt_1p5()
            .pb_3()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(
                    HeroSearchField::new("lynx-sidebar-search", &app.sidebar_search_input)
                        .secondary()
                        .placeholder(s.sidebar_search_placeholder)
                        .shortcut_hint("Ctrl K")
                        .on_clear(move |window, cx| {
                            entity_clear.update(cx, |this, cx| {
                                this.clear_sidebar_search(window, cx);
                            });
                        })
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            match ev.keystroke.key.as_str() {
                                "down" => {
                                    cx.stop_propagation();
                                    entity_key.update(cx, |this, cx| {
                                        this.move_sidebar_search_highlight(1, cx);
                                    });
                                }
                                "up" => {
                                    cx.stop_propagation();
                                    entity_key.update(cx, |this, cx| {
                                        this.move_sidebar_search_highlight(-1, cx);
                                    });
                                }
                                "escape" => {
                                    cx.stop_propagation();
                                    entity_key.update(cx, |this, cx| {
                                        this.clear_sidebar_search(window, cx);
                                    });
                                }
                                _ => {}
                            }
                        }),
                ),
            )
            .child(collapse_btn)
            .into_any_element()
    };

    let list_group = if is_rail {
        "lynxmenu-sidebar-rail"
    } else {
        "lynxmenu-sidebar-list"
    };

    let nav_item = |id: &'static str,
                    target: AppPage,
                    dot_color: Option<HeroBadgeColor>,
                    cx: &mut Context<LynxMenuApp>| {
        let selected = page == target;
        let label = target.title(s);
        let icon = icons::solar_ui_icon(target.solar_icon_slug(), selected);

        let mut item = HeroListBoxItem::new(id, label)
            .layout_group(list_group)
            .selected(selected)
            .icon_only(is_rail)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_page(target, cx);
            }));

        if is_rail {
            item = item
                .tooltip(label)
                .tooltip_shortcut(target.shortcut_label());
            if let Some(color) = dot_color {
                let icon_color = if selected {
                    hero.accent_soft_foreground
                } else {
                    hero.muted
                };
                item = item.leading(
                    HeroBadgeAnchor::new(icon.size(px(18.)).text_color(icon_color))
                        .badge(HeroBadge::dot().color(color).dot_size(px(7.))),
                );
            } else {
                item = item.icon(icon);
            }
        } else {
            item = item.icon(icon);
            if let Some(color) = dot_color {
                item = item.trailing(HeroBadge::dot().color(color).dot_size(px(7.)));
            }
        }
        item
    };

    let nav_body = if is_searching {
        let hits = search_settings_entries(&app.sidebar_search_query, app.language);
        if hits.is_empty() {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .px_3()
                .py_8()
                .gap_2()
                .child(
                    icons::solar_linear_icon("minimalistic-magnifier")
                        .size(px(20.))
                        .text_color(hero.muted.opacity(0.65)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .text_color(hero.muted)
                        .child(s.sidebar_search_empty),
                )
                .into_any_element()
        } else {
            let highlighted_ix = app.sidebar_search_highlight.min(hits.len() - 1);
            let mut results = HeroListBox::new("lynxmenu-sidebar-search-results");
            for (ix, hit) in hits.into_iter().enumerate() {
                let target = hit.target;
                results = results.child(
                    HeroListBoxItem::new(hit.id, hit.label)
                        .icon(icons::solar_ui_icon(target.solar_icon_slug(), false))
                        .description(target.subtitle(s))
                        .highlighted(ix == highlighted_ix)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.commit_sidebar_search_result(target, window, cx);
                        })),
                );
            }
            div().w_full().px_3().child(results).into_any_element()
        }
    } else {
        let new_dot = |target: AppPage| {
            app.has_new_in_page(target).then_some(HeroBadgeColor::New)
        };
        let updates_dot = if has_update {
            Some(HeroBadgeColor::Accent)
        } else {
            new_dot(AppPage::Updates)
        };

        let primary_section = HeroListBoxSection::new()
            .child(nav_item(
                "nav-general",
                AppPage::General,
                new_dot(AppPage::General),
                cx,
            ))
            .child(nav_item(
                "nav-appearance",
                AppPage::Appearance,
                new_dot(AppPage::Appearance),
                cx,
            ))
            .child(nav_item(
                "nav-menu-tools",
                AppPage::MenuTools,
                new_dot(AppPage::MenuTools),
                cx,
            ))
            .child(nav_item(
                "nav-go-to",
                AppPage::GoTo,
                new_dot(AppPage::GoTo),
                cx,
            ));

        let utility_section = HeroListBoxSection::new()
            .separator_before(true)
            .child(nav_item(
                "nav-extensions",
                AppPage::Extensions,
                new_dot(AppPage::Extensions),
                cx,
            ))
            .child(nav_item(
                "nav-system",
                AppPage::System,
                new_dot(AppPage::System),
                cx,
            ))
            .child(nav_item("nav-updates", AppPage::Updates, updates_dot, cx));

        div()
            .w_full()
            .when(is_rail, |this| this.px_2())
            .when(!is_rail, |this| this.px_3())
            .child(
                HeroListBox::new(list_group)
                    .sliding_indicator(true)
                    .child(primary_section)
                    .child(utility_section),
            )
            .into_any_element()
    };

    let social_btn_px = if is_rail { 26.0 } else { 28.0 };
    let discord_icon_px = if is_rail { 15.0 } else { 16.0 };
    let patreon_icon_px = if is_rail { 13.5 } else { 14.0 };
    let discord_btn = sidebar_social_btn(
        if is_rail {
            "sidebar-discord-rail"
        } else {
            "sidebar-discord-btn"
        },
        "discord",
        s.sidebar_discord,
        crate::ui_tweaks::DISCORD_BRAND_RGB,
        DISCORD_INVITE_URL,
        social_btn_px,
        discord_icon_px,
        is_rail,
        window,
        cx,
    );
    let patreon_btn = sidebar_social_btn(
        if is_rail {
            "sidebar-patreon-rail"
        } else {
            "sidebar-patreon-btn"
        },
        "patreon",
        s.sidebar_patreon,
        crate::ui_tweaks::LYNX_PURPLE_RGB,
        PATREON_URL,
        social_btn_px,
        patreon_icon_px,
        is_rail,
        window,
        cx,
    );
    let social_row = h_flex()
        .flex_row_dir(cx)
        .items_center()
        .when(is_rail, |this| this.w_full().justify_center().gap_1())
        .when(!is_rail, |this| this.flex_shrink_0().gap_0p5())
        .child(discord_btn)
        .child(patreon_btn);

    let footer = if is_rail {
        let shortcuts_rail_btn = sidebar_icon_btn(
            "sidebar-shortcuts-rail",
            icons::solar_linear_icon("keyboard"),
            SharedString::from(s.page_shortcuts_title),
            Some("Ctrl+/"),
            false,
            cx.listener(|this, _, window, cx| {
                this.open_shortcuts_dialog(window, cx);
            }),
            window,
            cx,
        );
        v_flex()
            .flex_shrink_0()
            .w_full()
            .items_center()
            .px_1()
            .pt_2()
            .pb_3()
            .gap_1p5()
            .child(social_row)
            .child(
                div()
                    .w_full()
                    .px_2()
                    .child(HeroSeparator::horizontal().opacity(0.65)),
            )
            .child(shortcuts_rail_btn)
            .into_any_element()
    } else {
        let update_hint = if has_ready_update {
            Some(s.update_status_ready)
        } else if has_update {
            Some(s.update_status_available)
        } else {
            None
        };
        let shortcuts_hover = window.use_keyed_state("sidebar-shortcuts-hover", cx, |_, _| false);
        let shortcuts_hovered = *shortcuts_hover.read(cx);
        let shortcuts_bounds_state =
            window.use_keyed_state("sidebar-shortcuts-bounds", cx, |_, _| {
                Bounds::<Pixels>::default()
            });
        let shortcuts_bounds = *shortcuts_bounds_state.read(cx);
        let shortcuts_bs = shortcuts_bounds_state.clone();
        let shortcuts_hs = shortcuts_hover.clone();
        let shortcuts_bg = HeroMotion::transition_color(
            "sidebar-shortcuts-bg",
            if shortcuts_hovered {
                hero.fill_hover
            } else {
                hero.fill_hover.opacity(0.0)
            },
            HeroMotion::color_smooth(120),
            window,
            cx,
        );
        let shortcuts_fg = if shortcuts_hovered {
            hero.foreground
        } else {
            hero.muted
        };
        let shortcuts_tip = shortcuts_hovered.then(|| {
            HeroTooltip::side_anchored(
                "sidebar-shortcuts-tip",
                shortcuts_bounds,
                SharedString::from(s.page_shortcuts_title),
                Some(SharedString::from("Ctrl+/")),
                cx,
            )
        });
        let shortcuts_focus = window
            .use_keyed_state("sidebar-shortcuts-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let shortcuts_focus_visible = shortcuts_focus.is_focused(window)
            && window.last_input_was_keyboard()
            && cx.theme().focus_ring;

        v_flex()
            .flex_shrink_0()
            .w_full()
            .px_3()
            .pt_2()
            .pb_3()
            .gap_2()
            .child(HeroSeparator::horizontal().opacity(0.65))
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_1()
                    .child(
                        h_flex()
                            .id("sidebar-footer-version")
                            .flex_row_dir(cx)
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap_2()
                            .cursor_pointer()
                            .hover(|st| st.opacity(0.8))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.select_page(AppPage::Updates, cx);
                            }))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(hero.muted.opacity(0.78))
                                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                            )
                            .when_some(update_hint, |this, label| {
                                this.child(
                                    h_flex()
                                        .flex_row_dir(cx)
                                        .min_w_0()
                                        .items_center()
                                        .gap_1p5()
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(hero.accent_soft_foreground)
                                        .child(
                                            HeroBadge::dot()
                                                .color(HeroBadgeColor::Accent)
                                                .dot_size(px(6.)),
                                        )
                                        .child(div().min_w_0().truncate().child(label)),
                                )
                            }),
                    )
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .flex_shrink_0()
                            .items_center()
                            .gap_0p5()
                            .child(social_row)
                            .child(
                                div()
                                    .id("sidebar-shortcuts-btn")
                                    .size(px(28.))
                                    .flex()
                                    .flex_shrink_0()
                                    .items_center()
                                    .justify_center()
                                    .rounded(hero.radius.lg)
                                    .bg(shortcuts_bg)
                                    .when(shortcuts_focus_visible, |this| {
                                        this.shadow(hero.focus_ring_shadows())
                                    })
                                    .track_focus(&shortcuts_focus.tab_stop(true))
                                    .cursor_pointer()
                                    .on_prepaint(move |bounds, _, cx| {
                                        if *shortcuts_bs.read(cx) != bounds {
                                            shortcuts_bs.update(cx, |b, _| *b = bounds);
                                        }
                                    })
                                    .on_hover(move |hovered, _, cx| {
                                        shortcuts_hs.update(cx, |h, cx| {
                                            if *h != *hovered {
                                                *h = *hovered;
                                                cx.notify();
                                            }
                                        });
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_shortcuts_dialog(window, cx);
                                    }))
                                    .when_some(shortcuts_tip, |this, tip| this.child(tip))
                                    .child(
                                        icons::solar_linear_icon("keyboard")
                                            .size(px(15.))
                                            .text_color(shortcuts_fg),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    };

    v_flex()
        .w(px(sidebar_w))
        .flex_shrink_0()
        .h_full()
        .min_h_0()
        .overflow_hidden()
        .child(top_bar)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    v_flex()
                        .id("lynxmenu-sidebar-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .lock_scroll_axis()
                        .track_scroll(&app.sidebar_scroll)
                        .pb_2()
                        .child(nav_body),
                )
                .child(
                    HeroScrollShadow::vertical(&app.sidebar_scroll)
                        .size(px(28.))
                        .alpha_mask(true),
                ),
        )
        .child(footer)
}

fn render_main_pane(
    app: &mut LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> impl IntoElement {
    let page = app.active_page;
    let subpage = match page {
        AppPage::Appearance => app.appearance_subpage.map(ActiveSubPage::Appearance),
        AppPage::MenuTools => app.menu_tools_subpage.map(ActiveSubPage::MenuTools),
        AppPage::GoTo => app.go_to_subpage.map(ActiveSubPage::GoTo),
        AppPage::System => app.system_subpage.map(ActiveSubPage::System),
        _ => None,
    };
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let content_max_w = app.settings_content_width.max_width_rems().map(rems);

    let header_action: Option<AnyElement> = match page {
        AppPage::System => Some(
            HeroButton::new("refresh-diagnostics")
                .sm()
                .outline()
                .icon(icons::solar_linear_icon("refresh"))
                .label(s.refresh)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_diagnostics(cx);
                    let s = this.language.strings();
                    this.push_toast(
                        HeroToast::info(s.diagnostics_updated).title(s.page_system_title),
                        cx,
                    );
                }))
                .into_any_element(),
        ),
        AppPage::Extensions
            if app
                .ext_timings
                .iter()
                .any(|r| r.last_elapsed_us.is_some()) =>
        {
            Some(
                HeroButton::new("clear-ext-timings")
                    .sm()
                    .outline()
                    .icon(icons::solar_linear_icon("trash-bin-minimalistic"))
                    .label(s.ext_action_clear)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clear_extension_timings(cx);
                    }))
                    .into_any_element(),
            )
        }
        AppPage::Updates => {
            let github_is_primary = matches!(
                app.update_state,
                updater::UpdateState::Available(ref info) if !info.can_auto_install()
            );
            if github_is_primary {
                None
            } else {
                let gh_url = match &app.update_state {
                    updater::UpdateState::Error { release_url, .. } => release_url.clone(),
                    state => state.available_info().map(|info| info.html_url.clone()),
                };
                let tip = gh_url
                    .clone()
                    .unwrap_or_else(|| updater::RELEASES_PAGE_URL.to_string());
                Some(
                    HeroLink::new("updates-header-github", s.update_open_github_btn)
                        .muted()
                        .tooltip(tip)
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.open_releases_page(gh_url.as_deref());
                        }))
                        .into_any_element(),
                )
            }
        }
        _ => None,
    };

    let page_body = match page {
        AppPage::General => render_general_page(app, cx).into_any_element(),
        AppPage::Appearance => render_appearance_page(app, window, cx),
        AppPage::MenuTools => render_menu_tools_page(app, window, cx),
        AppPage::GoTo => render_go_to_page(app, window, cx),
        AppPage::Extensions => render_extensions_page(app, window, cx),
        AppPage::System => render_system_page(app, window, cx),
        AppPage::Updates => render_updates_page(app, cx).into_any_element(),
    };

    let reduce_motion = cx.reduce_motion();
    let route_key = (page, subpage);
    // Direction: 0 = top-level page switch (vertical), +1 = drill-in to sub-page, -1 = pop back.
    let page_epoch = window.use_keyed_state("lynx-page-epoch", cx, |_, _| (route_key, 0u64, 0i8));
    let (anim_epoch, anim_dir) = {
        let current = *page_epoch.read(cx);
        if current.0 != route_key {
            let dir = if current.0.0 == route_key.0 {
                match (current.0.1, route_key.1) {
                    (None, Some(_)) => 1i8,
                    (Some(_), None) => -1i8,
                    _ => 1i8,
                }
            } else {
                0i8
            };
            let next_epoch = current.1.wrapping_add(1);
            page_epoch.update(cx, |v, _| *v = (route_key, next_epoch, dir));
            (next_epoch, dir)
        } else {
            (current.1, current.2)
        }
    };
    let scroll_slot = (page as usize) * 8 + subpage.map_or(0, ActiveSubPage::scroll_key);
    let page_scroll = window
        .use_keyed_state(("lynx-page-scroll", scroll_slot), cx, |_, _| {
            ScrollHandle::new()
        })
        .read(cx)
        .clone();
    let ready_update_banner = (page != AppPage::Updates)
        .then(|| {
            app.update_state
                .ready_info()
                .filter(|info| {
                    app.config.skipped_update_version.as_deref() != Some(info.version.as_str())
                })
                .map(|info| info.version.clone())
        })
        .flatten();
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let pane_bg = window_surface_bg(
        theme,
        app.window_opacity,
        if theme.is_dark() { 0.86 } else { 0.94 },
    );
    let pane_corner = px(crate::ui_tweaks::MAIN_PANE_CORNER_RADIUS_PX);
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let ready_banner_el = ready_update_banner.map(|ver| {
        HeroAlert::accent(
            "settings-update-ready-banner",
            format!("v{} → v{ver} · {}", updater::APP_VERSION, s.update_ready_desc),
        )
        .title(s.update_ready_title)
        .icon(icons::solar_linear_icon("cloud-download"))
        .surface_opacity(card_alpha)
        .action(
            h_flex()
                .gap_2()
                .items_center()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    HeroButton::new("banner-view-update")
                        .ghost()
                        .sm()
                        .label(s.update_release_notes_title)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.select_page(AppPage::Updates, cx);
                        })),
                )
                .child(
                    HeroButton::new("banner-install-update")
                        .primary()
                        .sm()
                        .icon(icons::solar_linear_icon("refresh"))
                        .label(s.update_install_now_btn)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.install_ready_update(cx);
                        })),
                ),
        )
        .into_any_element()
    });
    v_flex()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .bg(pane_bg)
        .border_t_1()
        .border_s(px(1.), cx)
        .border_color(hero.separator.opacity(0.65))
        .when(!rtl, |this| this.rounded_tl(pane_corner))
        .when(rtl, |this| this.rounded_tr(pane_corner))
        .overflow_hidden()
        .child(
            h_flex()
                .flex_shrink_0()
                .w_full()
                .justify_center()
                .border_b_1()
                .border_color(hero.separator.opacity(0.40))
                .child(
                    h_flex()
                        .w_full()
                        .when_some(content_max_w, |el, w| el.max_w(w))
                        .justify_between()
                        .items_center()
                        .gap_4()
                        .px_6()
                        .py_3p5()
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(if let Some(sub) = subpage {
                            let back_slug = if rtl {
                                "alt-arrow-right"
                            } else {
                                "alt-arrow-left"
                            };
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .gap_2p5()
                                .when(rtl, |this| this.flex_row_reverse())
                                .child(
                                    HeroButton::new("subpage-back-btn")
                                        .ghost()
                                        .sm()
                                        .icon_only()
                                        .icon(icons::solar_linear_icon(back_slug))
                                        .accessibility_label(s.nav_back)
                                        .tooltip(s.nav_back)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.navigate_back(window, cx);
                                        })),
                                )
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .gap_0p5()
                                        .min_w_0()
                                        .when(rtl, |this| this.items_end().text_right())
                                        .child(
                                            HeroBreadcrumbs::new()
                                                .item(
                                                    HeroBreadcrumbItem::new(
                                                        "crumb-page-root",
                                                        page.title(s),
                                                    )
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.navigate_back(window, cx);
                                                    })),
                                                )
                                                .item(
                                                    HeroBreadcrumbItem::new(
                                                        "crumb-page-sub",
                                                        sub.title(s),
                                                    )
                                                    .current(true),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .text_xs()
                                                .text_color(hero.muted)
                                                .child(crate::i18n::rtl_paragraph(
                                                    sub.subtitle(s),
                                                    rtl,
                                                )),
                                        ),
                                )
                                .into_any_element()
                        } else {
                            v_flex()
                                .flex_1()
                                .gap_0p5()
                                .min_w_0()
                                .when(rtl, |this| this.items_end().text_right())
                                .child(
                                    div()
                                        .text_xl()
                                        .font_semibold()
                                        .text_color(hero.foreground)
                                        .child(crate::i18n::rtl_text(page.title(s), rtl)),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .text_xs()
                                        .text_color(hero.muted)
                                        .child(crate::i18n::rtl_paragraph(page.subtitle(s), rtl)),
                                )
                                .into_any_element()
                        })
                        .when_some(header_action, |this, btn| this.child(btn)),
                ),
        )
        .child(
            v_flex()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    v_flex()
                        .id(("page-scroll", scroll_slot))
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_y_scroll()
                        .lock_scroll_axis()
                        .track_scroll(&page_scroll)
                        .child(h_flex().w_full().justify_center().child({
                            let page_container = v_flex()
                                .w_full()
                                .when_some(content_max_w, |el, w| el.max_w(w))
                                .px_6()
                                .py_5()
                                .gap_5()
                                .when_some(ready_banner_el, |col, banner| col.child(banner))
                                .child(page_body);
                            if !reduce_motion {
                                let duration_ms = if anim_dir == 0 {
                                    200
                                } else {
                                    crate::ui_tweaks::SUBPAGE_TRANSITION_MS
                                };
                                let slide_sign = if rtl { -1.0_f32 } else { 1.0_f32 };
                                page_container
                                    .with_animation(
                                        ElementId::NamedInteger("lynx-page-enter".into(), anim_epoch),
                                        Animation::new(Duration::from_millis(duration_ms))
                                            .with_easing(HeroMotion::ease_out_fluid_fn()),
                                        move |this, delta| {
                                            if anim_dir == 0 {
                                                this.opacity(delta).mt(px(6.0 * (1.0 - delta)))
                                            } else {
                                                let dx = 12.0
                                                    * f32::from(anim_dir)
                                                    * slide_sign
                                                    * (1.0 - delta);
                                                this.relative().left(px(dx)).opacity(delta)
                                            }
                                        },
                                    )
                                    .into_any_element()
                            } else {
                                page_container.into_any_element()
                            }
                        })),
                )
                .child(
                    HeroScrollShadow::vertical(&page_scroll)
                        .size(px(48.))
                        .alpha_mask(true),
                )
                .child(
                    Scrollbar::vertical(&page_scroll)
                        .id(("page-scrollbar", scroll_slot))
                        .placement(if rtl {
                            ScrollbarPlacement::BottomLeft
                        } else {
                            ScrollbarPlacement::BottomRight
                        }),
                ),
        )
}

