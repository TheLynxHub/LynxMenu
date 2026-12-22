//! Parallel per-source discovery & querying matching Arke's `menu_parts.rs` and `menu/one.rs`:
//! - Discovers registry commands (`<class>\shell\<verb>`), modern packaged app commands
//!   (`IExplorerCommand` via `AppxManifest.xml`), and `shellex\ContextMenuHandlers`.
//! - Respects `Shell Extensions\Blocked` (HKLM + HKCU, cached 5 minutes).
//! - Provides shared, zero-dependency registry & XML helpers reused by `shell_new.rs`.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, CLSIDFromString, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE,
    RRF_RT_ANY, RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ECF_HASSUBCOMMANDS, ECS_DISABLED, ECS_HIDDEN, IExplorerCommand, IShellItemArray,
    SEE_MASK_CLASSKEY, SEE_MASK_NOASYNC, SHCreateShellItemArrayFromIDLists, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, PWSTR};

use crate::shell_host::learned::{BACKGROUND_KIND, BARE_KIND, DRIVE_KIND, FOLDER_KIND};
use crate::shell_menu::{parse_pidl, wide_null};

const BLOCKED_FOR: Duration = Duration::from_secs(300);
const MAX_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;
const PACKAGES_KEY: &str =
    r"Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    RegistryVerb { class_key: String, verb: String, extended: bool },
    ExplorerCommand { clsid: String, label_hint: String },
    Extension { clsid: String, name: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceItem {
    pub name: String,
    pub label: String,
    pub kind: SourceKind,
    pub disabled: bool,
    pub has_submenu: bool,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug)]
pub struct PackagedNew {
    pub ext: String,
    pub template: String,
    pub name: Option<String>,
}

/// Item kind string used for warm-up learning and packaged app matching (no full paths).
pub fn item_kind(selected: &[PathBuf], background: bool) -> String {
    if background || selected.is_empty() {
        return BACKGROUND_KIND.into();
    }
    let first = &selected[0];
    if first.parent().is_none() {
        return DRIVE_KIND.into();
    }
    if first.is_dir() {
        return FOLDER_KIND.into();
    }
    first
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
        .unwrap_or_else(|| BARE_KIND.into())
}

fn class_keys(selected: &[PathBuf], background: bool) -> Vec<String> {
    if background || selected.is_empty() {
        return vec![BACKGROUND_KIND.into()];
    }
    let first = &selected[0];
    if first.parent().is_none() {
        return vec!["Drive".into(), "Folder".into()];
    }
    if first.is_dir() {
        return vec!["Directory".into(), "Folder".into(), "AllFilesystemObjects".into()];
    }
    let mut keys = Vec::new();
    let mut add = |k: String| {
        if !k.is_empty() && !keys.iter().any(|x: &String| x.eq_ignore_ascii_case(&k)) {
            keys.push(k);
        }
    };
    if let Some(ext) = first
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{}", e.to_ascii_lowercase()))
    {
        if let Some(prog) = reg_string(
            HKEY_CURRENT_USER,
            &format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice"),
            "ProgId",
        ) {
            add(prog);
        }
        if let Some(def) = reg_string(HKEY_CLASSES_ROOT, &ext, "") {
            add(def);
        }
        let perceived = reg_string(HKEY_CLASSES_ROOT, &ext, "PerceivedType");
        add(ext.clone());
        add(format!(r"SystemFileAssociations\{ext}"));
        if let Some(kind) = perceived {
            add(format!(r"SystemFileAssociations\{kind}"));
        }
    }
    add("*".into());
    add("AllFilesystemObjects".into());
    keys
}

fn is_clsid(s: &str) -> bool {
    s.len() == 38 && s.starts_with('{') && s.ends_with('}')
}

/// Discovers fast parallelizable sources for `selected` (registry verbs, packaged
/// `IExplorerCommand`s, and non-blocked `shellex\ContextMenuHandlers`).
pub fn discover_sources(
    selected: &[PathBuf],
    background: bool,
    extended: bool,
) -> Vec<SourceKind> {
    let blocked = blocked_extensions();
    let keys = class_keys(selected, background);
    let mut out = Vec::new();
    let mut seen_clsid = Vec::<String>::new();
    let mut seen_verb = Vec::<String>::new();
    let single_or_bg = background || selected.len() <= 1;

    // 1. Registry commands (<class>\shell\<verb>).
    for key in &keys {
        let shell_key = format!(r"{key}\shell");
        for verb in reg_subkeys(HKEY_CLASSES_ROOT, &shell_key) {
            if seen_verb.iter().any(|v| v.eq_ignore_ascii_case(&verb)) {
                continue;
            }
            let at = format!(r"{shell_key}\{verb}");
            if !shown_alone(&at) {
                continue;
            }
            let is_ext = reg_value_exists(HKEY_CLASSES_ROOT, &at, "Extended");
            if is_ext && !extended {
                continue;
            }
            if let Some(handler) = reg_string(HKEY_CLASSES_ROOT, &at, "ExplorerCommandHandler")
                .map(|s| s.trim().to_owned())
                .filter(|s| is_clsid(s))
            {
                if blocked.iter().any(|b| b.eq_ignore_ascii_case(&handler))
                    || seen_clsid.iter().any(|c| c.eq_ignore_ascii_case(&handler))
                {
                    continue;
                }
                seen_clsid.push(handler.clone());
                seen_verb.push(verb.clone());
                out.push(SourceKind::ExplorerCommand {
                    clsid: handler,
                    label_hint: verb,
                });
                continue;
            }
            if single_or_bg && reg_key_exists(HKEY_CLASSES_ROOT, &format!(r"{at}\command")) {
                seen_verb.push(verb.clone());
                out.push(SourceKind::RegistryVerb {
                    class_key: key.clone(),
                    verb,
                    extended: is_ext,
                });
            }
        }
    }

    // 2. Packaged app IExplorerCommand verbs matching this item kind.
    let kind = item_kind(selected, background);
    for (clsid, types) in packaged_commands() {
        if !types.iter().any(|t| {
            t.eq_ignore_ascii_case(&kind)
                || (t == "*" && !background && selected.first().is_some_and(|p| p.is_file()))
        }) {
            continue;
        }
        if blocked.iter().any(|b| b.eq_ignore_ascii_case(&clsid))
            || seen_clsid.iter().any(|c| c.eq_ignore_ascii_case(&clsid))
        {
            continue;
        }
        seen_clsid.push(clsid.clone());
        out.push(SourceKind::ExplorerCommand {
            clsid: clsid.clone(),
            label_hint: clsid,
        });
    }

    // 3. Classic shellex\ContextMenuHandlers (tracked for diagnostics / blocked filtering).
    for key in &keys {
        let list_key = format!(r"{key}\shellex\ContextMenuHandlers");
        for entry in reg_subkeys(HKEY_CLASSES_ROOT, &list_key) {
            let clsid = if is_clsid(&entry) {
                entry.clone()
            } else {
                match reg_string(HKEY_CLASSES_ROOT, &format!(r"{list_key}\{entry}"), "") {
                    Some(v) if is_clsid(v.trim()) => v.trim().to_owned(),
                    _ => continue,
                }
            };
            if blocked.iter().any(|b| b.eq_ignore_ascii_case(&clsid))
                || seen_clsid.iter().any(|c| c.eq_ignore_ascii_case(&clsid))
            {
                continue;
            }
            seen_clsid.push(clsid.clone());
            out.push(SourceKind::Extension { clsid, name: entry });
        }
    }

    out
}

/// Queries a single source and measures how long it took. Safe to call on its own worker thread.
pub fn query_one_source(
    source: &SourceKind,
    selected: &[PathBuf],
    background: bool,
) -> Option<SourceItem> {
    let started = Instant::now();
    match source {
        SourceKind::RegistryVerb {
            class_key, verb, ..
        } => {
            let at = format!(r"{class_key}\shell\{verb}");
            let label = reg_string(HKEY_CLASSES_ROOT, &at, "MUIVerb")
                .or_else(|| reg_string(HKEY_CLASSES_ROOT, &at, ""))
                .map(|s| crate::shell_new::resolve_indirect(&s))
                .map(|s| s.replace('&', "").trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| verb.clone());
            Some(SourceItem {
                name: verb.clone(),
                label,
                kind: source.clone(),
                disabled: false,
                has_submenu: false,
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        }
        SourceKind::ExplorerCommand { clsid, label_hint } => {
            let init = unsafe {
                windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
                )
            };
            let res = query_explorer_command(clsid, label_hint, selected, background, started);
            if init.is_ok() {
                unsafe { windows::Win32::System::Com::CoUninitialize() };
            }
            res
        }
        SourceKind::Extension { .. } => None,
    }
}

fn query_explorer_command(
    clsid_str: &str,
    label_hint: &str,
    selected: &[PathBuf],
    _background: bool,
    started: Instant,
) -> Option<SourceItem> {
    let w = wide_null(clsid_str);
    let clsid = unsafe { CLSIDFromString(PCWSTR(w.as_ptr())) }.ok()?;
    let cmd: IExplorerCommand = unsafe {
        CoCreateInstance(
            &raw const clsid,
            None,
            CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
        )
    }
    .ok()?;

    let mut owned_pidls = Vec::new();
    let mut raw_pidls: Vec<*const ITEMIDLIST> = Vec::new();
    for p in selected {
        if let Some(pidl) = parse_pidl(p) {
            raw_pidls.push(pidl.ptr.cast_const());
            owned_pidls.push(pidl);
        }
    }
    let items: IShellItemArray = unsafe { SHCreateShellItemArrayFromIDLists(&raw_pidls) }.ok()?;
    drop(owned_pidls);

    // Ask GetState before GetFlags: some packaged commands populate flags lazily inside GetState.
    let state = unsafe { cmd.GetState(&items, true) }.unwrap_or(0);
    if (state & (ECS_HIDDEN.0 as u32)) != 0 {
        return None;
    }
    let flags = unsafe { cmd.GetFlags() }.unwrap_or(0);
    let title = unsafe { cmd.GetTitle(&items) }
        .ok()
        .and_then(take_pwstr)
        .map(|s| s.replace('&', "").trim().to_owned())
        .filter(|s| !s.is_empty())?;

    Some(SourceItem {
        name: label_hint.to_owned(),
        label: title,
        kind: SourceKind::ExplorerCommand {
            clsid: clsid_str.to_owned(),
            label_hint: label_hint.to_owned(),
        },
        disabled: (state & (ECS_DISABLED.0 as u32)) != 0,
        has_submenu: (flags & (ECF_HASSUBCOMMANDS.0 as u32)) != 0,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

/// Runs a discovered `SourceKind` directly (`ShellExecuteExW` for registry verbs or
/// `IExplorerCommand::Invoke` for packaged commands).
pub fn invoke_source(source: &SourceKind, selected: &[PathBuf], folder: &Path) -> bool {
    match source {
        SourceKind::RegistryVerb {
            class_key, verb, ..
        } => {
            let mut hkey = HKEY::default();
            let class_w = wide_null(class_key);
            if unsafe { RegOpenKeyExW(HKEY_CLASSES_ROOT, PCWSTR(class_w.as_ptr()), None, KEY_READ, &raw mut hkey) }.is_err() {
                return false;
            }
            let target = selected.first().map(|p| p.as_path()).unwrap_or(folder);
            let file_w = wide_null(&target.to_string_lossy());
            let dir_w = wide_null(&folder.to_string_lossy());
            let verb_w = wide_null(verb);
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_CLASSKEY | SEE_MASK_NOASYNC,
                lpVerb: PCWSTR(verb_w.as_ptr()),
                lpFile: PCWSTR(file_w.as_ptr()),
                lpDirectory: PCWSTR(dir_w.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                hkeyClass: hkey,
                ..Default::default()
            };
            let ok = unsafe { ShellExecuteExW(&raw mut info) }.is_ok();
            let _ = unsafe { RegCloseKey(hkey) };
            ok
        }
        SourceKind::ExplorerCommand { clsid, .. } => {
            let w = wide_null(clsid);
            let Ok(clsid) = (unsafe { CLSIDFromString(PCWSTR(w.as_ptr())) }) else {
                return false;
            };
            let Ok(cmd) = (unsafe {
                CoCreateInstance::<_, IExplorerCommand>(
                    &raw const clsid,
                    None,
                    CLSCTX_INPROC_SERVER | CLSCTX_LOCAL_SERVER,
                )
            }) else {
                return false;
            };
            let mut owned = Vec::new();
            let mut raw = Vec::new();
            for p in selected {
                if let Some(pidl) = parse_pidl(p) {
                    raw.push(pidl.ptr.cast_const());
                    owned.push(pidl);
                }
            }
            let Ok(items) = (unsafe { SHCreateShellItemArrayFromIDLists(&raw) }) else {
                return false;
            };
            drop(owned);
            unsafe { cmd.Invoke(&items, None) }.is_ok()
        }
        SourceKind::Extension { .. } => false,
    }
}

fn shown_alone(at: &str) -> bool {
    ![
        "AppliesTo",
        "CommandStateHandler",
        "SubCommands",
        "LegacyDisable",
        "ProgrammaticAccessOnly",
    ]
    .into_iter()
    .any(|name| reg_value_exists(HKEY_CLASSES_ROOT, at, name))
}

fn take_pwstr(pw: PWSTR) -> Option<String> {
    if pw.is_null() {
        return None;
    }
    let out = unsafe { pw.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pw.0.cast())) };
    out
}

static BLOCKED_CACHE: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);
static PACKAGED_COMMANDS_CACHE: Mutex<Option<(Instant, Vec<(String, Vec<String>)>)>> =
    Mutex::new(None);

/// Clears cached blocked-extension and packaged-app manifest scans from memory.
pub(crate) fn clear_caches() {
    if let Ok(mut guard) = BLOCKED_CACHE.lock() {
        *guard = None;
    }
    if let Ok(mut guard) = MANIFEST_CACHE.lock() {
        *guard = None;
    }
    if let Ok(mut guard) = PACKAGED_COMMANDS_CACHE.lock() {
        *guard = None;
    }
}

/// Reads `Shell Extensions\Blocked` from HKLM and HKCU (cached for 5 minutes).
pub fn blocked_extensions() -> Vec<String> {
    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked";
    if let Ok(guard) = BLOCKED_CACHE.lock()
        && let Some((at, list)) = guard.as_ref()
        && at.elapsed() < BLOCKED_FOR
    {
        return list.clone();
    }
    let mut list = Vec::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        for name in reg_value_names(root, KEY) {
            if !name.trim().is_empty() {
                list.push(name);
            }
        }
    }
    if let Ok(mut guard) = BLOCKED_CACHE.lock() {
        *guard = Some((Instant::now(), list.clone()));
    }
    list
}

// ────────────────── Packaged App Manifest Cache (zero extra deps) ──────────────────

type ManifestEntry = (PathBuf, Vec<PackagedNew>, Vec<(String, Vec<String>)>);
static MANIFEST_CACHE: Mutex<Option<HashMap<String, Option<ManifestEntry>>>> = Mutex::new(None);

fn load_manifests() -> Vec<(String, PathBuf, Vec<PackagedNew>, Vec<(String, Vec<String>)>)> {
    let mut guard = MANIFEST_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let mut prev = guard.take().unwrap_or_default();
    let mut next = HashMap::new();
    let mut out = Vec::new();

    for package in reg_subkeys(HKEY_CLASSES_ROOT, PACKAGES_KEY) {
        let entry = prev.remove(&package).unwrap_or_else(|| {
            let root = PathBuf::from(reg_string(
                HKEY_CLASSES_ROOT,
                &format!(r"{PACKAGES_KEY}\{package}"),
                "PackageRootFolder",
            )?);
            let manifest = root.join("AppxManifest.xml");
            if std::fs::metadata(&manifest).ok()?.len() > MAX_MANIFEST_BYTES {
                return None;
            }
            let xml = std::fs::read_to_string(&manifest).ok()?;
            let new_types = parse_manifest_new_types(&xml);
            let commands = parse_manifest_commands(&xml);
            if new_types.is_empty() && commands.is_empty() {
                None
            } else {
                Some((root, new_types, commands))
            }
        });
        if let Some((root, news, cmds)) = &entry {
            out.push((package.clone(), root.clone(), news.clone(), cmds.clone()));
        }
        next.insert(package, entry);
    }
    *guard = Some(next);
    out
}

pub fn packaged_new_types() -> Vec<(String, PathBuf, PackagedNew)> {
    let mut out = Vec::new();
    for (pkg, root, news, _) in load_manifests() {
        for n in news {
            out.push((pkg.clone(), root.clone(), n));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn packaged_commands() -> Vec<(String, Vec<String>)> {
    if let Ok(guard) = PACKAGED_COMMANDS_CACHE.lock()
        && let Some((at, cmds)) = guard.as_ref()
        && at.elapsed() < BLOCKED_FOR
    {
        return cmds.clone();
    }
    let mut out = Vec::new();
    for (_, _, _, cmds) in load_manifests() {
        out.extend(cmds);
    }
    if let Ok(mut guard) = PACKAGED_COMMANDS_CACHE.lock() {
        *guard = Some((Instant::now(), out.clone()));
    }
    out
}

pub fn package_resource_name(package: &str, name: &str) -> String {
    let Some(resource) = name.strip_prefix("ms-resource:") else {
        return name.to_owned();
    };
    if resource.starts_with("//") {
        return format!("@{{{package}?ms-resource:{resource}}}");
    }
    let identity = package.split('_').next().unwrap_or(package);
    let at = match resource.strip_prefix('/') {
        Some(rooted) => rooted.to_owned(),
        None if resource.contains('/') => resource.to_owned(),
        None => format!("Resources/{resource}"),
    };
    format!("@{{{package}?ms-resource://{identity}/{at}}}")
}

fn xml_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("{name}=\"");
    let idx = tag.find(&needle)?;
    let rest = &tag[idx + needle.len()..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn parse_manifest_new_types(xml: &str) -> Vec<PackagedNew> {
    if !xml.contains("ShellNewFileName") {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("FileType") {
        let slice = &rest[start..];
        let Some(gt) = slice.find('>') else {
            break;
        };
        let open_tag = &slice[..gt];
        rest = &slice[gt + 1..];
        if open_tag.ends_with('/') {
            continue;
        }
        let Some(template) = xml_attr(open_tag, "ShellNewFileName") else {
            continue;
        };
        let name = xml_attr(open_tag, "ShellNewDisplayName").map(str::to_owned);
        let Some(end) = rest.find('<') else {
            break;
        };
        let ext = rest[..end].trim().to_ascii_lowercase();
        if ext.len() > 1 && ext.starts_with('.') {
            out.push(PackagedNew {
                ext,
                template: template.to_owned(),
                name,
            });
        }
    }
    out
}

fn parse_manifest_commands(xml: &str) -> Vec<(String, Vec<String>)> {
    if !xml.contains("FileExplorerContextMenus") {
        return Vec::new();
    }
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut by_clsid: HashMap<String, usize> = HashMap::new();
    let mut current_type: Option<String> = None;

    for chunk in xml.split('<') {
        let Some(end) = chunk.find('>') else {
            continue;
        };
        let tag = &chunk[..end];
        if tag.starts_with("/desktop5:ItemType") || tag.starts_with("/ItemType") {
            current_type = None;
        } else if tag.starts_with("desktop5:ItemType") || tag.starts_with("ItemType") {
            current_type = xml_attr(tag, "Type").map(str::to_owned);
        } else if (tag.starts_with("desktop5:Verb") || tag.starts_with("Verb"))
            && let (Some(kind), Some(raw_clsid)) = (&current_type, xml_attr(tag, "Clsid"))
        {
            let bare = raw_clsid.trim_matches(['{', '}']).to_ascii_lowercase();
            let clsid = format!("{{{}}}", raw_clsid.trim_matches(['{', '}']));
            if let Some(&idx) = by_clsid.get(&bare) {
                if !out[idx].1.iter().any(|t| t.eq_ignore_ascii_case(kind)) {
                    out[idx].1.push(kind.clone());
                }
            } else {
                by_clsid.insert(bare, out.len());
                out.push((clsid, vec![kind.clone()]));
            }
        }
    }
    out
}

// ────────────────── Shared Registry Helpers ──────────────────

pub fn reg_subkeys(root: HKEY, subkey: &str) -> Vec<String> {
    let mut hkey = HKEY::default();
    let w = wide_null(subkey);
    let open = if subkey.is_empty() {
        unsafe { RegOpenKeyExW(root, PCWSTR::null(), None, KEY_READ, &raw mut hkey) }
    } else {
        unsafe { RegOpenKeyExW(root, PCWSTR(w.as_ptr()), None, KEY_READ, &raw mut hkey) }
    };
    if open.is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut buf = [0u16; 256];
    let mut idx = 0u32;
    loop {
        let mut len = buf.len() as u32;
        let res = unsafe {
            RegEnumKeyExW(
                hkey,
                idx,
                Some(PWSTR(buf.as_mut_ptr())),
                &raw mut len,
                None,
                None,
                None,
                None,
            )
        };
        if res.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        idx += 1;
    }
    let _ = unsafe { RegCloseKey(hkey) };
    out
}

pub fn reg_value_names(root: HKEY, subkey: &str) -> Vec<String> {
    let mut hkey = HKEY::default();
    let w = wide_null(subkey);
    if unsafe { RegOpenKeyExW(root, PCWSTR(w.as_ptr()), None, KEY_READ, &raw mut hkey) }.is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut buf = [0u16; 256];
    let mut idx = 0u32;
    loop {
        let mut len = buf.len() as u32;
        let res = unsafe {
            RegEnumValueW(
                hkey,
                idx,
                Some(PWSTR(buf.as_mut_ptr())),
                &raw mut len,
                None,
                None,
                None,
                None,
            )
        };
        if res.is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        idx += 1;
    }
    let _ = unsafe { RegCloseKey(hkey) };
    out
}

pub fn reg_value_exists(root: HKEY, subkey: &str, name: &str) -> bool {
    let sk = wide_null(subkey);
    let nm = wide_null(name);
    let mut size = 0u32;
    unsafe {
        RegGetValueW(
            root,
            PCWSTR(sk.as_ptr()),
            if name.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(nm.as_ptr())
            },
            RRF_RT_ANY,
            None,
            None,
            Some(&raw mut size),
        )
    }
    .is_ok()
}

pub fn reg_key_exists(root: HKEY, subkey: &str) -> bool {
    let mut hkey = HKEY::default();
    let w = wide_null(subkey);
    if unsafe { RegOpenKeyExW(root, PCWSTR(w.as_ptr()), None, KEY_READ, &raw mut hkey) }.is_ok() {
        let _ = unsafe { RegCloseKey(hkey) };
        true
    } else {
        false
    }
}

pub fn reg_raw(root: HKEY, subkey: &str, name: &str) -> Option<(u32, Vec<u8>)> {
    let sk = wide_null(subkey);
    let nm = wide_null(name);
    let nm_ptr = if name.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(nm.as_ptr())
    };
    // Single-syscall stack buffer fast path covers virtually all registry strings.
    let mut stack = [0u8; 512];
    let mut size = stack.len() as u32;
    let mut kind = REG_VALUE_TYPE(0);
    let first = unsafe {
        RegGetValueW(
            root,
            PCWSTR(sk.as_ptr()),
            nm_ptr,
            RRF_RT_ANY,
            Some(&raw mut kind),
            Some(stack.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if first.is_ok() {
        return Some((kind.0, stack[..size as usize].to_vec()));
    }
    const ERROR_MORE_DATA: u32 = 234;
    if first.0 != ERROR_MORE_DATA {
        return None;
    }
    let mut data = vec![0u8; size as usize];
    unsafe {
        RegGetValueW(
            root,
            PCWSTR(sk.as_ptr()),
            nm_ptr,
            RRF_RT_ANY,
            Some(&raw mut kind),
            Some(data.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    }
    .ok()
    .ok()?;
    data.truncate(size as usize);
    Some((kind.0, data))
}

pub fn reg_string(root: HKEY, subkey: &str, name: &str) -> Option<String> {
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    let (kind, data) = reg_raw(root, subkey, name)?;
    if kind != REG_SZ && kind != REG_EXPAND_SZ {
        return None;
    }
    let units: Vec<u16> = data
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
    Some(String::from_utf16_lossy(&units[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_packaged_new_types_and_commands() {
        let xml = r#"
        <Extensions>
          <uap4:FileType uap4:ShellNewFileName="Assets\blank.bmp" uap4:ShellNewDisplayName="ms-resource:BmpName">.bmp</uap4:FileType>
          <desktop5:FileExplorerContextMenus>
            <desktop5:ItemType Type="*">
              <desktop5:Verb Id="Edit" Clsid="8D8B8D0B-1111-2222-3333-444455556666" />
            </desktop5:ItemType>
            <desktop5:ItemType Type="Directory\Background">
              <desktop5:Verb Id="Term" Clsid="{9F156763-7844-4DC4-B2B1-901F640F5155}" />
            </desktop5:ItemType>
          </desktop5:FileExplorerContextMenus>
        </Extensions>"#;
        let news = parse_manifest_new_types(xml);
        assert_eq!(news.len(), 1);
        assert_eq!(news[0].ext, ".bmp");
        assert_eq!(news[0].template, r"Assets\blank.bmp");
        assert_eq!(news[0].name.as_deref(), Some("ms-resource:BmpName"));

        let cmds = parse_manifest_commands(xml);
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].0, "{8D8B8D0B-1111-2222-3333-444455556666}");
        assert_eq!(cmds[0].1, vec!["*"]);
        assert_eq!(cmds[1].1, vec![r"Directory\Background"]);
    }
}
