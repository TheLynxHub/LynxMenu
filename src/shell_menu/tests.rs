use super::*;

fn target_desktop() -> ExplorerTarget {
    ExplorerTarget {
        folder: PathBuf::from(r"C:\Users\Test\Desktop"),
        selected: Vec::new(),
        is_desktop: true,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot {
            has_slideshow: true,
            ..Default::default()
        },
    }
}

#[test]
fn builds_win11_desktop_file_and_folder_menus() {
    let bg = target_desktop();
    let bg_menu = build_instant_menu(&bg, false);
    assert!(bg_menu.top_actions.is_empty());
    assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "View")));
    assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Sort by")));
    assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEXT_WALLPAPER, .. })));
    assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PERSONALIZE, .. })));
    assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == APP_EXTENSIONS_LABEL)));
    assert!(bg_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SHOW_MORE_OPTIONS, .. })));

    // Background with clipboard files shows top Paste action.
    let bg_paste = build_instant_menu(&bg, true);
    assert_eq!(bg_paste.top_actions.len(), 1);
    assert_eq!(bg_paste.top_actions[0].id, CMD_PASTE);

    let file = ExplorerTarget {
        folder: PathBuf::from(r"C:\Temp"),
        selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let file_menu = build_instant_menu(&file, false);
    assert_eq!(file_menu.top_actions.len(), 5); // Cut, Copy, Rename, Share, Delete
    assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Open with")));
    assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Send to")));
    assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Compress to")));
    assert!(file_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { label, .. } if label == "Add to Favorites")));

    // Executable menu matches Windows 11 order: Run as administrator, Pin to Start,
    // Copy as path between Send to and Compress to, and only one divider (after Properties).
    let exe = ExplorerTarget {
        folder: PathBuf::from(r"C:\Temp"),
        selected: vec![PathBuf::from(r"C:\Temp\demo.exe")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let exe_instant = build_instant_menu(&exe, false);
    let exe_labels: Vec<&str> = exe_instant
        .items
        .iter()
        .map(|e| match e {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label.as_str(),
            MenuEntry::Separator => "---",
            MenuEntry::Header { label } => label.as_str(),
        })
        .collect();
    assert_eq!(
        exe_labels,
        vec![
            "Open",
            "Run as administrator",
            "Send to",
            "Copy as path",
            "Compress to",
            "Pin to Start",
            "Add to Favorites",
            "Properties",
            "---",
            APP_EXTENSIONS_LABEL,
            "Show more options",
        ]
    );
    let exe_hoisted = partition_ext_entries(
        &exe,
        vec![
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 1, "Run as &administrator", None, false, "wrench"),
                verb: Some("runas".into()),
            },
            TaggedEntry {
                entry: item(CMD_SHELL_EXT_BASE + 2, "Pin to &Start", None, false, "pin"),
                verb: Some("pintostartscreen".into()),
            },
        ],
    );
    assert!(matches!(
        exe_hoisted.run_as_admin,
        Some(MenuEntry::Item {
            icon: Some(MenuIcon::Named(ref n)),
            mnemonic: Some('a'),
            ..
        }) if n == "run-as-admin"
    ));
    assert!(exe_hoisted.pin_start.is_some());
    assert!(exe_hoisted.app_extensions.is_empty());
    let exe_live = build_menu_with_hoisted(&exe, false, Some(&exe_hoisted));
    let exe_live_labels: Vec<&str> = exe_live
        .items
        .iter()
        .map(|e| match e {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label.as_str(),
            MenuEntry::Separator => "---",
            MenuEntry::Header { label } => label.as_str(),
        })
        .collect();
    assert_eq!(
        exe_live_labels,
        vec![
            "Open",
            "Run as administrator",
            "Copy as path",
            "Pin to Start",
            "Properties",
            "---",
            "Show more options",
        ]
    );

    // Cached primary "Edit with ..." verb appears in instant menu with its mnemonic preserved
    // and a fast-click placeholder ID mapped to its normalized label.
    let edit_entry = item(CMD_SHELL_EXT_BASE + 900, "Edit with &Notepad++", None, false, "file-pen");
    let txt_hoisted = HoistedSlots {
        primary_app_verbs: vec![edit_entry.clone()],
        open_with: Some(MenuEntry::Submenu {
            label: "Open with".into(),
            disabled: false,
            children: vec![item(CMD_SHELL_EXT_BASE + 901, "Notepad", None, false, "file")],
            icon: Some(MenuIcon::Named("app-window".into())),
            mnemonic: Some('h'),
        }),
        share_id: Some(CMD_SHELL_EXT_BASE + 902),
        ..Default::default()
    };
    crate::shell_menu_cache::record_live(&file, &txt_hoisted);
    let cached_file_menu = build_instant_menu(&file, false);
    assert!(cached_file_menu.items.iter().any(|e| matches!(
        e,
        MenuEntry::Item { id, label, mnemonic: Some('n'), .. }
            if label == "Edit with Notepad++" && (CMD_CACHED_EXT_BASE..=CMD_CACHED_EXT_END).contains(id)
    )));
    assert!(cached_file_menu.cached_labels.iter().any(|l| l == "edit with notepad++"));

    // Hydrating with the same ExplorerTarget preserves the file's real Open icon.
    let custom_ico = MenuIcon::Ico(vec![0, 0, 1, 0, 1, 0]);
    let mut with_open_icon = file.clone();
    with_open_icon.view.open_icon = Some(custom_ico.clone());
    let instant_open = build_instant_menu(&with_open_icon, false);
    let hydrated_open =
        build_menu_with_hoisted(&with_open_icon, false, Some(&HoistedSlots::default()));
    assert!(matches!(
        instant_open.items.first(),
        Some(MenuEntry::Item { id: CMD_OPEN, icon: Some(ic), .. }) if *ic == custom_ico
    ));
    assert!(matches!(
        hydrated_open.items.first(),
        Some(MenuEntry::Item { id: CMD_OPEN, icon: Some(ic), .. }) if *ic == custom_ico
    ));

    // Seeing the same verb on a second extension promotes it (with mnemonic) as fallback.
    let mut second = file.clone();
    second.selected = vec![PathBuf::from(r"C:\Temp\Cargo.toml")];
    crate::shell_menu_cache::record_live(&second, &txt_hoisted);
    let mut unseen = file;
    unseen.selected = vec![PathBuf::from(r"C:\Temp\Cargo.lock")];
    let unseen_menu = build_instant_menu(&unseen, false);
    assert!(unseen_menu.items.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, mnemonic: Some('n'), .. } if label == "Edit with Notepad++"
    )));

    // Seeing None (e.g. software uninstalled) clears the fallback for unseen extensions.
    crate::shell_menu_cache::record_live(&unseen, &HoistedSlots::default());
    let mut another = unseen;
    another.selected = vec![PathBuf::from(r"C:\Temp\README.md")];
    let cleared_menu = build_instant_menu(&another, false);
    assert!(!cleared_menu.items.iter().any(|e| matches!(e, MenuEntry::Item { label, .. } if label == "Edit with Notepad++")));

    // Shortcuts/executables never show "Open with", and extensions observed without it stay hidden.
    let mut lnk = another.clone();
    lnk.selected = vec![PathBuf::from(r"C:\Users\Test\Desktop\App.lnk")];
    let lnk_menu = build_instant_menu(&lnk, false);
    assert!(!lnk_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Open with")));

    let mut custom = another;
    custom.selected = vec![PathBuf::from(r"C:\Temp\archive.customext")];
    crate::shell_menu_cache::record_live(&custom, &HoistedSlots::default());
    let custom_menu = build_instant_menu(&custom, false);
    assert!(!custom_menu.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Open with")));
}

#[test]
fn deduplicates_builtins_and_hoists_win11_slots() {
    let file = ExplorerTarget {
        folder: PathBuf::from(r"C:\Temp"),
        selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let raw = vec![
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 1, "Open", None, false, "file"),
            verb: Some("open".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 2, "Edit with Notepad++", None, false, "file"),
            verb: None,
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 3, "Open with Zed", None, false, "file"),
            verb: None,
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 4, "Open with Zed", None, false, "file"),
            verb: None,
        },
        TaggedEntry {
            entry: MenuEntry::Submenu {
                label: "Send to".into(),
                disabled: false,
                icon: None,
                mnemonic: None,
                children: vec![item(
                    CMD_SHELL_EXT_BASE + 20,
                    "Compressed (zipped) folder",
                    None,
                    false,
                    "folder-archive",
                )],
            },
            verb: Some("sendto".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 5, "Cut", None, false, "scissors"),
            verb: Some("cut".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 6, "Copy", None, false, "copy"),
            verb: Some("copy".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 7, "Delete", None, false, "trash"),
            verb: Some("delete".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 8, "Rename", None, false, "pencil"),
            verb: Some("rename".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 9, "Properties", None, false, "wrench"),
            verb: Some("properties".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 10, "Share", None, false, "share"),
            verb: Some("modernshare".into()),
        },
    ];

    let hoisted = partition_ext_entries(&file, raw);
    // Built-ins never leak into App extensions, and duplicate "Open with Zed" is collapsed to 1.
    assert_eq!(hoisted.app_extensions.len(), 1);
    assert!(matches!(
        &hoisted.app_extensions[0],
        MenuEntry::Item { label, .. } if label == "Open with Zed"
    ));
    // "Edit with Notepad++" promoted cleanly to primary Group 2.
    assert_eq!(hoisted.primary_app_verbs.len(), 1);
    // Share hoisted to top command bar, Send to & Compress to synthesized from Send to > Compressed.
    assert_eq!(hoisted.share_id, Some(CMD_SHELL_EXT_BASE + 10));
    assert!(hoisted.send_to.is_some());
    assert!(hoisted.compress_to.is_some());

    // Hoisted folder/background slots keep the instant menu's mnemonics even when Windows
    // returns different or missing `&` accelerators.
    let folder_raw = vec![
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 30, "Open in &new tab", None, false, "file"),
            verb: Some("opennewtab".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 31, "Open in new window", None, false, "file"),
            verb: Some("opennewwindow".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 32, "&Pin to Quick access", None, false, "pin"),
            verb: Some("pintohome".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 33, "&Pin to Start", None, false, "pin"),
            verb: Some("pintostartscreen".into()),
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 34, "Undo Copy", None, false, "undo-2"),
            verb: Some("undo".into()),
        },
    ];
    let folder_hoisted = partition_ext_entries(&target_desktop(), folder_raw);
    assert!(matches!(
        folder_hoisted.open_new_tab,
        Some(MenuEntry::Item { mnemonic: Some('t'), .. })
    ));
    assert!(matches!(
        folder_hoisted.open_new_window,
        Some(MenuEntry::Item { mnemonic: Some('w'), .. })
    ));
    assert!(matches!(
        folder_hoisted.pin_quick_access,
        Some(MenuEntry::Item { mnemonic: Some('q'), .. })
    ));
    assert!(matches!(
        folder_hoisted.pin_start,
        Some(MenuEntry::Item { mnemonic: Some('s'), .. })
    ));
    let bg_hydrated = build_menu_with_hoisted(&target_desktop(), false, Some(&folder_hoisted));
    assert!(bg_hydrated.items.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, mnemonic: Some('u'), .. } if label == "Undo Copy"
    )));
    // Localized labels without the English character still preserve their Win32 mnemonic.
    assert_eq!(resolve_slot_mnemonic("Rückgängig", Some('r'), 'u'), Some('r'));
}

#[test]
fn encodes_premultiplied_and_legacy_bgra_bitmaps_as_ico() {
    let mut premul = vec![
        64, 0, 128, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    let ico = encode_bgra_as_ico(2, 2, &mut premul).expect("valid ico");
    assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
    assert_eq!(ico[6], 2);
    assert_eq!(ico[7], 2);
    assert_eq!(&ico[62..66], &[128, 0, 255, 128]);

    let mut legacy = vec![10, 20, 30, 0];
    let legacy_ico = encode_bgra_as_ico(1, 1, &mut legacy).expect("legacy ico");
    assert_eq!(&legacy_ico[62..66], &[10, 20, 30, 255]);

    assert!(!is_valid_menu_bitmap(0));
    assert!(!is_valid_menu_bitmap(-1));
    assert!(!is_valid_menu_bitmap(11));
    assert!(is_valid_menu_bitmap(0x0505_18e7));
    assert!(is_valid_menu_bitmap(0xffff_ffff_8b05_12f2_u64 as isize));
}

#[test]
fn builds_classic_desktop_menu_matching_windows() {
    let desktop = target_desktop();
    let raw = vec![
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 1, "Open in Terminal", None, false, "terminal"),
            verb: Some("windowsterminal".into()),
        },
        TaggedEntry {
            entry: MenuEntry::Separator,
            verb: None,
        },
        TaggedEntry {
            entry: MenuEntry::Submenu {
                label: "Give access to".into(),
                disabled: false,
                icon: None,
                mnemonic: None,
                children: Vec::new(),
            },
            verb: None,
        },
        TaggedEntry {
            entry: MenuEntry::Separator,
            verb: None,
        },
        TaggedEntry {
            entry: MenuEntry::Submenu {
                label: "New".into(),
                disabled: false,
                icon: None,
                mnemonic: None,
                children: Vec::new(),
            },
            verb: Some("new".into()),
        },
        TaggedEntry {
            entry: MenuEntry::Separator,
            verb: None,
        },
        TaggedEntry {
            entry: item(CMD_SHELL_EXT_BASE + 2, "Properties", None, false, "wrench"),
            verb: Some("properties".into()),
        },
    ];

    let classic = build_classic_entries(&desktop, false, &raw);
    assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PASTE, disabled: true, .. })));
    assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_UNDO, .. })));
    assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEXT_WALLPAPER, .. })));
    assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_DISPLAY_SETTINGS, .. })));
    assert!(classic.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PERSONALIZE, .. })));
    assert!(!classic.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Give access to")));
    assert!(!classic.iter().any(|e| matches!(e, MenuEntry::Item { label, .. } if label == "Properties")));

    let next_pos = classic
        .iter()
        .position(|e| matches!(e, MenuEntry::Item { id: CMD_NEXT_WALLPAPER, .. }))
        .unwrap();
    let new_pos = classic
        .iter()
        .position(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "New"))
        .unwrap();
    assert!(next_pos < new_pos);
}

#[test]
fn terminal_icon_persists_override_ico_for_subsequent_calls() {
    let sample = MenuIcon::Ico(vec![0, 0, 1, 0, 1, 0]);
    assert_eq!(terminal_icon(Some(sample.clone())), Some(sample.clone()));
    assert_eq!(terminal_icon(None), Some(sample));
}

#[test]
fn organizes_classic_file_dialog_menu_into_win11_layout() {
    let raw_items = vec![
        item(1, "Select", None, false, "check"),
        item(2, "Open", None, false, "external-link"),
        item(3, "Pin to Quick access", None, false, "pin"),
        item(4, "Unlock with File Locksmith", None, false, "wrench"),
        item(5, "Rename with PowerRename", None, false, "wrench"),
        item(6, "Unlock with File Locksmith", None, false, "wrench"),
        item(7, "Open with Zed", None, false, "app-window"),
        MenuEntry::Submenu {
            label: "Give access to".into(),
            disabled: false,
            icon: None,
            mnemonic: None,
            children: Vec::new(),
        },
        item(8, "Restore previous versions", None, false, "undo-2"),
        item(9, "Cut", None, false, "scissors"),
        item(10, "Copy", None, false, "copy"),
        item(11, "Create shortcut", None, false, "link"),
        item(12, "Delete", None, false, "trash"),
        item(13, "Rename", None, false, "text-cursor-input"),
        item(14, "Properties", None, false, "wrench"),
    ];
    let req = MenuRequest {
        x: 100,
        y: 200,
        top_actions: Vec::new(),
        items: raw_items.clone(),
        is_shell_menu: true,
        tpm_align: 0,
        preserve_focus: false,
        owner_hwnd: 0,
    };
    let (organized, classic) = organize_classic_shell_menu(req);
    assert_eq!(classic.as_ref().map(Vec::len), Some(raw_items.len()));

    let top_labels: Vec<&str> = organized.top_actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(top_labels, vec!["Cut", "Copy", "Rename", "Delete"]);
    assert_eq!(organized.top_actions[0].id, 9);
    assert_eq!(organized.top_actions[3].id, 12);

    // Classic clutter hidden from top level, 3rd-party items deduplicated into App extensions.
    assert!(!organized.items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "Give access to")));
    assert!(organized.items.iter().any(|e| matches!(e, MenuEntry::Item { id: 1, label, .. } if label == "Select")));
    assert!(organized.items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SHOW_MORE_OPTIONS, .. })));

    let Some(MenuEntry::Submenu { children, .. }) = organized
        .items
        .iter()
        .find(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == APP_EXTENSIONS_LABEL))
    else {
        panic!("expected App extensions submenu");
    };
    let ext_labels: Vec<&str> = children
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        ext_labels,
        vec!["Unlock with File Locksmith", "Rename with PowerRename", "Open with Zed"]
    );

    // Non-shell utility menu (e.g. column picker) stays untouched.
    let col_req = MenuRequest {
        x: 0,
        y: 0,
        top_actions: Vec::new(),
        items: vec![
            item(1, "Name", None, false, "check"),
            item(2, "Date modified", None, false, "check"),
            item(3, "Type", None, false, "check"),
            item(4, "Size", None, false, "check"),
        ],
        is_shell_menu: true,
        tpm_align: 0,
        preserve_focus: false,
        owner_hwnd: 0,
    };
    let (unchanged, col_classic) = organize_classic_shell_menu(col_req);
    assert!(col_classic.is_none());
    assert_eq!(unchanged.items.len(), 4);
}

#[test]
fn classic_entries_deduplicate_repeated_extension_labels() {
    let target = ExplorerTarget {
        folder: PathBuf::from(r"C:\Temp"),
        selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let tagged = vec![
        TaggedEntry {
            entry: item(10, "Rename with PowerRename", None, false, "edit"),
            verb: None,
        },
        TaggedEntry {
            entry: item(11, "Open with Zed", None, false, "code"),
            verb: None,
        },
        TaggedEntry {
            entry: item(12, "&Rename with PowerRename", None, false, "edit"),
            verb: None,
        },
    ];
    let classic = build_classic_entries(&target, false, &tagged);
    let labels: Vec<&str> = classic
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["Rename with PowerRename", "Open with Zed"]);
}

#[test]
fn drive_menu_hoists_format_out_of_app_extensions_with_icon() {
    let target = ExplorerTarget {
        folder: PathBuf::from(r"C:\"),
        selected: vec![PathBuf::from(r"C:\")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let tagged = vec![
        TaggedEntry {
            entry: MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE + 1,
                label: "Format...".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('a'),
            },
            verb: Some("format".into()),
        },
        TaggedEntry {
            entry: MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE + 2,
                label: "Search Everything...".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            },
            verb: None,
        },
    ];
    let hoisted = partition_ext_entries(&target, tagged);
    assert_eq!(hoisted.drive_actions.len(), 1);
    assert!(matches!(
        &hoisted.drive_actions[0],
        MenuEntry::Item { label, icon: Some(MenuIcon::Named(n)), .. }
            if label == "Format..." && n == "disk-format"
    ));
    assert_eq!(hoisted.app_extensions.len(), 1);

    let menu = build_menu_with_hoisted(&target, false, Some(&hoisted));
    let top_labels: Vec<&str> = menu.top_actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(top_labels, vec!["Copy", "Rename"]);
    assert!(menu.items.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, .. } if label == "Format..."
    )));
    let ext = menu
        .items
        .iter()
        .find_map(|e| match e {
            MenuEntry::Submenu { label, children, .. } if label == APP_EXTENSIONS_LABEL => {
                Some(children)
            }
            _ => None,
        })
        .expect("App extensions submenu");
    assert!(ext.iter().all(|e| !matches!(
        e,
        MenuEntry::Item { label, .. } if label == "Format..."
    )));

    // Classic fallback organization also keeps Format... in the main menu.
    let classic_req = MenuRequest {
        x: 0,
        y: 0,
        top_actions: Vec::new(),
        items: vec![
            item(1, "Open", None, false, "folder-open"),
            item(2, "Pin to Quick access", None, false, "pin"),
            item(3, "Search Everything...", None, false, "search"),
            item(4, "Format...", None, false, "disk-format"),
            item(5, "Copy", None, false, "copy"),
            item(6, "Properties", None, false, "wrench"),
        ],
        is_shell_menu: true,
        tpm_align: 0,
        preserve_focus: false,
        owner_hwnd: 0,
    };
    let (org, _) = organize_classic_shell_menu(classic_req);
    assert!(org.items.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, .. } if label == "Format..."
    )));
}

#[test]
fn recycle_bin_detection_and_classic_menus_preserve_correct_actions() {
    assert!(is_recycle_bin_parsing_name("::{645FF040-5081-101B-9F08-00AA002F954E}"));
    assert!(is_recycle_bin_parsing_name("::{645ff040-5081-101b-9f08-00aa002f954e}"));
    assert!(!is_recycle_bin_parsing_name(r"C:\Temp"));
    assert!(!is_recycle_bin_parsing_name("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"));

    // Deleted item inside Recycle Bin: Restore stays at top (with restore-item icon),
    // Properties gets Alt+Enter, no separator between them, and no bogus App extensions.
    let item_req = MenuRequest {
        x: 0,
        y: 0,
        top_actions: Vec::new(),
        items: vec![
            MenuEntry::Item {
                id: 167,
                label: "Restore".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('e'),
            },
            MenuEntry::Separator,
            item(25, "Cut", None, false, "scissors"),
            MenuEntry::Separator,
            item(18, "Delete", None, false, "trash"),
            MenuEntry::Separator,
            item(20, "Properties", None, false, "wrench"),
        ],
        is_shell_menu: true,
        tpm_align: 0,
        preserve_focus: false,
        owner_hwnd: 0,
    };
    let (org_item, _) = organize_classic_shell_menu(item_req);
    let top_labels: Vec<&str> = org_item.top_actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(top_labels, vec!["Cut", "Delete"]);
    assert!(matches!(
        org_item.items.first(),
        Some(MenuEntry::Item { id: 167, label, icon: Some(MenuIcon::Named(n)), .. })
            if label == "Restore" && n == "restore-item"
    ));
    assert!(matches!(
        org_item.items.get(1),
        Some(MenuEntry::Item { id: 20, label, shortcut: Some(sc), .. })
            if label == "Properties" && sc == "Alt+Enter"
    ));
    assert!(!org_item.items.iter().any(|e| matches!(
        e,
        MenuEntry::Submenu { label, .. } if label == APP_EXTENSIONS_LABEL
    )));

    // Desktop Recycle Bin icon matches Win11: Rename in top bar, Create shortcut hidden under
    // Show more options, Open uses folder-open + Enter, Properties uses Alt+Enter, single group.
    let icon_req = MenuRequest {
        x: 0,
        y: 0,
        top_actions: Vec::new(),
        items: vec![
            MenuEntry::Item {
                id: 34,
                label: "Open".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('o'),
            },
            item(38, "Pin to Quick access", None, false, "pin"),
            item(39, "Search Everything...", None, false, "search"),
            item(31, "Empty Recycle Bin", None, false, "trash"),
            item(30, "Pin to Start", None, false, "pin"),
            MenuEntry::Separator,
            item(17, "Create shortcut", None, false, "link"),
            item(19, "Rename", None, false, "text-cursor-input"),
            MenuEntry::Separator,
            item(20, "Properties", None, false, "wrench"),
        ],
        is_shell_menu: true,
        tpm_align: 0,
        preserve_focus: false,
        owner_hwnd: 0,
    };
    let (org_icon, _) = organize_classic_shell_menu(icon_req);
    let icon_top: Vec<&str> = org_icon.top_actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(icon_top, vec!["Rename"]);
    assert!(matches!(
        org_icon.items.first(),
        Some(MenuEntry::Item { label, shortcut: Some(sc), icon: Some(MenuIcon::Named(n)), .. })
            if label == "Open" && sc == "Enter" && n == "folder-open"
    ));
    let labels: Vec<&str> = org_icon
        .items
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        labels,
        vec![
            "Open",
            "Empty Recycle Bin",
            "Pin to Quick access",
            "Pin to Start",
            "Properties",
            "Show more options",
        ]
    );
    assert!(matches!(
        org_icon.items.get(4),
        Some(MenuEntry::Item { label, shortcut: Some(sc), .. })
            if label == "Properties" && sc == "Alt+Enter"
    ));
    assert!(!matches!(org_icon.items.get(2), Some(MenuEntry::Separator)));
}

#[test]
fn explorer_cmd_routing_and_view_toggles() {
    assert!(is_explorer_cmd_class("ShellTabWindowClass"));
    assert!(is_explorer_cmd_class("shelltabwindowclass"));
    assert!(is_explorer_cmd_class("Progman"));
    assert!(!is_explorer_cmd_class("SHELLDLL_DefView"));
    assert!(!is_explorer_cmd_class("WorkerW"));

    assert_eq!(SS_SHOW_ALL_OBJECTS, SSF_SHOWALLOBJECTS.0 as i32);
    assert_eq!(SS_SHOW_EXTENSIONS, SSF_SHOWEXTENSIONS.0 as i32);
    assert_eq!(SS_SHOW_SUPER_HIDDEN, 1 << 15);
    assert_eq!(SS_AUTO_CHECK_SELECT, 1 << 3);

    let item_ids = |target: &ExplorerTarget, opts: ViewToggleOptions| -> Vec<u32> {
        let MenuEntry::Submenu { children, .. } =
            build_view_submenu_inner(target, opts, crate::i18n::Language::English.strings())
        else {
            panic!("expected View submenu");
        };
        children
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { id, .. } => Some(*id),
                _ => None,
            })
            .collect()
    };

    let folder = ExplorerTarget {
        folder: PathBuf::from("C:\\"),
        selected: Vec::new(),
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let off = item_ids(&folder, ViewToggleOptions::default());
    assert!(!off.contains(&CMD_VIEW_HIDDEN_FILES));
    assert!(!off.contains(&CMD_VIEW_FILE_EXTENSIONS));
    assert!(!off.contains(&CMD_VIEW_SYSTEM_FILES));
    assert!(!off.contains(&CMD_VIEW_CHECKBOXES));

    let basic = item_ids(
        &folder,
        ViewToggleOptions {
            enabled: true,
            ..ViewToggleOptions::default()
        },
    );
    assert!(basic.contains(&CMD_VIEW_HIDDEN_FILES));
    assert!(basic.contains(&CMD_VIEW_FILE_EXTENSIONS));
    assert!(!basic.contains(&CMD_VIEW_SYSTEM_FILES));
    assert!(!basic.contains(&CMD_VIEW_CHECKBOXES));

    let all = ViewToggleOptions {
        enabled: true,
        system_files: true,
        desktop: true,
        checkboxes: true,
    };
    let folder_all = item_ids(&folder, all);
    assert!(folder_all.contains(&CMD_VIEW_HIDDEN_FILES));
    assert!(folder_all.contains(&CMD_VIEW_FILE_EXTENSIONS));
    assert!(folder_all.contains(&CMD_VIEW_SYSTEM_FILES));
    assert!(folder_all.contains(&CMD_VIEW_CHECKBOXES));

    let desktop = ExplorerTarget {
        is_desktop: true,
        ..folder
    };
    let desktop_off = item_ids(
        &desktop,
        ViewToggleOptions {
            desktop: false,
            ..all
        },
    );
    assert!(!desktop_off.contains(&CMD_VIEW_HIDDEN_FILES));
    assert!(!desktop_off.contains(&CMD_VIEW_SYSTEM_FILES));
    assert!(!desktop_off.contains(&CMD_VIEW_CHECKBOXES));

    let desktop_on = item_ids(&desktop, all);
    assert!(desktop_on.contains(&CMD_VIEW_HIDDEN_FILES));
    assert!(desktop_on.contains(&CMD_VIEW_FILE_EXTENSIONS));
    assert!(desktop_on.contains(&CMD_VIEW_SYSTEM_FILES));
    assert!(!desktop_on.contains(&CMD_VIEW_CHECKBOXES));
}

#[test]
fn file_attrs_formatting_rules_and_roundtrip() {
    assert_eq!(format_file_size(0), "0 B");
    assert_eq!(format_file_size(886), "886 B");
    assert_eq!(format_file_size(1536), "1.50 KB");
    assert_eq!(format_file_size(15 * 1024), "15.0 KB");
    assert_eq!(format_file_size(150 * 1024 * 1024), "150 MB");
    assert_eq!(format_bytes_with_commas(1_234_567), "1,234,567");
    assert_eq!(format_size_clipboard(512), "512 bytes");
    assert_eq!(format_size_clipboard(1536), "1.50 KB (1,536 bytes)");

    assert_eq!(
        next_toggled_attr(false, FILE_ATTRIBUTE_ARCHIVE.0, FILE_ATTRIBUTE_HIDDEN.0),
        FILE_ATTRIBUTE_ARCHIVE.0 | FILE_ATTRIBUTE_HIDDEN.0
    );
    assert_eq!(
        next_toggled_attr(
            true,
            FILE_ATTRIBUTE_ARCHIVE.0 | FILE_ATTRIBUTE_HIDDEN.0,
            FILE_ATTRIBUTE_HIDDEN.0
        ),
        FILE_ATTRIBUTE_ARCHIVE.0
    );

    let opts = FileAttrOptions {
        enabled: true,
        dates: true,
        touch: true,
        size: true,
    };
    let ft = FILETIME {
        dwLowDateTime: 0x1000_0000,
        dwHighDateTime: 0x01DB_0000,
    };
    let summary = FileAttrSummary {
        inspected: 1,
        all_mask: FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_ARCHIVE.0,
        file_count: 1,
        total_file_bytes: 2048,
        single_created: Some(ft),
        single_modified: Some(ft),
        single_accessed: Some(ft),
    };
    assert!(build_file_attrs_submenu_from_summary(&[], opts, summary).is_none());
    assert!(
        build_file_attrs_submenu_from_summary(&[PathBuf::from(r"C:\")], opts, summary)
            .is_none()
    );
    let Some(MenuEntry::Submenu { children, .. }) = build_file_attrs_submenu_from_summary(
        &[PathBuf::from(r"C:\test\a.txt")],
        opts,
        summary,
    ) else {
        panic!("expected attributes submenu");
    };
    assert!(children.iter().any(|e| matches!(
        e,
        MenuEntry::Item {
            id: CMD_ATTR_HIDDEN,
            checked: true,
            ..
        }
    )));
    assert!(children.iter().any(|e| matches!(
        e,
        MenuEntry::Item {
            id: CMD_ATTR_READONLY,
            checked: false,
            ..
        }
    )));
    assert!(
        children
            .iter()
            .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_SIZE, .. }))
    );
    assert!(
        children
            .iter()
            .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_CREATED, .. }))
    );
    assert!(
        children
            .iter()
            .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_TOUCH, .. }))
    );

    let multi = vec![
        PathBuf::from(r"C:\test\a.txt"),
        PathBuf::from(r"C:\test\b.txt"),
    ];
    let Some(MenuEntry::Submenu {
        children: multi_children,
        ..
    }) = build_file_attrs_submenu_from_summary(&multi, opts, FileAttrSummary { file_count: 2, ..summary })
    else {
        panic!("expected multi attributes submenu");
    };
    assert!(
        !multi_children
            .iter()
            .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_CREATED, .. }))
    );
    assert!(
        multi_children
            .iter()
            .any(|e| matches!(e, MenuEntry::Item { id: CMD_ATTR_COPY_SIZE, .. }))
    );

    let temp_dir = std::env::temp_dir().join(format!("lynxmenu_attr_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();
    let file_a = temp_dir.join("a.txt");
    std::fs::write(&file_a, b"hello").unwrap();
    let before = read_file_attr_data(&file_a).unwrap().dwFileAttributes;
    assert_eq!(toggle_file_attribute_paths(&[file_a.clone()], FILE_ATTRIBUTE_HIDDEN.0), 1);
    let after = read_file_attr_data(&file_a).unwrap().dwFileAttributes;
    assert_ne!(before & FILE_ATTRIBUTE_HIDDEN.0, after & FILE_ATTRIBUTE_HIDDEN.0);
    assert_eq!(toggle_file_attribute_paths(&[file_a.clone()], FILE_ATTRIBUTE_HIDDEN.0), 1);
    assert_eq!(touch_modified_paths(&[file_a.clone(), temp_dir.clone()]), 2);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn unblock_downloaded_file_detects_and_removes_zone_identifier() {
    assert!(is_internet_zone_identifier(b"[ZoneTransfer]\r\nZoneId=3\r\n"));
    assert!(is_internet_zone_identifier(b"[ZoneTransfer]\nzoneid = 4\n"));
    assert!(!is_internet_zone_identifier(b"[ZoneTransfer]\r\nZoneId=1\r\n"));
    assert!(!is_internet_zone_identifier(b"[ZoneTransfer]\r\nZoneId=2\r\n"));
    assert!(!is_internet_zone_identifier(b"[ZoneTransfer]\r\n"));

    let tmp = std::env::temp_dir().join(format!("lynxmenu_unblock_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let plain = tmp.join("plain.txt");
    let intranet = tmp.join("intranet.txt");
    let blocked = tmp.join("download.exe");
    let ro_blocked = tmp.join("readonly_download.zip");
    for f in [&plain, &intranet, &blocked, &ro_blocked] {
        std::fs::write(f, b"data").unwrap();
    }
    std::fs::write(
        format!("{}:Zone.Identifier", intranet.to_string_lossy()),
        b"[ZoneTransfer]\r\nZoneId=1\r\n",
    )
    .unwrap();
    std::fs::write(
        format!("{}:Zone.Identifier", blocked.to_string_lossy()),
        b"[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.com/\r\n",
    )
    .unwrap();
    std::fs::write(
        format!("{}:Zone.Identifier", ro_blocked.to_string_lossy()),
        b"[ZoneTransfer]\r\nZoneId=3\r\n",
    )
    .unwrap();

    let ro_w = wide_null(&ro_blocked.to_string_lossy());
    let orig_ro = unsafe { GetFileAttributesW(PCWSTR(ro_w.as_ptr())) };
    unsafe {
        SetFileAttributesW(
            PCWSTR(ro_w.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(orig_ro | FILE_ATTRIBUTE_READONLY.0),
        )
        .unwrap();
    }

    assert!(!is_file_blocked(&plain));
    assert!(!is_file_blocked(&intranet));
    assert!(!is_file_blocked(&tmp));
    assert!(is_file_blocked(&blocked));
    assert!(is_file_blocked(&ro_blocked));

    let opts = QuickUtilOptions {
        enabled: true,
        unblock_file: true,
        ..Default::default()
    };
    let mut plain_entries = Vec::new();
    append_quick_util_item_entries(&mut plain_entries, std::slice::from_ref(&plain), opts);
    assert!(plain_entries.is_empty());

    let mut blocked_entries = Vec::new();
    append_quick_util_item_entries(
        &mut blocked_entries,
        &[plain.clone(), blocked.clone()],
        opts,
    );
    assert!(
        blocked_entries
            .iter()
            .any(|e| matches!(e, MenuEntry::Item { id: CMD_UNBLOCK_FILE, .. }))
    );

    let unblocked =
        unblock_file_paths(&[plain.clone(), intranet.clone(), blocked.clone(), ro_blocked.clone(), tmp.clone()]);
    assert_eq!(unblocked, vec![blocked.clone(), ro_blocked.clone()]);
    assert!(!is_file_blocked(&blocked));
    assert!(!is_file_blocked(&ro_blocked));
    // Read-only attribute must be preserved after unblocking.
    let after_ro = unsafe { GetFileAttributesW(PCWSTR(ro_w.as_ptr())) };
    assert_ne!(after_ro & FILE_ATTRIBUTE_READONLY.0, 0);
    // Intranet ZoneId=1 stream should be untouched.
    let intranet_ads_w = wide_null(&format!("{}:Zone.Identifier", intranet.to_string_lossy()));
    assert_ne!(
        unsafe { GetFileAttributesW(PCWSTR(intranet_ads_w.as_ptr())) },
        INVALID_FILE_ATTRIBUTES
    );

    unsafe {
        let _ = SetFileAttributesW(
            PCWSTR(ro_w.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(after_ro & !FILE_ATTRIBUTE_READONLY.0),
        );
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn quick_utilities_validation_rename_and_args() {
    assert_eq!(validate_extension_input(" .JSON "), Ok("JSON".into()));
    assert_eq!(validate_extension_input(""), Ok(String::new()));
    assert!(validate_extension_input("a/b").is_err());
    assert!(validate_extension_input("a*b").is_err());

    assert_eq!(
        target_path_with_extension(Path::new(r"C:\tmp\note.txt"), "md"),
        Some(PathBuf::from(r"C:\tmp\note.md"))
    );
    assert_eq!(
        target_path_with_extension(Path::new(r"C:\tmp\note.txt"), ""),
        Some(PathBuf::from(r"C:\tmp\note"))
    );
    assert_eq!(
        target_path_with_extension(Path::new(r"C:\tmp\note.txt"), "txt"),
        None
    );

    let tmp = std::env::temp_dir().join(format!("lynxmenu_util_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let f1 = tmp.join("alpha.txt");
    let f2 = tmp.join("beta.txt");
    let conflict = tmp.join("beta.md");
    std::fs::write(&f1, b"1").unwrap();
    std::fs::write(&f2, b"2").unwrap();
    std::fs::write(&conflict, b"keep").unwrap();

    let moved = change_extension_paths(&[f1.clone(), f2.clone(), tmp.clone()], "md");
    assert_eq!(moved.len(), 1);
    assert!(tmp.join("alpha.md").is_file());
    assert!(f2.is_file());
    assert_eq!(std::fs::read(&conflict).unwrap(), b"keep");

    let _ = std::fs::remove_dir_all(&tmp);

    let dlls = vec![PathBuf::from(r"C:\x\foo.DLL"), PathBuf::from(r"C:\x\bar.ocx")];
    assert!(is_com_library_path(&dlls[0]));
    assert!(is_com_library_path(&dlls[1]));
    assert!(!is_com_library_path(Path::new(r"C:\x\bar.txt")));
    assert_eq!(
        build_regsvr32_args(&dlls, false).as_deref(),
        Some("\"C:\\x\\foo.DLL\" \"C:\\x\\bar.ocx\"")
    );
    assert_eq!(
        build_regsvr32_args(&dlls, true).as_deref(),
        Some("/u \"C:\\x\\foo.DLL\" \"C:\\x\\bar.ocx\"")
    );
    assert!(build_take_ownership_args(&[PathBuf::from(r"C:\")]).is_none());
    let own = build_take_ownership_args(&[PathBuf::from(r"C:\tmp\locked.txt")]).unwrap();
    assert!(own.contains("takeown /f \"C:\\tmp\\locked.txt\" /a"));
    assert!(own.contains("*S-1-5-32-544:F"));

    let mut rows = vec![item(CMD_NEW_FOLDER, "Folder", None, false, "folder-plus")];
    let existing = vec![crate::shell_new::NewType {
        ext: ".txt".into(),
        label: "Text Document".into(),
        item_name: None,
        fill: crate::shell_new::NewFill::Empty,
        icon: None,
    }];
    append_quick_new_templates(&mut rows, &existing);
    assert!(rows.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_DATED_FOLDER, .. })));
    assert!(!rows.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_BLANK_TXT, .. })));
    assert!(rows.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_BLANK_JSON, .. })));
}

#[test]
fn quick_select_helpers_rules_and_matching() {
    assert_eq!(same_type_filter(Path::new(r"C:\"), true), None);
    assert_eq!(
        same_type_filter(Path::new(r"C:\Docs\Photos"), true),
        Some(SameTypeFilter::Folders)
    );
    assert_eq!(
        same_type_filter(Path::new(r"C:\Docs\pic.PNG"), false),
        Some(SameTypeFilter::Extension("png".into()))
    );
    assert_eq!(
        same_type_filter(Path::new(r"C:\Docs\Makefile"), false),
        Some(SameTypeFilter::NoExtension)
    );

    let folders = SameTypeFilter::Folders;
    assert!(matches_same_type(true, "Subdir", &folders));
    assert!(!matches_same_type(false, "file.txt", &folders));

    let png = SameTypeFilter::Extension("png".into());
    assert!(matches_same_type(false, "hero.PNG", &png));
    assert!(!matches_same_type(true, "pics.png", &png));
    assert!(!matches_same_type(false, "hero.jpg", &png));

    let no_ext = SameTypeFilter::NoExtension;
    assert!(matches_same_type(false, "LICENSE", &no_ext));
    assert!(!matches_same_type(false, "a.txt", &no_ext));
    assert!(!matches_same_type(true, "Folder", &no_ext));

    let mut entries = Vec::new();
    append_quick_select_bg_entries(&mut entries, false, QuickSelectOptions::default());
    assert!(entries.is_empty());

    let submenu_opts = QuickSelectOptions {
        enabled: true,
        inline: false,
        same_type: true,
        desktop: false,
    };
    append_quick_select_bg_entries(&mut entries, false, submenu_opts);
    assert!(matches!(entries.first(), Some(MenuEntry::Item { id: CMD_SELECT_ALL, .. })));
    assert!(!entries.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_INVERT | CMD_SELECT_NONE, .. })));

    let mut desktop_entries = Vec::new();
    append_quick_select_bg_entries(&mut desktop_entries, true, submenu_opts);
    assert!(desktop_entries.is_empty());

    let inline_desktop = QuickSelectOptions {
        inline: true,
        desktop: true,
        ..submenu_opts
    };
    append_quick_select_bg_entries(&mut desktop_entries, true, inline_desktop);
    assert!(matches!(desktop_entries.first(), Some(MenuEntry::Item { id: CMD_SELECT_ALL, .. })));

    let mut item_sub = Vec::new();
    append_quick_select_item_entries(&mut item_sub, Some((Path::new(r"C:\a.png"), false)), false, submenu_opts);
    assert!(matches!(item_sub.first(), Some(MenuEntry::Submenu { children, .. }) if children.len() == 4));

    let mut item_multi = Vec::new();
    append_quick_select_item_entries(&mut item_multi, None, false, inline_desktop);
    assert_eq!(item_multi.len(), 3);
    assert!(item_multi.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_ALL, .. })));
    assert!(item_multi.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_INVERT, .. })));
    assert!(item_multi.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_SELECT_NONE, .. })));

    let mut item_desktop_off = Vec::new();
    append_quick_select_item_entries(&mut item_desktop_off, Some((Path::new(r"C:\a.png"), false)), true, submenu_opts);
    assert!(item_desktop_off.is_empty());
}

#[test]
fn copy_path_submenu_formats_and_context_rules() {
    let file = ExplorerTarget {
        folder: PathBuf::from(r"C:\My Docs"),
        selected: vec![PathBuf::from(r"C:\My Docs\report final.pdf")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };

    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_QUOTED).as_deref(),
        Some("\"C:\\My Docs\\report final.pdf\"")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_UNQUOTED).as_deref(),
        Some(r"C:\My Docs\report final.pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_FORWARD).as_deref(),
        Some("C:/My Docs/report final.pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_FILE_URI).as_deref(),
        Some("file:///C:/My%20Docs/report%20final.pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_PARENT).as_deref(),
        Some(r"C:\My Docs")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_NAME).as_deref(),
        Some("report final.pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_STEM).as_deref(),
        Some("report final")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_EXT).as_deref(),
        Some(".pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_WSL).as_deref(),
        Some("/mnt/c/My Docs/report final.pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_ESCAPED).as_deref(),
        Some(r"C:\\My Docs\\report final.pdf")
    );
    assert_eq!(
        format_copy_paths(&file, CMD_COPY_PATH_CD).as_deref(),
        Some("cd /d \"C:\\My Docs\"")
    );

    let MenuEntry::Submenu { children, .. } = build_copy_path_submenu_inner(
        &file,
        crate::config::CopyPathFormat::ForwardSlashes,
        false,
    ) else {
        panic!("expected Copy as path submenu");
    };
    assert!(matches!(
        children.first(),
        Some(MenuEntry::Item {
            id: CMD_COPY_PATH_FORWARD,
            shortcut: Some(sc),
            ..
        }) if sc == "Ctrl+Shift+C"
    ));
    assert!(!children.iter().any(|e| matches!(
        e,
        MenuEntry::Item {
            id: CMD_COPY_PATH_WSL | CMD_COPY_PATH_SHORTCUT_TARGET,
            ..
        }
    )));

    let lnk = ExplorerTarget {
        selected: vec![PathBuf::from(r"C:\My Docs\App.lnk")],
        ..file.clone()
    };
    let MenuEntry::Submenu { children: lnk_items, .. } = build_copy_path_submenu_inner(
        &lnk,
        crate::config::CopyPathFormat::Quoted,
        true,
    ) else {
        panic!("expected Copy as path submenu");
    };
    let lnk_ids: Vec<u32> = lnk_items
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert!(lnk_ids.contains(&CMD_COPY_PATH_SHORTCUT_TARGET));
    assert!(lnk_ids.contains(&CMD_COPY_PATH_WSL));
    assert!(lnk_ids.contains(&CMD_COPY_PATH_ESCAPED));
    assert!(lnk_ids.contains(&CMD_COPY_PATH_CD));

    let drive = ExplorerTarget {
        selected: vec![PathBuf::from(r"C:\")],
        ..file
    };
    let MenuEntry::Submenu { children: drive_items, .. } = build_copy_path_submenu_inner(
        &drive,
        crate::config::CopyPathFormat::Quoted,
        false,
    ) else {
        panic!("expected Copy as path submenu");
    };
    assert!(!drive_items.iter().any(|e| matches!(
        e,
        MenuEntry::Item {
            id: CMD_COPY_PATH_PARENT | CMD_COPY_PATH_EXT,
            ..
        }
    )));
}

#[test]
fn go_to_command_id_ranges_cover_builtins_actions_and_dynamic_items() {
    assert!(is_go_to_cmd(CMD_GOTO_USER));
    assert!(is_go_to_cmd(CMD_GOTO_HOME));
    assert!(is_go_to_cmd(CMD_GOTO_TOOL_DEVICE_MGR));
    assert!(is_go_to_cmd(CMD_GOTO_ADD_CURRENT));
    assert!(is_go_to_cmd(CMD_GOTO_PIN_TOGGLE));
    assert!(is_go_to_cmd(CMD_GOTO_MANAGE));
    assert!(is_go_to_cmd(CMD_GOTO_CUSTOM_BASE));
    assert!(is_go_to_cmd(CMD_GOTO_DRIVE_BASE));
    assert!(is_go_to_cmd(CMD_GOTO_QA_BASE));
    assert!(!is_go_to_cmd(CMD_NEW_BLANK_HTML));
    assert!(!is_go_to_cmd(CMD_GOTO_MANAGE + 1));
}

#[test]
fn copy_relative_path_tree_formatting_and_edge_cases() {
    let target = ExplorerTarget {
        folder: PathBuf::from(r"D:\Project\LynxMenu\src"),
        selected: vec![PathBuf::from(r"D:\Project\LynxMenu\src\ui.rs")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let Some(MenuEntry::Submenu { children, .. }) = build_copy_relative_submenu_inner(
        &target,
        crate::config::CopyPathFormat::Quoted,
        false,
    ) else {
        panic!("expected Copy relative path submenu");
    };
    // Header row, then root down: D:\, Project, LynxMenu, src, separator, Choose folder...
    let items: Vec<(u32, &str, Option<&str>)> = children
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item {
                id,
                label,
                shortcut,
                ..
            } => Some((*id, label.as_str(), shortcut.as_deref())),
            _ => None,
        })
        .collect();
    assert_eq!(items.len(), 6);
    assert_eq!(items[0], (CMD_COPY_RELATIVE_HEADER, "Relative to", Some("Copies")));
    assert_eq!(items[1], (CMD_COPY_RELATIVE_BASE, r"D:\", Some(r"Project\LynxMenu\src\ui.rs")));
    assert_eq!(items[2].1, "Project");
    assert_eq!(items[2].2, Some(r"LynxMenu\src\ui.rs"));
    assert_eq!(items[3].1, "LynxMenu");
    assert_eq!(items[3].2, Some(r"src\ui.rs"));
    assert_eq!(items[4].1, "src");
    assert_eq!(items[4].2, Some("ui.rs"));
    assert!(items.iter().all(|(_, label, _)| !label.contains('└')));
    assert_eq!(copy_relative_indent_px(CMD_COPY_RELATIVE_BASE), 0.0);
    assert_eq!(copy_relative_indent_px(CMD_COPY_RELATIVE_BASE + 2), 24.0);

    // Long previews use middle truncation so top rows stay distinct.
    let long_a = format_relative_preview(
        &[PathBuf::from(r"D:\Project\LynxMenu\LynxMenu\very-long-sub\i18n.rs")],
        Path::new(r"D:\"),
        false,
    );
    let long_b = format_relative_preview(
        &[PathBuf::from(r"D:\Project\LynxMenu\LynxMenu\very-long-sub\i18n.rs")],
        Path::new(r"D:\Project"),
        false,
    );
    assert!(long_a.starts_with(r"Project\…\"));
    assert!(long_b.starts_with(r"LynxMenu\…\"));
    assert_ne!(long_a, long_b);

    // Forward slashes when default Copy as path is ForwardSlashes.
    assert_eq!(
        relative_path_between(
            Path::new(r"D:\Project\LynxMenu\src\ui.rs"),
            Path::new(r"D:\Project\Other\sub"),
            true
        ),
        "../../LynxMenu/src/ui.rs"
    );
    // Case-insensitive common ancestor on multi-select.
    let multi = vec![
        PathBuf::from(r"D:\Project\LynxMenu\src\ui.rs"),
        PathBuf::from(r"d:\project\lynxmenu\src\main.rs"),
    ];
    let common = common_ancestor_dir(&multi, false).unwrap();
    assert_eq!(common, PathBuf::from(r"D:\Project\LynxMenu\src"));
    assert_eq!(
        format_relative_preview(&multi, &common, false),
        "ui.rs (+1)"
    );
    assert_eq!(
        format_relative_paths(&multi, &common, true).unwrap(),
        "ui.rs\r\nmain.rs"
    );
    // Drive root has no parent, so submenu is hidden.
    let drive = ExplorerTarget {
        folder: PathBuf::from(r"C:\"),
        selected: vec![PathBuf::from(r"C:\")],
        ..target.clone()
    };
    assert!(
        build_copy_relative_submenu_inner(
            &drive,
            crate::config::CopyPathFormat::Quoted,
            false
        )
        .is_none()
    );
    // Deep path caps ancestors and keeps root + ellipsis + tail.
    let deep = ExplorerTarget {
        folder: PathBuf::from(r"C:\a\b\c\d\e\f\g\h\i\j\k\l"),
        selected: vec![PathBuf::from(r"C:\a\b\c\d\e\f\g\h\i\j\k\l\file.txt")],
        ..target
    };
    let (capped, truncated) = relative_ancestor_bases(&deep);
    assert!(truncated);
    assert_eq!(capped.len(), MAX_RELATIVE_ANCESTORS);
    assert_eq!(capped[0], PathBuf::from(r"C:\"));
    assert_eq!(
        capped.last().unwrap(),
        &PathBuf::from(r"C:\a\b\c\d\e\f\g\h\i\j\k\l")
    );
    assert!(is_copy_relative_cmd(CMD_COPY_RELATIVE_BASE));
    assert!(is_copy_relative_cmd(CMD_COPY_RELATIVE_PICK));
    assert!(!is_copy_relative_cmd(CMD_COPY_PATH));
}

#[test]
fn copy_file_hash_submenu_and_digests() {
    use crate::updater::HashAlgorithm;

    let dir = std::env::temp_dir().join(format!("lynxmenu_hash_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let a = dir.join("alpha.txt");
    let b = dir.join("beta.txt");
    let sub = dir.join("folder");
    std::fs::write(&a, b"abc").expect("write alpha");
    std::fs::write(&b, b"").expect("write beta");
    std::fs::create_dir_all(&sub).expect("create sub");

    assert!(build_copy_hash_submenu(std::slice::from_ref(&sub)).is_none());
    let Some(MenuEntry::Submenu { children, .. }) =
        build_copy_hash_submenu(&[sub.clone(), a.clone()])
    else {
        panic!("expected Copy hash submenu when selection contains a file");
    };
    let ids: Vec<u32> = children
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(
        ids,
        vec![
            CMD_COPY_HASH_SHA256,
            CMD_COPY_HASH_SHA512,
            CMD_COPY_HASH_SHA1,
            CMD_COPY_HASH_MD5,
        ]
    );

    assert_eq!(
        format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Md5).as_deref(),
        Some("900150983cd24fb0d6963f7d28e17f72")
    );
    assert_eq!(
        format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Sha1).as_deref(),
        Some("a9993e364706816aba3e25717850c26c9cd0d89d")
    );
    assert_eq!(
        format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Sha256).as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        format_file_hashes(std::slice::from_ref(&a), HashAlgorithm::Sha512).as_deref(),
        Some(
            "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f"
        )
    );
    assert_eq!(
        format_file_hashes(&[sub, a.clone(), b], HashAlgorithm::Sha256).as_deref(),
        Some(
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  alpha.txt\r\ne3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  beta.txt"
        )
    );
    assert!(format_file_hashes_with_progress(&[a], HashAlgorithm::Sha256, &mut |_| false).is_none());
    assert_eq!(crate::updater::hash_buffer_size(100), 64 * 1024);
    assert_eq!(crate::updater::hash_buffer_size(500 * 1024), 500 * 1024);
    assert_eq!(crate::updater::hash_buffer_size(50 * 1024 * 1024), 1024 * 1024);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copy_file_contents_detection_and_formats() {
    // Menu label and visibility rules (zero disk I/O).
    let Some(MenuEntry::Item { id, label, icon, .. }) =
        build_copy_file_contents_entry(&[PathBuf::from("photo.webp")])
    else {
        panic!("expected Copy image entry for .webp");
    };
    assert_eq!(id, CMD_COPY_FILE_CONTENTS);
    assert_eq!(label, "Copy image");
    assert!(matches!(icon, Some(MenuIcon::Named(ref n)) if n == "copy"));

    let Some(MenuEntry::Item { label, icon, .. }) =
        build_copy_file_contents_entry(&[PathBuf::from("notes.txt")])
    else {
        panic!("expected Copy file contents entry for .txt");
    };
    assert_eq!(label, "Copy file contents");
    assert!(matches!(icon, Some(MenuIcon::Named(ref n)) if n == "file-text"));

    assert!(build_copy_file_contents_entry(&[PathBuf::from("app.exe")]).is_none());
    assert!(build_copy_file_contents_entry(&[PathBuf::from("a.txt"), PathBuf::from("b.txt")]).is_none());

    // Text decoding: UTF-8, UTF-8 BOM, UTF-16 LE/BE, binary rejection.
    assert_eq!(decode_text_bytes(b"").as_deref(), Some(""));
    assert_eq!(decode_text_bytes(b"hello").as_deref(), Some("hello"));
    assert_eq!(decode_text_bytes(b"\xEF\xBB\xBFhello").as_deref(), Some("hello"));
    assert_eq!(decode_text_bytes(b"\xFF\xFEh\x00i\x00").as_deref(), Some("hi"));
    assert_eq!(decode_text_bytes(b"\xFE\xFF\x00h\x00i").as_deref(), Some("hi"));
    assert!(decode_text_bytes(b"abc\x00def").is_none());

    // CF_HTML offsets point directly at the fragment body.
    let cf_html = format_cf_html("<html><body><b>Hi</b></body></html>");
    let cf_str = std::str::from_utf8(&cf_html[..cf_html.len() - 1]).expect("utf8 cf_html");
    let start_frag: usize = cf_str
        .lines()
        .find_map(|l| l.strip_prefix("StartFragment:"))
        .unwrap()
        .parse()
        .unwrap();
    let end_frag: usize = cf_str
        .lines()
        .find_map(|l| l.strip_prefix("EndFragment:"))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(&cf_str[start_frag..end_frag], "<b>Hi</b>");

    // Image magic detection.
    assert!(looks_like_image_magic(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
    assert!(looks_like_image_magic(b"RIFF\x00\x00\x00\x00WEBP"));
    assert!(!looks_like_image_magic(b"plain text"));

    // Real 1x2 uncompressed 24-bit BMP decoded by WIC into PNG + bottom-up 32-bit CF_DIB.
    let mut bmp = Vec::with_capacity(54 + 8);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&(62u32).to_le_bytes()); // file size
    bmp.extend_from_slice(&0u32.to_le_bytes()); // reserved
    bmp.extend_from_slice(&(54u32).to_le_bytes()); // pixel offset
    bmp.extend_from_slice(&(40u32).to_le_bytes()); // BITMAPINFOHEADER size
    bmp.extend_from_slice(&(1i32).to_le_bytes()); // width
    bmp.extend_from_slice(&(2i32).to_le_bytes()); // height (bottom-up)
    bmp.extend_from_slice(&(1u16).to_le_bytes()); // planes
    bmp.extend_from_slice(&(24u16).to_le_bytes()); // bpp
    bmp.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    bmp.extend_from_slice(&(8u32).to_le_bytes()); // image size
    bmp.extend_from_slice(&[0u8; 16]); // dpi + colors
    bmp.extend_from_slice(&[0xFF, 0x00, 0x00, 0x00]); // bottom row: blue + pad
    bmp.extend_from_slice(&[0x00, 0x00, 0xFF, 0x00]); // top row: red + pad

    let (png_out, dib_out) =
        decode_image_to_clipboard_formats(&bmp, false).expect("decode 1x2 bmp");
    assert!(is_png_magic(&png_out));
    assert_eq!(dib_out.len(), 40 + 8);
    let dib_w = i32::from_le_bytes(dib_out[4..8].try_into().unwrap());
    let dib_h = i32::from_le_bytes(dib_out[8..12].try_into().unwrap());
    assert_eq!((dib_w, dib_h), (1, 2));
    // Bottom row in CF_DIB should be blue (B=255, G=0, R=0, A=255).
    assert_eq!(&dib_out[40..44], &[0xFF, 0x00, 0x00, 0xFF]);
    // Top row in CF_DIB should be red (B=0, G=0, R=255, A=255).
    assert_eq!(&dib_out[44..48], &[0x00, 0x00, 0xFF, 0xFF]);
}

#[test]
fn folder_size_scan_counts_and_truncates_cleanly() {
    let base = std::env::temp_dir().join(format!(
        "lynxmenu_folder_size_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let sub = base.join("sub");
    let empty = base.join("empty");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::write(base.join("a.bin"), vec![1u8; 100]).unwrap();
    std::fs::write(sub.join("b.bin"), vec![2u8; 250]).unwrap();

    let stats = scan_paths_for_size(
        std::slice::from_ref(&base),
        100,
        std::time::Duration::from_secs(5),
        || false,
    )
    .expect("scan succeeds");
    assert_eq!(stats.total_bytes, 350);
    assert_eq!(stats.files, 2);
    assert_eq!(stats.folders, 2);
    assert!(!stats.truncated);
    assert!(!stats.had_errors);

    let mixed = scan_paths_for_size(
        &[sub.clone(), base.join("a.bin")],
        100,
        std::time::Duration::from_secs(5),
        || false,
    )
    .expect("mixed scan succeeds");
    assert_eq!(mixed.total_bytes, 350);
    assert_eq!(mixed.files, 2);
    assert_eq!(mixed.folders, 1);

    let capped = scan_paths_for_size(
        std::slice::from_ref(&base),
        1,
        std::time::Duration::from_secs(5),
        || false,
    )
    .expect("capped scan succeeds");
    assert!(capped.truncated);

    assert!(
        scan_paths_for_size(
            std::slice::from_ref(&base),
            100,
            std::time::Duration::from_secs(5),
            || true,
        )
        .is_none()
    );

    let prev_lang = crate::i18n::active_language();
    crate::i18n::set_active_language(crate::i18n::Language::English);
    let placeholder = MenuEntry::Submenu {
        label: "Folder size".into(),
        disabled: false,
        icon: None,
        mnemonic: None,
        children: vec![loading_placeholder()],
    };
    assert_eq!(
        folder_size_lazy_label_in(std::slice::from_ref(&placeholder)).as_deref(),
        Some("folder size")
    );
    let all_opts = FolderSizeOptions {
        enabled: true,
        inline: false,
        show_size: true,
        show_files: true,
        show_folders: true,
        show_items: true,
    };
    let entries = build_folder_size_entries_from_stats(stats, all_opts);
    assert_eq!(entries.len(), 4);
    assert!(matches!(
        &entries[0],
        MenuEntry::Item {
            id: CMD_FOLDER_SIZE_BYTES,
            shortcut: Some(s),
            ..
        } if s == "350 B"
    ));
    assert!(matches!(
        &entries[3],
        MenuEntry::Item {
            id: CMD_FOLDER_SIZE_ITEMS,
            shortcut: Some(s),
            ..
        } if s == "4"
    ));
    let partial_entries = build_folder_size_entries_from_stats(capped, all_opts);
    assert_eq!(partial_entries.len(), 6);
    let size_only_inline = FolderSizeOptions {
        enabled: true,
        inline: true,
        show_size: true,
        show_files: false,
        show_folders: false,
        show_items: false,
    };
    let inline_entries = build_folder_size_entries_from_stats(capped, size_only_inline);
    assert_eq!(inline_entries.len(), 1);
    assert!(matches!(
        &inline_entries[0],
        MenuEntry::Item {
            id: CMD_FOLDER_SIZE_BYTES,
            shortcut: Some(s),
            disabled: false,
            ..
        } if s == "100 B+" || s.ends_with('+')
    ));
    let filled = MenuEntry::Submenu {
        label: "Folder size".into(),
        disabled: false,
        icon: None,
        mnemonic: None,
        children: entries,
    };
    assert!(folder_size_lazy_label_in(&[filled]).is_none());
    crate::i18n::set_active_language(prev_lang);

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn desktop_file_and_folder_menus_localize_to_zh_cn() {
    let s = crate::i18n::Language::ChineseSimplified.strings();
    let entry_labels = |entries: &[MenuEntry]| -> Vec<String> {
        entries
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    Some(label.clone())
                }
                MenuEntry::Separator | MenuEntry::Header { .. } => None,
            })
            .collect()
    };

    let desktop = target_desktop();
    let desk_menu = build_menu_with_hoisted_mode(&desktop, true, None, true, &[], s);
    assert_eq!(
        desk_menu
            .top_actions
            .iter()
            .map(|a| a.label.as_str())
            .collect::<Vec<_>>(),
        vec!["粘贴"]
    );
    let desk_labels = entry_labels(&desk_menu.items);
    for expected in [
        "查看",
        "排序方式",
        "刷新",
        "撤销",
        "新建",
        "显示设置",
        "个性化",
        "在终端中打开",
        "应用扩展",
        "显示更多选项",
    ] {
        assert!(
            desk_labels.iter().any(|l| l == expected),
            "missing zh-CN desktop label `{expected}` in {desk_labels:?}"
        );
    }

    let MenuEntry::Submenu { children: view_children, .. } =
        build_view_submenu_inner(&desktop, ViewToggleOptions::default(), s)
    else {
        panic!("expected View submenu");
    };
    let view_labels = entry_labels(&view_children);
    assert!(view_labels.contains(&"大图标".to_string()));
    assert!(view_labels.contains(&"自动排列图标".to_string()));
    assert!(view_labels.contains(&"显示桌面图标".to_string()));

    let MenuEntry::Submenu { children: sort_children, .. } = build_sort_submenu(&desktop, s)
    else {
        panic!("expected Sort by submenu");
    };
    let sort_labels = entry_labels(&sort_children);
    assert_eq!(sort_labels, vec!["名称", "大小", "项目类型", "修改日期"]);

    let file_target = ExplorerTarget {
        folder: PathBuf::from(r"C:\Temp"),
        selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: ViewSnapshot::default(),
    };
    let file_menu = build_menu_with_hoisted_mode(&file_target, false, None, true, &[], s);
    assert_eq!(
        file_menu
            .top_actions
            .iter()
            .map(|a| a.label.as_str())
            .collect::<Vec<_>>(),
        vec!["剪切", "复制", "重命名", "共享", "删除"]
    );
    let file_labels = entry_labels(&file_menu.items);
    for expected in [
        "打开",
        "打开方式",
        "发送到",
        "复制文件地址",
        "压缩为",
        "添加到收藏夹",
        "属性",
        "应用扩展",
        "显示更多选项",
    ] {
        assert!(
            file_labels.iter().any(|l| l == expected),
            "missing zh-CN file label `{expected}` in {file_labels:?}"
        );
    }

    let dir_target = ExplorerTarget {
        selected: vec![std::env::temp_dir()],
        ..file_target
    };
    let dir_menu = build_menu_with_hoisted_mode(&dir_target, false, None, true, &[], s);
    let dir_labels = entry_labels(&dir_menu.items);
    for expected in [
        "打开",
        "在新标签页中打开",
        "在新窗口中打开",
        "固定到快速访问",
        "固定到“开始”菜单",
        "属性",
        "在终端中打开",
    ] {
        assert!(
            dir_labels.iter().any(|l| l == expected),
            "missing zh-CN folder label `{expected}` in {dir_labels:?}"
        );
    }

    let prev_lang = crate::i18n::active_language();
    crate::i18n::set_active_language(crate::i18n::Language::ChineseSimplified);
    assert_eq!(normalize_label("新建"), "new");
    assert_eq!(normalize_label("查看"), "view");
    assert_eq!(normalize_label("排序方式"), "sort by");
    assert_eq!(normalize_label("复制文件地址"), "copy as path");
    assert_eq!(normalize_label("删除"), "delete");
    assert_eq!(normalize_label("应用扩展"), "app extensions");
    assert_eq!(normalize_label("显示更多选项"), "show more options");
    crate::i18n::set_active_language(prev_lang);
}
