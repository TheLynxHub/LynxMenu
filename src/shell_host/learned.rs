//! Persistent menu learning (`menu-learned.json`) without storing any full file paths.
//!
//! Remembers:
//! - The last 3 item kinds right-clicked (e.g. `.zip`, `Directory`, `Directory\Background`)
//!   so `--shell-host --spare` pre-warms their extensions in low priority.
//! - Kinds that previously hung or crashed the host, skipping them during warm-up until
//!   they succeed 3 times in a row.
//! - Submenus whose fill time exceeded [`SLOW_SUBMENU_MS`], switching them to lazy fill.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const RECENT_KINDS: usize = 3;
pub const SLOW_SUBMENUS_KEPT: usize = 16;
const STUCK_KINDS_KEPT: usize = 32;
const FINE_AGAIN: u8 = 3;
const FORMAT: u32 = 1;
const SAVE_AFTER: Duration = Duration::from_secs(2);
pub const SLOW_SUBMENU_MS: u64 = 30;

pub const BACKGROUND_KIND: &str = r"Directory\Background";
pub const FOLDER_KIND: &str = "Directory";
pub const DRIVE_KIND: &str = "Drive";
pub const BARE_KIND: &str = "*";

/// A menu target for a spare host to warm up with (no paths persisted to disk).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warmer {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Stuck {
    kind: String,
    fine: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Learned {
    pub recent: Vec<Warmer>,
    pub slow: Vec<String>,
    stuck: Vec<Stuck>,
}

impl Default for Learned {
    fn default() -> Self {
        Self::new()
    }
}

impl Learned {
    pub const fn new() -> Self {
        Self {
            recent: Vec::new(),
            slow: Vec::new(),
            stuck: Vec::new(),
        }
    }

    /// Returns whether a new kind entered the top-3 list (worth persisting).
    pub fn right_clicked(&mut self, kind: &str, path: &Path) -> bool {
        if !is_plain_kind(kind) {
            return false;
        }
        let known = self.recent.len();
        self.recent.retain(|w| !w.kind.eq_ignore_ascii_case(kind));
        let is_new = self.recent.len() == known;
        self.recent.insert(
            0,
            Warmer {
                kind: kind.to_owned(),
                path: Some(path.to_path_buf()),
            },
        );
        self.recent.truncate(RECENT_KINDS);
        is_new
    }

    pub fn to_warm_up_with(&self) -> Vec<Warmer> {
        self.recent
            .iter()
            .filter(|w| !self.is_stuck(&w.kind))
            .cloned()
            .collect()
    }

    pub fn is_stuck(&self, kind: &str) -> bool {
        self.stuck.iter().any(|s| s.kind.eq_ignore_ascii_case(kind))
    }

    pub fn gave_up_on(&mut self, kind: &str) -> bool {
        if !is_plain_kind(kind) {
            return false;
        }
        if let Some(at) = self
            .stuck
            .iter()
            .position(|s| s.kind.eq_ignore_ascii_case(kind))
        {
            return std::mem::take(&mut self.stuck[at].fine) != 0;
        }
        if self.stuck.len() >= STUCK_KINDS_KEPT {
            self.stuck.remove(0);
        }
        self.stuck.push(Stuck {
            kind: kind.to_owned(),
            fine: 0,
        });
        true
    }

    pub fn read_well(&mut self, kind: &str) -> bool {
        let Some(at) = self
            .stuck
            .iter()
            .position(|s| s.kind.eq_ignore_ascii_case(kind))
        else {
            return false;
        };
        self.stuck[at].fine += 1;
        if self.stuck[at].fine >= FINE_AGAIN {
            self.stuck.remove(at);
        }
        true
    }

    /// Records a submenu's normalized label as slow (switches it to lazy fill).
    pub fn record_slow_submenu(&mut self, norm_label: &str) -> bool {
        let clean = norm_label.trim().to_ascii_lowercase();
        if clean.is_empty() || self.slow.iter().any(|s| s == &clean) {
            return false;
        }
        if self.slow.len() >= SLOW_SUBMENUS_KEPT {
            self.slow.remove(0);
        }
        self.slow.push(clean);
        true
    }
}

/// Only allows generic item kinds (no slashes into full paths, no colons/drive letters).
pub fn is_plain_kind(kind: &str) -> bool {
    if kind.is_empty() || kind.len() > 32 {
        return false;
    }
    if matches!(kind, BACKGROUND_KIND | FOLDER_KIND | DRIVE_KIND | BARE_KIND) {
        return true;
    }
    kind.starts_with('.')
        && kind.len() >= 2
        && !kind.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
}

/// Stand-in target created inside `%TEMP%\lynxmenu-warm\` when warming up a persisted kind.
pub struct StandIn {
    pub path: PathBuf,
    pub background: bool,
    cleanup_file: bool,
}

impl StandIn {
    pub fn of(warmer: &Warmer, exe: &Path, warm_dir: &Path) -> Option<Self> {
        if let Some(p) = warmer.path.as_ref().filter(|p| p.exists()) {
            return Some(Self {
                path: p.clone(),
                background: warmer.kind == BACKGROUND_KIND,
                cleanup_file: false,
            });
        }
        if warmer.kind == BACKGROUND_KIND {
            return Some(Self {
                path: warm_dir.to_path_buf(),
                background: true,
                cleanup_file: false,
            });
        }
        if warmer.kind == FOLDER_KIND {
            let dir = warm_dir.join("folder");
            let _ = std::fs::create_dir_all(&dir);
            return Some(Self {
                path: dir,
                background: false,
                cleanup_file: false,
            });
        }
        if warmer.kind == DRIVE_KIND {
            let root = PathBuf::from(r"C:\");
            return root.exists().then_some(Self {
                path: root,
                background: false,
                cleanup_file: false,
            });
        }
        if warmer.kind.eq_ignore_ascii_case(".exe") {
            return Some(Self {
                path: exe.to_path_buf(),
                background: false,
                cleanup_file: false,
            });
        }
        if warmer.kind == BARE_KIND {
            let file = warm_dir.join("warm");
            let _ = std::fs::write(&file, b"");
            return file.exists().then_some(Self {
                path: file,
                background: false,
                cleanup_file: true,
            });
        }
        if is_plain_kind(&warmer.kind) {
            let file = warm_dir.join(format!("warm{}", warmer.kind));
            let _ = std::fs::write(&file, b"");
            return file.exists().then_some(Self {
                path: file,
                background: false,
                cleanup_file: true,
            });
        }
        None
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        if self.cleanup_file {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    format: u32,
    kinds: Vec<String>,
    slow: Vec<String>,
    stuck: Vec<Stuck>,
}

fn to_text(learned: &Learned) -> serde_json::Result<String> {
    let saved = Saved {
        format: FORMAT,
        kinds: learned
            .recent
            .iter()
            .filter(|w| is_plain_kind(&w.kind))
            .map(|w| w.kind.clone())
            .collect(),
        slow: learned.slow.clone(),
        stuck: learned
            .stuck
            .iter()
            .filter(|s| is_plain_kind(&s.kind))
            .cloned()
            .collect(),
    };
    serde_json::to_string_pretty(&saved)
}

fn from_text(text: &[u8]) -> Option<Learned> {
    let saved: Saved = serde_json::from_slice(text).ok()?;
    if saved.format != FORMAT {
        return None;
    }
    Some(Learned {
        recent: saved
            .kinds
            .into_iter()
            .filter(|k| is_plain_kind(k))
            .take(RECENT_KINDS)
            .map(|kind| Warmer { kind, path: None })
            .collect(),
        slow: saved
            .slow
            .into_iter()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .take(SLOW_SUBMENUS_KEPT)
            .collect(),
        stuck: saved
            .stuck
            .into_iter()
            .filter(|s| is_plain_kind(&s.kind))
            .take(STUCK_KINDS_KEPT)
            .collect(),
    })
}

fn learned_path() -> PathBuf {
    crate::config::config_path().with_file_name("menu-learned.json")
}

static STATE: Mutex<Option<Learned>> = Mutex::new(None);
static SAVING: AtomicBool = AtomicBool::new(false);
static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn with_state<R>(f: impl FnOnce(&mut Learned) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let learned = guard.get_or_insert_with(|| {
        std::fs::read(learned_path())
            .ok()
            .and_then(|bytes| from_text(&bytes))
            .unwrap_or_default()
    });
    f(learned)
}

fn save_soon() {
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    let generation = GENERATION.load(Ordering::Acquire);
    let _ = std::thread::Builder::new()
        .name("lynxmenu-learned-save".into())
        .spawn(move || {
            std::thread::sleep(SAVE_AFTER);
            SAVING.store(false, Ordering::Release);
            if GENERATION.load(Ordering::Acquire) != generation {
                return;
            }
            let text = with_state(|l| to_text(l).ok());
            if let Some(text) = text {
                let path = learned_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let tmp = path.with_extension("json.tmp");
                if std::fs::write(&tmp, text).is_ok() {
                    let _ = std::fs::rename(&tmp, &path);
                }
            }
        });
}

/// Current on-disk size of `menu-learned.json` in bytes (`0` if missing).
pub(crate) fn cache_bytes() -> u64 {
    std::fs::metadata(learned_path()).map(|m| m.len()).unwrap_or(0)
}

/// Clears learned history in memory, cancels pending saves, and deletes `menu-learned.json`.
pub(crate) fn clear() -> Result<(), String> {
    GENERATION.fetch_add(1, Ordering::AcqRel);
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(Learned::new());
    let path = learned_path();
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

pub fn right_clicked(kind: &str, path: &Path) {
    if with_state(|l| l.right_clicked(kind, path)) {
        save_soon();
    }
}

pub fn gave_up_on(kind: &str) {
    if with_state(|l| l.gave_up_on(kind)) {
        save_soon();
    }
}

pub fn read_well(kind: &str) {
    if with_state(|l| l.read_well(kind)) {
        save_soon();
    }
}

pub fn record_slow_submenu(norm_label: &str) {
    if with_state(|l| l.record_slow_submenu(norm_label)) {
        save_soon();
    }
}

pub fn warmers() -> Vec<Warmer> {
    with_state(|l| l.to_warm_up_with())
}

pub fn slow_submenus() -> Vec<String> {
    with_state(|l| l.slow.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_only_plain_kinds_and_never_paths() {
        let mut l = Learned::new();
        assert!(l.right_clicked(".zip", Path::new(r"C:\Users\Alice\secret.zip")));
        assert!(l.right_clicked(FOLDER_KIND, Path::new(r"C:\Users\Alice\Docs")));
        assert!(l.right_clicked(BACKGROUND_KIND, Path::new(r"C:\Users\Alice\Desktop")));
        assert!(!l.right_clicked(r"C:\Users\Alice\secret.txt", Path::new(r"C:\x")));
        assert!(l.right_clicked(".pdf", Path::new(r"C:\Users\Alice\tax.pdf")));
        assert_eq!(l.recent.len(), RECENT_KINDS);
        assert_eq!(l.recent[0].kind, ".pdf");

        let json = to_text(&l).expect("serialize");
        assert!(!json.contains("Alice"));
        assert!(!json.contains("secret"));
        let back = from_text(json.as_bytes()).expect("deserialize");
        assert_eq!(back.recent.len(), RECENT_KINDS);
        assert!(back.recent.iter().all(|w| w.path.is_none()));
    }

    #[test]
    fn skips_stuck_kind_until_three_clean_reads() {
        let mut l = Learned::new();
        l.right_clicked(".zip", Path::new(r"C:\a.zip"));
        assert!(l.gave_up_on(".zip"));
        assert!(l.to_warm_up_with().is_empty());
        assert!(l.read_well(".zip"));
        assert!(l.is_stuck(".zip"));
        assert!(l.read_well(".zip"));
        assert!(l.is_stuck(".zip"));
        assert!(l.read_well(".zip"));
        assert!(!l.is_stuck(".zip"));
        assert_eq!(l.to_warm_up_with().len(), 1);
    }

    #[test]
    fn caps_and_dedups_slow_submenus() {
        let mut l = Learned::new();
        assert!(l.record_slow_submenu("TortoiseGit"));
        assert!(!l.record_slow_submenu("tortoisegit"));
        for i in 0..20 {
            l.record_slow_submenu(&format!("sub-{i}"));
        }
        assert_eq!(l.slow.len(), SLOW_SUBMENUS_KEPT);
        assert!(!l.slow.contains(&"tortoisegit".to_owned()));
        assert!(l.slow.contains(&"sub-19".to_owned()));
    }

    #[test]
    fn clear_empties_learned_state_and_bumps_generation() {
        let before = GENERATION.load(Ordering::Acquire);
        {
            let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
            let learned = guard.get_or_insert_with(Learned::new);
            learned.record_slow_submenu("WinRAR");
        }
        let _ = clear();
        assert!(GENERATION.load(Ordering::Acquire) > before);
        let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let learned = guard.as_ref().expect("state initialized");
        assert!(learned.recent.is_empty());
        assert!(learned.slow.is_empty());
        assert!(learned.stuck.is_empty());
    }
}
