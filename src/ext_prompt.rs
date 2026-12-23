//! Compact HeroUI prompt window for changing one or more selected files' extension.

use std::path::PathBuf;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, TitleBar, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Styled as _, Subscription, Window,
    WindowBackgroundAppearance, WindowBounds, div, prelude::FluentBuilder as _, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    SWP_NOZORDER, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos,
};

use crate::heroui::{HeroButton, HeroTokens};
use crate::shell_menu;

const PROMPT_WIDTH: f32 = 380.0;
const PROMPT_HEIGHT: f32 = 200.0;

struct ExtPromptView {
    target: shell_menu::ExplorerTarget,
    file_count: usize,
    summary_label: String,
    input: Entity<InputState>,
    error: Option<&'static str>,
    _sub: Subscription,
}

impl ExtPromptView {
    fn new(
        target: shell_menu::ExplorerTarget,
        files: Vec<PathBuf>,
        initial_ext: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let s = crate::i18n::active_language().strings();
        let file_count = files.len();
        let summary_label = if file_count == 1 {
            files[0]
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            s.util_change_ext_multi_tpl
                .replace("{count}", &file_count.to_string())
        };

        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx);
            state.set_value(initial_ext, window, cx);
            state.set_placeholder(s.util_change_ext_placeholder, window, cx);
            state
        });
        input.read(cx).focus_handle(cx).focus(window, cx);

        let sub = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let val = input.read(cx).value();
                    let next_err = if shell_menu::validate_extension_input(val.as_str()).is_ok() {
                        None
                    } else {
                        Some(crate::i18n::active_language().strings().util_change_ext_invalid)
                    };
                    if this.error != next_err {
                        this.error = next_err;
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { .. } => {
                    this.submit(window, cx);
                }
                _ => {}
            },
        );

        Self {
            target,
            file_count,
            summary_label,
            input,
            error: None,
            _sub: sub,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.input.read(cx).value().to_string();
        match shell_menu::validate_extension_input(&raw) {
            Ok(cleaned) => {
                let target = self.target.clone();
                cx.background_executor()
                    .spawn(async move {
                        shell_menu::change_selected_extension(&target, &cleaned);
                    })
                    .detach();
                window.remove_window();
            }
            Err(_) => {
                self.error = Some(crate::i18n::active_language().strings().util_change_ext_invalid);
                cx.notify();
            }
        }
    }
}

impl gpui_kit::Render for ExtPromptView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = crate::i18n::active_language();
        let s = lang.strings();
        let rtl = lang.is_rtl();
        let theme = cx.theme();
        let tokens = HeroTokens::for_theme(theme);
        crate::set_window_dark_titlebar(window, theme.is_dark());

        let has_error = self.error.is_some();
        let title_dir = if rtl {
            v_flex().items_end()
        } else {
            v_flex().items_start()
        };
        let buttons = if rtl {
            h_flex()
                .w_full()
                .justify_start()
                .gap_2()
                .child(
                    HeroButton::new("ext-prompt-ok")
                        .label(s.util_change_ext_apply)
                        .primary()
                        .sm()
                        .disabled(has_error || self.file_count == 0)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit(window, cx);
                        })),
                )
                .child(
                    HeroButton::new("ext-prompt-cancel")
                        .label(s.inst_cancel)
                        .secondary()
                        .sm()
                        .on_click(|_, window, _| {
                            window.remove_window();
                        }),
                )
        } else {
            h_flex()
                .w_full()
                .justify_end()
                .gap_2()
                .child(
                    HeroButton::new("ext-prompt-cancel")
                        .label(s.inst_cancel)
                        .secondary()
                        .sm()
                        .on_click(|_, window, _| {
                            window.remove_window();
                        }),
                )
                .child(
                    HeroButton::new("ext-prompt-ok")
                        .label(s.util_change_ext_apply)
                        .primary()
                        .sm()
                        .disabled(has_error || self.file_count == 0)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit(window, cx);
                        })),
                )
        };

        v_flex()
            .id("ext-prompt-root")
            .size_full()
            .bg(tokens.overlay)
            .text_color(tokens.overlay_foreground)
            .p_4()
            .gap_3()
            .justify_between()
            .on_key_down(|ev, window, _| {
                if ev.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .child(
                title_dir
                    .w_full()
                    .gap_1()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(s.util_change_ext_dialog_title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(tokens.muted)
                            .truncate()
                            .w_full()
                            .child(self.summary_label.clone()),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap_1()
                    .child(
                        Input::new(&self.input)
                            .w_full()
                            .cleanable(true)
                            .bordered(true),
                    )
                    .when_some(self.error, |el, msg| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(tokens.danger_soft_foreground)
                                .child(msg),
                        )
                    }),
            )
            .child(buttons)
    }
}

fn clamp_prompt_origin(anchor_x: i32, anchor_y: i32, width: i32, height: i32, work: RECT) -> (i32, i32) {
    let max_x = (work.right - width).max(work.left);
    let max_y = (work.bottom - height).max(work.top);
    (
        anchor_x.clamp(work.left, max_x),
        anchor_y.clamp(work.top, max_y),
    )
}

/// Opens a compact prompt window near `(anchor_x, anchor_y)` pre-filled with the first selected file's extension.
pub fn open(target: shell_menu::ExplorerTarget, anchor_x: i32, anchor_y: i32, cx: &mut App) {
    let files: Vec<PathBuf> = target
        .selected
        .iter()
        .filter(|p| p.is_file())
        .cloned()
        .collect();
    if files.is_empty() {
        return;
    }
    let initial_ext = files[0]
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();

    let (work, _full, scale) = crate::popup_menu::monitor_bounds_and_scale(anchor_x, anchor_y);
    let est_w = (PROMPT_WIDTH * scale).round() as i32;
    let est_h = (PROMPT_HEIGHT * scale).round() as i32;
    let (pos_x, pos_y) = clamp_prompt_origin(anchor_x, anchor_y, est_w, est_h, work);

    let bounds = Bounds::centered(None, size(px(PROMPT_WIDTH), px(PROMPT_HEIGHT)), cx);
    let mut options = TitleBar::window_options();
    options.window_bounds = Some(WindowBounds::Windowed(bounds));
    options.window_min_size = Some(size(px(320.0), px(180.0)));
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some(
            crate::i18n::active_language()
                .strings()
                .util_change_ext_dialog_title
                .into(),
        );
    }
    options.focus = true;
    // Show only after moving the HWND to the click coordinates so it never flashes at center.
    options.show = false;
    options.is_resizable = false;
    options.window_background = WindowBackgroundAppearance::Opaque;

    let _ = gpui_kit::open_window(options, cx, move |window, cx| {
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(raw) = handle.as_raw()
        {
            let hwnd = HWND(raw.hwnd.get() as *mut _);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    pos_x,
                    pos_y,
                    est_w,
                    est_h,
                    SWP_NOZORDER | SWP_SHOWWINDOW,
                );
                let _ = SetForegroundWindow(hwnd);
            }
        }
        cx.new(|cx| ExtPromptView::new(target, files, initial_ext, window, cx))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_prompt_inside_monitor_work_area() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        assert_eq!(clamp_prompt_origin(400, 300, 380, 200, work), (400, 300));
        assert_eq!(clamp_prompt_origin(1800, 950, 380, 200, work), (1540, 832));
        assert_eq!(clamp_prompt_origin(-20, -10, 380, 200, work), (0, 0));
    }
}
