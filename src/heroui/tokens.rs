use std::time::Duration;

use gpui_kit::base::animation::cubic_bezier;
use gpui_kit::base::motion::{Easing, Interpolate, Spring, Transition, transition};
use gpui_kit::component::{Colorize as _, Theme};
use gpui_kit::{App, BoxShadow, Hsla, Pixels, Rgba, Window, hsla, px};

/// Converts CSS `oklch(L C H)` (L in `0.0..=1.0`, C >= `0.0`, H in degrees) to GPUI `Hsla`.
pub fn oklch(l: f32, c: f32, h_deg: f32) -> Hsla {
    let h_rad = h_deg.to_radians();
    let a = c * h_rad.cos();
    let b = c * h_rad.sin();

    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l_lin = l_ * l_ * l_;
    let m_lin = m_ * m_ * m_;
    let s_lin = s_ * s_ * s_;

    let r_lin = 4.076_741_7 * l_lin - 3.307_711_6 * m_lin + 0.230_969_94 * s_lin;
    let g_lin = -1.268_438 * l_lin + 2.609_757_4 * m_lin - 0.341_319_4 * s_lin;
    let b_lin = -0.004_196_086_3 * l_lin - 0.703_418_6 * m_lin + 1.707_614_7 * s_lin;

    let to_srgb = |u: f32| -> f32 {
        let u = u.clamp(0.0, 1.0);
        if u <= 0.003_130_8 {
            12.92 * u
        } else {
            1.055 * u.powf(1.0 / 2.4) - 0.055
        }
    };

    Rgba {
        r: to_srgb(r_lin),
        g: to_srgb(g_lin),
        b: to_srgb(b_lin),
        a: 1.0,
    }
    .into()
}

/// Mixes two opaque or translucent colors in OKLab using CSS `color-mix(in oklab, a pa, b pb)` weights.
pub(crate) fn mix_weighted(a: Hsla, wa: f32, b: Hsla, wb: f32) -> Hsla {
    let total = (wa + wb).max(1e-5);
    a.mix_oklab(b, (wa / total).clamp(0.0, 1.0))
}

/// HeroUI v3 radius scale derived from `--radius: 0.5rem` (`8px`).
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct HeroRadius {
    pub sm: Pixels,
    pub md: Pixels,
    pub lg: Pixels,
    pub xl: Pixels,
    pub field: Pixels,
    pub xxl: Pixels,
    pub xxxl: Pixels,
    pub full: Pixels,
}

impl Default for HeroRadius {
    fn default() -> Self {
        let base = 8.0_f32;
        Self {
            sm: px(base * 0.5),   // 4px
            md: px(base * 0.75),  // 6px
            lg: px(base * 1.0),   // 8px
            xl: px(base * 1.5),   // 12px
            field: px(base * 1.5),
            xxl: px(base * 2.0),  // 16px
            xxxl: px(base * 3.0), // 24px
            full: px(9999.0),
        }
    }
}

/// Complete HeroUI v3 semantic color and surface token palette.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct HeroTokens {
    pub is_dark: bool,
    pub radius: HeroRadius,
    pub disabled_opacity: f32,

    // Primitives
    pub white: Hsla,
    pub black: Hsla,
    pub snow: Hsla,
    pub eclipse: Hsla,

    // Canvas & text
    pub background: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub link: Hsla,

    // Surfaces
    pub surface: Hsla,
    pub surface_foreground: Hsla,
    pub surface_hover: Hsla,
    pub surface_secondary: Hsla,
    pub surface_secondary_foreground: Hsla,
    pub surface_tertiary: Hsla,
    pub surface_tertiary_foreground: Hsla,

    // Overlays
    pub overlay: Hsla,
    pub overlay_foreground: Hsla,
    pub backdrop: Hsla,

    // Neutral fills
    pub default: Hsla,
    pub default_foreground: Hsla,
    pub default_hover: Hsla,
    pub default_soft: Hsla,
    pub default_soft_foreground: Hsla,
    pub default_soft_hover: Hsla,
    pub segment: Hsla,
    pub segment_foreground: Hsla,
    pub fill: Hsla,
    pub fill_hover: Hsla,

    // Accent & status
    pub accent: Hsla,
    pub accent_foreground: Hsla,
    pub accent_hover: Hsla,
    pub accent_soft: Hsla,
    pub accent_soft_foreground: Hsla,
    pub accent_soft_hover: Hsla,

    pub success: Hsla,
    pub success_foreground: Hsla,
    pub success_hover: Hsla,
    pub success_soft: Hsla,
    pub success_soft_foreground: Hsla,
    pub success_soft_hover: Hsla,

    pub warning: Hsla,
    pub warning_foreground: Hsla,
    pub warning_hover: Hsla,
    pub warning_soft: Hsla,
    pub warning_soft_foreground: Hsla,
    pub warning_soft_hover: Hsla,

    pub danger: Hsla,
    pub danger_foreground: Hsla,
    pub danger_hover: Hsla,
    pub danger_soft: Hsla,
    pub danger_soft_foreground: Hsla,
    pub danger_soft_hover: Hsla,

    pub new_item: Hsla,
    pub new_item_foreground: Hsla,
    pub new_item_soft: Hsla,
    pub new_item_soft_foreground: Hsla,

    // Form fields
    pub field_background: Hsla,
    pub field_foreground: Hsla,
    pub field_placeholder: Hsla,
    pub field_hover: Hsla,
    pub field_focus: Hsla,
    pub field_border_hover: Hsla,
    pub field_border_focus: Hsla,

    // Lines & focus
    pub border: Hsla,
    pub border_secondary: Hsla,
    pub border_tertiary: Hsla,
    pub separator: Hsla,
    pub separator_secondary: Hsla,
    pub separator_tertiary: Hsla,
    pub focus: Hsla,
}

impl HeroTokens {
    pub fn for_theme(theme: &Theme) -> Self {
        if theme.is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn light() -> Self {
        let white = oklch(1.0, 0.0, 0.0);
        let black = oklch(0.0, 0.0, 0.0);
        let snow = oklch(0.9911, 0.0, 0.0);
        let eclipse = oklch(0.2103, 0.0059, 285.89);

        let background = oklch(0.9702, 0.0, 0.0);
        let foreground = eclipse;
        let muted = oklch(0.5517, 0.0138, 285.94);

        let surface = white;
        let surface_foreground = foreground;
        let surface_secondary = oklch(0.9524, 0.0013, 286.37);
        let surface_tertiary = oklch(0.9373, 0.0013, 286.37);

        let overlay = white;
        let default = oklch(0.94, 0.001, 286.375);
        let default_foreground = eclipse;

        let field_background = white;
        let field_foreground = oklch(0.2103, 0.0059, 285.89);

        let accent = oklch(0.6204, 0.195, 253.83);
        let accent_foreground = snow;
        let success = oklch(0.7329, 0.1935, 150.81);
        let success_foreground = eclipse;
        let warning = oklch(0.7819, 0.1585, 72.33);
        let warning_foreground = eclipse;
        let danger = oklch(0.6532, 0.2328, 25.74);
        let danger_foreground = snow;
        // Matches LynxHub `:root --color-LynxPurple`.
        let new_item = oklch(0.636, 0.305, 319.947);
        let new_item_foreground = snow;

        let segment = white;
        let segment_foreground = eclipse;

        let border = oklch(0.90, 0.004, 286.32);
        let separator = oklch(0.92, 0.004, 286.32);

        Self {
            is_dark: false,
            radius: HeroRadius::default(),
            disabled_opacity: 0.5,
            white,
            black,
            snow,
            eclipse,
            background,
            foreground,
            muted,
            link: foreground,
            surface,
            surface_foreground,
            surface_hover: mix_weighted(surface, 92.0, surface_foreground, 8.0),
            surface_secondary,
            surface_secondary_foreground: foreground,
            surface_tertiary,
            surface_tertiary_foreground: foreground,
            overlay,
            overlay_foreground: foreground,
            backdrop: hsla(0.0, 0.0, 0.0, 0.5),
            default,
            default_foreground,
            default_hover: mix_weighted(default, 96.0, default_foreground, 4.0),
            default_soft: default.opacity(0.50),
            default_soft_foreground: default_foreground,
            default_soft_hover: default.opacity(0.60),
            segment,
            segment_foreground,
            fill: foreground.opacity(0.045),
            fill_hover: foreground.opacity(0.07),
            accent,
            accent_foreground,
            accent_hover: mix_weighted(accent, 90.0, accent_foreground, 10.0),
            accent_soft: accent.opacity(0.15),
            accent_soft_foreground: mix_weighted(accent, 70.0, foreground, 30.0),
            accent_soft_hover: accent.opacity(0.20),
            success,
            success_foreground,
            success_hover: mix_weighted(success, 90.0, success_foreground, 10.0),
            success_soft: success.opacity(0.15),
            success_soft_foreground: mix_weighted(success, 80.0, foreground, 60.0),
            success_soft_hover: success.opacity(0.20),
            warning,
            warning_foreground,
            warning_hover: mix_weighted(warning, 90.0, warning_foreground, 10.0),
            warning_soft: warning.opacity(0.15),
            warning_soft_foreground: mix_weighted(warning, 80.0, foreground, 70.0),
            warning_soft_hover: warning.opacity(0.20),
            danger,
            danger_foreground,
            danger_hover: mix_weighted(danger, 90.0, danger_foreground, 10.0),
            danger_soft: danger.opacity(0.15),
            danger_soft_foreground: mix_weighted(danger, 70.0, foreground, 40.0),
            danger_soft_hover: danger.opacity(0.20),
            new_item,
            new_item_foreground,
            new_item_soft: new_item.opacity(0.16),
            new_item_soft_foreground: mix_weighted(new_item, 90.0, foreground, 10.0),
            field_background,
            field_foreground,
            field_placeholder: muted,
            field_hover: mix_weighted(field_background, 90.0, field_foreground, 2.0),
            field_focus: field_background,
            field_border_hover: mix_weighted(border, 88.0, field_foreground, 10.0),
            field_border_focus: mix_weighted(border, 74.0, field_foreground, 22.0),
            border,
            border_secondary: mix_weighted(surface, 78.0, surface_foreground, 22.0),
            border_tertiary: mix_weighted(surface, 66.0, surface_foreground, 34.0),
            separator,
            separator_secondary: mix_weighted(surface, 85.0, surface_foreground, 15.0),
            separator_tertiary: mix_weighted(surface, 81.0, surface_foreground, 19.0),
            focus: accent,
        }
    }

    pub fn dark() -> Self {
        let white = oklch(1.0, 0.0, 0.0);
        let black = oklch(0.0, 0.0, 0.0);
        let snow = oklch(0.9911, 0.0, 0.0);
        let eclipse = oklch(0.2103, 0.0059, 285.89);

        let background = oklch(0.12, 0.005, 285.823);
        let foreground = snow;
        let muted = oklch(0.705, 0.015, 286.067);

        let surface = oklch(0.2103, 0.0059, 285.89);
        let surface_foreground = foreground;
        let surface_secondary = oklch(0.257, 0.0037, 286.14);
        let surface_tertiary = oklch(0.2721, 0.0024, 247.91);

        let overlay = oklch(0.2103, 0.0059, 285.89);
        let default = oklch(0.274, 0.006, 286.033);
        let default_foreground = snow;

        let field_background = oklch(0.2103, 0.0059, 285.89);
        let field_foreground = foreground;

        let accent = oklch(0.6204, 0.195, 253.83);
        let accent_foreground = snow;
        let success = oklch(0.7329, 0.1935, 150.81);
        let success_foreground = eclipse;
        let warning = oklch(0.8203, 0.1388, 76.34);
        let warning_foreground = eclipse;
        let danger = oklch(0.594, 0.1967, 24.63);
        let danger_foreground = snow;
        // Matches LynxHub `.dark --color-LynxPurple`.
        let new_item = oklch(0.581, 0.299, 307.027);
        let new_item_foreground = snow;

        let segment = oklch(0.3964, 0.01, 285.93);
        let segment_foreground = foreground;

        let border = oklch(0.28, 0.006, 286.033);
        let separator = oklch(0.25, 0.006, 286.033);

        Self {
            is_dark: true,
            radius: HeroRadius::default(),
            disabled_opacity: 0.5,
            white,
            black,
            snow,
            eclipse,
            background,
            foreground,
            muted,
            link: foreground,
            surface,
            surface_foreground,
            surface_hover: mix_weighted(surface, 92.0, surface_foreground, 8.0),
            surface_secondary,
            surface_secondary_foreground: foreground,
            surface_tertiary,
            surface_tertiary_foreground: foreground,
            overlay,
            overlay_foreground: foreground,
            backdrop: hsla(0.0, 0.0, 0.0, 0.6),
            default,
            default_foreground,
            default_hover: mix_weighted(default, 96.0, default_foreground, 4.0),
            default_soft: default.opacity(0.50),
            default_soft_foreground: default_foreground,
            default_soft_hover: default.opacity(0.60),
            segment,
            segment_foreground,
            fill: foreground.opacity(0.09),
            fill_hover: foreground.opacity(0.12),
            accent,
            accent_foreground,
            accent_hover: mix_weighted(accent, 90.0, accent_foreground, 10.0),
            accent_soft: accent.opacity(0.12),
            accent_soft_foreground: mix_weighted(accent, 80.0, foreground, 30.0),
            accent_soft_hover: accent.opacity(0.16),
            success,
            success_foreground,
            success_hover: mix_weighted(success, 90.0, success_foreground, 10.0),
            success_soft: success.opacity(0.12),
            success_soft_foreground: mix_weighted(success, 80.0, foreground, 30.0),
            success_soft_hover: success.opacity(0.16),
            warning,
            warning_foreground,
            warning_hover: mix_weighted(warning, 90.0, warning_foreground, 10.0),
            warning_soft: warning.opacity(0.12),
            warning_soft_foreground: mix_weighted(warning, 80.0, foreground, 30.0),
            warning_soft_hover: warning.opacity(0.16),
            danger,
            danger_foreground,
            danger_hover: mix_weighted(danger, 90.0, danger_foreground, 10.0),
            danger_soft: danger.opacity(0.15),
            danger_soft_foreground: mix_weighted(danger, 80.0, foreground, 30.0),
            danger_soft_hover: danger.opacity(0.20),
            new_item,
            new_item_foreground,
            new_item_soft: new_item.opacity(0.22),
            new_item_soft_foreground: mix_weighted(new_item, 68.0, snow, 32.0),
            field_background,
            field_foreground,
            field_placeholder: muted,
            field_hover: mix_weighted(field_background, 90.0, field_foreground, 2.0),
            field_focus: field_background,
            field_border_hover: mix_weighted(border, 88.0, field_foreground, 10.0),
            field_border_focus: mix_weighted(border, 74.0, field_foreground, 22.0),
            border,
            border_secondary: mix_weighted(surface, 78.0, surface_foreground, 22.0),
            border_tertiary: mix_weighted(surface, 66.0, surface_foreground, 34.0),
            separator,
            separator_secondary: mix_weighted(surface, 85.0, surface_foreground, 15.0),
            separator_tertiary: mix_weighted(surface, 81.0, surface_foreground, 19.0),
            focus: accent,
        }
    }

    /// `--surface-shadow` translated to GPUI box shadows (CSS blur halved for gaussian sigma).
    pub fn surface_shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(0.), hsla(0., 0., 1., 0.14))
                    .blur_radius(px(0.))
                    .spread_radius(px(1.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.40))
                    .blur_radius(px(1.))
                    .spread_radius(px(0.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., 0.04))
                    .blur_radius(px(0.))
                    .spread_radius(px(1.)),
                BoxShadow::new(px(0.), px(1.), hsla(0., 0., 0., 0.04))
                    .blur_radius(px(1.))
                    .spread_radius(px(0.)),
            ]
        }
    }

    /// `--field-shadow` translated to GPUI box shadows.
    pub fn field_shadow(&self) -> Vec<BoxShadow> {
        self.surface_shadow()
    }

    /// `--overlay-shadow` translated to GPUI box shadows for floating popovers and menus.
    pub fn overlay_shadow(&self) -> Vec<BoxShadow> {
        if self.is_dark {
            vec![
                BoxShadow::new(px(0.), px(0.), hsla(0., 0., 1., 0.14))
                    .blur_radius(px(0.))
                    .spread_radius(px(1.)),
                BoxShadow::new(px(0.), px(8.), hsla(0., 0., 0., 0.45))
                    .blur_radius(px(12.))
                    .spread_radius(px(0.)),
            ]
        } else {
            vec![
                BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., 0.06))
                    .blur_radius(px(0.))
                    .spread_radius(px(1.)),
                BoxShadow::new(px(0.), px(8.), hsla(0., 0., 0., 0.08))
                    .blur_radius(px(12.))
                    .spread_radius(px(0.)),
            ]
        }
    }

    /// Checked switch thumb shadow from `switch.css`.
    pub fn switch_checked_thumb_shadow() -> Vec<BoxShadow> {
        vec![
            BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., 0.02))
                .blur_radius(px(2.5))
                .spread_radius(px(0.)),
            BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.06))
                .blur_radius(px(5.))
                .spread_radius(px(0.)),
            BoxShadow::new(px(0.), px(0.), hsla(0., 0., 0., 0.30))
                .blur_radius(px(0.5))
                .spread_radius(px(0.)),
        ]
    }

    /// HeroUI `.status-focused` ring: 2px offset + 2px `--focus` ring.
    pub fn focus_ring_shadows(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow::new(px(0.), px(0.), self.background)
                .blur_radius(px(0.))
                .spread_radius(px(2.)),
            BoxShadow::new(px(0.), px(0.), self.focus)
                .blur_radius(px(0.))
                .spread_radius(px(4.)),
        ]
    }
}

/// HeroUI v3 motion & easing tokens from `packages/styles/themes/shared/theme.css`.
#[allow(dead_code)]
pub struct HeroMotion;

#[allow(dead_code)]
impl HeroMotion {
    /// `--ease-smooth` (`ease`): soft surface & color transitions.
    pub fn ease_smooth() -> Easing {
        Easing::CubicBezier {
            x1: 0.25,
            y1: 0.1,
            x2: 0.25,
            y2: 1.0,
        }
    }

    /// CSS `ease-out`: fast entrance, gentle deceleration.
    pub fn ease_out() -> Easing {
        Easing::CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        }
    }

    /// `--ease-out-fluid` (`cubic-bezier(0.32, 0.72, 0, 1)`): Apple-style smooth stop for
    /// sliding tab pills and switch thumbs.
    pub fn ease_out_fluid() -> Easing {
        Easing::CubicBezier {
            x1: 0.32,
            y1: 0.72,
            x2: 0.0,
            y2: 1.0,
        }
    }

    /// Fluid easing closure for `gpui::Animation::with_easing`.
    pub fn ease_out_fluid_fn() -> impl Fn(f32) -> f32 {
        cubic_bezier(0.32, 0.72, 0.0, 1.0)
    }

    /// `--ease-out-quart` (`cubic-bezier(0.165, 0.84, 0.44, 1)`): crisp press & transform easing.
    pub fn ease_out_quart() -> Easing {
        Easing::CubicBezier {
            x1: 0.165,
            y1: 0.84,
            x2: 0.44,
            y2: 1.0,
        }
    }

    /// Background hover transition matching `button.css` (`100ms --ease-out`).
    pub fn hover_bg() -> Transition {
        Self::out(120)
    }

    /// `--ease-out` transition for snappy swatch/indicator motion (`100ms`–`150ms`).
    pub fn out(ms: u64) -> Transition {
        Transition::new(Duration::from_millis(ms)).easing(Self::ease_out())
    }

    /// Color/opacity transition matching `switch.css`, `tabs.css`, and `select.css`.
    pub fn color_smooth(ms: u64) -> Transition {
        Transition::new(Duration::from_millis(ms)).easing(Self::ease_smooth())
    }

    /// Fluid layout transition (`250ms` tabs indicator, `300ms` switch thumb).
    pub fn fluid(ms: u64) -> Transition {
        Transition::new(Duration::from_millis(ms)).easing(Self::ease_out_fluid())
    }

    /// Press-scale easing matching `button.css` / `list-box-item.css`.
    pub fn press_quart(ms: u64) -> Transition {
        Transition::new(Duration::from_millis(ms)).easing(Self::ease_out_quart())
    }

    /// Switch thumb spring tuned to match HeroUI's 300ms fluid travel without overshoot bounce.
    pub fn switch_spring() -> Spring {
        Spring::new(Duration::from_millis(280))
            .with_damping(0.92)
            .with_epsilon(0.05)
    }

    /// Transitions an [`Hsla`] color in RGBA space instead of GPUI's naive `Hsla::lerp`,
    /// preventing hue-wheel green/rainbow flashes across `h = 0° / 360°` (e.g. `danger` hover).
    pub fn transition_color(
        id: impl Into<gpui_kit::base::TransitionId>,
        target: Hsla,
        spec: Transition,
        window: &mut Window,
        cx: &mut App,
    ) -> Hsla {
        let blended = transition(id, LinearRgba(target.to_rgb()), spec, window, cx);
        Hsla::from(blended.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct LinearRgba(Rgba);

impl Interpolate for LinearRgba {
    fn interpolate(&self, target: &Self, t: f32) -> Self {
        let a = self.0;
        let b = target.0;
        // Blend in premultiplied alpha so fading to/from transparent_black() preserves RGB hue.
        let alpha = a.a + (b.a - a.a) * t;
        if alpha <= f32::EPSILON {
            return Self(Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            });
        }
        let ar = a.r * a.a;
        let ag = a.g * a.a;
        let ab = a.b * a.a;
        let br = b.r * b.a;
        let bg = b.g * b.a;
        let bb = b.b * b.a;
        Self(Rgba {
            r: (ar + (br - ar) * t) / alpha,
            g: (ag + (bg - ag) * t) / alpha,
            b: (ab + (bb - ab) * t) / alpha,
            a: alpha,
        })
    }
}

/// Bridges HeroUI tokens onto `gpui-kit`'s global `Theme` for built-in overlays
/// (`Select` dropdown, `AlertDialog`, `Notification`, `Tooltip`, `Scrollbar`),
/// while keeping `group_box` and `foreground` safe for `popup_menu.rs`'s Windows 11 Acrylic menu.
pub fn apply_to_gpui_theme(theme: &mut Theme) {
    let hero = HeroTokens::for_theme(theme);

    theme.accent = hero.default;
    theme.accent_foreground = hero.default_foreground;
    theme.primary = hero.accent;
    theme.primary_foreground = hero.accent_foreground;
    theme.primary_hover = hero.accent_hover;
    theme.primary_active = hero.accent_hover;

    theme.secondary = hero.default;
    theme.secondary_foreground = hero.default_foreground;
    theme.secondary_hover = hero.default_hover;
    theme.secondary_active = hero.default_hover;

    theme.button = hero.default;
    theme.button_foreground = hero.default_foreground;
    theme.button_hover = hero.default_hover;
    theme.button_active = hero.default_hover;
    theme.button_primary = hero.accent;
    theme.button_primary_foreground = hero.accent_foreground;
    theme.button_primary_hover = hero.accent_hover;
    theme.button_primary_active = hero.accent_hover;
    theme.button_danger = hero.danger;
    theme.button_danger_foreground = hero.danger_foreground;
    theme.button_danger_hover = hero.danger_hover;
    theme.button_danger_active = hero.danger_hover;

    theme.danger = hero.danger;
    theme.danger_foreground = hero.danger_foreground;
    theme.danger_hover = hero.danger_hover;
    theme.danger_active = hero.danger_hover;
    theme.warning = hero.warning;
    theme.warning_foreground = hero.warning_foreground;
    theme.warning_hover = hero.warning_hover;
    theme.warning_active = hero.warning_hover;
    theme.success = hero.success;
    theme.success_foreground = hero.success_foreground;
    theme.success_hover = hero.success_hover;
    theme.success_active = hero.success_hover;
    theme.info = hero.accent;
    theme.info_foreground = hero.accent_foreground;
    theme.info_hover = hero.accent_hover;
    theme.info_active = hero.accent_hover;

    theme.muted = hero.default;
    theme.muted_foreground = hero.muted;
    theme.border = hero.border;
    theme.input = hero.border;
    theme.ring = hero.focus;
    // Clear gpui-component's full-window dialog scrim so TitleBar stays untouched;
    // `src/ui/mod.rs` draws `hero.backdrop` below the title bar instead.
    theme.overlay = gpui_kit::transparent_black();

    // `popup_menu.rs` reads `group_box` in dark mode and `popover` in light mode.
    // Light `--overlay` is pure white (matching `popover`), and dark `popover` only
    // affects gpui-kit overlays (`Select` popup, `AlertDialog`, `Tooltip`, `Notification`).
    if hero.is_dark {
        theme.popover = hero.overlay;
        theme.popover_foreground = hero.overlay_foreground;
    } else {
        theme.popover_foreground = hero.overlay_foreground;
    }

    theme.colors.list = hero.overlay;
    theme.tokens.list = hero.overlay.into();
    theme.list_hover = hero.default;
    theme.list_active = hero.accent_soft;
    theme.list_active_border = hero.accent;
    theme.scrollbar_thumb = hero.foreground.opacity(0.15);
    theme.scrollbar_thumb_hover = hero.foreground.opacity(0.28);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_converts_primitives_accurately() {
        let white = oklch(1.0, 0.0, 0.0).to_rgb();
        assert!((white.r - 1.0).abs() < 1e-3);
        assert!((white.g - 1.0).abs() < 1e-3);
        assert!((white.b - 1.0).abs() < 1e-3);

        let black = oklch(0.0, 0.0, 0.0).to_rgb();
        assert!(black.r < 1e-3 && black.g < 1e-3 && black.b < 1e-3);

        // HeroUI --accent: oklch(0.6204 0.195 253.83) -> vibrant blue (#006FEE-range)
        let accent = oklch(0.6204, 0.195, 253.83).to_rgb();
        assert!(accent.b > accent.g && accent.g > accent.r);
        assert!(accent.b > 0.85);
    }

    #[test]
    fn light_and_dark_tokens_preserve_contrast_and_opacity() {
        let light = HeroTokens::light();
        let dark = HeroTokens::dark();
        assert!(!light.is_dark);
        assert!(dark.is_dark);
        assert!(light.foreground.l < 0.3);
        assert!(dark.foreground.l > 0.9);
        assert!((light.accent_soft.a - 0.15).abs() < 1e-4);
        assert!((dark.accent_soft.a - 0.12).abs() < 1e-4);
    }

    #[test]
    fn danger_hover_rgba_interpolation_stays_red_without_hue_wrap() {
        let dark = HeroTokens::dark();
        let mid = LinearRgba(dark.danger.to_rgb())
            .interpolate(&LinearRgba(dark.danger_hover.to_rgb()), 0.5)
            .0;
        assert!(mid.r > mid.g + 0.25 && mid.r > mid.b + 0.25);
    }

    #[test]
    fn transparent_fade_preserves_rgb_with_premultiplied_alpha() {
        let white_tint = Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 0.12,
        };
        let clear = Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
        let mid = LinearRgba(white_tint).interpolate(&LinearRgba(clear), 0.5).0;
        assert!((mid.a - 0.06).abs() < 1e-4);
        assert!((mid.r - 1.0).abs() < 1e-4);
        assert!((mid.g - 1.0).abs() < 1e-4);
        assert!((mid.b - 1.0).abs() < 1e-4);
    }
}
