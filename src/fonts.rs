use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use gpui_kit::{App, SharedString};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FileOpenDialog, IFileOpenDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR};

use crate::config::FontPreference;
use crate::i18n::Language;

/// Previous Windows 11 system UI font fallback chain (kept selectable as a built-in option).
pub const WINDOWS_UI_FONT_CANDIDATES: &[&str] =
    &["Segoe UI Variable", "Segoe UI Variable Text", "Segoe UI"];

const MAX_FONT_FILE_BYTES: u64 = 50 * 1024 * 1024;
const MAX_SIBLING_FONT_FILES: usize = 16;

/// Tracks custom font file paths already registered with DirectWrite so repeated
/// applies never append duplicate in-memory font copies.
fn loaded_font_files() -> &'static Mutex<HashSet<PathBuf>> {
    static LOADED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    LOADED.get_or_init(|| Mutex::new(HashSet::new()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedFont {
    pub family: SharedString,
    /// Set when a configured custom font file could not be loaded and we fell back.
    pub error: Option<String>,
}

/// Filters, sorts, and deduplicates installed font family names for the Settings picker.
pub fn filter_and_sort_font_names(names: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = names
        .into_iter()
        .filter(|name| {
            let trimmed = name.trim();
            !trimmed.is_empty() && !trimmed.starts_with('@') && !trimmed.starts_with('.')
        })
        .collect();
    out.sort_by(|a, b| {
        a.to_ascii_lowercase()
            .cmp(&b.to_ascii_lowercase())
            .then_with(|| a.cmp(b))
    });
    let mut seen: HashSet<String> = HashSet::with_capacity(out.len());
    out.retain(|name| seen.insert(name.to_ascii_lowercase()));
    out
}

/// Returns all clean, alphabetically sorted system font family names available to GPUI.
pub fn list_system_fonts(cx: &App) -> Vec<String> {
    filter_and_sort_font_names(cx.text_system().all_font_names())
}

/// Picks the first candidate installed on the machine, or the first candidate as fallback.
pub fn resolve_from_candidates(candidates: &[&str], available: &[String]) -> SharedString {
    for &candidate in candidates {
        if let Some(exact) = available
            .iter()
            .find(|name| name.eq_ignore_ascii_case(candidate))
        {
            return exact.clone().into();
        }
    }
    candidates.first().copied().unwrap_or("Segoe UI").into()
}

/// Resolves the active default font family for a given language.
pub fn resolve_language_default_font(lang: Language, cx: &App) -> SharedString {
    let available = cx.text_system().all_font_names();
    resolve_from_candidates(lang.font_candidates(), &available)
}

/// Resolves the classic Windows 11 system UI font (`Segoe UI Variable` -> `Segoe UI`).
pub fn resolve_windows_ui_font(cx: &App) -> SharedString {
    let available = cx.text_system().all_font_names();
    resolve_from_candidates(WINDOWS_UI_FONT_CANDIDATES, &available)
}

/// Loads a `.ttf`, `.otf`, or `.ttc` font file (plus matching sibling weight files in the
/// same folder) into GPUI's DirectWrite text system and returns the registered family name.
pub fn load_font_file(path: &Path, cx: &App) -> Result<String, String> {
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("Could not read font file '{}': {e}", path.display()))?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(format!("'{}' is not a valid font file.", path.display()));
    }
    if meta.len() > MAX_FONT_FILE_BYTES {
        return Err(format!(
            "Font file '{}' exceeds the 50 MB size limit.",
            path.display()
        ));
    }

    let primary_bytes = std::fs::read(path)
        .map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
    let parsed_family = parse_font_family_name(&primary_bytes).ok_or_else(|| {
        format!(
            "'{}' does not look like a supported TrueType/OpenType font (.ttf, .otf, .ttc).",
            path.display()
        )
    })?;

    let mut files_to_load: Vec<(PathBuf, Vec<u8>)> = vec![(path.to_path_buf(), primary_bytes)];
    collect_matching_sibling_weights(path, &parsed_family, &mut files_to_load);

    let mut pending_buffers: Vec<Cow<'static, [u8]>> = Vec::new();
    let mut pending_keys: Vec<PathBuf> = Vec::new();
    {
        let loaded = loaded_font_files().lock().unwrap_or_else(|e| e.into_inner());
        for (file_path, bytes) in files_to_load {
            let key = canonical_or_owned(&file_path);
            if !loaded.contains(&key) {
                pending_keys.push(key);
                pending_buffers.push(Cow::Owned(bytes));
            }
        }
    }

    let before_names: HashSet<String> = if !pending_buffers.is_empty() {
        cx.text_system().all_font_names().into_iter().collect()
    } else {
        HashSet::new()
    };

    if !pending_buffers.is_empty() {
        cx.text_system()
            .add_fonts(pending_buffers)
            .map_err(|e| format!("DirectWrite could not load '{}': {e}", path.display()))?;
        let mut loaded = loaded_font_files().lock().unwrap_or_else(|e| e.into_inner());
        for key in pending_keys {
            loaded.insert(key);
        }
    }

    let after_names = cx.text_system().all_font_names();
    if let Some(exact) = after_names
        .iter()
        .find(|name| name.eq_ignore_ascii_case(&parsed_family))
    {
        return Ok(exact.clone());
    }
    if let Some(added) = after_names
        .iter()
        .find(|name| !before_names.contains(*name) && !name.starts_with('@'))
    {
        return Ok(added.clone());
    }
    Ok(parsed_family)
}

/// Resolves a persisted [`FontPreference`] into a concrete GPUI font family name,
/// loading custom font files as needed and falling back cleanly on missing fonts.
pub fn resolve_font_preference(pref: &FontPreference, lang: Language, cx: &App) -> ResolvedFont {
    match pref {
        FontPreference::Default => ResolvedFont {
            family: resolve_language_default_font(lang, cx),
            error: None,
        },
        FontPreference::SystemUi => ResolvedFont {
            family: resolve_windows_ui_font(cx),
            error: None,
        },
        FontPreference::System { family } => {
            let available = cx.text_system().all_font_names();
            if let Some(exact) = available
                .iter()
                .find(|name| name.eq_ignore_ascii_case(family.trim()))
            {
                ResolvedFont {
                    family: exact.clone().into(),
                    error: None,
                }
            } else {
                ResolvedFont {
                    family: resolve_from_candidates(lang.font_candidates(), &available),
                    error: None,
                }
            }
        }
        FontPreference::File { path, family } => {
            let file_path = Path::new(path);
            match load_font_file(file_path, cx) {
                Ok(loaded_family) => ResolvedFont {
                    family: loaded_family.into(),
                    error: None,
                },
                Err(err) => {
                    // If the saved family happens to be installed on the system, still honor it.
                    let available = cx.text_system().all_font_names();
                    if !family.trim().is_empty()
                        && let Some(exact) = available
                            .iter()
                            .find(|name| name.eq_ignore_ascii_case(family.trim()))
                    {
                        return ResolvedFont {
                            family: exact.clone().into(),
                            error: Some(err),
                        };
                    }
                    ResolvedFont {
                        family: resolve_from_candidates(lang.font_candidates(), &available),
                        error: Some(err),
                    }
                }
            }
        }
    }
}

/// Opens a native Windows file picker filtered to TrueType/OpenType font files.
/// Call from a background thread so the GPUI event loop stays responsive.
pub fn pick_font_file_dialog(
    owner_hwnd_raw: isize,
    title: &str,
    filter_fonts_label: &str,
    filter_all_label: &str,
) -> Option<PathBuf> {
    unsafe {
        let coinit_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
            dialog.SetOptions(FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(&HSTRING::from(title))?;

            let fonts_name = HSTRING::from(filter_fonts_label);
            let fonts_spec = HSTRING::from("*.ttf;*.otf;*.ttc");
            let all_name = HSTRING::from(filter_all_label);
            let all_spec = HSTRING::from("*.*");
            let filters = [
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(fonts_name.as_ptr()),
                    pszSpec: PCWSTR(fonts_spec.as_ptr()),
                },
                COMDLG_FILTERSPEC {
                    pszName: PCWSTR(all_name.as_ptr()),
                    pszSpec: PCWSTR(all_spec.as_ptr()),
                },
            ];
            dialog.SetFileTypes(&filters)?;
            dialog.SetFileTypeIndex(1)?;

            let owner = (owner_hwnd_raw != 0).then(|| HWND(owner_hwnd_raw as *mut _));
            if let Err(err) = dialog.Show(owner) {
                if err.code() == ERROR_CANCELLED.to_hresult() {
                    return Ok(None);
                }
                return Err(err);
            }

            let item = dialog.GetResult()?;
            let path = item.GetDisplayName(SIGDN_FILESYSPATH)?.to_string()?;
            Ok(Some(PathBuf::from(path)))
        })();

        if coinit_ok {
            CoUninitialize();
        }
        result.ok().flatten()
    }
}

fn canonical_or_owned(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Loads sibling font weight/style files (e.g., `Inter-Bold.ttf` next to `Inter-Regular.ttf`)
/// that share the same stem prefix and OpenType family name.
fn collect_matching_sibling_weights(
    primary_path: &Path,
    family: &str,
    out: &mut Vec<(PathBuf, Vec<u8>)>,
) {
    let Some(parent) = primary_path.parent() else {
        return;
    };
    let Some(stem) = primary_path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    let Some((prefix, _)) = stem.split_once('-') else {
        return;
    };
    if prefix.len() < 2 {
        return;
    }
    let prefix_dash = format!("{}-", prefix.to_ascii_lowercase());
    let primary_canon = canonical_or_owned(primary_path);

    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_SIBLING_FONT_FILES {
            break;
        }
        let candidate = entry.path();
        let ext_ok = candidate
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| {
                e.eq_ignore_ascii_case("ttf")
                    || e.eq_ignore_ascii_case("otf")
                    || e.eq_ignore_ascii_case("ttc")
            });
        if !ext_ok {
            continue;
        }
        let Some(cand_stem) = candidate.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if !cand_stem.to_ascii_lowercase().starts_with(&prefix_dash) {
            continue;
        }
        if canonical_or_owned(&candidate) == primary_canon {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FONT_FILE_BYTES {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&candidate)
            && parse_font_family_name(&bytes)
                .is_some_and(|cand_family| cand_family.eq_ignore_ascii_case(family))
        {
            out.push((candidate, bytes));
        }
    }
}

/// Extracts the font family name from TrueType (`.ttf`), OpenType (`.otf`), or
/// TrueType Collection (`.ttc`) bytes by reading the OpenType `name` table.
/// Prefers Typographic Family Name (ID 16) over legacy Family Name (ID 1).
pub fn parse_font_family_name(data: &[u8]) -> Option<String> {
    if data.len() < 12 {
        return None;
    }
    let sfnt_offset = if &data[0..4] == b"ttcf" {
        // TrueType Collection header: tag(4), version(4), numFonts(4), offsetTable[0](4)
        if data.len() < 16 {
            return None;
        }
        let num_fonts = read_be_u32(data, 8)?;
        if num_fonts == 0 {
            return None;
        }
        read_be_u32(data, 12)? as usize
    } else {
        0
    };

    parse_sfnt_family_name(data, sfnt_offset)
}

fn parse_sfnt_family_name(data: &[u8], sfnt_offset: usize) -> Option<String> {
    let header = data.get(sfnt_offset..sfnt_offset.checked_add(12)?)?;
    let sfnt_tag = &header[0..4];
    let valid_sfnt = matches!(
        sfnt_tag,
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"typ1"
    );
    if !valid_sfnt {
        return None;
    }
    let num_tables = read_be_u16(header, 4)? as usize;
    let table_dir_start = sfnt_offset.checked_add(12)?;

    let mut name_table: Option<(usize, usize)> = None;
    for i in 0..num_tables {
        let rec_off = table_dir_start.checked_add(i.checked_mul(16)?)?;
        let rec = data.get(rec_off..rec_off.checked_add(16)?)?;
        if &rec[0..4] == b"name" {
            let offset = read_be_u32(rec, 8)? as usize;
            let length = read_be_u32(rec, 12)? as usize;
            name_table = Some((offset, length));
            break;
        }
    }

    let (tbl_off, tbl_len) = name_table?;
    let tbl = data.get(tbl_off..tbl_off.checked_add(tbl_len)?)?;
    if tbl.len() < 6 {
        return None;
    }
    let count = read_be_u16(tbl, 2)? as usize;
    let storage_offset = read_be_u16(tbl, 4)? as usize;

    let mut best: Option<(u8, String)> = None;
    for i in 0..count {
        let rec_off = 6usize.checked_add(i.checked_mul(12)?)?;
        let rec = tbl.get(rec_off..rec_off.checked_add(12)?)?;
        let platform_id = read_be_u16(rec, 0)?;
        let encoding_id = read_be_u16(rec, 2)?;
        let language_id = read_be_u16(rec, 4)?;
        let name_id = read_be_u16(rec, 6)?;
        let length = read_be_u16(rec, 8)? as usize;
        let str_off = read_be_u16(rec, 10)? as usize;

        if name_id != 16 && name_id != 1 {
            continue;
        }
        let start = storage_offset.checked_add(str_off)?;
        let raw = tbl.get(start..start.checked_add(length)?)?;
        let decoded = decode_name_record(platform_id, encoding_id, raw)?;
        let trimmed = decoded.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Higher score wins: Typographic family (16) beats legacy (1); Windows English US beats fallbacks.
        let id_score: u8 = if name_id == 16 { 10 } else { 0 };
        let plat_score: u8 = match (platform_id, encoding_id, language_id) {
            (3, 1 | 10, 0x0409) => 5,
            (3, 1 | 10, _) => 4,
            (0, _, _) => 3,
            (1, 0, 0) => 2,
            (1, 0, _) => 1,
            _ => 0,
        };
        let score = id_score + plat_score;
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, trimmed.to_string()));
        }
    }

    best.map(|(_, name)| name)
}

fn decode_name_record(platform_id: u16, encoding_id: u16, raw: &[u8]) -> Option<String> {
    match (platform_id, encoding_id) {
        (3, 1 | 10) | (0, _) => {
            if raw.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            Some(String::from_utf16_lossy(&units))
        }
        (1, 0) => {
            // Macintosh Roman: map ASCII bytes cleanly.
            let s: String = raw
                .iter()
                .filter(|&&b| (0x20..=0x7E).contains(&b))
                .map(|&b| b as char)
                .collect();
            (!s.is_empty()).then_some(s)
        }
        _ => None,
    }
}

fn read_be_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_be_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_test_ttf(records: &[(u16, u16, u16, u16, &str)]) -> Vec<u8> {
        let mut name_strings = Vec::new();
        let mut name_recs = Vec::new();
        for &(pid, eid, lid, nid, text) in records {
            let str_offset = name_strings.len() as u16;
            let encoded: Vec<u8> = if pid == 3 || pid == 0 {
                text.encode_utf16().flat_map(u16::to_be_bytes).collect()
            } else {
                text.as_bytes().to_vec()
            };
            name_strings.extend_from_slice(&encoded);
            for val in [pid, eid, lid, nid, encoded.len() as u16, str_offset] {
                name_recs.extend_from_slice(&val.to_be_bytes());
            }
        }

        let storage_offset = (6 + name_recs.len()) as u16;
        let mut name_table = Vec::new();
        name_table.extend_from_slice(&0u16.to_be_bytes()); // format
        name_table.extend_from_slice(&(records.len() as u16).to_be_bytes());
        name_table.extend_from_slice(&storage_offset.to_be_bytes());
        name_table.extend_from_slice(&name_recs);
        name_table.extend_from_slice(&name_strings);

        let table_offset = 12u32 + 16u32;
        let mut out = Vec::new();
        out.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]); // TrueType sfnt
        out.extend_from_slice(&1u16.to_be_bytes()); // numTables
        out.extend_from_slice(&[0u8; 6]); // searchRange, entrySelector, rangeShift
        out.extend_from_slice(b"name");
        out.extend_from_slice(&0u32.to_be_bytes()); // checksum
        out.extend_from_slice(&table_offset.to_be_bytes());
        out.extend_from_slice(&(name_table.len() as u32).to_be_bytes());
        out.extend_from_slice(&name_table);
        out
    }

    #[test]
    fn parses_legacy_and_prefers_typographic_family_name() {
        let legacy_only = build_test_ttf(&[(3, 1, 0x0409, 1, "Google Sans")]);
        assert_eq!(
            parse_font_family_name(&legacy_only).as_deref(),
            Some("Google Sans")
        );

        let with_typo = build_test_ttf(&[
            (3, 1, 0x0409, 1, "Inter SemiBold"),
            (3, 1, 0x0409, 16, "Inter"),
        ]);
        assert_eq!(parse_font_family_name(&with_typo).as_deref(), Some("Inter"));
    }

    #[test]
    fn parses_ttc_collection_and_rejects_corrupt_bytes() {
        let mut ttf = build_test_ttf(&[(3, 1, 0x0409, 1, "Collection Font")]);
        // Shift the table offset in the embedded SFNT by the 16-byte TTC header.
        let shifted_offset = 16u32 + 28u32;
        ttf[20..24].copy_from_slice(&shifted_offset.to_be_bytes());

        let mut ttc = Vec::new();
        ttc.extend_from_slice(b"ttcf");
        ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        ttc.extend_from_slice(&1u32.to_be_bytes());
        ttc.extend_from_slice(&16u32.to_be_bytes());
        ttc.extend_from_slice(&ttf);

        assert_eq!(
            parse_font_family_name(&ttc).as_deref(),
            Some("Collection Font")
        );
        assert_eq!(parse_font_family_name(b"not a font file"), None);
        assert_eq!(parse_font_family_name(&[]), None);
    }

    #[test]
    fn filters_vertical_and_internal_fonts_and_dedups_case_insensitively() {
        let filtered = filter_and_sort_font_names(vec![
            "@Microsoft YaHei".into(),
            ".SystemUIFont".into(),
            "Segoe UI".into(),
            "google sans".into(),
            "Google Sans".into(),
            "Arial".into(),
            "".into(),
        ]);
        assert_eq!(filtered, vec!["Arial", "Google Sans", "Segoe UI"]);
    }

    #[test]
    fn resolves_first_available_candidate_case_insensitively() {
        let available = vec!["Arial".into(), "Google Sans".into(), "Segoe UI".into()];
        assert_eq!(
            resolve_from_candidates(&["google sans", "Segoe UI"], &available).as_ref(),
            "Google Sans"
        );
        assert_eq!(
            resolve_from_candidates(&["Missing Font", "Segoe UI"], &available).as_ref(),
            "Segoe UI"
        );
    }
}
