#![cfg_attr(not(test), windows_subsystem = "windows")]

mod pipe_server;
mod popup_menu;
mod registry;
mod shell_menu;

use std::sync::{Arc, mpsc};
use std::time::Instant;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Selectable as _, Sizable as _, Theme, ThemeMode,
    button::{Button, ButtonGroup, ButtonVariants as _},
    h_flex,
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Task, TaskExt as _, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use rustclick_protocol::{MenuEntry, MenuIcon, MenuRequest, TopAction};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::core::BOOL;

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

struct RustClickApp {
    installed: bool,
    enabled: bool,
    theme_pref: registry::ThemePreference,
    status_note: SharedString,
    last_event: SharedString,
    intercepted_count: u64,
    popup_window: Option<popup_menu::PopupWindow>,
    last_preshow: Option<(u64, Instant)>,
    shell_backend: Arc<shell_menu::ShellBackend>,
    _appearance_sub: Subscription,
    _pipe_task: Task<()>,
    _more_task: Task<()>,
}

impl RustClickApp {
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

        let status_note = if installed && enabled {
            "Hook installed and active. Hold Ctrl while right-clicking for the native Windows 11 menu."
                .into()
        } else if installed {
            "Hook installed, currently paused. Toggle on to replace the Windows 11 menu instantly."
                .into()
        } else {
            "Hook not installed yet. Click Preview to test the GPUI popup, or Install Hook to replace Explorer's menu."
                .into()
        };

        let (backend, more_rx) = shell_menu::ShellBackend::start();
        let shell_backend = Arc::new(backend);

        let weak_warm = cx.weak_entity();
        popup_menu::warm_up_popup(
            move |handle, cx| {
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
                        received_at,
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
                        received_at,
                        cx,
                    ),
                    pipe_server::PipeEvent::PreShow {
                        seq,
                        x,
                        y,
                        received_at,
                    } => app.handle_pre_show(seq, x, y, received_at, cx),
                    pipe_server::PipeEvent::ShowMenu {
                        seq,
                        request,
                        reply,
                        received_at,
                    } => app.handle_show_menu(seq, request, reply, received_at, cx),
                });
            }
        });

        Self {
            installed,
            enabled,
            theme_pref,
            status_note,
            last_event: "Waiting for right-click…".into(),
            intercepted_count: 0,
            popup_window: None,
            last_preshow: None,
            shell_backend,
            _appearance_sub: appearance_sub,
            _pipe_task: pipe_task,
            _more_task: more_task,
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
        received_at: Instant,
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
            let item_count = menu.items.len() + menu.top_actions.len();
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
                    },
                    ui_reply_tx,
                    cx,
                );
                started_ok = true;
                app.intercepted_count += 1;
                app.last_event = format!(
                    "Instant Menu #{}: {} items shown in {} ms (extensions async)",
                    app.intercepted_count,
                    item_count,
                    received_at.elapsed().as_millis()
                )
                .into();
                cx.notify();
            });

            if !started_ok {
                return;
            }

            // Execute immediately on the background thread once the user clicks, avoiding
            // an extra GPUI main-thread round-trip before dispatching the shell action.
            let selected = cx
                .background_executor()
                .spawn(async move {
                    let selected = ui_reply_rx.recv().unwrap_or(0);
                    shell_menu::execute_action(selected, seq, &target, &backend_exec);
                    selected
                })
                .await;

            let _ = weak.update(cx, |app, cx| {
                app.last_event = if selected == 0 {
                    format!(
                        "Instant Menu #{}: dismissed ({item_count} items)",
                        app.intercepted_count
                    )
                    .into()
                } else {
                    format!(
                        "Instant Menu #{}: ran command {selected} ({item_count} items)",
                        app.intercepted_count
                    )
                    .into()
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn handle_pre_show(
        &mut self,
        seq: u64,
        x: i32,
        y: i32,
        received_at: Instant,
        cx: &mut Context<Self>,
    ) {
        self.last_preshow = Some((seq, received_at));
        if let Some(handle) = self.popup_window.as_ref() {
            popup_menu::pre_show_popup(handle, seq, x, y, cx);
        }
    }

    fn handle_show_menu(
        &mut self,
        seq: u64,
        request: MenuRequest,
        pipe_reply: mpsc::SyncSender<u32>,
        received_at: Instant,
        cx: &mut Context<Self>,
    ) {
        let Some(handle) = self.popup_window.clone() else {
            let _ = pipe_reply.send(0);
            return;
        };

        let item_count = request.items.len();
        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, seq, request, ui_reply_tx, cx);

        let ui_ms = received_at.elapsed().as_millis();
        let explorer_ms = self
            .last_preshow
            .take()
            .filter(|(s, _)| seq != 0 && *s == seq)
            .map(|(_, at)| received_at.saturating_duration_since(at).as_millis());

        self.intercepted_count += 1;
        self.last_event = match explorer_ms {
            Some(exp_ms) => format!(
                "Menu #{}: {} items · instant pre-show, Explorer {} ms + UI {} ms",
                self.intercepted_count, item_count, exp_ms, ui_ms
            ),
            None => format!(
                "Menu #{}: {} items · UI {} ms",
                self.intercepted_count, item_count, ui_ms
            ),
        }
        .into();
        cx.notify();

        let weak = cx.weak_entity();
        cx.spawn(async move |_this, cx| {
            let selected = cx
                .background_executor()
                .spawn(async move { ui_reply_rx.recv().unwrap_or(0) })
                .await;
            let _ = pipe_reply.send(selected);
            let _ = weak.update(cx, |app, cx| {
                app.last_event = if selected == 0 {
                    format!(
                        "Menu #{}: dismissed ({item_count} items)",
                        app.intercepted_count
                    )
                    .into()
                } else {
                    format!(
                        "Menu #{}: ran command ID {selected} ({item_count} items)",
                        app.intercepted_count
                    )
                    .into()
                };
                cx.notify();
            });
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
        if let Err(err) = registry::set_theme_preference(pref) {
            self.status_note = format!("Failed to save theme preference: {err}").into();
        }
        cx.notify();
    }

    fn toggle_enabled(&mut self, next: bool, cx: &mut Context<Self>) {
        match registry::set_enabled(next) {
            Ok(()) => {
                self.enabled = next;
                self.status_note = if next {
                    if self.installed {
                        "Active — next right-click in Explorer uses RustClick (no restart needed)."
                            .into()
                    } else {
                        "Enabled flag saved. Click Install Hook to register with Explorer.".into()
                    }
                } else {
                    "Paused — next right-click in Explorer opens the native Windows 11 menu."
                        .into()
                };
            }
            Err(err) => {
                self.status_note = format!("Failed to update Enabled state: {err}").into();
            }
        }
        cx.notify();
    }

    fn install_hook(&mut self, cx: &mut Context<Self>) {
        match registry::install_hook() {
            Ok(path) => {
                self.installed = true;
                self.enabled = true;
                self.status_note = format!(
                    "Installed ({}). Click Restart Explorer once so Windows loads the hook.",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("DLL")
                )
                .into();
            }
            Err(err) => {
                self.status_note = err.into();
            }
        }
        cx.notify();
    }

    fn uninstall_hook(&mut self, cx: &mut Context<Self>) {
        match registry::uninstall_hook() {
            Ok(()) => {
                self.installed = false;
                self.enabled = false;
                self.status_note =
                    "Uninstalled from HKCU. Native Windows 11 menu restored (restart Explorer to unload DLL)."
                        .into();
            }
            Err(err) => {
                self.status_note = err.into();
            }
        }
        cx.notify();
    }

    fn restart_explorer(&mut self, cx: &mut Context<Self>) {
        match registry::restart_explorer() {
            Ok(()) => {
                self.status_note =
                    "Explorer restarted. Right-click any file or the desktop to test!".into();
            }
            Err(err) => {
                self.status_note = err.into();
            }
        }
        cx.notify();
    }

    fn open_preview(&mut self, cx: &mut Context<Self>) {
        let Some(handle) = self.popup_window.clone() else {
            self.last_event = "Popup window still warming up…".into();
            cx.notify();
            return;
        };
        let (x, y) = popup_menu::cursor_pos();
        let sample = MenuRequest {
            x,
            y,
            top_actions: vec![
                TopAction {
                    id: 103,
                    label: "Cut".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("scissors".into())),
                },
                TopAction {
                    id: 104,
                    label: "Copy".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("copy".into())),
                },
                TopAction {
                    id: 107,
                    label: "Rename".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("text-cursor-input".into())),
                },
                TopAction {
                    id: 108,
                    label: "Share".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("share".into())),
                },
                TopAction {
                    id: 109,
                    label: "Delete".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("trash".into())),
                },
            ],
            items: vec![
                MenuEntry::Item {
                    id: 101,
                    label: "Open".into(),
                    shortcut: Some("Enter".into()),
                    disabled: false,
                    checked: false,
                    icon: Some(MenuIcon::Named("external-link".into())),
                },
                MenuEntry::Submenu {
                    label: "Open with".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("app-window".into())),
                    children: vec![
                        MenuEntry::Item {
                            id: 201,
                            label: "Notepad".into(),
                            shortcut: None,
                            disabled: false,
                            checked: false,
                            icon: Some(MenuIcon::Named("file-text".into())),
                        },
                        MenuEntry::Item {
                            id: 202,
                            label: "Choose another app".into(),
                            shortcut: None,
                            disabled: false,
                            checked: false,
                            icon: Some(MenuIcon::Named("app-window".into())),
                        },
                    ],
                },
                MenuEntry::Item {
                    id: 105,
                    label: "Copy as path".into(),
                    shortcut: Some("Ctrl+Shift+C".into()),
                    disabled: false,
                    checked: false,
                    icon: Some(MenuIcon::Named("link".into())),
                },
                MenuEntry::Item {
                    id: 106,
                    label: "Properties".into(),
                    shortcut: Some("Alt+Enter".into()),
                    disabled: false,
                    checked: false,
                    icon: Some(MenuIcon::Named("wrench".into())),
                },
                MenuEntry::Separator,
                MenuEntry::Item {
                    id: 102,
                    label: "Open in Terminal".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    icon: Some(MenuIcon::Named("square-terminal".into())),
                },
                MenuEntry::Submenu {
                    label: "App extensions".into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("blocks".into())),
                    children: vec![MenuEntry::Item {
                        id: 203,
                        label: "Open with Zed".into(),
                        shortcut: None,
                        disabled: false,
                        checked: false,
                        icon: Some(MenuIcon::Named("file-text".into())),
                    }],
                },
                MenuEntry::Item {
                    id: 110,
                    label: "Show more options".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    icon: Some(MenuIcon::Named("square-arrow-out-up-right".into())),
                },
            ],
        };

        let (tx, rx) = mpsc::sync_channel::<u32>(1);
        popup_menu::show_menu_popup(&handle, 0, sample, tx, cx);
        let weak = cx.weak_entity();
        cx.spawn(async move |_this, cx| {
            let selected = cx
                .background_executor()
                .spawn(async move { rx.recv().unwrap_or(0) })
                .await;
            let _ = weak.update(cx, |app, cx| {
                app.last_event = if selected == 0 {
                    "Preview popup dismissed".into()
                } else {
                    format!("Preview clicked item ID {selected}").into()
                };
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for RustClickApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (pill_label, pill_bg, pill_fg) = if self.installed && self.enabled {
            ("Active", theme.success, theme.success_foreground)
        } else if self.installed {
            ("Paused", theme.warning, theme.warning_foreground)
        } else {
            ("Not Installed", theme.muted, theme.muted_foreground)
        };

        let dll_found = registry::hook_dll_path().exists();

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
                            .child(div().text_lg().font_semibold().child("RustClick"))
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
                                Switch::new("enable-rustclick")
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
                            )
                            .child(
                                Button::new("preview-popup")
                                    .small()
                                    .label("Preview Popup")
                                    .on_click(cx.listener(|this, _, _, cx| this.open_preview(cx))),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .p_3()
                    .gap_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.foreground)
                            .child(self.status_note.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(self.last_event.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(if dll_found {
                                theme.muted_foreground
                            } else {
                                theme.danger
                            })
                            .child(if dll_found {
                                format!("Hook DLL: {}", registry::hook_dll_path().display())
                            } else {
                                format!(
                                    "Hook DLL missing: {} (run `cargo build --workspace`)",
                                    registry::hook_dll_path().display()
                                )
                            }),
                    ),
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

            let bounds = Bounds::centered(None, size(px(520.), px(420.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("RustClick".into()),
                    ..Default::default()
                }),
                is_resizable: false,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| RustClickApp::new(pipe_rx, window, cx))
            })
            .detach_and_log_err(cx);
        });
}
