//! Built-in GitHub Releases update checker, release-notes parser, downloader, and SHA-256 verifier.
//!
//! Uses Windows' built-in WinHTTP and CNG (BCrypt) APIs so LynxMenu needs zero extra network or
//! crypto crates and adds no overhead to right-click hot paths.

mod hash;
mod http;
mod notes;
mod version;
#[cfg(test)]
mod tests;

pub use hash::{HashAlgorithm, hash_file_with_progress, sha256_file};
#[cfg(test)]
pub(crate) use hash::hash_buffer_size;
use http::{wide_null, winhttp_get};
pub use notes::{
    CalloutKind, CategorizedReleaseNotes, ReleaseCategory, ReleaseEntry, ReleaseRichText,
    RichSpanKind, categorize_release_notes,
};
#[cfg(test)]
pub use notes::parse_rich_text;
pub use version::{
    UpdateKind, compare_version_change, is_newer_version, normalize_version, parse_release_json,
    parse_sha256_text,
};

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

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

