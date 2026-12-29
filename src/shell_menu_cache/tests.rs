
use super::*;

#[test]
fn base64_roundtrips_all_lengths() {
    for len in 0..=37 {
        let raw: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
        let enc = b64_encode(&raw);
        assert_eq!(b64_decode(&enc), Some(raw));
    }
}

#[test]
fn disk_roundtrip_deduplicates_icons_and_assigns_cached_ids() {
    let shared_ico = vec![0u8, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0];
    let mut state = CacheState::default();
    let npp = MenuEntry::Item {
        id: 0x10005,
        label: "Edit with Notepad++".into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: Some(MenuIcon::Ico(shared_ico.clone())),
        mnemonic: Some('n'),
    };
    let hoisted = HoistedSlots {
        primary_app_verbs: vec![npp.clone()],
        app_extensions: vec![MenuEntry::Submenu {
            label: "WinRAR".into(),
            disabled: false,
            children: vec![loading_placeholder()],
            icon: Some(MenuIcon::Ico(shared_ico.clone())),
            mnemonic: None,
        }],
        open_with: Some(MenuEntry::Submenu {
            label: "Open with".into(),
            disabled: false,
            children: vec![MenuEntry::Item {
                id: 0x10009,
                label: "Notepad".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Ico(shared_ico.clone())),
                mnemonic: None,
            }],
            icon: Some(MenuIcon::Named("app-window".into())),
            mnemonic: Some('h'),
        }),
        share_id: Some(0x10010),
        ..Default::default()
    };

    assert!(state.upsert_kind(".txt", &hoisted, true));
    assert!(state.upsert_kind(".log", &hoisted, true));
    // Second click on same .txt should NOT mark dirty again.
    assert!(!state.upsert_kind(".txt", &hoisted, true));
    // Seen across two extensions -> promoted to common_primary_verb.
    assert!(state.common_primary_verb.is_some());

    let bytes = state.to_disk_bytes().expect("serialize");
    let reloaded = from_disk_bytes(&bytes).expect("deserialize");
    // All 3 uses of `shared_ico` across 2 kinds deduplicate into 1 icon entry.
    assert_eq!(reloaded.icons.len(), 1);
    assert_eq!(reloaded.kinds.len(), 2);

    let snap = reloaded.kinds.iter().find(|k| k.key == ".txt").unwrap();
    let mut labels = Vec::new();
    let preview = snap.to_hoisted(&reloaded.icons, &mut labels);
    assert_eq!(preview.share_id, Some(CMD_SHARE));
    assert_eq!(preview.primary_app_verbs.len(), 1);
    match &preview.primary_app_verbs[0] {
        MenuEntry::Item { id, label, icon, .. } => {
            assert_eq!(*id, CMD_CACHED_EXT_BASE);
            assert_eq!(label, "Edit with Notepad++");
            assert_eq!(*icon, Some(MenuIcon::Ico(shared_ico)));
        }
        _ => panic!("expected item"),
    }
    // Deferred submenu stays collapsed with a fresh loading placeholder.
    match &preview.app_extensions[0] {
        MenuEntry::Submenu { children, .. } => {
            assert_eq!(children.len(), 1);
            assert!(is_loading_placeholder_entry(&children[0]));
        }
        _ => panic!("expected submenu"),
    }
    assert_eq!(labels[0], "edit with notepad++");
    assert_eq!(labels[1], format!("open with{PATH_SEP}notepad"));
}

#[test]
fn warmed_standin_never_overwrites_real_cached_kind_and_skips_lnk() {
    assert_eq!(cache_key_for_warmer(".lnk"), None);
    assert_eq!(cache_key_for_warmer(".LNK"), None);
    assert_eq!(cache_key_for_warmer(".txt"), Some(".txt".into()));

    let real_hoisted = HoistedSlots {
        primary_app_verbs: vec![MenuEntry::Item {
            id: 0x10001,
            label: "Edit with Notepad++".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('n'),
        }],
        ..Default::default()
    };
    record_for_key(".lnk", &real_hoisted, true);

    // Simulated startup warm-up with missing primary verb must NOT clobber `.lnk`.
    let stale_warm = HoistedSlots {
        app_extensions: vec![MenuEntry::Item {
            id: 0x10002,
            label: "Other".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }],
        ..Default::default()
    };
    record_warmed(".lnk", &stale_warm);

    let guard = STATE.lock().unwrap();
    let snap = guard
        .as_ref()
        .unwrap()
        .kinds
        .iter()
        .find(|k| k.key == ".lnk")
        .unwrap();
    assert_eq!(snap.primary_app_verbs.len(), 1);
}

#[test]
fn cache_key_distinguishes_drives_from_folders() {
    let drive = ExplorerTarget {
        folder: PathBuf::from(r"C:\"),
        selected: vec![PathBuf::from(r"C:\")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: crate::shell_menu::ViewSnapshot::default(),
    };
    assert_eq!(cache_key_for_target(&drive), "drive");

    let folder = ExplorerTarget {
        folder: PathBuf::from(r"C:\"),
        selected: vec![PathBuf::from(r"C:\Windows")],
        is_desktop: false,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: crate::shell_menu::ViewSnapshot::default(),
    };
    assert_eq!(cache_key_for_target(&folder), "folder");
}

#[test]
fn record_submenu_children_survives_deferred_live_refresh() {
    let desktop = ExplorerTarget {
        folder: PathBuf::from(r"C:\Users\Test\Desktop"),
        selected: Vec::new(),
        is_desktop: true,
        defview_hwnd: 0,
        top_hwnd: 0,
        source_hwnd: 0,
        lparam: 0,
        view: crate::shell_menu::ViewSnapshot::default(),
    };
    let initial = HoistedSlots {
        app_extensions: vec![MenuEntry::Submenu {
            label: "New+".into(),
            disabled: false,
            children: vec![loading_placeholder()],
            icon: None,
            mnemonic: None,
        }],
        ..Default::default()
    };
    record_live(&desktop, &initial);
    record_submenu_children(
        &desktop,
        "new+",
        &[MenuEntry::Item {
            id: 0x10050,
            label: "DownloadList.txt".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }],
    );
    // Subsequent deferred live reply must not wipe cached `New+` children.
    record_live(&desktop, &initial);

    let preview = lookup_preview(&desktop).expect("cached desktop preview");
    let new_plus = preview
        .hoisted
        .app_extensions
        .iter()
        .find_map(|e| match e {
            MenuEntry::Submenu {
                label, children, ..
            } if label == "New+" => Some(children),
            _ => None,
        })
        .expect("New+ submenu in preview");
    assert!(new_plus.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, .. } if label == "DownloadList.txt"
    )));
}

#[test]
fn clear_resets_in_memory_state_and_dirty_flag() {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(CacheState::default);
    state.dirty = true;
    state.last_seen_primary_label = Some("sample".into());
    drop(guard);

    let _ = clear();
    let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.as_ref().expect("state initialized");
    assert!(!state.dirty);
    assert!(state.kinds.is_empty());
    assert!(state.icons.is_empty());
    assert!(state.send_to.is_empty());
    assert!(state.last_seen_primary_label.is_none());
}
