use super::*;

pub(super) struct EditListArgs<'a> {
    pub(super) edit_items: Vec<EditRow>,
    pub(super) items: &'a [MenuEntry],
    pub(super) open_child_row: Option<usize>,
    pub(super) renaming_row: Option<&'a (u64, String, String)>,
    pub(super) custom_submenu_keys: &'a [String],
    pub(super) panel_path: &'a str,
    pub(super) last_released_uid: Option<u64>,
    pub(super) active_drag: Option<&'a DragReorderState>,
    pub(super) pressed_uid: Option<u64>,
    pub(super) active_uid: Option<u64>,
    pub(super) drop_into_path: Option<&'a str>,
    pub(super) panel_scale: f32,
    pub(super) is_cross_drop_target: bool,
    pub(super) row_px: gpui_kit::Pixels,
    pub(super) elevated_bg: Hsla,
    pub(super) lift_shadow: &'a [BoxShadow],
    pub(super) lift_rim: Hsla,
}

impl MenuPanelView {
    pub(super) fn render_edit_list(
        &self,
        args: EditListArgs<'_>,
        style: &PanelStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let level = self.level;
        let metrics = style.metrics;
        let palette = &style.palette;
        let s = crate::i18n::active_language().strings();
        let stride = metrics.row_height + metrics.row_gap;
        let total_h = edit_list_height(args.edit_items.len(), metrics);
        let max_drag_y = (total_h - metrics.row_height + 4.0).max(-4.0);
        let reorder_spring = Spring::new(Duration::from_millis(240))
            .with_damping(0.82)
            .with_epsilon(0.25);
        let lift_spring = Spring::new(Duration::from_millis(160))
            .with_damping(0.90)
            .with_epsilon(0.01);
        let leaving_panel = args
            .active_drag
            .is_some_and(|d| d.source_level == level && d.target_level != level);
        let top_uid = args.active_uid.or(args.last_released_uid);
        let (fg, disabled_fg, secondary_fg, icon_fg, check_fg, hover_bg, danger_fg, danger_hover_bg, divider_bg) = (
            palette.fg,
            palette.disabled_fg,
            palette.secondary_fg,
            palette.icon_fg,
            palette.check_fg,
            palette.hover_bg,
            palette.danger_fg,
            palette.danger_hover_bg,
            palette.divider_bg,
        );

        let mut container = div().relative().w_full().h(px(total_h));
        if args.edit_items.is_empty() {
            container = container.child(
                h_flex()
                    .mx(px(metrics.row_margin_x))
                    .h(px(EDIT_EMPTY_SUBMENU_HEIGHT))
                    .px(px(10.))
                    .items_center()
                    .justify_center()
                    .rounded(px(metrics.item_radius))
                    .border_1()
                    .border_color(if args.is_cross_drop_target {
                        check_fg.opacity(0.65)
                    } else {
                        divider_bg
                    })
                    .bg(if args.is_cross_drop_target {
                        check_fg.opacity(if style.is_dark { 0.14 } else { 0.10 })
                    } else {
                        hover_bg.opacity(0.25)
                    })
                    .text_size(px(11.5))
                    .text_color(secondary_fg)
                    .child(s.menu_edit_empty_submenu),
            );
        }
        let mut deferred_top: Option<AnyElement> = None;

        for (slot_idx, edit_row) in args.edit_items.into_iter().enumerate() {
            let uid = edit_row.uid;
            let row_key = edit_row.key.clone();
            let row_label_owned = edit_row.label.clone();
            let row_display_owned = edit_row.display_label.clone();
            let is_renaming_row = args
                .renaming_row
                .is_some_and(|(ren_uid, _, _)| *ren_uid == uid);
            let is_dragging_row = args.active_uid == Some(uid);
            let is_pressing_row = args.pressed_uid == Some(uid);
            let is_top_layer = top_uid == Some(uid);
            let slot_y = slot_idx as f32 * stride;
            let target_y = if is_dragging_row
                && !leaving_panel
                && let Some(drag) = args.active_drag
            {
                let dy = (drag.current_screen.1 - drag.start_screen.1) as f32 / args.panel_scale;
                (drag.origin_slot_y + dy).clamp(-4.0, max_drag_y)
            } else {
                slot_y
            };
            let y_policy = if is_dragging_row && !leaving_panel {
                reorder_spring.with_travel(false)
            } else {
                reorder_spring
            };
            let anim_y = spring(
                format!("reorder-y-{level}-{uid}"),
                target_y,
                y_policy,
                window,
                cx,
            );
            let lift_t = spring(
                format!("reorder-lift-{level}-{uid}"),
                if is_dragging_row { 1.0_f32 } else { 0.0_f32 },
                lift_spring,
                window,
                cx,
            )
            .clamp(0.0, 1.0);

            let (label, icon, disabled, radio, is_submenu) = match &edit_row.entry {
                MenuEntry::Item {
                    label,
                    icon,
                    disabled,
                    radio,
                    ..
                } => (label.as_str(), icon.as_ref(), *disabled, *radio, false),
                MenuEntry::Submenu {
                    label,
                    icon,
                    disabled,
                    ..
                } => (label.as_str(), icon.as_ref(), *disabled, false, true),
                MenuEntry::Separator | MenuEntry::Header { .. } => continue,
            };
            let is_open_sub = is_submenu
                && args.open_child_row.is_some()
                && args
                    .items
                    .get(args.open_child_row.unwrap())
                    .and_then(entry_label)
                    .is_some_and(|l| l == label);
            let is_drop_into = is_submenu
                && args.drop_into_path.is_some_and(|p| {
                    p == crate::config::join_menu_path(args.panel_path, &row_key)
                });
            let is_hidden = edit_row.hidden;
            let is_renamed_row = row_display_owned != row_label_owned;
            let is_custom = is_submenu && args.custom_submenu_keys.iter().any(|k| k == &row_key);
            let row_text_color = if disabled || is_hidden {
                disabled_fg
            } else if style.is_modern && is_danger_menu_label(label) {
                danger_fg
            } else {
                fg
            };
            let icon_color = if disabled || is_hidden {
                disabled_fg
            } else if is_drop_into {
                check_fg
            } else if style.is_modern && is_danger_menu_label(label) {
                danger_fg
            } else {
                icon_fg
            };
            let grip_color = if is_dragging_row || is_drop_into {
                check_fg
            } else {
                secondary_fg.opacity(0.65)
            };
            let expand_x = 2.0 * lift_t;
            let icon_el = div()
                .flex_shrink_0()
                .when(is_hidden, |this| this.opacity(0.45))
                .child(render_icon_slot(
                    icon,
                    edit_row.image.as_ref(),
                    label,
                    false,
                    radio,
                    false,
                    disabled,
                    icon_color,
                    style.solar_secondary_color,
                    style.icon_pack,
                    style.solar_icon_style,
                    cx,
                ));
            let mut trailing = h_flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(4.))
                .when(style.rtl, |this| this.flex_row_reverse());
            if is_drop_into {
                trailing = trailing.child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(9999.))
                        .bg(check_fg.opacity(if style.is_dark { 0.24 } else { 0.16 }))
                        .text_size(px(10.))
                        .font_semibold()
                        .text_color(if style.is_dark { fg } else { check_fg })
                        .child(s.menu_edit_drop_into),
                );
            } else if !is_dragging_row {
                if is_renamed_row {
                    let reset_label = row_label_owned.clone();
                    trailing = trailing.child(
                        h_flex()
                            .id(("edit-reset-name", (level as u64) << 48 ^ uid))
                            .size(px(18.))
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .cursor_pointer()
                            .text_color(secondary_fg.opacity(0.75))
                            .hover(move |st| st.bg(hover_bg).text_color(fg))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let orig = reset_label.clone();
                                this.coordinator.update(cx, |coord, cx| {
                                    coord.commit_rename_item(orig, String::new(), cx);
                                });
                            }))
                            .child(crate::icons::render_menu_icon(
                                crate::icons::MenuIconKind::RestoreItem,
                                style.icon_pack,
                                style.solar_icon_style,
                                px(11.),
                                secondary_fg,
                                None,
                                cx,
                            )),
                    );
                }
                let rename_label = row_label_owned.clone();
                trailing = trailing.child(
                    h_flex()
                        .id(("edit-rename-item", (level as u64) << 48 ^ uid))
                        .size(px(18.))
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .cursor_pointer()
                        .text_color(secondary_fg.opacity(0.65))
                        .hover(move |st| st.bg(hover_bg).text_color(fg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            let lbl = rename_label.clone();
                            this.coordinator.update(cx, |coord, cx| {
                                coord.start_rename_item(level, uid, lbl, cx);
                            });
                        }))
                        .child(crate::icons::render_menu_icon(
                            crate::icons::MenuIconKind::Pencil,
                            style.icon_pack,
                            style.solar_icon_style,
                            px(11.),
                            secondary_fg,
                            None,
                            cx,
                        )),
                );
                if is_custom {
                    let del_label = row_label_owned.clone();
                    trailing = trailing.child(
                        h_flex()
                            .id(("edit-del-sub", uid))
                            .size(px(18.))
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .hover(move |st| st.bg(danger_hover_bg))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let lbl = del_label.clone();
                                this.coordinator.update(cx, |coord, cx| {
                                    coord.delete_custom_submenu(level, lbl, cx);
                                });
                            }))
                            .child(crate::icons::render_menu_icon(
                                crate::icons::MenuIconKind::X,
                                style.icon_pack,
                                style.solar_icon_style,
                                px(11.),
                                secondary_fg,
                                None,
                                cx,
                            )),
                    );
                } else {
                    let hide_label = row_label_owned.clone();
                    trailing = trailing.child(
                        h_flex()
                            .id(("edit-hide-item", (level as u64) << 48 ^ uid))
                            .size(px(18.))
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .cursor_pointer()
                            .when(is_hidden, |this| this.bg(hover_bg.opacity(0.95)))
                            .text_color(if is_hidden {
                                fg
                            } else {
                                secondary_fg.opacity(0.65)
                            })
                            .hover(move |st| st.bg(hover_bg).text_color(fg))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let lbl = hide_label.clone();
                                this.coordinator.update(cx, |coord, cx| {
                                    coord.toggle_hidden_item(lbl, cx);
                                });
                            }))
                            .child(
                                Icon::new(if is_hidden {
                                    IconName::EyeOff
                                } else {
                                    IconName::Eye
                                })
                                .size(px(12.)),
                            ),
                    );
                }
            }
            if is_submenu {
                trailing = trailing.child(crate::icons::render_menu_icon(
                    if style.rtl {
                        crate::icons::MenuIconKind::ChevronLeft
                    } else {
                        crate::icons::MenuIconKind::ChevronRight
                    },
                    style.icon_pack,
                    style.solar_icon_style,
                    px(12.),
                    if is_open_sub || is_drop_into {
                        check_fg
                    } else {
                        secondary_fg.opacity(0.65)
                    },
                    None,
                    cx,
                ));
            }

            let row = if is_renaming_row {
                let save_input = self.rename_input.clone();
                let save_orig = row_label_owned.clone();
                let save_bg = check_fg.opacity(if style.is_dark { 0.24 } else { 0.16 });
                let save_hover = check_fg.opacity(if style.is_dark { 0.36 } else { 0.24 });
                let save_fg = if style.is_dark { fg } else { check_fg };
                h_flex()
                    .id(("edit-reorder-row", (level as u64) << 48 ^ uid))
                    .mx(px(metrics.row_margin_x))
                    .h(px(metrics.row_height))
                    .px(args.row_px)
                    .gap(px(6.))
                    .items_center()
                    .when(style.rtl, |this| this.flex_row_reverse())
                    .rounded(px(metrics.item_radius))
                    .border_1()
                    .border_color(check_fg.opacity(0.55))
                    .bg(hover_bg.opacity(0.85))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(icon_el)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px((metrics.row_height - 8.0).max(20.0)))
                            .px(px(6.))
                            .items_center()
                            .rounded(px(metrics.item_radius.min(6.0)))
                            .bg(hover_bg.opacity(0.55))
                            .child(
                                Input::new(&self.rename_input)
                                    .with_size(Size::Small)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .p_0()
                                    .w_full()
                                    .text_xs()
                                    .text_color(fg),
                            ),
                    )
                    .when(is_renamed_row, |this| {
                        let reset_orig = row_label_owned.clone();
                        this.child(
                            h_flex()
                                .id(("edit-rename-reset", (level as u64) << 48 ^ uid))
                                .flex_shrink_0()
                                .size(px(20.))
                                .items_center()
                                .justify_center()
                                .rounded(px(5.))
                                .cursor_pointer()
                                .text_color(secondary_fg.opacity(0.8))
                                .hover(move |st| st.bg(hover_bg).text_color(fg))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let orig = reset_orig.clone();
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.commit_rename_item(orig, String::new(), cx);
                                    });
                                }))
                                .child(crate::icons::render_menu_icon(
                                    crate::icons::MenuIconKind::RestoreItem,
                                    style.icon_pack,
                                    style.solar_icon_style,
                                    px(11.),
                                    secondary_fg,
                                    None,
                                    cx,
                                )),
                        )
                    })
                    .child(
                        h_flex()
                            .id(("edit-rename-save", (level as u64) << 48 ^ uid))
                            .flex_shrink_0()
                            .size(px(20.))
                            .items_center()
                            .justify_center()
                            .rounded(px(5.))
                            .cursor_pointer()
                            .bg(save_bg)
                            .hover(move |st| st.bg(save_hover))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                let name = save_input.read(cx).value().to_string();
                                let orig = save_orig.clone();
                                this.coordinator.update(cx, |coord, cx| {
                                    coord.commit_rename_item(orig, name, cx);
                                });
                            }))
                            .child(crate::icons::render_menu_icon(
                                crate::icons::MenuIconKind::Check,
                                style.icon_pack,
                                style.solar_icon_style,
                                px(12.),
                                save_fg,
                                None,
                                cx,
                            )),
                    )
            } else {
                h_flex()
                    .id(("edit-reorder-row", (level as u64) << 48 ^ uid))
                    .mx(px((metrics.row_margin_x - expand_x).max(1.0)))
                    .h(px(metrics.row_height))
                    .px(args.row_px)
                    .gap(px(8.))
                    .items_center()
                    .justify_between()
                    .when(style.rtl, |this| this.flex_row_reverse())
                    .rounded(px(metrics.item_radius))
                    .text_size(px(metrics.font_size))
                    .when(style.is_m3_expressive, |this| this.font_semibold())
                    .when(style.use_medium_font, |this| this.font_medium())
                    .text_color(row_text_color)
                    .when(is_pressing_row, |this| this.cursor(CursorStyle::ClosedHand))
                    .when(is_dragging_row && leaving_panel, |this| this.opacity(0.28))
                    .border_1()
                    .border_color(if is_drop_into {
                        check_fg.opacity(0.85)
                    } else if lift_t > 0.01 {
                        args.lift_rim.opacity(args.lift_rim.a * lift_t)
                    } else {
                        transparent_black()
                    })
                    .bg(if is_drop_into {
                        check_fg.opacity(if style.is_dark { 0.20 } else { 0.14 })
                    } else if lift_t > 0.01 {
                        args.elevated_bg.opacity(0.94 * lift_t)
                    } else if is_open_sub {
                        hover_bg.opacity(0.90)
                    } else {
                        hover_bg.opacity(0.45)
                    })
                    .when(lift_t > 0.02, |this| {
                        let scaled_shadow = args
                            .lift_shadow
                            .iter()
                            .map(|s| {
                                BoxShadow::new(
                                    s.offset.x,
                                    s.offset.y,
                                    s.color.opacity(s.color.a * lift_t),
                                )
                                .blur_radius(s.blur_radius)
                            })
                            .collect();
                        this.shadow(scaled_shadow)
                    })
                    .when(!is_dragging_row && !is_drop_into, |this| {
                        this.hover(|s| s.bg(hover_bg))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.coordinator.update(cx, |coord, cx| {
                                coord.start_drag_reorder(level, uid, cx);
                            });
                        }),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(10.))
                            .items_center()
                            .when(style.rtl, |this| this.flex_row_reverse())
                            .child(render_drag_grip(
                                ("edit-grip", (level as u64) << 48 ^ uid),
                                grip_color,
                                is_pressing_row,
                            ))
                            .child(icon_el)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .when(is_hidden, |this| this.line_through().opacity(0.65))
                                    .child(render_menu_label(
                                        &row_display_owned,
                                        None,
                                        None,
                                        style.rtl,
                                    )),
                            ),
                    )
                    .child(trailing)
            };

            let positioned = div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(px(anim_y))
                .child(row)
                .into_any_element();

            if is_top_layer {
                deferred_top = Some(positioned);
            } else {
                container = container.child(positioned);
            }
        }

        if args.is_cross_drop_target
            && let Some(drag) = args.active_drag
        {
            let ins_y = (drag.insert_idx as f32 * stride - 1.0).clamp(0.0, total_h);
            container = container.child(
                div()
                    .absolute()
                    .left(px(metrics.row_margin_x + 4.0))
                    .right(px(metrics.row_margin_x + 4.0))
                    .top(px(ins_y))
                    .h(px(2.0))
                    .rounded_full()
                    .bg(check_fg),
            );
        }
        if let Some(top) = deferred_top {
            container = container.child(top);
        }
        container.into_any_element()
    }
}

pub(super) struct EditFooterArgs {
    pub(super) edit_mode: bool,
    pub(super) creating_submenu: bool,
    pub(super) has_custom_layout: bool,
    pub(super) row_px: gpui_kit::Pixels,
}

impl MenuPanelView {
    pub(super) fn render_edit_footer(
        &self,
        list: gpui_kit::Div,
        args: EditFooterArgs,
        style: &PanelStyle,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let EditFooterArgs {
            edit_mode,
            creating_submenu,
            has_custom_layout,
            row_px,
        } = args;
        let metrics = style.metrics;
        let palette = &style.palette;
        let (fg, secondary_fg, check_fg, hover_bg, divider_bg) = (
            palette.fg,
            palette.secondary_fg,
            palette.check_fg,
            palette.hover_bg,
            palette.divider_bg,
        );
        let s = crate::i18n::active_language().strings();
        let fh = edit_footer_height(style.compact);
        let mut list = list.child(render_menu_separator(metrics, divider_bg, style.menu_theme));
        if edit_mode
            && creating_submenu
            && let Some(input) = self.submenu_input.clone()
        {
            let input_for_btn = input.clone();
            let done_bg = check_fg.opacity(if style.is_dark { 0.24 } else { 0.16 });
            let done_hover = check_fg.opacity(if style.is_dark { 0.36 } else { 0.24 });
            let done_fg = if style.is_dark { fg } else { check_fg };
            list = list.child(
                h_flex()
                    .w_full()
                    .h(px(EDIT_CREATE_ROW_HEIGHT))
                    .px(px(metrics.row_margin_x + 2.0))
                    .gap(px(4.))
                    .items_center()
                    .when(style.rtl, |this| this.flex_row_reverse())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(26.))
                            .px(px(8.))
                            .items_center()
                            .rounded(px(metrics.item_radius.min(8.0)))
                            .bg(hover_bg.opacity(0.65))
                            .border_1()
                            .border_color(check_fg.opacity(0.45))
                            .child(
                                Input::new(&input)
                                    .with_size(Size::Small)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .p_0()
                                    .w_full()
                                    .text_xs()
                                    .text_color(fg),
                            ),
                    )
                    .child(
                        h_flex()
                            .id("edit-create-sub-btn")
                            .flex_shrink_0()
                            .h(px(26.))
                            .px(px(8.))
                            .items_center()
                            .justify_center()
                            .rounded(px(metrics.item_radius.min(8.0)))
                            .bg(done_bg)
                            .text_size(px(11.))
                            .font_semibold()
                            .text_color(done_fg)
                            .hover(move |st| st.bg(done_hover))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                let name = input_for_btn.read(cx).value().to_string();
                                input_for_btn.update(cx, |st, cx| {
                                    st.set_value("", window, cx);
                                });
                                this.coordinator.update(cx, |coord, cx| {
                                    coord.create_custom_submenu(name, cx);
                                });
                            }))
                            .child(s.menu_edit_create),
                    ),
            );
        }
        let footer = if edit_mode {
            let done_bg = check_fg.opacity(if style.is_dark { 0.22 } else { 0.16 });
            let done_hover = check_fg.opacity(if style.is_dark { 0.34 } else { 0.24 });
            let done_fg = if style.is_dark { fg } else { check_fg };
            h_flex()
                .w_full()
                .h(px(fh))
                .px(px(metrics.row_margin_x + 2.0))
                .gap(px(4.))
                .items_center()
                .justify_between()
                .when(style.rtl, |this| this.flex_row_reverse())
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    h_flex()
                        .id("edit-new-submenu-btn")
                        .h(px(fh - 6.0))
                        .px(px(6.))
                        .gap(px(4.))
                        .items_center()
                        .rounded(px(metrics.item_radius.min(8.0)))
                        .text_size(px(11.5))
                        .text_color(if creating_submenu { fg } else { secondary_fg })
                        .when(creating_submenu, |this| this.bg(hover_bg))
                        .hover(move |st| st.bg(hover_bg).text_color(fg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.coordinator.update(cx, |coord, cx| {
                                coord.set_creating_submenu(!coord.creating_submenu, cx);
                            });
                        }))
                        .child(crate::icons::render_menu_icon(
                            crate::icons::MenuIconKind::FolderPlus,
                            style.icon_pack,
                            style.solar_icon_style,
                            px(13.),
                            if creating_submenu {
                                check_fg
                            } else {
                                secondary_fg
                            },
                            style.solar_secondary_color,
                            cx,
                        ))
                        .child(s.menu_edit_new_submenu),
                )
                .child(
                    h_flex()
                        .flex_shrink_0()
                        .gap(px(4.))
                        .items_center()
                        .when(style.rtl, |this| this.flex_row_reverse())
                        .when(has_custom_layout, |this| {
                            this.child(
                                h_flex()
                                    .id("edit-reset-btn")
                                    .h(px(fh - 6.0))
                                    .px(px(7.))
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(metrics.item_radius.min(8.0)))
                                    .text_size(px(11.5))
                                    .text_color(secondary_fg)
                                    .hover(move |st| st.bg(hover_bg).text_color(fg))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.coordinator.update(cx, |coord, cx| {
                                            coord.reset_layout(cx);
                                        });
                                    }))
                                    .child(s.menu_edit_reset),
                            )
                        })
                        .child(
                            h_flex()
                                .id("edit-done-btn")
                                .h(px(fh - 6.0))
                                .px(px(9.))
                                .items_center()
                                .justify_center()
                                .rounded(px(metrics.item_radius.min(8.0)))
                                .bg(done_bg)
                                .text_size(px(11.5))
                                .font_semibold()
                                .text_color(done_fg)
                                .hover(move |st| st.bg(done_hover))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.coordinator.update(cx, |coord, cx| {
                                        coord.toggle_edit_mode(cx);
                                    });
                                }))
                                .child(s.menu_edit_done),
                        ),
                )
                .into_any_element()
        } else {
            h_flex()
                .id("edit-mode-toggle")
                .mx(px(metrics.row_margin_x))
                .h(px(fh))
                .px(row_px)
                .gap(px(8.))
                .items_center()
                .justify_between()
                .rounded(px(metrics.item_radius))
                .text_size(px(12.))
                .text_color(secondary_fg)
                .when(style.rtl, |this| this.flex_row_reverse())
                .hover(move |st| st.bg(hover_bg).text_color(fg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.coordinator.update(cx, |coord, cx| {
                        coord.toggle_edit_mode(cx);
                    });
                }))
                .child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .when(style.rtl, |this| this.flex_row_reverse())
                        .child(crate::icons::render_menu_icon(
                            crate::icons::MenuIconKind::Pencil,
                            style.icon_pack,
                            style.solar_icon_style,
                            px(13.),
                            secondary_fg,
                            style.solar_secondary_color,
                            cx,
                        ))
                        .child(s.menu_edit_mode),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(secondary_fg.opacity(0.65))
                        .child("Ctrl+E"),
                )
                .into_any_element()
        };
        list.child(footer)
    }

    pub(super) fn render_update_banner(
        &self,
        list: gpui_kit::Div,
        ver: &str,
        row_px: gpui_kit::Pixels,
        style: &PanelStyle,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let metrics = style.metrics;
        let palette = &style.palette;
        let s = crate::i18n::active_language().strings();
        let fh = edit_footer_height(style.compact);
        let pill_bg = palette
            .check_fg
            .opacity(if style.is_dark { 0.22 } else { 0.14 });
        let pill_fg = if style.is_dark {
            palette.fg
        } else {
            palette.check_fg
        };
        let hover_bg = palette.hover_bg;
        list.child(render_menu_separator(
            metrics,
            palette.divider_bg,
            style.menu_theme,
        ))
        .child(
            h_flex()
                .id("ready-update-btn")
                .mx(px(metrics.row_margin_x))
                .h(px(fh))
                .px(row_px)
                .gap(px(8.))
                .items_center()
                .justify_between()
                .rounded(px(metrics.item_radius.min(8.0)))
                .text_size(px(12.))
                .text_color(palette.fg)
                .when(style.rtl, |this| this.flex_row_reverse())
                .hover(move |st| st.bg(hover_bg))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    let cb = this.coordinator.update(cx, |coord, cx| {
                        let cb = coord.on_install_update.clone();
                        coord.finish(0, cx);
                        cb
                    });
                    if let Some(cb) = cb {
                        cb(cx);
                    }
                }))
                .child(
                    h_flex()
                        .gap(px(8.))
                        .items_center()
                        .min_w_0()
                        .when(style.rtl, |this| this.flex_row_reverse())
                        .child(crate::icons::render_menu_icon(
                            crate::icons::MenuIconKind::RefreshCw,
                            style.icon_pack,
                            style.solar_icon_style,
                            px(13.),
                            palette.check_fg,
                            style.solar_secondary_color,
                            cx,
                        ))
                        .child(
                            div()
                                .truncate()
                                .font_medium()
                                .child(format!("{} (v{ver})", s.tray_update_ready)),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .rounded(px(metrics.item_radius.min(6.0)))
                        .bg(pill_bg)
                        .px(px(7.))
                        .py(px(1.5))
                        .text_size(px(10.5))
                        .font_semibold()
                        .text_color(pill_fg)
                        .child(s.update_install_now_btn),
                ),
        )
    }
}
