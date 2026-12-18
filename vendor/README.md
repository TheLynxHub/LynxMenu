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
