use super::*;

pub(super) static FALLBACK_MSG_ID: AtomicU32 = AtomicU32::new(0);
pub(super) static TERMINAL_ICON_CACHE: Mutex<TerminalIconCache> = Mutex::new(TerminalIconCache::Uninit);
pub(super) static TERMINAL_ICON_SAVED: AtomicBool = AtomicBool::new(false);
pub(super) static EXTRA_VIEW_TOGGLES: AtomicU8 = AtomicU8::new(0);
pub(super) static EXTRA_COPY_PATH_SUBMENU: AtomicBool = AtomicBool::new(false);
pub(super) static EXTRA_COPY_PATH_DEFAULT: AtomicU8 = AtomicU8::new(0);
pub(super) static EXTRA_COPY_PATH_DEV_FORMATS: AtomicBool = AtomicBool::new(false);
pub(super) static EXTRA_COPY_RELATIVE_PATH: AtomicBool = AtomicBool::new(false);
pub(super) static EXTRA_COPY_FILE_HASH: AtomicBool = AtomicBool::new(false);
pub(super) static EXTRA_COPY_FILE_CONTENTS: AtomicBool = AtomicBool::new(false);
pub(super) static EXTRA_FOLDER_SIZE: AtomicU8 = AtomicU8::new(0);
pub(super) static FOLDER_SIZE_GEN: AtomicU64 = AtomicU64::new(0);
pub(super) static ACTIVE_FOLDER_SIZE_TARGET: Mutex<Option<(u64, Vec<PathBuf>)>> = Mutex::new(None);
pub(super) static LAST_FOLDER_SIZE_STATS: Mutex<Option<(u64, FolderSizeStats)>> = Mutex::new(None);
pub(super) static HASH_JOB_GEN: AtomicU64 = AtomicU64::new(0);
pub(super) const SLOW_HASH_NOTIFY_DELAY: std::time::Duration = std::time::Duration::from_millis(350);
pub(super) const HASH_PROGRESS_THROTTLE: std::time::Duration = std::time::Duration::from_millis(45);

/// Cancels any currently running background file-hash job.
pub fn cancel_active_hash() {
    HASH_JOB_GEN.fetch_add(1, Ordering::AcqRel);
}
pub(super) static EXTRA_QUICK_SELECT: AtomicU8 = AtomicU8::new(0);
pub(super) static EXTRA_FILE_ATTRS: AtomicU8 = AtomicU8::new(0);
pub(super) static EXTRA_QUICK_UTILS: AtomicU8 = AtomicU8::new(0);

pub fn is_go_to_cmd(id: u32) -> bool {
    crate::shell_go_to::is_go_to_cmd(id)
}

pub fn build_go_to_submenu(for_taskbar: bool) -> Option<MenuEntry> {
    crate::shell_go_to::build_submenu(for_taskbar, false, false, None)
}

pub(crate) fn navigate_explorer_tab(target_defview: isize, dest: &str) -> bool {
    if target_defview == 0 {
        return false;
    }
    let target_hwnd = HWND(target_defview as *mut _);
    let dest = dest.to_string();
    with_com_sta(|| {
        let Some(sw) = create_shell_windows() else {
            return false;
        };
        let Ok(count) = (unsafe { sw.Count() }) else {
            return false;
        };
        for i in 0..count {
            let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
                continue;
            };
            let Ok(sp) = disp.cast::<IServiceProvider>() else {
                continue;
            };
            let Ok(browser) =
                (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) })
            else {
                continue;
            };
            let Ok(shell_view) = (unsafe { browser.QueryActiveShellView() }) else {
                continue;
            };
            if let Ok(view_hwnd) = unsafe { shell_view.GetWindow() }
                && view_hwnd == target_hwnd
                && let Ok(wb) = disp.cast::<IWebBrowser2>()
            {
                let url = VARIANT::from(BSTR::from(dest.as_str()));
                let empty = VARIANT::default();
                let res = unsafe {
                    wb.Navigate2(
                        &raw const url,
                        Some(&raw const empty),
                        Some(&raw const empty),
                        Some(&raw const empty),
                        Some(&raw const empty),
                    )
                };
                return res.is_ok();
            }
        }
        false
    })
}

pub fn execute_go_to_command(id: u32, target: Option<&ExplorerTarget>) {
    crate::shell_go_to::execute_command(id, target);
}

pub(super) const UTIL_ENABLED: u8 = 1 << 0;
pub(super) const UTIL_CHANGE_EXT: u8 = 1 << 1;
pub(super) const UTIL_NEW_TEMPLATES: u8 = 1 << 2;
pub(super) const UTIL_FOLDER_OPTIONS: u8 = 1 << 3;
pub(super) const UTIL_TAKE_OWNERSHIP: u8 = 1 << 4;
pub(super) const UTIL_REG_DLL: u8 = 1 << 5;
pub(super) const UTIL_UNBLOCK_FILE: u8 = 1 << 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct QuickUtilOptions {
    pub(super) enabled: bool,
    pub(super) change_ext: bool,
    pub(super) new_templates: bool,
    pub(super) folder_options: bool,
    pub(super) take_ownership: bool,
    pub(super) reg_dll: bool,
    pub(super) unblock_file: bool,
}

impl QuickUtilOptions {
    pub(super) fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & UTIL_ENABLED) != 0,
            change_ext: (bits & UTIL_CHANGE_EXT) != 0,
            new_templates: (bits & UTIL_NEW_TEMPLATES) != 0,
            folder_options: (bits & UTIL_FOLDER_OPTIONS) != 0,
            take_ownership: (bits & UTIL_TAKE_OWNERSHIP) != 0,
            reg_dll: (bits & UTIL_REG_DLL) != 0,
            unblock_file: (bits & UTIL_UNBLOCK_FILE) != 0,
        }
    }
}

pub fn set_extra_quick_utils(
    enabled: bool,
    change_ext: bool,
    new_templates: bool,
    folder_options: bool,
    take_ownership: bool,
    reg_dll: bool,
    unblock_file: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= UTIL_ENABLED;
    }
    if change_ext {
        bits |= UTIL_CHANGE_EXT;
    }
    if new_templates {
        bits |= UTIL_NEW_TEMPLATES;
    }
    if folder_options {
        bits |= UTIL_FOLDER_OPTIONS;
    }
    if take_ownership {
        bits |= UTIL_TAKE_OWNERSHIP;
    }
    if reg_dll {
        bits |= UTIL_REG_DLL;
    }
    if unblock_file {
        bits |= UTIL_UNBLOCK_FILE;
    }
    EXTRA_QUICK_UTILS.store(bits, Ordering::Release);
}

pub(super) const FILE_ATTRS_ENABLED: u8 = 1 << 0;
pub(super) const FILE_ATTRS_DATES: u8 = 1 << 1;
pub(super) const FILE_ATTRS_TOUCH: u8 = 1 << 2;
pub(super) const FILE_ATTRS_SIZE: u8 = 1 << 3;
pub(super) const MAX_ATTR_INSPECT: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FileAttrOptions {
    pub(super) enabled: bool,
    pub(super) dates: bool,
    pub(super) touch: bool,
    pub(super) size: bool,
}

impl FileAttrOptions {
    pub(super) fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & FILE_ATTRS_ENABLED) != 0,
            dates: (bits & FILE_ATTRS_DATES) != 0,
            touch: (bits & FILE_ATTRS_TOUCH) != 0,
            size: (bits & FILE_ATTRS_SIZE) != 0,
        }
    }
}

pub fn set_extra_file_attrs(enabled: bool, dates: bool, touch: bool, size: bool) {
    let mut bits = 0u8;
    if enabled {
        bits |= FILE_ATTRS_ENABLED;
    }
    if dates {
        bits |= FILE_ATTRS_DATES;
    }
    if touch {
        bits |= FILE_ATTRS_TOUCH;
    }
    if size {
        bits |= FILE_ATTRS_SIZE;
    }
    EXTRA_FILE_ATTRS.store(bits, Ordering::Release);
}

pub(super) const QUICK_SELECT_ENABLED: u8 = 1 << 0;
pub(super) const QUICK_SELECT_INLINE: u8 = 1 << 1;
pub(super) const QUICK_SELECT_SAME_TYPE: u8 = 1 << 2;
pub(super) const QUICK_SELECT_DESKTOP: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct QuickSelectOptions {
    pub(super) enabled: bool,
    pub(super) inline: bool,
    pub(super) same_type: bool,
    pub(super) desktop: bool,
}

impl QuickSelectOptions {
    pub(super) fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & QUICK_SELECT_ENABLED) != 0,
            inline: (bits & QUICK_SELECT_INLINE) != 0,
            same_type: (bits & QUICK_SELECT_SAME_TYPE) != 0,
            desktop: (bits & QUICK_SELECT_DESKTOP) != 0,
        }
    }
}

pub fn set_extra_quick_select(
    enabled: bool,
    style: crate::config::SelectMenuStyle,
    same_type: bool,
    desktop: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= QUICK_SELECT_ENABLED;
    }
    if style == crate::config::SelectMenuStyle::Inline {
        bits |= QUICK_SELECT_INLINE;
    }
    if same_type {
        bits |= QUICK_SELECT_SAME_TYPE;
    }
    if desktop {
        bits |= QUICK_SELECT_DESKTOP;
    }
    EXTRA_QUICK_SELECT.store(bits, Ordering::Release);
}

pub(super) const VIEW_TOGGLE_ENABLED: u8 = 1 << 0;
pub(super) const VIEW_TOGGLE_SYSTEM_FILES: u8 = 1 << 1;
pub(super) const VIEW_TOGGLE_DESKTOP: u8 = 1 << 2;
pub(super) const VIEW_TOGGLE_CHECKBOXES: u8 = 1 << 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ViewToggleOptions {
    pub(super) enabled: bool,
    pub(super) system_files: bool,
    pub(super) desktop: bool,
    pub(super) checkboxes: bool,
}

impl ViewToggleOptions {
    pub(super) fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & VIEW_TOGGLE_ENABLED) != 0,
            system_files: (bits & VIEW_TOGGLE_SYSTEM_FILES) != 0,
            desktop: (bits & VIEW_TOGGLE_DESKTOP) != 0,
            checkboxes: (bits & VIEW_TOGGLE_CHECKBOXES) != 0,
        }
    }
}

pub fn set_extra_view_toggles(
    enabled: bool,
    system_files: bool,
    desktop: bool,
    checkboxes: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= VIEW_TOGGLE_ENABLED;
    }
    if system_files {
        bits |= VIEW_TOGGLE_SYSTEM_FILES;
    }
    if desktop {
        bits |= VIEW_TOGGLE_DESKTOP;
    }
    if checkboxes {
        bits |= VIEW_TOGGLE_CHECKBOXES;
    }
    EXTRA_VIEW_TOGGLES.store(bits, Ordering::Release);
}

pub fn set_extra_copy_path(
    enabled: bool,
    default_format: crate::config::CopyPathFormat,
    dev_formats: bool,
) {
    let fmt = match default_format {
        crate::config::CopyPathFormat::Quoted => 0,
        crate::config::CopyPathFormat::Unquoted => 1,
        crate::config::CopyPathFormat::ForwardSlashes => 2,
    };
    EXTRA_COPY_PATH_SUBMENU.store(enabled, Ordering::Release);
    EXTRA_COPY_PATH_DEFAULT.store(fmt, Ordering::Release);
    EXTRA_COPY_PATH_DEV_FORMATS.store(dev_formats, Ordering::Release);
}

pub fn is_copy_path_submenu_enabled() -> bool {
    EXTRA_COPY_PATH_SUBMENU.load(Ordering::Acquire)
}

pub fn is_copy_path_submenu_label(label: &str) -> bool {
    crate::config::normalize_item_key(label) == "copy as path"
}

pub fn set_extra_copy_relative_path(enabled: bool) {
    EXTRA_COPY_RELATIVE_PATH.store(enabled, Ordering::Release);
}

pub fn set_extra_copy_file_hash(enabled: bool) {
    EXTRA_COPY_FILE_HASH.store(enabled, Ordering::Release);
}

pub fn set_extra_copy_file_contents(enabled: bool) {
    EXTRA_COPY_FILE_CONTENTS.store(enabled, Ordering::Release);
}

pub(super) const FOLDER_SIZE_ENABLED: u8 = 1 << 0;
pub(super) const FOLDER_SIZE_INLINE: u8 = 1 << 1;
pub(super) const FOLDER_SIZE_SHOW_SIZE: u8 = 1 << 2;
pub(super) const FOLDER_SIZE_SHOW_FILES: u8 = 1 << 3;
pub(super) const FOLDER_SIZE_SHOW_FOLDERS: u8 = 1 << 4;
pub(super) const FOLDER_SIZE_SHOW_ITEMS: u8 = 1 << 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FolderSizeOptions {
    pub(super) enabled: bool,
    pub(super) inline: bool,
    pub(super) show_size: bool,
    pub(super) show_files: bool,
    pub(super) show_folders: bool,
    pub(super) show_items: bool,
}

impl FolderSizeOptions {
    pub(super) fn from_bits(bits: u8) -> Self {
        Self {
            enabled: (bits & FOLDER_SIZE_ENABLED) != 0,
            inline: (bits & FOLDER_SIZE_INLINE) != 0,
            show_size: (bits & FOLDER_SIZE_SHOW_SIZE) != 0,
            show_files: (bits & FOLDER_SIZE_SHOW_FILES) != 0,
            show_folders: (bits & FOLDER_SIZE_SHOW_FOLDERS) != 0,
            show_items: (bits & FOLDER_SIZE_SHOW_ITEMS) != 0,
        }
    }

    pub(super) fn has_any_field(self) -> bool {
        self.show_size || self.show_files || self.show_folders || self.show_items
    }
}

pub fn set_extra_folder_size(
    enabled: bool,
    style: crate::config::SelectMenuStyle,
    show_size: bool,
    show_files: bool,
    show_folders: bool,
    show_items: bool,
) {
    let mut bits = 0u8;
    if enabled {
        bits |= FOLDER_SIZE_ENABLED;
    }
    if style == crate::config::SelectMenuStyle::Inline {
        bits |= FOLDER_SIZE_INLINE;
    }
    if show_size {
        bits |= FOLDER_SIZE_SHOW_SIZE;
    }
    if show_files {
        bits |= FOLDER_SIZE_SHOW_FILES;
    }
    if show_folders {
        bits |= FOLDER_SIZE_SHOW_FOLDERS;
    }
    if show_items {
        bits |= FOLDER_SIZE_SHOW_ITEMS;
    }
    EXTRA_FOLDER_SIZE.store(bits, Ordering::Release);
    if !enabled {
        FOLDER_SIZE_GEN.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut g) = ACTIVE_FOLDER_SIZE_TARGET.lock() {
            *g = None;
        }
        if let Ok(mut g) = LAST_FOLDER_SIZE_STATS.lock() {
            *g = None;
        }
    }
}

pub fn is_folder_size_inline_enabled() -> bool {
    let opts = FolderSizeOptions::from_bits(EXTRA_FOLDER_SIZE.load(Ordering::Acquire));
    opts.enabled && opts.inline && opts.has_any_field()
}

pub fn has_folder_size_session(seq: u64) -> bool {
    ACTIVE_FOLDER_SIZE_TARGET
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|(s, _)| *s == seq))
        .unwrap_or(false)
}

