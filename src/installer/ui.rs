//! Modern HeroUI v3 + Windows 11 Acrylic UI for the LynxMenu installer & uninstaller.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::{
    LogicalStyledExt as _, Scrollbar, ScrollbarPlacement, StyledExt as _, motion::transition,
};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, Size, TitleBar, h_flex,
    input::{Input, InputEvent, InputState},
    spinner::Spinner,
    v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ObjectFit, ParentElement as _,
    Render, RenderImage, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Subscription, Task, Window, div, img, prelude::FluentBuilder as _, px,
    relative,
};

use crate::heroui::{
    HeroAlert, HeroButton, HeroCard, HeroChip, HeroChipColor, HeroChipVariant, HeroDescriptionList,
    HeroMotion, HeroScrollShadow, HeroSelect, HeroSelectEvent, HeroSelectState, HeroSeparator,
    HeroTabItem, HeroTabs, HeroTokens,
};
use crate::{
    apply_font_preference, apply_theme_preference, decode_brand_icon, extract_hwnd_raw, i18n,
    registry, set_window_app_icon, set_window_dark_titlebar,
};

use super::ops::{
    self, DirError, InstallDone, TaskKey, UninstallDone, available_disk_bytes, default_install_dir,
    detect_existing_install, estimate_required_bytes, format_bytes, is_elevated,
    pick_folder_dialog, validate_install_dir,
};
use super::{APP_VERSION, ExistingInstall, InstallMode, InstallOptions, InstallScope};

const MIT_LICENSE_TEXT: &str = "\
MIT License

Copyright (c) LynxMenu Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and \
associated documentation files (the \"Software\"), to deal in the Software without restriction, \
including without limitation the rights to use, copy, modify, merge, publish, distribute, \
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is \
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or \
substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING \
BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND \
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, \
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WizardStep {
    Welcome,
    Options,
    Installing,
    Done,
    UninstallConfirm,
    Uninstalling,
    UninstallDone,
}

impl WizardStep {
    fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Options => 1,
            Self::Installing => 2,
            Self::Done => 3,
            Self::UninstallConfirm => 0,
            Self::Uninstalling => 1,
            Self::UninstallDone => 2,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Welcome => "welcome",
            Self::Options => "options",
            Self::Installing => "installing",
            Self::Done => "done",
            Self::UninstallConfirm => "uninstall-confirm",
            Self::Uninstalling => "uninstalling",
            Self::UninstallDone => "uninstall-done",
        }
    }
}

enum WorkerEvent {
    Progress {
        fraction: f32,
        task: TaskKey,
        log: String,
    },
    InstallFinished(Result<InstallDone, String>),
    UninstallFinished(Result<UninstallDone, String>),
}

pub struct InstallerView {
    mode: InstallMode,
    step: WizardStep,
    opts: InstallOptions,
    existing: Option<ExistingInstall>,
    elevated: bool,
    theme_pref: registry::ThemePreference,
    language_pref: i18n::LanguagePreference,
    language: i18n::Language,
    language_select: Entity<HeroSelectState>,
    dir_input: Entity<InputState>,
    dir_customized: bool,
    dir_error: Option<DirError>,
    required_bytes: u64,
    available_bytes: Option<u64>,
    license_accepted: bool,
    show_license: bool,
    show_details: bool,
    browsing_folder: bool,
    progress: f32,
    active_task: Option<TaskKey>,
    completed_tasks: Vec<TaskKey>,
    logs: Vec<String>,
    error_message: Option<String>,
    install_done: Option<InstallDone>,
    uninstall_done: Option<UninstallDone>,
    brand_icon: Option<Arc<RenderImage>>,
    focus_handle: FocusHandle,
    body_scroll: ScrollHandle,
    license_scroll: ScrollHandle,
    log_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
    _work_task: Option<Task<()>>,
}

impl InstallerView {
    pub fn new(
        mut opts: InstallOptions,
        theme_pref: registry::ThemePreference,
        language: i18n::Language,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        set_window_dark_titlebar(window, cx.theme().is_dark());
        set_window_app_icon(window);

        let existing = detect_existing_install();
        let elevated = is_elevated();

        if opts.mode == InstallMode::Install && opts.custom_dir.is_none()
            && let Some(ex) = existing.as_ref()
        {
            opts.scope = ex.scope;
            opts.custom_dir = Some(ex.install_dir.clone());
        } else if opts.mode == InstallMode::Uninstall
            && let Some(ex) = existing.as_ref()
        {
            opts.scope = ex.scope;
            if opts.custom_dir.is_none() {
                opts.custom_dir = Some(ex.install_dir.clone());
            }
        }

        let initial_dir = opts
            .custom_dir
            .clone()
            .unwrap_or_else(|| default_install_dir(opts.scope));
        let required_bytes = estimate_required_bytes();
        let available_bytes = available_disk_bytes(&initial_dir);

        let dir_input = cx.new(|cx| InputState::new(window, cx));
        let initial_dir_str = initial_dir.to_string_lossy().into_owned();
        dir_input.update(cx, |state, cx| {
            state.set_value(initial_dir_str.clone(), window, cx);
        });

        let language_pref = i18n::LanguagePreference::System;
        let lang_items = crate::language_select_items(language);
        let lang_select = cx.new(|cx| HeroSelectState::new(lang_items, Some(0), cx));

        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(&dir_input, window, |this, state, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let text = state.read(cx).value().to_string();
                let default_str = default_install_dir(this.opts.scope)
                    .to_string_lossy()
                    .into_owned();
                this.dir_customized = !text.trim().eq_ignore_ascii_case(default_str.trim());
                this.revalidate_dir(&text);
                cx.notify();
            }
        }));
        subs.push(
            cx.subscribe_in(&lang_select, window, |this, _, ev: &HeroSelectEvent, window, cx| {
                let HeroSelectEvent::Confirm(idx) = ev;
                if let Some(&pref) = i18n::LanguagePreference::ALL.get(*idx) {
                    this.set_language(pref, window, cx);
                }
            }),
        );
        subs.push(cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme_pref == registry::ThemePreference::System {
                apply_theme_preference(registry::ThemePreference::System, Some(window), cx);
                set_window_dark_titlebar(window, cx.theme().is_dark());
                cx.notify();
            }
        }));
        subs.push(cx.observe_window_activation(window, |_, _, cx| cx.notify()));

        let initial_step = match opts.mode {
            InstallMode::Install => WizardStep::Welcome,
            InstallMode::Uninstall => WizardStep::UninstallConfirm,
        };
        let auto_start_elevated = opts.elevated_relaunch;
        let brand_icon = decode_brand_icon(cx);
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let mut view = Self {
            mode: opts.mode,
            step: initial_step,
            opts,
            existing,
            elevated,
            theme_pref,
            language_pref,
            language,
            language_select: lang_select,
            dir_input,
            dir_customized: false,
            dir_error: None,
            required_bytes,
            available_bytes,
            license_accepted: auto_start_elevated,
            show_license: false,
            show_details: false,
            browsing_folder: false,
            progress: 0.0,
            active_task: None,
            completed_tasks: Vec::new(),
            logs: Vec::new(),
            error_message: None,
            install_done: None,
            uninstall_done: None,
            brand_icon,
            focus_handle,
            body_scroll: ScrollHandle::new(),
            license_scroll: ScrollHandle::new(),
            log_scroll: ScrollHandle::new(),
            _subscriptions: subs,
            _work_task: None,
        };
        view.revalidate_dir(&initial_dir_str);

        if auto_start_elevated {
            match view.mode {
                InstallMode::Install => view.start_install(window, cx),
                InstallMode::Uninstall => view.start_uninstall(cx),
            }
        }
        view
    }

    fn is_rtl(&self) -> bool {
        self.language.is_rtl()
    }

    fn current_dir_string(&self, cx: &gpui_kit::App) -> String {
        self.dir_input.read(cx).value().to_string()
    }

    fn revalidate_dir(&mut self, raw: &str) {
        let probe = std::path::Path::new(raw.trim());
        self.available_bytes = if raw.trim().is_empty() {
            None
        } else {
            available_disk_bytes(probe)
        };
        self.dir_error = validate_install_dir(raw, self.required_bytes).err();
    }

    fn set_theme_pref(
        &mut self,
        pref: registry::ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.theme_pref = pref;
        apply_theme_preference(pref, Some(window), cx);
        set_window_dark_titlebar(window, cx.theme().is_dark());
        cx.notify();
    }

    fn set_language(
        &mut self,
        pref: i18n::LanguagePreference,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.language_pref = pref;
        self.language = pref.resolve();
        i18n::set_active_language(self.language);
        apply_font_preference(&crate::config::FontPreference::SystemUi, self.language, None, cx);
        let items = crate::language_select_items(self.language);
        let idx = i18n::LanguagePreference::ALL
            .iter()
            .position(|&p| p == pref)
            .unwrap_or(0);
        self.language_select.update(cx, |sel, cx| {
            sel.set_items(items, cx);
            sel.set_selected_index(Some(idx), cx);
        });
        cx.notify();
    }

    fn select_scope(
        &mut self,
        scope: InstallScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.opts.scope == scope {
            return;
        }
        self.opts.scope = scope;
        if !self.dir_customized {
            let def = default_install_dir(scope).to_string_lossy().into_owned();
            self.dir_input.update(cx, |state, cx| {
                state.set_value(def.clone(), window, cx);
            });
            self.revalidate_dir(&def);
        }
        cx.notify();
    }

    fn reset_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let def = default_install_dir(self.opts.scope)
            .to_string_lossy()
            .into_owned();
        self.dir_customized = false;
        self.dir_input.update(cx, |state, cx| {
            state.set_value(def.clone(), window, cx);
        });
        self.revalidate_dir(&def);
        cx.notify();
    }

    fn browse_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.browsing_folder {
            return;
        }
        self.browsing_folder = true;
        let owner = extract_hwnd_raw(window);
        let title = self.language.strings().inst_dir_title.to_string();
        let initial = {
            let cur = self.current_dir_string(cx);
            let p = PathBuf::from(cur.trim());
            p.exists().then_some(p)
        };
        let win_handle = window.window_handle();
        cx.notify();

        self._work_task = Some(cx.spawn(async move |this, cx| {
            let picked = cx
                .background_executor()
                .spawn(async move { pick_folder_dialog(owner, &title, initial.as_deref()) })
                .await;
            let _ = win_handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |view, cx| {
                    view.browsing_folder = false;
                    if let Some(mut dir) = picked {
                        let ends_with_name = dir
                            .file_name()
                            .is_some_and(|n| n.eq_ignore_ascii_case("LynxMenu"));
                        if !ends_with_name {
                            dir = dir.join("LynxMenu");
                        }
                        let text = dir.to_string_lossy().into_owned();
                        view.dir_customized = true;
                        view.dir_input.update(cx, |state, cx| {
                            state.set_value(text.clone(), window, cx);
                        });
                        view.revalidate_dir(&text);
                    }
                    view._work_task = None;
                    cx.notify();
                });
            });
        }));
    }

    fn switch_to_uninstall(&mut self, cx: &mut Context<Self>) {
        self.mode = InstallMode::Uninstall;
        self.step = WizardStep::UninstallConfirm;
        self.error_message = None;
        self.logs.clear();
        self.completed_tasks.clear();
        if let Some(ex) = self.existing.as_ref() {
            self.opts.scope = ex.scope;
            self.opts.custom_dir = Some(ex.install_dir.clone());
        }
        cx.notify();
    }

    fn start_install(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let dir_str = self.current_dir_string(cx);
        self.revalidate_dir(&dir_str);
        if self.dir_error.is_some() {
            cx.notify();
            return;
        }
        let target_dir = PathBuf::from(dir_str.trim());

        if self.opts.scope == InstallScope::AllUsers && !self.elevated {
            let args = self.opts.to_relaunch_args(&target_dir);
            match ops::relaunch_elevated(&args) {
                Ok(()) => {
                    cx.quit();
                }
                Err(err) => {
                    self.error_message = Some(err);
                    cx.notify();
                }
            }
            return;
        }

        self.step = WizardStep::Installing;
        self.progress = 0.04;
        self.active_task = Some(TaskKey::Stop);
        self.completed_tasks.clear();
        self.logs.clear();
        self.error_message = None;
        self.install_done = None;
        cx.notify();

        let opts = self.opts.clone();
        let (tx, rx) = async_channel::unbounded::<WorkerEvent>();
        let tx_bg = tx.clone();
        std::thread::spawn(move || {
            let res = ops::run_install(&opts, &target_dir, |fraction, task, log| {
                let _ = tx_bg.send_blocking(WorkerEvent::Progress {
                    fraction,
                    task,
                    log,
                });
            });
            let _ = tx_bg.send_blocking(WorkerEvent::InstallFinished(res));
        });

        self._work_task = Some(cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                let done = matches!(ev, WorkerEvent::InstallFinished(_));
                let _ = this.update(cx, |view, cx| {
                    view.apply_worker_event(ev);
                    cx.notify();
                });
                if done {
                    break;
                }
            }
        }));
    }

    fn start_uninstall(&mut self, cx: &mut Context<Self>) {
        let target_dir = self
            .existing
            .as_ref()
            .map(|e| e.install_dir.clone())
            .or_else(|| self.opts.custom_dir.clone())
            .unwrap_or_else(|| default_install_dir(self.opts.scope));
        let scope = self
            .existing
            .as_ref()
            .map(|e| e.scope)
            .unwrap_or(self.opts.scope);

        if scope == InstallScope::AllUsers && !self.elevated {
            let args = self.opts.to_relaunch_args(&target_dir);
            match ops::relaunch_elevated(&args) {
                Ok(()) => {
                    cx.quit();
                }
                Err(err) => {
                    self.error_message = Some(err);
                    cx.notify();
                }
            }
            return;
        }

        self.step = WizardStep::Uninstalling;
        self.progress = 0.06;
        self.active_task = Some(TaskKey::Stop);
        self.completed_tasks.clear();
        self.logs.clear();
        self.error_message = None;
        self.uninstall_done = None;
        cx.notify();

        let remove_data = self.opts.remove_data;
        let (tx, rx) = async_channel::unbounded::<WorkerEvent>();
        std::thread::spawn(move || {
            let res = ops::run_uninstall(scope, &target_dir, remove_data, |fraction, task, log| {
                let _ = tx.send_blocking(WorkerEvent::Progress {
                    fraction,
                    task,
                    log,
                });
            });
            let _ = tx.send_blocking(WorkerEvent::UninstallFinished(res));
        });

        self._work_task = Some(cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                let done = matches!(ev, WorkerEvent::UninstallFinished(_));
                let _ = this.update(cx, |view, cx| {
                    view.apply_worker_event(ev);
                    cx.notify();
                });
                if done {
                    break;
                }
            }
        }));
    }

    fn apply_worker_event(&mut self, ev: WorkerEvent) {
        match ev {
            WorkerEvent::Progress {
                fraction,
                task,
                log,
            } => {
                if let Some(prev) = self.active_task
                    && prev != task
                    && !self.completed_tasks.contains(&prev)
                {
                    self.completed_tasks.push(prev);
                }
                self.active_task = Some(task);
                self.progress = fraction.clamp(0.0, 1.0);
                self.logs.push(log);
                self.log_scroll.scroll_to_bottom();
            }
            WorkerEvent::InstallFinished(res) => {
                self._work_task = None;
                match res {
                    Ok(done) => {
                        if let Some(prev) = self.active_task
                            && !self.completed_tasks.contains(&prev)
                        {
                            self.completed_tasks.push(prev);
                        }
                        self.active_task = None;
                        self.progress = 1.0;
                        self.install_done = Some(done);
                        self.step = WizardStep::Done;
                    }
                    Err(err) => {
                        self.error_message = Some(err);
                    }
                }
            }
            WorkerEvent::UninstallFinished(res) => {
                self._work_task = None;
                match res {
                    Ok(done) => {
                        if let Some(prev) = self.active_task
                            && !self.completed_tasks.contains(&prev)
                        {
                            self.completed_tasks.push(prev);
                        }
                        self.active_task = None;
                        self.progress = 1.0;
                        self.uninstall_done = Some(done);
                        self.step = WizardStep::UninstallDone;
                    }
                    Err(err) => {
                        self.error_message = Some(err);
                    }
                }
            }
        }
    }

    fn finish_and_close(&mut self, cx: &mut Context<Self>) {
        if let Some(done) = self.install_done.as_ref() {
            if self.opts.restart_explorer {
                let _ = registry::restart_explorer();
            }
            if self.opts.launch_after {
                ops::launch_installed_app(&done.exe_path);
            }
        } else if let Some(done) = self.uninstall_done.as_ref() {
            if self.opts.restart_explorer {
                let _ = registry::restart_explorer();
            }
            if done.needs_self_delete
                && let Some(dir) = done.exe_path.parent()
            {
                ops::schedule_self_delete(dir, &done.exe_path);
            }
        }
        cx.quit();
    }

    fn on_key_down(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev.keystroke.key.as_str() {
            "escape" => match self.step {
                WizardStep::Options => {
                    self.step = WizardStep::Welcome;
                    cx.notify();
                }
                WizardStep::Welcome | WizardStep::UninstallConfirm => cx.quit(),
                WizardStep::Done | WizardStep::UninstallDone => self.finish_and_close(cx),
                WizardStep::Installing | WizardStep::Uninstalling => {
                    if self.error_message.is_some() {
                        cx.quit();
                    }
                }
            },
            "enter" => {
                if self.dir_input.focus_handle(cx).is_focused(window) {
                    return;
                }
                match self.step {
                    WizardStep::Welcome if self.license_accepted => {
                        self.step = WizardStep::Options;
                        cx.notify();
                    }
                    WizardStep::Options if self.dir_error.is_none() => {
                        self.start_install(window, cx);
                    }
                    WizardStep::Done | WizardStep::UninstallDone => self.finish_and_close(cx),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn card_alpha(&self, cx: &Context<Self>) -> f32 {
        if cx.theme().is_dark() { 0.78 } else { 0.98 }
    }

    fn stage_bg(hero: &HeroTokens) -> Hsla {
        hero.background
            .opacity(if hero.is_dark { 0.84 } else { 0.93 })
    }

    fn sidebar_bg(hero: &HeroTokens) -> Hsla {
        if hero.is_dark {
            hero.background.opacity(0.76)
        } else {
            hero.surface_secondary.opacity(0.88)
        }
    }

    fn titlebar_bg(hero: &HeroTokens) -> Hsla {
        hero.background
            .opacity(if hero.is_dark { 0.80 } else { 0.90 })
    }

    fn muted_fg(hero: &HeroTokens) -> Hsla {
        if hero.is_dark {
            hero.muted
        } else {
            // Darker than raw `hero.muted` so secondary copy stays >= 5.5:1 on translucent Light Acrylic.
            hero.foreground.opacity(0.66)
        }
    }

    fn hairline(hero: &HeroTokens) -> Hsla {
        if hero.is_dark {
            hero.border.opacity(0.85)
        } else {
            hero.foreground.opacity(0.11)
        }
    }

    fn scope_display(&self) -> &'static str {
        let s = self.language.strings();
        match self.opts.scope {
            InstallScope::CurrentUser => s.inst_scope_user,
            InstallScope::AllUsers => s.inst_scope_all,
        }
    }

    fn task_label(&self, task: TaskKey) -> &'static str {
        let s = self.language.strings();
        match task {
            TaskKey::Stop => s.inst_task_stop,
            TaskKey::Copy => s.inst_task_copy,
            TaskKey::Shortcuts => s.inst_task_shortcuts,
            TaskKey::Registry => s.inst_task_registry,
            TaskKey::Hook => s.inst_task_hook,
            TaskKey::RemoveFiles => s.inst_task_remove_files,
            TaskKey::RemoveReg => s.inst_task_remove_reg,
            TaskKey::RemoveData => s.inst_task_remove_data,
        }
    }

    fn render_title_bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let s = self.language.strings();
        let title = match self.mode {
            InstallMode::Install => s.inst_setup_title,
            InstallMode::Uninstall => s.inst_uninstall_title,
        };

        // Keep TitleBar strictly non-interactive so native Windows HTCAPTION dragging works smoothly.
        TitleBar::new()
            .bg(Self::titlebar_bg(&hero))
            .text_color(hero.foreground)
            .border_b_1()
            .border_color(Self::hairline(&hero))
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(Self::muted_fg(&hero))
                    .child(title),
            )
    }

    fn render_sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let current_idx = self.step.index();

        let steps: Vec<(&'static str, &'static str)> = match self.mode {
            InstallMode::Install => vec![
                ("step-welcome", s.inst_step_welcome),
                ("step-options", s.inst_step_options),
                ("step-install", s.inst_step_install),
                ("step-done", s.inst_step_done),
            ],
            InstallMode::Uninstall => vec![
                ("step-u-confirm", s.inst_uninstall),
                ("step-u-remove", s.inst_step_remove),
                ("step-u-done", s.inst_step_done),
            ],
        };
        let total = steps.len();

        v_flex()
            .w(px(216.))
            .flex_shrink_0()
            .h_full()
            .bg(Self::sidebar_bg(&hero))
            .border_e(px(1.), cx)
            .border_color(Self::hairline(&hero))
            .px_4()
            .py_5()
            .justify_between()
            .child(
                v_flex()
                    .pt_2()
                    .gap_0()
                    .children(steps.into_iter().enumerate().map(|(ix, (id, label))| {
                        let is_done = ix < current_idx
                            || (ix == total - 1
                                && matches!(
                                    self.step,
                                    WizardStep::Done | WizardStep::UninstallDone
                                ));
                        let is_active = ix == current_idx && !is_done;
                        let is_last = ix + 1 == total;
                        let can_jump_back =
                            self.step == WizardStep::Options && ix == 0 && self.mode == InstallMode::Install;

                        let circle_bg = if is_done {
                            hero.success_soft
                        } else if is_active {
                            hero.accent
                        } else {
                            gpui_kit::transparent_black()
                        };
                        let circle_border = if is_done || is_active {
                            gpui_kit::transparent_black()
                        } else {
                            Self::hairline(&hero)
                        };
                        let circle_fg = if is_done {
                            hero.success_soft_foreground
                        } else if is_active {
                            hero.accent_foreground
                        } else {
                            muted
                        };
                        let label_fg = if is_active {
                            hero.foreground
                        } else if is_done {
                            hero.foreground.opacity(0.85)
                        } else {
                            muted
                        };

                        v_flex()
                            .id(id)
                            .when(can_jump_back, |this| {
                                this.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                                    this.step = WizardStep::Welcome;
                                    this.error_message = None;
                                    cx.notify();
                                }))
                            })
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .size(px(22.))
                                            .rounded_full()
                                            .bg(circle_bg)
                                            .border_1()
                                            .border_color(circle_border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(circle_fg)
                                            .child(if is_done {
                                                Icon::new(IconName::Check)
                                                    .with_size(Size::XSmall)
                                                    .text_color(circle_fg)
                                                    .into_any_element()
                                            } else {
                                                format!("{}", ix + 1).into_any_element()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .when(is_active, |this| this.font_semibold())
                                            .when(!is_active, |this| this.font_normal())
                                            .text_color(label_fg)
                                            .child(label),
                                    ),
                            )
                            .when(!is_last, |this| {
                                this.child(
                                    h_flex().flex_row_dir(cx).h(px(22.)).child(
                                        div()
                                            .w(px(22.))
                                            .flex()
                                            .justify_center()
                                            .py_1()
                                            .child(
                                                div()
                                                    .w(px(1.))
                                                    .h_full()
                                                    .bg(if is_done {
                                                        hero.success.opacity(0.55)
                                                    } else {
                                                        Self::hairline(&hero)
                                                    }),
                                            ),
                                    ),
                                )
                            })
                    })),
            )
            .child(
                v_flex()
                    .gap_2p5()
                    .when(self.elevated, |this| {
                        this.child(
                            HeroChip::new(s.inst_admin_badge)
                                .icon(IconName::Shield)
                                .color(HeroChipColor::Warning)
                                .variant(HeroChipVariant::Soft)
                                .sm(),
                        )
                    })
                    .child(self.render_theme_switcher(cx))
                    .child(HeroSelect::new(&self.language_select).w_full()),
            )
    }

    fn render_theme_switcher(&self, cx: &Context<Self>) -> impl IntoElement {
        let s = self.language.strings();
        HeroTabs::new("inst-theme-tabs")
            .compact(true)
            .full_width(true)
            .child(
                HeroTabItem::new("inst-theme-system", "")
                    .icon(IconName::Monitor)
                    .tooltip(s.theme_system)
                    .selected(self.theme_pref == registry::ThemePreference::System),
            )
            .child(
                HeroTabItem::new("inst-theme-light", "")
                    .icon(IconName::Sun)
                    .tooltip(s.theme_light)
                    .selected(self.theme_pref == registry::ThemePreference::Light),
            )
            .child(
                HeroTabItem::new("inst-theme-dark", "")
                    .icon(IconName::Moon)
                    .tooltip(s.theme_dark)
                    .selected(self.theme_pref == registry::ThemePreference::Dark),
            )
            .on_select(cx.listener(|this, ix, window, cx| {
                let pref = match ix {
                    1 => registry::ThemePreference::Light,
                    2 => registry::ThemePreference::Dark,
                    _ => registry::ThemePreference::System,
                };
                this.set_theme_pref(pref, window, cx);
            }))
    }

    fn render_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let rtl = self.is_rtl();

        let body = match self.step {
            WizardStep::Welcome => self.render_welcome(cx).into_any_element(),
            WizardStep::Options => self.render_options(cx).into_any_element(),
            WizardStep::Installing => self.render_progress(false, window, cx).into_any_element(),
            WizardStep::Done => self.render_done(false, cx).into_any_element(),
            WizardStep::UninstallConfirm => self.render_uninstall_confirm(cx).into_any_element(),
            WizardStep::Uninstalling => self.render_progress(true, window, cx).into_any_element(),
            WizardStep::UninstallDone => self.render_done(true, cx).into_any_element(),
        };

        let centered_body = h_flex()
            .w_full()
            .justify_center()
            .child(div().w_full().max_w(px(560.)).child(body));

        let animated_body = if cx.reduce_motion() {
            centered_body.into_any_element()
        } else {
            div()
                .w_full()
                .child(centered_body)
                .with_animation(
                    SharedString::from(format!("inst-step-{}", self.step.key())),
                    Animation::new(Duration::from_millis(200))
                        .with_easing(HeroMotion::ease_out_fluid_fn()),
                    |this, t| this.opacity(t).mt(px((1.0 - t) * 6.0)),
                )
                .into_any_element()
        };

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(Self::stage_bg(&hero))
            .justify_between()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("inst-body-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.body_scroll)
                            .px_8()
                            .py_5()
                            .child(animated_body),
                    )
                    .child(
                        HeroScrollShadow::vertical(&self.body_scroll)
                            .size(px(28.))
                            .alpha_mask(true),
                    )
                    .child(
                        Scrollbar::vertical(&self.body_scroll)
                            .id(("inst-body-scrollbar", self.step.index()))
                            .placement(if rtl {
                                ScrollbarPlacement::BottomLeft
                            } else {
                                ScrollbarPlacement::BottomRight
                            }),
                    ),
            )
            .child(self.render_footer(cx))
    }

    fn render_welcome(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let rtl = self.is_rtl();

        v_flex()
            .w_full()
            .pt_4()
            .gap_5()
            .child(
                v_flex()
                    .gap_4()
                    .when_some(self.brand_icon.clone(), |this, icon| {
                        this.child(
                            h_flex().flex_row_dir(cx).child(
                                img(icon)
                                    .size(px(52.))
                                    .object_fit(ObjectFit::Contain)
                                    .flex_shrink_0(),
                            ),
                        )
                    })
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_baseline()
                                    .gap_2p5()
                                    .child(
                                        div()
                                            .text_2xl()
                                            .font_semibold()
                                            .text_color(hero.foreground)
                                            .text_start(cx)
                                            .child(s.inst_welcome_heading),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(muted)
                                            .child(format!("v{APP_VERSION}")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .line_height(relative(1.5))
                                    .text_start(cx)
                                    .child(s.inst_welcome_subtitle),
                            ),
                    ),
            )
            .when_some(self.existing.as_ref(), |this, ex| {
                let detail = format!(
                    "{} · {}",
                    ex.version
                        .as_deref()
                        .map(|v| format!("v{v}"))
                        .unwrap_or_else(|| format!("v{APP_VERSION}")),
                    ex.install_dir.display()
                );
                this.child(
                    HeroAlert::accent("inst-existing-alert", detail)
                        .title(s.inst_existing_detected)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl)
                        .action(
                            HeroButton::new("inst-goto-uninstall")
                                .danger_soft()
                                .sm()
                                .icon(IconName::Trash)
                                .label(s.inst_uninstall)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.switch_to_uninstall(cx);
                                })),
                        ),
                )
            })
            .child(HeroSeparator::horizontal().bg(Self::hairline(&hero)))
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                crate::heroui::HeroCheckbox::new("inst-accept-license")
                                    .checked(self.license_accepted)
                                    .label(s.inst_accept_license)
                                    .on_change(cx.listener(|this, checked, _, cx| {
                                        this.license_accepted = *checked;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                HeroButton::new("inst-toggle-license")
                                    .ghost()
                                    .sm()
                                    .label(if self.show_license {
                                        s.inst_hide_license
                                    } else {
                                        s.inst_view_license
                                    })
                                    .icon(if self.show_license {
                                        IconName::ChevronUp
                                    } else {
                                        IconName::ChevronDown
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_license = !this.show_license;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .when(self.show_license, |this| {
                        this.child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(210.))
                                .rounded(hero.radius.xl)
                                .bg(hero.surface.opacity(alpha))
                                .border_1()
                                .border_color(Self::hairline(&hero))
                                .when(!hero.is_dark, |this| this.shadow(hero.surface_shadow()))
                                .child(
                                    div()
                                        .id("inst-license-scroll")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.license_scroll)
                                        .p_4()
                                        .text_xs()
                                        .text_color(muted)
                                        .line_height(relative(1.5))
                                        .child(MIT_LICENSE_TEXT),
                                )
                                .child(
                                    HeroScrollShadow::vertical(&self.license_scroll)
                                        .size(px(18.))
                                        .alpha_mask(true),
                                )
                                .child(
                                    Scrollbar::vertical(&self.license_scroll)
                                        .id("inst-license-scrollbar")
                                        .placement(if rtl {
                                            ScrollbarPlacement::BottomLeft
                                        } else {
                                            ScrollbarPlacement::BottomRight
                                        }),
                                ),
                        )
                    }),
            )
    }

    fn render_scope_card(
        &self,
        id: &'static str,
        scope: InstallScope,
        title: &'static str,
        desc: &'static str,
        tag: &'static str,
        is_admin_tag: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let selected = self.opts.scope == scope;
        let alpha = self.card_alpha(cx);
        let bg = if selected {
            if hero.is_dark {
                hero.accent_soft.opacity(0.32)
            } else {
                hero.surface.opacity(alpha)
            }
        } else {
            hero.surface.opacity(alpha)
        };
        let border = if selected {
            hero.accent
        } else {
            hero.border.opacity(0.85)
        };
        let tag_fg = if is_admin_tag {
            hero.warning_soft_foreground
        } else {
            hero.accent_soft_foreground
        };

        div()
            .id(id)
            .flex_1()
            .min_w_0()
            .p_4()
            .rounded(hero.radius.xl)
            .bg(bg)
            .border_1()
            .border_color(border)
            .when(!hero.is_dark, |this| this.shadow(hero.surface_shadow()))
            .cursor_pointer()
            .hover(|s| s.border_color(hero.accent.opacity(0.85)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.select_scope(scope, window, cx);
            }))
            .child(
                v_flex()
                    .gap_1p5()
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                h_flex()
                                    .flex_row_dir(cx)
                                    .items_center()
                                    .gap_2()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .text_color(hero.foreground)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(tag_fg)
                                            .child(tag),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(16.))
                                    .rounded_full()
                                    .flex_shrink_0()
                                    .border_1()
                                    .border_color(if selected {
                                        hero.accent
                                    } else {
                                        hero.border_tertiary
                                    })
                                    .bg(if selected {
                                        hero.accent
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(selected, |this| {
                                        this.child(
                                            div()
                                                .size(px(6.))
                                                .rounded_full()
                                                .bg(hero.accent_foreground),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .line_height(relative(1.4))
                            .text_start(cx)
                            .child(desc),
                    ),
            )
    }

    fn render_options(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let dir_err_text = self.dir_error.map(|e| match e {
            DirError::Empty => s.inst_err_dir_empty,
            DirError::Invalid => s.inst_err_dir_invalid,
            DirError::NotEnoughSpace => s.inst_err_space,
        });
        let space_line = match self.available_bytes {
            Some(avail) => format!(
                "{}: {}  ·  {}: {}",
                s.inst_space_required,
                format_bytes(self.required_bytes),
                s.inst_space_available,
                format_bytes(avail)
            ),
            None => format!(
                "{}: {}",
                s.inst_space_required,
                format_bytes(self.required_bytes)
            ),
        };

        v_flex()
            .w_full()
            .gap_4()
            .child(
                div()
                    .text_xl()
                    .font_semibold()
                    .text_color(hero.foreground)
                    .text_start(cx)
                    .child(s.inst_step_options),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted)
                            .text_start(cx)
                            .child(s.inst_scope_title),
                    )
                    .child(
                        h_flex()
                            .flex_row_dir(cx)
                            .w_full()
                            .gap_3()
                            .child(self.render_scope_card(
                                "scope-user",
                                InstallScope::CurrentUser,
                                s.inst_scope_user,
                                s.inst_scope_user_desc,
                                s.inst_recommended,
                                false,
                                cx,
                            ))
                            .child(self.render_scope_card(
                                "scope-all",
                                InstallScope::AllUsers,
                                s.inst_scope_all,
                                s.inst_scope_all_desc,
                                s.inst_admin_badge,
                                true,
                                cx,
                            )),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted)
                            .text_start(cx)
                            .child(s.inst_dir_title),
                    )
                    .child(
                        HeroCard::new()
                            .compact(true)
                            .surface_opacity(alpha)
                            .rounded(hero.radius.xl)
                            .row(
                                v_flex()
                                    .gap_2()
                                    .child(
                                        h_flex()
                                            .flex_row_dir(cx)
                                            .w_full()
                                            .gap_2()
                                            .items_center()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(
                                                        Input::new(&self.dir_input)
                                                            .with_size(Size::Small),
                                                    ),
                                            )
                                            .child(
                                                HeroButton::new("inst-browse-dir")
                                                    .secondary()
                                                    .sm()
                                                    .loading(self.browsing_folder)
                                                    .icon(IconName::FolderOpen)
                                                    .label(s.inst_browse)
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.browse_folder(window, cx);
                                                    })),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_row_dir(cx)
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(
                                                h_flex()
                                                    .flex_row_dir(cx)
                                                    .items_center()
                                                    .gap_1p5()
                                                    .child(
                                                        Icon::new(IconName::HardDrive)
                                                            .with_size(Size::XSmall)
                                                            .text_color(
                                                                if self.dir_error
                                                                    == Some(DirError::NotEnoughSpace)
                                                                {
                                                                    hero.danger
                                                                } else {
                                                                    muted
                                                                },
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(
                                                                if self.dir_error
                                                                    == Some(DirError::NotEnoughSpace)
                                                                {
                                                                    hero.danger
                                                                } else {
                                                                    muted
                                                                },
                                                            )
                                                            .child(space_line),
                                                    ),
                                            )
                                            .when(self.dir_customized, |this| {
                                                this.child(
                                                    HeroButton::new("inst-reset-dir")
                                                        .ghost()
                                                        .sm()
                                                        .icon(IconName::RotateCcw)
                                                        .label(s.inst_reset_dir)
                                                        .on_click(cx.listener(
                                                            |this, _, window, cx| {
                                                                this.reset_dir(window, cx);
                                                            },
                                                        )),
                                                )
                                            }),
                                    )
                                    .when_some(dir_err_text, |this, msg| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(hero.danger)
                                                .text_start(cx)
                                                .child(msg),
                                        )
                                    }),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(muted)
                            .text_start(cx)
                            .child(s.inst_options_title),
                    )
                    .child(
                        HeroCard::new()
                            .compact(true)
                            .surface_opacity(alpha)
                            .rounded(hero.radius.xl)
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-hook")
                                    .checked(self.opts.register_hook)
                                    .label(s.inst_opt_hook)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.register_hook = *v;
                                        cx.notify();
                                    })),
                            )
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-start-menu")
                                    .checked(self.opts.start_menu_shortcut)
                                    .label(s.inst_opt_start_menu)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.start_menu_shortcut = *v;
                                        cx.notify();
                                    })),
                            )
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-desktop")
                                    .checked(self.opts.desktop_shortcut)
                                    .label(s.inst_opt_desktop)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.desktop_shortcut = *v;
                                        cx.notify();
                                    })),
                            )
                            .row(
                                crate::heroui::HeroCheckbox::new("opt-startup")
                                    .checked(self.opts.auto_startup)
                                    .label(s.inst_opt_startup)
                                    .on_change(cx.listener(|this, v, _, cx| {
                                        this.opts.auto_startup = *v;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when_some(self.error_message.as_ref(), |this, err| {
                this.child(
                    HeroAlert::danger("inst-opt-err", err.clone())
                        .title(s.inst_failed_title)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl),
                )
            })
    }

    fn render_progress(
        &self,
        uninstalling: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let smooth_progress = transition(
            if uninstalling {
                "inst-progress-uninstall"
            } else {
                "inst-progress-install"
            },
            self.progress,
            HeroMotion::fluid(220),
            window,
            cx,
        );
        let pct = (self.progress * 100.0).round().clamp(0.0, 100.0);

        let mut tasks = if uninstalling {
            vec![TaskKey::Stop, TaskKey::RemoveReg, TaskKey::RemoveFiles]
        } else {
            let mut list = vec![TaskKey::Stop, TaskKey::Copy];
            if self.opts.start_menu_shortcut || self.opts.desktop_shortcut {
                list.push(TaskKey::Shortcuts);
            }
            list.push(TaskKey::Registry);
            if self.opts.register_hook {
                list.push(TaskKey::Hook);
            }
            list
        };
        if uninstalling && self.opts.remove_data {
            tasks.push(TaskKey::RemoveData);
        }

        v_flex()
            .w_full()
            .gap_5()
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .items_baseline()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .text_color(hero.foreground)
                            .child(if uninstalling {
                                s.inst_uninstalling_title
                            } else {
                                s.inst_installing_title
                            }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(if self.error_message.is_some() {
                                hero.danger
                            } else {
                                muted
                            })
                            .child(format!("{pct:.0}%")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(hero.fill)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(if self.error_message.is_some() {
                                hero.danger
                            } else {
                                hero.accent
                            })
                            .w(relative(smooth_progress.clamp(0.02, 1.0))),
                    ),
            )
            .child(
                HeroCard::new()
                    .compact(true)
                    .surface_opacity(alpha)
                    .rounded(hero.radius.xl)
                    .rows(tasks.into_iter().map(|task| {
                        let done = self.completed_tasks.contains(&task);
                        let active = self.active_task == Some(task) && self.error_message.is_none();
                        let icon_el = if done {
                            Icon::new(IconName::CircleCheck)
                                .with_size(Size::Small)
                                .text_color(hero.success)
                                .into_any_element()
                        } else if active {
                            Spinner::new()
                                .with_size(Size::Small)
                                .color(hero.accent)
                                .into_any_element()
                        } else {
                            div()
                                .size(px(14.))
                                .rounded_full()
                                .border_1()
                                .border_color(hero.border)
                                .into_any_element()
                        };

                        h_flex()
                            .flex_row_dir(cx)
                            .items_center()
                            .gap_2p5()
                            .child(div().w(px(18.)).flex().justify_center().child(icon_el))
                            .child(
                                div()
                                    .text_sm()
                                    .when(active, |this| this.font_medium())
                                    .text_color(if done || active {
                                        hero.foreground
                                    } else {
                                        muted
                                    })
                                    .child(self.task_label(task)),
                            )
                            .into_any_element()
                    })),
            )
            .when_some(self.error_message.as_ref(), |this, err| {
                this.child(
                    HeroAlert::danger("inst-err-alert", err.clone())
                        .title(s.inst_failed_title)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl),
                )
            })
            .child(
                v_flex()
                    .gap_2()
                    .items_start()
                    .child(
                        HeroButton::new("inst-toggle-details")
                            .ghost()
                            .sm()
                            .icon(if self.show_details {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .label(if self.show_details {
                                s.inst_hide_details
                            } else {
                                s.inst_show_details
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_details = !this.show_details;
                                cx.notify();
                            })),
                    )
                    .when(self.show_details, |this| {
                        this.child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(140.))
                                .rounded(hero.radius.xl)
                                .bg(hero.surface.opacity(alpha))
                                .border_1()
                                .border_color(hero.border.opacity(0.8))
                                .child(
                                    div()
                                        .id("inst-log-scroll")
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.log_scroll)
                                        .p_3()
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .font_family(cx.theme().mono_font_family.clone())
                                                .children(self.logs.iter().map(|line| {
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(line.clone())
                                                })),
                                        ),
                                )
                                .child(
                                    HeroScrollShadow::vertical(&self.log_scroll)
                                        .size(px(18.))
                                        .alpha_mask(true),
                                ),
                        )
                    }),
            )
    }

    fn render_uninstall_confirm(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let dir = self
            .existing
            .as_ref()
            .map(|e| e.install_dir.clone())
            .or_else(|| self.opts.custom_dir.clone())
            .unwrap_or_else(|| default_install_dir(self.opts.scope));
        let version = self
            .existing
            .as_ref()
            .and_then(|e| e.version.clone())
            .unwrap_or_else(|| APP_VERSION.to_string());

        v_flex()
            .w_full()
            .gap_4()
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_xl()
                            .font_semibold()
                            .text_color(hero.foreground)
                            .text_start(cx)
                            .child(s.inst_uninstall_title),
                    ),
            )
            .child(
                HeroAlert::warning("inst-uninstall-warn", s.inst_uninstall_warning)
                    .rounded(hero.radius.xl)
                    .bg(hero.warning_soft.opacity(if hero.is_dark { 0.22 } else { 0.48 }))
                    .border_color(hero.warning.opacity(if hero.is_dark { 0.35 } else { 0.55 })),
            )
            .child(
                HeroDescriptionList::new()
                    .surface_opacity(alpha)
                    .label_width(px(120.))
                    .rounded(hero.radius.xl)
                    .item(s.inst_summary_version, format!("v{version}"))
                    .item(s.inst_summary_scope, self.scope_display())
                    .item(s.inst_summary_folder, dir.to_string_lossy().into_owned()),
            )
            .child(
                HeroCard::new()
                    .compact(true)
                    .surface_opacity(alpha)
                    .rounded(hero.radius.xl)
                    .row(
                        crate::heroui::HeroCheckbox::new("opt-remove-data")
                            .checked(self.opts.remove_data)
                            .label(s.inst_remove_data)
                            .on_change(cx.listener(|this, v, _, cx| {
                                this.opts.remove_data = *v;
                                cx.notify();
                            })),
                    ),
            )
            .when_some(self.error_message.as_ref(), |this, err| {
                this.child(
                    HeroAlert::danger("inst-u-err", err.clone())
                        .title(s.inst_failed_title)
                        .surface_opacity(alpha)
                        .rounded(hero.radius.xl),
                )
            })
    }

    fn render_done(&self, uninstalled: bool, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let alpha = self.card_alpha(cx);
        let locked_note = if uninstalled {
            self.uninstall_done
                .as_ref()
                .is_some_and(|d| d.dll_locked_pending_restart)
        } else {
            self.install_done
                .as_ref()
                .is_some_and(|d| d.dll_locked_pending_restart)
        };

        v_flex()
            .w_full()
            .gap_5()
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .items_center()
                    .gap_3p5()
                    .child(
                        div()
                            .size(px(44.))
                            .rounded_full()
                            .bg(hero.success_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .child(
                                Icon::new(IconName::CircleCheck)
                                    .with_size(Size::Large)
                                    .text_color(hero.success_soft_foreground),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xl()
                                    .font_semibold()
                                    .text_color(hero.foreground)
                                    .text_start(cx)
                                    .child(if uninstalled {
                                        s.inst_removed_title
                                    } else {
                                        s.inst_done_title
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .text_start(cx)
                                    .child(if uninstalled {
                                        s.inst_removed_subtitle
                                    } else {
                                        s.inst_done_subtitle
                                    }),
                            ),
                    ),
            )
            .when(locked_note, |this| {
                this.child(
                    HeroAlert::warning("inst-locked-warn", s.inst_dll_locked_note)
                        .rounded(hero.radius.xl)
                        .bg(hero.warning_soft.opacity(if hero.is_dark { 0.22 } else { 0.48 }))
                        .border_color(hero.warning.opacity(if hero.is_dark { 0.35 } else { 0.55 })),
                )
            })
            .when_some(self.install_done.as_ref(), |this, done| {
                this.child(
                    HeroDescriptionList::new()
                        .surface_opacity(alpha)
                        .label_width(px(120.))
                        .rounded(hero.radius.xl)
                        .item(s.inst_summary_version, format!("v{APP_VERSION}"))
                        .item(s.inst_summary_scope, self.scope_display())
                        .item(
                            s.inst_summary_folder,
                            done.install_dir.to_string_lossy().into_owned(),
                        ),
                )
            })
            .child(
                HeroCard::new()
                    .compact(true)
                    .surface_opacity(alpha)
                    .rounded(hero.radius.xl)
                    .when(!uninstalled, |this| {
                        this.row(
                            crate::heroui::HeroCheckbox::new("done-launch")
                                .checked(self.opts.launch_after)
                                .label(s.inst_launch_now)
                                .on_change(cx.listener(|this, v, _, cx| {
                                    this.opts.launch_after = *v;
                                    cx.notify();
                                })),
                        )
                    })
                    .row(
                        crate::heroui::HeroCheckbox::new("done-restart-explorer")
                            .checked(self.opts.restart_explorer)
                            .label(s.inst_restart_explorer)
                            .description(s.inst_restart_explorer_hint)
                            .on_change(cx.listener(|this, v, _, cx| {
                                this.opts.restart_explorer = *v;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let hero = HeroTokens::for_theme(cx.theme());
        let muted = Self::muted_fg(&hero);
        let s = self.language.strings();
        let needs_uac = self.opts.scope == InstallScope::AllUsers && !self.elevated;
        let next_icon = if self.is_rtl() {
            IconName::ArrowLeft
        } else {
            IconName::ArrowRight
        };
        let back_icon = if self.is_rtl() {
            IconName::ArrowRight
        } else {
            IconName::ArrowLeft
        };

        let left: Vec<_> = match self.step {
            WizardStep::Welcome | WizardStep::UninstallConfirm => vec![
                HeroButton::new("inst-cancel")
                    .ghost()
                    .ms(px(-14.), cx)
                    .label(s.inst_cancel)
                    .on_click(cx.listener(|_, _, _, cx| cx.quit()))
                    .into_any_element(),
            ],
            WizardStep::Options => vec![
                HeroButton::new("inst-back")
                    .outline()
                    .icon(back_icon)
                    .label(s.inst_back)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = WizardStep::Welcome;
                        this.error_message = None;
                        cx.notify();
                    }))
                    .into_any_element(),
            ],
            WizardStep::Installing | WizardStep::Uninstalling => {
                if self.error_message.is_some() {
                    vec![
                        HeroButton::new("inst-err-back")
                            .outline()
                            .icon(back_icon)
                            .label(s.inst_back)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.error_message = None;
                                this.step = if this.mode == InstallMode::Install {
                                    WizardStep::Options
                                } else {
                                    WizardStep::UninstallConfirm
                                };
                                cx.notify();
                            }))
                            .into_any_element(),
                    ]
                } else {
                    vec![]
                }
            }
            WizardStep::Done | WizardStep::UninstallDone => vec![],
        };

        let right: gpui_kit::AnyElement = match self.step {
            WizardStep::Welcome => HeroButton::new("inst-next")
                .variant(if self.license_accepted {
                    crate::heroui::button::HeroButtonVariant::Primary
                } else {
                    crate::heroui::button::HeroButtonVariant::Secondary
                })
                .disabled(!self.license_accepted)
                .icon(next_icon)
                .label(s.inst_next)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.step = WizardStep::Options;
                    cx.notify();
                }))
                .into_any_element(),
            WizardStep::Options => h_flex()
                .flex_row_dir(cx)
                .items_center()
                .gap_3()
                .when(needs_uac, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(s.inst_elevate_hint),
                    )
                })
                .child(
                    HeroButton::new("inst-start")
                        .primary()
                        .disabled(self.dir_error.is_some())
                        .icon(if needs_uac {
                            IconName::Shield
                        } else {
                            IconName::Download
                        })
                        .label(s.inst_install)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_install(window, cx);
                        })),
                )
                .into_any_element(),
            WizardStep::Installing => {
                if self.error_message.is_some() {
                    HeroButton::new("inst-retry")
                        .primary()
                        .icon(IconName::RefreshCw)
                        .label(s.inst_retry)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_install(window, cx);
                        }))
                        .into_any_element()
                } else {
                    HeroButton::new("inst-working")
                        .secondary()
                        .disabled(true)
                        .loading(true)
                        .label(s.inst_step_install)
                        .into_any_element()
                }
            }
            WizardStep::UninstallConfirm => h_flex()
                .flex_row_dir(cx)
                .items_center()
                .gap_3()
                .when(needs_uac, |this| {
                    this.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(s.inst_elevate_hint),
                    )
                })
                .child(
                    HeroButton::new("inst-start-uninstall")
                        .danger()
                        .icon(if needs_uac {
                            IconName::Shield
                        } else {
                            IconName::Trash
                        })
                        .label(s.inst_uninstall)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_uninstall(cx);
                        })),
                )
                .into_any_element(),
            WizardStep::Uninstalling => {
                if self.error_message.is_some() {
                    HeroButton::new("inst-retry-u")
                        .danger()
                        .icon(IconName::RefreshCw)
                        .label(s.inst_retry)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_uninstall(cx);
                        }))
                        .into_any_element()
                } else {
                    HeroButton::new("inst-removing")
                        .secondary()
                        .disabled(true)
                        .loading(true)
                        .label(s.inst_step_remove)
                        .into_any_element()
                }
            }
            WizardStep::Done => HeroButton::new("inst-finish")
                .primary()
                .icon(IconName::Check)
                .label(s.inst_finish)
                .on_click(cx.listener(|this, _, _, cx| this.finish_and_close(cx)))
                .into_any_element(),
            WizardStep::UninstallDone => HeroButton::new("inst-close")
                .primary()
                .label(s.inst_close)
                .on_click(cx.listener(|this, _, _, cx| this.finish_and_close(cx)))
                .into_any_element(),
        };

        h_flex()
            .w_full()
            .justify_center()
            .px_8()
            .py_4()
            .border_t_1()
            .border_color(Self::hairline(&hero))
            .child(
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .max_w(px(560.))
                    .items_center()
                    .justify_between()
                    .child(h_flex().flex_row_dir(cx).items_center().gap_2().children(left))
                    .child(right),
            )
    }
}

impl Render for InstallerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let hero = HeroTokens::for_theme(theme);
        let rtl = self.is_rtl();

        v_flex()
            .size_full()
            .font_family(theme.font_family.clone())
            .text_color(hero.foreground)
            .track_focus(&self.focus_handle)
            .key_context("LynxMenuInstaller")
            .on_key_down(cx.listener(Self::on_key_down))
            .child(self.render_title_bar(cx))
            .child(
                h_flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .when(rtl, |this| this.flex_row_reverse())
                    .child(self.render_sidebar(cx))
                    .child(self.render_stage(window, cx)),
            )
    }
}
