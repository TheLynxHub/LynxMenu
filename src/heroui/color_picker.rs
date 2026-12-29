use std::time::Duration;

use gpui_kit::base::{
    Align, ColorPicker as BaseColorPicker, DeferredPopover, ElementExt as _, GlobalState,
    LogicalStyledExt as _, POPUP_PRIORITY, Placement, Positioner, Slider as BaseSlider,
    SliderIndicator, SliderThumb, SliderTrack,
    slider::{SliderEvent, SliderState},
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, Size, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, App, AppContext as _, Bounds, BoxShadow, Context, DragMoveEvent,
    ElementId, Empty, Entity, EntityId, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    Point, RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Subscription, Window, canvas, deferred, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder as _, px, relative,
};

use super::color_swatch_picker::{
    HeroColorSwatch, HeroColorSwatchPicker, HeroSwatchSize, format_hex, is_light_color,
    rgb8_to_hsla,
};
use super::tokens::{HeroMotion, HeroTokens};

/// Parses `#rgb`, `#rrggbb`, `rgb`, or `rrggbb` into 8-bit sRGB bytes.
pub fn parse_hex_rgb(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#').unwrap_or(value.trim());
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let ch = |i: usize| {
                let d = u8::from_str_radix(&hex[i..=i], 16).ok()?;
                Some(d * 0x11)
            };
            Some([ch(0)?, ch(1)?, ch(2)?])
        }
        6 => {
            let ch = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
            Some([ch(0)?, ch(2)?, ch(4)?])
        }
        _ => None,
    }
}

/// Converts HSV (`h` in `0.0..=360.0`, `s`/`v` in `0.0..=1.0`) to sRGB bytes.
pub fn hsv_to_rgb8(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0).floor() as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to_u8 = |ch: f32| ((ch + m).clamp(0.0, 1.0) * 255.0).round() as u8;
    [to_u8(r), to_u8(g), to_u8(b)]
}

/// Converts 8-bit sRGB bytes to HSV (`h` in `0.0..=360.0`, `s`/`v` in `0.0..=1.0`).
pub fn rgb8_to_hsv([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let h = if delta <= 1e-5 {
        0.0
    } else if (max - rf).abs() <= 1e-5 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() <= 1e-5 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };
    let s = if max <= 1e-5 { 0.0 } else { delta / max };
    (h, s, max)
}

const COLOR_AREA_THUMB_INSET_PX: f32 = 10.0;

#[derive(Clone)]
struct DragColorArea(EntityId);

/// Events emitted by [`HeroColorPickerState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroColorPickerEvent {
    Change([u8; 3]),
}

/// Retained state for [`HeroColorPicker`] (`color-picker.css` + `color-area.css` + `color-slider.css` + `color-field.css`).
pub struct HeroColorPickerState {
    color_rgb: [u8; 3],
    hsv: (f32, f32, f32),
    open: bool,
    dragging_area: bool,
    trigger_bounds: Bounds<Pixels>,
    area_bounds: Bounds<Pixels>,
    hue_slider: Entity<SliderState>,
    hex_input: Entity<InputState>,
    focus_handle: FocusHandle,
    content_focus_handle: FocusHandle,
    _deferred_context: Option<DeferredPopover>,
    _subscriptions: Vec<Subscription>,
}

#[allow(dead_code)]
impl HeroColorPickerState {
    pub fn new(initial_rgb: [u8; 3], window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hsv = rgb8_to_hsv(initial_rgb);
        let hue_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(360.0)
                .step(1.0)
                .default_value(hsv.0)
        });
        let hex_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_value(format_hex(initial_rgb), window, cx);
            input
        });

        let hue_sub = cx.subscribe_in(
            &hue_slider,
            window,
            |this, slider, event: &SliderEvent, window, cx| {
                let h = match event {
                    SliderEvent::Change(val) | SliderEvent::Release(val) => {
                        val.end().clamp(0.0, 360.0)
                    }
                };
                if (h - this.hsv.0).abs() > 0.01 {
                    let next_rgb = hsv_to_rgb8(h, this.hsv.1, this.hsv.2);
                    this.hsv.0 = h;
                    this.color_rgb = next_rgb;
                    let _ = slider;
                    this.write_hex_input(window, cx);
                    cx.emit(HeroColorPickerEvent::Change(next_rgb));
                    cx.notify();
                }
            },
        );

        let hex_sub = cx.subscribe_in(
            &hex_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = input.read(cx).value();
                    if let Some(rgb) = parse_hex_rgb(text.as_str())
                        && rgb != this.color_rgb
                    {
                        this.apply_rgb_internal(rgb, false, true, window, cx);
                    }
                }
                InputEvent::PressEnter { .. } => {
                    let text = input.read(cx).value();
                    if let Some(rgb) = parse_hex_rgb(text.as_str()) {
                        this.apply_rgb_internal(rgb, true, true, window, cx);
                    } else {
                        this.write_hex_input(window, cx);
                    }
                }
                _ => {}
            },
        );

        Self {
            color_rgb: initial_rgb,
            hsv,
            open: false,
            dragging_area: false,
            trigger_bounds: Bounds::default(),
            area_bounds: Bounds::default(),
            hue_slider,
            hex_input,
            focus_handle: cx.focus_handle(),
            content_focus_handle: cx.focus_handle(),
            _deferred_context: None,
            _subscriptions: vec![hue_sub, hex_sub],
        }
    }

    pub fn color(&self) -> [u8; 3] {
        self.color_rgb
    }

    pub fn hsla(&self) -> Hsla {
        rgb8_to_hsla(self.color_rgb)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Updates the picker color without emitting a [`HeroColorPickerEvent::Change`].
    pub fn set_color(&mut self, rgb: [u8; 3], window: &mut Window, cx: &mut Context<Self>) {
        if self.color_rgb == rgb {
            return;
        }
        self.apply_rgb_internal(rgb, true, false, window, cx);
    }

    /// Updates the picker color and emits [`HeroColorPickerEvent::Change`].
    pub fn pick_color(&mut self, rgb: [u8; 3], window: &mut Window, cx: &mut Context<Self>) {
        self.apply_rgb_internal(rgb, true, true, window, cx);
    }

    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        self.open = open;
        self.dragging_area = false;
        self._deferred_context = open.then(|| GlobalState::register_deferred_popover(cx));
        if open {
            self.write_hex_input(window, cx);
            let h = self.hsv.0;
            self.hue_slider
                .update(cx, |s, cx| s.set_value(h, window, cx));
            self.content_focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    pub fn toggle_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_open(!self.open, window, cx);
    }

    fn update_area_from_position(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inset = COLOR_AREA_THUMB_INSET_PX;
        let w = (f32::from(self.area_bounds.size.width) - inset * 2.0).max(1.0);
        let h = (f32::from(self.area_bounds.size.height) - inset * 2.0).max(1.0);
        if f32::from(self.area_bounds.size.width) <= 1.0
            || f32::from(self.area_bounds.size.height) <= 1.0
        {
            return;
        }
        let s = ((f32::from(position.x) - f32::from(self.area_bounds.origin.x) - inset) / w)
            .clamp(0.0, 1.0);
        let v = (1.0
            - (f32::from(position.y) - f32::from(self.area_bounds.origin.y) - inset) / h)
            .clamp(0.0, 1.0);
        self.hsv.1 = s;
        self.hsv.2 = v;
        let next_rgb = hsv_to_rgb8(self.hsv.0, s, v);
        self.color_rgb = next_rgb;
        self.write_hex_input(window, cx);
        cx.emit(HeroColorPickerEvent::Change(next_rgb));
        cx.notify();
    }

    fn apply_rgb_internal(
        &mut self,
        rgb: [u8; 3],
        write_hex: bool,
        emit: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (h, s, v) = rgb8_to_hsv(rgb);
        // Preserve the user's current hue when picking grayscale (s == 0) so the hue slider doesn't jump to red.
        let kept_h = if s <= 1e-4 { self.hsv.0 } else { h };
        self.hsv = (kept_h, s, v);
        self.color_rgb = rgb;
        self.hue_slider
            .update(cx, |slider, cx| slider.set_value(kept_h, window, cx));
        if write_hex {
            self.write_hex_input(window, cx);
        }
        if emit {
            cx.emit(HeroColorPickerEvent::Change(rgb));
        }
        cx.notify();
    }

    fn write_hex_input(&mut self, window: &mut Window, cx: &mut App) {
        let hex = format_hex(self.color_rgb);
        self.hex_input
            .update(cx, |input, cx| input.set_value(hex, window, cx));
    }
}

impl EventEmitter<HeroColorPickerEvent> for HeroColorPickerState {}

impl Focusable for HeroColorPickerState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Reusable HeroUI v3 `ColorPicker` (`color-picker.css`) combining a swatch trigger with a
/// floating popover containing optional preset swatches, a 2D HSB `ColorArea`, a smooth Hue
/// `ColorSlider`, and a hex `ColorField`.
#[derive(IntoElement)]
pub struct HeroColorPicker {
    id: ElementId,
    state: Entity<HeroColorPickerState>,
    style: StyleRefinement,
    presets: Vec<[u8; 3]>,
    trigger_label: Option<SharedString>,
    hue_label: SharedString,
    accessibility_label: Option<SharedString>,
    swatch_size: HeroSwatchSize,
    custom_active: bool,
    disabled: bool,
}

#[allow(dead_code)]
impl HeroColorPicker {
    pub fn new(id: impl Into<ElementId>, state: &Entity<HeroColorPickerState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            presets: Vec::new(),
            trigger_label: None,
            hue_label: SharedString::from("Hue"),
            accessibility_label: None,
            swatch_size: HeroSwatchSize::Sm,
            custom_active: false,
            disabled: false,
        }
    }

    pub fn presets(mut self, presets: impl IntoIterator<Item = [u8; 3]>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    pub fn trigger_label(mut self, label: impl Into<SharedString>) -> Self {
        self.trigger_label = Some(label.into());
        self
    }

    pub fn hue_label(mut self, label: impl Into<SharedString>) -> Self {
        self.hue_label = label.into();
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn swatch_size(mut self, size: HeroSwatchSize) -> Self {
        self.swatch_size = size;
        self
    }

    /// Highlights the trigger swatch as selected when the active color isn't one of the presets.
    pub fn custom_active(mut self, active: bool) -> Self {
        self.custom_active = active;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for HeroColorPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };
        let (
            color_rgb,
            hsv,
            open,
            dragging_area,
            trigger_bounds,
            hue_slider,
            hex_input,
            focus_handle,
            content_focus_handle,
        ) = {
            let s = self.state.read(cx);
            (
                s.color_rgb,
                s.hsv,
                s.open,
                s.dragging_area,
                s.trigger_bounds,
                s.hue_slider.clone(),
                s.hex_input.clone(),
                s.focus_handle.clone(),
                s.content_focus_handle.clone(),
            )
        };

        let color_hsla = rgb8_to_hsla(color_rgb);
        let pure_hue = rgb8_to_hsla(hsv_to_rgb8(hsv.0, 1.0, 1.0));
        let disabled = self.disabled;
        let focus_visible =
            focus_handle.is_focused(window) && window.last_input_was_keyboard() && focus_ring_enabled;

        let (outer_px, swatch_radius, _, border_w) = self.swatch_size.dims(
            super::color_swatch_picker::HeroSwatchVariant::Circle,
        );
        let state_measure = self.state.clone();
        let state_toggle = self.state.clone();
        let state_open = self.state.clone();

        let a11y_label = self
            .accessibility_label
            .clone()
            .or_else(|| self.trigger_label.clone())
            .unwrap_or_else(|| format_hex(color_rgb).into());

        // Trigger: either a HeroUI compact swatch circle (with `+` when no custom color is active)
        // or a swatch + label chip matching `color-picker.css`.
        let inner_chip = if self.custom_active {
            let check_color = if is_light_color(color_hsla) {
                tokens.black
            } else {
                tokens.white
            };
            div()
                .flex()
                .items_center()
                .justify_center()
                .relative()
                .size(px(outer_px))
                .rounded(swatch_radius)
                .shadow(tokens.field_shadow())
                .child(
                    div()
                        .flex_shrink_0()
                        .size(px((outer_px * 0.68).max(6.0)))
                        .rounded(swatch_radius)
                        .bg(color_hsla)
                        .border_1()
                        .border_color(if tokens.is_dark {
                            tokens.white.opacity(0.14)
                        } else {
                            tokens.black.opacity(0.10)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(swatch_radius)
                        .border(border_w)
                        .border_color(color_hsla),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            Icon::new(IconName::Palette)
                                .size(px((outer_px * 0.42).clamp(9.0, 14.0)))
                                .text_color(check_color),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(outer_px))
                .rounded(swatch_radius)
                .bg(tokens.default)
                .border_1()
                .border_color(tokens.border_secondary)
                .text_color(tokens.foreground)
                .child(Icon::new(IconName::Palette).size(px((outer_px * 0.48).clamp(11.0, 16.0))))
                .into_any_element()
        };

        let has_label = self.trigger_label.is_some();
        let trigger = h_flex()
            .id((self.id.clone(), "trigger"))
            .flex_row_dir(cx)
            .items_center()
            .gap_2()
            .when(has_label, |this| {
                this.h(px(32.))
                    .px(px(6.))
                    .pe(px(10.), cx)
                    .rounded_full()
                    .bg(tokens.fill)
                    .border_1()
                    .border_color(if open { tokens.accent } else { tokens.border })
                    .hover(|s| s.bg(tokens.fill_hover))
            })
            .when(!has_label, |this| this.rounded(swatch_radius))
            .when(focus_visible, |this| {
                this.shadow(tokens.focus_ring_shadows())
            })
            .when(!disabled, |this| this.cursor_pointer())
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .on_prepaint(move |bounds, _, cx| {
                state_measure.update(cx, |s, _| s.trigger_bounds = bounds);
            })
            .when(!disabled, |this| {
                this.on_click(move |_, window, cx| {
                    state_toggle.update(cx, |s, cx| s.toggle_open(window, cx));
                })
            })
            .child(inner_chip)
            .when_some(self.trigger_label, |this, label| {
                this.child(
                    div()
                        .text_xs()
                        .font_medium()
                        .text_color(tokens.foreground)
                        .child(label),
                )
            });

        let popover = open.then(|| {
            let state_out = self.state.clone();
            let state_area_bounds = self.state.clone();
            let state_area_down = self.state.clone();
            let state_area_drag = self.state.clone();
            let state_area_up = self.state.clone();
            let state_area_up_out = self.state.clone();
            let state_presets = self.state.clone();
            let state_esc = self.state.clone();
            let entity_id = self.state.entity_id();

            let thumb_size = if dragging_area { px(20.) } else { px(16.) };
            let thumb_offset = thumb_size / 2.0;
            // Compact shadow tailored for small slider/area thumbs (avoids large popover shadow smudges).
            let thumb_shadow = vec![
                BoxShadow::new(px(0.), px(1.), tokens.black.opacity(0.28)).blur_radius(px(3.)),
            ];

            let color_area = div()
                .id((self.id.clone(), "color-area"))
                .relative()
                .w_full()
                .h(px(184.))
                .rounded(tokens.radius.xxl)
                .overflow_hidden()
                .cursor_crosshair()
                // Pure GPU HSB area: horizontal white->hue blended under vertical transparent->black.
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(rgb8_to_hsla([255, 255, 255]), 0.0),
                    linear_color_stop(pure_hue, 1.0),
                ))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(Hsla::from(gpui_kit::Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }), 0.0),
                            linear_color_stop(rgb8_to_hsla([0, 0, 0]), 1.0),
                        ))
                        .border_1()
                        .border_color(tokens.black.opacity(0.10))
                        .rounded(tokens.radius.xxl),
                )
                .child(
                    canvas(
                        move |bounds, _, cx| {
                            state_area_bounds.update(cx, |s, _| s.area_bounds = bounds);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
                // Inset the thumb travel box so the full circular indicator stays inside all 4 corners.
                .child(
                    div()
                        .absolute()
                        .inset(px(COLOR_AREA_THUMB_INSET_PX))
                        .child(
                            div()
                                .absolute()
                                .left(relative(hsv.1))
                                .top(relative(1.0 - hsv.2))
                                .ml(-thumb_offset)
                                .mt(-thumb_offset)
                                .size(thumb_size)
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded_full()
                                .border_1()
                                .border_color(tokens.black.opacity(0.20))
                                .shadow(thumb_shadow.clone())
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .size(thumb_size - px(2.))
                                        .rounded_full()
                                        .bg(color_hsla)
                                        .border_2()
                                        .border_color(tokens.white),
                                ),
                        ),
                )
                .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    state_area_down.update(cx, |s, cx| {
                        s.dragging_area = true;
                        s.update_area_from_position(ev.position, window, cx);
                    });
                })
                .on_drag(DragColorArea(entity_id), |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| Empty)
                })
                .on_drag_move(move |ev: &DragMoveEvent<DragColorArea>, window, cx| {
                    if ev.drag(cx).0 == entity_id {
                        state_area_drag.update(cx, |s, cx| {
                            s.dragging_area = true;
                            s.update_area_from_position(ev.event.position, window, cx);
                        });
                    }
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    state_area_up.update(cx, |s, cx| {
                        if s.dragging_area {
                            s.dragging_area = false;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    state_area_up_out.update(cx, |s, cx| {
                        if s.dragging_area {
                            s.dragging_area = false;
                            cx.notify();
                        }
                    });
                });

            // Smooth 6-stop HSV rainbow track matching `color-slider.css`.
            let hue_track_stops: [(Hsla, Hsla); 6] = [
                (rgb8_to_hsla([255, 0, 0]), rgb8_to_hsla([255, 255, 0])),
                (rgb8_to_hsla([255, 255, 0]), rgb8_to_hsla([0, 255, 0])),
                (rgb8_to_hsla([0, 255, 0]), rgb8_to_hsla([0, 255, 255])),
                (rgb8_to_hsla([0, 255, 255]), rgb8_to_hsla([0, 0, 255])),
                (rgb8_to_hsla([0, 0, 255]), rgb8_to_hsla([255, 0, 255])),
                (rgb8_to_hsla([255, 0, 255]), rgb8_to_hsla([255, 0, 0])),
            ];

            let hue_pct = (hsv.0 / 360.0).clamp(0.0, 1.0);
            let hue_slider_el = v_flex()
                .w_full()
                .gap_1()
                .child(
                    h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .justify_between()
                        .items_center()
                        .px_0p5()
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(tokens.overlay_foreground)
                                .child(self.hue_label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_medium()
                                .text_color(tokens.muted)
                                .child(format!("{:.0}°", hsv.0)),
                        ),
                )
                .child(
                    BaseSlider::new(&hue_slider)
                        .relative()
                        .w_full()
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .child(
                            SliderTrack::new(&hue_slider)
                                .relative()
                                .w_full()
                                .h(px(20.))
                                .rounded_full()
                                .child(
                                    h_flex().size_full().children(
                                        hue_track_stops.into_iter().enumerate().map(
                                            |(ix, (start, end))| {
                                                // Apply pill rounding directly to outer stops because GPUI clips bounds, not border-radius.
                                                div()
                                                    .flex_1()
                                                    .h_full()
                                                    .when(ix == 0, |d| d.rounded_l_full())
                                                    .when(ix == 5, |d| d.rounded_r_full())
                                                    .bg(linear_gradient(
                                                        90.0,
                                                        linear_color_stop(start, 0.0),
                                                        linear_color_stop(end, 1.0),
                                                    ))
                                            },
                                        ),
                                    ),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(tokens.black.opacity(0.12)),
                                )
                                .child(
                                    SliderIndicator::new(&hue_slider)
                                        .absolute()
                                        .left(px(10.))
                                        .right(px(10.))
                                        .top_0()
                                        .bottom_0(),
                                ),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px(10.))
                                .right(px(10.))
                                .top(px(2.))
                                .h(px(16.))
                                .child(
                                    SliderThumb::new(&hue_slider)
                                        .absolute()
                                        .top_0()
                                        .left(relative(hue_pct))
                                        .ml(px(-8.))
                                        .size(px(16.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(tokens.black.opacity(0.20))
                                        .shadow(thumb_shadow)
                                        .cursor_pointer()
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .size(px(14.))
                                                .rounded_full()
                                                .bg(pure_hue)
                                                .border_2()
                                                .border_color(tokens.white),
                                        ),
                                ),
                        ),
                );

            let hex_field = h_flex()
                .flex_row_dir(cx)
                .w_full()
                .h(px(34.))
                .px_2p5()
                .gap_2()
                .items_center()
                .rounded(tokens.radius.field)
                .bg(tokens.default)
                .border_1()
                .border_color(tokens.border)
                .child(HeroColorSwatch::from_rgb(color_rgb).with_size(HeroSwatchSize::Xs))
                .child(
                    Input::new(&hex_input)
                        .with_size(Size::Small)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .p_0()
                        .flex_1()
                        .text_xs()
                        .text_color(tokens.overlay_foreground),
                );

            let surface = v_flex()
                .id((self.id.clone(), "popover"))
                .track_focus(&content_focus_handle)
                .w(px(252.))
                .px(px(10.))
                .pt(px(10.))
                .pb(px(12.))
                .gap_3()
                .rounded(px(20.))
                .bg(tokens.overlay)
                .border_1()
                .border_color(tokens.border)
                .shadow(tokens.overlay_shadow())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_key_down(move |ev, window, cx| {
                    if ev.keystroke.key == "escape" {
                        cx.stop_propagation();
                        state_esc.update(cx, |s, cx| s.set_open(false, window, cx));
                    }
                })
                .on_mouse_down_out(move |_, window, cx| {
                    state_out.update(cx, |s, cx| s.set_open(false, window, cx));
                })
                .when(!self.presets.is_empty(), |this| {
                    this.child(
                        HeroColorSwatchPicker::new((self.id.clone(), "popover-presets"))
                            .colors(self.presets)
                            .selected(Some(color_rgb))
                            .with_size(HeroSwatchSize::Xs)
                            .justify_center()
                            .on_change(move |rgb, window, cx| {
                                state_presets.update(cx, |s, cx| s.pick_color(*rgb, window, cx));
                            }),
                    )
                })
                .child(color_area)
                .child(hue_slider_el)
                .child(hex_field);

            let animated = if !cx.reduce_motion() {
                surface
                    .with_animation(
                        (self.id.clone(), "hero-color-picker-enter"),
                        Animation::new(Duration::from_millis(150))
                            .with_easing(HeroMotion::ease_out_fluid_fn()),
                        |el, delta| el.opacity(delta),
                    )
                    .into_any_element()
            } else {
                surface.into_any_element()
            };

            deferred(
                Positioner::side(trigger_bounds)
                    .placement(Placement::Bottom)
                    .align(Align::End)
                    .offset(px(8.))
                    .margin(px(8.))
                    .occlude()
                    .child(animated),
            )
            .with_priority(POPUP_PRIORITY)
        });

        BaseColorPicker::new(self.id)
            .open(open)
            .disabled(disabled)
            .track_focus(&focus_handle)
            .accessibility_label(a11y_label)
            .on_open_change(move |next_open, window, cx| {
                state_open.update(cx, |s, cx| s.set_open(next_open, window, cx));
            })
            .refine_style(&self.style)
            .child(trigger)
            .when_some(popover, |this, popup| this.child(popup))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parser_handles_short_full_and_rejects_invalid() {
        assert_eq!(parse_hex_rgb("#00a9ff"), Some([0x00, 0xA9, 0xFF]));
        assert_eq!(parse_hex_rgb("ff5f00"), Some([0xFF, 0x5F, 0x00]));
        assert_eq!(parse_hex_rgb("#f50"), Some([0xFF, 0x55, 0x00]));
        assert_eq!(parse_hex_rgb("#12345"), None);
        assert_eq!(parse_hex_rgb("zzzzzz"), None);
    }

    #[test]
    fn hsv_rgb_roundtrip_preserves_brand_colors() {
        for rgb in [
            [0x00, 0xA9, 0xFF],
            [0xAA, 0x00, 0xFF],
            [0xFF, 0x5F, 0x00],
            [0x10, 0xB9, 0x81],
            [0xF4, 0x3F, 0x5E],
        ] {
            let (h, s, v) = rgb8_to_hsv(rgb);
            let back = hsv_to_rgb8(h, s, v);
            for i in 0..3 {
                assert!(
                    (i16::from(back[i]) - i16::from(rgb[i])).abs() <= 1,
                    "rgb mismatch for {rgb:?}: got {back:?}"
                );
            }
        }
    }
}
