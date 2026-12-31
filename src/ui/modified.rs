use crate::config::{Config, ExtraFeatures};
use crate::LynxMenuApp;

/// Returns the default `Config` baseline used to detect modified settings in the UI.
#[inline]
pub(super) fn default_cfg() -> Config {
    Config::default()
}

pub(super) fn taskbar_preview_modified(app: &LynxMenuApp) -> bool {
    let d = default_cfg();
    app.taskbar_hover_preview != d.taskbar_hover_preview
        || app.taskbar_preview_layout != d.taskbar_preview_layout
        || app.taskbar_preview_size != d.taskbar_preview_size
        || app.taskbar_preview_delay != d.taskbar_preview_delay
        || app.taskbar_preview_media != d.taskbar_preview_media
        || app.taskbar_preview_pin_button != d.taskbar_preview_pin_button
        || app.taskbar_preview_animate != d.taskbar_preview_animate
}

pub(super) fn general_surfaces_modified(app: &LynxMenuApp) -> bool {
    let d = default_cfg();
    app.taskbar_menus != d.taskbar_menus
        || app.taskbar_app_menus != d.taskbar_app_menus
        || taskbar_preview_modified(app)
        || app.notification_center_menus != d.notification_center_menus
        || app.edit_box_menus != d.edit_box_menus
        || app.explorer_bar_menus != d.explorer_bar_menus
}

pub(super) fn appearance_icons_modified(app: &LynxMenuApp) -> bool {
    let d = default_cfg();
    app.icon_pack != d.icon_pack
        || app.solar_icon_style != d.solar_icon_style
        || app.solar_duotone_color != d.solar_duotone_color
        || app.solar_duotone_custom_color != d.solar_duotone_custom_color
}

pub(super) fn appearance_layout_modified(app: &LynxMenuApp) -> bool {
    let d = default_cfg();
    app.menu_density != d.menu_density
        || app.quick_bar_icon_only != d.quick_bar_icon_only
        || app.hotkey_hint_style != d.hotkey_hint_style
        || app.menu_animation != d.menu_animation
        || app.animation_speed != d.animation_speed
}

pub(super) fn extra_clipboard_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.copy_path_submenu != d.copy_path_submenu
        || extra.copy_path_default != d.copy_path_default
        || extra.copy_path_dev_formats != d.copy_path_dev_formats
        || extra.copy_relative_path != d.copy_relative_path
        || extra.copy_file_hash != d.copy_file_hash
        || extra.copy_file_contents != d.copy_file_contents
}

pub(super) fn extra_view_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.view_toggles != d.view_toggles
        || extra.view_toggles_system_files != d.view_toggles_system_files
        || extra.view_toggles_desktop != d.view_toggles_desktop
        || extra.view_toggles_checkboxes != d.view_toggles_checkboxes
}

pub(super) fn extra_selection_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.quick_select != d.quick_select
        || extra.quick_select_style != d.quick_select_style
        || extra.quick_select_same_type != d.quick_select_same_type
        || extra.quick_select_desktop != d.quick_select_desktop
}

pub(super) fn extra_attributes_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.file_attributes != d.file_attributes
        || extra.file_attributes_dates != d.file_attributes_dates
        || extra.file_attributes_touch != d.file_attributes_touch
        || extra.file_attributes_size != d.file_attributes_size
}

pub(super) fn extra_folder_size_details_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.folder_size_show_size != d.folder_size_show_size
        || extra.folder_size_show_files != d.folder_size_show_files
        || extra.folder_size_show_folders != d.folder_size_show_folders
        || extra.folder_size_show_items != d.folder_size_show_items
}

pub(super) fn extra_folder_size_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.folder_size != d.folder_size
        || extra.folder_size_style != d.folder_size_style
        || extra_folder_size_details_modified(extra)
}

pub(super) fn extra_utilities_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.quick_utilities != d.quick_utilities
        || extra.util_change_ext != d.util_change_ext
        || extra.util_new_templates != d.util_new_templates
        || extra.util_folder_options != d.util_folder_options
        || extra.util_take_ownership != d.util_take_ownership
        || extra.util_reg_dll != d.util_reg_dll
        || extra.util_unblock_file != d.util_unblock_file
}

pub(super) fn extra_taskbar_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.taskbar_power_actions != d.taskbar_power_actions
        || extra.taskbar_window_actions != d.taskbar_window_actions
        || extra.taskbar_window_submenu != d.taskbar_window_submenu
        || extra.taskbar_restart_explorer != d.taskbar_restart_explorer
        || extra.taskbar_restart_explorer_always != d.taskbar_restart_explorer_always
        || extra.taskbar_power_group != d.taskbar_power_group
}

pub(super) fn go_to_surfaces_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.go_to_explorer != d.go_to_explorer
        || extra.go_to_desktop != d.go_to_desktop
        || extra.go_to_taskbar != d.go_to_taskbar
        || extra.go_to_items != d.go_to_items
}

pub(super) fn go_to_custom_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.go_to_custom_items != d.go_to_custom_items
        || extra.go_to_hide_missing != d.go_to_hide_missing
}

pub(super) fn go_to_builtins_modified(extra: &ExtraFeatures) -> bool {
    let d = ExtraFeatures::default();
    extra.go_to_drives != d.go_to_drives
        || extra.go_to_quick_access != d.go_to_quick_access
        || extra.go_to_folders != d.go_to_folders
        || extra.go_to_settings != d.go_to_settings
        || extra.go_to_tools != d.go_to_tools
        || !extra.go_to_hidden_builtins.is_empty()
}
