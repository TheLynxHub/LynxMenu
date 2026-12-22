//! Locale-proof canonical identification for built-in Windows context menu items.
//!
//! Loads Windows' own localized labels once from system resource DLLs as datafiles
//! (never executing `DllMain` and immediately releasing any DLL we loaded), mapping
//! each normalized localized title back to a stable English canonical key. This keeps
//! saved profiles, icon matching, and built-in item recognition working identically
//! across Windows display languages at practically zero RAM cost.

use std::collections::HashMap;
use std::sync::OnceLock;

use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE, LoadLibraryExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyMenu, GetMenuItemInfoW, LoadMenuW, LoadStringW, MENUITEMINFOW, MIIM_STRING,
};
use windows::core::{HSTRING, PCWSTR};

struct MuiTable {
    /// Normalized localized (or English canonical) label -> stable canonical key.
    to_canonical: HashMap<String, &'static str>,
    /// Localized `"undo"` string prefix (lowercased, without trailing space) for dynamic `"Undo <action>"`.
    undo_label: Option<String>,
}

static MUI_TABLE: OnceLock<MuiTable> = OnceLock::new();

const LOAD_RESOURCE_FLAGS: windows::Win32::System::LibraryLoader::LOAD_LIBRARY_FLAGS =
    windows::Win32::System::LibraryLoader::LOAD_LIBRARY_FLAGS(
        LOAD_LIBRARY_AS_DATAFILE.0 | LOAD_LIBRARY_AS_IMAGE_RESOURCE.0,
    );

/// Canonicalizes a Windows menu label if it matches a known built-in MUI resource.
/// Returns `None` for third-party extensions, custom submenus, or unrecognized items.
pub fn canonical_key(label: &str) -> Option<&'static str> {
    let norm = clean_mui_label(label);
    if norm.is_empty() {
        return None;
    }
    table().to_canonical.get(&norm).copied()
}

/// Returns `true` if `label` represents Windows' `"Undo"` or a dynamic `"Undo <action>"`
/// entry in either English or the active Windows display language.
pub fn is_undo_label(label: &str) -> bool {
    let norm = clean_mui_label(label);
    if norm.is_empty() {
        return false;
    }
    if norm == "undo" || norm.starts_with("undo ") {
        return true;
    }
    if let Some(local) = table().undo_label.as_deref()
        && !local.is_empty()
    {
        return norm == local
            || norm
                .strip_prefix(local)
                .is_some_and(|rest| rest.starts_with(char::is_whitespace));
    }
    false
}

/// Normalizes a raw Win32/MUI menu string for locale-independent lookup:
/// strips `&` mnemonics (`&&` -> `&`), trailing `\tShortcut`, trailing CJK `(&X)` accelerators,
/// trailing ellipsis (`...` / `…`), and lowercases using full Unicode rules.
pub(crate) fn clean_mui_label(raw: &str) -> String {
    let (clean, _, _) = lynxmenu_protocol::parse_menu_label(raw);
    let mut s = clean.trim();
    // Strip trailing CJK-style accelerator hints like `(&C)` or `(C)` after `&` removal.
    if let Some(open) = s.rfind('(')
        && s.ends_with(')')
    {
        let inner = &s[open + 1..s.len() - 1];
        if inner.chars().count() == 1 && inner.chars().all(|c| c.is_ascii_alphanumeric()) {
            s = s[..open].trim_end();
        }
    }
    s.trim_end_matches("...")
        .trim_end_matches('…')
        .trim()
        .to_lowercase()
}

fn table() -> &'static MuiTable {
    MUI_TABLE.get_or_init(load_mui_table)
}

impl MuiTable {
    fn new() -> Self {
        Self {
            to_canonical: HashMap::with_capacity(96),
            undo_label: None,
        }
    }

    fn insert(&mut self, raw: &str, canonical: &'static str) {
        let norm = clean_mui_label(raw);
        if norm.is_empty() {
            return;
        }
        if canonical == "undo" && self.undo_label.is_none() && norm != "undo" {
            self.undo_label = Some(norm.clone());
        }
        // Keep the first (highest-priority) mapping if two distinct IDs collide in a locale.
        self.to_canonical.entry(norm).or_insert(canonical);
    }

    #[cfg(test)]
    fn from_pairs(pairs: &[(&str, &'static str)]) -> Self {
        let mut t = Self::new();
        for &(raw, canonical) in pairs {
            t.insert(raw, canonical);
        }
        t
    }
}

/// Executes `f` with a resource-only handle to `dll`, preferring an already-loaded module
/// and immediately freeing any handle we had to open dynamically.
fn with_resource_dll(dll: &str, f: impl FnOnce(windows::Win32::Foundation::HMODULE)) {
    let name = HSTRING::from(dll);
    let already_loaded = unsafe { GetModuleHandleW(PCWSTR(name.as_ptr())) }.ok();
    let (hmod, loaded_dynamic) = match already_loaded {
        Some(h) if !h.is_invalid() => (h, false),
        _ => match unsafe { LoadLibraryExW(PCWSTR(name.as_ptr()), None, LOAD_RESOURCE_FLAGS) } {
            Ok(h) if !h.is_invalid() => (h, true),
            _ => return,
        },
    };
    f(hmod);
    if loaded_dynamic {
        let _ = unsafe { FreeLibrary(hmod) };
    }
}

fn load_strings(table: &mut MuiTable, dll: &str, items: &[(u32, &'static str)]) {
    with_resource_dll(dll, |hmod| {
        let mut buf = [0u16; 260];
        for &(res_id, canonical) in items {
            let len = unsafe {
                LoadStringW(
                    Some(hmod.into()),
                    res_id,
                    windows::core::PWSTR(buf.as_mut_ptr()),
                    buf.len() as i32,
                )
            };
            if len > 0 {
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                table.insert(&s, canonical);
            }
        }
    });
}

fn load_menus(
    table: &mut MuiTable,
    dll: &str,
    menus: &[(u32, &[(u32, &'static str)])],
) {
    with_resource_dll(dll, |hmod| {
        let mut buf = [0u16; 260];
        for &(menu_id, items) in menus {
            let Ok(hmenu) = (unsafe {
                LoadMenuW(Some(hmod.into()), PCWSTR(menu_id as usize as *const u16))
            })
            else {
                continue;
            };
            if hmenu.is_invalid() {
                continue;
            }
            for &(cmd_id, canonical) in items {
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_STRING,
                    dwTypeData: windows::core::PWSTR(buf.as_mut_ptr()),
                    cch: buf.len() as u32,
                    ..Default::default()
                };
                if unsafe { GetMenuItemInfoW(hmenu, cmd_id, false, &mut info) }.is_ok()
                    && info.cch > 0
                {
                    let len = (info.cch as usize).min(buf.len());
                    let s = String::from_utf16_lossy(&buf[..len]);
                    table.insert(&s, canonical);
                }
            }
            let _ = unsafe { DestroyMenu(hmenu) };
        }
    });
}

fn load_mui_table() -> MuiTable {
    let mut t = MuiTable::new();

    // Priority order matches Nilesoft Shell (`Initializer::load_mui`): shell32 core menus first.
    load_menus(
        &mut t,
        "shell32.dll",
        &[
            (208, &[(1, "open with")]),
            (
                210,
                &[
                    (16, "create shortcut"),
                    (17, "delete"),
                    (18, "rename"),
                    (24, "cut"),
                    (25, "copy"),
                    (26, "paste"),
                ],
            ),
            (211, &[(19, "properties")]),
            (
                215,
                &[
                    (28673, "sort by"),
                    (28674, "view"),
                    (28676, "group by"),
                    (28699, "undo"),
                    (28700, "paste shortcut"),
                    (28704, "redo"),
                    (28722, "customize this folder"),
                    (28931, "refresh"),
                ],
            ),
            (
                217,
                &[
                    (28702, "copy to folder"),
                    (28703, "move to folder"),
                ],
            ),
            (218, &[(29698, "show desktop icons")]),
            (223, &[(79, "send to")]),
            (
                225,
                &[(9, "disconnect network drive"), (14, "map network drive")],
            ),
            (226, &[(139, "restore")]),
            (228, &[(1, "add a network location")]),
            (247, &[(8, "format"), (9, "disconnect"), (10, "eject")]),
            (262, &[(0, "include in library")]),
        ],
    );

    load_strings(
        &mut t,
        "shell32.dll",
        &[
            (10564, "empty recycle bin"),
            (30315, "new"),
            (30328, "copy as path"),
            (30329, "copy path"),
            (31250, "print"),
            (31450, "close"),
            (37398, "edit"),
            (37411, "open in new window"),
            (37616, "open in new tab"),
            (51201, "pin to start"),
            (51260, "preview"),
            (51377, "pin to quick access"),
            (51379, "unpin from quick access"),
            (51389, "add to favorites"),
            (51390, "remove from favorites"),
            (51394, "unpin from start"),
        ],
    );

    load_strings(
        &mut t,
        "windows.storage.dll",
        &[(8517, "open in new window"), (8519, "open in new tab")],
    );

    load_strings(
        &mut t,
        "appresolver.dll",
        &[
            (8550, "open"),
            (8551, "run as administrator"),
            (8558, "run as different user"),
        ],
    );

    load_strings(
        &mut t,
        "ntshrui.dll",
        &[(103, "give access to"), (107, "share")],
    );

    load_strings(&mut t, "acppage.dll", &[(2022, "troubleshoot compatibility")]);
    load_strings(&mut t, "explorerframe.dll", &[(49927, "select")]);
    load_strings(&mut t, "display.dll", &[(4, "display settings")]);
    load_strings(&mut t, "themecpl.dll", &[(10, "personalize")]);
    load_strings(&mut t, "stobject.dll", &[(416, "next desktop background")]);
    load_strings(&mut t, "twext.dll", &[(1037, "restore previous versions")]);

    load_menus(
        &mut t,
        "user32.dll",
        &[(
            16,
            &[
                (61440, "size"),
                (61456, "move"),
                (61472, "minimize"),
                (61488, "maximize"),
                (61536, "close"),
            ],
        )],
    );

    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_mui_label_strips_mnemonics_shortcuts_cjk_and_ellipsis() {
        assert_eq!(clean_mui_label("&Copy\tCtrl+C"), "copy");
        assert_eq!(clean_mui_label("Open &with..."), "open with");
        assert_eq!(clean_mui_label("Properties…"), "properties");
        assert_eq!(clean_mui_label("剪切(&T)"), "剪切");
        assert_eq!(clean_mui_label("Copier (C)"), "copier");
        assert_eq!(clean_mui_label("A && B"), "a & b");
        assert_eq!(clean_mui_label("  Löschen  "), "löschen");
    }

    #[test]
    fn localized_table_maps_non_english_labels_and_undo_prefix() {
        let t = MuiTable::from_pairs(&[
            ("کپی", "copy"),
            ("&Copier", "copy"),
            ("&Partager", "share"),
            ("Eigenschaften...", "properties"),
            ("&Annuler", "undo"),
        ]);
        assert_eq!(t.to_canonical.get("کپی").copied(), Some("copy"));
        assert_eq!(t.to_canonical.get("copier").copied(), Some("copy"));
        assert_eq!(t.to_canonical.get("partager").copied(), Some("share"));
        assert_eq!(t.to_canonical.get("eigenschaften").copied(), Some("properties"));
        assert_eq!(t.undo_label.as_deref(), Some("annuler"));
        // Earlier entry wins on collision.
        let mut collide = MuiTable::from_pairs(&[("Same", "first")]);
        collide.insert("Same", "second");
        assert_eq!(collide.to_canonical.get("same").copied(), Some("first"));
    }

    #[test]
    fn loads_core_windows_mui_strings_for_active_locale() {
        let t = table();
        let expected = [
            "cut",
            "copy",
            "paste",
            "rename",
            "delete",
            "properties",
            "view",
            "sort by",
            "group by",
            "refresh",
            "open",
            "open with",
            "send to",
            "share",
            "run as administrator",
            "empty recycle bin",
            "display settings",
            "personalize",
        ];
        let mut present = std::collections::HashSet::new();
        for &v in t.to_canonical.values() {
            present.insert(v);
        }
        for key in expected {
            assert!(
                present.contains(key),
                "expected MUI canonical key {key:?} to be resolved from Windows resources"
            );
        }
        assert!(is_undo_label("Undo Rename"));
        assert!(!is_undo_label("7-Zip"));
    }
}
