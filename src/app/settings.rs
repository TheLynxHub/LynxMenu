use super::*;

impl LynxMenuApp {
    pub(crate) fn set_theme_preference(
        &mut self,
        pref: registry::ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.theme_pref = pref;
        apply_theme_preference(pref, Some(window), cx);
        set_window_dark_titlebar(window, cx.theme().is_dark());
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::sync_popup_theme(handle, cx);
        }
        self.config.theme = pref;
        let _ = self.config.save();
        cx.notify();
    }

    pub(crate) fn set_menu_theme(&mut self, menu_theme: config::MenuTheme, cx: &mut Context<Self>) {
        self.menu_theme = menu_theme;
        self.config.menu_theme = menu_theme;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_menu_theme(handle, menu_theme, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_icon_pack(&mut self, pack: config::IconPack, cx: &mut Context<Self>) {
        self.icon_pack = pack;
        self.config.icon_pack = pack;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_icon_pack(handle, pack, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_solar_icon_style(
        &mut self,
        style: config::SolarIconStyle,
        cx: &mut Context<Self>,
    ) {
        self.solar_icon_style = style;
        self.config.solar_icon_style = style;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_solar_icon_style(handle, style, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_solar_duotone_color(
        &mut self,
        color: config::SolarDuotoneColor,
        cx: &mut Context<Self>,
    ) {
        self.solar_duotone_color = color;
        self.config.solar_duotone_color = color;
        let _ = self.config.save();
        if color == config::SolarDuotoneColor::Accent {
            self.diagnostics.accent_palette = match self.adapt_accent_custom_color {
                Some(rgb) => Some(registry::WindowsAccentPalette::from_rgb(rgb)),
                None => registry::windows_accent_palette(),
            };
        }
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_solar_duotone_color(handle, color, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_solar_duotone_custom_color(
        &mut self,
        rgb: [u8; 3],
        cx: &mut Context<Self>,
    ) {
        self.solar_duotone_color = config::SolarDuotoneColor::Custom;
        self.solar_duotone_custom_color = rgb;
        self.config.solar_duotone_color = config::SolarDuotoneColor::Custom;
        self.config.solar_duotone_custom_color = rgb;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_solar_duotone_custom_color(handle, rgb, cx);
            popup_menu::set_solar_duotone_color(handle, config::SolarDuotoneColor::Custom, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_menu_density(
        &mut self,
        density: registry::MenuDensity,
        cx: &mut Context<Self>,
    ) {
        self.menu_density = density;
        self.config.menu_density = density;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_compact(handle, density.is_compact(), cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle_enabled(&mut self, next: bool, cx: &mut Context<Self>) {
        if registry::set_enabled(next).is_ok() {
            self.enabled = next;
            taskbar_menu::set_active(self.installed && next && self.taskbar_menus);
            taskbar_menu::set_app_jumplist_active(self.installed && next && self.taskbar_app_menus);
            taskbar_menu::set_hover_preview_active(
                self.installed && next && self.taskbar_hover_preview,
            );
            taskbar_menu::set_notification_center_active(
                self.installed && next && self.notification_center_menus,
            );
            taskbar_menu::set_explorer_bar_active(
                self.installed && next && self.explorer_bar_menus,
            );
            self.tray.update_status(self.installed, next);
            self.diagnostics = registry::collect_diagnostics();
            if next {
                explorer_attach::poke();
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_taskbar_menus(&mut self, next: bool, cx: &mut Context<Self>) {
        self.taskbar_menus = next;
        self.config.taskbar_menus = next;
        let _ = self.config.save();
        taskbar_menu::set_active(self.installed && self.enabled && next);
        cx.notify();
    }

    pub(crate) fn toggle_taskbar_app_menus(&mut self, next: bool, cx: &mut Context<Self>) {
        self.taskbar_app_menus = next;
        self.config.taskbar_app_menus = next;
        let _ = self.config.save();
        taskbar_menu::set_app_jumplist_active(self.installed && self.enabled && next);
        cx.notify();
    }

    pub(super) fn sync_preview_options(&self, cx: &mut App) {
        if let Some(preview) = self.preview_window.as_ref() {
            taskbar_preview::set_options(
                preview,
                taskbar_preview::PreviewOptions {
                    layout: self.taskbar_preview_layout,
                    size: self.taskbar_preview_size,
                    show_media: self.taskbar_preview_media,
                    show_pin_button: self.taskbar_preview_pin_button,
                    animate_transition: self.taskbar_preview_animate,
                },
                cx,
            );
        }
    }

    pub(crate) fn toggle_taskbar_hover_preview(&mut self, next: bool, cx: &mut Context<Self>) {
        self.taskbar_hover_preview = next;
        self.config.taskbar_hover_preview = next;
        let _ = self.config.save();
        let _ = registry::sync_taskbar_hover_preview(next);
        taskbar_menu::set_hover_preview_active(self.installed && self.enabled && next);
        if next {
            explorer_attach::poke();
        } else if let Some(preview) = self.preview_window.as_ref() {
            taskbar_preview::hide(preview, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_taskbar_preview_layout(
        &mut self,
        layout: config::TaskbarPreviewLayout,
        cx: &mut Context<Self>,
    ) {
        self.taskbar_preview_layout = layout;
        self.config.taskbar_preview_layout = layout;
        let _ = self.config.save();
        self.sync_preview_options(cx);
        cx.notify();
    }

    pub(crate) fn set_taskbar_preview_size(
        &mut self,
        size: config::TaskbarPreviewSize,
        cx: &mut Context<Self>,
    ) {
        self.taskbar_preview_size = size;
        self.config.taskbar_preview_size = size;
        let _ = self.config.save();
        self.sync_preview_options(cx);
        cx.notify();
    }

    pub(crate) fn set_taskbar_preview_delay(
        &mut self,
        delay: config::TaskbarPreviewDelay,
        cx: &mut Context<Self>,
    ) {
        self.taskbar_preview_delay = delay;
        self.config.taskbar_preview_delay = delay;
        let _ = self.config.save();
        taskbar_menu::set_hover_preview_delay_ms(delay.millis());
        cx.notify();
    }

    pub(crate) fn toggle_taskbar_preview_media(&mut self, next: bool, cx: &mut Context<Self>) {
        self.taskbar_preview_media = next;
        self.config.taskbar_preview_media = next;
        let _ = self.config.save();
        self.sync_preview_options(cx);
        cx.notify();
    }

    pub(crate) fn toggle_taskbar_preview_pin_button(&mut self, next: bool, cx: &mut Context<Self>) {
        self.taskbar_preview_pin_button = next;
        self.config.taskbar_preview_pin_button = next;
        let _ = self.config.save();
        self.sync_preview_options(cx);
        cx.notify();
    }

    pub(crate) fn toggle_taskbar_preview_animate(&mut self, next: bool, cx: &mut Context<Self>) {
        self.taskbar_preview_animate = next;
        self.config.taskbar_preview_animate = next;
        let _ = self.config.save();
        self.sync_preview_options(cx);
        cx.notify();
    }

    pub(crate) fn toggle_notification_center_menus(&mut self, next: bool, cx: &mut Context<Self>) {
        self.notification_center_menus = next;
        self.config.notification_center_menus = next;
        let _ = self.config.save();
        taskbar_menu::set_notification_center_active(self.installed && self.enabled && next);
        cx.notify();
    }

    pub(crate) fn toggle_explorer_bar_menus(&mut self, next: bool, cx: &mut Context<Self>) {
        self.explorer_bar_menus = next;
        self.config.explorer_bar_menus = next;
        let _ = self.config.save();
        taskbar_menu::set_explorer_bar_active(self.installed && self.enabled && next);
        cx.notify();
    }

    pub(crate) fn toggle_edit_box_menus(&mut self, next: bool, cx: &mut Context<Self>) {
        self.edit_box_menus = next;
        self.config.edit_box_menus = next;
        let _ = self.config.save();
        let _ = registry::sync_edit_box_menus(next);
        cx.notify();
    }

    pub(super) fn sync_extra_view_toggles(&self) {
        shell_menu::set_extra_view_toggles(
            self.extra_features.view_toggles,
            self.extra_features.view_toggles_system_files,
            self.extra_features.view_toggles_desktop,
            self.extra_features.view_toggles_checkboxes,
        );
    }

    pub(crate) fn toggle_extra_view_toggles(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.view_toggles = next;
        self.config.extra_features.view_toggles = next;
        let _ = self.config.save();
        self.sync_extra_view_toggles();
        cx.notify();
    }

    pub(crate) fn toggle_extra_view_system_files(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.view_toggles_system_files = next;
        self.config.extra_features.view_toggles_system_files = next;
        let _ = self.config.save();
        self.sync_extra_view_toggles();
        cx.notify();
    }

    pub(crate) fn toggle_extra_view_desktop(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.view_toggles_desktop = next;
        self.config.extra_features.view_toggles_desktop = next;
        let _ = self.config.save();
        self.sync_extra_view_toggles();
        cx.notify();
    }

    pub(crate) fn toggle_extra_view_checkboxes(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.view_toggles_checkboxes = next;
        self.config.extra_features.view_toggles_checkboxes = next;
        let _ = self.config.save();
        self.sync_extra_view_toggles();
        cx.notify();
    }

    pub(crate) fn toggle_extra_copy_path_submenu(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.copy_path_submenu = next;
        self.config.extra_features.copy_path_submenu = next;
        let _ = self.config.save();
        shell_menu::set_extra_copy_path(
            self.extra_features.copy_path_submenu,
            self.extra_features.copy_path_default,
            self.extra_features.copy_path_dev_formats,
        );
        cx.notify();
    }

    pub(crate) fn set_extra_copy_path_default(
        &mut self,
        format: config::CopyPathFormat,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.copy_path_default = format;
        self.config.extra_features.copy_path_default = format;
        let _ = self.config.save();
        shell_menu::set_extra_copy_path(
            self.extra_features.copy_path_submenu,
            self.extra_features.copy_path_default,
            self.extra_features.copy_path_dev_formats,
        );
        cx.notify();
    }

    pub(crate) fn toggle_extra_copy_path_dev_formats(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.copy_path_dev_formats = next;
        self.config.extra_features.copy_path_dev_formats = next;
        let _ = self.config.save();
        shell_menu::set_extra_copy_path(
            self.extra_features.copy_path_submenu,
            self.extra_features.copy_path_default,
            self.extra_features.copy_path_dev_formats,
        );
        cx.notify();
    }

    pub(crate) fn toggle_extra_copy_relative_path(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.copy_relative_path = next;
        self.config.extra_features.copy_relative_path = next;
        let _ = self.config.save();
        shell_menu::set_extra_copy_relative_path(next);
        cx.notify();
    }

    pub(crate) fn toggle_extra_copy_file_hash(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.copy_file_hash = next;
        self.config.extra_features.copy_file_hash = next;
        let _ = self.config.save();
        shell_menu::set_extra_copy_file_hash(next);
        cx.notify();
    }

    pub(crate) fn toggle_extra_copy_file_contents(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.copy_file_contents = next;
        self.config.extra_features.copy_file_contents = next;
        let _ = self.config.save();
        shell_menu::set_extra_copy_file_contents(next);
        cx.notify();
    }

    pub(super) fn sync_extra_quick_select(&self) {
        shell_menu::set_extra_quick_select(
            self.extra_features.quick_select,
            self.extra_features.quick_select_style,
            self.extra_features.quick_select_same_type,
            self.extra_features.quick_select_desktop,
        );
    }

    pub(crate) fn toggle_extra_quick_select(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.quick_select = next;
        self.config.extra_features.quick_select = next;
        let _ = self.config.save();
        self.sync_extra_quick_select();
        cx.notify();
    }

    pub(crate) fn set_extra_quick_select_style(
        &mut self,
        style: config::SelectMenuStyle,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.quick_select_style = style;
        self.config.extra_features.quick_select_style = style;
        let _ = self.config.save();
        self.sync_extra_quick_select();
        cx.notify();
    }

    pub(crate) fn toggle_extra_quick_select_same_type(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.quick_select_same_type = next;
        self.config.extra_features.quick_select_same_type = next;
        let _ = self.config.save();
        self.sync_extra_quick_select();
        cx.notify();
    }

    pub(crate) fn toggle_extra_quick_select_desktop(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.quick_select_desktop = next;
        self.config.extra_features.quick_select_desktop = next;
        let _ = self.config.save();
        self.sync_extra_quick_select();
        cx.notify();
    }

    pub(super) fn sync_extra_file_attrs(&self) {
        shell_menu::set_extra_file_attrs(
            self.extra_features.file_attributes,
            self.extra_features.file_attributes_dates,
            self.extra_features.file_attributes_touch,
            self.extra_features.file_attributes_size,
        );
    }

    pub(crate) fn toggle_extra_file_attributes(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.file_attributes = next;
        self.config.extra_features.file_attributes = next;
        let _ = self.config.save();
        self.sync_extra_file_attrs();
        cx.notify();
    }

    pub(crate) fn toggle_extra_file_attributes_dates(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.file_attributes_dates = next;
        self.config.extra_features.file_attributes_dates = next;
        let _ = self.config.save();
        self.sync_extra_file_attrs();
        cx.notify();
    }

    pub(crate) fn toggle_extra_file_attributes_touch(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.file_attributes_touch = next;
        self.config.extra_features.file_attributes_touch = next;
        let _ = self.config.save();
        self.sync_extra_file_attrs();
        cx.notify();
    }

    pub(crate) fn toggle_extra_file_attributes_size(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.file_attributes_size = next;
        self.config.extra_features.file_attributes_size = next;
        let _ = self.config.save();
        self.sync_extra_file_attrs();
        cx.notify();
    }

    pub(super) fn spawn_folder_size_scan(
        seq: u64,
        norm_label: Option<String>,
        weak_done: gpui_kit::WeakEntity<Self>,
        cx: &mut App,
    ) {
        cx.spawn(async move |cx| {
            let (tx, rx) = async_channel::bounded(1);
            let _ = std::thread::Builder::new()
                .name("lynxmenu-folder-size".into())
                .spawn(move || {
                    let children = shell_menu::compute_folder_size_entries(seq);
                    let _ = tx.send_blocking(children);
                });
            if let Ok(Some(children)) = rx.recv().await {
                let _ = weak_done.update(cx, |app, cx| {
                    if let Some(handle) = app.popup_window.as_ref() {
                        if let Some(label) = norm_label {
                            popup_menu::apply_lazy_submenu(handle, seq, label, children, cx);
                        } else {
                            popup_menu::apply_folder_size_inline(handle, seq, children, cx);
                        }
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn sync_extra_folder_size(&self) {
        shell_menu::set_extra_folder_size(
            self.extra_features.folder_size,
            self.extra_features.folder_size_style,
            self.extra_features.folder_size_show_size,
            self.extra_features.folder_size_show_files,
            self.extra_features.folder_size_show_folders,
            self.extra_features.folder_size_show_items,
        );
    }

    pub(crate) fn toggle_extra_folder_size(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.folder_size = next;
        self.config.extra_features.folder_size = next;
        let _ = self.config.save();
        self.sync_extra_folder_size();
        cx.notify();
    }

    pub(crate) fn set_extra_folder_size_style(
        &mut self,
        style: config::SelectMenuStyle,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.folder_size_style = style;
        self.config.extra_features.folder_size_style = style;
        let _ = self.config.save();
        self.sync_extra_folder_size();
        cx.notify();
    }

    pub(crate) fn toggle_extra_folder_size_show_size(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.folder_size_show_size = next;
        self.config.extra_features.folder_size_show_size = next;
        let _ = self.config.save();
        self.sync_extra_folder_size();
        cx.notify();
    }

    pub(crate) fn toggle_extra_folder_size_show_files(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.folder_size_show_files = next;
        self.config.extra_features.folder_size_show_files = next;
        let _ = self.config.save();
        self.sync_extra_folder_size();
        cx.notify();
    }

    pub(crate) fn toggle_extra_folder_size_show_folders(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.folder_size_show_folders = next;
        self.config.extra_features.folder_size_show_folders = next;
        let _ = self.config.save();
        self.sync_extra_folder_size();
        cx.notify();
    }

    pub(crate) fn toggle_extra_folder_size_show_items(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.folder_size_show_items = next;
        self.config.extra_features.folder_size_show_items = next;
        let _ = self.config.save();
        self.sync_extra_folder_size();
        cx.notify();
    }

    pub(super) fn sync_extra_quick_utils(&self) {
        shell_menu::set_extra_quick_utils(
            self.extra_features.quick_utilities,
            self.extra_features.util_change_ext,
            self.extra_features.util_new_templates,
            self.extra_features.util_folder_options,
            self.extra_features.util_take_ownership,
            self.extra_features.util_reg_dll,
            self.extra_features.util_unblock_file,
        );
    }

    pub(crate) fn toggle_extra_quick_utilities(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.quick_utilities = next;
        self.config.extra_features.quick_utilities = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(crate) fn toggle_extra_util_change_ext(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.util_change_ext = next;
        self.config.extra_features.util_change_ext = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(crate) fn toggle_extra_util_new_templates(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.util_new_templates = next;
        self.config.extra_features.util_new_templates = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(crate) fn toggle_extra_util_folder_options(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.util_folder_options = next;
        self.config.extra_features.util_folder_options = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(crate) fn toggle_extra_util_take_ownership(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.util_take_ownership = next;
        self.config.extra_features.util_take_ownership = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(crate) fn toggle_extra_util_reg_dll(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.util_reg_dll = next;
        self.config.extra_features.util_reg_dll = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(crate) fn toggle_extra_util_unblock_file(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.util_unblock_file = next;
        self.config.extra_features.util_unblock_file = next;
        let _ = self.config.save();
        self.sync_extra_quick_utils();
        cx.notify();
    }

    pub(super) fn sync_extra_go_to(&self) {
        shell_go_to::sync_config(&self.extra_features);
    }

    pub(crate) fn reveal_go_to_settings(&mut self, cx: &mut Context<Self>) {
        if self.active_page != ui::AppPage::GoTo
            || self.go_to_subpage != Some(ui::GoToSubPage::CustomItems)
        {
            self.dismiss_active_new_items();
        }
        self.active_page = ui::AppPage::GoTo;
        self.appearance_subpage = None;
        self.menu_tools_subpage = None;
        self.go_to_subpage = Some(ui::GoToSubPage::CustomItems);
        self.window_visible = true;
        self.sync_profiling_state();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to = next;
        self.config.extra_features.go_to = next;
        if next {
            // Avoid a silent no-op when enabling Go to for the first time with no groups or surfaces picked.
            if !self.extra_features.go_to_folders
                && !self.extra_features.go_to_settings
                && !self.extra_features.go_to_tools
                && !self.extra_features.go_to_drives
                && !self.extra_features.go_to_quick_access
                && self.extra_features.go_to_custom_items.is_empty()
            {
                self.extra_features.go_to_folders = true;
                self.config.extra_features.go_to_folders = true;
                self.extra_features.go_to_settings = true;
                self.config.extra_features.go_to_settings = true;
                self.extra_features.go_to_pin_action = true;
                self.config.extra_features.go_to_pin_action = true;
                self.extra_features.go_to_show_add_current = true;
                self.config.extra_features.go_to_show_add_current = true;
                self.extra_features.go_to_show_manage = true;
                self.config.extra_features.go_to_show_manage = true;
            }
            if !self.extra_features.go_to_explorer
                && !self.extra_features.go_to_desktop
                && !self.extra_features.go_to_taskbar
                && !self.extra_features.go_to_items
            {
                self.extra_features.go_to_explorer = true;
                self.config.extra_features.go_to_explorer = true;
            }
        }
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_drives(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_drives = next;
        self.config.extra_features.go_to_drives = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_quick_access(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_quick_access = next;
        self.config.extra_features.go_to_quick_access = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_items(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_items = next;
        self.config.extra_features.go_to_items = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_pin_action(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_pin_action = next;
        self.config.extra_features.go_to_pin_action = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_show_add_current(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.go_to_show_add_current = next;
        self.config.extra_features.go_to_show_add_current = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_show_manage(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_show_manage = next;
        self.config.extra_features.go_to_show_manage = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_hide_missing(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_hide_missing = next;
        self.config.extra_features.go_to_hide_missing = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn set_go_to_builtin_group_expanded(
        &mut self,
        group_idx: usize,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(slot) = self.go_to_builtin_groups_expanded.get_mut(group_idx)
            && *slot != expanded
        {
            *slot = expanded;
            cx.notify();
        }
    }

    pub(crate) fn show_all_go_to_builtins_in_group(
        &mut self,
        defs: &[shell_go_to::BuiltinDef],
        cx: &mut Context<Self>,
    ) {
        let before = self.extra_features.go_to_hidden_builtins.len();
        self.extra_features
            .go_to_hidden_builtins
            .retain(|k| !defs.iter().any(|d| d.key.eq_ignore_ascii_case(k)));
        if self.extra_features.go_to_hidden_builtins.len() != before {
            self.config.extra_features.go_to_hidden_builtins =
                self.extra_features.go_to_hidden_builtins.clone();
            let _ = self.config.save();
            self.sync_extra_go_to();
            cx.notify();
        }
    }

    pub(crate) fn toggle_go_to_hidden_builtin(&mut self, key: &str, cx: &mut Context<Self>) {
        let norm = key.trim().to_ascii_lowercase();
        if let Some(pos) = self
            .extra_features
            .go_to_hidden_builtins
            .iter()
            .position(|k| k.eq_ignore_ascii_case(&norm))
        {
            self.extra_features.go_to_hidden_builtins.remove(pos);
        } else {
            self.extra_features.go_to_hidden_builtins.push(norm);
        }
        self.config.extra_features.go_to_hidden_builtins =
            self.extra_features.go_to_hidden_builtins.clone();
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn add_or_toggle_go_to_path(
        &mut self,
        path: &std::path::Path,
        toggle: bool,
        cx: &mut Context<Self>,
    ) {
        let path_str = path.to_string_lossy().into_owned();
        if path_str.trim().is_empty() {
            return;
        }
        let key = config::GoToCustomItem::normalized_key(&path_str);
        if let Some(pos) = self
            .extra_features
            .go_to_custom_items
            .iter()
            .position(|c| config::GoToCustomItem::normalized_key(&c.path) == key)
        {
            if toggle {
                self.extra_features.go_to_custom_items.remove(pos);
                self.config.extra_features.go_to_custom_items =
                    self.extra_features.go_to_custom_items.clone();
                let _ = self.config.save();
                self.sync_extra_go_to();
                cx.notify();
            }
            return;
        }
        let kind = if path.is_dir() {
            config::GoToCustomKind::Folder
        } else {
            config::GoToCustomKind::File
        };
        self.extra_features
            .go_to_custom_items
            .push(config::GoToCustomItem {
                path: path_str,
                label: String::new(),
                group: String::new(),
                kind,
            });
        self.config.extra_features.go_to_custom_items =
            self.extra_features.go_to_custom_items.clone();
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn pick_go_to_folder(&mut self, cx: &mut Context<Self>) {
        if self.go_to_picking_item {
            return;
        }
        self.go_to_picking_item = true;
        let owner = self.main_hwnd_raw;
        let title = self.language.strings().extra_go_to_pick_folder.to_string();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { installer::ops::pick_folder_dialog(owner, &title, None) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.go_to_picking_item = false;
                if let Some(dir) = picked {
                    app.add_or_toggle_go_to_path(&dir, false, cx);
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn pick_go_to_file(&mut self, cx: &mut Context<Self>) {
        if self.go_to_picking_item {
            return;
        }
        self.go_to_picking_item = true;
        let owner = self.main_hwnd_raw;
        let title = self.language.strings().extra_go_to_pick_file.to_string();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { shell_go_to::pick_any_file_dialog(owner, &title) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.go_to_picking_item = false;
                if let Some(file) = picked {
                    app.add_or_toggle_go_to_path(&file, false, cx);
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn toggle_go_to_add_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_adding_link = !self.go_to_adding_link;
        if self.go_to_adding_link {
            let s = self.language.strings();
            self.go_to_editing_idx = None;
            self.go_to_link_path_input.update(cx, |i, cx| {
                i.set_value("", window, cx);
                i.set_placeholder(s.extra_go_to_link_path_placeholder, window, cx);
            });
            self.go_to_link_label_input.update(cx, |i, cx| {
                i.set_value("", window, cx);
                i.set_placeholder(s.extra_go_to_label_placeholder, window, cx);
            });
            self.go_to_link_group_input.update(cx, |i, cx| {
                i.set_value("", window, cx);
                i.set_placeholder(s.extra_go_to_group_placeholder, window, cx);
            });
            let handle = self.go_to_link_path_input.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        } else {
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    pub(crate) fn save_go_to_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.go_to_link_path_input.read(cx).value().trim().to_string();
        if path.is_empty() {
            return;
        }
        let label = self.go_to_link_label_input.read(cx).value().trim().to_string();
        let group = self.go_to_link_group_input.read(cx).value().trim().to_string();
        let p = std::path::Path::new(&path);
        let kind = if path.contains("://")
            || path.starts_with("ms-settings:")
            || path.starts_with("shell:")
        {
            config::GoToCustomKind::Link
        } else if p.is_dir() {
            config::GoToCustomKind::Folder
        } else if p.is_file() {
            config::GoToCustomKind::File
        } else {
            config::GoToCustomKind::Link
        };
        let key = config::GoToCustomItem::normalized_key(&path);
        if !self
            .extra_features
            .go_to_custom_items
            .iter()
            .any(|c| config::GoToCustomItem::normalized_key(&c.path) == key)
        {
            self.extra_features
                .go_to_custom_items
                .push(config::GoToCustomItem {
                    path,
                    label,
                    group,
                    kind,
                });
            self.config.extra_features.go_to_custom_items =
                self.extra_features.go_to_custom_items.clone();
            let _ = self.config.save();
            self.sync_extra_go_to();
        }
        self.go_to_adding_link = false;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn start_edit_go_to_item(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.extra_features.go_to_custom_items.get(idx).cloned() else {
            return;
        };
        self.go_to_adding_link = false;
        self.go_to_editing_idx = Some(idx);
        let s = self.language.strings();
        self.go_to_edit_label_input.update(cx, |i, cx| {
            i.set_value(item.label, window, cx);
            i.set_placeholder(s.extra_go_to_label_placeholder, window, cx);
        });
        self.go_to_edit_group_input.update(cx, |i, cx| {
            i.set_value(item.group, window, cx);
            i.set_placeholder(s.extra_go_to_group_placeholder, window, cx);
        });
        let handle = self.go_to_edit_label_input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn save_edit_go_to_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.go_to_editing_idx.take() else {
            return;
        };
        if let Some(entry) = self.extra_features.go_to_custom_items.get_mut(idx) {
            entry.label = self.go_to_edit_label_input.read(cx).value().trim().to_string();
            entry.group = self.go_to_edit_group_input.read(cx).value().trim().to_string();
            self.config.extra_features.go_to_custom_items =
                self.extra_features.go_to_custom_items.clone();
            let _ = self.config.save();
            self.sync_extra_go_to();
        }
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn cancel_edit_go_to_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_editing_idx = None;
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn move_go_to_item(&mut self, idx: usize, delta: isize, cx: &mut Context<Self>) {
        let len = self.extra_features.go_to_custom_items.len();
        let target = idx as isize + delta;
        if idx >= len || target < 0 || target as usize >= len {
            return;
        }
        self.extra_features.go_to_custom_items.swap(idx, target as usize);
        if self.go_to_editing_idx == Some(idx) {
            self.go_to_editing_idx = Some(target as usize);
        } else if self.go_to_editing_idx == Some(target as usize) {
            self.go_to_editing_idx = Some(idx);
        }
        self.config.extra_features.go_to_custom_items =
            self.extra_features.go_to_custom_items.clone();
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn remove_go_to_item(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx >= self.extra_features.go_to_custom_items.len() {
            return;
        }
        self.extra_features.go_to_custom_items.remove(idx);
        self.go_to_editing_idx = None;
        self.config.extra_features.go_to_custom_items =
            self.extra_features.go_to_custom_items.clone();
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_folders(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_folders = next;
        self.config.extra_features.go_to_folders = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_settings(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_settings = next;
        self.config.extra_features.go_to_settings = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_tools(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_tools = next;
        self.config.extra_features.go_to_tools = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_explorer(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_explorer = next;
        self.config.extra_features.go_to_explorer = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_desktop(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_desktop = next;
        self.config.extra_features.go_to_desktop = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_taskbar(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_taskbar = next;
        self.config.extra_features.go_to_taskbar = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(crate) fn toggle_extra_go_to_current_window(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.go_to_current_window = next;
        self.config.extra_features.go_to_current_window = next;
        let _ = self.config.save();
        self.sync_extra_go_to();
        cx.notify();
    }

    pub(super) fn sync_extra_taskbar_power(&self) {
        taskbar_menu::set_extra_taskbar_power(
            self.extra_features.taskbar_power_actions,
            self.extra_features.taskbar_window_actions,
            self.extra_features.taskbar_window_submenu,
            self.extra_features.taskbar_restart_explorer,
            self.extra_features.taskbar_restart_explorer_always,
            self.extra_features.taskbar_power_group,
        );
    }

    pub(crate) fn toggle_extra_taskbar_power_actions(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.taskbar_power_actions = next;
        self.config.extra_features.taskbar_power_actions = next;
        if next
            && !self.extra_features.taskbar_window_actions
            && !self.extra_features.taskbar_restart_explorer
            && !self.extra_features.taskbar_power_group
        {
            self.extra_features.taskbar_window_actions = true;
            self.config.extra_features.taskbar_window_actions = true;
            self.extra_features.taskbar_window_submenu = true;
            self.config.extra_features.taskbar_window_submenu = true;
            self.extra_features.taskbar_restart_explorer = true;
            self.config.extra_features.taskbar_restart_explorer = true;
        }
        let _ = self.config.save();
        self.sync_extra_taskbar_power();
        cx.notify();
    }

    pub(crate) fn toggle_extra_taskbar_window_actions(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.taskbar_window_actions = next;
        self.config.extra_features.taskbar_window_actions = next;
        let _ = self.config.save();
        self.sync_extra_taskbar_power();
        cx.notify();
    }

    pub(crate) fn toggle_extra_taskbar_window_submenu(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.taskbar_window_submenu = next;
        self.config.extra_features.taskbar_window_submenu = next;
        let _ = self.config.save();
        self.sync_extra_taskbar_power();
        cx.notify();
    }

    pub(crate) fn toggle_extra_taskbar_restart_explorer(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.taskbar_restart_explorer = next;
        self.config.extra_features.taskbar_restart_explorer = next;
        let _ = self.config.save();
        self.sync_extra_taskbar_power();
        cx.notify();
    }

    pub(crate) fn toggle_extra_taskbar_restart_explorer_always(
        &mut self,
        next: bool,
        cx: &mut Context<Self>,
    ) {
        self.extra_features.taskbar_restart_explorer_always = next;
        self.config.extra_features.taskbar_restart_explorer_always = next;
        let _ = self.config.save();
        self.sync_extra_taskbar_power();
        cx.notify();
    }

    pub(crate) fn toggle_extra_taskbar_power_group(&mut self, next: bool, cx: &mut Context<Self>) {
        self.extra_features.taskbar_power_group = next;
        self.config.extra_features.taskbar_power_group = next;
        let _ = self.config.save();
        self.sync_extra_taskbar_power();
        cx.notify();
    }

    pub(crate) fn toggle_adapt_accent(&mut self, next: bool, cx: &mut Context<Self>) {
        self.adapt_accent = next;
        self.config.adapt_accent = next;
        let _ = self.config.save();
        self.diagnostics.accent_palette = match self.adapt_accent_custom_color {
            Some(rgb) => Some(registry::WindowsAccentPalette::from_rgb(rgb)),
            None => registry::windows_accent_palette(),
        };
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_adapt_accent_custom_color(handle, self.adapt_accent_custom_color, cx);
            popup_menu::set_adapt_accent(handle, next, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_adapt_accent_custom_color(
        &mut self,
        custom_rgb: Option<[u8; 3]>,
        cx: &mut Context<Self>,
    ) {
        self.adapt_accent = true;
        self.adapt_accent_custom_color = custom_rgb;
        self.config.adapt_accent = true;
        self.config.adapt_accent_custom_color = custom_rgb;
        let _ = self.config.save();
        self.diagnostics.accent_palette = match custom_rgb {
            Some(rgb) => Some(registry::WindowsAccentPalette::from_rgb(rgb)),
            None => registry::windows_accent_palette(),
        };
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_adapt_accent_custom_color(handle, custom_rgb, cx);
            popup_menu::set_adapt_accent(handle, true, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_window_opacity(
        &mut self,
        opacity: u8,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let opacity = opacity.min(100);
        self.window_opacity = opacity;
        if persist {
            self.config.window_opacity = opacity;
            let _ = self.config.save();
        }
        cx.notify();
    }

    pub(crate) fn set_menu_opacity(
        &mut self,
        opacity: u8,
        persist: bool,
        cx: &mut Context<Self>,
    ) {
        let opacity = opacity.min(100);
        self.menu_opacity = opacity;
        if persist {
            self.config.menu_opacity = opacity;
            let _ = self.config.save();
        }
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_menu_opacity(handle, opacity, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_settings_content_width(
        &mut self,
        width: config::SettingsContentWidth,
        cx: &mut Context<Self>,
    ) {
        self.settings_content_width = width;
        self.config.settings_content_width = width;
        let _ = self.config.save();
        cx.notify();
    }

    pub(crate) fn toggle_quick_bar_icon_only(&mut self, next: bool, cx: &mut Context<Self>) {
        self.quick_bar_icon_only = next;
        self.config.quick_bar_icon_only = next;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_quick_bar_icon_only(handle, next, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_hotkey_hint_style(
        &mut self,
        style: config::HotkeyHintStyle,
        cx: &mut Context<Self>,
    ) {
        self.hotkey_hint_style = style;
        self.config.hotkey_hint_style = style;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_hotkey_hint_style(handle, style, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_menu_animation(
        &mut self,
        animation: config::MenuAnimation,
        cx: &mut Context<Self>,
    ) {
        self.menu_animation = animation;
        self.config.menu_animation = animation;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_menu_animation(handle, animation, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_animation_speed(
        &mut self,
        speed: config::AnimationSpeed,
        cx: &mut Context<Self>,
    ) {
        self.animation_speed = speed;
        self.config.animation_speed = speed;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_animation_speed(handle, speed, cx);
        }
        cx.notify();
    }

    pub(crate) fn set_edit_button_mode(
        &mut self,
        mode: config::EditButtonMode,
        cx: &mut Context<Self>,
    ) {
        self.edit_button_mode = mode;
        self.config.edit_button_mode = mode;
        let _ = self.config.save();
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_edit_button_mode(handle, mode, cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle_auto_startup(&mut self, next: bool, cx: &mut Context<Self>) {
        match registry::sync_auto_startup(next) {
            Ok(()) => {
                self.auto_startup = next;
                self.config.auto_startup = next;
                let _ = self.config.save();
                self.hook_error = None;
            }
            Err(err) => {
                self.hook_error = Some(err);
            }
        }
        cx.notify();
    }

    pub(crate) fn toggle_start_in_tray(&mut self, next: bool, cx: &mut Context<Self>) {
        self.start_in_tray = next;
        self.config.start_in_tray = next;
        let _ = self.config.save();
        cx.notify();
    }

    pub(crate) fn toggle_close_to_tray(&mut self, next: bool, cx: &mut Context<Self>) {
        self.close_to_tray = next;
        self.close_to_tray_flag.store(next, Ordering::Release);
        self.config.close_to_tray = next;
        let _ = self.config.save();
        cx.notify();
    }

    pub(crate) fn toggle_debug_logging(&mut self, next: bool, cx: &mut Context<Self>) {
        self.debug_logging = next;
        self.config.debug_logging = next;
        let _ = self.config.save();
        let _ = registry::sync_debug_logging(next);
        self.diagnostics.debug_log_bytes = registry::debug_log_size();
        cx.notify();
    }

    pub(crate) fn is_rtl(&self) -> bool {
        self.language.is_rtl() && self.rtl_layout
    }

    pub(crate) fn set_language_preference(
        &mut self,
        pref: i18n::LanguagePreference,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.language_pref = pref;
        self.language = pref.resolve();
        self.config.language = pref;
        let _ = self.config.save();
        i18n::set_active_language(self.language);
        self.tray.update_status(self.installed, self.enabled);
        let rtl = self.is_rtl();
        sync_layout_direction(rtl, cx);
        let popup = self.popup_window.clone();
        apply_font_preference(&self.font_pref, self.language, popup.as_ref(), cx);
        if let Some(handle) = popup.as_ref() {
            popup_menu::set_rtl(handle, rtl, cx);
        }
        let items = language_select_items(self.language);
        let lang_index = i18n::LanguagePreference::ALL
            .iter()
            .position(|&p| p == pref)
            .unwrap_or(0);
        self.language_select.update(cx, |select, cx| {
            select.set_items(items, cx);
            select.set_selected_index(Some(lang_index), cx);
        });
        self.rebuild_font_select(cx);
        cx.notify();
    }

    pub(super) fn rebuild_font_select(&mut self, cx: &mut Context<Self>) {
        let (options, labels, selected) =
            build_font_select_options(&self.font_pref, self.language, &self.system_fonts, cx);
        self.font_select_options = options;
        self.font_select.update(cx, |select, cx| {
            select.set_items(labels, cx);
            select.set_selected_index(Some(selected), cx);
        });
    }

    pub(crate) fn set_font_preference(
        &mut self,
        pref: config::FontPreference,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.font_pref = pref.clone();
        self.config.font = pref;
        let _ = self.config.save();
        let popup = self.popup_window.clone();
        let resolved = apply_font_preference(&self.font_pref, self.language, popup.as_ref(), cx);
        self.rebuild_font_select(cx);
        if let (Some(err), Some(_win)) = (resolved.error, window) {
            self.push_toast(
                HeroToast::error(err).title(self.language.strings().notif_font_failed),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn choose_font_file(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.picking_font_file {
            return;
        }
        let s = self.language.strings();
        let title = s.font_dialog_title.to_string();
        let filter_fonts = s.font_dialog_filter_fonts.to_string();
        let filter_all = s.font_dialog_filter_all.to_string();
        let owner_hwnd = self.main_hwnd_raw;
        self.picking_font_file = true;
        cx.notify();

        self._font_picker_task = Some(cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    fonts::pick_font_file_dialog(owner_hwnd, &title, &filter_fonts, &filter_all)
                })
                .await;

            let _ = this.update(cx, |app, cx| {
                app.picking_font_file = false;
                if let Some(path) = picked {
                    match fonts::load_font_file(&path, cx) {
                        Ok(family) => {
                            app.system_fonts = fonts::list_system_fonts(cx);
                            let pref = config::FontPreference::File {
                                path: path.to_string_lossy().into_owned(),
                                family,
                            };
                            app.set_font_preference(pref, None, cx);
                        }
                        Err(err) => {
                            let title = app.language.strings().notif_font_failed;
                            app.push_toast(HeroToast::error(err).title(title), cx);
                        }
                    }
                }
                app._font_picker_task = None;
                cx.notify();
            });
        }));
    }

    pub(crate) fn toggle_rtl_layout(&mut self, next: bool, cx: &mut Context<Self>) {
        self.rtl_layout = next;
        self.config.rtl_layout = next;
        let _ = self.config.save();
        let rtl = self.is_rtl();
        sync_layout_direction(rtl, cx);
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_rtl(handle, rtl, cx);
        }
        cx.notify();
    }

    pub(crate) fn push_toast(&self, toast: HeroToast, cx: &mut App) {
        self.toast_host.update(cx, |host, cx| host.push(toast, cx));
    }

    pub(crate) fn open_debug_log(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = registry::open_debug_log() {
            self.push_toast(
                HeroToast::error(err).title(self.language.strings().notif_hook_log),
                cx,
            );
        }
    }

    pub(crate) fn reset_taskbar_preview(&mut self, cx: &mut Context<Self>) {
        let d = config::Config::default();
        self.toggle_taskbar_hover_preview(d.taskbar_hover_preview, cx);
        self.set_taskbar_preview_layout(d.taskbar_preview_layout, cx);
        self.set_taskbar_preview_size(d.taskbar_preview_size, cx);
        self.set_taskbar_preview_delay(d.taskbar_preview_delay, cx);
        self.toggle_taskbar_preview_media(d.taskbar_preview_media, cx);
        self.toggle_taskbar_preview_pin_button(d.taskbar_preview_pin_button, cx);
        self.toggle_taskbar_preview_animate(d.taskbar_preview_animate, cx);
    }

    pub(crate) fn reset_general_surfaces(&mut self, cx: &mut Context<Self>) {
        let d = config::Config::default();
        self.toggle_taskbar_menus(d.taskbar_menus, cx);
        self.toggle_taskbar_app_menus(d.taskbar_app_menus, cx);
        self.reset_taskbar_preview(cx);
        self.toggle_notification_center_menus(d.notification_center_menus, cx);
        self.toggle_edit_box_menus(d.edit_box_menus, cx);
        self.toggle_explorer_bar_menus(d.explorer_bar_menus, cx);
    }

    pub(crate) fn reset_adapt_accent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = config::Config::default();
        self.adapt_accent_custom_color = d.adapt_accent_custom_color;
        self.config.adapt_accent_custom_color = d.adapt_accent_custom_color;
        self.adapt_accent_picker.update(cx, |p, cx| {
            p.set_color(crate::ui_tweaks::LYNX_BLUE_RGB, window, cx);
        });
        self.toggle_adapt_accent(d.adapt_accent, cx);
    }

    pub(crate) fn reset_solar_duotone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = config::Config::default();
        self.solar_duotone_custom_color = d.solar_duotone_custom_color;
        self.config.solar_duotone_custom_color = d.solar_duotone_custom_color;
        self.solar_duotone_picker.update(cx, |p, cx| {
            p.set_color(d.solar_duotone_custom_color, window, cx);
        });
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_solar_duotone_custom_color(handle, d.solar_duotone_custom_color, cx);
        }
        self.set_solar_duotone_color(d.solar_duotone_color, cx);
    }

    pub(crate) fn reset_appearance_icons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = config::Config::default();
        self.set_icon_pack(d.icon_pack, cx);
        self.set_solar_icon_style(d.solar_icon_style, cx);
        self.reset_solar_duotone(window, cx);
    }

    pub(crate) fn reset_appearance_layout(&mut self, cx: &mut Context<Self>) {
        let d = config::Config::default();
        self.set_menu_density(d.menu_density, cx);
        self.toggle_quick_bar_icon_only(d.quick_bar_icon_only, cx);
        self.set_hotkey_hint_style(d.hotkey_hint_style, cx);
        self.set_menu_animation(d.menu_animation, cx);
        self.set_animation_speed(d.animation_speed, cx);
    }

    pub(crate) fn reset_extra_copy_path(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_copy_path_submenu(d.copy_path_submenu, cx);
        self.set_extra_copy_path_default(d.copy_path_default, cx);
        self.toggle_extra_copy_path_dev_formats(d.copy_path_dev_formats, cx);
    }

    pub(crate) fn reset_extra_clipboard(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.reset_extra_copy_path(cx);
        self.toggle_extra_copy_relative_path(d.copy_relative_path, cx);
        self.toggle_extra_copy_file_hash(d.copy_file_hash, cx);
        self.toggle_extra_copy_file_contents(d.copy_file_contents, cx);
    }

    pub(crate) fn reset_extra_view(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_view_toggles(d.view_toggles, cx);
        self.toggle_extra_view_system_files(d.view_toggles_system_files, cx);
        self.toggle_extra_view_desktop(d.view_toggles_desktop, cx);
        self.toggle_extra_view_checkboxes(d.view_toggles_checkboxes, cx);
    }

    pub(crate) fn reset_extra_selection(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_quick_select(d.quick_select, cx);
        self.set_extra_quick_select_style(d.quick_select_style, cx);
        self.toggle_extra_quick_select_same_type(d.quick_select_same_type, cx);
        self.toggle_extra_quick_select_desktop(d.quick_select_desktop, cx);
    }

    pub(crate) fn reset_extra_attributes(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_file_attributes(d.file_attributes, cx);
        self.toggle_extra_file_attributes_dates(d.file_attributes_dates, cx);
        self.toggle_extra_file_attributes_touch(d.file_attributes_touch, cx);
        self.toggle_extra_file_attributes_size(d.file_attributes_size, cx);
    }

    pub(crate) fn reset_extra_folder_size_details(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_folder_size_show_size(d.folder_size_show_size, cx);
        self.toggle_extra_folder_size_show_files(d.folder_size_show_files, cx);
        self.toggle_extra_folder_size_show_folders(d.folder_size_show_folders, cx);
        self.toggle_extra_folder_size_show_items(d.folder_size_show_items, cx);
    }

    pub(crate) fn reset_extra_folder_size(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_folder_size(d.folder_size, cx);
        self.set_extra_folder_size_style(d.folder_size_style, cx);
        self.reset_extra_folder_size_details(cx);
    }

    pub(crate) fn reset_extra_utilities(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_quick_utilities(d.quick_utilities, cx);
        self.toggle_extra_util_change_ext(d.util_change_ext, cx);
        self.toggle_extra_util_new_templates(d.util_new_templates, cx);
        self.toggle_extra_util_folder_options(d.util_folder_options, cx);
        self.toggle_extra_util_take_ownership(d.util_take_ownership, cx);
        self.toggle_extra_util_reg_dll(d.util_reg_dll, cx);
        self.toggle_extra_util_unblock_file(d.util_unblock_file, cx);
    }

    pub(crate) fn reset_extra_taskbar_window(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_taskbar_window_actions(d.taskbar_window_actions, cx);
        self.toggle_extra_taskbar_window_submenu(d.taskbar_window_submenu, cx);
    }

    pub(crate) fn reset_extra_taskbar_restart(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_taskbar_restart_explorer(d.taskbar_restart_explorer, cx);
        self.toggle_extra_taskbar_restart_explorer_always(d.taskbar_restart_explorer_always, cx);
    }

    pub(crate) fn reset_extra_taskbar(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_taskbar_power_actions(d.taskbar_power_actions, cx);
        self.reset_extra_taskbar_window(cx);
        self.reset_extra_taskbar_restart(cx);
        self.toggle_extra_taskbar_power_group(d.taskbar_power_group, cx);
    }

    pub(crate) fn reset_go_to_surfaces(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_go_to_explorer(d.go_to_explorer, cx);
        self.toggle_extra_go_to_desktop(d.go_to_desktop, cx);
        self.toggle_extra_go_to_taskbar(d.go_to_taskbar, cx);
        self.toggle_extra_go_to_items(d.go_to_items, cx);
    }

    pub(crate) fn reset_go_to_builtins(&mut self, cx: &mut Context<Self>) {
        let d = config::ExtraFeatures::default();
        self.toggle_extra_go_to_drives(d.go_to_drives, cx);
        self.toggle_extra_go_to_quick_access(d.go_to_quick_access, cx);
        self.toggle_extra_go_to_folders(d.go_to_folders, cx);
        self.toggle_extra_go_to_settings(d.go_to_settings, cx);
        self.toggle_extra_go_to_tools(d.go_to_tools, cx);
        if !self.extra_features.go_to_hidden_builtins.is_empty() {
            self.extra_features.go_to_hidden_builtins.clear();
            self.config.extra_features.go_to_hidden_builtins.clear();
            let _ = self.config.save();
            self.sync_extra_go_to();
            cx.notify();
        }
    }

    pub(crate) fn reset_go_to_group(
        &mut self,
        group_idx: usize,
        defs: &'static [shell_go_to::BuiltinDef],
        cx: &mut Context<Self>,
    ) {
        let d = config::ExtraFeatures::default();
        match group_idx {
            0 => self.toggle_extra_go_to_folders(d.go_to_folders, cx),
            1 => self.toggle_extra_go_to_settings(d.go_to_settings, cx),
            _ => self.toggle_extra_go_to_tools(d.go_to_tools, cx),
        }
        self.show_all_go_to_builtins_in_group(defs, cx);
    }
}
