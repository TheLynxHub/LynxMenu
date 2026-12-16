#![cfg_attr(not(test), windows_subsystem = "windows")]

mod explorer_attach;
mod pipe_server;
mod popup_menu;
mod registry;
mod shell_menu;
mod taskbar_menu;
mod tray;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Selectable as _, Sizable as _, Theme, ThemeMode,
    button::{Button, ButtonGroup, ButtonVariants as _},
    h_flex,
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Task, TaskExt as _, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use lynxmenu_protocol::{MenuEntry, MenuRequest, TPM_ALIGN_BOTTOM};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, IsIconic, LR_DEFAULTSIZE, LR_SHARED,
    LoadImageW, SM_CXSMICON, SM_CYSMICON, SW_HIDE, SW_RESTORE, SW_SHOW, SendMessageW,
    SetForegroundWindow, ShowWindow, WM_SETICON,
};
use windows::core::{BOOL, PCWSTR};

fn apply_theme_preference(
    pref: registry::ThemePreference,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    match pref {
        registry::ThemePreference::System => Theme::sync_system_appearance(window, cx),
        registry::ThemePreference::Light => Theme::change(ThemeMode::Light, window, cx),
        registry::ThemePreference::Dark => Theme::change(ThemeMode::Dark, window, cx),
    }
}

fn set_window_dark_titlebar(window: &Window, dark: bool) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut _);
    let use_dark = BOOL::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const use_dark).cast(),
            size_of::<BOOL>() as u32,
        );
    }
}

fn extract_hwnd_raw(window: &Window) -> isize {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return 0;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return 0;
    };
    win32.hwnd.get()
}

fn show_main_window(main_window: AnyWindowHandle, hwnd_raw: isize, cx: &mut App) {
    if hwnd_raw != 0 {
        cx.foreground_executor()
            .spawn(async move {
                let hwnd = HWND(hwnd_raw as *mut _);
                unsafe {
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                    }
                    let _ = SetForegroundWindow(hwnd);
                }
            })
            .detach();
    }
    let _ = main_window.update(cx, |_, window, _| {
        window.activate_window();
        window.refresh();
    });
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

fn set_window_app_icon(window: &Window) {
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

struct LynxMenuApp {
    installed: bool,
    enabled: bool,
    theme_pref: registry::ThemePreference,
    adapt_accent: bool,
    auto_startup: bool,
    start_in_tray: bool,
    close_to_tray: bool,
    close_to_tray_flag: Arc<AtomicBool>,
    force_quit: Arc<AtomicBool>,
    main_window: AnyWindowHandle,
    main_hwnd_raw: isize,
    tray: Arc<tray::TrayHandle>,
    hook_error: Option<String>,
    popup_window: Option<popup_menu::PopupWindow>,
    shell_backend: Arc<shell_menu::ShellBackend>,
    _appearance_sub: Subscription,
    _pipe_task: Task<()>,
    _more_task: Task<()>,
    _taskbar_task: Task<()>,
    _tray_task: Task<()>,
}

impl LynxMenuApp {
    fn new(
        rx: async_channel::Receiver<pipe_server::PipeEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let installed = registry::is_hook_installed();
        let enabled = registry::is_enabled();
        let adapt_accent = registry::adapt_accent_color();
        let auto_startup = registry::auto_startup();
        let start_in_tray = registry::start_in_tray();
        let close_to_tray = registry::close_to_tray();
        let close_to_tray_flag = Arc::new(AtomicBool::new(close_to_tray));
        let force_quit = Arc::new(AtomicBool::new(false));
        let main_window = Window::window_handle(window);
        let main_hwnd_raw = extract_hwnd_raw(window);

        let (tray_handle, tray_rx) = tray::TrayHandle::start(installed, enabled);
        let tray = Arc::new(tray_handle);

        let close_flag_cb = Arc::clone(&close_to_tray_flag);
        let force_quit_cb = Arc::clone(&force_quit);
        let tray_cb = Arc::clone(&tray);
        window.on_window_should_close(cx, move |_window, cx| {
            let ctrl_held = unsafe { (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
            if !force_quit_cb.load(Ordering::Acquire)
                && !ctrl_held
                && close_flag_cb.load(Ordering::Acquire)
                && main_hwnd_raw != 0
            {
                hide_main_window(main_hwnd_raw, cx);
                return false;
            }
            tray_cb.shutdown();
            cx.quit();
            true
        });

        let theme_pref = registry::theme_preference();
        set_window_dark_titlebar(window, cx.theme().is_dark());
        set_window_app_icon(window);
        let appearance_sub = cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme_pref == registry::ThemePreference::System {
                Theme::sync_system_appearance(Some(window), cx);
                set_window_dark_titlebar(window, cx.theme().is_dark());
                if let Some(handle) = this.popup_window.as_ref() {
                    popup_menu::sync_popup_theme(handle, cx);
                }
                cx.notify();
            }
        });

        explorer_attach::start_watcher();
        let taskbar_rx = taskbar_menu::start(installed && enabled);

        let (backend, more_rx) = shell_menu::ShellBackend::start();
        let shell_backend = Arc::new(backend);

        let weak_warm = cx.weak_entity();
        popup_menu::warm_up_popup(
            move |handle, cx| {
                popup_menu::set_adapt_accent(&handle, adapt_accent, cx);
                popup_menu::sync_popup_theme(&handle, cx);
                let _ = weak_warm.update(cx, |app, _| {
                    app.popup_window = Some(handle);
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
                            cx,
                        );
                    }
                });
            }
        });

        let pipe_task = cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                let _ = this.update(cx, |app, cx| match event {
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

        Self {
            installed,
            enabled,
            theme_pref,
            adapt_accent,
            auto_startup,
            start_in_tray,
            close_to_tray,
            close_to_tray_flag,
            force_quit,
            main_window,
            main_hwnd_raw,
            tray,
            hook_error: None,
            popup_window: None,
            shell_backend,
            _appearance_sub: appearance_sub,
            _pipe_task: pipe_task,
            _more_task: more_task,
            _taskbar_task: taskbar_task,
            _tray_task: tray_task,
        }
    }

    fn handle_tray_event(&mut self, event: tray::TrayEvent, cx: &mut Context<Self>) {
        match event {
            tray::TrayEvent::ShowWindow => {
                show_main_window(self.main_window, self.main_hwnd_raw, cx)
            }
            tray::TrayEvent::OpenMenu { x, y } => self.open_tray_menu(x, y, cx),
        }
    }

    fn open_tray_menu(&mut self, x: i32, y: i32, cx: &mut Context<Self>) {
        const ID_SHOW: u32 = 1;
        const ID_TOGGLE: u32 = 2;
        const ID_RESTART: u32 = 3;
        const ID_EXIT: u32 = 4;

        let Some(handle) = self.popup_window.clone() else {
            return;
        };

        let status = tray::status_label(self.installed, self.enabled);
        let toggle_label = if !self.installed {
            "Context Menu (Not Installed)"
        } else if self.enabled {
            "Disable Context Menu"
        } else {
            "Enable Context Menu"
        };

        let item = |id: u32, label: String, disabled: bool| MenuEntry::Item {
            id,
            label,
            shortcut: None,
            disabled,
            checked: false,
            radio: false,
            icon: None,
        };

        let request = MenuRequest {
            x,
            y,
            top_actions: Vec::new(),
            items: vec![
                item(0, format!("LynxMenu v{}", env!("CARGO_PKG_VERSION")), true),
                item(0, format!("Status: {status}"), true),
                MenuEntry::Separator,
                item(ID_SHOW, "Show LynxMenu".into(), false),
                item(ID_TOGGLE, toggle_label.into(), !self.installed),
                item(ID_RESTART, "Restart Explorer".into(), false),
                MenuEntry::Separator,
                item(ID_EXIT, "Exit".into(), false),
            ],
            is_shell_menu: false,
            tpm_align: TPM_ALIGN_BOTTOM,
        };

        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, 0, request, None, ui_reply_tx, cx);

        cx.spawn(async move |this, cx| {
            let selected = cx
                .background_executor()
                .spawn(async move { ui_reply_rx.recv().unwrap_or(0) })
                .await;
            let _ = this.update(cx, |app, cx| match selected {
                ID_SHOW => show_main_window(app.main_window, app.main_hwnd_raw, cx),
                ID_TOGGLE if app.installed => app.toggle_enabled(!app.enabled, cx),
                ID_RESTART => app.restart_explorer(cx),
                ID_EXIT => {
                    app.force_quit.store(true, Ordering::Release);
                    app.tray.shutdown();
                    cx.quit();
                }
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
            let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);

            let mut started_ok = false;
            let _ = weak.update(cx, |app, cx| {
                let Some(handle) = app.popup_window.clone() else {
                    return;
                };
                app.shell_backend
                    .load_shell_extensions(seq, target.clone(), can_paste, extended);
                popup_menu::show_menu_popup(
                    &handle,
                    seq,
                    MenuRequest {
                        x,
                        y,
                        top_actions: menu.top_actions,
                        items: menu.items,
                        is_shell_menu: false,
                        tpm_align: 0,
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

            // Execute immediately on the background thread once the user clicks, avoiding
            // an extra GPUI main-thread round-trip before dispatching the shell action.
            cx.background_executor()
                .spawn(async move {
                    let selected = ui_reply_rx.recv().unwrap_or(0);
                    shell_menu::execute_action(selected, seq, &target, &backend_exec);
                })
                .await;
        })
        .detach();
    }

    fn handle_pre_show(&mut self, seq: u64, x: i32, y: i32, cx: &mut Context<Self>) {
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::pre_show_popup(handle, seq, x, y, cx);
        }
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

        let (request, classic_items) = if request.is_shell_menu {
            shell_menu::organize_classic_shell_menu(request)
        } else {
            (request, None)
        };
        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, seq, request, classic_items, ui_reply_tx, cx);

        cx.spawn(async move |_this, cx| {
            let selected = cx
                .background_executor()
                .spawn(async move { ui_reply_rx.recv().unwrap_or(0) })
                .await;
            let _ = pipe_reply.send(selected);
        })
        .detach();
    }

    fn handle_taskbar_event(&mut self, event: taskbar_menu::TaskbarEvent, cx: &mut Context<Self>) {
        let Some(handle) = self.popup_window.clone() else {
            return;
        };
        let (kind, request) = match event {
            taskbar_menu::TaskbarEvent::Dismiss => {
                popup_menu::dismiss_popup(&handle, cx);
                return;
            }
            taskbar_menu::TaskbarEvent::Menu {
                kind,
                x,
                y,
                tpm_align,
            } => (kind, taskbar_menu::build_menu_request(kind, x, y, tpm_align)),
        };

        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, 0, request, None, ui_reply_tx, cx);

        cx.background_executor()
            .spawn(async move {
                let selected = ui_reply_rx.recv().unwrap_or(0);
                taskbar_menu::execute_menu_command(kind, selected);
            })
            .detach();
    }

    fn set_theme_preference(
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
        let _ = registry::set_theme_preference(pref);
        cx.notify();
    }

    fn toggle_enabled(&mut self, next: bool, cx: &mut Context<Self>) {
        if registry::set_enabled(next).is_ok() {
            self.enabled = next;
            taskbar_menu::set_active(self.installed && next);
            self.tray.update_status(self.installed, next);
            if next {
                explorer_attach::poke();
            }
        }
        cx.notify();
    }

    fn toggle_adapt_accent(&mut self, next: bool, cx: &mut Context<Self>) {
        self.adapt_accent = next;
        let _ = registry::set_adapt_accent_color(next);
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::set_adapt_accent(handle, next, cx);
        }
        cx.notify();
    }

    fn toggle_auto_startup(&mut self, next: bool, cx: &mut Context<Self>) {
        match registry::set_auto_startup(next) {
            Ok(()) => {
                self.auto_startup = next;
                self.hook_error = None;
            }
            Err(err) => {
                self.hook_error = Some(err);
            }
        }
        cx.notify();
    }

    fn toggle_start_in_tray(&mut self, next: bool, cx: &mut Context<Self>) {
        self.start_in_tray = next;
        let _ = registry::set_start_in_tray(next);
        cx.notify();
    }

    fn toggle_close_to_tray(&mut self, next: bool, cx: &mut Context<Self>) {
        self.close_to_tray = next;
        self.close_to_tray_flag.store(next, Ordering::Release);
        let _ = registry::set_close_to_tray(next);
        cx.notify();
    }

    fn install_hook(&mut self, cx: &mut Context<Self>) {
        match registry::install_hook() {
            Ok(_) => {
                self.installed = true;
                self.enabled = true;
                self.hook_error = None;
                taskbar_menu::set_active(true);
                self.tray.update_status(true, true);
                explorer_attach::poke();
            }
            Err(err) => {
                self.hook_error = Some(err);
            }
        }
        cx.notify();
    }

    fn uninstall_hook(&mut self, cx: &mut Context<Self>) {
        match registry::uninstall_hook() {
            Ok(()) => {
                self.installed = false;
                self.enabled = false;
                self.hook_error = None;
                taskbar_menu::set_active(false);
                self.tray.update_status(false, false);
            }
            Err(err) => {
                self.hook_error = Some(err);
            }
        }
        cx.notify();
    }

    fn restart_explorer(&mut self, cx: &mut Context<Self>) {
        let _ = registry::restart_explorer();
        explorer_attach::poke();
        cx.notify();
    }
}

fn setting_row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    theme: &Theme,
) -> impl IntoElement {
    h_flex()
        .justify_between()
        .items_center()
        .gap_3()
        .child(
            v_flex()
                .gap(px(2.))
                .min_w_0()
                .child(div().text_sm().font_medium().child(title))
                .child(
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(description),
                ),
        )
        .child(control)
}

impl Render for LynxMenuApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (pill_label, pill_bg, pill_fg) = if self.installed && self.enabled {
            ("Active", theme.success, theme.success_foreground)
        } else if self.installed {
            ("Paused", theme.warning, theme.warning_foreground)
        } else {
            ("Not Installed", theme.muted, theme.muted_foreground)
        };

        v_flex()
            .size_full()
            .p_5()
            .gap_4()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        v_flex()
                            .gap(px(2.))
                            .child(div().text_lg().font_semibold().child("LynxMenu"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child("Fast native Rust + GPUI context menu for Windows 11"),
                            ),
                    )
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(3.))
                            .rounded(px(999.))
                            .bg(pill_bg)
                            .text_xs()
                            .font_medium()
                            .text_color(pill_fg)
                            .child(pill_label),
                    ),
            )
            .child(
                v_flex()
                    .p_4()
                    .gap_3()
                    .rounded(px(8.))
                    .bg(theme.secondary)
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_medium()
                                            .child("Replace Windows 11 right-click menu"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Instant on/off once installed · Hold Ctrl to bypass"),
                                    ),
                            )
                            .child(
                                Switch::new("enable-lynxmenu")
                                    .checked(self.enabled)
                                    .on_change(cx.listener(|this, next, _, cx| {
                                        this.toggle_enabled(*next, cx);
                                    })),
                            ),
                    )
                    .child(div().w_full().h(px(1.)).bg(theme.border))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .gap(px(2.))
                                    .child(div().text_sm().font_medium().child("Theme"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Follow Windows or choose Light / Dark"),
                                    ),
                            )
                            .child(
                                ButtonGroup::new("theme-mode")
                                    .small()
                                    .outline()
                                    .child(
                                        Button::new("theme-system")
                                            .label("System")
                                            .selected(
                                                self.theme_pref
                                                    == registry::ThemePreference::System,
                                            ),
                                    )
                                    .child(
                                        Button::new("theme-light")
                                            .label("Light")
                                            .selected(
                                                self.theme_pref
                                                    == registry::ThemePreference::Light,
                                            ),
                                    )
                                    .child(
                                        Button::new("theme-dark")
                                            .label("Dark")
                                            .selected(
                                                self.theme_pref
                                                    == registry::ThemePreference::Dark,
                                            ),
                                    )
                                    .on_click(cx.listener(|this, indices: &Vec<usize>, window, cx| {
                                        let pref = match indices.first().copied() {
                                            Some(0) => registry::ThemePreference::System,
                                            Some(1) => registry::ThemePreference::Light,
                                            Some(2) => registry::ThemePreference::Dark,
                                            _ => return,
                                        };
                                        this.set_theme_preference(pref, window, cx);
                                    })),
                            ),
                    )
                    .child(div().w_full().h(px(1.)).bg(theme.border))
                    .child(setting_row(
                        "Adapt to accent color",
                        "Tint menu glass with your Windows accent color",
                        Switch::new("adapt-accent")
                            .checked(self.adapt_accent)
                            .on_change(cx.listener(|this, next, _, cx| {
                                this.toggle_adapt_accent(*next, cx);
                            })),
                        theme,
                    ))
                    .child(div().w_full().h(px(1.)).bg(theme.border))
                    .child(setting_row(
                        "Launch on Windows startup",
                        "Automatically start LynxMenu when you sign in",
                        Switch::new("auto-startup")
                            .checked(self.auto_startup)
                            .on_change(cx.listener(|this, next, _, cx| {
                                this.toggle_auto_startup(*next, cx);
                            })),
                        theme,
                    ))
                    .child(div().w_full().h(px(1.)).bg(theme.border))
                    .child(setting_row(
                        "Start minimized to tray",
                        "Keep the window hidden in the system tray on startup",
                        Switch::new("start-in-tray")
                            .checked(self.start_in_tray)
                            .on_change(cx.listener(|this, next, _, cx| {
                                this.toggle_start_in_tray(*next, cx);
                            })),
                        theme,
                    ))
                    .child(div().w_full().h(px(1.)).bg(theme.border))
                    .child(setting_row(
                        "Close button moves to tray",
                        "Click X to hide to tray · Hold Ctrl + X to exit completely",
                        Switch::new("close-to-tray")
                            .checked(self.close_to_tray)
                            .on_change(cx.listener(|this, next, _, cx| {
                                this.toggle_close_to_tray(*next, cx);
                            })),
                        theme,
                    ))
                    .child(div().w_full().h(px(1.)).bg(theme.border))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(if !self.installed {
                                Button::new("install-hook")
                                    .primary()
                                    .small()
                                    .label("Install Hook (Per-User)")
                                    .on_click(cx.listener(|this, _, _, cx| this.install_hook(cx)))
                            } else {
                                Button::new("uninstall-hook")
                                    .danger()
                                    .small()
                                    .label("Uninstall Hook")
                                    .on_click(cx.listener(|this, _, _, cx| this.uninstall_hook(cx)))
                            })
                            .child(
                                Button::new("restart-explorer")
                                    .small()
                                    .label("Restart Explorer")
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.restart_explorer(cx)),
                                    ),
                            ),
                    )
                    .children(self.hook_error.as_ref().map(|err| {
                        div()
                            .text_xs()
                            .text_color(theme.danger)
                            .child(err.clone())
                    })),
            )
    }
}

fn main() {
    registry::sync_auto_startup_if_enabled();
    let start_in_tray = registry::start_in_tray();
    let pipe_rx = pipe_server::start();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_theme_preference(registry::theme_preference(), None, cx);

            let bounds = Bounds::centered(None, size(px(520.), px(555.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("LynxMenu".into()),
                    ..Default::default()
                }),
                focus: !start_in_tray,
                show: !start_in_tray,
                is_resizable: false,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| LynxMenuApp::new(pipe_rx, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
