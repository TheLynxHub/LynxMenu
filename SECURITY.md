# Security Policy

LynxMenu loads a lightweight hook DLL (`lynxmenu_hook.dll`) inside `explorer.exe`, registers per-user COM entries under `HKCU`, and communicates over a local Named Pipe (`\\.\pipe\LynxMenu`). Security reports affecting these boundaries are taken seriously.

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.1.x` (latest release / `main`) | Yes |

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues, pull requests, or Discord channels.**

Instead, report vulnerabilities privately through one of the following:

1. **GitHub Private Vulnerability Reporting** — Use the **Security → Report a vulnerability** tab on [TheLynxHub/LynxMenu](https://github.com/TheLynxHub/LynxMenu/security) (once enabled on the public repository).
2. **Maintainer DM** — Reach out privately to a maintainer of [TheLynxHub](https://github.com/TheLynxHub) via the [Discord server](https://discord.gg/e8rBzhtcnK) to establish a private reporting channel.

## What to Include

- Affected LynxMenu version or commit hash
- Windows 11 version and build (`winver`)
- Steps to reproduce or a minimal proof of concept
- Potential impact (e.g., Explorer crash, local privilege/IPC abuse, registry tampering)

We will acknowledge receipt as soon as possible and coordinate a fix before public disclosure.
