use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use gpui_kit::base::LayoutDirection;
use gpui_kit::component::{
    ActiveTheme as _, Theme, ThemeMode, WindowExt as _,
    input::{InputEvent, InputState},
    slider::{SliderEvent, SliderState},
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, Image,
    ImageFormat, IntoElement, Render, RenderImage, Subscription, Task, Window,
};
use lynxmenu_protocol::{MenuEntry, MenuRequest, TPM_ALIGN_BOTTOM};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsIconic, IsWindowVisible, LR_DEFAULTSIZE,
    LR_SHARED, LoadImageW, SM_CXSMICON, SM_CYSMICON, SW_HIDE, SW_RESTORE, SW_SHOW, SendMessageW,
    SetForegroundWindow, ShowWindow, WM_SETICON,
};
use windows::core::{BOOL, PCWSTR};

use crate::heroui::{
    HeroAlertDialog, HeroColorPickerEvent, HeroColorPickerState, HeroSelectEvent, HeroSelectState,
    HeroToast, HeroToastHost,
};
use crate::{
    config, explorer_attach, ext_prompt, fonts, hash_toast, heroui, i18n, icons, installer,
    pipe_server, popup_menu, registry, shell_go_to, shell_host, shell_menu, shell_menu_cache,
    shell_new, shell_send_to, shell_sources, taskbar_menu, taskbar_preview, tray, ui, ui_tweaks,
    updater,
};

mod dispatch;
mod extensions;
mod nav;
mod settings;
mod system;
mod updates;

pub(super) fn sync_layout_direction(rtl: bool, cx: &mut App) {
    let dir = if rtl {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    };
    dir.set_global(cx);
}

pub(super) const APP_ICON_ICO: &[u8] = include_bytes!("../../assets/icons/lynxmenu.ico");

pub(super) fn menu_context_for_target(target: &shell_menu::ExplorerTarget) -> &'static str {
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

pub(super) fn menu_context_for_request(req: &MenuRequest) -> &'static str {
    let mut has_bg_verb = false;
    let mut has_open = false;
    let mut has_recycle = false;
    let mut has_restore = false;
    let mut has_drive = false;
    let mut has_sysmenu = false;
    for entry in &req.items {
        let label = match entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label,
            MenuEntry::Separator | MenuEntry::Header { .. } => continue,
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

pub(super) fn capture_settings_window_size(window: &Window) -> Option<[u32; 2]> {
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

pub(super) fn uncloak_after_present(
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

pub(super) fn show_main_window(main_window: AnyWindowHandle, hwnd_raw: isize, cx: &mut App) {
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

pub(super) fn hide_main_window(hwnd_raw: isize, cx: &App) {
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
pub(super) enum FontOption {
    Default,
    SystemUi,
    CustomFile { path: String, family: String },
    System(String),
}

pub(super) fn build_font_select_options(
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

pub(super) const MAX_EXT_DIAG_ROWS: usize = 128;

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
    pub(super) config: config::Config,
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
    pub(super) shortcuts_dialog_id: Option<gpui_kit::component::dialog::DialogId>,
    pub(crate) installed: bool,
    pub(crate) enabled: bool,
    pub(crate) taskbar_menus: bool,
    pub(crate) taskbar_app_menus: bool,
    pub(crate) taskbar_hover_preview: bool,
    pub(crate) taskbar_preview_layout: config::TaskbarPreviewLayout,
    pub(crate) taskbar_preview_size: config::TaskbarPreviewSize,
    pub(crate) taskbar_preview_delay: config::TaskbarPreviewDelay,
    pub(crate) taskbar_preview_media: bool,
    pub(crate) taskbar_preview_pin_button: bool,
    pub(crate) taskbar_preview_animate: bool,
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
    pub(super) font_select_options: Vec<FontOption>,
    pub(super) system_fonts: Vec<String>,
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
    pub(crate) settings_content_width: config::SettingsContentWidth,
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
    pub(super) window_visible: bool,
    pub(crate) brand_icon: Option<Arc<RenderImage>>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) toast_host: Entity<HeroToastHost>,
    pub(super) close_to_tray_flag: Arc<AtomicBool>,
    pub(super) force_quit: Arc<AtomicBool>,
    pub(super) main_window: AnyWindowHandle,
    pub(super) main_hwnd_raw: isize,
    pub(super) last_window_size: [u32; 2],
    pub(super) window_size_dirty: bool,
    pub(super) tray: Arc<tray::TrayHandle>,
    pub(crate) hook_error: Option<String>,
    pub(crate) restarting_explorer: bool,
    pub(crate) popup_window: Option<popup_menu::PopupWindow>,
    pub(crate) preview_window: Option<taskbar_preview::PreviewWindow>,
    pub(super) shell_backend: Arc<shell_menu::ShellBackend>,
    pub(super) _appearance_sub: Subscription,
    pub(super) _activation_sub: Subscription,
    pub(super) _window_bounds_sub: Subscription,
    pub(super) _language_sub: Subscription,
    pub(super) _font_sub: Subscription,
    pub(super) _window_opacity_sub: Subscription,
    pub(super) _menu_opacity_sub: Subscription,
    pub(super) _solar_duotone_picker_sub: Subscription,
    pub(super) _adapt_accent_picker_sub: Subscription,
    pub(super) _sidebar_search_sub: Subscription,
    pub(super) _ext_search_sub: Subscription,
    pub(super) _go_to_input_subs: Vec<Subscription>,
    pub(super) _pipe_task: Task<()>,
    pub(super) _more_task: Task<()>,
    pub(super) _submenu_task: Task<()>,
    pub(super) _send_to_task: Task<()>,
    pub(super) _taskbar_task: Task<()>,
    pub(super) _tray_task: Task<()>,
    pub(super) _restart_task: Option<Task<()>>,
    pub(super) _attach_poll_task: Option<Task<()>>,
    pub(super) _font_picker_task: Option<Task<()>>,
    pub(super) _settings_io_task: Option<Task<()>>,
    pub(super) _update_auto_task: Task<()>,
    pub(super) _update_action_task: Option<Task<()>>,
    pub(super) _window_size_save_task: Option<Task<()>>,
}


impl LynxMenuApp {
    pub(super) fn new(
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
        let taskbar_app_menus = config.taskbar_app_menus;
        let taskbar_hover_preview = config.taskbar_hover_preview;
        let taskbar_preview_layout = config.taskbar_preview_layout;
        let taskbar_preview_size = config.taskbar_preview_size;
        let taskbar_preview_delay = config.taskbar_preview_delay;
        let taskbar_preview_media = config.taskbar_preview_media;
        let taskbar_preview_pin_button = config.taskbar_preview_pin_button;
        let taskbar_preview_animate = config.taskbar_preview_animate;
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
        let settings_content_width = config.settings_content_width;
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
                app.dismiss_active_new_items();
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
        let _ = registry::sync_taskbar_hover_preview(taskbar_hover_preview);
        let taskbar_rx = taskbar_menu::start(
            installed && enabled && taskbar_menus,
            installed && enabled && taskbar_app_menus,
            installed && enabled && taskbar_hover_preview,
            taskbar_preview_delay.millis(),
            installed && enabled && notification_center_menus,
            installed && enabled && explorer_bar_menus,
        );
        let initial_preview_opts = taskbar_preview::PreviewOptions {
            layout: taskbar_preview_layout,
            size: taskbar_preview_size,
            show_media: taskbar_preview_media,
            show_pin_button: taskbar_preview_pin_button,
            animate_transition: taskbar_preview_animate,
        };
        let weak_prev = cx.weak_entity();
        taskbar_preview::warm_up_preview(
            move |preview, cx| {
                taskbar_preview::set_options(&preview, initial_preview_opts, cx);
                let _ = weak_prev.update(cx, |app, _| {
                    app.preview_window = Some(preview);
                });
            },
            cx,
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

        let toast_host = cx.new(|_| HeroToastHost::new());
        let active_page = if post_update_restart_prompt {
            let s = language.strings();
            toast_host.update(cx, |host, cx| {
                host.push(
                    HeroToast::warning(s.update_restart_explorer_desc)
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
            taskbar_app_menus,
            taskbar_hover_preview,
            taskbar_preview_layout,
            taskbar_preview_size,
            taskbar_preview_delay,
            taskbar_preview_media,
            taskbar_preview_pin_button,
            taskbar_preview_animate,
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
            settings_content_width,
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
            toast_host,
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
            preview_window: None,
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

    pub(super) fn note_window_size(&mut self, window: &Window, cx: &mut Context<Self>) {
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

    pub(super) fn flush_window_size_save(&mut self, window: Option<&Window>) {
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

    pub(crate) fn quit_app(&mut self, cx: &mut Context<Self>) {
        self.flush_window_size_save(None);
        self.force_quit.store(true, Ordering::Release);
        let _ = registry::sync_win11_classic_override(false);
        self.shell_backend.shutdown();
        self.tray.shutdown();
        cx.quit();
    }

}

impl Render for LynxMenuApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        ui::render_app(self, window, cx)
    }
}

