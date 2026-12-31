use std::{collections::HashMap, slice, sync::{Arc, LazyLock}};

use anyhow::{Context, Result};
use parking_lot::Mutex;
use windows::Win32::{
    Foundation::HWND,
    Graphics::{
        Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
        Direct3D11::{
            D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
            D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
            D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_ZERO, D3D11_BUFFER_DESC,
            D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_CPU_ACCESS_WRITE, D3D11_DEPTH_STENCIL_DESC,
            D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_MAP_WRITE_DISCARD, D3D11_TEXTURE2D_DESC,
            D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT, ID3D11BlendState,
            ID3D11Buffer, ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device,
            ID3D11DeviceContext, ID3D11PixelShader, ID3D11RenderTargetView, ID3D11SamplerState,
            ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
        },
        Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
    },
};

use crate::directx_renderer::shader_resources::{ShaderModule, ShaderStage, shader_bytes};

/// Raw top-down 32-bit BGRA desktop capture uploaded directly to D3D11 with zero CPU float conversion.
#[derive(Clone)]
pub struct GlassBackdrop {
    /// Monotonic capture identifier; the GPU only re-uploads & re-blurs when this changes.
    pub id: u64,
    /// Physical screen origin of the captured rectangle.
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
    /// Top-down 32-bit BGRA pixel buffer (`width * height * 4` bytes).
    pub bgra: Vec<u8>,
    /// Precomputed average backdrop luminance (`0.0..=1.0`) for adaptive glass contrast.
    pub avg_luma: f32,
}

/// Per-window GPU optical glass configuration rendered behind GPUI content.
#[derive(Clone)]
pub struct GlassLayer {
    pub backdrop: Arc<GlassBackdrop>,
    /// Physical screen origin of this HWND's client area (`panel_x - pad_x_px`, `panel_y - pad_top_px`).
    pub window_origin_x: i32,
    pub window_origin_y: i32,
    /// Glass body rectangle inside the HWND client area: `[pad_x_px, pad_top_px, menu_w_px, menu_h_px]`.
    pub panel_rect: [f32; 4],
    /// Corner radius in physical device pixels.
    pub corner_radius_px: f32,
    /// DPI scale factor (`>= 1.0`).
    pub scale: f32,
    /// `0` = LiquidGlass, `1` = Spatial.
    pub style: u32,
    pub is_dark: bool,
    /// Normalized user opacity (`0.0..=1.0`).
    pub menu_opacity: f32,
    /// Optional accent glass tint `[r, g, b, strength]` (`strength == 0.0` disables tint).
    pub tint_rgb: [f32; 4],
    /// Live cursor position in physical window px `[x, y, active (0.0 or 1.0)]`.
    pub cursor_pos: [f32; 3],
    /// Live hovered menu item / button capsule `[x_px, y_px, w_px, h_px, radius_px]` (`w <= 0` = none).
    pub hover_pill: [f32; 5],
    /// Precomputed average luminance (`0.0..=1.0`) behind this specific panel.
    pub panel_luma: f32,
}

static GLASS_LAYERS: LazyLock<Mutex<HashMap<isize, GlassLayer>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Registers or replaces the active GPU optical glass backdrop for `hwnd_raw`.
pub fn set_glass_layer(hwnd_raw: isize, layer: GlassLayer) {
    if hwnd_raw == 0 {
        return;
    }
    GLASS_LAYERS.lock().insert(hwnd_raw, layer);
}

/// Updates only the live cursor position and hovered glass pill for an active glass window
/// without touching or re-uploading the GPU backdrop texture.
pub fn update_glass_interaction(hwnd_raw: isize, cursor_pos: [f32; 3], hover_pill: [f32; 5]) {
    if hwnd_raw == 0 {
        return;
    }
    if let Some(layer) = GLASS_LAYERS.lock().get_mut(&hwnd_raw) {
        layer.cursor_pos = cursor_pos;
        layer.hover_pill = hover_pill;
    }
}

/// Updates only the live cursor position without modifying the hovered glass pill.
pub fn update_glass_cursor(hwnd_raw: isize, cursor_pos: [f32; 3]) {
    if hwnd_raw == 0 {
        return;
    }
    if let Some(layer) = GLASS_LAYERS.lock().get_mut(&hwnd_raw) {
        layer.cursor_pos = cursor_pos;
    }
}

/// Updates only the hovered glass pill geometry without modifying the live cursor position.
pub fn update_glass_pill(hwnd_raw: isize, hover_pill: [f32; 5]) {
    if hwnd_raw == 0 {
        return;
    }
    if let Some(layer) = GLASS_LAYERS.lock().get_mut(&hwnd_raw) {
        layer.hover_pill = hover_pill;
    }
}

/// Removes the glass layer for `hwnd_raw` so CPU and GPU backdrop memory are freed immediately.
pub fn clear_glass_layer(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    GLASS_LAYERS.lock().remove(&hwnd_raw);
}

pub(crate) fn lookup_glass_layer(hwnd: HWND) -> Option<GlassLayer> {
    GLASS_LAYERS.lock().get(&(hwnd.0 as isize)).cloned()
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct GlassBlurParams {
    texel_size: [f32; 2],
    offset: f32,
    mode: u32, // 0 = Dual-Kawase downsample, 1 = Dual-Kawase upsample
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct LiquidGlassParams {
    viewport_size: [f32; 2],
    inv_backdrop_size: [f32; 2],
    backdrop_offset: [f32; 2],
    scale: f32,
    corner_radius_px: f32,
    panel_rect: [f32; 4],   // x, y, w, h in physical px
    tint_rgb: [f32; 4],     // r, g, b, strength
    cursor_pos: [f32; 4],   // x, y, active, avg_luma
    hover_pill: [f32; 4],   // x, y, w, h in physical px
    style_params: [f32; 4], // style (0=Liquid, 1=Spatial), is_dark, menu_opacity, hover_pill_radius
}

struct RenderTexture {
    width: u32,
    height: u32,
    _texture: ID3D11Texture2D,
    srv: ID3D11ShaderResourceView,
    rtv: ID3D11RenderTargetView,
}

impl RenderTexture {
    fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self> {
        let width = width.max(1);
        let height = height.max(1);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
        let texture = texture.context("CreateTexture2D failed for glass blur target")?;
        let mut srv = None;
        unsafe { device.CreateShaderResourceView(&texture, None, Some(&mut srv)) }?;
        let mut rtv = None;
        unsafe { device.CreateRenderTargetView(&texture, None, Some(&mut rtv)) }?;
        Ok(Self {
            width,
            height,
            _texture: texture,
            srv: srv.context("CreateShaderResourceView failed")?,
            rtv: rtv.context("CreateRenderTargetView failed")?,
        })
    }
}

struct BackdropPyramid {
    uploaded_id: u64,
    width: u32,
    height: u32,
    source_tex: ID3D11Texture2D,
    source_srv: ID3D11ShaderResourceView,
    // Dual-Kawase pyramid: downsample 0->1->2->3, then upsample 3->2_up->1_up.
    down1: RenderTexture,
    down2: RenderTexture,
    down3: RenderTexture,
    up2: RenderTexture,
    up1: RenderTexture,
}

impl BackdropPyramid {
    fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self> {
        let width = width.max(1);
        let height = height.max(1);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut source_tex = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut source_tex)) }?;
        let source_tex = source_tex.context("CreateTexture2D failed for glass backdrop")?;
        let mut source_srv = None;
        unsafe { device.CreateShaderResourceView(&source_tex, None, Some(&mut source_srv)) }?;

        let w1 = (width / 2).max(1);
        let h1 = (height / 2).max(1);
        let w2 = (w1 / 2).max(1);
        let h2 = (h1 / 2).max(1);
        let w3 = (w2 / 2).max(1);
        let h3 = (h2 / 2).max(1);

        Ok(Self {
            uploaded_id: 0,
            width,
            height,
            source_tex,
            source_srv: source_srv.context("CreateShaderResourceView failed for backdrop")?,
            down1: RenderTexture::new(device, w1, h1)?,
            down2: RenderTexture::new(device, w2, h2)?,
            down3: RenderTexture::new(device, w3, h3)?,
            up2: RenderTexture::new(device, w2, h2)?,
            up1: RenderTexture::new(device, w1, h1)?,
        })
    }
}

pub(crate) struct LiquidGlassGpu {
    blur_vs: ID3D11VertexShader,
    blur_ps: ID3D11PixelShader,
    glass_vs: ID3D11VertexShader,
    glass_ps: ID3D11PixelShader,
    blur_cb: ID3D11Buffer,
    glass_cb: ID3D11Buffer,
    opaque_blend: ID3D11BlendState,
    alpha_blend: ID3D11BlendState,
    no_depth: ID3D11DepthStencilState,
    pyramid: Option<BackdropPyramid>,
}

impl LiquidGlassGpu {
    pub(crate) fn new(device: &ID3D11Device) -> Result<Self> {
        let blur_vs = create_vs(device, shader_bytes(ShaderModule::GlassBlur, ShaderStage::Vertex)?)?;
        let blur_ps =
            create_ps(device, shader_bytes(ShaderModule::GlassBlur, ShaderStage::Fragment)?)?;
        let glass_vs =
            create_vs(device, shader_bytes(ShaderModule::LiquidGlass, ShaderStage::Vertex)?)?;
        let glass_ps =
            create_ps(device, shader_bytes(ShaderModule::LiquidGlass, ShaderStage::Fragment)?)?;

        let blur_cb = create_cb::<GlassBlurParams>(device)?;
        let glass_cb = create_cb::<LiquidGlassParams>(device)?;

        let opaque_blend = {
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0].BlendEnable = false.into();
            desc.RenderTarget[0].SrcBlend = D3D11_BLEND_ONE;
            desc.RenderTarget[0].DestBlend = D3D11_BLEND_ZERO;
            desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
            desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
            desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_ZERO;
            desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
            desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
            let mut state = None;
            unsafe { device.CreateBlendState(&desc, Some(&mut state)) }?;
            state.context("CreateBlendState opaque failed")?
        };

        let alpha_blend = {
            let mut desc = D3D11_BLEND_DESC::default();
            desc.RenderTarget[0].BlendEnable = true.into();
            desc.RenderTarget[0].BlendOp = D3D11_BLEND_OP_ADD;
            desc.RenderTarget[0].BlendOpAlpha = D3D11_BLEND_OP_ADD;
            desc.RenderTarget[0].SrcBlend = D3D11_BLEND_SRC_ALPHA;
            desc.RenderTarget[0].SrcBlendAlpha = D3D11_BLEND_ONE;
            desc.RenderTarget[0].DestBlend = D3D11_BLEND_INV_SRC_ALPHA;
            desc.RenderTarget[0].DestBlendAlpha = D3D11_BLEND_INV_SRC_ALPHA;
            desc.RenderTarget[0].RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
            let mut state = None;
            unsafe { device.CreateBlendState(&desc, Some(&mut state)) }?;
            state.context("CreateBlendState alpha failed")?
        };

        let no_depth = {
            let desc = D3D11_DEPTH_STENCIL_DESC {
                DepthEnable: false.into(),
                DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
                StencilEnable: false.into(),
                ..Default::default()
            };
            let mut state = None;
            unsafe { device.CreateDepthStencilState(&desc, Some(&mut state)) }?;
            state.context("CreateDepthStencilState failed")?
        };

        Ok(Self {
            blur_vs,
            blur_ps,
            glass_vs,
            glass_ps,
            blur_cb,
            glass_cb,
            opaque_blend,
            alpha_blend,
            no_depth,
            pyramid: None,
        })
    }

    pub(crate) fn release_backdrop(&mut self) {
        self.pyramid = None;
    }

    fn run_blur_pass(
        &self,
        ctx: &ID3D11DeviceContext,
        sampler: &[Option<ID3D11SamplerState>],
        src_srv: &ID3D11ShaderResourceView,
        src_w: u32,
        src_h: u32,
        dst: &RenderTexture,
        offset: f32,
        mode: u32,
    ) -> Result<()> {
        let params = GlassBlurParams {
            texel_size: [1.0 / src_w.max(1) as f32, 1.0 / src_h.max(1) as f32],
            offset,
            mode,
        };
        write_cb(ctx, &self.blur_cb, &params)?;
        let vp = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: dst.width as f32,
            Height: dst.height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let rtv = [Some(dst.rtv.clone())];
        let srv = [Some(src_srv.clone())];
        let cb = [Some(self.blur_cb.clone())];
        let empty_srv: [Option<ID3D11ShaderResourceView>; 1] = [None];
        unsafe {
            ctx.OMSetRenderTargets(Some(&rtv), None);
            ctx.RSSetViewports(Some(slice::from_ref(&vp)));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            ctx.VSSetShader(&self.blur_vs, None);
            ctx.PSSetShader(&self.blur_ps, None);
            ctx.PSSetConstantBuffers(2, Some(&cb));
            ctx.PSSetSamplers(0, Some(sampler));
            ctx.PSSetShaderResources(0, Some(&srv));
            ctx.OMSetBlendState(&self.opaque_blend, None, 0xFFFF_FFFF);
            ctx.OMSetDepthStencilState(&self.no_depth, 0);
            ctx.Draw(4, 0);
            ctx.PSSetShaderResources(0, Some(&empty_srv));
        }
        Ok(())
    }

    fn ensure_pyramid(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        sampler: &[Option<ID3D11SamplerState>],
        backdrop: &GlassBackdrop,
    ) -> Result<()> {
        let expected_bytes = (backdrop.width as usize)
            .saturating_mul(backdrop.height as usize)
            .saturating_mul(4);
        if backdrop.width == 0 || backdrop.height == 0 || backdrop.bgra.len() < expected_bytes {
            return Ok(());
        }

        let needs_alloc = self.pyramid.as_ref().is_none_or(|p| {
            p.width != backdrop.width || p.height != backdrop.height
        });
        if needs_alloc {
            self.pyramid = Some(BackdropPyramid::new(device, backdrop.width, backdrop.height)?);
        }

        let needs_upload = self
            .pyramid
            .as_ref()
            .is_some_and(|p| p.uploaded_id != backdrop.id);
        if !needs_upload {
            return Ok(());
        }

        let pyr = self.pyramid.as_ref().unwrap();
        let row_pitch = backdrop.width * 4;
        unsafe {
            ctx.UpdateSubresource(
                &pyr.source_tex,
                0,
                None,
                backdrop.bgra.as_ptr().cast(),
                row_pitch,
                0,
            );
        }

        // Dual-Kawase blur pyramid on GPU: 3 smooth downsamples + 2 silky 8-tap upsamples (~0.1ms).
        self.run_blur_pass(ctx, sampler, &pyr.source_srv, pyr.width, pyr.height, &pyr.down1, 1.25, 0)?;
        self.run_blur_pass(
            ctx,
            sampler,
            &pyr.down1.srv,
            pyr.down1.width,
            pyr.down1.height,
            &pyr.down2,
            1.5,
            0,
        )?;
        self.run_blur_pass(
            ctx,
            sampler,
            &pyr.down2.srv,
            pyr.down2.width,
            pyr.down2.height,
            &pyr.down3,
            1.75,
            0,
        )?;
        self.run_blur_pass(
            ctx,
            sampler,
            &pyr.down3.srv,
            pyr.down3.width,
            pyr.down3.height,
            &pyr.up2,
            1.35,
            1,
        )?;
        self.run_blur_pass(
            ctx,
            sampler,
            &pyr.up2.srv,
            pyr.up2.width,
            pyr.up2.height,
            &pyr.up1,
            1.15,
            1,
        )?;

        if let Some(p) = self.pyramid.as_mut() {
            p.uploaded_id = backdrop.id;
        }
        Ok(())
    }

    /// Uploads/blurs the backdrop if its ID changed, then renders the full-resolution optical glass
    /// shader directly into the window's active render target.
    pub(crate) fn draw(
        &mut self,
        device: &ID3D11Device,
        ctx: &ID3D11DeviceContext,
        main_rtv: &Option<ID3D11RenderTargetView>,
        main_dsv: Option<&ID3D11DepthStencilView>,
        main_viewport: &D3D11_VIEWPORT,
        sampler: &[Option<ID3D11SamplerState>],
        layer: &GlassLayer,
    ) -> Result<()> {
        self.ensure_pyramid(device, ctx, sampler, &layer.backdrop)?;
        let Some(pyr) = self.pyramid.as_ref() else {
            return Ok(());
        };

        let params = LiquidGlassParams {
            viewport_size: [main_viewport.Width, main_viewport.Height],
            inv_backdrop_size: [1.0 / pyr.width.max(1) as f32, 1.0 / pyr.height.max(1) as f32],
            backdrop_offset: [
                (layer.window_origin_x - layer.backdrop.origin_x) as f32,
                (layer.window_origin_y - layer.backdrop.origin_y) as f32,
            ],
            scale: layer.scale.max(0.5),
            corner_radius_px: layer.corner_radius_px,
            panel_rect: layer.panel_rect,
            tint_rgb: layer.tint_rgb,
            cursor_pos: [
                layer.cursor_pos[0],
                layer.cursor_pos[1],
                layer.cursor_pos[2],
                layer.panel_luma,
            ],
            hover_pill: [
                layer.hover_pill[0],
                layer.hover_pill[1],
                layer.hover_pill[2],
                layer.hover_pill[3],
            ],
            style_params: [
                layer.style as f32,
                if layer.is_dark { 1.0 } else { 0.0 },
                layer.menu_opacity.clamp(0.0, 1.0),
                layer.hover_pill[4],
            ],
        };
        write_cb(ctx, &self.glass_cb, &params)?;

        let srvs = [
            Some(pyr.source_srv.clone()),
        ];
        let blur_srvs = [
            Some(pyr.up1.srv.clone()),
            Some(pyr.up2.srv.clone()),
            Some(pyr.down3.srv.clone()),
        ];
        let empty_t0: [Option<ID3D11ShaderResourceView>; 1] = [None];
        let empty_blur: [Option<ID3D11ShaderResourceView>; 3] = [None, None, None];
        let cb = [Some(self.glass_cb.clone())];

        unsafe {
            ctx.OMSetRenderTargets(Some(slice::from_ref(main_rtv)), main_dsv);
            ctx.RSSetViewports(Some(slice::from_ref(main_viewport)));
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            ctx.VSSetShader(&self.glass_vs, None);
            ctx.PSSetShader(&self.glass_ps, None);
            ctx.PSSetConstantBuffers(3, Some(&cb));
            ctx.PSSetSamplers(0, Some(sampler));
            ctx.PSSetShaderResources(0, Some(&srvs));
            ctx.PSSetShaderResources(4, Some(&blur_srvs));
            ctx.OMSetBlendState(&self.alpha_blend, None, 0xFFFF_FFFF);
            ctx.OMSetDepthStencilState(&self.no_depth, 0);
            ctx.Draw(4, 0);
            ctx.PSSetShaderResources(0, Some(&empty_t0));
            ctx.PSSetShaderResources(4, Some(&empty_blur));
        }
        Ok(())
    }
}

fn create_vs(device: &ID3D11Device, bytes: &[u8]) -> Result<ID3D11VertexShader> {
    let mut shader = None;
    unsafe { device.CreateVertexShader(bytes, None, Some(&mut shader)) }?;
    shader.context("CreateVertexShader failed")
}

fn create_ps(device: &ID3D11Device, bytes: &[u8]) -> Result<ID3D11PixelShader> {
    let mut shader = None;
    unsafe { device.CreatePixelShader(bytes, None, Some(&mut shader)) }?;
    shader.context("CreatePixelShader failed")
}

fn create_cb<T>(device: &ID3D11Device) -> Result<ID3D11Buffer> {
    const { assert!(std::mem::size_of::<T>() != 0 && std::mem::size_of::<T>().is_multiple_of(16)) };
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: std::mem::size_of::<T>() as u32,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: 0,
        StructureByteStride: 0,
    };
    let mut buffer = None;
    unsafe { device.CreateBuffer(&desc, None, Some(&mut buffer)) }?;
    buffer.context("CreateBuffer failed for glass cbuffer")
}

fn write_cb<T>(ctx: &ID3D11DeviceContext, buffer: &ID3D11Buffer, data: &T) -> Result<()> {
    unsafe {
        let mut mapped = std::mem::zeroed();
        ctx.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
        std::ptr::copy_nonoverlapping(data as *const T, mapped.pData.cast::<T>(), 1);
        ctx.Unmap(buffer, 0);
    }
    Ok(())
}
