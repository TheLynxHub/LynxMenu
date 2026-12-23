//! Real optical Liquid Glass renderer inspired by `MasterKPG/rust-glass`.
//!
//! Captures the desktop pixels behind a popup menu while the popup is hidden, builds a 5-level
//! tent-filter blur pyramid, and renders a continuous-curvature squircle glass panel with:
//! - Quarter-circle edge bevel refraction (`inner` + `outer` rings)
//! - RGB chromatic dispersion along the curved bevel
//! - Rim-clear / center-blurred adaptive backdrop sampling
//! - Vibrance boost and light/dark face luminance remapping (scaled by `menu_opacity`)
//! - Directional inner shadow, focused far-side inner glow, dark edge, and specular rim light
//! - Soft light-tinted translucent drop shadow on a transparent alpha canvas

use std::ffi::c_void;
use std::sync::Arc;

use gpui_kit::{App, Image, ImageFormat, RenderImage};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
};

/// Optical glass material preset rendered on a pure-alpha canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassStyle {
    /// Refractive, chromatic-dispersed optical lens inspired by `MasterKPG/rust-glass`.
    LiquidGlass,
    /// Deep velvety frosted floating glass with overhead specular rim lighting inspired by visionOS.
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

/// Captured screen region in top-down RGB f32 (`0.0..=1.0`), captured once per menu session
/// while all popup panels are still hidden so hydrations and submenus never self-capture.
pub struct ScreenBackdrop {
    origin_x: i32,
    origin_y: i32,
    width: usize,
    height: usize,
    /// Interleaved RGB in `0.0..=1.0`, top-down, length `width * height * 3`.
    rgb: Vec<f32>,
}

impl ScreenBackdrop {
    /// Captures a generous region around `(anchor_x, anchor_y)` clamped to `monitor_bounds`.
    pub fn capture_around(anchor_x: i32, anchor_y: i32, monitor_bounds: RECT) -> Option<Self> {
        const HALF_W: i32 = 760;
        const HALF_H: i32 = 620;
        let left = (anchor_x - HALF_W).max(monitor_bounds.left);
        let top = (anchor_y - HALF_H).max(monitor_bounds.top);
        let right = (anchor_x + HALF_W).min(monitor_bounds.right);
        let bottom = (anchor_y + HALF_H).min(monitor_bounds.bottom);
        Self::capture_rect(left, top, right - left, bottom - top)
    }

    /// Captures a physical screen rectangle `(x, y, width, height)` via GDI `BitBlt`.
    pub fn capture_rect(x: i32, y: i32, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let w = width as usize;
        let h = height as usize;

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

            let rgb = if ok {
                let raw = std::slice::from_raw_parts(bits.cast::<u8>(), w * h * 4);
                let mut out = Vec::with_capacity(w * h * 3);
                const INV_255: f32 = 1.0 / 255.0;
                for px in raw.chunks_exact(4) {
                    out.push(f32::from(px[2]) * INV_255); // R
                    out.push(f32::from(px[1]) * INV_255); // G
                    out.push(f32::from(px[0]) * INV_255); // B
                }
                Some(out)
            } else {
                None
            };

            let _ = SelectObject(mem_dc, old);
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            rgb.map(|rgb| Self {
                origin_x: x,
                origin_y: y,
                width: w,
                height: h,
                rgb,
            })
        }
    }

    #[cfg(test)]
    fn from_rgb(origin_x: i32, origin_y: i32, width: usize, height: usize, rgb: Vec<f32>) -> Self {
        Self {
            origin_x,
            origin_y,
            width,
            height,
            rgb,
        }
    }

    /// Extracts a region at physical screen rect `(x, y, w_px, h_px)` downsampled to logical
    /// dimensions `(out_w, out_h)` for fast glass shading.
    fn extract_logical(
        &self,
        src_x: i32,
        src_y: i32,
        src_w: i32,
        src_h: i32,
        out_w: usize,
        out_h: usize,
    ) -> Vec<f32> {
        let mut out = vec![0.0_f32; out_w * out_h * 3];
        if self.width == 0 || self.height == 0 || out_w == 0 || out_h == 0 {
            return out;
        }
        let max_sx = (self.width - 1) as f32;
        let max_sy = (self.height - 1) as f32;
        let step_x = (src_w as f32) / (out_w as f32);
        let step_y = (src_h as f32) / (out_h as f32);
        let base_x = (src_x - self.origin_x) as f32;
        let base_y = (src_y - self.origin_y) as f32;

        for oy in 0..out_h {
            let fy = (base_y + (oy as f32 + 0.5) * step_y - 0.5).clamp(0.0, max_sy);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(self.height - 1);
            let wy = fy - y0 as f32;
            let row0 = y0 * self.width;
            let row1 = y1 * self.width;
            let out_row = oy * out_w;

            for ox in 0..out_w {
                let fx = (base_x + (ox as f32 + 0.5) * step_x - 0.5).clamp(0.0, max_sx);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(self.width - 1);
                let wx = fx - x0 as f32;

                let i00 = (row0 + x0) * 3;
                let i10 = (row0 + x1) * 3;
                let i01 = (row1 + x0) * 3;
                let i11 = (row1 + x1) * 3;

                let w00 = (1.0 - wx) * (1.0 - wy);
                let w10 = wx * (1.0 - wy);
                let w01 = (1.0 - wx) * wy;
                let w11 = wx * wy;

                let dst = (out_row + ox) * 3;
                out[dst] = self.rgb[i00] * w00
                    + self.rgb[i10] * w10
                    + self.rgb[i01] * w01
                    + self.rgb[i11] * w11;
                out[dst + 1] = self.rgb[i00 + 1] * w00
                    + self.rgb[i10 + 1] * w10
                    + self.rgb[i01 + 1] * w01
                    + self.rgb[i11 + 1] * w11;
                out[dst + 2] = self.rgb[i00 + 2] * w00
                    + self.rgb[i10 + 2] * w10
                    + self.rgb[i01 + 2] * w01
                    + self.rgb[i11 + 2] * w11;
            }
        }
        out
    }
}

/// Optical parameters controlling the glass surface (`LiquidGlass` or `Spatial`),
/// dynamically scaled by `menu_opacity` (`0..=100`) and Light/Dark mode.
#[derive(Clone, Copy, Debug)]
pub struct GlassParams {
    pub style: GlassStyle,
    pub is_dark: bool,
    pub menu_opacity: u8,
    pub tint_rgb: Option<[f32; 3]>,
}

struct MipLevel {
    w: usize,
    h: usize,
    rgb: Vec<f32>,
}

struct BlurPyramid {
    levels: Vec<MipLevel>,
}

impl BlurPyramid {
    /// Builds a 6-level tent downsample pyramid (levels 0..=5), matching `rust-glass/blur.wgsl`.
    fn build(w: usize, h: usize, base_rgb: Vec<f32>) -> Self {
        let mut levels = Vec::with_capacity(6);
        levels.push(MipLevel {
            w,
            h,
            rgb: base_rgb,
        });
        for _ in 0..5 {
            let prev = levels.last().unwrap();
            if prev.w <= 2 && prev.h <= 2 {
                break;
            }
            let nw = (prev.w / 2).max(1);
            let nh = (prev.h / 2).max(1);
            let mut next = vec![0.0_f32; nw * nh * 3];
            for y in 0..nh {
                let cy = (y * 2).min(prev.h - 1);
                let ym = cy.saturating_sub(1);
                let yp = (cy + 1).min(prev.h - 1);
                for x in 0..nw {
                    let cx = (x * 2).min(prev.w - 1);
                    let xm = cx.saturating_sub(1);
                    let xp = (cx + 1).min(prev.w - 1);

                    let ic = (cy * prev.w + cx) * 3;
                    let i0 = (ym * prev.w + xm) * 3;
                    let i1 = (ym * prev.w + xp) * 3;
                    let i2 = (yp * prev.w + xm) * 3;
                    let i3 = (yp * prev.w + xp) * 3;

                    let dst = (y * nw + x) * 3;
                    for c in 0..3 {
                        next[dst + c] = (prev.rgb[ic + c] * 4.0
                            + prev.rgb[i0 + c]
                            + prev.rgb[i1 + c]
                            + prev.rgb[i2 + c]
                            + prev.rgb[i3 + c])
                            * 0.125;
                    }
                }
            }
            levels.push(MipLevel {
                w: nw,
                h: nh,
                rgb: next,
            });
        }
        Self { levels }
    }

    #[inline]
    fn sample_level(&self, level_idx: usize, u: f32, v: f32) -> [f32; 3] {
        let lvl = &self.levels[level_idx.min(self.levels.len() - 1)];
        let fx = (u * lvl.w as f32 - 0.5).clamp(0.0, (lvl.w - 1) as f32);
        let fy = (v * lvl.h as f32 - 0.5).clamp(0.0, (lvl.h - 1) as f32);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(lvl.w - 1);
        let y1 = (y0 + 1).min(lvl.h - 1);
        let wx = fx - x0 as f32;
        let wy = fy - y0 as f32;

        let i00 = (y0 * lvl.w + x0) * 3;
        let i10 = (y0 * lvl.w + x1) * 3;
        let i01 = (y1 * lvl.w + x0) * 3;
        let i11 = (y1 * lvl.w + x1) * 3;

        let w00 = (1.0 - wx) * (1.0 - wy);
        let w10 = wx * (1.0 - wy);
        let w01 = (1.0 - wx) * wy;
        let w11 = wx * wy;

        [
            lvl.rgb[i00] * w00 + lvl.rgb[i10] * w10 + lvl.rgb[i01] * w01 + lvl.rgb[i11] * w11,
            lvl.rgb[i00 + 1] * w00
                + lvl.rgb[i10 + 1] * w10
                + lvl.rgb[i01 + 1] * w01
                + lvl.rgb[i11 + 1] * w11,
            lvl.rgb[i00 + 2] * w00
                + lvl.rgb[i10 + 2] * w10
                + lvl.rgb[i01 + 2] * w01
                + lvl.rgb[i11 + 2] * w11,
        ]
    }

    /// Samples the backdrop at logical coordinate `(px, py)` blurred by `radius` pixels.
    #[inline]
    fn sample_bg(&self, px: f32, py: f32, radius: f32, inv_w: f32, inv_h: f32) -> [f32; 3] {
        let u = (px * inv_w).clamp(0.0, 1.0);
        let v = (py * inv_h).clamp(0.0, 1.0);
        if radius < 0.35 {
            return self.sample_level(0, u, v);
        }
        let max_lod = (self.levels.len() - 1) as f32;
        let lod = (1.0 + radius * 0.75).log2().clamp(0.0, max_lod);
        let l0 = lod.floor() as usize;
        let frac = lod - l0 as f32;
        let a = self.sample_level(l0, u, v);
        if frac < 0.02 || l0 + 1 >= self.levels.len() {
            return a;
        }
        let b = self.sample_level(l0 + 1, u, v);
        [
            lerp(a[0], b[0], frac),
            lerp(a[1], b[1], frac),
            lerp(a[2], b[2], frac),
        ]
    }

    #[inline]
    fn sample_wide(&self, px: f32, py: f32, radius: f32, inv_w: f32, inv_h: f32) -> [f32; 3] {
        let u = (px * inv_w).clamp(0.0, 1.0);
        let v = (py * inv_h).clamp(0.0, 1.0);
        let max_lod = (self.levels.len() - 1) as f32;
        let lod = (1.0 + radius * 0.75).log2().round().clamp(0.0, max_lod) as usize;
        self.sample_level(lod, u, v)
    }
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn luma(c: [f32; 3]) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}

#[inline]
fn vibrance(c: [f32; 3], s: f32) -> [f32; 3] {
    let l = luma(c);
    [
        lerp(l, c[0], s).max(0.0),
        lerp(l, c[1], s).max(0.0),
        lerp(l, c[2], s).max(0.0),
    ]
}

/// Continuous-curvature superellipse SDF + outward normal (`rust-glass/common.wgsl`).
#[inline]
fn sd_squircle(px: f32, py: f32, hx: f32, hy: f32, rx: f32, ry: f32, n: f32) -> (f32, f32, f32) {
    let rx = rx.min(hx).max(0.001);
    let ry = ry.min(hy).max(0.001);
    let sx = if px >= 0.0 { 1.0 } else { -1.0 };
    let sy = if py >= 0.0 { 1.0 } else { -1.0 };
    let qx = px.abs() - (hx - rx);
    let qy = py.abs() - (hy - ry);
    if qx > 0.0 && qy > 0.0 {
        let ux = qx / rx;
        let uy = qy / ry;
        let l = (ux.powf(n) + uy.powf(n)).powf(1.0 / n);
        let k = l.powf(1.0 - n);
        let gx = ux.powf(n - 1.0) * k / rx;
        let gy = uy.powf(n - 1.0) * k / ry;
        let gl = (gx * gx + gy * gy).sqrt().max(1e-5);
        ((l - 1.0) / gl, sx * gx / gl, sy * gy / gl)
    } else {
        let ex = qx - rx;
        let ey = qy - ry;
        if ex > ey {
            (ex, sx, 0.0)
        } else {
            (ey, 0.0, sy)
        }
    }
}

/// Quarter-circle bevel profile: 1 at the rim, falling steeply to 0 at the end of the curved zone.
#[inline]
fn bevel(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - (1.0 - u * u).max(0.0).sqrt()
}

/// Resolves continuous corner extent & superellipse exponent (`Corner::Radius(r)`).
#[inline]
fn resolve_corner(radius: f32, half_min: f32) -> (f32, f32) {
    let want = radius * 1.35;
    let room = (half_min - radius).max(0.0) / (want - radius).max(0.01);
    let k = room.clamp(0.0, 1.0);
    (lerp(radius.min(half_min), want, k).max(0.01), lerp(2.0, 2.83, k))
}

/// Renders the optical Liquid Glass panel (with refracted bevel, chromatic dispersion, rim light,
/// and soft colored drop shadow) into a straight-alpha BGRA buffer of size `total_w * total_h * 4`.
pub fn render_glass_bgra(
    backdrop: &ScreenBackdrop,
    panel_rect_px: (i32, i32, i32, i32),
    scale: f32,
    params: GlassParams,
) -> (u32, u32, Vec<u8>) {
    let scale = scale.max(0.5);
    let menu_w = (panel_rect_px.2 as f32 / scale).round().max(32.0);
    let menu_h = (panel_rect_px.3 as f32 / scale).round().max(32.0);

    let pad_x = params.style.pad_x();
    let pad_top = params.style.pad_top();
    let pad_bottom = params.style.pad_bottom();
    let corner_radius = params.style.corner_radius();

    let total_w = (menu_w + pad_x * 2.0).round() as usize;
    let total_h = (menu_h + pad_top + pad_bottom).round() as usize;

    let pad_x_px = (pad_x * scale).round() as i32;
    let pad_top_px = (pad_top * scale).round() as i32;
    let pad_bottom_px = (pad_bottom * scale).round() as i32;
    let src_x = panel_rect_px.0 - pad_x_px;
    let src_y = panel_rect_px.1 - pad_top_px;
    let src_w = panel_rect_px.2 + pad_x_px * 2;
    let src_h = panel_rect_px.3 + pad_top_px + pad_bottom_px;

    let base_rgb = backdrop.extract_logical(src_x, src_y, src_w, src_h, total_w, total_h);
    let pyramid = BlurPyramid::build(total_w, total_h, base_rgb);

    let t = (f32::from(params.menu_opacity.min(100)) / 100.0).clamp(0.0, 1.0);
    let darkness = if params.is_dark { 1.0_f32 } else { 0.0_f32 };
    let is_spatial = params.style == GlassStyle::Spatial;

    let (
        inner_amount,
        inner_height,
        outer_amount,
        outer_height,
        base_dispersion,
        body_blur,
        saturation,
        face_lo,
        face_hi,
        rim_strength,
        rim_width,
        rim_base,
        dark_edge,
        light_spill,
        inner_glow,
        inner_shadow,
        shadow_alpha,
        shadow_radius,
        shadow_y,
        shadow_tint,
        light_x,
        light_y,
    ): (
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
        f32,
    ) = match params.style {
        GlassStyle::LiquidGlass => (
            lerp(24.0, 34.0, t),
            lerp(18.0, 25.0, t),
            4.0,
            5.0,
            lerp(0.22, 0.12, t),
            lerp(1.6, 10.5, t),
            lerp(1.32, 1.62, t),
            if params.is_dark {
                lerp(0.04, 0.09, t)
            } else {
                lerp(0.44, 0.76, t)
            },
            if params.is_dark {
                lerp(0.56, 0.34, t)
            } else {
                1.0
            },
            lerp(0.92, 0.78, t),
            0.9,
            if params.is_dark { 0.30 } else { 0.38 },
            if params.is_dark { 0.24 } else { 0.18 },
            lerp(0.18, 0.28, t),
            0.13,
            0.06,
            if params.is_dark { 0.36 } else { 0.22 },
            22.0,
            9.0,
            if params.is_dark { 0.25 } else { 0.38 },
            -0.55,
            -0.835_164_6,
        ),
        GlassStyle::Spatial => (
            // Deep velvety frosted spatial glass with gentle edge depth, zero chromatic fringes,
            // overhead softbox lighting, crisp specular 3D glass rim, and deeper floating shadow.
            4.5,
            14.0,
            1.5,
            3.0,
            0.0,
            lerp(12.0, 26.0, t),
            lerp(1.45, 1.85, t),
            if params.is_dark {
                lerp(0.11, 0.20, t)
            } else {
                lerp(0.54, 0.80, t)
            },
            if params.is_dark {
                lerp(0.48, 0.32, t)
            } else {
                0.99
            },
            if params.is_dark { 0.78 } else { 0.90 },
            1.2,
            if params.is_dark { 0.24 } else { 0.44 },
            if params.is_dark { 0.16 } else { 0.12 },
            lerp(0.10, 0.16, t),
            0.16,
            0.05,
            if params.is_dark { 0.44 } else { 0.24 },
            25.0,
            12.0,
            if params.is_dark { 0.18 } else { 0.26 },
            -0.30,
            -0.953_939_2,
        ),
    };

    let cx = pad_x + menu_w * 0.5;
    let cy = pad_top + menu_h * 0.5;
    let hx = menu_w * 0.5;
    let hy = menu_h * 0.5;
    let half_min = hx.min(hy);
    let (cr, power) = resolve_corner(corner_radius, half_min);

    let inv_w = 1.0 / total_w as f32;
    let inv_h = 1.0 / total_h as f32;
    let body_len = (half_min * 0.95).min(34.0).max(1.0);
    let band_w = (inner_height * 0.55).min(half_min * 0.5).max(2.0);
    let flat_margin = inner_height + 3.0;
    let tint_a = if params.tint_rgb.is_some() { 0.26 } else { 0.0 };

    // Fast path: flat interior pixels (depth > flat_margin) have zero bevel bend, dispersion, or rim.
    let mut out = vec![0u8; total_w * total_h * 4];

    for y in 0..total_h {
        let py = y as f32 + 0.5;
        let rel_y = py - cy;
        let row_off = y * total_w * 4;

        for x in 0..total_w {
            let px = x as f32 + 0.5;
            let rel_x = px - cx;
            let (d, nx, ny) = sd_squircle(rel_x, rel_y, hx, hy, cr, cr, power);
            let cov = smoothstep(0.72, -0.72, d);

            // Soft light-tinted drop shadow outside the glass outline.
            let mut under_r = 0.0_f32;
            let mut under_g = 0.0_f32;
            let mut under_b = 0.0_f32;
            let mut under_a = 0.0_f32;
            if cov < 1.0 {
                let (ds, _, _) = sd_squircle(rel_x, rel_y - shadow_y, hx, hy, cr, cr, power);
                // Keep logistic falloff tight enough that alpha reaches <1/255 before the HWND edge.
                let soft = 1.0 / (1.0 + (ds / (shadow_radius * 0.18)).exp());
                let contact = (-d.max(0.0) / 1.2).exp() * dark_edge.min(0.3) * 0.30;
                // Feather smoothly to zero over the outer 5px so the shadow never clips at the HWND edge.
                let edge_dist = px
                    .min(py)
                    .min(total_w as f32 - px)
                    .min(total_h as f32 - py);
                let edge_fade = smoothstep(0.0, 5.0, edge_dist);
                let a = ((shadow_alpha * soft + contact) * edge_fade).clamp(0.0, 1.0);
                if a > 0.003 {
                    under_a = a;
                    if shadow_tint > 0.0 {
                        let qx = px - nx * (d.max(0.0) + half_min * 0.95);
                        let qy = py - ny * (d.max(0.0) + half_min * 0.95);
                        let spread = (half_min * 1.6).max(10.0);
                        let bg = vibrance(
                            pyramid.sample_wide(
                                lerp(qx, cx, 0.55),
                                lerp(qy, cy, 0.55),
                                spread,
                                inv_w,
                                inv_h,
                            ),
                            2.2,
                        );
                        under_r = (bg[0] * bg[0] * 1.05).min(1.0) * shadow_tint;
                        under_g = (bg[1] * bg[1] * 1.05).min(1.0) * shadow_tint;
                        under_b = (bg[2] * bg[2] * 1.05).min(1.0) * shadow_tint;
                    }
                }
            }

            let (final_r, final_g, final_b, final_a) = if cov > 0.0 {
                let depth = (-d).max(0.0);
                let mut c = if depth > flat_margin {
                    // Flat interior: zero bevel displacement, single mip lookup!
                    pyramid.sample_bg(px, py, body_blur, inv_w, inv_h)
                } else {
                    // Curved bevel zone: real refraction + RGB chromatic dispersion + clearer rim!
                    let facing = nx * light_x + ny * light_y;
                    let far = (-facing).max(0.0);
                    let even = lerp(1.0, -0.55, smoothstep(0.0, 0.5, far));
                    let disp = base_dispersion * even;

                    let shift = outer_amount * bevel(depth / outer_height)
                        - inner_amount * bevel(depth / inner_height);
                    let blur = body_blur * lerp(0.38, 1.0, smoothstep(0.0, inner_height, depth));

                    let mut col = if (shift * disp).abs() > 0.30 {
                        let sr = shift * (1.0 + disp);
                        let sb = shift * (1.0 - disp);
                        let cr_s =
                            pyramid.sample_bg(px + nx * sr, py + ny * sr, blur, inv_w, inv_h);
                        let cg_s =
                            pyramid.sample_bg(px + nx * shift, py + ny * shift, blur, inv_w, inv_h);
                        let cb_s =
                            pyramid.sample_bg(px + nx * sb, py + ny * sb, blur, inv_w, inv_h);
                        [cr_s[0], cg_s[1], cb_s[2]]
                    } else {
                        pyramid.sample_bg(px + nx * shift, py + ny * shift, blur, inv_w, inv_h)
                    };

                    // Surrounding light spill onto the curved edge.
                    let spill = light_spill
                        * (1.0 - 0.5 * darkness)
                        * (-depth / (inner_height * 0.8)).exp();
                    if spill > 0.008 {
                        let qx = px + nx * (inner_height * 0.8 + 6.0);
                        let qy = py + ny * (inner_height * 0.8 + 6.0);
                        let wide = vibrance(pyramid.sample_wide(qx, qy, 14.0, inv_w, inv_h), 1.5);
                        col[0] = lerp(col[0], wide[0], spill);
                        col[1] = lerp(col[1], wide[1], spill);
                        col[2] = lerp(col[2], wide[2], spill);
                    }
                    col
                };

                // Vibrance & face luminance remapping.
                c = vibrance(c, saturation);
                let lum = luma(c);
                let range = face_hi - face_lo;
                c[0] = face_lo + c[0] * range;
                c[1] = face_lo + c[1] * range;
                c[2] = face_lo + c[2] * range;

                // Spatial UI overhead softbox lighting & cool atmospheric depth across the slab.
                if is_spatial {
                    let v_top = (1.0 - ((rel_y + hy) / (2.0 * hy).max(1.0)).clamp(0.0, 1.0)).powf(1.8);
                    let sheen = v_top * if params.is_dark { 0.055 } else { 0.09 };
                    c[0] = lerp(c[0], 1.0, sheen);
                    c[1] = lerp(c[1], 1.0, sheen);
                    c[2] = lerp(c[2], 1.0, sheen);
                    if params.is_dark {
                        c[1] = (c[1] + 0.008).min(1.0);
                        c[2] = (c[2] + 0.022).min(1.0);
                    }
                }

                // Optional Windows accent glass tint following backdrop luminance.
                if let Some(trgb) = params.tint_rgb {
                    let scale_l = 0.86 + 0.26 * lum;
                    let lift = 0.05 * lum;
                    c[0] = lerp(c[0], trgb[0] * scale_l + lift, tint_a);
                    c[1] = lerp(c[1], trgb[1] * scale_l + lift, tint_a);
                    c[2] = lerp(c[2], trgb[2] * scale_l + lift, tint_a);
                }

                // Directional inner shadow / focused far-side inner glow + dark edge + specular rim.
                if depth < body_len {
                    let facing = nx * light_x + ny * light_y;
                    let near = facing.max(0.0);
                    let far = (-facing).max(0.0);
                    let e = 1.0 - smoothstep(0.0, body_len, depth);
                    let e2 = e * e;
                    let shade_mul = 1.0 - inner_shadow * e2 * near;
                    c[0] *= shade_mul;
                    c[1] *= shade_mul;
                    c[2] *= shade_mul;
                    let glow_k = inner_glow * e2 * far;
                    c[0] = lerp(c[0], 1.0, glow_k);
                    c[1] = lerp(c[1], 1.0, glow_k);
                    c[2] = lerp(c[2], 1.0, glow_k);

                    // Thin dark edge right inside the outline (takes vibrant tint of body).
                    if depth < 2.2 {
                        let gx = (depth - 0.18).max(0.0) / 0.7;
                        let edge = (-gx * gx).exp();
                        if edge > 0.01 {
                            let qx = lerp(px - nx * half_min, cx, 0.8);
                            let qy = lerp(py - ny * half_min, cy, 0.8);
                            let body_c = vibrance(
                                pyramid.sample_wide(qx, qy, (half_min * 0.85).max(6.0), inv_w, inv_h),
                                4.0,
                            );
                            let k = dark_edge * edge * (1.0 - 0.92 * smoothstep(0.1, 0.8, far));
                            c[0] = lerp(c[0], body_c[0] * 0.5, k);
                            c[1] = lerp(c[1], body_c[1] * 0.5, k);
                            c[2] = lerp(c[2], body_c[2] * 0.5, k);
                        }
                    }

                    // Soft turning band on light glass so the curve reads as 3D depth.
                    if depth < band_w && darkness < 0.5 {
                        let band = 1.0 - smoothstep(0.0, band_w, depth);
                        let bk = band * band * 0.05;
                        c[0] *= 1.0 - bk;
                        c[1] *= 1.0 - bk;
                        c[2] *= 1.0 - bk;
                    }

                    // Luminous specular rim light + far-side caustic halo.
                    if depth < 12.0 {
                        let lx = (depth - rim_width * 0.55) / (rim_width * 0.68);
                        let line = (-lx * lx).exp();
                        let soft = (-depth / (rim_width * 3.2)).exp();
                        let profile = 0.55 * line + 0.45 * soft * (1.0 - 0.5 * darkness);
                        let halo = (-depth / 2.0).exp()
                            * (inner_glow * 2.4).min(0.6)
                            * smoothstep(0.0, 0.5, far);
                        let dir = (1.0 - 0.9 * dark_edge) * near.powf(1.6) + far.powf(1.2);
                        let key = rim_base + (1.0 - rim_base) * dir.min(1.0);
                        let vib_c = vibrance(c, 1.4);
                        let rim_r = lerp(1.0, (vib_c[0] * 1.5 + 0.15).min(1.0), 0.25);
                        let rim_g = lerp(1.0, (vib_c[1] * 1.5 + 0.15).min(1.0), 0.25);
                        let rim_b = lerp(1.0, (vib_c[2] * 1.5 + 0.15).min(1.0), 0.25);
                        let rim_a = (rim_strength * (key * profile + dir * halo)).clamp(0.0, 1.0);
                        c[0] = lerp(c[0], rim_r, rim_a);
                        c[1] = lerp(c[1], rim_g, rim_a);
                        c[2] = lerp(c[2], rim_b, rim_a);
                    }
                }

                // Composite glass (`cov`) over translucent drop shadow (`under`) into straight alpha.
                let out_a = cov + under_a * (1.0 - cov);
                if out_a > 1e-4 {
                    let inv_a = 1.0 / out_a;
                    let cr_f = (c[0].clamp(0.0, 1.0) * cov + under_r * under_a * (1.0 - cov)) * inv_a;
                    let cg_f = (c[1].clamp(0.0, 1.0) * cov + under_g * under_a * (1.0 - cov)) * inv_a;
                    let cb_f = (c[2].clamp(0.0, 1.0) * cov + under_b * under_a * (1.0 - cov)) * inv_a;
                    (cr_f, cg_f, cb_f, out_a)
                } else {
                    (0.0, 0.0, 0.0, 0.0)
                }
            } else {
                (under_r, under_g, under_b, under_a)
            };

            // Interleaved gradient noise dither (eliminates 8-bit gradient banding).
            let n = (52.982_918 * (px * 0.067_110_56 + py * 0.005_837_15).fract()).fract() - 0.5;
            let dither = n / 255.0;

            let idx = row_off + x * 4;
            out[idx] = ((final_b + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 1] = ((final_g + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 2] = ((final_r + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 3] = (final_a.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }

    (total_w as u32, total_h as u32, out)
}

/// Encodes a top-down 32-bit BGRA buffer into an uncompressed `BITMAPV4HEADER` BMP with explicit
/// alpha channel mask so GPUI decodes it into an `Arc<RenderImage>` with full per-pixel alpha.
fn encode_bgra_bmp(width: u32, height: u32, bgra: &[u8]) -> Vec<u8> {
    const FILE_HEADER_SIZE: u32 = 14;
    const V4_HEADER_SIZE: u32 = 108;
    const PIXEL_OFFSET: u32 = FILE_HEADER_SIZE + V4_HEADER_SIZE;
    let pixel_bytes = bgra.len() as u32;
    let file_size = PIXEL_OFFSET + pixel_bytes;

    let mut bmp = Vec::with_capacity(file_size as usize);
    // BITMAPFILEHEADER (14 bytes)
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&PIXEL_OFFSET.to_le_bytes());

    // BITMAPV4HEADER (108 bytes)
    bmp.extend_from_slice(&V4_HEADER_SIZE.to_le_bytes());
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(-(height as i32)).to_le_bytes()); // negative = top-down
    bmp.extend_from_slice(&1u16.to_le_bytes()); // planes
    bmp.extend_from_slice(&32u16.to_le_bytes()); // bpp
    bmp.extend_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
    bmp.extend_from_slice(&pixel_bytes.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes()); // 72 DPI X
    bmp.extend_from_slice(&2835i32.to_le_bytes()); // 72 DPI Y
    bmp.extend_from_slice(&0u32.to_le_bytes()); // clrUsed
    bmp.extend_from_slice(&0u32.to_le_bytes()); // clrImportant
    // BGRA channel masks
    bmp.extend_from_slice(&0x00FF_0000u32.to_le_bytes()); // Red mask
    bmp.extend_from_slice(&0x0000_FF00u32.to_le_bytes()); // Green mask
    bmp.extend_from_slice(&0x0000_00FFu32.to_le_bytes()); // Blue mask
    bmp.extend_from_slice(&0xFF00_0000u32.to_le_bytes()); // Alpha mask
    bmp.extend_from_slice(b"Win "); // LCS_WINDOWS_COLOR_SPACE
    bmp.extend_from_slice(&[0u8; 48]); // endpoints (36) + gamma RGB (12)

    bmp.extend_from_slice(bgra);
    bmp
}

/// Renders the optical Liquid Glass panel directly into a GPU-ready GPUI `Arc<RenderImage>`.
pub fn render_glass_image(
    backdrop: &ScreenBackdrop,
    panel_rect_px: (i32, i32, i32, i32),
    scale: f32,
    params: GlassParams,
    cx: &App,
) -> Option<Arc<RenderImage>> {
    let (w, h, bgra) = render_glass_bgra(backdrop, panel_rect_px, scale, params);
    let bmp = encode_bgra_bmp(w, h, &bgra);
    Image::from_bytes(ImageFormat::Bmp, bmp)
        .to_image_data(cx.svg_renderer())
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_shader_produces_opaque_body_specular_rim_and_transparent_corners() {
        // Checkerboard + colorful gradient backdrop so refraction & dispersion are non-trivial.
        let w = 220usize;
        let h = 180usize;
        let mut rgb = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                rgb.push((x as f32) / (w as f32));
                rgb.push((y as f32) / (h as f32));
                rgb.push(if ((x / 16) + (y / 16)) % 2 == 0 {
                    0.9
                } else {
                    0.15
                });
            }
        }
        let backdrop = ScreenBackdrop::from_rgb(0, 0, w, h, rgb);
        let (out_w, out_h, bgra) = render_glass_bgra(
            &backdrop,
            (20, 14, 180, 138),
            1.0,
            GlassParams {
                style: GlassStyle::LiquidGlass,
                is_dark: false,
                menu_opacity: 65,
                tint_rgb: None,
            },
        );
        assert_eq!(out_w, 220);
        assert_eq!(out_h, 180);

        // Far top-left corner outside squircle + shadow should be nearly fully transparent.
        let corner_a = bgra[3];
        assert!(corner_a < 20, "expected transparent corner, got alpha={corner_a}");

        // Center of glass panel must be fully opaque.
        let center_idx = ((out_h as usize / 2) * out_w as usize + (out_w as usize / 2)) * 4;
        assert_eq!(bgra[center_idx + 3], 255);
    }

    #[test]
    fn spatial_glass_renders_frosted_slab_with_clean_zero_alpha_corners() {
        let w = 224usize;
        let h = 190usize;
        let rgb = vec![0.35_f32; w * h * 3];
        let backdrop = ScreenBackdrop::from_rgb(0, 0, w, h, rgb);
        let (out_w, out_h, bgra) = render_glass_bgra(
            &backdrop,
            (22, 16, 180, 140),
            1.0,
            GlassParams {
                style: GlassStyle::Spatial,
                is_dark: true,
                menu_opacity: 65,
                tint_rgb: None,
            },
        );
        assert_eq!(out_w, 224);
        assert_eq!(out_h, 190);
        // Outer edge shadow feather guarantees zero alpha at the window boundary.
        assert_eq!(bgra[3], 0);
        let center_idx = ((out_h as usize / 2) * out_w as usize + (out_w as usize / 2)) * 4;
        assert_eq!(bgra[center_idx + 3], 255);
    }

    #[test]
    fn bgra_bmp_roundtrip_preserves_alpha_and_channels() {
        // 2x1 BGRA pixels: (B=10, G=20, R=30, A=255) and (B=40, G=50, R=60, A=0).
        let bgra = vec![10, 20, 30, 255, 40, 50, 60, 0];
        let bmp = encode_bgra_bmp(2, 1, &bgra);
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(bmp.len(), 14 + 108 + 8);
        assert_eq!(&bmp[122..], &bgra[..]);
    }
}
