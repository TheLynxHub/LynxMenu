use super::*;

pub struct PopupCoordinator {
    pub(in crate::popup_menu) panels: [Option<PanelSlot>; MAX_LEVELS],
    pub(super) edit_pill: Option<(WindowHandle<EditPillView>, isize)>,
    pub(in crate::popup_menu) mode: SessionMode,
    pub(super) reply: Option<mpsc::SyncSender<u32>>,
    pub(super) owner_hwnd: isize,
    pub(super) next_version: u64,
    pub(super) icon_cache: HashMap<u64, Arc<RenderImage>>,
    pub(super) backdrop: Option<crate::liquid_glass::ScreenBackdrop>,
    pub(super) adapt_accent: bool,
    pub(super) adapt_accent_custom_color: Option<[u8; 3]>,
    pub(super) menu_theme: crate::config::MenuTheme,
    pub(super) menu_opacity: u8,
    pub(super) compact: bool,
    pub(super) quick_bar_icon_only: bool,
    pub(super) rtl: bool,
    pub(super) font_family: SharedString,
    pub(super) hotkey_hint_style: crate::config::HotkeyHintStyle,
    pub(super) menu_animation: crate::config::MenuAnimation,
    pub(super) animation_speed: crate::config::AnimationSpeed,
    pub(super) icon_pack: crate::config::IconPack,
    pub(super) solar_icon_style: crate::config::SolarIconStyle,
    pub(super) solar_duotone_color: crate::config::SolarDuotoneColor,
    pub(super) solar_duotone_custom_color: [u8; 3],
    pub(super) open_seqs: [u64; MAX_LEVELS],
    pub(super) accent_palette: Option<crate::registry::WindowsAccentPalette>,
    pub(super) profile: crate::config::MenuProfile,
    pub(super) edit_button_mode: crate::config::EditButtonMode,
    pub(super) ready_update_version: Option<String>,
    pub(super) on_install_update: Option<Rc<dyn Fn(&mut App)>>,
    pub(super) on_profile_changed: Option<Rc<dyn Fn(crate::config::MenuProfile, &mut App)>>,
    pub(super) on_fill_submenu: Option<Rc<dyn Fn(u64, String, &mut App)>>,
    pub(super) lazy_submenus: std::collections::HashSet<String>,
    pub(super) lazy_requested: std::collections::HashSet<String>,
    pub(super) edit_mode: bool,
    pub(super) ctrl_held: bool,
    pub(super) creating_submenu: bool,
    pub(super) renaming_item: Option<(usize, u64, String)>,
    pub(in crate::popup_menu) drag_state: Option<DragReorderState>,
    pub(super) last_released: Option<(usize, u64, Instant)>,
    pub(super) last_drag_end: Option<Instant>,
    pub(super) _drag_task: Option<Task<()>>,
    pub(super) _hold_drag_task: Option<Task<()>>,
    pub(super) _drag_open_task: Option<Task<()>>,
    pub(super) drag_open_target: Option<(usize, usize)>,
    pub(super) _hover_task: Option<Task<()>>,
    pub(super) _blur_task: Option<Task<()>>,
}

impl Drop for PopupCoordinator {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }
}

impl PopupCoordinator {
    pub(super) fn new() -> Self {
        Self {
            panels: std::array::from_fn(|_| None),
            edit_pill: None,
            mode: SessionMode::Hidden,
            reply: None,
            owner_hwnd: 0,
            next_version: 1,
            icon_cache: HashMap::new(),
            backdrop: None,
            adapt_accent: false,
            adapt_accent_custom_color: None,
            menu_theme: crate::config::MenuTheme::Windows11,
            menu_opacity: 65,
            compact: false,
            quick_bar_icon_only: false,
            rtl: false,
            font_family: "Segoe UI Variable".into(),
            hotkey_hint_style: crate::config::HotkeyHintStyle::Underline,
            menu_animation: crate::config::MenuAnimation::None,
            animation_speed: crate::config::AnimationSpeed::Snappy,
            icon_pack: crate::config::IconPack::Solar,
            solar_icon_style: crate::config::SolarIconStyle::LineDuotone,
            solar_duotone_color: crate::config::SolarDuotoneColor::CurrentColor,
            solar_duotone_custom_color: crate::ui_tweaks::LYNX_BLUE_RGB,
            open_seqs: [0; MAX_LEVELS],
            accent_palette: None,
            profile: crate::config::MenuProfile::default(),
            edit_button_mode: crate::config::EditButtonMode::HoldCtrl,
            ready_update_version: None,
            on_install_update: None,
            on_profile_changed: None,
            on_fill_submenu: None,
            lazy_submenus: std::collections::HashSet::new(),
            lazy_requested: std::collections::HashSet::new(),
            edit_mode: false,
            ctrl_held: false,
            creating_submenu: false,
            renaming_item: None,
            drag_state: None,
            last_released: None,
            last_drag_end: None,
            _drag_task: None,
            _hold_drag_task: None,
            _drag_open_task: None,
            drag_open_target: None,
            _hover_task: None,
            _blur_task: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn register_panel(
        &mut self,
        level: usize,
        handle: WindowHandle<MenuPanelView>,
        hwnd_raw: isize,
        scroll: Option<ScrollHandle>,
        win_gen: Arc<AtomicU64>,
        rendered_version: Arc<AtomicU64>,
        pending_uncloak: Arc<AtomicU64>,
        pending_activate: Arc<AtomicBool>,
    ) {
        if level < MAX_LEVELS {
            self.panels[level] = Some(PanelSlot {
                handle,
                hwnd_raw,
                win_gen,
                rendered_version,
                pending_uncloak,
                pending_activate,
                scroll,
            });
        }
    }

    pub(super) fn next_panel_version(&mut self) -> u64 {
        let v = self.next_version;
        self.next_version = self.next_version.wrapping_add(1).max(1);
        v
    }

    pub(super) fn is_level_visible(&self, level: usize) -> bool {
        match &self.mode {
            SessionMode::Hidden => false,
            SessionMode::Ready { levels, .. } => level < levels.len(),
        }
    }

    pub(super) fn levels_scale(&self, level: usize) -> Option<f32> {
        match &self.mode {
            SessionMode::Ready { levels, .. } => levels.get(level).map(|l| l.scale),
            _ => None,
        }
    }

    pub(super) fn panel_version(&self, level: usize) -> u64 {
        match &self.mode {
            SessionMode::Ready { levels, .. } => levels.get(level).map_or(0, |l| l.version),
            _ => 0,
        }
    }

    pub(super) fn is_own_hwnd(&self, hwnd_raw: isize) -> bool {
        if hwnd_raw == 0 {
            return false;
        }
        if self
            .edit_pill
            .as_ref()
            .is_some_and(|(_, h)| *h == hwnd_raw)
        {
            return true;
        }
        self.panels
            .iter()
            .flatten()
            .any(|slot| slot.hwnd_raw == hwnd_raw)
    }

    pub(super) fn sync_edit_pill(&self, cx: &Context<Self>) {
        let Some((_, hwnd_raw)) = self.edit_pill.as_ref() else {
            return;
        };
        let hwnd_raw = *hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let target = if self.edit_button_mode == crate::config::EditButtonMode::HoldCtrl
            && !self.edit_mode
            && self.ctrl_held
            && let SessionMode::Ready { flip, levels, .. } = &self.mode
            && let Some(root) = levels.first()
            && can_open_edit_mode(&root.raw_items, &root.raw_top_actions, &self.profile)
        {
            let s = crate::i18n::active_language().strings();
            let pill_w = edit_pill_width(s.edit_pill_label);
            Some(place_edit_pill_rect(
                root.rect,
                root.scale,
                root.work,
                self.rtl,
                flip.flip_y,
                pill_w,
            ))
        } else {
            None
        };
        cx.foreground_executor()
            .spawn(async move {
                let hwnd = HWND(hwnd_raw as *mut _);
                match target {
                    Some((x, y, w, h)) => {
                        let (nc_w, nc_h) = nc_frame_size(hwnd);
                        unsafe {
                            let _ = SetWindowPos(
                                hwnd,
                                Some(HWND_TOPMOST),
                                x,
                                y,
                                w + nc_w,
                                h + nc_h,
                                SWP_NOACTIVATE | SWP_SHOWWINDOW,
                            );
                        }
                    }
                    None => unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    },
                }
            })
            .detach();
    }

    pub(super) fn cancel_pending_reply(&mut self) {
        if let SessionMode::Ready { seq, .. } = &self.mode {
            crate::shell_menu::cancel_folder_size_scan(*seq);
        }
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(0);
        }
    }

    pub(super) fn show_menu(
        &mut self,
        seq: u64,
        menu_context: String,
        req: MenuRequest,
        classic_items: Option<Vec<MenuEntry>>,
        reply: mpsc::SyncSender<u32>,
        cx: &mut Context<Self>,
    ) -> Option<WindowHandle<MenuPanelView>> {
        self.cancel_pending_reply();
        self._hover_task = None;
        self._blur_task = None;
        self.hide_panels_from(1, cx);

        // Refresh Windows accent palette on each menu open when adaptation is enabled
        // (covers slideshow wallpaper auto-accent changes automatically).
        if self.adapt_accent
            || self.solar_duotone_color == crate::config::SolarDuotoneColor::Accent
        {
            self.accent_palette = effective_accent_palette(self.adapt_accent_custom_color);
        }

        let preserve_focus = req.preserve_focus;
        NO_ACTIVATE_POPUP.store(preserve_focus, Ordering::Release);
        crate::taskbar_menu::set_global_dismiss(preserve_focus);
        let (anchor_x, anchor_y) = (req.x, req.y);

        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let (mut work, full, scale) = monitor_bounds_and_scale(anchor_x, anchor_y);
        // Allow menus anchored inside the taskbar (e.g. tray icon right-click) to place their
        // bottom edge at the cursor instead of clamping up to the taskbar's top edge.
        if anchor_y > work.bottom && (req.tpm_align & TPM_ALIGN_BOTTOM) != 0 {
            work.bottom = full.bottom;
        }
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let raw_top_actions = req.top_actions;
        let top_actions = visible_top_actions(&raw_top_actions, &self.profile, false);
        let raw_items = req.items;
        let ordered_items = crate::config::apply_menu_layout_for_context(
            raw_items.clone(),
            &self.profile,
            &menu_context,
            false,
        );
        let ready_ver = self
            .ready_update_version
            .as_deref()
            .filter(|_| menu_context != "lynx_tray");
        let logical_width = estimate_width(
            &top_actions,
            &ordered_items,
            true,
            show_keycaps,
            self.menu_theme,
            false,
            self.quick_bar_icon_only,
            &self.profile.item_renames,
        )
        .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0));
        let logical_height = estimate_height_for_mode(
            &top_actions,
            &ordered_items,
            max_menu_height(work, scale),
            metrics,
            self.edit_button_mode == crate::config::EditButtonMode::Always
                && can_open_edit_mode(&raw_items, &raw_top_actions, &self.profile),
            ready_ver.is_some(),
            false,
            false,
            self.compact,
        );

        let width_px = (logical_width * scale).ceil() as i32;
        let height_px = (logical_height * scale).ceil() as i32;
        let (x, y, flip) = place_rect(anchor_x, anchor_y, width_px, height_px, work, req.tpm_align, None);
        if let Some(style) = crate::liquid_glass::GlassStyle::from_menu_theme(self.menu_theme) {
            let needs_capture = self.backdrop.as_ref().is_none_or(|b| {
                !b.covers_panel((x, y, width_px, height_px), style, scale, full)
            });
            if needs_capture {
                // Hide root panel synchronously before capturing if a previous menu was still visible.
                if let Some(slot) = self.panels.first().and_then(|s| s.as_ref())
                    && slot.hwnd_raw != 0
                {
                    let hwnd = HWND(slot.hwnd_raw as *mut _);
                    if unsafe { IsWindowVisible(hwnd).as_bool() } {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                }
                self.backdrop = crate::liquid_glass::ScreenBackdrop::capture_for_panel(
                    (x, y, width_px, height_px),
                    style,
                    scale,
                    full,
                    true,
                );
            }
        }
        let version = self.next_panel_version();
        self.open_seqs[0] = self.open_seqs[0].wrapping_add(1).max(1);
        let top_images = build_top_images(&mut self.icon_cache, &top_actions, cx);
        let images = build_level_images(&mut self.icon_cache, &ordered_items, cx);

        self.lazy_submenus.clear();
        self.lazy_requested.clear();
        if let Some(norm) = crate::shell_menu::folder_size_lazy_label_in(&raw_items) {
            self.lazy_submenus.insert(norm);
        }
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
        GRIP_HOVERED.store(false, Ordering::Release);
        set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
        self.sync_edit_pill(cx);
        self.reply = Some(reply);
        self.owner_hwnd = req.owner_hwnd;
        crate::taskbar_menu::set_popup_open(true);
        self.mode = SessionMode::Ready {
            seq,
            menu_context,
            anchor: (anchor_x, anchor_y),
            flip,
            levels: vec![OpenLevel {
                parent_row: None,
                submenu_label: None,
                raw_top_actions,
                top_actions,
                top_images,
                raw_items,
                items: ordered_items,
                edit_items: Vec::new(),
                images,
                backdrop: self.backdrop.clone(),
                highlighted: None,
                rect: (x, y, width_px, height_px),
                scale,
                work,
                version,
            }],
            classic_items,
            active_level: 0,
            opened_at: Instant::now(),
            was_active: false,
        };
        cx.notify();

        self.queue_show_panel(0, x, y, width_px, height_px, scale, !preserve_focus, cx);
        self.panels[0].as_ref().map(|slot| slot.handle)
    }

    pub(super) fn apply_shell_update(
        &mut self,
        seq: u64,
        top_actions: Vec<TopAction>,
        items: Vec<MenuEntry>,
        classic_items: Vec<MenuEntry>,
        lazy_submenus: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let local_lazy_norm = crate::shell_menu::folder_size_lazy_label_in(&items);
        let local_lazy_requested = local_lazy_norm
            .as_deref()
            .is_some_and(|n| self.lazy_requested.contains(n));
        let local_lazy_children = if local_lazy_requested
            && let Some(norm) = local_lazy_norm.as_deref()
            && let SessionMode::Ready {
                seq: current_seq,
                levels,
                ..
            } = &self.mode
            && *current_seq == seq
            && let Some(root) = levels.first()
        {
            find_submenu_children_with_path(&root.raw_items, "", norm)
                .map(|(_, c)| c.to_vec())
                .filter(|c| !is_placeholder_only(c))
        } else {
            None
        };
        self.lazy_submenus = lazy_submenus.into_iter().collect();
        self.lazy_requested.clear();
        if let Some(norm) = local_lazy_norm.clone() {
            if local_lazy_requested {
                self.lazy_requested.insert(norm);
            } else {
                self.lazy_submenus.insert(norm);
            }
        }
        let next_ver_child = self.next_panel_version();
        let scroll_y = self.panel_scroll_y(0);
        let mut reposition_level0: Option<(i32, i32, i32, i32, f32)> = None;
        let mut reposition_level1: Option<(i32, i32, i32, i32, f32)> = None;
        let mut hide_from: Option<usize> = None;

        let metrics = MenuMetrics::for_style(self.compact, self.menu_theme)
            .with_quick_bar_icon_only(self.compact, self.quick_bar_icon_only);
        let menu_theme = self.menu_theme;
        let compact = self.compact;
        let quick_bar_icon_only = self.quick_bar_icon_only;
        let edit_button_mode = self.edit_button_mode;
        let edit_mode = self.edit_mode;
        let creating_submenu = self.creating_submenu;
        let is_dragging = self.drag_state.is_some();
        let ready_update_version = self.ready_update_version.clone();
        let show_keycaps = self.hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let profile = self.profile.clone();
        let raw_top_actions = top_actions;
        let top_actions = visible_top_actions(&raw_top_actions, &profile, edit_mode);
        let mut raw_items = items;
        if let (Some(norm), Some(children)) = (local_lazy_norm.as_deref(), local_lazy_children.as_deref()) {
            replace_placeholder_submenu_children(&mut raw_items, norm, children);
        }
        // Preserve already-resolved inline Folder size rows when shell hydration arrives.
        if let SessionMode::Ready {
            seq: current_seq,
            levels,
            ..
        } = &self.mode
            && *current_seq == seq
            && let Some(root) = levels.first()
        {
            for existing in &root.raw_items {
                if let MenuEntry::Item {
                    id,
                    disabled: false,
                    ..
                } = existing
                    && (crate::shell_menu::CMD_FOLDER_SIZE_BYTES
                        ..=crate::shell_menu::CMD_FOLDER_SIZE_ITEMS)
                        .contains(id)
                {
                    for incoming in &mut raw_items {
                        if let MenuEntry::Item { id: inc_id, .. } = incoming
                            && *inc_id == *id
                        {
                            *incoming = existing.clone();
                        }
                    }
                }
            }
        }
        // `--shell-host` skips scanning ShellNew (`is_host() == true`), so keep cached
        // file types visible inside `New ›` while Explorer's native submenu loads lazily.
        if self.lazy_submenus.contains("new") {
            let direct_new = crate::shell_new::cached_or_refresh();
            if !direct_new.types.is_empty() {
                let mut children = crate::shell_new::build_submenu_children(&direct_new);
                crate::shell_menu::append_quick_new_templates_if_enabled(&mut children);
                for entry in &mut raw_items {
                    if let MenuEntry::Submenu { label, children: existing, .. } = entry
                        && crate::shell_menu::normalize_label(label) == "new"
                        && existing.len() <= 2
                    {
                        *existing = children.clone();
                    }
                }
            }
        }
        let menu_context = match &self.mode {
            SessionMode::Ready { menu_context, .. } => menu_context.clone(),
            _ => String::new(),
        };
        let auto_fill_lazy = match &self.mode {
            SessionMode::Ready {
                seq: current_seq,
                levels,
                ..
            } if *current_seq == seq => levels
                .first()
                .map(|r| {
                    hydrate_lazy_submenus_for_moves(
                        &mut raw_items,
                        &r.raw_items,
                        &self.lazy_submenus,
                        &profile.item_moves,
                    )
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let items = crate::config::apply_menu_layout_for_context(
            raw_items.clone(),
            &profile,
            &menu_context,
            edit_mode,
        );
        let mut rebuilt_edit_items: Option<Vec<EditRow>> = None;
        let mut rebuilt_l1_edit_items: Option<Vec<EditRow>> = None;
        {
            let Self {
                mode,
                icon_cache,
                ..
            } = self;
            let SessionMode::Ready {
                seq: current_seq,
                anchor,
                flip,
                levels,
                classic_items: stored_classic,
                active_level,
                ..
            } = mode
            else {
                return;
            };
            if *current_seq != seq {
                return;
            }

            if !classic_items.is_empty() {
                *stored_classic = Some(classic_items);
            }

            let Some(root) = levels.first_mut() else {
                return;
            };

            root.raw_top_actions = raw_top_actions;
            root.raw_items = raw_items;
            if is_dragging {
                return;
            }

            let prev_highlight_label = root
                .highlighted
                .and_then(|i| root.items.get(i))
                .and_then(entry_label)
                .map(str::to_owned);

            let ready_ver = ready_update_version
                .as_deref()
                .filter(|_| !edit_mode && menu_context != "lynx_tray");
            let new_w = (estimate_width(
                &top_actions,
                &items,
                true,
                show_keycaps,
                menu_theme,
                edit_mode,
                quick_bar_icon_only,
                &profile.item_renames,
            )
            .max(ready_ver.map(update_footer_min_width).unwrap_or(0.0))
                * root.scale)
                .ceil() as i32;
            let new_h = (estimate_height_for_mode(
                &top_actions,
                &items,
                max_menu_height(root.work, root.scale),
                metrics,
                edit_mode
                    || (edit_button_mode == crate::config::EditButtonMode::Always
                        && can_open_edit_mode(&root.raw_items, &root.raw_top_actions, &profile)),
                ready_ver.is_some(),
                edit_mode,
                creating_submenu,
                compact,
            ) * root.scale)
                .ceil() as i32;
            let (rx, ry, _) =
                place_rect(anchor.0, anchor.1, new_w, new_h, root.work, 0, Some(*flip));
            let new_rect = (rx, ry, new_w, new_h);
            if new_rect != root.rect {
                root.rect = new_rect;
                reposition_level0 = Some((rx, ry, new_w, new_h, root.scale));
            }

            root.top_images = build_top_images(icon_cache, &top_actions, cx);
            root.top_actions = top_actions;
            root.images = build_level_images(icon_cache, &items, cx);
            if edit_mode {
                rebuilt_edit_items = Some(build_edit_rows(&items, &root.images, &profile));
            }
            root.items = items;
            root.highlighted = prev_highlight_label.and_then(|lbl| {
                root.items
                    .iter()
                    .position(|e| entry_label(e) == Some(lbl.as_str()))
            });

            // If a level-1 submenu was already hovered open while loading, refresh it in-place.
            if levels.len() > 1
                && let Some(open_lbl) = levels[1].submenu_label.clone()
            {
                let found = levels[0].items.iter().enumerate().find_map(|(i, e)| {
                    if let MenuEntry::Submenu {
                        label, children, ..
                    } = e
                        && label == &open_lbl
                    {
                        Some((i, children.clone()))
                    } else {
                        None
                    }
                });

                match found {
                    Some((new_parent_row, children)) if edit_mode || !children.is_empty() => {
                        if levels.len() > 2 {
                            levels.truncate(2);
                            *active_level = (*active_level).min(1);
                            hide_from = Some(2);
                        }
                        let parent_rect = levels[0].rect;
                        let parent_scale = levels[0].scale;
                        let parent_work = levels[0].work;
                        let row_y = (row_logical_y(
                            &levels[0].top_actions,
                            &levels[0].items,
                            new_parent_row,
                            metrics,
                            flip.flip_y,
                        ) + scroll_y)
                            .max(0.0);
                        let row_top_px = parent_rect.1 + (row_y * parent_scale).round() as i32;
                        let child_w = (estimate_width(
                            &[],
                            &children,
                            false,
                            show_keycaps,
                            menu_theme,
                            edit_mode,
                            quick_bar_icon_only,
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
                            compact,
                        ) * parent_scale)
                            .ceil() as i32;
                        let overlap_px =
                            (metrics.submenu_overlap * parent_scale).round() as i32;
                        let pad_top_px = (metrics.menu_pad_y * parent_scale).round() as i32;
                        let (cx_pos, cy_pos) = place_submenu_rect(
                            parent_rect,
                            row_top_px,
                            child_w,
                            child_h,
                            overlap_px,
                            pad_top_px,
                            parent_work,
                            self.rtl,
                        );
                        levels[1].parent_row = Some(new_parent_row);
                        let children_changed = levels[1].items != children;
                        if children_changed {
                            levels[1].images = build_level_images(icon_cache, &children, cx);
                            if edit_mode {
                                rebuilt_l1_edit_items =
                                    Some(build_edit_rows(&children, &levels[1].images, &profile));
                            }
                            levels[1].items = children;
                            levels[1].highlighted = None;
                            levels[1].version = next_ver_child;
                        }
                        let new_child_rect = (cx_pos, cy_pos, child_w, child_h);
                        if new_child_rect != levels[1].rect {
                            levels[1].rect = new_child_rect;
                            reposition_level1 =
                                Some((cx_pos, cy_pos, child_w, child_h, parent_scale));
                        }
                    }
                    _ => {
                        levels.truncate(1);
                        *active_level = 0;
                        hide_from = Some(1);
                    }
                }
            }
        }

        if let SessionMode::Ready { levels, .. } = &mut self.mode {
            if let Some(rows) = rebuilt_edit_items
                && let Some(root) = levels.get_mut(0)
            {
                root.edit_items = rows;
            }
            if let Some(rows) = rebuilt_l1_edit_items
                && let Some(l1) = levels.get_mut(1)
            {
                l1.edit_items = rows;
            }
        }
        if let Some(from) = hide_from {
            self.hide_panels_from(from, cx);
        }
        if let Some((x, y, w, h, s)) = reposition_level0 {
            let reactivate = self.ensure_backdrop_covers(0, (x, y, w, h), s);
            self.queue_show_panel(0, x, y, w, h, s, reactivate, cx);
        }
        if let Some((x, y, w, h, s)) = reposition_level1 {
            let reactivate = self.ensure_backdrop_covers(1, (x, y, w, h), s);
            self.queue_show_panel(1, x, y, w, h, s, reactivate, cx);
        }
        for norm in auto_fill_lazy {
            if self.lazy_requested.insert(norm.clone())
                && let Some(cb) = self.on_fill_submenu.clone()
            {
                cb(seq, norm, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn close_levels_from(&mut self, from_level: usize, cx: &mut Context<Self>) {
        if let SessionMode::Ready {
            levels,
            active_level,
            ..
        } = &mut self.mode
        {
            if levels.len() <= from_level {
                return;
            }
            levels.truncate(from_level);
            if !levels.is_empty() {
                *active_level = (*active_level).min(levels.len() - 1);
            }
        } else {
            return;
        }
        if self.drag_state.as_ref().is_some_and(|d| d.source_level >= from_level) {
            self.drag_state = None;
            self._drag_task = None;
            self._hold_drag_task = None;
            self._drag_open_task = None;
            self.drag_open_target = None;
        }
        if self.renaming_item.as_ref().is_some_and(|(lvl, _, _)| *lvl >= from_level) {
            self.renaming_item = None;
        }
        self.hide_panels_from(from_level, cx);
        cx.notify();
    }

    pub(super) fn finish(&mut self, id: u32, cx: &mut Context<Self>) {
        let reply = self.reply.take();
        self._hover_task = None;
        self._blur_task = None;
        self.backdrop = None;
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
        GRIP_HOVERED.store(false, Ordering::Release);
        set_grab_cursor_mode(GRAB_CURSOR_DEFAULT);
        let owner_hwnd_raw = std::mem::take(&mut self.owner_hwnd);
        let was_activating = !NO_ACTIVATE_POPUP.swap(false, Ordering::AcqRel);
        let is_internal_ui = matches!(
            id,
            CMD_CHANGE_EXT | CMD_GOTO_ADD_CURRENT | CMD_GOTO_PIN_TOGGLE | CMD_GOTO_MANAGE
        );
        let grant_foreground = id != 0 && was_activating;
        let restore_owner = grant_foreground && !is_internal_ui && owner_hwnd_raw != 0;
        crate::taskbar_menu::set_global_dismiss(false);
        self.mode = SessionMode::Hidden;
        crate::taskbar_menu::set_popup_open(false);
        cx.notify();

        let edit_pill_hwnd = self
            .edit_pill
            .as_ref()
            .map(|(_, hwnd_raw)| *hwnd_raw)
            .filter(|&hwnd_raw| hwnd_raw != 0);
        let panels: Vec<(
            isize,
            WindowHandle<MenuPanelView>,
            Arc<AtomicU64>,
            Arc<AtomicU64>,
            u64,
        )> = self
            .panels
            .iter()
            .flatten()
            .filter(|slot| slot.hwnd_raw != 0)
            .map(|slot| {
                crate::liquid_glass::clear_panel_glass_layer(slot.hwnd_raw);
                let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
                slot.pending_uncloak.store(0, Ordering::Release);
                (
                    slot.hwnd_raw,
                    slot.handle,
                    Arc::clone(&slot.win_gen),
                    Arc::clone(&slot.pending_uncloak),
                    generation,
                )
            })
            .collect();

        // Hide all popup windows BEFORE firing `reply` so Explorer regains foreground focus
        // cleanly without our hiding popup cancelling inline rename or stealing activation.
        struct ReplyOnDrop(Option<(mpsc::SyncSender<u32>, u32)>);
        impl Drop for ReplyOnDrop {
            fn drop(&mut self) {
                if let Some((tx, id)) = self.0.take() {
                    let _ = tx.send(id);
                }
            }
        }
        let guard = ReplyOnDrop(reply.map(|tx| (tx, id)));

        cx.spawn(async move |_, cx| {
            if grant_foreground {
                // Hand foreground permission back before hiding so dialogs opened by Explorer or
                // `--shell-host` (e.g. Empty Recycle Bin confirmation) come to the front instead of
                // flashing behind another open window.
                unsafe {
                    let _ = AllowSetForegroundWindow(ASFW_ANY);
                }
                if restore_owner {
                    let owner = HWND(owner_hwnd_raw as *mut _);
                    let root = unsafe { GetAncestor(owner, GA_ROOT) };
                    let target = if root.is_invalid() { owner } else { root };
                    if unsafe { IsWindow(Some(target)) }.as_bool() {
                        unsafe {
                            let _ = SetForegroundWindow(target);
                        }
                    }
                }
            }
            if let Some(hwnd_raw) = edit_pill_hwnd {
                unsafe {
                    let _ = ShowWindow(HWND(hwnd_raw as *mut _), SW_HIDE);
                }
            }
            for (hwnd_raw, handle, win_gen, pending_uncloak, generation) in panels {
                if win_gen.load(Ordering::Acquire) == generation {
                    pending_uncloak.store(0, Ordering::Release);
                    let hwnd = HWND(hwnd_raw as *mut _);
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    set_cloaked(hwnd, false);
                    let _ = handle.update(cx, |_, window, cx| {
                        clear_window_hover(window, cx);
                    });
                }
            }
            drop(guard);
        })
        .detach();
    }

    /// Ensures the optical glass backdrop for `level` covers `rect`; hides that panel briefly
    /// before re-capturing only if a resize/flip escaped the initial capture headroom.
    /// Returns `true` if the hidden panel was foreground and must be reactivated on re-show.
    pub(super) fn ensure_backdrop_covers(
        &mut self,
        level: usize,
        rect: (i32, i32, i32, i32),
        scale: f32,
    ) -> bool {
        let Some(style) = crate::liquid_glass::GlassStyle::from_menu_theme(self.menu_theme) else {
            return false;
        };
        let (_, full, _) = monitor_bounds_and_scale(rect.0, rect.1);
        let existing = match &self.mode {
            SessionMode::Ready { levels, .. } => levels
                .get(level)
                .and_then(|lvl| lvl.backdrop.as_ref())
                .or(if level == 0 {
                    self.backdrop.as_ref()
                } else {
                    None
                }),
            SessionMode::Hidden => None,
        };
        if existing.is_some_and(|b| b.covers_panel(rect, style, scale, full)) {
            return false;
        }
        let mut reactivate = false;
        if let Some(slot) = self.panels.get(level).and_then(|s| s.as_ref())
            && slot.hwnd_raw != 0
        {
            let hwnd = HWND(slot.hwnd_raw as *mut _);
            if unsafe { IsWindowVisible(hwnd).as_bool() } {
                let fg = unsafe { GetForegroundWindow() }.0 as isize;
                reactivate = fg == slot.hwnd_raw && !NO_ACTIVATE_POPUP.load(Ordering::Acquire);
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
        if reactivate {
            self._blur_task = None;
        }
        let Some(fresh) = crate::liquid_glass::ScreenBackdrop::capture_for_panel(
            rect,
            style,
            scale,
            full,
            level == 0,
        ) else {
            return reactivate;
        };
        if level == 0 {
            self.backdrop = Some(fresh.clone());
        }
        if let SessionMode::Ready { levels, .. } = &mut self.mode
            && let Some(lvl) = levels.get_mut(level)
        {
            lvl.backdrop = Some(fresh);
        }
        reactivate
    }

    pub(super) fn hide_panels_from(&self, from_level: usize, cx: &Context<Self>) {
        if from_level == 0 {
            self.sync_edit_pill(cx);
        }
        for level in from_level..MAX_LEVELS {
            self.queue_hide_panel(level, cx);
        }
    }

    /// Dispatches `SetWindowPos` / `SetForegroundWindow` on the main-thread foreground executor
    /// outside GPUI's `App`/`Window` borrow so synchronous `WM_SIZE` / `WM_ACTIVATE` never re-enter.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn queue_show_panel(
        &self,
        level: usize,
        x: i32,
        y: i32,
        width_px: i32,
        height_px: i32,
        scale: f32,
        activate: bool,
        cx: &Context<Self>,
    ) {
        let Some(slot) = self.panels.get(level).and_then(|s| s.as_ref()) else {
            return;
        };
        let hwnd_raw = slot.hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        let level_backdrop = match &self.mode {
            SessionMode::Ready { levels, .. } => levels
                .get(level)
                .and_then(|lvl| lvl.backdrop.as_ref())
                .or(self.backdrop.as_ref()),
            SessionMode::Hidden => self.backdrop.as_ref(),
        };
        sync_panel_glass_layer(
            hwnd_raw,
            level_backdrop,
            self.menu_theme,
            self.adapt_accent,
            self.accent_palette,
            self.menu_opacity,
            (x, y, width_px, height_px),
            scale,
            cx,
        );
        let shadow_pad = self.menu_theme.shadow_padding();
        let is_transparent = shadow_pad.is_some();
        let (x, y, width_px, height_px) = if let Some((px_pad, pt_pad, pb_pad)) = shadow_pad {
            let pad_x = (px_pad * scale).round() as i32;
            let pad_top = (pt_pad * scale).round() as i32;
            let pad_bottom = (pb_pad * scale).round() as i32;
            (
                x - pad_x,
                y - pad_top,
                width_px + pad_x * 2,
                height_px + pad_top + pad_bottom,
            )
        } else {
            (x, y, width_px, height_px)
        };
        let target_version = self.panel_version(level);
        let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        let win_gen = Arc::clone(&slot.win_gen);
        let rendered_version = Arc::clone(&slot.rendered_version);
        let pending_uncloak = Arc::clone(&slot.pending_uncloak);
        let pending_activate = Arc::clone(&slot.pending_activate);
        cx.foreground_executor()
            .spawn(async move {
                if win_gen.load(Ordering::Acquire) != generation {
                    return;
                }
                let hwnd = HWND(hwnd_raw as *mut _);
                let no_activate = NO_ACTIVATE_POPUP.load(Ordering::Acquire);
                let cur_ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
                let desired_ex = if no_activate {
                    cur_ex | WS_EX_NOACTIVATE.0 as isize
                } else {
                    cur_ex & !(WS_EX_NOACTIVATE.0 as isize)
                };
                if desired_ex != cur_ex {
                    unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired_ex) };
                }
                let (nc_w, nc_h) = nc_frame_size(hwnd);
                let flags = if activate {
                    SWP_SHOWWINDOW
                } else {
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                };
                let was_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
                let was_pending_uncloak = pending_uncloak.load(Ordering::Acquire) != 0;
                let needs_paint =
                    target_version != 0 && rendered_version.load(Ordering::Acquire) < target_version;
                // Only cloak hidden windows transitioning to visible; cloaking an already-visible
                // submenu during live updates blinks it off and back on.
                let needs_cloak = needs_paint && !was_visible;
                let needs_uncloak = needs_cloak || was_pending_uncloak;
                if needs_cloak {
                    set_cloaked(hwnd, true);
                }
                if !is_transparent && (!was_visible || activate) {
                    // Flip to active *before* showing; flipping after makes DWM crossfade grey -> Acrylic.
                    keep_backdrop_active(hwnd);
                }
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        x,
                        y,
                        width_px + nc_w,
                        height_px + nc_h,
                        flags,
                    );
                }
                if needs_paint {
                    // `SetWindowPos(SWP_SHOWWINDOW)` delivers `WM_SHOWWINDOW` -> synchronous draw.
                    if rendered_version.load(Ordering::Acquire) < target_version {
                        unsafe {
                            let _ = RedrawWindow(
                                Some(hwnd),
                                None,
                                None,
                                RDW_INVALIDATE | RDW_UPDATENOW,
                            );
                        }
                    }
                    if rendered_version.load(Ordering::Acquire) >= target_version {
                        pending_uncloak.store(0, Ordering::Release);
                        if activate {
                            activate_hwnd(hwnd);
                        }
                        if !is_transparent && (!was_visible || activate) {
                            keep_backdrop_active(hwnd);
                        }
                        if needs_uncloak {
                            set_cloaked(hwnd, false);
                        }
                    } else if needs_uncloak {
                        pending_activate.store(activate, Ordering::Release);
                        pending_uncloak.store(generation, Ordering::Release);
                    } else if activate {
                        activate_hwnd(hwnd);
                    }
                } else {
                    if activate {
                        activate_hwnd(hwnd);
                    }
                    if !is_transparent && (!was_visible || activate) {
                        keep_backdrop_active(hwnd);
                    }
                    if needs_uncloak {
                        pending_uncloak.store(0, Ordering::Release);
                        set_cloaked(hwnd, false);
                    }
                }
            })
            .detach();
    }

    pub(super) fn queue_hide_panel(&self, level: usize, cx: &Context<Self>) {
        let Some(slot) = self.panels.get(level).and_then(|s| s.as_ref()) else {
            return;
        };
        let hwnd_raw = slot.hwnd_raw;
        if hwnd_raw == 0 {
            return;
        }
        crate::liquid_glass::clear_panel_glass_layer(hwnd_raw);
        let generation = slot.win_gen.fetch_add(1, Ordering::AcqRel) + 1;
        slot.pending_uncloak.store(0, Ordering::Release);
        let handle = slot.handle;
        let win_gen = Arc::clone(&slot.win_gen);
        let pending_uncloak = Arc::clone(&slot.pending_uncloak);
        cx.spawn(async move |_, cx| {
            if win_gen.load(Ordering::Acquire) != generation {
                return;
            }
            pending_uncloak.store(0, Ordering::Release);
            let hwnd = HWND(hwnd_raw as *mut _);
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            set_cloaked(hwnd, false);
            let _ = handle.update(cx, |_, window, cx| {
                clear_window_hover(window, cx);
            });
        })
        .detach();
    }

}
