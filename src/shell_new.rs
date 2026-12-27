//! Direct "New" file types from `HKCR` (`ShellNew`) and packaged app manifests.
//! Scanned on a background thread and cached for 10 minutes so the **New** submenu opens
//! immediately with Folder, Shortcut, and installed file types without blocking on Explorer.

use std::io::Write as _;
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lynxmenu_protocol::{MenuEntry, MenuIcon};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::HKEY_CLASSES_ROOT;
use windows::Win32::UI::Shell::{
    ExtractIconExW, SHCNE_CREATE, SHCNE_MKDIR, SHCNF_FLUSH, SHCNF_PATHW, SHChangeNotify,
    SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES,
    SHGetFileInfoW, SHLoadIndirectString,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
use windows::core::PCWSTR;

use crate::shell_menu::{CMD_NEW_FOLDER, CMD_NEW_SHORTCUT, CMD_NEW_TYPE_BASE, hicon_to_ico, wide_null};
use crate::shell_sources;

const KEPT_FOR: Duration = Duration::from_secs(600);
const LINK_WIZARD: &str = r"%SystemRoot%\system32\rundll32.exe appwiz.cpl,NewLinkHere %1";
const LEFT_OUT: &[&str] = &[".url", ".library-ms"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewFill {
    Empty,
    Template(PathBuf),
    Data(Vec<u8>),
    Command(String),
}

#[derive(Clone, Debug)]
pub struct NewType {
    pub ext: String,
    pub label: String,
    pub item_name: Option<String>,
    pub fill: NewFill,
    pub icon: Option<MenuIcon>,
}

#[derive(Clone, Debug, Default)]
pub struct NewTypes {
    pub types: Vec<NewType>,
    pub shortcut: Option<NewType>,
    pub folder_icon: Option<MenuIcon>,
}

struct CacheState {
    list: NewTypes,
    read_at: Option<Instant>,
}

static CACHE: Mutex<Option<CacheState>> = Mutex::new(None);
static SCANNING: AtomicBool = AtomicBool::new(false);

/// Clears cached `New` menu templates from memory so the next open rescans them.
pub(crate) fn clear_cache() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
}

/// Returns the cached `NewTypes` immediately and refreshes on a background thread if missing or
/// older than 10 minutes. Never blocks.
pub fn cached_or_refresh() -> NewTypes {
    if crate::shell_host::is_host() {
        return NewTypes::default();
    }
    let (list, stale) = match CACHE.lock() {
        Ok(guard) => match guard.as_ref() {
            Some(state) => (
                state.list.clone(),
                state.read_at.is_none_or(|t| t.elapsed() >= KEPT_FOR),
            ),
            None => (NewTypes::default(), true),
        },
        Err(_) => (NewTypes::default(), false),
    };
    if stale && !SCANNING.swap(true, Ordering::AcqRel) {
        let _ = std::thread::Builder::new()
            .name("lynxmenu-shell-new-scan".into())
            .spawn(|| {
                let scanned = scan_all();
                if let Ok(mut guard) = CACHE.lock() {
                    *guard = Some(CacheState {
                        list: scanned,
                        read_at: Some(Instant::now()),
                    });
                }
                SCANNING.store(false, Ordering::Release);
            });
    }
    list
}

/// Builds the instant `New ›` submenu rows: Folder, Shortcut, separator, installed file types.
pub fn build_submenu_children(list: &NewTypes) -> Vec<MenuEntry> {
    let s = crate::i18n::active_language().strings();
    let mut rows = Vec::with_capacity(list.types.len() + 3);
    rows.push(MenuEntry::Item {
        id: CMD_NEW_FOLDER,
        label: s.menu_new_folder.into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: list
            .folder_icon
            .clone()
            .or_else(|| Some(MenuIcon::Named("folder-plus".into()))),
        mnemonic: Some('f'),
    });
    rows.push(MenuEntry::Item {
        id: CMD_NEW_SHORTCUT,
        label: s.menu_new_shortcut.into(),
        shortcut: None,
        disabled: false,
        checked: false,
        radio: false,
        icon: list
            .shortcut
            .as_ref()
            .and_then(|s| s.icon.clone())
            .or_else(|| Some(MenuIcon::Named("link".into()))),
        mnemonic: Some('s'),
    });
    if !list.types.is_empty() {
        rows.push(MenuEntry::Separator);
        for (idx, t) in list.types.iter().enumerate() {
            rows.push(MenuEntry::Item {
                id: CMD_NEW_TYPE_BASE.saturating_add(idx as u32),
                label: t.label.clone(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: t
                    .icon
                    .clone()
                    .or_else(|| Some(MenuIcon::Named("file-plus".into()))),
                mnemonic: None,
            });
        }
    }
    rows
}

/// Creates a new folder inside `parent` with a unique name (`New folder`, `New folder (2)`, ...).
pub fn create_new_folder(parent: &Path) -> Option<PathBuf> {
    let path = unique_path(parent, "New folder", "");
    std::fs::create_dir(&path).ok()?;
    notify_shell_created(&path, true);
    Some(path)
}

/// Returns today's local date formatted as `YYYY-MM-DD`.
pub fn today_ymd() -> String {
    let st = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
}

/// Creates a new folder named after today's local date (`YYYY-MM-DD`, `YYYY-MM-DD (2)`, ...).
pub fn create_dated_folder(parent: &Path) -> Option<PathBuf> {
    let path = unique_path(parent, &today_ymd(), "");
    std::fs::create_dir(&path).ok()?;
    notify_shell_created(&path, true);
    Some(path)
}

/// Creates a blank file with a unique name inside `parent` (e.g. `New file.json`).
pub fn create_blank_file(parent: &Path, stem: &str, ext: &str) -> Option<PathBuf> {
    let dot_ext = if ext.starts_with('.') {
        ext.to_string()
    } else {
        format!(".{ext}")
    };
    let path = unique_path(parent, &sanitize_filename(stem), &dot_ext);
    std::fs::File::create_new(&path).ok()?;
    notify_shell_created(&path, false);
    Some(path)
}

/// Creates a new shortcut via Windows' shortcut wizard in `parent`.
pub fn create_new_shortcut(parent: &Path) -> Option<PathBuf> {
    let list = cached_or_refresh();
    let kind = list.shortcut.unwrap_or_else(default_shortcut);
    create_new_of_type(parent, &kind)
}

/// Creates a new file from a cached `NewType` index (`id - CMD_NEW_TYPE_BASE`).
pub fn create_new_type_by_index(parent: &Path, idx: usize) -> Option<PathBuf> {
    let list = cached_or_refresh();
    let kind = list.types.get(idx)?;
    create_new_of_type(parent, kind)
}

fn create_new_of_type(parent: &Path, kind: &NewType) -> Option<PathBuf> {
    let base = kind
        .item_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| sanitize_filename(s))
        .unwrap_or_else(|| format!("New {}", sanitize_filename(&kind.label)));
    let path = unique_path(parent, &base, &kind.ext);
    match &kind.fill {
        NewFill::Empty => {
            std::fs::File::create_new(&path).ok()?;
            notify_shell_created(&path, false);
        }
        NewFill::Data(bytes) => {
            let mut f = std::fs::File::create_new(&path).ok()?;
            f.write_all(bytes).ok()?;
            notify_shell_created(&path, false);
        }
        NewFill::Template(tpl) => {
            let bytes = std::fs::read(tpl).ok()?;
            let mut f = std::fs::File::create_new(&path).ok()?;
            f.write_all(&bytes).ok()?;
            notify_shell_created(&path, false);
        }
        NewFill::Command(cmd) => {
            std::fs::File::create_new(&path).ok()?;
            if !run_shell_new_command(cmd, &path) {
                let _ = std::fs::remove_file(&path);
                return None;
            }
        }
    }
    Some(path)
}

fn unique_path(parent: &Path, base: &str, ext: &str) -> PathBuf {
    let first = parent.join(format!("{base}{ext}"));
    if !first.exists() {
        return first;
    }
    for n in 2..=9999 {
        let candidate = parent.join(format!("{base} ({n}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{base} (new){ext}"))
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "File".into()
    } else {
        trimmed.to_owned()
    }
}

fn notify_shell_created(path: &Path, is_dir: bool) {
    let w = wide_null(&path.to_string_lossy());
    unsafe {
        SHChangeNotify(
            if is_dir { SHCNE_MKDIR } else { SHCNE_CREATE },
            SHCNF_PATHW | SHCNF_FLUSH,
            Some(w.as_ptr().cast()),
            None,
        );
    }
}

fn run_shell_new_command(command: &str, path: &Path) -> bool {
    let expanded = expand_env(command);
    let p_str = path.to_string_lossy();
    let line = expanded.replace("%1", &format!("\"{p_str}\""));
    let line = line.trim();
    let (program, rest) = if let Some(quoted) = line.strip_prefix('"') {
        quoted.split_once('"').unwrap_or((quoted, ""))
    } else {
        line.split_once(' ').unwrap_or((line, ""))
    };
    if program.trim().is_empty() {
        return false;
    }
    let mut cmd = std::process::Command::new(program.trim());
    if !rest.trim().is_empty() {
        cmd.raw_arg(rest.trim());
    }
    if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }
    cmd.spawn().is_ok()
}

fn default_shortcut() -> NewType {
    NewType {
        ext: ".lnk".into(),
        label: "Shortcut".into(),
        item_name: None,
        fill: NewFill::Command(LINK_WIZARD.into()),
        icon: Some(MenuIcon::Named("link".into())),
    }
}

fn scan_all() -> NewTypes {
    let mut out = NewTypes::default();
    for key in shell_sources::reg_subkeys(HKEY_CLASSES_ROOT, "") {
        if key.len() < 2 || !key.starts_with('.') {
            continue;
        }
        let ext = key.to_ascii_lowercase();
        if LEFT_OUT.contains(&ext.as_str()) {
            continue;
        }
        let has_class = shell_sources::reg_string(HKEY_CLASSES_ROOT, &key, "")
            .is_some_and(|s| !s.trim().is_empty());
        if ext != ".lnk" && !has_class {
            continue;
        }
        let Some(at) = find_shell_new_key(&key) else {
            continue;
        };
        let Some(found) = read_new_type(&key, &ext, &at) else {
            continue;
        };
        if ext == ".lnk" {
            out.shortcut = Some(found);
        } else {
            out.types.push(found);
        }
    }

    let mut shortcut = out.shortcut.take().unwrap_or_else(default_shortcut);
    if shortcut.fill == NewFill::Empty {
        shortcut.fill = NewFill::Command(LINK_WIZARD.into());
    }
    if let Some(ico) = read_shell_new_icon(r".lnk\ShellNew") {
        shortcut.icon = Some(ico);
    }
    out.shortcut = Some(shortcut);
    out.folder_icon = read_shell_new_icon(r"Folder\ShellNew");

    // Add packaged app ShellNew templates that aren't already in the registry.
    for (package, root, item) in shell_sources::packaged_new_types() {
        if item.ext == ".lnk"
            || LEFT_OUT.contains(&item.ext.as_str())
            || out.types.iter().any(|t| t.ext == item.ext)
        {
            continue;
        }
        let template = root.join(&item.template);
        if !template.is_file() {
            continue;
        }
        let label = item
            .name
            .map(|n| resolve_indirect(&shell_sources::package_resource_name(&package, &n)))
            .or_else(|| class_display_name(&item.ext))
            .or_else(|| ext_type_name(&item.ext))
            .map(|s| s.replace('&', "").trim().to_owned())
            .filter(|s| !s.is_empty());
        let Some(label) = label else {
            continue;
        };
        out.types.push(NewType {
            icon: ext_small_icon(&item.ext),
            ext: item.ext,
            label,
            item_name: None,
            fill: NewFill::Template(template),
        });
    }

    out.types
        .sort_by(|a, b| a.ext.cmp(&b.ext).then_with(|| a.label.cmp(&b.label)));
    out
}

fn find_shell_new_key(ext_key: &str) -> Option<String> {
    let subs = shell_sources::reg_subkeys(HKEY_CLASSES_ROOT, ext_key);
    let named = |n: &str| subs.iter().find(|s| s.eq_ignore_ascii_case(n)).cloned();
    if let Some(class) = shell_sources::reg_string(HKEY_CLASSES_ROOT, ext_key, "")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        && let Some(class_sub) = named(&class)
    {
        let at = format!(r"{ext_key}\{class_sub}");
        if let Some(sn) = shell_sources::reg_subkeys(HKEY_CLASSES_ROOT, &at)
            .into_iter()
            .find(|s| s.eq_ignore_ascii_case("ShellNew"))
        {
            return Some(format!(r"{at}\{sn}"));
        }
    }
    named("ShellNew").map(|sn| format!(r"{ext_key}\{sn}"))
}

fn read_new_type(ext_key: &str, ext: &str, at: &str) -> Option<NewType> {
    let config_key = shell_sources::reg_subkeys(HKEY_CLASSES_ROOT, at)
        .into_iter()
        .find(|s| s.eq_ignore_ascii_case("Config"))
        .map(|c| format!(r"{at}\{c}"));
    if config_key
        .as_deref()
        .is_some_and(|c| shell_sources::reg_value_exists(HKEY_CLASSES_ROOT, c, "IsFolder"))
    {
        return None;
    }

    let fill = if let Some(cmd) = shell_sources::reg_string(HKEY_CLASSES_ROOT, at, "Command")
        .filter(|s| !s.trim().is_empty())
    {
        NewFill::Command(cmd)
    } else if let Some((_kind, data)) = shell_sources::reg_raw(HKEY_CLASSES_ROOT, at, "Data") {
        NewFill::Data(data)
    } else if let Some(file) = shell_sources::reg_string(HKEY_CLASSES_ROOT, at, "FileName")
        .filter(|s| !s.trim().is_empty())
    {
        NewFill::Template(resolve_template(&file)?)
    } else if shell_sources::reg_value_exists(HKEY_CLASSES_ROOT, at, "NullFile") {
        NewFill::Empty
    } else {
        return None;
    };

    let label = shell_sources::reg_string(HKEY_CLASSES_ROOT, at, "MenuText")
        .map(|s| resolve_indirect(&s).replace('&', ""))
        .filter(|s| !s.trim().is_empty())
        .or_else(|| class_display_name(ext_key))
        .or_else(|| ext_type_name(ext))
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;

    let item_name = shell_sources::reg_string(HKEY_CLASSES_ROOT, at, "ItemName")
        .map(|s| resolve_indirect(&s))
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    Some(NewType {
        ext: ext.to_owned(),
        label,
        item_name,
        fill,
        icon: ext_small_icon(ext),
    })
}

fn class_display_name(ext_key: &str) -> Option<String> {
    let class = shell_sources::reg_string(HKEY_CLASSES_ROOT, ext_key, "")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    shell_sources::reg_string(HKEY_CLASSES_ROOT, &class, "FriendlyTypeName")
        .map(|s| resolve_indirect(&s))
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            shell_sources::reg_string(HKEY_CLASSES_ROOT, &class, "")
                .filter(|s| !s.trim().is_empty())
        })
}

fn resolve_template(file: &str) -> Option<PathBuf> {
    let expanded = expand_env(file.trim());
    let given = Path::new(&expanded);
    if given.is_absolute() {
        return given.is_file().then(|| given.to_path_buf());
    }
    [
        r"%APPDATA%\Microsoft\Windows\Templates",
        r"%ProgramData%\Microsoft\Windows\Templates",
        r"%SystemRoot%\ShellNew",
    ]
    .into_iter()
    .map(|dir| PathBuf::from(expand_env(dir)).join(given))
    .find(|p| p.is_file())
}

fn expand_env(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let src = wide_null(text);
    let mut buf = vec![0u16; 2048];
    let len = unsafe { ExpandEnvironmentStringsW(PCWSTR(src.as_ptr()), Some(&mut buf)) } as usize;
    if len == 0 || len > buf.len() {
        return text.to_owned();
    }
    String::from_utf16_lossy(&buf[..len.saturating_sub(1)])
}

pub fn resolve_indirect(text: &str) -> String {
    if !text.starts_with('@') {
        return text.to_owned();
    }
    let src = wide_null(text);
    let mut buf = vec![0u16; 512];
    let hr = unsafe { SHLoadIndirectString(PCWSTR(src.as_ptr()), &mut buf, None) };
    if hr.is_ok() {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let out = String::from_utf16_lossy(&buf[..len]);
        if !out.trim().is_empty() {
            return out;
        }
    }
    text.to_owned()
}

fn ext_type_name(ext: &str) -> Option<String> {
    let dummy = if ext.starts_with('.') {
        format!("file{ext}")
    } else {
        format!("file.{ext}")
    };
    let w = wide_null(&dummy);
    let mut info = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
            Some(&raw mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_USEFILEATTRIBUTES | SHGFI_TYPENAME,
        )
    } != 0;
    if !ok {
        return None;
    }
    let len = info.szTypeName.iter().position(|&c| c == 0).unwrap_or(0);
    let s = String::from_utf16_lossy(&info.szTypeName[..len]);
    (!s.trim().is_empty()).then(|| s.trim().to_owned())
}

fn parse_icon_path(raw: &str) -> Option<(String, i32)> {
    let expanded = expand_env(raw.trim());
    let (file, idx_str) = expanded.rsplit_once(',')?;
    let file = file.trim().trim_matches('"');
    let idx = idx_str.trim().parse::<i32>().ok()?;
    (!file.is_empty()).then(|| (file.to_owned(), idx))
}

fn read_shell_new_icon(subkey: &str) -> Option<MenuIcon> {
    let raw = shell_sources::reg_string(HKEY_CLASSES_ROOT, subkey, "IconPath")?;
    let (file, idx) = parse_icon_path(&raw)?;
    let w = wide_null(&file);
    let mut small = HICON::default();
    let count = unsafe { ExtractIconExW(PCWSTR(w.as_ptr()), idx, None, Some(&raw mut small), 1) };
    if count == 0 || small.is_invalid() {
        return None;
    }
    let ico = hicon_to_ico(small);
    unsafe {
        let _ = DestroyIcon(small);
    }
    ico.map(MenuIcon::Ico)
}

fn ext_small_icon(ext: &str) -> Option<MenuIcon> {
    let dummy = if ext.starts_with('.') {
        format!("file{ext}")
    } else {
        format!("file.{ext}")
    };
    let w = wide_null(&dummy);
    let mut info = SHFILEINFOW::default();
    let ok = unsafe {
        SHGetFileInfoW(
            PCWSTR(w.as_ptr()),
            windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL,
            Some(&raw mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_USEFILEATTRIBUTES | SHGFI_ICON | SHGFI_SMALLICON,
        )
    } != 0;
    if !ok || info.hIcon.is_invalid() {
        return None;
    }
    let ico = hicon_to_ico(info.hIcon);
    unsafe {
        let _ = DestroyIcon(info.hIcon);
    }
    ico.map(MenuIcon::Ico)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_folder_shortcut_and_types_with_unique_names() {
        let list = NewTypes {
            types: vec![NewType {
                ext: ".txt".into(),
                label: "Text Document".into(),
                item_name: None,
                fill: NewFill::Empty,
                icon: None,
            }],
            shortcut: Some(default_shortcut()),
            folder_icon: None,
        };
        let rows = build_submenu_children(&list);
        assert_eq!(rows.len(), 4); // Folder, Shortcut, sep, Text Document
        assert!(matches!(&rows[0], MenuEntry::Item { id: CMD_NEW_FOLDER, label, icon: Some(MenuIcon::Named(n)), .. } if label == "Folder" && n == "folder-plus"));
        assert!(matches!(&rows[1], MenuEntry::Item { id: CMD_NEW_SHORTCUT, label, icon: Some(_), .. } if label == "Shortcut"));
        assert!(matches!(rows[2], MenuEntry::Separator));
        assert!(matches!(&rows[3], MenuEntry::Item { label, .. } if label == "Text Document"));

        assert_eq!(
            parse_icon_path(r"C:\Windows\system32\shell32.dll,-16769"),
            Some((r"C:\Windows\system32\shell32.dll".into(), -16769))
        );
        assert_eq!(
            parse_icon_path(r#""C:\Windows\system32\shell32.dll", 3"#),
            Some((r"C:\Windows\system32\shell32.dll".into(), 3))
        );

        let tmp = std::env::temp_dir().join(format!("lynxmenu-new-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let p1 = create_new_folder(&tmp).expect("first folder");
        let p2 = create_new_folder(&tmp).expect("second folder");
        assert_ne!(p1, p2);
        assert!(p1.is_dir() && p2.is_dir());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
