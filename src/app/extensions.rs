use super::*;

impl LynxMenuApp {
    pub(crate) fn sync_profiling_state(&self) {
        self.shell_backend
            .set_profiling(self.active_page == ui::AppPage::Extensions && self.window_visible);
    }

    pub(super) fn sort_extension_rows(&mut self) {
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
}
