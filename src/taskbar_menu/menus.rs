use super::*;

pub(super) fn plain_item(id: u32, raw_label: &str) -> MenuEntry {
    let (label, shortcut, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut,
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic,
    }
}

pub(super) fn icon_item_state(id: u32, raw_label: &str, icon: Option<&str>, disabled: bool) -> MenuEntry {
    let (label, shortcut, mnemonic) = parse_menu_label(raw_label);
    MenuEntry::Item {
        id,
        label,
        shortcut,
        disabled,
        checked: false,
        radio: false,
        icon: icon.map(|name| MenuIcon::Named(name.into())),
        mnemonic,
    }
}

pub(super) fn icon_item(id: u32, raw_label: &str, icon: &str) -> MenuEntry {
    icon_item_state(id, raw_label, Some(icon), false)
}

pub(super) fn is_terminal_installed() -> bool {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .is_some_and(|p| p.join(r"Microsoft\WindowsApps\wt.exe").is_file())
}

pub fn build_winx_request(x: i32, y: i32, tpm_align: u32) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    let has_wt = is_terminal_installed();
    let term_label = if has_wt {
        s.winx_terminal
    } else {
        s.winx_powershell
    };
    let term_admin_label = if has_wt {
        s.winx_terminal_admin
    } else {
        s.winx_powershell_admin
    };

    MenuRequest {
        x,
        y,
        top_actions: Vec::new(),
        items: vec![
            plain_item(CMD_WINX_INSTALLED_APPS, s.winx_installed_apps),
            plain_item(CMD_WINX_POWER_OPTIONS, s.winx_power_options),
            plain_item(CMD_WINX_EVENT_VIEWER, s.winx_event_viewer),
            plain_item(CMD_WINX_SYSTEM, s.winx_system),
            plain_item(CMD_WINX_DEVICE_MGR, s.winx_device_manager),
            plain_item(CMD_WINX_NETWORK, s.winx_network_connections),
            plain_item(CMD_WINX_DISK_MGR, s.winx_disk_management),
            plain_item(CMD_WINX_COMP_MGR, s.winx_computer_management),
            plain_item(CMD_WINX_TERMINAL, term_label),
            plain_item(CMD_WINX_TERMINAL_ADMIN, term_admin_label),
            MenuEntry::Separator,
            plain_item(CMD_WINX_TASK_MGR, s.winx_task_manager),
            plain_item(CMD_WINX_SETTINGS, s.winx_settings),
            plain_item(CMD_WINX_EXPLORER, s.winx_file_explorer),
            plain_item(CMD_WINX_SEARCH, s.winx_search),
            plain_item(CMD_WINX_RUN, s.winx_run),
            MenuEntry::Separator,
            MenuEntry::Submenu {
                label: s.winx_shutdown_submenu.into(),
                disabled: false,
                icon: None,
                mnemonic: Some('u'),
                children: vec![
                    plain_item(CMD_WINX_SIGN_OUT, s.winx_sign_out),
                    plain_item(CMD_WINX_SLEEP, s.winx_sleep),
                    plain_item(CMD_WINX_SHUT_DOWN, s.winx_shut_down),
                    plain_item(CMD_WINX_RESTART, s.winx_restart),
                ],
            },
            plain_item(CMD_WINX_DESKTOP, s.winx_desktop),
        ],
        is_shell_menu: false,
        tpm_align,
        preserve_focus: false,
        owner_hwnd: 0,
    }
}

pub fn build_menu_request(
    kind: TaskbarMenuKind,
    x: i32,
    y: i32,
    tpm_align: u32,
    notification: Option<&NotificationTarget>,
    explorer_bar: Option<&ExplorerBarTarget>,
) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    let app = notification.map(|n| n.app_name.as_str()).unwrap_or("");
    let eb = explorer_bar;
    match kind {
        TaskbarMenuKind::WinX => build_winx_request(x, y, tpm_align),
        TaskbarMenuKind::Taskbar => build_taskbar_request(x, y, tpm_align),
        TaskbarMenuKind::Clock => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_CLOCK_DATE_TIME, s.clock_date_time, "clock"),
                icon_item(CMD_CLOCK_NOTIFICATIONS, s.clock_notifications, "bell"),
            ],
        ),
        TaskbarMenuKind::Network => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_NET_DIAGNOSE, s.net_diagnose, "wrench"),
                MenuEntry::Separator,
                icon_item(CMD_NET_SPEED_TEST, s.net_speed_test, "gauge"),
                MenuEntry::Separator,
                icon_item(CMD_NET_SETTINGS, s.net_settings, "settings"),
            ],
        ),
        TaskbarMenuKind::Sound => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                plain_item(CMD_SOUND_TROUBLESHOOT, s.sound_troubleshoot),
                MenuEntry::Separator,
                icon_item(CMD_SOUND_MIXER, s.sound_mixer, "settings"),
                icon_item(CMD_SOUND_SETTINGS, s.sound_settings, "settings"),
            ],
        ),
        TaskbarMenuKind::ShowDesktop => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(CMD_SHOW_DESKTOP, s.show_desktop, "monitor"),
                icon_item(CMD_TASKBAR_SETTINGS, s.taskbar_settings, "settings"),
            ],
        ),
        TaskbarMenuKind::NotificationItem => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(
                    CMD_NOTIF_TURN_OFF,
                    &s.notif_turn_off_for.replace("{app}", app),
                    "ban",
                ),
                icon_item(CMD_NOTIF_SETTINGS, s.notif_go_to_settings, "settings"),
            ],
        ),
        TaskbarMenuKind::NotificationGroup => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                icon_item(
                    CMD_NOTIF_TURN_OFF,
                    &s.notif_turn_off_for.replace("{app}", app),
                    "ban",
                ),
                icon_item(CMD_NOTIF_SETTINGS, s.notif_go_to_settings, "settings"),
                icon_item(
                    CMD_NOTIF_HIGH_PRIORITY,
                    &s.notif_make_high_priority.replace("{app}", app),
                    "important",
                ),
            ],
        ),
        TaskbarMenuKind::NotificationCenter => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![icon_item(
                CMD_NOTIF_SETTINGS,
                s.notif_go_to_settings,
                "settings",
            )],
        ),
        TaskbarMenuKind::ExplorerTab => {
            let (tab_index, tab_count) = eb.map_or((0, 1), |t| (t.tab_index, t.tab_count));
            simple_menu_request(
                x,
                y,
                tpm_align,
                vec![
                    icon_item_state(
                        CMD_TAB_CLOSE,
                        &format!("{}\tCtrl+W", s.tab_close),
                        Some("x"),
                        false,
                    ),
                    icon_item_state(CMD_TAB_CLOSE_OTHERS, s.tab_close_others, None, tab_count <= 1),
                    icon_item_state(
                        CMD_TAB_CLOSE_RIGHT,
                        s.tab_close_right,
                        None,
                        tab_index + 1 >= tab_count,
                    ),
                    icon_item_state(CMD_TAB_DUPLICATE, s.tab_duplicate, Some("copy"), false),
                ],
            )
        }
        TaskbarMenuKind::ExplorerAddressBar => simple_menu_request(
            x,
            y,
            tpm_align,
            vec![
                plain_item(CMD_ADDR_COPY, s.addr_copy),
                plain_item(CMD_ADDR_COPY_TEXT, s.addr_copy_text),
                plain_item(CMD_ADDR_EDIT, s.addr_edit),
                plain_item(CMD_ADDR_DELETE_HISTORY, s.addr_delete_history),
            ],
        ),
        TaskbarMenuKind::AppJumpList => simple_menu_request(x, y, tpm_align, Vec::new()),
    }
}

pub(super) fn simple_menu_request(x: i32, y: i32, tpm_align: u32, items: Vec<MenuEntry>) -> MenuRequest {
    MenuRequest {
        x,
        y,
        top_actions: Vec::new(),
        items,
        is_shell_menu: false,
        tpm_align,
        preserve_focus: false,
        owner_hwnd: 0,
    }
}

pub(super) fn is_shift_held() -> bool {
    unsafe { (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 }
}

pub fn build_taskbar_request(x: i32, y: i32, tpm_align: u32) -> MenuRequest {
    build_taskbar_request_with(
        x,
        y,
        tpm_align,
        is_shift_held(),
        EXTRA_TASKBAR_POWER.load(Ordering::Acquire),
    )
}

pub(super) fn build_taskbar_request_with(
    x: i32,
    y: i32,
    tpm_align: u32,
    shift_held: bool,
    flags: u8,
) -> MenuRequest {
    let s = crate::i18n::active_language().strings();
    let mut items = vec![
        icon_item(CMD_TASKBAR_TASKMGR, s.winx_task_manager, "monitor"),
        icon_item(CMD_TASKBAR_SETTINGS, s.taskbar_settings, "settings"),
    ];
    if let Some(go_to) = crate::shell_menu::build_go_to_submenu(true) {
        items.push(MenuEntry::Separator);
        items.push(go_to);
    }
    if (flags & TB_POWER_ENABLED) != 0 {
        if (flags & TB_POWER_WINDOWS) != 0 {
            let win_items = vec![
                icon_item(CMD_TB_WIN_CASCADE, s.menu_tb_cascade, "layout-grid"),
                icon_item(CMD_TB_WIN_TILE_H, s.menu_tb_tile_h, "rows-3"),
                icon_item(CMD_TB_WIN_TILE_V, s.menu_tb_tile_v, "layout-dashboard"),
                MenuEntry::Separator,
                icon_item(CMD_TB_WIN_MINIMIZE_ALL, s.menu_tb_minimize_all, "minimize-2"),
                icon_item(CMD_TB_WIN_UNDO_MINIMIZE, s.menu_tb_undo_minimize, "undo-2"),
                icon_item(CMD_TB_WIN_SHOW_DESKTOP, s.show_desktop, "monitor"),
            ];
            items.push(MenuEntry::Separator);
            if (flags & TB_POWER_WIN_SUBMENU) != 0 {
                items.push(MenuEntry::Submenu {
                    label: s.menu_tb_windows.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("app-window".into())),
                    mnemonic: None,
                    children: win_items,
                });
            } else {
                items.extend(win_items);
            }
        }
        if (flags & TB_POWER_GROUP) != 0 {
            items.push(MenuEntry::Separator);
            items.push(MenuEntry::Submenu {
                label: s.menu_tb_power.into(),
                disabled: false,
                icon: Some(MenuIcon::Named("sliders-horizontal".into())),
                mnemonic: None,
                children: vec![
                    icon_item(CMD_TB_POWER_LOCK, s.menu_tb_lock, "ban"),
                    icon_item(CMD_TB_POWER_SLEEP, s.winx_sleep, "clock"),
                    MenuEntry::Separator,
                    icon_item(CMD_TB_POWER_END_UNRESPONSIVE, s.menu_tb_end_unresponsive, "x"),
                ],
            });
        }
        let show_restart = (flags & TB_POWER_RESTART_EXP) != 0
            && (shift_held || (flags & TB_POWER_RESTART_ALWAYS) != 0);
        if show_restart {
            items.push(MenuEntry::Separator);
            items.push(icon_item(
                CMD_TB_RESTART_EXPLORER,
                s.menu_tb_restart_explorer,
                "refresh-cw",
            ));
        }
    }
    simple_menu_request(x, y, tpm_align, items)
}

