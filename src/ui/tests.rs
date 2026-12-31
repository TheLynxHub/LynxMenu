use gpui_kit::Keystroke;
use gpui_kit::component::kbd::Kbd;

use super::format_bytes;

#[test]
fn formats_extension_timings_cleanly() {
    assert_eq!(super::format_elapsed_us(420), "0.4 ms");
    assert_eq!(super::format_elapsed_us(3_250), "3.2 ms");
    assert_eq!(super::format_elapsed_us(42_800), "43 ms");
    assert_eq!(super::format_elapsed_us(185_000), "185 ms");
}

#[test]
fn formats_log_sizes_cleanly() {
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1536), "1.5 KB");
    assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
}

#[test]
fn windows_shortcuts_format_consistently() {
    assert_eq!(Kbd::format(&Keystroke::parse("ctrl-1").unwrap()), "Ctrl+1");
    assert_eq!(Kbd::format(&Keystroke::parse("ctrl-q").unwrap()), "Ctrl+Q");
    assert_eq!(Kbd::format(&Keystroke::parse("cmd-x").unwrap()), "Win+X");
}

#[test]
fn window_opacity_scales_all_surfaces_proportionally() {
    assert!((super::scaled_surface_opacity(84, 0.84) - 0.84).abs() < 1e-5);
    assert!((super::scaled_surface_opacity(84, 0.77) - 0.77).abs() < 1e-5);
    assert!((super::scaled_surface_opacity(84, 0.65) - 0.65).abs() < 1e-5);
    assert_eq!(super::scaled_surface_opacity(0, 0.84), 0.0);
    assert_eq!(super::scaled_surface_opacity(100, 0.92), 1.0);
}

#[test]
fn sidebar_search_matches_english_and_localized_queries() {
    use crate::i18n::Language;
    use super::{AppPage, SearchTarget};
    assert!(super::search_settings_entries("   ", Language::English).is_empty());

    let font_hits = super::search_settings_entries("font", Language::English);
    assert!(
        font_hits
            .iter()
            .any(|h| h.target == SearchTarget::Page(AppPage::Appearance))
    );

    let hash_hits = super::search_settings_entries("sha256", Language::Persian);
    assert!(hash_hits.iter().any(|h| {
        h.target == SearchTarget::MenuToolsSub(super::MenuToolsSubPage::Clipboard)
    }));

    let folder_size_hits = super::search_settings_entries("folder size", Language::English);
    assert!(folder_size_hits.iter().any(|h| {
        h.target == SearchTarget::MenuToolsSub(super::MenuToolsSubPage::FolderSize)
    }));

    let ownership_hits = super::search_settings_entries("ownership", Language::English);
    assert!(ownership_hits.iter().any(|h| {
        h.target == SearchTarget::MenuToolsSub(super::MenuToolsSubPage::QuickUtilities)
    }));

    let menu_tools_hits = super::search_settings_entries("menu tools", Language::English);
    assert!(
        menu_tools_hits
            .iter()
            .any(|h| h.target == SearchTarget::Page(AppPage::MenuTools))
    );

    let go_to_hits = super::search_settings_entries("go to", Language::English);
    assert!(
        go_to_hits
            .iter()
            .any(|h| h.target == SearchTarget::Page(AppPage::GoTo))
    );
    assert!(
        go_to_hits
            .iter()
            .any(|h| h.target == SearchTarget::GoToSub(super::GoToSubPage::CustomItems))
    );
    assert!(
        go_to_hits
            .iter()
            .any(|h| h.target == SearchTarget::GoToSub(super::GoToSubPage::BuiltIn))
    );

    let ext_hits = super::search_settings_entries("profiler", Language::English);
    assert!(
        ext_hits
            .iter()
            .any(|h| h.target == SearchTarget::Page(AppPage::Extensions))
    );

    let upd_hits = super::search_settings_entries("updates", Language::English);
    assert!(
        upd_hits
            .iter()
            .any(|h| h.target == SearchTarget::Page(AppPage::Updates))
    );

    let sc_hits = super::search_settings_entries("bypass", Language::English);
    assert!(
        sc_hits
            .iter()
            .any(|h| h.target == SearchTarget::ShortcutsDialog)
    );

    let surfaces_hits = super::search_settings_entries("taskbar", Language::English);
    assert!(
        surfaces_hits
            .iter()
            .any(|h| h.target == SearchTarget::GeneralSurfaces)
    );

    let liquid_hits = super::search_settings_entries("liquid glass", Language::English);
    assert!(liquid_hits.iter().any(|h| {
        h.target == SearchTarget::AppearanceSub(super::AppearanceSubPage::MenuTheme)
    }));

    let solar_hits = super::search_settings_entries("solar", Language::English);
    assert!(
        solar_hits
            .iter()
            .any(|h| h.target == SearchTarget::AppearanceSub(super::AppearanceSubPage::Icons))
    );

    let compact_hits = super::search_settings_entries("compact", Language::English);
    assert!(compact_hits.iter().any(|h| {
        h.target == SearchTarget::AppearanceSub(super::AppearanceSubPage::LayoutMotion)
    }));

    let fa_hits = super::search_settings_entries("زبان", Language::Persian);
    assert!(
        fa_hits
            .iter()
            .any(|h| h.target == SearchTarget::Page(AppPage::General))
    );

    assert!(super::search_settings_entries("zzznomatch999", Language::English).is_empty());
}

#[test]
fn general_surfaces_summary_tracks_active_and_enabled_counts() {
    let s = crate::i18n::Language::English.strings();
    let (count, text) =
        super::general_surfaces_summary(true, true, false, false, false, true, true, false, s);
    assert_eq!(count, 3);
    assert!(text.contains(s.surface_taskbar_title));
    assert!(!text.contains(s.surface_notif_title));
    assert!(text.contains(", "));

    let s_fa = crate::i18n::Language::Persian.strings();
    let (_, fa_text) =
        super::general_surfaces_summary(true, true, false, false, false, true, false, true, s_fa);
    assert!(fa_text.contains("، "));

    let (zero, none_text) =
        super::general_surfaces_summary(true, false, false, false, false, false, false, false, s);
    assert_eq!(zero, 0);
    assert_eq!(none_text, s.additional_surfaces_none);

    let (paused_count, paused_text) =
        super::general_surfaces_summary(false, true, false, false, true, false, false, false, s);
    assert_eq!(paused_count, 2);
    assert_eq!(paused_text, s.additional_surfaces_paused);
}

#[test]
fn appearance_summaries_stay_concise_across_modes() {
    let s = crate::i18n::Language::English.strings();
    assert_eq!(
        super::appearance_icons_summary(
            crate::config::IconPack::Solar,
            crate::config::SolarIconStyle::LineDuotone,
            s,
        ),
        "Solar · Linear Duotone"
    );
    assert_eq!(
        super::appearance_icons_summary(
            crate::config::IconPack::Lucide,
            crate::config::SolarIconStyle::Bold,
            s,
        ),
        s.icon_pack_lucide
    );
    assert_eq!(
        super::appearance_layout_summary(
            crate::registry::MenuDensity::Standard,
            crate::config::MenuAnimation::None,
            crate::config::AnimationSpeed::Snappy,
            s,
        ),
        "Standard · None"
    );
    assert_eq!(
        super::appearance_layout_summary(
            crate::registry::MenuDensity::Compact,
            crate::config::MenuAnimation::Windows,
            crate::config::AnimationSpeed::Smooth,
            s,
        ),
        "Compact · Windows · Smooth"
    );
}

#[test]
fn menu_tools_helpers_count_clipboard_and_format_examples() {
    let mut extra = crate::config::ExtraFeatures::default();
    assert_eq!(super::clipboard_active_count(&extra), 0);
    extra.copy_path_submenu = true;
    extra.copy_file_hash = true;
    assert_eq!(super::clipboard_active_count(&extra), 2);
    extra.copy_relative_path = true;
    extra.copy_file_contents = true;
    assert_eq!(super::clipboard_active_count(&extra), 4);

    assert!(super::copy_path_format_example(crate::config::CopyPathFormat::Quoted).starts_with('"'));
    assert!(!super::copy_path_format_example(crate::config::CopyPathFormat::Unquoted).contains('"'));
    assert!(super::copy_path_format_example(crate::config::CopyPathFormat::ForwardSlashes).contains('/'));
}

#[test]
fn go_to_helpers_count_groups_items_and_hidden_builtins() {
    let s = crate::i18n::Language::English.strings();
    let mut extra = crate::config::ExtraFeatures::default();
    extra.go_to_folders = false;
    extra.go_to_drives = false;
    extra.go_to_quick_access = false;
    extra.go_to_settings = false;
    extra.go_to_tools = false;
    assert_eq!(super::go_to_enabled_groups_count(&extra), 0);

    extra.go_to_folders = true;
    extra.go_to_drives = true;
    extra.go_to_settings = true;
    assert_eq!(super::go_to_enabled_groups_count(&extra), 3);

    assert_eq!(super::go_to_format_item_count(0, s), "None");
    assert_eq!(super::go_to_format_item_count(1, s), "1 item");
    assert_eq!(super::go_to_format_item_count(4, s), "4 items");

    let hidden = vec!["downloads".to_string(), "TEMP".to_string(), "set_power".to_string()];
    assert_eq!(
        super::go_to_group_hidden_count(crate::shell_go_to::BUILTIN_FOLDERS, &hidden),
        2
    );
    assert_eq!(
        super::go_to_group_hidden_count(crate::shell_go_to::BUILTIN_SETTINGS, &hidden),
        1
    );
    assert_eq!(
        super::go_to_group_hidden_count(crate::shell_go_to::BUILTIN_TOOLS, &hidden),
        0
    );
}

#[test]
fn extensions_filter_sort_and_status_classification_work() {
    let rows = vec![
        crate::ExtensionDiagRow {
            clsid: "{AAAA}".into(),
            name: "Alpha Fast".into(),
            last_elapsed_us: Some(4_200),
            is_local_server: false,
            blocked: false,
        },
        crate::ExtensionDiagRow {
            clsid: "{BBBB}".into(),
            name: "Beta Slow".into(),
            last_elapsed_us: Some(48_000),
            is_local_server: true,
            blocked: false,
        },
        crate::ExtensionDiagRow {
            clsid: "{CCCC}".into(),
            name: "Gamma Very Slow".into(),
            last_elapsed_us: Some(142_000),
            is_local_server: false,
            blocked: false,
        },
        crate::ExtensionDiagRow {
            clsid: "{DDDD}".into(),
            name: "Delta Blocked".into(),
            last_elapsed_us: None,
            is_local_server: false,
            blocked: true,
        },
        crate::ExtensionDiagRow {
            clsid: "{EEEE}".into(),
            name: "Epsilon Pending".into(),
            last_elapsed_us: None,
            is_local_server: false,
            blocked: false,
        },
    ];

    assert_eq!(
        super::ExtensionRowStatus::from_row(&rows[0]),
        super::ExtensionRowStatus::Fast
    );
    assert_eq!(
        super::ExtensionRowStatus::from_row(&rows[1]),
        super::ExtensionRowStatus::Slow
    );
    assert_eq!(
        super::ExtensionRowStatus::from_row(&rows[2]),
        super::ExtensionRowStatus::VerySlow
    );
    assert_eq!(
        super::ExtensionRowStatus::from_row(&rows[3]),
        super::ExtensionRowStatus::Blocked
    );
    assert_eq!(
        super::ExtensionRowStatus::from_row(&rows[4]),
        super::ExtensionRowStatus::Pending
    );

    let slowest_first = super::filter_and_sort_extensions(
        &rows,
        super::ExtensionFilter::All,
        "",
        super::ExtensionSortColumn::LoadTime,
        crate::heroui::HeroTableSortDirection::Descending,
    );
    assert_eq!(slowest_first[0].name, "Gamma Very Slow");
    assert_eq!(slowest_first[1].name, "Beta Slow");
    assert_eq!(slowest_first[2].name, "Alpha Fast");

    let slow_only = super::filter_and_sort_extensions(
        &rows,
        super::ExtensionFilter::Slow,
        "",
        super::ExtensionSortColumn::LoadTime,
        crate::heroui::HeroTableSortDirection::Descending,
    );
    assert_eq!(slow_only.len(), 2);

    let blocked_only = super::filter_and_sort_extensions(
        &rows,
        super::ExtensionFilter::Blocked,
        "",
        super::ExtensionSortColumn::Name,
        crate::heroui::HeroTableSortDirection::Ascending,
    );
    assert_eq!(blocked_only.len(), 1);
    assert_eq!(blocked_only[0].name, "Delta Blocked");

    let by_clsid = super::filter_and_sort_extensions(
        &rows,
        super::ExtensionFilter::All,
        "bbbb",
        super::ExtensionSortColumn::Name,
        crate::heroui::HeroTableSortDirection::Ascending,
    );
    assert_eq!(by_clsid.len(), 1);
    assert_eq!(by_clsid[0].name, "Beta Slow");
    assert!(!super::has_rtl_script("Notepad++"));
    assert!(super::has_rtl_script("افزونه Notepad++"));

    // Rounded display thresholds agree between readout and status classification.
    let make_row = |us: u64| crate::ExtensionDiagRow {
        clsid: "{TEST}".into(),
        name: "Boundary".into(),
        last_elapsed_us: Some(us),
        is_local_server: false,
        blocked: false,
    };
    assert_eq!(super::format_elapsed_us(29_499), "29 ms");
    assert_eq!(
        super::ExtensionRowStatus::from_row(&make_row(29_499)),
        super::ExtensionRowStatus::Fast
    );
    assert_eq!(super::format_elapsed_us(29_500), "30 ms");
    assert_eq!(
        super::ExtensionRowStatus::from_row(&make_row(29_500)),
        super::ExtensionRowStatus::Slow
    );
    assert_eq!(super::format_elapsed_us(99_499), "99 ms");
    assert_eq!(
        super::ExtensionRowStatus::from_row(&make_row(99_499)),
        super::ExtensionRowStatus::Slow
    );
    assert_eq!(super::format_elapsed_us(99_500), "100 ms");
    assert_eq!(
        super::ExtensionRowStatus::from_row(&make_row(99_500)),
        super::ExtensionRowStatus::VerySlow
    );
    assert_eq!(super::format_elapsed_us(99_999), "100 ms");
    assert_eq!(
        super::ExtensionRowStatus::from_row(&make_row(99_999)),
        super::ExtensionRowStatus::VerySlow
    );
}

#[test]
fn system_hook_health_and_search_deep_links_work() {
    use super::{SearchTarget, SystemHookHealth, SystemSubPage};
    use crate::i18n::Language;

    assert_eq!(
        SystemHookHealth::from_state(false, false, false, false),
        SystemHookHealth::NotInstalled
    );
    assert_eq!(
        SystemHookHealth::from_state(true, true, false, true),
        SystemHookHealth::Mismatch
    );
    assert_eq!(
        SystemHookHealth::from_state(true, false, true, true),
        SystemHookHealth::Paused
    );
    assert_eq!(
        SystemHookHealth::from_state(true, true, true, false),
        SystemHookHealth::Waiting
    );
    assert_eq!(
        SystemHookHealth::from_state(true, true, true, true),
        SystemHookHealth::Active
    );

    let s = Language::English.strings();
    assert_eq!(
        SystemHookHealth::Active.diag_summary(true, s),
        (s.sys_diag_healthy, false)
    );
    assert_eq!(
        SystemHookHealth::Active.diag_summary(false, s),
        (s.sys_diag_attention, true)
    );
    assert_eq!(
        SystemHookHealth::Mismatch.diag_summary(true, s),
        (s.sys_diag_attention, true)
    );

    let cache_hits = super::search_settings_entries("cache", Language::English);
    assert!(
        cache_hits
            .iter()
            .any(|h| h.target == SearchTarget::SystemSub(SystemSubPage::Cache))
    );
    let diag_hits = super::search_settings_entries("named pipe", Language::English);
    assert!(
        diag_hits
            .iter()
            .any(|h| h.target == SearchTarget::SystemSub(SystemSubPage::Diagnostics))
    );
}

#[test]
fn updates_page_status_and_search_cover_all_states() {
    use super::{AppPage, SearchTarget, UpdatesStatusView};
    use crate::i18n::Language;
    use crate::updater::{ReleaseInfo, UpdateState};

    let sample = ReleaseInfo {
        version: "0.3.0".into(),
        tag_name: "v0.3.0".into(),
        html_url: "https://github.com/TheLynxHub/LynxMenu/releases".into(),
        published_date: Some("2026-12-28".into()),
        body: String::new(),
        setup_url: None,
        setup_size: None,
        sha256: None,
        sha256_url: None,
    };
    let s = Language::English.strings();

    assert_eq!(UpdatesStatusView::from_state(&UpdateState::Idle), UpdatesStatusView::Idle);
    assert!(UpdatesStatusView::Idle.chip(s).is_none());
    assert!(UpdatesStatusView::Checking.chip(s).is_none());
    assert!(UpdatesStatusView::Downloading.chip(s).is_none());
    assert!(UpdatesStatusView::Verifying.chip(s).is_none());
    assert!(UpdatesStatusView::UpToDate.chip(s).is_some());
    let dark_hero = crate::heroui::HeroTokens::dark();
    assert_eq!(
        UpdatesStatusView::Verifying.badge_colors(&dark_hero, true),
        (dark_hero.accent_soft, dark_hero.accent_soft_foreground)
    );
    assert_eq!(
        UpdatesStatusView::from_state(&UpdateState::Available(sample.clone())),
        UpdatesStatusView::Available
    );
    assert_eq!(
        UpdatesStatusView::from_state(&UpdateState::Verifying { info: sample.clone() }),
        UpdatesStatusView::Verifying
    );
    assert_eq!(
        UpdatesStatusView::from_state(&UpdateState::Error {
            message: "net".into(),
            release_url: None,
        }),
        UpdatesStatusView::Error
    );
    // Ensure chip label and subtitle never duplicate the exact same text.
    for view in [
        UpdatesStatusView::Idle,
        UpdatesStatusView::Checking,
        UpdatesStatusView::UpToDate,
        UpdatesStatusView::Available,
        UpdatesStatusView::Downloading,
        UpdatesStatusView::Verifying,
        UpdatesStatusView::Ready,
        UpdatesStatusView::Error,
    ] {
        if let Some((chip, _)) = view.chip(s) {
            assert_ne!(chip, view.subtitle(s));
        }
    }

    let hits = super::search_settings_entries("automatic", Language::English);
    assert!(hits.iter().any(|h| h.target == SearchTarget::Page(AppPage::Updates)));
}

#[test]
fn modified_helpers_match_extra_features_defaults() {
    use super::modified::*;
    let d = crate::config::ExtraFeatures::default();
    assert!(!extra_clipboard_modified(&d));
    assert!(!extra_view_modified(&d));
    assert!(!extra_selection_modified(&d));
    assert!(!extra_attributes_modified(&d));
    assert!(!extra_folder_size_modified(&d));
    assert!(!extra_utilities_modified(&d));
    assert!(!extra_taskbar_modified(&d));
    assert!(!go_to_surfaces_modified(&d));
    assert!(!go_to_custom_modified(&d));
    assert!(!go_to_builtins_modified(&d));

    let mut m = d.clone();
    m.copy_file_hash = true;
    assert!(extra_clipboard_modified(&m));
    m.view_toggles_desktop = true;
    assert!(extra_view_modified(&m));
    m.quick_select_style = crate::config::SelectMenuStyle::Inline;
    assert!(extra_selection_modified(&m));
    m.file_attributes_size = true;
    assert!(extra_attributes_modified(&m));
    m.folder_size_show_items = false;
    assert!(extra_folder_size_modified(&m));
    m.util_unblock_file = true;
    assert!(extra_utilities_modified(&m));
    m.taskbar_power_group = true;
    assert!(extra_taskbar_modified(&m));
    m.go_to_desktop = true;
    assert!(go_to_surfaces_modified(&m));
    m.go_to_hide_missing = true;
    assert!(go_to_custom_modified(&m));
    m.go_to_hidden_builtins.push("downloads".into());
    assert!(go_to_builtins_modified(&m));
}
