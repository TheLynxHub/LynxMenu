use super::*;

impl LynxMenuApp {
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
                            app.push_toast(
                                HeroToast::info(format!("{}: v{ver}", s.notif_update_available))
                                    .title(s.card_updates),
                                cx,
                            );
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
                            app.push_toast(
                                HeroToast::success(s.notif_update_up_to_date).title(s.card_updates),
                                cx,
                            );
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

    pub(super) fn start_update_download(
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
}
