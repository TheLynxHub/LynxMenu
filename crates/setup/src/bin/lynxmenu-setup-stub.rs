#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Tiny self-extracting launcher for `LynxMenu-Setup.exe`.
//! Decompresses the embedded XZ payload into a temporary folder, runs the real
//! HeroUI installer with all CLI arguments forwarded, and removes the temp folder on exit.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use lynxmenu_setup::{LAUNCHER_ENV_VAR, extract_setup_payload};

const TEMP_DIR_PREFIX: &str = "LynxMenu-Setup-";

fn is_silent(args: &[OsString]) -> bool {
    args.iter().any(|a| {
        let lower = a.to_string_lossy().to_ascii_lowercase();
        matches!(lower.as_str(), "--silent" | "/s" | "-s")
    })
}

/// Best-effort sweep of abandoned temp folders from earlier interrupted runs.
/// Windows prevents deleting any folder whose extracted executable is still running.
fn cleanup_stale_temp_dirs(temp_root: &Path) {
    let Ok(entries) = std::fs::read_dir(temp_root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(TEMP_DIR_PREFIX) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn show_error_dialog(message: &str) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                hwnd: *mut core::ffi::c_void,
                text: *const u16,
                caption: *const u16,
                utype: u32,
            ) -> i32;
        }
        const MB_OK: u32 = 0x0000_0000;
        const MB_ICONERROR: u32 = 0x0000_0010;
        let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let caption: Vec<u16> = "LynxMenu Setup"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            MessageBoxW(
                core::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("LynxMenu Setup error: {message}");
    }
}

fn run(args: &[OsString]) -> Result<i32, String> {
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate setup executable: {e}"))?;
    let temp_root = std::env::temp_dir();
    cleanup_stale_temp_dirs(&temp_root);

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let extract_dir: PathBuf =
        temp_root.join(format!("{TEMP_DIR_PREFIX}{}-{stamp}", std::process::id()));

    let result = (|| -> Result<i32, String> {
        let inner_exe = extract_setup_payload(&current_exe, &extract_dir)?;
        let status = Command::new(&inner_exe)
            .args(args)
            .env(LAUNCHER_ENV_VAR, &current_exe)
            .status()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
        Ok(status.code().unwrap_or(1))
    })();

    let _ = std::fs::remove_dir_all(&extract_dir);
    result
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(err) => {
            if is_silent(&args) {
                eprintln!("LynxMenu Setup failed: {err}");
            } else {
                show_error_dialog(&err);
            }
            ExitCode::from(1)
        }
    }
}
