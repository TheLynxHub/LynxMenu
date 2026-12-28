//! Built-in GitHub Releases update checker, release-notes parser, downloader, and SHA-256 verifier.
//!
//! Uses Windows' built-in WinHTTP and CNG (`BCrypt`) APIs so LynxMenu needs zero extra network or
//! crypto crates and adds no overhead to right-click hot paths.

use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use windows::Win32::Networking::WinHttp::{
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_MD5_ALGORITHM, BCRYPT_SHA1_ALGORITHM,
    BCRYPT_SHA256_ALGORITHM, BCRYPT_SHA512_ALGORITHM, BCryptCloseAlgorithmProvider,
    BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
    BCryptOpenAlgorithmProvider,
};
use windows::Win32::Storage::FileSystem::FILE_FLAG_SEQUENTIAL_SCAN;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, PWSTR};

use crate::installer;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/TheLynxHub/LynxMenu/releases/latest";
pub const RELEASES_PAGE_URL: &str = "https://github.com/TheLynxHub/LynxMenu/releases";
pub const LEGACY_SETUP_ASSET_NAME: &str = "LynxMenu-Setup.exe";

/// Expected GitHub release setup asset filename for a given version (e.g. `LynxMenu-0.2.0-Setup.exe`).
pub fn setup_asset_name(version: &str) -> String {
    format!("LynxMenu-{}-Setup.exe", normalize_version(version))
}

pub const AUTO_CHECK_INITIAL_DELAY_SECS: u64 = 10;
pub const AUTO_CHECK_INTERVAL_SECS: u64 = 86_400;
/// Passed when the silent updater relaunches LynxMenu after replacing a locked `lynxmenu_hook.dll`.
pub const POST_UPDATE_RESTART_ARG: &str = "--post-update-restart-explorer";

const MAX_API_BYTES: usize = 2 * 1024 * 1024;
const MAX_SHA256_BYTES: usize = 4 * 1024;
const MAX_INSTALLER_BYTES: usize = 250 * 1024 * 1024;
const IO_CHUNK_BYTES: usize = 64 * 1024;
const HASH_MAX_CHUNK_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Semantic version string without a leading `v` (e.g. `"0.2.0"`).
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    /// ISO date prefix (`YYYY-MM-DD`) if provided by GitHub.
    pub published_date: Option<String>,
    pub body: String,
    pub setup_url: Option<String>,
    pub setup_size: Option<u64>,
    /// Expected lowercase 64-hex SHA-256 from GitHub's `digest` field, if present.
    pub sha256: Option<String>,
    /// Fallback URL for `<setup_asset>.sha256` if `digest` wasn't embedded.
    pub sha256_url: Option<String>,
}

impl ReleaseInfo {
    /// Returns `true` when this release ships a setup installer and a SHA-256 checksum source.
    pub fn can_auto_install(&self) -> bool {
        self.setup_url.is_some() && (self.sha256.is_some() || self.sha256_url.is_some())
    }
}

#[derive(Clone, Debug, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading {
        info: ReleaseInfo,
        downloaded: u64,
        total: Option<u64>,
    },
    Verifying {
        info: ReleaseInfo,
    },
    ReadyToInstall {
        info: ReleaseInfo,
        installer_path: PathBuf,
        sha256: String,
    },
    Error {
        message: String,
        release_url: Option<String>,
    },
}

impl UpdateState {
    pub fn available_info(&self) -> Option<&ReleaseInfo> {
        match self {
            Self::Available(info)
            | Self::Downloading { info, .. }
            | Self::Verifying { info }
            | Self::ReadyToInstall { info, .. } => Some(info),
            _ => None,
        }
    }

    pub fn ready_info(&self) -> Option<&ReleaseInfo> {
        match self {
            Self::ReadyToInstall { info, .. } => Some(info),
            _ => None,
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Verifying { .. }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseRichText {
    pub text: String,
    pub spans: Vec<RichSpan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RichSpan {
    pub range: std::ops::Range<usize>,
    pub kind: RichSpanKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RichSpanKind {
    Bold,
    Italic,
    Strikethrough,
    Code,
    Link(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
    Quote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReleaseEntry {
    Paragraph(ReleaseRichText),
    Bullet {
        depth: u8,
        content: ReleaseRichText,
    },
    Callout {
        kind: CalloutKind,
        paragraphs: Vec<ReleaseRichText>,
    },
    CodeBlock(String),
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    digest: Option<String>,
}

/// Normalizes a version tag by trimming whitespace and a leading `v`/`V`.
pub fn normalize_version(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
}

#[derive(Debug, PartialEq, Eq)]
struct ParsedVersion {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<String>,
}

fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let s = normalize_version(raw);
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p.split('+').next().unwrap_or(p).to_string())),
        None => (s.split('+').next().unwrap_or(s), None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(ParsedVersion {
        major,
        minor,
        patch,
        pre,
    })
}

fn cmp_prerelease(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(pa), Some(pb)) => {
            let mut ia = pa.split('.');
            let mut ib = pb.split('.');
            loop {
                match (ia.next(), ib.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(sa), Some(sb)) => {
                        let ord = match (sa.parse::<u64>(), sb.parse::<u64>()) {
                            (Ok(na), Ok(nb)) => na.cmp(&nb),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => sa.cmp(sb),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                }
            }
        }
    }
}

/// Semantic release level between the installed version and an available update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    Major,
    Minor,
    Patch,
    PreRelease,
}

/// Classifies an update and splits the normalized candidate version into `(unchanged_prefix, changed_suffix)`
/// so the UI can highlight the bumped digits (e.g. `("0.", "2.0")` for `0.1.0` -> `0.2.0`).
pub fn compare_version_change(current: &str, candidate: &str) -> (UpdateKind, String, String) {
    let clean = normalize_version(candidate);
    let (Some(cur), Some(cand)) = (parse_version(current), parse_version(clean)) else {
        return (UpdateKind::Minor, String::new(), clean.to_string());
    };
    let kind = if cand.pre.is_some() {
        UpdateKind::PreRelease
    } else if cand.major != cur.major {
        UpdateKind::Major
    } else if cand.minor != cur.minor {
        UpdateKind::Minor
    } else {
        UpdateKind::Patch
    };
    let prefix = if cand.major != cur.major {
        None
    } else if cand.minor != cur.minor {
        Some(format!("{}.", cand.major))
    } else if cand.patch != cur.patch {
        Some(format!("{}.{}.", cand.major, cand.minor))
    } else if cand.pre != cur.pre && cand.pre.is_some() {
        Some(format!("{}.{}.{}-", cand.major, cand.minor, cand.patch))
    } else {
        None
    };
    if let Some(p) = prefix
        && let Some(rest) = clean.strip_prefix(&p)
    {
        (kind, p, rest.to_string())
    } else {
        (kind, String::new(), clean.to_string())
    }
}

/// Returns `true` when `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let (Some(cur), Some(cand)) = (parse_version(current), parse_version(candidate)) else {
        return false;
    };
    match (cand.major, cand.minor, cand.patch).cmp(&(cur.major, cur.minor, cur.patch)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => {
            cmp_prerelease(cand.pre.as_deref(), cur.pre.as_deref()).is_gt()
        }
    }
}

/// Extracts a valid lowercase 64-character SHA-256 hex digest from strings such as
/// `"sha256:abcdef..."`, `"abcdef...  LynxMenu-0.2.0-Setup.exe"`, or bare `"abcdef..."`.
pub fn parse_sha256_text(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let candidate = trimmed
        .strip_prefix("sha256:")
        .or_else(|| trimmed.strip_prefix("SHA256:"))
        .unwrap_or(trimmed)
        .split_whitespace()
        .next()?;
    if candidate.len() == 64 && candidate.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(candidate.to_ascii_lowercase())
    } else {
        None
    }
}

/// Parses a GitHub Releases `/latest` JSON response into `ReleaseInfo`.
pub fn parse_release_json(bytes: &[u8]) -> Result<ReleaseInfo, String> {
    let gh: GhRelease = serde_json::from_slice(bytes)
        .map_err(|e| format!("Invalid GitHub release payload: {e}"))?;
    if gh.draft {
        return Err("Latest release is marked as a draft.".to_string());
    }
    let version = normalize_version(&gh.tag_name).to_string();
    if parse_version(&version).is_none() {
        return Err(format!("Unrecognized release version tag: {}", gh.tag_name));
    }
    let published_date = gh
        .published_at
        .as_deref()
        .and_then(|s| s.get(..10))
        .map(ToOwned::to_owned);

    let expected_name = setup_asset_name(&version);
    let expected_v_name = format!("LynxMenu-v{version}-Setup.exe");

    let rank_setup_asset = |name: &str| -> Option<u8> {
        if name.eq_ignore_ascii_case(&expected_name) {
            Some(0)
        } else if name.eq_ignore_ascii_case(&expected_v_name) {
            Some(1)
        } else if name.eq_ignore_ascii_case(LEGACY_SETUP_ASSET_NAME) {
            Some(2)
        } else {
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("lynxmenu-")
                && lower.ends_with(".exe")
                && lower.contains("setup")
            {
                Some(3)
            } else {
                None
            }
        }
    };

    let selected = gh
        .assets
        .iter()
        .filter_map(|asset| rank_setup_asset(&asset.name).map(|rank| (rank, asset)))
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, asset)| asset);

    let (setup_url, setup_size, sha256, sha256_url) = if let Some(asset) = selected {
        let expected_sha_name = format!("{}.sha256", asset.name);
        let sha_url = gh
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&expected_sha_name))
            .map(|a| a.browser_download_url.clone());
        (
            Some(asset.browser_download_url.clone()),
            asset.size,
            asset.digest.as_deref().and_then(parse_sha256_text),
            sha_url,
        )
    } else {
        (None, None, None, None)
    };

    let html_url = if gh.html_url.starts_with("https://") {
        gh.html_url
    } else {
        RELEASES_PAGE_URL.to_string()
    };

    Ok(ReleaseInfo {
        version,
        tag_name: gh.tag_name,
        html_url,
        published_date,
        body: gh.body.unwrap_or_default(),
        setup_url,
        setup_size,
        sha256,
        sha256_url,
    })
}

/// Parses inline GitHub Markdown (`**bold**`, `__bold__`, `*italic*`, `***bold italic***`,
/// `~~strike~~`, `` `code` ``, `[label](https://...)`, and backslash escapes) into plain text plus
/// UTF-8 byte ranges suitable for GPUI `StyledText` / `InteractiveText`.
pub fn parse_rich_text(input: &str) -> ReleaseRichText {
    let mut text = String::with_capacity(input.len());
    let mut spans = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    fn find_closing(s: &str, from: usize, delim: &str) -> Option<usize> {
        let rest = s.get(from..)?;
        let mut search = 0;
        while let Some(pos) = rest[search..].find(delim) {
            let abs = from + search + pos;
            if abs > from {
                return Some(abs);
            }
            search += pos + delim.len();
        }
        None
    }

    fn push_styled(
        out: &mut String,
        spans: &mut Vec<RichSpan>,
        inner: &str,
        kind: RichSpanKind,
        recurse: bool,
    ) {
        let start = out.len();
        if recurse {
            let nested = parse_rich_text(inner);
            out.push_str(&nested.text);
            for mut sp in nested.spans {
                sp.range.start += start;
                sp.range.end += start;
                spans.push(sp);
            }
        } else {
            out.push_str(inner);
        }
        let end = out.len();
        if end > start {
            spans.push(RichSpan {
                range: start..end,
                kind,
            });
        }
    }

    while i < bytes.len() {
        // Backslash escape for punctuation.
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let ch = input[i + 1..].chars().next().unwrap();
            if ch.is_ascii_punctuation() {
                text.push(ch);
                i += 1 + ch.len_utf8();
                continue;
            }
        }

        // Inline code: `...`
        if bytes[i] == b'`'
            && let Some(end) = find_closing(input, i + 1, "`")
        {
            push_styled(&mut text, &mut spans, &input[i + 1..end], RichSpanKind::Code, false);
            i = end + 1;
            continue;
        }

        // Inline link: [label](https://...)
        if bytes[i] == b'['
            && let Some(mid) = input[i + 1..].find("](").map(|p| i + 1 + p)
            && let Some(end) = input[mid + 2..].find(')').map(|p| mid + 2 + p)
        {
            let label = &input[i + 1..mid];
            let url = input[mid + 2..end].trim();
            if !label.is_empty() && url.starts_with("https://") {
                push_styled(
                    &mut text,
                    &mut spans,
                    label,
                    RichSpanKind::Link(url.to_string()),
                    true,
                );
                i = end + 1;
                continue;
            }
        }

        // Bold + italic: ***...***
        if input[i..].starts_with("***")
            && let Some(end) = find_closing(input, i + 3, "***")
        {
            let start = text.len();
            push_styled(&mut text, &mut spans, &input[i + 3..end], RichSpanKind::Bold, true);
            let finish = text.len();
            if finish > start {
                spans.push(RichSpan {
                    range: start..finish,
                    kind: RichSpanKind::Italic,
                });
            }
            i = end + 3;
            continue;
        }

        // Bold: **...** or __...__
        if input[i..].starts_with("**")
            && let Some(end) = find_closing(input, i + 2, "**")
        {
            push_styled(&mut text, &mut spans, &input[i + 2..end], RichSpanKind::Bold, true);
            i = end + 2;
            continue;
        }
        if input[i..].starts_with("__")
            && let Some(end) = find_closing(input, i + 2, "__")
        {
            push_styled(&mut text, &mut spans, &input[i + 2..end], RichSpanKind::Bold, true);
            i = end + 2;
            continue;
        }

        // Strikethrough: ~~...~~
        if input[i..].starts_with("~~")
            && let Some(end) = find_closing(input, i + 2, "~~")
        {
            push_styled(
                &mut text,
                &mut spans,
                &input[i + 2..end],
                RichSpanKind::Strikethrough,
                true,
            );
            i = end + 2;
            continue;
        }

        // Italic: *...* or word-bounded _..._
        if bytes[i] == b'*'
            && !input[i..].starts_with("* ")
            && let Some(end) = find_closing(input, i + 1, "*")
            && !input[end - 1..end].eq(" ")
        {
            push_styled(&mut text, &mut spans, &input[i + 1..end], RichSpanKind::Italic, true);
            i = end + 1;
            continue;
        }
        if bytes[i] == b'_' {
            let prev_is_word = input[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
            if !prev_is_word
                && let Some(end) = find_closing(input, i + 1, "_")
            {
                let next_is_word = input[end + 1..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
                if !next_is_word && !input[end - 1..end].eq(" ") {
                    push_styled(
                        &mut text,
                        &mut spans,
                        &input[i + 1..end],
                        RichSpanKind::Italic,
                        true,
                    );
                    i = end + 1;
                    continue;
                }
            }
        }

        let ch = input[i..].chars().next().unwrap();
        text.push(ch);
        i += ch.len_utf8();
    }

    ReleaseRichText { text, spans }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseCategory {
    NewFeatures,
    Improvements,
    BugFixes,
    MinorChanges,
}

impl ReleaseCategory {
    pub const ALL: [Self; 4] = [
        Self::NewFeatures,
        Self::Improvements,
        Self::BugFixes,
        Self::MinorChanges,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategorizedReleaseNotes {
    /// Short intro description, GitHub callout alerts, and quotes appearing before the first heading.
    pub intro: Vec<ReleaseEntry>,
    /// Non-empty category sections ordered as New Features, Improvements, Bug Fixes, Minor Changes.
    pub sections: Vec<(ReleaseCategory, Vec<ReleaseEntry>)>,
    /// Links and metadata from a `### Source` heading, rendered separately from change categories.
    pub source: Vec<ReleaseEntry>,
}

fn is_source_heading(raw: &str) -> bool {
    let s = raw.to_ascii_lowercase();
    let trimmed = s.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
    trimmed == "source" || trimmed.starts_with("source ") || trimmed.starts_with("source:")
}

fn classify_heading(raw: &str) -> Option<ReleaseCategory> {
    let s = raw.to_ascii_lowercase();
    if s.contains("bug") || s.contains("fix") || s.contains("crash") || s.contains("hotfix") {
        Some(ReleaseCategory::BugFixes)
    } else if s.contains("feature")
        || s.contains("highlight")
        || s.contains("added")
        || s.contains("what's new")
        || s.contains("whats new")
    {
        Some(ReleaseCategory::NewFeatures)
    } else if s.contains("improv")
        || s.contains("enhance")
        || s.contains("perf")
        || s.contains("optim")
        || s.contains("speed")
        || s.contains("polish")
        || s.contains("changed")
    {
        Some(ReleaseCategory::Improvements)
    } else if s.contains("minor")
        || s.contains("other")
        || s.contains("misc")
        || s.contains("chore")
        || s.contains("doc")
        || s.contains("refactor")
        || s.contains("internal")
        || s.contains("maintenance")
        || s.contains("cleanup")
    {
        Some(ReleaseCategory::MinorChanges)
    } else {
        None
    }
}

fn classify_bullet(raw: &str) -> ReleaseCategory {
    let s = raw.trim_start().to_ascii_lowercase();
    if s.starts_with("fix") || s.starts_with("resolved") || s.starts_with("crash") {
        ReleaseCategory::BugFixes
    } else if s.starts_with("feat") || s.starts_with("add") || s.starts_with("new ") {
        ReleaseCategory::NewFeatures
    } else if s.starts_with("improv")
        || s.starts_with("perf")
        || s.starts_with("speed")
        || s.starts_with("optim")
        || s.starts_with("enhance")
    {
        ReleaseCategory::Improvements
    } else {
        ReleaseCategory::MinorChanges
    }
}

fn category_index(cat: ReleaseCategory) -> usize {
    match cat {
        ReleaseCategory::NewFeatures => 0,
        ReleaseCategory::Improvements => 1,
        ReleaseCategory::BugFixes => 2,
        ReleaseCategory::MinorChanges => 3,
    }
}

fn parse_callout_tag(first_line: &str) -> Option<CalloutKind> {
    match first_line.trim().to_ascii_uppercase().as_str() {
        "[!NOTE]" => Some(CalloutKind::Note),
        "[!TIP]" => Some(CalloutKind::Tip),
        "[!IMPORTANT]" => Some(CalloutKind::Important),
        "[!WARNING]" => Some(CalloutKind::Warning),
        "[!CAUTION]" => Some(CalloutKind::Caution),
        _ => None,
    }
}

fn parse_bullet_line(raw: &str) -> Option<(u8, &str)> {
    let mut spaces = 0usize;
    let mut byte_idx = 0usize;
    for ch in raw.chars() {
        match ch {
            ' ' => {
                spaces += 1;
                byte_idx += 1;
            }
            '\t' => {
                spaces += 2;
                byte_idx += 1;
            }
            _ => break,
        }
    }
    let after = &raw[byte_idx..];
    let rest = after
        .strip_prefix("- ")
        .or_else(|| after.strip_prefix("* "))
        .or_else(|| after.strip_prefix("• "))?;
    let depth = (spaces / 2).min(4) as u8;
    Some((depth, rest.trim()))
}

fn flush_para(buf: &mut Vec<String>, target: &mut Vec<ReleaseEntry>) {
    if !buf.is_empty() {
        let joined = buf.join(" ");
        buf.clear();
        target.push(ReleaseEntry::Paragraph(parse_rich_text(&joined)));
    }
}

fn flush_quote(buf: &mut Vec<String>, target: &mut Vec<ReleaseEntry>) {
    if buf.is_empty() {
        return;
    }
    let mut kind = CalloutKind::Quote;
    let mut start_idx = 0;
    if let Some(detected) = parse_callout_tag(&buf[0]) {
        kind = detected;
        start_idx = 1;
    }
    let mut paragraphs = Vec::new();
    let mut cur = Vec::new();
    for line in &buf[start_idx..] {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                paragraphs.push(parse_rich_text(&cur.join(" ")));
                cur.clear();
            }
        } else {
            cur.push(line.trim());
        }
    }
    if !cur.is_empty() {
        paragraphs.push(parse_rich_text(&cur.join(" ")));
    }
    buf.clear();
    if !paragraphs.is_empty() {
        target.push(ReleaseEntry::Callout { kind, paragraphs });
    }
}

/// Parses GitHub Releases markdown (intro description, GitHub callout alerts, 4 category headings,
/// nested bullet lists, fenced code blocks, rich inline formatting, and a separate `Source` section).
pub fn categorize_release_notes(body: &str) -> CategorizedReleaseNotes {
    let mut intro = Vec::new();
    let mut buckets: [Vec<ReleaseEntry>; 4] = Default::default();
    let mut source = Vec::new();
    let mut seen_heading = false;
    let mut in_source = false;
    let mut current_heading: Option<ReleaseCategory> = None;
    let mut last_bullet_cat: Option<ReleaseCategory> = None;

    let mut para_buf: Vec<String> = Vec::new();
    let mut quote_buf: Vec<String> = Vec::new();
    let mut in_code_fence = false;
    let mut code_lines: Vec<String> = Vec::new();

    let push_entry = |entry: ReleaseEntry,
                      seen_heading: bool,
                      in_source: bool,
                      current_heading: Option<ReleaseCategory>,
                      last_bullet_cat: Option<ReleaseCategory>,
                      intro: &mut Vec<ReleaseEntry>,
                      buckets: &mut [Vec<ReleaseEntry>; 4],
                      source: &mut Vec<ReleaseEntry>| {
        if in_source {
            source.push(entry);
        } else if !seen_heading {
            intro.push(entry);
        } else {
            let cat = current_heading
                .or(last_bullet_cat)
                .unwrap_or(ReleaseCategory::MinorChanges);
            buckets[category_index(cat)].push(entry);
        }
    };

    for raw_line in body.lines() {
        let trimmed = raw_line.trim();

        // Fenced code blocks: ```lang ... ```
        if trimmed.starts_with("```") {
            if in_code_fence {
                in_code_fence = false;
                let code = code_lines.join("\n");
                code_lines.clear();
                if !code.trim().is_empty() {
                    push_entry(
                        ReleaseEntry::CodeBlock(code),
                        seen_heading,
                        in_source,
                        current_heading,
                        last_bullet_cat,
                        &mut intro,
                        &mut buckets,
                        &mut source,
                    );
                }
            } else {
                let dest = if in_source {
                    &mut source
                } else if !seen_heading {
                    &mut intro
                } else {
                    &mut buckets[category_index(
                        current_heading
                            .or(last_bullet_cat)
                            .unwrap_or(ReleaseCategory::MinorChanges),
                    )]
                };
                flush_para(&mut para_buf, dest);
                flush_quote(&mut quote_buf, dest);
                in_code_fence = true;
            }
            continue;
        }
        if in_code_fence {
            code_lines.push(raw_line.to_string());
            continue;
        }

        // Blockquotes & GitHub alerts: > [!NOTE], > text
        if let Some(after_gt) = trimmed.strip_prefix('>') {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            let q = after_gt.strip_prefix(' ').unwrap_or(after_gt);
            quote_buf.push(q.to_string());
            continue;
        } else if !quote_buf.is_empty() {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_quote(&mut quote_buf, dest);
        }

        if trimmed.is_empty() || trimmed.starts_with("<!--") {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            continue;
        }

        if trimmed.len() >= 3
            && (trimmed.chars().all(|c| c == '-' || c == ' ')
                || trimmed.chars().all(|c| c == '*' || c == ' '))
        {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            continue;
        }

        // Heading (# ... ######)
        let after_hashes = trimmed.trim_start_matches('#');
        if after_hashes.len() < trimmed.len() && after_hashes.starts_with(' ') {
            let dest = if in_source {
                &mut source
            } else if !seen_heading {
                &mut intro
            } else {
                &mut buckets[category_index(
                    current_heading
                        .or(last_bullet_cat)
                        .unwrap_or(ReleaseCategory::MinorChanges),
                )]
            };
            flush_para(&mut para_buf, dest);
            let heading_text = after_hashes.trim();
            seen_heading = true;
            current_heading = classify_heading(heading_text);
            in_source = current_heading.is_none() && is_source_heading(heading_text);
            last_bullet_cat = None;
            continue;
        }

        // Bullet (including nested sub-bullets)
        if let Some((depth, item_text)) = parse_bullet_line(raw_line) {
            if !item_text.is_empty() {
                let dest = if in_source {
                    &mut source
                } else if !seen_heading {
                    &mut intro
                } else {
                    &mut buckets[category_index(
                        current_heading
                            .or(last_bullet_cat)
                            .unwrap_or(ReleaseCategory::MinorChanges),
                    )]
                };
                flush_para(&mut para_buf, dest);
                let content = parse_rich_text(item_text);
                if in_source {
                    source.push(ReleaseEntry::Bullet { depth, content });
                } else {
                    let cat = if depth > 0 {
                        last_bullet_cat
                            .or(current_heading)
                            .unwrap_or(ReleaseCategory::MinorChanges)
                    } else {
                        current_heading.unwrap_or_else(|| classify_bullet(&content.text))
                    };
                    last_bullet_cat = Some(cat);
                    buckets[category_index(cat)].push(ReleaseEntry::Bullet { depth, content });
                }
            }
            continue;
        }

        // Regular paragraph line (joins wrapped lines in a paragraph cleanly)
        para_buf.push(trimmed.to_string());
    }

    let final_dest = if in_source {
        &mut source
    } else if !seen_heading {
        &mut intro
    } else {
        &mut buckets[category_index(
            current_heading
                .or(last_bullet_cat)
                .unwrap_or(ReleaseCategory::MinorChanges),
        )]
    };
    flush_quote(&mut quote_buf, final_dest);
    flush_para(&mut para_buf, final_dest);

    let mut sections = Vec::new();
    for (idx, cat) in ReleaseCategory::ALL.into_iter().enumerate() {
        if !buckets[idx].is_empty() {
            sections.push((cat, std::mem::take(&mut buckets[idx])));
        }
    }

    CategorizedReleaseNotes {
        intro,
        sections,
        source,
    }
}

/// Checks GitHub Releases for a newer version of LynxMenu.
/// Returns `Ok(Some(info))` if a newer version exists, or `Ok(None)` if up to date.
pub fn check_for_updates(current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let mut body = Vec::with_capacity(16 * 1024);
    let status = winhttp_get(
        LATEST_RELEASE_API_URL,
        MAX_API_BYTES,
        30_000,
        true,
        |_, _| {},
        |chunk| {
            body.extend_from_slice(chunk);
            Ok(())
        },
    )?;
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("GitHub returned HTTP {status}."));
    }
    let info = parse_release_json(&body)?;
    if is_newer_version(current_version, &info.version) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

fn resolve_expected_sha256(info: &ReleaseInfo) -> Result<String, String> {
    if let Some(hash) = &info.sha256 {
        return Ok(hash.clone());
    }
    let Some(sha_url) = info.sha256_url.as_deref() else {
        return Err(
            "This release does not include a SHA-256 checksum. Download it manually from GitHub."
                .to_string(),
        );
    };
    let mut buf = Vec::with_capacity(256);
    let status = winhttp_get(
        sha_url,
        MAX_SHA256_BYTES,
        30_000,
        false,
        |_, _| {},
        |chunk| {
            buf.extend_from_slice(chunk);
            Ok(())
        },
    )?;
    if status != 200 {
        return Err(format!("Could not fetch SHA-256 checksum (HTTP {status})."));
    }
    let text = String::from_utf8_lossy(&buf);
    parse_sha256_text(&text)
        .ok_or_else(|| "Checksum file did not contain a valid SHA-256 digest.".to_string())
}

/// Streams the release setup installer to `%TEMP%\LynxMenu-Update\`, verifies its SHA-256 digest,
/// and returns the verified local installer path and digest. Blocks installation if checksum is missing/invalid.
pub fn download_and_verify_installer(
    info: &ReleaseInfo,
    mut on_progress: impl FnMut(u64, Option<u64>),
    on_verifying: impl FnOnce(),
) -> Result<(PathBuf, String), String> {
    let setup_url = info.setup_url.as_deref().ok_or_else(|| {
        format!(
            "Release v{} does not attach {}.",
            info.version,
            setup_asset_name(&info.version)
        )
    })?;
    if !setup_url.starts_with("https://") {
        return Err("Refusing to download installer over an insecure URL.".to_string());
    }

    // Resolve checksum before downloading the full binary so we fail fast on unsigned releases.
    let expected_sha256 = resolve_expected_sha256(info)?;

    let dir = temp_update_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create temp update folder: {e}"))?;
    let safe_ver: String = info
        .version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let final_path = dir.join(format!("LynxMenu-{safe_ver}-Setup.exe"));
    let part_path = dir.join(format!("LynxMenu-{safe_ver}-Setup.exe.part"));
    let _ = std::fs::remove_file(&part_path);

    let mut file = File::create(&part_path)
        .map_err(|e| format!("Failed to create temp installer file: {e}"))?;
    let size_hint = info.setup_size;

    let download_res = winhttp_get(
        setup_url,
        MAX_INSTALLER_BYTES,
        120_000,
        false,
        |done, total| on_progress(done, total.or(size_hint)),
        |chunk| {
            file.write_all(chunk)
                .map_err(|e| format!("Failed writing installer data: {e}"))
        },
    );
    let status = match download_res {
        Ok(s) => s,
        Err(err) => {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            return Err(err);
        }
    };
    if let Err(err) = file.flush() {
        drop(file);
        let _ = std::fs::remove_file(&part_path);
        return Err(format!("Failed flushing installer file: {err}"));
    }
    drop(file);

    if status != 200 {
        let _ = std::fs::remove_file(&part_path);
        return Err(format!("Download failed (HTTP {status})."));
    }

    on_verifying();
    let actual_sha256 = sha256_file(&part_path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part_path);
    })?;
    if actual_sha256 != expected_sha256 {
        let _ = std::fs::remove_file(&part_path);
        return Err(
            "SHA-256 verification failed. The downloaded file was deleted for safety.".to_string(),
        );
    }

    let _ = std::fs::remove_file(&final_path);
    std::fs::rename(&part_path, &final_path)
        .map_err(|e| format!("Failed to finalize verified installer: {e}"))?;
    Ok((final_path, actual_sha256))
}

/// Confirms a previously downloaded installer still exists and matches its verified SHA-256.
pub fn verify_ready_installer(path: &Path, expected_sha256: &str) -> bool {
    path.exists()
        && sha256_file(path)
            .is_ok_and(|actual| actual.eq_ignore_ascii_case(expected_sha256))
}

/// Returns `%TEMP%\LynxMenu-Update`.
pub fn temp_update_dir() -> PathBuf {
    std::env::temp_dir().join("LynxMenu-Update")
}

/// Best-effort cleanup of downloaded setup files left in `%TEMP%\LynxMenu-Update`.
pub fn cleanup_temp_updates() {
    let dir = temp_update_dir();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::remove_dir(&dir);
}

fn build_silent_update_args(
    auto_startup: bool,
    existing: Option<&installer::ExistingInstall>,
    start_menu_exists: bool,
    current_exe_dir: Option<&Path>,
    already_elevated: bool,
) -> (bool, Vec<String>) {
    let mut args = vec!["--install".to_string(), "--silent".to_string()];
    let mut needs_elevation = false;

    if let Some(ex) = existing {
        args.push("--scope".to_string());
        args.push(ex.scope.as_arg().to_string());
        args.push("--dir".to_string());
        args.push(ex.install_dir.to_string_lossy().into_owned());
        if !auto_startup {
            args.push("--no-startup".to_string());
        }
        if !start_menu_exists {
            args.push("--no-start-menu".to_string());
        }
        if ex.scope == installer::InstallScope::AllUsers && !already_elevated {
            needs_elevation = true;
            args.push("--elevated".to_string());
        }
    } else if let Some(dir) = current_exe_dir {
        args.push("--portable".to_string());
        args.push("--dir".to_string());
        args.push(dir.to_string_lossy().into_owned());
    }

    (needs_elevation, args)
}

/// Launches the verified installer in silent mode matching the existing install (or portable folder).
/// Elevates directly via UAC when updating an `AllUsers` install so cancellation keeps LynxMenu open.
pub fn launch_silent_update(installer_path: &Path, auto_startup: bool) -> Result<(), String> {
    let current_exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    // Only treat the registry entry as matching when running from that installed directory;
    // otherwise treat this copy as portable so updating doesn't clobber another install.
    let existing = installer::ops::detect_existing_install().filter(|ex| {
        current_exe_dir.as_deref().is_none_or(|cur| {
            std::fs::canonicalize(cur).ok() == std::fs::canonicalize(&ex.install_dir).ok()
        })
    });
    let start_menu_exists = existing
        .as_ref()
        .and_then(|ex| installer::ops::start_menu_shortcut_path(ex.scope))
        .is_some_and(|p| p.exists());
    let (needs_elevation, args) = build_silent_update_args(
        auto_startup,
        existing.as_ref(),
        start_menu_exists,
        current_exe_dir.as_deref(),
        installer::ops::is_elevated(),
    );

    if needs_elevation {
        installer::ops::relaunch_elevated_exe(installer_path, &args)
    } else {
        Command::new(installer_path)
            .args(&args)
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
        Ok(())
    }
}

/// Opens an `https://` URL in the user's default browser.
pub fn open_url(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    let verb = wide_null("open");
    let target = wide_null(url);
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct WinHttpHandle(*mut c_void);

impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn winhttp_get(
    url: &str,
    max_bytes: usize,
    receive_timeout_ms: i32,
    github_api: bool,
    mut on_progress: impl FnMut(u64, Option<u64>),
    mut sink: impl FnMut(&[u8]) -> Result<(), String>,
) -> Result<u32, String> {
    if !url.starts_with("https://") {
        return Err("Only HTTPS URLs are allowed for updates.".to_string());
    }

    let url_w = wide_null(url);
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 2048];
    let mut extra_buf = vec![0u16; 2048];
    let mut comps = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        lpszExtraInfo: PWSTR(extra_buf.as_mut_ptr()),
        dwExtraInfoLength: extra_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(&url_w[..url_w.len() - 1], 0, &mut comps)
            .map_err(|e| format!("Invalid URL: {e}"))?;

        let host_len = comps.dwHostNameLength as usize;
        let host_w: Vec<u16> = host_buf[..host_len]
            .iter()
            .copied()
            .chain(std::iter::once(0))
            .collect();

        let path_len = comps.dwUrlPathLength as usize;
        let extra_len = comps.dwExtraInfoLength as usize;
        let mut target_w = Vec::with_capacity(path_len + extra_len + 1);
        target_w.extend_from_slice(&path_buf[..path_len]);
        target_w.extend_from_slice(&extra_buf[..extra_len]);
        if target_w.is_empty() {
            target_w.push(b'/' as u16);
        }
        target_w.push(0);

        let ua_w = wide_null(&format!("LynxMenu/{APP_VERSION}"));
        let session = WinHttpHandle(WinHttpOpen(
            PCWSTR(ua_w.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err("Failed to initialize Windows HTTP client.".to_string());
        }

        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, receive_timeout_ms);

        let connect = WinHttpHandle(WinHttpConnect(session.0, PCWSTR(host_w.as_ptr()), comps.nPort, 0));
        if connect.0.is_null() {
            return Err("Failed to connect to update server.".to_string());
        }

        let method_w = wide_null("GET");
        let accept_api_w = wide_null("application/vnd.github+json");
        let accept_bin_w = wide_null("*/*");
        let accept_ptr = if github_api {
            accept_api_w.as_ptr()
        } else {
            accept_bin_w.as_ptr()
        };
        let accept_arr = [PCWSTR(accept_ptr), PCWSTR::null()];

        let request = WinHttpHandle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            None,
            PCWSTR::null(),
            accept_arr.as_ptr(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err("Failed to create HTTPS request.".to_string());
        }

        let headers = if github_api {
            Some(wide_null("X-GitHub-Api-Version: 2022-11-28\r\n"))
        } else {
            None
        };
        let headers_slice = headers.as_ref().map(|h| &h[..h.len() - 1]);
        WinHttpSendRequest(
            request.0,
            headers_slice,
            None,
            0,
            0,
            0,
        )
        .map_err(|e| format!("Network request failed: {e}"))?;

        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|e| format!("No response from update server: {e}"))?;

        let mut status_code = 0u32;
        let mut status_size = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status_code).cast()),
            &mut status_size,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("Failed reading HTTP status: {e}"))?;

        let mut content_len_val = 0u32;
        let mut cl_size = size_of::<u32>() as u32;
        let total = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut content_len_val).cast()),
            &mut cl_size,
            std::ptr::null_mut(),
        )
        .ok()
        .map(|()| u64::from(content_len_val));

        if status_code != 200 {
            return Ok(status_code);
        }

        let mut buf = vec![0u8; IO_CHUNK_BYTES];
        let mut downloaded = 0u64;
        loop {
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut read,
            )
            .map_err(|e| format!("Failed reading response stream: {e}"))?;
            if read == 0 {
                break;
            }
            let n = read as usize;
            downloaded += n as u64;
            if downloaded > max_bytes as u64 {
                return Err("Update response exceeded maximum allowed size.".to_string());
            }
            sink(&buf[..n])?;
            on_progress(downloaded, total);
        }

        Ok(status_code)
    }
}

/// Hash algorithms supported via Windows CNG (`BCrypt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashAlgorithm {
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

impl HashAlgorithm {
    pub fn label(self) -> &'static str {
        match self {
            Self::Md5 => "MD5",
            Self::Sha1 => "SHA-1",
            Self::Sha256 => "SHA-256",
            Self::Sha512 => "SHA-512",
        }
    }

    fn spec(self) -> (PCWSTR, usize) {
        match self {
            Self::Md5 => (BCRYPT_MD5_ALGORITHM, 16),
            Self::Sha1 => (BCRYPT_SHA1_ALGORITHM, 20),
            Self::Sha256 => (BCRYPT_SHA256_ALGORITHM, 32),
            Self::Sha512 => (BCRYPT_SHA512_ALGORITHM, 64),
        }
    }
}

/// Sizes the file hash read buffer between 64 KB and 1 MB based on file size.
pub(crate) fn hash_buffer_size(file_len: u64) -> usize {
    file_len.clamp(IO_CHUNK_BYTES as u64, HASH_MAX_CHUNK_BYTES as u64) as usize
}

/// Computes the lowercase hex digest of a file using Windows CNG (`BCrypt`) with sequential
/// read-ahead and a callback invoked with cumulative bytes read (return `false` to cancel).
pub fn hash_file_with_progress(
    path: &Path,
    algorithm: HashAlgorithm,
    on_progress: &mut dyn FnMut(u64) -> bool,
) -> Result<Option<String>, String> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN.0)
        .open(path)
        .map_err(|e| format!("Failed to open file for hash: {e}"))?;
    let buf_len = file
        .metadata()
        .map(|m| hash_buffer_size(m.len()))
        .unwrap_or(HASH_MAX_CHUNK_BYTES);
    hash_reader_inner(&mut file, algorithm, buf_len, on_progress)
}

/// Computes the lowercase hex digest of a file using Windows CNG (`BCrypt`).
pub fn hash_file(path: &Path, algorithm: HashAlgorithm) -> Result<String, String> {
    hash_file_with_progress(path, algorithm, &mut |_| true)?
        .ok_or_else(|| "Hash cancelled".to_string())
}

/// Computes the lowercase hex SHA-256 digest of a file using Windows CNG (`BCrypt`).
pub fn sha256_file(path: &Path) -> Result<String, String> {
    hash_file(path, HashAlgorithm::Sha256)
}

#[cfg(test)]
fn sha256_reader(reader: &mut impl Read) -> Result<String, String> {
    hash_reader_inner(reader, HashAlgorithm::Sha256, IO_CHUNK_BYTES, &mut |_| true)?
        .ok_or_else(|| "Hash cancelled".to_string())
}

fn hash_reader_inner(
    reader: &mut impl Read,
    algorithm: HashAlgorithm,
    buf_len: usize,
    on_progress: &mut dyn FnMut(u64) -> bool,
) -> Result<Option<String>, String> {
    let (alg_id, digest_len) = algorithm.spec();
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        let status = BCryptOpenAlgorithmProvider(&mut alg, alg_id, None, Default::default());
        if status.is_err() {
            return Err(format!("BCryptOpenAlgorithmProvider failed: {status:?}"));
        }
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let res = (|| -> Result<Option<String>, String> {
            let status = BCryptCreateHash(alg, &mut hash, None, None, 0);
            if status.is_err() {
                return Err(format!("BCryptCreateHash failed: {status:?}"));
            }
            let mut buf = vec![0u8; buf_len.max(IO_CHUNK_BYTES)];
            let mut total_read = 0u64;
            loop {
                if !on_progress(total_read) {
                    return Ok(None);
                }
                let n = reader
                    .read(&mut buf)
                    .map_err(|e| format!("Failed reading file for hash: {e}"))?;
                if n == 0 {
                    break;
                }
                total_read = total_read.saturating_add(n as u64);
                let status = BCryptHashData(hash, &buf[..n], 0);
                if status.is_err() {
                    return Err(format!("BCryptHashData failed: {status:?}"));
                }
            }
            let mut digest = [0u8; 64];
            let status = BCryptFinishHash(hash, &mut digest[..digest_len], 0);
            if status.is_err() {
                return Err(format!("BCryptFinishHash failed: {status:?}"));
            }
            let mut hex = String::with_capacity(digest_len * 2);
            for b in &digest[..digest_len] {
                use std::fmt::Write as _;
                let _ = write!(&mut hex, "{b:02x}");
            }
            Ok(Some(hex))
        })();
        if !hash.is_invalid() {
            let _ = BCryptDestroyHash(hash);
        }
        let _ = BCryptCloseAlgorithmProvider(alg, 0);
        res
    }
}

/// Initial update state; in debug builds, `LYNXMENU_PREVIEW_UPDATE` lets you preview every UI state
/// (`1`/`available`, `checking`, `uptodate`, `downloading`, `verifying`, `ready`, `error`,
/// `nochecksum`) without publishing a release.
pub fn initial_state() -> UpdateState {
    #[cfg(debug_assertions)]
    if let Ok(mode) = std::env::var("LYNXMENU_PREVIEW_UPDATE") {
        let info = ReleaseInfo {
            version: "0.4.0".to_string(),
            tag_name: "v0.4.0".to_string(),
            html_url: RELEASES_PAGE_URL.to_string(),
            published_date: Some("2026-12-28".to_string()),
            body: concat!(
                "LynxMenu 0.4.0 adds **built-in update checks**, switches verification to `SHA-256` via Windows CNG, and brings a richer changelog viewer matching your GitHub releases.\n",
                "\n",
                "> [!NOTE]\n",
                "> Auto-install requires a matching `SHA-256` checksum on the release. Older releases still offer a direct **Open on GitHub** button.\n",
                "\n",
                "> [!WARNING]\n",
                "> Direct upgrades from versions older than **v0.1.0** require restarting `explorer.exe` after install so the new hook DLL loads cleanly.\n",
                "\n",
                "### ✨ New Features\n",
                "- **Built-in Update Checker**\n",
                "  - Daily background polling and a subtle tray indicator.\n",
                "  - Switch automatic checks from **Settings > Updates**.\n",
                "- **Verified Auto-Install**\n",
                "  - Downloads `LynxMenu-0.4.0-Setup.exe` and checks `SHA-256` before running setup.\n",
                "  - Supports **Skip this version** for dismissed releases.\n",
                "\n",
                "### ⚡ Improvements\n",
                "- Release notes now group into 4 clean categories with *smooth* scrolling and `HeroScrollShadow`.\n",
                "- Removed ~~old manual polling~~ and replaced it with a 10-second delayed launch check.\n",
                "- Read the full guide on [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases).\n",
                "\n",
                "### 🐛 Bug Fixes\n",
                "- Fixed rare Explorer hang when refreshing slow third-party shell extensions.\n",
                "- Fixed RTL alignment glitches for Persian and Arabic menus.\n",
                "- Fixed nested changelog scrolling moving the parent Settings page.\n",
                "\n",
                "### 📌 Minor Changes\n",
                "- Updated `scripts/package-installer.ps1` to generate `LynxMenu-0.4.0-Setup.exe.sha256`.\n",
                "- Refreshed translations across all 13 supported languages.\n",
                "\n",
                "### 🌱 Source\n",
                "- Full Changes: [`v0.3.0 -> v0.4.0`](https://github.com/TheLynxHub/LynxMenu/compare/96154fb0624d12c4336417db2dfe0eec43d04ad9...78bbb6295b548a4ab80b5df02002785a8749e30a)\n",
                "- Source Point: [`78bbb62`](https://github.com/TheLynxHub/LynxMenu/tree/78bbb6295b548a4ab80b5df02002785a8749e30a)\n"
            )
            .to_string(),
            setup_url: Some(format!(
                "{RELEASES_PAGE_URL}/download/v0.4.0/{}",
                setup_asset_name("0.4.0")
            )),
            setup_size: Some(14_680_064),
            sha256: (!mode.eq_ignore_ascii_case("nochecksum"))
                .then(|| "0".repeat(64)),
            sha256_url: None,
        };
        return match mode.trim().to_ascii_lowercase().as_str() {
            "checking" => UpdateState::Checking,
            "uptodate" | "up_to_date" => UpdateState::UpToDate,
            "1" | "true" | "available" | "nochecksum" => UpdateState::Available(info),
            "downloading" => UpdateState::Downloading {
                info,
                downloaded: 6_186_598,
                total: Some(14_680_064),
            },
            "verifying" => UpdateState::Verifying { info },
            "ready" => UpdateState::ReadyToInstall {
                info,
                installer_path: temp_update_dir().join("LynxMenu-0.4.0-Setup.exe"),
                sha256: "0".repeat(64),
            },
            "error" => UpdateState::Error {
                message: "SHA-256 verification failed. The downloaded file was deleted for safety."
                    .to_string(),
                release_url: Some(RELEASES_PAGE_URL.to_string()),
            },
            _ => UpdateState::Idle,
        };
    }
    UpdateState::Idle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_prefixes_and_prerelease() {
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.2.0-beta.1", "0.2.0"));
        assert!(is_newer_version("0.2.0-beta.1", "0.2.0-beta.2"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.2.0", "0.1.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0-rc.1"));
        assert!(!is_newer_version("0.1.0", "invalid"));
    }

    #[test]
    fn classifies_and_splits_version_changes() {
        assert_eq!(
            compare_version_change("0.1.0", "v1.0.0"),
            (UpdateKind::Major, String::new(), "1.0.0".to_string())
        );
        assert_eq!(
            compare_version_change("0.1.0", "0.2.0"),
            (UpdateKind::Minor, "0.".to_string(), "2.0".to_string())
        );
        assert_eq!(
            compare_version_change("0.1.0", "0.1.1"),
            (UpdateKind::Patch, "0.1.".to_string(), "1".to_string())
        );
        assert_eq!(
            compare_version_change("0.2.0-beta.1", "0.2.0-beta.2"),
            (
                UpdateKind::PreRelease,
                "0.2.0-".to_string(),
                "beta.2".to_string()
            )
        );
        assert_eq!(
            compare_version_change("0.1.0", "0.2.0-rc.1"),
            (UpdateKind::PreRelease, "0.".to_string(), "2.0-rc.1".to_string())
        );
        assert_eq!(
            compare_version_change("0.2.0-beta.1", "0.2.0"),
            (UpdateKind::Patch, String::new(), "0.2.0".to_string())
        );
    }

    #[test]
    fn builds_silent_update_args_for_installed_and_portable() {
        let user_install = installer::ExistingInstall {
            scope: installer::InstallScope::CurrentUser,
            install_dir: PathBuf::from(r"D:\Apps\LynxMenu"),
            version: Some("0.1.0".to_string()),
        };
        let (elev, args) = build_silent_update_args(
            false,
            Some(&user_install),
            false,
            Some(Path::new(r"D:\Apps\LynxMenu")),
            false,
        );
        assert!(!elev);
        assert!(args.contains(&"--no-startup".to_string()));
        assert!(args.contains(&"--no-start-menu".to_string()));
        assert!(args.contains(&r"D:\Apps\LynxMenu".to_string()));
        assert!(!args.contains(&"--portable".to_string()));

        let all_install = installer::ExistingInstall {
            scope: installer::InstallScope::AllUsers,
            install_dir: PathBuf::from(r"C:\Program Files\LynxMenu"),
            version: Some("0.1.0".to_string()),
        };
        let (elev, args) = build_silent_update_args(true, Some(&all_install), true, None, false);
        assert!(elev);
        assert!(args.contains(&"--elevated".to_string()));
        assert!(!args.contains(&"--no-startup".to_string()));
        assert!(!args.contains(&"--no-start-menu".to_string()));

        let (elev, args) =
            build_silent_update_args(false, None, false, Some(Path::new(r"E:\Portable\Lynx")), false);
        assert!(!elev);
        assert!(args.contains(&"--portable".to_string()));
        assert!(args.contains(&r"E:\Portable\Lynx".to_string()));
    }

    #[test]
    fn parses_sha256_formats() {
        let hex = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(parse_sha256_text(hex).as_deref(), Some(hex));
        assert_eq!(
            parse_sha256_text(&format!("sha256:{}", hex.to_uppercase())).as_deref(),
            Some(hex)
        );
        assert_eq!(
            parse_sha256_text(&format!("{hex}  LynxMenu-Setup.exe\n")).as_deref(),
            Some(hex)
        );
        assert_eq!(parse_sha256_text("not-a-hash"), None);
    }

    #[test]
    fn sha256_matches_known_vectors() {
        let empty = sha256_reader(&mut &b""[..]).unwrap();
        assert_eq!(
            empty,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let abc = sha256_reader(&mut &b"abc"[..]).unwrap();
        assert_eq!(
            abc,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn parses_github_release_json() {
        let json = br###"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/TheLynxHub/LynxMenu/releases/tag/v0.2.0",
            "published_at": "2026-12-20T12:00:00Z",
            "body": "## What's New\n- Faster menu\n- Fixed `bug`",
            "draft": false,
            "assets": [
                {
                    "name": "LynxMenu-0.2.0-Portable.zip",
                    "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Portable.zip",
                    "size": 111111
                },
                {
                    "name": "LynxMenu-0.2.0-Setup.exe",
                    "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe",
                    "size": 123456,
                    "digest": "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                },
                {
                    "name": "LynxMenu-0.2.0-Setup.exe.sha256",
                    "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe.sha256"
                }
            ]
        }"###;
        let info = parse_release_json(json).unwrap();
        assert_eq!(info.version, "0.2.0");
        assert_eq!(info.published_date.as_deref(), Some("2026-12-20"));
        assert_eq!(
            info.setup_url.as_deref(),
            Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe")
        );
        assert_eq!(info.setup_size, Some(123456));
        assert_eq!(
            info.sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            info.sha256_url.as_deref(),
            Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.2.0/LynxMenu-0.2.0-Setup.exe.sha256")
        );
    }

    #[test]
    fn parses_legacy_unversioned_setup_asset_fallback() {
        let json = br###"{
            "tag_name": "v0.1.0",
            "html_url": "https://github.com/TheLynxHub/LynxMenu/releases/tag/v0.1.0",
            "draft": false,
            "assets": [
                {
                    "name": "LynxMenu-Setup.exe",
                    "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe",
                    "size": 99999
                },
                {
                    "name": "LynxMenu-Setup.exe.sha256",
                    "browser_download_url": "https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe.sha256"
                }
            ]
        }"###;
        let info = parse_release_json(json).unwrap();
        assert_eq!(
            info.setup_url.as_deref(),
            Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe")
        );
        assert_eq!(
            info.sha256_url.as_deref(),
            Some("https://github.com/TheLynxHub/LynxMenu/releases/download/v0.1.0/LynxMenu-Setup.exe.sha256")
        );
    }

    #[test]
    fn categorizes_release_notes_into_four_buckets() {
        let md = "\
## Highlights
- Added dark mode
## Performance
- Faster menu startup
## Bug Fixes
- Fixed Explorer crash
## Chore
- Updated README
";
        let cat = categorize_release_notes(md);
        let order: Vec<ReleaseCategory> = cat.sections.iter().map(|(c, _)| *c).collect();
        assert_eq!(order, ReleaseCategory::ALL);
        assert_eq!(cat.sections[0].1.len(), 1);
        assert_eq!(cat.sections[1].1.len(), 1);
        assert_eq!(cat.sections[2].1.len(), 1);
        assert_eq!(cat.sections[3].1.len(), 1);
        assert!(cat.intro.is_empty());

        // Unheaded bullets still classify sensibly and empty buckets are omitted.
        let unheaded = categorize_release_notes("- Fix typo\n- Add export\n- Misc tweak\n");
        let order2: Vec<ReleaseCategory> = unheaded.sections.iter().map(|(c, _)| *c).collect();
        assert_eq!(
            order2,
            vec![
                ReleaseCategory::NewFeatures,
                ReleaseCategory::BugFixes,
                ReleaseCategory::MinorChanges,
            ]
        );
        // Exact GitHub release template headings with emojis and varying `#` levels.
        let emoji_md = "\
## ✨ New Features
- Added update checker
### ⚡ Improvements
- Faster startup
#### 🐛 Bug Fixes
- Fixed Explorer hang
# 📌 Minor Changes
- Updated translations
";
        let cat3 = categorize_release_notes(emoji_md);
        let order3: Vec<ReleaseCategory> = cat3.sections.iter().map(|(c, _)| *c).collect();
        assert_eq!(order3, ReleaseCategory::ALL);
    }

    #[test]
    fn parses_intro_callouts_nested_lists_and_rich_inline_markdown() {
        let md = "\
This release switches from `LowDB` to **SQLite**.

> [!NOTE]
> LynxMenu is free.

> [!WARNING]
> Backup **settings** first!

### ✨ New Features
- **Localization**
  - Persian and Arabic RTL
  - Switch via **Settings > General**

### ⚡ Improvements
- See [GitHub](https://github.com/TheLynxHub/LynxMenu/releases), ~~old~~ and *new*!
";
        let cat = categorize_release_notes(md);
        assert_eq!(cat.intro.len(), 3);
        assert!(matches!(cat.intro[0], ReleaseEntry::Paragraph(_)));
        assert!(matches!(
            cat.intro[1],
            ReleaseEntry::Callout {
                kind: CalloutKind::Note,
                ..
            }
        ));
        assert!(matches!(
            cat.intro[2],
            ReleaseEntry::Callout {
                kind: CalloutKind::Warning,
                ..
            }
        ));

        let new_items = &cat.sections[0].1;
        assert_eq!(new_items.len(), 3);
        assert!(matches!(new_items[0], ReleaseEntry::Bullet { depth: 0, .. }));
        assert!(matches!(new_items[1], ReleaseEntry::Bullet { depth: 1, .. }));
        assert!(matches!(new_items[2], ReleaseEntry::Bullet { depth: 1, .. }));

        let rt = parse_rich_text("Use `SQLite` with **bold**, *italic*, ~~old~~, and [Docs](https://example.com).");
        assert_eq!(rt.text, "Use SQLite with bold, italic, old, and Docs.");
        assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Code));
        assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Bold));
        assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Italic));
        assert!(rt.spans.iter().any(|s| s.kind == RichSpanKind::Strikethrough));
        assert!(rt.spans.iter().any(|s| matches!(&s.kind, RichSpanKind::Link(u) if u == "https://example.com")));
    }

    #[test]
    fn separates_source_section_from_minor_changes() {
        let md = "\
### 📌 Minor Changes
- Added version numbers to download filenames.
- Added product details to Windows file properties.
- Capped the optional debug log at 5 MB.

### 🌱 Source
- Full Changes: [`v0.1.0 -> v0.2.0`](https://github.com/TheLynxHub/LynxMenu/compare/abc...def)
- Source Point: [`def1234`](https://github.com/TheLynxHub/LynxMenu/tree/def)
";
        let cat = categorize_release_notes(md);
        assert_eq!(cat.sections.len(), 1);
        assert_eq!(cat.sections[0].0, ReleaseCategory::MinorChanges);
        assert_eq!(cat.sections[0].1.len(), 3);
        assert_eq!(cat.source.len(), 2);
        assert!(matches!(&cat.source[0], ReleaseEntry::Bullet { depth: 0, content } if content.text.starts_with("Full Changes:")));
        assert!(matches!(&cat.source[1], ReleaseEntry::Bullet { depth: 0, content } if content.text.starts_with("Source Point:")));
    }

    #[test]
    fn ready_installer_verification_and_auto_install_flag() {
        let mut info = ReleaseInfo {
            version: "0.2.0".to_string(),
            tag_name: "v0.2.0".to_string(),
            html_url: RELEASES_PAGE_URL.to_string(),
            published_date: None,
            body: String::new(),
            setup_url: None,
            setup_size: None,
            sha256: None,
            sha256_url: None,
        };
        assert!(!info.can_auto_install());
        info.setup_url = Some("https://example.com/setup.exe".to_string());
        assert!(!info.can_auto_install());
        info.sha256 = Some("0".repeat(64));
        assert!(info.can_auto_install());

        let tmp = std::env::temp_dir().join(format!("lynxmenu-ready-test-{}.bin", std::process::id()));
        std::fs::write(&tmp, b"abc").unwrap();
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_ready_installer(&tmp, expected));
        assert!(!verify_ready_installer(&tmp, &"0".repeat(64)));
        std::fs::remove_file(&tmp).unwrap();
        assert!(!verify_ready_installer(&tmp, expected));
    }
}
