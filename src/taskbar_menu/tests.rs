use super::*;

#[test]
fn winx_and_taskbar_requests_use_bottom_alignment_and_skip_shell_reorg() {
    let winx = build_winx_request(1314, 1386, TPM_ALIGN_BOTTOM);
    assert!(!winx.is_shell_menu);
    assert_eq!(winx.tpm_align, TPM_ALIGN_BOTTOM);
    assert!(winx.items.len() >= 18);
    assert!(winx.items.iter().any(|e| matches!(
        e,
        MenuEntry::Submenu { label, children, .. }
            if label == "Shut down or sign out" && children.len() == 4
    )));

    let tb = build_taskbar_request_with(500, 1386, TPM_ALIGN_BOTTOM, false, 0);
    assert!(!tb.is_shell_menu);
    assert_eq!(tb.tpm_align, TPM_ALIGN_BOTTOM);
    assert_eq!(tb.items.len(), 2);

    for kind in [TaskbarMenuKind::Clock, TaskbarMenuKind::ShowDesktop] {
        let req = build_menu_request(kind, 3300, 1386, TPM_ALIGN_BOTTOM, None, None);
        assert!(!req.is_shell_menu);
        assert_eq!(req.tpm_align, TPM_ALIGN_BOTTOM);
        assert_eq!(req.items.len(), 2);
    }

    let net = build_menu_request(TaskbarMenuKind::Network, 3300, 1386, TPM_ALIGN_BOTTOM, None, None);
    assert!(!net.is_shell_menu);
    assert_eq!(net.tpm_align, TPM_ALIGN_BOTTOM);
    assert_eq!(net.items.len(), 5);
    assert!(matches!(&net.items[0], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Diagnose network problems" && ic == "wrench"));
    assert!(matches!(&net.items[1], MenuEntry::Separator));
    assert!(matches!(&net.items[2], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Perform speed test" && ic == "gauge"));
    assert!(matches!(&net.items[3], MenuEntry::Separator));
    assert!(matches!(&net.items[4], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Network and Internet settings" && ic == "settings"));

    let snd = build_menu_request(TaskbarMenuKind::Sound, 3300, 1386, TPM_ALIGN_BOTTOM, None, None);
    assert!(!snd.is_shell_menu);
    assert_eq!(snd.tpm_align, TPM_ALIGN_BOTTOM);
    assert_eq!(snd.items.len(), 4);
    assert!(matches!(&snd.items[0], MenuEntry::Item { label, icon: None, .. } if label == "Troubleshoot sound problems"));
    assert!(matches!(&snd.items[1], MenuEntry::Separator));
    assert!(matches!(&snd.items[2], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Open volume mixer" && ic == "settings"));
    assert!(matches!(&snd.items[3], MenuEntry::Item { label, icon: Some(MenuIcon::Named(ic)), .. } if label == "Sound settings" && ic == "settings"));
}

#[test]
fn explorer_bar_menus_build_expected_items_and_hit_test() {
    let eb = ExplorerBarSnapshot {
        updated_ms: 100,
        cabinet_hwnd: 99,
        bridge_hwnd: 100,
        bridge_rect: RECT {
            left: 100,
            top: 200,
            right: 1200,
            bottom: 334,
        },
        tabs: vec![
            ExplorerTabInfo {
                rect: RECT {
                    left: 110,
                    top: 206,
                    right: 350,
                    bottom: 238,
                },
                is_selected: true,
            },
            ExplorerTabInfo {
                rect: RECT {
                    left: 354,
                    top: 206,
                    right: 594,
                    bottom: 238,
                },
                is_selected: false,
            },
        ],
        address_bar_rect: Some(RECT {
            left: 300,
            top: 246,
            right: 900,
            bottom: 278,
        }),
        address_editing: false,
    };

    // First tab -> Close other tabs enabled, Close tabs to the right enabled.
    let (k1, t1) = hit_test_explorer_bar(&eb, POINT { x: 200, y: 220 }).unwrap();
    assert_eq!(k1, TaskbarMenuKind::ExplorerTab);
    assert_eq!(t1.tab_index, 0);
    assert!(t1.tab_selected);
    let r1 = build_menu_request(k1, 200, 220, 0, None, Some(&t1));
    assert!(!r1.is_shell_menu);
    assert_eq!(r1.items.len(), 4);
    assert!(matches!(&r1.items[0], MenuEntry::Item { shortcut: Some(sc), disabled: false, .. } if sc == "Ctrl+W"));
    assert!(matches!(&r1.items[1], MenuEntry::Item { disabled: false, .. }));
    assert!(matches!(&r1.items[2], MenuEntry::Item { disabled: false, .. }));

    // Last tab -> Close tabs to the right disabled.
    let (k2, t2) = hit_test_explorer_bar(&eb, POINT { x: 400, y: 220 }).unwrap();
    let r2 = build_menu_request(k2, 400, 220, 0, None, Some(&t2));
    assert!(!t2.tab_selected);
    assert!(matches!(&r2.items[1], MenuEntry::Item { disabled: false, .. }));
    assert!(matches!(&r2.items[2], MenuEntry::Item { disabled: true, .. }));

    // Address bar -> 4 plain iconless items.
    let (ka, ta) = hit_test_explorer_bar(&eb, POINT { x: 500, y: 260 }).unwrap();
    assert_eq!(ka, TaskbarMenuKind::ExplorerAddressBar);
    let ra = build_menu_request(ka, 500, 260, 0, None, Some(&ta));
    assert_eq!(ra.items.len(), 4);
    assert!(ra.items.iter().all(|e| matches!(e, MenuEntry::Item { icon: None, .. })));

    // Address bar in edit mode -> pass through to Windows.
    let editing = ExplorerBarSnapshot {
        address_editing: true,
        ..eb
    };
    assert!(hit_test_explorer_bar(&editing, POINT { x: 500, y: 260 }).is_none());
}

#[test]
fn notification_menus_build_expected_items_and_hit_test() {
    let nc = NotificationSnapshot {
        updated_ms: 100,
        hwnd: 42,
        rect: RECT {
            left: 3080,
            top: 0,
            right: 3440,
            bottom: 1392,
        },
        grid_rect: Some(RECT {
            left: 3092,
            top: 8,
            right: 3428,
            bottom: 913,
        }),
        calendar_rect: Some(RECT {
            left: 3092,
            top: 925,
            right: 3428,
            bottom: 1380,
        }),
        excluded: vec![RECT {
            left: 3349,
            top: 21,
            right: 3411,
            bottom: 45,
        }],
        groups: vec![NotificationGroupInfo {
            rect: RECT {
                left: 3093,
                top: 241,
                right: 3427,
                bottom: 390,
            },
            app_name: "Security and Maintenance".into(),
            header_settings_rect: Some(RECT {
                left: 3331,
                top: 241,
                right: 3379,
                bottom: 281,
            }),
            items: vec![NotificationItemInfo {
                rect: RECT {
                    left: 3093,
                    top: 282,
                    right: 3427,
                    bottom: 390,
                },
                settings_rect: Some(RECT {
                    left: 3331,
                    top: 284,
                    right: 3379,
                    bottom: 316,
                }),
            }],
        }],
    };

    // Card hit -> 2 items
    let (kind, target) = hit_test_notification(&nc, POINT { x: 3200, y: 330 }).unwrap();
    assert_eq!(kind, TaskbarMenuKind::NotificationItem);
    assert_eq!(target.as_ref().unwrap().app_name, "Security and Maintenance");
    let req = build_menu_request(kind, 3200, 330, TPM_ALIGN_RIGHT, target.as_ref(), None);
    assert_eq!(req.items.len(), 2);
    assert_eq!(req.tpm_align, TPM_ALIGN_RIGHT);
    assert!(matches!(
        &req.items[0],
        MenuEntry::Item { label, .. } if label == "Turn off all notifications for Security and Maintenance"
    ));

    // Group header hit -> 3 items
    let (gkind, gtarget) = hit_test_notification(&nc, POINT { x: 3200, y: 260 }).unwrap();
    assert_eq!(gkind, TaskbarMenuKind::NotificationGroup);
    let greq = build_menu_request(gkind, 3200, 260, TPM_ALIGN_RIGHT, gtarget.as_ref(), None);
    assert_eq!(greq.items.len(), 3);
    assert!(matches!(
        &greq.items[2],
        MenuEntry::Item { label, .. } if label == "Make Security and Maintenance high priority"
    ));

    // Empty NotificationCenterGrid hit -> 1 item
    let (ekind, etarget) = hit_test_notification(&nc, POINT { x: 3200, y: 700 }).unwrap();
    assert_eq!(ekind, TaskbarMenuKind::NotificationCenter);
    assert!(etarget.is_none());
    let ereq = build_menu_request(ekind, 3200, 700, TPM_ALIGN_RIGHT, None, None);
    assert_eq!(ereq.items.len(), 1);

    // Excluded button & calendar -> None
    assert!(hit_test_notification(&nc, POINT { x: 3360, y: 30 }).is_none());
    assert!(hit_test_notification(&nc, POINT { x: 3200, y: 1100 }).is_none());
}

#[test]
fn taskbar_edge_and_anchor_handle_all_four_edges_and_offsets() {
    let mon = RECT {
        left: 0,
        top: 0,
        right: 3440,
        bottom: 1440,
    };
    let bottom = RECT {
        left: 0,
        top: 1392,
        right: 3440,
        bottom: 1440,
    };
    let top = RECT {
        left: 0,
        top: 0,
        right: 3440,
        bottom: 48,
    };
    let left = RECT {
        left: 0,
        top: 0,
        right: 48,
        bottom: 1440,
    };
    let right = RECT {
        left: 3392,
        top: 0,
        right: 3440,
        bottom: 1440,
    };

    assert_eq!(taskbar_edge(bottom, mon), TaskbarEdge::Bottom);
    assert_eq!(taskbar_edge(top, mon), TaskbarEdge::Top);
    assert_eq!(taskbar_edge(left, mon), TaskbarEdge::Left);
    assert_eq!(taskbar_edge(right, mon), TaskbarEdge::Right);

    assert_eq!(
        anchor_for_edge(TaskbarEdge::Bottom, bottom, 1314, 1410),
        (1314, 1386, TPM_ALIGN_BOTTOM)
    );
    assert_eq!(
        anchor_for_edge(TaskbarEdge::Top, top, 1314, 24),
        (1314, 54, 0)
    );
    assert_eq!(
        anchor_for_edge(TaskbarEdge::Left, left, 24, 500),
        (54, 500, 0)
    );
    assert_eq!(
        anchor_for_edge(TaskbarEdge::Right, right, 3416, 500),
        (3386, 500, TPM_ALIGN_RIGHT)
    );

    // Secondary monitor stacked above primary (negative Y coordinates).
    let upper_mon = RECT {
        left: 0,
        top: -1080,
        right: 1920,
        bottom: 0,
    };
    let upper_bottom = RECT {
        left: 0,
        top: -48,
        right: 1920,
        bottom: 0,
    };
    let upper_top = RECT {
        left: 0,
        top: -1080,
        right: 1920,
        bottom: -1032,
    };
    assert_eq!(taskbar_edge(upper_bottom, upper_mon), TaskbarEdge::Bottom);
    assert_eq!(taskbar_edge(upper_top, upper_mon), TaskbarEdge::Top);
}

#[test]
fn taskbar_power_actions_respect_flags_and_shift_gate() {
    let has_cmd = |entries: &[MenuEntry], target: u32| {
        entries.iter().any(|e| matches!(e, MenuEntry::Item { id, .. } if *id == target))
    };
    let has_sub = |entries: &[MenuEntry], needle: &str| {
        entries.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == needle))
    };

    // Master off -> only baseline items even when child flags are set.
    let off = build_taskbar_request_with(
        0,
        0,
        TPM_ALIGN_BOTTOM,
        true,
        TB_POWER_WINDOWS | TB_POWER_RESTART_EXP | TB_POWER_GROUP,
    );
    assert_eq!(off.items.len(), 2);

    // Windows submenu + Shift-gated Restart Explorer.
    let default_on = TB_POWER_ENABLED
        | TB_POWER_WINDOWS
        | TB_POWER_WIN_SUBMENU
        | TB_POWER_RESTART_EXP;
    let no_shift = build_taskbar_request_with(0, 0, TPM_ALIGN_BOTTOM, false, default_on);
    assert!(has_sub(&no_shift.items, "Windows"));
    assert!(!has_cmd(&no_shift.items, CMD_TB_RESTART_EXPLORER));
    assert!(!has_sub(&no_shift.items, "Power"));

    let with_shift = build_taskbar_request_with(0, 0, TPM_ALIGN_BOTTOM, true, default_on);
    assert!(has_sub(&with_shift.items, "Windows"));
    assert!(has_cmd(&with_shift.items, CMD_TB_RESTART_EXPLORER));

    // Always-visible Restart Explorer + inline window items + Power submenu.
    let all_inline = TB_POWER_ENABLED
        | TB_POWER_WINDOWS
        | TB_POWER_RESTART_EXP
        | TB_POWER_RESTART_ALWAYS
        | TB_POWER_GROUP;
    let req = build_taskbar_request_with(0, 0, TPM_ALIGN_BOTTOM, false, all_inline);
    assert!(!has_sub(&req.items, "Windows"));
    assert!(has_cmd(&req.items, CMD_TB_WIN_CASCADE));
    assert!(has_cmd(&req.items, CMD_TB_WIN_SHOW_DESKTOP));
    assert!(has_cmd(&req.items, CMD_TB_RESTART_EXPLORER));
    assert!(has_sub(&req.items, "Power"));
}

#[test]
fn merge_taskbar_snapshots_preserves_cached_entries_during_elevated_band() {
    let tb_rect = RECT { left: 0, top: 1392, right: 3440, bottom: 1440 };
    let start = RECT { left: 1308, top: 1392, right: 1353, bottom: 1440 };
    let cached = vec![TaskbarInfo {
        rect: tb_rect,
        edge: TaskbarEdge::Bottom,
        start_rect: Some(start),
        occupied: vec![start],
        ..Default::default()
    }];

    // Band-6 UIA blackout: taskbar rect still visible, 0 UIA descendants -> keep cached data.
    let blackout = vec![TaskbarInfo { rect: tb_rect, edge: TaskbarEdge::Bottom, ..Default::default() }];
    let (merged, all_fresh, usable) = merge_taskbar_snapshots(&cached, blackout);
    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].start_rect, Some(start));
    assert!(!all_fresh);
    assert!(usable);

    // Empty scan (e.g. Explorer restarting) -> keep cached taskbars, mark unusable.
    let (kept, all_fresh2, usable2) = merge_taskbar_snapshots(&cached, Vec::new());
    assert_eq!(kept.len(), 1);
    assert!(!all_fresh2);
    assert!(!usable2);

    // Cold start during band-6 blackout -> keep rect stub for hover wake, mark unusable.
    let stub = vec![TaskbarInfo { rect: tb_rect, edge: TaskbarEdge::Bottom, ..Default::default() }];
    let (cold, all_fresh3, usable3) = merge_taskbar_snapshots(&[], stub);
    assert_eq!(cold.len(), 1);
    assert_eq!(cold[0].rect, tb_rect);
    assert!(!all_fresh3);
    assert!(!usable3);
}
