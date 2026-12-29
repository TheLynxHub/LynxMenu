use lynxmenu_protocol::MenuEntry;
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING, ReadFile,
};
use windows::Win32::System::Threading::CreateEventW;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, MENUITEMINFOW, MF_POPUP, MF_STRING, MFT_OWNERDRAW,
    MIIM_FTYPE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE, SetMenuItemInfoW,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_THICKFRAME,
};
use windows::core::{PCWSTR, w};

use super::hmenu::{read_hmenu, sync_sysmenu_item_states};
use super::pipe::{HandleGuard, read_frame_overlapped, write_frame, write_frame_overlapped};
use super::subclass::{clear_ctrl_key_bits, is_edit_box_class, is_tray_or_winx_class};
use super::{MAX_MENU_ITEMS, should_intercept_owner};
use crate::wide_null;

#[test]
fn overlapped_pipe_roundtrip_and_disconnect() {
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    let name = format!(r"\\.\pipe\LynxMenuHookTest_{}", std::process::id());
    let wname = wide_null(&name);
    let server = unsafe {
        CreateNamedPipeW(
            PCWSTR(wname.as_ptr()),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            None,
        )
    };
    assert!(!server.is_invalid());
    let server_raw = server.0 as usize;
    let t = std::thread::spawn(move || {
        let srv = HANDLE(server_raw as *mut _);
        let _g = HandleGuard(srv);
        let _ = unsafe { ConnectNamedPipe(srv, None) };
        let mut len_buf = [0u8; 4];
        let mut read = 0u32;
        let _ = unsafe { ReadFile(srv, Some(&mut len_buf), Some(&raw mut read), None) };
        let len = u32::from_le_bytes(len_buf) as usize;
        let mut req = vec![0u8; len];
        let _ = unsafe { ReadFile(srv, Some(&mut req), Some(&raw mut read), None) };
        assert_eq!(req, b"ping");
        std::thread::sleep(std::time::Duration::from_millis(30));
        let _ = write_frame(srv, b"pong");
    });

    let client = unsafe {
        CreateFileW(
            PCWSTR(wname.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
    }
    .expect("connect test pipe");
    let _cg = HandleGuard(client);
    let event = unsafe { CreateEventW(None, true, false, None) }.expect("event");
    let _eg = HandleGuard(event);

    assert!(write_frame_overlapped(client, event, b"ping").is_some());
    assert_eq!(
        read_frame_overlapped(client, event).as_deref(),
        Some(b"pong".as_slice())
    );
    t.join().unwrap();
    assert!(read_frame_overlapped(client, event).is_none());
}

#[test]
fn non_explorer_only_intercepts_defview_and_file_dialog_sysmenu() {
    assert!(should_intercept_owner(
        false,
        false,
        false,
        true,
        false,
        "SHELLDLL_DefView",
        false,
        false
    ));
    assert!(should_intercept_owner(
        false,
        false,
        true,
        true,
        false,
        "DirectUIHWND",
        false,
        false
    ));
    assert!(should_intercept_owner(
        false,
        true,
        false,
        false,
        true,
        "#32770",
        false,
        false
    ));
    // Reject app's own SysListView32, Edit, non-file-dialog system menus, and #32770 body menus even when armed.
    assert!(!should_intercept_owner(
        false,
        true,
        true,
        true,
        false,
        "Notepad",
        false,
        false
    ));
    assert!(!should_intercept_owner(
        false,
        false,
        true,
        false,
        false,
        "SysListView32",
        false,
        false
    ));
    assert!(!should_intercept_owner(
        false,
        false,
        true,
        false,
        false,
        "#32770",
        false,
        false
    ));
    assert!(!should_intercept_owner(
        false,
        false,
        false,
        false,
        false,
        "Edit",
        false,
        false
    ));
    assert!(!should_intercept_owner(
        false,
        false,
        false,
        false,
        false,
        "Edit",
        false,
        true
    ));

    // Explorer keeps existing behavior including system menus, view classes, and tray/Win+X owners.
    assert!(should_intercept_owner(
        true,
        true,
        false,
        false,
        false,
        "CabinetWClass",
        false,
        false
    ));
    assert!(should_intercept_owner(
        true,
        false,
        true,
        false,
        false,
        "#32770",
        false,
        false
    ));
    assert!(should_intercept_owner(
        true,
        false,
        false,
        false,
        false,
        "SysListView32",
        false,
        false
    ));
    assert!(!should_intercept_owner(
        true,
        false,
        false,
        false,
        false,
        "Edit",
        false,
        false
    ));
    for cls in ["Edit", "SearchEditBoxFakeWindow"] {
        assert!(is_edit_box_class(cls), "expected edit box match for {cls}");
        assert!(!should_intercept_owner(
            true,
            false,
            false,
            false,
            false,
            cls,
            false,
            false
        ));
        assert!(should_intercept_owner(
            true,
            false,
            false,
            false,
            false,
            cls,
            false,
            true
        ));
    }

    for cls in [
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "TrayNotifyWnd",
        "NotifyIconOverflowWindow",
        "SystemTray_Main",
        "LauncherTipWnd",
    ] {
        assert!(is_tray_or_winx_class(cls), "expected tray/Win+X match for {cls}");
        assert!(should_intercept_owner(
            true,
            false,
            false,
            false,
            false,
            cls,
            true,
            false
        ));
    }
}

#[test]
fn read_hmenu_reads_owner_drawn_items_preserving_strings() {
    unsafe {
        let root = CreatePopupMenu().expect("create root menu");
        AppendMenuW(root, MF_STRING, 301, w!("Task Manager")).expect("append item");
        let info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE,
            fType: MFT_OWNERDRAW,
            ..Default::default()
        };
        SetMenuItemInfoW(root, 0, true, &raw const info).expect("mark ownerdraw");

        let mut budget = MAX_MENU_ITEMS;
        let entries = read_hmenu(root, 0, &mut budget, None);
        let _ = DestroyMenu(root);

        assert_eq!(entries.len(), 1);
        assert!(matches!(
            &entries[0],
            MenuEntry::Item { id: 301, label, .. } if label == "Task Manager"
        ));
    }
}

#[test]
fn read_hmenu_reads_items_and_submenus() {
    unsafe {
        let root = CreatePopupMenu().expect("create root menu");
        let sub = CreatePopupMenu().expect("create submenu");
        AppendMenuW(sub, MF_STRING, 201, w!("Large icons")).expect("append sub item");
        AppendMenuW(root, MF_STRING, 101, w!("&Select")).expect("append root item");
        AppendMenuW(root, MF_POPUP, sub.0 as usize, w!("&View")).expect("append submenu");

        let mut budget = MAX_MENU_ITEMS;
        let entries = read_hmenu(root, 0, &mut budget, None);
        let _ = DestroyMenu(root);

        assert_eq!(entries.len(), 2);
        assert!(matches!(
            &entries[0],
            MenuEntry::Item { id: 101, label, .. } if label == "Select"
        ));
        assert!(matches!(
            &entries[1],
            MenuEntry::Submenu { label, children, .. }
                if label == "View" && children.len() == 1
        ));
    }
}

#[test]
fn sync_sysmenu_states_matches_normal_and_maximized_windows() {
    let make = |id: u32| MenuEntry::Item {
        id,
        label: format!("cmd-{id}"),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    };
    let style = WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;

    let mut normal = vec![
        make(SC_RESTORE),
        make(SC_MOVE),
        make(SC_SIZE),
        make(SC_MINIMIZE),
        make(SC_MAXIMIZE),
    ];
    sync_sysmenu_item_states(&mut normal, false, false, style);
    let flags: Vec<bool> = normal
        .iter()
        .map(|e| matches!(e, MenuEntry::Item { disabled: true, .. }))
        .collect();
    assert_eq!(flags, vec![true, false, false, false, false]);

    let mut max = vec![
        make(SC_RESTORE),
        make(SC_MOVE),
        make(SC_SIZE),
        make(SC_MINIMIZE),
        make(SC_MAXIMIZE),
    ];
    sync_sysmenu_item_states(&mut max, true, false, style);
    let max_flags: Vec<bool> = max
        .iter()
        .map(|e| matches!(e, MenuEntry::Item { disabled: true, .. }))
        .collect();
    assert_eq!(max_flags, vec![false, true, true, false, true]);
}

#[test]
fn clear_ctrl_key_bits_leaves_shift_and_toggle_bits_intact() {
    let mut state = [0u8; 256];
    state[usize::from(VK_CONTROL.0)] = 0x81;
    state[usize::from(VK_LCONTROL.0)] = 0x80;
    state[usize::from(VK_RCONTROL.0)] = 0x81;
    state[usize::from(VK_SHIFT.0)] = 0x80;

    clear_ctrl_key_bits(&mut state);

    assert_eq!(state[usize::from(VK_CONTROL.0)], 0x01);
    assert_eq!(state[usize::from(VK_LCONTROL.0)], 0x00);
    assert_eq!(state[usize::from(VK_RCONTROL.0)], 0x01);
    assert_eq!(state[usize::from(VK_SHIFT.0)], 0x80);
}
