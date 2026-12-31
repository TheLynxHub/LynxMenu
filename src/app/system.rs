use super::*;

impl LynxMenuApp {
    pub(crate) fn clear_caches(
        &mut self,
        sel: CacheSelection,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !sel.any() {
            return;
        }
        let mut errors = Vec::new();
        if sel.menu_snapshots {
            match shell_menu_cache::clear() {
                Ok(()) => self.cache_selection.menu_snapshots = false,
                Err(err) => errors.push(err),
            }
        }
        if sel.learned {
            match shell_host::learned::clear() {
                Ok(()) => self.cache_selection.learned = false,
                Err(err) => errors.push(err),
            }
        }
        if sel.icons {
            icons::clear_icon_caches();
            match shell_menu::clear_terminal_icon_cache() {
                Ok(()) => self.cache_selection.icons = false,
                Err(err) => errors.push(err),
            }
        }
        if sel.warm_files {
            match shell_host::clear_warm_cache() {
                Ok(()) => self.cache_selection.warm_files = false,
                Err(err) => errors.push(err),
            }
        }
        if sel.system_lists {
            shell_send_to::clear_caches();
            shell_new::clear_cache();
            shell_sources::clear_caches();
            self.cache_selection.system_lists = false;
        }
        self.cache_sizes = CacheSizes::collect();
        let s = self.language.strings();
        if errors.is_empty() {
            self.push_toast(HeroToast::info(s.notif_cache_cleared), cx);
        } else {
            self.push_toast(
                HeroToast::error(errors.join("\n")).title(s.notif_cache_clear_failed),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn clear_debug_log(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let s = self.language.strings();
        match registry::clear_debug_log() {
            Ok(()) => {
                self.diagnostics.debug_log_bytes = None;
                self.push_toast(HeroToast::info(s.notif_log_cleared), cx);
            }
            Err(err) => {
                self.push_toast(HeroToast::error(err).title(s.notif_hook_log), cx);
            }
        }
        cx.notify();
    }

    pub(super) fn apply_loaded_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = registry::sync_auto_startup(self.config.auto_startup);
        let _ = registry::sync_debug_logging(self.config.debug_logging);
        let _ = registry::sync_edit_box_menus(self.config.edit_box_menus);
        self.language_pref = self.config.language;
        self.language = self.language_pref.resolve();
        self.rtl_layout = self.config.rtl_layout;
        i18n::set_active_language(self.language);
        let lang_items = language_select_items(self.language);
        let lang_index = i18n::LanguagePreference::ALL
            .iter()
            .position(|&p| p == self.language_pref)
            .unwrap_or(0);
        self.language_select.update(cx, |select, cx| {
            select.set_items(lang_items, cx);
            select.set_selected_index(Some(lang_index), cx);
        });
        self.theme_pref = self.config.theme;
        self.menu_theme = self.config.menu_theme;
        self.icon_pack = self.config.icon_pack;
        self.solar_icon_style = self.config.solar_icon_style;
        self.solar_duotone_color = self.config.solar_duotone_color;
        self.solar_duotone_custom_color = self.config.solar_duotone_custom_color;
        self.solar_duotone_picker.update(cx, |picker, cx| {
            picker.set_color(self.solar_duotone_custom_color, window, cx);
        });
        apply_theme_preference(self.theme_pref, Some(window), cx);
        self.font_pref = self.config.font.clone();
        let popup = self.popup_window.clone();
        apply_font_preference(&self.font_pref, self.language, popup.as_ref(), cx);
        self.rebuild_font_select(cx);
        set_window_dark_titlebar(window, cx.theme().is_dark());
        self.adapt_accent = self.config.adapt_accent;
        self.adapt_accent_custom_color = self.config.adapt_accent_custom_color;
        let accent_rgb = self
            .adapt_accent_custom_color
            .or_else(|| {
                registry::windows_accent_palette().map(|p| [p.dark.0, p.dark.1, p.dark.2])
            })
            .unwrap_or(ui_tweaks::LYNX_BLUE_RGB);
        self.adapt_accent_picker.update(cx, |picker, cx| {
            picker.set_color(accent_rgb, window, cx);
        });
        self.window_opacity = self.config.window_opacity;
        self.menu_opacity = self.config.menu_opacity;
        self.settings_content_width = self.config.settings_content_width;
        self.window_opacity_slider.update(cx, |slider, cx| {
            slider.set_value(f32::from(self.window_opacity), window, cx);
        });
        self.menu_opacity_slider.update(cx, |slider, cx| {
            slider.set_value(f32::from(self.menu_opacity), window, cx);
        });
        self.menu_density = self.config.menu_density;
        self.quick_bar_icon_only = self.config.quick_bar_icon_only;
        self.hotkey_hint_style = self.config.hotkey_hint_style;
        self.menu_animation = self.config.menu_animation;
        self.animation_speed = self.config.animation_speed;
        self.edit_button_mode = self.config.edit_button_mode;
        self.taskbar_menus = self.config.taskbar_menus;
        self.taskbar_app_menus = self.config.taskbar_app_menus;
        self.taskbar_hover_preview = self.config.taskbar_hover_preview;
        self.taskbar_preview_layout = self.config.taskbar_preview_layout;
        self.taskbar_preview_size = self.config.taskbar_preview_size;
        self.taskbar_preview_delay = self.config.taskbar_preview_delay;
        self.taskbar_preview_media = self.config.taskbar_preview_media;
        self.taskbar_preview_pin_button = self.config.taskbar_preview_pin_button;
        self.taskbar_preview_animate = self.config.taskbar_preview_animate;
        self.notification_center_menus = self.config.notification_center_menus;
        self.explorer_bar_menus = self.config.explorer_bar_menus;
        self.edit_box_menus = self.config.edit_box_menus;
        self.extra_features = self.config.extra_features.clone();
        self.go_to_editing_idx = None;
        self.go_to_adding_link = false;
        self.sync_extra_view_toggles();
        self.sync_extra_quick_select();
        self.sync_extra_file_attrs();
        self.sync_extra_quick_utils();
        self.sync_extra_go_to();
        self.sync_extra_taskbar_power();
        shell_menu::set_extra_copy_path(
            self.extra_features.copy_path_submenu,
            self.extra_features.copy_path_default,
            self.extra_features.copy_path_dev_formats,
        );
        shell_menu::set_extra_copy_relative_path(self.extra_features.copy_relative_path);
        shell_menu::set_extra_copy_file_hash(self.extra_features.copy_file_hash);
        shell_menu::set_extra_copy_file_contents(self.extra_features.copy_file_contents);
        self.sync_extra_folder_size();
        self.auto_startup = self.config.auto_startup;
        self.start_in_tray = self.config.start_in_tray;
        self.close_to_tray = self.config.close_to_tray;
        self.close_to_tray_flag
            .store(self.config.close_to_tray, Ordering::Release);
        self.debug_logging = self.config.debug_logging;
        self.auto_check_updates = self.config.auto_check_updates;
        self.auto_download_updates = self.config.auto_download_updates;
        self.tray.update_status(self.installed, self.enabled);
        taskbar_menu::set_active(self.installed && self.enabled && self.taskbar_menus);
        taskbar_menu::set_app_jumplist_active(
            self.installed && self.enabled && self.taskbar_app_menus,
        );
        taskbar_menu::set_hover_preview_active(
            self.installed && self.enabled && self.taskbar_hover_preview,
        );
        let _ = registry::sync_taskbar_hover_preview(self.taskbar_hover_preview);
        if !self.taskbar_hover_preview
            && let Some(preview) = self.preview_window.as_ref()
        {
            taskbar_preview::hide(preview, cx);
        }
        taskbar_menu::set_hover_preview_delay_ms(self.taskbar_preview_delay.millis());
        self.sync_preview_options(cx);
        taskbar_menu::set_notification_center_active(
            self.installed && self.enabled && self.notification_center_menus,
        );
        taskbar_menu::set_explorer_bar_active(
            self.installed && self.enabled && self.explorer_bar_menus,
        );
        let profile = self.config.active_menu_profile();
        self.shell_backend
            .set_blocked_extensions(profile.blocked_extensions.clone());
        self.sync_blocked_extension_rows();
        sync_layout_direction(self.is_rtl(), cx);
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_menu_theme(handle, self.menu_theme, cx);
            popup_menu::set_adapt_accent_custom_color(handle, self.adapt_accent_custom_color, cx);
            popup_menu::set_adapt_accent(handle, self.adapt_accent, cx);
            popup_menu::set_menu_opacity(handle, self.menu_opacity, cx);
            popup_menu::set_compact(handle, self.menu_density.is_compact(), cx);
            popup_menu::set_quick_bar_icon_only(handle, self.quick_bar_icon_only, cx);
            popup_menu::set_rtl(handle, self.is_rtl(), cx);
            popup_menu::set_hotkey_hint_style(handle, self.hotkey_hint_style, cx);
            popup_menu::set_menu_animation(handle, self.menu_animation, cx);
            popup_menu::set_animation_speed(handle, self.animation_speed, cx);
            popup_menu::set_edit_button_mode(handle, self.edit_button_mode, cx);
            popup_menu::set_icon_pack(handle, self.icon_pack, cx);
            popup_menu::set_solar_icon_style(handle, self.solar_icon_style, cx);
            popup_menu::set_solar_duotone_custom_color(handle, self.solar_duotone_custom_color, cx);
            popup_menu::set_solar_duotone_color(handle, self.solar_duotone_color, cx);
            popup_menu::set_menu_profile(handle, profile, cx);
            popup_menu::sync_popup_theme(handle, cx);
        }
        self.sync_popup_update_ready(cx);
        self.diagnostics = registry::collect_diagnostics();
        self.diagnostics.accent_palette = match self.adapt_accent_custom_color {
            Some(rgb) => Some(registry::WindowsAccentPalette::from_rgb(rgb)),
            None => registry::windows_accent_palette(),
        };
    }

    pub(crate) fn export_settings(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_io_busy {
            return;
        }
        let s = self.language.strings();
        let title = s.settings_export_dialog_title.to_string();
        let filter_json = s.settings_dialog_filter_json.to_string();
        let filter_all = s.font_dialog_filter_all.to_string();
        let owner_hwnd = self.main_hwnd_raw;
        let cfg = self.config.clone();
        self.settings_io_busy = true;
        cx.notify();

        self._settings_io_task = Some(cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let path = config::pick_settings_save_dialog(
                        owner_hwnd,
                        &title,
                        &filter_json,
                        &filter_all,
                    )?;
                    Some(cfg.export_to_path(&path))
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.settings_io_busy = false;
                app._settings_io_task = None;
                let s = app.language.strings();
                if let Some(res) = outcome {
                    match res {
                        Ok(()) => app.push_toast(HeroToast::success(s.notif_settings_exported), cx),
                        Err(err) => app.push_toast(
                            HeroToast::error(err).title(s.notif_settings_export_failed),
                            cx,
                        ),
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn import_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_io_busy {
            return;
        }
        let s = self.language.strings();
        let title = s.settings_import_dialog_title.to_string();
        let filter_json = s.settings_dialog_filter_json.to_string();
        let filter_all = s.font_dialog_filter_all.to_string();
        let owner_hwnd = self.main_hwnd_raw;
        let notify_window = Window::window_handle(window);
        let app_entity = cx.entity().clone();
        self.settings_io_busy = true;
        cx.notify();

        self._settings_io_task = Some(cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let path = config::pick_settings_open_dialog(
                        owner_hwnd,
                        &title,
                        &filter_json,
                        &filter_all,
                    )?;
                    Some((path.clone(), config::Config::import_from_path(&path)))
                })
                .await;

            let mut dialog_data: Option<(String, config::Config, i18n::Language)> = None;
            let _ = this.update(cx, |app, cx| {
                app.settings_io_busy = false;
                app._settings_io_task = None;
                let lang = app.language;
                if let Some((path, res)) = outcome {
                    match res {
                        Ok(cfg) => {
                            let filename = path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_else(|| path.display().to_string());
                            dialog_data = Some((filename, cfg, lang));
                        }
                        Err(err) => {
                            app.push_toast(
                                HeroToast::error(err).title(lang.strings().notif_settings_import_failed),
                                cx,
                            );
                        }
                    }
                }
                cx.notify();
            });

            if let Some((filename, imported, lang)) = dialog_data {
                let s = lang.strings();
                let confirm_entity = app_entity.clone();
                let focus_entity = app_entity;
                let _ = notify_window.update(cx, |_, window, cx| {
                    HeroAlertDialog::warning(
                        "import-settings-dialog",
                        s.import_confirm_title,
                        lang.fmt_import_confirm_body(&filename),
                    )
                    .icon(icons::solar_linear_icon("import"))
                    .cancel_label(s.extra_go_to_cancel)
                    .confirm_label(s.import_confirm_ok)
                    .on_confirm(move |window, cx| {
                        confirm_entity.update(cx, |this, cx| {
                            this.apply_imported_config(imported.clone(), window, cx);
                        });
                    })
                    .on_close(move |window, cx| {
                        focus_entity.update(cx, |this, cx| {
                            this.focus_handle.focus(window, cx);
                        });
                    })
                    .open(window, cx);
                });
            }
        }));
    }

    pub(crate) fn apply_imported_config(
        &mut self,
        mut imported: config::Config,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(size) = self.config.settings_window_size {
            imported.settings_window_size = Some(size);
        }
        imported.new_features_since = self.config.new_features_since.clone();
        imported.seen_new_items = self.config.seen_new_items.clone();
        if let Err(err) = imported.save() {
            let s = self.language.strings();
            self.push_toast(
                HeroToast::error(err).title(s.notif_settings_import_failed),
                cx,
            );
            return;
        }
        self.config = imported;
        self.apply_loaded_config(window, cx);
        self.push_toast(
            HeroToast::success(self.language.strings().notif_settings_imported),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn reset_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = self.config.reset_preferences() {
            self.hook_error = Some(err);
            cx.notify();
            return;
        }
        self.apply_loaded_config(window, cx);
        self.push_toast(
            HeroToast::info(self.language.strings().notif_prefs_reset),
            cx,
        );
        cx.notify();
    }

    pub(super) fn spawn_attach_poll(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let attached = cx
                .background_executor()
                .spawn(async move {
                    for _ in 0..8 {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        explorer_attach::poke();
                        if registry::is_explorer_hook_loaded() {
                            return true;
                        }
                    }
                    false
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if attached {
                    app.diagnostics.explorer_hook_loaded = true;
                    cx.notify();
                }
                app._attach_poll_task = None;
            });
        })
    }

    pub(crate) fn install_hook(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let s = self.language.strings();
        match registry::install_hook() {
            Ok(_) => {
                self.installed = true;
                self.enabled = true;
                self.hook_error = None;
                taskbar_menu::set_active(self.taskbar_menus);
                taskbar_menu::set_app_jumplist_active(self.taskbar_app_menus);
                taskbar_menu::set_hover_preview_active(self.taskbar_hover_preview);
                let _ = registry::sync_taskbar_hover_preview(self.taskbar_hover_preview);
                taskbar_menu::set_notification_center_active(self.notification_center_menus);
                taskbar_menu::set_explorer_bar_active(self.explorer_bar_menus);
                self.tray.update_status(true, true);
                explorer_attach::poke();
                self.diagnostics = registry::collect_diagnostics();
                if !self.diagnostics.explorer_hook_loaded {
                    self._attach_poll_task = Some(Self::spawn_attach_poll(cx));
                }
                if window.is_some() {
                    self.push_toast(
                        HeroToast::success(s.notif_hook_installed).title(s.card_shell_hook),
                        cx,
                    );
                }
            }
            Err(err) => {
                self.hook_error = Some(err);
            }
        }
        cx.notify();
    }

    pub(crate) fn uninstall_hook(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        let s = self.language.strings();
        match registry::uninstall_hook() {
            Ok(()) => {
                self.installed = false;
                self.enabled = false;
                self.hook_error = None;
                taskbar_menu::set_active(false);
                taskbar_menu::set_notification_center_active(false);
                taskbar_menu::set_explorer_bar_active(false);
                self.tray.update_status(false, false);
                self.diagnostics = registry::collect_diagnostics();
                if window.is_some() {
                    self.push_toast(
                        HeroToast::info(s.notif_hook_removed).title(s.card_shell_hook),
                        cx,
                    );
                }
            }
            Err(err) => {
                self.hook_error = Some(err);
            }
        }
        cx.notify();
    }

    pub(crate) fn reattach_explorer(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let s = self.language.strings();
        explorer_attach::poke();
        self.diagnostics = registry::collect_diagnostics();
        if !self.diagnostics.explorer_hook_loaded {
            self._attach_poll_task = Some(Self::spawn_attach_poll(cx));
        }
        self.push_toast(
            HeroToast::info(s.notif_scanned_explorer).title(s.page_system_title),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn restart_explorer(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        if self.restarting_explorer {
            return;
        }
        self.restarting_explorer = true;
        self.hook_error = None;
        let show_toast = window.is_some();
        cx.notify();

        self._restart_task = Some(cx.spawn(async move |this, cx| {
            let (res, diagnostics) = cx
                .background_executor()
                .spawn(async move {
                    let res = registry::restart_explorer();
                    if res.is_ok() {
                        explorer_attach::poke();
                        taskbar_menu::refresh();
                    }
                    (res, registry::collect_diagnostics())
                })
                .await;

            let ok = res.is_ok();
            let loaded = diagnostics.explorer_hook_loaded;
            let _ = this.update(cx, |app, cx| {
                app.restarting_explorer = false;
                app.diagnostics = diagnostics;
                if ok {
                    app.post_update_restart_prompt = false;
                    if show_toast {
                        let s = app.language.strings();
                        app.push_toast(
                            HeroToast::info(s.notif_explorer_restarted).title(s.page_system_title),
                            cx,
                        );
                    }
                }
                if let Err(err) = res {
                    app.hook_error = Some(err);
                }
                cx.notify();
            });

            // Explorer finishes creating its shell windows shortly after spawn;
            // re-check briefly so the "Waiting for File Explorer" banner clears automatically.
            if ok && !loaded {
                let attached = cx
                    .background_executor()
                    .spawn(async move {
                        for _ in 0..8 {
                            std::thread::sleep(std::time::Duration::from_millis(400));
                            explorer_attach::poke();
                            if registry::is_explorer_hook_loaded() {
                                return true;
                            }
                        }
                        false
                    })
                    .await;
                if attached {
                    let _ = this.update(cx, |app, cx| {
                        app.diagnostics.explorer_hook_loaded = true;
                        cx.notify();
                    });
                }
            }

            let _ = this.update(cx, |app, _| {
                app._restart_task = None;
            });
        }));
    }
}
