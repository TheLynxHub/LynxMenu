use super::*;

impl LynxMenuApp {
    pub(super) fn handle_tray_event(&mut self, event: tray::TrayEvent, cx: &mut Context<Self>) {
        match event {
            tray::TrayEvent::ShowWindow => {
                self.window_visible = true;
                self.diagnostics = registry::collect_diagnostics();
                self.sync_blocked_extension_rows();
                self.sync_profiling_state();
                cx.notify();
                show_main_window(self.main_window, self.main_hwnd_raw, cx)
            }
            tray::TrayEvent::OpenMenu { x, y } => self.open_tray_menu(x, y, cx),
        }
    }

    pub(super) fn open_tray_menu(&mut self, x: i32, y: i32, cx: &mut Context<Self>) {
        const ID_SHOW: u32 = 1;
        const ID_TOGGLE: u32 = 2;
        const ID_RESTART: u32 = 3;
        const ID_CHECK_UPDATES: u32 = 4;
        const ID_UPDATE_AVAILABLE: u32 = 5;
        const ID_EXIT: u32 = 6;

        let Some(handle) = self.popup_window.clone() else {
            return;
        };

        let s = self.language.strings();
        let status = tray::status_label(self.installed, self.enabled);
        let toggle_label = if !self.installed {
            s.tray_ctx_not_installed
        } else if self.enabled {
            s.tray_disable_ctx
        } else {
            s.tray_enable_ctx
        };

        let item = |id: u32, label: String, disabled: bool| MenuEntry::Item {
            id,
            label,
            shortcut: None,
            disabled,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        };

        let ready_ver = self
            .update_state
            .ready_info()
            .filter(|info| {
                self.config.skipped_update_version.as_deref() != Some(info.version.as_str())
            })
            .map(|info| info.version.clone());
        let available_ver = self
            .update_state
            .available_info()
            .filter(|info| {
                self.config.skipped_update_version.as_deref() != Some(info.version.as_str())
            })
            .map(|info| info.version.clone());

        let mut items = vec![
            item(0, format!("LynxMenu v{}", env!("CARGO_PKG_VERSION")), true),
            item(0, self.language.fmt_status_line(status), true),
            MenuEntry::Separator,
        ];
        if let Some(ver) = ready_ver {
            items.push(item(
                ID_UPDATE_AVAILABLE,
                format!("{} (v{ver}) — {}", s.tray_update_ready, s.update_install_now_btn),
                false,
            ));
        } else if let Some(ver) = available_ver {
            items.push(item(
                ID_UPDATE_AVAILABLE,
                format!("{} (v{ver})", s.tray_update_available),
                false,
            ));
        }
        items.extend([
            item(ID_SHOW, s.tray_show.into(), false),
            item(ID_TOGGLE, toggle_label.into(), !self.installed),
            item(ID_RESTART, s.tray_restart_explorer.into(), false),
            item(ID_CHECK_UPDATES, s.tray_check_updates.into(), false),
            MenuEntry::Separator,
            item(ID_EXIT, s.tray_exit.into(), false),
        ]);

        let request = MenuRequest {
            x,
            y,
            top_actions: Vec::new(),
            items,
            is_shell_menu: false,
            tpm_align: TPM_ALIGN_BOTTOM,
            preserve_focus: false,
            owner_hwnd: 0,
        };

        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, 0, "lynx_tray", request, None, ui_reply_tx, cx);

        cx.spawn(async move |this, cx| {
            let selected = cx
                .background_executor()
                .spawn(async move { ui_reply_rx.recv().unwrap_or(0) })
                .await;
            let _ = this.update(cx, |app, cx| match selected {
                ID_SHOW => {
                    app.window_visible = true;
                    app.diagnostics = registry::collect_diagnostics();
                    app.sync_blocked_extension_rows();
                    app.sync_profiling_state();
                    cx.notify();
                    show_main_window(app.main_window, app.main_hwnd_raw, cx);
                }
                ID_TOGGLE if app.installed => app.toggle_enabled(!app.enabled, cx),
                ID_RESTART => app.restart_explorer(None, cx),
                ID_UPDATE_AVAILABLE => {
                    if app.update_state.ready_info().is_some() {
                        app.install_ready_update(cx);
                    } else {
                        app.window_visible = true;
                        if app.active_page != ui::AppPage::Updates {
                            app.dismiss_active_new_items();
                        }
                        app.active_page = ui::AppPage::Updates;
                        app.sync_profiling_state();
                        cx.notify();
                        show_main_window(app.main_window, app.main_hwnd_raw, cx);
                    }
                }
                ID_CHECK_UPDATES => {
                    app.window_visible = true;
                    if app.active_page != ui::AppPage::Updates {
                        app.dismiss_active_new_items();
                    }
                    app.active_page = ui::AppPage::Updates;
                    app.sync_profiling_state();
                    show_main_window(app.main_window, app.main_hwnd_raw, cx);
                    app.check_for_updates(true, cx);
                }
                ID_EXIT => app.quit_app(cx),
                _ => {}
            });
        })
        .detach();
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_instant_menu(
        &mut self,
        seq: u64,
        x: i32,
        y: i32,
        defview_hwnd: isize,
        top_hwnd: isize,
        source_hwnd: isize,
        lparam: isize,
        is_desktop: bool,
        extended: bool,
        cx: &mut Context<Self>,
    ) {
        let backend = Arc::clone(&self.shell_backend);
        let backend_exec = Arc::clone(&backend);
        let weak = cx.weak_entity();
        cx.spawn(async move |_this, cx| {
            let resolved = cx
                .background_executor()
                .spawn(async move {
                    backend.resolve_target(defview_hwnd, top_hwnd, source_hwnd, lparam, is_desktop)
                })
                .await;

            let Some((target, can_paste)) = resolved else {
                // Virtual folder / special Desktop icon (Recycle Bin, This PC, etc.):
                // replay WM_CONTEXTMENU into Explorer's classic TrackPopupMenuEx fallback.
                shell_menu::post_fallback_context_menu(defview_hwnd, source_hwnd, lparam);
                return;
            };

            let menu = shell_menu::build_instant_menu(&target, can_paste);
            shell_menu::begin_folder_size_session(seq, &target);
            let cached_labels = menu.cached_labels;
            let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);

            let mut started_ok = false;
            let _ = weak.update(cx, |app, cx| {
                let Some(handle) = app.popup_window.clone() else {
                    return;
                };
                let menu_context = menu_context_for_target(&target);
                app.shell_backend
                    .load_shell_extensions(seq, target.clone(), can_paste, extended);
                popup_menu::show_menu_popup(
                    &handle,
                    seq,
                    menu_context,
                    MenuRequest {
                        x,
                        y,
                        top_actions: menu.top_actions,
                        items: menu.items,
                        is_shell_menu: false,
                        tpm_align: 0,
                        preserve_focus: false,
                        owner_hwnd: if target.top_hwnd != 0 {
                            target.top_hwnd
                        } else {
                            target.defview_hwnd
                        },
                    },
                    None,
                    ui_reply_tx,
                    cx,
                );
                started_ok = true;
            });

            if !started_ok {
                return;
            }
            if shell_menu::is_folder_size_inline_enabled()
                && shell_menu::has_folder_size_session(seq)
            {
                let weak_scan = weak.clone();
                cx.update(|cx| Self::spawn_folder_size_scan(seq, None, weak_scan, cx));
            }

            // Execute immediately on the background thread once the user clicks, avoiding
            // an extra GPUI main-thread round-trip before dispatching the shell action.
            enum InstantFollowUp {
                ChangeExt(shell_menu::ExplorerTarget),
                GoToAddCurrent(std::path::PathBuf),
                GoToPinToggle(std::path::PathBuf),
                GoToManage,
            }
            let follow_up = cx
                .background_executor()
                .spawn(async move {
                    let selected = ui_reply_rx.recv().unwrap_or(0);
                    if selected == shell_menu::CMD_CHANGE_EXT {
                        backend_exec.release_extensions(seq);
                        return Some(InstantFollowUp::ChangeExt(target));
                    }
                    if selected == shell_menu::CMD_GOTO_ADD_CURRENT {
                        backend_exec.release_extensions(seq);
                        return Some(InstantFollowUp::GoToAddCurrent(target.folder));
                    }
                    if selected == shell_menu::CMD_GOTO_PIN_TOGGLE {
                        backend_exec.release_extensions(seq);
                        return target
                            .selected
                            .first()
                            .cloned()
                            .map(InstantFollowUp::GoToPinToggle);
                    }
                    if selected == shell_menu::CMD_GOTO_MANAGE {
                        backend_exec.release_extensions(seq);
                        return Some(InstantFollowUp::GoToManage);
                    }
                    shell_menu::execute_action(
                        selected,
                        seq,
                        &target,
                        &cached_labels,
                        &backend_exec,
                    );
                    None
                })
                .await;
            if let Some(action) = follow_up {
                match action {
                    InstantFollowUp::ChangeExt(target) => {
                        cx.update(|cx| ext_prompt::open(target, x, y, cx));
                    }
                    InstantFollowUp::GoToAddCurrent(folder) => {
                        let _ = weak.update(cx, |app, cx| {
                            app.add_or_toggle_go_to_path(&folder, false, cx);
                        });
                    }
                    InstantFollowUp::GoToPinToggle(path) => {
                        let _ = weak.update(cx, |app, cx| {
                            app.add_or_toggle_go_to_path(&path, true, cx);
                        });
                    }
                    InstantFollowUp::GoToManage => {
                        let target_win = weak
                            .update(cx, |app, cx| {
                                app.reveal_go_to_settings(cx);
                                (app.main_window, app.main_hwnd_raw)
                            })
                            .ok();
                        if let Some((win, hwnd)) = target_win {
                            cx.update(|cx| show_main_window(win, hwnd, cx));
                        }
                    }
                }
            }
        })
        .detach();
    }

    pub(super) fn handle_pre_show(&mut self, _seq: u64, _x: i32, _y: i32, _cx: &mut Context<Self>) {
        // Explorer invokes DllGetClassObject on left-clicks and selection updates for its command
        // bar; ignore speculative PreShow so the loading skeleton never flashes without a right-click.
    }

    pub(super) fn handle_show_menu(
        &mut self,
        seq: u64,
        request: MenuRequest,
        pipe_reply: mpsc::SyncSender<u32>,
        cx: &mut Context<Self>,
    ) {
        let Some(handle) = self.popup_window.clone() else {
            let _ = pipe_reply.send(0);
            return;
        };

        let menu_context = menu_context_for_request(&request);
        let (request, classic_items) = if request.is_shell_menu {
            shell_menu::organize_classic_shell_menu(request)
        } else {
            (request, None)
        };
        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(
            &handle,
            seq,
            menu_context,
            request,
            classic_items,
            ui_reply_tx,
            cx,
        );

        cx.spawn(async move |this, cx| {
            let open_manage = cx
                .background_executor()
                .spawn(async move {
                    let selected = ui_reply_rx.recv().unwrap_or(0);
                    if selected == shell_menu::CMD_GOTO_MANAGE {
                        let _ = pipe_reply.send(0);
                        return true;
                    }
                    if shell_menu::is_go_to_cmd(selected) {
                        let _ = pipe_reply.send(0);
                        shell_menu::execute_go_to_command(selected, None);
                        return false;
                    }
                    let _ = pipe_reply.send(selected);
                    false
                })
                .await;
            if open_manage {
                let target_win = this
                    .update(cx, |app, cx| {
                        app.reveal_go_to_settings(cx);
                        (app.main_window, app.main_hwnd_raw)
                    })
                    .ok();
                if let Some((win, hwnd)) = target_win {
                    cx.update(|cx| show_main_window(win, hwnd, cx));
                }
            }
        })
        .detach();
    }

    pub(super) fn handle_taskbar_event(&mut self, event: taskbar_menu::TaskbarEvent, cx: &mut Context<Self>) {
        let (handle, kind, notification, explorer_bar, request) = match event {
            taskbar_menu::TaskbarEvent::Dismiss => {
                if let Some(handle) = self.popup_window.as_ref() {
                    popup_menu::dismiss_popup(handle, cx);
                }
                return;
            }
            taskbar_menu::TaskbarEvent::HidePreview => {
                if let Some(preview) = self.preview_window.as_ref() {
                    taskbar_preview::hide(preview, cx);
                }
                return;
            }
            taskbar_menu::TaskbarEvent::HoverPreview {
                target,
                button_rect,
                taskbar_rect,
                edge,
            } => {
                if let Some(preview) = self.preview_window.as_ref() {
                    taskbar_preview::show_for_target(
                        preview,
                        target,
                        button_rect,
                        taskbar_rect,
                        edge,
                        self.taskbar_preview_media,
                        cx,
                    );
                }
                return;
            }
            taskbar_menu::TaskbarEvent::Menu {
                kind,
                x,
                y,
                tpm_align,
                notification,
                explorer_bar,
                app_target,
            } => {
                if let Some(preview) = self.preview_window.as_ref() {
                    taskbar_preview::hide(preview, cx);
                }
                let Some(handle) = self.popup_window.clone() else {
                    return;
                };
                if kind == taskbar_menu::TaskbarMenuKind::AppJumpList {
                    let Some(target) = app_target else {
                        return;
                    };
                    let handle_bg = handle.clone();
                    cx.spawn(async move |_this, cx| {
                        let req = cx
                            .background_executor()
                            .spawn(async move {
                                taskbar_menu::build_app_jumplist_request(&target, x, y, tpm_align)
                            })
                            .await;
                        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
                        let _ = cx.update(|cx| {
                            popup_menu::show_menu_popup(
                                &handle_bg,
                                0,
                                "taskbar_app",
                                req,
                                None,
                                ui_reply_tx,
                                cx,
                            );
                        });
                        cx.background_executor()
                            .spawn(async move {
                                let selected = ui_reply_rx.recv().unwrap_or(0);
                                taskbar_menu::execute_menu_command(kind, selected, None, None);
                            })
                            .await;
                    })
                    .detach();
                    return;
                }
                let req = taskbar_menu::build_menu_request(
                    kind,
                    x,
                    y,
                    tpm_align,
                    notification.as_ref(),
                    explorer_bar.as_ref(),
                );
                (handle, kind, notification, explorer_bar, req)
            }
        };

        let menu_context = match kind {
            taskbar_menu::TaskbarMenuKind::WinX => "winx",
            taskbar_menu::TaskbarMenuKind::Taskbar => "taskbar",
            taskbar_menu::TaskbarMenuKind::Clock => "taskbar_clock",
            taskbar_menu::TaskbarMenuKind::Network => "taskbar_network",
            taskbar_menu::TaskbarMenuKind::Sound => "taskbar_sound",
            taskbar_menu::TaskbarMenuKind::ShowDesktop => "taskbar_show_desktop",
            taskbar_menu::TaskbarMenuKind::NotificationItem => "notification_item",
            taskbar_menu::TaskbarMenuKind::NotificationGroup => "notification_group",
            taskbar_menu::TaskbarMenuKind::NotificationCenter => "notification_center",
            taskbar_menu::TaskbarMenuKind::ExplorerTab => "explorer_tab",
            taskbar_menu::TaskbarMenuKind::ExplorerAddressBar => "explorer_address_bar",
            taskbar_menu::TaskbarMenuKind::AppJumpList => "taskbar_app",
        };
        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, 0, menu_context, request, None, ui_reply_tx, cx);

        cx.spawn(async move |this, cx| {
            let open_manage = cx
                .background_executor()
                .spawn(async move {
                    let selected = ui_reply_rx.recv().unwrap_or(0);
                    if selected == shell_menu::CMD_GOTO_MANAGE {
                        return true;
                    }
                    taskbar_menu::execute_menu_command(
                        kind,
                        selected,
                        notification.as_ref(),
                        explorer_bar.as_ref(),
                    );
                    false
                })
                .await;
            if open_manage {
                let target_win = this
                    .update(cx, |app, cx| {
                        app.reveal_go_to_settings(cx);
                        (app.main_window, app.main_hwnd_raw)
                    })
                    .ok();
                if let Some((win, hwnd)) = target_win {
                    cx.update(|cx| show_main_window(win, hwnd, cx));
                }
            }
        })
        .detach();
    }
}
