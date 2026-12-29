use serde::Deserialize;

use super::{LEGACY_SETUP_ASSET_NAME, RELEASES_PAGE_URL, ReleaseInfo, setup_asset_name};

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

