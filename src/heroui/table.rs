//! Reusable HeroUI v3 `Table` matching `@heroui/styles` `table.css`.
//!
//! Supports `Primary` (recessed `--surface-secondary` outer frame with concentric `rounded-xl`
//! `--surface` body card and footer strip) and `Secondary` (flat header strip + transparent
//! bordered rows), clickable sortable columns with keyboard focus rings, RTL mirroring, and
//! optional scrollable body with `HeroScrollShadow` and edge `Scrollbar`.

use std::rc::Rc;

use gpui_kit::base::{
    Button as BaseButton, InteractiveElementExt as _, LayoutDirection, LogicalStyledExt as _,
    Scrollbar, ScrollbarPlacement,
};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use super::card::HeroSeparator;
use super::scroll_shadow::HeroScrollShadow;
use super::tokens::{HeroMotion, HeroTokens};

/// Visual container style matching HeroUI v3 `table.css`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroTableVariant {
    /// Tinted `--surface-secondary` outer shell holding a concentric `--surface` inner body card.
    #[default]
    Primary,
    /// Flat transparent rows below a rounded `--surface-secondary` header strip.
    Secondary,
}

/// Column sort direction matching HeroUI v3 `Table.SortableColumnHeader`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroTableSortDirection {
    Ascending,
    Descending,
}

impl HeroTableSortDirection {
    pub fn toggle(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// Logical horizontal alignment for table columns and cells (mirrors automatically in RTL).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HeroTableAlign {
    #[default]
    Start,
    Center,
    End,
}

/// Definition of a single column inside [`HeroTable`].
pub struct HeroTableColumn {
    id: ElementId,
    label: SharedString,
    width: Option<Pixels>,
    align: HeroTableAlign,
    sortable: bool,
    sort_direction: Option<HeroTableSortDirection>,
    on_sort: Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

#[allow(dead_code)]
impl HeroTableColumn {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            width: None,
            align: HeroTableAlign::Start,
            sortable: false,
            sort_direction: None,
            on_sort: None,
        }
    }

    /// Fixes the column to a specific width lane across both header and body rows.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn align(mut self, align: HeroTableAlign) -> Self {
        self.align = align;
        self
    }

    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    pub fn sort_direction(mut self, direction: Option<HeroTableSortDirection>) -> Self {
        self.sort_direction = direction;
        self
    }

    pub fn on_sort(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.sortable = true;
        self.on_sort = Some(Rc::new(handler));
        self
    }
}

/// Single data row inside [`HeroTable`], keyed by a domain-derived `ElementId`.
pub struct HeroTableRow {
    id: ElementId,
    cells: Vec<AnyElement>,
    muted: bool,
}

#[allow(dead_code)]
impl HeroTableRow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cells: Vec::new(),
            muted: false,
        }
    }

    pub fn cell(mut self, cell: impl IntoElement) -> Self {
        self.cells.push(cell.into_any_element());
        self
    }

    pub fn cells(mut self, cells: impl IntoIterator<Item = AnyElement>) -> Self {
        self.cells.extend(cells);
        self
    }

    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }
}

/// Reusable HeroUI v3 `Table` (`table.css`).
#[derive(IntoElement)]
pub struct HeroTable {
    id: ElementId,
    style: StyleRefinement,
    variant: HeroTableVariant,
    surface_opacity: Option<f32>,
    compact: bool,
    columns: Vec<HeroTableColumn>,
    rows: Vec<HeroTableRow>,
    empty_state: Option<AnyElement>,
    footer: Option<AnyElement>,
    scroll: Option<(ScrollHandle, Pixels)>,
}

#[allow(dead_code)]
impl HeroTable {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            variant: HeroTableVariant::Primary,
            surface_opacity: None,
            compact: false,
            columns: Vec::new(),
            rows: Vec::new(),
            empty_state: None,
            footer: None,
            scroll: None,
        }
    }

    pub fn variant(mut self, variant: HeroTableVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn primary(self) -> Self {
        self.variant(HeroTableVariant::Primary)
    }

    pub fn secondary(self) -> Self {
        self.variant(HeroTableVariant::Secondary)
    }

    pub fn surface_opacity(mut self, alpha: f32) -> Self {
        self.surface_opacity = Some(alpha.clamp(0.0, 1.0));
        self
    }

    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn column(mut self, column: HeroTableColumn) -> Self {
        self.columns.push(column);
        self
    }

    pub fn columns(mut self, columns: impl IntoIterator<Item = HeroTableColumn>) -> Self {
        self.columns.extend(columns);
        self
    }

    pub fn row(mut self, row: HeroTableRow) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = HeroTableRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn empty_state(mut self, empty: impl IntoElement) -> Self {
        self.empty_state = Some(empty.into_any_element());
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Enables vertical scrolling inside the table body up to `max_height` with scroll shadows
    /// and an RTL-aware overlay scrollbar.
    pub fn scrollable(mut self, handle: ScrollHandle, max_height: Pixels) -> Self {
        self.scroll = Some((handle, max_height));
        self
    }

    pub(crate) fn resolve_surface_colors(
        variant: HeroTableVariant,
        tokens: &HeroTokens,
        alpha: f32,
    ) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
        match variant {
            HeroTableVariant::Primary => (
                tokens.surface_secondary.opacity(alpha),
                tokens.surface.opacity(alpha),
            ),
            HeroTableVariant::Secondary => (
                tokens.surface_secondary.opacity(alpha),
                gpui_kit::transparent_black(),
            ),
        }
    }
}

impl Styled for HeroTable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroTable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let alpha = self.surface_opacity.unwrap_or_else(|| {
            if tokens.is_dark {
                crate::ui_tweaks::SETTINGS_CARD_OPACITY_DARK
            } else {
                crate::ui_tweaks::SETTINGS_CARD_OPACITY_LIGHT
            }
        });

        let (outer_bg, body_bg) = Self::resolve_surface_colors(self.variant, &tokens, alpha);
        let is_primary = self.variant == HeroTableVariant::Primary;
        let col_gap = if self.compact { px(8.) } else { px(12.) };
        let row_px = if self.compact { px(12.) } else { px(16.) };
        let half_gap = if self.compact { px(-4.) } else { px(-6.) };

        // Snapshot column geometry before moving columns into header rendering so every body row
        // shares the exact same alignment spine to the rendered pixel.
        let col_specs: Vec<(Option<Pixels>, HeroTableAlign)> = self
            .columns
            .iter()
            .map(|col| (col.width, col.align))
            .collect();
        let col_has_label: Vec<bool> = self
            .columns
            .iter()
            .map(|col| !col.label.trim().is_empty())
            .collect();
        let col_count = self.columns.len();

        let header_cells: Vec<AnyElement> = self
            .columns
            .into_iter()
            .enumerate()
            .map(|(idx, col)| {
                let is_active_sort = col.sort_direction.is_some();
                let show_divider = idx + 1 < col_count
                    && col_has_label[idx]
                    && col_has_label[idx + 1];
                let label_text = crate::i18n::rtl_text(col.label.as_ref(), rtl);
                let align = col.align;

                let cell_content: AnyElement = if col.sortable && !col.label.is_empty() {
                    let hovered_state = window.use_keyed_state(
                        (col.id.clone(), "table-col-hover"),
                        cx,
                        |_, _| false,
                    );
                    let is_hovered = *hovered_state.read(cx);
                    let focus_handle = window
                        .use_keyed_state(
                            (col.id.clone(), "table-col-focus"),
                            cx,
                            |_, cx| cx.focus_handle(),
                        )
                        .read(cx)
                        .clone();
                    let focus_visible = focus_handle.is_focused(window)
                        && window.last_input_was_keyboard()
                        && focus_ring_enabled;

                    let fg_target = if is_active_sort || is_hovered {
                        tokens.foreground
                    } else {
                        tokens.muted
                    };
                    let fg = HeroMotion::transition_color(
                        (col.id.clone(), "table-col-fg"),
                        fg_target,
                        HeroMotion::color_smooth(120),
                        window,
                        cx,
                    );
                    let arrow_slug = match col.sort_direction {
                        Some(HeroTableSortDirection::Ascending) => "alt-arrow-up",
                        Some(HeroTableSortDirection::Descending) | None => "alt-arrow-down",
                    };
                    let show_arrow = is_active_sort || is_hovered;
                    let arrow_opacity = if is_active_sort { 0.92 } else { 0.45 };
                    let hs = hovered_state.clone();

                    let mut btn = BaseButton::new(col.id.clone())
                        .tab_stop(true)
                        .track_focus(&focus_handle)
                        .accessibility_label(col.label.clone());
                    if let Some(handler) = col.on_sort {
                        btn = btn.on_click(move |ev, window, cx| handler(ev, window, cx));
                    }

                    btn.h_flex()
                        .flex_row_dir(cx)
                        .items_center()
                        .gap_1()
                        .px_1p5()
                        .py_0p5()
                        .mx(px(-6.))
                        .rounded(tokens.radius.md)
                        .cursor_pointer()
                        .text_xs()
                        .font_medium()
                        .line_height(relative(1.3))
                        .text_color(fg)
                        .when(focus_visible, |this| {
                            this.shadow(tokens.focus_ring_shadows())
                        })
                        .on_hover(move |hovered, _, cx| {
                            hs.update(cx, |h, cx| {
                                if *h != *hovered {
                                    *h = *hovered;
                                    cx.notify();
                                }
                            });
                        })
                        .child(div().truncate().child(label_text))
                        .when(show_arrow, |this| {
                            this.child(
                                crate::icons::solar_linear_icon(arrow_slug)
                                    .size(px(12.))
                                    .flex_shrink_0()
                                    .text_color(fg.opacity(arrow_opacity)),
                            )
                        })
                        .into_any_element()
                } else {
                    div()
                        .text_xs()
                        .font_medium()
                        .line_height(relative(1.3))
                        .text_color(tokens.muted)
                        .truncate()
                        .child(label_text)
                        .into_any_element()
                };

                h_flex()
                    .relative()
                    .items_center()
                    .when_some(col.width, |this, w| this.w(w).flex_shrink_0())
                    .when(col.width.is_none(), |this| this.flex_1().min_w_0())
                    .map(|this| match (align, rtl) {
                        (HeroTableAlign::Start, false) | (HeroTableAlign::End, true) => {
                            this.justify_start()
                        }
                        (HeroTableAlign::End, false) | (HeroTableAlign::Start, true) => {
                            this.justify_end()
                        }
                        (HeroTableAlign::Center, _) => this.justify_center(),
                    })
                    .child(cell_content)
                    .when(show_divider, |this| {
                        this.child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .when(!rtl, |d| d.right(half_gap))
                                .when(rtl, |d| d.left(half_gap))
                                .flex()
                                .items_center()
                                .child(
                                    div()
                                        .w(px(1.))
                                        .h(px(14.))
                                        .rounded_full()
                                        .bg(tokens.separator.opacity(0.65)),
                                ),
                        )
                    })
                    .into_any_element()
            })
            .collect();

        let header = h_flex()
            .flex_row_dir(cx)
            .w_full()
            .px(row_px)
            .py_2p5()
            .gap(col_gap)
            .items_center()
            .when(!is_primary, |this| {
                this.rounded(tokens.radius.xl).bg(outer_bg)
            })
            .children(header_cells);

        let body_content: AnyElement = if self.rows.is_empty() {
            div()
                .w_full()
                .when_some(self.empty_state, |this, empty| this.child(empty))
                .into_any_element()
        } else {
            let row_hover_bg = if tokens.is_dark {
                tokens.default.opacity(0.36)
            } else {
                tokens.default.opacity(0.55)
            };

            let rows_el = v_flex()
                .w_full()
                .children(self.rows.into_iter().enumerate().map(|(ix, row)| {
                    let row_muted = row.muted;
                    let aligned_cells = row.cells.into_iter().enumerate().map(|(c_ix, cell)| {
                        let (col_w, col_align) = col_specs
                            .get(c_ix)
                            .copied()
                            .unwrap_or((None, HeroTableAlign::Start));
                        h_flex()
                            .items_center()
                            .when_some(col_w, |this, w| this.w(w).flex_shrink_0())
                            .when(col_w.is_none(), |this| this.flex_1().min_w_0())
                            .map(|this| match (col_align, rtl) {
                                (HeroTableAlign::Start, false) | (HeroTableAlign::End, true) => {
                                    this.justify_start()
                                }
                                (HeroTableAlign::End, false) | (HeroTableAlign::Start, true) => {
                                    this.justify_end()
                                }
                                (HeroTableAlign::Center, _) => this.justify_center(),
                            })
                            .child(cell)
                    });

                    v_flex()
                        .w_full()
                        .when(ix > 0, |this| {
                            this.child(
                                div()
                                    .w_full()
                                    .px(row_px)
                                    .child(HeroSeparator::horizontal().opacity(0.60)),
                            )
                        })
                        .child(
                            h_flex()
                                .id(row.id)
                                .flex_row_dir(cx)
                                .w_full()
                                .px(row_px)
                                .py_2p5()
                                .gap(col_gap)
                                .items_center()
                                .when(row_muted, |this| this.opacity(0.76))
                                .hover(move |st| st.bg(row_hover_bg))
                                .children(aligned_cells),
                        )
                }));

            if let Some((scroll_handle, max_h)) = self.scroll {
                let wheel_handle = scroll_handle.clone();
                div()
                    .relative()
                    .w_full()
                    .on_scroll(move |_, _, cx| {
                        if wheel_handle.max_offset().y > px(0.5) {
                            cx.stop_propagation();
                        }
                    })
                    .child(
                        div()
                            .id((self.id.clone(), "table-scroll"))
                            .w_full()
                            .max_h(max_h)
                            .overflow_y_scroll()
                            .lock_scroll_axis()
                            .track_scroll(&scroll_handle)
                            .child(rows_el),
                    )
                    .child(HeroScrollShadow::vertical(&scroll_handle).alpha_mask(true))
                    .child(
                        Scrollbar::vertical(&scroll_handle).placement(if rtl {
                            ScrollbarPlacement::BottomLeft
                        } else {
                            ScrollbarPlacement::BottomRight
                        }),
                    )
                    .into_any_element()
            } else {
                rows_el.into_any_element()
            }
        };

        let inner_body = div()
            .w_full()
            .when(is_primary, |this| {
                this.rounded(tokens.radius.xl)
                    .bg(body_bg)
                    .overflow_hidden()
            })
            .child(body_content);

        let footer_el = self.footer.map(|footer| {
            div()
                .w_full()
                .px(row_px)
                .pt_2()
                .pb_1p5()
                .child(footer)
        });

        v_flex()
            .w_full()
            .when(is_primary, |this| {
                this.rounded(px(crate::ui_tweaks::SETTINGS_CARD_RADIUS_PX))
                    .bg(outer_bg)
                    .border_1()
                    .border_color(
                        tokens
                            .border
                            .opacity(crate::ui_tweaks::SETTINGS_BORDER_OPACITY),
                    )
                    .shadow(tokens.surface_shadow())
                    .px_1()
                    .pb_1()
            })
            .refine_style(&self.style)
            .child(header)
            .child(inner_body)
            .when_some(footer_el, |this, footer| this.child(footer))
    }
}
