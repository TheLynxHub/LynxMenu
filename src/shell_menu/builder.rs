use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct HoistedSlots {
    pub(crate) new_children: Option<Vec<MenuEntry>>,
    pub(crate) undo_item: Option<(u32, String, Option<char>)>,
    pub(crate) next_wallpaper_id: Option<u32>,
    pub(crate) open_with: Option<MenuEntry>,
    #[serde(default)]
    pub(crate) run_as_admin: Option<MenuEntry>,
    pub(crate) send_to: Option<MenuEntry>,
    pub(crate) compress_to: Option<MenuEntry>,
    pub(crate) open_new_tab: Option<MenuEntry>,
    pub(crate) open_new_window: Option<MenuEntry>,
    pub(crate) pin_quick_access: Option<MenuEntry>,
    pub(crate) pin_start: Option<MenuEntry>,
    pub(crate) favorites: Option<MenuEntry>,
    pub(crate) share_id: Option<u32>,
    pub(crate) terminal_icon: Option<MenuIcon>,
    #[serde(default)]
    pub(crate) drive_actions: Vec<MenuEntry>,
    pub(crate) primary_app_verbs: Vec<MenuEntry>,
    pub(crate) app_extensions: Vec<MenuEntry>,
}

/// Builds the instant Windows 11-matched menu in < 0.1 ms before `IContextMenu` finishes.
pub fn build_instant_menu(target: &ExplorerTarget, can_paste: bool) -> InstantMenuData {
    let s = crate::i18n::active_language().strings();
    match crate::shell_menu_cache::lookup_preview(target) {
        Some(preview) if preview.exact_hit => {
            let mut data =
                build_menu_with_hoisted_mode(target, can_paste, Some(&preview.hoisted), true, &[], s);
            data.cached_labels = preview.cached_labels;
            data
        }
        Some(preview) => {
            let mut data = build_menu_with_hoisted_mode(
                target,
                can_paste,
                None,
                true,
                &preview.hoisted.primary_app_verbs,
                s,
            );
            data.cached_labels = preview.cached_labels;
            data
        }
        None => build_menu_with_hoisted_mode(target, can_paste, None, true, &[], s),
    }
}

pub(crate) fn build_menu_with_hoisted(
    target: &ExplorerTarget,
    can_paste: bool,
    hoisted: Option<&HoistedSlots>,
) -> InstantMenuData {
    build_menu_with_hoisted_mode(
        target,
        can_paste,
        hoisted,
        false,
        &[],
        crate::i18n::active_language().strings(),
    )
}

pub(super) fn build_menu_with_hoisted_mode(
    target: &ExplorerTarget,
    can_paste: bool,
    hoisted: Option<&HoistedSlots>,
    is_cached_preview: bool,
    fallback_primary_verbs: &[MenuEntry],
    s: &'static crate::i18n::Strings,
) -> InstantMenuData {
    let app_ext_children = match hoisted {
        None => vec![loading_placeholder()],
        Some(h) => h.app_extensions.clone(),
    };
    let show_app_extensions = hoisted.is_none() || !app_ext_children.is_empty();
    let app_extensions = MenuEntry::Submenu {
        label: s.menu_app_extensions.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("blocks".into())),
        mnemonic: Some('x'),
        children: app_ext_children,
    };
    let show_more_options = item(
        CMD_SHOW_MORE_OPTIONS,
        s.menu_show_more_options,
        None,
        false,
        "square-arrow-out-up-right",
    );

    if target.selected.is_empty() {
        let mut top_actions = Vec::new();
        if can_paste {
            top_actions.push(top_action(CMD_PASTE, s.menu_paste, false, "clipboard-paste"));
        }

        // Prefer Explorer's native IContextMenu "New" submenu once hydrated so creating a folder
        // or file happens immediately with native placement and inline rename (plus PowerToys New+);
        // show the cached ShellNew list instantly at t = 0 ms so hovering "New" never blocks.
        let util_opts = QuickUtilOptions::from_bits(EXTRA_QUICK_UTILS.load(Ordering::Acquire));
        let mut new_children = match hoisted.and_then(|h| h.new_children.as_ref()) {
            Some(children)
                if !children.is_empty()
                    && !matches!(children.as_slice(), [MenuEntry::Item { id: 0, disabled: true, .. }]) =>
            {
                children.clone()
            }
            _ => {
                let direct_new = crate::shell_new::cached_or_refresh();
                crate::shell_new::build_submenu_children(&direct_new)
            }
        };
        if util_opts.enabled && util_opts.new_templates {
            let direct_new = crate::shell_new::cached_or_refresh();
            append_quick_new_templates(&mut new_children, &direct_new.types);
        }

        let undo_entry = match hoisted.and_then(|h| h.undo_item.as_ref()) {
            Some((id, lbl, mnemonic)) => MenuEntry::Item {
                id: *id,
                label: lbl.clone(),
                shortcut: Some("Ctrl+Z".into()),
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("undo-2".into())),
                mnemonic: resolve_slot_mnemonic(lbl, *mnemonic, 'u'),
            },
            None => with_mnemonic(
                item(CMD_UNDO, s.menu_undo, Some("Ctrl+Z"), false, "undo-2"),
                'u',
            ),
        };

        let mut entries = vec![
            build_view_submenu(target, s),
            build_sort_submenu(target, s),
            with_mnemonic(item(CMD_REFRESH, s.menu_refresh, None, false, "refresh-cw"), 'e'),
            MenuEntry::Separator,
        ];
        append_quick_select_bg_entries(
            &mut entries,
            target.is_desktop,
            QuickSelectOptions::from_bits(EXTRA_QUICK_SELECT.load(Ordering::Acquire)),
        );

        if target.is_desktop
            && (target.view.has_slideshow || hoisted.and_then(|h| h.next_wallpaper_id).is_some())
        {
            let next_id = hoisted
                .and_then(|h| h.next_wallpaper_id)
                .unwrap_or(CMD_NEXT_WALLPAPER);
            entries.push(with_mnemonic(
                item(next_id, s.menu_next_background, None, false, "image-play"),
                'n',
            ));
        }

        entries.extend([
            undo_entry,
            MenuEntry::Submenu {
                label: s.menu_new.into(),
                disabled: false,
                icon: Some(MenuIcon::Named("circle-plus".into())),
                mnemonic: Some('w'),
                children: new_children,
            },
        ]);
        if let Some(go_to) = crate::shell_go_to::build_submenu(
            false,
            target.is_desktop,
            false,
            (!target.is_desktop).then_some(target.folder.as_path()),
        ) {
            entries.push(go_to);
        }
        if EXTRA_COPY_RELATIVE_PATH.load(Ordering::Acquire)
            && let Some(rel) =
                build_copy_relative_submenu_inner(target, active_copy_path_default(), true)
        {
            entries.push(rel);
        }
        if !target.is_desktop && target.folder.parent().is_some() {
            append_folder_size_entries(&mut entries, None);
        }
        entries.push(MenuEntry::Separator);

        if target.is_desktop {
            entries.extend([
                with_mnemonic(
                    item(
                        CMD_DISPLAY_SETTINGS,
                        s.menu_display_settings,
                        None,
                        false,
                        "monitor-cog",
                    ),
                    'd',
                ),
                with_mnemonic(
                    item(CMD_PERSONALIZE, s.menu_personalize, None, false, "paintbrush"),
                    'p',
                ),
            ]);
        } else {
            if util_opts.enabled && util_opts.folder_options {
                entries.push(item(
                    CMD_FOLDER_OPTIONS,
                    s.menu_util_folder_options,
                    None,
                    false,
                    "settings",
                ));
                entries.push(item(
                    CMD_CUSTOMIZE_FOLDER,
                    s.menu_util_customize_folder,
                    None,
                    false,
                    "sliders-horizontal",
                ));
            }
            entries.push(with_mnemonic(
                item(
                    CMD_PROPERTIES,
                    s.menu_properties,
                    Some("Alt+Enter"),
                    false,
                    "wrench",
                ),
                'r',
            ));
        }

        entries.push(MenuEntry::Separator);
        entries.push(with_mnemonic(
            item_with_icon(
                CMD_OPEN_TERMINAL,
                s.menu_open_terminal,
                None,
                false,
                terminal_icon(hoisted.and_then(|h| h.terminal_icon.clone())),
            ),
            't',
        ));
        if show_app_extensions {
            entries.push(app_extensions);
        }
        entries.push(show_more_options);

        return InstantMenuData {
            top_actions,
            items: tidy_entries(entries),
            cached_labels: Vec::new(),
        };
    }

    let single = target.selected.len() == 1;
    let single_dir = single && target.selected[0].is_dir();
    let single_drive = single_dir && target.selected[0].parent().is_none();

    // Windows 11 top command bar: drives expose Copy | Rename; files/folders expose Cut | Copy | Rename | Share | Delete.
    let mut top_actions = if single_drive {
        vec![
            top_action(CMD_COPY, s.menu_copy, false, "copy"),
            top_action(CMD_RENAME, s.menu_rename, false, "text-cursor-input"),
        ]
    } else {
        let mut actions = vec![
            top_action(CMD_CUT, s.menu_cut, false, "scissors"),
            top_action(CMD_COPY, s.menu_copy, false, "copy"),
        ];
        if single {
            actions.push(top_action(CMD_RENAME, s.menu_rename, false, "text-cursor-input"));
        }
        if !single_dir {
            match hoisted {
                None => actions.push(top_action(CMD_SHARE, s.menu_share, false, "share")),
                Some(h) => {
                    if let Some(share_id) = h.share_id {
                        actions.push(top_action(share_id, s.menu_share, false, "share"));
                    }
                }
            }
        }
        actions.push(top_action(CMD_DELETE, s.menu_delete, false, "trash"));
        actions
    };
    let _ = &mut top_actions;

    let open_icon = target.view.open_icon.clone().or_else(|| {
        Some(MenuIcon::Named(
            if single_dir {
                "folder-open"
            } else {
                "external-link"
            }
            .into(),
        ))
    });

    let mut entries = vec![with_mnemonic(
        item_with_icon(CMD_OPEN, s.menu_open, Some("Enter"), false, open_icon),
        'o',
    )];

    if single_dir {
        match hoisted {
            None => {
                entries.push(with_mnemonic(
                    item(
                        CMD_OPEN_NEW_TAB,
                        s.menu_open_new_tab,
                        None,
                        false,
                        "square-arrow-out-up-right",
                    ),
                    't',
                ));
                entries.push(with_mnemonic(
                    item(
                        CMD_OPEN_NEW_WINDOW,
                        s.menu_open_new_window,
                        None,
                        false,
                        "external-link",
                    ),
                    'w',
                ));
            }
            Some(h) => {
                if let Some(tab) = &h.open_new_tab {
                    entries.push(tab.clone());
                } else {
                    entries.push(with_mnemonic(
                        item(
                            CMD_OPEN_NEW_TAB,
                            s.menu_open_new_tab,
                            None,
                            false,
                            "square-arrow-out-up-right",
                        ),
                        't',
                    ));
                }
                if let Some(win) = &h.open_new_window {
                    entries.push(win.clone());
                } else {
                    entries.push(with_mnemonic(
                        item(
                            CMD_OPEN_NEW_WINDOW,
                            s.menu_open_new_window,
                            None,
                            false,
                            "external-link",
                        ),
                        'w',
                    ));
                }
            }
        }
    } else if single {
        match hoisted {
            None if should_show_instant_exe_verbs(&target.selected[0]) => {
                entries.push(with_mnemonic(
                    item(
                        CMD_RUN_AS_ADMIN,
                        s.menu_run_as_admin,
                        None,
                        false,
                        "run-as-admin",
                    ),
                    'a',
                ));
            }
            None if should_show_instant_open_with(&target.selected[0]) => {
                entries.push(MenuEntry::Submenu {
                    label: s.menu_open_with.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("app-window".into())),
                    mnemonic: Some('h'),
                    children: vec![loading_placeholder()],
                });
            }
            None => {}
            Some(h) => {
                if let Some(ra) = &h.run_as_admin {
                    entries.push(ra.clone());
                } else if is_cached_preview && should_show_instant_exe_verbs(&target.selected[0]) {
                    entries.push(with_mnemonic(
                        item(
                            CMD_RUN_AS_ADMIN,
                            s.menu_run_as_admin,
                            None,
                            false,
                            "run-as-admin",
                        ),
                        'a',
                    ));
                }
                if let Some(ow) = &h.open_with {
                    entries.push(ow.clone());
                }
            }
        }
    }

    let copy_as_path_entry = if EXTRA_COPY_PATH_SUBMENU.load(Ordering::Acquire) {
        build_copy_path_submenu_inner(
            target,
            active_copy_path_default(),
            EXTRA_COPY_PATH_DEV_FORMATS.load(Ordering::Acquire),
        )
    } else {
        with_mnemonic(
            item(
                CMD_COPY_PATH,
                s.menu_copy_as_path,
                Some("Ctrl+Shift+C"),
                false,
                "link",
            ),
            'p',
        )
    };
    let mut copy_as_path_placed = false;

    if !single_drive {
        let direct_send_to = crate::shell_send_to::cached_targets_only()
            .filter(|list| !list.is_empty())
            .map(|list| crate::shell_send_to::build_submenu(&list));

        if let Some((send_to_entry, _, _)) = &direct_send_to {
            entries.push(send_to_entry.clone());
        } else {
            match hoisted {
                None => entries.push(MenuEntry::Submenu {
                    label: s.menu_send_to.into(),
                    disabled: false,
                    icon: Some(MenuIcon::Named("forward".into())),
                    mnemonic: Some('n'),
                    children: vec![loading_placeholder()],
                }),
                Some(h) => {
                    if let Some(st) = &h.send_to {
                        entries.push(st.clone());
                    }
                }
            }
        }

        // Windows 11 places "Copy as path" between "Send to" and "Compress to".
        entries.push(copy_as_path_entry.clone());
        copy_as_path_placed = true;

        match hoisted {
            None => {
                if let Some((_, _, Some(zip_id))) = &direct_send_to {
                    entries.push(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![with_mnemonic(
                            item(*zip_id, s.menu_zip_file, None, false, "file-archive"),
                            'z',
                        )],
                    });
                } else {
                    entries.push(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![loading_placeholder()],
                    });
                }
            }
            Some(h) => {
                if let Some(comp) = &h.compress_to {
                    entries.push(comp.clone());
                } else if let Some((_, _, Some(zip_id))) = &direct_send_to {
                    entries.push(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![with_mnemonic(
                            item(*zip_id, s.menu_zip_file, None, false, "file-archive"),
                            'z',
                        )],
                    });
                }
            }
        }
    }

    if single_dir {
        match hoisted {
            None => {
                entries.push(with_mnemonic(
                    item(
                        CMD_PIN_QUICK_ACCESS,
                        s.menu_pin_quick_access,
                        None,
                        false,
                        "pin",
                    ),
                    'q',
                ));
                entries.push(with_mnemonic(
                    item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                    's',
                ));
            }
            Some(h) => {
                if let Some(qa) = &h.pin_quick_access {
                    entries.push(qa.clone());
                } else if is_cached_preview {
                    entries.push(with_mnemonic(
                        item(
                            CMD_PIN_QUICK_ACCESS,
                            s.menu_pin_quick_access,
                            None,
                            false,
                            "pin",
                        ),
                        'q',
                    ));
                }
                if let Some(start) = &h.pin_start {
                    entries.push(start.clone());
                } else if is_cached_preview {
                    entries.push(with_mnemonic(
                        item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                        's',
                    ));
                }
            }
        }
    } else if single {
        match hoisted {
            None => {
                if should_show_instant_exe_verbs(&target.selected[0]) {
                    entries.push(with_mnemonic(
                        item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                        's',
                    ));
                }
                entries.push(with_mnemonic(
                    item(CMD_FAVORITES, s.menu_add_favorites, None, false, "star"),
                    'f',
                ));
            }
            Some(h) => {
                if let Some(start) = &h.pin_start {
                    entries.push(start.clone());
                } else if is_cached_preview && should_show_instant_exe_verbs(&target.selected[0]) {
                    entries.push(with_mnemonic(
                        item(CMD_PIN_START, s.menu_pin_start, None, false, "pin"),
                        's',
                    ));
                }
                if let Some(fav) = &h.favorites {
                    entries.push(fav.clone());
                } else if is_cached_preview {
                    entries.push(with_mnemonic(
                        item(CMD_FAVORITES, s.menu_add_favorites, None, false, "star"),
                        'f',
                    ));
                }
            }
        }
    }

    if single_drive && let Some(h) = hoisted {
        entries.extend(h.drive_actions.iter().cloned());
    }

    if !copy_as_path_placed {
        entries.push(copy_as_path_entry);
    }

    if !single_drive {
        if EXTRA_COPY_RELATIVE_PATH.load(Ordering::Acquire)
            && let Some(rel) =
                build_copy_relative_submenu_inner(target, active_copy_path_default(), true)
        {
            entries.push(rel);
        }
        if EXTRA_COPY_FILE_HASH.load(Ordering::Acquire)
            && let Some(hash_menu) = build_copy_hash_submenu(&target.selected)
        {
            entries.push(hash_menu);
        }
        if EXTRA_COPY_FILE_CONTENTS.load(Ordering::Acquire)
            && single
            && !single_dir
            && let Some(contents_entry) = build_copy_file_contents_entry(&target.selected)
        {
            entries.push(contents_entry);
        }
        let sel_opts = QuickSelectOptions::from_bits(EXTRA_QUICK_SELECT.load(Ordering::Acquire));
        append_quick_select_item_entries(
            &mut entries,
            single.then_some((target.selected[0].as_path(), single_dir)),
            target.is_desktop,
            sel_opts,
        );
        let attr_opts = FileAttrOptions::from_bits(EXTRA_FILE_ATTRS.load(Ordering::Acquire));
        append_file_attrs_submenu(&mut entries, &target.selected, attr_opts);
        append_folder_size_entries(&mut entries, Some(&target.selected));
        let util_opts = QuickUtilOptions::from_bits(EXTRA_QUICK_UTILS.load(Ordering::Acquire));
        append_quick_util_item_entries(&mut entries, &target.selected, util_opts);
        if single && let Some(pin_entry) = crate::shell_go_to::build_pin_action_entry(&target.selected[0]) {
            entries.push(pin_entry);
        }
        if let Some(go_to) =
            crate::shell_go_to::build_submenu(false, target.is_desktop, true, Some(&target.folder))
        {
            entries.push(go_to);
        }
    }

    entries.push(with_mnemonic(
        item(
            CMD_PROPERTIES,
            s.menu_properties,
            Some("Alt+Enter"),
            false,
            "wrench",
        ),
        'r',
    ));
    entries.push(MenuEntry::Separator);

    if single_dir {
        entries.push(with_mnemonic(
            item_with_icon(
                CMD_OPEN_TERMINAL,
                s.menu_open_terminal,
                None,
                false,
                terminal_icon(hoisted.and_then(|h| h.terminal_icon.clone())),
            ),
            't',
        ));
    } else if let Some(h) = hoisted {
        entries.extend(h.primary_app_verbs.iter().cloned());
    } else if !fallback_primary_verbs.is_empty() {
        entries.extend(fallback_primary_verbs.iter().cloned());
    }

    if show_app_extensions {
        entries.push(app_extensions);
    }
    entries.push(show_more_options);

    InstantMenuData {
        top_actions,
        items: tidy_entries(entries),
        cached_labels: Vec::new(),
    }
}

pub(super) fn recycle_bin_has_items() -> bool {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &raw mut info) }.is_ok() && info.i64NumItems > 0
}

/// Reorganizes a flat Win32 shell `HMENU` (e.g. File Open / Save As `SHELLDLL_DefView`) into
/// the Windows 11 layout (top command bar, primary actions, `App extensions ›`, `Show more options`),
/// keeping the original Win32 command IDs intact and returning `Some(classic_items)` for 0 ms swap.
pub fn organize_classic_shell_menu(req: MenuRequest) -> (MenuRequest, Option<Vec<MenuEntry>>) {
    let classic_items = req.items.clone();
    let has_shell_anchor = req.items.iter().any(|entry| match entry {
        MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => matches!(
            normalize_label(label).as_str(),
            "cut" | "copy" | "paste" | "rename" | "delete" | "select" | "open" | "view"
                | "sort by" | "properties"
        ),
        MenuEntry::Separator | MenuEntry::Header { .. } => false,
    });
    if !has_shell_anchor || req.items.len() < 6 {
        return (req, None);
    }

    // [Cut, Copy, Paste, Rename, Share, Delete]
    let mut top_slots: [Option<TopAction>; 6] = std::array::from_fn(|_| None);
    let mut has_recycle_empty = false;
    let mut has_restore = false;
    let mut has_open = false;
    let mut has_bg_verb = false;
    for entry in &req.items {
        let (MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. }) = entry else {
            continue;
        };
        match normalize_label(label).as_str() {
            "empty recycle bin" => has_recycle_empty = true,
            "restore" => has_restore = true,
            "open" | "select" => has_open = true,
            "view" | "sort by" | "group by" | "refresh" => has_bg_verb = true,
            _ => {}
        }
    }
    let is_recycle_item = has_restore && !has_open && !has_bg_verb;
    let is_recycle_bin = has_recycle_empty || is_recycle_item;
    let mut primary_top = Vec::new();
    let mut primary_view = Vec::new();
    let mut primary_misc = Vec::new();
    let mut primary_app_verbs = Vec::new();
    let mut app_extensions = Vec::new();
    let mut copy_as_path_entry: Option<MenuEntry> = None;
    let mut compress_to = None;
    let mut has_compress_to = false;
    let mut seen_primary: HashSet<String> = HashSet::new();
    let mut seen_ext: HashSet<String> = HashSet::new();
    let mut hid_classic = false;

    let s = crate::i18n::active_language().strings();
    for mut entry in req.items {
        if matches!(entry, MenuEntry::Separator) {
            app_extensions.push(MenuEntry::Separator);
            continue;
        }
        let label = match &entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => label.as_str(),
            MenuEntry::Separator | MenuEntry::Header { .. } => continue,
        };
        let norm = normalize_label(label);

        if let MenuEntry::Item { id, disabled, .. } = &entry {
            let slot = match norm.as_str() {
                "cut" => Some((0, s.menu_cut, "scissors")),
                "copy" => Some((1, s.menu_copy, "copy")),
                "paste" => Some((2, s.menu_paste, "clipboard-paste")),
                "rename" => Some((3, s.menu_rename, "text-cursor-input")),
                "share" => Some((4, s.menu_share, "share")),
                "delete" => Some((5, s.menu_delete, "trash")),
                _ => None,
            };
            if let Some((idx, title, icon_name)) = slot {
                if top_slots[idx].is_none() {
                    top_slots[idx] = Some(top_action(*id, title, *disabled, icon_name));
                }
                continue;
            }
        }

        if (is_recycle_item && norm == "restore")
            || matches!(
                norm.as_str(),
                "select"
                    | "open"
                    | "open in new tab"
                    | "open in new window"
                    | "run as administrator"
                    | "edit"
                    | "empty recycle bin"
                    | "open with"
                    | "send to"
                    | "compress to"
            )
        {
            if seen_primary.insert(norm.clone()) {
                if let MenuEntry::Item {
                    icon,
                    shortcut,
                    disabled,
                    ..
                } = &mut entry
                {
                    if norm == "run as administrator" {
                        *icon = Some(MenuIcon::Named("run-as-admin".into()));
                    } else if is_recycle_item && norm == "restore" && icon.is_none() {
                        *icon = Some(MenuIcon::Named("restore-item".into()));
                    } else if norm == "open" {
                        if has_recycle_empty && icon.is_none() {
                            *icon = Some(MenuIcon::Named("folder-open".into()));
                        }
                        if shortcut.is_none() {
                            *shortcut = Some("Enter".into());
                        }
                    } else if norm == "empty recycle bin"
                        && *disabled
                        && recycle_bin_has_items()
                    {
                        // Guard against stale MFS_DISABLED from Explorer's classic handler when items exist.
                        *disabled = false;
                    }
                }
                if norm == "compress to" {
                    has_compress_to = true;
                } else if norm == "send to"
                    && compress_to.is_none()
                    && let Some(zip_id) = find_zip_item_in_send_to(&entry)
                {
                    compress_to = Some(MenuEntry::Submenu {
                        label: s.menu_compress_to.into(),
                        disabled: false,
                        icon: Some(MenuIcon::Named("folder-archive".into())),
                        mnemonic: Some('c'),
                        children: vec![with_mnemonic(
                            item(zip_id, s.menu_zip_file, None, false, "file-archive"),
                            'z',
                        )],
                    });
                }
                primary_top.push(entry);
            }
            continue;
        }

        if matches!(
            norm.as_str(),
            "view"
                | "sort by"
                | "group by"
                | "refresh"
                | "undo"
                | "new"
                | "display settings"
                | "personalize"
        ) || crate::mui::is_undo_label(label)
        {
            let dedup_key = if crate::mui::is_undo_label(label) {
                "undo".to_owned()
            } else {
                norm
            };
            if seen_primary.insert(dedup_key) {
                primary_view.push(entry);
            }
            continue;
        }

        if matches!(
            norm.as_str(),
            "copy as path"
                | "copy folder path"
                | "pin to quick access"
                | "unpin from quick access"
                | "pin to start"
                | "unpin from start"
                | "add to favorites"
                | "remove from favorites"
                | "format"
                | "eject"
                | "disconnect"
                | "map network drive"
                | "disconnect network drive"
                | "open in terminal"
                | "properties"
        ) {
            if seen_primary.insert(norm.clone()) {
                if norm == "copy as path"
                    && let MenuEntry::Item { shortcut, .. } = &mut entry
                    && shortcut.is_none()
                {
                    *shortcut = Some("Ctrl+Shift+C".into());
                } else if norm == "properties"
                    && let MenuEntry::Item { shortcut, .. } = &mut entry
                    && shortcut.is_none()
                {
                    *shortcut = Some("Alt+Enter".into());
                }
                if norm == "copy as path" {
                    copy_as_path_entry = Some(entry);
                } else {
                    primary_misc.push(entry);
                }
            }
            continue;
        }

        if is_builtin_or_classic_label(&norm) {
            hid_classic = true;
            continue;
        }

        if seen_ext.insert(norm.clone()) {
            if primary_app_verbs.is_empty()
                && norm.starts_with("edit with ")
                && matches!(entry, MenuEntry::Item { .. })
            {
                primary_app_verbs.push(entry);
            } else {
                app_extensions.push(entry);
            }
        }
    }

    if let Some(copy_path) = copy_as_path_entry {
        if let Some(idx) = primary_top.iter().position(|e| {
            matches!(e, MenuEntry::Submenu { label, .. } if normalize_label(label) == "send to")
        }) {
            primary_top.insert(idx + 1, copy_path);
        } else {
            primary_misc.insert(0, copy_path);
        }
    }
    if !has_compress_to && let Some(comp) = compress_to {
        if let Some(idx) = primary_top.iter().position(|e| {
            matches!(e, MenuEntry::Item { label, .. } if normalize_label(label) == "copy as path")
        }) {
            primary_top.insert(idx + 1, comp);
        } else {
            primary_top.push(comp);
        }
    }
    // Keep "Pin to Start" above "Add to Favorites" matching Windows 11.
    if let (Some(pin_idx), Some(fav_idx)) = (
        primary_misc.iter().position(|e| matches!(e, MenuEntry::Item { label, .. } if matches!(normalize_label(label).as_str(), "pin to start" | "unpin from start"))),
        primary_misc.iter().position(|e| matches!(e, MenuEntry::Item { label, .. } if matches!(normalize_label(label).as_str(), "add to favorites" | "remove from favorites"))),
    ) && pin_idx > fav_idx
    {
        let pin = primary_misc.remove(pin_idx);
        primary_misc.insert(fav_idx, pin);
    }

    // Drop a lone disabled Paste button on empty folder backgrounds when clipboard has no files.
    let mut top_actions: Vec<TopAction> = top_slots.into_iter().flatten().collect();
    if top_actions.len() == 1
        && normalize_label(&top_actions[0].label) == "paste"
        && top_actions[0].disabled
    {
        top_actions.clear();
    }

    let app_extensions = tidy_entries(app_extensions);
    let has_app_ext = !app_extensions.is_empty();
    let mut items = Vec::new();
    let _ = is_recycle_bin;
    if !primary_top.is_empty() {
        items.extend(primary_top);
        if !primary_view.is_empty() {
            items.push(MenuEntry::Separator);
        }
    }
    if !primary_view.is_empty() {
        items.extend(primary_view);
        if has_bg_verb
            && let Some(go_to) = crate::shell_go_to::build_submenu(false, false, false, None)
        {
            items.push(go_to);
        }
        items.push(MenuEntry::Separator);
    }
    if !primary_misc.is_empty() {
        items.extend(primary_misc);
        items.push(MenuEntry::Separator);
    }
    items.extend(primary_app_verbs);
    if has_app_ext {
        items.push(MenuEntry::Submenu {
            label: s.menu_app_extensions.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("blocks".into())),
            mnemonic: Some('x'),
            children: app_extensions,
        });
    }
    let has_show_more = has_app_ext || hid_classic || !top_actions.is_empty();
    if has_show_more {
        items.push(item(
            CMD_SHOW_MORE_OPTIONS,
            s.menu_show_more_options,
            None,
            false,
            "square-arrow-out-up-right",
        ));
    }

    (
        MenuRequest {
            x: req.x,
            y: req.y,
            top_actions,
            items: tidy_entries(items),
            is_shell_menu: req.is_shell_menu,
            tpm_align: req.tpm_align,
            preserve_focus: req.preserve_focus,
            owner_hwnd: req.owner_hwnd,
        },
        has_show_more.then_some(classic_items),
    )
}

