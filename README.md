<div align="center">

<br/>

<img height="112" alt="LynxMenu Logo" src="assets/icons/lynxmenu.svg">

# LynxMenu

**Fast, native Windows 11 context menu replacement built with Rust, GPUI, and a crash-safe Explorer hook.**

<p align="center">
  <a href="https://github.com/TheLynxHub/LynxMenu/releases"><img src="readme/badge-windows-11.svg" alt="Windows 11 x64" height="22"></a>
  &nbsp;
  <a href="https://github.com/TheLynxHub/LynxMenu/releases/latest"><img src="readme/badge-releases.svg" alt="Latest Release" height="22"></a>
  &nbsp;
  <a href="https://github.com/TheLynxHub/LynxMenu/releases"><img src="readme/badge-updated.svg" alt="Updated" height="22"></a>
  &nbsp;
  <a href="https://github.com/TheLynxHub/LynxMenu/releases"><img src="readme/badge-downloads.svg" alt="Downloads" height="22"></a>
  &nbsp;
  <a href="./LICENSE"><img src="readme/badge-license.svg" alt="License AGPL-3.0" height="22"></a>
</p>

<p align="center">
  <a href="https://discord.gg/e8rBzhtcnK"><img src="readme/button-discord.svg" alt="Discord Community" height="30"></a>
</p>

<p align="center">
  <b>English</b> ·
  <a href="readme/README.fa.md">فارسی</a> ·
  <a href="readme/README.ar.md">العربية</a> ·
  <a href="readme/README.zh-CN.md">简体中文</a> ·
  <a href="readme/README.zh-TW.md">繁體中文</a> ·
  <a href="readme/README.es.md">Español</a> ·
  <a href="readme/README.fr.md">Français</a> ·
  <a href="readme/README.de.md">Deutsch</a> ·
  <a href="readme/README.ja.md">日本語</a> ·
  <a href="readme/README.ko.md">한국어</a> ·
  <a href="readme/README.pt.md">Português</a> ·
  <a href="readme/README.ru.md">Русский</a> ·
  <a href="readme/README.tr.md">Türkçe</a>
</p>

<br/>

<img src="readme/lynxmenu_screenshot.png" alt="LynxMenu Context Menu and Submenu" width="100%">

</div>

Windows 11 splits right-click actions across a slow XAML flyout and a legacy "Show more options" menu, with no way to reorder items, change themes, or isolate misbehaving shell extensions. LynxMenu replaces it with a GPU-accelerated Rust + GPUI popup that keeps your full shell actions, adds live drag-and-drop editing, optional power-user menu tools, and 8 visual themes, and falls back cleanly to Windows whenever you want.

**Jump to:** [Performance Benchmarks](#performance-benchmarks) · [Context Menu & Shell Integration](#context-menu-and-shell-integration) · [Themes, Icons & Motion](#themes-icons-and-motion) · [Live Edit Mode](#live-edit-mode) · [Extra Features](#extra-features) · [Workspace & Localization](#workspace-and-localization) · [Installation](#installation) · [Development](#development-and-architecture)

---

## Performance Benchmarks

LynxMenu is built for instant right-clicks with minimal memory overhead inside Explorer. In release benchmarks against Windows 11's classic `IContextMenu` engine (with submenus initialized), it opens **2.2× to 9.4× faster** on the first right-click and shows core actions **4.1× to 24.3× faster** while keeping the in-process hook DLL at **0.27 MB**.

<img src="readme/lynxmenu_benchmark.gif" alt="LynxMenu vs Windows 11 Performance Benchmark" width="100%">

> **Test setup:** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15.9 GB RAM · fresh `--release` build (`commit 2beb2e3`). Compared against Windows' public `IContextMenu` engine (not the private Windows 11 XAML flyout). LynxMenu's own hot-path code adds **0.6–1.0 ms** per click; slow placeholder submenus (`WinRAR`, native `New`, `New+`, `Give access to`) load lazily on hover while cached `New ›` and `Send To` items appear immediately.

---

## Context Menu and Shell Integration

LynxMenu pairs a tiny, crash-proof hook DLL inside `explorer.exe` with a persistent GPUI desktop process over Named Pipe IPC (`\\.\pipe\LynxMenu`), keeping heavy UI and shell work completely out of Explorer.

### System-Wide Coverage & Safe Fallback

- **Every Explorer surface:** Intercepts right-clicks on files, folders, folder backgrounds, the Desktop, drives, Recycle Bin and special folders, standard Open/Save file dialogs (`DefView`), and window system menus.
- **Explorer tabs, address bar & text boxes:** Replaces right-click menus on File Explorer tabs, the address bar, and inline rename, address, and search boxes without stealing focus (each on by default and toggleable in Settings).
- **Taskbar & `Win+X` menus:** Optional themed replacements for Windows 11 taskbar right-click and `Win+X` quick-link menus across bottom, top, left, right, and multi-monitor taskbars.
- **Notification Center menus:** Optional replacement for right-click menus on notifications, app headers, and empty space (off by default in Settings; opens beside the panel edge due to Windows 11 window-layer limits).
- **Instant bypass, exclusions & clean exit:** Hold `Ctrl` while right-clicking at any time to open the modern Windows 11 menu immediately, configure per-folder and per-process exclusion rules, or exit LynxMenu to restore the default Windows 11 menu automatically.
- **Zero-crash & local-only design:** Every FFI entrypoint in `lynxmenu_hook.dll` is wrapped in `catch_unwind` and automatically hands control back to Windows on any error, timeout, or disabled state, while the Named Pipe IPC is restricted to the current Windows user.

### Isolated Shell Host & Adaptive Performance

- **Out-of-process shell host:** Classic COM shell extensions, `ExplorerCommand` handlers, and registry verbs are queried in a dedicated helper process (with a pre-warmed spare worker) so a broken third-party extension can never hang File Explorer.
- **Disk-backed instant cache & fast-click queuing:** Persists menu snapshots to disk so third-party items appear immediately on the first right-click after launching LynxMenu, and queues clicks made while background extensions finish loading.
- **Direct `New` and `Send To` menus:** Scans installed file templates and `Send To` / removable-drive targets directly with background caching, avoiding slow shell enumeration delays.
- **Shell extension timing & blocking:** Profiles per-extension load times under **Settings → Integration**, letting you spot and disable slow right-click add-ons in one click. Blocked extension CLSIDs are skipped before COM loads to cut delays and memory use.
- **Adaptive learning & cross-language matching:** Automatically warms recently used file kinds, switches slow submenus to lazy on-hover loading, prunes empty submenus and leftover dividers, and identifies built-in Windows actions via MUI resource IDs so icons and saved layouts keep working across display language switches.
- **Keyboard-first navigation:** Supports full arrow navigation, nested submenus, type-ahead selection, and configurable mnemonic hotkey hints (`Off`, `Underline`, `Accent`, or `Keycaps`).

---

## Themes, Icons, and Motion

Customize both the right-click popup and the Settings window with real-time previews, independent opacity sliders, and Windows accent color adaptation (or a custom RGB tint).

<img src="readme/lynxmenu_themes.png" alt="LynxMenu Themes Showcase" width="100%">

<img src="readme/lynxmenu_appearance.png" alt="LynxMenu Appearance Settings" width="100%">

### 8 Built-in Menu Themes

| Theme                   | Surface & Rendering Style                                                        |
| ----------------------- | -------------------------------------------------------------------------------- |
| **Windows 11**          | Native DWM Acrylic translucent surface matched to Windows 11 Fluent styling      |
| **Lynx**                | Native DWM Acrylic with Lynx brand accents and higher HeroUI-inspired contrast   |
| **Liquid Glass**        | Custom optical glass refraction & 6-level mip blur renderer over live backdrop   |
| **Spatial UI**          | Deep translucent glass panels with wide drop shadows                             |
| **Material 3 Expressive** | Tonal Material surface hierarchy with adaptive accent tinting                  |
| **Bento Grid**          | Structured high-contrast card surfaces with clean modular separation             |
| **Minimalist**          | Plain translucent surface with thin borders                                      |
| **Terminal Mono**       | Square corners built for monospace fonts and developer setups                    |

### Icon Packs, Typography & Animations

- **4 built-in icon packs:** Choose between Windows Fluent, Solar, Lucide, and Pixelarticons.
- **Solar duotone customization:** Pick `Bold`, `Bold Duotone`, `Linear`, or `Line Duotone` variants and tint the secondary layer with `Current Color`, `Accent`, `Windows Blue`, or a custom RGB color via the built-in color picker.
- **ClearType on translucent glass:** Includes patched DirectWrite and Direct3D 11 GPUI crates for 3x ClearType-filtered glyph rasterization and smooth GPU alpha scroll-edge fades over Acrylic and glass backgrounds.
- **Flexible typography & density:** Switch between language-aware defaults, Windows System UI (`Segoe UI Variable`), any installed system font, or a custom `.ttf` / `.otf` / `.ttc` font file, paired with `Standard` or `Compact` density.
- **Configurable motion:** Choose `None`, `Windows`, `Fade`, `Slide`, or `Staggered` open animations at `Snappy`, `Smooth`, or `Relaxed` speeds.

---

## Live Edit Mode

Organize your context menu directly inside any open right-click popup, without a separate config editor or manual registry editing.

<img src="readme/lynxmenu_live_edit.png" alt="LynxMenu File Context Menu and Live Edit Mode" width="100%">

- **Press-and-hold quick reorder:** Hold any menu item to drag, reorder, or drop it into submenus without entering Edit mode.
- **Flexible trigger:** Expose the Edit button as a compact corner pill while holding `Ctrl` (default), as an always-visible footer row, via `Ctrl+E` hotkey only, or disable it completely.
- **Drag-and-drop & context-scoped layouts:** Reorder items inside the root menu or any submenu, move actions between submenus and the top level, and keep root ordering scoped per context (files, folders, drives, Desktop, and more).
- **Inline renaming, custom submenus & hiding:** Rename any item or custom submenu inline (with a per-item reset button to restore its default label), create nested submenus to group infrequent tools, hide any menu item or top quick-action button, and reset layout customizations at any time.
- **Profile storage:** Customizations are saved atomically into named profiles inside `config.json`.

---

## Extra Features

Enable optional power-user tools that are not in the default Windows 11 menu under **Settings → Extra features**. Every tool is off by default so your menu stays clean unless you opt in.

<img src="readme/lynxmenu_extra_features.png" alt="LynxMenu Extra Features: Copy path and Go to Submenus" width="100%">

- **Enhanced Copy path:** Keep one-click copying (with configurable Quoted, Unquoted, or Forward slashes default) and add a submenu for quoted/unquoted paths, forward slashes, File URI, parent folder, file or folder name, name without extension, extension, shortcut targets, plus optional developer formats (WSL path, escaped backslashes, and `cd` command).
- **View menu toggles:** Toggle Hidden items, File name extensions, Protected system files, and Item check boxes directly from the folder (and optionally Desktop) `View` submenu.
- **Quick selection helpers:** Add `Select all` on folder and Desktop backgrounds, plus `Select all`, `Invert selection`, `Select none`, and `Select matching` (in a `Select` submenu or listed directly) when right-clicking items.
- **File Attributes & timestamps:** Toggle `Hidden`, `System`, `Read-only`, and `Archive` across one or multiple selected items, optionally display and click-to-copy `Created`, `Modified`, and `Accessed` dates and file sizes, and add `Set modified to now`.
- **Quick file & folder utilities:** Batch `Change extension` prompt with collision protection, extra `New` templates (dated folder plus blank `.txt`, `.json`, `.xml`, and `.html` files), `Folder Options` and `Customize this folder` on folder backgrounds, and optional elevated `Take ownership` and `Register` / `Unregister DLL` (`.dll`, `.ocx`).
- **Go to quick-jump submenu:** Jump directly to common folders (`User`, `Downloads`, `Desktop`, `Documents`, `AppData`, `LocalAppData`, `Temp`, `Startup`, `Programs`, `Applications`), Windows Settings pages, and system tools (`Recycle Bin`, `Control Panel`, `Services`, `Registry Editor`, `Device Manager`) from folder backgrounds, Desktop, or the taskbar, with an option to open folders in the active Explorer tab (`Shift`+click to toggle).
- **Taskbar power actions:** Right-click empty taskbar space to arrange open windows (`Cascade`, `Stacked`, `Side by side`, `Minimize all`, `Undo minimize all`, `Show desktop`, grouped or inline), run `Restart Explorer` (`Shift`+right-click or always visible), and optionally open a `Power` submenu (`Lock screen`, `Sleep`, `End unresponsive apps`).

---

## Workspace and Localization

<img src="readme/lynxmenu_diagnostics.png" alt="LynxMenu Shell Extensions Timing Profiler and Cache Controls" width="100%">

| Area                           | Capabilities                                                                                                                                                                                                            |
| ------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Languages & RTL**            | 13 built-in languages: English, Persian (فارسی), Arabic (العربية), Chinese Simplified, Chinese Traditional, Spanish, French, German, Japanese, Korean, Portuguese, Russian, and Turkish, with auto-detection and full RTL layout. |
| **Hook Registration**          | Supports per-user (`HKCU`, no Administrator elevation required) and all-users (`HKLM`, via installer) hook registration. Toggle Enable/Disable, Install/Uninstall, or restart Explorer from Settings or the system tray. |
| **Portability & Window State** | Stores settings in `%APPDATA%\LynxMenu\config.json` for installed copies, or runs portably next to `lynx-menu.exe` when launched outside the install folder or with a local `config.json`. Enforces a single instance and remembers Settings window size. |
| **Diagnostics & Cache**        | Inspect hook status, profile and disable slow shell extensions in the timing table, clear individual or all caches (snapshots, learned timings, icons, warm file types, system lists) in **Settings → Integration**, and toggle a capped 5 MB debug log (`%TEMP%\lynxmenu_hook.log`). |
| **Tray & Startup**             | Optional launch at Windows startup, start minimized to tray, and close to tray. |

---

## Installation

Requires **Windows 11 (`x64`)**. Download the latest release from [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest):

- **Installer (Recommended, `LynxMenu-<version>-Setup.exe`):** Self-extracting setup wizard with embedded `lynxmenu_hook.dll`, per-user or all-users installation, optional startup and hook registration, and a standard Windows Apps & Features uninstaller.
- **Portable (`LynxMenu-<version>-Portable.zip`):** Standalone archive (`lynx-menu.exe` and `lynxmenu_hook.dll`). Extract to any writable folder, run `lynx-menu.exe`, and enable the hook in **Settings → Integration**. Settings are saved automatically next to the executable.

### Security, SmartScreen & Privacy

Release binaries are currently unsigned and `lynxmenu_hook.dll` hooks `explorer.exe`, so Windows SmartScreen or antivirus heuristics may show a warning on first run. Every release is built publicly via GitHub Actions with `.sha256` checksums attached, or you can build locally from source with `cargo build --release --workspace`. LynxMenu collects no telemetry. Its only outbound network request is the optional GitHub Releases update check (`api.github.com`), which can be turned off in **Settings → Integration**.

> [!TIP]
> Hold `Ctrl` while right-clicking to open the original Windows 11 menu for a single click. LynxMenu skips interception for that click and lets Windows show its default menu.

---

## Development and Architecture

LynxMenu is written in Rust (2024 edition) using GPUI (`gpui-kit`), a custom HeroUI v3 component layer, patched Windows DirectWrite / D3D11 rendering crates, Win32 COM / IAT hooking, and Named Pipe IPC.

| Path                                             | Ownership                                                                                                                         |
| ------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------- |
| [`src/`](./src)                                  | Persistent GPUI app (`lynx-menu.exe`): Settings UI (`src/heroui/`), popup menu, live edit mode, optical glass, isolated shell host, taskbar menus, tray, i18n, and built-in installer |
| [`crates/hook/`](./crates/hook)                  | Minimal COM-loaded DLL (`lynxmenu_hook.dll`) inside `explorer.exe`: IAT patches for `NtUserTrackPopupMenuEx`, `IUnknown_QueryService`, and `CoCreateInstance` with crash-safe fallback |
| [`crates/protocol/`](./crates/protocol)          | Shared IPC protocol structs, label/separator cleanup helpers, and `HKCU` registry/CLSID constants                                 |
| [`vendor/`](./vendor/README.md)                  | Patched `gpui_platform_windows` and `gpui_renderer_d3d11` crates for 3x ClearType glyph rendering on Acrylic/glass and GPU scroll-edge fades |
| [`scripts/`](./scripts/package-installer.ps1)    | Packaging script that builds release binaries and packages `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip`, and `.sha256` checksums |

### Quick Start

Requires [Rust](https://rustup.rs/) (stable toolchain, MSVC target) and the Visual Studio C++ Build Tools / Windows 11 SDK.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Useful commands:

- `cargo test --workspace` runs unit tests across the app, protocol, and hook crates.
- `cargo build --release --workspace` compiles optimized release binaries for both `lynx-menu.exe` and `lynxmenu_hook.dll`.
- `.\scripts\package-installer.ps1` builds release binaries and packages `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip`, and their `.sha256` checksums.

> [!NOTE]
> While the hook is active, `explorer.exe` holds an open handle on `lynxmenu_hook.dll`. Disable or uninstall the hook from LynxMenu (or rename the old DLL before rebuilding) when iterating on `crates/hook`.

---

## Contributing and License

Pull requests, theme ideas, translations, and bug reports are welcome:

- **Core & Hook:** Shell compatibility improvements, performance tuning, and Windows 11 Explorer edge cases.
- **Themes, UI & Icons:** New menu themes, HeroUI component polish, and icon coverage.
- **Translations:** Improvements or new languages in [`src/i18n.rs`](./src/i18n.rs) (including full RTL support).
- **Issues:** Bug reports, feature requests, and translation fixes via [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose).

Read [CONTRIBUTING.md](./CONTRIBUTING.md) to get started, follow our [Code of Conduct](./CODE_OF_CONDUCT.md), and see [SECURITY.md](./SECURITY.md) for reporting security vulnerabilities privately.

License: [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](./LICENSE).

### Contributors

Thanks to everyone who has helped build and translate LynxMenu:

<a href="https://github.com/TheLynxHub/LynxMenu/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=TheLynxHub/LynxMenu" alt="LynxMenu contributors" />
</a>

### Third-Party Licenses & Credits

- **Vendored GPUI Windows crates** (`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`): upstream [zed-industries/gpui](https://github.com/zed-industries/gpui), licensed under [Apache-2.0](./vendor/gpui_platform_windows/LICENSE-APACHE).
- **Solar Icons** (`assets/icons/packs/solar/`): created by 480 Design, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **Pixelarticons** (`assets/icons/packs/pixelarticons/`): created by Gerrit Halfmann ([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)), licensed under the MIT License.
- **Lucide Icons** (bundled via `gpui-kit`): licensed under the [ISC License](https://lucide.dev/license).
- **Windows Fluent Icons**: loaded at runtime from the local Windows 11 installation (`FileExplorerExtensions`) and not redistributed in this repository.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
