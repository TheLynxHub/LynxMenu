use super::*;

pub(super) enum TerminalIconCache {
    Uninit,
    Cached(Option<MenuIcon>),
}


pub(super) fn terminal_icon_cache_path() -> PathBuf {
    crate::config::config_path().with_file_name("terminal_icon.ico")
}

/// Current on-disk size of `terminal_icon.ico` in bytes (`0` if missing).
pub(crate) fn terminal_icon_cache_bytes() -> u64 {
    std::fs::metadata(terminal_icon_cache_path())
        .map(|m| m.len())
        .unwrap_or(0)
}

/// Clears the cached Windows Terminal icon from memory and deletes `terminal_icon.ico`.
pub(crate) fn clear_terminal_icon_cache() -> Result<(), String> {
    TERMINAL_ICON_SAVED.store(false, Ordering::Release);
    if let Ok(mut guard) = TERMINAL_ICON_CACHE.lock() {
        *guard = TerminalIconCache::Uninit;
    }
    let path = terminal_icon_cache_path();
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed to remove {}: {err}", path.display())),
    }
}

pub(crate) fn terminal_icon(override_ico: Option<MenuIcon>) -> Option<MenuIcon> {
    if let Some(ico) = override_ico {
        // Persist the real IContextMenu bitmap icon in memory and on disk so subsequent
        // right-clicks (even right after app launch) show it at t = 0 ms.
        if let MenuIcon::Ico(ref bytes) = ico {
            if let Ok(mut guard) = TERMINAL_ICON_CACHE.lock() {
                *guard = TerminalIconCache::Cached(Some(ico.clone()));
            }
            if !TERMINAL_ICON_SAVED.swap(true, Ordering::AcqRel) {
                let path = terminal_icon_cache_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, bytes);
            }
        }
        return Some(ico);
    }
    let cached = TERMINAL_ICON_CACHE
        .lock()
        .ok()
        .and_then(|mut guard| {
            if matches!(*guard, TerminalIconCache::Uninit) {
                let on_disk = std::fs::read(terminal_icon_cache_path())
                    .ok()
                    .filter(|b| !b.is_empty())
                    .map(MenuIcon::Ico);
                *guard = TerminalIconCache::Cached(on_disk);
            }
            match &*guard {
                TerminalIconCache::Cached(icon) => icon.clone(),
                TerminalIconCache::Uninit => None,
            }
        });
    cached.or_else(|| Some(MenuIcon::Named("square-terminal".into())))
}


pub(crate) fn extract_path_icon(path: &Path) -> Option<MenuIcon> {
    let wide = wide_null(&path.to_string_lossy());
    let mut info = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&raw mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        )
    };
    if res == 0 || info.hIcon.is_invalid() {
        return None;
    }
    let ico = hicon_to_ico(info.hIcon);
    let _ = unsafe { DestroyIcon(info.hIcon) };
    ico.map(MenuIcon::Ico)
}

pub(crate) fn hicon_to_ico(hicon: HICON) -> Option<Vec<u8>> {
    let mut ii = ICONINFO::default();
    if unsafe { GetIconInfo(hicon, &raw mut ii) }.is_err() {
        return None;
    }
    let result = if !ii.hbmColor.is_invalid() {
        hbitmap_to_ico(ii.hbmColor)
    } else {
        None
    };
    if !ii.hbmColor.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(ii.hbmColor.0)) };
    }
    if !ii.hbmMask.is_invalid() {
        let _ = unsafe { DeleteObject(HGDIOBJ(ii.hbmMask.0)) };
    }
    result
}

// ───────────────────── Thread 1: Fast Explorer Resolver STA ─────────────────────

pub(super) fn resolve_sta_loop(rx: mpsc::Receiver<ResolveJob>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut shell_windows = create_shell_windows();
    let mut desktop_wallpaper: Option<IDesktopWallpaper> =
        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok();

    while let Ok(job) = rx.recv() {
        match job {
            ResolveJob::Resolve {
                defview_hwnd,
                top_hwnd,
                source_hwnd,
                lparam,
                is_desktop,
                reply,
            } => {
                let mut outcome = shell_windows
                    .as_ref()
                    .map(|sw| {
                        resolve_via_shell_windows(
                            sw,
                            desktop_wallpaper.as_ref(),
                            defview_hwnd,
                            top_hwnd,
                            source_hwnd,
                            lparam,
                            is_desktop,
                        )
                    })
                    .unwrap_or(ResolveOutcome::Stale);

                // If Explorer restarted, IShellWindows proxy goes stale; reconnect once.
                // Skip reconnecting for confirmed virtual folders (Recycle Bin, This PC, etc.).
                if matches!(outcome, ResolveOutcome::Stale) {
                    shell_windows = create_shell_windows();
                    desktop_wallpaper =
                        unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }.ok();
                    outcome = shell_windows
                        .as_ref()
                        .map(|sw| {
                            resolve_via_shell_windows(
                                sw,
                                desktop_wallpaper.as_ref(),
                                defview_hwnd,
                                top_hwnd,
                                source_hwnd,
                                lparam,
                                is_desktop,
                            )
                        })
                        .unwrap_or(ResolveOutcome::Stale);
                }

                let resolved = match outcome {
                    ResolveOutcome::Resolved(t) => Some(t),
                    ResolveOutcome::VirtualFallback | ResolveOutcome::Stale => None,
                };
                let can_paste = unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_ok();
                let _ = reply.send(resolved.map(|t| (t, can_paste)));
            }
            ResolveJob::ApplyView { target, cmd } => {
                let ok = shell_windows
                    .as_ref()
                    .is_some_and(|sw| apply_folder_view_cmd(sw, &target, cmd));
                if !ok {
                    shell_windows = create_shell_windows();
                    if let Some(sw) = shell_windows.as_ref() {
                        let _ = apply_folder_view_cmd(sw, &target, cmd);
                    }
                }
            }
            ResolveJob::SelectAndRename { target, path } => {
                if let Some(sw) = shell_windows.as_ref() {
                    select_and_rename_in_view(sw, &target, &path);
                }
            }
        }
    }

    drop(desktop_wallpaper);
    drop(shell_windows);
    unsafe { CoUninitialize() };
}

pub(super) fn create_shell_windows() -> Option<IShellWindows> {
    unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }.ok()
}

pub(super) const RECYCLE_BIN_PARSING_NAME: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";

pub(super) enum ResolveOutcome {
    Resolved(ExplorerTarget),
    VirtualFallback,
    Stale,
}

pub(super) fn is_recycle_bin_parsing_name(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(RECYCLE_BIN_PARSING_NAME)
}

pub(super) fn pidl_is_recycle_bin(pidl: *const ITEMIDLIST) -> bool {
    if pidl.is_null() {
        return false;
    }
    let Ok(item) = (unsafe { SHCreateItemFromIDList::<IShellItem>(pidl) }) else {
        return false;
    };
    let Ok(pwstr) = (unsafe { item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) }) else {
        return false;
    };
    let name = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    name.as_deref().is_some_and(is_recycle_bin_parsing_name)
}

pub(super) fn resolve_via_shell_windows(
    sw: &IShellWindows,
    wallpaper: Option<&IDesktopWallpaper>,
    defview_hwnd: isize,
    top_hwnd: isize,
    source_hwnd: isize,
    lparam: isize,
    is_desktop: bool,
) -> ResolveOutcome {
    let view = if is_desktop {
        find_desktop_folder_view(sw)
    } else {
        find_tab_folder_view(sw, HWND(defview_hwnd as *mut _))
    };
    let Some(view) = view else {
        return ResolveOutcome::Stale;
    };

    let Ok(folder_persist) = (unsafe { view.GetFolder::<IPersistFolder2>() }) else {
        return ResolveOutcome::Stale;
    };
    let Ok(folder_pidl) = (unsafe { folder_persist.GetCurFolder() }) else {
        return ResolveOutcome::Stale;
    };
    let is_recycle_bin = pidl_is_recycle_bin(folder_pidl);
    let folder_path = if is_recycle_bin {
        None
    } else {
        pidl_to_fs_path(folder_pidl)
    };
    unsafe { CoTaskMemFree(Some(folder_pidl.cast())) };
    // Deleted items inside Recycle Bin still expose a `$RECYCLE.BIN\$R...` filesystem path,
    // so always fall back to Explorer's native Recycle Bin context menu (Restore / Empty).
    if is_recycle_bin {
        return ResolveOutcome::VirtualFallback;
    }

    let mut selected = Vec::new();
    if let Ok(items) = unsafe { view.Items::<IShellItemArray>(SVGIO_SELECTION) } {
        let count = unsafe { items.GetCount() }.unwrap_or(0);
        for i in 0..count {
            let Ok(shell_item) = (unsafe { items.GetItemAt(i) }) else {
                return ResolveOutcome::VirtualFallback;
            };
            // Any virtual item (e.g. Recycle Bin / This PC icon on Desktop) triggers classic fallback.
            let Some(path) = shell_item_fs_path(&shell_item) else {
                return ResolveOutcome::VirtualFallback;
            };
            selected.push(path);
        }
    }

    // Virtual containers (This PC, Home, Search Results) have no filesystem folder path: empty
    // space falls back to Explorer's classic menu, while selected real items (drives like `C:\`
    // in This PC, or files/folders in Home) use the fast instant path.
    let folder = match folder_path {
        Some(f) => f,
        None => {
            let Some(first) = selected.first() else {
                return ResolveOutcome::VirtualFallback;
            };
            first.parent().unwrap_or(first).to_path_buf()
        }
    };

    let mut snapshot = ViewSnapshot::default();
    if selected.is_empty() {
        let mut vm = FOLDERVIEWMODE::default();
        let mut icon_sz = 0i32;
        if unsafe { view.GetViewModeAndIconSize(&raw mut vm, &raw mut icon_sz) }.is_ok() {
            snapshot.view_mode = Some((vm.0, icon_sz));
        }
        snapshot.folder_flags = unsafe { view.GetCurrentFolderFlags() }.unwrap_or(0);
        let mut cols = [SORTCOLUMN::default(); 1];
        if unsafe { view.GetSortColumns(&mut cols) }.is_ok() && cols[0].propkey.pid != 0 {
            snapshot.sort_col = Some((cols[0].propkey, cols[0].direction.0));
        }
        if is_desktop && let Some(wp) = wallpaper {
            snapshot.has_slideshow = unsafe { wp.GetStatus() }
                .map(|s| (s.0 & DSS_SLIDESHOW.0) != 0)
                .unwrap_or(false);
        }
    } else if let Some(first) = selected.first() {
        snapshot.open_icon = extract_path_icon(first);
    }

    ResolveOutcome::Resolved(ExplorerTarget {
        folder,
        selected,
        is_desktop,
        defview_hwnd,
        top_hwnd,
        source_hwnd,
        lparam,
        view: snapshot,
    })
}

pub(super) fn select_and_rename_in_view(sw: &IShellWindows, target: &ExplorerTarget, path: &Path) {
    let Some(shell_view) = (if target.is_desktop {
        find_desktop_shell_view(sw)
    } else {
        find_tab_shell_view(sw, HWND(target.defview_hwnd as *mut _))
    }) else {
        send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        return;
    };
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    let Some(full_pidl) = parse_pidl(path) else {
        return;
    };
    let child = il_find_last_id(full_pidl.ptr);
    if child.is_null() {
        return;
    }
    let flags = (SVSI_SELECT.0
        | SVSI_DESELECTOTHERS.0
        | SVSI_ENSUREVISIBLE.0
        | SVSI_FOCUSED.0
        | SVSI_EDIT.0) as u32;
    // Explorer processes SHCNE_CREATE asynchronously; retry briefly so inline rename catches the new row.
    for _ in 0..20 {
        if unsafe { shell_view.SelectItem(child, flags) }.is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

pub(super) fn apply_folder_view_cmd(sw: &IShellWindows, target: &ExplorerTarget, cmd: u32) -> bool {
    let Some(view) = (if target.is_desktop {
        find_desktop_folder_view(sw)
    } else {
        find_tab_folder_view(sw, HWND(target.defview_hwnd as *mut _))
    }) else {
        return false;
    };

    unsafe {
        match cmd {
            CMD_VIEW_EXTRA_LARGE => view.SetViewModeAndIconSize(FVM_ICON, 256).is_ok(),
            CMD_VIEW_LARGE => view.SetViewModeAndIconSize(FVM_ICON, 96).is_ok(),
            CMD_VIEW_MEDIUM => view.SetViewModeAndIconSize(FVM_ICON, 48).is_ok(),
            CMD_VIEW_SMALL => {
                if target.is_desktop {
                    view.SetViewModeAndIconSize(FVM_ICON, 32).is_ok()
                } else {
                    view.SetViewModeAndIconSize(FVM_SMALLICON, 16).is_ok()
                }
            }
            CMD_VIEW_LIST => view.SetViewModeAndIconSize(FVM_LIST, 16).is_ok(),
            CMD_VIEW_DETAILS => view.SetViewModeAndIconSize(FVM_DETAILS, 16).is_ok(),
            CMD_VIEW_TILES => view.SetViewModeAndIconSize(FVM_TILE, 48).is_ok(),
            CMD_VIEW_CONTENT => view.SetViewModeAndIconSize(FVM_CONTENT, 32).is_ok(),
            CMD_VIEW_AUTO_ARRANGE => toggle_folder_flag(&view, FWF_AUTOARRANGE.0 as u32),
            CMD_VIEW_ALIGN_GRID => toggle_folder_flag(&view, FWF_SNAPTOGRID.0 as u32),
            CMD_VIEW_SHOW_DESKTOP_ICONS => toggle_folder_flag(&view, FWF_NOICONS.0 as u32),
            CMD_SORT_NAME | CMD_SORT_SIZE | CMD_SORT_TYPE | CMD_SORT_DATE => {
                let key = match cmd {
                    CMD_SORT_SIZE => PKEY_SIZE,
                    CMD_SORT_TYPE => PKEY_ITEM_TYPE_TEXT,
                    CMD_SORT_DATE => PKEY_DATE_MODIFIED,
                    _ => PKEY_ITEM_NAME_DISPLAY,
                };
                let mut cur = [SORTCOLUMN::default(); 1];
                let dir = if view.GetSortColumns(&mut cur).is_ok() && cur[0].propkey == key {
                    if cur[0].direction == SORT_ASCENDING {
                        SORT_DESCENDING
                    } else {
                        SORT_ASCENDING
                    }
                } else if cmd == CMD_SORT_DATE {
                    SORT_DESCENDING
                } else {
                    SORT_ASCENDING
                };
                view.SetSortColumns(&[SORTCOLUMN {
                    propkey: key,
                    direction: dir,
                }])
                .is_ok()
            }
            CMD_SORT_ASC | CMD_SORT_DESC => {
                let mut cur = [SORTCOLUMN::default(); 1];
                let key = if view.GetSortColumns(&mut cur).is_ok() && cur[0].propkey.pid != 0 {
                    cur[0].propkey
                } else {
                    PKEY_ITEM_NAME_DISPLAY
                };
                let dir = if cmd == CMD_SORT_DESC {
                    SORT_DESCENDING
                } else {
                    SORT_ASCENDING
                };
                view.SetSortColumns(&[SORTCOLUMN {
                    propkey: key,
                    direction: dir,
                }])
                .is_ok()
            }
            CMD_SELECT_ALL..=CMD_SELECT_SAME_TYPE => apply_folder_selection_cmd(&view, target, cmd),
            _ => false,
        }
    }
}


pub(super) struct ScreenDc(pub(super) HDC);

impl ScreenDc {
    pub(super) fn acquire() -> Self {
        Self(unsafe { GetDC(None) })
    }
}

impl Drop for ScreenDc {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe { ReleaseDC(None, self.0) };
        }
    }
}

pub(super) fn is_valid_menu_bitmap(raw: isize) -> bool {
    !(-1..=11).contains(&raw)
}

/// Extracts a shell extension menu item's `HBITMAP` (e.g. WinRAR, Notepad++, Zed, PowerRename)
/// into a 32-bit BGRA `.ico` byte buffer that GPUI's `Image::from_bytes(ImageFormat::Ico, ...)`
/// renders with full alpha transparency.
pub(super) fn hbitmap_to_ico(hbmp: HBITMAP) -> Option<Vec<u8>> {
    if !is_valid_menu_bitmap(hbmp.0 as isize) {
        return None;
    }
    let dc = ScreenDc::acquire();
    hbitmap_to_ico_dc(dc.0, hbmp)
}

pub(super) fn hbitmap_to_ico_dc(hdc: HDC, hbmp: HBITMAP) -> Option<Vec<u8>> {
    // Skip NULL, HBMMENU_CALLBACK (-1), and system pseudo-bitmap sentinels (1..=11).
    // Note: 64-bit HBITMAP handles frequently have bit 63 set (negative isize < -1), so never use `<= 11`.
    if hdc.is_invalid() || !is_valid_menu_bitmap(hbmp.0 as isize) {
        return None;
    }

    let mut bm = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut bm).cast()),
        )
    };
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight == 0 {
        return None;
    }
    let w = bm.bmWidth as u32;
    let h = bm.bmHeight.unsigned_abs();
    if w > 128 || h > 128 {
        return None;
    }

    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32, // Positive = bottom-up, matching ICO DIB layout.
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let lines = unsafe {
        GetDIBits(
            hdc,
            hbmp,
            0,
            h,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if lines == 0 {
        return None;
    }

    encode_bgra_as_ico(w, h, &mut pixels)
}

