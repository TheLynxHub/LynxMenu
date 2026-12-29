use super::*;

pub(super) fn build_view_submenu(target: &ExplorerTarget, s: &'static crate::i18n::Strings) -> MenuEntry {
    build_view_submenu_inner(
        target,
        ViewToggleOptions::from_bits(EXTRA_VIEW_TOGGLES.load(Ordering::Acquire)),
        s,
    )
}

pub(super) fn append_view_toggles(
    items: &mut Vec<MenuEntry>,
    is_desktop: bool,
    opts: ViewToggleOptions,
    s: &'static crate::i18n::Strings,
) {
    if !opts.enabled || (is_desktop && !opts.desktop) {
        return;
    }
    let show_checkboxes = opts.checkboxes && !is_desktop;
    let state = read_explorer_view_toggles(opts.system_files, show_checkboxes);
    items.push(MenuEntry::Separator);
    items.push(view_item(
        CMD_VIEW_HIDDEN_FILES,
        s.menu_hidden_items,
        None,
        state.show_hidden,
        false,
        "sliders-horizontal",
    ));
    items.push(view_item(
        CMD_VIEW_FILE_EXTENSIONS,
        s.menu_file_extensions,
        None,
        state.show_extensions,
        false,
        "file-text",
    ));
    if opts.system_files {
        items.push(view_item(
            CMD_VIEW_SYSTEM_FILES,
            s.menu_system_files,
            None,
            state.show_system_files,
            false,
            "important",
        ));
    }
    if show_checkboxes {
        items.push(view_item(
            CMD_VIEW_CHECKBOXES,
            s.menu_item_checkboxes,
            None,
            state.item_checkboxes,
            false,
            "square",
        ));
    }
}

pub(super) fn build_view_submenu_inner(
    target: &ExplorerTarget,
    opts: ViewToggleOptions,
    s: &'static crate::i18n::Strings,
) -> MenuEntry {
    let (mode, icon_sz) = target.view.view_mode.unwrap_or((FVM_ICON.0, 48));
    let flags = target.view.folder_flags;

    let mut children = if target.is_desktop {
        let is_large = mode == FVM_ICON.0 && icon_sz >= 72;
        let is_small = mode == FVM_SMALLICON.0 || (mode == FVM_ICON.0 && icon_sz <= 36);
        let is_medium = !is_large && !is_small;
        vec![
            view_item(
                CMD_VIEW_LARGE,
                s.menu_view_large,
                Some("Ctrl+Shift+2"),
                is_large,
                true,
                "tv-minimal",
            ),
            view_item(
                CMD_VIEW_MEDIUM,
                s.menu_view_medium,
                Some("Ctrl+Shift+3"),
                is_medium,
                true,
                "square",
            ),
            view_item(
                CMD_VIEW_SMALL,
                s.menu_view_small,
                Some("Ctrl+Shift+4"),
                is_small,
                true,
                "layout-grid",
            ),
            MenuEntry::Separator,
            view_item(
                CMD_VIEW_AUTO_ARRANGE,
                s.menu_view_auto_arrange,
                None,
                (flags & FWF_AUTOARRANGE.0 as u32) != 0,
                false,
                "frame",
            ),
            view_item(
                CMD_VIEW_ALIGN_GRID,
                s.menu_view_align_grid,
                None,
                (flags & FWF_SNAPTOGRID.0 as u32) != 0,
                false,
                "crop",
            ),
            MenuEntry::Separator,
            view_item(
                CMD_VIEW_SHOW_DESKTOP_ICONS,
                s.menu_view_show_desktop_icons,
                None,
                (flags & FWF_NOICONS.0 as u32) == 0,
                false,
                "monitor-dot",
            ),
        ]
    } else {
        vec![
            view_item(
                CMD_VIEW_EXTRA_LARGE,
                s.menu_view_extra_large,
                Some("Ctrl+Shift+1"),
                mode == FVM_ICON.0 && icon_sz >= 160,
                true,
                "monitor",
            ),
            view_item(
                CMD_VIEW_LARGE,
                s.menu_view_large,
                Some("Ctrl+Shift+2"),
                mode == FVM_ICON.0 && (72..160).contains(&icon_sz),
                true,
                "tv-minimal",
            ),
            view_item(
                CMD_VIEW_MEDIUM,
                s.menu_view_medium,
                Some("Ctrl+Shift+3"),
                mode == FVM_ICON.0 && icon_sz < 72,
                true,
                "square",
            ),
            view_item(
                CMD_VIEW_SMALL,
                s.menu_view_small,
                Some("Ctrl+Shift+4"),
                mode == FVM_SMALLICON.0,
                true,
                "layout-grid",
            ),
            view_item(
                CMD_VIEW_LIST,
                s.menu_view_list,
                Some("Ctrl+Shift+5"),
                mode == FVM_LIST.0,
                true,
                "list",
            ),
            view_item(
                CMD_VIEW_DETAILS,
                s.menu_view_details,
                Some("Ctrl+Shift+6"),
                mode == FVM_DETAILS.0,
                true,
                "table-properties",
            ),
            view_item(
                CMD_VIEW_TILES,
                s.menu_view_tiles,
                Some("Ctrl+Shift+7"),
                mode == FVM_TILE.0,
                true,
                "layout-dashboard",
            ),
            view_item(
                CMD_VIEW_CONTENT,
                s.menu_view_content,
                Some("Ctrl+Shift+8"),
                mode == FVM_CONTENT.0,
                true,
                "rows-3",
            ),
        ]
    };
    append_view_toggles(&mut children, target.is_desktop, opts, s);

    MenuEntry::Submenu {
        label: s.menu_view.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("layout-grid".into())),
        mnemonic: Some('v'),
        children,
    }
}

pub(super) fn build_sort_submenu(target: &ExplorerTarget, s: &'static crate::i18n::Strings) -> MenuEntry {
    let (active_key, active_dir) = target
        .view
        .sort_col
        .unwrap_or((PKEY_ITEM_NAME_DISPLAY, SORT_ASCENDING.0));

    let mut children = if target.is_desktop {
        vec![
            radio_item(CMD_SORT_NAME, s.menu_sort_name, active_key == PKEY_ITEM_NAME_DISPLAY),
            radio_item(CMD_SORT_SIZE, s.menu_sort_size, active_key == PKEY_SIZE),
            radio_item(CMD_SORT_TYPE, s.menu_sort_item_type, active_key == PKEY_ITEM_TYPE_TEXT),
            radio_item(
                CMD_SORT_DATE,
                s.menu_sort_date_modified,
                active_key == PKEY_DATE_MODIFIED,
            ),
        ]
    } else {
        vec![
            radio_item(CMD_SORT_NAME, s.menu_sort_name, active_key == PKEY_ITEM_NAME_DISPLAY),
            radio_item(
                CMD_SORT_DATE,
                s.menu_sort_date_modified,
                active_key == PKEY_DATE_MODIFIED,
            ),
            radio_item(CMD_SORT_TYPE, s.menu_sort_type, active_key == PKEY_ITEM_TYPE_TEXT),
            radio_item(CMD_SORT_SIZE, s.menu_sort_size, active_key == PKEY_SIZE),
            MenuEntry::Separator,
            radio_item(CMD_SORT_ASC, s.menu_sort_ascending, active_dir >= 0),
            radio_item(CMD_SORT_DESC, s.menu_sort_descending, active_dir < 0),
        ]
    };

    if target.is_desktop && target.view.sort_col.is_none() {
        // On Desktop, icon positions can be manual (unsorted); avoid forcing a false checkmark.
        for entry in &mut children {
            if let MenuEntry::Item { checked, .. } = entry {
                *checked = false;
            }
        }
    }

    MenuEntry::Submenu {
        label: s.menu_sort_by.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("arrow-up-down".into())),
        mnemonic: Some('o'),
        children,
    }
}


pub(super) fn advance_desktop_wallpaper() {
    with_com_sta(|| unsafe {
        if let Ok(wp) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL)
        {
            let _ = wp.AdvanceSlideshow(PCWSTR::null(), DSD_FORWARD);
        }
    });
}

// Bit positions in SHELLSTATEA._bitfield1 / _bitfield2 (ShlObj_core.h).
pub(super) const SS_SHOW_ALL_OBJECTS: i32 = 1 << 0;
pub(super) const SS_SHOW_EXTENSIONS: i32 = 1 << 1;
pub(super) const SS_SHOW_SUPER_HIDDEN: i32 = 1 << 15;
pub(super) const SS_AUTO_CHECK_SELECT: i32 = 1 << 3;

#[derive(Default)]
pub(super) struct ExplorerViewToggleState {
    pub(super) show_hidden: bool,
    pub(super) show_extensions: bool,
    pub(super) show_system_files: bool,
    pub(super) item_checkboxes: bool,
}

pub(super) fn read_explorer_view_toggles(
    include_system_files: bool,
    include_checkboxes: bool,
) -> ExplorerViewToggleState {
    let mut mask = SSF_SHOWALLOBJECTS | SSF_SHOWEXTENSIONS;
    if include_system_files {
        mask |= SSF_SHOWSUPERHIDDEN;
    }
    if include_checkboxes {
        mask |= SSF_AUTOCHECKSELECT;
    }
    let mut state = SHELLSTATEA::default();
    unsafe {
        SHGetSetSettings(Some(&raw mut state), mask, false);
    }
    ExplorerViewToggleState {
        show_hidden: (state._bitfield1 & SS_SHOW_ALL_OBJECTS) != 0,
        show_extensions: (state._bitfield1 & SS_SHOW_EXTENSIONS) != 0,
        show_system_files: (state._bitfield1 & SS_SHOW_SUPER_HIDDEN) != 0,
        item_checkboxes: (state._bitfield2 & SS_AUTO_CHECK_SELECT) != 0,
    }
}

pub(super) fn toggle_shell_state_bit(mask: SSF_MASK, bit: i32, bitfield2: bool) {
    let mut state = SHELLSTATEA::default();
    unsafe {
        SHGetSetSettings(Some(&raw mut state), mask, false);
    }
    if bitfield2 {
        state._bitfield2 ^= bit;
    } else {
        state._bitfield1 ^= bit;
    }
    unsafe {
        SHGetSetSettings(Some(&raw mut state), mask, true);
    }
}

pub(super) fn is_explorer_cmd_class(class: &str) -> bool {
    class.eq_ignore_ascii_case("ShellTabWindowClass") || class.eq_ignore_ascii_case("Progman")
}

/// Walks up to the owning `ShellTabWindowClass` or `Progman` so tab-level Explorer
/// `WM_COMMAND`s (Undo, Refresh, Folder Options, etc.) are not dropped by child views.
pub(super) fn resolve_explorer_cmd_target(start: HWND) -> HWND {
    let mut cur = start;
    let mut buf = [0u16; 64];
    for _ in 0..16 {
        if cur.is_invalid() {
            break;
        }
        let len = unsafe { GetClassNameW(cur, &mut buf) } as usize;
        if len > 0 && is_explorer_cmd_class(&String::from_utf16_lossy(&buf[..len.min(buf.len())]))
        {
            return cur;
        }
        let Ok(parent) = (unsafe { GetParent(cur) }) else {
            break;
        };
        cur = parent;
    }
    start
}

pub(super) fn send_explorer_cmd(target: &ExplorerTarget, cmd: usize) {
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    let start_raw = if target.defview_hwnd != 0 {
        target.defview_hwnd
    } else {
        target.source_hwnd
    };
    if start_raw != 0 {
        let dest = resolve_explorer_cmd_target(HWND(start_raw as *mut _));
        unsafe {
            let _ = PostMessageW(Some(dest), WM_COMMAND, WPARAM(cmd), LPARAM(0));
        }
    }
}

pub(super) fn send_defview_cmd(target: &ExplorerTarget, cmd: usize) {
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    if target.defview_hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(target.defview_hwnd as *mut _)),
                WM_COMMAND,
                WPARAM(cmd),
                LPARAM(0),
            );
        }
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SameTypeFilter {
    Folders,
    Extension(String),
    NoExtension,
}

pub(super) fn same_type_filter(path: &Path, is_dir: bool) -> Option<SameTypeFilter> {
    path.parent()?;
    if is_dir {
        return Some(SameTypeFilter::Folders);
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
    {
        Some(ext) => Some(SameTypeFilter::Extension(ext.to_ascii_lowercase())),
        None => Some(SameTypeFilter::NoExtension),
    }
}

pub(super) fn matches_same_type(is_folder: bool, name: &str, filter: &SameTypeFilter) -> bool {
    match filter {
        SameTypeFilter::Folders => is_folder,
        SameTypeFilter::Extension(ext) => {
            !is_folder
                && Path::new(name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        }
        SameTypeFilter::NoExtension => !is_folder && Path::new(name).extension().is_none(),
    }
}


pub(super) fn append_quick_select_bg_entries(
    entries: &mut Vec<MenuEntry>,
    is_desktop: bool,
    opts: QuickSelectOptions,
) {
    if !opts.enabled || (is_desktop && !opts.desktop) {
        return;
    }
    // Right-clicking empty space clears selection first in Explorer/Desktop, so only Select all
    // makes sense on the background; Invert selection and Select none live on item menus.
    let s = crate::i18n::active_language().strings();
    entries.push(item(
        CMD_SELECT_ALL,
        s.menu_select_all,
        Some("Ctrl+A"),
        false,
        "rows-3",
    ));
    entries.push(MenuEntry::Separator);
}

pub(super) fn append_quick_select_item_entries(
    entries: &mut Vec<MenuEntry>,
    single_target: Option<(&Path, bool)>,
    is_desktop: bool,
    opts: QuickSelectOptions,
) {
    if !opts.enabled || (is_desktop && !opts.desktop) {
        return;
    }
    let s = crate::i18n::active_language().strings();
    let mut items = Vec::with_capacity(4);
    if opts.same_type
        && let Some((path, is_dir)) = single_target
        && let Some(filter) = same_type_filter(path, is_dir)
    {
        let (label, icon) = match &filter {
            SameTypeFilter::Folders => (s.menu_select_all_folders.to_string(), "folder"),
            SameTypeFilter::Extension(ext) => (
                s.menu_select_ext_tpl.replace("{ext}", &format!(".{ext}")),
                "file-text",
            ),
            SameTypeFilter::NoExtension => (s.menu_select_no_ext.to_string(), "file-text"),
        };
        items.push(item(CMD_SELECT_SAME_TYPE, &label, None, false, icon));
    }
    items.push(item(
        CMD_SELECT_ALL,
        s.menu_select_all,
        Some("Ctrl+A"),
        false,
        "rows-3",
    ));
    items.push(item(
        CMD_SELECT_INVERT,
        s.menu_select_invert,
        None,
        false,
        "refresh-cw",
    ));
    items.push(item(CMD_SELECT_NONE, s.menu_select_none, None, false, "minus"));

    if opts.inline {
        entries.extend(items);
    } else {
        entries.push(MenuEntry::Submenu {
            label: s.menu_select_submenu.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("list".into())),
            mnemonic: None,
            children: items,
        });
    }
}

pub(super) fn restore_view_focus(view: &IFolderView2, target: &ExplorerTarget) {
    let hwnd_raw = if target.top_hwnd != 0 {
        target.top_hwnd
    } else {
        target.defview_hwnd
    };
    if hwnd_raw != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(hwnd_raw as *mut _));
        }
    }
    // Activate the inner ShellView so Desktop/Explorer list items keep keyboard focus.
    if let Ok(sv) = view.cast::<IShellView>() {
        unsafe {
            let _ = sv.UIActivate(SVUIA_ACTIVATE_FOCUS.0 as u32);
        }
    }
}

pub(super) fn apply_folder_selection_cmd(view: &IFolderView2, target: &ExplorerTarget, cmd: u32) -> bool {
    let count = unsafe { view.ItemCount(SVGIO_ALLVIEW) }.unwrap_or(0);
    if count <= 0 {
        return true;
    }
    let ok = match cmd {
        CMD_SELECT_ALL => {
            let mut pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(pidl) = unsafe { view.Item(i) } {
                    pidls.push(pidl);
                }
            }
            let ok = if pidls.is_empty() {
                true
            } else {
                unsafe {
                    view.SelectAndPositionItems(
                        pidls.len() as u32,
                        pidls.as_ptr() as *const *const ITEMIDLIST,
                        None,
                        SVSI_SELECT.0 as u32,
                    )
                }
                .is_ok()
            };
            for pidl in pidls {
                unsafe { CoTaskMemFree(Some(pidl.cast())) };
            }
            ok
        }
        CMD_SELECT_NONE => {
            for i in 0..count {
                if let Ok(pidl) = unsafe { view.Item(i) } {
                    if unsafe { view.GetSelectionState(pidl) }.unwrap_or(0) != 0 {
                        let _ = unsafe { view.SelectItem(i, SVSI_DESELECT.0 as u32) };
                    }
                    unsafe { CoTaskMemFree(Some(pidl.cast())) };
                }
            }
            true
        }
        CMD_SELECT_INVERT => {
            let mut to_select: Vec<*mut ITEMIDLIST> = Vec::new();
            let mut selected_indices: Vec<i32> = Vec::new();
            let mut all_pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(pidl) = unsafe { view.Item(i) } {
                    if unsafe { view.GetSelectionState(pidl) }.unwrap_or(0) == 0 {
                        to_select.push(pidl);
                    } else {
                        selected_indices.push(i);
                    }
                    all_pidls.push(pidl);
                }
            }
            // Never pass SVSI_DESELECTOTHERS to SelectAndPositionItems: Explorer applies it per
            // item in the array, leaving only the last item selected.
            for i in selected_indices {
                let _ = unsafe { view.SelectItem(i, SVSI_DESELECT.0 as u32) };
            }
            let ok = if to_select.is_empty() {
                true
            } else {
                unsafe {
                    view.SelectAndPositionItems(
                        to_select.len() as u32,
                        to_select.as_ptr() as *const *const ITEMIDLIST,
                        None,
                        SVSI_SELECT.0 as u32,
                    )
                }
                .is_ok()
            };
            for pidl in all_pidls {
                unsafe { CoTaskMemFree(Some(pidl.cast())) };
            }
            ok
        }
        CMD_SELECT_SAME_TYPE => {
            let Some(ref_path) = target.selected.first() else {
                return false;
            };
            let Some(filter) = same_type_filter(ref_path, ref_path.is_dir()) else {
                return false;
            };
            let Ok(folder) = (unsafe { view.GetFolder::<IShellFolder>() }) else {
                return false;
            };
            let mut matches: Vec<*mut ITEMIDLIST> = Vec::new();
            let mut deselect_indices: Vec<i32> = Vec::new();
            let mut all_pidls: Vec<*mut ITEMIDLIST> = Vec::with_capacity(count as usize);
            let mut buf = [0u16; 512];
            for i in 0..count {
                let Ok(pidl) = (unsafe { view.Item(i) }) else {
                    continue;
                };
                all_pidls.push(pidl);
                let mut attrs = SFGAO_FOLDER.0;
                let is_folder = unsafe { folder.GetAttributesOf(&[pidl.cast_const()], &mut attrs) }
                    .is_ok()
                    && (attrs & SFGAO_FOLDER.0) != 0;
                let matched = match &filter {
                    SameTypeFilter::Folders => is_folder,
                    _ if is_folder => false,
                    _ => {
                        let mut strret = STRRET::default();
                        if unsafe {
                            folder.GetDisplayNameOf(
                                pidl.cast_const(),
                                SHGDNF(SHGDN_FORPARSING.0 | SHGDN_INFOLDER.0),
                                &mut strret,
                            )
                        }
                        .is_ok()
                            && unsafe { StrRetToBufW(&mut strret, Some(pidl.cast_const()), &mut buf) }
                                .is_ok()
                        {
                            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
                            let name = String::from_utf16_lossy(&buf[..len]);
                            matches_same_type(is_folder, &name, &filter)
                        } else {
                            false
                        }
                    }
                };
                if matched {
                    matches.push(pidl);
                } else if unsafe { view.GetSelectionState(pidl) }.unwrap_or(0) != 0 {
                    deselect_indices.push(i);
                }
            }
            for i in deselect_indices {
                let _ = unsafe { view.SelectItem(i, SVSI_DESELECT.0 as u32) };
            }
            let ok = if matches.is_empty() {
                true
            } else {
                unsafe {
                    view.SelectAndPositionItems(
                        matches.len() as u32,
                        matches.as_ptr() as *const *const ITEMIDLIST,
                        None,
                        SVSI_SELECT.0 as u32,
                    )
                }
                .is_ok()
            };
            for pidl in all_pidls {
                unsafe { CoTaskMemFree(Some(pidl.cast())) };
            }
            ok
        }
        _ => false,
    };
    if ok {
        restore_view_focus(view, target);
    }
    ok
}

pub(super) unsafe fn toggle_folder_flag(view: &IFolderView2, flag: u32) -> bool {
    let cur = unsafe { view.GetCurrentFolderFlags() }.unwrap_or(0);
    let next = if (cur & flag) != 0 { 0 } else { flag };
    unsafe { view.SetCurrentFolderFlags(flag, next) }.is_ok()
}

pub(super) fn find_desktop_shell_view(sw: &IShellWindows) -> Option<windows::Win32::UI::Shell::IShellView> {
    let mut hwnd = 0i32;
    let loc = VARIANT::from(CSIDL_DESKTOP as i32);
    let empty = VARIANT::default();
    let disp = unsafe {
        sw.FindWindowSW(
            &loc,
            &empty,
            SWC_DESKTOP,
            &raw mut hwnd,
            SWFO_NEEDDISPATCH,
        )
    }
    .ok()?;
    let sp: IServiceProvider = disp.cast().ok()?;
    let browser: IShellBrowser = unsafe { sp.QueryService(&SID_STopLevelBrowser) }.ok()?;
    unsafe { browser.QueryActiveShellView() }.ok()
}

pub(super) fn find_desktop_folder_view(sw: &IShellWindows) -> Option<IFolderView2> {
    find_desktop_shell_view(sw)?.cast::<IFolderView2>().ok()
}

pub(super) fn find_tab_shell_view(
    sw: &IShellWindows,
    target_defview: HWND,
) -> Option<windows::Win32::UI::Shell::IShellView> {
    let count = unsafe { sw.Count() }.ok()?;
    for i in 0..count {
        let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
            continue;
        };
        let Ok(sp) = disp.cast::<IServiceProvider>() else {
            continue;
        };
        let Ok(browser) = (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) })
        else {
            continue;
        };
        let Ok(shell_view) = (unsafe { browser.QueryActiveShellView() }) else {
            continue;
        };
        if let Ok(view_hwnd) = unsafe { shell_view.GetWindow() }
            && view_hwnd == target_defview
        {
            return Some(shell_view);
        }
    }
    None
}

pub(super) fn find_tab_folder_view(sw: &IShellWindows, target_defview: HWND) -> Option<IFolderView2> {
    find_tab_shell_view(sw, target_defview)?
        .cast::<IFolderView2>()
        .ok()
}

pub(super) fn pidl_to_fs_path(pidl: *const ITEMIDLIST) -> Option<PathBuf> {
    if pidl.is_null() {
        return None;
    }
    let item: IShellItem = unsafe { SHCreateItemFromIDList(pidl) }.ok()?;
    shell_item_fs_path(&item)
}

pub(super) fn shell_item_fs_path(item: &IShellItem) -> Option<PathBuf> {
    let pwstr = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    let path = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    path.filter(|s| !s.is_empty()).map(PathBuf::from)
}

// ────────────────── Thread 2: Background IContextMenu STA ──────────────────

