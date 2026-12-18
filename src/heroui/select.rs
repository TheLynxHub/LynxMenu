use std::time::Duration;

use gpui_kit::base::{
    Align, DeferredPopover, ElementExt as _, GlobalState, LayoutDirection, LogicalStyledExt as _,
    POPUP_PRIORITY, Placement, Positioner, Scrollbar, ScrollbarMode, ScrollbarPlacement,
    Select as BaseSelect,
    actions::{SelectDown, SelectUp},
    motion::transition,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, Size, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::{
    Animation, AnimationExt as _, App, AppContext as _, Bounds, Context, ElementId, Entity,
    EventEmitter, FocusHandle, Focusable, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window, deferred, div,
    prelude::FluentBuilder as _, px, radians,
};

use super::scroll_shadow::HeroScrollShadow;
use super::tokens::{HeroMotion, HeroTokens};

/// Events emitted by [`HeroSelectState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroSelectEvent {
    /// Emitted when the user confirms a selection by clicking an item or pressing Enter/Space.
    Confirm(usize),
}

/// Retained state for [`HeroSelect`].
///
/// Owns the option list, selected index, open/closed popover state, keyboard highlight,
/// trigger bounds measurement, and focus handles.
pub struct HeroSelectState {
    items: Vec<SharedString>,
    selected_index: Option<usize>,
    highlighted_index: Option<usize>,
    search_query: String,
    search_input: Option<Entity<InputState>>,
    _search_input_sub: Option<Subscription>,
    open: bool,
    trigger_bounds: Bounds<Pixels>,
    focus_handle: FocusHandle,
    content_focus_handle: FocusHandle,
    scroll_handle: ScrollHandle,
    _deferred_context: Option<DeferredPopover>,
}

#[allow(dead_code)]
impl HeroSelectState {
    pub fn new(
        items: impl IntoIterator<Item = impl Into<SharedString>>,
        selected_index: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Self {
        let items: Vec<SharedString> = items.into_iter().map(Into::into).collect();
        let selected_index = selected_index.filter(|&ix| ix < items.len());
        Self {
            items,
            selected_index,
            highlighted_index: None,
            search_query: String::new(),
            search_input: None,
            _search_input_sub: None,
            open: false,
            trigger_bounds: Bounds::default(),
            focus_handle: cx.focus_handle(),
            content_focus_handle: cx.focus_handle(),
            scroll_handle: ScrollHandle::new(),
            _deferred_context: None,
        }
    }

    /// Enables a real editable [`InputState`] for searchable popovers (I-beam cursor,
    /// blinking caret, selection, copy/paste, and IME support).
    pub fn with_search(mut self, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let query = state.read(cx).value().to_string();
                    this.set_search_query(query, cx);
                }
                InputEvent::PressEnter { .. } => {
                    this.confirm_highlighted(window, cx);
                }
                _ => {}
            },
        );
        self.search_input = Some(input);
        self._search_input_sub = Some(sub);
        self
    }

    pub fn set_items(
        &mut self,
        items: impl IntoIterator<Item = impl Into<SharedString>>,
        cx: &mut Context<Self>,
    ) {
        self.items = items.into_iter().map(Into::into).collect();
        if self.selected_index.is_some_and(|ix| ix >= self.items.len()) {
            self.selected_index = None;
        }
        if self
            .highlighted_index
            .is_some_and(|ix| ix >= self.items.len())
        {
            self.highlighted_index = None;
        }
        cx.notify();
    }

    pub fn set_selected_index(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        self.selected_index = index.filter(|&ix| ix < self.items.len());
        cx.notify();
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_label(&self) -> Option<&SharedString> {
        self.selected_index.and_then(|ix| self.items.get(ix))
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.open == open {
            return;
        }
        self.open = open;
        self._deferred_context = open.then(|| GlobalState::register_deferred_popover(cx));
        self.search_query.clear();
        if let Some(input) = self.search_input.clone() {
            input.update(cx, |i, cx| i.set_value("", window, cx));
        }
        if open {
            self.highlighted_index = None;
            if let Some(ix) = self.selected_index {
                self.scroll_handle.scroll_to_item(ix);
            }
            if let Some(input) = self.search_input.as_ref() {
                input.read(cx).focus_handle(cx).focus(window, cx);
            } else {
                self.content_focus_handle.focus(window, cx);
            }
        } else {
            self.highlighted_index = None;
        }
        cx.notify();
    }

    fn filtered_indices(&self) -> Vec<usize> {
        filtered_item_indices(&self.items, &self.search_query)
    }

    fn set_search_query(&mut self, query: String, cx: &mut Context<Self>) {
        if self.search_query == query {
            return;
        }
        self.search_query = query;
        let visible = self.filtered_indices();
        self.highlighted_index = if self.search_query.trim().is_empty() {
            None
        } else {
            visible.first().copied()
        };
        self.scroll_handle.scroll_to_item(0);
        cx.notify();
    }

    pub fn select_index(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.items.len() {
            return;
        }
        self.selected_index = Some(index);
        self.set_open(false, window, cx);
        self.focus_handle.focus(window, cx);
        cx.emit(HeroSelectEvent::Confirm(index));
        cx.notify();
    }

    fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        let visible = self.filtered_indices();
        if visible.is_empty() {
            self.highlighted_index = None;
            cx.notify();
            return;
        }
        let cur_pos = self
            .highlighted_index
            .and_then(|ix| visible.iter().position(|&v| v == ix));
        let sel_pos = self
            .selected_index
            .and_then(|ix| visible.iter().position(|&v| v == ix));
        let next_pos = next_highlighted_index(cur_pos, sel_pos, visible.len(), delta);
        self.highlighted_index = Some(visible[next_pos]);
        self.scroll_handle.scroll_to_item(next_pos);
        cx.notify();
    }

    fn set_highlighted(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let clamped = index.filter(|&ix| ix < self.items.len());
        if self.highlighted_index != clamped {
            self.highlighted_index = clamped;
            cx.notify();
        }
    }

    fn confirm_highlighted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.filtered_indices();
        let target = self
            .highlighted_index
            .filter(|ix| visible.contains(ix))
            .or_else(|| {
                (!self.search_query.trim().is_empty())
                    .then(|| visible.first().copied())
                    .flatten()
            })
            .or(self.selected_index);
        if let Some(ix) = target {
            self.select_index(ix, window, cx);
        } else {
            self.set_open(false, window, cx);
            self.focus_handle.focus(window, cx);
        }
    }
}

impl Focusable for HeroSelectState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<HeroSelectEvent> for HeroSelectState {}

fn filtered_item_indices(items: &[SharedString], query: &str) -> Vec<usize> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return (0..items.len()).collect();
    }
    let needle = trimmed.to_lowercase();
    items
        .iter()
        .enumerate()
        .filter_map(|(ix, item)| item.to_lowercase().contains(&needle).then_some(ix))
        .collect()
}

fn next_highlighted_index(
    highlighted: Option<usize>,
    selected: Option<usize>,
    len: usize,
    delta: isize,
) -> usize {
    if len == 0 {
        return 0;
    }
    match highlighted.or(selected) {
        Some(cur) => ((cur as isize + delta).rem_euclid(len as isize)) as usize,
        None => {
            if delta >= 0 {
                0
            } else {
                len - 1
            }
        }
    }
}

/// Reusable HeroUI v3 `Select` built on `gpui_kit::base::Select` and `Positioner`.
///
/// Matches `@heroui/styles` `select.css`, `list-box.css`, and `popover.css`:
/// - Trigger: `min-h-9` (`36px`), `rounded-field` (`12px`), `--field-background`,
///   `--field-shadow`, smooth hover transition, and 180° rotating chevron indicator.
/// - Popover: `8px` offset, `22px` outer radius (`calc(--radius-2xl + 6px)`),
///   `--overlay` background, `--overlay-shadow`, `6px` (`p-1.5`) padding, and `4px` item gap.
/// - Items: concentric `rounded-2xl` (`16px`) pill highlight on hover/keyboard focus only,
///   transparent when idle (including selected), with trailing checkmark on the selected item.
#[derive(IntoElement)]
pub struct HeroSelect {
    id: ElementId,
    state: Entity<HeroSelectState>,
    placeholder: Option<SharedString>,
    searchable: bool,
    search_placeholder: Option<SharedString>,
    empty_label: Option<SharedString>,
    disabled: bool,
    menu_max_h: Pixels,
    style: StyleRefinement,
}

#[allow(dead_code)]
impl HeroSelect {
    pub fn new(state: &Entity<HeroSelectState>) -> Self {
        Self {
            id: ("hero-select", state.entity_id()).into(),
            state: state.clone(),
            placeholder: None,
            searchable: false,
            search_placeholder: None,
            empty_label: None,
            disabled: false,
            menu_max_h: px(300.),
            style: StyleRefinement::default(),
        }
    }

    pub fn searchable(mut self, searchable: bool) -> Self {
        self.searchable = searchable;
        self
    }

    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    pub fn empty_label(mut self, label: impl Into<SharedString>) -> Self {
        self.empty_label = Some(label.into());
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn menu_max_h(mut self, max_h: Pixels) -> Self {
        self.menu_max_h = max_h;
        self
    }
}

impl Styled for HeroSelect {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for HeroSelect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (tokens, focus_ring_enabled) = {
            let theme = cx.theme();
            (HeroTokens::for_theme(theme), theme.focus_ring)
        };

        let (
            open,
            items,
            selected_index,
            highlighted_index,
            search_query,
            search_input,
            trigger_bounds,
            focus_handle,
            content_focus_handle,
            scroll_handle,
        ) = {
            let s = self.state.read(cx);
            (
                s.open,
                s.items.clone(),
                s.selected_index,
                s.highlighted_index,
                s.search_query.clone(),
                s.search_input.clone(),
                s.trigger_bounds,
                s.focus_handle.clone(),
                s.content_focus_handle.clone(),
                s.scroll_handle.clone(),
            )
        };
        let has_real_search_input = self.searchable && search_input.is_some();
        let effective_content_focus = if has_real_search_input {
            search_input
                .as_ref()
                .map(|input| input.read(cx).focus_handle(cx))
                .unwrap_or_else(|| content_focus_handle.clone())
        } else {
            content_focus_handle.clone()
        };

        let disabled = self.disabled;
        let selected_label = selected_index.and_then(|ix| items.get(ix).cloned());
        let is_placeholder = selected_label.is_none();
        let display_label = selected_label
            .clone()
            .or(self.placeholder)
            .unwrap_or_default();

        let focus_visible = focus_handle.is_focused(window)
            && window.last_input_was_keyboard()
            && focus_ring_enabled
            && !disabled;

        let hovered_state =
            window.use_keyed_state((self.id.clone(), "hero-select-hover"), cx, |_, _| false);
        let is_hovered = !disabled && *hovered_state.read(cx);

        let target_bg = if is_hovered {
            tokens.field_hover
        } else {
            tokens.field_background
        };
        let animated_bg = HeroMotion::transition_color(
            (self.id.clone(), "hero-select-bg"),
            target_bg,
            HeroMotion::color_smooth(150),
            window,
            cx,
        );

        let chevron_t = transition(
            (self.id.clone(), "hero-select-chevron"),
            if open { 1.0_f32 } else { 0.0_f32 },
            HeroMotion::color_smooth(150),
            window,
            cx,
        );

        let state_for_bounds = self.state.clone();
        let state_for_open = self.state.clone();
        let state_for_confirm = self.state.clone();
        let state_for_dismiss = self.state.clone();
        let state_for_up = self.state.clone();
        let state_for_down = self.state.clone();
        let state_for_click = self.state.clone();

        let allow_trigger_open = !(open || disabled);

        let trigger = h_flex()
            .id((self.id.clone(), "trigger"))
            .flex_row_dir(cx)
            .w_full()
            .min_h(px(36.))
            .rounded(tokens.radius.field) // rounded-field (12px)
            .bg(animated_bg)
            .text_color(if is_placeholder {
                tokens.field_placeholder
            } else {
                tokens.field_foreground
            })
            .shadow(if focus_visible {
                tokens.focus_ring_shadows()
            } else {
                tokens.field_shadow()
            })
            .px(px(12.))
            .py(px(8.))
            .gap_2()
            .items_center()
            .justify_between()
            .when(!disabled, |this| {
                let hs = hovered_state.clone();
                this.cursor_pointer().on_hover(move |hovered, _, cx| {
                    hs.update(cx, |h, cx| {
                        if *h != *hovered {
                            *h = *hovered;
                            cx.notify();
                        }
                    });
                })
            })
            .when(disabled, |this| {
                this.cursor_not_allowed().opacity(tokens.disabled_opacity)
            })
            .when(allow_trigger_open, |this| {
                this.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    state_for_click.update(cx, |s, cx| s.set_open(true, window, cx));
                })
            })
            .on_prepaint(move |bounds, _, cx| {
                state_for_bounds.update(cx, |s, _| {
                    s.trigger_bounds = bounds;
                });
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_start(cx)
                    .child(display_label.clone()),
            )
            .child(
                Icon::new(IconName::ChevronDown)
                    .with_size(Size::Medium)
                    .text_color(tokens.field_placeholder)
                    .rotate(radians(std::f32::consts::PI * chevron_t))
                    .flex_shrink_0(),
            );

        // Popover outer radius = calc(--radius-2xl + --spacing * 1.5) = 16px + 6px = 22px
        let popover_radius = px(22.);
        let popover_width = trigger_bounds.size.width.max(px(160.));
        let popover_id = (self.id.clone(), "popover");
        let list_id = (self.id.clone(), "list-box");
        let scrollbar_id = (self.id.clone(), "scrollbar");
        let state_for_out = self.state.clone();
        let rtl = LayoutDirection::global(cx).is_rtl();

        // Clamp list height to the space available above or below the trigger so long menus
        // scroll cleanly inside the window instead of clipping against the window frame.
        let effective_max_h = if trigger_bounds.size.height > px(0.) {
            let viewport_h = window.viewport_size().height;
            let avail_below = viewport_h - trigger_bounds.bottom() - px(28.);
            let avail_above = trigger_bounds.top() - px(28.);
            let avail = avail_below.max(avail_above).max(px(120.));
            self.menu_max_h.min(avail)
        } else {
            self.menu_max_h
        };

        let popover = open.then(|| {
            let visible_indices = if self.searchable {
                filtered_item_indices(&items, &search_query)
            } else {
                (0..items.len()).collect()
            };
            let list_max_h = if self.searchable {
                (effective_max_h - px(42.)).max(px(96.))
            } else {
                effective_max_h
            };

            let mut list = v_flex()
                .id(list_id)
                .w_full()
                .max_h(list_max_h)
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .gap_1();

            if visible_indices.is_empty() {
                let empty_text = self
                    .empty_label
                    .clone()
                    .unwrap_or_else(|| SharedString::from("No results found"));
                list = list.child(
                    div()
                        .w_full()
                        .px_3()
                        .py_4()
                        .text_xs()
                        .text_center()
                        .text_color(tokens.muted)
                        .child(empty_text),
                );
            } else {
                for ix in visible_indices {
                    let label = items[ix].clone();
                    let is_selected = selected_index == Some(ix);
                    let is_highlighted = highlighted_index == Some(ix);
                    let state_for_hover = self.state.clone();
                    let state_for_item = self.state.clone();

                    let item_bg = if is_highlighted {
                        tokens.default
                    } else {
                        gpui_kit::transparent_black()
                    };

                    list = list.child(
                        h_flex()
                            .id(ElementId::Name(format!("{}-item-{ix}", self.id).into()))
                            .flex_row_dir(cx)
                            .w_full()
                            .min_h(px(36.))
                            .rounded(tokens.radius.xxl) // rounded-2xl (16px), concentric with 22px - 6px
                            .px(px(10.)) // px-2.5
                            .py(px(6.))
                            .gap_2()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .bg(item_bg)
                            .on_hover(move |hovered, _, cx| {
                                state_for_hover.update(cx, |s, cx| {
                                    if *hovered {
                                        s.set_highlighted(Some(ix), cx);
                                    } else if s.highlighted_index == Some(ix) {
                                        s.set_highlighted(None, cx);
                                    }
                                });
                            })
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                cx.stop_propagation();
                                state_for_item.update(cx, |s, cx| s.select_index(ix, window, cx));
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .text_color(tokens.overlay_foreground)
                                    .text_start(cx)
                                    .child(label),
                            )
                            .when(is_selected, |this| {
                                this.child(
                                    Icon::new(IconName::Check)
                                        .with_size(Size::Small)
                                        .text_color(tokens.overlay_foreground)
                                        .flex_shrink_0(),
                                )
                            }),
                    );
                }
            }

            let scrollbar = Scrollbar::vertical(&scroll_handle)
                .id(scrollbar_id)
                .mode(ScrollbarMode::Always)
                .placement(if rtl {
                    ScrollbarPlacement::BottomLeft
                } else {
                    ScrollbarPlacement::BottomRight
                })
                .styles(|s| {
                    let clear = gpui_kit::transparent_black();
                    s.track(|t| t.bg(clear).border_color(clear).width(px(8.)))
                        .track_hover(|t| t.bg(clear).border_color(clear).width(px(8.)))
                        .track_active(|t| t.bg(clear).border_color(clear).width(px(8.)))
                        .thumb(|t| {
                            t.bg(tokens.muted.opacity(0.32))
                                .width(px(3.5))
                                .inset(px(1.5))
                                .radius(px(999.))
                                .min_length(px(28.))
                        })
                        .thumb_hover(|t| {
                            t.bg(tokens.muted.opacity(0.56))
                                .width(px(4.5))
                                .inset(px(1.5))
                                .radius(px(999.))
                                .min_length(px(28.))
                        })
                        .thumb_active(|t| {
                            t.bg(tokens.muted.opacity(0.76))
                                .width(px(4.5))
                                .inset(px(1.5))
                                .radius(px(999.))
                                .min_length(px(28.))
                        })
                });

            let search_bar = self.searchable.then(|| {
                let placeholder = self
                    .search_placeholder
                    .clone()
                    .unwrap_or_else(|| SharedString::from("Search..."));

                if let Some(input) = search_input.clone() {
                    let last_placeholder = window.use_keyed_state(
                        (self.id.clone(), "hero-select-search-placeholder"),
                        cx,
                        |_, _| Option::<SharedString>::None,
                    );
                    if last_placeholder.read(cx).as_ref() != Some(&placeholder) {
                        last_placeholder.update(cx, |p, _| *p = Some(placeholder.clone()));
                        input.update(cx, |i, cx| {
                            i.set_placeholder(placeholder.clone(), window, cx);
                        });
                    }
                    return h_flex()
                        .flex_row_dir(cx)
                        .w_full()
                        .h(px(34.))
                        .mb(px(6.))
                        .px(px(10.))
                        .items_center()
                        .rounded(tokens.radius.xxl)
                        .bg(tokens.fill)
                        .child(
                            Input::new(&input)
                                .with_size(Size::Small)
                                .prefix(
                                    Icon::new(IconName::Search)
                                        .with_size(Size::Small)
                                        .text_color(tokens.muted)
                                        .flex_shrink_0(),
                                )
                                .cleanable(true)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false)
                                .p_0()
                                .w_full()
                                .text_xs()
                                .text_color(tokens.overlay_foreground),
                        );
                }

                let has_query = !search_query.is_empty();
                let state_for_clear = self.state.clone();
                h_flex()
                    .flex_row_dir(cx)
                    .w_full()
                    .h(px(34.))
                    .mb(px(6.))
                    .px(px(10.))
                    .gap_2()
                    .items_center()
                    .rounded(tokens.radius.xxl)
                    .bg(tokens.fill)
                    .cursor_text()
                    .child(
                        Icon::new(IconName::Search)
                            .with_size(Size::Small)
                            .text_color(tokens.muted)
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_start(cx)
                            .text_color(if has_query {
                                tokens.overlay_foreground
                            } else {
                                tokens.field_placeholder
                            })
                            .child(if has_query {
                                SharedString::from(search_query.clone())
                            } else {
                                placeholder
                            }),
                    )
                    .when(has_query, |this| {
                        this.child(
                            div()
                                .id((self.id.clone(), "search-clear"))
                                .p_0p5()
                                .rounded_full()
                                .cursor_pointer()
                                .text_color(tokens.muted)
                                .hover(|s| s.bg(tokens.default).text_color(tokens.overlay_foreground))
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    cx.stop_propagation();
                                    state_for_clear
                                        .update(cx, |s, cx| s.set_search_query(String::new(), cx));
                                })
                                .child(Icon::new(IconName::Close).with_size(Size::XSmall)),
                        )
                    })
            });

            let state_for_key = self.state.clone();
            let searchable = self.searchable;
            let search_input_for_key = search_input.clone();

            let surface = div()
                .id(popover_id.clone())
                .when(!has_real_search_input, |this| {
                    this.track_focus(&content_focus_handle)
                })
                .when(searchable, |this| {
                    this.on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let ks = &ev.keystroke;
                        if ks.key == "escape" {
                            let has_query = !state_for_key.read(cx).search_query.is_empty();
                            if has_query {
                                cx.stop_propagation();
                                if let Some(input) = search_input_for_key.as_ref() {
                                    input.update(cx, |i, cx| i.set_value("", window, cx));
                                }
                                state_for_key
                                    .update(cx, |s, cx| s.set_search_query(String::new(), cx));
                            }
                            return;
                        }
                        if has_real_search_input {
                            return;
                        }
                        if ks.key == "backspace" {
                            cx.stop_propagation();
                            state_for_key.update(cx, |s, cx| {
                                if ks.modifiers.control {
                                    s.set_search_query(String::new(), cx);
                                } else {
                                    let mut next = s.search_query.clone();
                                    next.pop();
                                    s.set_search_query(next, cx);
                                }
                            });
                            return;
                        }
                        if !ks.modifiers.control && !ks.modifiers.alt && !ks.modifiers.platform {
                            if ks.key == "space" {
                                cx.stop_propagation();
                                state_for_key.update(cx, |s, cx| {
                                    if !s.search_query.is_empty() {
                                        let mut next = s.search_query.clone();
                                        next.push(' ');
                                        s.set_search_query(next, cx);
                                    }
                                });
                                return;
                            }
                            if let Some(ch_str) = ks.key_char.as_deref()
                                && !ch_str.is_empty()
                                && !ch_str.chars().any(char::is_control)
                            {
                                cx.stop_propagation();
                                state_for_key.update(cx, |s, cx| {
                                    let mut next = s.search_query.clone();
                                    next.push_str(ch_str);
                                    s.set_search_query(next, cx);
                                });
                            }
                        }
                    })
                })
                .on_action(move |_: &SelectUp, _, cx| {
                    state_for_up.update(cx, |s, cx| s.move_highlight(-1, cx));
                })
                .on_action(move |_: &SelectDown, _, cx| {
                    state_for_down.update(cx, |s, cx| s.move_highlight(1, cx));
                })
                .w(popover_width)
                .p(px(6.)) // p-1.5 outside scroll viewport so scrolled items clip inside the rounded frame
                .rounded(popover_radius)
                .bg(tokens.overlay)
                .text_color(tokens.overlay_foreground)
                .shadow(tokens.overlay_shadow())
                .overflow_hidden()
                .on_mouse_down_out(move |_, window, cx| {
                    state_for_out.update(cx, |s, cx| s.set_open(false, window, cx));
                })
                .when_some(search_bar, |this, bar| this.child(bar))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .child(list)
                        .child(
                            HeroScrollShadow::vertical(&scroll_handle).fade_color(tokens.overlay),
                        )
                        .child(scrollbar),
                );

            let animated_surface = if !cx.reduce_motion() {
                surface
                    .with_animation(
                        (self.id.clone(), "hero-select-enter"),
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
                    .align(Align::Start)
                    .offset(px(8.))
                    .margin(px(8.))
                    .occlude()
                    .child(animated_surface),
            )
            .with_priority(POPUP_PRIORITY)
        });

        BaseSelect::new(self.id)
            .open(open)
            .disabled(disabled)
            .focus_handle(&focus_handle)
            .content_focus_handle(&effective_content_focus)
            .when(!is_placeholder, |this| {
                this.accessibility_value(display_label)
            })
            .on_open_change(move |next_open, window, cx| {
                state_for_open.update(cx, |s, cx| s.set_open(next_open, window, cx));
            })
            .on_confirm(move |window, cx| {
                state_for_confirm.update(cx, |s, cx| s.confirm_highlighted(window, cx));
            })
            .on_dismiss(move |window, cx| {
                state_for_dismiss.update(cx, |s, cx| s.set_open(false, window, cx));
            })
            .refine_style(&self.style)
            .child(trigger)
            .when_some(popover, |this, popup| this.child(popup))
    }
}

#[cfg(test)]
mod tests {
    use super::{filtered_item_indices, next_highlighted_index};
    use gpui_kit::SharedString;

    #[test]
    fn keyboard_highlight_wraps_across_items() {
        assert_eq!(next_highlighted_index(None, None, 5, 1), 0);
        assert_eq!(next_highlighted_index(None, None, 5, -1), 4);
        assert_eq!(next_highlighted_index(None, Some(2), 5, 1), 3);
        assert_eq!(next_highlighted_index(Some(4), Some(2), 5, 1), 0);
        assert_eq!(next_highlighted_index(Some(0), Some(2), 5, -1), 4);
    }

    #[test]
    fn search_filter_matches_case_insensitively() {
        let items: Vec<SharedString> = vec![
            "Default (Google Sans)".into(),
            "Windows Default (Segoe UI Variable)".into(),
            "Inter".into(),
            "Vazirmatn".into(),
        ];
        assert_eq!(filtered_item_indices(&items, ""), vec![0, 1, 2, 3]);
        assert_eq!(filtered_item_indices(&items, "google"), vec![0]);
        assert_eq!(filtered_item_indices(&items, "SEGOE"), vec![1]);
        assert_eq!(filtered_item_indices(&items, "vazir"), vec![3]);
        assert!(filtered_item_indices(&items, "zzzz").is_empty());
    }
}
