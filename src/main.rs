#![cfg_attr(not(test), windows_subsystem = "windows")]

mod explorer_attach;
mod pipe_server;
mod popup_menu;
mod registry;
mod shell_menu;
mod taskbar_menu;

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
    App, AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Task, TaskExt as _, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use lynxmenu_protocol::MenuRequest;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW,
    SM_CXSMICON, SM_CYSMICON, SendMessageW, WM_SETICON,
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
    hook_error: Option<String>,
    popup_window: Option<popup_menu::PopupWindow>,
    shell_backend: Arc<shell_menu::ShellBackend>,
    _appearance_sub: Subscription,
    _pipe_task: Task<()>,
    _more_task: Task<()>,
    _taskbar_task: Task<()>,
}

impl LynxMenuApp {
    fn new(
        rx: async_channel::Receiver<pipe_server::PipeEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Closing the control window exits cleanly so the hidden pre-warmed popup doesn't linger.
        window.on_window_should_close(cx, |_window, cx| {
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

        let installed = registry::is_hook_installed();
        let enabled = registry::is_enabled();
        let adapt_accent = registry::adapt_accent_color();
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

        Self {
            installed,
            enabled,
            theme_pref,
            adapt_accent,
            hook_error: None,
            popup_window: None,
            shell_backend,
            _appearance_sub: appearance_sub,
            _pipe_task: pipe_task,
            _more_task: more_task,
            _taskbar_task: taskbar_task,
        }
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
        let (request, is_winx) = match event {
            taskbar_menu::TaskbarEvent::Dismiss => {
                popup_menu::dismiss_popup(&handle, cx);
                return;
            }
            taskbar_menu::TaskbarEvent::WinX { x, y, tpm_align } => {
                (taskbar_menu::build_winx_request(x, y, tpm_align), true)
            }
            taskbar_menu::TaskbarEvent::TaskbarMenu { x, y, tpm_align } => {
                (taskbar_menu::build_taskbar_request(x, y, tpm_align), false)
            }
        };

        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, 0, request, None, ui_reply_tx, cx);

        cx.background_executor()
            .spawn(async move {
                let selected = ui_reply_rx.recv().unwrap_or(0);
                if is_winx {
                    taskbar_menu::execute_winx_command(selected);
                } else {
                    taskbar_menu::execute_taskbar_command(selected);
                }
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

    fn install_hook(&mut self, cx: &mut Context<Self>) {
        match registry::install_hook() {
            Ok(_) => {
                self.installed = true;
                self.enabled = true;
                self.hook_error = None;
                taskbar_menu::set_active(true);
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
                                            .child("Adapt to accent color"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Tint menu glass with your Windows accent color"),
                                    ),
                            )
                            .child(
                                Switch::new("adapt-accent")
                                    .checked(self.adapt_accent)
                                    .on_change(cx.listener(|this, next, _, cx| {
                                        this.toggle_adapt_accent(*next, cx);
                                    })),
                            ),
                    )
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
    let pipe_rx = pipe_server::start();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_theme_preference(registry::theme_preference(), None, cx);

            let bounds = Bounds::centered(None, size(px(520.), px(355.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("LynxMenu".into()),
                    ..Default::default()
                }),
                is_resizable: false,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| LynxMenuApp::new(pipe_rx, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
