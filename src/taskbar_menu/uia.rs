use super::*;

pub(super) fn uia_loop(rx: std::sync::mpsc::Receiver<()>) {
    let com_ok = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let automation: Option<IUIAutomation> =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();

    if !refresh_snapshot(automation.as_ref()) {
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if refresh_snapshot(automation.as_ref()) {
                break;
            }
        }
    }
    if EXPLORER_BAR_ACTIVE.load(Ordering::Acquire) {
        let _ = refresh_explorer_bar_snapshot(automation.as_ref());
    }

    loop {
        let next_timeout = process_hover_deadlines();
        let recv_res = match next_timeout {
            Some(dur) => match rx.recv_timeout(dur) {
                Ok(()) => Ok(true),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Ok(false),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(()),
            },
            None => rx.recv().map(|()| true).map_err(|_| ()),
        };
        let Ok(woken) = recv_res else {
            break;
        };
        let _ = process_hover_deadlines();
        if !woken {
            continue;
        }
        while rx.try_recv().is_ok() {}
        let tb_active = HOOK_ACTIVE.load(Ordering::Acquire)
            || APP_JUMPLIST_ACTIVE.load(Ordering::Acquire)
            || HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire);
        let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
        let eb_active = EXPLORER_BAR_ACTIVE.load(Ordering::Acquire);
        if !tb_active && !nc_active && !eb_active {
            continue;
        }
        let nc_pending = NC_REFRESH_PENDING.swap(false, Ordering::AcqRel);
        let eb_pending = EXPLORER_BAR_REFRESH_PENDING.swap(false, Ordering::AcqRel);
        let tb_pending =
            TB_REFRESH_PENDING.swap(false, Ordering::AcqRel);
        if nc_pending && nc_active {
            if NC_SETTLE_REFRESH.swap(false, Ordering::AcqRel) {
                std::thread::sleep(std::time::Duration::from_millis(260));
            }
            let settled = refresh_nc_snapshot(automation.as_ref());
            if !settled {
                for _ in 0..3 {
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    if !NC_HOOK_ACTIVE.load(Ordering::Acquire)
                        || refresh_nc_snapshot(automation.as_ref())
                    {
                        break;
                    }
                }
            }
        }
        if eb_pending && eb_active {
            let _ = refresh_explorer_bar_snapshot(automation.as_ref());
        }
        if tb_pending && tb_active && !refresh_snapshot(automation.as_ref()) {
            for _ in 0..3 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if (!HOOK_ACTIVE.load(Ordering::Acquire)
                    && !APP_JUMPLIST_ACTIVE.load(Ordering::Acquire)
                    && !HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire))
                    || refresh_snapshot(automation.as_ref())
                {
                    break;
                }
            }
        }
    }

    drop(automation);
    if com_ok {
        unsafe { CoUninitialize() };
    }
}

fn process_hover_deadlines() -> Option<std::time::Duration> {
    if !HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire) {
        return None;
    }
    let now = unsafe { GetTickCount64() };
    let mut emit_show: Option<PendingHover> = None;
    let mut emit_hide = false;
    let mut soonest: Option<u64> = None;

    if let Ok(mut st) = hover_state_lock().lock() {
        if let Some(show_at) = st.show_at_ms {
            if now >= show_at {
                st.show_at_ms = None;
                if let Some(p) = st.pending.take() {
                    st.shown_id = Some(p.target.automation_id.clone());
                    st.hide_at_ms = None;
                    emit_show = Some(p);
                }
            } else {
                soonest = Some(show_at);
            }
        }
        if let Some(hide_at) = st.hide_at_ms {
            if now >= hide_at {
                st.hide_at_ms = None;
                st.shown_id = None;
                emit_hide = true;
            } else {
                soonest = Some(soonest.map_or(hide_at, |s| s.min(hide_at)));
            }
        }
    }

    if let Some(p) = emit_show {
        if !POPUP_OPEN.load(Ordering::Acquire) && !ctrl_bypass_active() {
            PREVIEW_SUPPRESS_FLYOUT.store(true, Ordering::Release);
            suppress_flyout_now();
            if let Some(tx) = EVENT_TX.get() {
                let _ = tx.try_send(TaskbarEvent::HoverPreview {
                    target: p.target,
                    button_rect: rect_tuple(p.button_rect),
                    taskbar_rect: rect_tuple(p.taskbar_rect),
                    edge: p.edge,
                });
            }
        }
    } else if emit_hide {
        clear_hover_and_restore_flyout(false);
    }

    soonest.map(|dl| std::time::Duration::from_millis(dl.saturating_sub(now).max(10)))
}

pub(super) fn find_notification_center_hwnd() -> Option<HWND> {
    let last = LAST_NC_HWND.load(Ordering::Acquire);
    if last != 0 {
        let hwnd = HWND(last as *mut _);
        if is_notification_center_hwnd(hwnd) {
            return Some(hwnd);
        }
    }
    let class = wide_null("Windows.UI.Core.CoreWindow");
    let title = wide_null("Notification Center");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr())) }
        && is_notification_center_hwnd(hwnd)
    {
        LAST_NC_HWND.store(hwnd.0 as isize, Ordering::Release);
        return Some(hwnd);
    }
    let mut found: Option<HWND> = None;
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if is_notification_center_hwnd(hwnd) {
            let slot = unsafe { &mut *(lparam.0 as *mut Option<HWND>) };
            *slot = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM((&raw mut found) as isize)) };
    if let Some(h) = found {
        LAST_NC_HWND.store(h.0 as isize, Ordering::Release);
    }
    found
}

pub(super) fn el_auto_id(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentAutomationId() }
        .map(|s| s.display().to_string())
        .unwrap_or_default()
}

pub(super) fn el_class_name(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentClassName() }
        .map(|s| s.display().to_string())
        .unwrap_or_default()
}

pub(super) fn el_name(el: &IUIAutomationElement) -> String {
    unsafe { el.CurrentName() }
        .map(|s| s.display().to_string())
        .unwrap_or_default()
}

pub(super) fn el_visible_rect(el: &IUIAutomationElement) -> Option<RECT> {
    if unsafe { el.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool()) {
        return None;
    }
    let r = unsafe { el.CurrentBoundingRectangle() }.ok()?;
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

pub(super) fn find_by_auto_id(
    uia: &IUIAutomation,
    parent: &IUIAutomationElement,
    id: &str,
) -> Option<IUIAutomationElement> {
    let cond = unsafe { uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))) }.ok()?;
    unsafe { parent.FindFirst(TreeScope_Descendants, &cond) }.ok()
}

pub(super) fn refresh_nc_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return true;
    };
    let Some(hwnd) = find_notification_center_hwnd() else {
        if let Ok(mut guard) = snapshot_lock().lock() {
            guard.nc = NotificationSnapshot::default();
        }
        return true;
    };
    let mut nc_rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut nc_rect) }.is_err() {
        return true;
    }
    let mut nc = NotificationSnapshot {
        updated_ms: unsafe { GetTickCount64() },
        hwnd: hwnd.0 as isize,
        rect: nc_rect,
        ..Default::default()
    };

    if let Ok(root) = unsafe { uia.ElementFromHandle(hwnd) } {
        if let Some(cal) = find_by_auto_id(uia, &root, "CalendarCenterGrid") {
            nc.calendar_rect = el_visible_rect(&cal);
        }
        if let Some(grid) = find_by_auto_id(uia, &root, "NotificationCenterGrid") {
            nc.grid_rect = el_visible_rect(&grid);
            if let Some(dnd) = find_by_auto_id(uia, &grid, "DoNotDisturbButton")
                && let Some(r) = el_visible_rect(&dnd)
            {
                nc.excluded.push(r);
            }
            if let Some(clear) = find_by_auto_id(uia, &grid, "ClearAllButton")
                && let Some(r) = el_visible_rect(&clear)
            {
                nc.excluded.push(r);
            }
            if let Some(list) = find_by_auto_id(uia, &grid, "MainListView")
                && let Ok(cond) = unsafe { uia.CreateTrueCondition() }
                && let Ok(group_arr) = unsafe { list.FindAll(TreeScope_Children, &cond) }
                && let Ok(group_len) = unsafe { group_arr.Length() }
            {
                for gi in 0..group_len {
                    let Ok(group_el) = (unsafe { group_arr.GetElement(gi) }) else {
                        continue;
                    };
                    if el_class_name(&group_el) != "ListViewHeaderItem" {
                        continue;
                    }
                    let Some(group_rect) = el_visible_rect(&group_el) else {
                        continue;
                    };
                    let mut group = NotificationGroupInfo {
                        rect: group_rect,
                        app_name: el_name(&group_el)
                            .strip_prefix("Notifications from ")
                            .unwrap_or("")
                            .to_owned(),
                        ..Default::default()
                    };
                    if let Ok(child_arr) = unsafe { group_el.FindAll(TreeScope_Children, &cond) }
                        && let Ok(child_len) = unsafe { child_arr.Length() }
                    {
                        for ci in 0..child_len {
                            let Ok(child_el) = (unsafe { child_arr.GetElement(ci) }) else {
                                continue;
                            };
                            let cls = el_class_name(&child_el);
                            let aid = el_auto_id(&child_el);
                            if aid == "Title" {
                                let title = el_name(&child_el);
                                if !title.trim().is_empty() {
                                    group.app_name = title;
                                }
                            } else if aid == "SettingsButton" {
                                if let Some(r) = el_visible_rect(&child_el) {
                                    group.header_settings_rect = Some(r);
                                    nc.excluded.push(r);
                                }
                            } else if aid == "DismissButton" {
                                if let Some(r) = el_visible_rect(&child_el) {
                                    nc.excluded.push(r);
                                }
                            } else if cls == "ListViewItem"
                                && let Some(item_rect) = el_visible_rect(&child_el)
                            {
                                let mut item = NotificationItemInfo {
                                    rect: item_rect,
                                    settings_rect: None,
                                };
                                if let Ok(sub_arr) =
                                    unsafe { child_el.FindAll(TreeScope_Descendants, &cond) }
                                    && let Ok(sub_len) = unsafe { sub_arr.Length() }
                                {
                                    for si in 0..sub_len {
                                        let Ok(sub_el) = (unsafe { sub_arr.GetElement(si) }) else {
                                            continue;
                                        };
                                        let sub_aid = el_auto_id(&sub_el);
                                        match sub_aid.as_str() {
                                            "SettingsButton" => {
                                                if let Some(r) = el_visible_rect(&sub_el) {
                                                    item.settings_rect = Some(r);
                                                    nc.excluded.push(r);
                                                }
                                            }
                                            "DismissButton"
                                            | "ExpandButton"
                                            | "SeeMoreLessButton" => {
                                                if let Some(r) = el_visible_rect(&sub_el) {
                                                    nc.excluded.push(r);
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                                group.items.push(item);
                            }
                        }
                    }
                    if !group.app_name.is_empty() {
                        nc.groups.push(group);
                    }
                }
            }
        }
    }

    let settled = nc.grid_rect.is_some_and(|g| {
        (g.right - g.left) >= 240 && g.left <= nc.rect.left + 40
    });
    if settled {
        if let Ok(mut guard) = snapshot_lock().lock() {
            guard.nc = nc;
        }
    }
    settled
}

pub(super) fn refresh_explorer_bar_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return false;
    };
    let mut cab_raw = LAST_CABINET_HWND.load(Ordering::Acquire);
    if cab_raw == 0 || window_class_name(HWND(cab_raw as *mut _)) != "CabinetWClass" {
        let fg = unsafe { GetForegroundWindow() };
        if !fg.is_invalid() && window_class_name(fg) == "CabinetWClass" {
            cab_raw = fg.0 as isize;
            LAST_CABINET_HWND.store(cab_raw, Ordering::Release);
        } else {
            let cls = wide_null("CabinetWClass");
            if let Ok(found) = unsafe { FindWindowW(PCWSTR(cls.as_ptr()), PCWSTR::null()) }
                && !found.is_invalid()
            {
                cab_raw = found.0 as isize;
                LAST_CABINET_HWND.store(cab_raw, Ordering::Release);
            } else {
                return false;
            }
        }
    }
    let cab_hwnd = HWND(cab_raw as *mut _);
    if !unsafe { IsWindowVisible(cab_hwnd) }.as_bool() {
        return false;
    }
    let bridge_cls = wide_null("Microsoft.UI.Content.DesktopChildSiteBridge");
    let Ok(bridge_hwnd) = (unsafe {
        FindWindowExW(
            Some(cab_hwnd),
            None,
            PCWSTR(bridge_cls.as_ptr()),
            PCWSTR::null(),
        )
    }) else {
        return false;
    };
    if bridge_hwnd.is_invalid() {
        return false;
    }
    let mut bridge_rect = RECT::default();
    if unsafe { GetWindowRect(bridge_hwnd, &raw mut bridge_rect) }.is_err() {
        return false;
    }

    let Ok(root) = (unsafe { uia.ElementFromHandle(bridge_hwnd) }) else {
        return false;
    };
    let Ok(cond) = (unsafe { uia.CreateTrueCondition() }) else {
        return false;
    };
    let Ok(arr) = (unsafe { root.FindAll(TreeScope_Descendants, &cond) }) else {
        return false;
    };
    let Ok(len) = (unsafe { arr.Length() }) else {
        return false;
    };

    let mut tabs = Vec::new();
    let mut bc_rect: Option<RECT> = None;
    let mut edit_rects = Vec::new();

    for i in 0..len {
        let Ok(el) = (unsafe { arr.GetElement(i) }) else {
            continue;
        };
        let Ok(ctrl) = (unsafe { el.CurrentControlType() }) else {
            continue;
        };
        if ctrl == UIA_TabItemControlTypeId {
            if let Some(rect) = el_visible_rect(&el) {
                let is_selected = unsafe {
                    el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                        UIA_SelectionItemPatternId,
                    )
                }
                .and_then(|p| unsafe { p.CurrentIsSelected() })
                .is_ok_and(|b| b.as_bool());
                tabs.push(ExplorerTabInfo { rect, is_selected });
            }
        } else if ctrl == UIA_EditControlTypeId {
            if let Some(rect) = el_visible_rect(&el) {
                edit_rects.push(rect);
            }
        } else if bc_rect.is_none()
            && let Ok(auto_id) = unsafe { el.CurrentAutomationId() }
            && auto_id.display().to_string() == "PART_BreadcrumbBar"
        {
            bc_rect = el_visible_rect(&el);
        }
    }

    tabs.sort_by_key(|t| t.rect.left);
    let (address_bar_rect, address_editing) = if let Some(bc) = bc_rect {
        let addr = edit_rects.into_iter().find(|r| rects_overlap(*r, bc)).or(Some(bc));
        (addr, false)
    } else {
        (None, true)
    };

    let now = unsafe { GetTickCount64() };
    let ready = !tabs.is_empty() || address_bar_rect.is_some();
    if let Ok(mut guard) = snapshot_lock().lock() {
        guard.explorer_bar = ExplorerBarSnapshot {
            updated_ms: now,
            cabinet_hwnd: cab_raw,
            bridge_hwnd: bridge_hwnd.0 as isize,
            bridge_rect,
            tabs,
            address_bar_rect,
            address_editing,
        };
    }
    ready
}

pub(super) fn has_taskbar_uia(tb: &TaskbarInfo) -> bool {
    tb.start_rect.is_some() || tb.clock_rect.is_some() || !tb.occupied.is_empty()
}

pub(super) fn find_taskbar_hwnds() -> Vec<HWND> {
    // Use FindWindowExW rather than EnumWindows: when Start, Power flyout, Search, or Quick
    // Settings opens, Windows promotes Shell_TrayWnd into band 6 where EnumWindows skips it.
    let mut hwnds = Vec::new();
    for cls in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let cls_w = wide_null(cls);
        let mut cur = HWND::default();
        while let Ok(next) = unsafe {
            FindWindowExW(
                None,
                (!cur.is_invalid()).then_some(cur),
                PCWSTR(cls_w.as_ptr()),
                PCWSTR::null(),
            )
        } {
            if next.is_invalid() {
                break;
            }
            cur = next;
            if unsafe { IsWindowVisible(next) }.as_bool() {
                hwnds.push(next);
            }
        }
    }
    hwnds
}

/// Merges a fresh taskbar UIA scan with the previous snapshot so elevated-band UIA blackouts
/// (Start menu / Power flyout / Search) never wipe cached taskbar rects.
/// Returns `(merged, all_fresh, usable)`.
pub(super) fn merge_taskbar_snapshots(
    previous: &[TaskbarInfo],
    scanned: Vec<TaskbarInfo>,
) -> (Vec<TaskbarInfo>, bool, bool) {
    if scanned.is_empty() {
        return (previous.to_vec(), false, false);
    }
    let mut all_fresh = true;
    let mut merged = Vec::with_capacity(scanned.len());
    for info in scanned {
        if has_taskbar_uia(&info) {
            merged.push(info);
        } else {
            all_fresh = false;
            if let Some(prev) = previous
                .iter()
                .find(|p| p.rect == info.rect && has_taskbar_uia(p))
            {
                merged.push(prev.clone());
            } else {
                merged.push(info);
            }
        }
    }
    let usable = merged.first().is_some_and(|tb| tb.start_rect.is_some())
        && merged[1..].iter().all(has_taskbar_uia);
    (merged, all_fresh && usable, usable)
}

pub(super) fn refresh_snapshot(automation: Option<&IUIAutomation>) -> bool {
    let Some(uia) = automation else {
        return false;
    };
    let hwnds = find_taskbar_hwnds();
    let Ok(cond) = (unsafe { uia.CreateTrueCondition() }) else {
        return false;
    };

    let mut scanned = Vec::with_capacity(hwnds.len());
    for hwnd in hwnds {
        let mut tb_rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut tb_rect) }.is_err() {
            continue;
        }
        let mut info = TaskbarInfo {
            rect: tb_rect,
            edge: monitor_edge_for_rect(tb_rect),
            ..Default::default()
        };

        if let Ok(root) = unsafe { uia.ElementFromHandle(hwnd) }
            && let Ok(arr) = unsafe { root.FindAll(TreeScope_Descendants, &cond) }
            && let Ok(len) = unsafe { arr.Length() }
        {
            for i in 0..len {
                let Ok(el) = (unsafe { arr.GetElement(i) }) else {
                    continue;
                };
                let Ok(ctrl) = (unsafe { el.CurrentControlType() }) else {
                    continue;
                };
                let interactive = ctrl == UIA_ButtonControlTypeId
                    || ctrl == UIA_EditControlTypeId
                    || ctrl == UIA_ComboBoxControlTypeId
                    || ctrl == UIA_MenuItemControlTypeId
                    || ctrl == UIA_SplitButtonControlTypeId
                    || ctrl == UIA_HyperlinkControlTypeId;
                if !interactive {
                    continue;
                }
                if unsafe { el.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool()) {
                    continue;
                }
                let Ok(rect) = (unsafe { el.CurrentBoundingRectangle() }) else {
                    continue;
                };
                if rect.right <= rect.left || rect.bottom <= rect.top {
                    continue;
                }
                if let Ok(auto_id) = unsafe { el.CurrentAutomationId() } {
                    let id_str = auto_id.display().to_string();
                    if id_str.starts_with("Window: 0x") || id_str.starts_with("Appid: ") {
                        let cls = unsafe { el.CurrentClassName() }
                            .map(|c| c.display().to_string())
                            .unwrap_or_default();
                        if cls == "Taskbar.TaskListButtonAutomationPeer" {
                            let name = unsafe { el.CurrentName() }
                                .map(|n| n.display().to_string())
                                .unwrap_or_default();
                            info.app_buttons.push(TaskbarAppButton {
                                rect,
                                automation_id: id_str,
                                display_name: name,
                            });
                        }
                    } else if info.start_rect.is_none() && id_str == "StartButton" {
                        info.start_rect = Some(rect);
                    } else if id_str == "SystemTrayIcon"
                        && let Ok(cls) = unsafe { el.CurrentClassName() }
                    {
                        match cls.display().to_string().as_str() {
                            "SystemTray.ShowDesktopButton" => info.show_desktop_rect = Some(rect),
                            "SystemTray.OmniButton" => {
                                let name = unsafe { el.CurrentName() }
                                    .map(|n| n.display().to_string().to_ascii_lowercase())
                                    .unwrap_or_default();
                                if !name.contains("volume") && !name.contains("network") {
                                    info.clock_rect = Some(rect);
                                }
                            }
                            "SystemTray.AccentButton" => info.network_rect = Some(rect),
                            "SystemTray.OmniButtonRight" => info.sound_rect = Some(rect),
                            _ => {}
                        }
                    }
                }
                info.occupied.push(rect);
            }
        }
        scanned.push(info);
    }

    let now = unsafe { GetTickCount64() };
    let mut usable = false;
    let mut all_fresh = false;
    if let Ok(mut guard) = snapshot_lock().lock() {
        let (merged, fresh, ok) = merge_taskbar_snapshots(&guard.taskbars, scanned);
        guard.taskbars = merged;
        if ok {
            guard.updated_ms = now;
        }
        all_fresh = fresh;
        usable = ok;
    }
    TB_REFRESH_NEEDED.store(!all_fresh, Ordering::Release);
    usable
}

