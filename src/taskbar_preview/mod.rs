//! Custom Windows 11 taskbar hover preview using live DWM thumbnails (`DwmRegisterThumbnail`),
//! smart aspect-ratio framing, RTL-aware titles, auto list mode, pin/close actions, and SMTC media
//! controls. Zero fragile Explorer symbol hooks.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, Image, ImageFormat, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Render, RenderImage,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, hsla,
    img, point, prelude::FluentBuilder as _, px, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    DWM_THUMBNAIL_PROPERTIES, DwmFlush, DwmRegisterThumbnail, DwmUnregisterThumbnail,
    DwmUpdateThumbnailProperties,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE, SWP_ASYNCWINDOWPOS, SWP_DEFERERASE,
    SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOREDRAW, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use crate::config::{TaskbarPreviewLayout, TaskbarPreviewSize};
use crate::heroui::HeroTokens;
use crate::popup_menu::{
    apply_dwm_theme, configure_persistent_dwm, keep_backdrop_active, monitor_bounds_and_scale,
    nc_frame_size,
};
use crate::taskbar_menu::{self, AppJumpListTarget, TaskbarEdge};

mod media;

#[path = "windows.rs"]
mod win;

use media::{MediaAction, MediaInfo};
use win::PreviewWindowItem;

const AUTO_LIST_THRESHOLD: usize = 6;
const CARD_PAD: f32 = 8.0;
const CARD_HEADER_H: f32 = 22.0;
const CARD_HEADER_GAP: f32 = 6.0;
const CARD_GAP: f32 = 8.0;
const OUTER_PAD: f32 = 6.0;
const MEDIA_BAR_H: f32 = 28.0;
const MEDIA_BAR_GAP: f32 = 6.0;
const LIST_WIDTH: f32 = 308.0;
const LIST_ROW_H: f32 = 34.0;
const LIST_ROW_GAP: f32 = 2.0;
const SCREEN_MARGIN: i32 = 8;
const TASKBAR_GAP: i32 = 6;

static WIN_GEN: AtomicU64 = AtomicU64::new(1);
static CURRENT_RECT: std::sync::OnceLock<std::sync::Mutex<Option<(i32, i32, i32, i32)>>> =
    std::sync::OnceLock::new();

fn current_rect_lock() -> &'static std::sync::Mutex<Option<(i32, i32, i32, i32)>> {
    CURRENT_RECT.get_or_init(|| std::sync::Mutex::new(None))
}

const GLIDE_DURATION_MS: f32 = 200.0;

pub(super) fn lerp_rect(
    from: (i32, i32, i32, i32),
    to: (i32, i32, i32, i32),
    eased_t: f32,
) -> (i32, i32, i32, i32) {
    let lerp = |a: i32, b: i32| (a as f32 + (b - a) as f32 * eased_t).round() as i32;
    (
        lerp(from.0, to.0),
        lerp(from.1, to.1),
        lerp(from.2, to.2),
        lerp(from.3, to.3),
    )
}

#[derive(Clone, Copy, Debug)]
pub struct PreviewOptions {
    pub layout: TaskbarPreviewLayout,
    pub size: TaskbarPreviewSize,
    pub show_media: bool,
    pub show_pin_button: bool,
    pub animate_transition: bool,
}

impl Default for PreviewOptions {
    fn default() -> Self {
        Self {
            layout: TaskbarPreviewLayout::Auto,
            size: TaskbarPreviewSize::WindowsDefault,
            show_media: true,
            show_pin_button: true,
            animate_transition: true,
        }
    }
}

#[derive(Clone, Debug)]
struct CardRect {
    hwnd: isize,
    card_w: f32,
    card_h: f32,
    /// Thumbnail slot rect inside the popup window in logical px `(left, top, right, bottom)`.
    thumb_rect: (f32, f32, f32, f32),
}

#[derive(Clone, Debug)]
struct PreviewLayout {
    use_list: bool,
    win_w: f32,
    win_h: f32,
    cards: Vec<CardRect>,
}

/// Computes the exact logical thumbnail dimensions fitting the real window inside Windows 11's
/// `(min_w, max_w, max_h)` box without stretching wide bars or leaving dead gray padding.
pub(super) fn compute_card_thumb_size(
    source_size: (i32, i32),
    size_pref: TaskbarPreviewSize,
    min_controls_w: f32,
) -> (f32, f32) {
    let (min_w, max_w, max_h) = size_pref.thumb_bounds();
    let sw = source_size.0.max(1) as f32;
    let sh = source_size.1.max(1) as f32;
    let scale = (max_w / sw).min(max_h / sh);
    let w = (sw * scale).clamp(min_w.max(min_controls_w), max_w);
    let h = (sh * scale).clamp(48.0, max_h);
    (w.round(), h.round())
}

fn should_use_list(layout: TaskbarPreviewLayout, count: usize, max_win_w: f32, cards_total_w: f32) -> bool {
    match layout {
        TaskbarPreviewLayout::List => true,
        TaskbarPreviewLayout::Cards => false,
        TaskbarPreviewLayout::Auto => count > AUTO_LIST_THRESHOLD || cards_total_w > max_win_w,
    }
}

fn compute_layout(
    windows: &[PreviewWindowItem],
    opts: PreviewOptions,
    has_media: bool,
    max_work_w: f32,
    max_work_h: f32,
) -> PreviewLayout {
    let count = windows.len().max(1);
    let min_controls_w = if has_media { 156.0 } else { 0.0 };
    let mut raw_sizes: Vec<(f32, f32)> = windows
        .iter()
        .map(|w| compute_card_thumb_size(w.source_size, opts.size, min_controls_w))
        .collect();
    let single = windows.len() == 1;
    let outer_pad = if single { 0.0 } else { OUTER_PAD };
    let card_pad = CARD_PAD;
    let total_cards_w: f32 = raw_sizes.iter().map(|(tw, _)| tw + card_pad * 2.0).sum::<f32>()
        + CARD_GAP * (count.saturating_sub(1) as f32)
        + outer_pad * 2.0;

    let use_list = should_use_list(opts.layout, windows.len(), max_work_w - 16.0, total_cards_w);
    let media_extra = if has_media { MEDIA_BAR_GAP + MEDIA_BAR_H } else { 0.0 };

    if use_list {
        let list_max_h = (max_work_h - 32.0 - media_extra - OUTER_PAD * 2.0).max(160.0);
        let rows_h = windows.len() as f32 * LIST_ROW_H
            + windows.len().saturating_sub(1) as f32 * LIST_ROW_GAP;
        let win_h = OUTER_PAD * 2.0 + rows_h.min(list_max_h) + media_extra;
        return PreviewLayout {
            use_list: true,
            win_w: (LIST_WIDTH + OUTER_PAD * 2.0).min(max_work_w - 16.0),
            win_h: win_h.round(),
            cards: Vec::new(),
        };
    }

    // Scale card widths proportionally if forced Cards mode exceeds monitor width.
    let available = (max_work_w - 16.0 - outer_pad * 2.0 - CARD_GAP * (count.saturating_sub(1) as f32))
        .max(120.0);
    let sum_cards: f32 = raw_sizes.iter().map(|(tw, _)| tw + card_pad * 2.0).sum();
    if sum_cards > available && sum_cards > 0.0 {
        let scale = (available / sum_cards).clamp(0.45, 1.0);
        for (tw, th) in &mut raw_sizes {
            *tw = (*tw * scale).round().max(96.0);
            *th = (*th * scale).round().max(48.0);
        }
    }

    let max_thumb_h = raw_sizes.iter().map(|(_, th)| *th).fold(0.0f32, f32::max);
    let card_h = card_pad * 2.0 + CARD_HEADER_H + CARD_HEADER_GAP + max_thumb_h;
    let mut x = outer_pad;
    let mut cards = Vec::with_capacity(windows.len());
    for (w, (tw, _th)) in windows.iter().zip(raw_sizes.into_iter()) {
        let card_w = tw + card_pad * 2.0;
        let card_border = if single { 0.0 } else { 1.0 };
        let left = x + card_pad + card_border;
        let top = outer_pad + card_pad + CARD_HEADER_H + CARD_HEADER_GAP + card_border;
        let right = left + tw - card_border * 2.0;
        let bottom = top + max_thumb_h - card_border * 2.0;
        cards.push(CardRect {
            hwnd: w.hwnd,
            card_w,
            card_h,
            thumb_rect: (left, top, right, bottom),
        });
        x += card_w + CARD_GAP;
    }
    let win_w = (x - CARD_GAP + outer_pad).round();
    let win_h = (outer_pad * 2.0 + card_h + media_extra).round();
    PreviewLayout {
        use_list: false,
        win_w,
        win_h,
        cards,
    }
}

fn place_preview_rect(
    edge: TaskbarEdge,
    btn_rect: (i32, i32, i32, i32),
    tb_rect: (i32, i32, i32, i32),
    work: RECT,
    phys_w: i32,
    phys_h: i32,
) -> (i32, i32, i32, i32) {
    let (bl, bt, br, bb) = btn_rect;
    let (tl, tt, tr, tb) = tb_rect;
    let btn_cx = (bl + br) / 2;
    let btn_cy = (bt + bb) / 2;
    let (mut x, mut y) = match edge {
        TaskbarEdge::Bottom => (btn_cx - phys_w / 2, tt - phys_h - TASKBAR_GAP),
        TaskbarEdge::Top => (btn_cx - phys_w / 2, tb + TASKBAR_GAP),
        TaskbarEdge::Left => (tr + TASKBAR_GAP, btn_cy - phys_h / 2),
        TaskbarEdge::Right => (tl - phys_w - TASKBAR_GAP, btn_cy - phys_h / 2),
    };
    let min_x = work.left + SCREEN_MARGIN;
    let max_x = (work.right - SCREEN_MARGIN - phys_w).max(min_x);
    let min_y = work.top + SCREEN_MARGIN;
    let max_y = (work.bottom - SCREEN_MARGIN - phys_h).max(min_y);
    x = x.clamp(min_x, max_x);
    y = y.clamp(min_y, max_y);
    (x, y, x + phys_w, y + phys_h)
}

fn extract_hwnd(window: &Window) -> isize {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return 0;
    };
    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => win32.hwnd.get(),
        _ => 0,
    }
}

fn configure_preview_hwnd(hwnd: HWND, is_dark: bool) {
    configure_persistent_dwm(hwnd);
    apply_dwm_theme(hwnd, is_dark, crate::config::MenuTheme::Windows11);
    let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    let next = ex | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0;
    unsafe {
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next as isize);
    }
    keep_backdrop_active(hwnd);
}

pub struct PreviewWindow {
    pub(crate) handle: WindowHandle<PreviewView>,
}

pub struct PreviewView {
    hwnd_raw: isize,
    opts: PreviewOptions,
    windows: Vec<PreviewWindowItem>,
    icons: HashMap<isize, Arc<RenderImage>>,
    icon_bytes_hash: HashMap<u64, Arc<RenderImage>>,
    media: Option<MediaInfo>,
    layout: PreviewLayout,
    thumbnails: Vec<isize>,
    visible: bool,
    last_dark: Option<bool>,
    last_size: Option<(i32, i32)>,
    hovered_card: Option<isize>,
    scroll_handle: ScrollHandle,
    last_target: Option<(AppJumpListTarget, (i32, i32, i32, i32), (i32, i32, i32, i32), TaskbarEdge)>,
}

impl PreviewView {
    fn new(hwnd_raw: isize) -> Self {
        Self {
            hwnd_raw,
            opts: PreviewOptions::default(),
            windows: Vec::new(),
            icons: HashMap::new(),
            icon_bytes_hash: HashMap::new(),
            media: None,
            layout: PreviewLayout {
                use_list: false,
                win_w: 240.0,
                win_h: 180.0,
                cards: Vec::new(),
            },
            thumbnails: Vec::new(),
            visible: false,
            last_dark: None,
            last_size: None,
            hovered_card: None,
            scroll_handle: ScrollHandle::new(),
            last_target: None,
        }
    }

    fn clear_thumbnails(&mut self) {
        for th in self.thumbnails.drain(..) {
            if th != 0 {
                let _ = unsafe { DwmUnregisterThumbnail(th) };
            }
        }
    }

    fn sync_thumbnails(&mut self, scale: f32) {
        self.clear_thumbnails();
        if self.hwnd_raw == 0 || self.layout.use_list {
            return;
        }
        let dest = HWND(self.hwnd_raw as *mut _);
        for card in &self.layout.cards {
            let src = HWND(card.hwnd as *mut _);
            let Ok(th) = (unsafe { DwmRegisterThumbnail(dest, src) }) else {
                continue;
            };
            let (l, t, r, b) = card.thumb_rect;
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION
                    | DWM_TNP_VISIBLE
                    | DWM_TNP_OPACITY
                    | DWM_TNP_SOURCECLIENTAREAONLY,
                rcDestination: RECT {
                    left: (l * scale).round() as i32,
                    top: (t * scale).round() as i32,
                    right: (r * scale).round() as i32,
                    bottom: (b * scale).round() as i32,
                },
                opacity: 255,
                fVisible: BOOL(1),
                fSourceClientAreaOnly: BOOL(0),
                ..Default::default()
            };
            if unsafe { DwmUpdateThumbnailProperties(th, &raw const props) }.is_ok() {
                self.thumbnails.push(th);
            } else {
                let _ = unsafe { DwmUnregisterThumbnail(th) };
            }
        }
    }

    fn cache_icons(&mut self, cx: &App) {
        self.icons.clear();
        for w in &self.windows {
            let Some(ref bytes) = w.icon_ico else {
                continue;
            };
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            let h = hasher.finish();
            let img = if let Some(cached) = self.icon_bytes_hash.get(&h) {
                Arc::clone(cached)
            } else if let Ok(data) = Image::from_bytes(ImageFormat::Ico, bytes.clone())
                .to_image_data(cx.svg_renderer())
            {
                if self.icon_bytes_hash.len() >= 64 {
                    self.icon_bytes_hash.clear();
                }
                self.icon_bytes_hash.insert(h, Arc::clone(&data));
                data
            } else {
                continue;
            };
            self.icons.insert(w.hwnd, img);
        }
    }

    fn apply_snapshot(
        &mut self,
        target: AppJumpListTarget,
        btn_rect: (i32, i32, i32, i32),
        tb_rect: (i32, i32, i32, i32),
        edge: TaskbarEdge,
        windows: Vec<PreviewWindowItem>,
        media: Option<MediaInfo>,
        cx: &mut Context<Self>,
    ) {
        if windows.is_empty() {
            self.hide(cx);
            return;
        }
        let anchor_x = (btn_rect.0 + btn_rect.2) / 2;
        let anchor_y = (btn_rect.1 + btn_rect.3) / 2;
        let (work, _full, scale) = monitor_bounds_and_scale(anchor_x, anchor_y);
        let max_work_w = (work.right - work.left) as f32 / scale;
        let max_work_h = (work.bottom - work.top) as f32 / scale;

        self.windows = windows;
        self.media = if self.opts.show_media { media } else { None };
        self.layout = compute_layout(
            &self.windows,
            self.opts,
            self.media.is_some(),
            max_work_w,
            max_work_h,
        );
        self.cache_icons(cx);
        let was_visible = self.visible;
        self.last_target = Some((target, btn_rect, tb_rect, edge));
        self.visible = true;

        let hwnd_raw = self.hwnd_raw;
        let (nc_w, nc_h) = if hwnd_raw != 0 {
            nc_frame_size(HWND(hwnd_raw as *mut _))
        } else {
            (0, 0)
        };
        let phys_w = (self.layout.win_w * scale).round() as i32 + nc_w;
        let phys_h = (self.layout.win_h * scale).round() as i32 + nc_h;
        let placed = place_preview_rect(edge, btn_rect, tb_rect, work, phys_w, phys_h);
        taskbar_menu::set_preview_bounds(Some(placed));

        let from_rect = (was_visible && self.opts.animate_transition && !cx.reduce_motion())
            .then(|| current_rect_lock().try_lock().ok().and_then(|g| *g))
            .flatten()
            .filter(|r| (r.0, r.1) != (placed.0, placed.1) || (r.2 - r.0, r.3 - r.1) != (phys_w, phys_h));

        let cur_gen = WIN_GEN.fetch_add(1, Ordering::AcqRel) + 1;
        let is_dark = cx.theme().is_dark();
        let need_dwm_sync = !was_visible || self.last_dark != Some(is_dark);
        let need_resize = !was_visible || self.last_size != Some((phys_w, phys_h));
        self.last_dark = Some(is_dark);
        self.last_size = Some((phys_w, phys_h));
        self.sync_thumbnails(scale);

        cx.foreground_executor()
            .spawn(async move {
                if WIN_GEN.load(Ordering::Acquire) != cur_gen || hwnd_raw == 0 {
                    return;
                }
                let hwnd = HWND(hwnd_raw as *mut _);
                if need_dwm_sync {
                    apply_dwm_theme(hwnd, is_dark, crate::config::MenuTheme::Windows11);
                    keep_backdrop_active(hwnd);
                }
                if let Some(start) = from_rect {
                    // Resize once up front (never every frame) so DWM glides a cached GPU surface
                    // at full monitor refresh rate instead of rebuilding swapchains/Acrylic at ~5 fps.
                    if need_resize {
                        let _ = unsafe {
                            SetWindowPos(
                                hwnd,
                                Some(HWND_TOPMOST),
                                start.0,
                                start.1,
                                phys_w,
                                phys_h,
                                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW | SWP_NOCOPYBITS,
                            )
                        };
                    }
                    let start_pos = (start.0, start.1);
                    let end_pos = (placed.0, placed.1);
                    let _ = std::thread::Builder::new()
                        .name("lynxmenu-preview-glide".into())
                        .spawn(move || {
                            let hwnd = HWND(hwnd_raw as *mut _);
                            let started = std::time::Instant::now();
                            loop {
                                if WIN_GEN.load(Ordering::Acquire) != cur_gen {
                                    return;
                                }
                                let raw_t =
                                    (started.elapsed().as_secs_f32() * 1000.0 / GLIDE_DURATION_MS)
                                        .clamp(0.0, 1.0);
                                let eased = 1.0 - (1.0 - raw_t).powi(4);
                                let cur = lerp_rect(
                                    (start_pos.0, start_pos.1, start_pos.0 + phys_w, start_pos.1 + phys_h),
                                    (end_pos.0, end_pos.1, end_pos.0 + phys_w, end_pos.1 + phys_h),
                                    eased,
                                );
                                let (x, y) = (cur.0, cur.1);
                                if let Ok(mut g) = current_rect_lock().try_lock() {
                                    *g = Some((x, y, x + phys_w, y + phys_h));
                                }
                                let _ = unsafe {
                                    SetWindowPos(
                                        hwnd,
                                        None,
                                        x,
                                        y,
                                        0,
                                        0,
                                        SWP_NOSIZE
                                            | SWP_NOZORDER
                                            | SWP_NOACTIVATE
                                            | SWP_NOREDRAW
                                            | SWP_DEFERERASE
                                            | SWP_ASYNCWINDOWPOS,
                                    )
                                };
                                if raw_t >= 1.0 {
                                    break;
                                }
                                if unsafe { DwmFlush() }.is_err() {
                                    std::thread::sleep(std::time::Duration::from_millis(8));
                                }
                            }
                        });
                } else {
                    if let Ok(mut g) = current_rect_lock().try_lock() {
                        *g = Some(placed);
                    }
                    let _ = unsafe {
                        SetWindowPos(
                            hwnd,
                            Some(HWND_TOPMOST),
                            placed.0,
                            placed.1,
                            phys_w,
                            phys_h,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        )
                    };
                }
            })
            .detach();
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        if !self.visible && self.thumbnails.is_empty() {
            return;
        }
        self.visible = false;
        self.hovered_card = None;
        self.clear_thumbnails();
        if let Ok(mut g) = current_rect_lock().try_lock() {
            *g = None;
        }
        taskbar_menu::set_preview_bounds(None);
        let hwnd_raw = self.hwnd_raw;
        let cur_gen = WIN_GEN.fetch_add(1, Ordering::AcqRel) + 1;
        cx.foreground_executor()
            .spawn(async move {
                if WIN_GEN.load(Ordering::Acquire) != cur_gen || hwnd_raw == 0 {
                    return;
                }
                let hwnd = HWND(hwnd_raw as *mut _);
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            })
            .detach();
        cx.notify();
    }

    fn close_card(&mut self, hwnd_raw: isize, cx: &mut Context<Self>) {
        win::close_window(hwnd_raw);
        self.windows.retain(|w| w.hwnd != hwnd_raw);
        if self.windows.is_empty() {
            self.hide(cx);
            return;
        }
        if let Some((target, btn_rect, tb_rect, edge)) = self.last_target.clone() {
            let media = self.media.clone();
            let remaining = self.windows.clone();
            self.apply_snapshot(target, btn_rect, tb_rect, edge, remaining, media, cx);
        }
    }

    fn toggle_pin_card(&mut self, hwnd_raw: isize, cx: &mut Context<Self>) {
        let now_topmost = win::toggle_topmost(hwnd_raw);
        if let Some(w) = self.windows.iter_mut().find(|w| w.hwnd == hwnd_raw) {
            w.is_topmost = now_topmost;
        }
        cx.notify();
    }

    fn trigger_media(&mut self, action: MediaAction, cx: &mut Context<Self>) {
        let Some(ref m) = self.media else {
            return;
        };
        let aumid = m.source_aumid.clone();
        if action == MediaAction::PlayPause
            && let Some(ref mut info) = self.media
        {
            info.is_playing = !info.is_playing;
            cx.notify();
        }
        cx.background_executor()
            .spawn(async move {
                let _ = media::trigger_media_action(&aumid, action);
            })
            .detach();
    }

    fn render_media_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let m = self.media.as_ref()?;
        let hero = HeroTokens::for_theme(cx.theme());
        let is_dark = cx.theme().is_dark();
        let s = crate::i18n::active_language().strings();
        let btn_bg = hero.foreground.opacity(if is_dark { 0.075 } else { 0.055 });
        let btn_hover = hero.foreground.opacity(if is_dark { 0.15 } else { 0.11 });

        let ctrl_btn = |id: &'static str,
                        glyph: &'static str,
                        enabled: bool,
                        tip: &'static str,
                        on_click: Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>| {
            div()
                .id(id)
                .w(px(30.0))
                .h(px(26.0))
                .rounded(px(4.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(btn_bg)
                .font_family("Segoe Fluent Icons")
                .text_size(px(12.0))
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .text_color(hero.foreground)
                        .hover(move |st| st.bg(btn_hover))
                        .on_mouse_down(MouseButton::Left, on_click)
                })
                .when(!enabled, |d| d.text_color(hero.foreground.opacity(0.30)))
                .tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip).build(window, cx)
                })
                .child(glyph)
        };

        // Match Windows 11's native centered thumbnail toolbar buttons (no duplicate song title).
        Some(
            h_flex()
                .w_full()
                .h(px(MEDIA_BAR_H))
                .pb(px(4.0))
                .justify_center()
                .items_center()
                .gap(px(4.0))
                .child(ctrl_btn(
                    "tb-prev-media-prev",
                    "\u{E892}",
                    m.can_prev,
                    s.preview_prev_tooltip,
                    Box::new(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.trigger_media(MediaAction::Prev, cx);
                    })),
                ))
                .when(m.can_stop, |row| {
                    row.child(ctrl_btn(
                        "tb-prev-media-stop",
                        "\u{E71A}",
                        true,
                        s.preview_stop_tooltip,
                        Box::new(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.trigger_media(MediaAction::Stop, cx);
                        })),
                    ))
                })
                .child(ctrl_btn(
                    "tb-prev-media-play",
                    if m.is_playing { "\u{E769}" } else { "\u{E768}" },
                    m.can_play_pause,
                    s.preview_play_pause_tooltip,
                    Box::new(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.trigger_media(MediaAction::PlayPause, cx);
                    })),
                ))
                .child(ctrl_btn(
                    "tb-prev-media-next",
                    "\u{E893}",
                    m.can_next,
                    s.preview_next_tooltip,
                    Box::new(cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.trigger_media(MediaAction::Next, cx);
                    })),
                )),
        )
    }
}

impl Drop for PreviewView {
    fn drop(&mut self) {
        self.clear_thumbnails();
    }
}

impl Render for PreviewView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let hero = HeroTokens::for_theme(theme);
        let is_dark = theme.is_dark();
        let s = crate::i18n::active_language().strings();
        let show_pin = self.opts.show_pin_button;
        let single = !self.layout.use_list && self.windows.len() == 1;
        let outer_pad = if single { 0.0 } else { OUTER_PAD };
        let card_pad = CARD_PAD;
        // Let DWM DWMSBT_TRANSIENTWINDOW Acrylic provide native Windows 11 blur & saturation;
        // add only a whisper-thin tint so text and cards stay crisp over bright/dark wallpapers.
        let bg = if is_dark {
            hsla(0.0, 0.0, 0.08, 0.14)
        } else {
            hsla(0.0, 0.0, 1.0, 0.18)
        };
        let card_bg = if single {
            hsla(0.0, 0.0, 0.0, 0.0)
        } else {
            hero.foreground.opacity(if is_dark { 0.045 } else { 0.035 })
        };
        let card_hover_bg = hero.foreground.opacity(if is_dark { 0.09 } else { 0.07 });
        let active_border = hero.accent.opacity(0.55);

        let content = if self.layout.use_list {
            v_flex()
                .id("tb-preview-list")
                .w_full()
                .flex_1()
                .min_h_0()
                .gap(px(LIST_ROW_GAP))
                .overflow_y_scroll()
                .track_scroll(&self.scroll_handle)
                .children(self.windows.iter().enumerate().map(|(ix, w)| {
                    let hwnd = w.hwnd;
                    let is_active = w.is_active;
                    let is_topmost = w.is_topmost;
                    let is_rtl = w.is_rtl;
                    let title = w.title.clone();
                    let icon = self.icons.get(&hwnd).cloned();
                    h_flex()
                        .id(("tb-prev-row", ix))
                        .w_full()
                        .h(px(LIST_ROW_H))
                        .px(px(8.0))
                        .gap(px(8.0))
                        .items_center()
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .when(is_rtl, |d| d.flex_row_reverse())
                        .when(is_active, |d| d.bg(hero.accent.opacity(0.14)))
                        .hover(|st| st.bg(card_hover_bg))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.hide(cx);
                            win::activate_or_toggle_window(hwnd);
                        }))
                        .on_mouse_down(MouseButton::Middle, cx.listener(move |this, _, _, cx| {
                            this.close_card(hwnd, cx);
                        }))
                        .child(if let Some(ico) = icon {
                            img(ico).size(px(16.0)).flex_shrink_0().into_any_element()
                        } else {
                            Icon::new(IconName::File).size(px(14.0)).flex_shrink_0().into_any_element()
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_xs()
                                .font_medium()
                                .text_color(hero.foreground)
                                .when(is_rtl, |d| d.text_right())
                                .child(title),
                        )
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap(px(2.0))
                                .when(show_pin, |d| {
                                    d.child(
                                        div()
                                            .id(("tb-prev-row-pin", ix))
                                            .size(px(22.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_color(if is_topmost {
                                                hero.accent
                                            } else {
                                                hero.foreground.opacity(0.55)
                                            })
                                            .hover(|st| st.bg(hero.foreground.opacity(0.10)))
                                            .tooltip(move |win, cx| {
                                                gpui_kit::component::tooltip::Tooltip::new(
                                                    if is_topmost {
                                                        s.preview_unpin_tooltip
                                                    } else {
                                                        s.preview_pin_tooltip
                                                    },
                                                )
                                                .build(win, cx)
                                            })
                                            .on_mouse_down(MouseButton::Left, cx.listener(
                                                move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.toggle_pin_card(hwnd, cx);
                                                },
                                            ))
                                            .child(
                                                crate::icons::solar_linear_icon("pin")
                                                    .size(px(12.0)),
                                            ),
                                    )
                                })
                                .child(
                                    div()
                                        .id(("tb-prev-row-close", ix))
                                        .size(px(22.0))
                                        .rounded(px(5.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(hero.foreground.opacity(0.65))
                                        .hover(|st| {
                                            st.bg(hsla(0.0, 0.72, 0.48, 0.85))
                                                .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                                        })
                                        .tooltip(move |win, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(
                                                s.preview_close_tooltip,
                                            )
                                            .build(win, cx)
                                        })
                                        .on_mouse_down(MouseButton::Left, cx.listener(
                                            move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.close_card(hwnd, cx);
                                            },
                                        ))
                                        .child(Icon::new(IconName::Close).size(px(12.0))),
                                ),
                        )
                }))
                .into_any_element()
        } else {
            h_flex()
                .w_full()
                .gap(px(CARD_GAP))
                .items_start()
                .children(self.windows.iter().zip(self.layout.cards.iter()).enumerate().map(
                    |(ix, (w, card))| {
                        let hwnd = w.hwnd;
                        let is_active = w.is_active;
                        let is_topmost = w.is_topmost;
                        let is_rtl = w.is_rtl;
                        let is_hovered = self.hovered_card == Some(hwnd);
                        let title = w.title.clone();
                        let icon = self.icons.get(&hwnd).cloned();
                        let thumb_h = card.thumb_rect.3 - card.thumb_rect.1;

                        v_flex()
                            .id(("tb-prev-card", ix))
                            .w(px(card.card_w))
                            .h(px(card.card_h))
                            .p(px(card_pad))
                            .gap(px(CARD_HEADER_GAP))
                            .rounded(px(7.0))
                            .cursor_pointer()
                            .bg(if is_hovered && !single {
                                card_hover_bg
                            } else {
                                card_bg
                            })
                            .when(!single, |d| {
                                d.border_1().border_color(if is_active {
                                    active_border
                                } else {
                                    hero.foreground.opacity(0.08)
                                })
                            })
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                let next = if *hovered { Some(hwnd) } else { None };
                                if *hovered && this.hovered_card != next {
                                    this.hovered_card = next;
                                    cx.notify();
                                } else if !*hovered && this.hovered_card == Some(hwnd) {
                                    this.hovered_card = None;
                                    cx.notify();
                                }
                            }))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                this.hide(cx);
                                win::activate_or_toggle_window(hwnd);
                            }))
                            .on_mouse_down(MouseButton::Middle, cx.listener(move |this, _, _, cx| {
                                this.close_card(hwnd, cx);
                            }))
                            .child(
                                h_flex()
                                    .w_full()
                                    .h(px(CARD_HEADER_H))
                                    .gap(px(6.0))
                                    .items_center()
                                    .when(is_rtl, |d| d.flex_row_reverse())
                                    .child(if let Some(ico) = icon {
                                        img(ico).size(px(16.0)).flex_shrink_0().into_any_element()
                                    } else {
                                        Icon::new(IconName::File)
                                            .size(px(14.0))
                                            .flex_shrink_0()
                                            .into_any_element()
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(hero.foreground)
                                            .when(is_rtl, |d| d.text_right())
                                            .child(title),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_shrink_0()
                                            .items_center()
                                            .gap(px(2.0))
                                            .when(show_pin && (is_hovered || is_topmost), |d| {
                                                d.child(
                                                    div()
                                                        .id(("tb-prev-pin", ix))
                                                        .size(px(20.0))
                                                        .rounded(px(5.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_color(if is_topmost {
                                                            hero.accent
                                                        } else {
                                                            hero.foreground.opacity(0.65)
                                                        })
                                                        .hover(|st| {
                                                            st.bg(hero.foreground.opacity(0.12))
                                                        })
                                                        .tooltip(move |win, cx| {
                                                            gpui_kit::component::tooltip::Tooltip::new(
                                                                if is_topmost {
                                                                    s.preview_unpin_tooltip
                                                                } else {
                                                                    s.preview_pin_tooltip
                                                                },
                                                            )
                                                            .build(win, cx)
                                                        })
                                                        .on_mouse_down(MouseButton::Left, cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.toggle_pin_card(hwnd, cx);
                                                            },
                                                        ))
                                                        .child(
                                                            crate::icons::solar_linear_icon("pin")
                                                                .size(px(12.0)),
                                                        ),
                                                )
                                            })
                                            .when(is_hovered, |d| {
                                                d.child(
                                                    div()
                                                        .id(("tb-prev-close", ix))
                                                        .size(px(20.0))
                                                        .rounded(px(5.0))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_color(hero.foreground.opacity(0.80))
                                                        .hover(|st| {
                                                            st.bg(hsla(0.0, 0.72, 0.48, 0.88))
                                                                .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                                                        })
                                                        .tooltip(move |win, cx| {
                                                            gpui_kit::component::tooltip::Tooltip::new(
                                                                s.preview_close_tooltip,
                                                            )
                                                            .build(win, cx)
                                                        })
                                                        .on_mouse_down(MouseButton::Left, cx.listener(
                                                            move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.close_card(hwnd, cx);
                                                            },
                                                        ))
                                                        .child(
                                                            Icon::new(IconName::Close).size(px(12.0)),
                                                        ),
                                                )
                                            }),
                                    ),
                            )
                            // Reserved slot painted live on top by DwmRegisterThumbnail.
                            .child(
                                div()
                                    .w_full()
                                    .h(px(thumb_h))
                                    .rounded(px(5.0))
                                    .bg(hero.foreground.opacity(0.04)),
                            )
                    },
                ))
                .into_any_element()
        };

        let media_bar = self.render_media_bar(cx);

        v_flex()
            .w(px(self.layout.win_w))
            .h(px(self.layout.win_h))
            .p(px(outer_pad))
            .gap(px(MEDIA_BAR_GAP))
            .bg(bg)
            .child(content)
            .when_some(media_bar, |d, bar| d.child(bar))
    }
}

/// Opens the hidden reusable taskbar preview window lazily on first startup.
pub fn warm_up_preview(on_ready: impl FnOnce(PreviewWindow, &mut App) + 'static, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(-10000.), px(-10000.)),
            size: size(px(240.), px(180.)),
        })),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Blurred,
        ..Default::default()
    };

    let task = cx.open_window(options, |window, cx| {
        let hwnd_raw = extract_hwnd(window);
        if hwnd_raw != 0 {
            configure_preview_hwnd(HWND(hwnd_raw as *mut _), cx.theme().is_dark());
        }
        cx.new(|_| PreviewView::new(hwnd_raw))
    });

    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            let _ = cx.update(|cx| on_ready(PreviewWindow { handle }, cx));
        }
    })
    .detach();
}

pub fn set_options(preview: &PreviewWindow, opts: PreviewOptions, cx: &mut App) {
    let _ = preview.handle.update(cx, |view, _, _| {
        view.opts = opts;
    });
}

pub fn show_for_target(
    preview: &PreviewWindow,
    target: AppJumpListTarget,
    button_rect: (i32, i32, i32, i32),
    taskbar_rect: (i32, i32, i32, i32),
    edge: TaskbarEdge,
    show_media: bool,
    cx: &mut App,
) {
    let handle = preview.handle.clone();
    cx.spawn(async move |cx| {
        let (group, media_info) = cx
            .background_executor()
            .spawn(async move {
                let group = win::collect_group_windows(&target);
                let media_info = if show_media && !group.windows.is_empty() {
                    let titles: Vec<String> =
                        group.windows.iter().map(|w| w.title.clone()).collect();
                    media::query_media_for_app(
                        group.app_id.as_deref(),
                        group.exe_stem.as_deref(),
                        &titles,
                    )
                } else {
                    None
                };
                ((target, group), media_info)
            })
            .await;
        let (target, group) = group;
        let _ = handle.update(cx, |view, _, cx| {
            view.apply_snapshot(
                target,
                button_rect,
                taskbar_rect,
                edge,
                group.windows,
                media_info,
                cx,
            );
        });
    })
    .detach();
}

pub fn hide(preview: &PreviewWindow, cx: &mut App) {
    let _ = preview.handle.update(cx, |view, _, cx| {
        view.hide(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rtl_titles() {
        assert!(win::has_rtl_text("شارژ حساب — چابکان and 1 more page"));
        assert!(win::has_rtl_text("الإعدادات"));
        assert!(!win::has_rtl_text("Releases · TheLynxHub/LynxMenu"));
    }

    #[test]
    fn card_size_clamps_aspect_ratios_cleanly() {
        let (w_wide, h_wide) =
            compute_card_thumb_size((3440, 1440), TaskbarPreviewSize::WindowsDefault, 0.0);
        assert!(w_wide == 200.0 && h_wide <= 120.0);
        let (w_pot, h_pot) =
            compute_card_thumb_size((640, 200), TaskbarPreviewSize::WindowsDefault, 156.0);
        assert!(w_pot == 200.0 && h_pot <= 64.0);
        let (w_tall, h_tall) =
            compute_card_thumb_size((600, 1000), TaskbarPreviewSize::WindowsDefault, 0.0);
        assert!(w_tall >= 112.0 && h_tall == 120.0);
    }

    #[test]
    fn lerp_rect_interpolates_endpoints_and_midpoint() {
        let a = (100, 200, 300, 400);
        let b = (200, 100, 500, 300);
        assert_eq!(lerp_rect(a, b, 0.0), a);
        assert_eq!(lerp_rect(a, b, 1.0), b);
        assert_eq!(lerp_rect(a, b, 0.5), (150, 150, 400, 350));
    }

    #[test]
    fn browser_media_title_matching_prevents_profile_leak() {
        assert!(!media::title_matches_group(
            "(1) Instagram",
            &["Releases · TheLynxHub/LynxMenu - KindaBrazy - Microsoft Edge".into()],
        ));
        assert!(media::title_matches_group(
            "(1) Instagram",
            &["Instagram - Personal - Microsoft Edge".into()],
        ));
    }

    #[test]
    fn auto_layout_switches_to_list_for_many_windows() {
        let make = |hwnd| PreviewWindowItem {
            hwnd,
            title: "Window".into(),
            is_rtl: false,
            is_active: false,
            is_topmost: false,
            source_size: (1920, 1080),
            icon_ico: None,
        };
        let few: Vec<_> = (1..=3).map(make).collect();
        let many: Vec<_> = (1..=7).map(make).collect();
        assert!(!compute_layout(&few, PreviewOptions::default(), false, 1920.0, 1080.0).use_list);
        assert!(compute_layout(&many, PreviewOptions::default(), false, 1920.0, 1080.0).use_list);
    }
}
