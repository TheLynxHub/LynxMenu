use super::*;
use lynxmenu_protocol::MenuEntry;

fn temp_config_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lynxmenu_cfg_test_{}_{}",
        std::process::id(),
        name
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("config.json")
}

#[test]
fn theme_and_density_from_reg_dword() {
    assert_eq!(ThemePreference::default(), ThemePreference::System);
    assert_eq!(ThemePreference::from_reg_dword(0), ThemePreference::System);
    assert_eq!(ThemePreference::from_reg_dword(1), ThemePreference::Light);
    assert_eq!(ThemePreference::from_reg_dword(2), ThemePreference::Dark);
    assert_eq!(ThemePreference::from_reg_dword(99), ThemePreference::System);

    assert_eq!(MenuDensity::default(), MenuDensity::Standard);
    assert_eq!(MenuDensity::from_reg_dword(0), MenuDensity::Standard);
    assert_eq!(MenuDensity::from_reg_dword(1), MenuDensity::Compact);
    assert_eq!(MenuDensity::from_reg_dword(99), MenuDensity::Standard);
    assert!(!MenuDensity::Standard.is_compact());
    assert!(MenuDensity::Compact.is_compact());

    assert!(MenuTheme::Windows11.supports_menu_opacity());
    assert!(MenuTheme::Lynx.supports_menu_opacity());
    assert!(MenuTheme::LiquidGlass.supports_menu_opacity());
    assert!(MenuTheme::SpatialUi.supports_menu_opacity());
    assert!(!MenuTheme::BentoGrid.supports_menu_opacity());
    assert!(!MenuTheme::Material3Expressive.supports_menu_opacity());
    assert!(!MenuTheme::Minimalist.supports_menu_opacity());
    assert!(!MenuTheme::TerminalMono.supports_menu_opacity());
}

#[test]
fn roundtrip_save_and_load_preserves_all_fields() {
    let path = temp_config_path("roundtrip");
    let mut cfg = Config {
        theme: ThemePreference::Dark,
        menu_theme: MenuTheme::Lynx,
        icon_pack: IconPack::WindowsFluent,
        solar_icon_style: SolarIconStyle::Bold,
        solar_duotone_color: SolarDuotoneColor::Custom,
        solar_duotone_custom_color: [0xFF, 0x5F, 0x00],
        adapt_accent: true,
        adapt_accent_custom_color: Some([0xAA, 0x00, 0xFF]),
        menu_density: MenuDensity::Compact,
        menu_animation: MenuAnimation::Windows,
        animation_speed: AnimationSpeed::Smooth,
        taskbar_menus: false,
        notification_center_menus: true,
        edit_box_menus: false,
        extra_features: ExtraFeatures {
            view_toggles: true,
            view_toggles_system_files: true,
            view_toggles_desktop: true,
            view_toggles_checkboxes: true,
            copy_path_submenu: true,
            copy_path_default: CopyPathFormat::ForwardSlashes,
            copy_path_dev_formats: true,
            copy_relative_path: true,
            copy_file_hash: true,
            copy_file_contents: true,
            quick_select: true,
            quick_select_style: SelectMenuStyle::Inline,
            quick_select_same_type: true,
            quick_select_desktop: true,
            file_attributes: true,
            file_attributes_dates: true,
            file_attributes_touch: true,
            file_attributes_size: true,
            folder_size: true,
            folder_size_style: SelectMenuStyle::Submenu,
            folder_size_show_size: true,
            folder_size_show_files: true,
            folder_size_show_folders: true,
            folder_size_show_items: true,
            quick_utilities: true,
            util_change_ext: true,
            util_new_templates: true,
            util_folder_options: true,
            util_take_ownership: true,
            util_reg_dll: true,
            util_unblock_file: true,
            go_to: true,
            go_to_folders: true,
            go_to_settings: true,
            go_to_tools: true,
            go_to_explorer: true,
            go_to_desktop: true,
            go_to_taskbar: true,
            go_to_current_window: true,
            go_to_drives: true,
            go_to_quick_access: true,
            go_to_items: true,
            go_to_pin_action: true,
            go_to_show_add_current: true,
            go_to_show_manage: true,
            go_to_hide_missing: true,
            go_to_hidden_builtins: vec!["startup".into()],
            go_to_custom_items: vec![GoToCustomItem {
                path: r"C:\Projects".into(),
                label: "Projects".into(),
                group: "Work".into(),
                kind: GoToCustomKind::Folder,
            }],
            taskbar_power_actions: true,
            taskbar_window_actions: true,
            taskbar_window_submenu: true,
            taskbar_restart_explorer: true,
            taskbar_restart_explorer_always: true,
            taskbar_power_group: true,
        },
        auto_startup: false,
        start_in_tray: false,
        close_to_tray: false,
        debug_logging: true,
        active_profile: "work".to_string(),
        ..Config::default()
    };
    cfg.exclusions.paths.push(r"C:\Temp".to_string());
    cfg.exclusions.processes.push("notepad.exe".to_string());
    let mut profile = MenuProfile::default();
    profile.hidden_items.push("Share".to_string());
    profile.item_order.push("Open".to_string());
    profile
        .context_orders
        .insert("drive".to_string(), vec!["open".into(), "properties".into()]);
    profile
        .submenu_orders
        .insert("view".to_string(), vec!["details".into(), "list".into()]);
    profile
        .shortcuts
        .insert("Copy path".to_string(), "Ctrl+Shift+C".to_string());
    cfg.profiles.insert("work".to_string(), profile);

    cfg.save_to_path(&path).expect("save config");
    let loaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
    assert_eq!(loaded, cfg);

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn migrates_from_legacy_registry_when_file_missing() {
    let path = temp_config_path("legacy");
    let loaded = Config::load_from_path(&path, || LegacyRegistryPrefs {
        theme: Some(ThemePreference::Light),
        adapt_accent: Some(true),
        menu_density: Some(MenuDensity::Compact),
        taskbar_menus: Some(false),
        auto_startup: Some(false),
        start_in_tray: Some(false),
        close_to_tray: Some(false),
        debug_logging: Some(true),
    });

    assert_eq!(loaded.version, CURRENT_VERSION);
    assert_eq!(loaded.theme, ThemePreference::Light);
    assert!(loaded.adapt_accent);
    assert_eq!(loaded.menu_density, MenuDensity::Compact);
    assert!(!loaded.taskbar_menus);
    assert!(!loaded.notification_center_menus);
    assert!(loaded.edit_box_menus);
    assert!(!loaded.extra_features.view_toggles);
    assert!(!loaded.extra_features.view_toggles_system_files);
    assert!(!loaded.extra_features.view_toggles_desktop);
    assert!(!loaded.extra_features.view_toggles_checkboxes);
    assert!(!loaded.extra_features.copy_path_submenu);
    assert_eq!(loaded.extra_features.copy_path_default, CopyPathFormat::Quoted);
    assert!(!loaded.extra_features.copy_path_dev_formats);
    assert!(!loaded.extra_features.copy_relative_path);
    assert!(!loaded.extra_features.copy_file_hash);
    assert!(!loaded.extra_features.copy_file_contents);
    assert!(!loaded.extra_features.folder_size);
    assert_eq!(loaded.extra_features.folder_size_style, SelectMenuStyle::Submenu);
    assert!(loaded.extra_features.folder_size_show_size);
    assert!(loaded.extra_features.folder_size_show_files);
    assert!(loaded.extra_features.folder_size_show_folders);
    assert!(loaded.extra_features.folder_size_show_items);
    assert!(!loaded.extra_features.quick_select);
    assert_eq!(loaded.extra_features.quick_select_style, SelectMenuStyle::Submenu);
    assert!(!loaded.extra_features.quick_select_same_type);
    assert!(!loaded.extra_features.quick_select_desktop);
    assert!(!loaded.extra_features.go_to);
    assert!(!loaded.extra_features.go_to_folders);
    assert!(!loaded.extra_features.go_to_settings);
    assert!(!loaded.extra_features.go_to_tools);
    assert!(!loaded.extra_features.go_to_explorer);
    assert!(!loaded.extra_features.go_to_desktop);
    assert!(!loaded.extra_features.go_to_taskbar);
    assert!(!loaded.extra_features.go_to_current_window);
    assert!(!loaded.extra_features.taskbar_power_actions);
    assert!(!loaded.extra_features.taskbar_window_actions);
    assert!(!loaded.extra_features.taskbar_window_submenu);
    assert!(!loaded.extra_features.taskbar_restart_explorer);
    assert!(!loaded.extra_features.taskbar_restart_explorer_always);
    assert!(!loaded.extra_features.taskbar_power_group);
    assert!(!loaded.auto_startup);
    assert!(!loaded.start_in_tray);
    assert!(!loaded.close_to_tray);
    assert!(loaded.debug_logging);
    assert!(path.exists());

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn migrates_v0_to_current_version_and_persists() {
    let path = temp_config_path("v0");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{"version": 0, "theme": "dark", "active_profile": ""}"#).unwrap();

    let loaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
    assert_eq!(loaded.version, CURRENT_VERSION);
    assert_eq!(loaded.theme, ThemePreference::Dark);
    assert_eq!(loaded.active_profile, "default");

    let re_read: Config =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(re_read.version, CURRENT_VERSION);

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn corrupt_json_is_backed_up_and_falls_back_to_defaults() {
    let path = temp_config_path("corrupt");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not valid json").unwrap();

    let loaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
    assert_eq!(loaded, Config::default());
    assert!(path.with_extension("json.bak").exists());

    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn font_preference_roundtrips_and_defaults_on_older_config() {
    let legacy: Config = serde_json::from_str(r#"{"version": 1}"#).unwrap();
    assert_eq!(legacy.font, FontPreference::SystemUi);
    assert_eq!(legacy.icon_pack, IconPack::WindowsFluent);
    assert_eq!(legacy.solar_icon_style, SolarIconStyle::LineDuotone);
    assert_eq!(legacy.solar_duotone_color, SolarDuotoneColor::CurrentColor);
    assert_eq!(
        legacy.solar_duotone_custom_color,
        crate::ui_tweaks::LYNX_BLUE_RGB
    );
    assert_eq!(legacy.adapt_accent_custom_color, None);
    assert_eq!(legacy.edit_button_mode, EditButtonMode::HoldCtrl);

    for pref in [
        FontPreference::Default,
        FontPreference::SystemUi,
        FontPreference::System {
            family: "Inter".into(),
        },
        FontPreference::File {
            path: r"C:\Fonts\Custom-Regular.ttf".into(),
            family: "Custom".into(),
        },
    ] {
        let mut cfg = Config::default();
        cfg.font = pref.clone();
        let raw = serde_json::to_string(&cfg).unwrap();
        let decoded: Config = serde_json::from_str(&raw).unwrap();
        assert_eq!(decoded.font, pref);
    }
}

#[test]
fn item_order_reorders_preserves_separators_and_keeps_new_items_last() {
    fn item(id: u32, label: &str) -> MenuEntry {
        MenuEntry::Item {
            id,
            label: label.into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }
    }
    fn labels(entries: &[MenuEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    label.as_str()
                }
                MenuEntry::Separator => "---",
                MenuEntry::Header { label } => label.as_str(),
            })
            .collect()
    }

    let raw = vec![
        item(1, "Open"),
        item(2, "Edit"),
        MenuEntry::Separator,
        item(3, "Copy"),
        item(4, "Properties"),
    ];

    // Single match must not scramble an unrelated menu.
    let one_match = apply_item_order(raw.clone(), &["properties".into()]);
    assert_eq!(labels(&one_match), vec!["Open", "Edit", "---", "Copy", "Properties"]);

    // Reorder Properties to top, keep new item ("Extra") after ordered ones.
    let mut with_extra = raw.clone();
    with_extra.push(item(5, "Extra"));
    let ordered = apply_item_order(
        with_extra,
        &["properties".into(), "edit".into(), "open".into(), "copy".into()],
    );
    assert_eq!(labels(&ordered), vec!["Properties", "Edit", "Open", "---", "Copy", "Extra"]);

    // Merging preserves unseen keys in place without pulling later keys ahead of them.
    let merged = merge_item_order(
        &["view".into(), "copy".into(), "refresh".into()],
        &["Properties".into(), "Copy".into()],
    );
    assert_eq!(merged, vec!["view", "properties", "copy", "refresh"]);

    // Reordering a drive menu must NOT push unmatched background items to the bottom
    // even under a shared/legacy order, and per-context orders isolate menus completely.
    let empty_space = vec![
        item(10, "View"),
        item(11, "Sort by"),
        item(12, "Group by"),
        item(13, "Refresh"),
        MenuEntry::Separator,
        item(14, "Open in Terminal"),
        item(15, "App extensions"),
        MenuEntry::Separator,
        item(16, "Properties"),
        item(17, "Show more options"),
    ];
    let drive_order: Vec<String> = [
        "pin to quick access",
        "open",
        "open in terminal",
        "app extensions",
        "properties",
        "show more options",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let after_legacy = apply_item_order(empty_space.clone(), &drive_order);
    assert_eq!(
        labels(&after_legacy),
        vec![
            "View",
            "Sort by",
            "Group by",
            "Refresh",
            "---",
            "Open in Terminal",
            "App extensions",
            "---",
            "Properties",
            "Show more options",
        ]
    );

    // Moving Properties to the very top of a Drive menu must not affect This PC empty space.
    let mut profile = MenuProfile::default();
    profile.save_root_order(
        "drive",
        &[
            "properties".into(),
            "open".into(),
            "open in terminal".into(),
            "app extensions".into(),
            "show more options".into(),
        ],
    );
    let empty_after_drive =
        apply_menu_layout_for_context(empty_space.clone(), &profile, "virtual_bg", false);
    assert_eq!(labels(&empty_after_drive), labels(&empty_space));

    // While the Drive menu itself DOES apply its saved order.
    let drive_raw = vec![
        item(20, "Open"),
        item(21, "Open in Terminal"),
        item(22, "App extensions"),
        item(23, "Properties"),
        item(24, "Show more options"),
    ];
    let drive_after = apply_menu_layout_for_context(drive_raw, &profile, "drive", false);
    assert_eq!(
        labels(&drive_after),
        vec![
            "Properties",
            "Open",
            "Open in Terminal",
            "App extensions",
            "Show more options",
        ]
    );

    // Editing Desktop after Drive keeps both contexts completely independent, and editing
    // one file variant (.txt) keeps extra items from another (.png) in their original slots.
    profile.save_root_order(
        "desktop_bg",
        &[
            "refresh".into(),
            "view".into(),
            "sort by".into(),
            "properties".into(),
            "show more options".into(),
        ],
    );
    let drive_still = apply_menu_layout_for_context(
        vec![
            item(20, "Open"),
            item(21, "Open in Terminal"),
            item(22, "App extensions"),
            item(23, "Properties"),
            item(24, "Show more options"),
        ],
        &profile,
        "drive",
        false,
    );
    assert_eq!(
        labels(&drive_still),
        vec![
            "Properties",
            "Open",
            "Open in Terminal",
            "App extensions",
            "Show more options",
        ]
    );

    profile.save_root_order(
        "file",
        &[
            "open with".into(),
            "open".into(),
            "properties".into(),
            "show more options".into(),
        ],
    );
    let png_menu = vec![
        item(30, "Open"),
        item(31, "Set as desktop background"),
        item(32, "Rotate right"),
        MenuEntry::Separator,
        item(33, "Open with"),
        item(34, "Properties"),
        item(35, "Show more options"),
    ];
    let png_after = apply_menu_layout_for_context(png_menu, &profile, "file", false);
    assert_eq!(
        labels(&png_after),
        vec![
            "Open with",
            "Set as desktop background",
            "Rotate right",
            "Open",
            "Properties",
            "Show more options",
        ]
    );
}

#[test]
fn menu_layout_moves_items_across_menus_and_creates_custom_submenus() {
    fn item(id: u32, label: &str) -> MenuEntry {
        MenuEntry::Item {
            id,
            label: label.into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }
    }
    let raw = vec![
        item(1, "Open"),
        MenuEntry::Submenu {
            label: "App extensions".into(),
            disabled: false,
            children: vec![item(10, "7-Zip"), item(11, "VS Code")],
            icon: None,
            mnemonic: None,
        },
        item(2, "Properties"),
    ];

    let mut profile = MenuProfile::default();
    // Move "7-Zip" from submenu -> root, "Properties" from root -> new custom submenu "Tools",
    // and create an empty custom submenu "Empty".
    profile.item_moves.insert("7-zip".into(), "".into());
    profile
        .item_moves
        .insert("properties".into(), "tools".into());
    profile.custom_submenus.push(CustomSubmenu {
        label: "Tools".into(),
        parent: "".into(),
    });
    profile.custom_submenus.push(CustomSubmenu {
        label: "Empty".into(),
        parent: "".into(),
    });

    let normal = apply_menu_layout(raw.clone(), &profile, false);
    let root_labels: Vec<&str> = normal
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                Some(label.as_str())
            }
            MenuEntry::Separator | MenuEntry::Header { .. } => None,
        })
        .collect();
    // "Empty" hidden in normal mode; "7-Zip" promoted to root; "Properties" moved into "Tools".
    assert!(root_labels.contains(&"7-Zip"));
    assert!(root_labels.contains(&"Tools"));
    assert!(!root_labels.contains(&"Properties"));
    assert!(!root_labels.contains(&"Empty"));

    let tools = normal.iter().find_map(|e| match e {
        MenuEntry::Submenu {
            label, children, ..
        } if label == "Tools" => Some(children),
        _ => None,
    });
    assert!(matches!(
        tools.and_then(|c| c.first()),
        Some(MenuEntry::Item { id: 2, label, .. }) if label == "Properties"
    ));

    // In edit mode, empty custom submenu is visible so items can be dragged into it.
    let editing = apply_menu_layout(raw, &profile, true);
    assert!(editing.iter().any(|e| matches!(
        e,
        MenuEntry::Submenu { label, .. } if label == "Empty"
    )));

    // Cycle check blocks moving a submenu into itself or its descendant.
    assert!(!can_move_item(Some("tools"), "tools"));
    assert!(!can_move_item(Some("tools"), "tools > inner"));
    assert!(can_move_item(Some("tools"), ""));

    // Moving a custom submenu into another submenu updates its parent and nested children.
    profile.custom_submenus.push(CustomSubmenu {
        label: "Nested".into(),
        parent: "tools".into(),
    });
    profile.item_moves.insert("open".into(), "tools > nested".into());
    profile
        .submenu_orders
        .insert("tools".into(), vec!["properties".into()]);
    assert!(!move_custom_submenu(&mut profile, "", "tools", "tools > nested"));
    assert!(move_custom_submenu(&mut profile, "", "tools", "app extensions"));
    assert!(!profile.item_moves.contains_key("tools"));
    assert_eq!(
        profile.item_moves.get("open").map(String::as_str),
        Some("app extensions > tools > nested")
    );
    assert!(
        profile
            .submenu_orders
            .contains_key("app extensions > tools")
    );
    // Return to App extensions removes the rule cleanly; moving Open with > WinRAR is separate.
    let mut p = MenuProfile::default();
    record_item_move(&mut p, "app extensions", "winrar", "");
    assert_eq!(
        p.item_moves.get("app extensions > winrar").map(String::as_str),
        Some("")
    );
    let moved_qualified = apply_menu_layout(
        vec![
            MenuEntry::Submenu {
                label: "Open with".into(),
                disabled: false,
                children: vec![item(10, "WinRAR")],
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Submenu {
                label: "App extensions".into(),
                disabled: false,
                children: vec![MenuEntry::Submenu {
                    label: "WinRAR".into(),
                    disabled: false,
                    children: vec![item(20, "Extract Here")],
                    icon: None,
                    mnemonic: None,
                }],
                icon: None,
                mnemonic: None,
            },
        ],
        &p,
        false,
    );
    let root_winrar: Vec<&MenuEntry> = moved_qualified
        .iter()
        .filter(|e| matches!(e, MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } if label == "WinRAR"))
        .collect();
    assert_eq!(root_winrar.len(), 1);
    assert!(matches!(root_winrar[0], MenuEntry::Submenu { label, .. } if label == "WinRAR"));
    let open_with_children = moved_qualified.iter().find_map(|e| match e {
        MenuEntry::Submenu { label, children, .. } if label == "Open with" => Some(children),
        _ => None,
    });
    assert!(matches!(
        open_with_children.and_then(|c| c.first()),
        Some(MenuEntry::Item { id: 10, label, .. }) if label == "WinRAR"
    ));

    // Legacy unqualified key ("winrar": "") also leaves Open with > WinRAR untouched.
    let mut legacy = MenuProfile::default();
    legacy.item_moves.insert("winrar".into(), "".into());
    let moved_legacy = apply_menu_layout(
        vec![
            MenuEntry::Submenu {
                label: "Open with".into(),
                disabled: false,
                children: vec![item(10, "WinRAR")],
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Submenu {
                label: "App extensions".into(),
                disabled: false,
                children: vec![MenuEntry::Submenu {
                    label: "WinRAR".into(),
                    disabled: false,
                    children: vec![item(20, "Extract Here")],
                    icon: None,
                    mnemonic: None,
                }],
                icon: None,
                mnemonic: None,
            },
        ],
        &legacy,
        false,
    );
    assert_eq!(
        moved_legacy
            .iter()
            .filter(|e| matches!(e, MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } if label == "WinRAR"))
            .count(),
        1
    );
    assert!(moved_legacy.iter().any(|e| matches!(
        e,
        MenuEntry::Submenu { label, children, .. }
            if label == "Open with" && children.len() == 1
    )));

    // Non-English Open with twin (Item) is also skipped when legacy key matches a Submenu.
    let moved_i18n_legacy = apply_menu_layout(
        vec![
            MenuEntry::Submenu {
                label: "Abrir con".into(),
                disabled: false,
                children: vec![item(10, "WinRAR")],
                icon: None,
                mnemonic: None,
            },
            MenuEntry::Submenu {
                label: "App extensions".into(),
                disabled: false,
                children: vec![MenuEntry::Submenu {
                    label: "WinRAR".into(),
                    disabled: false,
                    children: vec![item(20, "Extract Here")],
                    icon: None,
                    mnemonic: None,
                }],
                icon: None,
                mnemonic: None,
            },
        ],
        &legacy,
        false,
    );
    assert_eq!(
        moved_i18n_legacy
            .iter()
            .filter(|e| matches!(e, MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } if label == "WinRAR"))
            .count(),
        1
    );
    assert!(moved_i18n_legacy.iter().any(|e| matches!(
        e,
        MenuEntry::Submenu { label, children, .. }
            if label == "Abrir con" && children.len() == 1
    )));

    // Moving WinRAR from root -> Tools updates its original source key; moving back removes it.
    record_item_move(&mut p, "", "winrar", "tools");
    assert_eq!(
        p.item_moves.get("app extensions > winrar").map(String::as_str),
        Some("tools")
    );
    assert!(!p.item_moves.contains_key("winrar"));
    record_item_move(&mut p, "tools", "winrar", "app extensions");
    assert!(p.item_moves.is_empty());

    let nested_after = apply_menu_layout(
        vec![MenuEntry::Submenu {
            label: "App extensions".into(),
            disabled: false,
            children: vec![item(1, "Open"), item(2, "Properties")],
            icon: None,
            mnemonic: None,
        }],
        &profile,
        true,
    );
    let MenuEntry::Submenu { children: ext, .. } = &nested_after[0] else {
        panic!("expected App extensions submenu");
    };
    assert!(ext.iter().any(|e| matches!(
        e,
        MenuEntry::Submenu { label, children, .. }
            if label == "Tools" && children.len() == 2
    )));
}

#[test]
fn hidden_items_filter_entries_submenus_and_tidy_separators() {
    fn item(id: u32, label: &str) -> MenuEntry {
        MenuEntry::Item {
            id,
            label: label.into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }
    }
    fn labels(entries: &[MenuEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    label.as_str()
                }
                MenuEntry::Separator => "---",
                MenuEntry::Header { label } => label.as_str(),
            })
            .collect()
    }

    let raw = vec![
        item(1, "Open"),
        MenuEntry::Separator,
        item(2, "Share"),
        MenuEntry::Separator,
        MenuEntry::Submenu {
            label: "Send to".into(),
            disabled: false,
            children: vec![item(3, "Desktop")],
            icon: None,
            mnemonic: None,
        },
        MenuEntry::Submenu {
            label: "More".into(),
            disabled: false,
            children: vec![item(4, "Keep"), item(5, "Hide me")],
            icon: None,
            mnemonic: None,
        },
        item(6, "Properties"),
    ];

    let mut profile = MenuProfile::default();
    assert!(!profile.has_layout_customizations());
    assert!(profile.toggle_hidden_item("  SHARE "));
    assert!(profile.is_item_hidden("Share"));
    assert!(profile.has_layout_customizations());
    // Hiding the sole child empties "Send to" so normal mode drops it too.
    assert!(profile.toggle_hidden_item("Desktop"));
    assert!(profile.toggle_hidden_item("Hide me"));

    let normal = apply_menu_layout(raw.clone(), &profile, false);
    assert_eq!(labels(&normal), vec!["Open", "---", "More", "Properties"]);
    let MenuEntry::Submenu { children, .. } = &normal[2] else {
        panic!("expected More submenu");
    };
    assert_eq!(labels(children), vec!["Keep"]);

    // Edit mode keeps all hidden items and submenus visible so they can be unhidden.
    let editing = apply_menu_layout(raw.clone(), &profile, true);
    assert_eq!(
        labels(&editing),
        vec!["Open", "---", "Share", "---", "Send to", "More", "Properties"]
    );

    // Toggle off restores visibility; clear_layout clears hidden items as well.
    assert!(!profile.toggle_hidden_item("Share"));
    assert!(!profile.is_item_hidden("share"));
    profile.clear_layout();
    assert!(!profile.has_layout_customizations());
    assert_eq!(labels(&apply_menu_layout(raw, &profile, false)).len(), 7);
}

#[test]
fn menu_profile_renames_items_and_clears_on_reset() {
    let mut profile = MenuProfile::default();
    assert_eq!(profile.display_label("Copy"), "Copy");
    assert!(!profile.has_layout_customizations());

    assert!(profile.set_item_rename("  Copy ", "Duplicate"));
    assert_eq!(profile.display_label("Copy"), "Duplicate");
    assert_eq!(profile.display_label("copy"), "Duplicate");
    assert_eq!(profile.display_label("Paste"), "Paste");
    assert!(profile.has_layout_customizations());

    // Repeating the same value is a no-op; casing change is allowed.
    assert!(!profile.set_item_rename("Copy", "Duplicate"));
    assert!(profile.set_item_rename("Copy", "COPY"));
    assert_eq!(profile.display_label("Copy"), "COPY");

    // Clearing or matching the original label restores the default name.
    assert!(profile.set_item_rename("Copy", "   "));
    assert_eq!(profile.display_label("Copy"), "Copy");
    assert!(!profile.has_layout_customizations());

    assert!(profile.set_item_rename("Properties", "Info"));
    assert!(profile.set_item_rename("Properties", "Properties"));
    assert_eq!(profile.display_label("Properties"), "Properties");
    assert!(!profile.has_layout_customizations());

    // Reset restores renamed labels.
    assert!(profile.set_item_rename("Delete", "Trash"));
    profile.clear_layout();
    assert_eq!(profile.display_label("Delete"), "Delete");
    assert!(!profile.has_layout_customizations());
}

#[test]
fn item_attached_separators_and_empty_submenu_pruning() {
    fn item(id: u32, label: &str) -> MenuEntry {
        MenuEntry::Item {
            id,
            label: label.into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }
    }
    fn labels(entries: &[MenuEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    label.as_str()
                }
                MenuEntry::Separator => "---",
                MenuEntry::Header { label } => label.as_str(),
            })
            .collect()
    }

    // Even with no profile customizations, empty/separator-only submenus (including nested)
    // are pruned in normal mode along with dangling separators.
    let raw_with_empty = vec![
        item(1, "Open"),
        MenuEntry::Separator,
        MenuEntry::Submenu {
            label: "Dead".into(),
            disabled: false,
            children: Vec::new(),
            icon: None,
            mnemonic: None,
        },
        MenuEntry::Submenu {
            label: "Outer".into(),
            disabled: false,
            children: vec![MenuEntry::Submenu {
                label: "SepOnly".into(),
                disabled: false,
                children: vec![MenuEntry::Separator],
                icon: None,
                mnemonic: None,
            }],
            icon: None,
            mnemonic: None,
        },
        MenuEntry::Separator,
        item(2, "Properties"),
    ];
    let default_profile = MenuProfile::default();
    assert_eq!(
        labels(&apply_menu_layout(raw_with_empty, &default_profile, false)),
        vec!["Open", "---", "Properties"]
    );

    // Item-attached separators follow reorders/moves and vanish when the item is hidden or pruned.
    let raw = vec![
        item(1, "Open"),
        item(2, "Edit"),
        MenuEntry::Submenu {
            label: "Tools".into(),
            disabled: false,
            children: vec![item(3, "Format")],
            icon: None,
            mnemonic: None,
        },
        item(4, "Properties"),
    ];
    let mut profile = MenuProfile::default();
    assert!(profile.set_item_separator("Edit", Some(SeparatorPlacement::After)));
    assert!(profile.set_item_separator("Tools", Some(SeparatorPlacement::Both)));
    assert_eq!(profile.separator_for("edit"), Some(SeparatorPlacement::After));
    assert!(profile.has_layout_customizations());

    // Adjacent after/before collapse cleanly into a single separator.
    assert_eq!(
        labels(&apply_menu_layout(raw.clone(), &profile, false)),
        vec!["Open", "Edit", "---", "Tools", "---", "Properties"]
    );

    // Hiding the sole child prunes "Tools" and both of its attached separators.
    // Only "Edit"'s `after` separator remains between Edit and Properties.
    profile.toggle_hidden_item("Format");
    assert_eq!(
        labels(&apply_menu_layout(raw.clone(), &profile, false)),
        vec!["Open", "Edit", "---", "Properties"]
    );

    // Hiding "Edit" too removes its attached separator, leaving zero dangling dividers.
    profile.toggle_hidden_item("Edit");
    assert_eq!(
        labels(&apply_menu_layout(raw.clone(), &profile, false)),
        vec!["Open", "Properties"]
    );

    // Moving an item with `sep = before` carries its separator into the destination submenu
    // (and drops it if it becomes the sole/leading item there).
    profile.clear_layout();
    assert!(!profile.has_layout_customizations());
    profile.set_item_separator("Properties", Some(SeparatorPlacement::Before));
    profile.item_moves.insert("properties".into(), "tools".into());
    let moved = apply_menu_layout(raw, &profile, false);
    assert_eq!(labels(&moved), vec!["Open", "Edit", "Tools"]);
    let MenuEntry::Submenu { children, .. } = &moved[2] else {
        panic!("expected Tools submenu");
    };
    assert_eq!(labels(children), vec!["Format", "---", "Properties"]);
}

#[test]
fn resolve_config_path_auto_detects_portable_without_marker() {
    let base = std::env::temp_dir().join(format!("lynxmenu-cfg-test-{}", std::process::id()));
    let appdata = base.join("AppData");
    let installed = base.join("InstalledApp");
    let portable_dir = base.join("PortableApp");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&installed).unwrap();
    std::fs::create_dir_all(&portable_dir).unwrap();

    // Debug mode (auto_portable = false) without local config -> %APPDATA%\LynxMenu\config.json
    assert_eq!(
        resolve_config_path(
            Some(&portable_dir),
            Some(appdata.as_os_str()),
            Some(&installed),
            false,
        ),
        appdata.join("LynxMenu").join("config.json")
    );

    // Release mode matching the registered install folder -> %APPDATA%\LynxMenu\config.json
    assert_eq!(
        resolve_config_path(
            Some(&installed),
            Some(appdata.as_os_str()),
            Some(&installed),
            true,
        ),
        appdata.join("LynxMenu").join("config.json")
    );

    // Release mode outside the registered install folder -> local config.json (zero extra files)
    assert_eq!(
        resolve_config_path(
            Some(&portable_dir),
            Some(appdata.as_os_str()),
            Some(&installed),
            true,
        ),
        portable_dir.join("config.json")
    );

    // Existing local config.json always wins even in debug mode or installed folder
    std::fs::write(installed.join("config.json"), "{}").unwrap();
    assert_eq!(
        resolve_config_path(
            Some(&installed),
            Some(appdata.as_os_str()),
            Some(&installed),
            false,
        ),
        installed.join("config.json")
    );

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn resolve_settings_window_size_clamps_and_round_trips() {
    assert_eq!(
        resolve_settings_window_size(None, None),
        DEFAULT_SETTINGS_WINDOW_SIZE
    );
    assert_eq!(
        resolve_settings_window_size(Some([400, 300]), Some([1920, 1080])),
        MIN_SETTINGS_WINDOW_SIZE
    );
    assert_eq!(
        resolve_settings_window_size(Some([2560, 1600]), Some([1280, 720])),
        [1280, 720]
    );
    assert_eq!(
        resolve_settings_window_size(Some([1024, 700]), Some([1280, 720])),
        [1024, 700]
    );
    assert_eq!(
        resolve_settings_window_size(Some([900, 650]), Some([600, 400])),
        MIN_SETTINGS_WINDOW_SIZE
    );

    let cfg: Config = serde_json::from_str("{}").unwrap();
    assert_eq!(cfg.settings_window_size, None);
    assert!(!cfg.quick_bar_icon_only);

    let mut cfg = Config::default();
    cfg.settings_window_size = Some([1040, 760]);
    cfg.quick_bar_icon_only = true;
    let json = serde_json::to_string(&cfg).unwrap();
    let decoded: Config = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded.settings_window_size, Some([1040, 760]));
    assert!(decoded.quick_bar_icon_only);
}

#[test]
fn settings_content_width_defaults_and_roundtrips() {
    let cfg: Config = serde_json::from_str("{}").unwrap();
    assert_eq!(cfg.settings_content_width, SettingsContentWidth::Standard);
    assert_eq!(SettingsContentWidth::Standard.max_width_rems(), Some(46.0));
    assert_eq!(SettingsContentWidth::Full.max_width_rems(), None);

    for width in SettingsContentWidth::ALL {
        let mut cfg = Config::default();
        cfg.settings_content_width = width;
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.settings_content_width, width);
    }
}

#[test]
fn export_and_import_roundtrip_and_rejects_invalid_files() {
    let path = temp_config_path("export_import");
    let mut cfg = Config::default();
    cfg.theme = ThemePreference::Dark;
    cfg.menu_theme = MenuTheme::Lynx;
    cfg.window_opacity = 72;
    cfg.menu_opacity = 48;
    cfg.adapt_accent = true;
    cfg.adapt_accent_custom_color = Some([0x12, 0x34, 0x56]);
    cfg.exclusions.paths.push(r"C:\Temp".into());
    let mut profile = MenuProfile::default();
    profile.hidden_items.push("share".into());
    profile.item_renames.insert("copy".into(), "Duplicate".into());
    profile
        .blocked_extensions
        .push("{11111111-2222-3333-4444-555555555555}".into());
    cfg.profiles.insert("default".into(), profile);

    cfg.export_to_path(&path).unwrap();
    let imported = Config::import_from_path(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(imported, cfg);

    // Migrates version 0 and clamps opacity values.
    let migrated = Config::parse_import_json(
        r#"{"version":0,"active_profile":"","window_opacity":250,"menu_opacity":120}"#,
    )
    .unwrap();
    assert_eq!(migrated.version, CURRENT_VERSION);
    assert_eq!(migrated.active_profile, "default");
    assert_eq!(migrated.window_opacity, 100);
    assert_eq!(migrated.menu_opacity, 100);

    // Rejects empty/unrelated JSON, arrays, invalid versions, and wrong field types.
    assert!(Config::parse_import_json("{}").is_err());
    assert!(Config::parse_import_json(r#"{"foo":"bar"}"#).is_err());
    assert!(Config::parse_import_json("[]").is_err());
    assert!(Config::parse_import_json(r#"{"version":"one"}"#).is_err());
    assert!(Config::parse_import_json(r#"{"version":999}"#).is_err());
    assert!(Config::parse_import_json(r#"{"version":1,"window_opacity":"loud"}"#).is_err());
}

#[test]
fn reset_preferences_restores_all_defaults_and_preserves_user_data() {
    let path = temp_config_path("reset_prefs");
    let mut cfg = Config {
        language: crate::i18n::LanguagePreference::Persian,
        rtl_layout: false,
        font: FontPreference::Default,
        icon_pack: IconPack::Solar,
        theme: ThemePreference::Dark,
        menu_theme: MenuTheme::Lynx,
        adapt_accent: true,
        adapt_accent_custom_color: Some([0x11, 0x22, 0x33]),
        window_opacity: 40,
        menu_opacity: 30,
        settings_content_width: SettingsContentWidth::Full,
        menu_density: MenuDensity::Compact,
        quick_bar_icon_only: true,
        hotkey_hint_style: HotkeyHintStyle::Keycaps,
        menu_animation: MenuAnimation::Fade,
        animation_speed: AnimationSpeed::Relaxed,
        edit_button_mode: EditButtonMode::Disabled,
        taskbar_menus: false,
        taskbar_app_menus: false,
        taskbar_hover_preview: true,
        taskbar_preview_layout: TaskbarPreviewLayout::List,
        taskbar_preview_size: TaskbarPreviewSize::Large,
        taskbar_preview_delay: TaskbarPreviewDelay::Fast,
        taskbar_preview_media: false,
        taskbar_preview_pin_button: false,
        taskbar_preview_animate: false,
        notification_center_menus: true,
        edit_box_menus: false,
        explorer_bar_menus: false,
        auto_startup: false,
        start_in_tray: false,
        close_to_tray: false,
        debug_logging: true,
        auto_check_updates: false,
        auto_download_updates: false,
        skipped_update_version: Some("9.9.9".into()),
        settings_window_size: Some([1024, 720]),
        active_profile: "work".into(),
        ..Config::default()
    };
    cfg.extra_features.go_to = true;
    cfg.extra_features.go_to_custom_items.push(GoToCustomItem {
        label: "Docs".into(),
        path: r"C:\Docs".into(),
        kind: GoToCustomKind::Folder,
        group: String::new(),
    });
    cfg.exclusions.paths.push(r"C:\Temp".into());
    let mut profile = MenuProfile::default();
    profile.hidden_items.push("share".into());
    cfg.profiles.insert("work".into(), profile);

    let expected = Config {
        active_profile: cfg.active_profile.clone(),
        profiles: cfg.profiles.clone(),
        exclusions: cfg.exclusions.clone(),
        settings_window_size: cfg.settings_window_size,
        ..Config::default()
    };

    cfg.reset_preferences_to_path(&path).unwrap();
    assert_eq!(cfg, expected);

    let reloaded = Config::load_from_path(&path, LegacyRegistryPrefs::default);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
    assert_eq!(reloaded, expected);

    let missing_edit_box: Config = serde_json::from_str("{}").unwrap();
    assert!(missing_edit_box.edit_box_menus);
}
