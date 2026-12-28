# Patched GPUI Windows Crates

Minimal copies of `gpui_platform_windows 0.3.0` and `gpui_renderer_d3d11 0.3.0`
wired via `[patch.crates-io]` in the workspace `Cargo.toml` (Apache-2.0 license retained).

## Local Patches (ported from Ray-lea/Argus)

1. **`vendor/gpui_platform_windows/src/direct_write.rs`**:
   - Reads the monitor's DirectWrite pixel geometry (`RGB` -> `[54, 183, 19]`,
     `BGR` -> `[19, 183, 54]`, otherwise `[37, 182, 37]`).
   - Rasterizes non-emoji, non-aliased glyphs with `DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE`
     and `DWRITE_TEXTURE_CLEARTYPE_3x1` even on translucent/Acrylic windows, then
     collapses the 3x horizontal subpixel coverages into a single neutral R8 alpha
     channel in `rasterize_monochrome` so glyphs composite cleanly over Acrylic/glass.
2. **`vendor/gpui_renderer_d3d11/src/directx_atlas.rs`**:
   - Tags `AtlasKey::Glyph(_)` tiles via the unused `AtlasTile.padding = 1` field.
3. **`vendor/gpui_renderer_d3d11/src/shaders.hlsl`**:
   - Passes `is_glyph = sprite.tile.padding != 0u` from `monochrome_sprite_vertex` to
     `monochrome_sprite_fragment`.
   - Applies LCD contrast + gamma (`apply_contrast_and_gamma_correction3` with
     `subpixel_enhanced_contrast`, luminance-weighted to scalar alpha) for glyph tiles,
     and Skia/Chromium mask gamma (`skia_mask_gamma`) for dark non-glyph monochrome
     sprites on light backgrounds.
4. **GPU alpha scroll-edge fade (`vendor/gpui_renderer_d3d11/src/directx_renderer.rs`, `src/shaders.hlsl`)**:
   - Reads the invisible marker quad emitted by `HeroScrollShadow::alpha_mask(true)` into `GlobalParams` (`scroll_fade_rect`, `scroll_fade_extents`).
   - Multiplies output alpha by a smoothstep vertical edge fade for quads, shadows, underlines, and monochrome/subpixel/polychrome sprites whose `content_mask` lies inside the scroll viewport, skipping the opaque-quad fast path inside that region so scrolled content dissolves directly into live Acrylic/translucent backgrounds without a dark or white bar.
5. **Native D3D11 GPU Optical Liquid Glass & Spatial Glass (`vendor/gpui_renderer_d3d11/src/liquid_glass.rs`, `directx_renderer.rs`, `shaders.hlsl`, `build.rs`)**:
   - Uploads raw top-down BGRA desktop captures directly to a per-window GPU texture (re-uploaded only when the capture ID changes) and builds a 5-pass Dual-Kawase blur pyramid on the GPU (`glass_blur_vertex`/`glass_blur_fragment`).
   - Renders full physical-resolution optical glass (`liquid_glass_vertex`/`liquid_glass_fragment`) directly into the popup render target before GPUI UI passes: continuous-curvature Apple squircle SDF, dual-bevel lens refraction (outer lip, curved inner bevel, subtle shoulder pinch, and light chromatic dispersion), wide `t_glass_blur3` haze mixing, hue-preserving adaptive tone curve, directional inner shade/glow, tinted shadow, backdrop-colored dark edge hairline, color-kissed opposing specular rim with live cursor exposure glow/shimmer, and a live refractive glass capsule for hovered rows (`LiquidGlass`, optical bevel/tone/rim helpers adapted from `MasterKPG/rust-glass`, MIT OR Apache-2.0), plus velvety frosted visionOS glass (`Spatial`).
   - Pre-creates the lightweight shader objects in `D3D11Renderer::new` so the first right-click never stalls on shader creation, and releases GPU backdrop textures immediately on `clear_glass_layer` when menus close.
