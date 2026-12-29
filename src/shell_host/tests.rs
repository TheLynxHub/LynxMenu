use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lynxmenu_protocol::{MenuEntry, MenuIcon};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::core::GUID;

use super::wire::{HostReply, Reply, TargetWire};
use super::{Inner, handle_reply_msg, index_live_items, resolve_live_id};
use crate::shell_menu::{CMD_SHELL_EXT_BASE, ExplorerTarget, HoistedSlots, ViewSnapshot};
use crate::shell_menu_cache;

#[test]
fn target_wire_preserves_view_snapshot_and_reply_keeps_open_icon() {
    let custom_ico = MenuIcon::Ico(vec![0, 0, 1, 0, 1, 0]);
    let pk = PROPERTYKEY {
        fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac),
        pid: 10,
    };
    let target = ExplorerTarget {
        folder: PathBuf::from(r"C:\Users\Test\Desktop"),
        selected: vec![PathBuf::from(r"C:\Users\Test\Desktop\App.lnk")],
        is_desktop: true,
        defview_hwnd: 1,
        top_hwnd: 2,
        source_hwnd: 3,
        lparam: 4,
        view: ViewSnapshot {
            view_mode: Some((4, 32)),
            folder_flags: 0x0000_0005,
            sort_col: Some((pk, -1)),
            has_slideshow: true,
            open_icon: Some(custom_ico.clone()),
        },
    };

    let wire = TargetWire::from_target(&target);
    let roundtrip = wire.into_target();
    assert_eq!(roundtrip.view.view_mode, Some((4, 32)));
    assert_eq!(roundtrip.view.folder_flags, 0x0000_0005);
    assert_eq!(roundtrip.view.sort_col, Some((pk, -1)));
    assert!(roundtrip.view.has_slideshow);
    assert!(roundtrip.view.open_icon.is_none());

    let (update_tx, update_rx) = async_channel::unbounded();
    let (submenu_tx, _submenu_rx) = async_channel::unbounded();
    let (send_to_tx, _send_to_rx) = async_channel::unbounded();
    let inner = Arc::new(Mutex::new(Inner {
        active: None,
        spare: None,
        next_id: 1,
        last_target: Some((7, target, false)),
        pending_invoke: None,
        last_live_items: None,
        send_to_targets: HashMap::new(),
        update_tx,
        submenu_tx,
        send_to_tx,
        blocked_extensions: Vec::new(),
        profiling: false,
    }));
    let in_flight = Arc::new(Mutex::new(None));
    let hoisted = HoistedSlots {
        primary_app_verbs: vec![MenuEntry::Item {
            id: 900,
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

    handle_reply_msg(
        HostReply {
            id: 1,
            result: Ok(Reply::Menu {
                seq: 7,
                hoisted: Box::new(hoisted),
                classic_items: Vec::new(),
                lazy_submenus: Vec::new(),
                slow_submenus: Vec::new(),
                elapsed_ms: 10,
                timings: Vec::new(),
            }),
        },
        &in_flight,
        &inner,
    );

    let update = update_rx.try_recv().expect("hydrated menu update");
    assert!(matches!(
        update.items.first(),
        Some(MenuEntry::Item { icon: Some(ic), .. }) if *ic == custom_ico
    ));
    assert!(update.items.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, mnemonic: Some('n'), .. } if label == "Edit with Notepad++"
    )));
}

#[test]
fn fast_click_resolver_matches_nested_and_toggle_labels() {
    let hoisted = HoistedSlots {
        primary_app_verbs: vec![MenuEntry::Item {
            id: CMD_SHELL_EXT_BASE + 12,
            label: "Edit with Notepad++".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('n'),
        }],
        open_with: Some(MenuEntry::Submenu {
            label: "Open with".into(),
            disabled: false,
            children: vec![MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE + 34,
                label: "Notepad".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }],
            icon: None,
            mnemonic: None,
        }),
        pin_quick_access: Some(MenuEntry::Item {
            id: CMD_SHELL_EXT_BASE + 56,
            label: "Unpin from Quick access".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        }),
        share_id: Some(CMD_SHELL_EXT_BASE + 78),
        ..Default::default()
    };

    let map = index_live_items(&hoisted, &[]);
    assert_eq!(resolve_live_id(&map, "edit with notepad++"), Some(12));
    assert_eq!(
        resolve_live_id(&map, &format!("open with{}notepad", shell_menu_cache::PATH_SEP)),
        Some(34)
    );
    assert_eq!(resolve_live_id(&map, "pin to quick access"), Some(56));
    assert_eq!(resolve_live_id(&map, "share"), Some(78));
}
