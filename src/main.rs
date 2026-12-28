#![cfg_attr(not(test), windows_subsystem = "windows")]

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
mod tray;
mod ui;
mod ui_tweaks;
mod updater;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use gpui_kit::base::LayoutDirection;
use gpui_kit::component::{
    ActiveTheme as _, Theme, ThemeMode, TitleBar, WindowExt as _,
    input::{InputEvent, InputState},
    notification::Notification,
    slider::{SliderEvent, SliderState},
};
use heroui::{
    HeroAlertDialog, HeroColorPickerEvent, HeroColorPickerState, HeroSelectEvent, HeroSelectState,
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, FocusHandle, Focusable as _,
    Image, ImageFormat, IntoElement, KeyBinding, Render, RenderImage, Subscription, Task,
    TaskExt as _, Window, WindowBackgroundAppearance, WindowBounds, actions, px, size,
};
use lynxmenu_protocol::{MenuEntry, MenuRequest, TPM_ALIGN_BOTTOM};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsIconic, IsWindowVisible, LR_DEFAULTSIZE,
    LR_SHARED, LoadImageW, SM_CXSMICON, SM_CYSMICON, SW_HIDE, SW_RESTORE, SW_SHOW, SendMessageW,
    SetForegroundWindow, ShowWindow, WM_SETICON,
};
use windows::core::{BOOL, PCWSTR};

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

fn sync_layout_direction(rtl: bool, cx: &mut App) {
    let dir = if rtl {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    };
    dir.set_global(cx);
}

const APP_ICON_ICO: &[u8] = include_bytes!("../assets/icons/lynxmenu.ico");

fn menu_context_for_target(target: &shell_menu::ExplorerTarget) -> &'static str {
    if target.selected.is_empty() {
        return if target.is_desktop {
            "desktop_bg"
        } else {
            "folder_bg"
        };
    }
    if target.selected.len() > 1 {
        return if target.selected.iter().all(|p| p.is_dir()) {
            "multi_folder"
        } else {
            "multi_file"
        };
    }
    let path = &target.selected[0];
    if path.parent().is_none() && path.is_dir() {
        "drive"
    } else if path.is_dir() {
        "folder"
    } else {
        "file"
    }
}

fn menu_context_for_request(req: &MenuRequest) -> &'static str {
    let mut has_bg_verb = false;
    let mut has_open = false;
    let mut has_recycle = false;
    let mut has_restore = false;
    let mut has_drive = false;
    let mut has_sysmenu = false;
    for entry in &req.items {
        let label = match entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label,
            MenuEntry::Separator => continue,
        };
        let norm = shell_menu::normalize_label(label);
        match norm.as_str() {
            "view" | "sort by" | "group by" | "refresh" | "add a network location" => {
                has_bg_verb = true;
            }
            "open" | "select" => has_open = true,
            "empty recycle bin" => has_recycle = true,
            "format" | "eject" => has_drive = true,
            "restore" => {
                has_restore = true;
                has_sysmenu = true;
            }
            "minimize" | "maximize" => has_sysmenu = true,
            _ => {}
        }
    }
    if !req.is_shell_menu {
        if has_sysmenu { "sysmenu" } else { "tray" }
    } else if has_bg_verb && !has_open {
        "virtual_bg"
    } else if has_recycle {
        "recycle_bin"
    } else if has_restore && !has_open {
        "recycle_bin_item"
    } else if has_drive {
        "drive"
    } else {
        "shell_item"
    }
}

pub(crate) fn apply_font_preference(
    pref: &config::FontPreference,
    lang: i18n::Language,
    popup_window: Option<&popup_menu::PopupWindow>,
    cx: &mut App,
) -> fonts::ResolvedFont {
    let resolved = fonts::resolve_font_preference(pref, lang, cx);
    let font = resolved.family.clone();
    Theme::update(cx, |theme| {
        theme.font_family = font.clone();
    });
    if let Some(handle) = popup_window {
        popup_menu::set_font_family(handle, font, cx);
    }
    resolved
}

pub(crate) fn apply_theme_preference(
    pref: registry::ThemePreference,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    let preserved_font = Theme::global(cx).font_family.clone();
    match pref {
        registry::ThemePreference::System => Theme::sync_system_appearance(window, cx),
        registry::ThemePreference::Light => Theme::change(ThemeMode::Light, window, cx),
        registry::ThemePreference::Dark => Theme::change(ThemeMode::Dark, window, cx),
    }
    Theme::update(cx, |theme| {
        theme.tokens.background = theme.transparent.into();
        ui_tweaks::apply_theme(theme);
        if !preserved_font.is_empty() && preserved_font.as_ref() != ".SystemUIFont" {
            theme.font_family = preserved_font;
        }
    });
}

pub(crate) fn set_window_dark_titlebar(window: &Window, dark: bool) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    let use_dark = BOOL::from(dark);
    let backdrop: DWM_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW;
    // Clear GPUI's transparent SetWindowCompositionAttribute blur before switching to DWM Acrylic.
    popup_menu::disable_accent_blur(hwnd);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const use_dark).cast(),
            size_of::<BOOL>() as u32,
        );
        // Re-apply the system backdrop so DWM refreshes Light/Dark Acrylic immediately.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop).cast(),
            size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
    }
}

pub(crate) fn extract_hwnd_raw(window: &Window) -> isize {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return 0;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return 0;
    };
    win32.hwnd.get()
}

fn capture_settings_window_size(window: &Window) -> Option<[u32; 2]> {
    let size = window.window_bounds().get_bounds().size;
    let w = f32::from(size.width).round();
    let h = f32::from(size.height).round();
    if w.is_finite()
        && h.is_finite()
        && w >= config::MIN_SETTINGS_WINDOW_SIZE[0] as f32
        && h >= config::MIN_SETTINGS_WINDOW_SIZE[1] as f32
    {
        Some([w as u32, h as u32])
    } else {
        None
    }
}

fn uncloak_after_present(
    window: &mut Window,
    hwnd_raw: isize,
    remaining_frames: u8,
    retries: u8,
) {
    if hwnd_raw == 0 {
        return;
    }
    window.on_next_frame(move |window, _cx| {
        let hwnd = HWND(hwnd_raw as *mut _);
        let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        if !visible {
            if retries > 0 {
                window.refresh();
                uncloak_after_present(window, hwnd_raw, remaining_frames, retries - 1);
            } else {
                popup_menu::set_cloaked(hwnd, false);
            }
            return;
        }
        if remaining_frames > 1 {
            window.refresh();
            uncloak_after_present(window, hwnd_raw, remaining_frames - 1, retries);
            return;
        }
        popup_menu::keep_backdrop_active(hwnd);
        popup_menu::set_cloaked(hwnd, false);
    });
}

fn show_main_window(main_window: AnyWindowHandle, hwnd_raw: isize, cx: &mut App) {
    let was_hidden =
        hwnd_raw != 0 && !unsafe { IsWindowVisible(HWND(hwnd_raw as *mut _)).as_bool() };
    if was_hidden {
        let hwnd = HWND(hwnd_raw as *mut _);
        popup_menu::set_cloaked(hwnd, true);
        popup_menu::keep_backdrop_active(hwnd);
    }
    let _ = main_window.update(cx, |_, window, _| {
        // Queue activate_window first so GPUI applies initial centered placement before SW_SHOW.
        window.activate_window();
        window.refresh();
        if was_hidden {
            uncloak_after_present(window, hwnd_raw, 2, 16);
        }
    });
    if hwnd_raw != 0 {
        cx.foreground_executor()
            .spawn(async move {
                let hwnd = HWND(hwnd_raw as *mut _);
                unsafe {
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    } else if !IsWindowVisible(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                    }
                    let _ = SetForegroundWindow(hwnd);
                }
            })
            .detach();
    }
}

fn hide_main_window(hwnd_raw: isize, cx: &App) {
    if hwnd_raw == 0 {
        return;
    }
    cx.foreground_executor()
        .spawn(async move {
            let hwnd = HWND(hwnd_raw as *mut _);
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        })
        .detach();
}

pub(crate) fn set_window_app_icon(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    unsafe {
        let Ok(hinstance) = GetModuleHandleW(None) else {
            return;
        };
        if let Ok(big) = LoadImageW(
            Some(hinstance.into()),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        ) {
            let small = LoadImageW(
                Some(hinstance.into()),
                PCWSTR(1 as *const u16),
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            )
            .unwrap_or(big);
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(big.0 as isize)),
            );
            SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(small.0 as isize)),
            );
        }
    }
}

pub(crate) fn language_select_items(active: i18n::Language) -> Vec<String> {
    i18n::LanguagePreference::ALL
        .iter()
        .map(|pref| pref.display_label(active))
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FontOption {
    Default,
    SystemUi,
    CustomFile { path: String, family: String },
    System(String),
}

fn build_font_select_options(
    pref: &config::FontPreference,
    lang: i18n::Language,
    system_fonts: &[String],
    cx: &App,
) -> (Vec<FontOption>, Vec<String>, usize) {
    let s = lang.strings();
    let default_font = fonts::resolve_language_default_font(lang, cx);
    let windows_font = fonts::resolve_windows_ui_font(cx);

    let mut options = Vec::with_capacity(system_fonts.len() + 3);
    let mut labels = Vec::with_capacity(system_fonts.len() + 3);

    options.push(FontOption::SystemUi);
    labels.push(format!("{} — {}", s.font_windows_default_label, windows_font));

    let has_distinct_default = !default_font.eq_ignore_ascii_case(&windows_font);
    if has_distinct_default {
        options.push(FontOption::Default);
        labels.push(format!("{default_font} ({})", s.font_default_label));
    }

    let mut custom_index = None;
    if let config::FontPreference::File { path, family } = pref {
        let display_family = if !family.trim().is_empty() {
            family.as_str()
        } else {
            std::path::Path::new(path)
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or(path.as_str())
        };
        custom_index = Some(options.len());
        options.push(FontOption::CustomFile {
            path: path.clone(),
            family: family.clone(),
        });
        labels.push(format!("{} ({})", display_family, s.font_custom_file_tag));
    }

    for family in system_fonts {
        options.push(FontOption::System(family.clone()));
        labels.push(family.clone());
    }

    let selected = match pref {
        config::FontPreference::SystemUi => 0,
        config::FontPreference::Default => usize::from(has_distinct_default),
        config::FontPreference::File { .. } => custom_index.unwrap_or(0),
        config::FontPreference::System { family } => options
            .iter()
            .position(|opt| matches!(opt, FontOption::System(f) if f.eq_ignore_ascii_case(family)))
            .unwrap_or(0),
    };

    (options, labels, selected)
}

pub(crate) fn decode_brand_icon(cx: &App) -> Option<Arc<RenderImage>> {
    Image::from_bytes(ImageFormat::Ico, APP_ICON_ICO.to_vec())
        .to_image_data(cx.svg_renderer())
        .ok()
}

#[derive(Clone, Debug)]
pub(crate) struct ExtensionDiagRow {
    pub clsid: String,
    pub name: String,
    pub last_elapsed_us: Option<u64>,
    pub is_local_server: bool,
    pub blocked: bool,
}

const MAX_EXT_DIAG_ROWS: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CacheSelection {
    pub menu_snapshots: bool,
    pub learned: bool,
    pub icons: bool,
    pub warm_files: bool,
    pub system_lists: bool,
}

impl CacheSelection {
    pub const ALL: Self = Self {
        menu_snapshots: true,
        learned: true,
        icons: true,
        warm_files: true,
        system_lists: true,
    };

    pub const TOTAL_KINDS: usize = 5;

    pub fn selected_count(self) -> usize {
        usize::from(self.menu_snapshots)
            + usize::from(self.learned)
            + usize::from(self.icons)
            + usize::from(self.warm_files)
            + usize::from(self.system_lists)
    }

    pub fn any(self) -> bool {
        self.selected_count() > 0
    }

    pub fn all(self) -> bool {
        self.selected_count() == Self::TOTAL_KINDS
    }

    pub fn set_all(&mut self, checked: bool) {
        *self = if checked { Self::ALL } else { Self::default() };
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CacheSizes {
    pub menu_snapshots: u64,
    pub learned: u64,
    pub icons: u64,
    pub warm_files: u64,
}

impl CacheSizes {
    pub fn collect() -> Self {
        Self {
            menu_snapshots: shell_menu_cache::cache_bytes(),
            learned: shell_host::learned::cache_bytes(),
            icons: shell_menu::terminal_icon_cache_bytes(),
            warm_files: shell_host::warm_cache_bytes(),
        }
    }

    pub fn total_bytes(self) -> u64 {
        self.menu_snapshots + self.learned + self.icons + self.warm_files
    }
}

pub(crate) struct LynxMenuApp {
    config: config::Config,
    pub(crate) active_page: ui::AppPage,
    pub(crate) appearance_subpage: Option<ui::AppearanceSubPage>,
    pub(crate) menu_tools_subpage: Option<ui::MenuToolsSubPage>,
    pub(crate) go_to_subpage: Option<ui::GoToSubPage>,
    pub(crate) system_subpage: Option<ui::SystemSubPage>,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) sidebar_search_input: Entity<InputState>,
    pub(crate) sidebar_search_query: String,
    pub(crate) sidebar_search_highlight: usize,
    pub(crate) sidebar_scroll: gpui_kit::ScrollHandle,
    shortcuts_dialog_id: Option<gpui_kit::component::dialog::DialogId>,
    pub(crate) installed: bool,
    pub(crate) enabled: bool,
    pub(crate) taskbar_menus: bool,
    pub(crate) notification_center_menus: bool,
    pub(crate) explorer_bar_menus: bool,
    pub(crate) edit_box_menus: bool,
    pub(crate) general_surfaces_expanded: bool,
    pub(crate) extra_features: config::ExtraFeatures,
    pub(crate) go_to_builtin_groups_expanded: [bool; 3],
    pub(crate) go_to_adding_link: bool,
    pub(crate) go_to_link_path_input: Entity<InputState>,
    pub(crate) go_to_link_label_input: Entity<InputState>,
    pub(crate) go_to_link_group_input: Entity<InputState>,
    pub(crate) go_to_editing_idx: Option<usize>,
    pub(crate) go_to_edit_label_input: Entity<InputState>,
    pub(crate) go_to_edit_group_input: Entity<InputState>,
    pub(crate) go_to_picking_item: bool,
    pub(crate) language_pref: i18n::LanguagePreference,
    pub(crate) language: i18n::Language,
    pub(crate) rtl_layout: bool,
    pub(crate) language_select: Entity<HeroSelectState>,
    pub(crate) font_pref: config::FontPreference,
    pub(crate) font_select: Entity<HeroSelectState>,
    font_select_options: Vec<FontOption>,
    system_fonts: Vec<String>,
    pub(crate) picking_font_file: bool,
    pub(crate) settings_io_busy: bool,
    pub(crate) theme_pref: registry::ThemePreference,
    pub(crate) menu_theme: config::MenuTheme,
    pub(crate) icon_pack: config::IconPack,
    pub(crate) solar_icon_style: config::SolarIconStyle,
    pub(crate) solar_duotone_color: config::SolarDuotoneColor,
    pub(crate) solar_duotone_custom_color: [u8; 3],
    pub(crate) solar_duotone_picker: Entity<HeroColorPickerState>,
    pub(crate) adapt_accent: bool,
    pub(crate) adapt_accent_custom_color: Option<[u8; 3]>,
    pub(crate) adapt_accent_picker: Entity<HeroColorPickerState>,
    pub(crate) window_opacity: u8,
    pub(crate) menu_opacity: u8,
    pub(crate) window_opacity_slider: Entity<SliderState>,
    pub(crate) menu_opacity_slider: Entity<SliderState>,
    pub(crate) menu_density: registry::MenuDensity,
    pub(crate) quick_bar_icon_only: bool,
    pub(crate) hotkey_hint_style: config::HotkeyHintStyle,
    pub(crate) menu_animation: config::MenuAnimation,
    pub(crate) animation_speed: config::AnimationSpeed,
    pub(crate) edit_button_mode: config::EditButtonMode,
    pub(crate) auto_startup: bool,
    pub(crate) start_in_tray: bool,
    pub(crate) close_to_tray: bool,
    pub(crate) debug_logging: bool,
    pub(crate) auto_check_updates: bool,
    pub(crate) auto_download_updates: bool,
    pub(crate) post_update_restart_prompt: bool,
    pub(crate) update_state: updater::UpdateState,
    pub(crate) diagnostics: registry::DiagnosticsSnapshot,
    pub(crate) cache_selection: CacheSelection,
    pub(crate) cache_sizes: CacheSizes,
    pub(crate) ext_timings: Vec<ExtensionDiagRow>,
    pub(crate) ext_timings_scroll: gpui_kit::ScrollHandle,
    pub(crate) ext_filter: ui::ExtensionFilter,
    pub(crate) ext_sort_col: ui::ExtensionSortColumn,
    pub(crate) ext_sort_dir: heroui::HeroTableSortDirection,
    pub(crate) ext_search_input: Entity<InputState>,
    pub(crate) ext_search_query: String,
    window_visible: bool,
    pub(crate) brand_icon: Option<Arc<RenderImage>>,
    pub(crate) focus_handle: FocusHandle,
    close_to_tray_flag: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    main_window: AnyWindowHandle,
    main_hwnd_raw: isize,
    last_window_size: [u32; 2],
    window_size_dirty: bool,
    tray: Arc<tray::TrayHandle>,
    pub(crate) hook_error: Option<String>,
    pub(crate) restarting_explorer: bool,
    pub(crate) popup_window: Option<popup_menu::PopupWindow>,
    shell_backend: Arc<shell_menu::ShellBackend>,
    _appearance_sub: Subscription,
    _activation_sub: Subscription,
    _window_bounds_sub: Subscription,
    _language_sub: Subscription,
    _font_sub: Subscription,
    _window_opacity_sub: Subscription,
    _menu_opacity_sub: Subscription,
    _solar_duotone_picker_sub: Subscription,
    _adapt_accent_picker_sub: Subscription,
    _sidebar_search_sub: Subscription,
    _ext_search_sub: Subscription,
    _go_to_input_subs: Vec<Subscription>,
    _pipe_task: Task<()>,
    _more_task: Task<()>,
    _submenu_task: Task<()>,
    _send_to_task: Task<()>,
    _taskbar_task: Task<()>,
    _tray_task: Task<()>,
    _restart_task: Option<Task<()>>,
    _attach_poll_task: Option<Task<()>>,
    _font_picker_task: Option<Task<()>>,
    _settings_io_task: Option<Task<()>>,
    _update_auto_task: Task<()>,
    _update_action_task: Option<Task<()>>,
    _window_size_save_task: Option<Task<()>>,
}

impl LynxMenuApp {
    fn new(
        config: config::Config,
        rx: async_channel::Receiver<pipe_server::PipeEvent>,
        post_update_restart_prompt: bool,
        initial_window_size: [u32; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ = registry::sync_win11_classic_override(true);
        let installed = registry::is_hook_installed();
        let enabled = registry::is_enabled();
        let taskbar_menus = config.taskbar_menus;
        let notification_center_menus = config.notification_center_menus;
        let explorer_bar_menus = config.explorer_bar_menus;
        let edit_box_menus = config.edit_box_menus;
        let extra_features = config.extra_features.clone();
        let language_pref = config.language;
        let language = language_pref.resolve();
        let rtl_layout = config.rtl_layout;
        let font_pref = config.font.clone();
        i18n::set_active_language(language);
        let adapt_accent = config.adapt_accent;
        let adapt_accent_custom_color = config.adapt_accent_custom_color;
        let window_opacity = config.window_opacity.min(100);
        let menu_opacity = config.menu_opacity.min(100);
        let menu_density = config.menu_density;
        let quick_bar_icon_only = config.quick_bar_icon_only;
        let hotkey_hint_style = config.hotkey_hint_style;
        let menu_animation = config.menu_animation;
        let animation_speed = config.animation_speed;
        let edit_button_mode = config.edit_button_mode;
        let auto_startup = config.auto_startup;
        let start_in_tray = config.start_in_tray;
        let close_to_tray = config.close_to_tray;
        let debug_logging = config.debug_logging;
        let auto_check_updates = config.auto_check_updates;
        let auto_download_updates = config.auto_download_updates;
        let theme_pref = config.theme;
        let menu_theme = config.menu_theme;
        let icon_pack = config.icon_pack;
        let solar_icon_style = config.solar_icon_style;
        let solar_duotone_color = config.solar_duotone_color;
        let solar_duotone_custom_color = config.solar_duotone_custom_color;
        let diagnostics = registry::collect_diagnostics();
        let brand_icon = decode_brand_icon(cx);
        let focus_handle = cx.focus_handle();
        let close_to_tray_flag = Arc::new(AtomicBool::new(close_to_tray));
        let force_quit = Arc::new(AtomicBool::new(false));
        let main_window = Window::window_handle(window);
        let main_hwnd_raw = extract_hwnd_raw(window);

        let (tray_handle, tray_rx) = tray::TrayHandle::start(installed, enabled);
        let hash_toast_rx = hash_toast::init();
        let tray = Arc::new(tray_handle);

        let close_flag_cb = Arc::clone(&close_to_tray_flag);
        let force_quit_cb = Arc::clone(&force_quit);
        let tray_cb = Arc::clone(&tray);
        let weak_close = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let _ = weak_close.update(cx, |app, _| {
                app.flush_window_size_save(Some(window));
                if !force_quit_cb.load(Ordering::Acquire) && close_flag_cb.load(Ordering::Acquire) {
                    app.window_visible = false;
                    app.sync_profiling_state();
                }
            });
            let ctrl_held = unsafe { (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
            if !force_quit_cb.load(Ordering::Acquire)
                && !ctrl_held
                && close_flag_cb.load(Ordering::Acquire)
                && main_hwnd_raw != 0
            {
                hide_main_window(main_hwnd_raw, cx);
                return false;
            }
            let _ = registry::sync_win11_classic_override(false);
            tray_cb.shutdown();
            cx.quit();
            true
        });

        set_window_dark_titlebar(window, cx.theme().is_dark());
        set_window_app_icon(window);
        if !start_in_tray || post_update_restart_prompt {
            if main_hwnd_raw != 0 {
                let hwnd = HWND(main_hwnd_raw as *mut _);
                popup_menu::set_cloaked(hwnd, true);
                popup_menu::keep_backdrop_active(hwnd);
            }
            window.focus(&focus_handle, cx);
            window.activate_window();
            uncloak_after_present(window, main_hwnd_raw, 2, 16);
        }

        let appearance_sub = cx.observe_window_appearance(window, |this, window, cx| {
            this.diagnostics.accent_palette = match this.adapt_accent_custom_color {
                Some(rgb) => Some(registry::WindowsAccentPalette::from_rgb(rgb)),
                None => registry::windows_accent_palette(),
            };
            if this.theme_pref == registry::ThemePreference::System {
                apply_theme_preference(this.theme_pref, Some(window), cx);
                set_window_dark_titlebar(window, cx.theme().is_dark());
                if let Some(handle) = this.popup_window.as_ref() {
                    popup_menu::sync_popup_theme(handle, cx);
                }
                cx.notify();
            }
        });

        explorer_attach::start_watcher();
        let taskbar_rx = taskbar_menu::start(
            installed && enabled && taskbar_menus,
            installed && enabled && notification_center_menus,
            installed && enabled && explorer_bar_menus,
        );

        let initial_profile = config.active_menu_profile();
        let (backend, more_rx, submenu_rx, send_to_rx) =
            shell_menu::ShellBackend::start(initial_profile.blocked_extensions.clone());
        let shell_backend = Arc::new(backend);
        // Kick off background ShellNew scan immediately so the first right-click's "New" is hot.
        let _ = shell_new::cached_or_refresh();

        let weak_warm = cx.weak_entity();
        let initial_compact = menu_density.is_compact();
        let initial_rtl = language.is_rtl() && rtl_layout;
        let initial_font = fonts::resolve_font_preference(&font_pref, language, cx).family;
        let backend_fill = Arc::clone(&shell_backend);
        popup_menu::warm_up_popup(
            move |handle, cx| {
                popup_menu::set_menu_theme(&handle, menu_theme, cx);
                popup_menu::set_adapt_accent_custom_color(&handle, adapt_accent_custom_color, cx);
                popup_menu::set_adapt_accent(&handle, adapt_accent, cx);
                popup_menu::set_menu_opacity(&handle, menu_opacity, cx);
                popup_menu::set_compact(&handle, initial_compact, cx);
                popup_menu::set_quick_bar_icon_only(&handle, quick_bar_icon_only, cx);
                popup_menu::set_rtl(&handle, initial_rtl, cx);
                popup_menu::set_font_family(&handle, initial_font, cx);
                popup_menu::set_hotkey_hint_style(&handle, hotkey_hint_style, cx);
                popup_menu::set_menu_animation(&handle, menu_animation, cx);
                popup_menu::set_animation_speed(&handle, animation_speed, cx);
                popup_menu::set_edit_button_mode(&handle, edit_button_mode, cx);
                popup_menu::set_icon_pack(&handle, icon_pack, cx);
                popup_menu::set_solar_icon_style(&handle, solar_icon_style, cx);
                popup_menu::set_solar_duotone_custom_color(&handle, solar_duotone_custom_color, cx);
                popup_menu::set_solar_duotone_color(&handle, solar_duotone_color, cx);
                popup_menu::set_menu_profile(&handle, initial_profile, cx);
                let weak_save = weak_warm.clone();
                popup_menu::set_profile_callback(
                    &handle,
                    move |profile, cx| {
                        let _ = weak_save.update(cx, |app, _| {
                            app.shell_backend
                                .set_blocked_extensions(profile.blocked_extensions.clone());
                            if let Err(err) = app.config.set_active_menu_profile(profile) {
                                eprintln!("Failed to save menu profile: {err}");
                            }
                        });
                    },
                    cx,
                );
                let weak_fill = weak_warm.clone();
                popup_menu::set_fill_submenu_callback(
                    &handle,
                    move |seq, norm_label, cx| {
                        if shell_menu::is_folder_size_submenu_label(&norm_label) {
                            Self::spawn_folder_size_scan(seq, Some(norm_label), weak_fill.clone(), cx);
                            return;
                        }
                        backend_fill.fill_submenu(seq, norm_label);
                    },
                    cx,
                );
                let weak_install = weak_warm.clone();
                popup_menu::set_install_update_callback(
                    &handle,
                    move |cx| {
                        let _ = weak_install.update(cx, |app, cx| {
                            app.install_ready_update(cx);
                        });
                    },
                    cx,
                );
                popup_menu::sync_popup_theme(&handle, cx);
                let _ = weak_warm.update(cx, |app, cx| {
                    app.popup_window = Some(handle);
                    app.sync_popup_update_ready(cx);
                    cx.notify();
                });
            },
            cx,
        );

        let more_task = cx.spawn(async move |this, cx| {
            while let Ok(update) = more_rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let Some(handle) = app.popup_window.as_ref() {
                        popup_menu::apply_shell_update(
                            handle,
                            update.seq,
                            update.top_actions,
                            update.items,
                            update.classic_items,
                            update.lazy_submenus,
                            cx,
                        );
                    }
                    if !update.timings.is_empty() {
                        app.record_extension_timings(update.timings, cx);
                    }
                });
            }
        });

        let submenu_task = cx.spawn(async move |this, cx| {
            while let Ok(update) = submenu_rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let Some(handle) = app.popup_window.as_ref() {
                        popup_menu::apply_lazy_submenu(
                            handle,
                            update.seq,
                            update.norm_label,
                            update.children,
                            cx,
                        );
                    }
                });
            }
        });

        let send_to_task = cx.spawn(async move |this, cx| {
            while let Ok(update) = send_to_rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if let Some(handle) = app.popup_window.as_ref() {
                        let (entry, _, zip_id) = shell_send_to::build_submenu(&update.targets);
                        popup_menu::apply_send_to_update(handle, update.seq, entry, zip_id, cx);
                    }
                });
            }
        });

        let pipe_task = cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    if !app.diagnostics.explorer_hook_loaded {
                        app.diagnostics.explorer_hook_loaded = true;
                        cx.notify();
                    }
                    match event {
                    pipe_server::PipeEvent::InstantMenu {
                        seq,
                        x,
                        y,
                        defview_hwnd,
                        top_hwnd,
                        source_hwnd,
                        lparam,
                        is_desktop,
                        extended,
                    } => app.handle_instant_menu(
                        seq,
                        x,
                        y,
                        defview_hwnd,
                        top_hwnd,
                        source_hwnd,
                        lparam,
                        is_desktop,
                        extended,
                        cx,
                    ),
                    pipe_server::PipeEvent::PreShow { seq, x, y } => {
                        app.handle_pre_show(seq, x, y, cx)
                    }
                    pipe_server::PipeEvent::ShowMenu {
                        seq,
                        request,
                        reply,
                    } => app.handle_show_menu(seq, request, reply, cx),
                    }
                });
            }
        });

        let taskbar_task = cx.spawn(async move |this, cx| {
            while let Ok(event) = taskbar_rx.recv().await {
                let _ = this.update(cx, |app, cx| app.handle_taskbar_event(event, cx));
            }
        });

        let tray_task = cx.spawn(async move |this, cx| {
            while let Ok(event) = tray_rx.recv().await {
                let _ = this.update(cx, |app, cx| app.handle_tray_event(event, cx));
            }
        });

        cx.spawn(async move |_, cx| {
            hash_toast::run_loop(hash_toast_rx, cx).await;
        })
        .detach();

        let activation_sub = cx.observe_window_activation(window, |_, _, cx| {
            cx.notify();
        });

        let window_bounds_sub = cx.observe_window_bounds(window, |this, window, cx| {
            this.note_window_size(window, cx);
        });

        let lang_items = language_select_items(language);
        let lang_index = i18n::LanguagePreference::ALL
            .iter()
            .position(|&p| p == language_pref)
            .unwrap_or(0);
        let language_select = cx.new(|cx| HeroSelectState::new(lang_items, Some(lang_index), cx));
        let language_sub = cx.subscribe_in(
            &language_select,
            window,
            |this, _, event: &HeroSelectEvent, window, cx| {
                let HeroSelectEvent::Confirm(ix) = *event;
                if let Some(&pref) = i18n::LanguagePreference::ALL.get(ix) {
                    this.set_language_preference(pref, window, cx);
                }
            },
        );

        let system_fonts = fonts::list_system_fonts(cx);
        let (font_select_options, font_items, font_index) =
            build_font_select_options(&font_pref, language, &system_fonts, cx);
        let font_select = cx.new(|cx| {
            HeroSelectState::new(font_items, Some(font_index), cx).with_search(window, cx)
        });
        let font_sub = cx.subscribe_in(
            &font_select,
            window,
            |this, _, event: &HeroSelectEvent, window, cx| {
                let HeroSelectEvent::Confirm(ix) = *event;
                let Some(option) = this.font_select_options.get(ix).cloned() else {
                    return;
                };
                let next_pref = match option {
                    FontOption::Default => config::FontPreference::Default,
                    FontOption::SystemUi => config::FontPreference::SystemUi,
                    FontOption::CustomFile { path, family } => {
                        config::FontPreference::File { path, family }
                    }
                    FontOption::System(family) => config::FontPreference::System { family },
                };
                this.set_font_preference(next_pref, Some(window), cx);
            },
        );

        let go_to_link_path_input = cx.new(|cx| InputState::new(window, cx));
        let go_to_link_label_input = cx.new(|cx| InputState::new(window, cx));
        let go_to_link_group_input = cx.new(|cx| InputState::new(window, cx));
        let go_to_edit_label_input = cx.new(|cx| InputState::new(window, cx));
        let go_to_edit_group_input = cx.new(|cx| InputState::new(window, cx));
        let go_to_input_subs = vec![
            cx.subscribe_in(
                &go_to_link_path_input,
                window,
                |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => cx.notify(),
                    InputEvent::PressEnter { .. } => this.save_go_to_link(window, cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &go_to_link_label_input,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save_go_to_link(window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &go_to_link_group_input,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save_go_to_link(window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &go_to_edit_label_input,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save_edit_go_to_item(window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &go_to_edit_group_input,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.save_edit_go_to_item(window, cx);
                    }
                },
            ),
        ];

        let sidebar_search_input = cx.new(|cx| InputState::new(window, cx));
        let sidebar_search_sub = cx.subscribe_in(
            &sidebar_search_input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let next = state.read(cx).value().to_string();
                    if this.sidebar_search_query != next {
                        this.sidebar_search_query = next;
                        this.sidebar_search_highlight = 0;
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => {
                    let matches =
                        ui::search_settings_entries(&this.sidebar_search_query, this.language);
                    if let Some(hit) = matches
                        .get(this.sidebar_search_highlight)
                        .or_else(|| matches.first())
                    {
                        let target = hit.target;
                        this.commit_sidebar_search_result(target, window, cx);
                    }
                }
                _ => {}
            },
        );

        let window_opacity_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(f32::from(window_opacity))
        });
        let window_opacity_sub = cx.subscribe_in(
            &window_opacity_slider,
            window,
            |this, _, event: &SliderEvent, _, cx| match event {
                SliderEvent::Change(val) => {
                    this.set_window_opacity(val.end().round() as u8, false, cx);
                }
                SliderEvent::Release(val) => {
                    this.set_window_opacity(val.end().round() as u8, true, cx);
                }
            },
        );

        let menu_opacity_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(f32::from(menu_opacity))
        });
        let menu_opacity_sub = cx.subscribe_in(
            &menu_opacity_slider,
            window,
            |this, _, event: &SliderEvent, _, cx| match event {
                SliderEvent::Change(val) => {
                    this.set_menu_opacity(val.end().round() as u8, false, cx);
                }
                SliderEvent::Release(val) => {
                    this.set_menu_opacity(val.end().round() as u8, true, cx);
                }
            },
        );

        let solar_duotone_picker = cx.new(|cx| {
            HeroColorPickerState::new(solar_duotone_custom_color, window, cx)
        });
        let solar_duotone_picker_sub = cx.subscribe_in(
            &solar_duotone_picker,
            window,
            |this, _, event: &HeroColorPickerEvent, _, cx| {
                let HeroColorPickerEvent::Change(rgb) = *event;
                this.set_solar_duotone_custom_color(rgb, cx);
            },
        );

        let initial_accent_rgb = adapt_accent_custom_color
            .or_else(|| {
                diagnostics
                    .accent_palette
                    .map(|p| [p.dark.0, p.dark.1, p.dark.2])
            })
            .unwrap_or(ui_tweaks::LYNX_BLUE_RGB);
        let adapt_accent_picker =
            cx.new(|cx| HeroColorPickerState::new(initial_accent_rgb, window, cx));
        let adapt_accent_picker_sub = cx.subscribe_in(
            &adapt_accent_picker,
            window,
            |this, _, event: &HeroColorPickerEvent, _, cx| {
                let HeroColorPickerEvent::Change(rgb) = *event;
                this.set_adapt_accent_custom_color(Some(rgb), cx);
            },
        );

        let mut diagnostics = diagnostics;
        if let Some(rgb) = adapt_accent_custom_color {
            diagnostics.accent_palette = Some(registry::WindowsAccentPalette::from_rgb(rgb));
        }

        let update_auto_task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(
                    updater::AUTO_CHECK_INITIAL_DELAY_SECS,
                ))
                .await;
            loop {
                let should_check = this
                    .update(cx, |app, _| {
                        app.auto_check_updates && !app.update_state.is_busy()
                    })
                    .unwrap_or(false);
                if should_check {
                    let result = cx
                        .background_executor()
                        .spawn(async move { updater::check_for_updates(updater::APP_VERSION) })
                        .await;
                    if let Ok(Some(info)) = result {
                        let _ = this.update(cx, |app, cx| {
                            if app.config.skipped_update_version.as_deref()
                                == Some(info.version.as_str())
                            {
                                return;
                            }
                            if app
                                .update_state
                                .ready_info()
                                .is_some_and(|r| r.version == info.version)
                            {
                                return;
                            }
                            if !app.update_state.is_busy() {
                                let auto_dl =
                                    app.auto_download_updates && info.can_auto_install();
                                app.update_state = updater::UpdateState::Available(info.clone());
                                app.sync_popup_update_ready(cx);
                                if auto_dl {
                                    app.start_update_download(info, false, cx);
                                }
                                cx.notify();
                            }
                        });
                    }
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(
                        updater::AUTO_CHECK_INTERVAL_SECS,
                    ))
                    .await;
            }
        });

        let active_page = if post_update_restart_prompt {
            let s = language.strings();
            // `gpui_kit::open_window` attaches `base::Root` (and its `WindowState`) after this
            // constructor returns, so pushing synchronously panics before the window opens.
            window.defer(cx, move |window, cx| {
                window.push_notification(
                    Notification::warning(s.update_restart_explorer_desc)
                        .title(s.update_restart_explorer_title),
                    cx,
                );
            });
            ui::AppPage::Updates
        } else {
            ui::AppPage::General
        };

        let startup_attach_poll = if installed && enabled && !diagnostics.explorer_hook_loaded {
            Some(Self::spawn_attach_poll(cx))
        } else {
            None
        };

        let cache_sizes = if active_page == ui::AppPage::System {
            CacheSizes::collect()
        } else {
            CacheSizes::default()
        };

        let mut ext_timings = Vec::new();
        for norm in shell_host::com_block::normalize_clsids(
            &config.active_menu_profile().blocked_extensions,
        ) {
            let (name, is_local_server) = registry::describe_clsid(&norm);
            ext_timings.push(ExtensionDiagRow {
                clsid: norm,
                name,
                last_elapsed_us: None,
                is_local_server,
                blocked: true,
            });
        }
        ext_timings.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

        let ext_search_input = cx.new(|cx| InputState::new(window, cx));
        let ext_search_sub = cx.subscribe_in(
            &ext_search_input,
            window,
            |this, state, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let next = state.read(cx).value().to_string();
                    if this.ext_search_query != next {
                        this.ext_search_query = next;
                        cx.notify();
                    }
                }
            },
        );

        Self {
            config,
            active_page,
            appearance_subpage: None,
            menu_tools_subpage: None,
            go_to_subpage: None,
            system_subpage: None,
            sidebar_collapsed: false,
            sidebar_search_input,
            sidebar_search_query: String::new(),
            sidebar_search_highlight: 0,
            sidebar_scroll: gpui_kit::ScrollHandle::new(),
            shortcuts_dialog_id: None,
            installed,
            enabled,
            taskbar_menus,
            notification_center_menus,
            explorer_bar_menus,
            edit_box_menus,
            general_surfaces_expanded: false,
            extra_features,
            go_to_builtin_groups_expanded: [false; 3],
            go_to_adding_link: false,
            go_to_link_path_input,
            go_to_link_label_input,
            go_to_link_group_input,
            go_to_editing_idx: None,
            go_to_edit_label_input,
            go_to_edit_group_input,
            go_to_picking_item: false,
            language_pref,
            language,
            rtl_layout,
            language_select,
            font_pref,
            font_select,
            font_select_options,
            system_fonts,
            picking_font_file: false,
            settings_io_busy: false,
            theme_pref,
            menu_theme,
            icon_pack,
            solar_icon_style,
            solar_duotone_color,
            solar_duotone_custom_color,
            solar_duotone_picker,
            adapt_accent,
            adapt_accent_custom_color,
            adapt_accent_picker,
            window_opacity,
            menu_opacity,
            window_opacity_slider,
            menu_opacity_slider,
            menu_density,
            quick_bar_icon_only,
            hotkey_hint_style,
            menu_animation,
            animation_speed,
            edit_button_mode,
            auto_startup,
            start_in_tray,
            close_to_tray,
            debug_logging,
            auto_check_updates,
            auto_download_updates,
            post_update_restart_prompt,
            update_state: updater::initial_state(),
            diagnostics,
            cache_selection: CacheSelection::default(),
            cache_sizes,
            ext_timings,
            ext_timings_scroll: gpui_kit::ScrollHandle::new(),
            ext_filter: ui::ExtensionFilter::All,
            ext_sort_col: ui::ExtensionSortColumn::LoadTime,
            ext_sort_dir: heroui::HeroTableSortDirection::Descending,
            ext_search_input,
            ext_search_query: String::new(),
            window_visible: true,
            brand_icon,
            focus_handle,
            close_to_tray_flag,
            force_quit,
            main_window,
            main_hwnd_raw,
            last_window_size: initial_window_size,
            window_size_dirty: false,
            tray,
            hook_error: None,
            restarting_explorer: false,
            popup_window: None,
            shell_backend,
            _appearance_sub: appearance_sub,
            _activation_sub: activation_sub,
            _window_bounds_sub: window_bounds_sub,
            _language_sub: language_sub,
            _font_sub: font_sub,
            _window_opacity_sub: window_opacity_sub,
            _menu_opacity_sub: menu_opacity_sub,
            _solar_duotone_picker_sub: solar_duotone_picker_sub,
            _adapt_accent_picker_sub: adapt_accent_picker_sub,
            _sidebar_search_sub: sidebar_search_sub,
            _ext_search_sub: ext_search_sub,
            _go_to_input_subs: go_to_input_subs,
            _pipe_task: pipe_task,
            _more_task: more_task,
            _submenu_task: submenu_task,
            _send_to_task: send_to_task,
            _taskbar_task: taskbar_task,
            _tray_task: tray_task,
            _restart_task: None,
            _attach_poll_task: startup_attach_poll,
            _font_picker_task: None,
            _settings_io_task: None,
            _update_auto_task: update_auto_task,
            _update_action_task: None,
            _window_size_save_task: None,
        }
    }

    fn note_window_size(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(next) = capture_settings_window_size(window) else {
            return;
        };
        if next == self.last_window_size {
            return;
        }
        self.last_window_size = next;
        self.config.settings_window_size = Some(next);
        self.window_size_dirty = true;
        self._window_size_save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(350))
                .await;
            let _ = this.update(cx, |app, _| {
                app.flush_window_size_save(None);
            });
        }));
    }

    fn flush_window_size_save(&mut self, window: Option<&Window>) {
        if let Some(window) = window
            && let Some(next) = capture_settings_window_size(window)
            && next != self.last_window_size
        {
            self.last_window_size = next;
            self.config.settings_window_size = Some(next);
            self.window_size_dirty = true;
        }
        if self.window_size_dirty {
            let _ = self.config.save();
            self.window_size_dirty = false;
        }
        self._window_size_save_task = None;
    }

    pub(crate) fn select_page(&mut self, page: ui::AppPage, cx: &mut Context<Self>) {
        let cleared_subpage = self.appearance_subpage.take().is_some()
            | self.menu_tools_subpage.take().is_some()
            | self.go_to_subpage.take().is_some()
            | self.system_subpage.take().is_some();
        self.go_to_adding_link = false;
        self.go_to_editing_idx = None;
        if self.active_page != page {
            self.active_page = page;
            match page {
                ui::AppPage::System => {
                    self.diagnostics = registry::collect_diagnostics();
                    self.cache_sizes = CacheSizes::collect();
                }
                ui::AppPage::Extensions => {
                    self.sync_blocked_extension_rows();
                }
                _ => {}
            }
            self.sync_profiling_state();
            cx.notify();
        } else if cleared_subpage {
            cx.notify();
        }
    }

    pub(crate) fn select_appearance_subpage(
        &mut self,
        subpage: Option<ui::AppearanceSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::Appearance;
        let sub_changed = self.appearance_subpage != subpage;
        self.active_page = ui::AppPage::Appearance;
        self.appearance_subpage = subpage;
        self.menu_tools_subpage = None;
        self.go_to_subpage = None;
        self.system_subpage = None;
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn select_menu_tools_subpage(
        &mut self,
        subpage: Option<ui::MenuToolsSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::MenuTools;
        let sub_changed = self.menu_tools_subpage != subpage;
        self.active_page = ui::AppPage::MenuTools;
        self.menu_tools_subpage = subpage;
        self.appearance_subpage = None;
        self.go_to_subpage = None;
        self.system_subpage = None;
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn select_go_to_subpage(
        &mut self,
        subpage: Option<ui::GoToSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::GoTo;
        let sub_changed = self.go_to_subpage != subpage;
        self.active_page = ui::AppPage::GoTo;
        self.go_to_subpage = subpage;
        self.appearance_subpage = None;
        self.menu_tools_subpage = None;
        self.system_subpage = None;
        self.go_to_adding_link = false;
        self.go_to_editing_idx = None;
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn select_system_subpage(
        &mut self,
        subpage: Option<ui::SystemSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::System;
        let sub_changed = self.system_subpage != subpage;
        self.active_page = ui::AppPage::System;
        self.system_subpage = subpage;
        self.appearance_subpage = None;
        self.menu_tools_subpage = None;
        self.go_to_subpage = None;
        if page_changed || sub_changed {
            self.diagnostics = registry::collect_diagnostics();
            self.cache_sizes = CacheSizes::collect();
        }
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn navigate_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_page == ui::AppPage::Appearance && self.appearance_subpage.is_some() {
            self.appearance_subpage = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.active_page == ui::AppPage::MenuTools && self.menu_tools_subpage.is_some() {
            self.menu_tools_subpage = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.active_page == ui::AppPage::GoTo && self.go_to_subpage.is_some() {
            self.go_to_subpage = None;
            self.go_to_adding_link = false;
            self.go_to_editing_idx = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.active_page == ui::AppPage::System && self.system_subpage.is_some() {
            self.system_subpage = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn open_shortcuts_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.shortcuts_dialog_id.take()
            && window.has_active_dialog(cx)
        {
            window.close_dialog_by_id(id, cx);
            return;
        }
        let entity = cx.entity().clone();
        let entity_close = entity.clone();
        let id = window.open_dialog(cx, move |dialog, window, cx| {
            let close_entity = entity_close.clone();
            ui::build_shortcuts_dialog(dialog, entity.clone(), window, cx).on_close(
                move |_, _, cx| {
                    close_entity.update(cx, |this, _| {
                        this.shortcuts_dialog_id = None;
                    });
                },
            )
        });
        self.shortcuts_dialog_id = Some(id);
    }

    pub(crate) fn toggle_sidebar_collapsed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        if self.sidebar_collapsed && !self.sidebar_search_query.is_empty() {
            self.sidebar_search_query.clear();
            self.sidebar_search_highlight = 0;
            self.sidebar_search_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    pub(crate) fn focus_sidebar_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_collapsed {
            self.sidebar_collapsed = false;
        }
        let handle = self.sidebar_search_input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn clear_sidebar_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_search_query.clear();
        self.sidebar_search_highlight = 0;
        self.sidebar_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn move_sidebar_search_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = ui::search_settings_entries(&self.sidebar_search_query, self.language).len();
        if len == 0 {
            self.sidebar_search_highlight = 0;
            return;
        }
        let next = ((self.sidebar_search_highlight as isize + delta).rem_euclid(len as isize))
            as usize;
        if self.sidebar_search_highlight != next {
            self.sidebar_search_highlight = next;
            cx.notify();
        }
    }

    pub(crate) fn toggle_general_surfaces_expanded(
        &mut self,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        if self.general_surfaces_expanded != expanded {
            self.general_surfaces_expanded = expanded;
            cx.notify();
        }
    }

    pub(crate) fn open_general_surfaces(&mut self, cx: &mut Context<Self>) {
        self.general_surfaces_expanded = true;
        if self.active_page != ui::AppPage::General {
            self.select_page(ui::AppPage::General, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn commit_sidebar_search_result(
        &mut self,
        target: ui::SearchTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_sidebar_search(window, cx);
        match target {
            ui::SearchTarget::Page(page) => self.select_page(page, cx),
            ui::SearchTarget::GeneralSurfaces => self.open_general_surfaces(cx),
            ui::SearchTarget::AppearanceSub(sub) => {
                self.select_appearance_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::MenuToolsSub(sub) => {
                self.select_menu_tools_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::GoToSub(sub) => {
                self.select_go_to_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::SystemSub(sub) => {
                self.select_system_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::ShortcutsDialog => self.open_shortcuts_dialog(window, cx),
        }
    }

    pub(crate) fn sync_profiling_state(&self) {
        self.shell_backend
            .set_profiling(self.active_page == ui::AppPage::Extensions && self.window_visible);
    }

    fn sort_extension_rows(&mut self) {
        self.ext_timings.sort_by(|a, b| {
            b.last_elapsed_us
                .unwrap_or(0)
                .cmp(&a.last_elapsed_us.unwrap_or(0))
                .then_with(|| b.blocked.cmp(&a.blocked))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
    }

    pub(crate) fn sync_blocked_extension_rows(&mut self) {
        let blocked = shell_host::com_block::normalize_clsids(
            &self.config.active_menu_profile().blocked_extensions,
        );
        for row in &mut self.ext_timings {
            row.blocked = blocked.iter().any(|b| b == &row.clsid);
        }
        for clsid in blocked {
            if !self.ext_timings.iter().any(|r| r.clsid == clsid) {
                let (name, is_local_server) = registry::describe_clsid(&clsid);
                self.ext_timings.push(ExtensionDiagRow {
                    clsid,
                    name,
                    last_elapsed_us: None,
                    is_local_server,
                    blocked: true,
                });
            }
        }
        self.sort_extension_rows();
    }

    pub(crate) fn record_extension_timings(
        &mut self,
        timings: Vec<shell_host::com_block::ExtensionTiming>,
        cx: &mut Context<Self>,
    ) {
        let blocked_set = shell_host::com_block::normalize_clsids(
            &self.config.active_menu_profile().blocked_extensions,
        );
        for sample in timings {
            let is_blocked = sample.blocked || blocked_set.iter().any(|b| b == &sample.clsid);
            if let Some(existing) = self.ext_timings.iter_mut().find(|r| r.clsid == sample.clsid) {
                if !sample.blocked {
                    existing.last_elapsed_us = Some(sample.elapsed_us);
                }
                existing.is_local_server |= sample.is_local_server;
                existing.blocked = is_blocked;
            } else if self.ext_timings.len() < MAX_EXT_DIAG_ROWS {
                let (name, reg_local) = registry::describe_clsid(&sample.clsid);
                self.ext_timings.push(ExtensionDiagRow {
                    clsid: sample.clsid,
                    name,
                    last_elapsed_us: (!sample.blocked).then_some(sample.elapsed_us),
                    is_local_server: sample.is_local_server || reg_local,
                    blocked: is_blocked,
                });
            }
        }
        self.sort_extension_rows();
        cx.notify();
    }

    pub(crate) fn set_extension_blocked(
        &mut self,
        clsid: String,
        blocked: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(guid) = shell_host::com_block::parse_guid(&clsid) else {
            return;
        };
        let norm = shell_host::com_block::format_guid(&guid);
        let mut profile = self.config.active_menu_profile();
        let mut list = shell_host::com_block::normalize_clsids(&profile.blocked_extensions);
        if blocked {
            if !list.iter().any(|c| c == &norm) {
                list.push(norm.clone());
            }
        } else {
            list.retain(|c| c != &norm);
        }
        profile.blocked_extensions = list.clone();
        self.shell_backend.set_blocked_extensions(list);
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_menu_profile(handle, profile.clone(), cx);
        }
        if let Err(err) = self.config.set_active_menu_profile(profile) {
            eprintln!("Failed to save menu profile: {err}");
        }
        if let Some(row) = self.ext_timings.iter_mut().find(|r| r.clsid == norm) {
            row.blocked = blocked;
        }
        self.sort_extension_rows();
        cx.notify();
    }

    pub(crate) fn clear_extension_timings(&mut self, cx: &mut Context<Self>) {
        self.ext_timings.retain(|r| r.blocked);
        for row in &mut self.ext_timings {
            row.last_elapsed_us = None;
        }
        self.sync_blocked_extension_rows();
        cx.notify();
    }

    pub(crate) fn set_ext_filter(&mut self, filter: ui::ExtensionFilter, cx: &mut Context<Self>) {
        if self.ext_filter != filter {
            self.ext_filter = filter;
            cx.notify();
        }
    }

    pub(crate) fn toggle_ext_sort(
        &mut self,
        col: ui::ExtensionSortColumn,
        cx: &mut Context<Self>,
    ) {
        if self.ext_sort_col == col {
            self.ext_sort_dir = self.ext_sort_dir.toggle();
        } else {
            self.ext_sort_col = col;
            self.ext_sort_dir = col.default_direction();
        }
        cx.notify();
    }

    pub(crate) fn clear_ext_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ext_search_query.clear();
        self.ext_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn reset_ext_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ext_filter = ui::ExtensionFilter::All;
        self.clear_ext_search(window, cx);
    }

    pub(crate) fn refresh_diagnostics(&mut self, cx: &mut Context<Self>) {
        self.installed = registry::is_hook_installed();
        self.enabled = registry::is_enabled();
        self.diagnostics = registry::collect_diagnostics();
        self.cache_sizes = CacheSizes::collect();
        self.sync_blocked_extension_rows();
        self.tray.update_status(self.installed, self.enabled);
        cx.notify();
    }

    pub(crate) fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.flush_window_size_save(None);
        self.force_quit.store(true, Ordering::Release);
        let _ = registry::sync_win11_classic_override(false);
        self.shell_backend.shutdown();
        self.tray.shutdown();
        cx.quit();
    }

    fn handle_tray_event(&mut self, event: tray::TrayEvent, cx: &mut Context<Self>) {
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

    fn open_tray_menu(&mut self, x: i32, y: i32, cx: &mut Context<Self>) {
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
                        app.active_page = ui::AppPage::Updates;
                        app.sync_profiling_state();
                        cx.notify();
                        show_main_window(app.main_window, app.main_hwnd_raw, cx);
                    }
                }
                ID_CHECK_UPDATES => {
                    app.window_visible = true;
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
    fn handle_instant_menu(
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

    fn handle_pre_show(&mut self, _seq: u64, _x: i32, _y: i32, _cx: &mut Context<Self>) {
        // Explorer invokes DllGetClassObject on left-clicks and selection updates for its command
        // bar; ignore speculative PreShow so the loading skeleton never flashes without a right-click.
    }

    fn handle_show_menu(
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

    fn handle_taskbar_event(&mut self, event: taskbar_menu::TaskbarEvent, cx: &mut Context<Self>) {
        let Some(handle) = self.popup_window.clone() else {
            return;
        };
        let (kind, notification, explorer_bar, request) = match event {
            taskbar_menu::TaskbarEvent::Dismiss => {
                popup_menu::dismiss_popup(&handle, cx);
                return;
            }
            taskbar_menu::TaskbarEvent::Menu {
                kind,
                x,
                y,
                tpm_align,
                notification,
                explorer_bar,
            } => {
                let req = taskbar_menu::build_menu_request(
                    kind,
                    x,
                    y,
                    tpm_align,
                    notification.as_ref(),
                    explorer_bar.as_ref(),
                );
                (kind, notification, explorer_bar, req)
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

    fn sync_extra_view_toggles(&self) {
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

    fn sync_extra_quick_select(&self) {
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

    fn sync_extra_file_attrs(&self) {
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

    fn spawn_folder_size_scan(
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

    fn sync_extra_folder_size(&self) {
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

    fn sync_extra_quick_utils(&self) {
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

    fn sync_extra_go_to(&self) {
        shell_go_to::sync_config(&self.extra_features);
    }

    pub(crate) fn reveal_go_to_settings(&mut self, cx: &mut Context<Self>) {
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

    fn sync_extra_taskbar_power(&self) {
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

    fn rebuild_font_select(&mut self, cx: &mut Context<Self>) {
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
        if let (Some(err), Some(win)) = (resolved.error, window) {
            win.push_notification(
                Notification::error(err).title(self.language.strings().notif_font_failed),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn choose_font_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picking_font_file {
            return;
        }
        let s = self.language.strings();
        let title = s.font_dialog_title.to_string();
        let filter_fonts = s.font_dialog_filter_fonts.to_string();
        let filter_all = s.font_dialog_filter_all.to_string();
        let owner_hwnd = self.main_hwnd_raw;
        let notify_window = Window::window_handle(window);
        self.picking_font_file = true;
        cx.notify();

        self._font_picker_task = Some(cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move {
                    fonts::pick_font_file_dialog(owner_hwnd, &title, &filter_fonts, &filter_all)
                })
                .await;

            let mut load_err: Option<(String, &'static str)> = None;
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
                            load_err = Some((err, app.language.strings().notif_font_failed));
                        }
                    }
                }
                app._font_picker_task = None;
                cx.notify();
            });

            if let Some((err, title)) = load_err {
                let _ = notify_window.update(cx, |_, window, cx| {
                    window.push_notification(Notification::error(err).title(title), cx);
                });
            }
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

    pub(crate) fn open_debug_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(err) = registry::open_debug_log() {
            window.push_notification(
                Notification::error(err).title(self.language.strings().notif_hook_log),
                cx,
            );
        }
    }

    pub(crate) fn sync_popup_update_ready(&self, cx: &mut App) {
        if let Some(handle) = self.popup_window.as_ref() {
            let ready_ver = self
                .update_state
                .ready_info()
                .filter(|info| {
                    self.config.skipped_update_version.as_deref() != Some(info.version.as_str())
                })
                .map(|info| info.version.clone());
            popup_menu::set_ready_update(handle, ready_ver, cx);
        }
    }

    pub(crate) fn toggle_auto_check_updates(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.auto_check_updates = enabled;
        self.config.auto_check_updates = enabled;
        if let Err(err) = self.config.save() {
            self.hook_error = Some(err);
        }
        cx.notify();
    }

    pub(crate) fn toggle_auto_download_updates(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.auto_download_updates = enabled;
        self.config.auto_download_updates = enabled;
        if let Err(err) = self.config.save() {
            self.hook_error = Some(err);
        }
        if enabled
            && let updater::UpdateState::Available(info) = &self.update_state
            && info.can_auto_install()
        {
            self.start_update_download(info.clone(), false, cx);
            return;
        }
        cx.notify();
    }

    pub(crate) fn skip_update_version(&mut self, version: String, cx: &mut Context<Self>) {
        if self
            .update_state
            .ready_info()
            .is_some_and(|info| info.version == version)
        {
            updater::cleanup_temp_updates();
        }
        self.config.skipped_update_version = Some(version);
        if let Err(err) = self.config.save() {
            self.hook_error = Some(err);
        }
        self.update_state = updater::UpdateState::Idle;
        self.sync_popup_update_ready(cx);
        cx.notify();
    }

    pub(crate) fn open_releases_page(&self, url: Option<&str>) {
        updater::open_url(url.unwrap_or(updater::RELEASES_PAGE_URL));
    }

    pub(crate) fn check_for_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.update_state.is_busy() {
            return;
        }
        let already_ready = match &self.update_state {
            updater::UpdateState::ReadyToInstall {
                info,
                installer_path,
                sha256,
            } => Some((info.clone(), installer_path.clone(), sha256.clone())),
            _ => None,
        };
        self.update_state = updater::UpdateState::Checking;
        self.sync_popup_update_ready(cx);
        cx.notify();

        let main_window = self.main_window;
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { updater::check_for_updates(updater::APP_VERSION) })
                .await;
            let _ = this.update(cx, |app, cx| {
                let s = app.language.strings();
                match result {
                    Ok(Some(info)) => {
                        if manual {
                            app.config.skipped_update_version = None;
                            let _ = app.config.save();
                        }
                        let ver = info.version.clone();
                        let keep_ready = already_ready.filter(|(r, path, _)| {
                            r.version == info.version && path.exists()
                        });
                        let start_bg_dl = if let Some((_, installer_path, sha256)) = keep_ready {
                            app.update_state = updater::UpdateState::ReadyToInstall {
                                info: info.clone(),
                                installer_path,
                                sha256,
                            };
                            false
                        } else {
                            app.update_state = updater::UpdateState::Available(info.clone());
                            app.auto_download_updates && info.can_auto_install()
                        };
                        app.sync_popup_update_ready(cx);
                        if manual {
                            let _ = main_window.update(cx, |_, window, cx| {
                                window.push_notification(
                                    Notification::info(format!(
                                        "{}: v{ver}",
                                        s.notif_update_available
                                    ))
                                    .title(s.card_updates),
                                    cx,
                                );
                            });
                        }
                        app._update_action_task = None;
                        if start_bg_dl {
                            app.start_update_download(info, false, cx);
                        }
                        cx.notify();
                        return;
                    }
                    Ok(None) => {
                        updater::cleanup_temp_updates();
                        app.update_state = updater::UpdateState::UpToDate;
                        app.sync_popup_update_ready(cx);
                        if manual {
                            let _ = main_window.update(cx, |_, window, cx| {
                                window.push_notification(
                                    Notification::success(s.notif_update_up_to_date)
                                        .title(s.card_updates),
                                    cx,
                                );
                            });
                        }
                    }
                    Err(err) => {
                        app.update_state = updater::UpdateState::Error {
                            message: err,
                            release_url: Some(updater::RELEASES_PAGE_URL.to_string()),
                        };
                        app.sync_popup_update_ready(cx);
                    }
                }
                app._update_action_task = None;
                cx.notify();
            });
        });
        self._update_action_task = Some(task);
    }

    pub(crate) fn install_ready_update(&mut self, cx: &mut Context<Self>) {
        let updater::UpdateState::ReadyToInstall {
            info,
            installer_path,
            sha256,
        } = self.update_state.clone()
        else {
            return;
        };
        let auto_startup = self.auto_startup;
        let path_bg = installer_path.clone();
        let sha_bg = sha256.clone();
        let task = cx.spawn(async move |this, cx| {
            let launch_res = cx
                .background_executor()
                .spawn(async move {
                    if !updater::verify_ready_installer(&path_bg, &sha_bg) {
                        return Ok(false);
                    }
                    updater::launch_silent_update(&path_bg, auto_startup).map(|()| true)
                })
                .await;
            let _ = this.update(cx, |app, cx| match launch_res {
                Ok(true) => app.quit_app(cx),
                Ok(false) => {
                    // File was deleted or altered since auto-download; re-download cleanly.
                    app.update_state = updater::UpdateState::Available(info.clone());
                    app.sync_popup_update_ready(cx);
                    app.start_update_download(info, true, cx);
                }
                Err(err) => {
                    app.update_state = updater::UpdateState::Error {
                        message: err,
                        release_url: Some(info.html_url.clone()),
                    };
                    app.sync_popup_update_ready(cx);
                    app._update_action_task = None;
                    cx.notify();
                }
            });
        });
        self._update_action_task = Some(task);
    }

    pub(crate) fn download_and_install_update(
        &mut self,
        info: updater::ReleaseInfo,
        cx: &mut Context<Self>,
    ) {
        self.start_update_download(info, true, cx);
    }

    fn start_update_download(
        &mut self,
        info: updater::ReleaseInfo,
        install_when_ready: bool,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            self.update_state,
            updater::UpdateState::Downloading { .. } | updater::UpdateState::Verifying { .. }
        ) {
            return;
        }
        enum DownloadMsg {
            Progress(u64, Option<u64>),
            Verifying,
            Done(Result<(std::path::PathBuf, String), String>),
        }

        let (tx, rx) = async_channel::unbounded::<DownloadMsg>();
        let info_bg = info.clone();
        let release_url = info.html_url.clone();
        let auto_startup = self.auto_startup;
        self.update_state = updater::UpdateState::Downloading {
            info: info.clone(),
            downloaded: 0,
            total: info.setup_size,
        };
        self.sync_popup_update_ready(cx);
        cx.notify();

        let _ = std::thread::Builder::new()
            .name("lynxmenu-updater".into())
            .spawn(move || {
                let mut last_pct: u8 = 0;
                let mut last_bytes: u64 = 0;
                let tx_prog = tx.clone();
                let tx_ver = tx.clone();
                let res = updater::download_and_verify_installer(
                    &info_bg,
                    |downloaded, total| {
                        let should_send = match total {
                            Some(t) if t > 0 => {
                                let pct = ((downloaded.saturating_mul(100)) / t).min(100) as u8;
                                if pct != last_pct {
                                    last_pct = pct;
                                    true
                                } else {
                                    false
                                }
                            }
                            _ => {
                                if downloaded.saturating_sub(last_bytes) >= 128 * 1024 {
                                    last_bytes = downloaded;
                                    true
                                } else {
                                    false
                                }
                            }
                        };
                        if should_send {
                            let _ = tx_prog.send_blocking(DownloadMsg::Progress(downloaded, total));
                        }
                    },
                    move || {
                        let _ = tx_ver.send_blocking(DownloadMsg::Verifying);
                    },
                )
                .and_then(|(path, sha256)| {
                    if install_when_ready {
                        updater::launch_silent_update(&path, auto_startup)?;
                    }
                    Ok((path, sha256))
                });
                let _ = tx.send_blocking(DownloadMsg::Done(res));
            });

        let task = cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                let done = matches!(msg, DownloadMsg::Done(_));
                let _ = this.update(cx, |app, cx| match msg {
                    DownloadMsg::Progress(downloaded, total) => {
                        app.update_state = updater::UpdateState::Downloading {
                            info: info.clone(),
                            downloaded,
                            total,
                        };
                        cx.notify();
                    }
                    DownloadMsg::Verifying => {
                        app.update_state = updater::UpdateState::Verifying { info: info.clone() };
                        cx.notify();
                    }
                    DownloadMsg::Done(Ok((installer_path, sha256))) => {
                        app._update_action_task = None;
                        if install_when_ready {
                            app.quit_app(cx);
                        } else {
                            app.update_state = updater::UpdateState::ReadyToInstall {
                                info: info.clone(),
                                installer_path,
                                sha256,
                            };
                            app.sync_popup_update_ready(cx);
                            cx.notify();
                        }
                    }
                    DownloadMsg::Done(Err(err)) => {
                        app._update_action_task = None;
                        if install_when_ready {
                            app.update_state = updater::UpdateState::Error {
                                message: err,
                                release_url: Some(release_url.clone()),
                            };
                        } else {
                            // Keep background auto-download failures quiet; user can retry manually.
                            app.update_state = updater::UpdateState::Available(info.clone());
                        }
                        app.sync_popup_update_ready(cx);
                        cx.notify();
                    }
                });
                if done {
                    break;
                }
            }
        });
        self._update_action_task = Some(task);
    }

    pub(crate) fn clear_caches(
        &mut self,
        sel: CacheSelection,
        window: &mut Window,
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
            window.push_notification(Notification::info(s.notif_cache_cleared), cx);
        } else {
            window.push_notification(
                Notification::error(errors.join("\n")).title(s.notif_cache_clear_failed),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn clear_debug_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = self.language.strings();
        match registry::clear_debug_log() {
            Ok(()) => {
                self.diagnostics.debug_log_bytes = None;
                window.push_notification(Notification::info(s.notif_log_cleared), cx);
            }
            Err(err) => {
                window.push_notification(Notification::error(err).title(s.notif_hook_log), cx);
            }
        }
        cx.notify();
    }

    fn apply_loaded_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        self.notification_center_menus = self.config.notification_center_menus;
        self.explorer_bar_menus = self.config.explorer_bar_menus;
        self.edit_box_menus = self.config.edit_box_menus;
        self.extra_features = self.config.extra_features.clone();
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
        self.diagnostics = registry::collect_diagnostics();
        self.diagnostics.accent_palette = match self.adapt_accent_custom_color {
            Some(rgb) => Some(registry::WindowsAccentPalette::from_rgb(rgb)),
            None => registry::windows_accent_palette(),
        };
    }

    pub(crate) fn export_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings_io_busy {
            return;
        }
        let s = self.language.strings();
        let title = s.settings_export_dialog_title.to_string();
        let filter_json = s.settings_dialog_filter_json.to_string();
        let filter_all = s.font_dialog_filter_all.to_string();
        let owner_hwnd = self.main_hwnd_raw;
        let notify_window = Window::window_handle(window);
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

            let mut toast: Option<Result<&'static str, (String, &'static str)>> = None;
            let _ = this.update(cx, |app, cx| {
                app.settings_io_busy = false;
                app._settings_io_task = None;
                let s = app.language.strings();
                if let Some(res) = outcome {
                    toast = Some(match res {
                        Ok(()) => Ok(s.notif_settings_exported),
                        Err(err) => Err((err, s.notif_settings_export_failed)),
                    });
                }
                cx.notify();
            });

            if let Some(toast) = toast {
                let _ = notify_window.update(cx, |_, window, cx| {
                    match toast {
                        Ok(msg) => window.push_notification(Notification::success(msg), cx),
                        Err((err, title)) => {
                            window.push_notification(Notification::error(err).title(title), cx)
                        }
                    }
                });
            }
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
            let mut err_toast: Option<(String, &'static str)> = None;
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
                            err_toast = Some((err, lang.strings().notif_settings_import_failed));
                        }
                    }
                }
                cx.notify();
            });

            if let Some((err, title)) = err_toast {
                let _ = notify_window.update(cx, |_, window, cx| {
                    window.push_notification(Notification::error(err).title(title), cx);
                });
            } else if let Some((filename, imported, lang)) = dialog_data {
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
        if let Err(err) = imported.save() {
            let s = self.language.strings();
            window.push_notification(
                Notification::error(err).title(s.notif_settings_import_failed),
                cx,
            );
            return;
        }
        self.config = imported;
        let _ = registry::sync_auto_startup(self.config.auto_startup);
        self.apply_loaded_config(window, cx);
        window.push_notification(
            Notification::success(self.language.strings().notif_settings_imported),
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
        window.push_notification(
            Notification::info(self.language.strings().notif_prefs_reset),
            cx,
        );
        cx.notify();
    }

    fn spawn_attach_poll(cx: &mut Context<Self>) -> Task<()> {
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
                taskbar_menu::set_notification_center_active(self.notification_center_menus);
                taskbar_menu::set_explorer_bar_active(self.explorer_bar_menus);
                self.tray.update_status(true, true);
                explorer_attach::poke();
                self.diagnostics = registry::collect_diagnostics();
                if !self.diagnostics.explorer_hook_loaded {
                    self._attach_poll_task = Some(Self::spawn_attach_poll(cx));
                }
                if let Some(window) = window {
                    window.push_notification(
                        Notification::success(s.notif_hook_installed).title(s.card_shell_hook),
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
                if let Some(window) = window {
                    window.push_notification(
                        Notification::info(s.notif_hook_removed).title(s.card_shell_hook),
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

    pub(crate) fn reattach_explorer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let s = self.language.strings();
        explorer_attach::poke();
        self.diagnostics = registry::collect_diagnostics();
        if !self.diagnostics.explorer_hook_loaded {
            self._attach_poll_task = Some(Self::spawn_attach_poll(cx));
        }
        window.push_notification(
            Notification::info(s.notif_scanned_explorer).title(s.page_system_title),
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
        let notify_window = window.as_deref().map(Window::window_handle);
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
                }
                if let Err(err) = res {
                    app.hook_error = Some(err);
                }
                cx.notify();
            });

            if ok && let Some(handle) = notify_window {
                let s = i18n::active_language().strings();
                let _ = handle.update(cx, |_, window, cx| {
                    window.push_notification(
                        Notification::info(s.notif_explorer_restarted).title(s.page_system_title),
                        cx,
                    );
                });
            }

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

impl Render for LynxMenuApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ui::render_app(self, window, cx)
    }
}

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
