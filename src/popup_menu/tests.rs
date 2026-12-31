
use super::*;

#[test]
fn row_logical_y_accounts_for_bottom_quick_bar() {
    let metrics = MenuMetrics::for_style(false, crate::config::MenuTheme::Windows11);
    let top_actions = vec![TopAction {
        id: 1,
        label: "Cut".into(),
        icon: None,
        mnemonic: None,
        disabled: false,
    }];
    let items = vec![MenuEntry::Item {
        id: 2,
        label: "Open".into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    }];

    let y_top = row_logical_y(&top_actions, &items, 0, metrics, false);
    let y_bottom = row_logical_y(&top_actions, &items, 0, metrics, true);
    assert_eq!(y_bottom, metrics.menu_pad_y);
    assert!(y_top > y_bottom);
}

#[test]
fn apply_insert_move_handles_forward_backward_and_noop() {
    let mut items = vec!["a", "b", "c", "d"];
    assert!(!apply_insert_move(&mut items, 1, 1));
    assert!(!apply_insert_move(&mut items, 1, 2));
    assert!(!apply_insert_move(&mut items, 9, 0));
    assert_eq!(items, vec!["a", "b", "c", "d"]);

    assert!(apply_insert_move(&mut items, 0, 3));
    assert_eq!(items, vec!["b", "c", "a", "d"]);

    assert!(apply_insert_move(&mut items, 3, 1));
    assert_eq!(items, vec!["b", "d", "c", "a"]);

    assert!(apply_insert_move(&mut items, 0, 4));
    assert_eq!(items, vec!["d", "c", "a", "b"]);
}

#[test]
fn normal_row_slots_skips_separators_and_tracks_exact_y() {
    let metrics = MenuMetrics::for_style(false, crate::config::MenuTheme::Windows11);
    let mk_item = |id: u32, label: &str| MenuEntry::Item {
        id,
        label: label.into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    };
    let items = vec![mk_item(1, "Open"), MenuEntry::Separator, mk_item(2, "Delete")];
    let (slots, total_h) = normal_row_slots(
        &[],
        &items,
        metrics,
        false,
        crate::config::MenuTheme::Windows11,
        false,
    );
    assert_eq!(slots.len(), 2);
    assert_eq!((slots[0].item_idx, slots[0].logical_idx), (0, 0));
    assert_eq!((slots[1].item_idx, slots[1].logical_idx), (2, 1));
    assert_eq!(slots[0].y, metrics.menu_pad_y);
    assert_eq!(
        slots[1].y,
        metrics.menu_pad_y + metrics.row_height + metrics.row_gap + metrics.sep_height + metrics.row_gap
    );
    assert!(total_h > slots[1].y + slots[1].h);

    assert_eq!(insert_slot_from_y(&slots, slots[0].y + 1.0), 0);
    assert_eq!(insert_slot_from_y(&slots, slots[0].y + slots[0].h * 0.8), 1);
    assert_eq!(insert_slot_from_y(&slots, slots[1].y + slots[1].h * 0.8), 2);
    assert!(insert_line_y(&slots, 1).is_some_and(|y| y > slots[0].y + slots[0].h && y < slots[1].y));
}

#[test]
fn place_rect_locks_flip_direction_on_hydration() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let (x1, y1, flip) = place_rect(500, 950, 272, 260, work, 0, None);
    assert!(!flip.flip_x && flip.flip_y);
    assert_eq!((x1, y1), (500, 690));

    let (x2, y2, _) = place_rect(500, 950, 272, 120, work, 0, Some(flip));
    assert_eq!((x2, y2), (500, 830));
}

#[test]
fn m3_expressive_palette_uses_iris_default_and_adapts_windows_accent() {
    let default_dark = M3ExpressivePalette::resolve(true, false, None, 65);
    let default_light = M3ExpressivePalette::resolve(false, false, None, 65);
    assert!((default_dark.hue - 0.725).abs() < 1e-4);
    assert!(default_dark.surface.l < 0.25 && default_dark.fg.l > 0.85);
    assert!(default_light.surface.l > 0.90 && default_light.fg.l < 0.25);

    let green_accent = crate::registry::WindowsAccentPalette {
        dark: (20, 140, 60),
        light: (60, 200, 100),
        hint_dark: (110, 230, 150),
        hint_light: (15, 110, 45),
    };
    let adapted = M3ExpressivePalette::resolve(true, true, Some(green_accent), 80);
    assert!((adapted.hue - 0.725).abs() > 0.15);
}

#[test]
fn bento_grid_palette_distinguishes_tray_and_cards_with_exact_card_gap_math() {
    let dark = BentoGridPalette::resolve(true, false, None, 65);
    let light = BentoGridPalette::resolve(false, false, None, 65);
    assert!(dark.card.l > dark.tray.l);
    assert!(light.card.l > light.tray.l);

    // Card-to-card chrome (card_pad_y + 1px border + card_gap + 1px border + card_pad_y)
    // must match sep_height + 2 * row_gap for both Standard and Compact densities.
    for compact in [false, true] {
        let m = MenuMetrics::for_style(compact, crate::config::MenuTheme::BentoGrid);
        let (_, card_gap, card_pad_y, _) = bento_geometry(compact);
        assert_eq!(card_pad_y * 2.0 + 2.0 + card_gap, m.sep_height + 2.0 * m.row_gap);
    }
}

#[test]
fn minimalist_palette_keeps_high_contrast_neutral_surface_in_dark_and_light() {
    let dark = MinimalistPalette::resolve(true, false, None, 65);
    let light = MinimalistPalette::resolve(false, false, None, 65);
    assert!(dark.surface.l < 0.10 && dark.fg.l > 0.90 && dark.icon_fg.l < dark.fg.l);
    assert!(light.surface.l > 0.95 && light.fg.l < 0.12 && light.icon_fg.l > light.fg.l);
}

#[test]
fn terminal_mono_uses_sharp_zero_radius_and_high_contrast_tui_palette() {
    let dark = TerminalMonoPalette::resolve(true, false, None, 65);
    let light = TerminalMonoPalette::resolve(false, false, None, 65);
    assert!(dark.surface.l < 0.10 && dark.fg.l > 0.90);
    assert!(light.surface.l > 0.90 && light.fg.l < 0.20);
    let m = MenuMetrics::for_style(false, crate::config::MenuTheme::TerminalMono);
    assert_eq!(m.item_radius, 0.0);
    assert_eq!(m.tile_radius, 0.0);
}

#[test]
fn lynx_and_glass_palettes_maintain_hover_and_danger_contrast_in_dark_and_light() {
    for is_dark in [true, false] {
        let hero = if is_dark {
            crate::heroui::HeroTokens::dark()
        } else {
            crate::heroui::HeroTokens::light()
        };
        let palettes = ResolvedThemePalettes {
            m3: M3ExpressivePalette::resolve(is_dark, false, None, 65),
            bento: BentoGridPalette::resolve(is_dark, false, None, 65),
            calm: MinimalistPalette::resolve(is_dark, false, None, 65),
            term: TerminalMonoPalette::resolve(is_dark, false, None, 65),
        };
        let theme_fg = hero.foreground;

        let lynx = MenuPalette::resolve(
            crate::config::MenuTheme::Lynx,
            is_dark,
            theme_fg,
            &hero,
            &palettes,
        );
        assert!(lynx.hover_bg.a > 0.05 && lynx.hover_bg.a < 0.20);
        assert!(lynx.divider_bg.a > 0.05 && lynx.divider_bg.a < 0.20);
        if is_dark {
            assert!(lynx.hover_bg.l > 0.90);
            assert!(lynx.danger_fg.l > 0.55);
        } else {
            assert!(lynx.hover_bg.l < 0.25);
            assert!(lynx.danger_fg.l < 0.50);
        }

        let spatial = MenuPalette::resolve(
            crate::config::MenuTheme::SpatialUi,
            is_dark,
            theme_fg,
            &hero,
            &palettes,
        );
        if !is_dark {
            assert!(spatial.hover_bg.l < 0.25 && spatial.hover_bg.a > 0.05);
        }

        let glass = MenuPalette::resolve(
            crate::config::MenuTheme::LiquidGlass,
            is_dark,
            theme_fg,
            &hero,
            &palettes,
        );
        if is_dark {
            assert!(glass.danger_fg.l > 0.55);
            assert!(glass.check_fg.l > 0.55);
        }
    }
}

#[test]
fn place_rect_honors_win32_tpm_alignment_flags() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1032,
    };
    // Bottom-right aligned tray menu above taskbar.
    let (x, y, _) = place_rect(
        1800,
        1032,
        220,
        240,
        work,
        TPM_ALIGN_RIGHT | TPM_ALIGN_BOTTOM,
        None,
    );
    assert_eq!((x, y), (1580, 792));

    // Centered + bottom-aligned Win+X menu above Start button.
    let (cx, cy, _) = place_rect(
        960,
        1032,
        220,
        300,
        work,
        TPM_ALIGN_CENTER | TPM_ALIGN_BOTTOM,
        None,
    );
    assert_eq!((cx, cy), (850, 732));
}

#[test]
fn place_submenu_opens_right_or_flips_left_near_edge() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let (x, y) = place_submenu_rect((400, 200, 272, 300), 310, 256, 180, 2, 4, work, false);
    assert_eq!((x, y), (670, 306));

    let (x_left, y_clamped) =
        place_submenu_rect((1700, 800, 272, 260), 980, 256, 240, 2, 4, work, false);
    assert_eq!(x_left, 1446);
    assert_eq!(y_clamped, 840);

    let (x_rtl, _) =
        place_submenu_rect((400, 200, 272, 300), 310, 256, 180, 2, 4, work, true);
    assert_eq!(x_rtl, 146);

    let (x_rtl_flip, _) =
        place_submenu_rect((50, 200, 272, 300), 310, 256, 180, 2, 4, work, true);
    assert_eq!(x_rtl_flip, 320);
}

#[test]
fn width_and_row_y_account_for_top_command_bar() {
    let actions: Vec<TopAction> = ["Cut", "Copy", "Rename", "Share", "Delete"]
        .iter()
        .enumerate()
        .map(|(i, lbl)| TopAction {
            id: i as u32 + 1,
            label: (*lbl).into(),
            disabled: false,
            icon: None,
            mnemonic: None,
        })
        .collect();
    let items = vec![MenuEntry::Item {
        id: 10,
        label: "Open".into(),
        shortcut: Some("Enter".into()),
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    }];
    assert_eq!(
        estimate_width(
            &actions,
            &items,
            true,
            false,
            crate::config::MenuTheme::Windows11,
            false,
            false,
            &BTreeMap::new(),
        ),
        328.0
    );
    assert_eq!(
        estimate_width(
            &actions,
            &items,
            true,
            false,
            crate::config::MenuTheme::Windows11,
            false,
            true,
            &BTreeMap::new(),
        ),
        BASE_MENU_WIDTH
    );
    let icon_only_std = MenuMetrics::STANDARD.with_quick_bar_icon_only(false, true);
    let icon_only_cmp = MenuMetrics::COMPACT.with_quick_bar_icon_only(true, true);
    assert_eq!(icon_only_std.top_bar_height, TOP_BAR_HEIGHT_ICON_ONLY);
    assert_eq!(icon_only_cmp.top_bar_height, TOP_BAR_HEIGHT_COMPACT_ICON_ONLY);
    assert_eq!(
        row_logical_y(&actions, &items, 0, icon_only_std, false),
        MENU_PAD_Y + TOP_BAR_HEIGHT_ICON_ONLY + ROW_GAP + SEP_HEIGHT + ROW_GAP
    );
    assert_eq!(
        row_logical_y(&actions, &items, 0, icon_only_cmp, false),
        MenuMetrics::COMPACT.menu_pad_y
            + TOP_BAR_HEIGHT_COMPACT_ICON_ONLY
            + MenuMetrics::COMPACT.row_gap
            + SEP_HEIGHT
            + MenuMetrics::COMPACT.row_gap
    );
    assert_eq!(
        row_logical_y(&actions, &items, 0, MenuMetrics::STANDARD, false),
        MENU_PAD_Y + TOP_BAR_HEIGHT + ROW_GAP + SEP_HEIGHT + ROW_GAP
    );
    assert_eq!(
        row_logical_y(&actions, &items, 0, MenuMetrics::COMPACT, false),
        MenuMetrics::COMPACT.menu_pad_y
            + MenuMetrics::COMPACT.top_bar_height
            + MenuMetrics::COMPACT.row_gap
            + SEP_HEIGHT
            + MenuMetrics::COMPACT.row_gap
    );
}

#[test]
fn view_submenu_uses_separate_check_gutter_and_fits_shortcuts() {
    let view_items = vec![
        MenuEntry::Item {
            id: 1,
            label: "Medium icons".into(),
            shortcut: Some("Ctrl+Shift+3".into()),
            disabled: false,
            checked: true,
            radio: true,
            icon: Some(MenuIcon::Named("square".into())),
            mnemonic: None,
        },
        MenuEntry::Item {
            id: 2,
            label: "Show desktop icons".into(),
            shortcut: None,
            disabled: false,
            checked: true,
            radio: false,
            icon: Some(MenuIcon::Named("monitor-dot".into())),
            mnemonic: None,
        },
    ];
    assert_eq!(
        panel_leading_layout(&view_items),
        LeadingLayout::CheckAndIcon
    );
    let w = estimate_width(
        &[],
        &view_items,
        false,
        false,
        crate::config::MenuTheme::Windows11,
        false,
        false,
        &BTreeMap::new(),
    );
    assert!(w >= 260.0 && w <= MAX_MENU_WIDTH, "unexpected width {w}");

    let explorer_sort_items = vec![MenuEntry::Item {
        id: 3,
        label: "Name".into(),
        shortcut: None,
        disabled: false,
        checked: true,
        radio: true,
        icon: None,
        mnemonic: None,
    }];
    assert_eq!(
        panel_leading_layout(&explorer_sort_items),
        LeadingLayout::Single
    );

    let desktop_sort_items = vec![
        MenuEntry::Item {
            id: 4,
            label: "Name".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: true,
            icon: None,
            mnemonic: None,
        },
        MenuEntry::Item {
            id: 5,
            label: "Size".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: true,
            icon: None,
            mnemonic: None,
        },
        MenuEntry::Item {
            id: 6,
            label: "Date modified".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: true,
            icon: None,
            mnemonic: None,
        },
    ];
    assert_eq!(
        panel_leading_layout(&desktop_sort_items),
        LeadingLayout::None
    );
    let sort_w = estimate_width(
        &[],
        &desktop_sort_items,
        false,
        false,
        crate::config::MenuTheme::Windows11,
        false,
        false,
        &BTreeMap::new(),
    );
    assert!(
        (MIN_SUBMENU_WIDTH..=140.0).contains(&sort_w),
        "unexpected desktop sort submenu width {sort_w}"
    );
    // Long shell labels like "Microsoft Word Document" must not clip at BASE_MENU_WIDTH.
    let long_new = vec![MenuEntry::Item {
        id: 7,
        label: "Microsoft Word Document".into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: Some(MenuIcon::Named("file".into())),
        mnemonic: None,
    }];
    let long_w = estimate_width(
        &[],
        &long_new,
        false,
        false,
        crate::config::MenuTheme::Windows11,
        false,
        false,
        &BTreeMap::new(),
    );
    assert!(long_w >= 225.0 && long_w <= MAX_MENU_WIDTH, "unexpected width {long_w}");
    // Edit mode expands submenu width to fit drag grip, icon slot, rename + hide/delete, and full label.
    let edit_w = estimate_width(
        &[],
        &desktop_sort_items,
        false,
        false,
        crate::config::MenuTheme::Windows11,
        true,
        false,
        &BTreeMap::new(),
    );
    assert!(edit_w >= 176.0, "expected edit submenu width >= 176, got {edit_w}");

    let mut renames = BTreeMap::new();
    renames.insert("name".into(), "A very long custom item name".into());
    let renamed_w = estimate_width(
        &[],
        &desktop_sort_items,
        false,
        false,
        crate::config::MenuTheme::Windows11,
        false,
        false,
        &renames,
    );
    assert!(renamed_w > sort_w, "expected renamed width {renamed_w} > {sort_w}");

    let single_submenu = vec![MenuEntry::Item {
        id: 7,
        label: "ZIP file".into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: Some(MenuIcon::Named("file-archive".into())),
        mnemonic: None,
    }];
    assert_eq!(
        estimate_height(&[], &single_submenu, 500.0, MenuMetrics::STANDARD),
        38.0
    );
    assert_eq!(
        estimate_height(&[], &single_submenu, 500.0, MenuMetrics::COMPACT),
        31.0
    );
    assert_eq!(
        estimate_height(&[], &single_submenu, 500.0, MenuMetrics::LYNX_STANDARD),
        38.0
    );
    assert_eq!(
        estimate_height(&[], &single_submenu, 500.0, MenuMetrics::LYNX_COMPACT),
        31.0
    );
    assert_eq!(
        estimate_height(
            &[],
            &single_submenu,
            500.0,
            MenuMetrics::LIQUID_GLASS_STANDARD
        ),
        38.0
    );
}

#[test]
fn lynx_menu_theme_helpers_classify_danger_and_colorref() {
    assert!(is_danger_menu_label("Delete"));
    assert!(is_danger_menu_label("Empty Recycle Bin..."));
    assert!(is_danger_menu_label("Permanently delete"));
    assert!(!is_danger_menu_label("Open"));
    assert!(!is_danger_menu_label("Rename"));

    let red = Rgba {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    assert_eq!(hsla_to_colorref(red.into()), 0x0000_00FF);
    let blue = Rgba {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    assert_eq!(hsla_to_colorref(blue.into()), 0x00FF_0000);
}

#[test]
fn hotkey_activates_unique_mnemonic_and_cycles_duplicates() {
    let items = vec![
        MenuEntry::Item {
            id: 1,
            label: "Installed apps".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        },
        MenuEntry::Item {
            id: 2,
            label: "Terminal".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('i'),
        },
        MenuEntry::Item {
            id: 3,
            label: "Task Manager".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('t'),
        },
        MenuEntry::Submenu {
            label: "Shut down or sign out".into(),
            disabled: false,
            children: vec![MenuEntry::Item {
                id: 4,
                label: "Restart".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('r'),
            }],
            icon: None,
            mnemonic: Some('u'),
        },
        MenuEntry::Item {
            id: 5,
            label: "Disabled".into(),
            shortcut: None,
            disabled: true,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('d'),
        },
        MenuEntry::Item {
            id: 6,
            label: "Extra A".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('z'),
        },
        MenuEntry::Item {
            id: 7,
            label: "Extra B".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: Some('z'),
        },
    ];

    // Pressing 'i' opens Terminal even though "Installed apps" starts with 'I'.
    assert_eq!(
        find_hotkey_action(&[], &items, None, 'i', true),
        Some(HotkeyAction::ActivateItem(2))
    );
    // Pressing 't' matches explicit mnemonic on Task Manager rather than Terminal.
    assert_eq!(
        find_hotkey_action(&[], &items, None, 't', true),
        Some(HotkeyAction::ActivateItem(3))
    );
    // Pressing 'u' opens the submenu.
    assert_eq!(
        find_hotkey_action(&[], &items, None, 'u', true),
        Some(HotkeyAction::OpenSubmenu(3))
    );
    // Disabled items are ignored.
    assert_eq!(find_hotkey_action(&[], &items, None, 'd', true), None);
    // Multiple matches cycle highlight without activating.
    assert_eq!(
        find_hotkey_action(&[], &items, None, 'z', true),
        Some(HotkeyAction::HighlightItem(5))
    );
    assert_eq!(
        find_hotkey_action(&[], &items, Some(5), 'z', true),
        Some(HotkeyAction::HighlightItem(6))
    );
    assert_eq!(
        find_hotkey_action(&[], &items, Some(6), 'z', true),
        Some(HotkeyAction::HighlightItem(5))
    );
}

#[test]
fn shortcut_matching_covers_items_and_top_actions() {
    let top_actions = vec![
        TopAction {
            id: 100,
            label: "Copy".into(),
            disabled: false,
            icon: None,
            mnemonic: Some('c'),
        },
        TopAction {
            id: 101,
            label: "Delete".into(),
            disabled: false,
            icon: None,
            mnemonic: Some('d'),
        },
    ];
    let items = vec![MenuEntry::Item {
        id: 200,
        label: "Properties".into(),
        shortcut: Some("Alt+Enter".into()),
        disabled: false,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: Some('r'),
    }];

    let ctrl_c = Keystroke::parse("ctrl-c").unwrap();
    assert_eq!(
        match_shortcut_action(&top_actions, &items, &ctrl_c, true),
        Some(100)
    );
    let del = Keystroke::parse("delete").unwrap();
    assert_eq!(
        match_shortcut_action(&top_actions, &items, &del, true),
        Some(101)
    );
    let alt_enter = Keystroke::parse("alt-enter").unwrap();
    assert_eq!(
        match_shortcut_action(&top_actions, &items, &alt_enter, true),
        Some(200)
    );
}

#[test]
fn compile_cursor_masks_encodes_outline_fill_and_transparency() {
    let (and_mask, xor_mask) = compile_cursor_masks(&[".#W."]);
    // Centered vertically at y=15, horizontally at x=14..18 (byte 1 = x 8..15, byte 2 = x 16..23).
    let row_base = 15 * 4;
    // x=14 ('.') transparent: AND=1, XOR=0
    assert_ne!(and_mask[row_base + 1] & (1 << 1), 0);
    assert_eq!(xor_mask[row_base + 1] & (1 << 1), 0);
    // x=15 ('#') black outline: AND=0, XOR=0
    assert_eq!(and_mask[row_base + 1] & 1, 0);
    assert_eq!(xor_mask[row_base + 1] & 1, 0);
    // x=16 ('W') white fill: AND=0, XOR=1
    assert_eq!(and_mask[row_base + 2] & (1 << 7), 0);
    assert_ne!(xor_mask[row_base + 2] & (1 << 7), 0);
    // Top-left pixel remains transparent.
    assert_eq!(and_mask[0], 0xFF);
    assert_eq!(xor_mask[0], 0x00);
}

#[test]
fn hidden_items_filter_top_actions_and_keep_edit_mode_accessible() {
    let raw_top = vec![
        TopAction {
            id: 1,
            label: "Copy".into(),
            disabled: false,
            icon: None,
            mnemonic: Some('c'),
        },
        TopAction {
            id: 2,
            label: "Share".into(),
            disabled: false,
            icon: None,
            mnemonic: Some('h'),
        },
    ];
    let mut profile = crate::config::MenuProfile::default();
    assert!(profile.toggle_hidden_item("share"));
    let normal = visible_top_actions(&raw_top, &profile, false);
    assert_eq!(normal.len(), 1);
    assert_eq!(normal[0].label, "Copy");
    assert_eq!(visible_top_actions(&raw_top, &profile, true).len(), 2);
    // Even with zero visible entries, edit mode remains accessible when items are hidden.
    assert!(can_open_edit_mode(&[], &[], &profile));
    assert!(can_open_edit_mode(&[], &raw_top, &crate::config::MenuProfile::default()));
}

#[test]
fn place_edit_pill_positions_outside_corner_and_flips_above_bottom_edge() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    // Below cursor (flip_y = false): centered on upper-right corner (320, 100) (+12px shadow padding).
    let (x, y, w, h) =
        place_edit_pill_rect((100, 100, 220, 300), 1.0, work, false, false, 108.0);
    assert_eq!((w, h), (132, 50));
    assert_eq!(x + w / 2, 320); // pill center X == menu right edge
    assert_eq!(y + h / 2, 100); // pill center Y == menu top edge

    // Above cursor (flip_y = true): centered on bottom-right corner (320, 400).
    let (ax, ay, _, _) =
        place_edit_pill_rect((100, 100, 220, 300), 1.0, work, false, true, 108.0);
    assert_eq!(ax + w / 2, 320);
    assert_eq!(ay + h / 2, 400);

    // RTL below cursor centers on upper-left corner (100, 100).
    let (rx, ry, _, _) =
        place_edit_pill_rect((100, 100, 220, 300), 1.0, work, true, false, 108.0);
    assert_eq!(rx + w / 2, 100);
    assert_eq!(ry + h / 2, 100);

    // Below cursor near top edge flips down to bottom-right corner (320, 304).
    let (_tx, ty, _, _) =
        place_edit_pill_rect((100, 4, 220, 300), 1.0, work, false, false, 108.0);
    assert_eq!(ty + h / 2, 304);

    // Above cursor near bottom edge flips up to top-right corner (320, 735).
    let (_fx, fy, _, _) =
        place_edit_pill_rect((100, 735, 220, 300), 1.0, work, false, true, 108.0);
    assert_eq!(fy + h / 2, 735);
}

#[test]
fn hydrate_lazy_submenus_preserves_moved_item_for_root_outside_edit_mode() {
    let mut profile = crate::config::MenuProfile::default();
    profile
        .item_moves
        .insert("downloadlist.txt".into(), String::new());

    let cached_raw = vec![MenuEntry::Submenu {
        label: "App extensions".into(),
        disabled: false,
        children: vec![MenuEntry::Submenu {
            label: "New+".into(),
            disabled: false,
            children: vec![MenuEntry::Item {
                id: 0x20001,
                label: "DownloadList.txt".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }],
            icon: None,
            mnemonic: None,
        }],
        icon: None,
        mnemonic: None,
    }];
    let mut live_raw = vec![MenuEntry::Submenu {
        label: "App extensions".into(),
        disabled: false,
        children: vec![MenuEntry::Submenu {
            label: "New+".into(),
            disabled: false,
            children: vec![crate::shell_menu::loading_placeholder()],
            icon: None,
            mnemonic: None,
        }],
        icon: None,
        mnemonic: None,
    }];
    let lazy: std::collections::HashSet<String> = ["new+".into()].into_iter().collect();

    let to_fill =
        hydrate_lazy_submenus_for_moves(&mut live_raw, &cached_raw, &lazy, &profile.item_moves);
    assert_eq!(to_fill, vec!["new+".to_string()]);

    let laid_out =
        crate::config::apply_menu_layout_for_context(live_raw, &profile, "desktop_bg", false);
    assert!(laid_out.iter().any(|e| matches!(
        e,
        MenuEntry::Item { label, .. } if label == "DownloadList.txt"
    )));
}

#[test]
fn hover_surface_id_resets_across_opens_and_stays_unique_within_open() {
    let slot_a = (3u64 << 32) | 100;
    let slot_b = (4u64 << 32) | 100;
    assert_ne!(
        hover_surface_id("menu-item-hover", 1, slot_a),
        hover_surface_id("menu-item-hover", 2, slot_a)
    );
    assert_ne!(
        hover_surface_id("menu-item-hover", 7, slot_a),
        hover_surface_id("menu-item-hover", 7, slot_b)
    );
}

#[test]
fn popup_and_edit_pill_shadows_fade_before_window_edges() {
    // Mirrors GPUI D3D11 `blurred_rounded_rect` where `s = blur_radius * sqrt(2)`.
    fn erfc(x: f32) -> f32 {
        let z = x.abs();
        let t = 1.0 / (1.0 + 0.327_591_1 * z);
        let poly = (((((1.061_405_4 * t - 1.453_152) * t) + 1.421_413_7) * t
            - 0.284_496_74)
            * t
            + 0.254_829_6)
            * t;
        let e = poly * (-z * z).exp();
        if x >= 0.0 { e } else { 2.0 - e }
    }
    fn edge_alpha(shadows: &[BoxShadow], pad_x: f32, pad_top: f32, pad_bottom: f32) -> [f32; 4] {
        let mut totals = [0.0_f32; 4];
        for s in shadows {
            let blur = f32::from(s.blur_radius);
            let ox = f32::from(s.offset.x);
            let oy = f32::from(s.offset.y);
            let dists = [pad_x + ox, pad_x - ox, pad_top + oy, pad_bottom - oy];
            for (i, d) in dists.into_iter().enumerate() {
                let falloff = if blur == 0.0 {
                    if d <= 0.0 { 1.0 } else { 0.0 }
                } else {
                    0.5 * erfc(d / (blur * std::f32::consts::SQRT_2))
                };
                totals[i] += s.color.a * falloff;
            }
        }
        totals
    }
    fn assert_unclipped(name: &str, shadows: &[BoxShadow], pad: (f32, f32, f32)) {
        let max_edge = edge_alpha(shadows, pad.0, pad.1, pad.2)
            .into_iter()
            .fold(0.0_f32, f32::max);
        assert!(
            max_edge * 255.0 < 1.0,
            "{name} shadow clips at edge: {:.2}/255",
            max_edge * 255.0
        );
    }

    for is_dark in [true, false] {
        let m3 = M3ExpressivePalette::resolve(is_dark, false, None, 100);
        assert_unclipped(
            "m3",
            &m3.shadow(),
            crate::config::MenuTheme::Material3Expressive
                .shadow_padding()
                .unwrap(),
        );
        let bento = BentoGridPalette::resolve(is_dark, false, None, 100);
        assert_unclipped(
            "bento",
            &bento.tray_shadow(),
            crate::config::MenuTheme::BentoGrid
                .shadow_padding()
                .unwrap(),
        );
        let calm = MinimalistPalette::resolve(is_dark, false, None, 100);
        assert_unclipped(
            "minimalist",
            &calm.shadow(),
            crate::config::MenuTheme::Minimalist
                .shadow_padding()
                .unwrap(),
        );
        let term = TerminalMonoPalette::resolve(is_dark, false, None, 100);
        assert_unclipped(
            "terminal",
            &term.shadow(),
            crate::config::MenuTheme::TerminalMono
                .shadow_padding()
                .unwrap(),
        );
        assert_unclipped(
            "edit_pill",
            &edit_pill_shadow(is_dark),
            (EDIT_PILL_PAD, EDIT_PILL_PAD, EDIT_PILL_PAD),
        );
    }
}
