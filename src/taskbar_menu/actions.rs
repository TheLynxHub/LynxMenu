use super::*;

pub(super) fn shell_exec(verb: &str, file: &str, params: Option<&str>) {
    let verb_w = wide_null(verb);
    let file_w = wide_null(file);
    let params_w = params.map(wide_null);
    let params_ptr = params_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(file_w.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub(super) fn is_hiberboot_enabled() -> bool {
    let subkey = wide_null(r"SYSTEM\CurrentControlSet\Control\Session Manager\Power");
    let value = wide_null("HiberbootEnabled");
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&raw mut size),
        )
    }
    .is_ok()
        && data != 0
}

pub fn execute_winx_command(id: u32) {
    if id == 0 {
        return;
    }
    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }
    .is_ok();

    match id {
        CMD_WINX_INSTALLED_APPS => shell_exec("open", "ms-settings:appsfeatures", None),
        CMD_WINX_POWER_OPTIONS => shell_exec("open", "ms-settings:powersleep", None),
        CMD_WINX_EVENT_VIEWER => shell_exec("open", "eventvwr.msc", None),
        CMD_WINX_SYSTEM => shell_exec("open", "ms-settings:about", None),
        CMD_WINX_DEVICE_MGR => shell_exec("open", "devmgmt.msc", None),
        CMD_WINX_NETWORK => shell_exec("open", "ms-settings:network", None),
        CMD_WINX_DISK_MGR => shell_exec("open", "diskmgmt.msc", None),
        CMD_WINX_COMP_MGR => shell_exec("open", "compmgmt.msc", None),
        CMD_WINX_TERMINAL | CMD_WINX_TERMINAL_ADMIN => {
            let exe = if is_terminal_installed() {
                "wt.exe"
            } else {
                "powershell.exe"
            };
            let verb = if id == CMD_WINX_TERMINAL_ADMIN {
                "runas"
            } else {
                "open"
            };
            shell_exec(verb, exe, None);
        }
        CMD_WINX_TASK_MGR => shell_exec("open", "taskmgr.exe", None),
        CMD_WINX_SETTINGS => shell_exec("open", "ms-settings:", None),
        CMD_WINX_EXPLORER => shell_exec("open", "explorer.exe", None),
        CMD_WINX_SEARCH => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{2559a1f8-21d7-11d4-bdaf-00c04f60b9f0}"),
        ),
        CMD_WINX_RUN => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}"),
        ),
        CMD_WINX_SIGN_OUT => shell_exec("open", "shutdown.exe", Some("/l")),
        CMD_WINX_SLEEP => {
            let _ = unsafe { SetSuspendState(0, 0, 0) };
        }
        CMD_WINX_SHUT_DOWN => {
            let args = if is_hiberboot_enabled() {
                "/s /hybrid /t 0"
            } else {
                "/s /t 0"
            };
            shell_exec("open", "shutdown.exe", Some(args));
        }
        CMD_WINX_RESTART => shell_exec("open", "shutdown.exe", Some("/r /t 0")),
        CMD_WINX_DESKTOP => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
        ),
        _ => {}
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

pub(super) fn invoke_element(el: &IUIAutomationElement) -> bool {
    let Ok(pat) = (unsafe { el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) }) else {
        return false;
    };
    unsafe { pat.Invoke() }.is_ok()
}

pub(super) fn find_popup_host_for_nc(nc_pid: u32) -> Vec<HWND> {
    let mut list = Vec::new();
    let mut ctx = (nc_pid, &mut list);
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(hwnd) }.as_bool() {
            let (target_pid, out) = unsafe { &mut *(lparam.0 as *mut (u32, &mut Vec<HWND>)) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
            if pid == *target_pid && window_class_name(hwnd) == "Xaml_WindowedPopupClass" {
                out.push(hwnd);
            }
        }
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&raw mut ctx) as isize)) };
    list
}

pub(super) fn invoke_notification_flyout_item(target: &NotificationTarget, menu_item_auto_id: &str) {
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return;
    };
    let nc_hwnd = if target.nc_hwnd != 0 {
        HWND(target.nc_hwnd as *mut _)
    } else {
        let Some(h) = find_notification_center_hwnd() else {
            return;
        };
        h
    };
    if !is_notification_center_hwnd(nc_hwnd) {
        return;
    }
    let mut nc_pid = 0u32;
    unsafe { GetWindowThreadProcessId(nc_hwnd, Some(&raw mut nc_pid)) };

    let Ok(root) = (unsafe { uia.ElementFromHandle(nc_hwnd) }) else {
        return;
    };
    let Some(grid) = find_by_auto_id(&uia, &root, "NotificationCenterGrid") else {
        return;
    };
    let Ok(cond) = (unsafe {
        uia.CreatePropertyCondition(
            UIA_AutomationIdPropertyId,
            &VARIANT::from(BSTR::from("SettingsButton")),
        )
    }) else {
        return;
    };
    let Ok(btns) = (unsafe { grid.FindAll(TreeScope_Descendants, &cond) }) else {
        return;
    };
    let Ok(len) = (unsafe { btns.Length() }) else {
        return;
    };

    let mut chosen: Option<IUIAutomationElement> = None;
    for i in 0..len {
        let Ok(btn) = (unsafe { btns.GetElement(i) }) else {
            continue;
        };
        let Some(r) = el_visible_rect(&btn) else {
            continue;
        };
        if let Some(expected) = target.settings_rect
            && rect_tuple(r) == expected
        {
            chosen = Some(btn);
            break;
        }
        let name = el_name(&btn);
        if target.is_group_header
            && name.contains(&target.app_name)
        {
            chosen = Some(btn);
        }
    }
    let Some(btn) = chosen else {
        return;
    };
    if !invoke_element(&btn) {
        return;
    }
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        for popup_hwnd in find_popup_host_for_nc(nc_pid) {
            if let Ok(popup_el) = unsafe { uia.ElementFromHandle(popup_hwnd) }
                && let Some(item_el) = find_by_auto_id(&uia, &popup_el, menu_item_auto_id)
            {
                let _ = invoke_element(&item_el);
                return;
            }
        }
    }
}

pub(super) fn send_key_combo(cabinet_hwnd: isize, modifier: VIRTUAL_KEY, key: VIRTUAL_KEY) {
    let hwnd = HWND(cabinet_hwnd as *mut _);
    if !hwnd.is_invalid() && unsafe { GetForegroundWindow() } != hwnd {
        let _ = unsafe { SetForegroundWindow(hwnd) };
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let make = |vk, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make(modifier, Default::default()),
        make(key, Default::default()),
        make(key, KEYEVENTF_KEYUP),
        make(modifier, KEYEVENTF_KEYUP),
    ];
    let _ = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

pub(super) fn collect_explorer_tabs(
    uia: &IUIAutomation,
    cab_hwnd: HWND,
) -> Vec<(i32, IUIAutomationElement)> {
    let bridge_cls = wide_null("Microsoft.UI.Content.DesktopChildSiteBridge");
    let Ok(bridge_hwnd) = (unsafe {
        FindWindowExW(
            Some(cab_hwnd),
            None,
            PCWSTR(bridge_cls.as_ptr()),
            PCWSTR::null(),
        )
    }) else {
        return Vec::new();
    };
    if bridge_hwnd.is_invalid() {
        return Vec::new();
    }
    let Ok(bridge) = (unsafe { uia.ElementFromHandle(bridge_hwnd) }) else {
        return Vec::new();
    };
    let Ok(tab_cond) = (unsafe {
        uia.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_TabItemControlTypeId.0),
        )
    }) else {
        return Vec::new();
    };
    let Ok(arr) = (unsafe { bridge.FindAll(TreeScope_Descendants, &tab_cond) }) else {
        return Vec::new();
    };
    let Ok(len) = (unsafe { arr.Length() }) else {
        return Vec::new();
    };
    let mut tabs = Vec::with_capacity(len as usize);
    for i in 0..len {
        let Ok(el) = (unsafe { arr.GetElement(i) }) else {
            continue;
        };
        if let Some(rect) = el_visible_rect(&el) {
            tabs.push((rect.left, el));
        }
    }
    tabs.sort_by_key(|(left, _)| *left);
    tabs
}

pub(super) fn wake_explorer_bar_refresh() {
    EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
}

pub(super) enum TabCloseMode {
    One,
    Others,
    ToRight,
}

pub(super) fn close_explorer_tabs(target: &ExplorerBarTarget, mode: TabCloseMode) {
    let cab_hwnd = HWND(target.cabinet_hwnd as *mut _);
    if cab_hwnd.is_invalid() || !unsafe { IsWindowVisible(cab_hwnd) }.as_bool() {
        return;
    }
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return;
    };
    let tabs = collect_explorer_tabs(&uia, cab_hwnd);
    if tabs.is_empty() {
        return;
    }
    // Iterate right-to-left so closing a tab never shifts earlier indices.
    for (idx, (_, tab)) in tabs.into_iter().enumerate().rev() {
        let should_close = match mode {
            TabCloseMode::One => idx == target.tab_index,
            TabCloseMode::Others => idx != target.tab_index,
            TabCloseMode::ToRight => idx > target.tab_index,
        };
        if should_close && let Some(btn) = find_by_auto_id(&uia, &tab, "CloseButton") {
            let _ = invoke_element(&btn);
        }
    }
    wake_explorer_bar_refresh();
}

pub(super) struct ShellTabEntry {
    pub(super) view_hwnd: isize,
    pub(super) tab_hwnd: isize,
    pub(super) browser: IWebBrowser2,
    pub(super) display_name: String,
    pub(super) fs_path: Option<String>,
    pub(super) parsing_name: Option<String>,
}

pub(super) fn find_tab_ancestor(mut hwnd: HWND) -> isize {
    for _ in 0..8 {
        if hwnd.is_invalid() {
            return 0;
        }
        if window_class_name(hwnd) == "ShellTabWindowClass" {
            return hwnd.0 as isize;
        }
        hwnd = unsafe { GetParent(hwnd) }.unwrap_or_default();
    }
    0
}

pub(super) fn active_tab_shell_hwnd(cab_hwnd: HWND) -> isize {
    let cls = wide_null("ShellTabWindowClass");
    unsafe { FindWindowExW(Some(cab_hwnd), None, PCWSTR(cls.as_ptr()), PCWSTR::null()) }
        .ok()
        .map_or(0, |h| h.0 as isize)
}

pub(super) fn shell_item_display_name(item: &IShellItem, form: windows::Win32::UI::Shell::SIGDN) -> Option<String> {
    let pwstr = unsafe { item.GetDisplayName(form) }.ok()?;
    let s = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    s.filter(|s| !s.is_empty())
}

pub(super) fn collect_cabinet_shell_tabs(sw: &IShellWindows, cab_hwnd: HWND) -> Vec<ShellTabEntry> {
    let mut tabs = Vec::new();
    let Ok(count) = (unsafe { sw.Count() }) else {
        return tabs;
    };
    for i in 0..count {
        let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
            continue;
        };
        let Ok(browser) = disp.cast::<IWebBrowser2>() else {
            continue;
        };
        let Ok(sp) = disp.cast::<IServiceProvider>() else {
            continue;
        };
        let Ok(sb) = (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) }) else {
            continue;
        };
        let Ok(shell_view) = (unsafe { sb.QueryActiveShellView() }) else {
            continue;
        };
        let Ok(view_hwnd) = (unsafe { shell_view.GetWindow() }) else {
            continue;
        };
        if unsafe { GetAncestor(view_hwnd, GA_ROOT) } != cab_hwnd {
            continue;
        }
        let tab_hwnd = find_tab_ancestor(view_hwnd);
        let (mut display_name, mut fs_path, mut parsing_name) = (String::new(), None, None);
        if let Ok(fv) = shell_view.cast::<IFolderView2>()
            && let Ok(pf) = unsafe { fv.GetFolder::<IPersistFolder2>() }
            && let Ok(pidl) = unsafe { pf.GetCurFolder() }
            && !pidl.is_null()
        {
            let item: Result<IShellItem, _> = unsafe { SHCreateItemFromIDList(pidl) };
            unsafe { CoTaskMemFree(Some(pidl.cast())) };
            if let Ok(item) = item {
                fs_path = shell_item_display_name(&item, SIGDN_FILESYSPATH);
                parsing_name = shell_item_display_name(&item, SIGDN_DESKTOPABSOLUTEPARSING);
                display_name = shell_item_display_name(&item, SIGDN_NORMALDISPLAY).unwrap_or_default();
            }
        }
        tabs.push(ShellTabEntry {
            view_hwnd: view_hwnd.0 as isize,
            tab_hwnd,
            browser,
            display_name,
            fs_path,
            parsing_name,
        });
    }
    tabs
}

pub(super) fn find_matching_shell_tab<'a>(
    shell_tabs: &'a [ShellTabEntry],
    active_tab_hwnd: isize,
    tab_selected: bool,
    tab_name: &str,
) -> Option<&'a ShellTabEntry> {
    if tab_selected
        && active_tab_hwnd != 0
        && let Some(t) = shell_tabs.iter().find(|t| t.tab_hwnd == active_tab_hwnd)
    {
        return Some(t);
    }
    if !tab_name.is_empty()
        && let Some(t) = shell_tabs.iter().find(|t| t.display_name == tab_name)
    {
        return Some(t);
    }
    shell_tabs.iter().find(|t| t.tab_hwnd == active_tab_hwnd).or_else(|| shell_tabs.first())
}

pub(super) fn navigation_target_for_tab(entry: &ShellTabEntry) -> Option<String> {
    if let Some(fs) = &entry.fs_path {
        return Some(fs.clone());
    }
    let parsing = entry.parsing_name.as_deref()?;
    if parsing.starts_with("::{") {
        Some(format!("shell:{parsing}"))
    } else {
        Some(parsing.to_string())
    }
}

/// Duplicates the target Explorer tab via `AddButton` + `IWebBrowser2::Navigate2` (no popup menu,
/// no `Shift+F10`, no cursor movement, no flash above the tab bar).
pub(super) fn duplicate_explorer_tab(target: &ExplorerBarTarget) {
    let cab_hwnd = HWND(target.cabinet_hwnd as *mut _);
    if cab_hwnd.is_invalid() || !unsafe { IsWindowVisible(cab_hwnd) }.as_bool() {
        return;
    }
    let Ok(sw): Result<IShellWindows, _> =
        (unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) })
    else {
        return;
    };
    let Ok(uia): Result<IUIAutomation, _> =
        (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) })
    else {
        return;
    };
    let bridge_cls = wide_null("Microsoft.UI.Content.DesktopChildSiteBridge");
    let Ok(bridge_hwnd) = (unsafe {
        FindWindowExW(
            Some(cab_hwnd),
            None,
            PCWSTR(bridge_cls.as_ptr()),
            PCWSTR::null(),
        )
    }) else {
        return;
    };
    if bridge_hwnd.is_invalid() {
        return;
    }
    let Ok(bridge) = (unsafe { uia.ElementFromHandle(bridge_hwnd) }) else {
        return;
    };
    let Some(add_btn) = find_by_auto_id(&uia, &bridge, "AddButton") else {
        return;
    };

    let tab_name = collect_explorer_tabs(&uia, cab_hwnd)
        .get(target.tab_index)
        .map(|(_, el)| el_name(el))
        .unwrap_or_default();
    let before = collect_cabinet_shell_tabs(&sw, cab_hwnd);
    let active_hwnd = active_tab_shell_hwnd(cab_hwnd);
    let Some(src) = find_matching_shell_tab(&before, active_hwnd, target.tab_selected, &tab_name)
    else {
        return;
    };
    let Some(nav_target) = navigation_target_for_tab(src) else {
        return;
    };
    let existing_views: Vec<isize> = before.iter().map(|t| t.view_hwnd).collect();

    if !invoke_element(&add_btn) {
        return;
    }
    let dest = VARIANT::from(BSTR::from(nav_target));
    let empty = VARIANT::default();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(15));
        let now = collect_cabinet_shell_tabs(&sw, cab_hwnd);
        if let Some(new_tab) = now.into_iter().find(|t| !existing_views.contains(&t.view_hwnd)) {
            let _ = unsafe {
                new_tab.browser.Navigate2(
                    &raw const dest,
                    Some(&raw const empty),
                    Some(&raw const empty),
                    Some(&raw const empty),
                    Some(&raw const empty),
                )
            };
            break;
        }
    }
    wake_explorer_bar_refresh();
}

/// Reads the active tab's folder path (and whether it is a real filesystem path) from `IShellWindows`.
pub(super) fn active_explorer_tab_address(cabinet_hwnd: isize) -> Option<(String, bool)> {
    let cab_hwnd = HWND(cabinet_hwnd as *mut _);
    if cab_hwnd.is_invalid() {
        return None;
    }
    let sw: IShellWindows = unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) }.ok()?;
    let tabs = collect_cabinet_shell_tabs(&sw, cab_hwnd);
    let active_hwnd = active_tab_shell_hwnd(cab_hwnd);
    let entry = find_matching_shell_tab(&tabs, active_hwnd, true, "")?;
    if let Some(fs) = &entry.fs_path {
        Some((fs.clone(), true))
    } else if !entry.display_name.is_empty() {
        Some((entry.display_name.clone(), false))
    } else {
        None
    }
}

pub(super) fn set_clipboard_address(path: &str, as_file_drop: bool) {
    if !as_file_drop {
        crate::shell_menu::set_clipboard_text(path);
        return;
    }
    let wide = wide_null(path);
    let text_bytes = wide.len() * size_of::<u16>();
    let mut drop_wide = wide.clone();
    drop_wide.push(0); // double-null terminator for DROPFILES
    let drop_bytes = size_of::<DROPFILES>() + drop_wide.len() * size_of::<u16>();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(hdrop) = GlobalAlloc(GMEM_MOVEABLE, drop_bytes) {
            let ptr = GlobalLock(hdrop);
            if !ptr.is_null() {
                let header = DROPFILES {
                    pFiles: size_of::<DROPFILES>() as u32,
                    fWide: BOOL(1),
                    ..Default::default()
                };
                std::ptr::write_unaligned(ptr.cast::<DROPFILES>(), header);
                std::ptr::copy_nonoverlapping(
                    drop_wide.as_ptr(),
                    ptr.cast::<u8>().add(size_of::<DROPFILES>()).cast::<u16>(),
                    drop_wide.len(),
                );
                let _ = GlobalUnlock(hdrop);
                let _ = SetClipboardData(u32::from(CF_HDROP.0), Some(HANDLE(hdrop.0)));
            }
        }
        if let Ok(htext) = GlobalAlloc(GMEM_MOVEABLE, text_bytes) {
            let ptr = GlobalLock(htext);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
                let _ = GlobalUnlock(htext);
                let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(htext.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

pub(super) fn delete_explorer_typed_paths() {
    let subkey = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths");
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr())) };
}

pub fn execute_menu_command(
    kind: TaskbarMenuKind,
    id: u32,
    notification: Option<&NotificationTarget>,
    explorer_bar: Option<&ExplorerBarTarget>,
) {
    if id == 0 {
        return;
    }
    if kind == TaskbarMenuKind::WinX {
        execute_winx_command(id);
        return;
    }
    if kind == TaskbarMenuKind::AppJumpList {
        super::jumplist::execute_app_jumplist_command(id);
        return;
    }
    let com_ok = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE)
    }
    .is_ok();

    match (kind, id) {
        (TaskbarMenuKind::Taskbar, CMD_TASKBAR_TASKMGR) => shell_exec("open", "taskmgr.exe", None),
        (TaskbarMenuKind::Taskbar | TaskbarMenuKind::ShowDesktop, CMD_TASKBAR_SETTINGS) => {
            shell_exec("open", "ms-settings:taskbar", None);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_CASCADE) => {
            arrange_windows(WindowArrange::Cascade);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_TILE_H) => {
            arrange_windows(WindowArrange::TileHorizontal);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_TILE_V) => {
            arrange_windows(WindowArrange::TileVertical);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_MINIMIZE_ALL) => {
            shell_dispatch_action(ShellDispatchAction::MinimizeAll);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_UNDO_MINIMIZE) => {
            shell_dispatch_action(ShellDispatchAction::UndoMinimizeAll);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_WIN_SHOW_DESKTOP) => {
            shell_dispatch_action(ShellDispatchAction::ToggleDesktop);
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_RESTART_EXPLORER) => {
            std::thread::spawn(|| {
                if crate::registry::restart_explorer().is_ok() {
                    crate::explorer_attach::poke();
                    refresh();
                }
            });
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_POWER_LOCK) => {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn LockWorkStation() -> i32;
            }
            unsafe {
                let _ = LockWorkStation();
            }
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_POWER_SLEEP) => {
            let _ = unsafe { SetSuspendState(0, 0, 0) };
        }
        (TaskbarMenuKind::Taskbar, CMD_TB_POWER_END_UNRESPONSIVE) => {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/FI", "STATUS eq NOT RESPONDING"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        (TaskbarMenuKind::Taskbar, id) if crate::shell_menu::is_go_to_cmd(id) => {
            crate::shell_menu::execute_go_to_command(id, None);
        }
        (TaskbarMenuKind::Clock, CMD_CLOCK_DATE_TIME) => {
            shell_exec("open", "ms-settings:dateandtime", None);
        }
        (
            TaskbarMenuKind::Clock,
            CMD_CLOCK_NOTIFICATIONS,
        )
        | (
            TaskbarMenuKind::NotificationItem
            | TaskbarMenuKind::NotificationGroup
            | TaskbarMenuKind::NotificationCenter,
            CMD_NOTIF_SETTINGS,
        ) => {
            shell_exec("open", "ms-settings:notifications", None);
        }
        (
            TaskbarMenuKind::NotificationItem | TaskbarMenuKind::NotificationGroup,
            CMD_NOTIF_TURN_OFF,
        ) => {
            if let Some(target) = notification {
                invoke_notification_flyout_item(target, "TurnOffNotificationsMenuItem");
            }
        }
        (TaskbarMenuKind::NotificationGroup, CMD_NOTIF_HIGH_PRIORITY) => {
            if let Some(target) = notification {
                invoke_notification_flyout_item(target, "ChangePriorityMenuItem");
            }
        }
        (TaskbarMenuKind::Network, CMD_NET_DIAGNOSE) => {
            shell_exec(
                "open",
                "ms-contact-support://?ActivationType=NetworkDiagnostics&invoker=SystemTrayIcon",
                None,
            );
        }
        (TaskbarMenuKind::Network, CMD_NET_SPEED_TEST) => {
            shell_exec("open", "https://go.microsoft.com/fwlink/?linkid=2324916", None);
        }
        (TaskbarMenuKind::Network, CMD_NET_SETTINGS) => {
            shell_exec("open", "ms-settings:network", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_TROUBLESHOOT) => {
            shell_exec("open", "ms-contact-support://windows-speaker-icon", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_MIXER) => {
            shell_exec("open", "ms-settings:apps-volume", None);
        }
        (TaskbarMenuKind::Sound, CMD_SOUND_SETTINGS) => {
            shell_exec("open", "ms-settings:sound", None);
        }
        (TaskbarMenuKind::ShowDesktop, CMD_SHOW_DESKTOP) => shell_exec(
            "open",
            "explorer.exe",
            Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
        ),
        (TaskbarMenuKind::ExplorerTab, cmd) => {
            if let Some(target) = explorer_bar {
                match cmd {
                    CMD_TAB_CLOSE => close_explorer_tabs(target, TabCloseMode::One),
                    CMD_TAB_CLOSE_OTHERS => close_explorer_tabs(target, TabCloseMode::Others),
                    CMD_TAB_CLOSE_RIGHT => close_explorer_tabs(target, TabCloseMode::ToRight),
                    CMD_TAB_DUPLICATE => duplicate_explorer_tab(target),
                    _ => {}
                }
            }
        }
        (TaskbarMenuKind::ExplorerAddressBar, cmd) => {
            if let Some(target) = explorer_bar {
                match cmd {
                    CMD_ADDR_COPY => {
                        if let Some((path, is_fs)) = active_explorer_tab_address(target.cabinet_hwnd)
                        {
                            set_clipboard_address(&path, is_fs);
                        }
                    }
                    CMD_ADDR_COPY_TEXT => {
                        if let Some((path, _)) = active_explorer_tab_address(target.cabinet_hwnd) {
                            set_clipboard_address(&path, false);
                        }
                    }
                    CMD_ADDR_EDIT => {
                        send_key_combo(target.cabinet_hwnd, VK_MENU, VIRTUAL_KEY(b'D' as u16));
                    }
                    CMD_ADDR_DELETE_HISTORY => delete_explorer_typed_paths(),
                    _ => {}
                }
            }
        }
        _ => {}
    }

    if com_ok {
        unsafe { CoUninitialize() };
    }
}

pub(super) enum WindowArrange {
    Cascade,
    TileHorizontal,
    TileVertical,
}

pub(super) fn arrange_windows(mode: WindowArrange) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CascadeWindows(
            hwnd_parent: HWND,
            w_how: u32,
            lp_rect: *const RECT,
            c_kids: u32,
            lp_kids: *const HWND,
        ) -> u16;
        fn TileWindows(
            hwnd_parent: HWND,
            w_how: u32,
            lp_rect: *const RECT,
            c_kids: u32,
            lp_kids: *const HWND,
        ) -> u16;
    }
    const MDITILE_VERTICAL: u32 = 0x0000;
    const MDITILE_HORIZONTAL: u32 = 0x0001;
    const MDITILE_ZORDER: u32 = 0x0004;
    unsafe {
        match mode {
            WindowArrange::Cascade => {
                CascadeWindows(HWND::default(), MDITILE_ZORDER, std::ptr::null(), 0, std::ptr::null());
            }
            WindowArrange::TileHorizontal => {
                TileWindows(HWND::default(), MDITILE_HORIZONTAL, std::ptr::null(), 0, std::ptr::null());
            }
            WindowArrange::TileVertical => {
                TileWindows(HWND::default(), MDITILE_VERTICAL, std::ptr::null(), 0, std::ptr::null());
            }
        }
    }
}

pub(super) enum ShellDispatchAction {
    MinimizeAll,
    UndoMinimizeAll,
    ToggleDesktop,
}

pub(super) fn shell_dispatch_action(action: ShellDispatchAction) {
    let Ok(dispatch) = (unsafe {
        CoCreateInstance::<_, IShellDispatch4>(&ShellClsid, None, CLSCTX_INPROC_SERVER)
    }) else {
        if matches!(action, ShellDispatchAction::ToggleDesktop) {
            shell_exec(
                "open",
                "explorer.exe",
                Some("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"),
            );
        }
        return;
    };
    unsafe {
        let _ = match action {
            ShellDispatchAction::MinimizeAll => dispatch.MinimizeAll(),
            ShellDispatchAction::UndoMinimizeAll => dispatch.UndoMinimizeALL(),
            ShellDispatchAction::ToggleDesktop => dispatch.ToggleDesktop(),
        };
    }
}

