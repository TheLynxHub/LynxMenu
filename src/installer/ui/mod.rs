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

mod chrome;
mod steps;

const LICENSE_TEXT: &str = include_str!("../../../LICENSE");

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
