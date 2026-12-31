use super::*;

pub(super) const MAX_LEVELS: usize = 4;
pub(super) const BASE_MENU_WIDTH: f32 = 220.0;
pub(super) const MIN_SUBMENU_WIDTH: f32 = 120.0;
pub(super) const MIN_EDIT_SUBMENU_WIDTH: f32 = 176.0;
pub(super) const MIN_EDIT_ROOT_WIDTH: f32 = 248.0;
pub(super) const MAX_MENU_WIDTH: f32 = 440.0;
pub(super) const TOP_BAR_HEIGHT: f32 = 54.0;
pub(super) const TOP_BAR_HEIGHT_ICON_ONLY: f32 = 38.0;
pub(super) const TOP_BAR_HEIGHT_COMPACT_ICON_ONLY: f32 = 32.0;
pub(super) const ROW_HEIGHT: f32 = 30.0;
pub(super) const HEADER_HEIGHT: f32 = 24.0;
pub(super) const SEP_HEIGHT: f32 = 7.0;
pub(super) const ROW_GAP: f32 = 2.0;
pub(super) const MENU_PAD_Y: f32 = 4.0;
pub(super) const ROW_MARGIN_X: f32 = 4.0;
pub(super) const SCREEN_MARGIN_Y: f32 = 16.0;
pub(super) const DEFAULT_LOADING_HEIGHT: f32 = 280.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct MenuMetrics {
    pub(super) top_bar_height: f32,
    pub(super) row_height: f32,
    pub(super) sep_height: f32,
    pub(super) row_gap: f32,
    pub(super) menu_pad_y: f32,
    pub(super) row_margin_x: f32,
    pub(super) font_size: f32,
    pub(super) item_radius: f32,
    pub(super) tile_radius: f32,
    pub(super) submenu_overlap: f32,
}

impl MenuMetrics {
    pub(super) const STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        submenu_overlap: SUBMENU_OVERLAP,
    };

    pub(super) const COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::POPUP_ITEM_RADIUS_PX,
        submenu_overlap: SUBMENU_OVERLAP,
    };

    pub(super) const LYNX_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_PX,
        tile_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_PX,
        submenu_overlap: -4.0,
    };

    pub(super) const LYNX_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_COMPACT_PX,
        tile_radius: crate::ui_tweaks::LYNX_POPUP_ITEM_RADIUS_COMPACT_PX,
        submenu_overlap: -4.0,
    };

    pub(super) const LIQUID_GLASS_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 9999.0,
        tile_radius: 14.0,
        submenu_overlap: -6.0,
    };

    pub(super) const LIQUID_GLASS_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 9999.0,
        tile_radius: 11.0,
        submenu_overlap: -6.0,
    };

    pub(super) const SPATIAL_UI_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        // Extra 2px clears the 24px rounded visionOS specular rim.
        menu_pad_y: 6.0,
        row_margin_x: 6.0,
        font_size: 14.0,
        item_radius: 9999.0,
        tile_radius: 15.0,
        submenu_overlap: -7.0,
    };

    pub(super) const SPATIAL_UI_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 5.0,
        row_margin_x: 5.0,
        font_size: 13.0,
        item_radius: 9999.0,
        tile_radius: 12.0,
        submenu_overlap: -6.0,
    };

    pub(super) const M3_EXPRESSIVE_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 15.0,
        tile_radius: 14.0,
        submenu_overlap: -7.0,
    };

    pub(super) const M3_EXPRESSIVE_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 12.5,
        tile_radius: 12.0,
        submenu_overlap: -6.0,
    };

    pub(super) const BENTO_GRID_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        // Extra 2px per side accounts for Bento's outer tray and card 1px borders.
        menu_pad_y: 6.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 8.0,
        tile_radius: crate::ui_tweaks::BENTO_CARD_RADIUS_PX,
        submenu_overlap: -7.0,
    };

    pub(super) const BENTO_GRID_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 5.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 7.0,
        tile_radius: 9.0,
        submenu_overlap: -6.0,
    };

    pub(super) const MINIMALIST_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        font_size: 14.0,
        item_radius: 4.0,
        tile_radius: 4.0,
        submenu_overlap: -2.0,
    };

    pub(super) const MINIMALIST_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 13.0,
        item_radius: 3.0,
        tile_radius: 3.0,
        submenu_overlap: -2.0,
    };

    pub(super) const TERMINAL_MONO_STANDARD: Self = Self {
        top_bar_height: TOP_BAR_HEIGHT,
        row_height: ROW_HEIGHT,
        sep_height: SEP_HEIGHT,
        row_gap: ROW_GAP,
        menu_pad_y: MENU_PAD_Y,
        row_margin_x: ROW_MARGIN_X,
        // Monospace glyphs match Segoe UI 14px optical height at 12.5px.
        font_size: 12.5,
        item_radius: 0.0,
        tile_radius: 0.0,
        submenu_overlap: -2.0,
    };

    pub(super) const TERMINAL_MONO_COMPACT: Self = Self {
        top_bar_height: 46.0,
        row_height: 25.0,
        sep_height: SEP_HEIGHT,
        row_gap: 1.0,
        menu_pad_y: 3.0,
        row_margin_x: ROW_MARGIN_X,
        font_size: 11.5,
        item_radius: 0.0,
        tile_radius: 0.0,
        submenu_overlap: -2.0,
    };

    pub(super) const fn for_style(compact: bool, menu_theme: crate::config::MenuTheme) -> Self {
        match (menu_theme, compact) {
            (crate::config::MenuTheme::Windows11, false) => Self::STANDARD,
            (crate::config::MenuTheme::Windows11, true) => Self::COMPACT,
            (crate::config::MenuTheme::Lynx, false) => Self::LYNX_STANDARD,
            (crate::config::MenuTheme::Lynx, true) => Self::LYNX_COMPACT,
            (crate::config::MenuTheme::LiquidGlass, false) => Self::LIQUID_GLASS_STANDARD,
            (crate::config::MenuTheme::LiquidGlass, true) => Self::LIQUID_GLASS_COMPACT,
            (crate::config::MenuTheme::SpatialUi, false) => Self::SPATIAL_UI_STANDARD,
            (crate::config::MenuTheme::SpatialUi, true) => Self::SPATIAL_UI_COMPACT,
            (crate::config::MenuTheme::Material3Expressive, false) => Self::M3_EXPRESSIVE_STANDARD,
            (crate::config::MenuTheme::Material3Expressive, true) => Self::M3_EXPRESSIVE_COMPACT,
            (crate::config::MenuTheme::BentoGrid, false) => Self::BENTO_GRID_STANDARD,
            (crate::config::MenuTheme::BentoGrid, true) => Self::BENTO_GRID_COMPACT,
            (crate::config::MenuTheme::Minimalist, false) => Self::MINIMALIST_STANDARD,
            (crate::config::MenuTheme::Minimalist, true) => Self::MINIMALIST_COMPACT,
            (crate::config::MenuTheme::TerminalMono, false) => Self::TERMINAL_MONO_STANDARD,
            (crate::config::MenuTheme::TerminalMono, true) => Self::TERMINAL_MONO_COMPACT,
        }
    }

    pub(super) const fn with_quick_bar_icon_only(mut self, compact: bool, icon_only: bool) -> Self {
        if icon_only {
            self.top_bar_height = if compact {
                TOP_BAR_HEIGHT_COMPACT_ICON_ONLY
            } else {
                TOP_BAR_HEIGHT_ICON_ONLY
            };
        }
        self
    }
}
pub(super) const SUBMENU_OVERLAP: f32 = 2.0;

/// `(tray_pad_y, card_gap, card_pad_y, quick_bar_h)` for Bento Grid cards.
/// Keeps `2 * (card_pad_y + 1px border) + card_gap == sep_height + 2 * row_gap`.
pub(super) const fn bento_geometry(compact: bool) -> (f32, f32, f32, f32) {
    if compact {
        (3.0, 4.0, 1.5, 46.0)
    } else {
        (4.0, 5.0, 2.0, TOP_BAR_HEIGHT)
    }
}
pub(super) const SUBMENU_OPEN_DELAY_MS: u64 = crate::ui_tweaks::POPUP_SUBMENU_OPEN_DELAY_MS;
pub(super) const SUBMENU_CLOSE_DELAY_MS: u64 = crate::ui_tweaks::POPUP_SUBMENU_CLOSE_DELAY_MS;
pub(super) const MAX_ICON_CACHE: usize = 256;
pub(super) const EDIT_FOOTER_HEIGHT: f32 = 30.0;
pub(super) const EDIT_FOOTER_HEIGHT_COMPACT: f32 = 26.0;
pub(super) const EDIT_CREATE_ROW_HEIGHT: f32 = 32.0;
pub(super) const EDIT_EMPTY_SUBMENU_HEIGHT: f32 = 44.0;
pub(super) const EDIT_RELEASE_Z_MS: u64 = 320;
pub(super) const DRAG_THRESHOLD_PX: f32 = 4.0;
pub(super) const HOLD_DRAG_DELAY_MS: u64 = crate::ui_tweaks::POPUP_HOLD_DRAG_DELAY_MS;
pub(super) const HOLD_DRAG_CANCEL_PX: f32 = 8.0;
pub(super) const DRAG_SUBMENU_OPEN_DELAY_MS: u64 = crate::ui_tweaks::POPUP_DRAG_SUBMENU_OPEN_DELAY_MS;
pub(super) const CLICK_SUPPRESS_MS: u64 = 160;
pub(super) const EDIT_PILL_H: f32 = 26.0;
pub(super) const EDIT_PILL_PAD: f32 = 12.0;

pub(super) fn edit_pill_width(label: &str) -> f32 {
    (78.0 + label.chars().count() as f32 * 6.5).clamp(102.0, 168.0)
}

pub(super) fn place_edit_pill_rect(
    root_rect: (i32, i32, i32, i32),
    scale: f32,
    work: RECT,
    rtl: bool,
    flip_y: bool,
    pill_w_logical: f32,
) -> (i32, i32, i32, i32) {
    let (rx, ry, rw, rh) = root_rect;
    let vis_w = (pill_w_logical * scale).ceil() as i32;
    let vis_h = (EDIT_PILL_H * scale).ceil() as i32;
    let pad_px = (EDIT_PILL_PAD * scale).round() as i32;
    let half_w = vis_w / 2;
    let half_h = vis_h / 2;

    // Center the visible pill directly on the outer right corner (left corner in RTL).
    let mut vis_x = if rtl {
        rx - half_w
    } else {
        rx + rw - half_w
    };
    let max_x = (work.right - vis_w).max(work.left);
    vis_x = vis_x.clamp(work.left, max_x);

    // Menu above cursor (`flip_y`) -> bottom corner; menu below cursor -> upper corner.
    let top_corner_y = ry - half_h;
    let bottom_corner_y = ry + rh - half_h;
    let vis_y = if flip_y {
        if bottom_corner_y + vis_h <= work.bottom {
            bottom_corner_y
        } else {
            top_corner_y.max(work.top)
        }
    } else if top_corner_y >= work.top {
        top_corner_y
    } else {
        bottom_corner_y.min((work.bottom - vis_h).max(work.top))
    };

    (
        vis_x - pad_px,
        vis_y - pad_px,
        vis_w + pad_px * 2,
        vis_h + pad_px * 2,
    )
}

/// Handle to the pre-warmed cascading popup window pool (root + up to 3 nested submenu levels).
pub type PopupWindow = Entity<PopupCoordinator>;


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeadingLayout {
    /// No icons and no checked items (e.g. Desktop `Sort by`): zero wasted left gutter.
    None,
    /// Either icons or check/radio indicators, but not both.
    Single,
    /// Both check/radio indicators and icons (e.g. `View` submenu).
    CheckAndIcon,
}

pub(super) fn panel_leading_layout(entries: &[MenuEntry]) -> LeadingLayout {
    let mut has_icon = false;
    let mut has_checked = false;
    let mut has_radio = false;
    for entry in entries {
        match entry {
            MenuEntry::Item {
                checked,
                radio,
                icon,
                label,
                ..
            } => {
                if *checked {
                    has_checked = true;
                }
                if *radio {
                    has_radio = true;
                }
                if icon.is_some()
                    || (!*radio && crate::icons::MenuIconKind::from_label(label).is_some())
                {
                    has_icon = true;
                }
            }
            MenuEntry::Submenu { icon, label, .. } => {
                if icon.is_some() || crate::icons::MenuIconKind::from_label(label).is_some() {
                    has_icon = true;
                }
            }
            MenuEntry::Separator | MenuEntry::Header { .. } => {}
        }
    }
    if has_icon && (has_checked || has_radio) {
        LeadingLayout::CheckAndIcon
    } else if has_icon || has_checked {
        LeadingLayout::Single
    } else {
        LeadingLayout::None
    }
}


pub(super) fn estimate_width(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    is_root: bool,
    show_keycaps: bool,
    menu_theme: crate::config::MenuTheme,
    edit_mode: bool,
    quick_bar_icon_only: bool,
    renames: &BTreeMap<String, String>,
) -> f32 {
    let mut w = if edit_mode {
        if is_root {
            MIN_EDIT_ROOT_WIDTH
        } else {
            MIN_EDIT_SUBMENU_WIDTH
        }
    } else if is_root {
        BASE_MENU_WIDTH
    } else {
        MIN_SUBMENU_WIDTH
    };

    if top_actions.len() >= 2 {
        let per_action_w = if quick_bar_icon_only { 42.0 } else { 64.0 };
        w = w.max(top_actions.len() as f32 * per_action_w + 8.0);
    }

    // Card wrappers in Bento need room for border + inner padding + chip; monospace glyphs are wider.
    let (theme_extra_x, base_char_w) = match menu_theme {
        crate::config::MenuTheme::BentoGrid => (12.0, 7.5),
        crate::config::MenuTheme::TerminalMono => (8.0, 8.2),
        _ => (0.0, 7.5),
    };
    let char_w = if edit_mode { base_char_w + 0.5 } else { base_char_w };
    let leading_chrome = theme_extra_x
        + if edit_mode {
            // Grip (14 + 10) + guaranteed icon slot (16 + 10) + row padding/margins/border.
            88.0
        } else {
            match panel_leading_layout(entries) {
                LeadingLayout::None => 32.0,
                LeadingLayout::Single => 56.0,
                LeadingLayout::CheckAndIcon => 82.0,
            }
        };

    for entry in entries {
        let needed = match entry {
            MenuEntry::Item {
                id,
                label,
                shortcut,
                mnemonic,
                ..
            } => {
                let shown = crate::config::display_label_from(renames, label);
                let rename_reset_w = if shown != label { 22.0 } else { 0.0 };
                let trailing_w = if edit_mode { 44.0 + rename_reset_w } else { 0.0 };
                let indent_w = if edit_mode {
                    0.0
                } else {
                    crate::shell_menu::copy_relative_indent_px(*id)
                };
                let sc_w = if edit_mode {
                    0.0
                } else {
                    shortcut
                        .as_deref()
                        .map_or(0.0, |s| s.chars().count() as f32 * 6.5 + 24.0)
                };
                let cap_w = if !edit_mode && show_keycaps && mnemonic.is_some() && shown == label {
                    24.0
                } else {
                    0.0
                };
                leading_chrome
                    + indent_w
                    + trailing_w
                    + shown.chars().count() as f32 * char_w
                    + sc_w
                    + cap_w
            }
            MenuEntry::Submenu {
                label, mnemonic, ..
            } => {
                let shown = crate::config::display_label_from(renames, label);
                let rename_reset_w = if shown != label { 22.0 } else { 0.0 };
                // Extra 20px for chevron, or 64px in edit mode to fit rename + hide/delete + chevron.
                let trailing_w = if edit_mode { 64.0 + rename_reset_w } else { 20.0 };
                let cap_w = if !edit_mode && show_keycaps && mnemonic.is_some() && shown == label {
                    24.0
                } else {
                    0.0
                };
                leading_chrome + trailing_w + shown.chars().count() as f32 * char_w + cap_w
            }
            MenuEntry::Separator | MenuEntry::Header { .. } => 0.0,
        };
        if needed > w {
            w = needed;
        }
    }

    let base_max_w = match menu_theme {
        crate::config::MenuTheme::BentoGrid => MAX_MENU_WIDTH + 12.0,
        crate::config::MenuTheme::TerminalMono => MAX_MENU_WIDTH + 16.0,
        _ => MAX_MENU_WIDTH,
    };
    let max_w = if edit_mode { base_max_w + 48.0 } else { base_max_w };
    let min_w = if edit_mode && !is_root {
        MIN_EDIT_SUBMENU_WIDTH
    } else if edit_mode {
        MIN_EDIT_ROOT_WIDTH
    } else {
        MIN_SUBMENU_WIDTH
    };
    w.clamp(min_w, max_w).ceil()
}

pub(super) fn top_bar_total_height(top_actions: &[TopAction], metrics: MenuMetrics) -> f32 {
    if top_actions.is_empty() {
        0.0
    } else {
        metrics.top_bar_height + metrics.row_gap + metrics.sep_height
    }
}

pub(super) fn can_edit_entries(entries: &[MenuEntry]) -> bool {
    entries
        .iter()
        .filter(|e| !matches!(e, MenuEntry::Separator | MenuEntry::Header { .. }))
        .count()
        >= 2
}

pub(super) fn can_open_edit_mode(
    raw_items: &[MenuEntry],
    raw_top_actions: &[TopAction],
    profile: &crate::config::MenuProfile,
) -> bool {
    can_edit_entries(raw_items)
        || !raw_top_actions.is_empty()
        || !profile.custom_submenus.is_empty()
        || !profile.hidden_items.is_empty()
        || !profile.item_renames.is_empty()
}

pub(super) fn visible_top_actions(
    raw: &[TopAction],
    profile: &crate::config::MenuProfile,
    edit_mode: bool,
) -> Vec<TopAction> {
    if edit_mode || profile.hidden_items.is_empty() {
        raw.to_vec()
    } else {
        raw.iter()
            .filter(|a| !profile.is_item_hidden(&a.label))
            .cloned()
            .collect()
    }
}

pub(super) fn edit_footer_height(compact: bool) -> f32 {
    if compact {
        EDIT_FOOTER_HEIGHT_COMPACT
    } else {
        EDIT_FOOTER_HEIGHT
    }
}

pub(super) fn update_footer_min_width(version: &str) -> f32 {
    let s = crate::i18n::active_language().strings();
    let label_chars = s.tray_update_ready.chars().count()
        + version.chars().count()
        + 4
        + s.update_install_now_btn.chars().count();
    (label_chars as f32 * 7.2 + 64.0).clamp(BASE_MENU_WIDTH, MAX_MENU_WIDTH)
}

pub(super) fn edit_footer_total_height(
    show_footer: bool,
    creating_submenu: bool,
    metrics: MenuMetrics,
    compact: bool,
) -> f32 {
    if show_footer {
        metrics.sep_height
            + edit_footer_height(compact)
            + metrics.row_gap
            + if creating_submenu {
                EDIT_CREATE_ROW_HEIGHT + metrics.row_gap
            } else {
                0.0
            }
    } else {
        0.0
    }
}

pub(super) fn update_footer_total_height(show_update_footer: bool, metrics: MenuMetrics, compact: bool) -> f32 {
    if show_update_footer {
        metrics.sep_height + edit_footer_height(compact) + metrics.row_gap
    } else {
        0.0
    }
}

pub(super) fn edit_list_height(count: usize, metrics: MenuMetrics) -> f32 {
    if count == 0 {
        return EDIT_EMPTY_SUBMENU_HEIGHT;
    }
    count as f32 * metrics.row_height + count.saturating_sub(1) as f32 * metrics.row_gap
}

#[allow(clippy::too_many_arguments)]
pub(super) fn content_height_for_mode(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    metrics: MenuMetrics,
    show_footer: bool,
    show_update_footer: bool,
    edit_mode: bool,
    creating_submenu: bool,
    compact: bool,
) -> f32 {
    let inner: f32 = if edit_mode {
        let count = entries
            .iter()
            .filter(|e| !matches!(e, MenuEntry::Separator | MenuEntry::Header { .. }))
            .count();
        edit_list_height(count, metrics)
    } else {
        let items_h: f32 = entries
            .iter()
            .map(|e| match e {
                MenuEntry::Separator => metrics.sep_height,
                MenuEntry::Header { .. } => HEADER_HEIGHT,
                MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => metrics.row_height,
            })
            .sum();
        items_h + entries.len().saturating_sub(1) as f32 * metrics.row_gap
    };
    let bar = top_bar_total_height(top_actions, metrics);
    let bar_gap = if bar > 0.0 && !entries.is_empty() {
        metrics.row_gap
    } else {
        0.0
    };
    let footer = edit_footer_total_height(show_footer, creating_submenu, metrics, compact)
        + update_footer_total_height(show_update_footer, metrics, compact);
    bar + bar_gap + inner + footer + metrics.menu_pad_y * 2.0
}

pub(super) fn max_menu_height(work: RECT, scale: f32) -> f32 {
    let work_h = (work.bottom - work.top).max(200) as f32 / scale.max(0.5);
    (work_h - SCREEN_MARGIN_Y).max(200.0)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn estimate_height_for_mode(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    max_height: f32,
    metrics: MenuMetrics,
    show_footer: bool,
    show_update_footer: bool,
    edit_mode: bool,
    creating_submenu: bool,
    compact: bool,
) -> f32 {
    content_height_for_mode(
        top_actions,
        entries,
        metrics,
        show_footer,
        show_update_footer,
        edit_mode,
        creating_submenu,
        compact,
    )
    .clamp(metrics.row_height + metrics.menu_pad_y * 2.0, max_height)
}

#[cfg(test)]
pub(super) fn estimate_height(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    max_height: f32,
    metrics: MenuMetrics,
) -> f32 {
    estimate_height_for_mode(
        top_actions,
        entries,
        max_height,
        metrics,
        false,
        false,
        false,
        false,
        false,
    )
}

pub(super) fn row_logical_y(
    top_actions: &[TopAction],
    entries: &[MenuEntry],
    row_idx: usize,
    metrics: MenuMetrics,
    bar_at_bottom: bool,
) -> f32 {
    let mut y = metrics.menu_pad_y;
    if !bar_at_bottom && !top_actions.is_empty() {
        y += top_bar_total_height(top_actions, metrics) + metrics.row_gap;
    }
    for (i, entry) in entries.iter().enumerate() {
        if i == row_idx {
            break;
        }
        y += match entry {
            MenuEntry::Separator => metrics.sep_height,
            MenuEntry::Header { .. } => HEADER_HEIGHT,
            MenuEntry::Item { .. } | MenuEntry::Submenu { .. } => metrics.row_height,
        };
        y += metrics.row_gap;
    }
    y
}

pub(crate) fn monitor_bounds_and_scale(anchor_x: i32, anchor_y: i32) -> (RECT, RECT, f32) {
    let pt = POINT {
        x: anchor_x,
        y: anchor_y,
    };
    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (work, full) = if unsafe { GetMonitorInfoW(monitor, &raw mut info) }.as_bool() {
        (info.rcWork, info.rcMonitor)
    } else {
        let fallback = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        (fallback, fallback)
    };

    let mut dpi_x: u32 = 96;
    let mut dpi_y: u32 = 96;
    let scale = if unsafe {
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi_x, &raw mut dpi_y)
    }
    .is_ok()
        && dpi_x > 0
    {
        dpi_x as f32 / 96.0
    } else {
        1.0
    };
    (work, full, scale)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FlipLock {
    pub(super) flip_x: bool,
    pub(super) flip_y: bool,
}

pub(super) fn place_axis(
    anchor: i32,
    size: i32,
    min: i32,
    max: i32,
    align_end: bool,
    align_center: bool,
    locked_flip: Option<bool>,
) -> (i32, bool) {
    let clamped_max = (max - size).max(min);
    if let Some(flip) = locked_flip {
        let pos = if flip { anchor - size } else { anchor }.clamp(min, clamped_max);
        return (pos, flip);
    }
    if align_end {
        let flip = anchor - size >= min || anchor + size > max;
        let pos = if flip { anchor - size } else { anchor }.clamp(min, clamped_max);
        return (pos, flip);
    }
    if align_center {
        return ((anchor - size / 2).clamp(min, clamped_max), false);
    }
    let flip = anchor + size > max;
    let pos = if flip { anchor - size } else { anchor }.clamp(min, clamped_max);
    (pos, flip)
}

pub(super) fn place_rect(
    anchor_x: i32,
    anchor_y: i32,
    width: i32,
    height: i32,
    work: RECT,
    tpm_align: u32,
    lock: Option<FlipLock>,
) -> (i32, i32, FlipLock) {
    let (x, flip_x) = place_axis(
        anchor_x,
        width,
        work.left,
        work.right,
        (tpm_align & TPM_ALIGN_RIGHT) != 0,
        (tpm_align & TPM_ALIGN_CENTER) != 0,
        lock.map(|l| l.flip_x),
    );
    let (y, flip_y) = place_axis(
        anchor_y,
        height,
        work.top,
        work.bottom,
        (tpm_align & TPM_ALIGN_BOTTOM) != 0,
        (tpm_align & TPM_ALIGN_VCENTER) != 0,
        lock.map(|l| l.flip_y),
    );

    (x, y, FlipLock { flip_x, flip_y })
}

pub(super) fn place_submenu_rect(
    parent_rect: (i32, i32, i32, i32),
    row_top_px: i32,
    child_w: i32,
    child_h: i32,
    overlap_px: i32,
    pad_top_px: i32,
    work: RECT,
    rtl: bool,
) -> (i32, i32) {
    let (px, _py, pw, _ph) = parent_rect;
    let right_x = px + pw - overlap_px;
    let left_x = px - child_w + overlap_px;
    let x = if rtl {
        if left_x >= work.left {
            left_x
        } else if right_x + child_w <= work.right {
            right_x
        } else {
            let max_x = (work.right - child_w).max(work.left);
            if (px - work.left) >= (work.right - (px + pw)) {
                left_x.clamp(work.left, max_x)
            } else {
                right_x.clamp(work.left, max_x)
            }
        }
    } else if right_x + child_w <= work.right {
        right_x
    } else if left_x >= work.left {
        left_x
    } else {
        let max_x = (work.right - child_w).max(work.left);
        if (work.right - (px + pw)) >= (px - work.left) {
            right_x.clamp(work.left, max_x)
        } else {
            left_x.clamp(work.left, max_x)
        }
    };
    let max_y = (work.bottom - child_h).max(work.top);
    let y = (row_top_px - pad_top_px).clamp(work.top, max_y);
    (x, y)
}

pub(super) fn first_selectable(items: &[MenuEntry]) -> Option<usize> {
    items.iter().position(|e| match e {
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
}

pub(super) fn entry_label(entry: &MenuEntry) -> Option<&str> {
    match entry {
        MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => Some(label.as_str()),
        MenuEntry::Separator | MenuEntry::Header { .. } => None,
    }
}

pub(super) struct PanelSlot {
    pub(super) handle: WindowHandle<MenuPanelView>,
    pub(super) hwnd_raw: isize,
    pub(super) win_gen: Arc<AtomicU64>,
    pub(super) rendered_version: Arc<AtomicU64>,
    pub(super) pending_uncloak: Arc<AtomicU64>,
    pub(super) pending_activate: Arc<AtomicBool>,
    pub(super) scroll: Option<ScrollHandle>,
}

#[derive(Clone)]
pub(super) struct EditRow {
    pub(super) uid: u64,
    pub(super) key: String,
    pub(super) label: String,
    pub(super) display_label: String,
    pub(super) is_submenu: bool,
    pub(super) hidden: bool,
    pub(super) entry: MenuEntry,
    pub(super) image: Option<Arc<RenderImage>>,
}

#[derive(Clone)]
pub(super) struct DragReorderState {
    pub(super) source_level: usize,
    pub(super) uid: u64,
    pub(super) key: String,
    pub(super) is_submenu: bool,
    pub(super) current_idx: usize,
    pub(super) start_screen: (i32, i32),
    pub(super) current_screen: (i32, i32),
    pub(super) origin_slot_y: f32,
    pub(super) moved: bool,
    pub(super) target_level: usize,
    pub(super) insert_idx: usize,
    /// `(panel_level, target_submenu_path)` when hovering the middle 50% of a submenu row.
    pub(super) drop_into_submenu: Option<(usize, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NormalRowSlot {
    /// Index into `panel.items`.
    pub(super) item_idx: usize,
    /// Index among non-separator entries (matches `menu_keys` order).
    pub(super) logical_idx: usize,
    pub(super) key: String,
    /// Top offset (logical px) relative to the scrollable `list` container's top edge.
    pub(super) y: f32,
    pub(super) h: f32,
    pub(super) is_submenu: bool,
}

pub(super) fn normal_row_slots(
    top_actions: &[TopAction],
    items: &[MenuEntry],
    metrics: MenuMetrics,
    bar_at_bottom: bool,
    menu_theme: crate::config::MenuTheme,
    compact: bool,
) -> (Vec<NormalRowSlot>, f32) {
    let mut slots = Vec::with_capacity(items.len());
    let mut logical_idx = 0usize;

    if menu_theme == crate::config::MenuTheme::BentoGrid {
        let (tray_pad_y, card_gap, card_pad_y, _) = bento_geometry(compact);
        let quick_bar_h = metrics.top_bar_height;
        let mut y = tray_pad_y;
        if !bar_at_bottom && !top_actions.is_empty() {
            y += quick_bar_h + card_gap;
        }
        let mut in_card = false;
        for (i, entry) in items.iter().enumerate() {
            match entry {
                MenuEntry::Separator => {
                    if in_card {
                        y += card_pad_y + 1.0 + card_gap;
                        in_card = false;
                    }
                }
                MenuEntry::Header { .. } => {
                    if !in_card {
                        y += 1.0 + card_pad_y;
                        in_card = true;
                    } else {
                        y += metrics.row_gap;
                    }
                    y += HEADER_HEIGHT;
                }
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    if !in_card {
                        y += 1.0 + card_pad_y;
                        in_card = true;
                    } else {
                        y += metrics.row_gap;
                    }
                    slots.push(NormalRowSlot {
                        item_idx: i,
                        logical_idx,
                        key: crate::config::normalize_item_key(label),
                        y,
                        h: metrics.row_height,
                        is_submenu: matches!(entry, MenuEntry::Submenu { .. }),
                    });
                    logical_idx += 1;
                    y += metrics.row_height;
                }
            }
        }
        if in_card {
            y += card_pad_y + 1.0;
        }
        if bar_at_bottom && !top_actions.is_empty() {
            y += card_gap + quick_bar_h;
        }
        return (slots, y + tray_pad_y);
    }

    let mut y = metrics.menu_pad_y;
    if !bar_at_bottom && !top_actions.is_empty() {
        y += metrics.top_bar_height + metrics.row_gap;
        if !items.is_empty() {
            y += metrics.sep_height + metrics.row_gap;
        }
    }
    for (i, entry) in items.iter().enumerate() {
        if i > 0 {
            y += metrics.row_gap;
        }
        match entry {
            MenuEntry::Separator => {
                y += metrics.sep_height;
            }
            MenuEntry::Header { .. } => {
                y += HEADER_HEIGHT;
            }
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                slots.push(NormalRowSlot {
                    item_idx: i,
                    logical_idx,
                    key: crate::config::normalize_item_key(label),
                    y,
                    h: metrics.row_height,
                    is_submenu: matches!(entry, MenuEntry::Submenu { .. }),
                });
                logical_idx += 1;
                y += metrics.row_height;
            }
        }
    }
    if bar_at_bottom && !top_actions.is_empty() {
        if !items.is_empty() {
            y += metrics.row_gap + metrics.sep_height;
        }
        y += metrics.row_gap + metrics.top_bar_height;
    }
    (slots, y + metrics.menu_pad_y)
}

pub(super) fn insert_slot_from_y(slots: &[NormalRowSlot], local_y: f32) -> usize {
    for slot in slots {
        if local_y < slot.y + slot.h * 0.5 {
            return slot.logical_idx;
        }
    }
    slots.len()
}

pub(super) fn insert_line_y(slots: &[NormalRowSlot], insert_idx: usize) -> Option<f32> {
    if slots.is_empty() {
        return None;
    }
    if insert_idx == 0 {
        return Some((slots[0].y - 1.0).max(1.0));
    }
    if insert_idx >= slots.len() {
        let last = &slots[slots.len() - 1];
        return Some(last.y + last.h + 1.0);
    }
    let prev = &slots[insert_idx - 1];
    let next = &slots[insert_idx];
    Some((prev.y + prev.h + next.y) * 0.5 - 1.0)
}

/// Moves the element at `from` so it sits immediately before `insert_before` (in pre-removal indices).
/// Returns `false` if the move is a no-op or out of range.
pub(super) fn apply_insert_move<T>(items: &mut Vec<T>, from: usize, insert_before: usize) -> bool {
    if from >= items.len() {
        return false;
    }
    let target = insert_before.min(items.len());
    if target == from || target == from + 1 {
        return false;
    }
    let item = items.remove(from);
    let dst = if from < target { target - 1 } else { target };
    items.insert(dst, item);
    true
}

pub(super) fn build_edit_rows(
    items: &[MenuEntry],
    images: &[Option<Arc<RenderImage>>],
    profile: &crate::config::MenuProfile,
) -> Vec<EditRow> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut rows = Vec::with_capacity(items.len());
    for (i, entry) in items.iter().enumerate() {
        if matches!(entry, MenuEntry::Separator) {
            continue;
        }
        let label = entry_label(entry).unwrap_or_default().to_string();
        let display_label = profile.display_label(&label).to_string();
        let key = crate::config::normalize_item_key(&label);
        let is_submenu = matches!(entry, MenuEntry::Submenu { .. });
        let hidden = profile.is_item_hidden(&label);
        let occ = counts.entry(key.clone()).or_insert(0);
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        occ.hash(&mut hasher);
        *occ += 1;
        rows.push(EditRow {
            uid: hasher.finish(),
            key,
            label,
            display_label,
            is_submenu,
            hidden,
            entry: entry.clone(),
            image: images.get(i).and_then(|img| img.clone()),
        });
    }
    rows
}


pub(super) fn submenu_path_key(levels: &[OpenLevel], level: usize) -> Option<String> {
    if level == 0 {
        return None;
    }
    let parts: Vec<String> = levels
        .iter()
        .skip(1)
        .take(level)
        .filter_map(|lvl| lvl.submenu_label.as_deref())
        .map(crate::config::normalize_item_key)
        .filter(|s| !s.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(" > "))
}

