use super::{AppPage, AppearanceSubPage, GoToSubPage, MenuToolsSubPage, SystemSubPage};

/// Where a "New" settings item lives in the Settings window hierarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum NewItemLocation {
    Page(AppPage),
    GeneralSurfaces,
    AppearanceSub(AppearanceSubPage),
    MenuToolsSub(MenuToolsSubPage),
    GoToSub(GoToSubPage),
    SystemSub(SystemSubPage),
}

#[allow(dead_code)]
impl NewItemLocation {
    pub(crate) const fn page(self) -> AppPage {
        match self {
            Self::Page(page) => page,
            Self::GeneralSurfaces => AppPage::General,
            Self::AppearanceSub(_) => AppPage::Appearance,
            Self::MenuToolsSub(_) => AppPage::MenuTools,
            Self::GoToSub(_) => AppPage::GoTo,
            Self::SystemSub(_) => AppPage::System,
        }
    }
}

/// Registry entry for a setting introduced in a release (`v0.5.0+`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct NewSettingItem {
    pub id: &'static str,
    pub since_version: &'static str,
    pub location: NewItemLocation,
}

/// Active "New" settings items for upcoming releases (`v0.5.0+`).
/// Prune very old releases over time so long-gap upgraders never see clutter.
pub(crate) const NEW_SETTING_ITEMS: &[NewSettingItem] = &[
    NewSettingItem {
        id: "taskbar_app_menus",
        since_version: "0.5.0",
        location: NewItemLocation::GeneralSurfaces,
    },
    NewSettingItem {
        id: "taskbar_hover_preview",
        since_version: "0.5.0",
        location: NewItemLocation::GeneralSurfaces,
    },
    NewSettingItem {
        id: "settings_content_width",
        since_version: "0.5.0",
        location: NewItemLocation::Page(AppPage::Appearance),
    },
];

pub(super) fn is_item_new_in(
    items: &[NewSettingItem],
    id: &str,
    baseline: Option<&str>,
    seen: &[String],
) -> bool {
    let Some(item) = items.iter().find(|item| item.id == id) else {
        return false;
    };
    is_entry_new(item, baseline, seen)
}

pub(super) fn is_entry_new(
    item: &NewSettingItem,
    baseline: Option<&str>,
    seen: &[String],
) -> bool {
    if seen.iter().any(|s| s == item.id) {
        return false;
    }
    match baseline {
        // Existing config created before version tracking existed (`<= v0.4.0`).
        None => true,
        Some(ver) => crate::updater::is_newer_version(ver, item.since_version),
    }
}

pub(super) fn has_new_in_page_in(
    items: &[NewSettingItem],
    page: AppPage,
    baseline: Option<&str>,
    seen: &[String],
) -> bool {
    items
        .iter()
        .any(|item| item.location.page() == page && is_entry_new(item, baseline, seen))
}

pub(super) fn has_new_in_location_in(
    items: &[NewSettingItem],
    location: NewItemLocation,
    baseline: Option<&str>,
    seen: &[String],
) -> bool {
    items
        .iter()
        .any(|item| item.location == location && is_entry_new(item, baseline, seen))
}

/// Marks every currently-new item at `location` as seen.
/// Returns `true` when `seen` changed and should be saved to `config.json`.
pub(super) fn mark_location_seen_in(
    items: &[NewSettingItem],
    location: NewItemLocation,
    baseline: Option<&str>,
    seen: &mut Vec<String>,
) -> bool {
    let mut changed = false;
    for item in items {
        if item.location == location && is_entry_new(item, baseline, seen) {
            seen.push(item.id.to_string());
            changed = true;
        }
    }
    changed
}

#[allow(dead_code)]
pub(crate) fn is_item_new(id: &str, baseline: Option<&str>, seen: &[String]) -> bool {
    is_item_new_in(NEW_SETTING_ITEMS, id, baseline, seen)
}

pub(crate) fn has_new_in_page(page: AppPage, baseline: Option<&str>, seen: &[String]) -> bool {
    has_new_in_page_in(NEW_SETTING_ITEMS, page, baseline, seen)
}

pub(crate) fn has_new_in_location(
    location: NewItemLocation,
    baseline: Option<&str>,
    seen: &[String],
) -> bool {
    has_new_in_location_in(NEW_SETTING_ITEMS, location, baseline, seen)
}

pub(crate) fn mark_location_seen(
    location: NewItemLocation,
    baseline: Option<&str>,
    seen: &mut Vec<String>,
) -> bool {
    mark_location_seen_in(NEW_SETTING_ITEMS, location, baseline, seen)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[NewSettingItem] = &[
        NewSettingItem {
            id: "alpha",
            since_version: "0.5.0",
            location: NewItemLocation::Page(AppPage::General),
        },
        NewSettingItem {
            id: "beta",
            since_version: "0.5.0",
            location: NewItemLocation::AppearanceSub(AppearanceSubPage::Icons),
        },
        NewSettingItem {
            id: "gamma",
            since_version: "0.6.0",
            location: NewItemLocation::AppearanceSub(AppearanceSubPage::MenuTheme),
        },
    ];

    #[test]
    fn first_time_user_sees_nothing_for_current_version() {
        assert!(!is_item_new_in(SAMPLE, "alpha", Some("0.5.0"), &[]));
        assert!(!has_new_in_page_in(SAMPLE, AppPage::General, Some("0.5.0"), &[]));
        assert!(is_item_new_in(SAMPLE, "gamma", Some("0.5.0"), &[]));
    }

    #[test]
    fn pre_feature_config_sees_all_unseen_items() {
        assert!(is_item_new_in(SAMPLE, "alpha", None, &[]));
        assert!(is_item_new_in(SAMPLE, "beta", None, &[]));
        assert!(is_item_new_in(SAMPLE, "gamma", None, &[]));
    }

    #[test]
    fn multi_version_gap_shows_all_newer_items() {
        assert!(is_item_new_in(SAMPLE, "alpha", Some("0.1.0"), &[]));
        assert!(is_item_new_in(SAMPLE, "beta", Some("0.1.0"), &[]));
        assert!(is_item_new_in(SAMPLE, "gamma", Some("0.1.0"), &[]));
        assert!(!has_new_in_page_in(SAMPLE, AppPage::System, Some("0.1.0"), &[]));
    }

    #[test]
    fn dismissing_parent_page_keeps_subpage_items_new() {
        let mut seen = Vec::new();
        assert!(!mark_location_seen_in(
            SAMPLE,
            NewItemLocation::Page(AppPage::Appearance),
            Some("0.4.0"),
            &mut seen,
        ));
        assert!(has_new_in_page_in(SAMPLE, AppPage::Appearance, Some("0.4.0"), &seen));
        assert!(has_new_in_location_in(
            SAMPLE,
            NewItemLocation::AppearanceSub(AppearanceSubPage::Icons),
            Some("0.4.0"),
            &seen,
        ));

        assert!(mark_location_seen_in(
            SAMPLE,
            NewItemLocation::AppearanceSub(AppearanceSubPage::Icons),
            Some("0.4.0"),
            &mut seen,
        ));
        assert!(!is_item_new_in(SAMPLE, "beta", Some("0.4.0"), &seen));
        // Second dismiss on same subpage is a no-op.
        assert!(!mark_location_seen_in(
            SAMPLE,
            NewItemLocation::AppearanceSub(AppearanceSubPage::Icons),
            Some("0.4.0"),
            &mut seen,
        ));
        // Sibling subpage remains new.
        assert!(has_new_in_page_in(SAMPLE, AppPage::Appearance, Some("0.4.0"), &seen));
    }

    #[test]
    fn v050_registry_lights_up_general_and_appearance_for_upgraders() {
        assert!(has_new_in_page(AppPage::General, None, &[]));
        assert!(has_new_in_location(NewItemLocation::GeneralSurfaces, None, &[]));
        assert!(has_new_in_page(AppPage::Appearance, Some("0.4.0"), &[]));
        assert!(is_item_new("taskbar_app_menus", Some("0.4.0"), &[]));
        assert!(is_item_new("taskbar_hover_preview", Some("0.4.0"), &[]));
        assert!(is_item_new("settings_content_width", Some("0.4.0"), &[]));
        assert!(!has_new_in_page(AppPage::General, Some("0.5.0"), &[]));
        assert!(!has_new_in_page(AppPage::Appearance, Some("0.5.0"), &[]));
    }

    #[test]
    fn config_serde_distinguishes_fresh_and_legacy_configs() {
        let fresh = crate::config::Config::default();
        assert_eq!(
            fresh.new_features_since.as_deref(),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert!(fresh.seen_new_items.is_empty());

        let legacy: crate::config::Config = serde_json::from_str("{}").unwrap();
        assert_eq!(legacy.new_features_since, None);
        assert!(legacy.seen_new_items.is_empty());
    }
}
