//! Reusable HeroUI v3 design tokens and GPUI components.
//!
//! Styled directly from `@heroui/styles` v3 (`variables.css` and component BEM stylesheets).

pub mod alert;
pub mod alert_dialog;
pub mod badge;
pub mod breadcrumbs;
pub mod button;
pub mod card;
pub mod checkbox;
pub mod checkbox_group;
pub mod chip;
pub mod close_button;
pub mod color_picker;
pub mod color_swatch_picker;
pub mod disclosure;
pub mod kbd;
pub mod link;
pub mod list_box;
pub mod meter;
pub mod modified_bar;
pub mod progress_bar;
pub mod radio_group;
pub mod scroll_shadow;
pub mod search_field;
pub mod select;
pub mod slider;
pub mod spinner;
pub mod switch;
pub mod table;
pub mod tabs;
pub mod text_field;
pub mod toast;
pub mod toggle_button_group;
pub mod tokens;
pub mod tooltip;

pub use alert::HeroAlert;
#[allow(unused_imports)]
pub use alert_dialog::{HeroAlertDialog, HeroAlertDialogStatus};
#[allow(unused_imports)]
pub use badge::{HeroBadge, HeroBadgeAnchor, HeroBadgeColor, HeroBadgePlacement, HeroBadgeVariant};
#[allow(unused_imports)]
pub use breadcrumbs::{HeroBreadcrumbItem, HeroBreadcrumbs};
#[allow(unused_imports)]
pub use button::{HeroButton, HeroButtonGroup, HeroSize};
#[allow(unused_imports)]
pub use card::{HeroCard, HeroDescriptionList, HeroSeparator};
#[allow(unused_imports)]
pub use checkbox::HeroCheckbox;
#[allow(unused_imports)]
pub use checkbox_group::{HeroCheckboxCard, HeroCheckboxGroup};
pub use chip::{HeroChip, HeroChipColor, HeroChipVariant};
#[allow(unused_imports)]
pub use close_button::{HeroCloseButton, HeroCloseButtonVariant};
#[allow(unused_imports)]
pub use color_picker::{HeroColorPicker, HeroColorPickerEvent, HeroColorPickerState};
#[allow(unused_imports)]
pub use color_swatch_picker::{
    HeroColorSwatch, HeroColorSwatchItem, HeroColorSwatchPicker, HeroSwatchLayout, HeroSwatchSize,
    HeroSwatchVariant,
};
#[allow(unused_imports)]
pub use disclosure::HeroDisclosure;
pub use kbd::HeroKbd;
#[allow(unused_imports)]
pub use link::{HeroLink, HeroLinkColor};
pub use list_box::{HeroListBox, HeroListBoxItem, HeroListBoxSection};
#[allow(unused_imports)]
pub use meter::{HeroMeter, HeroMeterColor, HeroMeterSize};
pub use modified_bar::HeroModifiedBar;
#[allow(unused_imports)]
pub use progress_bar::{HeroProgressBar, HeroProgressColor, HeroProgressSize};
#[allow(unused_imports)]
pub use radio_group::{HeroRadioCard, HeroRadioGroup};
pub use scroll_shadow::HeroScrollShadow;
#[allow(unused_imports)]
pub use search_field::{HeroSearchField, HeroSearchFieldVariant};
pub use select::{HeroSelect, HeroSelectEvent, HeroSelectState};
pub use slider::HeroSlider;
#[allow(unused_imports)]
pub use spinner::{HeroSpinner, HeroSpinnerColor, HeroSpinnerSize};
pub use switch::HeroSwitch;
#[allow(unused_imports)]
pub use table::{
    HeroTable, HeroTableAlign, HeroTableColumn, HeroTableRow, HeroTableSortDirection,
    HeroTableVariant,
};
pub use tabs::{HeroTabItem, HeroTabs};
#[allow(unused_imports)]
pub use text_field::{HeroTextField, HeroTextFieldVariant};
pub use toast::{HeroToast, HeroToastHost};
#[allow(unused_imports)]
pub use toggle_button_group::{HeroToggleButton, HeroToggleButtonGroup};
pub use tokens::{HeroMotion, HeroTokens, apply_to_gpui_theme};
#[allow(unused_imports)]
pub use tooltip::HeroTooltip;

#[cfg(test)]
mod tests {
    use gpui_kit::component::{Theme, ThemeMode};

    use super::*;

    #[test]
    fn apply_to_gpui_theme_preserves_popup_group_box_and_sets_heroui_tokens() {
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            let mut theme = Theme::default();
            theme.mode = mode;
            let orig_group_box = theme.group_box;

            apply_to_gpui_theme(&mut theme);
            let hero = HeroTokens::for_theme(&theme);

            assert_eq!(theme.group_box, orig_group_box);
            assert_eq!(theme.primary, hero.accent);
            assert_eq!(theme.border, hero.border);
            assert_eq!(theme.ring, hero.focus);
            assert_eq!(theme.overlay, gpui_kit::transparent_black());
            if hero.is_dark {
                assert_eq!(theme.popover, hero.overlay);
            }
        }
    }

    #[test]
    fn chip_soft_and_primary_variants_resolve_distinct_tokens() {
        let soft = HeroChip::new("Active")
            .color(HeroChipColor::Success)
            .variant(HeroChipVariant::Soft);
        let solid = HeroChip::new("Active")
            .color(HeroChipColor::Success)
            .variant(HeroChipVariant::Primary);

        let tokens = HeroTokens::dark();
        let (soft_bg, soft_fg) = soft.resolve_colors(&tokens);
        let (solid_bg, solid_fg) = solid.resolve_colors(&tokens);

        assert_ne!(soft_bg, solid_bg);
        assert_eq!(soft_bg, tokens.success_soft);
        assert_eq!(soft_fg, tokens.success_soft_foreground);
        assert_eq!(solid_bg, tokens.success);
        assert_eq!(solid_fg, tokens.success_foreground);
    }

    #[test]
    fn meter_normalizes_ranges_and_resolves_semantic_fills() {
        assert_eq!(HeroMeter::normalize_range(50.0, 0.0, 100.0), 0.5);
        assert_eq!(HeroMeter::normalize_range(150.0, 0.0, 100.0), 1.0);
        assert_eq!(HeroMeter::normalize_range(-10.0, 0.0, 100.0), 0.0);
        assert_eq!(HeroMeter::normalize_range(10.0, 10.0, 10.0), 0.0);

        let tokens = HeroTokens::dark();
        assert_eq!(
            HeroMeter::new()
                .color(HeroMeterColor::Success)
                .resolve_fill(&tokens),
            tokens.success
        );
        assert_eq!(
            HeroMeter::new()
                .color(HeroMeterColor::Warning)
                .resolve_fill(&tokens),
            tokens.warning
        );
        assert_eq!(
            HeroMeter::new()
                .color(HeroMeterColor::Danger)
                .resolve_fill(&tokens),
            tokens.danger
        );
    }

    #[test]
    fn table_sort_direction_toggles_and_variants_separate_surfaces() {
        assert_eq!(
            HeroTableSortDirection::Descending.toggle(),
            HeroTableSortDirection::Ascending
        );
        assert_eq!(
            HeroTableSortDirection::Ascending.toggle(),
            HeroTableSortDirection::Descending
        );
        for tokens in [HeroTokens::light(), HeroTokens::dark()] {
            let (outer, inner) =
                HeroTable::resolve_surface_colors(HeroTableVariant::Primary, &tokens, 0.92);
            assert_ne!(outer, inner);
        }
    }

    #[test]
    fn alert_dialog_statuses_resolve_distinct_semantic_surfaces() {
        for tokens in [HeroTokens::light(), HeroTokens::dark()] {
            let (warn_bg, warn_fg) = HeroAlertDialogStatus::Warning.resolve_colors(&tokens);
            let (danger_bg, danger_fg) = HeroAlertDialogStatus::Danger.resolve_colors(&tokens);
            let (accent_bg, accent_fg) = HeroAlertDialogStatus::Accent.resolve_colors(&tokens);

            assert_eq!(warn_bg, tokens.warning_soft);
            assert_eq!(warn_fg, tokens.warning_soft_foreground);
            assert_eq!(danger_bg, tokens.danger_soft);
            assert_eq!(danger_fg, tokens.danger_soft_foreground);
            assert_eq!(accent_bg, tokens.accent_soft);
            assert_eq!(accent_fg, tokens.accent_soft_foreground);
            assert_ne!(warn_bg, danger_bg);
            assert_ne!(accent_bg, danger_bg);
        }
    }
}
