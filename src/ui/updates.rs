use super::*;

/// Visual presentation state for the Updates status card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UpdatesStatusView {
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Verifying,
    Ready,
    Error,
}

impl UpdatesStatusView {
    pub(super) fn from_state(state: &updater::UpdateState) -> Self {
        match state {
            updater::UpdateState::Idle => Self::Idle,
            updater::UpdateState::Checking => Self::Checking,
            updater::UpdateState::UpToDate => Self::UpToDate,
            updater::UpdateState::Available(_) => Self::Available,
            updater::UpdateState::Downloading { .. } => Self::Downloading,
            updater::UpdateState::Verifying { .. } => Self::Verifying,
            updater::UpdateState::ReadyToInstall { .. } => Self::Ready,
            updater::UpdateState::Error { .. } => Self::Error,
        }
    }

    pub(super) fn icon_slug(self) -> &'static str {
        match self {
            Self::Idle | Self::Available | Self::Downloading => "cloud-download",
            Self::Checking => "refresh",
            Self::UpToDate | Self::Ready => "check",
            Self::Verifying => "shield",
            Self::Error => "danger-circle",
        }
    }

    pub(super) fn badge_colors(self, hero: &HeroTokens, is_dark: bool) -> (Hsla, Hsla) {
        match self {
            Self::Idle => {
                let bg = if is_dark {
                    hero.surface_secondary
                } else {
                    hero.default.opacity(0.75)
                };
                (bg, hero.muted)
            }
            Self::Checking | Self::Available | Self::Downloading | Self::Verifying => {
                (hero.accent_soft, hero.accent_soft_foreground)
            }
            Self::UpToDate | Self::Ready => {
                (hero.success_soft, hero.success_soft_foreground)
            }
            Self::Error => (hero.danger_soft, hero.danger_soft_foreground),
        }
    }

    pub(super) fn chip(self, s: &'static Strings) -> Option<(&'static str, HeroChipColor)> {
        match self {
            Self::Idle | Self::Checking | Self::Downloading | Self::Verifying => None,
            Self::UpToDate => Some((s.update_status_up_to_date, HeroChipColor::Success)),
            Self::Available => Some((s.update_status_available, HeroChipColor::Accent)),
            Self::Ready => Some((s.update_status_ready, HeroChipColor::Success)),
            Self::Error => Some((s.update_error_title, HeroChipColor::Danger)),
        }
    }

    pub(super) fn subtitle(self, s: &'static Strings) -> &'static str {
        match self {
            Self::Idle => s.update_status_idle,
            Self::Checking => s.update_status_checking,
            Self::UpToDate | Self::Downloading | Self::Verifying | Self::Error => {
                s.update_current_version_title
            }
            Self::Available => s.notif_update_available,
            Self::Ready => s.update_ready_desc,
        }
    }
}

pub(super) fn render_updates_page(app: &LynxMenuApp, cx: &mut Context<LynxMenuApp>) -> impl IntoElement {
    let s = app.language.strings();
    let rtl = app.is_rtl();
    let card_alpha = card_surface_alpha(cx.theme(), app.window_opacity);
    let available_info = app.update_state.available_info().cloned();
    let has_release_card = available_info.is_some();
    let release_card = available_info
        .map(|info| render_updates_release_card(app, info, card_alpha, rtl, cx));

    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);

    let status_view = UpdatesStatusView::from_state(&app.update_state);
    let is_checking = matches!(app.update_state, updater::UpdateState::Checking);
    let is_busy = app.update_state.is_busy();

    let (badge_bg, badge_fg) = status_view.badge_colors(&hero, theme.is_dark());
    let status_badge = div()
        .size(px(38.))
        .flex_shrink_0()
        .rounded(hero.radius.xl)
        .bg(badge_bg)
        .flex()
        .items_center()
        .justify_center()
        .child(if is_checking {
            HeroSpinner::new()
                .id("updates-status-spinner")
                .accent()
                .sm()
                .into_any_element()
        } else {
            icons::solar_linear_icon(status_view.icon_slug())
                .size(px(18.))
                .text_color(badge_fg)
                .into_any_element()
        });

    let check_btn = HeroButton::new("check-updates")
        .sm()
        .when(has_release_card, |b| b.outline())
        .when(!has_release_card, |b| b.primary())
        .icon(icons::solar_linear_icon("refresh"))
        .loading(is_checking)
        .disabled(is_busy)
        .label(if is_checking {
            s.update_checking_btn
        } else {
            s.update_check_btn
        })
        .on_click(cx.listener(|this, _, _, cx| {
            this.check_for_updates(true, cx);
        }));

    let status_subtitle: AnyElement = match &app.update_state {
        updater::UpdateState::Error { message, .. } => {
            if rtl && has_rtl_script(message) {
                crate::i18n::rtl_paragraph(message.clone(), true).into_any_element()
            } else {
                SharedString::from(message.clone()).into_any_element()
            }
        }
        _ => crate::i18n::rtl_paragraph(status_view.subtitle(s), rtl).into_any_element(),
    };

    let status_card = HeroCard::new().surface_opacity(card_alpha).row(
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_4()
            .when(rtl, |r| r.flex_row_reverse())
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_3p5()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(status_badge)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .when(rtl, |c| c.items_end().text_right())
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .when(rtl, |r| r.flex_row_reverse())
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(hero.foreground)
                                            .whitespace_nowrap()
                                            .child(format!("LynxMenu v{}", updater::APP_VERSION)),
                                    )
                                    .when_some(status_view.chip(s), |row, (label, color)| {
                                        row.child(
                                            HeroChip::new(label)
                                                .color(color)
                                                .variant(HeroChipVariant::Soft)
                                                .sm(),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_xs()
                                    .text_color(if status_view == UpdatesStatusView::Error {
                                        hero.foreground.opacity(0.84)
                                    } else {
                                        hero.muted
                                    })
                                    .when(rtl, |d| d.text_right())
                                    .child(status_subtitle),
                            ),
                    ),
            )
            .child(h_flex().flex_shrink_0().items_center().child(check_btn)),
    );

    let restart_alert = app.post_update_restart_prompt.then(|| {
        HeroAlert::warning(
            "update-restart-explorer-alert",
            s.update_restart_explorer_desc,
        )
        .title(s.update_restart_explorer_title)
        .icon(icons::solar_linear_icon("danger-circle"))
        .surface_opacity(card_alpha)
        .action(
            HeroButton::new("update-restart-explorer-btn")
                .outline()
                .sm()
                .icon(icons::solar_linear_icon("refresh"))
                .loading(app.restarting_explorer)
                .disabled(app.restarting_explorer)
                .label(s.restart_explorer_confirm_ok)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.restart_explorer(Some(window), cx);
                })),
        )
        .into_any_element()
    });

    let d = default_cfg();
    let auto_card = section_block(
        s.update_section_auto,
        HeroCard::new()
            .surface_opacity(card_alpha)
            .row(hero_setting_row(
                icons::solar_linear_icon("clock-circle"),
                app.auto_check_updates,
                s.update_auto_check_title,
                s.update_auto_check_desc,
                Some(mod_bar_reset(
                    "mod-auto-check-updates",
                    app.auto_check_updates != d.auto_check_updates,
                    s,
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_auto_check_updates(d.auto_check_updates, cx);
                    }),
                )),
                HeroSwitch::new("auto-check-updates")
                    .checked(app.auto_check_updates)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_auto_check_updates(*next, cx);
                    })),
                theme,
                rtl,
            ))
            .row(hero_setting_row(
                icons::solar_linear_icon("cloud-download"),
                app.auto_download_updates,
                s.update_auto_download_title,
                s.update_auto_download_desc,
                Some(mod_bar_reset(
                    "mod-auto-download-updates",
                    app.auto_download_updates != d.auto_download_updates,
                    s,
                    cx.listener(move |this, _, _, cx| {
                        this.toggle_auto_download_updates(d.auto_download_updates, cx);
                    }),
                )),
                HeroSwitch::new("auto-download-updates")
                    .checked(app.auto_download_updates)
                    .on_change(cx.listener(|this, next, _, cx| {
                        this.toggle_auto_download_updates(*next, cx);
                    })),
                theme,
                rtl,
            )),
        theme,
        rtl,
    );

    v_flex()
        .w_full()
        .gap_5()
        .child(status_card)
        .when_some(restart_alert, |col, alert| col.child(alert))
        .when_some(release_card, |col, card| col.child(card))
        .child(auto_card)
}


pub(super) fn render_updates_release_card(
    app: &LynxMenuApp,
    info: updater::ReleaseInfo,
    card_alpha: f32,
    rtl: bool,
    cx: &mut Context<LynxMenuApp>,
) -> gpui_kit::AnyElement {
    let theme = cx.theme();
    let hero = HeroTokens::for_theme(theme);
    let s = app.language.strings();

    let can_auto_install = info.can_auto_install();
    let is_downloading = matches!(app.update_state, updater::UpdateState::Downloading { .. });
    let is_verifying = matches!(app.update_state, updater::UpdateState::Verifying { .. });
    let is_ready = matches!(app.update_state, updater::UpdateState::ReadyToInstall { .. });
    let is_transferring = is_downloading || is_verifying;

    let mut meta_parts = Vec::new();
    if let Some(date) = &info.published_date {
        meta_parts.push(date.clone());
    }
    if let Some(size) = info.setup_size {
        meta_parts.push(format_bytes(size));
    }
    let meta_line = meta_parts.join(" · ");

    let (update_kind, ver_prefix, ver_changed) =
        updater::compare_version_change(updater::APP_VERSION, &info.version);
    let (kind_chip_color, kind_fg, kind_label) = match update_kind {
        updater::UpdateKind::Major => (
            HeroChipColor::Danger,
            hero.danger_soft_foreground,
            s.update_kind_major,
        ),
        updater::UpdateKind::Minor => (
            HeroChipColor::Accent,
            hero.accent_soft_foreground,
            s.update_kind_minor,
        ),
        updater::UpdateKind::Patch => (
            HeroChipColor::Success,
            hero.success_soft_foreground,
            s.update_kind_patch,
        ),
        updater::UpdateKind::PreRelease => (
            HeroChipColor::Warning,
            hero.warning_soft_foreground,
            s.update_kind_prerelease,
        ),
    };

    // Keep dotted semver transitions strictly LTR even in RTL locales.
    let version_diff_pill = h_flex()
        .flex_shrink_0()
        .items_center()
        .gap_1p5()
        .rounded(hero.radius.lg)
        .border_1()
        .border_color(hero.border.opacity(0.8))
        .bg(if theme.is_dark() {
            hero.surface_secondary
        } else {
            hero.default.opacity(0.75)
        })
        .px_2p5()
        .py_0p5()
        .text_xs()
        .line_height(relative(1.35))
        .child(
            div()
                .font_medium()
                .text_color(hero.muted)
                .child(format!("v{}", updater::APP_VERSION)),
        )
        .child(
            icons::solar_linear_icon("alt-arrow-right")
                .size(px(12.))
                .text_color(hero.muted.opacity(0.8)),
        )
        .child(
            h_flex()
                .items_center()
                .child(
                    div()
                        .font_medium()
                        .text_color(hero.foreground.opacity(0.82))
                        .child(format!("v{ver_prefix}")),
                )
                .child(div().font_bold().text_color(kind_fg).child(ver_changed)),
        );

    let info_install = info.clone();
    let ver_skip = info.version.clone();
    let gh_url = info.html_url.clone();

    let primary_cta = if can_auto_install || is_ready {
        HeroButton::new("download-install-update")
            .primary()
            .sm()
            .icon(icons::solar_linear_icon(if is_ready {
                "refresh"
            } else {
                "cloud-download"
            }))
            .loading(is_transferring)
            .disabled(is_transferring)
            .label(if is_ready {
                s.update_install_now_btn
            } else {
                s.update_download_install_btn
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if is_ready {
                    this.install_ready_update(cx);
                } else {
                    this.download_and_install_update(info_install.clone(), cx);
                }
            }))
    } else {
        HeroButton::new("open-release-github")
            .primary()
            .sm()
            .icon(icons::solar_linear_icon("square-top-down"))
            .label(s.update_open_github_btn)
            .on_click(cx.listener(move |this, _, _, _| {
                this.open_releases_page(Some(&gh_url));
            }))
    };

    let skip_btn = HeroButton::new("skip-update-version")
        .ghost()
        .sm()
        .disabled(is_transferring)
        .label(s.update_skip_btn)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.skip_update_version(ver_skip.clone(), cx);
        }));

    let header_row = h_flex()
        .w_full()
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap_3()
        .when(rtl, |r| r.flex_row_reverse())
        .child(
            v_flex()
                .gap_1()
                .min_w_0()
                .when(rtl, |c| c.items_end().text_right())
                .child(
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when(rtl, |r| r.flex_row_reverse())
                        .child(version_diff_pill)
                        .child(
                            HeroChip::new(kind_label)
                                .color(kind_chip_color)
                                .variant(HeroChipVariant::Soft)
                                .sm(),
                        ),
                )
                .when(!meta_line.is_empty(), |col| {
                    col.child(
                        div()
                            .text_xs()
                            .text_color(hero.muted)
                            .child(meta_line),
                    )
                }),
        )
        .when(!is_transferring, |row| {
            row.child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(primary_cta)
                    .child(skip_btn),
            )
        });

    let progress_row = match &app.update_state {
        updater::UpdateState::Downloading {
            downloaded, total, ..
        } => {
            let (val, output) = match total {
                Some(t) if *t > 0 => {
                    let frac = (*downloaded as f64 / *t as f64).clamp(0.0, 1.0) as f32;
                    let pct = (frac * 100.0).round() as u32;
                    (
                        Some(frac),
                        format!(
                            "{pct}% ({} / {})",
                            format_bytes(*downloaded),
                            format_bytes(*t)
                        ),
                    )
                }
                _ => (None, format_bytes(*downloaded)),
            };
            Some(
                HeroProgressBar::new()
                    .id("update-download-progress")
                    .value(val)
                    .color(HeroProgressColor::Accent)
                    .label(s.update_status_downloading)
                    .output(output)
                    .into_any_element(),
            )
        }
        updater::UpdateState::Verifying { .. } => Some(
            HeroProgressBar::new()
                .id("update-verify-progress")
                .value(None)
                .color(HeroProgressColor::Accent)
                .label(s.update_status_verifying)
                .into_any_element(),
        ),
        _ => None,
    };

    let checksum_note = (!can_auto_install && !is_ready).then(|| {
        h_flex()
            .w_full()
            .items_start()
            .gap_2p5()
            .rounded(hero.radius.md)
            .bg(hero.warning_soft.opacity(0.45))
            .px_3()
            .py_2()
            .when(rtl, |r| r.flex_row_reverse())
            .child(
                icons::solar_linear_icon("shield")
                    .size(px(15.))
                    .mt(px(1.))
                    .flex_shrink_0()
                    .text_color(hero.warning_soft_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(hero.foreground.opacity(0.86))
                    .child(crate::i18n::rtl_paragraph(
                        s.update_sha256_required_note,
                        rtl,
                    )),
            )
            .into_any_element()
    });

    let categorized = updater::categorize_release_notes(&info.body);
    let notes_body = if categorized.sections.is_empty()
        && categorized.intro.is_empty()
        && categorized.source.is_empty()
    {
        div()
            .w_full()
            .text_xs()
            .text_color(hero.muted)
            .child(crate::i18n::rtl_paragraph(
                s.update_release_notes_empty,
                rtl,
            ))
            .into_any_element()
    } else {
        render_release_notes_categories(categorized, s, &hero, theme, rtl).into_any_element()
    };

    let notes_section = v_flex()
        .w_full()
        .gap_3()
        .when(rtl, |c| c.items_end())
        .child(
            h_flex()
                .items_center()
                .gap_1p5()
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    icons::solar_linear_icon("document-text")
                        .size(px(14.))
                        .flex_shrink_0()
                        .text_color(hero.muted),
                )
                .child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(hero.muted)
                        .child(crate::i18n::rtl_text(s.update_release_notes_title, rtl)),
                ),
        )
        .child(notes_body);

    let mut card = HeroCard::new().surface_opacity(card_alpha).row(header_row);
    if let Some(progress) = progress_row {
        card = card.row(progress);
    }
    if let Some(note) = checksum_note {
        card = card.row(note);
    }
    card = card.row(notes_section);
    card.into_any_element()
}

pub(super) fn build_rich_highlights(
    rt: &updater::ReleaseRichText,
    hero: &HeroTokens,
    _base_color: Hsla,
) -> (
    Vec<(std::ops::Range<usize>, HighlightStyle)>,
    Vec<std::ops::Range<usize>>,
    Vec<String>,
) {
    let mut link_ranges = Vec::new();
    let mut link_urls = Vec::new();
    let mut boundaries = vec![0usize, rt.text.len()];
    for sp in &rt.spans {
        let s = sp.range.start.min(rt.text.len());
        let e = sp.range.end.min(rt.text.len());
        if e > s {
            boundaries.push(s);
            boundaries.push(e);
            if let updater::RichSpanKind::Link(url) = &sp.kind {
                link_ranges.push(s..e);
                link_urls.push(url.clone());
            }
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut highlights = Vec::new();
    for pair in boundaries.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b <= a {
            continue;
        }
        let mut style = HighlightStyle::default();
        let mut any = false;
        for sp in &rt.spans {
            if sp.range.start <= a && sp.range.end >= b {
                any = true;
                match &sp.kind {
                    updater::RichSpanKind::Bold => {
                        style.font_weight = Some(FontWeight::SEMIBOLD);
                        if style.color.is_none() {
                            style.color = Some(hero.foreground);
                        }
                    }
                    updater::RichSpanKind::Italic => {
                        style.font_style = Some(FontStyle::Italic);
                    }
                    updater::RichSpanKind::Strikethrough => {
                        style.strikethrough = Some(StrikethroughStyle {
                            thickness: px(1.),
                            color: None,
                        });
                    }
                    updater::RichSpanKind::Code => {
                        style.background_color = Some(hero.default);
                        style.color = Some(hero.foreground);
                        style.font_weight = Some(FontWeight::MEDIUM);
                    }
                    updater::RichSpanKind::Link(_) => {
                        style.color = Some(hero.accent_soft_foreground);
                        style.underline = Some(UnderlineStyle {
                            thickness: px(1.),
                            color: Some(hero.accent_soft_foreground),
                            wavy: false,
                        });
                    }
                }
            }
        }
        if any {
            highlights.push((a..b, style));
        }
    }

    (highlights, link_ranges, link_urls)
}

pub(super) fn render_rich_text(
    id: ElementId,
    rt: updater::ReleaseRichText,
    hero: &HeroTokens,
    base_color: Hsla,
    rtl: bool,
) -> gpui_kit::AnyElement {
    let (highlights, link_ranges, link_urls) = build_rich_highlights(&rt, hero, base_color);
    let styled = StyledText::new(SharedString::from(rt.text)).with_highlights(highlights);
    let content = if link_ranges.is_empty() {
        styled.into_any_element()
    } else {
        InteractiveText::new(id, styled)
            .on_click(link_ranges, move |ix, _, _| {
                if let Some(url) = link_urls.get(ix) {
                    updater::open_url(url);
                }
            })
            .into_any_element()
    };
    div()
        .w_full()
        .text_size(px(13.))
        .line_height(relative(1.45))
        .text_color(base_color)
        .when(rtl, |d| d.text_right())
        .child(content)
        .into_any_element()
}

pub(super) fn render_release_entry(
    entry: updater::ReleaseEntry,
    id_seed: usize,
    s: &'static Strings,
    hero: &HeroTokens,
    mono_family: &SharedString,
    rtl: bool,
) -> gpui_kit::AnyElement {
    match entry {
        updater::ReleaseEntry::Paragraph(rt) => render_rich_text(
            ("rn-para", id_seed).into(),
            rt,
            hero,
            hero.foreground.opacity(0.88),
            rtl,
        ),
        updater::ReleaseEntry::Bullet { depth, content } => {
            let marker = match depth {
                0 => "•",
                1 => "◦",
                _ => "▪",
            };
            let indent = px(f32::from(depth) * 16.0);
            h_flex()
                .w_full()
                .items_start()
                .gap_2()
                .when(rtl, |r| r.flex_row_reverse().pr(indent))
                .when(!rtl, |r| r.pl(indent))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(relative(1.45))
                        .text_color(hero.muted)
                        .flex_shrink_0()
                        .child(marker),
                )
                .child(div().flex_1().min_w_0().child(render_rich_text(
                    ("rn-bullet", id_seed).into(),
                    content,
                    hero,
                    hero.muted,
                    rtl,
                )))
                .into_any_element()
        }
        updater::ReleaseEntry::Callout { kind, paragraphs } => {
            let (bar, bg, title_fg, header) = match kind {
                updater::CalloutKind::Note => (
                    hero.accent,
                    hero.accent_soft.opacity(0.55),
                    hero.accent_soft_foreground,
                    Some(("document-text", s.update_callout_note)),
                ),
                updater::CalloutKind::Tip => (
                    hero.success,
                    hero.success_soft.opacity(0.55),
                    hero.success_soft_foreground,
                    Some(("star", s.update_callout_tip)),
                ),
                updater::CalloutKind::Important => (
                    hero.accent,
                    hero.accent_soft.opacity(0.65),
                    hero.accent_soft_foreground,
                    Some(("bell", s.update_callout_important)),
                ),
                updater::CalloutKind::Warning => (
                    hero.warning,
                    hero.warning_soft.opacity(0.55),
                    hero.warning_soft_foreground,
                    Some(("danger-circle", s.update_callout_warning)),
                ),
                updater::CalloutKind::Caution => (
                    hero.danger,
                    hero.danger_soft.opacity(0.55),
                    hero.danger_soft_foreground,
                    Some(("danger-circle", s.update_callout_caution)),
                ),
                updater::CalloutKind::Quote => (
                    hero.separator,
                    hero.default.opacity(0.45),
                    hero.foreground,
                    None,
                ),
            };
            h_flex()
                .w_full()
                .items_stretch()
                .rounded(hero.radius.md)
                .bg(bg)
                .when(rtl, |r| r.flex_row_reverse())
                .child(
                    div()
                        .w(px(3.5))
                        .flex_shrink_0()
                        .when(rtl, |d| d.rounded_r(hero.radius.md))
                        .when(!rtl, |d| d.rounded_l(hero.radius.md))
                        .bg(bar),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .px_3p5()
                        .py_2p5()
                        .gap_1p5()
                        .when(rtl, |c| c.items_end())
                        .when_some(header, |col, (icon_slug, label)| {
                            col.child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .when(rtl, |r| r.flex_row_reverse())
                                    .text_color(title_fg)
                                    .child(icons::solar_linear_icon(icon_slug).size(px(14.)))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_semibold()
                                            .child(crate::i18n::rtl_text(label, rtl)),
                                    ),
                            )
                        })
                        .children(paragraphs.into_iter().enumerate().map(|(pi, rt)| {
                            render_rich_text(
                                ("rn-callout", id_seed * 100 + pi).into(),
                                rt,
                                hero,
                                hero.foreground.opacity(0.9),
                                rtl,
                            )
                        })),
                )
                .into_any_element()
        }
        updater::ReleaseEntry::CodeBlock(code) => div()
            .w_full()
            .rounded(hero.radius.md)
            .border_1()
            .border_color(hero.separator.opacity(0.6))
            .bg(hero.default.opacity(0.7))
            .px_3()
            .py_2()
            .font_family(mono_family.clone())
            .text_xs()
            .text_color(hero.foreground)
            .child(code)
            .into_any_element(),
    }
}

pub(super) fn render_release_notes_categories(
    categorized: updater::CategorizedReleaseNotes,
    s: &'static Strings,
    hero: &HeroTokens,
    theme: &Theme,
    rtl: bool,
) -> impl IntoElement {
    let mono_family = theme.mono_font_family.clone();
    let mut seed = 1usize;

    let mut container = v_flex().w_full().gap_3().when(rtl, |c| c.items_end());

    if !categorized.intro.is_empty() {
        let mut intro_col = v_flex().w_full().gap_2().when(rtl, |c| c.items_end());
        for entry in categorized.intro {
            seed += 1;
            intro_col = intro_col.child(render_release_entry(
                entry,
                seed,
                s,
                hero,
                &mono_family,
                rtl,
            ));
        }
        container = container.child(intro_col);
    }

    for (cat, entries) in categorized.sections {
        let (label, icon_slug, icon_color) = match cat {
            updater::ReleaseCategory::NewFeatures => (
                s.update_cat_new_features,
                "sparkles",
                hero.accent_soft_foreground,
            ),
            updater::ReleaseCategory::Improvements => (
                s.update_cat_improvements,
                "tuning-2",
                hero.success_soft_foreground,
            ),
            updater::ReleaseCategory::BugFixes => (
                s.update_cat_bug_fixes,
                "wrench",
                hero.warning_soft_foreground,
            ),
            updater::ReleaseCategory::MinorChanges => (
                s.update_cat_minor_changes,
                "list",
                hero.muted,
            ),
        };
        let top_count = entries
            .iter()
            .filter(|e| matches!(e, updater::ReleaseEntry::Bullet { depth: 0, .. }))
            .count();
        let display_count = if top_count > 0 {
            top_count
        } else {
            entries
                .iter()
                .filter(|e| matches!(e, updater::ReleaseEntry::Bullet { .. }))
                .count()
        };

        let mut sec = v_flex()
            .w_full()
            .gap_1p5()
            .when(rtl, |c| c.items_end())
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .when(rtl, |r| r.flex_row_reverse())
                    .child(
                        icons::solar_linear_icon(icon_slug)
                            .size(px(15.))
                            .flex_shrink_0()
                            .text_color(icon_color),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .text_color(hero.foreground)
                            .child(crate::i18n::rtl_text(label, rtl)),
                    )
                    .when(display_count > 0, |r| {
                        r.child(
                            div()
                                .rounded_full()
                                .bg(hero.default.opacity(0.8))
                                .px_1p5()
                                .py(px(1.))
                                .text_size(px(11.))
                                .font_medium()
                                .text_color(hero.muted)
                                .child(format!("{display_count}")),
                        )
                    }),
            );
        for entry in entries {
            seed += 1;
            sec = sec.child(render_release_entry(
                entry,
                seed,
                s,
                hero,
                &mono_family,
                rtl,
            ));
        }
        container = container.child(sec);
    }

    if !categorized.source.is_empty() {
        let mut source_sec = v_flex()
            .w_full()
            .gap_1p5()
            .when(rtl, |c| c.items_end())
            .child(HeroSeparator::horizontal().opacity(0.6).my_1())
            .child(
                h_flex()
                    .items_center()
                    .gap_1p5()
                    .when(rtl, |r| r.flex_row_reverse())
                    .text_color(hero.muted)
                    .child(icons::solar_linear_icon("programming").size(px(13.)))
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .child(crate::i18n::rtl_text(s.update_cat_source, rtl)),
                    ),
            );
        for entry in categorized.source {
            seed += 1;
            let row = match entry {
                updater::ReleaseEntry::Bullet { depth: 0, content } => render_rich_text(
                    ("rn-source", seed).into(),
                    content,
                    hero,
                    hero.muted,
                    rtl,
                ),
                other => render_release_entry(other, seed, s, hero, &mono_family, rtl),
            };
            source_sec = source_sec.child(row);
        }
        container = container.child(source_sec);
    }

    container
}
