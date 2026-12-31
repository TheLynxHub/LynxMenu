//! GPU-accelerated optical Liquid Glass backdrop capture & control layer.
//!
//! Captures only the tight physical desktop region behind a hidden popup panel as raw top-down
//! 32-bit BGRA (zero `f32` conversion, zero BMP encode/decode, zero CPU pixel shading) and hands
//! it to the native D3D11 Dual-Kawase blur + Snell/Fresnel Liquid Glass shader in
//! `vendor/gpui_renderer_d3d11`.

use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

pub use gpui_renderer_d3d11::{GlassBackdrop, GlassLayer};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
};

static NEXT_BACKDROP_ID: AtomicU64 = AtomicU64::new(1);

/// Optical glass material preset rendered natively on D3D11 over a pure-alpha HWND canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassStyle {
    /// Apple WWDC 2025 / macOS Tahoe Liquid Glass: convex squircle Snell refraction, Cauchy
    /// chromatic dispersion, crisp opposing Fresnel specular rim, and live hovered glass pill.
    LiquidGlass,
    /// Deep velvety frosted floating glass with overhead softbox sheen inspired by visionOS.
    Spatial,
}

impl GlassStyle {
    pub const fn from_menu_theme(theme: crate::config::MenuTheme) -> Option<Self> {
        match theme {
            crate::config::MenuTheme::LiquidGlass => Some(Self::LiquidGlass),
            crate::config::MenuTheme::SpatialUi => Some(Self::Spatial),
            _ => None,
        }
    }

    pub const fn shader_id(self) -> u32 {
        match self {
            Self::LiquidGlass => 0,
            Self::Spatial => 1,
        }
    }

    pub const fn pad_x(self) -> f32 {
        match self {
            Self::LiquidGlass => 20.0,
            Self::Spatial => 22.0,
        }
    }

    pub const fn pad_top(self) -> f32 {
        match self {
            Self::LiquidGlass => 14.0,
            Self::Spatial => 16.0,
        }
    }

    pub const fn pad_bottom(self) -> f32 {
        match self {
            Self::LiquidGlass => 28.0,
            Self::Spatial => 34.0,
        }
    }

    pub const fn corner_radius(self) -> f32 {
        match self {
            Self::LiquidGlass => 20.0,
            Self::Spatial => 24.0,
        }
    }
}

/// Raw top-down 32-bit BGRA desktop capture shared across panels within a menu session.
#[derive(Clone)]
pub struct ScreenBackdrop {
    inner: Arc<GlassBackdrop>,
}

impl ScreenBackdrop {
    /// Computes the physical capture rectangle `(x, y, width, height)` for `panel_rect_px`,
    /// clamped to `monitor_bounds`.
    pub fn capture_bounds_for_panel(
        panel_rect_px: (i32, i32, i32, i32),
        style: GlassStyle,
        scale: f32,
        monitor_bounds: RECT,
        extra_growth_headroom: bool,
    ) -> (i32, i32, i32, i32) {
        let scale = scale.max(0.5);
        let pad_x = (style.pad_x() * scale).round() as i32;
        let pad_top = (style.pad_top() * scale).round() as i32;
        let pad_bottom = (style.pad_bottom() * scale).round() as i32;
        // Refraction + Dual-Kawase blur safety border around the visible glass window.
        let refract_margin = (26.0 * scale).round() as i32;
        let (grow_x_left, grow_x_right, top, bottom) = if extra_growth_headroom {
            // Cover full vertical column so InstantMenu -> hydrated shell menus never stretch
            // top/bottom edge pixels without needing a hide/recapture flicker during hydration.
            (
                (120.0 * scale).round() as i32,
                (160.0 * scale).round() as i32,
                monitor_bounds.top,
                monitor_bounds.bottom,
            )
        } else {
            (
                0,
                0,
                (panel_rect_px.1 - pad_top - refract_margin).max(monitor_bounds.top),
                (panel_rect_px.1 + panel_rect_px.3 + pad_bottom + refract_margin
                    + (36.0 * scale).round() as i32)
                    .min(monitor_bounds.bottom),
            )
        };

        let left = (panel_rect_px.0 - pad_x - refract_margin - grow_x_left)
            .max(monitor_bounds.left);
        let right = (panel_rect_px.0 + panel_rect_px.2 + pad_x + refract_margin + grow_x_right)
            .min(monitor_bounds.right);
        (left, top, right - left, bottom - top)
    }

    /// Captures a tight desktop rectangle covering `panel_rect_px` plus shadow/refraction margins
    /// and modest headroom for shell hydration growth, clamped to `monitor_bounds`.
    pub fn capture_for_panel(
        panel_rect_px: (i32, i32, i32, i32),
        style: GlassStyle,
        scale: f32,
        monitor_bounds: RECT,
        extra_growth_headroom: bool,
    ) -> Option<Self> {
        let (x, y, w, h) = Self::capture_bounds_for_panel(
            panel_rect_px,
            style,
            scale,
            monitor_bounds,
            extra_growth_headroom,
        );
        Self::capture_rect(x, y, w, h)
    }

    /// Returns `true` if this capture already covers the full window bounds of `panel_rect_px`
    /// plus refraction safety margin (so no extra `BitBlt` is needed).
    pub fn covers_panel(
        &self,
        panel_rect_px: (i32, i32, i32, i32),
        style: GlassStyle,
        scale: f32,
        monitor_bounds: RECT,
    ) -> bool {
        let scale = scale.max(0.5);
        let pad_x = (style.pad_x() * scale).round() as i32;
        let pad_top = (style.pad_top() * scale).round() as i32;
        let pad_bottom = (style.pad_bottom() * scale).round() as i32;
        let margin = (24.0 * scale).round() as i32;

        let need_l = (panel_rect_px.0 - pad_x - margin).max(monitor_bounds.left);
        let need_t = (panel_rect_px.1 - pad_top - margin).max(monitor_bounds.top);
        let need_r = (panel_rect_px.0 + panel_rect_px.2 + pad_x + margin).min(monitor_bounds.right);
        let need_b =
            (panel_rect_px.1 + panel_rect_px.3 + pad_bottom + margin).min(monitor_bounds.bottom);

        let have_l = self.inner.origin_x;
        let have_t = self.inner.origin_y;
        let have_r = have_l + self.inner.width as i32;
        let have_b = have_t + self.inner.height as i32;
        need_l >= have_l && need_t >= have_t && need_r <= have_r && need_b <= have_b
    }

    /// Captures a physical screen rectangle `(x, y, width, height)` via GDI `BitBlt` directly into
    /// a top-down 32-bit BGRA buffer with zero per-pixel CPU math.
    pub fn capture_rect(x: i32, y: i32, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let w = width as usize;
        let h = height as usize;
        let byte_len = w.checked_mul(h)?.checked_mul(4)?;

        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return None;
            }
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            if mem_dc.is_invalid() {
                let _ = ReleaseDC(None, screen_dc);
                return None;
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // negative height = top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let mut bits: *mut c_void = std::ptr::null_mut();
            let hbmp = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);
            let Ok(hbmp) = hbmp else {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return None;
            };
            if bits.is_null() {
                let _ = DeleteObject(HGDIOBJ(hbmp.0));
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return None;
            }

            let old = SelectObject(mem_dc, HGDIOBJ(hbmp.0));
            let ok = BitBlt(mem_dc, 0, 0, width, height, Some(screen_dc), x, y, SRCCOPY).is_ok();

            let bgra = if ok {
                let mut out = vec![0u8; byte_len];
                std::ptr::copy_nonoverlapping(bits.cast::<u8>(), out.as_mut_ptr(), byte_len);
                Some(out)
            } else {
                None
            };

            let _ = SelectObject(mem_dc, old);
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            bgra.map(|bgra| {
                let avg_luma = sample_average_luma(&bgra, w, h);
                let id = NEXT_BACKDROP_ID.fetch_add(1, Ordering::Relaxed);
                Self {
                    inner: Arc::new(GlassBackdrop {
                        id,
                        origin_x: x,
                        origin_y: y,
                        width: width as u32,
                        height: height as u32,
                        bgra,
                        avg_luma,
                    }),
                }
            })
        }
    }

    pub fn as_gpu_backdrop(&self) -> Arc<GlassBackdrop> {
        Arc::clone(&self.inner)
    }

    /// Computes average luminance specifically over `panel_rect_px` inside this capture (8×8 grid).
    pub fn panel_average_luma(&self, panel_rect_px: (i32, i32, i32, i32)) -> f32 {
        let w = self.inner.width as usize;
        let h = self.inner.height as usize;
        if w == 0 || h == 0 || self.inner.bgra.len() < w * h * 4 {
            return self.inner.avg_luma;
        }
        let x0 = (panel_rect_px.0 - self.inner.origin_x).clamp(0, w as i32 - 1);
        let y0 = (panel_rect_px.1 - self.inner.origin_y).clamp(0, h as i32 - 1);
        let x1 = (panel_rect_px.0 + panel_rect_px.2 - self.inner.origin_x).clamp(x0, w as i32 - 1);
        let y1 = (panel_rect_px.1 + panel_rect_px.3 - self.inner.origin_y).clamp(y0, h as i32 - 1);
        let span_x = (x1 - x0).max(1);
        let span_y = (y1 - y0).max(1);

        let mut sum = 0.0_f32;
        let mut count = 0_u32;
        for gy in 0..8 {
            let py = (y0 + (span_y * (gy * 2 + 1)) / 16) as usize;
            let row = py * w;
            for gx in 0..8 {
                let px = (x0 + (span_x * (gx * 2 + 1)) / 16) as usize;
                let idx = (row + px) * 4;
                let b = f32::from(self.inner.bgra[idx]) / 255.0;
                let g = f32::from(self.inner.bgra[idx + 1]) / 255.0;
                let r = f32::from(self.inner.bgra[idx + 2]) / 255.0;
                sum += r * 0.299 + g * 0.587 + b * 0.114;
                count += 1;
            }
        }
        if count > 0 {
            sum / count as f32
        } else {
            self.inner.avg_luma
        }
    }
}

/// Samples an 8×8 grid across raw top-down BGRA pixels to estimate backdrop luminance in <1 µs.
fn sample_average_luma(bgra: &[u8], w: usize, h: usize) -> f32 {
    if w == 0 || h == 0 || bgra.len() < w * h * 4 {
        return 0.5;
    }
    let mut sum = 0.0_f32;
    let mut count = 0_u32;
    for gy in 0..8 {
        let py = ((h * (gy * 2 + 1)) / 16).min(h - 1);
        let row = py * w;
        for gx in 0..8 {
            let px = ((w * (gx * 2 + 1)) / 16).min(w - 1);
            let idx = (row + px) * 4;
            let b = f32::from(bgra[idx]) / 255.0;
            let g = f32::from(bgra[idx + 1]) / 255.0;
            let r = f32::from(bgra[idx + 2]) / 255.0;
            sum += r * 0.299 + g * 0.587 + b * 0.114;
            count += 1;
        }
    }
    if count > 0 { sum / count as f32 } else { 0.5 }
}

/// Optical parameters controlling the GPU glass shader (`LiquidGlass` or `Spatial`),
/// dynamically scaled by `menu_opacity` (`0..=100`) and Light/Dark mode.
#[derive(Clone, Copy, Debug)]
pub struct GlassParams {
    pub style: GlassStyle,
    pub is_dark: bool,
    pub menu_opacity: u8,
    pub tint_rgb: Option<[f32; 3]>,
}

/// Registers the GPU optical glass layer for popup window `hwnd_raw`.
pub fn set_panel_glass_layer(
    hwnd_raw: isize,
    backdrop: &ScreenBackdrop,
    panel_rect_px: (i32, i32, i32, i32),
    scale: f32,
    params: GlassParams,
) {
    if hwnd_raw == 0 {
        return;
    }
    let scale = scale.max(0.5);
    let pad_x_px = (params.style.pad_x() * scale).round() as i32;
    let pad_top_px = (params.style.pad_top() * scale).round() as i32;

    let gpu_backdrop = backdrop.as_gpu_backdrop();
    let panel_luma = backdrop.panel_average_luma(panel_rect_px);

    let tint_rgb = match params.tint_rgb {
        Some([r, g, b]) => [r, g, b, 0.24],
        None => [0.0, 0.0, 0.0, 0.0],
    };

    gpui_renderer_d3d11::set_glass_layer(
        hwnd_raw,
        GlassLayer {
            backdrop: gpu_backdrop,
            window_origin_x: panel_rect_px.0 - pad_x_px,
            window_origin_y: panel_rect_px.1 - pad_top_px,
            panel_rect: [
                pad_x_px as f32,
                pad_top_px as f32,
                panel_rect_px.2.max(1) as f32,
                panel_rect_px.3.max(1) as f32,
            ],
            corner_radius_px: params.style.corner_radius() * scale,
            scale,
            style: params.style.shader_id(),
            is_dark: params.is_dark,
            menu_opacity: (f32::from(params.menu_opacity.min(100)) / 100.0).clamp(0.0, 1.0),
            tint_rgb,
            cursor_pos: [0.0, 0.0, 0.0],
            hover_pill: [0.0, 0.0, 0.0, 0.0, 0.0],
            panel_luma,
        },
    );
}

/// Updates live cursor coordinates and hovered-item pill geometry in the GPU glass shader.
pub fn update_panel_glass_interaction(
    hwnd_raw: isize,
    cursor_pos_px: Option<(f32, f32)>,
    hover_pill_px: Option<[f32; 5]>,
) {
    if hwnd_raw == 0 {
        return;
    }
    let cursor = match cursor_pos_px {
        Some((x, y)) => [x, y, 1.0],
        None => [0.0, 0.0, 0.0],
    };
    let pill = hover_pill_px.unwrap_or([0.0; 5]);
    gpui_renderer_d3d11::update_glass_interaction(hwnd_raw, cursor, pill);
}

/// Updates only the live cursor coordinates in the GPU glass shader.
pub fn update_panel_glass_cursor(hwnd_raw: isize, cursor_pos_px: Option<(f32, f32)>) {
    if hwnd_raw == 0 {
        return;
    }
    let cursor = match cursor_pos_px {
        Some((x, y)) => [x, y, 1.0],
        None => [0.0, 0.0, 0.0],
    };
    gpui_renderer_d3d11::update_glass_cursor(hwnd_raw, cursor);
}

/// Updates only the hovered-item pill geometry in the GPU glass shader using actual laid-out
/// row bounds in physical window pixels.
pub fn update_panel_glass_pill(hwnd_raw: isize, hover_pill_px: Option<[f32; 5]>) {
    if hwnd_raw == 0 {
        return;
    }
    gpui_renderer_d3d11::update_glass_pill(hwnd_raw, hover_pill_px.unwrap_or([0.0; 5]));
}

/// Releases the GPU glass layer for `hwnd_raw`.
pub fn clear_panel_glass_layer(hwnd_raw: isize) {
    gpui_renderer_d3d11::clear_glass_layer(hwnd_raw);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_luma_samples_dark_and_bright_bgra_buffers() {
        let dark = vec![16u8; 64 * 64 * 4];
        let bright = vec![240u8; 64 * 64 * 4];
        let dark_l = sample_average_luma(&dark, 64, 64);
        let bright_l = sample_average_luma(&bright, 64, 64);
        assert!(dark_l < 0.1, "expected dark luma < 0.1, got {dark_l}");
        assert!(bright_l > 0.9, "expected bright luma > 0.9, got {bright_l}");
    }

    #[test]
    fn covers_panel_checks_refraction_margins_and_monitor_clamping() {
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let backdrop = ScreenBackdrop {
            inner: Arc::new(GlassBackdrop {
                id: 1,
                origin_x: 100,
                origin_y: 100,
                width: 400,
                height: 500,
                bgra: vec![0; 400 * 500 * 4],
                avg_luma: 0.5,
            }),
        };
        // Fits comfortably inside [100..500, 100..600] with padding + margin.
        assert!(backdrop.covers_panel((180, 160, 220, 340), GlassStyle::LiquidGlass, 1.0, monitor));
        // Submenu opening to the right extends outside x=500 -> triggers tight on-demand capture.
        assert!(!backdrop.covers_panel((420, 160, 220, 340), GlassStyle::LiquidGlass, 1.0, monitor));
    }

    #[test]
    fn glass_style_maps_themes_and_shader_ids() {
        assert_eq!(
            GlassStyle::from_menu_theme(crate::config::MenuTheme::LiquidGlass),
            Some(GlassStyle::LiquidGlass)
        );
        assert_eq!(
            GlassStyle::from_menu_theme(crate::config::MenuTheme::SpatialUi),
            Some(GlassStyle::Spatial)
        );
        assert_eq!(
            GlassStyle::from_menu_theme(crate::config::MenuTheme::Windows11),
            None
        );
        assert_eq!(GlassStyle::LiquidGlass.shader_id(), 0);
        assert_eq!(GlassStyle::Spatial.shader_id(), 1);
    }

    #[test]
    fn growth_headroom_covers_short_to_tall_and_widened_menus() {
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        };
        let initial = (300, 600, 260, 280);
        let (x, y, w, h) = ScreenBackdrop::capture_bounds_for_panel(
            initial,
            GlassStyle::LiquidGlass,
            1.0,
            monitor,
            true,
        );
        let backdrop = ScreenBackdrop {
            inner: Arc::new(GlassBackdrop {
                id: 2,
                origin_x: x,
                origin_y: y,
                width: w as u32,
                height: h as u32,
                bgra: Vec::new(),
                avg_luma: 0.5,
            }),
        };
        // Full vertical hydration from short menu (y=600..880) to tall/wider menu (y=16..1424, w=405).
        assert!(backdrop.covers_panel((300, 16, 405, 1408), GlassStyle::LiquidGlass, 1.0, monitor));
        // Shifting left when widening near right edge is also covered within headroom.
        assert!(backdrop.covers_panel((200, 16, 405, 1408), GlassStyle::LiquidGlass, 1.0, monitor));
        // Extreme horizontal jump beyond headroom correctly reports uncovered so caller re-captures.
        assert!(!backdrop.covers_panel((600, 16, 405, 1408), GlassStyle::LiquidGlass, 1.0, monitor));
    }
}
