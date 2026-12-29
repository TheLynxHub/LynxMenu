use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FileAttrSummary {
    pub(super) inspected: usize,
    pub(super) all_mask: u32,
    pub(super) file_count: usize,
    pub(super) total_file_bytes: u64,
    pub(super) single_created: Option<FILETIME>,
    pub(super) single_modified: Option<FILETIME>,
    pub(super) single_accessed: Option<FILETIME>,
}

pub(super) fn read_file_attr_data(path: &Path) -> Option<WIN32_FILE_ATTRIBUTE_DATA> {
    let wide = wide_null(&path.to_string_lossy());
    let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
    unsafe {
        GetFileAttributesExW(
            PCWSTR(wide.as_ptr()),
            GetFileExInfoStandard,
            (&raw mut data).cast(),
        )
        .ok()?;
    }
    Some(data)
}

pub(super) fn inspect_file_attrs(selected: &[PathBuf]) -> FileAttrSummary {
    if selected.is_empty() || selected.len() > MAX_ATTR_INSPECT {
        return FileAttrSummary::default();
    }
    let mut summary = FileAttrSummary {
        all_mask: u32::MAX,
        ..Default::default()
    };
    for (idx, path) in selected.iter().enumerate() {
        let Some(data) = read_file_attr_data(path) else {
            continue;
        };
        summary.inspected += 1;
        summary.all_mask &= data.dwFileAttributes;
        if (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) == 0 {
            summary.file_count += 1;
            let bytes = ((data.nFileSizeHigh as u64) << 32) | (data.nFileSizeLow as u64);
            summary.total_file_bytes = summary.total_file_bytes.saturating_add(bytes);
        }
        if idx == 0 && selected.len() == 1 {
            summary.single_created = Some(data.ftCreationTime);
            summary.single_modified = Some(data.ftLastWriteTime);
            summary.single_accessed = Some(data.ftLastAccessTime);
        }
    }
    if summary.inspected == 0 {
        summary.all_mask = 0;
    }
    summary
}

pub(super) fn format_filetime_local(ft: FILETIME) -> Option<String> {
    if ft.dwLowDateTime == 0 && ft.dwHighDateTime == 0 {
        return None;
    }
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    unsafe {
        FileTimeToSystemTime(&ft, &raw mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &raw mut local).ok()?;
    }
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond
    ))
}

pub(super) fn format_bytes_with_commas(bytes: u64) -> String {
    let digits = bytes.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub(super) fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

pub(super) fn format_size_clipboard(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} bytes", format_bytes_with_commas(bytes))
    } else {
        format!(
            "{} ({} bytes)",
            format_file_size(bytes),
            format_bytes_with_commas(bytes)
        )
    }
}

pub(super) fn next_toggled_attr(all_have_flag: bool, current: u32, flag: u32) -> u32 {
    if all_have_flag {
        current & !flag
    } else {
        current | flag
    }
}

pub(super) fn build_file_attrs_submenu_from_summary(
    selected: &[PathBuf],
    opts: FileAttrOptions,
    summary: FileAttrSummary,
) -> Option<MenuEntry> {
    if !opts.enabled || selected.is_empty() || selected.iter().any(|p| p.parent().is_none()) {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    let has_flag = |flag: u32| summary.inspected > 0 && (summary.all_mask & flag) != 0;

    let mut children = vec![
        view_item(
            CMD_ATTR_HIDDEN,
            s.menu_attr_hidden,
            None,
            has_flag(FILE_ATTRIBUTE_HIDDEN.0),
            false,
            "sliders-horizontal",
        ),
        view_item(
            CMD_ATTR_SYSTEM,
            s.menu_attr_system,
            None,
            has_flag(FILE_ATTRIBUTE_SYSTEM.0),
            false,
            "important",
        ),
        view_item(
            CMD_ATTR_READONLY,
            s.menu_attr_readonly,
            None,
            has_flag(FILE_ATTRIBUTE_READONLY.0),
            false,
            "file",
        ),
        view_item(
            CMD_ATTR_ARCHIVE,
            s.menu_attr_archive,
            None,
            has_flag(FILE_ATTRIBUTE_ARCHIVE.0),
            false,
            "folder-archive",
        ),
    ];

    let mut info_rows = Vec::new();
    if opts.size && summary.file_count > 0 {
        let label = if selected.len() == 1 {
            s.menu_attr_size.to_string()
        } else {
            s.menu_attr_files_size_tpl
                .replace("{count}", &summary.file_count.to_string())
        };
        info_rows.push(item(
            CMD_ATTR_COPY_SIZE,
            &label,
            Some(&format_file_size(summary.total_file_bytes)),
            false,
            "file-text",
        ));
    }
    if opts.dates && selected.len() == 1 {
        if let Some(created) = summary.single_created.and_then(format_filetime_local) {
            info_rows.push(item(
                CMD_ATTR_COPY_CREATED,
                s.menu_attr_created,
                Some(&created),
                false,
                "clock",
            ));
        }
        if let Some(modified) = summary.single_modified.and_then(format_filetime_local) {
            info_rows.push(item(
                CMD_ATTR_COPY_MODIFIED,
                s.menu_attr_modified,
                Some(&modified),
                false,
                "clock",
            ));
        }
        if let Some(accessed) = summary.single_accessed.and_then(format_filetime_local) {
            info_rows.push(item(
                CMD_ATTR_COPY_ACCESSED,
                s.menu_attr_accessed,
                Some(&accessed),
                false,
                "clock",
            ));
        }
    }
    if !info_rows.is_empty() {
        children.push(MenuEntry::Separator);
        children.extend(info_rows);
    }

    if opts.touch {
        children.push(MenuEntry::Separator);
        children.push(item(
            CMD_ATTR_TOUCH,
            s.menu_attr_touch,
            None,
            false,
            "refresh-cw",
        ));
    }

    Some(MenuEntry::Submenu {
        label: s.menu_attr_submenu.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("sliders-horizontal".into())),
        mnemonic: None,
        children,
    })
}

pub(super) fn append_file_attrs_submenu(
    entries: &mut Vec<MenuEntry>,
    selected: &[PathBuf],
    opts: FileAttrOptions,
) {
    if !opts.enabled || selected.is_empty() || selected.iter().any(|p| p.parent().is_none()) {
        return;
    }
    let summary = inspect_file_attrs(selected);
    if let Some(submenu) = build_file_attrs_submenu_from_summary(selected, opts, summary) {
        entries.push(submenu);
    }
}

pub(super) fn toggle_file_attribute_paths(paths: &[PathBuf], flag: u32) -> usize {
    let mut current: Vec<(Vec<u16>, u32)> = Vec::with_capacity(paths.len());
    let mut all_have = true;
    for path in paths {
        let wide = wide_null(&path.to_string_lossy());
        let mut data = WIN32_FILE_ATTRIBUTE_DATA::default();
        let ok = unsafe {
            GetFileAttributesExW(
                PCWSTR(wide.as_ptr()),
                GetFileExInfoStandard,
                (&raw mut data).cast(),
            )
            .is_ok()
        };
        if !ok {
            continue;
        }
        if (data.dwFileAttributes & flag) == 0 {
            all_have = false;
        }
        current.push((wide, data.dwFileAttributes));
    }
    if current.is_empty() {
        return 0;
    }
    let mut updated = 0usize;
    for (wide, attrs) in current {
        let next = next_toggled_attr(all_have, attrs, flag);
        if next != attrs
            && unsafe { SetFileAttributesW(PCWSTR(wide.as_ptr()), FILE_FLAGS_AND_ATTRIBUTES(next)) }
                .is_ok()
        {
            updated += 1;
        }
    }
    updated
}

pub(super) fn notify_paths_changed(paths: &[PathBuf], event: windows::Win32::UI::Shell::SHCNE_ID) {
    for path in paths.iter().take(MAX_ATTR_INSPECT) {
        let wide = wide_null(&path.to_string_lossy());
        unsafe {
            SHChangeNotify(event, SHCNF_PATHW, Some(wide.as_ptr().cast()), None);
        }
    }
}

pub(super) fn toggle_file_attribute(target: &ExplorerTarget, flag: u32) {
    if toggle_file_attribute_paths(&target.selected, flag) > 0 {
        if target.selected.len() <= MAX_ATTR_INSPECT {
            notify_paths_changed(&target.selected, SHCNE_ATTRIBUTES);
        } else {
            send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        }
    }
}

pub(super) fn touch_modified_paths(paths: &[PathBuf]) -> usize {
    let now = unsafe { GetSystemTimeAsFileTime() };
    let mut updated = 0usize;
    for path in paths {
        let wide = wide_null(&path.to_string_lossy());
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                FILE_WRITE_ATTRIBUTES.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            )
        };
        let Ok(handle) = handle else {
            continue;
        };
        if unsafe { SetFileTime(handle, None, None, Some(&now)) }.is_ok() {
            updated += 1;
        }
        let _ = unsafe { CloseHandle(handle) };
    }
    updated
}

pub(super) fn touch_selected_modified(target: &ExplorerTarget) {
    if touch_modified_paths(&target.selected) > 0 {
        if target.selected.len() <= MAX_ATTR_INSPECT {
            notify_paths_changed(&target.selected, SHCNE_UPDATEITEM);
        } else {
            send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        }
    }
}

pub(super) fn copy_file_timestamp(target: &ExplorerTarget, cmd: u32) {
    let Some(path) = target.selected.first() else {
        return;
    };
    let Some(data) = read_file_attr_data(path) else {
        return;
    };
    let ft = match cmd {
        CMD_ATTR_COPY_CREATED => data.ftCreationTime,
        CMD_ATTR_COPY_MODIFIED => data.ftLastWriteTime,
        CMD_ATTR_COPY_ACCESSED => data.ftLastAccessTime,
        _ => return,
    };
    if let Some(formatted) = format_filetime_local(ft) {
        set_clipboard_text(&formatted);
    }
}

pub(super) fn copy_selected_size(target: &ExplorerTarget) {
    let summary = inspect_file_attrs(&target.selected);
    if summary.file_count > 0 {
        set_clipboard_text(&format_size_clipboard(summary.total_file_bytes));
    }
}

pub(super) fn create_quick_blank_file(target: &ExplorerTarget, backend: &ShellBackend, ext: &str) {
    let stem = format!("New {}", ext.trim_start_matches('.').to_uppercase());
    if let Some(created) = crate::shell_new::create_blank_file(&target.folder, &stem, ext) {
        backend.select_and_rename(target.clone(), created);
    } else {
        send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
    }
}

pub fn append_quick_new_templates_if_enabled(children: &mut Vec<MenuEntry>) {
    let opts = QuickUtilOptions::from_bits(EXTRA_QUICK_UTILS.load(Ordering::Acquire));
    if !opts.enabled || !opts.new_templates {
        return;
    }
    if children
        .iter()
        .any(|e| matches!(e, MenuEntry::Item { id: CMD_NEW_DATED_FOLDER, .. }))
    {
        return;
    }
    let direct_new = crate::shell_new::cached_or_refresh();
    append_quick_new_templates(children, &direct_new.types);
}

pub(super) fn append_quick_new_templates(children: &mut Vec<MenuEntry>, existing: &[crate::shell_new::NewType]) {
    let s = crate::i18n::active_language().strings();
    let has_ext = |ext: &str| existing.iter().any(|t| t.ext.eq_ignore_ascii_case(ext));
    let mut extras = vec![item(
        CMD_NEW_DATED_FOLDER,
        s.menu_util_dated_folder,
        Some(&crate::shell_new::today_ymd()),
        false,
        "folder-plus",
    )];
    for (id, ext, label) in [
        (CMD_NEW_BLANK_TXT, ".txt", s.menu_util_new_txt),
        (CMD_NEW_BLANK_JSON, ".json", s.menu_util_new_json),
        (CMD_NEW_BLANK_XML, ".xml", s.menu_util_new_xml),
        (CMD_NEW_BLANK_HTML, ".html", s.menu_util_new_html),
    ] {
        if !has_ext(ext) {
            extras.push(item(id, label, Some(ext), false, "file-text"));
        }
    }
    if !extras.is_empty() {
        children.push(MenuEntry::Separator);
        children.extend(extras);
    }
}

pub(super) fn is_com_library_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("ocx"))
}

pub(super) fn all_com_libraries(paths: &[PathBuf]) -> bool {
    !paths.is_empty()
        && paths
            .iter()
            .take(MAX_ATTR_INSPECT)
            .all(|p| is_com_library_path(p) && p.is_file())
}

pub(super) fn append_quick_util_item_entries(
    entries: &mut Vec<MenuEntry>,
    selected: &[PathBuf],
    opts: QuickUtilOptions,
) {
    if !opts.enabled || selected.is_empty() || selected.iter().any(|p| p.parent().is_none()) {
        return;
    }
    let s = crate::i18n::active_language().strings();
    if opts.change_ext && selected.iter().take(MAX_ATTR_INSPECT).any(|p| p.is_file()) {
        entries.push(item(
            CMD_CHANGE_EXT,
            s.menu_util_change_ext,
            None,
            false,
            "pencil",
        ));
    }
    if opts.reg_dll && all_com_libraries(selected) {
        entries.push(item(
            CMD_REG_DLL,
            s.menu_util_reg_dll,
            None,
            false,
            "settings",
        ));
        entries.push(item(
            CMD_UNREG_DLL,
            s.menu_util_unreg_dll,
            None,
            false,
            "ban",
        ));
    }
    if opts.unblock_file && selected.iter().take(MAX_ATTR_INSPECT).any(|p| is_file_blocked(p)) {
        entries.push(item(
            CMD_UNBLOCK_FILE,
            s.menu_util_unblock_file,
            None,
            false,
            "check",
        ));
    }
    if opts.take_ownership {
        entries.push(item(
            CMD_TAKE_OWNERSHIP,
            s.menu_util_take_ownership,
            None,
            false,
            "important",
        ));
    }
}

pub(super) fn is_internet_zone_identifier(bytes: &[u8]) -> bool {
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        if let Some((key, val)) = line.trim().split_once('=')
            && key.trim().eq_ignore_ascii_case("ZoneId")
            && let Ok(zone_id) = val.trim().parse::<u32>()
        {
            return zone_id >= 3;
        }
    }
    false
}

pub(super) fn is_file_blocked(path: &Path) -> bool {
    if path.parent().is_none() {
        return false;
    }
    let ads = format!("{}:Zone.Identifier", path.to_string_lossy());
    let ads_w = wide_null(&ads);
    let attrs = unsafe { GetFileAttributesW(PCWSTR(ads_w.as_ptr())) };
    if attrs == INVALID_FILE_ATTRIBUTES || !path.is_file() {
        return false;
    }
    let Ok(mut file) = std::fs::File::open(&ads) else {
        return false;
    };
    let mut buf = [0u8; 512];
    let Ok(n) = std::io::Read::read(&mut file, &mut buf) else {
        return false;
    };
    is_internet_zone_identifier(&buf[..n])
}

pub(super) fn unblock_file_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut unblocked = Vec::new();
    for path in paths {
        if !is_file_blocked(path) {
            continue;
        }
        let path_w = wide_null(&path.to_string_lossy());
        let ads_w = wide_null(&format!("{}:Zone.Identifier", path.to_string_lossy()));
        let orig_attrs = unsafe { GetFileAttributesW(PCWSTR(path_w.as_ptr())) };
        let was_readonly =
            orig_attrs != INVALID_FILE_ATTRIBUTES && (orig_attrs & FILE_ATTRIBUTE_READONLY.0) != 0;
        if was_readonly {
            let _ = unsafe {
                SetFileAttributesW(
                    PCWSTR(path_w.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(orig_attrs & !FILE_ATTRIBUTE_READONLY.0),
                )
            };
        }
        let deleted = unsafe { DeleteFileW(PCWSTR(ads_w.as_ptr())) }.is_ok();
        if was_readonly {
            let _ = unsafe {
                SetFileAttributesW(
                    PCWSTR(path_w.as_ptr()),
                    FILE_FLAGS_AND_ATTRIBUTES(orig_attrs),
                )
            };
        }
        if deleted {
            unblocked.push(path.clone());
        }
    }
    unblocked
}

pub(super) fn unblock_selected_files(target: &ExplorerTarget) {
    let unblocked = unblock_file_paths(&target.selected);
    if !unblocked.is_empty() {
        if unblocked.len() <= MAX_ATTR_INSPECT {
            notify_paths_changed(&unblocked, SHCNE_UPDATEITEM);
        } else {
            send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
        }
    }
}

pub fn validate_extension_input(raw: &str) -> Result<String, ()> {
    let trimmed = raw.trim().trim_start_matches('.');
    if trimmed
        .chars()
        .any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
    {
        return Err(());
    }
    Ok(trimmed.to_string())
}

pub(super) fn target_path_with_extension(path: &Path, clean_ext: &str) -> Option<PathBuf> {
    let _ = path.file_name()?;
    let stem = path.file_stem()?.to_string_lossy();
    let new_name = if clean_ext.is_empty() {
        stem.into_owned()
    } else {
        format!("{stem}.{clean_ext}")
    };
    let next = path.with_file_name(new_name);
    (next != path).then_some(next)
}

pub fn change_extension_paths(paths: &[PathBuf], clean_ext: &str) -> Vec<(PathBuf, PathBuf)> {
    let mut renamed = Vec::new();
    for path in paths {
        if !path.is_file() {
            continue;
        }
        let Some(next) = target_path_with_extension(path, clean_ext) else {
            continue;
        };
        // Never overwrite an existing file when changing extensions.
        if next.exists() {
            continue;
        }
        if std::fs::rename(path, &next).is_ok() {
            renamed.push((path.clone(), next));
        }
    }
    renamed
}

pub fn change_selected_extension(target: &ExplorerTarget, clean_ext: &str) {
    let renamed = change_extension_paths(&target.selected, clean_ext);
    if renamed.is_empty() {
        return;
    }
    if renamed.len() <= MAX_ATTR_INSPECT {
        for (old_path, new_path) in &renamed {
            let old_w = wide_null(&old_path.to_string_lossy());
            let new_w = wide_null(&new_path.to_string_lossy());
            unsafe {
                SHChangeNotify(
                    SHCNE_RENAMEITEM,
                    SHCNF_PATHW,
                    Some(old_w.as_ptr().cast()),
                    Some(new_w.as_ptr().cast()),
                );
            }
        }
    } else {
        send_explorer_cmd(target, FCIDM_SHVIEW_REFRESH);
    }
}

pub(super) fn open_folder_options() {
    let _ = std::process::Command::new("rundll32.exe")
        .arg("shell32.dll,Options_RunDLL")
        .arg("0")
        .spawn();
}

pub(super) fn shell_exec_runas(program: PCWSTR, args: &str) {
    let args_w = wide_null(args);
    with_com_sta(|| unsafe {
        let _ = ShellExecuteW(
            None,
            w!("runas"),
            program,
            PCWSTR(args_w.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    });
}

pub(super) fn build_take_ownership_args(paths: &[PathBuf]) -> Option<String> {
    let mut cmds = Vec::new();
    for path in paths {
        if path.parent().is_none() {
            continue;
        }
        let escaped = path.to_string_lossy().replace('"', "");
        if path.is_dir() {
            cmds.push(format!(
                "takeown /f \"{escaped}\" /a /r /d y && icacls \"{escaped}\" /grant *S-1-5-32-544:F /t /c"
            ));
        } else {
            cmds.push(format!(
                "takeown /f \"{escaped}\" /a && icacls \"{escaped}\" /grant *S-1-5-32-544:F /c"
            ));
        }
    }
    if cmds.is_empty() {
        return None;
    }
    Some(format!("/c \"({}) || pause\"", cmds.join(" & ")))
}

pub(super) fn take_ownership_elevated(paths: &[PathBuf]) {
    if let Some(args) = build_take_ownership_args(paths) {
        shell_exec_runas(w!("cmd.exe"), &args);
    }
}

pub(super) fn build_regsvr32_args(paths: &[PathBuf], unregister: bool) -> Option<String> {
    let quoted: Vec<String> = paths
        .iter()
        .filter(|p| is_com_library_path(p))
        .map(|p| format!("\"{}\"", p.to_string_lossy().replace('"', "")))
        .collect();
    if quoted.is_empty() {
        return None;
    }
    if unregister {
        Some(format!("/u {}", quoted.join(" ")))
    } else {
        Some(quoted.join(" "))
    }
}

pub(super) fn regsvr32_elevated(paths: &[PathBuf], unregister: bool) {
    if let Some(args) = build_regsvr32_args(paths, unregister) {
        shell_exec_runas(w!("regsvr32.exe"), &args);
    }
}

