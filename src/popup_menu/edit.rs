use super::*;

impl PopupCoordinator {
    pub(super) fn persist_profile(&self, cx: &mut App) {
        if let Some(cb) = self.on_profile_changed.clone() {
            cb(self.profile.clone(), cx);
        }
    }

    pub(super) fn rebuild_levels_from_raw(&mut self, cx: &mut Context<Self>) {
        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let edit_mode = self.edit_mode;
        let creating_submenu = self.creating_submenu;
        let edit_button_mode = self.edit_button_mode;
        let compact = self.compact;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let menu_theme = self.menu_theme;
        let ready_update_version = self.ready_update_version.clone();
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let profile = self.profile.clone();

        let mut to_show: Vec<(usize, i32, i32, i32, i32, f32)> = Vec::new();
        let mut hide_from: Option<usize> = None;
        {
            let Self {
                mode,
                icon_cache,
                ..
            } = self;
            let SessionMode::Ready {
                menu_context,
                anchor,
                flip,
                levels,
                active_level,
                ..
            } = mode
            else {
                return;
            };
            let Some(raw_root) = levels.first().map(|r| r.raw_items.clone()) else {
                return;
            };
            let laid_out = crate::config::apply_menu_layout_for_context(
                raw_root,
                &profile,
                menu_context,
                edit_mode,
            );

            // Walk down open levels and re-sync each one from the rebuilt tree.
            let mut cur_items = laid_out;
            let mut keep_len = levels.len();
            for lvl in 0..levels.len() {
                if lvl > 0 {
                    let Some(open_lbl) = levels[lvl].submenu_label.clone() else {
                        keep_len = lvl;
                        break;
                    };
                    let found = levels[lvl - 1].items.iter().enumerate().find_map(|(i, e)| {
                        if let MenuEntry::Submenu {
                            label, children, ..
                        } = e
                            && label.eq_ignore_ascii_case(&open_lbl)
                        {
                            Some((i, children.clone()))
                        } else {
                            None
                        }
                    });
                    match found {
                        Some((new_parent_row, children)) if edit_mode || !children.is_empty() => {
                            levels[lvl].parent_row = Some(new_parent_row);
                            cur_items = children;
                        }
                        _ => {
                            keep_len = lvl;
                            break;
                        }
                    }
                }

                let panel = &mut levels[lvl];
                let is_root = lvl == 0;
                if is_root {
                    let top_actions =
                        visible_top_actions(&panel.raw_top_actions, &profile, edit_mode);
                    panel.top_images = build_top_images(icon_cache, &top_actions, cx);
                    panel.top_actions = top_actions;
                }
                let images = build_level_images(icon_cache, &cur_items, cx);
                let edit_items = if edit_mode {
                    build_edit_rows(&cur_items, &images, &profile)
                } else {
                    Vec::new()
                };
                let show_footer = is_root
                    && (edit_mode
                        || (edit_button_mode == crate::config::EditButtonMode::Always
                            && can_open_edit_mode(
                                &panel.raw_items,
                                &panel.raw_top_actions,
                                &profile,
                            )));
                let ready_ver = ready_update_version
                    .as_deref()
                    .filter(|_| is_root && !edit_mode && menu_context != "lynx_tray");
                let new_w = (estimate_width(
                    &panel.top_actions,
                    &cur_items,
                    is_root,
                    show_keycaps,
                    menu_theme,
                    edit_mode,
                    quick_bar_icon_only,
                    &profile.item_renames,
                )
                .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0))
                    * panel.scale)
                    .ceil() as i32;
                let new_h = (estimate_height_for_mode(
                    &panel.top_actions,
                    &cur_items,
                    max_menu_height(panel.work, panel.scale),
                    metrics,
                    show_footer,
                    ready_ver.is_some(),
                    edit_mode,
                    is_root && creating_submenu,
                    compact,
                ) * panel.scale)
                    .ceil() as i32;
                let (rx, ry) = if is_root {
                    let (x, y, _) =
                        place_rect(anchor.0, anchor.1, new_w, new_h, panel.work, 0, Some(*flip));
                    (x, y)
                } else {
                    let max_x = (panel.work.right - new_w).max(panel.work.left);
                    let max_y = (panel.work.bottom - new_h).max(panel.work.top);
                    (
                        panel.rect.0.clamp(panel.work.left, max_x),
                        panel.rect.1.clamp(panel.work.top, max_y),
                    )
                };
                let new_rect = (rx, ry, new_w, new_h);
                if new_rect != panel.rect {
                    panel.rect = new_rect;
                    to_show.push((lvl, rx, ry, new_w, new_h, panel.scale));
                }
                panel.items = cur_items.clone();
                panel.images = images;
                panel.edit_items = edit_items;
                panel.highlighted = None;
            }
            if keep_len < levels.len() {
                levels.truncate(keep_len);
                *active_level = (*active_level).min(keep_len.saturating_sub(1));
                hide_from = Some(keep_len);
            }
        }

        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        for (lvl, x, y, w, h, s) in to_show {
            let reactivate = self.ensure_backdrop_covers(lvl, (x, y, w, h), s);
            self.queue_show_panel(lvl, x, y, w, h, s, reactivate, cx);
        }
        cx.notify();
    }

    pub(super) fn set_ctrl_held(&mut self, held: bool, cx: &mut Context<Self>) {
        if self.ctrl_held == held {
            return;
        }
        self.ctrl_held = held;
        if self.edit_button_mode == crate::config::EditButtonMode::HoldCtrl && !self.edit_mode {
            self.sync_edit_pill(cx);
            cx.notify();
        }
    }

    pub(super) fn toggle_edit_mode(&mut self, cx: &mut Context<Self>) {
        if !self.edit_mode {
            if self.edit_button_mode == crate::config::EditButtonMode::Disabled {
                return;
            }
            let can_open = match &self.mode {
                SessionMode::Ready { levels, .. } => levels.first().is_some_and(|r| {
                    can_open_edit_mode(&r.raw_items, &r.raw_top_actions, &self.profile)
                }),
                _ => false,
            };
            if !can_open {
                return;
            }
        }
        self._hover_task = None;
        self.edit_mode = !self.edit_mode;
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
        if !self.edit_mode {
            GRIP_HOVERED.store(false, Ordering::Release);
            set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
        }
        self.sync_edit_pill(cx);
        self.rebuild_levels_from_raw(cx);
    }

    pub(super) fn set_creating_submenu(&mut self, creating: bool, cx: &mut Context<Self>) {
        if self.creating_submenu == creating {
            return;
        }
        self.creating_submenu = creating;
        if creating {
            self.renaming_item = None;
        }
        self.rebuild_levels_from_raw(cx);
    }

    pub(super) fn start_rename_item(
        &mut self,
        level: usize,
        uid: u64,
        orig_label: String,
        cx: &mut Context<Self>,
    ) {
        if !self.edit_mode || orig_label.trim().is_empty() {
            return;
        }
        let was_creating = std::mem::replace(&mut self.creating_submenu, false);
        self.renaming_item = Some((level, uid, orig_label));
        if was_creating {
            self.rebuild_levels_from_raw(cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn cancel_rename_item(&mut self, cx: &mut Context<Self>) {
        if self.renaming_item.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn commit_rename_item(
        &mut self,
        orig_label: String,
        new_label: String,
        cx: &mut Context<Self>,
    ) {
        self.renaming_item = None;
        if self.profile.set_item_rename(&orig_label, &new_label) {
            self.persist_profile(cx);
            self.rebuild_levels_from_raw(cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn create_custom_submenu(&mut self, raw_name: String, cx: &mut Context<Self>) {
        let label = raw_name.trim().to_string();
        if label.is_empty() {
            self.creating_submenu = false;
            self.rebuild_levels_from_raw(cx);
            return;
        }
        let norm = crate::config::normalize_item_key(&label);
        let already_exists = self.profile.custom_submenus.iter().any(|s| {
            crate::config::normalize_item_key(&s.parent).is_empty()
                && crate::config::normalize_item_key(&s.label) == norm
        });
        if !already_exists {
            self.profile.custom_submenus.push(crate::config::CustomSubmenu {
                label: label.clone(),
                parent: String::new(),
            });
            self.persist_profile(cx);
        }
        self.creating_submenu = false;
        self.rebuild_levels_from_raw(cx);

        // Auto-open the new custom submenu beside root so items can be dragged straight into it.
        let new_row = match &self.mode {
            SessionMode::Ready { levels, .. } => levels.first().and_then(|root| {
                root.items.iter().position(|e| {
                    matches!(e, MenuEntry::Submenu { label: l, .. } if crate::config::normalize_item_key(l) == norm)
                })
            }),
            _ => None,
        };
        if let Some(row_idx) = new_row {
            self.open_submenu_at(0, row_idx, false, cx);
        }
    }

    pub(super) fn toggle_hidden_item(&mut self, label: String, cx: &mut Context<Self>) {
        if label.trim().is_empty() {
            return;
        }
        self.profile.toggle_hidden_item(&label);
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    pub(super) fn delete_custom_submenu(&mut self, level: usize, label: String, cx: &mut Context<Self>) {
        let parent_path = match &self.mode {
            SessionMode::Ready { levels, .. } => submenu_path_key(levels, level).unwrap_or_default(),
            _ => return,
        };
        let sub_path = crate::config::join_menu_path(&parent_path, &label);
        let p_norm = crate::config::normalize_item_key(&parent_path);
        let l_norm = crate::config::normalize_item_key(&label);
        self.profile.custom_submenus.retain(|s| {
            !(crate::config::normalize_item_key(&s.parent) == p_norm
                && crate::config::normalize_item_key(&s.label) == l_norm)
        });
        // Return any items that were moved inside the deleted submenu back to its parent.
        for dest in self.profile.item_moves.values_mut() {
            if crate::config::is_same_or_descendant_path(&sub_path, dest) {
                *dest = parent_path.clone();
            }
        }
        self.profile
            .submenu_orders
            .retain(|k, _| !crate::config::is_same_or_descendant_path(&sub_path, k));
        let still_used = self
            .profile
            .custom_submenus
            .iter()
            .any(|s| crate::config::normalize_item_key(&s.label) == l_norm);
        if !still_used {
            self.profile.item_renames.remove(&l_norm);
        }
        self.renaming_item = None;
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    pub(super) fn reset_layout(&mut self, cx: &mut Context<Self>) {
        if !self.profile.has_layout_customizations() {
            return;
        }
        self.drag_state = None;
        self.last_released = None;
        self.last_drag_end = None;
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        self.creating_submenu = false;
        self.renaming_item = None;
        self.profile.clear_layout();
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

    pub(super) fn toggle_submenu_in_edit(&mut self, parent_level: usize, uid: u64, cx: &mut Context<Self>) {
        let action = match &self.mode {
            SessionMode::Ready { levels, .. } => {
                let Some(parent) = levels.get(parent_level) else {
                    return;
                };
                let Some(row) = parent.edit_items.iter().find(|r| r.uid == uid) else {
                    return;
                };
                if !row.is_submenu {
                    return;
                }
                let already_open = levels
                    .get(parent_level + 1)
                    .and_then(|c| c.submenu_label.as_deref())
                    .is_some_and(|l| l.eq_ignore_ascii_case(&row.label));
                let item_idx = parent
                    .items
                    .iter()
                    .position(|e| entry_label(e).is_some_and(|l| l == row.label));
                Some((already_open, item_idx))
            }
            _ => None,
        };
        match action {
            Some((true, _)) => self.close_levels_from(parent_level + 1, cx),
            Some((false, Some(idx))) => self.open_submenu_at(parent_level, idx, false, cx),
            _ => {}
        }
    }

    pub(super) fn begin_hold_drag(&mut self, level: usize, item_idx: usize, cx: &mut Context<Self>) {
        self.last_drag_end = None;
        self._hold_drag_task = None;
        if self.edit_mode
            || self.edit_button_mode == crate::config::EditButtonMode::Disabled
            || self.drag_state.is_some()
        {
            return;
        }
        let seq = match &self.mode {
            SessionMode::Ready { seq, levels, .. } => {
                let Some(panel) = levels.get(level) else {
                    return;
                };
                let selectable = match panel.items.get(item_idx) {
                    Some(MenuEntry::Item { disabled: false, .. }) => true,
                    Some(MenuEntry::Submenu {
                        disabled: false,
                        children,
                        ..
                    }) => !children.is_empty(),
                    _ => false,
                };
                if !selectable {
                    return;
                }
                let item_count = panel
                    .items
                    .iter()
                    .filter(|e| !matches!(e, MenuEntry::Separator | MenuEntry::Header { .. }))
                    .count();
                if item_count < 2 && levels.len() < 2 {
                    return;
                }
                *seq
            }
            _ => return,
        };
        // Avoid popping a submenu open while the user is pressing and holding to grab it.
        self._hover_task = None;
        let mut start_pt = POINT::default();
        let _ = unsafe { GetCursorPos(&raw mut start_pt) };
        let start = (start_pt.x, start_pt.y);

        self._hold_drag_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(HOLD_DRAG_DELAY_MS))
                .await;
            let left_down =
                (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;
            if !left_down {
                return;
            }
            let mut pt = POINT::default();
            let _ = unsafe { GetCursorPos(&raw mut pt) };
            let dx = (pt.x - start.0) as f32;
            let dy = (pt.y - start.1) as f32;
            if (dx * dx + dy * dy).sqrt() > HOLD_DRAG_CANCEL_PX {
                return;
            }
            let _ = this.update(cx, |coord, cx| {
                if !coord.edit_mode
                    && coord.drag_state.is_none()
                    && matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq)
                {
                    coord.start_quick_drag(level, item_idx, start, cx);
                }
            });
        }));
    }

    pub(super) fn cancel_hold_drag(&mut self) {
        self._hold_drag_task = None;
    }

    pub(super) fn should_suppress_click(&self) -> bool {
        self.drag_state.is_some()
            || self
                .last_drag_end
                .is_some_and(|at| at.elapsed() < Duration::from_millis(CLICK_SUPPRESS_MS))
    }

    pub(super) fn start_quick_drag(
        &mut self,
        level: usize,
        item_idx: usize,
        start_screen: (i32, i32),
        cx: &mut Context<Self>,
    ) {
        self._hold_drag_task = None;
        self._hover_task = None;
        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let (slot, close_child) = match &mut self.mode {
            SessionMode::Ready { flip, levels, .. } => {
                let Some(panel) = levels.get_mut(level) else {
                    return;
                };
                panel.highlighted = None;
                let bar_at_bottom = level == 0 && flip.flip_y;
                let (slots, _) = normal_row_slots(
                    &panel.top_actions,
                    &panel.items,
                    metrics,
                    bar_at_bottom,
                    self.menu_theme,
                    self.compact,
                );
                let Some(slot) = slots.into_iter().find(|s| s.item_idx == item_idx) else {
                    return;
                };
                let close_child = slot.is_submenu
                    && levels
                        .get(level + 1)
                        .is_some_and(|child| child.parent_row == Some(item_idx));
                (slot, close_child)
            }
            _ => return,
        };
        if close_child {
            self.close_levels_from(level + 1, cx);
        }
        let mut pt = POINT::default();
        let _ = unsafe { GetCursorPos(&raw mut pt) };
        self.last_released = None;
        self.drag_state = Some(DragReorderState {
            source_level: level,
            uid: slot.item_idx as u64,
            key: slot.key,
            is_submenu: slot.is_submenu,
            current_idx: slot.logical_idx,
            start_screen,
            current_screen: (pt.x, pt.y),
            origin_slot_y: slot.y,
            moved: false,
            target_level: level,
            insert_idx: slot.logical_idx,
            drop_into_submenu: None,
        });
        set_grab_cursor_mode(GRAB_CURSOR_CLOSED);
        cx.notify();
        self.spawn_drag_poll_task(cx);
    }

    pub(super) fn spawn_drag_poll_task(&mut self, cx: &mut Context<Self>) {
        // Poll physical screen cursor only while dragging so cross-HWND drags work flawlessly.
        self._drag_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let left_down =
                    (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;
                let mut pt = POINT::default();
                let _ = unsafe { GetCursorPos(&raw mut pt) };
                let keep_going = this
                    .update(cx, |coord, cx| {
                        if coord.drag_state.is_none() {
                            return false;
                        }
                        if !left_down {
                            coord.end_drag_reorder(cx);
                            return false;
                        }
                        coord.update_drag_screen_pos(pt.x, pt.y, cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    pub(super) fn start_drag_reorder(&mut self, level: usize, uid: u64, cx: &mut Context<Self>) {
        if !self.edit_mode {
            return;
        }
        self._hold_drag_task = None;
        self.renaming_item = None;
        let (idx, stride, key, is_submenu) = match &self.mode {
            SessionMode::Ready { levels, .. } => {
                let metrics = MenuMetrics::for_style(self.compact, self.menu_theme);
                let Some(panel) = levels.get(level) else {
                    return;
                };
                let Some(idx) = panel.edit_items.iter().position(|r| r.uid == uid) else {
                    return;
                };
                let row = &panel.edit_items[idx];
                (idx, metrics.row_height + metrics.row_gap, row.key.clone(), row.is_submenu)
            }
            _ => return,
        };
        let mut pt = POINT::default();
        let _ = unsafe { GetCursorPos(&raw mut pt) };
        self.last_released = None;
        self.drag_state = Some(DragReorderState {
            source_level: level,
            uid,
            key,
            is_submenu,
            current_idx: idx,
            start_screen: (pt.x, pt.y),
            current_screen: (pt.x, pt.y),
            origin_slot_y: idx as f32 * stride,
            moved: false,
            target_level: level,
            insert_idx: idx,
            drop_into_submenu: None,
        });
        set_grab_cursor_mode(GRAB_CURSOR_CLOSED);
        cx.notify();
        self.spawn_drag_poll_task(cx);
    }

    pub(super) fn update_drag_screen_pos(&mut self, sx: i32, sy: i32, cx: &mut Context<Self>) {
        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let stride = metrics.row_height + metrics.row_gap;
        let edit_mode = self.edit_mode;
        let menu_theme = self.menu_theme;
        let compact = self.compact;
        let target_level = {
            let Some(drag) = self.drag_state.as_mut() else {
                return;
            };
            if drag.current_screen == (sx, sy) {
                return;
            }
            drag.current_screen = (sx, sy);
            let dx = (sx - drag.start_screen.0) as f32;
            let dy = (sy - drag.start_screen.1) as f32;
            if !drag.moved && (dx * dx + dy * dy).sqrt() >= DRAG_THRESHOLD_PX {
                drag.moved = true;
            }
            if !drag.moved {
                return;
            }
            let SessionMode::Ready { levels, .. } = &self.mode else {
                return;
            };
            // Determine which open panel is under the screen cursor (topmost first).
            levels
                .iter()
                .enumerate()
                .rev()
                .find_map(|(lvl, panel)| {
                    let (x, y, w, h) = panel.rect;
                    (sx >= x && sx <= x + w && sy >= y && sy <= y + h).then_some(lvl)
                })
                .unwrap_or(drag.source_level)
        };
        let scroll_y = self.panel_scroll_y(target_level);
        let Some(drag) = self.drag_state.as_mut() else {
            return;
        };

        let SessionMode::Ready { seq, flip, levels, .. } = &mut self.mode else {
            return;
        };
        let seq = *seq;
        drag.target_level = target_level;

        let drag_sub_path = drag.is_submenu.then(|| {
            let parent = submenu_path_key(levels, drag.source_level).unwrap_or_default();
            crate::config::join_menu_path(&parent, &drag.key)
        });

        let panel_rect = levels[target_level].rect;
        let panel_scale = levels[target_level].scale;
        let bar_at_bottom = target_level == 0 && flip.flip_y;

        if !edit_mode {
            let local_y = (sy - panel_rect.1) as f32 / panel_scale - scroll_y;
            let (slots, _) = normal_row_slots(
                &levels[target_level].top_actions,
                &levels[target_level].items,
                metrics,
                bar_at_bottom,
                menu_theme,
                compact,
            );
            let mut drop_into: Option<(usize, String)> = None;
            let mut spring_open_row: Option<(usize, usize)> = None;
            let parent_path = submenu_path_key(levels, target_level).unwrap_or_default();
            for slot in &slots {
                if !slot.is_submenu {
                    continue;
                }
                let is_self =
                    target_level == drag.source_level && slot.item_idx as u64 == drag.uid;
                if is_self {
                    continue;
                }
                if local_y >= slot.y + slot.h * 0.20 && local_y <= slot.y + slot.h * 0.80 {
                    let cand_path = crate::config::join_menu_path(&parent_path, &slot.key);
                    if crate::config::can_move_item(drag_sub_path.as_deref(), &cand_path) {
                        drop_into = Some((target_level, cand_path));
                        let already_open = levels
                            .get(target_level + 1)
                            .is_some_and(|c| c.parent_row == Some(slot.item_idx));
                        if !already_open && target_level + 1 < MAX_LEVELS {
                            spring_open_row = Some((target_level, slot.item_idx));
                        }
                    }
                    break;
                }
            }
            drag.drop_into_submenu = drop_into;
            drag.insert_idx = insert_slot_from_y(&slots, local_y);
            if spring_open_row != self.drag_open_target {
                self._drag_open_task = None;
                self.drag_open_target = spring_open_row;
                if let Some((lvl, row_idx)) = spring_open_row {
                    self._drag_open_task = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(DRAG_SUBMENU_OPEN_DELAY_MS))
                            .await;
                        let _ = this.update(cx, |coord, cx| {
                            if !coord.edit_mode
                                && coord.drag_state.is_some()
                                && coord.drag_open_target == Some((lvl, row_idx))
                                && matches!(coord.mode, SessionMode::Ready { seq: s, .. } if s == seq)
                            {
                                coord.open_submenu_at(lvl, row_idx, false, cx);
                            }
                        });
                    }));
                }
            }
            cx.notify();
            return;
        }

        let list_top_logical = metrics.menu_pad_y
            + if !bar_at_bottom && !levels[target_level].top_actions.is_empty() {
                top_bar_total_height(&levels[target_level].top_actions, metrics) + metrics.row_gap
            } else {
                0.0
            };
        let local_y = (sy - panel_rect.1) as f32 / panel_scale - list_top_logical;
        let target_len = levels[target_level].edit_items.len();

        // Check if hovering a submenu row (middle 60% = drop-INTO target; near edge waits so
        // same-panel swaps don't push the submenu away before the cursor reaches its middle).
        let mut drop_into: Option<(usize, String)> = None;
        let mut block_submenu_swap = false;
        if target_len > 0 && local_y >= 0.0 {
            let hover_idx = ((local_y / stride).floor() as isize).clamp(0, target_len as isize - 1)
                as usize;
            let in_row_y = local_y - hover_idx as f32 * stride;
            let in_middle =
                in_row_y >= metrics.row_height * 0.20 && in_row_y <= metrics.row_height * 0.80;
            let row = &levels[target_level].edit_items[hover_idx];
            let is_self = target_level == drag.source_level && row.uid == drag.uid;
            if row.is_submenu && !is_self {
                let parent_path = submenu_path_key(levels, target_level).unwrap_or_default();
                let cand_path = crate::config::join_menu_path(&parent_path, &row.key);
                if crate::config::can_move_item(drag_sub_path.as_deref(), &cand_path) {
                    if in_middle {
                        drop_into = Some((target_level, cand_path));
                    } else if target_level == drag.source_level {
                        // Entering near edge of a submenu: hold position instead of swapping early.
                        // Only swap past once the cursor crosses the far 20% edge.
                        let entering_near = (drag.current_idx < hover_idx
                            && in_row_y < metrics.row_height * 0.20)
                            || (drag.current_idx > hover_idx
                                && in_row_y > metrics.row_height * 0.80);
                        if entering_near {
                            block_submenu_swap = true;
                        }
                    }
                }
            }
        }
        drag.drop_into_submenu = drop_into;

        if target_level == drag.source_level {
            // Same-panel reorder (pause swaps while hovering/entering a submenu drop target).
            if drag.drop_into_submenu.is_none() && !block_submenu_swap && target_len >= 2 {
                let hover_idx = ((local_y / stride).floor() as isize)
                    .clamp(0, target_len as isize - 1) as usize;
                let max_y = edit_list_height(target_len, metrics) - metrics.row_height + 4.0;
                let drag_dy_logical = (sy - drag.start_screen.1) as f32 / panel_scale;
                let visual_y = (drag.origin_slot_y + drag_dy_logical).clamp(-4.0, max_y);
                let center_y = visual_y + metrics.row_height * 0.5;
                let mut desired_idx =
                    ((center_y / stride).floor() as isize).clamp(0, target_len as isize - 1)
                        as usize;
                // Don't swap across a submenu row while the cursor hasn't crossed past it yet.
                if desired_idx != drag.current_idx && desired_idx == hover_idx {
                    let hrow = &levels[target_level].edit_items[hover_idx];
                    if hrow.is_submenu && hrow.uid != drag.uid {
                        let in_row_y = local_y - hover_idx as f32 * stride;
                        let past_far = (drag.current_idx < hover_idx
                            && in_row_y > metrics.row_height * 0.80)
                            || (drag.current_idx > hover_idx
                                && in_row_y < metrics.row_height * 0.20);
                        if !past_far {
                            desired_idx = drag.current_idx;
                        }
                    }
                }
                if desired_idx != drag.current_idx {
                    let row = levels[target_level].edit_items.remove(drag.current_idx);
                    levels[target_level].edit_items.insert(desired_idx, row);
                    drag.current_idx = desired_idx;
                }
            }
            drag.insert_idx = drag.current_idx;
        } else {
            // Cross-panel drop insertion slot preview.
            drag.insert_idx = if local_y <= 0.0 {
                0
            } else {
                ((local_y / stride).round() as usize).min(target_len)
            };
        }
        cx.notify();
    }

    pub(super) fn end_drag_reorder(&mut self, cx: &mut Context<Self>) {
        self._drag_task = None;
        self._hold_drag_task = None;
        self._drag_open_task = None;
        self.drag_open_target = None;
        let Some(drag) = self.drag_state.take() else {
            return;
        };
        if !self.edit_mode {
            self.last_drag_end = Some(Instant::now());
        }
        set_grab_cursor_mode(if self.edit_mode && GRIP_HOVERED.load(Ordering::Acquire) {
            GRAB_CURSOR_OPEN
        } else {
            GRAB_CURSOR_DEFAULT
        });

        // Click (no drag) on a submenu row toggles that submenu open/closed in Edit Mode.
        if self.edit_mode && !drag.moved && drag.is_submenu {
            self.toggle_submenu_in_edit(drag.source_level, drag.uid, cx);
            return;
        }
        if !drag.moved {
            cx.notify();
            return;
        }

        let (src_parent, menu_context) = match &self.mode {
            SessionMode::Ready {
                levels,
                menu_context,
                ..
            } => (
                submenu_path_key(levels, drag.source_level).unwrap_or_default(),
                menu_context.clone(),
            ),
            _ => (String::new(), String::new()),
        };

        // Case 1: Dropped INTO a submenu row.
        if let Some((_lvl, target_sub_path)) = drag.drop_into_submenu {
            let moved_custom = drag.is_submenu
                && crate::config::move_custom_submenu(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &target_sub_path,
                );
            if !moved_custom {
                crate::config::record_item_move(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &target_sub_path,
                );
            }
            // Append inside target submenu order if it already has an explicit order.
            if let Some(ord) = self.profile.submenu_orders.get_mut(&target_sub_path) {
                ord.retain(|k| crate::config::normalize_item_key(k) != drag.key);
                ord.push(drag.key);
            }
            self.persist_profile(cx);
            self.rebuild_levels_from_raw(cx);
            return;
        }

        // Case 2: Dropped onto a DIFFERENT open panel.
        if drag.target_level != drag.source_level {
            let edit_mode = self.edit_mode;
            let (dest_path, mut dest_keys, drag_sub_path) = match &self.mode {
                SessionMode::Ready { levels, .. } => {
                    let Some(target) = levels.get(drag.target_level) else {
                        cx.notify();
                        return;
                    };
                    let p = submenu_path_key(levels, drag.target_level).unwrap_or_default();
                    let sub_p = drag
                        .is_submenu
                        .then(|| crate::config::join_menu_path(&src_parent, &drag.key));
                    let keys: Vec<String> = if edit_mode {
                        target
                            .edit_items
                            .iter()
                            .map(|r| r.key.clone())
                            .filter(|k| k != &drag.key)
                            .collect()
                    } else {
                        target
                            .items
                            .iter()
                            .filter_map(entry_label)
                            .map(crate::config::normalize_item_key)
                            .filter(|k| k != &drag.key)
                            .collect()
                    };
                    (p, keys, sub_p)
                }
                _ => return,
            };
            if !crate::config::can_move_item(drag_sub_path.as_deref(), &dest_path) {
                cx.notify();
                return;
            }
            let ins = drag.insert_idx.min(dest_keys.len());
            dest_keys.insert(ins, drag.key.clone());
            let moved_custom = drag.is_submenu
                && crate::config::move_custom_submenu(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &dest_path,
                );
            if !moved_custom {
                crate::config::record_item_move(
                    &mut self.profile,
                    &src_parent,
                    &drag.key,
                    &dest_path,
                );
            }
            if dest_path.is_empty() {
                self.profile.save_root_order(&menu_context, &dest_keys);
            } else {
                let existing = self
                    .profile
                    .submenu_orders
                    .get(&dest_path)
                    .map_or(&[] as &[String], Vec::as_slice);
                let merged = crate::config::merge_item_order(existing, &dest_keys);
                self.profile.submenu_orders.insert(dest_path, merged);
            }
            self.persist_profile(cx);
            self.rebuild_levels_from_raw(cx);
            return;
        }

        // Case 3: Reordered within the same panel.
        let edit_mode = self.edit_mode;
        if edit_mode {
            self.last_released = Some((drag.source_level, drag.uid, Instant::now()));
        }
        let (sub_key, mut menu_keys) = match &self.mode {
            SessionMode::Ready { levels, .. } => {
                let Some(panel) = levels.get(drag.source_level) else {
                    cx.notify();
                    return;
                };
                let keys = if edit_mode {
                    panel.edit_items.iter().map(|r| r.key.clone()).collect()
                } else {
                    panel
                        .items
                        .iter()
                        .filter_map(entry_label)
                        .map(crate::config::normalize_item_key)
                        .collect()
                };
                (submenu_path_key(levels, drag.source_level), keys)
            }
            _ => return,
        };
        if !edit_mode && !apply_insert_move(&mut menu_keys, drag.current_idx, drag.insert_idx) {
            cx.notify();
            return;
        }
        match sub_key {
            None => {
                self.profile.save_root_order(&menu_context, &menu_keys);
            }
            Some(key) => {
                let existing = self
                    .profile
                    .submenu_orders
                    .get(&key)
                    .map_or(&[] as &[String], Vec::as_slice);
                let merged = crate::config::merge_item_order(existing, &menu_keys);
                self.profile.submenu_orders.insert(key, merged);
            }
        }
        self.persist_profile(cx);
        self.rebuild_levels_from_raw(cx);
    }

}

pub struct EditPillView {
    pub(super) hwnd_raw: isize,
    pub(super) coordinator: Entity<PopupCoordinator>,
}

impl Render for EditPillView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let is_dark = theme.is_dark();
        let hero = crate::heroui::HeroTokens::for_theme(theme);
        let (
            menu_theme,
            menu_opacity,
            adapt_accent,
            accent_palette,
            rtl,
            font_family,
            icon_pack,
            solar_icon_style,
            solar_duotone_color,
            solar_duotone_custom_color,
        ) = {
            let coord = self.coordinator.read(cx);
            (
                coord.menu_theme,
                coord.menu_opacity,
                coord.adapt_accent,
                coord.accent_palette,
                coord.rtl,
                coord.font_family.clone(),
                coord.icon_pack,
                coord.solar_icon_style,
                coord.solar_duotone_color,
                coord.solar_duotone_custom_color,
            )
        };
        let solar_secondary_color = crate::icons::resolve_solar_duotone_secondary(
            solar_duotone_color,
            solar_duotone_custom_color,
            accent_palette,
            is_dark,
            theme.primary,
        );
        let palettes = ResolvedThemePalettes {
            m3: M3ExpressivePalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
            bento: BentoGridPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
            calm: MinimalistPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
            term: TerminalMonoPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity),
        };
        let palette = MenuPalette::resolve(menu_theme, is_dark, theme.foreground, &hero, &palettes);
        let s = crate::i18n::active_language().strings();
        let pill_bg = match menu_theme {
            crate::config::MenuTheme::BentoGrid => palettes.bento.card,
            crate::config::MenuTheme::Material3Expressive => palettes.m3.surface_high,
            crate::config::MenuTheme::Minimalist => palettes.calm.surface,
            crate::config::MenuTheme::TerminalMono => palettes.term.surface,
            _ if is_dark => hero.overlay,
            _ => theme.popover,
        };
        let shadow = edit_pill_shadow(is_dark);
        let hover_bg = palette.hover_bg;
        let check_fg = palette.check_fg;
        let fg = palette.fg;
        let secondary_fg = palette.secondary_fg;
        let radius = if menu_theme == crate::config::MenuTheme::TerminalMono {
            px(0.)
        } else {
            px(9999.)
        };

        let pill = h_flex()
            .id("edit-ctrl-pill")
            .w_full()
            .h(px(EDIT_PILL_H))
            .px(px(10.))
            .gap(px(5.))
            .items_center()
            .justify_center()
            .rounded(radius)
            .bg(pill_bg.opacity(0.97))
            .border_1()
            .border_color(check_fg.opacity(if is_dark { 0.45 } else { 0.32 }))
            .shadow(shadow)
            .text_size(px(11.))
            .font_semibold()
            .text_color(fg)
            .cursor_pointer()
            .when(rtl, |this| this.flex_row_reverse())
            .hover(move |st| st.bg(hover_bg))
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.coordinator.update(cx, |coord, cx| {
                    coord.toggle_edit_mode(cx);
                });
            }))
            .child(crate::icons::render_menu_icon(
                crate::icons::MenuIconKind::Pencil,
                icon_pack,
                solar_icon_style,
                px(11.5),
                check_fg,
                solar_secondary_color,
                cx,
            ))
            .child(s.edit_pill_label)
            .child(
                div()
                    .text_size(px(10.))
                    .font_medium()
                    .text_color(secondary_fg)
                    .child("Ctrl+E"),
            );

        div()
            .size_full()
            .p(px(EDIT_PILL_PAD))
            .font_family(font_family)
            .bg(transparent_black())
            .on_modifiers_changed(cx.listener(|this, event: &ModifiersChangedEvent, _, cx| {
                let ctrl = event.modifiers.control && !event.modifiers.alt && !event.modifiers.platform;
                this.coordinator.update(cx, |coord, cx| {
                    coord.set_ctrl_held(ctrl, cx);
                });
            }))
            .child(pill)
    }
}

