use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, Bounds, ContentMask, Corners, Element, ElementId, GlobalElementId, Hsla,
    InspectorElementId, LayoutId, Pixels, Position, ScrollHandle, Style, Window, fill,
    linear_color_stop, linear_gradient, point, px, relative, size,
};

use super::tokens::HeroTokens;

/// Default HeroUI v3 `--scroll-shadow-size` (`40px`).
pub const DEFAULT_SCROLL_SHADOW_SIZE_PX: f32 = 40.0;

/// Minimum vertical overflow (`px`) before scroll shadows appear.
const OVERFLOW_EPSILON_PX: f32 = 0.5;

/// Computes the `(top, bottom)` fade heights in pixels for a vertical scroll viewport.
///
/// Mirrors HeroUI v3's scroll-driven `ScrollShadow`: returns `(0.0, 0.0)` when content fits,
/// shows the full edge fade whenever more content exists in that direction, and smoothly
/// collapses each fade over the final ramp distance as the scroll offset reaches that edge.
pub(crate) fn scroll_fade_extents(
    offset_y: f32,
    max_offset_y: f32,
    max_fade: f32,
    viewport_h: f32,
) -> (f32, f32) {
    if max_offset_y <= OVERFLOW_EPSILON_PX || max_fade <= 0.0 || viewport_h <= 0.0 {
        return (0.0, 0.0);
    }

    let cap = max_fade.min(viewport_h * 0.45);
    let ramp = (max_fade * 0.5).min(max_offset_y).max(1.0);
    let scrolled_top = (-offset_y).clamp(0.0, max_offset_y);
    let remaining_bottom = (max_offset_y - scrolled_top).max(0.0);

    let top = if scrolled_top <= OVERFLOW_EPSILON_PX {
        0.0
    } else {
        (scrolled_top / ramp).clamp(0.0, 1.0) * cap
    };
    let bottom = if remaining_bottom <= OVERFLOW_EPSILON_PX {
        0.0
    } else {
        (remaining_bottom / ramp).clamp(0.0, 1.0) * cap
    };

    (top, bottom)
}

/// Reusable HeroUI v3 `ScrollShadow` vertical edge-fade overlay for GPUI scroll containers.
///
/// Place as a sibling immediately after a `.overflow_y_scroll().track_scroll(&handle)` element
/// inside a `.relative()` wrapper (and before any `Scrollbar` so the scrollbar stays crisp on top).
/// Inserts no hitbox, so pointer clicks, hovers, and wheel events pass straight through.
pub struct HeroScrollShadow {
    scroll_handle: ScrollHandle,
    fade_size: Pixels,
    fade_color: Option<Hsla>,
    alpha_mask: bool,
}

#[allow(dead_code)]
impl HeroScrollShadow {
    pub fn vertical(scroll_handle: &ScrollHandle) -> Self {
        Self {
            scroll_handle: scroll_handle.clone(),
            fade_size: px(DEFAULT_SCROLL_SHADOW_SIZE_PX),
            fade_color: None,
            alpha_mask: false,
        }
    }

    /// Sets the fade gradient height in pixels (HeroUI v3 default: `40px`).
    pub fn size(mut self, size: Pixels) -> Self {
        self.fade_size = size;
        self
    }

    /// Overrides the surface color that clipped edges dissolve into (defaults to `tokens.overlay`).
    pub fn fade_color(mut self, color: Hsla) -> Self {
        self.fade_color = Some(color);
        self
    }

    /// Uses a GPU alpha fade mask in `vendor/gpui_renderer_d3d11` so scrolled content dissolves
    /// directly into live Acrylic/translucent backgrounds with zero dark or white edge bar.
    pub fn alpha_mask(mut self, enabled: bool) -> Self {
        self.alpha_mask = enabled;
        self
    }
}

pub struct ScrollShadowPrepaint {
    viewport: Bounds<Pixels>,
    top_fade_px: f32,
    bottom_fade_px: f32,
}

impl Element for HeroScrollShadow {
    type RequestLayoutState = ();
    type PrepaintState = ScrollShadowPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.position = Position::Absolute;
        style.inset.top = px(0.).into();
        style.inset.left = px(0.).into();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) -> Self::PrepaintState {
        // Reading offset() & max_offset() in prepaint registers scroll dependency with gpui-fast
        // and reflects the preceding scroll sibling's measured bounds on the very first frame.
        let tracked = self.scroll_handle.bounds();
        let viewport = if tracked.size.height > px(0.) && tracked.size.width > px(0.) {
            tracked
        } else {
            bounds
        };
        let offset_y = f32::from(self.scroll_handle.offset().y);
        let max_offset_y = f32::from(self.scroll_handle.max_offset().y);
        let (top_fade_px, bottom_fade_px) = scroll_fade_extents(
            offset_y,
            max_offset_y,
            f32::from(self.fade_size),
            f32::from(viewport.size.height),
        );

        ScrollShadowPrepaint {
            viewport,
            top_fade_px,
            bottom_fade_px,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if prepaint.top_fade_px <= 0.5 && prepaint.bottom_fade_px <= 0.5 {
            return;
        }

        let viewport = prepaint.viewport;

        if self.alpha_mask {
            window.with_content_mask(Some(ContentMask { bounds: viewport }), |window| {
                let mut marker = fill(
                    Bounds {
                        origin: viewport.origin,
                        size: size(px(1.), px(1.)),
                    },
                    Hsla {
                        h: 0.0,
                        s: 1.0,
                        l: 0.5,
                        a: 0.002,
                    },
                );
                marker.corner_radii = Corners {
                    top_left: px(prepaint.top_fade_px),
                    top_right: px(9999.),
                    bottom_right: px(9999.),
                    bottom_left: px(prepaint.bottom_fade_px),
                };
                window.paint_quad(marker);
            });
            return;
        }

        let surface = self
            .fade_color
            .unwrap_or_else(|| HeroTokens::for_theme(cx.theme()).overlay);
        let clear = surface.opacity(0.0);

        window.with_content_mask(Some(ContentMask { bounds: viewport }), |window| {
            if prepaint.top_fade_px > 0.5 {
                let top_bounds = Bounds {
                    origin: viewport.origin,
                    size: size(viewport.size.width, px(prepaint.top_fade_px)),
                };
                window.paint_quad(fill(
                    top_bounds,
                    linear_gradient(
                        180.,
                        linear_color_stop(surface, 0.0),
                        linear_color_stop(clear, 1.0),
                    ),
                ));
            }

            if prepaint.bottom_fade_px > 0.5 {
                let h = px(prepaint.bottom_fade_px);
                let bottom_bounds = Bounds {
                    origin: point(viewport.origin.x, viewport.origin.y + viewport.size.height - h),
                    size: size(viewport.size.width, h),
                };
                window.paint_quad(fill(
                    bottom_bounds,
                    linear_gradient(
                        0.,
                        linear_color_stop(surface, 0.0),
                        linear_color_stop(clear, 1.0),
                    ),
                ));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::scroll_fade_extents;

    #[test]
    fn no_overflow_produces_no_fades() {
        assert_eq!(scroll_fade_extents(0.0, 0.0, 40.0, 300.0), (0.0, 0.0));
        assert_eq!(scroll_fade_extents(0.0, 0.4, 40.0, 300.0), (0.0, 0.0));
    }

    #[test]
    fn top_middle_bottom_scroll_positions_drive_fades() {
        assert_eq!(scroll_fade_extents(0.0, 200.0, 40.0, 300.0), (0.0, 40.0));
        assert_eq!(
            scroll_fade_extents(-100.0, 200.0, 40.0, 300.0),
            (40.0, 40.0)
        );
        assert_eq!(scroll_fade_extents(-200.0, 200.0, 40.0, 300.0), (40.0, 0.0));
    }

    #[test]
    fn small_overflow_still_shows_full_edge_fade_at_rest() {
        assert_eq!(scroll_fade_extents(0.0, 16.0, 40.0, 300.0), (0.0, 40.0));
        assert_eq!(scroll_fade_extents(-8.0, 16.0, 40.0, 300.0), (20.0, 20.0));
        assert_eq!(scroll_fade_extents(-16.0, 16.0, 40.0, 300.0), (40.0, 0.0));
    }

    #[test]
    fn short_viewport_caps_fades_so_they_never_overlap() {
        let (top, bottom) = scroll_fade_extents(-50.0, 100.0, 40.0, 60.0);
        assert!((top - 27.0).abs() < 1e-4);
        assert!((bottom - 27.0).abs() < 1e-4);
        assert!(top + bottom < 60.0);
    }
}
