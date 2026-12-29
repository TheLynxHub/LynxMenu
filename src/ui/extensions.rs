use super::*;

/// Active filter pill on the Extensions page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ExtensionFilter {
    #[default]
    All,
    Slow,
    Blocked,
}

/// Active sort column on the Extensions table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ExtensionSortColumn {
    Name,
    #[default]
    LoadTime,
    Status,
}

impl ExtensionSortColumn {
    pub(crate) fn default_direction(self) -> HeroTableSortDirection {
        match self {
            Self::Name => HeroTableSortDirection::Ascending,
            Self::LoadTime | Self::Status => HeroTableSortDirection::Descending,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExtensionRowStatus {
    VerySlow,
    Slow,
    Fast,
    Pending,
    Blocked,
}

pub(super) fn rounded_display_ms(us: u64) -> u64 {
    (us.saturating_add(500)) / 1000
}

impl ExtensionRowStatus {
    pub(super) fn from_row(row: &crate::ExtensionDiagRow) -> Self {
        if row.blocked {
            Self::Blocked
        } else if let Some(us) = row.last_elapsed_us {
            let ms = rounded_display_ms(us);
            if ms >= crate::ui_tweaks::EXT_TIMING_VERY_SLOW_US / 1000 {
                Self::VerySlow
            } else if ms >= crate::ui_tweaks::EXT_TIMING_SLOW_US / 1000 {
                Self::Slow
            } else {
                Self::Fast
            }
        } else {
            Self::Pending
        }
    }

    /// Higher rank sorts first in Descending status order (worst offenders at the top).
    pub(super) fn sort_rank(self) -> u8 {
        match self {
            Self::VerySlow => 4,
            Self::Slow => 3,
            Self::Fast => 2,
            Self::Pending => 1,
            Self::Blocked => 0,
        }
    }

    pub(super) fn is_slow(self) -> bool {
        matches!(self, Self::Slow | Self::VerySlow)
    }
}

pub(super) fn has_rtl_script(s: &str) -> bool {
    s.chars().any(|ch| {
        matches!(
            ch as u32,
            0x0590..=0x05FF // Hebrew
                | 0x0600..=0x06FF // Arabic / Persian
                | 0x0750..=0x077F // Arabic Supplement
                | 0x08A0..=0x08FF // Arabic Extended-A
                | 0xFB50..=0xFDFF // Arabic Presentation Forms-A
                | 0xFE70..=0xFEFF // Arabic Presentation Forms-B
        )
    })
}

pub(super) fn ext_clsid_hash(clsid: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in clsid.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub(super) fn filter_and_sort_extensions(
    rows: &[crate::ExtensionDiagRow],
    filter: ExtensionFilter,
    query: &str,
    sort_col: ExtensionSortColumn,
    sort_dir: HeroTableSortDirection,
) -> Vec<crate::ExtensionDiagRow> {
    let needle = query.trim().to_lowercase();
    let mut out: Vec<crate::ExtensionDiagRow> = rows
        .iter()
        .filter(|row| match filter {
            ExtensionFilter::All => true,
            ExtensionFilter::Slow => ExtensionRowStatus::from_row(row).is_slow(),
            ExtensionFilter::Blocked => row.blocked,
        })
        .filter(|row| {
            needle.is_empty()
                || row.name.to_lowercase().contains(&needle)
                || row.clsid.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect();

    out.sort_by(|a, b| {
        let ord = match sort_col {
            ExtensionSortColumn::Name => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.clsid.cmp(&b.clsid)),
            ExtensionSortColumn::LoadTime => a
                .last_elapsed_us
                .unwrap_or(0)
                .cmp(&b.last_elapsed_us.unwrap_or(0))
                .then_with(|| a.blocked.cmp(&b.blocked))
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase())),
            ExtensionSortColumn::Status => ExtensionRowStatus::from_row(a)
                .sort_rank()
                .cmp(&ExtensionRowStatus::from_row(b).sort_rank())
                .then_with(|| {
                    a.last_elapsed_us
                        .unwrap_or(0)
                        .cmp(&b.last_elapsed_us.unwrap_or(0))
                })
                .then_with(|| b.name.to_lowercase().cmp(&a.name.to_lowercase())),
        };
        match sort_dir {
            HeroTableSortDirection::Ascending => ord,
            HeroTableSortDirection::Descending => ord.reverse(),
        }
    });

    out
}


pub(super) fn render_extensions_page(
    app: &LynxMenuApp,
    window: &mut Window,
    cx: &mut Context<LynxMenuApp>,
) -> AnyElement {
    let theme = cx.theme();
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let hero = HeroTokens::for_theme(theme);
    let mono_font = theme.mono_font_family.clone();
    let card_alpha = card_surface_alpha(theme, app.window_opacity);
    let viewport = window.viewport_size();
    let viewport_w = viewport.width;
    let viewport_h = viewport.height;
    let narrow_toolbar = viewport_w < px(880.);
    let compact_table = viewport_w < px(840.);

    let total_count = app.ext_timings.len();
    let slow_count = app
        .ext_timings
        .iter()
        .filter(|r| ExtensionRowStatus::from_row(r).is_slow())
        .count();
    let blocked_count = app.ext_timings.iter().filter(|r| r.blocked).count();
    let has_rows = total_count > 0;
    let is_filtered =
        app.ext_filter != ExtensionFilter::All || !app.ext_search_query.trim().is_empty();

    let visible_rows = filter_and_sort_extensions(
        &app.ext_timings,
        app.ext_filter,
        &app.ext_search_query,
        app.ext_sort_col,
        app.ext_sort_dir,
    );
    let shown_count = visible_rows.len();

    let max_measured_us = app
        .ext_timings
        .iter()
        .filter_map(|r| r.last_elapsed_us)
        .max()
        .unwrap_or(0)
        .max(crate::ui_tweaks::EXT_TIMING_VERY_SLOW_US);

    // Conditional prerequisite alert only when live profiling cannot capture right-clicks.
    let hook_alert = (!app.installed || !app.enabled).then(|| {
        let (desc, action_label, target_page) = if !app.installed {
            (s.ext_hook_not_installed_desc, s.ext_open_system, AppPage::System)
        } else {
            (s.ext_hook_paused_desc, s.extra_tb_open_general, AppPage::General)
        };
        HeroAlert::warning("ext-hook-required-alert", desc)
            .title(s.ext_hook_required_title)
            .icon(icons::solar_linear_icon("danger-circle"))
            .surface_opacity(card_alpha)
            .action(
                HeroButton::new("ext-hook-required-action")
                    .sm()
                    .outline()
                    .label(action_label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_page(target_page, cx);
                    })),
            )
    });

    // Responsive filter & search toolbar (shown once extensions are present).
    let toolbar = has_rows.then(|| {
        let filter_label = |base: &str, count: usize, always_count: bool| -> String {
            if always_count || count > 0 {
                format!("{base} ({count})")
            } else {
                base.to_string()
            }
        };

        let filter_group = HeroToggleButtonGroup::new("ext-filter-group")
            .md()
            .full_width(narrow_toolbar)
            .item(
                HeroToggleButton::new("ext-filter-all", filter_label(s.ext_filter_all, total_count, true))
                    .selected(app.ext_filter == ExtensionFilter::All)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_ext_filter(ExtensionFilter::All, cx);
                    })),
            )
            .item(
                HeroToggleButton::new("ext-filter-slow", filter_label(s.ext_filter_slow, slow_count, false))
                    .selected(app.ext_filter == ExtensionFilter::Slow)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.set_ext_filter(ExtensionFilter::Slow, cx);
                    })),
            )
            .item(
                HeroToggleButton::new(
                    "ext-filter-blocked",
                    filter_label(s.ext_filter_blocked, blocked_count, false),
                )
                .selected(app.ext_filter == ExtensionFilter::Blocked)
                .on_select(cx.listener(|this, _, _, cx| {
                    this.set_ext_filter(ExtensionFilter::Blocked, cx);
                })),
            );

        let clear_entity = cx.entity().clone();
        let search_field = HeroSearchField::new("ext-search-field", &app.ext_search_input)
            .secondary()
            .placeholder(s.ext_search_placeholder)
            .clear_label(s.ext_action_clear)
            .on_clear(move |window, cx| {
                clear_entity.update(cx, |this, cx| {
                    this.clear_ext_search(window, cx);
                });
            })
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    this.clear_ext_search(window, cx);
                    cx.stop_propagation();
                }
            }));

        if narrow_toolbar {
            v_flex()
                .w_full()
                .gap_2p5()
                .child(search_field.w_full())
                .child(filter_group)
                .into_any_element()
        } else {
            h_flex()
                .flex_row_dir(cx)
                .w_full()
                .justify_between()
                .items_center()
                .gap_3()
                .child(filter_group)
                .child(search_field.w(px(220.)))
                .into_any_element()
        }
    });

    let load_col_w = if compact_table { px(84.) } else { px(112.) };
    let status_col_w = if compact_table { px(78.) } else { px(96.) };
    let switch_col_w = if compact_table { px(42.) } else { px(48.) };

    let sort_dir_for = |col: ExtensionSortColumn| -> Option<HeroTableSortDirection> {
        (app.ext_sort_col == col).then_some(app.ext_sort_dir)
    };

    let mut table = HeroTable::new("ext-diagnostics-table")
        .primary()
        .surface_opacity(card_alpha)
        .compact(compact_table)
        .column(
            HeroTableColumn::new("col-name", s.ext_col_name)
                .align(HeroTableAlign::Start)
                .sort_direction(sort_dir_for(ExtensionSortColumn::Name))
                .on_sort(cx.listener(|this, _, _, cx| {
                    this.toggle_ext_sort(ExtensionSortColumn::Name, cx);
                })),
        )
        .column(
            HeroTableColumn::new("col-load-time", s.ext_col_load_time)
                .width(load_col_w)
                .align(HeroTableAlign::End)
                .sort_direction(sort_dir_for(ExtensionSortColumn::LoadTime))
                .on_sort(cx.listener(|this, _, _, cx| {
                    this.toggle_ext_sort(ExtensionSortColumn::LoadTime, cx);
                })),
        )
        .column(
            HeroTableColumn::new("col-status", s.ext_col_status)
                .width(status_col_w)
                .align(HeroTableAlign::Center)
                .sort_direction(sort_dir_for(ExtensionSortColumn::Status))
                .on_sort(cx.listener(|this, _, _, cx| {
                    this.toggle_ext_sort(ExtensionSortColumn::Status, cx);
                })),
        )
        .column(
            HeroTableColumn::new("col-toggle", "")
                .width(switch_col_w)
                .align(HeroTableAlign::End),
        );

    if has_rows {
        // Fit the full table (including its footer) inside the viewport so only the table body
        // scrolls instead of creating a double vertical scroll with the outer settings pane.
        let mut chrome_h = if narrow_toolbar { 354.0_f32 } else { 306.0_f32 };
        if !app.installed || !app.enabled {
            chrome_h += 84.0;
        }
        let body_max_h = (f32::from(viewport_h) - chrome_h)
            .clamp(168.0, crate::ui_tweaks::EXT_TIMING_LIST_MAX_HEIGHT_PX);
        table = table.scrollable(app.ext_timings_scroll.clone(), px(body_max_h));
    }

    for row in visible_rows {
        let row_hash = ext_clsid_hash(&row.clsid);
        let status = ExtensionRowStatus::from_row(&row);
        let is_blocked = row.blocked;
        let show_clsid_sub = row.name != row.clsid;
        let shape_name_rtl = rtl && has_rtl_script(&row.name);
        let name_display = crate::i18n::rtl_text(&row.name, shape_name_rtl);
        let name_for_tip = name_display.clone();
        let subline_tip = if show_clsid_sub && row.is_local_server {
            SharedString::from(format!("{} · {}", row.clsid, s.ext_tag_uwp))
        } else {
            SharedString::from(row.clsid.clone())
        };
        let clsid_for_switch = row.clsid.clone();
        let switch_tip = if is_blocked {
            s.ext_action_enable
        } else {
            s.ext_action_disable
        };
        let switch_aria = format!("{switch_tip} {}", row.name);

        let subline_el: Option<AnyElement> = if show_clsid_sub && row.is_local_server {
            let tip = subline_tip.clone();
            Some(
                h_flex()
                    .id(("ext-clsid", row_hash))
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .when(rtl, |r| r.justify_end())
                    .gap_1()
                    .text_xs()
                    .font_family(mono_font.clone())
                    .text_color(hero.muted)
                    .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    .child(div().min_w_0().truncate().child(row.clsid.clone()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .child(format!("· {}", s.ext_tag_uwp)),
                    )
                    .into_any_element(),
            )
        } else if show_clsid_sub {
            let tip = subline_tip.clone();
            Some(
                div()
                    .id(("ext-clsid", row_hash))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_family(mono_font.clone())
                    .text_color(hero.muted)
                    .text_start(cx)
                    .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
                    .child(row.clsid.clone())
                    .into_any_element(),
            )
        } else if row.is_local_server {
            Some(
                div()
                    .id(("ext-clsid", row_hash))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .font_family(mono_font.clone())
                    .text_color(hero.muted)
                    .text_start(cx)
                    .child(s.ext_tag_uwp)
                    .into_any_element(),
            )
        } else {
            None
        };

        let name_cell = v_flex()
            .w_full()
            .min_w_0()
            .gap_0p5()
            .when(rtl, |col| col.items_end())
            .child(
                div()
                    .id(("ext-name", row_hash))
                    .w_full()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_medium()
                    .line_height(relative(1.35))
                    .when(!show_clsid_sub, |d| d.font_family(mono_font.clone()))
                    .text_color(if is_blocked {
                        hero.muted
                    } else {
                        hero.foreground
                    })
                    .text_start(cx)
                    .tooltip(move |w, cx| Tooltip::new(name_for_tip.clone()).build(w, cx))
                    .child(name_display),
            )
            .when_some(subline_el, |col, sub| col.child(sub));

        let time_label = row
            .last_elapsed_us
            .map(format_elapsed_us)
            .unwrap_or_else(|| "—".to_string());
        let meter_ratio = row
            .last_elapsed_us
            .map(|us| (us as f32 / max_measured_us as f32).clamp(0.06, 1.0))
            .unwrap_or(0.0);
        let meter_color = match status {
            ExtensionRowStatus::VerySlow => HeroMeterColor::Danger,
            ExtensionRowStatus::Slow => HeroMeterColor::Warning,
            ExtensionRowStatus::Fast => HeroMeterColor::Success,
            ExtensionRowStatus::Pending | ExtensionRowStatus::Blocked => HeroMeterColor::Default,
        };

        let load_cell = v_flex()
            .w_full()
            .gap_1()
            .child(
                div()
                    .w_full()
                    .font_family(mono_font.clone())
                    .text_xs()
                    .font_medium()
                    .text_color(if is_blocked || row.last_elapsed_us.is_none() {
                        hero.muted
                    } else {
                        hero.foreground
                    })
                    .when(!rtl, |d| d.text_right())
                    .when(rtl, |d| d.text_left())
                    .child(time_label),
            )
            .child(
                HeroMeter::new()
                    .id(("ext-meter", row_hash))
                    .sm()
                    .color(meter_color)
                    .value(if is_blocked { 0.0 } else { meter_ratio }),
            );

        let (badge_label, badge_color) = match status {
            ExtensionRowStatus::VerySlow => (s.ext_status_very_slow, HeroChipColor::Danger),
            ExtensionRowStatus::Slow => (s.ext_status_slow, HeroChipColor::Warning),
            ExtensionRowStatus::Fast => (s.ext_status_fast, HeroChipColor::Success),
            ExtensionRowStatus::Pending => (s.ext_status_pending, HeroChipColor::Default),
            ExtensionRowStatus::Blocked => (s.ext_status_blocked, HeroChipColor::Default),
        };

        let status_cell = HeroChip::new(badge_label)
            .color(badge_color)
            .variant(HeroChipVariant::Soft)
            .sm();

        let switch_cell = HeroSwitch::new(("ext-switch", row_hash))
            .sm()
            .checked(!is_blocked)
            .accessibility_label(switch_aria)
            .tooltip(switch_tip)
            .on_change(cx.listener(move |this, next_enabled, _, cx| {
                this.set_extension_blocked(clsid_for_switch.clone(), !*next_enabled, cx);
            }));

        table = table.row(
            HeroTableRow::new(("ext-row", row_hash))
                .cell(name_cell)
                .cell(load_cell)
                .cell(status_cell)
                .cell(switch_cell),
        );
    }

    if shown_count == 0 {
        let empty: AnyElement = if !has_rows {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .px_6()
                .py_10()
                .gap_3()
                .child(
                    div()
                        .size(px(40.))
                        .rounded_full()
                        .bg(hero.fill)
                        .border_1()
                        .border_color(hero.border.opacity(0.55))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::solar_linear_icon("speedometer-middle")
                                .size(px(20.))
                                .text_color(hero.muted),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .max_w(px(380.))
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_medium()
                                .text_color(hero.foreground)
                                .text_center()
                                .child(crate::i18n::rtl_text(s.ext_empty_title, rtl)),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(hero.muted)
                                .text_center()
                                .child(crate::i18n::rtl_paragraph_centered(s.ext_empty_hint, rtl)),
                        ),
                )
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .px_6()
                .py_8()
                .gap_3()
                .child(
                    div()
                        .size(px(36.))
                        .rounded_full()
                        .bg(hero.fill)
                        .border_1()
                        .border_color(hero.border.opacity(0.55))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            icons::solar_linear_icon("minimalistic-magnifier")
                                .size(px(18.))
                                .text_color(hero.muted),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .font_medium()
                        .text_color(hero.foreground)
                        .text_center()
                        .child(crate::i18n::rtl_text(s.ext_no_matches_title, rtl)),
                )
                .child(
                    HeroButton::new("ext-reset-filters")
                        .sm()
                        .outline()
                        .label(s.ext_reset_filters)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reset_ext_filters(window, cx);
                        })),
                )
                .into_any_element()
        };
        table = table.empty_state(empty);
    }

    let profiling_active = app.installed && app.enabled;
    let (dot_color, dot_halo, profiling_text) = if profiling_active {
        (HeroBadgeColor::Success, true, s.ext_profiling_live)
    } else if app.installed {
        (HeroBadgeColor::Warning, true, s.ext_profiling_paused)
    } else {
        (HeroBadgeColor::Default, false, s.ext_profiling_paused)
    };

    let count_text = if !has_rows {
        None
    } else if is_filtered {
        Some(
            s.ext_showing_tpl
                .replace("{shown}", &shown_count.to_string())
                .replace("{total}", &total_count.to_string()),
        )
    } else if total_count == 1 {
        Some(s.ext_count_singular.to_string())
    } else {
        Some(s.ext_count_tpl.replace("{count}", &total_count.to_string()))
    };

    let footer = h_flex()
        .flex_row_dir(cx)
        .w_full()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            h_flex()
                .flex_row_dir(cx)
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    HeroBadge::dot()
                        .color(dot_color)
                        .dot_size(px(6.))
                        .halo(dot_halo),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .line_height(relative(1.35))
                        .text_color(hero.muted)
                        .text_start(cx)
                        .child(crate::i18n::rtl_text(profiling_text, rtl)),
                ),
        )
        .when_some(count_text, |row, label| {
            row.child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(hero.muted)
                    .child(crate::i18n::rtl_text(&label, rtl)),
            )
        });

    table = table.footer(footer);

    v_flex()
        .w_full()
        .gap_4()
        .when_some(hook_alert, |this, alert| this.child(alert))
        .when_some(toolbar, |this, bar| this.child(bar))
        .child(table)
        .into_any_element()
}
