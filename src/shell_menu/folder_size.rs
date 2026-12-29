use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FolderSizeStats {
    pub(super) total_bytes: u64,
    pub(super) files: u64,
    pub(super) folders: u64,
    pub(super) truncated: bool,
    pub(super) had_errors: bool,
}

pub(super) const FOLDER_SIZE_MAX_ENTRIES: u64 = 500_000;
pub(super) const FOLDER_SIZE_MAX_DURATION: std::time::Duration = std::time::Duration::from_secs(3);

/// Resets any in-flight folder-size scan and records the active menu target for lazy/inline calculation.
pub fn begin_folder_size_session(seq: u64, target: &ExplorerTarget) {
    FOLDER_SIZE_GEN.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut g) = LAST_FOLDER_SIZE_STATS.lock() {
        *g = None;
    }
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    let paths = if !opts.enabled || !opts.has_any_field() {
        None
    } else if target.selected.is_empty() {
        (!target.is_desktop && target.folder.parent().is_some())
            .then(|| vec![target.folder.clone()])
    } else if selection_has_scannable_folder(&target.selected) {
        Some(target.selected.clone())
    } else {
        None
    };
    if let Ok(mut g) = ACTIVE_FOLDER_SIZE_TARGET.lock() {
        *g = paths.map(|p| (seq, p));
    }
}

/// Cancels any active folder-size scan belonging to `seq` when its menu closes.
pub fn cancel_folder_size_scan(seq: u64) {
    if has_folder_size_session(seq) {
        FOLDER_SIZE_GEN.fetch_add(1, Ordering::AcqRel);
    }
}

/// Returns the normalized label of a placeholder-only Folder size submenu in `entries`, if present.
pub(crate) fn folder_size_lazy_label_in(entries: &[MenuEntry]) -> Option<String> {
    let norm_target = normalize_label(crate::i18n::active_language().strings().menu_folder_size);
    for entry in entries {
        if let MenuEntry::Submenu {
            label, children, ..
        } = entry
            && normalize_label(label) == norm_target
            && matches!(
                children.as_slice(),
                [MenuEntry::Item {
                    id: 0,
                    disabled: true,
                    ..
                }]
            )
        {
            return Some(norm_target);
        }
    }
    None
}

pub fn is_folder_size_submenu_label(norm_label: &str) -> bool {
    norm_label == normalize_label(crate::i18n::active_language().strings().menu_folder_size)
}

pub(super) fn selection_has_scannable_folder(selected: &[PathBuf]) -> bool {
    selected
        .iter()
        .take(MAX_ATTR_INSPECT)
        .any(|p| p.parent().is_some() && p.is_dir())
}

pub(super) fn build_folder_size_placeholder_rows(opts: FolderSizeOptions) -> Vec<MenuEntry> {
    let s = crate::i18n::active_language().strings();
    let mut rows = Vec::new();
    if opts.show_size {
        rows.push(item(CMD_FOLDER_SIZE_BYTES, s.menu_attr_size, Some(s.menu_loading), true, "file-text"));
    }
    if opts.show_files {
        rows.push(item(CMD_FOLDER_SIZE_FILES, s.menu_folder_files, Some(s.menu_loading), true, "file"));
    }
    if opts.show_folders {
        rows.push(item(CMD_FOLDER_SIZE_FOLDERS, s.menu_folder_folders, Some(s.menu_loading), true, "folder"));
    }
    if opts.show_items {
        rows.push(item(CMD_FOLDER_SIZE_ITEMS, s.menu_folder_items, Some(s.menu_loading), true, "folder-open"));
    }
    rows
}

pub(super) fn append_folder_size_entries(entries: &mut Vec<MenuEntry>, selected: Option<&[PathBuf]>) {
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    if !opts.enabled || !opts.has_any_field() {
        return;
    }
    if let Some(sel) = selected
        && !selection_has_scannable_folder(sel)
    {
        return;
    }
    if opts.inline {
        entries.extend(build_folder_size_placeholder_rows(opts));
    } else {
        let s = crate::i18n::active_language().strings();
        entries.push(MenuEntry::Submenu {
            label: s.menu_folder_size.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("folder-open".into())),
            mnemonic: None,
            children: vec![loading_placeholder()],
        });
    }
}

/// Runs the lazy/inline folder-size scan for `seq` off the UI thread; returns `None` if canceled or stale.
pub fn compute_folder_size_entries(seq: u64) -> Option<Vec<MenuEntry>> {
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    if !opts.enabled || !opts.has_any_field() {
        return None;
    }
    let paths = {
        let g = ACTIVE_FOLDER_SIZE_TARGET.lock().ok()?;
        let (active_seq, paths) = g.as_ref()?;
        if *active_seq != seq {
            return None;
        }
        paths.clone()
    };
    let my_gen = FOLDER_SIZE_GEN.load(Ordering::Acquire);
    let stats = scan_paths_for_size(
        &paths,
        FOLDER_SIZE_MAX_ENTRIES,
        FOLDER_SIZE_MAX_DURATION,
        || FOLDER_SIZE_GEN.load(Ordering::Acquire) != my_gen,
    )?;
    if FOLDER_SIZE_GEN.load(Ordering::Acquire) != my_gen {
        return None;
    }
    if let Ok(mut g) = LAST_FOLDER_SIZE_STATS.lock() {
        *g = Some((seq, stats));
    }
    Some(build_folder_size_entries_from_stats(stats, opts))
}

pub(super) fn build_folder_size_entries_from_stats(
    stats: FolderSizeStats,
    opts: FolderSizeOptions,
) -> Vec<MenuEntry> {
    let s = crate::i18n::active_language().strings();
    let suffix = if stats.truncated { "+" } else { "" };
    let mut entries = Vec::new();
    if opts.show_size {
        let size_text = format!("{}{suffix}", format_file_size(stats.total_bytes));
        entries.push(item(
            CMD_FOLDER_SIZE_BYTES,
            s.menu_attr_size,
            Some(&size_text),
            false,
            "file-text",
        ));
    }
    if opts.show_files {
        let files_text = format!("{}{suffix}", format_bytes_with_commas(stats.files));
        entries.push(item(
            CMD_FOLDER_SIZE_FILES,
            s.menu_folder_files,
            Some(&files_text),
            false,
            "file",
        ));
    }
    if opts.show_folders {
        let folders_text = format!("{}{suffix}", format_bytes_with_commas(stats.folders));
        entries.push(item(
            CMD_FOLDER_SIZE_FOLDERS,
            s.menu_folder_folders,
            Some(&folders_text),
            false,
            "folder",
        ));
    }
    if opts.show_items {
        let items_text = format!(
            "{}{suffix}",
            format_bytes_with_commas(stats.files.saturating_add(stats.folders))
        );
        entries.push(item(
            CMD_FOLDER_SIZE_ITEMS,
            s.menu_folder_items,
            Some(&items_text),
            false,
            "folder-open",
        ));
    }
    if !opts.inline && (stats.truncated || stats.had_errors) {
        entries.push(MenuEntry::Separator);
        entries.push(MenuEntry::Item {
            id: 0,
            label: s.menu_folder_size_partial.into(),
            shortcut: None,
            disabled: true,
            checked: false,
            radio: false,
            icon: None,
            mnemonic: None,
        });
    }
    entries
}

pub(super) fn copy_folder_size_field(seq: u64, cmd: u32) {
    let stats = LAST_FOLDER_SIZE_STATS
        .lock()
        .ok()
        .and_then(|g| g.filter(|(s, _)| *s == seq).map(|(_, st)| st));
    let Some(stats) = stats else {
        return;
    };
    let text = match cmd {
        CMD_FOLDER_SIZE_BYTES => format_size_clipboard(stats.total_bytes),
        CMD_FOLDER_SIZE_FILES => format_bytes_with_commas(stats.files),
        CMD_FOLDER_SIZE_FOLDERS => format_bytes_with_commas(stats.folders),
        CMD_FOLDER_SIZE_ITEMS => {
            format_bytes_with_commas(stats.files.saturating_add(stats.folders))
        }
        _ => return,
    };
    set_clipboard_text(&text);
}

pub(super) struct FindHandleGuard(HANDLE);
impl Drop for FindHandleGuard {
    fn drop(&mut self) {
        let _ = unsafe { FindClose(self.0) };
    }
}

pub(super) fn win32_find_pattern(dir: &Path) -> Vec<u16> {
    let raw = dir.to_string_lossy();
    let trimmed = raw.trim_end_matches(['\\', '/']);
    let mut wide_str = if trimmed.len() >= 240
        && !trimmed.starts_with(r"\\?\")
        && trimmed.as_bytes().get(1) == Some(&b':')
    {
        format!(r"\\?\{trimmed}\*")
    } else {
        format!(r"{trimmed}\*")
    };
    wide_str.push('\0');
    wide_str.encode_utf16().collect()
}

pub(super) fn is_dot_or_dotdot(name_utf16: &[u16]) -> bool {
    name_utf16 == [b'.' as u16] || name_utf16 == [b'.' as u16, b'.' as u16]
}

pub(super) fn scan_paths_for_size(
    paths: &[PathBuf],
    max_entries: u64,
    max_duration: std::time::Duration,
    is_canceled: impl Fn() -> bool,
) -> Option<FolderSizeStats> {
    let started = std::time::Instant::now();
    let mut stats = FolderSizeStats::default();
    let mut seen: u64 = 0;
    let mut stack: Vec<PathBuf> = Vec::with_capacity(64);
    let multi = paths.len() > 1;

    for path in paths {
        if is_canceled() {
            return None;
        }
        let Some(data) = read_file_attr_data(path) else {
            stats.had_errors = true;
            continue;
        };
        if (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) != 0 {
            if multi {
                stats.folders = stats.folders.saturating_add(1);
            }
            if (data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0) == 0 {
                stack.push(path.clone());
            }
        } else {
            stats.files = stats.files.saturating_add(1);
            let bytes = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
            stats.total_bytes = stats.total_bytes.saturating_add(bytes);
        }
    }

    let mut find_data = WIN32_FIND_DATAW::default();
    while let Some(dir) = stack.pop() {
        if is_canceled() {
            return None;
        }
        if started.elapsed() >= max_duration {
            stats.truncated = true;
            break;
        }
        let pattern = win32_find_pattern(&dir);
        let handle = unsafe {
            FindFirstFileExW(
                PCWSTR(pattern.as_ptr()),
                FindExInfoBasic,
                (&raw mut find_data).cast(),
                FindExSearchNameMatch,
                None,
                FIND_FIRST_EX_LARGE_FETCH,
            )
        };
        let Ok(handle) = handle else {
            stats.had_errors = true;
            continue;
        };
        let _guard = FindHandleGuard(handle);
        loop {
            let name_len = find_data
                .cFileName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(find_data.cFileName.len());
            let name = &find_data.cFileName[..name_len];
            if !is_dot_or_dotdot(name) {
                seen = seen.saturating_add(1);
                if (seen & 0xFF) == 0 {
                    if is_canceled() {
                        return None;
                    }
                    if started.elapsed() >= max_duration {
                        stats.truncated = true;
                        break;
                    }
                }
                if seen > max_entries {
                    stats.truncated = true;
                    break;
                }
                let attrs = find_data.dwFileAttributes;
                if (attrs & FILE_ATTRIBUTE_DIRECTORY.0) != 0 {
                    stats.folders = stats.folders.saturating_add(1);
                    if (attrs & FILE_ATTRIBUTE_REPARSE_POINT.0) == 0 {
                        let child_name = String::from_utf16_lossy(name);
                        stack.push(dir.join(child_name));
                    }
                } else {
                    stats.files = stats.files.saturating_add(1);
                    let bytes =
                        ((find_data.nFileSizeHigh as u64) << 32) | (find_data.nFileSizeLow as u64);
                    stats.total_bytes = stats.total_bytes.saturating_add(bytes);
                }
            }
            if unsafe { FindNextFileW(handle, &raw mut find_data) }.is_err() {
                break;
            }
        }
        if stats.truncated {
            break;
        }
    }

    Some(stats)
}

