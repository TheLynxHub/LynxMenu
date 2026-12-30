use super::*;

pub(crate) struct ExtSession {
    pub(crate) seq: u64,
    pub(super) cm: IContextMenu,
    pub(super) hmenu: HMENU,
    pub(super) top_hwnd: HWND,
    pub(super) directory: PathBuf,
}

impl Drop for ExtSession {
    fn drop(&mut self) {
        if let Ok(with_site) = self.cm.cast::<IObjectWithSite>() {
            let _ = unsafe { with_site.SetSite(None) };
        }
        if !self.hmenu.is_invalid() {
            let _ = unsafe { DestroyMenu(self.hmenu) };
        }
    }
}

pub(crate) struct TaggedEntry {
    pub(super) entry: MenuEntry,
    pub(super) verb: Option<String>,
}

unsafe extern "system" fn ext_owner_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub(crate) fn create_ext_owner_window() -> HWND {
    let class = w!("LynxMenuExtMenuOwner");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(ext_owner_wndproc),
        lpszClassName: class,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&raw const wc);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
        .unwrap_or(HWND::default())
    }
}

pub(crate) fn pump_sta_messages() {
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }
}

pub(crate) fn build_classic_entries(
    target: &ExplorerTarget,
    can_paste: bool,
    tagged: &[TaggedEntry],
) -> Vec<MenuEntry> {
    let mut out = Vec::with_capacity(tagged.len() + 10);
    let is_bg = target.selected.is_empty();

    let has_tagged = |verb_match: &str, label_match: &str| {
        tagged.iter().any(|t| {
            t.verb.as_deref() == Some(verb_match)
                || match &t.entry {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        let norm = normalize_label(label);
                        norm == label_match
                            || (label_match == "undo" && crate::mui::is_undo_label(label))
                    }
                    MenuEntry::Separator | MenuEntry::Header { .. } => false,
                }
        })
    };

    let s = crate::i18n::active_language().strings();
    if is_bg {
        if !has_tagged("view", "view") {
            out.push(build_view_submenu(target, s));
            out.push(build_sort_submenu(target, s));
            out.push(item(CMD_REFRESH, s.menu_refresh, None, false, "refresh-cw"));
            out.push(MenuEntry::Separator);
        }
        if !has_tagged("paste", "paste") {
            out.push(item(
                CMD_PASTE,
                s.menu_paste,
                None,
                !can_paste,
                "clipboard-paste",
            ));
        }
        if !has_tagged("undo", "undo") {
            out.push(item(CMD_UNDO, s.menu_undo, Some("Ctrl+Z"), false, "undo-2"));
        }
    }

    let mut need_next_bg = is_bg
        && target.is_desktop
        && target.view.has_slideshow
        && !has_tagged("nextbackground", "next desktop background");

    let mut seen_labels: HashSet<String> = HashSet::new();
    for entry in &out {
        if let MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } = entry {
            let norm = normalize_label(label);
            if !norm.is_empty() {
                seen_labels.insert(norm);
            }
        }
    }

    for t in tagged {
        let norm = match &t.entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                normalize_label(label)
            }
            MenuEntry::Separator | MenuEntry::Header { .. } => String::new(),
        };
        if is_bg && target.is_desktop {
            let verb = t.verb.as_deref().unwrap_or("");
            // Desktop binds the filesystem Desktop folder; drop folder-only items Windows omits on Desktop.
            if norm == "give access to" || verb == "properties" || norm == "properties" {
                continue;
            }
            if need_next_bg && (verb == "new" || norm == "new") {
                while matches!(out.last(), Some(MenuEntry::Separator)) {
                    out.pop();
                }
                out.push(item(
                    CMD_NEXT_WALLPAPER,
                    s.menu_next_background,
                    None,
                    false,
                    "image-play",
                ));
                out.push(MenuEntry::Separator);
                need_next_bg = false;
            }
        }
        // Windows 11 surfaces both legacy COM and modern MSIX verbs for apps like PowerToys;
        // keep only the first occurrence per normalized label in Show more options.
        if !norm.is_empty() && !seen_labels.insert(norm) {
            continue;
        }
        out.push(t.entry.clone());
    }

    if is_bg && target.is_desktop {
            if need_next_bg {
                out.push(item(
                    CMD_NEXT_WALLPAPER,
                    s.menu_next_background,
                    None,
                    false,
                    "image-play",
                ));
            }
        let need_display = !has_tagged("display", "display settings");
        let need_personalize = !has_tagged("personalize", "personalize");
        if need_display || need_personalize {
            out.push(MenuEntry::Separator);
            if need_display {
                out.push(item(
                    CMD_DISPLAY_SETTINGS,
                    s.menu_display_settings,
                    None,
                    false,
                    "monitor-cog",
                ));
            }
            if need_personalize {
                out.push(item(
                    CMD_PERSONALIZE,
                    s.menu_personalize,
                    None,
                    false,
                    "paintbrush",
                ));
            }
        }
    }

    tidy_entries(out)
}

pub(crate) fn normalize_label(label: &str) -> String {
    if let Some(canon) = crate::mui::canonical_key(label) {
        return canon.to_owned();
    }
    if let Some(canon) = crate::i18n::canonical_menu_key(label) {
        return canon.to_owned();
    }
    label
        .trim()
        .to_lowercase()
        .trim_end_matches("...")
        .trim_end_matches('…')
        .trim()
        .to_owned()
}

pub(super) fn is_builtin_or_classic_verb(verb: &str) -> bool {
    matches!(
        verb,
        "open"
            | "opennewtab"
            | "opennewwindow"
            | "opennewprocess"
            | "openas"
            | "runas"
            | "sendto"
            | "cut"
            | "copy"
            | "paste"
            | "pastelink"
            | "copyaspath"
            | "link"
            | "delete"
            | "rename"
            | "properties"
            | "pintohome"
            | "unpinfromhome"
            | "pintostartscreen"
            | "unpinfromstartscreen"
            | "pintofavorites"
            | "unpinfromfavorites"
            | "share"
            | "modernshare"
            | "windowsterminal"
            | "refresh"
            | "undo"
            | "new"
            | "display"
            | "personalize"
            | "nextbackground"
            | "prevver"
            | "includelibrary"
            | "print"
            | "printto"
            | "preview"
            | "explore"
            | "find"
            | "windows.open"
            | "windows.openinnewtab"
            | "windows.opennewwindow"
            | "windows.openwith"
            | "windows.sendto"
            | "windows.cut"
            | "windows.copy"
            | "windows.paste"
            | "windows.copyaspath"
            | "windows.delete"
            | "windows.rename"
            | "windows.properties"
            | "windows.pintohome"
            | "windows.pintostartscreen"
            | "windows.modernshare"
            | "windows.share"
            | "windows.compress"
            | "windows.new"
    )
}

pub(super) fn is_builtin_or_classic_label(norm: &str) -> bool {
    if crate::mui::is_undo_label(norm) {
        return true;
    }
    matches!(
        norm,
        "open"
            | "open in new tab"
            | "open in new window"
            | "open in new process"
            | "open with"
            | "run as administrator"
            | "send to"
            | "cut"
            | "copy"
            | "paste"
            | "paste shortcut"
            | "copy as path"
            | "copy folder path"
            | "create shortcut"
            | "delete"
            | "rename"
            | "properties"
            | "pin to quick access"
            | "unpin from quick access"
            | "pin to start"
            | "unpin from start"
            | "add to favorites"
            | "remove from favorites"
            | "share"
            | "compress to"
            | "open in terminal"
            | "refresh"
            | "new"
            | "view"
            | "sort by"
            | "group by"
            | "display settings"
            | "personalize"
            | "next desktop background"
            | "give access to"
            | "restore previous versions"
            | "include in library"
            | "customize this folder"
            | "show more options"
            | "manage extensions"
            | "print"
            | "copy to folder"
            | "move to folder"
    )
}

/// Keeps the instant menu's mnemonic on hydrated built-in slots whenever the label contains it,
/// avoiding hotkey underline jumps after `IContextMenu` finishes while preserving localized Win32 mnemonics.
pub(super) fn resolve_slot_mnemonic(label: &str, existing: Option<char>, preferred: char) -> Option<char> {
    if label.chars().any(|c| c.eq_ignore_ascii_case(&preferred)) {
        Some(preferred)
    } else {
        existing
    }
}

pub(super) fn with_slot_defaults(
    entry: MenuEntry,
    fallback_icon: &str,
    preferred_mnemonic: char,
) -> MenuEntry {
    match entry {
        MenuEntry::Item {
            id,
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
        } => {
            let mnemonic = resolve_slot_mnemonic(&label, mnemonic, preferred_mnemonic);
            MenuEntry::Item {
                id,
                label,
                shortcut,
                disabled,
                checked,
                radio,
                icon: icon.or_else(|| Some(MenuIcon::Named(fallback_icon.into()))),
                mnemonic,
            }
        }
        MenuEntry::Submenu {
            label,
            disabled,
            children,
            icon,
            mnemonic,
        } => {
            let mnemonic = resolve_slot_mnemonic(&label, mnemonic, preferred_mnemonic);
            MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon: icon.or_else(|| Some(MenuIcon::Named(fallback_icon.into()))),
                mnemonic,
            }
        }
        MenuEntry::Separator => MenuEntry::Separator,
        header @ MenuEntry::Header { .. } => header,
    }
}

pub(super) fn find_zip_item_in_send_to(entry: &MenuEntry) -> Option<u32> {
    let MenuEntry::Submenu { children, .. } = entry else {
        return None;
    };
    for child in children {
        if let MenuEntry::Item {
            id,
            label,
            disabled: false,
            ..
        } = child
        {
            let norm = normalize_label(label);
            if norm.contains("compressed") || norm.contains("zipped") {
                return Some(*id);
            }
        }
    }
    None
}

/// Splits raw `IContextMenu` items into:
/// - Hoisted primary Windows 11 slots (`New`, `Open with`, `Send to`, `Compress to`,
///   `Open in new tab`, `Open in new window`, `Pin to Quick access`, `Pin to Start`,
///   `Add to Favorites`, `Share`, dynamic `Undo <action>`, file-specific `Edit with ...`)
/// - Cleanly deduplicated `App extensions` (zero built-in / classic duplicates).
pub(crate) fn partition_ext_entries(target: &ExplorerTarget, tagged: Vec<TaggedEntry>) -> HoistedSlots {
    let mut hoisted = HoistedSlots::default();
    let mut seen_ext_labels: HashSet<String> = HashSet::new();
    let single_file = target.selected.len() == 1 && !target.selected[0].is_dir();

    for TaggedEntry { entry, verb } in tagged {
        if matches!(entry, MenuEntry::Separator) {
            hoisted.app_extensions.push(MenuEntry::Separator);
            continue;
        }

        let verb_str = verb.as_deref().unwrap_or("");
        let (label_str, entry_id, entry_icon, entry_mnemonic) = match &entry {
            MenuEntry::Item {
                id,
                label,
                icon,
                mnemonic,
                ..
            } => (label.as_str(), Some(*id), icon.clone(), *mnemonic),
            MenuEntry::Submenu {
                label,
                icon,
                mnemonic,
                ..
            } => (label.as_str(), None, icon.clone(), *mnemonic),
            MenuEntry::Separator | MenuEntry::Header { .. } => continue,
        };
        let norm = normalize_label(label_str);

        // 1. Hoist native Windows 11 slots.
        if (verb_str == "new" || norm == "new")
            && hoisted.new_children.is_none()
            && let MenuEntry::Submenu { children, .. } = entry
        {
            hoisted.new_children = Some(children);
            continue;
        }
        if (verb_str == "undo" || crate::mui::is_undo_label(label_str))
            && hoisted.undo_item.is_none()
            && let Some(id) = entry_id
        {
            hoisted.undo_item = Some((id, label_str.to_owned(), entry_mnemonic));
            continue;
        }
        if (verb_str == "nextbackground" || norm == "next desktop background")
            && hoisted.next_wallpaper_id.is_none()
            && let Some(id) = entry_id
        {
            hoisted.next_wallpaper_id = Some(id);
            continue;
        }
        if (verb_str == "windowsterminal" || norm == "open in terminal")
            && hoisted.terminal_icon.is_none()
        {
            hoisted.terminal_icon = entry_icon;
            continue;
        }
        if (verb_str == "openas" || verb_str == "windows.openwith" || norm == "open with")
            && hoisted.open_with.is_none()
        {
            hoisted.open_with = Some(with_slot_defaults(entry, "app-window", 'h'));
            continue;
        }
        if single_file
            && (verb_str == "runas" || norm == "run as administrator")
            && hoisted.run_as_admin.is_none()
        {
            let mut slot = with_slot_defaults(entry, "run-as-admin", 'a');
            if let MenuEntry::Item { icon, .. } = &mut slot {
                *icon = Some(MenuIcon::Named("run-as-admin".into()));
            }
            hoisted.run_as_admin = Some(slot);
            continue;
        }
        if (verb_str == "sendto" || verb_str == "windows.sendto" || norm == "send to")
            && hoisted.send_to.is_none()
        {
            if hoisted.compress_to.is_none()
                && let Some(zip_id) = find_zip_item_in_send_to(&entry)
            {
                let s = crate::i18n::active_language().strings();
                hoisted.compress_to = Some(MenuEntry::Submenu {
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
            hoisted.send_to = Some(with_slot_defaults(entry, "forward", 'n'));
            continue;
        }
        if (verb_str == "windows.compress" || norm == "compress to")
            && matches!(entry, MenuEntry::Submenu { .. })
        {
            hoisted.compress_to = Some(with_slot_defaults(entry, "folder-archive", 'c'));
            continue;
        }
        if (verb_str == "opennewtab"
            || verb_str == "windows.openinnewtab"
            || norm == "open in new tab")
            && hoisted.open_new_tab.is_none()
        {
            hoisted.open_new_tab =
                Some(with_slot_defaults(entry, "square-arrow-out-up-right", 't'));
            continue;
        }
        if (verb_str == "opennewwindow"
            || verb_str == "windows.opennewwindow"
            || norm == "open in new window")
            && hoisted.open_new_window.is_none()
        {
            hoisted.open_new_window = Some(with_slot_defaults(entry, "external-link", 'w'));
            continue;
        }
        if (verb_str == "pintohome"
            || verb_str == "unpinfromhome"
            || verb_str == "windows.pintohome"
            || norm == "pin to quick access"
            || norm == "unpin from quick access")
            && hoisted.pin_quick_access.is_none()
        {
            hoisted.pin_quick_access = Some(with_slot_defaults(entry, "pin", 'q'));
            continue;
        }
        if (verb_str == "pintostartscreen"
            || verb_str == "unpinfromstartscreen"
            || verb_str == "windows.pintostartscreen"
            || norm == "pin to start"
            || norm == "unpin from start")
            && hoisted.pin_start.is_none()
        {
            hoisted.pin_start = Some(with_slot_defaults(entry, "pin", 's'));
            continue;
        }
        if (verb_str == "pintofavorites"
            || verb_str == "unpinfromfavorites"
            || norm == "add to favorites"
            || norm == "remove from favorites")
            && hoisted.favorites.is_none()
        {
            hoisted.favorites = Some(with_slot_defaults(entry, "star", 'f'));
            continue;
        }
        if (verb_str == "share"
            || verb_str == "modernshare"
            || verb_str == "windows.modernshare"
            || verb_str == "windows.share"
            || norm == "share")
            && hoisted.share_id.is_none()
            && let Some(id) = entry_id
        {
            hoisted.share_id = Some(id);
            continue;
        }

        if (verb_str == "format" || norm == "format")
            && matches!(entry, MenuEntry::Item { .. })
            && seen_ext_labels.insert("format".to_owned())
        {
            hoisted
                .drive_actions
                .push(with_slot_defaults(entry, "disk-format", 'a'));
            continue;
        }
        if (verb_str == "eject" || norm == "eject")
            && matches!(entry, MenuEntry::Item { .. })
            && seen_ext_labels.insert("eject".to_owned())
        {
            hoisted
                .drive_actions
                .push(with_slot_defaults(entry, "eject", 'j'));
            continue;
        }
        if (verb_str == "disconnect" || norm == "disconnect")
            && matches!(entry, MenuEntry::Item { .. })
            && seen_ext_labels.insert("disconnect".to_owned())
        {
            hoisted
                .drive_actions
                .push(with_slot_defaults(entry, "disconnect-drive", 'd'));
            continue;
        }

        // 2. Drop all built-in / classic system entries so `App extensions` never duplicates them.
        if is_builtin_or_classic_verb(verb_str) || is_builtin_or_classic_label(&norm) {
            continue;
        }

        // 3. Deduplicate repeated 3rd-party extension entries by normalized label.
        if !seen_ext_labels.insert(norm.clone()) {
            continue;
        }

        // Promote a single file's primary `"Edit with ..."` verb (e.g. `Edit with Notepad++`)
        // to Group 2 just like Windows 11, without duplicating it inside `App extensions`.
        if single_file
            && hoisted.primary_app_verbs.is_empty()
            && norm.starts_with("edit with ")
            && matches!(entry, MenuEntry::Item { .. })
        {
            hoisted.primary_app_verbs.push(entry);
            continue;
        }

        hoisted.app_extensions.push(entry);
    }

    hoisted.app_extensions = tidy_entries(hoisted.app_extensions);
    hoisted
}

pub(super) fn attach_explorer_view_site(
    cm: &IContextMenu,
    target: &ExplorerTarget,
    shell_windows: &mut Option<IShellWindows>,
) {
    let Ok(with_site) = cm.cast::<IObjectWithSite>() else {
        return;
    };
    let find_view = |sw: &IShellWindows| {
        if target.is_desktop {
            find_desktop_shell_view(sw)
        } else if target.defview_hwnd != 0 {
            find_tab_shell_view(sw, HWND(target.defview_hwnd as *mut _))
        } else {
            None
        }
    };
    let mut view = shell_windows.as_ref().and_then(find_view);
    if view.is_none() && (shell_windows.is_none() || target.defview_hwnd != 0) {
        *shell_windows = create_shell_windows();
        view = shell_windows.as_ref().and_then(find_view);
    }
    if let Some(view) = view {
        // Explorer's ShellView provides IServiceProvider / IFolderView so background shell
        // extensions (PowerToys New+, Sharing/"Give access to", etc.) resolve the target folder.
        let _ = unsafe { with_site.SetSite(&view) };
    }
}

pub(crate) fn build_ext_session_with_defer(
    seq: u64,
    target: &ExplorerTarget,
    extended: bool,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
    defer: &[String],
) -> Option<(ExtSession, Vec<TaggedEntry>, Vec<String>, Vec<String>)> {
    let top_hwnd = HWND(target.top_hwnd as *mut _);
    let query_hwnd = if owner_hwnd.is_invalid() {
        top_hwnd
    } else {
        owner_hwnd
    };
    let cm = query_context_menu_interface(target, query_hwnd)?;
    if target.selected.is_empty() {
        attach_explorer_view_site(&cm, target, shell_windows);
    }
    let hmenu = unsafe { CreatePopupMenu() }.ok()?;

    let mut flags = CMF_NORMAL | CMF_EXPLORE;
    if extended {
        flags |= CMF_EXTENDEDVERBS;
    }
    crate::shell_host::stuck::phase(|| crate::shell_host::stuck::Phase::Adding);
    let hr = unsafe { cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, flags) };
    if hr.is_err() {
        let _ = unsafe { DestroyMenu(hmenu) };
        return None;
    }

    let cm2 = cm.cast::<IContextMenu2>().ok();
    let cm3 = cm.cast::<IContextMenu3>().ok();
    let mut budget = MAX_EXT_ITEMS;
    let mut deferred_out = Vec::new();
    let mut slow_seen = Vec::new();
    let dc = ScreenDc::acquire();
    crate::shell_host::stuck::phase(|| crate::shell_host::stuck::Phase::Reading);
    let tagged = unsafe {
        read_ext_hmenu_tagged(
            hmenu,
            &cm,
            cm2.as_ref(),
            cm3.as_ref(),
            dc.0,
            &mut budget,
            defer,
            &mut deferred_out,
            &mut slow_seen,
        )
    };

    Some((
        ExtSession {
            seq,
            cm,
            hmenu,
            top_hwnd,
            directory: target.folder.clone(),
        },
        tagged,
        deferred_out,
        slow_seen,
    ))
}

#[cfg(test)]
#[allow(dead_code)]
pub(super) fn build_ext_session(
    seq: u64,
    target: &ExplorerTarget,
    extended: bool,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
) -> Option<(ExtSession, Vec<TaggedEntry>)> {
    build_ext_session_with_defer(seq, target, extended, owner_hwnd, shell_windows, &[])
        .map(|(s, t, _, _)| (s, t))
}

/// Lazily fills a previously deferred submenu inside the active `ExtSession`'s `HMENU`.
pub(crate) fn fill_deferred_submenu(session: &ExtSession, norm_target: &str) -> Vec<MenuEntry> {
    if session.hmenu.is_invalid() {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(session.hmenu)) };
    if count <= 0 {
        return Vec::new();
    }
    let cm2 = session.cm.cast::<IContextMenu2>().ok();
    let cm3 = session.cm.cast::<IContextMenu3>().ok();
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        let Some((info, raw_label)) =
            (unsafe { read_menu_item_info(session.hmenu, pos, &mut stack_buf) })
        else {
            continue;
        };
        if info.hSubMenu.is_invalid() {
            continue;
        }
        let (label, _, _) = parse_menu_label(&raw_label);
        if normalize_label(&label) != norm_target {
            continue;
        }
        let self_emptied = init_ext_submenu(cm2.as_ref(), cm3.as_ref(), info.hSubMenu, pos);
        if self_emptied {
            return Vec::new();
        }
        let mut budget = MAX_EXT_ITEMS;
        let dc = ScreenDc::acquire();
        return unsafe {
            read_ext_hmenu(info.hSubMenu, cm2.as_ref(), cm3.as_ref(), dc.0, 1, &mut budget)
        };
    }
    Vec::new()
}

pub(super) fn query_context_menu_interface(
    target: &ExplorerTarget,
    top_hwnd: HWND,
) -> Option<IContextMenu> {
    if target.selected.is_empty() {
        let folder_pidl = parse_pidl(&target.folder)?;
        let folder: IShellFolder = unsafe { SHBindToObject(None, folder_pidl.ptr, None) }.ok()?;
        return unsafe { folder.CreateViewObject::<IContextMenu>(top_hwnd) }.ok();
    }

    // Parse full PIDLs and bind to item 0's true shell parent via `SHBindToParent` so drive
    // roots (`C:\` -> This PC), folders, and files all resolve their parent IShellFolder cleanly.
    let mut owned_pidls = Vec::with_capacity(target.selected.len());
    for path in &target.selected {
        owned_pidls.push(parse_pidl(path)?);
    }
    let mut first_child: *mut ITEMIDLIST = std::ptr::null_mut();
    let parent: IShellFolder =
        unsafe { SHBindToParent(owned_pidls[0].ptr, Some(&raw mut first_child)) }.ok()?;
    if first_child.is_null() {
        return None;
    }

    let mut child_ptrs: Vec<*const ITEMIDLIST> = Vec::with_capacity(owned_pidls.len());
    child_ptrs.push(first_child.cast_const());
    for full in &owned_pidls[1..] {
        let last = il_find_last_id(full.ptr);
        if last.is_null() {
            return None;
        }
        child_ptrs.push(last);
    }

    let cm = unsafe { parent.GetUIObjectOf::<IContextMenu>(top_hwnd, &child_ptrs, None) }.ok();
    drop(owned_pidls);
    cm
}

pub(crate) struct OwnedPidl {
    pub(crate) ptr: *mut ITEMIDLIST,
}

impl Drop for OwnedPidl {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { CoTaskMemFree(Some(self.ptr.cast())) };
        }
    }
}

pub(crate) fn parse_pidl(path: &Path) -> Option<OwnedPidl> {
    let wide = wide_null(&path.to_string_lossy());
    let mut ptr: *mut ITEMIDLIST = std::ptr::null_mut();
    let res = unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &raw mut ptr, 0, None) };
    if res.is_ok() && !ptr.is_null() {
        Some(OwnedPidl { ptr })
    } else {
        None
    }
}

/// Pure-Rust equivalent of `ILFindLastID`: walks a PIDL chain to the final child `SHITEMID`.
pub(crate) fn il_find_last_id(mut pidl: *const ITEMIDLIST) -> *const ITEMIDLIST {
    if pidl.is_null() {
        return std::ptr::null();
    }
    let mut last = pidl;
    loop {
        let cb = unsafe { (*pidl).mkid.cb };
        if cb == 0 {
            break;
        }
        last = pidl;
        pidl = unsafe { (pidl.cast::<u8>()).add(usize::from(cb)).cast() };
    }
    last
}

pub(super) fn query_verb(cm: &IContextMenu, win32_id: u32) -> Option<String> {
    if win32_id == 0 {
        return None;
    }
    let offset = (win32_id - 1) as usize;
    let mut wide = [0u16; 128];
    match unsafe {
        cm.GetCommandString(
            offset,
            GCS_VERBW,
            None,
            PSTR(wide.as_mut_ptr().cast::<u8>()),
            wide.len() as u32,
        )
    } {
        Ok(()) => {
            let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
            let s = String::from_utf16_lossy(&wide[..end])
                .trim()
                .to_ascii_lowercase();
            if !s.is_empty() {
                return Some(s);
            }
            return None;
        }
        Err(e) if matches!(e.code(), E_NOTIMPL | E_NOINTERFACE | E_INVALIDARG) => {
            return None;
        }
        Err(_) => {}
    }
    let mut ansi = [0u8; 128];
    if unsafe {
        cm.GetCommandString(
            offset,
            GCS_VERBA,
            None,
            PSTR(ansi.as_mut_ptr()),
            ansi.len() as u32,
        )
    }
    .is_ok()
    {
        let end = ansi.iter().position(|&c| c == 0).unwrap_or(ansi.len());
        let s = String::from_utf8_lossy(&ansi[..end])
            .trim()
            .to_ascii_lowercase();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

unsafe fn read_ext_hmenu_tagged(
    hmenu: HMENU,
    cm: &IContextMenu,
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    hdc: HDC,
    budget: &mut usize,
    defer: &[String],
    deferred_out: &mut Vec<String>,
    slow_seen: &mut Vec<String>,
) -> Vec<TaggedEntry> {
    if hmenu.is_invalid() || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let Some((info, raw_label)) = (unsafe { read_menu_item_info(hmenu, pos, &mut stack_buf) })
        else {
            continue;
        };
        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(TaggedEntry {
                entry: MenuEntry::Separator,
                verb: None,
            });
            continue;
        }
        let (label, shortcut, mnemonic) = parse_menu_label(&raw_label);
        if label.is_empty() {
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let radio = (info.fType & MFT_RADIOCHECK) == MFT_RADIOCHECK;
        let icon = hbitmap_to_ico_dc(hdc, info.hbmpItem)
            .or_else(|| hbitmap_to_ico_dc(hdc, info.hbmpUnchecked))
            .map(MenuIcon::Ico);
        let verb = if info.wID >= 1 {
            query_verb(cm, info.wID)
        } else {
            None
        };
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            let norm = normalize_label(&label);
            // Defer submenus learned as slow or still holding only a lazy placeholder (<= 1 item)
            // so WM_INITMENUPOPUP never blocks popup open; FillSubmenu hydrates them on hover.
            let sub_count = unsafe { GetMenuItemCount(Some(info.hSubMenu)) };
            let is_placeholder = sub_count <= 1;
            if is_placeholder || defer.iter().any(|d| d == &norm) {
                if !norm.is_empty() && !deferred_out.contains(&norm) {
                    deferred_out.push(norm);
                }
                out.push(TaggedEntry {
                    entry: MenuEntry::Submenu {
                        label,
                        disabled,
                        children: vec![loading_placeholder()],
                        icon,
                        mnemonic,
                    },
                    verb,
                });
                continue;
            }
            crate::shell_host::stuck::phase(|| crate::shell_host::stuck::Phase::Submenu(label.clone()));
            let t_sub = std::time::Instant::now();
            let self_emptied = init_ext_submenu(cm2, cm3, info.hSubMenu, pos);
            let sub_ms = t_sub.elapsed().as_millis() as u64;
            if sub_ms >= crate::shell_host::learned::SLOW_SUBMENU_MS
                && !norm.is_empty()
                && norm != "send to"
                && !slow_seen.contains(&norm)
            {
                slow_seen.push(norm);
            }
            if self_emptied {
                continue;
            }
            let children = unsafe { read_ext_hmenu(info.hSubMenu, cm2, cm3, hdc, 1, budget) };
            out.push(TaggedEntry {
                entry: MenuEntry::Submenu {
                    label,
                    disabled,
                    children,
                    icon,
                    mnemonic,
                },
                verb,
            });
        } else if info.wID >= 1 {
            out.push(TaggedEntry {
                entry: MenuEntry::Item {
                    id: CMD_SHELL_EXT_BASE.saturating_add(info.wID),
                    label,
                    shortcut,
                    disabled,
                    checked,
                    radio,
                    icon,
                    mnemonic,
                },
                verb,
            });
        }
    }
    out
}

unsafe fn read_menu_item_info(
    hmenu: HMENU,
    pos: u32,
    stack_buf: &mut [u16; 128],
) -> Option<(MENUITEMINFOW, String)> {
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE
            | MIIM_STATE
            | MIIM_ID
            | MIIM_SUBMENU
            | MIIM_STRING
            | MIIM_BITMAP
            | MIIM_CHECKMARKS,
        dwTypeData: PWSTR(stack_buf.as_mut_ptr()),
        cch: stack_buf.len() as u32,
        ..Default::default()
    };
    if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_err() {
        return None;
    }
    if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
        return Some((info, String::new()));
    }
    let raw_label = if info.cch == 0 {
        String::new()
    } else if (info.cch as usize) < stack_buf.len() - 1 {
        String::from_utf16_lossy(&stack_buf[..info.cch as usize])
    } else {
        let mut len_info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_STRING,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok()
            && len_info.cch > 0
        {
            let mut heap_buf = vec![0u16; len_info.cch as usize + 1];
            len_info.dwTypeData = PWSTR(heap_buf.as_mut_ptr());
            len_info.cch = heap_buf.len() as u32;
            if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok() {
                String::from_utf16_lossy(&heap_buf[..len_info.cch as usize])
            } else {
                String::new()
            }
        } else {
            String::from_utf16_lossy(&stack_buf[..info.cch as usize])
        }
    };
    Some((info, raw_label))
}

unsafe fn read_ext_hmenu(
    hmenu: HMENU,
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    hdc: HDC,
    depth: usize,
    budget: &mut usize,
) -> Vec<MenuEntry> {
    if hmenu.is_invalid() || depth > MAX_EXT_DEPTH || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let Some((info, raw_label)) = (unsafe { read_menu_item_info(hmenu, pos, &mut stack_buf) })
        else {
            continue;
        };
        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(MenuEntry::Separator);
            continue;
        }
        let (label, shortcut, mnemonic) = parse_menu_label(&raw_label);
        if label.is_empty() {
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let radio = (info.fType & MFT_RADIOCHECK) == MFT_RADIOCHECK;
        let icon = hbitmap_to_ico_dc(hdc, info.hbmpItem)
            .or_else(|| hbitmap_to_ico_dc(hdc, info.hbmpUnchecked))
            .map(MenuIcon::Ico);
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            let mut self_emptied = false;
            if depth < MAX_EXT_DEPTH {
                self_emptied = init_ext_submenu(cm2, cm3, info.hSubMenu, pos);
            }
            if self_emptied {
                continue;
            }
            let children = unsafe { read_ext_hmenu(info.hSubMenu, cm2, cm3, hdc, depth + 1, budget) };
            out.push(MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            });
        } else if info.wID >= 1 {
            out.push(MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE.saturating_add(info.wID),
                label,
                shortcut,
                disabled,
                checked,
                radio,
                icon,
                mnemonic,
            });
        }
    }
    tidy_entries(out)
}

pub(crate) fn invoke_ext_command(session: &ExtSession, win32_id: u32) {
    if win32_id == 0 {
        return;
    }
    if !session.top_hwnd.is_invalid() {
        unsafe {
            let _ = SetForegroundWindow(session.top_hwnd);
        }
    }
    let dir_str = session.directory.to_string_lossy();
    let dir_w = wide_null(&dir_str);
    let dir_a: Vec<u8> = dir_str.bytes().chain(std::iter::once(0)).collect();
    // QueryContextMenu was called with idCmdFirst = 1, so verb offset is (win32_id - 1).
    let offset = (win32_id - 1) as usize;
    let info = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE,
        hwnd: session.top_hwnd,
        lpVerb: PCSTR(offset as *const u8),
        lpVerbW: PCWSTR(offset as *const u16),
        lpDirectory: PCSTR(dir_a.as_ptr()),
        lpDirectoryW: PCWSTR(dir_w.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let _ = unsafe {
        session
            .cm
            .InvokeCommand((&raw const info).cast::<CMINVOKECOMMANDINFO>())
    };
}

pub(super) fn submenu_has_text(hmenu: HMENU) -> bool {
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    (0..count.max(0) as u32).any(|pos| {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STRING | MIIM_SUBMENU,
            ..Default::default()
        };
        unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_ok()
            && (info.fType & MFT_SEPARATOR) != MFT_SEPARATOR
            && (info.cch > 0 || !info.hSubMenu.is_invalid())
    })
}

/// Sends `WM_INITMENUPOPUP` and pumps STA messages briefly if the submenu populates
/// asynchronously. Returns `true` only if the extension explicitly removed its placeholder
/// (`before > 0 && after <= 0`) and still has 0 items after pumping.
pub(super) fn init_ext_submenu(
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    submenu: HMENU,
    pos: u32,
) -> bool {
    let before = unsafe { GetMenuItemCount(Some(submenu)) };
    let wparam = WPARAM(submenu.0 as usize);
    let lparam = LPARAM(pos as isize);
    let send_init = || {
        if let Some(cm3) = cm3 {
            let mut lres = windows::Win32::Foundation::LRESULT(0);
            let _ = unsafe {
                cm3.HandleMenuMsg2(WM_INITMENUPOPUP, wparam, lparam, Some(&raw mut lres))
            };
        } else if let Some(cm2) = cm2 {
            let _ = unsafe { cm2.HandleMenuMsg(WM_INITMENUPOPUP, wparam, lparam) };
        }
    };

    send_init();
    if submenu_has_text(submenu) {
        return false;
    }
    if before == 0 && unsafe { GetMenuItemCount(Some(submenu)) } <= 0 {
        return false;
    }

    // Some extensions (e.g. PowerToys New+, Send to) delete a placeholder and populate
    // asynchronously on the STA message loop. Wait on messages instead of sleeping 4 timer ticks.
    pump_sta_messages();
    send_init();
    if submenu_has_text(submenu) {
        return false;
    }
    unsafe {
        let _ = MsgWaitForMultipleObjects(None, false, 15, QS_ALLINPUT);
    }
    pump_sta_messages();
    send_init();
    if submenu_has_text(submenu) {
        return false;
    }

    let after = unsafe { GetMenuItemCount(Some(submenu)) };
    before > 0 && after <= 0
}

