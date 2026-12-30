use super::*;

pub(super) fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(super) fn rect_contains(r: RECT, pt: POINT) -> bool {
    pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
}

pub(super) fn taskbar_edge(tb_rect: RECT, monitor_rect: RECT) -> TaskbarEdge {
    let tb_w = tb_rect.right - tb_rect.left;
    let tb_h = tb_rect.bottom - tb_rect.top;
    if tb_h > tb_w {
        let tb_cx = tb_rect.left + tb_w / 2;
        let mon_cx = monitor_rect.left + (monitor_rect.right - monitor_rect.left) / 2;
        if tb_cx < mon_cx {
            TaskbarEdge::Left
        } else {
            TaskbarEdge::Right
        }
    } else {
        let tb_cy = tb_rect.top + tb_h / 2;
        let mon_cy = monitor_rect.top + (monitor_rect.bottom - monitor_rect.top) / 2;
        if tb_cy < mon_cy {
            TaskbarEdge::Top
        } else {
            TaskbarEdge::Bottom
        }
    }
}

pub(super) fn monitor_edge_for_rect(tb_rect: RECT) -> TaskbarEdge {
    let monitor = unsafe { MonitorFromRect(&raw const tb_rect, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &raw mut mi) }.as_bool() {
        taskbar_edge(tb_rect, mi.rcMonitor)
    } else {
        TaskbarEdge::Bottom
    }
}

pub(super) fn anchor_for_edge(edge: TaskbarEdge, tb_rect: RECT, x: i32, y: i32) -> (i32, i32, u32) {
    match edge {
        TaskbarEdge::Bottom => (x, tb_rect.top - 6, TPM_ALIGN_BOTTOM),
        TaskbarEdge::Top => (x, tb_rect.bottom + 6, 0),
        TaskbarEdge::Left => (tb_rect.right + 6, y, 0),
        TaskbarEdge::Right => (tb_rect.left - 6, y, TPM_ALIGN_RIGHT),
    }
}

pub(super) fn window_class_name(hwnd: HWND) -> String {
    if hwnd.is_invalid() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())])
}

pub(super) fn is_shell_experience_host_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
    else {
        return false;
    };
    let mut buf = [0u16; 260];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &raw mut len,
        )
    }
    .is_ok();
    let _ = unsafe { CloseHandle(handle) };
    if !ok || len == 0 {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.rsplit('\\')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("ShellExperienceHost.exe"))
}

pub(super) fn is_notification_center_hwnd(hwnd: HWND) -> bool {
    if hwnd.is_invalid() || !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }
    if window_class_name(hwnd) != "Windows.UI.Core.CoreWindow" {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    if !is_shell_experience_host_pid(pid) {
        return false;
    }
    // Exclude small transient toast popups/other flyouts only when empty; NC fills most of display height.
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_err() {
        return false;
    }
    (rect.bottom - rect.top) >= 300 && (rect.right - rect.left) >= 250
}

pub(super) fn point_is_over_nc_hwnd(pt: POINT, expected_hwnd: isize) -> bool {
    if expected_hwnd == 0 {
        return false;
    }
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    let target = if root.is_invalid() { hit } else { root };
    target.0 as isize == expected_hwnd
}

unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread_id: u32,
    _event_time: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND || id_object != OBJID_WINDOW.0 {
        return;
    }
    let tb_active = HOOK_ACTIVE.load(Ordering::Acquire)
        || APP_JUMPLIST_ACTIVE.load(Ordering::Acquire)
        || HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire);
    let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
    let eb_active = EXPLORER_BAR_ACTIVE.load(Ordering::Acquire);
    if !tb_active && !nc_active && !eb_active {
        return;
    }
    let mut wake_uia = false;
    if tb_active && TB_REFRESH_NEEDED.load(Ordering::Acquire) {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        wake_uia = true;
    }
    if nc_active && is_notification_center_hwnd(hwnd) {
        LAST_NC_HWND.store(hwnd.0 as isize, Ordering::Release);
        NC_SETTLE_REFRESH.store(true, Ordering::Release);
        NC_REFRESH_PENDING.store(true, Ordering::Release);
        wake_uia = true;
    } else if eb_active && window_class_name(hwnd) == "CabinetWClass" {
        LAST_CABINET_HWND.store(hwnd.0 as isize, Ordering::Release);
        EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
        wake_uia = true;
    }
    if wake_uia && let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
}

unsafe extern "system" fn object_show_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread_id: u32,
    _event_time: u32,
) {
    let suppressing_preview = PREVIEW_SUPPRESS_FLYOUT.load(Ordering::Acquire)
        || (HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire)
            && !ctrl_bypass_active()
            && unsafe { GetTickCount64() } < PREVIEW_SUPPRESS_UNTIL_MS.load(Ordering::Acquire));
    if !SUPPRESS_THUMB_FLYOUT.load(Ordering::Acquire) && !suppressing_preview {
        return;
    }
    if event != windows::Win32::UI::WindowsAndMessaging::EVENT_OBJECT_SHOW
        || id_object != OBJID_WINDOW.0
    {
        return;
    }
    if is_taskbar_hover_flyout_hwnd(hwnd) {
        HIDDEN_THUMB_FLYOUT.store(hwnd.0 as isize, Ordering::Release);
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
            )
        };
    }
}

pub(super) fn point_is_over_taskbar_window(pt: POINT) -> bool {
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return false;
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    let target = if root.is_invalid() { hit } else { root };
    matches!(
        window_class_name(target).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

pub(super) fn ctrl_bypass_active() -> bool {
    (unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) }) < 0
}

pub(super) fn send_dummy_key() {
    // Unassigned VK 0xE8 keeps releasing Win from opening Start after swallowing Win+X.
    let make_key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xE8),
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        make_key(Default::default()),
        make_key(KEYEVENTF_KEYUP),
    ];
    let _ = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
}

unsafe extern "system" fn keyboard_ll_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam.0 != 0 {
        let tb_active = HOOK_ACTIVE.load(Ordering::Acquire);
        let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
        let global_dismiss = GLOBAL_DISMISS_ACTIVE.load(Ordering::Acquire);
        if tb_active || nc_active || global_dismiss {
            let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
            if (nc_active || global_dismiss) && kb.vkCode == 0x1B && POPUP_OPEN.load(Ordering::Acquire) {
                let msg = wparam.0 as u32;
                let key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                if key_down {
                    if global_dismiss {
                        if let Some(tx) = EVENT_TX.get() {
                            let _ = tx.try_send(TaskbarEvent::Dismiss);
                        }
                        return LRESULT(1);
                    }
                    let last_nc = LAST_NC_HWND.load(Ordering::Acquire);
                    let fg =
                        unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
                    if last_nc != 0 && fg.0 as isize == last_nc {
                        if let Some(tx) = EVENT_TX.get() {
                            let _ = tx.try_send(TaskbarEvent::Dismiss);
                        }
                        return LRESULT(1);
                    }
                }
            }
            if tb_active && kb.vkCode == 'X' as u32 {
                let msg = wparam.0 as u32;
                let key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
                if !key_down {
                    WINX_HELD.store(false, Ordering::Release);
                    if WINX_SWALLOW_UP.swap(false, Ordering::AcqRel) {
                        return LRESULT(1);
                    }
                } else if (kb.flags.0 & LLKHF_INJECTED.0) == 0 {
                    let win_down = (unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) }) < 0
                        || (unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) }) < 0;
                    let other_mod = (unsafe { GetAsyncKeyState(i32::from(VK_CONTROL.0)) }) < 0
                        || (unsafe { GetAsyncKeyState(i32::from(VK_MENU.0)) }) < 0
                        || (unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) }) < 0;
                    if win_down && !other_mod {
                        if WINX_HELD.swap(true, Ordering::AcqRel) {
                            return LRESULT(1);
                        }
                        WINX_SWALLOW_UP.store(true, Ordering::Release);
                        send_dummy_key();

                        let event = if POPUP_OPEN.load(Ordering::Acquire) {
                            TaskbarEvent::Dismiss
                        } else {
                            let (x, y, tpm_align) = winx_anchor_from_snapshot();
                            TaskbarEvent::Menu {
                                kind: TaskbarMenuKind::WinX,
                                x,
                                y,
                                tpm_align,
                                notification: None,
                                explorer_bar: None,
                                app_target: None,
                            }
                        };
                        if let Some(tx) = EVENT_TX.get() {
                            let _ = tx.try_send(event);
                        }
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn mouse_ll_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let tb_active = HOOK_ACTIVE.load(Ordering::Acquire)
        || APP_JUMPLIST_ACTIVE.load(Ordering::Acquire)
        || HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire);
    let hover_active = HOVER_PREVIEW_ACTIVE.load(Ordering::Acquire);
    let nc_active = NC_HOOK_ACTIVE.load(Ordering::Acquire);
    let eb_active = EXPLORER_BAR_ACTIVE.load(Ordering::Acquire);
    let global_dismiss = GLOBAL_DISMISS_ACTIVE.load(Ordering::Acquire);
    if code >= 0
        && lparam.0 != 0
        && (tb_active || nc_active || eb_active || global_dismiss)
    {
        let msg = wparam.0 as u32;
        let mouse = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let injected = (mouse.flags & LLMHF_INJECTED) != 0;

        if global_dismiss
            && POPUP_OPEN.load(Ordering::Acquire)
            && (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MBUTTONDOWN)
            && !point_is_over_own_process(mouse.pt)
            && let Some(tx) = EVENT_TX.get()
        {
            let _ = tx.try_send(TaskbarEvent::Dismiss);
        }

        if msg == WM_MOUSEMOVE {
            if hover_active {
                handle_hover_preview_move(mouse.pt);
            }
            if POPUP_OPEN.load(Ordering::Acquire)
                && SUPPRESS_THUMB_FLYOUT.load(Ordering::Acquire)
                && let Ok(mut open_btn) = open_app_btn_lock().try_lock()
                && let Some(open_rect) = *open_btn
                && let Ok(guard) = snapshot_lock().try_lock()
                && let Some(tb) = guard.taskbars.iter().find(|tb| rect_contains(tb.rect, mouse.pt))
            {
                let over_other_btn = tb
                    .app_buttons
                    .iter()
                    .any(|b| rect_contains(b.rect, mouse.pt) && b.rect != open_rect)
                    || tb.start_rect.is_some_and(|r| rect_contains(r, mouse.pt))
                    || tb.clock_rect.is_some_and(|r| rect_contains(r, mouse.pt))
                    || tb.network_rect.is_some_and(|r| rect_contains(r, mouse.pt))
                    || tb.sound_rect.is_some_and(|r| rect_contains(r, mouse.pt))
                    || tb
                        .show_desktop_rect
                        .is_some_and(|r| rect_contains(r, mouse.pt));
                if over_other_btn {
                    *open_btn = None;
                    if let Some(tx) = EVENT_TX.get() {
                        let _ = tx.try_send(TaskbarEvent::Dismiss);
                    }
                }
            }
            if let Ok(guard) = snapshot_lock().try_lock() {
                let over_tb =
                    tb_active && guard.taskbars.iter().any(|tb| rect_contains(tb.rect, mouse.pt));
                let was_over_tb = WAS_OVER_TASKBAR.swap(over_tb, Ordering::AcqRel);
                let over_nc =
                    nc_active && guard.nc.hwnd != 0 && rect_contains(guard.nc.rect, mouse.pt);
                let was_over_nc = WAS_OVER_NC.swap(over_nc, Ordering::AcqRel);
                let over_eb = eb_active
                    && guard.explorer_bar.bridge_hwnd != 0
                    && rect_contains(guard.explorer_bar.bridge_rect, mouse.pt);
                let was_over_eb = WAS_OVER_EXPLORER_BAR.swap(over_eb, Ordering::AcqRel);
                if over_tb || over_nc || over_eb {
                    let now = unsafe { GetTickCount64() };
                    let last = LAST_REFRESH_REQ_MS.load(Ordering::Relaxed);
                    if ((!was_over_tb && over_tb)
                        || (!was_over_nc && over_nc)
                        || (!was_over_eb && over_eb)
                        || now.saturating_sub(last) >= HOVER_REFRESH_THROTTLE_MS)
                        && LAST_REFRESH_REQ_MS
                            .compare_exchange(last, now, Ordering::AcqRel, Ordering::Relaxed)
                            .is_ok()
                        && let Some(tx) = UIA_WAKE_TX.get()
                    {
                        if over_tb {
                            TB_REFRESH_PENDING.store(true, Ordering::Release);
                        }
                        if over_nc {
                            NC_REFRESH_PENDING.store(true, Ordering::Release);
                        }
                        if over_eb {
                            EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
                        }
                        let _ = tx.try_send(());
                    }
                }
            }
        } else if nc_active && msg == WM_MOUSEWHEEL && WAS_OVER_NC.load(Ordering::Acquire) {
            if let Ok(mut guard) = snapshot_lock().try_lock() {
                guard.nc.groups.clear();
            }
            NC_REFRESH_PENDING.store(true, Ordering::Release);
            if let Some(tx) = UIA_WAKE_TX.get() {
                let _ = tx.try_send(());
            }
        } else if !injected && msg == WM_RBUTTONDOWN {
            if hover_active {
                clear_hover_and_restore_flyout(false);
            }
            if !ctrl_bypass_active()
                && let Some(click) = (tb_active.then(|| classify_taskbar_click(mouse.pt)).flatten())
                    .or_else(|| nc_active.then(|| classify_notification_click(mouse.pt)).flatten())
                    .or_else(|| eb_active.then(|| classify_explorer_bar_click(mouse.pt)).flatten())
            {
                if let Ok(mut pending) = pending_lock().try_lock() {
                    *pending = Some(click);
                }
                return LRESULT(1);
            }
        } else if !injected && msg == WM_RBUTTONUP {
            if let Ok(mut pending) = pending_lock().try_lock()
                && let Some(click) = pending.take()
            {
                if matches!(
                    click.kind,
                    TaskbarMenuKind::AppJumpList
                        | TaskbarMenuKind::WinX
                        | TaskbarMenuKind::Taskbar
                        | TaskbarMenuKind::Clock
                        | TaskbarMenuKind::Network
                        | TaskbarMenuKind::Sound
                        | TaskbarMenuKind::ShowDesktop
                ) {
                    if let Ok(mut open_btn) = open_app_btn_lock().try_lock() {
                        *open_btn = click.source_btn_rect;
                    }
                    hide_taskbar_hover_flyout();
                }
                let event = TaskbarEvent::Menu {
                    kind: click.kind,
                    x: click.x,
                    y: click.y,
                    tpm_align: click.tpm_align,
                    notification: click.notification,
                    explorer_bar: click.explorer_bar,
                    app_target: click.app_target,
                };
                if let Some(tx) = EVENT_TX.get() {
                    let _ = tx.try_send(event);
                }
                return LRESULT(1);
            }
        } else if !injected && (msg == WM_LBUTTONDOWN || msg == WM_MBUTTONDOWN) {
            if hover_active {
                let over_preview = preview_rect_lock()
                    .try_lock()
                    .ok()
                    .and_then(|g| *g)
                    .is_some_and(|r| rect_contains(r, mouse.pt));
                if !over_preview {
                    clear_hover_and_restore_flyout(false);
                }
            }
            if let Ok(mut pending) = pending_lock().try_lock() {
                *pending = None;
            }
            if nc_active {
                if POPUP_OPEN.load(Ordering::Acquire) {
                    let last_nc = LAST_NC_HWND.load(Ordering::Acquire);
                    if last_nc != 0 && point_is_over_nc_hwnd(mouse.pt, last_nc)
                        && let Some(tx) = EVENT_TX.get()
                    {
                        let _ = tx.try_send(TaskbarEvent::Dismiss);
                    }
                }
                let clicked_nc = snapshot_lock()
                    .try_lock()
                    .ok()
                    .is_some_and(|g| g.nc.hwnd != 0 && rect_contains(g.nc.rect, mouse.pt));
                if clicked_nc {
                    NC_SETTLE_REFRESH.store(true, Ordering::Release);
                    NC_REFRESH_PENDING.store(true, Ordering::Release);
                    if let Some(tx) = UIA_WAKE_TX.get() {
                        let _ = tx.try_send(());
                    }
                }
            }
            if eb_active {
                let clicked_eb = snapshot_lock().try_lock().ok().is_some_and(|g| {
                    g.explorer_bar.bridge_hwnd != 0
                        && rect_contains(g.explorer_bar.bridge_rect, mouse.pt)
                });
                if clicked_eb {
                    EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
                    if let Some(tx) = UIA_WAKE_TX.get() {
                        let _ = tx.try_send(());
                    }
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub(super) fn handle_hover_preview_move(pt: POINT) {
    let dragging = (unsafe {
        windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(i32::from(
            windows::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON.0,
        ))
    }) < 0;
    if dragging || ctrl_bypass_active() {
        clear_hover_and_restore_flyout(true);
        return;
    }
    if POPUP_OPEN.load(Ordering::Acquire) {
        clear_hover_and_restore_flyout(false);
        return;
    }

    let over_preview = preview_rect_lock()
        .try_lock()
        .ok()
        .and_then(|g| *g)
        .is_some_and(|r| rect_contains(r, pt));
    if over_preview {
        if let Ok(mut st) = hover_state_lock().try_lock() {
            st.hide_at_ms = None;
        }
        return;
    }

    let hit_btn = snapshot_lock().try_lock().ok().and_then(|guard| {
        let tb = guard.taskbars.iter().find(|tb| rect_contains(tb.rect, pt))?;
        let btn = tb
            .app_buttons
            .iter()
            .find(|b| rect_contains(b.rect, pt) && b.automation_id.starts_with("Window: 0x"))?;
        Some(PendingHover {
            target: AppJumpListTarget {
                automation_id: btn.automation_id.clone(),
                display_name: btn.display_name.clone(),
            },
            button_rect: btn.rect,
            taskbar_rect: tb.rect,
            edge: tb.edge,
        })
    });

    let now = unsafe { GetTickCount64() };
    let mut wake = false;
    if let Some(hit) = hit_btn {
        // Keep native Windows flyout suppressed immediately while hovering a running button.
        PREVIEW_SUPPRESS_FLYOUT.store(true, Ordering::Release);
        PREVIEW_SUPPRESS_UNTIL_MS.store(
            unsafe { GetTickCount64() }.saturating_add(1200),
            Ordering::Release,
        );
        suppress_flyout_now();

        let is_visible = PREVIEW_VISIBLE.load(Ordering::Acquire);
        if let Ok(mut st) = hover_state_lock().try_lock() {
            st.hide_at_ms = None;
            let same_shown = st.shown_id.as_deref() == Some(hit.target.automation_id.as_str());
            let same_pending = st
                .pending
                .as_ref()
                .is_some_and(|p| p.target.automation_id == hit.target.automation_id);
            if is_visible && same_shown {
                st.show_at_ms = None;
            } else if is_visible && !same_shown {
                // Instant switch when moving between running taskbar buttons while preview is open.
                st.pending = Some(hit);
                st.show_at_ms = Some(now);
                wake = true;
            } else if !same_pending {
                let delay = HOVER_PREVIEW_DELAY_MS.load(Ordering::Acquire);
                st.pending = Some(hit);
                st.show_at_ms = Some(now + delay);
                wake = true;
            }
        }
    } else if let Ok(mut st) = hover_state_lock().try_lock() {
        st.pending = None;
        st.show_at_ms = None;
        if PREVIEW_VISIBLE.load(Ordering::Acquire) {
            if st.hide_at_ms.is_none() {
                st.hide_at_ms = Some(now + PREVIEW_HIDE_GRACE_MS);
                wake = true;
            }
        } else if PREVIEW_SUPPRESS_FLYOUT.swap(false, Ordering::AcqRel) {
            PREVIEW_SUPPRESS_UNTIL_MS.store(now.saturating_add(1200), Ordering::Release);
            HIDDEN_THUMB_FLYOUT.store(0, Ordering::Release);
        }
    }
    if wake && let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
}

pub(super) fn classify_taskbar_click(pt: POINT) -> Option<PendingClick> {
    let now = unsafe { GetTickCount64() };
    let (matched, empty_snapshot, stale) = {
        let guard = snapshot_lock().try_lock().ok()?;
        if guard.taskbars.is_empty() {
            (None, true, true)
        } else {
            let Some(tb) = guard.taskbars.iter().find(|tb| rect_contains(tb.rect, pt)) else {
                return None;
            };
            let stale = now.saturating_sub(guard.updated_ms) > SNAPSHOT_MAX_AGE_MS;
            let has_uia = has_taskbar_uia(tb);
            let hit = if let Some(start) = tb.start_rect
                && rect_contains(start, pt)
            {
                HOOK_ACTIVE.load(Ordering::Acquire).then(|| {
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, start.left, start.top);
                    PendingClick {
                        kind: TaskbarMenuKind::WinX,
                        x,
                        y,
                        tpm_align,
                        notification: None,
                        explorer_bar: None,
                        app_target: None,
                    source_btn_rect: None,
                    }
                })
            } else if let Some(btn) = tb.app_buttons.iter().find(|b| rect_contains(b.rect, pt)) {
                APP_JUMPLIST_ACTIVE.load(Ordering::Acquire).then(|| {
                    let cx_btn = (btn.rect.left + btn.rect.right) / 2;
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, cx_btn, btn.rect.top);
                    PendingClick {
                        kind: TaskbarMenuKind::AppJumpList,
                        x,
                        y,
                        tpm_align: tpm_align | lynxmenu_protocol::TPM_ALIGN_CENTER,
                        notification: None,
                        explorer_bar: None,
                        app_target: Some(AppJumpListTarget {
                            automation_id: btn.automation_id.clone(),
                            display_name: btn.display_name.clone(),
                        }),
                        source_btn_rect: Some(btn.rect),
                    }
                })
            } else if let Some(sd) = tb.show_desktop_rect
                && rect_contains(sd, pt)
            {
                HOOK_ACTIVE.load(Ordering::Acquire).then(|| {
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                    PendingClick {
                        kind: TaskbarMenuKind::ShowDesktop,
                        x,
                        y,
                        tpm_align,
                        notification: None,
                        explorer_bar: None,
                        app_target: None,
                    source_btn_rect: None,
                    }
                })
            } else if has_uia
                && let Some(clock) = tb.clock_rect
                && rect_contains(clock, pt)
            {
                HOOK_ACTIVE.load(Ordering::Acquire).then(|| {
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                    PendingClick {
                        kind: TaskbarMenuKind::Clock,
                        x,
                        y,
                        tpm_align,
                        notification: None,
                        explorer_bar: None,
                        app_target: None,
                    source_btn_rect: None,
                    }
                })
            } else if has_uia
                && let Some(net) = tb.network_rect
                && rect_contains(net, pt)
            {
                HOOK_ACTIVE.load(Ordering::Acquire).then(|| {
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                    PendingClick {
                        kind: TaskbarMenuKind::Network,
                        x,
                        y,
                        tpm_align,
                        notification: None,
                        explorer_bar: None,
                        app_target: None,
                    source_btn_rect: None,
                    }
                })
            } else if has_uia
                && let Some(sound) = tb.sound_rect
                && rect_contains(sound, pt)
            {
                HOOK_ACTIVE.load(Ordering::Acquire).then(|| {
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                    PendingClick {
                        kind: TaskbarMenuKind::Sound,
                        x,
                        y,
                        tpm_align,
                        notification: None,
                        explorer_bar: None,
                        app_target: None,
                    source_btn_rect: None,
                    }
                })
            } else if has_uia && !tb.occupied.iter().any(|r| rect_contains(*r, pt)) {
                HOOK_ACTIVE.load(Ordering::Acquire).then(|| {
                    let (x, y, tpm_align) = anchor_for_edge(tb.edge, tb.rect, pt.x, pt.y);
                    PendingClick {
                        kind: TaskbarMenuKind::Taskbar,
                        x,
                        y,
                        tpm_align,
                        notification: None,
                        explorer_bar: None,
                        app_target: None,
                    source_btn_rect: None,
                    }
                })
            } else {
                None
            };
            (hit, false, stale)
        }
    };
    if matched.is_some() && point_is_over_taskbar_window(pt) {
        if stale {
            TB_REFRESH_PENDING.store(true, Ordering::Release);
            if let Some(tx) = UIA_WAKE_TX.get() {
                let _ = tx.try_send(());
            }
        }
        return matched;
    }
    if !empty_snapshot || point_is_over_taskbar_window(pt) {
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    }
    None
}

pub(super) fn rect_tuple(r: RECT) -> (i32, i32, i32, i32) {
    (r.left, r.top, r.right, r.bottom)
}

pub(super) fn hit_test_notification(nc: &NotificationSnapshot, pt: POINT) -> Option<(TaskbarMenuKind, Option<NotificationTarget>)> {
    if !rect_contains(nc.rect, pt) {
        return None;
    }
    if nc.calendar_rect.is_some_and(|r| rect_contains(r, pt)) {
        return None;
    }
    if nc.excluded.iter().any(|r| rect_contains(*r, pt)) {
        return None;
    }
    for group in &nc.groups {
        for item in &group.items {
            if rect_contains(item.rect, pt) {
                return Some((
                    TaskbarMenuKind::NotificationItem,
                    Some(NotificationTarget {
                        app_name: group.app_name.clone(),
                        nc_hwnd: nc.hwnd,
                        settings_rect: item.settings_rect.or(group.header_settings_rect).map(rect_tuple),
                        is_group_header: false,
                    }),
                ));
            }
        }
        if rect_contains(group.rect, pt) {
            return Some((
                TaskbarMenuKind::NotificationGroup,
                Some(NotificationTarget {
                    app_name: group.app_name.clone(),
                    nc_hwnd: nc.hwnd,
                    settings_rect: group.header_settings_rect.map(rect_tuple),
                    is_group_header: true,
                }),
            ));
        }
    }
    if nc.grid_rect.is_some_and(|r| rect_contains(r, pt)) {
        return Some((TaskbarMenuKind::NotificationCenter, None));
    }
    None
}

pub(super) fn classify_notification_click(pt: POINT) -> Option<PendingClick> {
    let now = unsafe { GetTickCount64() };
    let (hwnd, hit) = {
        let guard = snapshot_lock().try_lock().ok()?;
        let nc = &guard.nc;
        if nc.hwnd == 0 || now.saturating_sub(nc.updated_ms) > NC_SNAPSHOT_MAX_AGE_MS {
            (0, None)
        } else {
            (nc.hwnd, hit_test_notification(nc, pt))
        }
    };
    if let Some((kind, notification)) = hit
        && point_is_over_nc_hwnd(pt, hwnd)
    {
        // Notification Center lives in Windows band ZBID_IMMERSIVE_MCHROME (4), above normal
        // desktop TOPMOST windows (band 1), so anchor immediately left of NC to prevent clipping.
        let nc_left = snapshot_lock()
            .try_lock()
            .ok()
            .map_or(pt.x, |g| g.nc.rect.left);
        let anchor_x = (nc_left - 8).max(0);
        return Some(PendingClick {
            kind,
            x: anchor_x,
            y: pt.y,
            tpm_align: TPM_ALIGN_RIGHT,
            notification,
            explorer_bar: None,
            app_target: None,
            source_btn_rect: None,
        });
    }
    let hit_hwnd = unsafe { WindowFromPoint(pt) };
    let root = unsafe { GetAncestor(hit_hwnd, GA_ROOT) };
    let target = if root.is_invalid() { hit_hwnd } else { root };
    if is_notification_center_hwnd(target) {
        LAST_NC_HWND.store(target.0 as isize, Ordering::Release);
        NC_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
    }
    None
}

pub(super) fn rects_overlap(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

pub(super) fn hit_test_explorer_bar(
    eb: &ExplorerBarSnapshot,
    pt: POINT,
) -> Option<(TaskbarMenuKind, ExplorerBarTarget)> {
    if eb.cabinet_hwnd == 0 || !rect_contains(eb.bridge_rect, pt) {
        return None;
    }
    let tab_count = eb.tabs.len();
    for (idx, tab) in eb.tabs.iter().enumerate() {
        if rect_contains(tab.rect, pt) {
            return Some((
                TaskbarMenuKind::ExplorerTab,
                ExplorerBarTarget {
                    cabinet_hwnd: eb.cabinet_hwnd,
                    tab_index: idx,
                    tab_count,
                    tab_selected: tab.is_selected,
                },
            ));
        }
    }
    if !eb.address_editing
        && let Some(addr) = eb.address_bar_rect
        && rect_contains(addr, pt)
    {
        return Some((
            TaskbarMenuKind::ExplorerAddressBar,
            ExplorerBarTarget {
                cabinet_hwnd: eb.cabinet_hwnd,
                tab_index: 0,
                tab_count,
                tab_selected: false,
            },
        ));
    }
    None
}

pub(super) fn classify_explorer_bar_click(pt: POINT) -> Option<PendingClick> {
    let hit = unsafe { WindowFromPoint(pt) };
    if hit.is_invalid() {
        return None;
    }
    if window_class_name(hit) != "Microsoft.UI.Content.DesktopChildSiteBridge" {
        return None;
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    if root.is_invalid() || window_class_name(root) != "CabinetWClass" {
        return None;
    }
    let cab_hwnd = root.0 as isize;
    LAST_CABINET_HWND.store(cab_hwnd, Ordering::Release);

    let now = unsafe { GetTickCount64() };
    let matched = {
        let guard = snapshot_lock().try_lock().ok()?;
        let eb = &guard.explorer_bar;
        if eb.cabinet_hwnd == cab_hwnd
            && now.saturating_sub(eb.updated_ms) <= EXPLORER_BAR_SNAPSHOT_MAX_AGE_MS
        {
            hit_test_explorer_bar(eb, pt)
        } else {
            None
        }
    };
    if let Some((kind, target)) = matched {
        return Some(PendingClick {
            kind,
            x: pt.x,
            y: pt.y,
            tpm_align: 0,
            notification: None,
            explorer_bar: Some(target),
            app_target: None,
            source_btn_rect: None,
        });
    }
    EXPLORER_BAR_REFRESH_PENDING.store(true, Ordering::Release);
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
    None
}

pub(super) fn is_taskbar_centered() -> bool {
    let subkey = wide_null("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
    let value = wide_null("TaskbarAl");
    let mut data: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&raw mut size),
        )
    };
    status.0 != 0 || data != 0
}

pub(super) fn fallback_winx_anchor(edge: TaskbarEdge, tb_rect: RECT) -> (i32, i32, u32) {
    let centered = is_taskbar_centered();
    let x = if centered {
        (tb_rect.left + tb_rect.right) / 2 - 140
    } else {
        tb_rect.left + 12
    };
    let y = if centered {
        (tb_rect.top + tb_rect.bottom) / 2 - 140
    } else {
        tb_rect.top + 12
    };
    anchor_for_edge(edge, tb_rect, x, y)
}

pub(super) fn winx_anchor_from_snapshot() -> (i32, i32, u32) {
    if let Ok(guard) = snapshot_lock().try_lock()
        && let Some(tb) = guard.taskbars.first()
    {
        if let Some(start) = tb.start_rect {
            return anchor_for_edge(tb.edge, tb.rect, start.left, start.top);
        }
        TB_REFRESH_PENDING.store(true, Ordering::Release);
        if let Some(tx) = UIA_WAKE_TX.get() {
            let _ = tx.try_send(());
        }
        return fallback_winx_anchor(tb.edge, tb.rect);
    }
    TB_REFRESH_PENDING.store(true, Ordering::Release);
    if let Some(tx) = UIA_WAKE_TX.get() {
        let _ = tx.try_send(());
    }
    let class = wide_null("Shell_TrayWnd");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) }
        && !hwnd.is_invalid()
    {
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &raw mut rect) }.is_ok() {
            return fallback_winx_anchor(monitor_edge_for_rect(rect), rect);
        }
    }
    (12, 1000, TPM_ALIGN_BOTTOM)
}

pub(super) fn input_hook_loop() {
    let hmod = unsafe { GetModuleHandleW(None) }.ok().map(Into::into);
    let kb_hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_ll_proc), hmod, 0) }.ok();
    let ms_hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_ll_proc), hmod, 0) }.ok();
    let fg_hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(foreground_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    let show_hook = unsafe {
        SetWinEventHook(
            windows::Win32::UI::WindowsAndMessaging::EVENT_OBJECT_SHOW,
            windows::Win32::UI::WindowsAndMessaging::EVENT_OBJECT_SHOW,
            None,
            Some(object_show_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };

    let mut msg = Default::default();
    while unsafe { GetMessageW(&raw mut msg, None, 0, 0) }.as_bool() {
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }

    if !show_hook.is_invalid() {
        let _ = unsafe { UnhookWinEvent(show_hook) };
    }
    if !fg_hook.is_invalid() {
        let _ = unsafe { UnhookWinEvent(fg_hook) };
    }
    if let Some(h) = kb_hook {
        let _ = unsafe { UnhookWindowsHookEx(h) };
    }
    if let Some(h) = ms_hook {
        let _ = unsafe { UnhookWindowsHookEx(h) };
    }
}

