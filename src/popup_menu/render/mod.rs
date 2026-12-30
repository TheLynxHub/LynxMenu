use super::*;

mod edit_mode;
mod items;
mod primitives;
mod quick_bar;

pub(super) use primitives::{build_level_images, build_top_images, sync_panel_glass_layer};
use primitives::{
    render_check_indicator, render_drag_grip, render_hotkey_keycap, render_icon_slot,
    render_menu_label, render_menu_separator, wrap_staggered,
};

use edit_mode::{EditFooterArgs, EditListArgs};
use items::NormalListArgs;
use quick_bar::QuickBarArgs;

pub(super) struct PanelStyle {
    pub(super) is_dark: bool,
    pub(super) menu_theme: crate::config::MenuTheme,
    pub(super) compact: bool,
    pub(super) quick_bar_icon_only: bool,
    pub(super) rtl: bool,
    pub(super) active_font: SharedString,
    pub(super) show_underline: bool,
    pub(super) show_accent: bool,
    pub(super) show_keycap: bool,
    pub(super) accent_hint_color: Option<Hsla>,
    pub(super) menu_animation: crate::config::MenuAnimation,
    pub(super) speed_mult: f32,
    pub(super) icon_pack: crate::config::IconPack,
    pub(super) solar_icon_style: crate::config::SolarIconStyle,
    pub(super) solar_secondary_color: Option<Hsla>,
    pub(super) appear_seq: u64,
    pub(super) anim_dir: (f32, f32),
    pub(super) glass_style: Option<crate::liquid_glass::GlassStyle>,
    pub(super) is_m3_expressive: bool,
    pub(super) is_bento: bool,
    pub(super) is_minimalist: bool,
    pub(super) is_terminal: bool,
    pub(super) is_transparent_canvas: bool,
    pub(super) is_modern: bool,
    pub(super) use_medium_font: bool,
    pub(super) palettes: ResolvedThemePalettes,
    pub(super) hero: crate::heroui::HeroTokens,
    pub(super) popover_bg: Hsla,
    pub(super) metrics: MenuMetrics,
    pub(super) row_morph: Option<(f32, f32)>,
    pub(super) tile_morph: Option<(f32, f32)>,
    pub(super) surface_bg: gpui_kit::Background,
    pub(super) palette: MenuPalette,
}

impl PanelStyle {
    fn anim_duration(&self, base_ms: u64) -> Duration {
        Duration::from_millis(((base_ms as f32) * self.speed_mult).round() as u64)
    }

    fn resolve(
        level: usize,
        coord: &PopupCoordinator,
        theme: &gpui_kit::component::Theme,
    ) -> (Self, u64) {
        let is_dark = theme.is_dark();
        let anim_dir = match &coord.mode {
            SessionMode::Ready { flip, levels, .. } => {
                if level == 0 {
                    (0.0_f32, if flip.flip_y { 1.0_f32 } else { -1.0_f32 })
                } else if let (Some(child), Some(parent)) =
                    (levels.get(level), levels.get(level - 1))
                {
                    (
                        if child.rect.0 >= parent.rect.0 {
                            -1.0_f32
                        } else {
                            1.0_f32
                        },
                        0.0_f32,
                    )
                } else {
                    (-1.0_f32, 0.0_f32)
                }
            }
            _ => (0.0_f32, -1.0_f32),
        };
        let adapt_accent = coord.adapt_accent;
        let menu_theme = coord.menu_theme;
        let menu_opacity = coord.menu_opacity;
        let compact = coord.compact;
        let quick_bar_icon_only = coord.quick_bar_icon_only;
        let rtl = coord.rtl;
        let font_family = coord.font_family.clone();
        let hotkey_hint_style = coord.hotkey_hint_style;
        let menu_animation = coord.menu_animation;
        let speed_mult = coord.animation_speed.multiplier();
        let icon_pack = coord.icon_pack;
        let solar_icon_style = coord.solar_icon_style;
        let solar_duotone_color = coord.solar_duotone_color;
        let solar_duotone_custom_color = coord.solar_duotone_custom_color;
        let appear_seq = coord.open_seqs.get(level).copied().unwrap_or(0);
        let accent_palette = coord.accent_palette;
        let target_version = coord.panel_version(level);

        let solar_secondary_color = crate::icons::resolve_solar_duotone_secondary(
            solar_duotone_color,
            solar_duotone_custom_color,
            accent_palette,
            is_dark,
            theme.primary,
        );
        let show_underline = hotkey_hint_style == crate::config::HotkeyHintStyle::Underline;
        let show_accent = hotkey_hint_style == crate::config::HotkeyHintStyle::Accent;
        let show_keycap = hotkey_hint_style == crate::config::HotkeyHintStyle::Keycaps;
        let accent_hint_color = show_accent.then(|| {
            if let Some(palette) = accent_palette {
                let (r, g, b) = if is_dark {
                    palette.hint_light
                } else {
                    palette.hint_dark
                };
                Rgba {
                    r: f32::from(r) / 255.0,
                    g: f32::from(g) / 255.0,
                    b: f32::from(b) / 255.0,
                    a: 1.0,
                }
                .into()
            } else {
                theme.primary
            }
        });
        let glass_style = crate::liquid_glass::GlassStyle::from_menu_theme(menu_theme);
        let is_m3_expressive = menu_theme == crate::config::MenuTheme::Material3Expressive;
        let is_bento = menu_theme == crate::config::MenuTheme::BentoGrid;
        let is_minimalist = menu_theme == crate::config::MenuTheme::Minimalist;
        let is_terminal = menu_theme == crate::config::MenuTheme::TerminalMono;
        let is_transparent_canvas = menu_theme.uses_transparent_canvas();
        let is_modern = menu_theme != crate::config::MenuTheme::Windows11;
        let use_medium_font = is_modern && !is_m3_expressive && !is_minimalist && !is_terminal;
        let m3 = M3ExpressivePalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let bento = BentoGridPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let calm = MinimalistPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let term =
            TerminalMonoPalette::resolve(is_dark, adapt_accent, accent_palette, menu_opacity);
        let palettes = ResolvedThemePalettes {
            m3,
            bento,
            calm,
            term,
        };
        let hero = crate::heroui::HeroTokens::for_theme(theme);
        let popover_bg = theme.popover;
        let active_font = if is_terminal {
            theme.mono_font_family.clone()
        } else {
            font_family
        };
        let metrics = MenuMetrics::for_style(compact, menu_theme)
            .with_quick_bar_icon_only(compact, quick_bar_icon_only);
        let row_morph = is_m3_expressive.then_some((9.0_f32, metrics.item_radius));
        let tile_morph = is_m3_expressive.then_some((9.0_f32, metrics.tile_radius));
        let surface_bg = compute_surface_bg(
            is_dark,
            menu_theme,
            adapt_accent,
            accent_palette,
            menu_opacity,
            theme,
        );
        let palette =
            MenuPalette::resolve(menu_theme, is_dark, theme.foreground, &hero, &palettes);
        (
            Self {
                is_dark,
                menu_theme,
                compact,
                quick_bar_icon_only,
                rtl,
                active_font,
                show_underline,
                show_accent,
                show_keycap,
                accent_hint_color,
                menu_animation,
                speed_mult,
                icon_pack,
                solar_icon_style,
                solar_secondary_color,
                appear_seq,
                anim_dir,
                glass_style,
                is_m3_expressive,
                is_bento,
                is_minimalist,
                is_terminal,
                is_transparent_canvas,
                is_modern,
                use_medium_font,
                palettes,
                hero,
                popover_bg,
                metrics,
                row_morph,
                tile_morph,
                surface_bg,
                palette,
            },
            target_version,
        )
    }
}

struct PanelReadyData {
    top_actions: Vec<TopAction>,
    top_images: Vec<Option<Arc<RenderImage>>>,
    top_bar_at_bottom: bool,
    items: Vec<MenuEntry>,
    images: Vec<Option<Arc<RenderImage>>>,
    panel_w_px: i32,
    highlighted: Option<usize>,
    open_child_row: Option<usize>,
    needs_scroll: bool,
    edit_mode: bool,
    creating_submenu: bool,
    renaming_row: Option<(u64, String, String)>,
    renames: BTreeMap<String, String>,
    edit_button_mode: crate::config::EditButtonMode,
    edit_items: Vec<EditRow>,
    custom_submenu_keys: Vec<String>,
    drag_state: Option<DragReorderState>,
    last_released_uid: Option<u64>,
    panel_path: String,
    has_custom_layout: bool,
    can_edit: bool,
    hidden_top_keys: Vec<String>,
    ready_update_version: Option<String>,
}

enum PanelSnapshot {
    Hidden,
    Ready(Box<PanelReadyData>),
}

impl PanelSnapshot {
    fn capture(level: usize, coord: &PopupCoordinator, style: &PanelStyle) -> Self {
        let is_edit = coord.edit_mode;
        let creating_submenu = level == 0 && is_edit && coord.creating_submenu;
        let edit_button_mode = coord.edit_button_mode;
        let last_released_uid = coord.last_released.and_then(|(lvl, uid, at)| {
            (lvl == level && at.elapsed() < Duration::from_millis(EDIT_RELEASE_Z_MS))
                .then_some(uid)
        });
        match &coord.mode {
            SessionMode::Hidden => PanelSnapshot::Hidden,
            SessionMode::Ready {
                menu_context,
                flip,
                levels,
                ..
            } => match levels.get(level) {
                Some(panel) => {
                    let panel_path = submenu_path_key(levels, level).unwrap_or_default();
                    let can_edit = level == 0
                        && can_open_edit_mode(
                            &panel.raw_items,
                            &panel.raw_top_actions,
                            &coord.profile,
                        );
                    let show_footer = level == 0
                        && (is_edit
                            || (edit_button_mode == crate::config::EditButtonMode::Always
                                && can_edit));
                    let ready_update_version = (level == 0
                        && !is_edit
                        && menu_context != "lynx_tray")
                        .then(|| coord.ready_update_version.clone())
                        .flatten();
                    let hidden_top_keys = if is_edit && level == 0 {
                        panel
                            .top_actions
                            .iter()
                            .filter(|a| coord.profile.is_item_hidden(&a.label))
                            .map(|a| crate::config::normalize_item_key(&a.label))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let custom_submenu_keys = if is_edit {
                        panel
                            .edit_items
                            .iter()
                            .filter(|r| {
                                r.is_submenu
                                    && coord.profile.is_custom_submenu(&panel_path, &r.label)
                            })
                            .map(|r| r.key.clone())
                            .collect()
                    } else {
                        Vec::new()
                    };
                    PanelSnapshot::Ready(Box::new(PanelReadyData {
                        needs_scroll: content_height_for_mode(
                            &panel.top_actions,
                            &panel.items,
                            style.metrics,
                            show_footer,
                            ready_update_version.is_some(),
                            is_edit,
                            creating_submenu,
                            style.compact,
                        ) > max_menu_height(panel.work, panel.scale),
                        top_actions: panel.top_actions.clone(),
                        top_images: panel.top_images.clone(),
                        top_bar_at_bottom: level == 0 && flip.flip_y,
                        items: panel.items.clone(),
                        images: panel.images.clone(),
                        panel_w_px: panel.rect.2,
                        highlighted: panel.highlighted,
                        open_child_row: levels.get(level + 1).and_then(|child| child.parent_row),
                        edit_mode: is_edit,
                        creating_submenu,
                        renaming_row: is_edit
                            .then(|| {
                                coord.renaming_item.as_ref().and_then(|(lvl, uid, orig)| {
                                    (*lvl == level).then(|| {
                                        (
                                            *uid,
                                            orig.clone(),
                                            coord.profile.display_label(orig).to_string(),
                                        )
                                    })
                                })
                            })
                            .flatten(),
                        renames: coord.profile.item_renames.clone(),
                        edit_button_mode,
                        edit_items: if is_edit {
                            panel.edit_items.clone()
                        } else {
                            Vec::new()
                        },
                        custom_submenu_keys,
                        drag_state: coord.drag_state.clone(),
                        last_released_uid: if is_edit { last_released_uid } else { None },
                        panel_path,
                        has_custom_layout: coord.profile.has_layout_customizations(),
                        can_edit,
                        hidden_top_keys,
                        ready_update_version,
                    }))
                }
                None => PanelSnapshot::Hidden,
            },
        }
    }
}

pub struct MenuPanelView {
    pub(super) level: usize,
    pub(super) hwnd_raw: isize,
    pub(super) coordinator: Entity<PopupCoordinator>,
    pub(super) focus: FocusHandle,
    pub(super) scroll: ScrollHandle,
    pub(super) submenu_input: Option<Entity<InputState>>,
    pub(super) was_creating_submenu: bool,
    pub(super) rename_input: Entity<InputState>,
    pub(super) was_renaming_key: Option<(u64, String)>,
    pub(super) win_gen: Arc<AtomicU64>,
    pub(super) rendered_version: Arc<AtomicU64>,
    pub(super) pending_uncloak: Arc<AtomicU64>,
    pub(super) pending_activate: Arc<AtomicBool>,
    pub(super) was_visible: bool,
    pub(super) last_version: u64,
    pub(super) last_glass_cursor: Option<(f32, f32)>,
    pub(super) last_glass_pill: Option<[f32; 5]>,
    pub(super) _subscriptions: Vec<Subscription>,
}

impl MenuPanelView {
    pub(super) fn new(
        level: usize,
        hwnd_raw: isize,
        coordinator: Entity<PopupCoordinator>,
        weak_coord: WeakEntity<PopupCoordinator>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let scroll = ScrollHandle::new();
        let mut subscriptions = Vec::new();

        let submenu_input = if level == 0 {
            let input = cx.new(|cx| InputState::new(window, cx));
            let coord_for_input = weak_coord.clone();
            let input_sub = cx.subscribe_in(
                &input,
                window,
                move |_this, state, event: &InputEvent, _window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        let name = state.read(cx).value().to_string();
                        state.update(cx, |s, cx| s.set_value("", _window, cx));
                        let _ = coord_for_input.update(cx, |coord, cx| {
                            coord.create_custom_submenu(name, cx);
                        });
                    }
                },
            );
            subscriptions.push(input_sub);
            Some(input)
        } else {
            None
        };

        let rename_input = cx.new(|cx| InputState::new(window, cx));
        let coord_for_rename = weak_coord.clone();
        let rename_sub = cx.subscribe_in(
            &rename_input,
            window,
            move |_this, state, event: &InputEvent, _window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    let name = state.read(cx).value().to_string();
                    let _ = coord_for_rename.update(cx, |coord, cx| {
                        if let Some((ren_lvl, _, orig_label)) = coord.renaming_item.clone()
                            && ren_lvl == level
                        {
                            coord.commit_rename_item(orig_label, name, cx);
                        }
                    });
                }
            },
        );
        subscriptions.push(rename_sub);

        let observe_sub = cx.observe(&coordinator, |this, coord, cx| {
            let coord_ref = coord.read(cx);
            let visible = coord_ref.is_level_visible(this.level);
            let version = coord_ref.panel_version(this.level);
            if version != this.last_version {
                this.last_version = version;
                this.scroll.set_offset(point(px(0.), px(0.)));
            }
            if visible || this.was_visible {
                this.was_visible = visible;
                cx.notify();
            }
        });

        let active_sub = cx.observe_window_activation(window, move |_this, window, cx| {
            let is_active = window.is_window_active();
            let _ = weak_coord.update(cx, |coord, cx| {
                if is_active {
                    coord.mark_active();
                } else {
                    coord.on_panel_deactivated(cx);
                }
            });
        });
        subscriptions.push(observe_sub);
        subscriptions.push(active_sub);

        Self {
            level,
            hwnd_raw,
            coordinator,
            focus,
            scroll,
            submenu_input,
            was_creating_submenu: false,
            rename_input,
            was_renaming_key: None,
            win_gen: Arc::new(AtomicU64::new(0)),
            rendered_version: Arc::new(AtomicU64::new(0)),
            pending_uncloak: Arc::new(AtomicU64::new(0)),
            pending_activate: Arc::new(AtomicBool::new(false)),
            was_visible: false,
            last_version: 0,
            last_glass_cursor: None,
            last_glass_pill: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = event.keystroke.clone();
        self.coordinator.update(cx, |coord, cx| {
            coord.handle_key_down(&keystroke, cx);
        });
    }

    pub(super) fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctrl = event.modifiers.control && !event.modifiers.alt && !event.modifiers.platform;
        self.coordinator.update(cx, |coord, cx| {
            coord.set_ctrl_held(ctrl, cx);
        });
    }

    fn sync_inline_inputs(
        &mut self,
        snapshot: &PanelSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_creating_submenu = matches!(
            snapshot,
            PanelSnapshot::Ready(data) if data.creating_submenu
        );
        if is_creating_submenu
            && !self.was_creating_submenu
            && let Some(input) = self.submenu_input.as_ref()
        {
            let s = crate::i18n::active_language().strings();
            input.update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.set_placeholder(s.menu_edit_submenu_placeholder, window, cx);
                state.focus(window, cx);
            });
        }
        self.was_creating_submenu = is_creating_submenu;
        let active_renaming = match snapshot {
            PanelSnapshot::Ready(data) => data
                .renaming_row
                .as_ref()
                .map(|(uid, orig, current)| (*uid, orig.clone(), current.clone())),
            _ => None,
        };
        let next_renaming_key = active_renaming
            .as_ref()
            .map(|(uid, orig, _)| (*uid, orig.clone()));
        if next_renaming_key != self.was_renaming_key {
            if let Some((_, orig, current)) = active_renaming {
                self.rename_input.update(cx, |state, cx| {
                    state.set_value(current, window, cx);
                    state.set_placeholder(orig, window, cx);
                    state.focus(window, cx);
                });
            }
            self.was_renaming_key = next_renaming_key;
        }
    }

    fn sync_glass_interaction(&mut self, snapshot: &PanelSnapshot, style: &PanelStyle, window: &Window) {
        let is_hidden = matches!(snapshot, PanelSnapshot::Hidden);
        let glass_hover_pill = if style.glass_style
            == Some(crate::liquid_glass::GlassStyle::LiquidGlass)
            && let PanelSnapshot::Ready(data) = snapshot
            && !data.edit_mode
            && let Some(row_idx) = data.highlighted
        {
            let scale = window.scale_factor().max(0.5);
            let pad_x = crate::liquid_glass::GlassStyle::LiquidGlass.pad_x();
            let pad_top = crate::liquid_glass::GlassStyle::LiquidGlass.pad_top();
            let row_y = row_logical_y(
                &data.top_actions,
                &data.items,
                row_idx,
                style.metrics,
                data.top_bar_at_bottom,
            );
            let scroll_y = f32::from(self.scroll.offset().y);
            let panel_logical_w = (data.panel_w_px as f32) / scale;
            let pill_x = (pad_x + style.metrics.row_margin_x) * scale;
            let pill_y = (pad_top + row_y + scroll_y) * scale;
            let pill_w = (panel_logical_w - style.metrics.row_margin_x * 2.0).max(0.0) * scale;
            let pill_h = style.metrics.row_height * scale;
            let pill_r = style
                .metrics
                .item_radius
                .min(style.metrics.row_height * 0.5)
                * scale;
            Some([pill_x, pill_y, pill_w, pill_h, pill_r])
        } else {
            None
        };
        if is_hidden {
            self.last_glass_cursor = None;
            self.last_glass_pill = None;
        } else if style.glass_style == Some(crate::liquid_glass::GlassStyle::LiquidGlass)
            && self.last_glass_pill != glass_hover_pill
        {
            self.last_glass_pill = glass_hover_pill;
            crate::liquid_glass::update_panel_glass_interaction(
                self.hwnd_raw,
                self.last_glass_cursor,
                self.last_glass_pill,
            );
        }
    }

    fn apply_panel_appear_animation(
        &self,
        body: AnyElement,
        is_hidden: bool,
        is_edit_mode: bool,
        style: &PanelStyle,
    ) -> AnyElement {
        if is_hidden || is_edit_mode || style.appear_seq == 0 {
            return body;
        }
        let anim_id = (self.level as u64) << 32 | style.appear_seq;
        let anim_dir = style.anim_dir;
        match style.menu_animation {
            crate::config::MenuAnimation::None | crate::config::MenuAnimation::Staggered => body,
            crate::config::MenuAnimation::Windows => div()
                .w_full()
                .child(body)
                .with_animation(
                    ("menu-appear-win", anim_id),
                    Animation::new(style.anim_duration(150)).with_easing(ease_out_quint()),
                    move |el, delta| {
                        let rem = 1.0 - delta;
                        el.opacity(delta)
                            .ml(px(anim_dir.0 * 8.0 * rem))
                            .mt(px(anim_dir.1 * 8.0 * rem))
                    },
                )
                .into_any_element(),
            crate::config::MenuAnimation::Fade => div()
                .w_full()
                .child(body)
                .with_animation(
                    ("menu-appear-fade", anim_id),
                    Animation::new(style.anim_duration(140)).with_easing(ease_out_quint()),
                    |el, delta| el.opacity(delta),
                )
                .into_any_element(),
            crate::config::MenuAnimation::Slide => div()
                .w_full()
                .child(body)
                .with_animation(
                    ("menu-appear-slide", anim_id),
                    Animation::new(style.anim_duration(150)).with_easing(ease_out_quint()),
                    move |el, delta| {
                        let rem = 1.0 - delta;
                        el.opacity(delta)
                            .ml(px(anim_dir.0 * 12.0 * rem))
                            .mt(px(anim_dir.1 * 12.0 * rem))
                    },
                )
                .into_any_element(),
        }
    }
}

impl Render for MenuPanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let level = self.level;
        let (style, target_version) = {
            let theme = cx.theme();
            let coord = self.coordinator.read(cx);
            PanelStyle::resolve(level, coord, theme)
        };
        let snapshot = PanelSnapshot::capture(level, self.coordinator.read(cx), &style);

        let is_hidden = matches!(snapshot, PanelSnapshot::Hidden);
        let is_edit_mode = matches!(snapshot, PanelSnapshot::Ready(ref data) if data.edit_mode);
        let is_any_dragging = matches!(
            &snapshot,
            PanelSnapshot::Ready(data) if data.drag_state.is_some()
        );
        let is_cross_drop_target = matches!(
            &snapshot,
            PanelSnapshot::Ready(data)
                if data.drag_state.as_ref().is_some_and(|d| {
                    d.moved
                        && d.target_level == level
                        && d.source_level != level
                        && d.drop_into_submenu.is_none()
                })
        );
        self.sync_inline_inputs(&snapshot, window, cx);
        let needs_scroll = matches!(
            snapshot,
            PanelSnapshot::Ready(ref data) if data.needs_scroll
        );
        self.sync_glass_interaction(&snapshot, &style, window);

        let body = match snapshot {
            PanelSnapshot::Hidden => div().size_full().into_any_element(),
            PanelSnapshot::Ready(data) => {
                let PanelReadyData {
                    top_actions,
                    top_images,
                    top_bar_at_bottom,
                    items,
                    images,
                    highlighted,
                    open_child_row,
                    edit_mode,
                    creating_submenu,
                    renaming_row,
                    renames,
                    edit_button_mode,
                    edit_items,
                    custom_submenu_keys,
                    drag_state,
                    last_released_uid,
                    panel_path,
                    has_custom_layout,
                    can_edit,
                    hidden_top_keys,
                    ready_update_version,
                    ..
                } = *data;
                let metrics = style.metrics;
                let show_edit_footer = level == 0
                    && (edit_mode
                        || (edit_button_mode == crate::config::EditButtonMode::Always
                            && can_edit));
                let anim_id = (level as u64) << 32 | style.appear_seq;
                let stagger = !edit_mode
                    && style.menu_animation == crate::config::MenuAnimation::Staggered
                    && style.appear_seq != 0;
                let stagger_duration = style.anim_duration(220);
                let total_stagger_rows = usize::from(!top_actions.is_empty())
                    + items
                        .iter()
                        .filter(|e| !matches!(e, MenuEntry::Separator | MenuEntry::Header { .. }))
                        .count();
                let mut stagger_ix = 0usize;

                let (normal_slots, normal_total_h) = if !edit_mode && drag_state.is_some() {
                    normal_row_slots(
                        &top_actions,
                        &items,
                        metrics,
                        top_bar_at_bottom,
                        style.menu_theme,
                        style.compact,
                    )
                } else {
                    (Vec::new(), 0.0)
                };

                let (bento_tray_pad_y, bento_card_gap, bento_card_pad_y, _) =
                    bento_geometry(style.compact);
                let mut list = if style.is_bento {
                    v_flex()
                        .relative()
                        .w_full()
                        .py(px(bento_tray_pad_y))
                        .gap(px(bento_card_gap))
                } else {
                    v_flex()
                        .relative()
                        .w_full()
                        .py(px(metrics.menu_pad_y))
                        .gap(px(metrics.row_gap))
                };

                let quick_bar = self.render_quick_bar(
                    QuickBarArgs {
                        top_actions,
                        top_images: &top_images,
                        renames: &renames,
                        hidden_top_keys: &hidden_top_keys,
                        edit_mode,
                    },
                    &style,
                    window,
                    cx,
                );
                let has_items = !items.is_empty();
                let mut quick_bar = if !top_bar_at_bottom {
                    if let Some(bar) = quick_bar {
                        list = list.child(if stagger {
                            let el = wrap_staggered(
                                bar,
                                stagger_ix,
                                total_stagger_rows,
                                anim_id,
                                style.anim_dir,
                                stagger_duration,
                            );
                            stagger_ix += 1;
                            el
                        } else {
                            bar
                        });
                        if has_items && (!style.is_bento || edit_mode) {
                            list = list.child(render_menu_separator(
                                metrics,
                                style.palette.divider_bg,
                                style.menu_theme,
                            ));
                        }
                    }
                    None
                } else {
                    quick_bar
                };

                let leading_layout = panel_leading_layout(&items);
                let separate_check_gutter = leading_layout == LeadingLayout::CheckAndIcon;
                let row_px = if leading_layout == LeadingLayout::None {
                    if style.is_bento { px(8.) } else { px(12.) }
                } else if style.is_bento {
                    px(4.)
                } else {
                    px(8.)
                };
                let row_mx = if style.is_bento && !edit_mode {
                    px(0.)
                } else {
                    px(metrics.row_margin_x)
                };
                let active_drag = drag_state.as_ref().filter(|d| d.moved);
                let pressed_uid = drag_state
                    .as_ref()
                    .filter(|d| d.source_level == level)
                    .map(|d| d.uid);
                let active_uid = active_drag
                    .filter(|d| d.source_level == level)
                    .map(|d| d.uid);
                let panel_scale = if drag_state.is_some() {
                    self.coordinator
                        .read(cx)
                        .levels_scale(level)
                        .unwrap_or(1.0)
                } else {
                    1.0
                };
                let elevated_bg = if style.is_bento {
                    style.palettes.bento.card
                } else if style.is_m3_expressive {
                    style.palettes.m3.surface_high
                } else if style.is_minimalist {
                    style.palettes.calm.surface
                } else if style.is_terminal {
                    style.palettes.term.surface
                } else if style.is_dark {
                    style.hero.overlay
                } else {
                    style.popover_bg
                };
                let lift_shadow = vec![
                    BoxShadow::new(
                        px(0.),
                        px(10.),
                        hsla(0., 0., 0., if style.is_dark { 0.48 } else { 0.16 }),
                    )
                    .blur_radius(px(18.)),
                    BoxShadow::new(
                        px(0.),
                        px(2.),
                        hsla(0., 0., 0., if style.is_dark { 0.28 } else { 0.08 }),
                    )
                    .blur_radius(px(5.)),
                ];
                let lift_rim = style
                    .palette
                    .check_fg
                    .opacity(if style.is_dark { 0.48 } else { 0.36 });
                let drop_into_path = active_drag
                    .and_then(|d| d.drop_into_submenu.as_ref())
                    .filter(|(lvl, _)| *lvl == level)
                    .map(|(_, path)| path.as_str());

                if edit_mode {
                    list = list.child(self.render_edit_list(
                        EditListArgs {
                            edit_items,
                            items: &items,
                            open_child_row,
                            renaming_row: renaming_row.as_ref(),
                            custom_submenu_keys: &custom_submenu_keys,
                            panel_path: &panel_path,
                            last_released_uid,
                            active_drag,
                            pressed_uid,
                            active_uid,
                            drop_into_path,
                            panel_scale,
                            is_cross_drop_target,
                            row_px,
                            elevated_bg,
                            lift_shadow: &lift_shadow,
                            lift_rim,
                        },
                        &style,
                        window,
                        cx,
                    ));
                } else {
                    list = self.render_normal_list(
                        list,
                        NormalListArgs {
                            items,
                            images: &images,
                            renames: &renames,
                            highlighted,
                            open_child_row,
                            panel_path: &panel_path,
                            leading_layout,
                            separate_check_gutter,
                            row_px,
                            row_mx,
                            bento_card_pad_y,
                            normal_slots: &normal_slots,
                            normal_total_h,
                            active_drag,
                            pressed_uid,
                            active_uid,
                            drop_into_path,
                            panel_scale,
                            elevated_bg,
                            lift_shadow: &lift_shadow,
                            lift_rim,
                            stagger,
                            total_stagger_rows,
                            anim_id,
                            stagger_duration,
                        },
                        &mut stagger_ix,
                        &style,
                        window,
                        cx,
                    );
                }

                if let Some(bar) = quick_bar.take() {
                    if has_items && (!style.is_bento || edit_mode) {
                        list = list.child(render_menu_separator(
                            metrics,
                            style.palette.divider_bg,
                            style.menu_theme,
                        ));
                    }
                    list = list.child(if stagger {
                        wrap_staggered(
                            bar,
                            stagger_ix,
                            total_stagger_rows,
                            anim_id,
                            style.anim_dir,
                            stagger_duration,
                        )
                    } else {
                        bar
                    });
                }
                if show_edit_footer {
                    list = self.render_edit_footer(
                        list,
                        EditFooterArgs {
                            edit_mode,
                            creating_submenu,
                            has_custom_layout,
                            row_px,
                        },
                        &style,
                        cx,
                    );
                }
                if let Some(ver) = ready_update_version {
                    list = self.render_update_banner(list, &ver, row_px, &style, cx);
                }
                list.into_any_element()
            }
        };

        // Paint Acrylic tint over DWMSBT_TRANSIENTWINDOW, or leave transparent for custom-canvas themes.
        let root = div()
            .id(("lynxmenu-popup-root", level))
            .relative()
            .size_full()
            .font_family(style.active_font.clone())
            .bg(style.surface_bg)
            .when(is_any_dragging, |this| this.cursor(CursorStyle::ClosedHand))
            .when(is_cross_drop_target && !style.is_transparent_canvas, |this| {
                this.border_1().border_color(style.palette.check_fg.opacity(0.75))
            })
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.coordinator.update(cx, |coord, cx| {
                        coord.cancel_hold_drag();
                        if coord.drag_state.is_some() {
                            coord.end_drag_reorder(cx);
                        }
                    });
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.coordinator.update(cx, |coord, cx| {
                        coord.cancel_hold_drag();
                        if coord.drag_state.is_some() {
                            coord.end_drag_reorder(cx);
                        }
                    });
                }),
            );

        if target_version != 0 {
            self.rendered_version.store(target_version, Ordering::Release);
            let pending_gen = self.pending_uncloak.swap(0, Ordering::AcqRel);
            if pending_gen != 0 && self.hwnd_raw != 0 {
                let hwnd_raw = self.hwnd_raw;
                let win_gen = Arc::clone(&self.win_gen);
                let activate = self.pending_activate.load(Ordering::Acquire);
                let restore_acrylic = !style.is_transparent_canvas;
                cx.foreground_executor()
                    .spawn(async move {
                        if win_gen.load(Ordering::Acquire) == pending_gen {
                            let hwnd = HWND(hwnd_raw as *mut _);
                            if activate {
                                activate_hwnd(hwnd);
                            }
                            if restore_acrylic {
                                keep_backdrop_active(hwnd);
                            }
                            set_cloaked(hwnd, false);
                        }
                    })
                    .detach();
            }
        }

        let body = self.apply_panel_appear_animation(body, is_hidden, is_edit_mode, &style);

        if let Some((pad_x, pad_top, pad_bottom)) = style.menu_theme.shadow_padding() {
            let corner_radius = style
                .glass_style
                .map(crate::liquid_glass::GlassStyle::corner_radius)
                .unwrap_or(if style.is_bento {
                    crate::ui_tweaks::BENTO_TRAY_RADIUS_PX
                } else if style.is_minimalist {
                    crate::ui_tweaks::MINIMALIST_PANEL_RADIUS_PX
                } else if style.is_terminal {
                    0.0
                } else {
                    crate::ui_tweaks::M3_EXPRESSIVE_PANEL_RADIUS_PX
                });
            let inner = div()
                .id(("lynxmenu-floating-inner", level))
                .size_full()
                .rounded(px(corner_radius))
                .when(style.is_m3_expressive, |this| {
                    let m3 = &style.palettes.m3;
                    this.bg(m3.surface)
                        .border_1()
                        .border_color(m3.outline)
                        .shadow(m3.shadow())
                })
                .when(style.is_bento, |this| {
                    let bento = &style.palettes.bento;
                    this.bg(bento.tray)
                        .border_1()
                        .border_color(bento.tray_border)
                        .shadow(bento.tray_shadow())
                })
                .when(style.is_minimalist, |this| {
                    let calm = &style.palettes.calm;
                    this.bg(calm.surface)
                        .border_1()
                        .border_color(calm.border)
                        .shadow(calm.shadow())
                })
                .when(style.is_terminal, |this| {
                    let term = &style.palettes.term;
                    this.bg(term.surface)
                        .border_1()
                        .border_color(term.border)
                        .shadow(term.shadow())
                })
                .when(is_cross_drop_target, |this| {
                    this.border_1()
                        .border_color(style.palette.check_fg.opacity(0.80))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                });
            let inner = if needs_scroll {
                inner.overflow_y_scroll().track_scroll(&self.scroll)
            } else {
                inner.overflow_hidden()
            };

            return root
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::on_key_down))
                .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
                .when(
                    style.glass_style == Some(crate::liquid_glass::GlassStyle::LiquidGlass),
                    |this| {
                        this.on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, _cx| {
                            let scale = window.scale_factor().max(0.5);
                            let nx = f32::from(event.position.x) * scale;
                            let ny = f32::from(event.position.y) * scale;
                            let moved_enough = this.last_glass_cursor.is_none_or(|(ox, oy)| {
                                (nx - ox).abs() >= 3.0 || (ny - oy).abs() >= 3.0
                            });
                            if moved_enough {
                                this.last_glass_cursor = Some((nx, ny));
                                crate::liquid_glass::update_panel_glass_interaction(
                                    this.hwnd_raw,
                                    this.last_glass_cursor,
                                    this.last_glass_pill,
                                );
                                window.refresh();
                            }
                        }))
                    },
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.coordinator.update(cx, |coord, cx| {
                            coord.finish(0, cx);
                        });
                    }),
                )
                .child(
                    div()
                        .size_full()
                        .pl(px(pad_x))
                        .pr(px(pad_x))
                        .pt(px(pad_top))
                        .pb(px(pad_bottom))
                        .child(inner.child(body)),
                )
                .into_any_element();
        }

        let root = if needs_scroll {
            root.overflow_y_scroll().track_scroll(&self.scroll)
        } else {
            root.overflow_hidden()
        };

        root.track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            .child(body)
            .into_any_element()
    }
}
