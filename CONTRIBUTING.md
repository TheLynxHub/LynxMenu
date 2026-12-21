# Contributing to LynxMenu

Thanks for helping improve LynxMenu! Pull requests, bug reports, theme ideas, translations, and documentation updates are all welcome.

## Where Help Is Welcome

- **Core & Hook (`src/`, `crates/hook/`, `crates/protocol/`):** Windows 11 Explorer compatibility, shell extension edge cases, performance tuning, and crash-safety.
- **Themes, UI & Icons (`src/heroui/`, `src/ui.rs`, `src/ui_tweaks.rs`, `assets/icons/`):** Menu themes, HeroUI component polish, icon coverage, and motion refinements.
- **Translations (`src/i18n.rs`):** Fixes and new languages, including full RTL layout support.
- **Docs & Issues:** Clear bug reports, reproduction steps, and setup improvements.

For quick questions or ideas before opening a PR, join our [Discord community](https://discord.gg/e8rBzhtcnK).

## Prerequisites

- **Windows 11 (`x64`)**
- [Rust](https://rustup.rs/) stable toolchain (`x86_64-pc-windows-msvc`)
- Visual Studio C++ Build Tools with the Windows 11 SDK

## Local Development

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Useful commands:

| Command | Purpose |
| --- | --- |
| `cargo test --workspace` | Run unit tests across the app, hook, protocol, and badges crates |
| `cargo build --release --workspace` | Build optimized `lynx-menu.exe` and `lynxmenu_hook.dll` |
| `.\scripts\package-installer.ps1` | Build release binaries and package `dist\LynxMenu-<version>-Setup.exe` and `dist\LynxMenu-<version>-Portable.zip` |

> **Tip — locked hook DLL:** While the hook is active, `explorer.exe` keeps `lynxmenu_hook.dll` loaded and locked. Disable or uninstall the hook from **Settings → Integration** (or rename the old DLL) before rebuilding `crates/hook`.

## Project Layout

| Path | Ownership |
| --- | --- |
| `src/` | Persistent GPUI app (`lynx-menu.exe`): Settings UI (`src/heroui/`), popup menu, live edit mode, shell host, taskbar menus, tray, i18n, and built-in installer |
| `crates/hook/` | Minimal COM-loaded DLL (`lynxmenu_hook.dll`) injected into `explorer.exe` |
| `crates/protocol/` | Shared IPC structs, label/separator helpers, and `HKCU` registry/CLSID constants |
| `crates/badges/` | SVG badge generator used by `.github/workflows/update-badges.yml` |
| `vendor/` | Patched `gpui_platform_windows` and `gpui_renderer_d3d11` crates (Apache-2.0) |
| `scripts/` | Installer packaging script (`package-installer.ps1`) |

## Engineering Guidelines

Because LynxMenu replaces a core Windows interaction and loads a DLL inside `explorer.exe`, keep these guardrails in mind:

1. **Keep `crates/hook/` tiny and crash-proof.** Never add GPUI or heavy UI code to the hook crate. Wrap FFI entrypoints in `std::panic::catch_unwind` and always fall back cleanly to the native Windows menu on errors, timeouts, disabled state, or when `Ctrl` is held.
2. **Protect right-click speed and memory.** Avoid blocking calls, unnecessary disk I/O, redundant COM calls, or persistent allocations on the hot path. Keep third-party COM extensions isolated in the shell host.
3. **Localize all user-facing text.** When adding or changing UI copy, update every language in `src/i18n.rs` (including RTL languages such as Persian and Arabic).
4. **Reuse theme tokens and `src/ui_tweaks.rs`.** Avoid raw hex/RGB colors or scattered magic constants in UI code. Use semantic tokens in `src/heroui/` / `cx.theme()` and keep shared visual tweaks in `src/ui_tweaks.rs`.
5. **Respect `vendor/` licensing and scope.** The patched GPUI Windows crates in `vendor/` retain their upstream `Apache-2.0` license. Document any new local patch in `vendor/README.md`.

## Commit & Pull Request Conventions

Use [Conventional Commits](https://www.conventionalcommits.org/) matching this repository's history (lowercase summary after the colon):

- `feat(ui): add ...`
- `fix(hook): handle ...`
- `perf(menu): defer ...`
- `feat(i18n): update ...`
- `docs(readme): clarify ...`
- `chore(deps): bump ...`

Before opening a pull request:

1. Create a branch off `main` and keep changes focused on one problem or feature.
2. Add or update unit tests for non-trivial logic and run `cargo test --workspace`.
3. For **UI/theme changes**, verify both **Light** and **Dark** modes (and RTL when changing layout or strings).
4. For **performance changes**, share before/after measurements from a fresh `--release` build.
5. Fill out the PR template and link any related issue (e.g., `Closes #12`).

## Reporting Bugs & Security Issues

- Use the [Bug Report](https://github.com/TheLynxHub/LynxMenu/issues/new?template=bug_report.yml), [Feature Request](https://github.com/TheLynxHub/LynxMenu/issues/new?template=feature_request.yml), or [Translation](https://github.com/TheLynxHub/LynxMenu/issues/new?template=translation.yml) forms.
- For security vulnerabilities, **do not open a public issue**. Follow [SECURITY.md](./SECURITY.md) instead.

## License

By contributing to LynxMenu, you agree that your contributions will be licensed under the [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](./LICENSE) (except changes to `vendor/`, which remain under `Apache-2.0`).
