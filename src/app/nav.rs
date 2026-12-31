use super::*;

impl LynxMenuApp {
    pub(crate) fn active_new_item_location(&self) -> ui::NewItemLocation {
        match self.active_page {
            ui::AppPage::Appearance => self
                .appearance_subpage
                .map_or(ui::NewItemLocation::Page(ui::AppPage::Appearance), ui::NewItemLocation::AppearanceSub),
            ui::AppPage::MenuTools => self
                .menu_tools_subpage
                .map_or(ui::NewItemLocation::Page(ui::AppPage::MenuTools), ui::NewItemLocation::MenuToolsSub),
            ui::AppPage::GoTo => self
                .go_to_subpage
                .map_or(ui::NewItemLocation::Page(ui::AppPage::GoTo), ui::NewItemLocation::GoToSub),
            ui::AppPage::System => self
                .system_subpage
                .map_or(ui::NewItemLocation::Page(ui::AppPage::System), ui::NewItemLocation::SystemSub),
            page => ui::NewItemLocation::Page(page),
        }
    }

    pub(crate) fn dismiss_active_new_items(&mut self) {
        let loc = self.active_new_item_location();
        let mut changed = ui::mark_new_location_seen(
            loc,
            self.config.new_features_since.as_deref(),
            &mut self.config.seen_new_items,
        );
        if self.active_page == ui::AppPage::General && self.general_surfaces_expanded {
            changed |= ui::mark_new_location_seen(
                ui::NewItemLocation::GeneralSurfaces,
                self.config.new_features_since.as_deref(),
                &mut self.config.seen_new_items,
            );
        }
        if changed {
            let _ = self.config.save();
        }
    }

    pub(crate) fn has_new_in_page(&self, page: ui::AppPage) -> bool {
        ui::has_new_in_page(
            page,
            self.config.new_features_since.as_deref(),
            &self.config.seen_new_items,
        )
    }

    pub(crate) fn has_new_in_location(&self, location: ui::NewItemLocation) -> bool {
        ui::has_new_in_location(
            location,
            self.config.new_features_since.as_deref(),
            &self.config.seen_new_items,
        )
    }

    #[allow(dead_code)]
    pub(crate) fn is_setting_new(&self, id: &str) -> bool {
        ui::is_new_setting_item(
            id,
            self.config.new_features_since.as_deref(),
            &self.config.seen_new_items,
        )
    }

    pub(crate) fn select_page(&mut self, page: ui::AppPage, cx: &mut Context<Self>) {
        let cleared_subpage = self.appearance_subpage.is_some()
            || self.menu_tools_subpage.is_some()
            || self.go_to_subpage.is_some()
            || self.system_subpage.is_some();
        if self.active_page != page || cleared_subpage {
            self.dismiss_active_new_items();
        }
        self.appearance_subpage = None;
        self.menu_tools_subpage = None;
        self.go_to_subpage = None;
        self.system_subpage = None;
        self.go_to_adding_link = false;
        self.go_to_editing_idx = None;
        if self.active_page != page {
            self.active_page = page;
            match page {
                ui::AppPage::System => {
                    self.diagnostics = registry::collect_diagnostics();
                    self.cache_sizes = CacheSizes::collect();
                }
                ui::AppPage::Extensions => {
                    self.sync_blocked_extension_rows();
                }
                _ => {}
            }
            self.sync_profiling_state();
            cx.notify();
        } else if cleared_subpage {
            cx.notify();
        }
    }

    pub(crate) fn select_appearance_subpage(
        &mut self,
        subpage: Option<ui::AppearanceSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::Appearance;
        let sub_changed = self.appearance_subpage != subpage;
        if page_changed || sub_changed {
            self.dismiss_active_new_items();
        }
        self.active_page = ui::AppPage::Appearance;
        self.appearance_subpage = subpage;
        self.menu_tools_subpage = None;
        self.go_to_subpage = None;
        self.system_subpage = None;
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn select_menu_tools_subpage(
        &mut self,
        subpage: Option<ui::MenuToolsSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::MenuTools;
        let sub_changed = self.menu_tools_subpage != subpage;
        if page_changed || sub_changed {
            self.dismiss_active_new_items();
        }
        self.active_page = ui::AppPage::MenuTools;
        self.menu_tools_subpage = subpage;
        self.appearance_subpage = None;
        self.go_to_subpage = None;
        self.system_subpage = None;
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn select_go_to_subpage(
        &mut self,
        subpage: Option<ui::GoToSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::GoTo;
        let sub_changed = self.go_to_subpage != subpage;
        if page_changed || sub_changed {
            self.dismiss_active_new_items();
        }
        self.active_page = ui::AppPage::GoTo;
        self.go_to_subpage = subpage;
        self.appearance_subpage = None;
        self.menu_tools_subpage = None;
        self.system_subpage = None;
        self.go_to_adding_link = false;
        self.go_to_editing_idx = None;
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn select_system_subpage(
        &mut self,
        subpage: Option<ui::SystemSubPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page_changed = self.active_page != ui::AppPage::System;
        let sub_changed = self.system_subpage != subpage;
        if page_changed || sub_changed {
            self.dismiss_active_new_items();
        }
        self.active_page = ui::AppPage::System;
        self.system_subpage = subpage;
        self.appearance_subpage = None;
        self.menu_tools_subpage = None;
        self.go_to_subpage = None;
        if page_changed || sub_changed {
            self.diagnostics = registry::collect_diagnostics();
            self.cache_sizes = CacheSizes::collect();
        }
        self.focus_handle.focus(window, cx);
        if page_changed {
            self.sync_profiling_state();
        }
        if page_changed || sub_changed {
            cx.notify();
        }
    }

    pub(crate) fn navigate_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_page == ui::AppPage::Appearance && self.appearance_subpage.is_some() {
            self.dismiss_active_new_items();
            self.appearance_subpage = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.active_page == ui::AppPage::MenuTools && self.menu_tools_subpage.is_some() {
            self.dismiss_active_new_items();
            self.menu_tools_subpage = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.active_page == ui::AppPage::GoTo && self.go_to_subpage.is_some() {
            self.dismiss_active_new_items();
            self.go_to_subpage = None;
            self.go_to_adding_link = false;
            self.go_to_editing_idx = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        } else if self.active_page == ui::AppPage::System && self.system_subpage.is_some() {
            self.dismiss_active_new_items();
            self.system_subpage = None;
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn open_shortcuts_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.shortcuts_dialog_id.take()
            && window.has_active_dialog(cx)
        {
            window.close_dialog_by_id(id, cx);
            return;
        }
        let entity = cx.entity().clone();
        let entity_close = entity.clone();
        let id = window.open_dialog(cx, move |dialog, window, cx| {
            let close_entity = entity_close.clone();
            ui::build_shortcuts_dialog(dialog, entity.clone(), window, cx).on_close(
                move |_, _, cx| {
                    close_entity.update(cx, |this, _| {
                        this.shortcuts_dialog_id = None;
                    });
                },
            )
        });
        self.shortcuts_dialog_id = Some(id);
    }

    pub(crate) fn toggle_sidebar_collapsed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        if self.sidebar_collapsed && !self.sidebar_search_query.is_empty() {
            self.sidebar_search_query.clear();
            self.sidebar_search_highlight = 0;
            self.sidebar_search_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    pub(crate) fn focus_sidebar_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_collapsed {
            self.sidebar_collapsed = false;
        }
        let handle = self.sidebar_search_input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn clear_sidebar_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_search_query.clear();
        self.sidebar_search_highlight = 0;
        self.sidebar_search_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn move_sidebar_search_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = ui::search_settings_entries(&self.sidebar_search_query, self.language).len();
        if len == 0 {
            self.sidebar_search_highlight = 0;
            return;
        }
        let next = ((self.sidebar_search_highlight as isize + delta).rem_euclid(len as isize))
            as usize;
        if self.sidebar_search_highlight != next {
            self.sidebar_search_highlight = next;
            cx.notify();
        }
    }

    pub(crate) fn toggle_general_surfaces_expanded(
        &mut self,
        expanded: bool,
        cx: &mut Context<Self>,
    ) {
        if self.general_surfaces_expanded != expanded {
            if !expanded {
                self.dismiss_active_new_items();
            }
            self.general_surfaces_expanded = expanded;
            cx.notify();
        }
    }

    pub(crate) fn open_general_surfaces(&mut self, cx: &mut Context<Self>) {
        self.general_surfaces_expanded = true;
        if self.active_page != ui::AppPage::General {
            self.select_page(ui::AppPage::General, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn commit_sidebar_search_result(
        &mut self,
        target: ui::SearchTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_sidebar_search(window, cx);
        match target {
            ui::SearchTarget::Page(page) => self.select_page(page, cx),
            ui::SearchTarget::GeneralSurfaces => self.open_general_surfaces(cx),
            ui::SearchTarget::AppearanceSub(sub) => {
                self.select_appearance_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::MenuToolsSub(sub) => {
                self.select_menu_tools_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::GoToSub(sub) => {
                self.select_go_to_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::SystemSub(sub) => {
                self.select_system_subpage(Some(sub), window, cx)
            }
            ui::SearchTarget::ShortcutsDialog => self.open_shortcuts_dialog(window, cx),
        }
    }
}
