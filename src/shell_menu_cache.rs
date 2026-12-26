//! Disk-backed instant menu snapshot cache (`menu-cache.json`).
//!
//! Stores per-kind menu snapshots (e.g. `.txt`, `folder`, `desktop_bg`, `folder_bg`) and
//! `Send to` targets with deduplicated base64 `.ico` blobs so the very first right-click after
//! restarting LynxMenu shows `Edit with Notepad++`, `Open with`, `Send to`, `Compress to`, and
//! `App extensions` at `t = 0 ms` with zero disk I/O on the right-click hot path.
//!
//! Live Windows `IContextMenu` still runs silently in the background (`--shell-host`) to attach
//! live Win32 command IDs and sync any newly installed/uninstalled or dynamic items.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lynxmenu_protocol::{MenuEntry, MenuIcon};
use serde::{Deserialize, Serialize};

use crate::shell_host::learned;
use crate::shell_menu::{
    CMD_CACHED_EXT_BASE, CMD_CACHED_EXT_END, CMD_SHARE, ExplorerTarget, HoistedSlots,
    loading_placeholder, normalize_label,
};
use crate::shell_send_to::{self, SendToTarget};

const FORMAT: u32 = 1;
const MAX_CACHED_KINDS: usize = 48;
const MAX_ICONS: usize = 128;
const MAX_ICON_BYTES: usize = 32 * 1024;
const MAX_SUBMENU_DEPTH: usize = 3;
const SAVE_DEBOUNCE: Duration = Duration::from_secs(2);

/// Separator used inside normalized label paths (`parent\x1fchild`) for fast-click replay.
pub const PATH_SEP: char = '\x1f';

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "snake_case")]
enum CachedIcon {
    Named(String),
    IcoHash(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
enum CachedEntry {
    Item {
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shortcut: Option<String>,
        #[serde(default, skip_serializing_if = "is_false")]
        disabled: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        checked: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        radio: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<CachedIcon>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mnemonic: Option<char>,
    },
    Submenu {
        label: String,
        #[serde(default, skip_serializing_if = "is_false")]
        disabled: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        children: Vec<CachedEntry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<CachedIcon>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mnemonic: Option<char>,
    },
    Separator,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct KindSnapshot {
    key: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    drive_actions: Vec<CachedEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    primary_app_verbs: Vec<CachedEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    app_extensions: Vec<CachedEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    open_with: Option<CachedEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_as_admin: Option<CachedEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pin_start: Option<CachedEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    compress_to: Option<CachedEntry>,
    #[serde(default, skip_serializing_if = "is_false")]
    has_share: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct CachedSendTo {
    name: String,
    path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon_hash: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct DiskCache {
    format: u32,
    #[serde(default)]
    icons: HashMap<String, String>,
    #[serde(default)]
    kinds: Vec<KindSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    common_primary_verb: Option<CachedEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    send_to: Vec<CachedSendTo>,
}

#[derive(Default)]
struct CacheState {
    icons: HashMap<String, Vec<u8>>,
    kinds: Vec<KindSnapshot>,
    common_primary_verb: Option<CachedEntry>,
    last_seen_primary_label: Option<String>,
    send_to: Vec<CachedSendTo>,
    dirty: bool,
}

/// Instant preview returned from RAM on `build_instant_menu` (`t = 0 ms`).
pub(crate) struct CachedPreview {
    pub hoisted: HoistedSlots,
    pub cached_labels: Vec<String>,
    /// `true` when this exact kind has a saved snapshot; `false` when only `common_primary_verb`
    /// fallback was applied for a brand-new unseen file extension.
    pub exact_hit: bool,
}

static STATE: Mutex<Option<CacheState>> = Mutex::new(None);
static SAVING: AtomicBool = AtomicBool::new(false);

fn is_false(b: &bool) -> bool {
    !*b
}

fn cache_path() -> PathBuf {
    crate::config::config_path().with_file_name("menu-cache.json")
}

/// Returns the cache key for an Explorer right-click target.
pub(crate) fn cache_key_for_target(target: &ExplorerTarget) -> String {
    if target.selected.is_empty() {
        return if target.is_desktop {
            "desktop_bg".into()
        } else {
            "folder_bg".into()
        };
    }
    if target.selected.len() > 1 {
        return if target.selected.iter().all(|p| p.is_dir()) {
            "multi_folder".into()
        } else {
            "multi_file".into()
        };
    }
    let path = &target.selected[0];
    if path.parent().is_none() && path.is_dir() {
        return "drive".into();
    }
    if path.is_dir() {
        return "folder".into();
    }
    file_ext_cache_key(path)
}

/// Returns the cache key for a single file path (`.txt`, `.png`, or `"file"` if extensionless).
fn file_ext_cache_key(path: &Path) -> String {
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() && ext.len() <= 24 && ext.is_ascii() => {
            format!(".{}", ext.to_ascii_lowercase())
        }
        _ => "file".into(),
    }
}

/// Maps a `learned::Warmer` kind to a cache key (skipping siteless background, drives, and
/// `.lnk` because a 0-byte stand-in `.lnk` is not a valid Windows ShellLink file).
pub(crate) fn cache_key_for_warmer(kind: &str) -> Option<String> {
    if kind == learned::FOLDER_KIND {
        return Some("folder".into());
    }
    if kind == learned::BARE_KIND {
        return Some("file".into());
    }
    if kind.starts_with('.')
        && kind.len() > 1
        && kind.len() <= 25
        && kind.is_ascii()
        && !kind.eq_ignore_ascii_case(".lnk")
    {
        return Some(kind.to_ascii_lowercase());
    }
    None
}

fn is_executable_ext(key: &str) -> bool {
    matches!(
        key,
        ".lnk" | ".exe" | ".bat" | ".cmd" | ".com" | ".msi" | ".scr" | ".cpl" | ".pif" | ".url"
    )
}

/// Spawns a tiny background thread at startup to read `menu-cache.json` into RAM and seed
/// `shell_send_to` so Click #1 never touches disk.
pub fn preload_async() {
    if crate::shell_host::is_host() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("lynxmenu-cache-load".into())
        .spawn(|| {
            let path = cache_path();
            let loaded = std::fs::read(&path)
                .ok()
                .and_then(|bytes| from_disk_bytes(&bytes))
                .unwrap_or_default();

            let send_to_targets = loaded.build_send_to_targets();
            if let Ok(mut guard) = STATE.lock() {
                match guard.as_mut() {
                    None => *guard = Some(loaded),
                    Some(existing) => existing.merge_disk_underneath(loaded),
                }
            }
            if !send_to_targets.is_empty() && shell_send_to::cached_targets_only().is_none() {
                shell_send_to::store_cached_targets(send_to_targets);
            }
        });
}

/// Pure in-memory lookup for `t = 0 ms` instant menu rendering. Never touches disk.
pub(crate) fn lookup_preview(target: &ExplorerTarget) -> Option<CachedPreview> {
    let key = cache_key_for_target(target);
    let guard = STATE.lock().ok()?;
    let state = guard.as_ref()?;

    if let Some(snap) = state.kinds.iter().find(|k| k.key == key) {
        let mut cached_labels = Vec::new();
        let hoisted = snap.to_hoisted(&state.icons, &mut cached_labels);
        return Some(CachedPreview {
            hoisted,
            cached_labels,
            exact_hit: true,
        });
    }

    // For an unseen single non-executable file extension, still show the common primary verb
    // (e.g. `Edit with Notepad++`) immediately with fast-click queueing.
    if target.selected.len() == 1
        && !target.selected[0].is_dir()
        && !is_executable_ext(&key)
        && let Some(common) = &state.common_primary_verb
    {
        let mut cached_labels = Vec::new();
        let mut hoisted = HoistedSlots::default();
        if let Some(entry) = from_cached_entry(common, &state.icons, "", &mut cached_labels) {
            hoisted.primary_app_verbs.push(entry);
        }
        return Some(CachedPreview {
            hoisted,
            cached_labels,
            exact_hit: false,
        });
    }

    None
}

/// Records live `IContextMenu` results for `target` into RAM and schedules a debounced disk save.
pub(crate) fn record_live(target: &ExplorerTarget, hoisted: &HoistedSlots) {
    let key = cache_key_for_target(target);
    record_for_key(&key, hoisted, true);
}

/// Records lazily populated submenu children (e.g. PowerToys `New+`) into the cached snapshot
/// for `target` so items moved out of deferred submenus stay visible on the next right-click.
pub(crate) fn record_submenu_children(
    target: &ExplorerTarget,
    norm_label: &str,
    children: &[MenuEntry],
) {
    if norm_label.is_empty()
        || children.is_empty()
        || (children.len() == 1 && is_loading_placeholder_entry(&children[0]))
    {
        return;
    }
    let key = cache_key_for_target(target);
    let changed = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(state) = guard.as_mut() else {
            return;
        };
        let Some(idx) = state.kinds.iter().position(|k| k.key == key) else {
            return;
        };
        let mut snap = state.kinds[idx].clone();
        let next_children: Vec<CachedEntry> = children
            .iter()
            .filter_map(|c| to_cached_entry(c, &mut state.icons, 1))
            .collect();
        if next_children.is_empty() {
            return;
        }
        let mut updated = false;
        updated |= replace_cached_submenu_children(&mut snap.drive_actions, norm_label, &next_children);
        updated |= replace_cached_submenu_children(&mut snap.primary_app_verbs, norm_label, &next_children);
        updated |= replace_cached_submenu_children(&mut snap.app_extensions, norm_label, &next_children);
        if let Some(ow) = snap.open_with.as_mut() {
            updated |= replace_cached_submenu_children(std::slice::from_mut(ow), norm_label, &next_children);
        }
        if let Some(ct) = snap.compress_to.as_mut() {
            updated |= replace_cached_submenu_children(std::slice::from_mut(ct), norm_label, &next_children);
        }
        if updated {
            state.kinds[idx] = snap;
            state.dirty = true;
        }
        updated
    };
    if changed {
        save_soon();
    }
}

/// Seeds startup warm-up results for a stand-in `key` (`.txt`, `folder`, etc.) ONLY if that key
/// is not already cached from a real right-click (stand-in 0-byte files can lack real verbs).
pub(crate) fn record_warmed(key: &str, hoisted: &HoistedSlots) {
    if hoisted.primary_app_verbs.is_empty() && hoisted.app_extensions.is_empty() {
        return;
    }
    let changed = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(state) = guard.as_mut() else {
            return;
        };
        if state.kinds.iter().any(|k| k.key == key) {
            return;
        }
        state.upsert_kind(key, hoisted, false)
    };
    if changed {
        save_soon();
    }
}

fn record_for_key(key: &str, hoisted: &HoistedSlots, is_user_click: bool) {
    let changed = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(CacheState::default);
        state.upsert_kind(key, hoisted, is_user_click)
    };
    if changed {
        save_soon();
    }
}

/// Records fresh `Send to` targets into the disk cache so `Send to ›` and `Compress to › ZIP file`
/// appear at `t = 0 ms` after app restart.
pub(crate) fn record_send_to(targets: &[SendToTarget]) {
    if targets.is_empty() {
        return;
    }
    let changed = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(CacheState::default);
        state.upsert_send_to(targets)
    };
    if changed {
        save_soon();
    }
}

/// Current on-disk size of `menu-cache.json` in bytes (`0` if missing).
pub(crate) fn cache_bytes() -> u64 {
    std::fs::metadata(cache_path()).map(|m| m.len()).unwrap_or(0)
}

/// Clears the in-memory menu snapshot cache and deletes `menu-cache.json` (and any `.tmp` file).
pub(crate) fn clear() -> Result<(), String> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(CacheState::default());
    let path = cache_path();
    let tmp = path.with_extension("json.tmp");
    for p in [&path, &tmp] {
        if let Err(err) = std::fs::remove_file(p)
            && err.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("Failed to remove {}: {err}", p.display()));
        }
    }
    Ok(())
}

/// Flushes any pending dirty cache state synchronously (called on clean app shutdown so a quick
/// right-click -> quit -> reopen cycle always preserves the cache).
pub fn flush_if_dirty() {
    if crate::shell_host::is_host() {
        return;
    }
    let bytes = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(state) = guard.as_mut() else {
            return;
        };
        if !state.dirty {
            return;
        }
        state.dirty = false;
        state.to_disk_bytes()
    };
    if let Some(bytes) = bytes {
        write_atomic(&cache_path(), &bytes);
    }
}

fn save_soon() {
    if cfg!(test) || crate::shell_host::is_host() {
        return;
    }
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("lynxmenu-cache-save".into())
        .spawn(|| {
            std::thread::sleep(SAVE_DEBOUNCE);
            SAVING.store(false, Ordering::Release);
            flush_if_dirty();
        });
}

fn write_atomic(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, bytes).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

impl CacheState {
    fn merge_disk_underneath(&mut self, disk: CacheState) {
        for (h, raw) in disk.icons {
            if self.icons.len() < MAX_ICONS * 2 {
                self.icons.entry(h).or_insert(raw);
            }
        }
        for snap in disk.kinds {
            if self.kinds.len() >= MAX_CACHED_KINDS {
                break;
            }
            if !self.kinds.iter().any(|k| k.key == snap.key) {
                self.kinds.push(snap);
            }
        }
        if self.common_primary_verb.is_none() {
            self.common_primary_verb = disk.common_primary_verb;
            if self.last_seen_primary_label.is_none() {
                self.last_seen_primary_label = disk.last_seen_primary_label;
            }
        }
        if self.send_to.is_empty() {
            self.send_to = disk.send_to;
        }
    }

    fn upsert_kind(&mut self, key: &str, hoisted: &HoistedSlots, is_user_click: bool) -> bool {
        let snap = KindSnapshot {
            key: key.to_owned(),
            drive_actions: hoisted
                .drive_actions
                .iter()
                .filter_map(|e| to_cached_entry(e, &mut self.icons, 0))
                .collect(),
            primary_app_verbs: hoisted
                .primary_app_verbs
                .iter()
                .filter_map(|e| to_cached_entry(e, &mut self.icons, 0))
                .collect(),
            app_extensions: hoisted
                .app_extensions
                .iter()
                .filter_map(|e| to_cached_entry(e, &mut self.icons, 0))
                .collect(),
            open_with: hoisted
                .open_with
                .as_ref()
                .and_then(|e| to_cached_entry(e, &mut self.icons, 0)),
            run_as_admin: hoisted
                .run_as_admin
                .as_ref()
                .and_then(|e| to_cached_entry(e, &mut self.icons, 0)),
            pin_start: hoisted
                .pin_start
                .as_ref()
                .and_then(|e| to_cached_entry(e, &mut self.icons, 0)),
            compress_to: hoisted
                .compress_to
                .as_ref()
                .and_then(|e| to_cached_entry(e, &mut self.icons, 0)),
            has_share: hoisted.share_id.is_some(),
        };

        let mut changed = false;

        // Track common primary `"Edit with ..."` verb across real user clicks on non-executable files.
        if is_user_click && (key.starts_with('.') || key == "file") && !is_executable_ext(key) {
            match snap.primary_app_verbs.first() {
                Some(entry @ CachedEntry::Item { label, .. }) => {
                    if self.last_seen_primary_label.as_deref() == Some(label.as_str())
                        && self.common_primary_verb.as_ref() != Some(entry)
                    {
                        self.common_primary_verb = Some(entry.clone());
                        changed = true;
                    }
                    self.last_seen_primary_label = Some(label.clone());
                }
                _ => {
                    if self.common_primary_verb.is_some() {
                        self.common_primary_verb = None;
                        self.last_seen_primary_label = None;
                        changed = true;
                    }
                }
            }
        }

        if let Some(pos) = self.kinds.iter().position(|k| k.key == key) {
            let mut snap = snap;
            preserve_kind_submenu_children(&mut snap, &self.kinds[pos]);
            if self.kinds[pos] == snap {
                // Move to front only when far back in the LRU so repeated right-clicks stay zero-write.
                if is_user_click && pos >= 8 {
                    let item = self.kinds.remove(pos);
                    self.kinds.insert(0, item);
                    changed = true;
                }
            } else {
                self.kinds.remove(pos);
                self.kinds.insert(0, snap);
                changed = true;
            }
        } else {
            self.kinds.insert(0, snap);
            self.kinds.truncate(MAX_CACHED_KINDS);
            changed = true;
        }

        if changed {
            self.dirty = true;
        }
        changed
    }

    fn upsert_send_to(&mut self, targets: &[SendToTarget]) -> bool {
        let next: Vec<CachedSendTo> = targets
            .iter()
            .map(|t| CachedSendTo {
                name: t.name.clone(),
                path: t.path.clone(),
                icon_hash: t
                    .icon_ico
                    .as_deref()
                    .and_then(|b| intern_icon(&mut self.icons, b)),
            })
            .collect();
        if self.send_to == next {
            return false;
        }
        self.send_to = next;
        self.dirty = true;
        true
    }

    fn build_send_to_targets(&self) -> Vec<SendToTarget> {
        self.send_to
            .iter()
            .map(|t| SendToTarget {
                name: t.name.clone(),
                path: t.path.clone(),
                icon_ico: t
                    .icon_hash
                    .as_ref()
                    .and_then(|h| self.icons.get(h))
                    .cloned(),
            })
            .collect()
    }

    fn to_disk_bytes(&self) -> Option<Vec<u8>> {
        // Garbage-collect unreferenced icons on save so the file stays compact.
        let mut used_icons: HashMap<String, String> = HashMap::new();
        let mut keep_icon = |hash: &str| {
            if used_icons.len() >= MAX_ICONS || used_icons.contains_key(hash) {
                return;
            }
            if let Some(raw) = self.icons.get(hash) {
                used_icons.insert(hash.to_owned(), b64_encode(raw));
            }
        };

        for k in &self.kinds {
            collect_entry_icons(&k.drive_actions, &mut keep_icon);
            collect_entry_icons(&k.primary_app_verbs, &mut keep_icon);
            collect_entry_icons(&k.app_extensions, &mut keep_icon);
            if let Some(e) = &k.open_with {
                collect_one_entry_icons(e, &mut keep_icon);
            }
            if let Some(e) = &k.run_as_admin {
                collect_one_entry_icons(e, &mut keep_icon);
            }
            if let Some(e) = &k.pin_start {
                collect_one_entry_icons(e, &mut keep_icon);
            }
            if let Some(e) = &k.compress_to {
                collect_one_entry_icons(e, &mut keep_icon);
            }
        }
        if let Some(e) = &self.common_primary_verb {
            collect_one_entry_icons(e, &mut keep_icon);
        }
        for t in &self.send_to {
            if let Some(h) = &t.icon_hash {
                keep_icon(h);
            }
        }

        let disk = DiskCache {
            format: FORMAT,
            icons: used_icons,
            kinds: self.kinds.clone(),
            common_primary_verb: self.common_primary_verb.clone(),
            send_to: self.send_to.clone(),
        };
        serde_json::to_vec(&disk).ok()
    }
}

impl KindSnapshot {
    fn to_hoisted(
        &self,
        icons: &HashMap<String, Vec<u8>>,
        cached_labels: &mut Vec<String>,
    ) -> HoistedSlots {
        HoistedSlots {
            drive_actions: self
                .drive_actions
                .iter()
                .filter_map(|e| from_cached_entry(e, icons, "", cached_labels))
                .collect(),
            primary_app_verbs: self
                .primary_app_verbs
                .iter()
                .filter_map(|e| from_cached_entry(e, icons, "", cached_labels))
                .collect(),
            app_extensions: self
                .app_extensions
                .iter()
                .filter_map(|e| from_cached_entry(e, icons, "", cached_labels))
                .collect(),
            open_with: self
                .open_with
                .as_ref()
                .and_then(|e| from_cached_entry(e, icons, "", cached_labels)),
            run_as_admin: self
                .run_as_admin
                .as_ref()
                .and_then(|e| from_cached_entry(e, icons, "", cached_labels)),
            pin_start: self
                .pin_start
                .as_ref()
                .and_then(|e| from_cached_entry(e, icons, "", cached_labels)),
            compress_to: self
                .compress_to
                .as_ref()
                .and_then(|e| from_cached_entry(e, icons, "", cached_labels)),
            share_id: self.has_share.then_some(CMD_SHARE),
            ..Default::default()
        }
    }
}

fn from_disk_bytes(bytes: &[u8]) -> Option<CacheState> {
    let disk: DiskCache = serde_json::from_slice(bytes).ok()?;
    if disk.format != FORMAT {
        return None;
    }
    let mut icons = HashMap::with_capacity(disk.icons.len().min(MAX_ICONS));
    for (hash, b64) in disk.icons.into_iter().take(MAX_ICONS) {
        if let Some(raw) = b64_decode(&b64)
            && !raw.is_empty()
            && raw.len() <= MAX_ICON_BYTES
        {
            icons.insert(hash, raw);
        }
    }
    let last_seen_primary_label = disk.common_primary_verb.as_ref().and_then(|e| match e {
        CachedEntry::Item { label, .. } => Some(label.clone()),
        _ => None,
    });
    Some(CacheState {
        icons,
        kinds: disk.kinds.into_iter().take(MAX_CACHED_KINDS).collect(),
        common_primary_verb: disk.common_primary_verb,
        last_seen_primary_label,
        send_to: disk.send_to,
        dirty: false,
    })
}

fn is_loading_placeholder_entry(entry: &MenuEntry) -> bool {
    matches!(
        entry,
        MenuEntry::Item {
            id: 0,
            disabled: true,
            ..
        }
    )
}

fn replace_cached_submenu_children(
    entries: &mut [CachedEntry],
    norm_label: &str,
    next_children: &[CachedEntry],
) -> bool {
    let mut changed = false;
    for entry in entries.iter_mut() {
        if let CachedEntry::Submenu {
            label, children, ..
        } = entry
        {
            if normalize_label(label) == norm_label {
                if children.as_slice() != next_children {
                    *children = next_children.to_vec();
                    changed = true;
                }
            } else if replace_cached_submenu_children(children, norm_label, next_children) {
                changed = true;
            }
        }
    }
    changed
}

fn preserve_list_submenu_children(new_entries: &mut [CachedEntry], old_entries: &[CachedEntry]) {
    for entry in new_entries.iter_mut() {
        if let CachedEntry::Submenu {
            label, children, ..
        } = entry
        {
            let norm = normalize_label(label);
            if let Some(CachedEntry::Submenu {
                children: old_children,
                ..
            }) = old_entries.iter().find(|e| {
                matches!(e, CachedEntry::Submenu { label: ol, .. } if normalize_label(ol) == norm)
            }) {
                if children.is_empty() && !old_children.is_empty() {
                    *children = old_children.clone();
                } else if !children.is_empty() && !old_children.is_empty() {
                    preserve_list_submenu_children(children, old_children);
                }
            }
        }
    }
}

fn preserve_kind_submenu_children(new_snap: &mut KindSnapshot, old_snap: &KindSnapshot) {
    preserve_list_submenu_children(&mut new_snap.drive_actions, &old_snap.drive_actions);
    preserve_list_submenu_children(&mut new_snap.primary_app_verbs, &old_snap.primary_app_verbs);
    preserve_list_submenu_children(&mut new_snap.app_extensions, &old_snap.app_extensions);
    if let (Some(nw), Some(ow)) = (new_snap.open_with.as_mut(), old_snap.open_with.as_ref()) {
        preserve_list_submenu_children(std::slice::from_mut(nw), std::slice::from_ref(ow));
    }
    if let (Some(nc), Some(oc)) = (new_snap.compress_to.as_mut(), old_snap.compress_to.as_ref()) {
        preserve_list_submenu_children(std::slice::from_mut(nc), std::slice::from_ref(oc));
    }
}

fn to_cached_entry(
    entry: &MenuEntry,
    icons: &mut HashMap<String, Vec<u8>>,
    depth: usize,
) -> Option<CachedEntry> {
    if depth > MAX_SUBMENU_DEPTH {
        return None;
    }
    match entry {
        MenuEntry::Separator => Some(CachedEntry::Separator),
        MenuEntry::Item {
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
            ..
        } => {
            if is_loading_placeholder_entry(entry) {
                return None;
            }
            Some(CachedEntry::Item {
                label: label.clone(),
                shortcut: shortcut.clone(),
                disabled: *disabled,
                checked: *checked,
                radio: *radio,
                icon: icon.as_ref().and_then(|i| to_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
        MenuEntry::Submenu {
            label,
            disabled,
            children,
            icon,
            mnemonic,
        } => {
            let cached_children = if depth >= MAX_SUBMENU_DEPTH
                || (children.len() == 1 && is_loading_placeholder_entry(&children[0]))
            {
                Vec::new()
            } else {
                children
                    .iter()
                    .filter_map(|c| to_cached_entry(c, icons, depth + 1))
                    .collect()
            };
            Some(CachedEntry::Submenu {
                label: label.clone(),
                disabled: *disabled,
                children: cached_children,
                icon: icon.as_ref().and_then(|i| to_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
    }
}

fn from_cached_entry(
    entry: &CachedEntry,
    icons: &HashMap<String, Vec<u8>>,
    parent_path: &str,
    cached_labels: &mut Vec<String>,
) -> Option<MenuEntry> {
    match entry {
        CachedEntry::Separator => Some(MenuEntry::Separator),
        CachedEntry::Item {
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
        } => {
            let id = if *disabled {
                0
            } else {
                let idx = cached_labels.len() as u32;
                let max_ids = CMD_CACHED_EXT_END - CMD_CACHED_EXT_BASE;
                if idx <= max_ids {
                    let norm = normalize_label(label);
                    let path = if parent_path.is_empty() {
                        norm
                    } else {
                        format!("{parent_path}{PATH_SEP}{norm}")
                    };
                    cached_labels.push(path);
                    CMD_CACHED_EXT_BASE + idx
                } else {
                    0
                }
            };
            Some(MenuEntry::Item {
                id,
                label: label.clone(),
                shortcut: shortcut.clone(),
                disabled: *disabled,
                checked: *checked,
                radio: *radio,
                icon: icon.as_ref().and_then(|i| from_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
        CachedEntry::Submenu {
            label,
            disabled,
            children,
            icon,
            mnemonic,
        } => {
            let norm = normalize_label(label);
            let sub_path = if parent_path.is_empty() {
                norm
            } else {
                format!("{parent_path}{PATH_SEP}{norm}")
            };
            let resolved_children = if children.is_empty() {
                vec![loading_placeholder()]
            } else {
                children
                    .iter()
                    .filter_map(|c| from_cached_entry(c, icons, &sub_path, cached_labels))
                    .collect()
            };
            Some(MenuEntry::Submenu {
                label: label.clone(),
                disabled: *disabled,
                children: resolved_children,
                icon: icon.as_ref().and_then(|i| from_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
    }
}

fn to_cached_icon(icon: &MenuIcon, icons: &mut HashMap<String, Vec<u8>>) -> Option<CachedIcon> {
    match icon {
        MenuIcon::Named(name) => Some(CachedIcon::Named(name.clone())),
        MenuIcon::Ico(bytes) => intern_icon(icons, bytes).map(CachedIcon::IcoHash),
    }
}

fn from_cached_icon(icon: &CachedIcon, icons: &HashMap<String, Vec<u8>>) -> Option<MenuIcon> {
    match icon {
        CachedIcon::Named(name) => Some(MenuIcon::Named(name.clone())),
        CachedIcon::IcoHash(hash) => icons.get(hash).cloned().map(MenuIcon::Ico),
    }
}

fn intern_icon(icons: &mut HashMap<String, Vec<u8>>, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    let hash = fnv1a_hex(bytes);
    if !icons.contains_key(&hash) {
        if icons.len() >= MAX_ICONS * 2 {
            // Keep memory bounded between disk GCs.
            return None;
        }
        icons.insert(hash.clone(), bytes.to_vec());
    }
    Some(hash)
}

fn collect_entry_icons(entries: &[CachedEntry], keep: &mut impl FnMut(&str)) {
    for e in entries {
        collect_one_entry_icons(e, keep);
    }
}

fn collect_one_entry_icons(entry: &CachedEntry, keep: &mut impl FnMut(&str)) {
    match entry {
        CachedEntry::Item { icon, .. } => {
            if let Some(CachedIcon::IcoHash(h)) = icon {
                keep(h);
            }
        }
        CachedEntry::Submenu { icon, children, .. } => {
            if let Some(CachedIcon::IcoHash(h)) = icon {
                keep(h);
            }
            collect_entry_icons(children, keep);
        }
        CachedEntry::Separator => {}
    }
}

fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

const B64_ENC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ENC[((n >> 18) & 63) as usize] as char);
        out.push(B64_ENC[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ENC[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ENC[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn b64_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a' + 26)),
            b'0'..=b'9' => Some(u32::from(b - b'0' + 52)),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if pad2 && !pad3 {
            return None;
        }
        let v2 = if pad2 { 0 } else { val(chunk[2])? };
        let v3 = if pad3 { 0 } else { val(chunk[3])? };
        let n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((n >> 16) & 0xFF) as u8);
        if !pad2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !pad3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrips_all_lengths() {
        for len in 0..=37 {
            let raw: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let enc = b64_encode(&raw);
            assert_eq!(b64_decode(&enc), Some(raw));
        }
    }

    #[test]
    fn disk_roundtrip_deduplicates_icons_and_assigns_cached_ids() {
        let shared_ico = vec![0u8, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0];
        let mut state = CacheState::default();
        let npp = MenuEntry::Item {
            id: 0x10005,
            label: "Edit with Notepad++".into(),
            shortcut: None,
            disabled: false,
            checked: false,
            radio: false,
            icon: Some(MenuIcon::Ico(shared_ico.clone())),
            mnemonic: Some('n'),
        };
        let hoisted = HoistedSlots {
            primary_app_verbs: vec![npp.clone()],
            app_extensions: vec![MenuEntry::Submenu {
                label: "WinRAR".into(),
                disabled: false,
                children: vec![loading_placeholder()],
                icon: Some(MenuIcon::Ico(shared_ico.clone())),
                mnemonic: None,
            }],
            open_with: Some(MenuEntry::Submenu {
                label: "Open with".into(),
                disabled: false,
                children: vec![MenuEntry::Item {
                    id: 0x10009,
                    label: "Notepad".into(),
                    shortcut: None,
                    disabled: false,
                    checked: false,
                    radio: false,
                    icon: Some(MenuIcon::Ico(shared_ico.clone())),
                    mnemonic: None,
                }],
                icon: Some(MenuIcon::Named("app-window".into())),
                mnemonic: Some('h'),
            }),
            share_id: Some(0x10010),
            ..Default::default()
        };

        assert!(state.upsert_kind(".txt", &hoisted, true));
        assert!(state.upsert_kind(".log", &hoisted, true));
        // Second click on same .txt should NOT mark dirty again.
        assert!(!state.upsert_kind(".txt", &hoisted, true));
        // Seen across two extensions -> promoted to common_primary_verb.
        assert!(state.common_primary_verb.is_some());

        let bytes = state.to_disk_bytes().expect("serialize");
        let reloaded = from_disk_bytes(&bytes).expect("deserialize");
        // All 3 uses of `shared_ico` across 2 kinds deduplicate into 1 icon entry.
        assert_eq!(reloaded.icons.len(), 1);
        assert_eq!(reloaded.kinds.len(), 2);

        let snap = reloaded.kinds.iter().find(|k| k.key == ".txt").unwrap();
        let mut labels = Vec::new();
        let preview = snap.to_hoisted(&reloaded.icons, &mut labels);
        assert_eq!(preview.share_id, Some(CMD_SHARE));
        assert_eq!(preview.primary_app_verbs.len(), 1);
        match &preview.primary_app_verbs[0] {
            MenuEntry::Item { id, label, icon, .. } => {
                assert_eq!(*id, CMD_CACHED_EXT_BASE);
                assert_eq!(label, "Edit with Notepad++");
                assert_eq!(*icon, Some(MenuIcon::Ico(shared_ico)));
            }
            _ => panic!("expected item"),
        }
        // Deferred submenu stays collapsed with a fresh loading placeholder.
        match &preview.app_extensions[0] {
            MenuEntry::Submenu { children, .. } => {
                assert_eq!(children.len(), 1);
                assert!(is_loading_placeholder_entry(&children[0]));
            }
            _ => panic!("expected submenu"),
        }
        assert_eq!(labels[0], "edit with notepad++");
        assert_eq!(labels[1], format!("open with{PATH_SEP}notepad"));
    }

    #[test]
    fn warmed_standin_never_overwrites_real_cached_kind_and_skips_lnk() {
        assert_eq!(cache_key_for_warmer(".lnk"), None);
        assert_eq!(cache_key_for_warmer(".LNK"), None);
        assert_eq!(cache_key_for_warmer(".txt"), Some(".txt".into()));

        let real_hoisted = HoistedSlots {
            primary_app_verbs: vec![MenuEntry::Item {
                id: 0x10001,
                label: "Edit with Notepad++".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('n'),
            }],
            ..Default::default()
        };
        record_for_key(".lnk", &real_hoisted, true);

        // Simulated startup warm-up with missing primary verb must NOT clobber `.lnk`.
        let stale_warm = HoistedSlots {
            app_extensions: vec![MenuEntry::Item {
                id: 0x10002,
                label: "Other".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }],
            ..Default::default()
        };
        record_warmed(".lnk", &stale_warm);

        let guard = STATE.lock().unwrap();
        let snap = guard
            .as_ref()
            .unwrap()
            .kinds
            .iter()
            .find(|k| k.key == ".lnk")
            .unwrap();
        assert_eq!(snap.primary_app_verbs.len(), 1);
    }

    #[test]
    fn cache_key_distinguishes_drives_from_folders() {
        let drive = ExplorerTarget {
            folder: PathBuf::from(r"C:\"),
            selected: vec![PathBuf::from(r"C:\")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: crate::shell_menu::ViewSnapshot::default(),
        };
        assert_eq!(cache_key_for_target(&drive), "drive");

        let folder = ExplorerTarget {
            folder: PathBuf::from(r"C:\"),
            selected: vec![PathBuf::from(r"C:\Windows")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: crate::shell_menu::ViewSnapshot::default(),
        };
        assert_eq!(cache_key_for_target(&folder), "folder");
    }

    #[test]
    fn record_submenu_children_survives_deferred_live_refresh() {
        let desktop = ExplorerTarget {
            folder: PathBuf::from(r"C:\Users\Test\Desktop"),
            selected: Vec::new(),
            is_desktop: true,
            defview_hwnd: 0,
            top_hwnd: 0,
            source_hwnd: 0,
            lparam: 0,
            view: crate::shell_menu::ViewSnapshot::default(),
        };
        let initial = HoistedSlots {
            app_extensions: vec![MenuEntry::Submenu {
                label: "New+".into(),
                disabled: false,
                children: vec![loading_placeholder()],
                icon: None,
                mnemonic: None,
            }],
            ..Default::default()
        };
        record_live(&desktop, &initial);
        record_submenu_children(
            &desktop,
            "new+",
            &[MenuEntry::Item {
                id: 0x10050,
                label: "DownloadList.txt".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: None,
            }],
        );
        // Subsequent deferred live reply must not wipe cached `New+` children.
        record_live(&desktop, &initial);

        let preview = lookup_preview(&desktop).expect("cached desktop preview");
        let new_plus = preview
            .hoisted
            .app_extensions
            .iter()
            .find_map(|e| match e {
                MenuEntry::Submenu {
                    label, children, ..
                } if label == "New+" => Some(children),
                _ => None,
            })
            .expect("New+ submenu in preview");
        assert!(new_plus.iter().any(|e| matches!(
            e,
            MenuEntry::Item { label, .. } if label == "DownloadList.txt"
        )));
    }

    #[test]
    fn clear_resets_in_memory_state_and_dirty_flag() {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(CacheState::default);
        state.dirty = true;
        state.last_seen_primary_label = Some("sample".into());
        drop(guard);

        let _ = clear();
        let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.as_ref().expect("state initialized");
        assert!(!state.dirty);
        assert!(state.kinds.is_empty());
        assert!(state.icons.is_empty());
        assert!(state.send_to.is_empty());
        assert!(state.last_seen_primary_label.is_none());
    }
}
