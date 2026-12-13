#![cfg_attr(not(test), windows_subsystem = "windows")]

mod pipe_server;
mod popup_menu;
mod registry;

use std::sync::mpsc;
use std::time::Instant;

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    switch::Switch,
    v_flex,
};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Task, TaskExt as _, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, px, size,
};
use rustclick_protocol::{MenuEntry, MenuRequest};

struct RustClickApp {
    installed: bool,
    enabled: bool,
    status_note: SharedString,
    last_event: SharedString,
    intercepted_count: u64,
    active_popup: Option<AnyWindowHandle>,
    _pipe_task: Task<()>,
}

impl RustClickApp {
    fn new(rx: async_channel::Receiver<pipe_server::IncomingMenu>, cx: &mut Context<Self>) -> Self {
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

        let pipe_task = cx.spawn(async move |this, cx| {
            while let Ok(incoming) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    app.handle_incoming_menu(incoming, cx);
                });
            }
        });

        Self {
            installed,
            enabled,
            status_note,
            last_event: "Waiting for right-click…".into(),
            intercepted_count: 0,
            active_popup: None,
            _pipe_task: pipe_task,
        }
    }

    fn handle_incoming_menu(
        &mut self,
        incoming: pipe_server::IncomingMenu,
        cx: &mut Context<Self>,
    ) {
        self.close_existing_popup(cx);

        let started = Instant::now();
        let item_count = incoming.request.items.len();
        let (ui_reply_tx, ui_reply_rx) = mpsc::sync_channel::<u32>(1);
        let pipe_reply = incoming.reply;

        let weak_open = cx.weak_entity();
        popup_menu::open_popup(
            incoming.request,
            ui_reply_tx,
            move |handle, cx| {
                let _ = weak_open.update(cx, |app, _| {
                    app.active_popup = Some(handle);
                });
            },
            cx,
        );
        self.intercepted_count += 1;
        self.last_event = format!(
            "Menu #{}: {} items shown ({} ms)",
            self.intercepted_count,
            item_count,
            started.elapsed().as_millis()
        )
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
                app.active_popup = None;
                app.last_event = if selected == 0 {
                    format!("Menu #{}: dismissed ({item_count} items)", app.intercepted_count).into()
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

    fn close_existing_popup(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.active_popup.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
        }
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
        self.close_existing_popup(cx);
        let (x, y) = popup_menu::cursor_pos();
        let sample = MenuRequest {
            x,
            y,
            items: vec![
                MenuEntry::Item {
                    id: 101,
                    label: "Open".into(),
                    shortcut: Some("Enter".into()),
                    disabled: false,
                    checked: false,
                },
                MenuEntry::Item {
                    id: 102,
                    label: "Open in Terminal".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                },
                MenuEntry::Separator,
                MenuEntry::Item {
                    id: 103,
                    label: "Cut".into(),
                    shortcut: Some("Ctrl+X".into()),
                    disabled: false,
                    checked: false,
                },
                MenuEntry::Item {
                    id: 104,
                    label: "Copy".into(),
                    shortcut: Some("Ctrl+C".into()),
                    disabled: false,
                    checked: false,
                },
                MenuEntry::Item {
                    id: 105,
                    label: "Paste".into(),
                    shortcut: Some("Ctrl+V".into()),
                    disabled: true,
                    checked: false,
                },
                MenuEntry::Separator,
                MenuEntry::Submenu {
                    label: "New".into(),
                    disabled: false,
                    children: vec![
                        MenuEntry::Item {
                            id: 201,
                            label: "Folder".into(),
                            shortcut: None,
                            disabled: false,
                            checked: false,
                        },
                        MenuEntry::Item {
                            id: 202,
                            label: "Text Document".into(),
                            shortcut: None,
                            disabled: false,
                            checked: false,
                        },
                    ],
                },
                MenuEntry::Separator,
                MenuEntry::Item {
                    id: 106,
                    label: "Properties".into(),
                    shortcut: Some("Alt+Enter".into()),
                    disabled: false,
                    checked: false,
                },
            ],
        };

        let (tx, rx) = mpsc::sync_channel::<u32>(1);
        let weak_open = cx.weak_entity();
        popup_menu::open_popup(
            sample,
            tx,
            move |handle, cx| {
                let _ = weak_open.update(cx, |app, _| {
                    app.active_popup = Some(handle);
                });
            },
            cx,
        );
        let weak = cx.weak_entity();
        cx.spawn(async move |_this, cx| {
            let selected = cx
                .background_executor()
                .spawn(async move { rx.recv().unwrap_or(0) })
                .await;
            let _ = weak.update(cx, |app, cx| {
                app.active_popup = None;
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
            ("Paused", theme.warning, theme.foreground)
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
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            let bounds = Bounds::centered(None, size(px(520.), px(360.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("RustClick".into()),
                    ..Default::default()
                }),
                is_resizable: false,
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |_window, cx| {
                cx.new(|cx| RustClickApp::new(pipe_rx, cx))
            })
            .detach_and_log_err(cx);
        });
}
