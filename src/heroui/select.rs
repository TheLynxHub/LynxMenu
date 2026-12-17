use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _,
    select::{Select, SelectDelegate, SelectItem, SelectState},
};
use gpui_kit::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StyleRefinement, Styled, Window, div, px,
};

use super::tokens::HeroTokens;

/// Reusable HeroUI v3 `Select` wrapper around `gpui_kit::component::select::SelectState`.
/// Applies HeroUI's `--field-background`, `--field-radius` (`12px`), `--field-shadow`,
/// and hover tint to the trigger while retaining `SelectState`'s keyboard/popover/search engine.
#[derive(IntoElement)]
pub struct HeroSelect<D: SelectDelegate + 'static>
where
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    id: ElementId,
    state: Entity<SelectState<D>>,
    style: StyleRefinement,
}

impl<D> HeroSelect<D>
where
    D: SelectDelegate + 'static,
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    pub fn new(state: &Entity<SelectState<D>>) -> Self {
        Self {
            id: ("hero-select", state.entity_id()).into(),
            state: state.clone(),
            style: StyleRefinement::default(),
        }
    }
}

impl<D> Styled for HeroSelect<D>
where
    D: SelectDelegate + 'static,
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<D> gpui_kit::RenderOnce for HeroSelect<D>
where
    D: SelectDelegate + 'static,
    <D::Item as SelectItem>::Value: PartialEq + Clone,
{
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = HeroTokens::for_theme(cx.theme());

        div()
            .id(self.id)
            .min_h(px(36.))
            .rounded(tokens.radius.field) // rounded-field (12px)
            .bg(tokens.field_background)
            .text_color(tokens.field_foreground)
            .shadow(tokens.field_shadow())
            .px_1()
            .flex()
            .items_center()
            .cursor_pointer()
            .hover(move |style| style.bg(tokens.field_hover))
            .refine_style(&self.style)
            .child(
                Select::new(&self.state)
                    .small()
                    .appearance(false)
                    .w_full(),
            )
    }
}
