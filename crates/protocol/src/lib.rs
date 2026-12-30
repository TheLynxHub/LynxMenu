use serde::{Deserialize, Serialize};

/// Named pipe used by `lynxmenu_hook.dll` (inside `explorer.exe`) to talk to `lynx-menu.exe`.
pub const PIPE_NAME: &str = r"\\.\pipe\LynxMenu";

/// Windows 11 modern XAML File Explorer context menu CLSIDs.
/// Setting both `InprocServer32` default values to `""` makes Explorer fall back to the
/// classic `TrackPopupMenuEx` pipeline (since the Nov 2026 Win11 25H2/26300 update, both are needed).
pub const WIN11_MENU_CLSID: &str = "{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
pub const WIN11_MENU_CLSID_2: &str = "{51668040-5e31-4023-bbe3-149163bd80f1}";

/// LynxMenu's own per-user COM shell extension CLSID so Explorer loads `lynxmenu_hook.dll`
/// on every file, folder, and desktop right-click.
pub const LYNXMENU_HANDLER_CLSID: &str = "{E7A9C310-5F42-4B8E-9C1A-7B2D4E8F1A01}";

/// Per-user registry key storing runtime toggle state (`HKCU\Software\LynxMenu`).
pub const REG_CONFIG_KEY: &str = r"Software\LynxMenu";
pub const REG_ENABLED_VALUE: &str = "Enabled";
/// Optional DWORD under `HKCU\Software\LynxMenu` for theme mode (`0` = system, `1` = light, `2` = dark).
pub const REG_THEME_MODE_VALUE: &str = "ThemeMode";
/// Optional DWORD (`1`) under `HKCU\Software\LynxMenu` to tint the popup surface with the Windows accent color.
pub const REG_ADAPT_ACCENT_VALUE: &str = "AdaptAccent";
/// Optional DWORD under `HKCU\Software\LynxMenu` for menu row density (`0` = standard, `1` = compact).
pub const REG_MENU_DENSITY_VALUE: &str = "MenuDensity";
/// Optional DWORD under `HKCU\Software\LynxMenu` for replacing Taskbar & Win+X menus (default `1`).
pub const REG_TASKBAR_MENU_VALUE: &str = "TaskbarMenu";
/// Optional DWORD (`1`) under `HKCU\Software\LynxMenu` to replace Explorer inline Edit / Search box menus (default `0`).
pub const REG_EDIT_BOX_MENU_VALUE: &str = "EditBoxMenus";
/// Optional DWORD (`1`) under `HKCU\Software\LynxMenu` to suppress Windows' native taskbar hover flyout while LynxMenu's preview is active (default `0`).
pub const REG_TASKBAR_HOVER_PREVIEW_VALUE: &str = "TaskbarHoverPreview";
/// Optional DWORD (`1`) under `HKCU\Software\LynxMenu` to enable per-click hook trace logging.
pub const REG_DEBUG_LOG_VALUE: &str = "DebugLog";
/// Optional DWORD under `HKCU\Software\LynxMenu` for launching LynxMenu on Windows sign-in (default `1`).
pub const REG_AUTO_STARTUP_VALUE: &str = "AutoStartup";
/// Optional DWORD under `HKCU\Software\LynxMenu` for starting minimized to the system tray (default `1`).
pub const REG_START_IN_TRAY_VALUE: &str = "StartInTray";
/// Optional DWORD under `HKCU\Software\LynxMenu` for hiding to the system tray on close (default `1`).
pub const REG_CLOSE_TO_TRAY_VALUE: &str = "CloseToTray";
/// Per-user Windows startup Run key and value name.
pub const REG_RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const REG_RUN_VALUE_NAME: &str = "LynxMenu";
/// Windows Apps & Features (Add or Remove Programs) Uninstall registry subkey (under HKCU or HKLM).
pub const REG_UNINSTALL_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\LynxMenu";
/// Display metadata used by the installer and Windows Apps & Features.
pub const APP_NAME: &str = "LynxMenu";
pub const APP_PUBLISHER: &str = "LynxMenu";

/// Per-user COM registration keys under `HKCU\Software\Classes` (no Admin required).
/// Pairs of `(CLSID key, InprocServer32 subkey)`.
pub const REG_WIN11_MENU_KEYS: &[(&str, &str)] = &[
    (
        r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}",
        r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32",
    ),
    (
        r"Software\Classes\CLSID\{51668040-5e31-4023-bbe3-149163bd80f1}",
        r"Software\Classes\CLSID\{51668040-5e31-4023-bbe3-149163bd80f1}\InprocServer32",
    ),
];

pub const REG_HANDLER_CLSID_SUBKEY: &str =
    r"Software\Classes\CLSID\{E7A9C310-5F42-4B8E-9C1A-7B2D4E8F1A01}";
pub const REG_HANDLER_INPROC_SUBKEY: &str =
    r"Software\Classes\CLSID\{E7A9C310-5F42-4B8E-9C1A-7B2D4E8F1A01}\InprocServer32";

/// Explorer right-click targets where `LynxMenu` registers its lightweight handler.
pub const CONTEXT_MENU_SCOPES: &[&str] = &[
    r"Software\Classes\*\shellex\ContextMenuHandlers\LynxMenu",
    r"Software\Classes\Directory\shellex\ContextMenuHandlers\LynxMenu",
    r"Software\Classes\Directory\Background\shellex\ContextMenuHandlers\LynxMenu",
    r"Software\Classes\Folder\shellex\ContextMenuHandlers\LynxMenu",
    r"Software\Classes\DesktopBackground\shellex\ContextMenuHandlers\LynxMenu",
    r"Software\Classes\Drive\shellex\ContextMenuHandlers\LynxMenu",
];

/// Registered Win32 window message posted by `lynx-menu.exe` back to `SHELLDLL_DefView` when
/// an `InstantMenu` target turns out to be a virtual folder (Recycle Bin, This PC, etc.) so
/// Explorer replays `WM_CONTEXTMENU` through our classic `TrackPopupMenuEx` fallback.
pub const FALLBACK_CONTEXTMENU_MSG: &str = "LynxMenu.FallbackContextMenu";

/// Win32 `TrackPopupMenuEx` alignment bits forwarded to the popup placer.
pub const TPM_ALIGN_CENTER: u32 = 0x0004;
pub const TPM_ALIGN_RIGHT: u32 = 0x0008;
pub const TPM_ALIGN_VCENTER: u32 = 0x0010;
pub const TPM_ALIGN_BOTTOM: u32 = 0x0020;
pub const TPM_ALIGN_MASK: u32 =
    TPM_ALIGN_CENTER | TPM_ALIGN_RIGHT | TPM_ALIGN_VCENTER | TPM_ALIGN_BOTTOM;

/// Wire message sent from `lynxmenu_hook.dll` to `lynx-menu.exe` over `PIPE_NAME`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PipeMessage {
    /// Instant Arke-style intercept from `SHELLDLL_DefView`'s `WM_CONTEXTMENU` BEFORE Explorer
    /// runs slow COM shell extensions (fire-and-forget, never blocks Explorer).
    InstantMenu {
        seq: u64,
        x: i32,
        y: i32,
        defview_hwnd: isize,
        top_hwnd: isize,
        source_hwnd: isize,
        lparam: isize,
        is_desktop: bool,
        extended: bool,
    },
    /// Fire-and-forget signal sent at `t = 0 ms` when Explorer starts building a fallback classic
    /// menu, allowing `lynx-menu.exe` to reveal its pre-warmed popup immediately.
    PreShow { seq: u64, x: i32, y: i32 },
    /// Full menu payload sent once Explorer calls `TrackPopupMenuEx` (expects `MenuResponse`).
    ShowMenu { seq: u64, request: MenuRequest },
}

/// Compact icon + label action rendered in the Windows 11 top command bar.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TopAction {
    pub id: u32,
    pub label: String,
    pub disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<MenuIcon>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mnemonic: Option<char>,
}

/// Request sent from the hook DLL to the GPUI app when Explorer opens a context menu.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MenuRequest {
    /// Cursor / anchor X position in physical screen pixels.
    pub x: i32,
    /// Cursor / anchor Y position in physical screen pixels.
    pub y: i32,
    /// Optional Windows 11 top command bar actions (Cut, Copy, Paste, Rename, Share, Delete).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub top_actions: Vec<TopAction>,
    /// Extracted menu items from Explorer's `HMENU`.
    pub items: Vec<MenuEntry>,
    /// True for Win32 shell context menus (File Open/Save As, virtual folders), false for sysmenus and tray/Win+X menus.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_shell_menu: bool,
    /// Masked Win32 `TPM_*` alignment bits (`TPM_ALIGN_MASK`) for taskbar/tray/Win+X menus.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub tpm_align: u32,
    /// When true, show the popup without taking Win32 foreground focus (e.g. Explorer inline Edit boxes).
    #[serde(default, skip_serializing_if = "is_false")]
    pub preserve_focus: bool,
    /// Optional Win32 owner window (`HWND`) to restore foreground to when an item is chosen.
    #[serde(default, skip_serializing_if = "is_zero_isize")]
    pub owner_hwnd: isize,
}

/// Visual icon attached to a menu entry.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum MenuIcon {
    /// Named bundled SVG icon (e.g. `"copy"`, `"scissors"`, `"trash"`).
    Named(String),
    /// Raw 32-bit BGRA ICO image bytes extracted from a Win32 `HBITMAP`.
    Ico(Vec<u8>),
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

fn is_zero_isize(v: &isize) -> bool {
    *v == 0
}

/// One entry in a context menu.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MenuEntry {
    Item {
        id: u32,
        label: String,
        shortcut: Option<String>,
        disabled: bool,
        checked: bool,
        #[serde(default, skip_serializing_if = "is_false")]
        radio: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<MenuIcon>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mnemonic: Option<char>,
    },
    Submenu {
        label: String,
        disabled: bool,
        children: Vec<MenuEntry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        icon: Option<MenuIcon>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mnemonic: Option<char>,
    },
    Separator,
    Header {
        label: String,
    },
}

/// Response sent from the GPUI app back to the hook DLL.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MenuResponse {
    /// Selected Win32 command ID, or `0` if dismissed/cancelled.
    pub selected_id: u32,
}

fn strip_mnemonics(s: &str) -> (String, Option<char>) {
    let mut clean = String::with_capacity(s.len());
    let mut mnemonic: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if matches!(chars.peek(), Some('&')) {
                clean.push('&');
                chars.next();
            } else if let Some(&m) = chars.peek()
                && m.is_alphanumeric()
                && mnemonic.is_none()
            {
                mnemonic = Some(m.to_lowercase().next().unwrap_or(m));
            }
            continue;
        }
        clean.push(c);
    }
    (clean.trim().to_owned(), mnemonic)
}

/// Strips Win32 `&` mnemonic markers (`&&` -> `&`), extracts the optional mnemonic key
/// (lowercased), and splits optional `\tShortcut` text.
pub fn parse_menu_label(raw: &str) -> (String, Option<String>, Option<char>) {
    let mut parts = raw.splitn(2, '\t');
    let text = parts.next().unwrap_or_default();
    let (clean, mnemonic) = strip_mnemonics(text);
    // Win32 Edit's "Insert Unicode control character" submenu embeds `&` mnemonics after `\t`.
    let shortcut = parts
        .next()
        .map(|s| strip_mnemonics(s).0)
        .filter(|s| !s.is_empty());

    (clean, shortcut, mnemonic)
}

/// Strips Win32 `&` mnemonic markers (`&&` -> `&`) and splits optional `\tShortcut` text.
pub fn clean_menu_label(raw: &str) -> (String, Option<String>) {
    let (label, shortcut, _) = parse_menu_label(raw);
    (label, shortcut)
}

/// Drops leading, trailing, and consecutive separators (recursively inside submenus).
pub fn tidy_entries(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                if !out.is_empty() && !matches!(out.last(), Some(MenuEntry::Separator)) {
                    out.push(MenuEntry::Separator);
                }
            }
            header @ MenuEntry::Header { .. } => out.push(header),
            MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            } => {
                out.push(MenuEntry::Submenu {
                    label,
                    disabled,
                    children: tidy_entries(children),
                    icon,
                    mnemonic,
                });
            }
            item @ MenuEntry::Item { .. } => out.push(item),
        }
    }
    while matches!(out.last(), Some(MenuEntry::Separator)) {
        out.pop();
    }
    out
}

/// Encodes bottom-up 32-bit BGRA pixels (handling Win32 `PARGB32` premultiplied alpha and legacy
/// all-zero-alpha bitmaps) into a minimal 1-image `.ico` buffer.
pub fn encode_bgra_as_ico(width: u32, height: u32, bgra: &mut [u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > 256 || height > 256 {
        return None;
    }
    if bgra.len() != (width * height * 4) as usize {
        return None;
    }

    let mut any_alpha = false;
    let mut any_rgb = false;
    for px in bgra.chunks_exact(4) {
        if px[3] != 0 {
            any_alpha = true;
        }
        if px[0] != 0 || px[1] != 0 || px[2] != 0 {
            any_rgb = true;
        }
    }
    if !any_alpha && !any_rgb {
        return None;
    }

    if !any_alpha {
        // Legacy 24/32-bit opaque GDI bitmap without alpha channel.
        for px in bgra.chunks_exact_mut(4) {
            px[3] = 255;
        }
    } else {
        // Win32 menu bitmaps (Vista+) are typically premultiplied PARGB32; un-premultiply for
        // straight-alpha decoding when all channels fit within their pixel's alpha.
        let looks_premultiplied = bgra
            .chunks_exact(4)
            .all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        if looks_premultiplied {
            for px in bgra.chunks_exact_mut(4) {
                let a = u32::from(px[3]);
                if a > 0 && a < 255 {
                    px[0] = ((u32::from(px[0]) * 255 + a / 2) / a).min(255) as u8;
                    px[1] = ((u32::from(px[1]) * 255 + a / 2) / a).min(255) as u8;
                    px[2] = ((u32::from(px[2]) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }

    let and_stride = (width as usize).div_ceil(32) * 4;
    let and_size = and_stride * height as usize;
    let image_size = 40 + bgra.len() + and_size;

    let mut out = Vec::with_capacity(22 + image_size);
    // ICONDIR (6 bytes): reserved=0, type=1 (ICO), count=1
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    // ICONDIRENTRY (16 bytes)
    out.push(if width == 256 { 0 } else { width as u8 });
    out.push(if height == 256 { 0 } else { height as u8 });
    out.push(0); // color count
    out.push(0); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bit count
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes()); // image offset

    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&((height * 2) as i32).to_le_bytes()); // XOR + AND height
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bit count
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&((bgra.len() + and_size) as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // ppm + colors

    out.extend_from_slice(bgra);
    out.resize(out.len() + and_size, 0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_mnemonics_and_shortcuts() {
        assert_eq!(
            clean_menu_label("&Copy\tCtrl+C"),
            ("Copy".into(), Some("Ctrl+C".into()))
        );
        assert_eq!(
            clean_menu_label("Open && &Edit"),
            ("Open & Edit".into(), None)
        );
        assert_eq!(clean_menu_label("  &Delete  "), ("Delete".into(), None));
        assert_eq!(
            parse_menu_label("Term&inal\tCtrl+I"),
            ("Terminal".into(), Some("Ctrl+I".into()), Some('i'))
        );
        assert_eq!(
            parse_menu_label("Open && &Edit"),
            ("Open & Edit".into(), None, Some('e'))
        );
        assert_eq!(
            parse_menu_label("LRM\t&Left-to-right mark"),
            ("LRM".into(), Some("Left-to-right mark".into()), None)
        );
        assert_eq!(
            parse_menu_label("ZWJ\tZero width &joiner"),
            ("ZWJ".into(), Some("Zero width joiner".into()), None)
        );
    }

    #[test]
    fn tidies_duplicate_and_edge_separators() {
        let raw = vec![
            MenuEntry::Separator,
            MenuEntry::Item {
                id: 1,
                label: "Open".into(),
                shortcut: None,
                disabled: false,
                checked: false,
                radio: false,
                icon: None,
                mnemonic: Some('o'),
            },
            MenuEntry::Separator,
            MenuEntry::Separator,
            MenuEntry::Item {
                id: 2,
                label: "Copy".into(),
                shortcut: Some("Ctrl+C".into()),
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("copy".into())),
                mnemonic: Some('c'),
            },
            MenuEntry::Separator,
        ];
        let clean = tidy_entries(raw);
        assert_eq!(clean.len(), 3);
        assert!(matches!(clean[1], MenuEntry::Separator));
    }

    #[test]
    fn roundtrips_ipc_payload() {
        let req = MenuRequest {
            x: 320,
            y: 480,
            top_actions: vec![TopAction {
                id: 3,
                label: "Cut".into(),
                disabled: false,
                icon: Some(MenuIcon::Named("scissors".into())),
                mnemonic: Some('t'),
            }],
            items: vec![MenuEntry::Item {
                id: 42,
                label: "Properties".into(),
                shortcut: Some("Alt+Enter".into()),
                disabled: false,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("sliders-horizontal".into())),
                mnemonic: Some('r'),
            }],
            is_shell_menu: true,
            tpm_align: TPM_ALIGN_RIGHT | TPM_ALIGN_BOTTOM,
            preserve_focus: true,
            owner_hwnd: 0x1234,
        };
        let json = serde_json::to_vec(&req).unwrap();
        let back: MenuRequest = serde_json::from_slice(&json).unwrap();
        assert_eq!(req, back);

        let pre = PipeMessage::PreShow {
            seq: 7,
            x: 320,
            y: 480,
        };
        let pre_json = serde_json::to_vec(&pre).unwrap();
        assert_eq!(serde_json::from_slice::<PipeMessage>(&pre_json).unwrap(), pre);

        let show = PipeMessage::ShowMenu {
            seq: 7,
            request: req,
        };
        let show_json = serde_json::to_vec(&show).unwrap();
        assert_eq!(
            serde_json::from_slice::<PipeMessage>(&show_json).unwrap(),
            show
        );
    }
}
