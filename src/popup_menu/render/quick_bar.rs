use super::*;

pub(super) struct QuickBarArgs<'a> {
    pub(super) top_actions: Vec<TopAction>,
    pub(super) top_images: &'a [Option<Arc<RenderImage>>],
    pub(super) renames: &'a BTreeMap<String, String>,
    pub(super) hidden_top_keys: &'a [String],
    pub(super) edit_mode: bool,
}

impl MenuPanelView {
    pub(super) fn render_quick_bar(
        &self,
        args: QuickBarArgs<'_>,
        style: &PanelStyle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let QuickBarArgs {
            top_actions,
            top_images,
            renames,
            hidden_top_keys,
            edit_mode,
        } = args;
        if top_actions.is_empty() {
            return None;
        }
        let metrics = style.metrics;
        let palette = &style.palette;
        let count = top_actions.len();
        let mut bar = if style.is_bento {
            h_flex()
                .mx(px(metrics.row_margin_x))
                .h(px(metrics.top_bar_height))
                .gap(px(4.))
                .items_center()
                .when(style.rtl, |this| this.flex_row_reverse())
        } else if style.is_m3_expressive {
            h_flex()
                .mx(px(metrics.row_margin_x))
                .my(px(2.))
                .h(px(metrics.top_bar_height - 4.0))
                .px(px(4.))
                .py(px(2.))
                .gap(px(4.))
                .rounded(px(16.))
                .bg(style.palettes.m3.surface_high)
                .items_center()
                .when(style.rtl, |this| this.flex_row_reverse())
        } else {
            h_flex()
                .w_full()
                .h(px(metrics.top_bar_height))
                .px(px(metrics.row_margin_x))
                .py(px(3.))
                .when(style.is_modern, |this| this.gap(px(4.)))
                .items_center()
                .when(style.rtl, |this| this.flex_row_reverse())
        };

        let hover_bg = palette.hover_bg;
        for (idx, action) in top_actions.into_iter().enumerate() {
            let cached_img = top_images.get(idx).and_then(|i| i.as_ref());
            let is_danger = style.is_modern && is_danger_menu_label(&action.label);
            let btn_icon_color = if action.disabled {
                palette.disabled_fg
            } else if is_danger {
                palette.danger_fg
            } else {
                palette.icon_fg
            };
            let btn_text_color = if action.disabled {
                palette.disabled_fg
            } else if is_danger {
                palette.danger_fg
            } else {
                palette.fg
            };
            let btn_hover_bg = if is_danger {
                palette.danger_hover_bg
            } else {
                palette.hover_bg
            };
            let btn_hover_rim = if is_danger {
                palette.danger_hover_rim
            } else {
                palette.hover_rim
            };
            let action_id = action.id;
            let icon_el = render_icon_slot(
                action.icon.as_ref(),
                cached_img,
                &action.label,
                false,
                false,
                false,
                action.disabled,
                btn_icon_color,
                style.solar_secondary_color,
                style.icon_pack,
                style.solar_icon_style,
                cx,
            );

            let top_label = action.label.clone();
            let top_display = crate::config::display_label_from(renames, &action.label).to_string();
            let is_top_hidden = edit_mode
                && hidden_top_keys
                    .iter()
                    .any(|k| k == &crate::config::normalize_item_key(&top_label));
            let top_id = ("top-action", (idx as u64) << 32 | u64::from(action_id));
            let btn = v_flex()
                .id(top_id)
                .relative()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .when(!style.quick_bar_icon_only, |this| this.gap(px(4.)))
                .rounded(px(metrics.tile_radius))
                .bg(transparent_black())
                .child(
                    v_flex()
                        .items_center()
                        .justify_center()
                        .when(!style.quick_bar_icon_only, |this| this.gap(px(4.)))
                        .when(is_top_hidden, |this| this.opacity(0.35))
                        .child(icon_el)
                        .when(!style.quick_bar_icon_only, |this| {
                            this.child(
                                div()
                                    .text_size(px(11.))
                                    .line_height(px(13.))
                                    .when(style.is_m3_expressive, |this| this.font_semibold())
                                    .when(style.use_medium_font, |this| this.font_medium())
                                    .when(is_top_hidden, |this| this.line_through())
                                    .text_color(btn_text_color)
                                    .child(SharedString::from(top_display)),
                            )
                        }),
                )
                .when(is_top_hidden, |this| {
                    this.child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .when(!style.rtl, |d| d.right(px(4.)))
                            .when(style.rtl, |d| d.left(px(4.)))
                            .child(
                                Icon::new(IconName::EyeOff)
                                    .size(px(10.))
                                    .text_color(palette.secondary_fg),
                            ),
                    )
                });

            let btn = if edit_mode {
                btn.cursor_pointer()
                    .hover(move |st| st.bg(hover_bg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let lbl = top_label.clone();
                        this.coordinator.update(cx, |coord, cx| {
                            coord.toggle_hidden_item(lbl, cx);
                        });
                    }))
                    .into_any_element()
            } else if !action.disabled {
                let btn = btn
                    .on_mouse_move(cx.listener(|this, _, _, cx| {
                        this.coordinator.update(cx, |coord, cx| {
                            coord.on_hover_top_bar(cx);
                        });
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.coordinator.update(cx, |coord, cx| {
                            coord.activate_item(action_id, cx);
                        });
                    }));
                crate::ui_tweaks::animated_hover_surface(
                    btn,
                    hover_surface_id(
                        "top-action-hover",
                        style.appear_seq,
                        (idx as u64) << 32 | u64::from(action_id),
                    ),
                    btn_hover_bg,
                    btn_hover_rim,
                    style.tile_morph,
                    false,
                    window,
                    cx,
                )
            } else {
                btn.into_any_element()
            };

            let btn = if style.is_bento {
                let bento = &style.palettes.bento;
                h_flex()
                    .flex_1()
                    .h_full()
                    .rounded(px(metrics.tile_radius))
                    .bg(bento.card)
                    .border_1()
                    .border_color(bento.card_border)
                    .overflow_hidden()
                    .when(!bento.is_dark, |this| this.shadow(bento.card_shadow()))
                    .child(btn)
                    .into_any_element()
            } else {
                btn
            };

            bar = bar.child(btn);
            if (!style.is_modern || style.is_terminal) && idx + 1 < count {
                let divider_h = if style.quick_bar_icon_only {
                    if style.compact { 18. } else { 20. }
                } else {
                    30.
                };
                bar = bar.child(
                    div()
                        .w(px(1.))
                        .h(px(divider_h))
                        .mx(px(1.))
                        .flex_shrink_0()
                        .bg(palette.divider_bg),
                );
            }
        }

        Some(div().w_full().child(bar).into_any_element())
    }
}
