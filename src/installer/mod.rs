//! Built-in HeroUI v3 + Acrylic installer and uninstaller for LynxMenu.
//!
//! When launched as `LynxMenu-Setup.exe` (or with `--install` / `--uninstall` / `--silent`),
//! `lynx-menu.exe` runs this setup wizard instead of the background tray app.
//! `scripts/package-installer.ps1` appends `lynxmenu_hook.dll` as a self-extracting PE overlay:
//! `[hook_dll_bytes][dll_len: u64 LE][magic: b"LYNXINST"]`.

pub mod ops;
pub mod ui;

use std::path::{Path, PathBuf};

use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, px, size,
};

use crate::{apply_font_preference, apply_theme_preference, i18n, icons, registry};

/// 8-byte trailer magic appended to `LynxMenu-Setup.exe` by `scripts/package-installer.ps1`.
pub const TRAILER_MAGIC: &[u8; 8] = b"LYNXINST";
pub const TRAILER_FOOTER_LEN: usize = 8 + 8;

/// App version from Cargo package metadata.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Mode the installer runs in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstallMode {
    #[default]
    Install,
    Uninstall,
}

/// Target installation scope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InstallScope {
    /// Per-user under `%LOCALAPPDATA%\Programs\LynxMenu` and `HKCU`. No admin required.
    #[default]
    CurrentUser,
    /// Machine-wide under `%ProgramFiles%\LynxMenu` and `HKLM`. Requires Administrator.
    AllUsers,
}

impl InstallScope {
    pub fn as_arg(self) -> &'static str {
        match self {
            Self::CurrentUser => "user",
            Self::AllUsers => "all",
        }
    }

    pub fn from_arg(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "user" | "peruser" | "current" | "hkcu" => Some(Self::CurrentUser),
            "all" | "global" | "machine" | "allusers" | "hklm" => Some(Self::AllUsers),
            _ => None,
        }
    }
}

/// Parsed command-line options controlling interactive or silent setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallOptions {
    pub mode: InstallMode,
    pub scope: InstallScope,
    pub custom_dir: Option<PathBuf>,
    pub silent: bool,
    pub register_hook: bool,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub auto_startup: bool,
    pub launch_after: bool,
    pub restart_explorer: bool,
    pub remove_data: bool,
    pub elevated_relaunch: bool,
    pub portable: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            mode: InstallMode::Install,
            scope: InstallScope::CurrentUser,
            custom_dir: None,
            silent: false,
            register_hook: true,
            start_menu_shortcut: true,
            desktop_shortcut: false,
            auto_startup: true,
            launch_after: true,
            restart_explorer: false,
            remove_data: false,
            elevated_relaunch: false,
            portable: false,
        }
    }
}

impl InstallOptions {
    /// Builds CLI arguments to forward when re-launching elevated via UAC.
    pub fn to_relaunch_args(&self, target_dir: &Path) -> Vec<String> {
        let mut args = Vec::new();
        match self.mode {
            InstallMode::Install => args.push("--install".to_string()),
            InstallMode::Uninstall => args.push("--uninstall".to_string()),
        }
        args.push("--scope".to_string());
        args.push(self.scope.as_arg().to_string());
        args.push("--dir".to_string());
        args.push(target_dir.to_string_lossy().into_owned());
        if !self.register_hook {
            args.push("--no-hook".to_string());
        }
        if !self.start_menu_shortcut {
            args.push("--no-start-menu".to_string());
        }
        if self.desktop_shortcut {
            args.push("--desktop-shortcut".to_string());
        }
        if !self.auto_startup {
            args.push("--no-startup".to_string());
        }
        if !self.launch_after {
            args.push("--no-launch".to_string());
        }
        if self.remove_data {
            args.push("--remove-data".to_string());
        }
        if self.silent {
            args.push("--silent".to_string());
        }
        if self.portable {
            args.push("--portable".to_string());
        }
        args.push("--elevated".to_string());
        args
    }
}

/// Information about an already-installed copy of LynxMenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExistingInstall {
    pub scope: InstallScope,
    pub install_dir: PathBuf,
    pub version: Option<String>,
}

/// Metadata extracted from a PE overlay trailer, if present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbeddedTrailer {
    /// Byte length of the clean `lynx-menu.exe` prefix (before the hook DLL overlay).
    pub exe_end: u64,
    /// Offset where `lynxmenu_hook.dll` bytes begin.
    pub dll_offset: u64,
    /// Byte length of `lynxmenu_hook.dll`.
    pub dll_len: u64,
}

/// Parses a `LYNXINST` footer from the end of a file slice/length.
pub fn parse_trailer(file_len: u64, footer: &[u8; TRAILER_FOOTER_LEN]) -> Option<EmbeddedTrailer> {
    if &footer[8..16] != TRAILER_MAGIC {
        return None;
    }
    let dll_len = u64::from_le_bytes(footer[0..8].try_into().ok()?);
    let total_trailer = dll_len.checked_add(TRAILER_FOOTER_LEN as u64)?;
    if dll_len == 0 || total_trailer >= file_len {
        return None;
    }
    let dll_offset = file_len - total_trailer;
    Some(EmbeddedTrailer {
        exe_end: dll_offset,
        dll_offset,
        dll_len,
    })
}

/// Reads the trailer from the currently running executable, if packaged as `LynxMenu-Setup.exe`.
pub fn current_exe_trailer() -> Option<EmbeddedTrailer> {
    use std::io::{Read, Seek, SeekFrom};

    let exe = std::env::current_exe().ok()?;
    let mut file = std::fs::File::open(exe).ok()?;
    let len = file.metadata().ok()?.len();
    if len <= TRAILER_FOOTER_LEN as u64 {
        return None;
    }
    file.seek(SeekFrom::End(-(TRAILER_FOOTER_LEN as i64))).ok()?;
    let mut footer = [0u8; TRAILER_FOOTER_LEN];
    file.read_exact(&mut footer).ok()?;
    parse_trailer(len, &footer)
}

/// Parses installer CLI flags (skipping argv[0]).
pub fn parse_args(args: &[String]) -> (bool, InstallOptions) {
    let mut triggered = false;
    let mut opts = InstallOptions::default();

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg.to_ascii_lowercase().as_str() {
            "--install" | "/install" => {
                triggered = true;
                opts.mode = InstallMode::Install;
            }
            "--uninstall" | "/uninstall" => {
                triggered = true;
                opts.mode = InstallMode::Uninstall;
            }
            "--silent" | "/s" | "-s" => {
                triggered = true;
                opts.silent = true;
            }
            "--scope" if i + 1 < args.len() => {
                i += 1;
                if let Some(scope) = InstallScope::from_arg(&args[i]) {
                    opts.scope = scope;
                }
            }
            "--dir" if i + 1 < args.len() => {
                i += 1;
                let trimmed = args[i].trim();
                if !trimmed.is_empty() {
                    opts.custom_dir = Some(PathBuf::from(trimmed));
                }
            }
            "--no-hook" => opts.register_hook = false,
            "--no-start-menu" | "--no-shortcut" => opts.start_menu_shortcut = false,
            "--desktop-shortcut" => opts.desktop_shortcut = true,
            "--no-startup" => opts.auto_startup = false,
            "--no-launch" => opts.launch_after = false,
            "--restart-explorer" => opts.restart_explorer = true,
            "--remove-data" => opts.remove_data = true,
            "--portable" => opts.portable = true,
            "--elevated" => {
                triggered = true;
                opts.elevated_relaunch = true;
            }
            _ => {}
        }
        i += 1;
    }

    (triggered, opts)
}

/// Detects whether the process should run the setup wizard instead of the tray app.
pub fn detect_invocation() -> Option<InstallOptions> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (flag_triggered, opts) = parse_args(&args);
    if flag_triggered {
        return Some(opts);
    }

    let exe_stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();

    let name_looks_like_uninstaller = exe_stem.contains("uninstall");
    let name_looks_like_installer = exe_stem.contains("setup") || exe_stem.contains("installer");
    if name_looks_like_uninstaller {
        let mut out = opts;
        out.mode = InstallMode::Uninstall;
        return Some(out);
    }
    if name_looks_like_installer || current_exe_trailer().is_some() {
        return Some(opts);
    }
    None
}

/// Runs either silent CLI install/uninstall or opens the modern HeroUI v3 setup window.
pub fn run_entrypoint(opts: InstallOptions) {
    if opts.silent {
        let res = match opts.mode {
            InstallMode::Install => {
                let target_dir = opts
                    .custom_dir
                    .clone()
                    .unwrap_or_else(|| ops::default_install_dir(opts.scope));
                if opts.scope == InstallScope::AllUsers && !ops::is_elevated() {
                    let args = opts.to_relaunch_args(&target_dir);
                    let _ = ops::relaunch_elevated(&args);
                    return;
                }
                let result = ops::run_install(&opts, &target_dir, |_, _, _| {});
                if let Ok(done) = &result {
                    if opts.restart_explorer {
                        let _ = registry::restart_explorer();
                    }
                    if opts.launch_after {
                        if done.dll_locked_pending_restart {
                            ops::launch_installed_app_args(
                                &done.exe_path,
                                &[crate::updater::POST_UPDATE_RESTART_ARG],
                            );
                        } else {
                            ops::launch_installed_app(&done.exe_path);
                        }
                    }
                }
                result.map(|_| ())
            }
            InstallMode::Uninstall => {
                let existing = ops::detect_existing_install();
                let scope = existing
                    .as_ref()
                    .map(|e| e.scope)
                    .unwrap_or(opts.scope);
                let target_dir = opts
                    .custom_dir
                    .clone()
                    .or_else(|| existing.map(|e| e.install_dir))
                    .unwrap_or_else(|| ops::default_install_dir(scope));
                if scope == InstallScope::AllUsers && !ops::is_elevated() {
                    let args = opts.to_relaunch_args(&target_dir);
                    let _ = ops::relaunch_elevated(&args);
                    return;
                }
                let result = ops::run_uninstall(scope, &target_dir, opts.remove_data, |_, _, _| {});
                if let Ok(done) = &result {
                    if opts.restart_explorer {
                        let _ = registry::restart_explorer();
                    }
                    if done.needs_self_delete {
                        ops::schedule_self_delete(&target_dir, &done.exe_path);
                    }
                }
                result.map(|_| ())
            }
        };
        if let Err(err) = res {
            eprintln!("LynxMenu setup failed: {err}");
            std::process::exit(1);
        }
        return;
    }

    let initial_lang = i18n::LanguagePreference::System.resolve();
    i18n::set_active_language(initial_lang);
    let initial_theme = registry::ThemePreference::System;

    gpui_kit::application()
        .with_assets(icons::IconAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_theme_preference(initial_theme, None, cx);
            apply_font_preference(&crate::config::FontPreference::SystemUi, initial_lang, None, cx);

            let bounds = Bounds::centered(None, size(px(880.), px(640.)), cx);
            let mut options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(800.), px(580.))),
                kind: WindowKind::Normal,
                titlebar: gpui_kit::component::TitleBar::window_options().titlebar,
                is_resizable: true,
                is_minimizable: true,
                window_background: WindowBackgroundAppearance::Blurred,
                ..Default::default()
            };
            if let Some(titlebar) = options.titlebar.as_mut() {
                let s = initial_lang.strings();
                titlebar.title = Some(
                    match opts.mode {
                        InstallMode::Install => s.inst_setup_title,
                        InstallMode::Uninstall => s.inst_uninstall_title,
                    }
                    .into(),
                );
            }

            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| ui::InstallerView::new(opts, initial_theme, initial_lang, window, cx))
            })
            .detach_and_log_err(cx);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailer_roundtrip_and_validation() {
        let exe_len = 1000u64;
        let dll_len = 250u64;
        let file_len = exe_len + dll_len + TRAILER_FOOTER_LEN as u64;
        let mut footer = [0u8; TRAILER_FOOTER_LEN];
        footer[0..8].copy_from_slice(&dll_len.to_le_bytes());
        footer[8..16].copy_from_slice(TRAILER_MAGIC);

        let parsed = parse_trailer(file_len, &footer).expect("valid trailer");
        assert_eq!(parsed.exe_end, exe_len);
        assert_eq!(parsed.dll_offset, exe_len);
        assert_eq!(parsed.dll_len, dll_len);

        // Wrong magic must be rejected.
        footer[8..16].copy_from_slice(b"NOTVALID");
        assert!(parse_trailer(file_len, &footer).is_none());

        // Oversized dll_len must be rejected.
        footer[8..16].copy_from_slice(TRAILER_MAGIC);
        footer[0..8].copy_from_slice(&file_len.to_le_bytes());
        assert!(parse_trailer(file_len, &footer).is_none());
    }

    #[test]
    fn cli_args_parse_install_and_uninstall_flags() {
        let args = vec![
            "--install".to_string(),
            "--scope".to_string(),
            "all".to_string(),
            "--dir".to_string(),
            r"C:\Apps\LynxMenu".to_string(),
            "--desktop-shortcut".to_string(),
            "--no-startup".to_string(),
            "--silent".to_string(),
        ];
        let (triggered, opts) = parse_args(&args);
        assert!(triggered);
        assert_eq!(opts.mode, InstallMode::Install);
        assert_eq!(opts.scope, InstallScope::AllUsers);
        assert_eq!(opts.custom_dir, Some(PathBuf::from(r"C:\Apps\LynxMenu")));
        assert!(opts.desktop_shortcut);
        assert!(!opts.auto_startup);
        assert!(opts.silent);

        let (u_triggered, u_opts) = parse_args(&["--uninstall".into(), "--remove-data".into()]);
        assert!(u_triggered);
        assert_eq!(u_opts.mode, InstallMode::Uninstall);
        assert!(u_opts.remove_data);
    }

    #[test]
    fn relaunch_args_roundtrip_scope_and_options() {
        let opts = InstallOptions {
            scope: InstallScope::AllUsers,
            desktop_shortcut: true,
            auto_startup: false,
            register_hook: false,
            ..Default::default()
        };
        let args = opts.to_relaunch_args(Path::new(r"C:\Program Files\LynxMenu"));
        let (triggered, parsed) = parse_args(&args);
        assert!(triggered);
        assert!(parsed.elevated_relaunch);
        assert_eq!(parsed.scope, InstallScope::AllUsers);
        assert_eq!(
            parsed.custom_dir,
            Some(PathBuf::from(r"C:\Program Files\LynxMenu"))
        );
        assert!(parsed.desktop_shortcut);
        assert!(!parsed.auto_startup);
        assert!(!parsed.register_hook);
    }
}
