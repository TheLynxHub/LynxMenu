#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod config;
mod explorer_attach;
mod ext_prompt;
mod hash_toast;
mod fonts;
mod heroui;
mod i18n;
mod icons;
mod installer;
mod liquid_glass;
mod mui;
mod pipe_server;
mod popup_menu;
mod registry;
mod shell_go_to;
mod shell_host;
mod shell_menu;
mod shell_menu_cache;
mod shell_new;
mod shell_send_to;
mod shell_sources;
mod taskbar_menu;
mod taskbar_preview;
mod tray;
mod ui;
mod ui_tweaks;
mod updater;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    AppContext as _, Bounds, KeyBinding, TaskExt as _, WindowBackgroundAppearance, WindowBounds,
    actions, px, size,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::PCWSTR;

pub(crate) use app::{
    CacheSelection, ExtensionDiagRow, LynxMenuApp, apply_font_preference,
    apply_theme_preference, decode_brand_icon, extract_hwnd_raw, language_select_items,
    set_window_app_icon, set_window_dark_titlebar, sync_layout_direction,
};

actions!(
    lynxmenu,
    [
        NavGeneral,
        NavAppearance,
        NavMenuTools,
        NavGoTo,
        NavExtensions,
        NavSystem,
        NavUpdates,
        NavBack,
        OpenShortcuts,
        FocusSearch,
        ToggleSidebar,
        QuitApp,
    ]
);

struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    fn acquire(name: &str) -> Option<Self> {
        let name_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(name_w.as_ptr())) }.ok()?;
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            let _ = unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self(handle))
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

fn resolve_sentry_dsn(
    runtime: Option<String>,
    compile_time: Option<&'static str>,
) -> Option<String> {
    runtime
        .filter(|s| !s.is_empty())
        .or_else(|| compile_time.filter(|s| !s.is_empty()).map(str::to_owned))
}

fn init_sentry() -> sentry::ClientInitGuard {
    let dsn = resolve_sentry_dsn(
        std::env::var("SENTRY_DSN").ok(),
        option_env!("SENTRY_DSN"),
    );
    let release = std::env::var("SENTRY_RELEASE")
        .ok()
        .filter(|s| !s.is_empty())
        .map(std::borrow::Cow::Owned)
        .or_else(|| sentry::release_name!());
    let mut opts = sentry::ClientOptions::new()
        .maybe_release(release)
        .traces_sample_rate(if cfg!(debug_assertions) { 1.0 } else { 0.1 })
        .auto_session_tracking(true);
    if let Some(dsn) = dsn {
        opts = opts.dsn(&dsn);
    }
    sentry::init(opts)
}

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|a| a == shell_host::HOST_ARG)
    {
        shell_host::run_host();
        return;
    }

    if let Some(opts) = installer::detect_invocation() {
        installer::run_entrypoint(opts);
        return;
    }

    let is_autostart = std::env::args_os().any(|a| a == registry::AUTOSTART_ARG);

    // Prevent duplicate GUI/pipe instances in the same Windows session and focus the existing window.
    let Some(_instance_guard) = SingleInstanceGuard::acquire("Local\\LynxMenuSingleInstance") else {
        if !is_autostart {
            tray::notify_existing_instance();
        }
        return;
    };

    let _sentry_guard = init_sentry();
    let startup_tx = sentry::start_transaction(sentry::TransactionContext::new(
        "app.startup",
        "app.lifecycle",
    ));
    sentry::configure_scope(|scope| scope.set_span(Some(startup_tx.clone().into())));

    // Clean up any downloaded setup files and unlocked `.old.<pid>` DLLs from prior updates.
    updater::cleanup_temp_updates();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        installer::ops::cleanup_old_files(dir);
    }
    let post_update_restart = std::env::args_os().any(|a| a == updater::POST_UPDATE_RESTART_ARG);

    let cfg = config::Config::load();
    if cfg.auto_startup && !cfg!(debug_assertions) {
        let _ = registry::sync_auto_startup(true);
    }
    let _ = registry::sync_debug_logging(cfg.debug_logging);
    let _ = registry::sync_edit_box_menus(cfg.edit_box_menus);
    shell_menu::set_extra_view_toggles(
        cfg.extra_features.view_toggles,
        cfg.extra_features.view_toggles_system_files,
        cfg.extra_features.view_toggles_desktop,
        cfg.extra_features.view_toggles_checkboxes,
    );
    shell_menu::set_extra_copy_path(
        cfg.extra_features.copy_path_submenu,
        cfg.extra_features.copy_path_default,
        cfg.extra_features.copy_path_dev_formats,
    );
    shell_menu::set_extra_copy_relative_path(cfg.extra_features.copy_relative_path);
    shell_menu::set_extra_copy_file_hash(cfg.extra_features.copy_file_hash);
    shell_menu::set_extra_copy_file_contents(cfg.extra_features.copy_file_contents);
    shell_menu::set_extra_folder_size(
        cfg.extra_features.folder_size,
        cfg.extra_features.folder_size_style,
        cfg.extra_features.folder_size_show_size,
        cfg.extra_features.folder_size_show_files,
        cfg.extra_features.folder_size_show_folders,
        cfg.extra_features.folder_size_show_items,
    );
    shell_menu::set_extra_quick_select(
        cfg.extra_features.quick_select,
        cfg.extra_features.quick_select_style,
        cfg.extra_features.quick_select_same_type,
        cfg.extra_features.quick_select_desktop,
    );
    shell_menu::set_extra_file_attrs(
        cfg.extra_features.file_attributes,
        cfg.extra_features.file_attributes_dates,
        cfg.extra_features.file_attributes_touch,
        cfg.extra_features.file_attributes_size,
    );
    shell_menu::set_extra_quick_utils(
        cfg.extra_features.quick_utilities,
        cfg.extra_features.util_change_ext,
        cfg.extra_features.util_new_templates,
        cfg.extra_features.util_folder_options,
        cfg.extra_features.util_take_ownership,
        cfg.extra_features.util_reg_dll,
        cfg.extra_features.util_unblock_file,
    );
    shell_go_to::sync_config(&cfg.extra_features);
    taskbar_menu::set_extra_taskbar_power(
        cfg.extra_features.taskbar_power_actions,
        cfg.extra_features.taskbar_window_actions,
        cfg.extra_features.taskbar_window_submenu,
        cfg.extra_features.taskbar_restart_explorer,
        cfg.extra_features.taskbar_restart_explorer_always,
        cfg.extra_features.taskbar_power_group,
    );
    let initial_theme = cfg.theme;
    let initial_lang = cfg.language.resolve();
    let initial_rtl = initial_lang.is_rtl() && cfg.rtl_layout;
    i18n::set_active_language(initial_lang);
    let pipe_rx = pipe_server::start();

    sentry::logger_info!("LynxMenu started");
    startup_tx.finish();

    gpui_kit::application()
        .with_assets(icons::IconAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            sync_layout_direction(initial_rtl, cx);
            apply_theme_preference(initial_theme, None, cx);
            apply_font_preference(&cfg.font, initial_lang, None, cx);

            cx.bind_keys([
                KeyBinding::new("ctrl-1", NavGeneral, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-2", NavAppearance, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-3", NavMenuTools, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-4", NavGoTo, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-5", NavExtensions, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-6", NavSystem, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-7", NavUpdates, Some("LynxMenuApp")),
                KeyBinding::new("alt-left", NavBack, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-/", OpenShortcuts, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-k", FocusSearch, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-f", FocusSearch, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-b", ToggleSidebar, Some("LynxMenuApp")),
                KeyBinding::new("ctrl-q", QuitApp, Some("LynxMenuApp")),
            ]);

            let max_window_size = cx.primary_display().map(|d| {
                let s = d.visible_bounds().size;
                [
                    f32::from(s.width).max(0.0) as u32,
                    f32::from(s.height).max(0.0) as u32,
                ]
            });
            let initial_window_size =
                config::resolve_settings_window_size(cfg.settings_window_size, max_window_size);
            let bounds = Bounds::centered(
                None,
                size(
                    px(initial_window_size[0] as f32),
                    px(initial_window_size[1] as f32),
                ),
                cx,
            );
            let mut options = TitleBar::window_options();
            options.window_bounds = Some(WindowBounds::Windowed(bounds));
            options.window_min_size = Some(size(
                px(config::MIN_SETTINGS_WINDOW_SIZE[0] as f32),
                px(config::MIN_SETTINGS_WINDOW_SIZE[1] as f32),
            ));
            if let Some(titlebar) = options.titlebar.as_mut() {
                titlebar.title = Some("LynxMenu".into());
            }
            // Reveal only after DWM Acrylic and the first frame are ready (avoids transparent flash).
            options.focus = false;
            options.show = false;
            options.is_resizable = true;
            options.window_background = WindowBackgroundAppearance::Blurred;

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| {
                    LynxMenuApp::new(
                        cfg,
                        pipe_rx,
                        post_update_restart,
                        initial_window_size,
                        window,
                        cx,
                    )
                })
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod tests {
    use super::{SingleInstanceGuard, resolve_sentry_dsn};

    #[test]
    fn resolve_sentry_dsn_prefers_non_empty_runtime_then_compile_time() {
        assert_eq!(
            resolve_sentry_dsn(Some("https://rt@example.com/1".into()), Some("https://ct@example.com/2")),
            Some("https://rt@example.com/1".into())
        );
        assert_eq!(
            resolve_sentry_dsn(Some(String::new()), Some("https://ct@example.com/2")),
            Some("https://ct@example.com/2".into())
        );
        assert_eq!(resolve_sentry_dsn(None, Some("")), None);
        assert_eq!(resolve_sentry_dsn(None, None), None);
    }

    #[test]
    fn single_instance_guard_blocks_duplicate_until_dropped() {
        let name = format!("Local\\LynxMenuSingleInstanceTest-{}", std::process::id());
        let first = SingleInstanceGuard::acquire(&name);
        assert!(first.is_some(), "first acquisition should succeed");
        assert!(
            SingleInstanceGuard::acquire(&name).is_none(),
            "second acquisition while held should return None"
        );
        drop(first);
        assert!(
            SingleInstanceGuard::acquire(&name).is_some(),
            "acquisition after drop should succeed again"
        );
    }
}
