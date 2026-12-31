use super::*;

type QuickGhostData = (
    String,
    String,
    Option<lynxmenu_protocol::MenuIcon>,
    Option<Arc<RenderImage>>,
    bool,
    bool,
    Option<String>,
    bool,
);

pub(super) struct NormalListArgs<'a> {
    pub(super) items: Vec<MenuEntry>,
    pub(super) images: &'a [Option<Arc<RenderImage>>],
    pub(super) renames: &'a BTreeMap<String, String>,
    pub(super) highlighted: Option<usize>,
    pub(super) open_child_row: Option<usize>,
    pub(super) panel_path: &'a str,
    pub(super) leading_layout: LeadingLayout,
    pub(super) separate_check_gutter: bool,
    pub(super) row_px: gpui_kit::Pixels,
    pub(super) row_mx: gpui_kit::Pixels,
    pub(super) bento_card_pad_y: f32,
    pub(super) normal_slots: &'a [NormalRowSlot],
    pub(super) normal_total_h: f32,
    pub(super) active_drag: Option<&'a DragReorderState>,
    pub(super) pressed_uid: Option<u64>,
    pub(super) active_uid: Option<u64>,
    pub(super) drop_into_path: Option<&'a str>,
    pub(super) panel_scale: f32,
    pub(super) elevated_bg: Hsla,
    pub(super) lift_shadow: &'a [BoxShadow],
    pub(super) lift_rim: Hsla,
    pub(super) stagger: bool,
    pub(super) total_stagger_rows: usize,
    pub(super) anim_id: u64,
    pub(super) stagger_duration: Duration,
}

struct ItemRowData<'a> {
    idx: usize,
    id: u32,
    label: String,
    shortcut: Option<String>,
    disabled: bool,
    checked: bool,
    radio: bool,
    icon: Option<MenuIcon>,
    mnemonic: Option<char>,
    cached_image: Option<&'a Arc<RenderImage>>,
    is_highlighted: bool,
    track_glass_pill: bool,
    is_quick_pressed: bool,
    is_quick_dragging: bool,
}

struct SubmenuRowData<'a> {
    idx: usize,
    label: String,
    disabled: bool,
    is_empty: bool,
    icon: Option<MenuIcon>,
    mnemonic: Option<char>,
    cached_image: Option<&'a Arc<RenderImage>>,
    is_highlighted: bool,
    track_glass_pill: bool,
    is_quick_pressed: bool,
    is_quick_dragging: bool,
    is_drop_into: bool,
}

/// Reports the row's exact post-layout window bounds to the Liquid Glass shader so the glossy
/// hover pill stays locked to the row across all fractional DPI scales and scroll offsets.
fn attach_glass_pill_tracker(
    row: gpui_kit::Stateful<gpui_kit::Div>,
    hwnd_raw: isize,
    style: &PanelStyle,
    enabled: bool,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    if !enabled || style.glass_style != Some(crate::liquid_glass::GlassStyle::LiquidGlass) {
        return row;
    }
    let pill_r_logical = style
        .metrics
        .item_radius
        .min(style.metrics.row_height * 0.5);
    row.relative().child(
        gpui_kit::canvas(
            move |bounds, window, _| {
                let scale = window.scale_factor().max(0.5);
                crate::liquid_glass::update_panel_glass_pill(
                    hwnd_raw,
                    Some([
                        f32::from(bounds.origin.x) * scale,
                        f32::from(bounds.origin.y) * scale,
                        f32::from(bounds.size.width) * scale,
                        f32::from(bounds.size.height) * scale,
                        pill_r_logical * scale,
                    ]),
                );
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    )
}

fn flush_bento_card(
    list: gpui_kit::Div,
    group: &mut Vec<AnyElement>,
    style: &PanelStyle,
    bento_card_pad_y: f32,
) -> gpui_kit::Div {
    if group.is_empty() {
        return list;
    }
    let bento = &style.palettes.bento;
    let metrics = style.metrics;
    let card = v_flex()
        .mx(px(metrics.row_margin_x))
        .px(px(4.))
        .py(px(bento_card_pad_y))
        .gap(px(metrics.row_gap))
        .rounded(px(crate::ui_tweaks::BENTO_CARD_RADIUS_PX))
        .bg(bento.card)
        .border_1()
        .border_color(bento.card_border)
        .when(!bento.is_dark, |this| this.shadow(bento.card_shadow()))
        .children(group.drain(..));
    list.child(card)
}

impl MenuPanelView {
    pub(super) fn render_normal_list(
        &self,
        mut list: gpui_kit::Div,
        mut args: NormalListArgs<'_>,
        stagger_ix: &mut usize,
        style: &PanelStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let level = self.level;
        let metrics = style.metrics;
        let palette = &style.palette;
        let items = std::mem::take(&mut args.items);
        let mut quick_ghost: Option<QuickGhostData> = None;
        let mut bento_group: Vec<AnyElement> = Vec::new();

        for (idx, entry) in items.into_iter().enumerate() {
            let cached_image = args.images.get(idx).and_then(|img| img.as_ref());
            match entry {
                MenuEntry::Separator => {
                    if style.is_bento {
                        list = flush_bento_card(list, &mut bento_group, style, args.bento_card_pad_y);
                    } else {
                        list = list.child(render_menu_separator(
                            metrics,
                            palette.divider_bg,
                            style.menu_theme,
                        ));
                    }
                }
                MenuEntry::Header { label } => {
                    let row_el = h_flex()
                        .mx(px(metrics.row_margin_x))
                        .px(px(12.))
                        .h(px(HEADER_HEIGHT))
                        .items_center()
                        .when(style.rtl, |this| this.flex_row_reverse())
                        .text_size(px((metrics.font_size - 2.0).max(11.0)))
                        .font_semibold()
                        .text_color(palette.secondary_fg)
                        .child(
                            div()
                                .truncate()
                                .child(label),
                        )
                        .into_any_element();
                    if style.is_bento {
                        bento_group.push(row_el);
                    } else {
                        list = list.child(row_el);
                    }
                }
                MenuEntry::Item {
                    id,
                    label,
                    shortcut,
                    disabled,
                    checked,
                    radio,
                    icon,
                    mnemonic,
                } => {
                    let is_highlighted = args.highlighted == Some(idx);
                    let is_quick_pressed =
                        args.pressed_uid == Some(idx as u64) && args.active_uid.is_none();
                    let is_quick_dragging = args.active_uid == Some(idx as u64);
                    if is_quick_dragging
                        && args.active_drag.is_some_and(|d| d.target_level == level)
                    {
                        let shown =
                            crate::config::display_label_from(args.renames, &label).to_string();
                        quick_ghost = Some((
                            label.clone(),
                            shown,
                            icon.clone(),
                            cached_image.cloned(),
                            checked,
                            radio,
                            shortcut.clone(),
                            false,
                        ));
                    }
                    let row = self.render_item_row(
                        ItemRowData {
                            idx,
                            id,
                            label,
                            shortcut,
                            disabled,
                            checked,
                            radio,
                            icon,
                            mnemonic,
                            cached_image,
                            is_highlighted,
                            track_glass_pill: is_highlighted && !disabled,
                            is_quick_pressed,
                            is_quick_dragging,
                        },
                        &args,
                        style,
                        window,
                        cx,
                    );
                    let item_el = if args.stagger {
                        let el = wrap_staggered(
                            row,
                            *stagger_ix,
                            args.total_stagger_rows,
                            args.anim_id,
                            style.anim_dir,
                            args.stagger_duration,
                        );
                        *stagger_ix += 1;
                        el
                    } else {
                        row
                    };
                    if style.is_bento {
                        bento_group.push(item_el);
                    } else {
                        list = list.child(item_el);
                    }
                }
                MenuEntry::Submenu {
                    label,
                    disabled,
                    children,
                    icon,
                    mnemonic,
                } => {
                    let is_highlighted =
                        args.highlighted == Some(idx) || args.open_child_row == Some(idx);
                    let is_quick_pressed =
                        args.pressed_uid == Some(idx as u64) && args.active_uid.is_none();
                    let is_quick_dragging = args.active_uid == Some(idx as u64);
                    let sub_key = crate::config::normalize_item_key(&label);
                    let is_drop_into = args.drop_into_path.is_some_and(|p| {
                        p == crate::config::join_menu_path(args.panel_path, &sub_key)
                    });
                    if is_quick_dragging
                        && args.active_drag.is_some_and(|d| d.target_level == level)
                    {
                        let shown =
                            crate::config::display_label_from(args.renames, &label).to_string();
                        quick_ghost = Some((
                            label.clone(),
                            shown,
                            icon.clone(),
                            cached_image.cloned(),
                            false,
                            false,
                            None,
                            true,
                        ));
                    }
                    let row = self.render_submenu_row(
                        SubmenuRowData {
                            idx,
                            label,
                            disabled,
                            is_empty: children.is_empty(),
                            icon,
                            mnemonic,
                            cached_image,
                            is_highlighted,
                            track_glass_pill: args.highlighted == Some(idx)
                                || (args.highlighted.is_none() && args.open_child_row == Some(idx)),
                            is_quick_pressed,
                            is_quick_dragging,
                            is_drop_into,
                        },
                        &args,
                        style,
                        window,
                        cx,
                    );
                    let sub_el = if args.stagger {
                        let el = wrap_staggered(
                            row,
                            *stagger_ix,
                            args.total_stagger_rows,
                            args.anim_id,
                            style.anim_dir,
                            args.stagger_duration,
                        );
                        *stagger_ix += 1;
                        el
                    } else {
                        row
                    };
                    if style.is_bento {
                        bento_group.push(sub_el);
                    } else {
                        list = list.child(sub_el);
                    }
                }
            }
        }
        if style.is_bento {
            list = flush_bento_card(list, &mut bento_group, style, args.bento_card_pad_y);
        }
        if let Some(drag) = args.active_drag {
            let show_line = drag.target_level == level
                && args.drop_into_path.is_none()
                && (drag.source_level != level
                    || (drag.insert_idx != drag.current_idx
                        && drag.insert_idx != drag.current_idx + 1));
            if show_line && let Some(ins_y) = insert_line_y(args.normal_slots, drag.insert_idx) {
                let line_mx = metrics.row_margin_x + if style.is_bento { 9.0 } else { 4.0 };
                list = list.child(
                    div()
                        .absolute()
                        .left(px(line_mx))
                        .right(px(line_mx))
                        .top(px(ins_y))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(palette.check_fg),
                );
            }
            if drag.source_level == level
                && drag.target_level == level
                && args.drop_into_path.is_none()
                && let Some(ghost_data) = quick_ghost
            {
                list = list.child(self.render_quick_drag_ghost(drag, ghost_data, &args, style, cx));
            }
        }
        list
    }

    fn render_item_row(
        &self,
        row_data: ItemRowData<'_>,
        args: &NormalListArgs<'_>,
        style: &PanelStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ItemRowData {
            idx,
            id,
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
            cached_image,
            is_highlighted,
            track_glass_pill,
            is_quick_pressed,
            is_quick_dragging,
        } = row_data;
        let level = self.level;
        let metrics = style.metrics;
        let palette = &style.palette;
        let is_danger = style.is_modern && is_danger_menu_label(&label);
        let icon_color = if disabled {
            palette.disabled_fg
        } else if is_danger {
            palette.danger_fg
        } else if !args.separate_check_gutter && checked {
            palette.check_fg
        } else {
            palette.icon_fg
        };
        let row_check_color = if disabled {
            palette.disabled_fg
        } else {
            palette.check_fg
        };
        let row_text_color = if disabled {
            palette.disabled_fg
        } else if is_danger {
            palette.danger_fg
        } else {
            palette.fg
        };
        let row_hover_bg = if is_danger {
            palette.danger_hover_bg
        } else {
            palette.hover_bg
        };
        let row_hover_rim = if is_danger {
            palette.danger_hover_rim
        } else {
            palette.hover_rim
        };
        let row = h_flex()
            .id(("menu-item", (idx as u64) << 32 | u64::from(id)))
            .mx(args.row_mx)
            .h(px(metrics.row_height))
            .px(args.row_px)
            .gap(px(12.))
            .items_center()
            .justify_between()
            .when(style.rtl, |this| this.flex_row_reverse())
            .rounded(px(metrics.item_radius))
            .text_size(px(metrics.font_size))
            .when(style.is_m3_expressive, |this| this.font_semibold())
            .when(style.use_medium_font, |this| this.font_medium())
            .text_color(row_text_color)
            .when(is_quick_dragging, |this| this.opacity(0.28))
            .when(is_quick_pressed, |this| {
                this.cursor(CursorStyle::ClosedHand)
                    .border_1()
                    .border_color(args.lift_rim)
                    .bg(args.elevated_bg.opacity(0.95))
                    .shadow(args.lift_shadow.to_vec())
            });

        let row = if !disabled {
            row.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.coordinator.update(cx, |coord, cx| {
                        coord.begin_hold_drag(level, idx, cx);
                    });
                }),
            )
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                this.coordinator.update(cx, |coord, cx| {
                    coord.on_hover_row(level, idx, cx);
                });
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.coordinator.update(cx, |coord, cx| {
                    if coord.should_suppress_click() {
                        return;
                    }
                    coord.cancel_hold_drag();
                    coord.activate_item(id, cx);
                });
            }))
        } else {
            row.bg(transparent_black())
        };

        let is_rel_header = id == crate::shell_menu::CMD_COPY_RELATIVE_HEADER;
        let rel_indent = crate::shell_menu::copy_relative_indent_px(id);
        let shown_label = crate::config::display_label_from(args.renames, &label);
        let is_renamed = shown_label != label;
        let display_mnemonic = (!is_renamed && (style.show_underline || style.show_accent))
            .then_some(mnemonic)
            .flatten();
        let row_accent = style
            .accent_hint_color
            .map(|c| if disabled { c.opacity(0.38) } else { c });
        let mut left = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .when(rel_indent > 0.0 && !style.rtl, |this| {
                this.pl(px(rel_indent))
            })
            .when(rel_indent > 0.0 && style.rtl, |this| {
                this.pr(px(rel_indent))
            })
            .when(style.rtl, |this| this.flex_row_reverse());
        if is_rel_header {
            left = left
                .text_size(px(11.))
                .text_color(palette.secondary_fg)
                .child(shown_label.to_string());
        } else {
            match args.leading_layout {
                LeadingLayout::None => {
                    left = left.child(render_menu_label(
                        shown_label,
                        display_mnemonic,
                        row_accent,
                        style.rtl,
                    ));
                }
                LeadingLayout::Single => {
                    let icon_el = render_icon_slot(
                        icon.as_ref(),
                        cached_image,
                        &label,
                        checked,
                        radio,
                        false,
                        disabled,
                        icon_color,
                        style.solar_secondary_color,
                        style.icon_pack,
                        style.solar_icon_style,
                        cx,
                    );
                    left = left.gap(px(12.)).child(icon_el).child(render_menu_label(
                        shown_label,
                        display_mnemonic,
                        row_accent,
                        style.rtl,
                    ));
                }
                LeadingLayout::CheckAndIcon => {
                    let icon_el = render_icon_slot(
                        icon.as_ref(),
                        cached_image,
                        &label,
                        checked,
                        radio,
                        true,
                        disabled,
                        icon_color,
                        style.solar_secondary_color,
                        style.icon_pack,
                        style.solar_icon_style,
                        cx,
                    );
                    left = left
                        .child(
                            h_flex()
                                .gap(px(10.))
                                .items_center()
                                .flex_shrink_0()
                                .when(style.rtl, |this| this.flex_row_reverse().ml(px(12.)))
                                .when(!style.rtl, |this| this.mr(px(12.)))
                                .child(render_check_indicator(
                                    checked,
                                    radio,
                                    row_check_color,
                                    style.icon_pack,
                                    style.solar_icon_style,
                                    cx,
                                ))
                                .child(icon_el),
                        )
                        .child(render_menu_label(
                            shown_label,
                            display_mnemonic,
                            row_accent,
                            style.rtl,
                        ));
                }
            }
        }

        let row = row.child(left);
        let keycap_mnemonic = (!is_renamed && style.show_keycap)
            .then_some(mnemonic)
            .flatten();
        let row = if shortcut.is_some() || keycap_mnemonic.is_some() {
            let mut right = h_flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .when(style.rtl, |this| this.flex_row_reverse());
            if let Some(shortcut) = shortcut {
                let shortcut_text = if style.is_terminal {
                    format!("[{shortcut}]")
                } else {
                    shortcut
                };
                let bento = &style.palettes.bento;
                right = right.child(
                    div()
                        .flex_shrink_0()
                        .text_size(if is_rel_header || style.is_terminal {
                            px(11.)
                        } else {
                            px(12.)
                        })
                        .when(style.use_medium_font || style.is_m3_expressive, |this| {
                            this.font_medium()
                        })
                        .when(style.is_bento, |this| {
                            this.px(px(6.))
                                .py(px(1.5))
                                .rounded(px(6.))
                                .bg(bento.chip_bg)
                                .border_1()
                                .border_color(bento.card_border)
                        })
                        .text_color(if disabled {
                            palette.disabled_fg
                        } else {
                            palette.secondary_fg
                        })
                        .child(shortcut_text),
                );
            }
            if let Some(m) = keycap_mnemonic {
                right = right.child(render_hotkey_keycap(
                    m,
                    disabled,
                    palette.fg,
                    style.is_dark,
                    style.menu_theme,
                    &style.hero,
                    &style.palettes,
                ));
            }
            row.child(right)
        } else {
            row
        };
        if !disabled && !is_quick_pressed && !is_quick_dragging {
            let row = attach_glass_pill_tracker(row, self.hwnd_raw, style, track_glass_pill);
            crate::ui_tweaks::animated_hover_surface(
                row,
                hover_surface_id(
                    "menu-item-hover",
                    style.appear_seq,
                    (idx as u64) << 32 | u64::from(id),
                ),
                row_hover_bg,
                row_hover_rim,
                style.row_morph,
                is_highlighted,
                window,
                cx,
            )
        } else {
            row.into_any_element()
        }
    }

    fn render_submenu_row(
        &self,
        row_data: SubmenuRowData<'_>,
        args: &NormalListArgs<'_>,
        style: &PanelStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let SubmenuRowData {
            idx,
            label,
            disabled,
            is_empty,
            icon,
            mnemonic,
            cached_image,
            is_highlighted,
            track_glass_pill,
            is_quick_pressed,
            is_quick_dragging,
            is_drop_into,
        } = row_data;
        let level = self.level;
        let metrics = style.metrics;
        let palette = &style.palette;
        let can_open = !disabled && !is_empty;
        let icon_color = if !can_open {
            palette.disabled_fg
        } else if is_drop_into {
            palette.check_fg
        } else {
            palette.icon_fg
        };

        let row = h_flex()
            .id(("menu-sub", idx))
            .mx(args.row_mx)
            .h(px(metrics.row_height))
            .px(args.row_px)
            .gap(px(12.))
            .items_center()
            .justify_between()
            .when(style.rtl, |this| this.flex_row_reverse())
            .rounded(px(metrics.item_radius))
            .text_size(px(metrics.font_size))
            .when(style.is_m3_expressive, |this| this.font_semibold())
            .when(style.use_medium_font, |this| this.font_medium())
            .text_color(if !can_open {
                palette.disabled_fg
            } else {
                palette.fg
            })
            .when(is_quick_dragging, |this| this.opacity(0.28))
            .when(is_quick_pressed, |this| {
                this.cursor(CursorStyle::ClosedHand)
                    .border_1()
                    .border_color(args.lift_rim)
                    .bg(args.elevated_bg.opacity(0.95))
                    .shadow(args.lift_shadow.to_vec())
            })
            .when(is_drop_into, |this| {
                this.border_1()
                    .border_color(palette.check_fg.opacity(0.85))
                    .bg(palette
                        .check_fg
                        .opacity(if style.is_dark { 0.20 } else { 0.14 }))
            });

        let row = if can_open {
            row.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.coordinator.update(cx, |coord, cx| {
                        coord.begin_hold_drag(level, idx, cx);
                    });
                }),
            )
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                this.coordinator.update(cx, |coord, cx| {
                    coord.on_hover_row(level, idx, cx);
                });
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.coordinator.update(cx, |coord, cx| {
                    if coord.should_suppress_click() {
                        return;
                    }
                    coord.cancel_hold_drag();
                    if !coord.try_activate_direct_submenu(level, idx, cx) {
                        coord.open_submenu_at(level, idx, false, cx);
                    }
                });
            }))
        } else {
            row.bg(transparent_black())
        };

        let shown_label = crate::config::display_label_from(args.renames, &label);
        let is_renamed = shown_label != label;
        let display_mnemonic = (!is_renamed && (style.show_underline || style.show_accent))
            .then_some(mnemonic)
            .flatten();
        let row_accent = style
            .accent_hint_color
            .map(|c| if !can_open { c.opacity(0.38) } else { c });
        let mut sub_left = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .when(style.rtl, |this| this.flex_row_reverse());
        match args.leading_layout {
            LeadingLayout::None => {
                sub_left = sub_left.child(render_menu_label(
                    shown_label,
                    display_mnemonic,
                    row_accent,
                    style.rtl,
                ));
            }
            LeadingLayout::Single => {
                let icon_el = render_icon_slot(
                    icon.as_ref(),
                    cached_image,
                    &label,
                    false,
                    false,
                    false,
                    !can_open,
                    icon_color,
                    style.solar_secondary_color,
                    style.icon_pack,
                    style.solar_icon_style,
                    cx,
                );
                sub_left = sub_left
                    .gap(px(12.))
                    .child(icon_el)
                    .child(render_menu_label(
                        shown_label,
                        display_mnemonic,
                        row_accent,
                        style.rtl,
                    ));
            }
            LeadingLayout::CheckAndIcon => {
                let icon_el = render_icon_slot(
                    icon.as_ref(),
                    cached_image,
                    &label,
                    false,
                    false,
                    args.separate_check_gutter,
                    !can_open,
                    icon_color,
                    style.solar_secondary_color,
                    style.icon_pack,
                    style.solar_icon_style,
                    cx,
                );
                sub_left = sub_left
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .items_center()
                            .flex_shrink_0()
                            .when(style.rtl, |this| this.flex_row_reverse().ml(px(12.)))
                            .when(!style.rtl, |this| this.mr(px(12.)))
                            .child(render_check_indicator(
                                false,
                                false,
                                icon_color,
                                style.icon_pack,
                                style.solar_icon_style,
                                cx,
                            ))
                            .child(icon_el),
                    )
                    .child(render_menu_label(
                        shown_label,
                        display_mnemonic,
                        row_accent,
                        style.rtl,
                    ));
            }
        }

        let keycap_mnemonic = (!is_renamed && style.show_keycap)
            .then_some(mnemonic)
            .flatten();
        let mut sub_right = h_flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .when(style.rtl, |this| this.flex_row_reverse());
        if is_drop_into {
            let s = crate::i18n::active_language().strings();
            sub_right = sub_right.child(
                div()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(px(9999.))
                    .bg(palette
                        .check_fg
                        .opacity(if style.is_dark { 0.24 } else { 0.16 }))
                    .text_size(px(10.))
                    .font_semibold()
                    .text_color(if style.is_dark {
                        palette.fg
                    } else {
                        palette.check_fg
                    })
                    .child(s.menu_edit_drop_into),
            );
        }
        if let Some(m) = keycap_mnemonic {
            sub_right = sub_right.child(render_hotkey_keycap(
                m,
                !can_open,
                palette.fg,
                style.is_dark,
                style.menu_theme,
                &style.hero,
                &style.palettes,
            ));
        }
        sub_right = if style.is_terminal {
            sub_right.child(
                div()
                    .text_size(px(13.))
                    .text_color(if !can_open {
                        palette.disabled_fg
                    } else {
                        style.palettes.term.check_fg
                    })
                    .child(if style.rtl { "«" } else { "»" }),
            )
        } else {
            sub_right.child(crate::icons::render_menu_icon(
                if style.rtl {
                    crate::icons::MenuIconKind::ChevronLeft
                } else {
                    crate::icons::MenuIconKind::ChevronRight
                },
                style.icon_pack,
                style.solar_icon_style,
                px(12.),
                if !can_open {
                    palette.disabled_fg
                } else {
                    palette.secondary_fg
                },
                None,
                cx,
            ))
        };
        let row = row.child(sub_left).child(sub_right);
        if can_open && !is_quick_pressed && !is_quick_dragging && !is_drop_into {
            let row = attach_glass_pill_tracker(row, self.hwnd_raw, style, track_glass_pill);
            crate::ui_tweaks::animated_hover_surface(
                row,
                hover_surface_id("menu-sub-hover", style.appear_seq, idx as u64),
                palette.hover_bg,
                palette.hover_rim,
                style.row_morph,
                is_highlighted,
                window,
                cx,
            )
        } else {
            row.into_any_element()
        }
    }

    fn render_quick_drag_ghost(
        &self,
        drag: &DragReorderState,
        ghost_data: QuickGhostData,
        args: &NormalListArgs<'_>,
        style: &PanelStyle,
        cx: &App,
    ) -> AnyElement {
        let (g_label, g_shown, g_icon, g_img, g_checked, g_radio, g_shortcut, g_is_sub) =
            ghost_data;
        let metrics = style.metrics;
        let palette = &style.palette;
        let dy = (drag.current_screen.1 - drag.start_screen.1) as f32 / args.panel_scale;
        let max_y = (args.normal_total_h - metrics.row_height - 2.0).max(2.0);
        let float_y = (drag.origin_slot_y + dy).clamp(2.0, max_y);
        let ghost_mx = metrics.row_margin_x + if style.is_bento { 5.0 } else { 0.0 };
        let g_is_danger = style.is_modern && is_danger_menu_label(&g_label);
        let g_text_fg = if g_is_danger {
            palette.danger_fg
        } else {
            palette.fg
        };
        let g_icon_fg = if g_is_danger {
            palette.danger_fg
        } else if !args.separate_check_gutter && g_checked {
            palette.check_fg
        } else {
            palette.icon_fg
        };
        let mut g_left = h_flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .when(style.rtl, |this| this.flex_row_reverse());
        match args.leading_layout {
            LeadingLayout::None => {
                g_left = g_left.child(render_menu_label(&g_shown, None, None, style.rtl));
            }
            LeadingLayout::Single => {
                g_left = g_left
                    .gap(px(12.))
                    .child(render_icon_slot(
                        g_icon.as_ref(),
                        g_img.as_ref(),
                        &g_label,
                        g_checked,
                        g_radio,
                        false,
                        false,
                        g_icon_fg,
                        style.solar_secondary_color,
                        style.icon_pack,
                        style.solar_icon_style,
                        cx,
                    ))
                    .child(render_menu_label(&g_shown, None, None, style.rtl));
            }
            LeadingLayout::CheckAndIcon => {
                g_left = g_left
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .items_center()
                            .flex_shrink_0()
                            .when(style.rtl, |this| this.flex_row_reverse().ml(px(12.)))
                            .when(!style.rtl, |this| this.mr(px(12.)))
                            .child(render_check_indicator(
                                g_checked,
                                g_radio,
                                palette.check_fg,
                                style.icon_pack,
                                style.solar_icon_style,
                                cx,
                            ))
                            .child(render_icon_slot(
                                g_icon.as_ref(),
                                g_img.as_ref(),
                                &g_label,
                                g_checked,
                                g_radio,
                                true,
                                false,
                                g_icon_fg,
                                style.solar_secondary_color,
                                style.icon_pack,
                                style.solar_icon_style,
                                cx,
                            )),
                    )
                    .child(render_menu_label(&g_shown, None, None, style.rtl));
            }
        }
        let mut ghost = h_flex()
            .absolute()
            .left(px(ghost_mx))
            .right(px(ghost_mx))
            .top(px(float_y))
            .h(px(metrics.row_height))
            .px(args.row_px)
            .gap(px(12.))
            .items_center()
            .justify_between()
            .when(style.rtl, |this| this.flex_row_reverse())
            .rounded(px(metrics.item_radius))
            .border_1()
            .border_color(args.lift_rim)
            .bg(args.elevated_bg.opacity(0.96))
            .shadow(args.lift_shadow.to_vec())
            .text_size(px(metrics.font_size))
            .when(style.is_m3_expressive, |this| this.font_semibold())
            .when(style.use_medium_font, |this| this.font_medium())
            .text_color(g_text_fg)
            .child(g_left);
        if g_is_sub {
            ghost = ghost.child(crate::icons::render_menu_icon(
                if style.rtl {
                    crate::icons::MenuIconKind::ChevronLeft
                } else {
                    crate::icons::MenuIconKind::ChevronRight
                },
                style.icon_pack,
                style.solar_icon_style,
                px(12.),
                palette.secondary_fg,
                None,
                cx,
            ));
        } else if let Some(sc) = g_shortcut {
            ghost = ghost.child(
                div()
                    .flex_shrink_0()
                    .text_size(if style.is_terminal {
                        px(11.)
                    } else {
                        px(12.)
                    })
                    .text_color(palette.secondary_fg)
                    .child(sc),
            );
        }
        ghost.into_any_element()
    }
}
