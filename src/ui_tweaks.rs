//! Global UI tweaks — edit the constants below and rebuild to tune LynxMenu's look and feel.
//!
//! These are developer/owner constants (not exposed in the end-user settings UI).

use gpui_kit::component::Theme;
use gpui_kit::{
    AnimationExt as _, AnyElement, App, Div, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, SpringAnimation, SpringConfig, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, px, transparent_black,
};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
};

// ---------------------------------------------------------------------------
// Corner radius & rounding
// ---------------------------------------------------------------------------

/// Global corner radius (px) matching HeroUI `--radius` (`0.5rem` = 8px).
pub const CORNER_RADIUS_PX: f32 = 8.0;

// ---------------------------------------------------------------------------
// Brand & preset colors (shared by ColorSwatchPicker & ColorPicker)
// ---------------------------------------------------------------------------

/// Brand blue from LynxHub (`src/renderer/mainWindow/index.css` `:root --color-LynxBlue: oklch(0.705 0.169 242.482)`).
pub const LYNX_BLUE_RGB: [u8; 3] = [0x00, 0xA9, 0xFF];
/// Brand purple from LynxHub (`src/renderer/mainWindow/index.css` `.dark --color-LynxPurple: oklch(0.581 0.299 307.027)`).
pub const LYNX_PURPLE_RGB: [u8; 3] = [0xAA, 0x00, 0xFF];
/// Brand orange from LynxHub (`src/renderer/mainWindow/index.css` `--color-LynxOrange: #ff5f00`).
pub const LYNX_ORANGE_RGB: [u8; 3] = [0xFF, 0x5F, 0x00];
/// Discord brand Blurple hover accent for the sidebar social icon.
pub const DISCORD_BRAND_RGB: [u8; 3] = [0x58, 0x65, 0xF2];

/// Seven default color presets: 3 LynxHub brand colors + 4 balanced HeroUI v3 hues.
pub const DEFAULT_PRESET_COLORS: [[u8; 3]; 7] = [
    LYNX_BLUE_RGB,
    LYNX_PURPLE_RGB,
    LYNX_ORANGE_RGB,
    [0xF4, 0x3F, 0x5E], // Rose
    [0xEA, 0xB3, 0x08], // Amber
    [0x84, 0xCC, 0x16], // Lime
    [0x10, 0xB9, 0x81], // Emerald
];

/// Corner radius (px) for grouped HeroUI settings cards (`--radius-2xl`, concentric with 12px inner controls).
pub const SETTINGS_CARD_RADIUS_PX: f32 = 16.0;

/// Animation duration (ms) for `HeroDisclosure` vertical height/opacity reveal.
pub const DISCLOSURE_ANIM_MS: u64 = 200;

/// Animation duration (ms) for `HeroRadioCard` border/fill selection transitions.
pub const RADIO_CARD_ANIM_MS: u64 = 150;

/// Animation duration (ms) for `HeroToggleButtonGroup` button hover/selection transitions.
pub const TOGGLE_GROUP_ANIM_MS: u64 = 120;

/// Animation duration (ms) for directional Settings sub-page enter transitions.
pub const SUBPAGE_TRANSITION_MS: u64 = 180;

/// Width (px) for the calm vertical modified-from-default edge/header bar.
pub const MODIFIED_BAR_WIDTH_PX: f32 = 2.5;

/// Resting height (px) for the vertical modified bar on settings rows (clears 16px card corners).
pub const MODIFIED_BAR_ROW_HEIGHT_PX: f32 = 22.0;

/// Resting height (px) for the inline vertical modified bar beside section/block titles.
pub const MODIFIED_BAR_HEADER_HEIGHT_PX: f32 = 12.0;

/// Resting accent opacity for the modified bar in dark mode.
pub const MODIFIED_BAR_REST_OPACITY_DARK: f32 = 0.58;

/// Resting accent opacity for the modified bar in light mode.
pub const MODIFIED_BAR_REST_OPACITY_LIGHT: f32 = 0.62;

/// Hover accent opacity for the modified bar.
pub const MODIFIED_BAR_HOVER_OPACITY: f32 = 0.92;

/// Diameter (px) of the floating circular reset button revealed when hovering a resettable bar.
pub const MODIFIED_BAR_RESET_SIZE_PX: f32 = 18.0;

/// Enter animation duration (ms) when a setting leaves its default value.
pub const MODIFIED_BAR_ENTER_MS: u64 = 190;

/// Exit animation duration (ms) when a setting returns to its default value.
pub const MODIFIED_BAR_EXIT_MS: u64 = 140;

/// Sidebar expanded width (px) in the Settings window.
pub const SIDEBAR_WIDTH_PX: f32 = 260.0;

/// Sidebar collapsed icon-rail width (px) in the Settings window.
pub const SIDEBAR_COLLAPSED_WIDTH_PX: f32 = 64.0;

/// Sidebar collapse/expand width animation duration (ms).
pub const SIDEBAR_COLLAPSE_ANIM_MS: u64 = 220;

/// Corner radius (px) for the elevated main content surface top-start corner (`--radius-xl`).
pub const MAIN_PANE_CORNER_RADIUS_PX: f32 = 12.0;

/// Global large corner radius (px) for HeroUI dialogs, notifications, and large overlays.
pub const CORNER_RADIUS_LG_PX: f32 = 24.0;

/// Threshold (microseconds) above which a shell extension load time shows a warning badge.
pub const EXT_TIMING_SLOW_US: u64 = 30_000;
/// Threshold (microseconds) above which a shell extension load time shows a danger badge.
pub const EXT_TIMING_VERY_SLOW_US: u64 = 100_000;
/// Maximum height (px) for the scrollable shell extensions table body on tall windows.
pub const EXT_TIMING_LIST_MAX_HEIGHT_PX: f32 = 520.0;

/// Corner radius (px) for context menu items, submenu items, top-bar buttons, and keycaps.
pub const POPUP_ITEM_RADIUS_PX: f32 = 8.0;

/// Corner radius (px) for Lynx (HeroUI-inspired) context menu items in Standard density.
/// Kept <= 8px (`DWMWCP_ROUND`) so top/bottom row highlights stay concentric inside the frame.
pub const LYNX_POPUP_ITEM_RADIUS_PX: f32 = 8.0;

/// Corner radius (px) for Lynx (HeroUI-inspired) context menu items in Compact density.
pub const LYNX_POPUP_ITEM_RADIUS_COMPACT_PX: f32 = 7.0;

/// Corner radius (px) for Material 3 Expressive popup menu container (concentric with 4px inset + 15px pill rows).
pub const M3_EXPRESSIVE_PANEL_RADIUS_PX: f32 = 19.0;

/// Corner radius (px) for the Bento Grid outer tray (concentric with 4px inset + 10px inner cards).
pub const BENTO_TRAY_RADIUS_PX: f32 = 14.0;

/// Corner radius (px) for each Bento Grid section card & quick-action tile module.
pub const BENTO_CARD_RADIUS_PX: f32 = 10.0;

/// Corner radius (px) for Minimalist / Calm UI popup frame (crisp, quiet architectural corners).
pub const MINIMALIST_PANEL_RADIUS_PX: f32 = 6.0;

/// Underdamped Material 3 Expressive fast spatial spring (`zeta ~ 0.50`) for pill shape morphing.
pub fn m3_expressive_spring() -> SpringConfig {
    SpringConfig::new(480.0, 22.0, 1.0)
}

/// Windows 11 DWM corner style for the context menu popup window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum PopupWindowRounding {
    /// Standard Windows 11 8px rounded corners (`DWMWCP_ROUND`).
    Round,
    /// Subtle 4px rounded corners (`DWMWCP_ROUNDSMALL`).
    RoundSmall,
    /// Square corners (`DWMWCP_DONOTROUND`).
    DoNotRound,
}

impl PopupWindowRounding {
    pub const fn dwm_preference(self) -> DWM_WINDOW_CORNER_PREFERENCE {
        match self {
            Self::Round => DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0),
            Self::RoundSmall => DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUNDSMALL.0),
            Self::DoNotRound => DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_DONOTROUND.0),
        }
    }
}

pub const POPUP_WINDOW_ROUNDING: PopupWindowRounding = PopupWindowRounding::Round;

// ---------------------------------------------------------------------------
// Hover background animation (in & out speeds) & highlight opacity
// ---------------------------------------------------------------------------

/// Duration (ms) for hover background color to animate IN (`0` = instant).
pub const HOVER_IN_MS: u64 = 25;

/// Duration (ms) for hover background color to animate OUT (`0` = instant).
pub const HOVER_OUT_MS: u64 = 50;

/// Context menu item hover highlight opacity in dark mode (`0.0`..`1.0`).
pub const POPUP_HOVER_OPACITY_DARK: f32 = 0.08;

/// Context menu item hover highlight opacity in light mode (`0.0`..`1.0`).
pub const POPUP_HOVER_OPACITY_LIGHT: f32 = 0.05;

/// Lynx theme menu item hover pill opacity (`--overlay-foreground` tint over Acrylic) in dark mode.
pub const LYNX_POPUP_HOVER_OPACITY_DARK: f32 = 0.11;

/// Lynx theme menu item hover pill opacity (`--overlay-foreground` tint over Acrylic) in light mode.
pub const LYNX_POPUP_HOVER_OPACITY_LIGHT: f32 = 0.075;

// ---------------------------------------------------------------------------
// Useful global UI tweaks
// ---------------------------------------------------------------------------

/// Base font size (px) for the Settings window.
pub const BASE_FONT_SIZE_PX: f32 = 16.0;

/// Whether keyboard-focused controls draw an outer focus ring.
pub const FOCUS_RING_ENABLED: bool = true;

/// Hover delay (ms) before opening a cascading submenu.
pub const POPUP_SUBMENU_OPEN_DELAY_MS: u64 = 75;

/// Hover delay (ms) before closing an open submenu when moving off its parent row.
pub const POPUP_SUBMENU_CLOSE_DELAY_MS: u64 = 160;

/// Press-and-hold delay (ms) before starting drag-and-drop reorder without entering Edit Mode.
pub const POPUP_HOLD_DRAG_DELAY_MS: u64 = 450;

/// Hover delay (ms) before spring-opening a submenu while dragging an item over it.
pub const POPUP_DRAG_SUBMENU_OPEN_DELAY_MS: u64 = 400;

/// Context menu separator line opacity in dark mode.
pub const POPUP_DIVIDER_OPACITY_DARK: f32 = 0.09;

/// Context menu separator line opacity in light mode.
pub const POPUP_DIVIDER_OPACITY_LIGHT: f32 = 0.08;

/// Lynx theme inset separator opacity (`--overlay-foreground` hairline over Acrylic) in dark mode.
pub const LYNX_POPUP_SEPARATOR_OPACITY_DARK: f32 = 0.10;

/// Lynx theme inset separator opacity (`--overlay-foreground` hairline over Acrylic) in light mode.
pub const LYNX_POPUP_SEPARATOR_OPACITY_LIGHT: f32 = 0.09;

/// Settings card surface opacity in dark mode (scaled by user Window Opacity).
pub const SETTINGS_CARD_OPACITY_DARK: f32 = 0.72;

/// Settings card surface opacity in light mode (scaled by user Window Opacity).
pub const SETTINGS_CARD_OPACITY_LIGHT: f32 = 0.88;

/// Settings card border opacity.
pub const SETTINGS_BORDER_OPACITY: f32 = 0.65;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Applies global HeroUI theme tokens (`radius`, `radius_lg`, `font_size`, `focus_ring`, and palette).
pub fn apply_theme(theme: &mut Theme) {
    theme.radius = px(CORNER_RADIUS_PX);
    theme.radius_lg = px(CORNER_RADIUS_LG_PX);
    theme.font_size = px(BASE_FONT_SIZE_PX);
    theme.focus_ring = FOCUS_RING_ENABLED;
    crate::heroui::apply_to_gpui_theme(theme);
}

/// Critically damped spring tuned to settle in approximately `ms` milliseconds.
fn spring_for_ms(ms: u64) -> SpringConfig {
    let secs = (ms.max(1) as f32) / 1000.0;
    let omega = 8.5 / secs;
    SpringConfig::new(omega * omega, 2.0 * omega, 1.0)
}

/// Animates `hover_bg`, an optional 1px `hover_rim`, and an optional `(rest_radius, hover_radius)`
/// shape morph (using Material 3 Expressive's underdamped spring when morphing) cleanly on hover.
#[allow(clippy::too_many_arguments)]
pub fn animated_hover_surface(
    el: Stateful<Div>,
    id: impl Into<ElementId>,
    hover_bg: Hsla,
    hover_rim: Option<Hsla>,
    morph_radius: Option<(f32, f32)>,
    force_active: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let el = if hover_rim.is_some() {
        el.border_1().border_color(transparent_black())
    } else {
        el
    };
    if HOVER_IN_MS == 0 && HOVER_OUT_MS == 0 && morph_radius.is_none() {
        let el = el
            .bg(if force_active {
                hover_bg
            } else {
                transparent_black()
            })
            .hover(move |s| {
                let s = s.bg(hover_bg);
                if let Some(rim) = hover_rim {
                    s.border_color(rim)
                } else {
                    s
                }
            });
        return if let Some(rim) = hover_rim
            && force_active
        {
            el.border_color(rim).into_any_element()
        } else {
            el.into_any_element()
        };
    }

    let id = id.into();
    let hover_state = window.use_keyed_state(id.clone(), cx, |_, _| false);
    let is_hovered = *hover_state.read(cx) || force_active;
    let spring_cfg = if morph_radius.is_some() {
        m3_expressive_spring()
    } else {
        let duration_ms = if is_hovered {
            HOVER_IN_MS
        } else {
            HOVER_OUT_MS
        };
        spring_for_ms(duration_ms)
    };
    let target = if is_hovered { 1.0_f32 } else { 0.0_f32 };
    let spring = SpringAnimation::new(spring_cfg).to(target);

    el.on_hover(move |hovered, _, cx| {
        hover_state.update(cx, |state, cx| {
            if *state != *hovered {
                *state = *hovered;
                cx.notify();
            }
        });
    })
    .with_spring(id, spring, move |this, raw_t| {
        let color_t = raw_t.clamp(0.0, 1.0);
        let this = this.bg(hover_bg.opacity(color_t));
        let this = if let Some(rim) = hover_rim {
            this.border_color(rim.opacity(color_t))
        } else {
            this
        };
        if let Some((r0, r1)) = morph_radius {
            let r = (r0 + (r1 - r0) * raw_t).clamp(r0.min(r1), r0.max(r1) + 4.0);
            this.rounded(px(r))
        } else {
            this
        }
    })
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_for_ms_is_critically_damped_and_finite() {
        for ms in [0, 1, 75, 150, 300] {
            let cfg = spring_for_ms(ms);
            assert!(cfg.stiffness.is_finite() && cfg.stiffness > 0.0);
            assert!(cfg.damping.is_finite() && cfg.damping > 0.0);
            let (_, zeta) = cfg.canonical();
            assert!(
                (zeta - 1.0).abs() < 1e-4,
                "expected critical damping, got {zeta}"
            );
        }
    }
}
