use super::*;

impl PopupCoordinator {
    /// Handles clicking or pressing Enter on an item. `"Show more options"` swaps the popup
    /// in-place in 0 ms when the classic `IContextMenu` items are already loaded.
    pub(super) fn try_activate_direct_submenu(
        &mut self,
        level: usize,
        idx: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        let SessionMode::Ready {
            menu_context,
            levels,
            ..
        } = &self.mode
        else {
            return false;
        };
        let is_explorer_item = matches!(
            menu_context.as_str(),
            "file" | "folder" | "drive" | "multi_file" | "multi_folder"
        );
        if !is_explorer_item || !crate::shell_menu::is_copy_path_submenu_enabled() {
            return false;
        }
        let Some(MenuEntry::Submenu { label, .. }) =
            levels.get(level).and_then(|l| l.items.get(idx))
        else {
            return false;
        };
        if !crate::shell_menu::is_copy_path_submenu_label(label) {
            return false;
        }
        self.activate_item(crate::shell_menu::CMD_COPY_PATH, cx);
        true
    }

    pub(super) fn activate_item(&mut self, id: u32, cx: &mut Context<Self>) {
        if id == CMD_SHOW_MORE_OPTIONS && self.switch_to_classic_in_place(cx) {
            return;
        }
        self.finish(id, cx);
    }

    pub(super) fn switch_to_classic_in_place(&mut self, cx: &mut Context<Self>) -> bool {
        let next_ver = self.next_panel_version();
        let rect_to_show = {
            let Self {
                mode,
                icon_cache,
                backdrop,
                menu_theme,
                compact,
                quick_bar_icon_only,
                hotkey_hint_style,
                ..
            } = self;
            let SessionMode::Ready {
                menu_context,
                anchor,
                flip,
                levels,
                classic_items,
                active_level,
                ..
            } = mode
            else {
                return false;
            };
            let Some(classic) = classic_items.take() else {
                return false;
            };
            if classic.is_empty() {
                return false;
            }
            let Some(root) = levels.first() else {
                return false;
            };
            let scale = root.scale;
            let work = root.work;
            let metrics = MenuMetrics::for_style(*compact, *menu_theme)
                .with_quick_bar_icon_only(*compact, *quick_bar_icon_only);
            let show_keycaps = *hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
            let classic_ctx = if menu_context.is_empty() {
                "classic".to_string()
            } else if menu_context.starts_with("classic:") {
                menu_context.clone()
            } else {
                format!("classic:{menu_context}")
            };
            let raw_classic = classic;
            let ordered_classic = crate::config::apply_menu_layout_for_context(
                raw_classic.clone(),
                &self.profile,
                &classic_ctx,
                false,
            );
            *menu_context = classic_ctx;
            let ready_ver = self
                .ready_update_version
                .as_deref()
                .filter(|_| menu_context != "lynx_tray");
            let w_px = (estimate_width(
                &[],
                &ordered_classic,
                true,
                show_keycaps,
                *menu_theme,
                false,
                *quick_bar_icon_only,
                &self.profile.item_renames,
            )
            .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0))
                * scale)
                .ceil() as i32;
            let h_px = (estimate_height_for_mode(
                &[],
                &ordered_classic,
                max_menu_height(work, scale),
                metrics,
                self.edit_button_mode == crate::config::EditButtonMode::Always
                    && can_open_edit_mode(&raw_classic, &[], &self.profile),
                ready_ver.is_some(),
                false,
                false,
                *compact,
            ) * scale)
                .ceil() as i32;
            let (x, y, _) = place_rect(anchor.0, anchor.1, w_px, h_px, work, 0, Some(*flip));
            let images = build_level_images(icon_cache, &ordered_classic, cx);

            levels.clear();
            levels.push(OpenLevel {
                parent_row: None,
                submenu_label: None,
                raw_top_actions: Vec::new(),
                top_actions: Vec::new(),
                top_images: Vec::new(),
                raw_items: raw_classic,
                items: ordered_classic,
                edit_items: Vec::new(),
                images,
                backdrop: backdrop.clone(),
                highlighted: None,
                rect: (x, y, w_px, h_px),
                scale,
                work,
                version: next_ver,
            });
            *active_level = 0;
            (x, y, w_px, h_px, scale)
        };

        self.edit_mode = false;
        self.ctrl_held = false;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        self._hover_task = None;
        self.sync_edit_pill(cx);
        self.hide_panels_from(1, cx);
        self.queue_show_panel(
            0,
            rect_to_show.0,
            rect_to_show.1,
            rect_to_show.2,
            rect_to_show.3,
            rect_to_show.4,
            true,
            cx,
        );
        cx.notify();
        true
    }

    pub(super) fn apply_submenu_children(
        &mut self,
        seq: u64,
        norm_label: &str,
        children: Vec<MenuEntry>,
        clear_lazy: bool,
        cx: &mut Context<Self>,
    ) {
        let mut children = children;
        if norm_label == "new" && !children.is_empty() {
            crate::shell_menu::append_quick_new_templates_if_enabled(&mut children);
        }
        if clear_lazy {
            self.lazy_submenus.remove(norm_label);
            self.lazy_requested.remove(norm_label);
        }
        let next_ver = self.next_panel_version();
        let menu_theme = self.menu_theme;
        let compact = self.compact;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let edit_mode = self.edit_mode;
        let mut updated_open_child: Option<(usize, i32, i32, i32, i32, f32)> = None;
        let rebuild_for_layout =
            (self.profile.has_layout_customizations() || children.is_empty())
                && self.drag_state.is_none();
        let mut updated_raw = false;
        let mut any_changed = false;
        {
            let Self {
                mode,
                icon_cache,
                profile,
                ..
            } = self;
            let SessionMode::Ready {
                seq: current_seq,
                levels,
                ..
            } = mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }
            fn replace_submenu_children(
                entries: &mut [MenuEntry],
                norm_label: &str,
                children: &[MenuEntry],
            ) -> bool {
                let mut changed = false;
                for entry in entries.iter_mut() {
                    if let MenuEntry::Submenu {
                        label,
                        children: existing,
                        ..
                    } = entry
                    {
                        if crate::shell_menu::normalize_label(label) == norm_label {
                            if existing.as_slice() != children {
                                *existing = children.to_vec();
                                changed = true;
                            }
                        } else if replace_submenu_children(existing, norm_label, children) {
                            changed = true;
                        }
                    }
                }
                changed
            }

            if rebuild_for_layout {
                for lvl in levels.iter_mut() {
                    updated_raw |= replace_submenu_children(&mut lvl.raw_items, norm_label, &children);
                }
            } else {
                for lvl in levels.iter_mut() {
                    let mut changed = replace_submenu_children(&mut lvl.raw_items, norm_label, &children);
                    changed |= replace_submenu_children(&mut lvl.items, norm_label, &children);
                    if changed {
                        lvl.images = build_level_images(icon_cache, &lvl.items, cx);
                        lvl.version = next_ver;
                        any_changed = true;
                    }
                }
                for (lvl_idx, child) in levels.iter_mut().enumerate().skip(1) {
                    if child
                        .submenu_label
                        .as_deref()
                        .is_some_and(|l| crate::shell_menu::normalize_label(l) == norm_label)
                    {
                        let children_changed = child.items != children;
                        if children_changed {
                            child.items = children;
                            child.images = build_level_images(icon_cache, &child.items, cx);
                            child.version = next_ver;
                            any_changed = true;
                        }
                        let metrics = MenuMetrics::for_style(compact, menu_theme)
                            .with_quick_bar_icon_only(compact, quick_bar_icon_only);
                        let w = (estimate_width(
                            &[],
                            &child.items,
                            false,
                            show_keycaps,
                            menu_theme,
                            edit_mode,
                            quick_bar_icon_only,
                            &profile.item_renames,
                        ) * child.scale)
                            .ceil() as i32;
                        let h = (estimate_height_for_mode(
                            &[],
                            &child.items,
                            max_menu_height(child.work, child.scale),
                            metrics,
                            false,
                            false,
                            false,
                            false,
                            compact,
                        ) * child.scale)
                            .ceil() as i32;
                        let (rx, ry, _) =
                            place_rect(child.rect.0, child.rect.1, w, h, child.work, 0, None);
                        let new_rect = (rx, ry, w, h);
                        if new_rect != child.rect {
                            child.rect = new_rect;
                            updated_open_child = Some((lvl_idx, rx, ry, w, h, child.scale));
                        }
                        break;
                    }
                }
            }
        }
        if updated_raw {
            self.rebuild_levels_from_raw(cx);
            return;
        }
        if any_changed || updated_open_child.is_some() {
            cx.notify();
        }
        if let Some((lvl, x, y, w, h, scale)) = updated_open_child {
            self.queue_show_panel(lvl, x, y, w, h, scale, false, cx);
        }
    }

    pub(super) fn apply_folder_size_inline(
        &mut self,
        seq: u64,
        updates: Vec<MenuEntry>,
        cx: &mut Context<Self>,
    ) {
        if updates.is_empty() {
            return;
        }
        fn replace_matching_items(target: &mut [MenuEntry], updates: &[MenuEntry]) -> bool {
            let mut changed = false;
            for entry in target.iter_mut() {
                if let MenuEntry::Item { id, .. } = entry
                    && let Some(next) = updates.iter().find(|u| {
                        matches!(u, MenuEntry::Item { id: uid, .. } if uid == id)
                    })
                    && entry != next
                {
                    *entry = next.clone();
                    changed = true;
                }
            }
            changed
        }
        let next_ver = self.next_panel_version();
        let menu_theme = self.menu_theme;
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let edit_mode = self.edit_mode;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let rebuild_for_layout = self.profile.has_layout_customizations() && self.drag_state.is_none();
        let updated_raw;
        let mut reposition_root: Option<(i32, i32, i32, i32, f32)> = None;
        let mut changed = false;
        {
            let Self {
                mode,
                icon_cache,
                profile,
                ..
            } = self;
            let SessionMode::Ready {
                seq: current_seq,
                levels,
                anchor,
                ..
            } = mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }
            let Some(root) = levels.first_mut() else {
                return;
            };
            updated_raw = replace_matching_items(&mut root.raw_items, &updates);
            if !rebuild_for_layout {
                changed = replace_matching_items(&mut root.items, &updates) || updated_raw;
                if changed {
                    root.images = build_level_images(icon_cache, &root.items, cx);
                    root.version = next_ver;
                    let w = (estimate_width(
                        &root.top_actions,
                        &root.items,
                        true,
                        show_keycaps,
                        menu_theme,
                        edit_mode,
                        quick_bar_icon_only,
                        &profile.item_renames,
                    ) * root.scale)
                        .ceil() as i32;
                    if w > root.rect.2 {
                        let (rx, ry, _) =
                            place_rect(anchor.0, anchor.1, w, root.rect.3, root.work, 0, None);
                        root.rect = (rx, ry, w, root.rect.3);
                        reposition_root = Some((rx, ry, w, root.rect.3, root.scale));
                    }
                }
            }
        }
        if rebuild_for_layout && updated_raw {
            self.rebuild_levels_from_raw(cx);
            return;
        }
        if changed {
            cx.notify();
        }
        if let Some((x, y, w, h, scale)) = reposition_root {
            self.queue_show_panel(0, x, y, w, h, scale, false, cx);
        }
    }

    pub(super) fn panel_scroll_y(&self, level: usize) -> f32 {
        self.panels
            .get(level)
            .and_then(|slot| slot.as_ref())
            .and_then(|slot| slot.scroll.as_ref())
            .map(|scroll| f32::from(scroll.offset().y))
            .unwrap_or(0.0)
    }

    pub(super) fn mark_active(&mut self) {
        if let SessionMode::Ready { was_active, .. } = &mut self.mode {
            *was_active = true;
        }
        self._blur_task = None;
    }

    pub(super) fn on_panel_deactivated(&mut self, cx: &mut Context<Self>) {
        let SessionMode::Ready {
            seq,
            was_active,
            opened_at,
            ..
        } = &self.mode
        else {
            return;
        };
        if !*was_active && opened_at.elapsed() <= Duration::from_millis(180) {
            return;
        }
        let seq = *seq;

        // Wait one UI-loop turn so Windows finishes transferring foreground activation when
        // clicking from a parent popup into one of our cascading submenu popup windows.
        self._blur_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(15))
                .await;
            let _ = this.update(cx, |coord, cx| {
                if !matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                    return;
                }
                let fg = unsafe { GetForegroundWindow() }.0 as isize;
                if !coord.is_own_hwnd(fg) {
                    coord.finish(0, cx);
                }
            });
        }));
    }

    pub(super) fn on_hover_top_bar(&mut self, cx: &mut Context<Self>) {
        if self.edit_mode || self.drag_state.is_some() {
            return;
        }
        let (seq, has_child) = match &mut self.mode {
            SessionMode::Ready {
                seq,
                levels,
                active_level,
                ..
            } => {
                if let Some(root) = levels.first_mut() {
                    root.highlighted = None;
                }
                *active_level = 0;
                (*seq, levels.len() > 1)
            }
            _ => return,
        };
        self._hover_task = None;
        cx.notify();
        if has_child {
            self._hover_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(SUBMENU_CLOSE_DELAY_MS))
                    .await;
                let _ = this.update(cx, |coord, cx| {
                    if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                        coord.close_levels_from(1, cx);
                    }
                });
            }));
        }
    }

    pub(super) fn on_hover_row(&mut self, level: usize, idx: usize, cx: &mut Context<Self>) {
        if self.edit_mode || self.drag_state.is_some() {
            return;
        }
        let (seq, is_submenu, same_open_child, has_open_child) = match &mut self.mode {
            SessionMode::Ready {
                seq,
                levels,
                active_level,
                ..
            } => {
                let Some(panel) = levels.get_mut(level) else {
                    return;
                };
                let changed = panel.highlighted != Some(idx) || *active_level != level;
                panel.highlighted = Some(idx);
                *active_level = level;
                let is_sub = matches!(
                    panel.items.get(idx),
                    Some(MenuEntry::Submenu {
                        disabled: false,
                        children,
                        ..
                    }) if !children.is_empty()
                );
                let has_child = levels.len() > level + 1;
                let same_child = levels
                    .get(level + 1)
                    .is_some_and(|child| child.parent_row == Some(idx));
                if !changed && ((is_sub && same_child) || (!is_sub && !has_child)) {
                    return;
                }
                (*seq, is_sub, same_child, has_child)
            }
            _ => return,
        };

        self._hover_task = None;
        cx.notify();

        if is_submenu {
            if !same_open_child && level + 1 < MAX_LEVELS {
                self._hover_task = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(SUBMENU_OPEN_DELAY_MS))
                        .await;
                    let _ = this.update(cx, |coord, cx| {
                        if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                            coord.open_submenu_at(level, idx, false, cx);
                        }
                    });
                }));
            }
        } else if has_open_child {
            self._hover_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(SUBMENU_CLOSE_DELAY_MS))
                    .await;
                let _ = this.update(cx, |coord, cx| {
                    if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                        coord.close_levels_from(level + 1, cx);
                    }
                });
            }));
        }
    }

    pub(super) fn open_submenu_at(
        &mut self,
        parent_level: usize,
        row_idx: usize,
        focus_first_child: bool,
        cx: &mut Context<Self>,
    ) {
        if parent_level + 1 >= MAX_LEVELS {
            return;
        }
        self._hover_task = None;

        // Keep an already-open submenu in place instead of rebuilding and replaying its appear animation.
        if !self.edit_mode
            && let SessionMode::Ready {
                levels,
                active_level,
                ..
            } = &mut self.mode
            && let Some(parent_label) = levels
                .get(parent_level)
                .and_then(|p| p.items.get(row_idx))
                .and_then(|e| match e {
                    MenuEntry::Submenu {
                        label,
                        disabled: false,
                        ..
                    } => Some(label.as_str()),
                    _ => None,
                })
            && levels.get(parent_level + 1).is_some_and(|existing| {
                existing.parent_row == Some(row_idx)
                    && existing.submenu_label.as_deref() == Some(parent_label)
            })
        {
            if focus_first_child {
                let child_level = parent_level + 1;
                let mut changed = *active_level != child_level;
                *active_level = child_level;
                if let Some(child) = levels.get_mut(child_level)
                    && child.highlighted.is_none()
                {
                    child.highlighted = first_selectable(&child.items);
                    changed |= child.highlighted.is_some();
                }
                if changed {
                    cx.notify();
                }
            }
            return;
        }

        // Hide an already-open sibling submenu before populating the next one so the new items
        // never paint inside the old sibling's window rect before `SetWindowPos` moves it.
        if let SessionMode::Ready { seq, levels, .. } = &mut self.mode
            && levels
                .get(parent_level + 1)
                .is_some_and(|existing| existing.parent_row != Some(row_idx))
        {
            let seq = *seq;
            let child_level = parent_level + 1;
            levels.truncate(child_level);
            self.hide_panels_from(child_level, cx);
            cx.notify();
            self._hover_task = Some(cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |coord, cx| {
                    if matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq) {
                        coord.open_submenu_at(parent_level, row_idx, focus_first_child, cx);
                    }
                });
            }));
            return;
        }

        let scroll_y = self.panel_scroll_y(parent_level);
        let version = self.next_panel_version();

        let edit_mode = self.edit_mode;
        let (child_level, rect_to_show, hide_from) = {
            let Self {
                mode,
                icon_cache,
                backdrop,
                menu_theme,
                compact,
                quick_bar_icon_only,
                rtl,
                hotkey_hint_style,
                profile,
                ..
            } = self;
            let SessionMode::Ready {
                flip,
                levels,
                active_level,
                ..
            } = mode
            else {
                return;
            };
            let Some(parent) = levels.get(parent_level) else {
                return;
            };
            let Some(MenuEntry::Submenu {
                label,
                disabled: false,
                children,
                ..
            }) = parent.items.get(row_idx).cloned()
            else {
                return;
            };
            if children.is_empty() && !edit_mode {
                return;
            }

            let metrics = MenuMetrics::for_style(*compact, *menu_theme)
                .with_quick_bar_icon_only(*compact, *quick_bar_icon_only);
            let parent_rect = parent.rect;
            let parent_scale = parent.scale;
            let parent_work = parent.work;
            let bar_at_bottom = parent_level == 0 && flip.flip_y;
            let visible_row_y = if edit_mode {
                let mut y = metrics.menu_pad_y;
                if !bar_at_bottom && !parent.top_actions.is_empty() {
                    y += top_bar_total_height(&parent.top_actions, metrics) + metrics.row_gap;
                }
                let edit_idx = parent
                    .items
                    .iter()
                    .take(row_idx)
                    .filter(|e| !matches!(e, MenuEntry::Separator | MenuEntry::Header { .. }))
                    .count();
                y + edit_idx as f32 * (metrics.row_height + metrics.row_gap) + scroll_y
            } else {
                row_logical_y(
                    &parent.top_actions,
                    &parent.items,
                    row_idx,
                    metrics,
                    bar_at_bottom,
                ) + scroll_y
            }
            .max(0.0);
            let row_top_px = parent_rect.1 + (visible_row_y * parent_scale).round() as i32;

            let show_keycaps = *hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
            let child_w = (estimate_width(
                &[],
                &children,
                false,
                show_keycaps,
                *menu_theme,
                edit_mode,
                *quick_bar_icon_only,
                &profile.item_renames,
            ) * parent_scale)
                .ceil() as i32;
            let child_h = (estimate_height_for_mode(
                &[],
                &children,
                max_menu_height(parent_work, parent_scale),
                metrics,
                false,
                false,
                edit_mode,
                false,
                *compact,
            ) * parent_scale)
                .ceil() as i32;
            let overlap_px = (metrics.submenu_overlap * parent_scale).round() as i32;
            let pad_top_px = (metrics.menu_pad_y * parent_scale).round() as i32;
            let (x, y) = place_submenu_rect(
                parent_rect,
                row_top_px,
                child_w,
                child_h,
                overlap_px,
                pad_top_px,
                parent_work,
                *rtl,
            );

            let child_level = parent_level + 1;
            let highlighted = if focus_first_child && !edit_mode {
                first_selectable(&children)
            } else {
                None
            };

            let had_deeper = levels.len() > child_level + 1;
            let images = build_level_images(icon_cache, &children, cx);
            let edit_items = if edit_mode {
                build_edit_rows(&children, &images, profile)
            } else {
                Vec::new()
            };
            let child_backdrop = if let Some(style) =
                crate::liquid_glass::GlassStyle::from_menu_theme(*menu_theme)
            {
                let (_, full_bounds, _) = monitor_bounds_and_scale(x, y);
                if let Some(existing) = backdrop.as_ref()
                    && existing.covers_panel((x, y, child_w, child_h), style, parent_scale, full_bounds)
                {
                    Some(existing.clone())
                } else {
                    crate::liquid_glass::ScreenBackdrop::capture_for_panel(
                        (x, y, child_w, child_h),
                        style,
                        parent_scale,
                        full_bounds,
                        false,
                    )
                    .or_else(|| backdrop.clone())
                }
            } else {
                None
            };
            levels.truncate(child_level);
            levels.push(OpenLevel {
                parent_row: Some(row_idx),
                submenu_label: Some(label),
                raw_top_actions: Vec::new(),
                top_actions: Vec::new(),
                top_images: Vec::new(),
                raw_items: Vec::new(),
                items: children,
                edit_items,
                images,
                backdrop: child_backdrop,
                highlighted,
                rect: (x, y, child_w, child_h),
                scale: parent_scale,
                work: parent_work,
                version,
            });
            if focus_first_child {
                *active_level = child_level;
            }

            (
                child_level,
                (x, y, child_w, child_h, parent_scale),
                if had_deeper {
                    Some(child_level + 1)
                } else {
                    None
                },
            )
        };

        if child_level < MAX_LEVELS {
            self.open_seqs[child_level] = self.open_seqs[child_level].wrapping_add(1).max(1);
        }

        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        // If this submenu was deferred as slow, trigger its lazy load on first open.
        if let SessionMode::Ready { seq, levels, .. } = &self.mode
            && let Some(label) = levels
                .get(child_level)
                .and_then(|l| l.submenu_label.as_deref())
        {
            let norm = crate::shell_menu::normalize_label(label);
            if self.lazy_submenus.contains(&norm) && self.lazy_requested.insert(norm.clone()) {
                let seq = *seq;
                if let Some(cb) = self.on_fill_submenu.clone() {
                    cb(seq, norm, cx);
                }
            }
        }
        self.queue_show_panel(
            child_level,
            rect_to_show.0,
            rect_to_show.1,
            rect_to_show.2,
            rect_to_show.3,
            rect_to_show.4,
            false,
            cx,
        );
        cx.notify();
    }

    pub(super) fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let Some(panel) = levels.get_mut(*active_level) else {
            return;
        };
        let selectable: Vec<usize> = panel
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match e {
                MenuEntry::Item {
                    disabled: false, ..
                } => Some(i),
                MenuEntry::Submenu {
                    disabled: false,
                    children,
                    ..
                } if !children.is_empty() => Some(i),
                _ => None,
            })
            .collect();
        if selectable.is_empty() {
            return;
        }
        let next_pos = match panel
            .highlighted
            .and_then(|h| selectable.iter().position(|&i| i == h))
        {
            Some(pos) => (pos as isize + delta).rem_euclid(selectable.len() as isize) as usize,
            None if delta > 0 => 0,
            None => selectable.len() - 1,
        };
        panel.highlighted = Some(selectable[next_pos]);
        cx.notify();
    }

    pub(super) fn set_highlight_edge(&mut self, first: bool, cx: &mut Context<Self>) {
        let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let Some(panel) = levels.get_mut(*active_level) else {
            return;
        };
        let target = if first {
            first_selectable(&panel.items)
        } else {
            panel.items.iter().rposition(|e| match e {
                MenuEntry::Item {
                    disabled: false, ..
                } => true,
                MenuEntry::Submenu {
                    disabled: false,
                    children,
                    ..
                } => !children.is_empty(),
                _ => false,
            })
        };
        if let Some(idx) = target {
            panel.highlighted = Some(idx);
            cx.notify();
        }
    }

    pub(super) fn handle_key_down(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        let key = keystroke.key.as_str();
        let mods = keystroke.modifiers;

        if mods.control && !mods.alt && !mods.platform && key.eq_ignore_ascii_case("e") {
            self.toggle_edit_mode(cx);
            return;
        }

        if self.edit_mode {
            if !mods.control && !mods.alt && !mods.platform && key == "escape" {
                if self.renaming_item.is_some() {
                    self.cancel_rename_item(cx);
                } else if self.creating_submenu {
                    self.set_creating_submenu(false, cx);
                } else {
                    self.toggle_edit_mode(cx);
                }
            }
            return;
        }

        if !mods.control && !mods.alt && !mods.platform {
            match key {
                "escape" => {
                    if let SessionMode::Ready { active_level, .. } = &self.mode
                        && *active_level > 0
                    {
                        let target = *active_level;
                        self.close_levels_from(target, cx);
                    } else {
                        self.finish(0, cx);
                    }
                    return;
                }
                "up" => {
                    self.move_highlight(-1, cx);
                    return;
                }
                "down" => {
                    self.move_highlight(1, cx);
                    return;
                }
                "home" => {
                    self.set_highlight_edge(true, cx);
                    return;
                }
                "end" => {
                    self.set_highlight_edge(false, cx);
                    return;
                }
                "right" | "left" => {
                    let is_open_key = (key == "right" && !self.rtl) || (key == "left" && self.rtl);
                    if is_open_key {
                        if let SessionMode::Ready {
                            levels,
                            active_level,
                            ..
                        } = &self.mode
                            && let Some(panel) = levels.get(*active_level)
                            && let Some(idx) = panel.highlighted
                            && matches!(
                                panel.items.get(idx),
                                Some(MenuEntry::Submenu {
                                    disabled: false,
                                    children,
                                    ..
                                }) if !children.is_empty()
                            )
                        {
                            self.open_submenu_at(*active_level, idx, true, cx);
                        }
                    } else if let SessionMode::Ready { active_level, .. } = &self.mode
                        && *active_level > 0
                    {
                        let target = *active_level;
                        self.close_levels_from(target, cx);
                    }
                    return;
                }
                "backspace" => {
                    if let SessionMode::Ready { active_level, .. } = &self.mode
                        && *active_level > 0
                    {
                        let target = *active_level;
                        self.close_levels_from(target, cx);
                    }
                    return;
                }
                "enter" | "space" => {
                    let action = if let SessionMode::Ready {
                        levels,
                        active_level,
                        ..
                    } = &self.mode
                        && let Some(panel) = levels.get(*active_level)
                        && let Some(idx) = panel.highlighted
                    {
                        match panel.items.get(idx) {
                            Some(MenuEntry::Item {
                                id,
                                disabled: false,
                                ..
                            }) => Some((*active_level, idx, Some(*id))),
                            Some(MenuEntry::Submenu {
                                disabled: false,
                                children,
                                ..
                            }) if !children.is_empty() => Some((*active_level, idx, None)),
                            _ => None,
                        }
                    } else {
                        None
                    };

                    if let Some((lvl, idx, maybe_id)) = action {
                        match maybe_id {
                            Some(id) => self.activate_item(id, cx),
                            None => self.open_submenu_at(lvl, idx, true, cx),
                        }
                    }
                    return;
                }
                _ => {}
            }
        }

        let shortcut_id = if let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &self.mode
            && let Some(panel) = levels.get(*active_level)
        {
            match_shortcut_action(
                &panel.top_actions,
                &panel.items,
                keystroke,
                *active_level == 0,
            )
        } else {
            None
        };
        if let Some(id) = shortcut_id {
            self.activate_item(id, cx);
            return;
        }

        if !mods.control
            && !mods.platform
            && let Some(ch) = extract_hotkey_char(keystroke)
        {
            let hotkey_action = if let SessionMode::Ready {
                levels,
                active_level,
                ..
            } = &self.mode
                && let Some(panel) = levels.get(*active_level)
            {
                find_hotkey_action(
                    &panel.top_actions,
                    &panel.items,
                    panel.highlighted,
                    ch,
                    *active_level == 0,
                )
                .map(|act| (*active_level, act))
            } else {
                None
            };

            if let Some((lvl, act)) = hotkey_action {
                match act {
                    HotkeyAction::ActivateItem(id) => self.activate_item(id, cx),
                    HotkeyAction::OpenSubmenu(idx) => self.open_submenu_at(lvl, idx, true, cx),
                    HotkeyAction::HighlightItem(idx) => {
                        if let SessionMode::Ready { levels, .. } = &mut self.mode
                            && let Some(panel) = levels.get_mut(lvl)
                        {
                            panel.highlighted = Some(idx);
                            cx.notify();
                        }
                    }
                }
            }
        }
    }
}

