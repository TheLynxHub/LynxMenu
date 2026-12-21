<div align="center">

<br/>

<img height="112" alt="LynxMenu Logo" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Schneller, nativer Ersatz für das Windows-11-Kontextmenü, entwickelt mit Rust, GPUI und einem absturzsicheren Explorer-Hook.**

<p align="center">
  <a href="https://github.com/TheLynxHub/LynxMenu/releases"><img src="./badge-windows-11.svg" alt="Windows 11 x64" height="22"></a>
  &nbsp;
  <a href="https://github.com/TheLynxHub/LynxMenu/releases/latest"><img src="./badge-releases.svg" alt="Releases V0.1.0" height="22"></a>
  &nbsp;
  <a href="https://github.com/TheLynxHub/LynxMenu/releases"><img src="./badge-updated.svg" alt="Updated" height="22"></a>
  &nbsp;
  <a href="https://github.com/TheLynxHub/LynxMenu/releases"><img src="./badge-downloads.svg" alt="Downloads" height="22"></a>
  &nbsp;
  <a href="../LICENSE"><img src="./badge-license.svg" alt="License AGPL-3.0" height="22"></a>
</p>

<p align="center">
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Discord-Community" height="30"></a>
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <b>Deutsch</b> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="LynxMenu Kontextmenü und Untermenü" width="100%">

</div>

Windows 11 teilt Rechtsklick-Aktionen auf ein träges XAML-Flyout und das alte Menü „Weitere Optionen anzeigen“ auf, ohne Möglichkeit, Einträge neu anzuordnen, Designs zu wechseln oder fehlerhafte Shell-Erweiterungen zu isolieren. LynxMenu ersetzt es durch ein GPU-beschleunigtes Rust-+GPUI-Popup, das alle Shell-Aktionen beibehält, Live-Bearbeitung per Drag-and-Drop und 8 visuelle Themes hinzufügt und jederzeit sauber auf das Windows-Menü zurückfällt.

**Springe zu:** [Leistungsbenchmarks](#leistungsbenchmarks) · [Kontextmenü und Shell-Integration](#kontextmenü-und-shell-integration) · [Themes, Symbole und Animationen](#themes-symbole-und-animationen) · [Live-Bearbeitungsmodus](#live-bearbeitungsmodus) · [Arbeitsbereich und Lokalisierung](#arbeitsbereich-und-lokalisierung) · [Installation](#installation) · [Entwicklung und Architektur](#entwicklung-und-architektur)

---

## Leistungsbenchmarks

LynxMenu ist auf sofortige Rechtsklicks bei minimalem Speicherbedarf im Explorer ausgelegt. In Release-Benchmarks gegen die klassische `IContextMenu`-Engine von Windows 11 (mit initialisierten Untermenüs) öffnet es beim ersten Rechtsklick **2,2× bis 9,4× schneller** und zeigt Kernaktionen **4,1× bis 24,3× schneller**, während die In-Process-Hook-DLL bei nur **0,27 MB** bleibt.

<img src="./lynxmenu_benchmark.gif" alt="LynxMenu vs. Windows 11 Leistungsbenchmark" width="100%">

> **Testsystem:** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15,9 GB RAM · frischer `--release`-Build (`commit 2beb2e3`). Verglichen mit der öffentlichen `IContextMenu`-Engine von Windows (nicht dem privaten Windows-11-XAML-Flyout). Der Hot-Path von LynxMenu selbst benötigt nur **0,6–1,0 ms** pro Klick; langsame Platzhalter-Untermenüs (`WinRAR`, natives `Neu`, `New+`, `Zugriff gewähren auf`) laden erst beim Überfahren mit der Maus, während zwischengespeicherte `Neu ›`- und `Senden an`-Einträge sofort erscheinen.

---

## Kontextmenü und Shell-Integration

LynxMenu kombiniert eine winzige, absturzsichere Hook-DLL in `explorer.exe` mit einem persistenten GPUI-Desktopprozess über Named Pipe IPC (`\\.\pipe\LynxMenu`), sodass rechenintensive UI- und Shell-Aufgaben vollständig außerhalb des Explorers ablaufen.

### Systemweite Abdeckung und sicherer Fallback

- **Alle Explorer-Bereiche:** Fängt Rechtsklicks auf Dateien, Ordner, Ordnerhintergründe, Desktop, Laufwerke, Standard-Öffnen/Speichern-Dialoge (`DefView`) und Fenstersystemmenüs ab.
- **Taskleiste & `Win+X`-Menü:** Optionale thematisierte Alternativen für das Taskleisten-Kontextmenü und das `Win+X`-Schnellzugriffsmenü von Windows 11.
- **Sofortige Umgehung & Ausschlüsse:** Halte beim Rechtsklick `Ctrl` gedrückt, um sofort das originale Windows-Menü zu öffnen, oder lege Ausschlussregeln pro Ordner und Prozess fest, damit bestimmte Orte oder Apps immer das native Menü nutzen.
- **Absturzsicheres Design:** Jeder FFI-Einstiegspunkt in `lynxmenu_hook.dll` ist mit `catch_unwind` abgesichert und übergibt bei Fehlern, Timeouts oder deaktiviertem Zustand automatisch wieder an Windows.

### Isolierter Shell-Host und adaptive Leistung

- **Out-of-Process-Shell-Host:** Klassische COM-Shell-Erweiterungen, `ExplorerCommand`-Handler und Registry-Verben werden in einem separaten Hilfsprozess (mit vorgewärmtem Reserve-Worker) abgefragt, sodass eine fehlerhafte Drittanbieter-Erweiterung den Datei-Explorer niemals blockieren kann.
- **Direkte `Neu`- und `Senden an`-Menüs:** Liest installierte Dateivorlagen sowie `Senden an`- und Wechseldatenträgerziele direkt mit Hintergrund-Caching ein und vermeidet langsame Shell-Aufzählungen.
- **Adaptives Lernen:** Wärmt zuletzt verwendete Dateitypen automatisch vor, schaltet langsame Untermenüs auf Lazy-Loading beim Hovern um und merkt sich hängende Handler für dauerhaft schnelle Popups.
- **Tastaturorientierte Bedienung:** Volle Pfeiltasten-Navigation, verschachtelte Untermenüs, Direktauswahl durch Tippen sowie konfigurierbare Zugriffstasten-Hinweise (`Aus`, `Unterstrichen`, `Akzent` oder `Tastenkappen`).

---

## Themes, Symbole und Animationen

Passe sowohl das Rechtsklick-Popup als auch das Einstellungsfenster mit Echtzeit-Vorschau, separaten Deckkraft-Reglern und Windows-Akzentfarben-Anpassung (oder eigenem RGB-Farbton) an.

<img src="./lynxmenu_themes.png" alt="LynxMenu Theme-Übersicht" width="100%">

<img src="./lynxmenu_appearance.png" alt="LynxMenu Darstellungseinstellungen" width="100%">

### 8 integrierte Menü-Themes

| Theme | Oberfläche & Render-Stil |
| --- | --- |
| **Windows 11** | Native transluzente DWM-Acrylic-Oberfläche passend zum Windows-11-Fluent-Design |
| **Lynx** | Natives DWM Acrylic mit Lynx-Markenakzenten und höherem, von HeroUI inspiriertem Kontrast |
| **Liquid Glass** | Eigener Renderer für optische Glasbrechung und 6-stufigen Mip-Blur über dem Live-Hintergrund |
| **Spatial UI** | Tiefe transluzente Glasflächen mit breiten Schatten |
| **Material 3 Expressive** | Tonale Material-Oberflächenhierarchie mit adaptiver Akzenttönung |
| **Bento Grid** | Strukturierte kontrastreiche Kartenoberflächen mit klarer modularer Trennung |
| **Minimalistisch** | Schlichte transluzente Oberfläche mit dünnen Rahmen |
| **Terminal / Mono** | Eckige Kanten für Monospace-Schriften und Entwickler-Setups |

### Symbolpakete, Typografie und Animationen

- **4 integrierte Symbolpakete:** Wähle zwischen Windows Fluent, Solar, Lucide und Pixelarticons.
- **Solar-Duotone-Anpassung:** Wähle `Fett`, `Fett Duotone`, `Linear` oder `Linear Duotone` und färbe die zweite Ebene über die integrierte Farbauswahl in aktueller Farbe, Akzentfarbe, Windows-Blau oder einer eigenen RGB-Farbe ein.
- **ClearType auf transluzentem Glas:** Enthält gepatchte DirectWrite- und Direct3D-11-GPUI-Crates für 3×-ClearType-gefilterte Glyphen und weiche GPU-Alpha-Scrollkanten über Acrylic und Glas.
- **Flexible Schriftarten & Dichte:** Wechsle zwischen sprachabhängigen Standards, Windows-Systemschrift (`Segoe UI Variable`), beliebigen installierten Schriftarten oder einer eigenen `.ttf`- / `.otf`- / `.ttc`-Datei mit Dichte `Standard` oder `Kompakt`.
- **Konfigurierbare Animationen:** Wähle `Keine`, `Windows`, `Einblenden`, `Gleiten` oder `Gestaffelt` in den Geschwindigkeiten `Zackig`, `Sanft` oder `Entspannt`.

---

## Live-Bearbeitungsmodus

Ordne dein Kontextmenü direkt in jedem geöffneten Rechtsklick-Popup neu, ohne separaten Konfigurationseditor oder manuelle Registry-Eingriffe.

<img src="./lynxmenu_live_edit.png" alt="LynxMenu Datei-Kontextmenü und Live-Bearbeitungsmodus" width="100%">

- **Flexibler Auslöser:** Zeige die Schaltfläche „Bearbeiten“ als kompakte Pill-Taste in der Ecke beim Halten von `Ctrl` (Standard), als dauerhaft sichtbare Fußzeile, nur per `Ctrl+E`-Tastenkombination oder deaktiviere sie komplett.
- **Drag-and-Drop-Layout:** Sortiere Einträge im Hauptmenü oder in beliebigen Untermenüs neu und verschiebe Aktionen zwischen Untermenüs und der obersten Ebene.
- **Eigene Untermenüs & Ausblenden:** Erstelle eigene verschachtelte Untermenüs für selten genutzte Werkzeuge, blende Einträge oder Schnellaktions-Schaltflächen aus und setze Anpassungen jederzeit zurück.
- **Profilspeicherung:** Alle Anpassungen werden atomar in benannten Profilen in `config.json` gespeichert.

---

## Arbeitsbereich und Lokalisierung

| Bereich | Funktionen |
| --- | --- |
| **Sprachen & RTL** | 13 integrierte Sprachen: Englisch, Persisch (فارسی), Arabisch (العربية), Chinesisch (vereinfacht), Chinesisch (traditionell), Spanisch, Französisch, Deutsch, Japanisch, Koreanisch, Portugiesisch, Russisch und Türkisch, mit automatischer Erkennung und vollem RTL-Layout. |
| **Benutzerbezogene Hook-Steuerung** | Saubere Registrierung unter `HKCU` ohne Administratorrechte. Hook direkt aus den Einstellungen oder dem Infobereich aktivieren/deaktivieren, installieren/deinstallieren oder den Explorer neu starten. |
| **Portabilität & Konfiguration** | Speichert Einstellungen für installierte Versionen in `%APPDATA%\LynxMenu\config.json`, oder läuft automatisch portabel (`config.json` neben `lynx-menu.exe`), wenn außerhalb des Installationsordners gestartet oder eine lokale `config.json` vorhanden ist. |
| **Infobereich & Diagnose** | Optionaler Windows-Autostart, minimiert im Infobereich starten, in den Infobereich schließen sowie umschaltbare Hook-Debug-Logs unter `%TEMP%\lynxmenu_hook.log`. |

---

## Installation

Erfordert **Windows 11 (`x64`)**. Lade die neueste Version von [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest) herunter:

- **Installer (Empfohlen, `LynxMenu-<version>-Setup.exe`):** Selbstentpackender Installationsassistent mit eingebetteter `lynxmenu_hook.dll`, Benutzer- oder systemweiter Installation, optionalem Autostart und Hook-Registrierung sowie regulärem Eintrag unter Windows „Apps und Features“.
- **Portabel (`LynxMenu-<version>-Portable.zip`):** Eigenständiges Archiv (`lynx-menu.exe` und `lynxmenu_hook.dll`). In einen beschreibbaren Ordner entpacken, `lynx-menu.exe` starten und den Hook unter **Einstellungen → Integration** aktivieren. Einstellungen werden automatisch neben der Anwendung gespeichert.

### Sicherheit, SmartScreen und Datenschutz

Release-Binärdateien sind derzeit nicht digital signiert und `lynxmenu_hook.dll` klinkt sich in `explorer.exe` ein; daher können Windows SmartScreen oder Antiviren-Heuristiken beim ersten Start eine Warnung anzeigen. Jede Version wird öffentlich per GitHub Actions samt `.sha256`-Prüfsummen gebaut, oder du kompilierst selbst aus dem Quellcode via `cargo build --release --workspace`. LynxMenu erfasst keinerlei Telemetrie. Die einzige ausgehende Netzwerkanfrage ist die optionale Update-Prüfung über GitHub Releases (`api.github.com`), die unter **Einstellungen → Integration** deaktiviert werden kann.

> [!TIP]
> Halte beim Rechtsklick `Ctrl` gedrückt, um für diesen einen Klick das originale Windows-11-Menü zu öffnen. LynxMenu überspringt das Abfangen und zeigt das Standardmenü von Windows.

---

## Entwicklung und Architektur

LynxMenu ist in Rust (Edition 2024) geschrieben und nutzt GPUI (`gpui-kit`), eine eigene HeroUI-v3-Komponentenschicht, gepatchte Windows-DirectWrite-/D3D11-Crates, Win32-COM-/IAT-Hooking sowie Named Pipe IPC.

| Pfad | Zuständigkeit |
| --- | --- |
| [`src/`](../src) | Persistente GPUI-App (`lynx-menu.exe`): Einstellungs-UI (`src/heroui/`), Popup-Menü, Live-Bearbeitungsmodus, optisches Glas, isolierter Shell-Host, Taskleisten-Menüs, Tray, i18n und integrierter Installer |
| [`crates/hook/`](../crates/hook) | Minimale per COM geladene DLL (`lynxmenu_hook.dll`) in `explorer.exe`: IAT-Patches für `NtUserTrackPopupMenuEx`, `IUnknown_QueryService` und `CoCreateInstance` mit absturzsicherem Fallback |
| [`crates/protocol/`](../crates/protocol) | Gemeinsame IPC-Protokollstrukturen, Hilfsfunktionen für Beschriftungen/Trennlinien sowie `HKCU`-Registry-/CLSID-Konstanten |
| [`vendor/`](../vendor/README.md) | Gepatchte Crates `gpui_platform_windows` und `gpui_renderer_d3d11` für 3×-ClearType-Glyphen auf Acrylic/Glas und GPU-Scrollkanten-Ausblendung |
| [`scripts/`](../scripts/package-installer.ps1) | Paketierungsskript zum Bauen der Release-Binaries sowie von `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip` und `.sha256`-Prüfsummen |

### Schnellstart

Erfordert [Rust](https://rustup.rs/) (Stable-Toolchain, MSVC-Ziel) sowie Visual Studio C++ Build Tools / Windows 11 SDK.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Nützliche Befehle:

- `cargo test --workspace` führt Unit-Tests für App, Protokoll und Hook-Crate aus.
- `cargo build --release --workspace` kompiliert optimierte Release-Binaries für `lynx-menu.exe` und `lynxmenu_hook.dll`.
- `.\scripts\package-installer.ps1` baut Release-Binaries und erstellt `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip` samt `.sha256`-Prüfsummen.

> [!NOTE]
> Solange der Hook aktiv ist, hält `explorer.exe` ein offenes Handle auf `lynxmenu_hook.dll`. Deaktiviere oder deinstalliere den Hook über LynxMenu (oder benenne die alte DLL vor dem Neubau um), wenn du an `crates/hook` arbeitest.

---

## Mitwirken und Lizenz

Pull Requests, Theme-Ideen, Übersetzungen und Fehlerberichte sind willkommen:

- **Kern & Hook:** Verbesserungen der Shell-Kompatibilität, Leistungsoptimierungen und Sonderfälle im Windows-11-Explorer.
- **Themes, UI & Symbole:** Neue Menü-Themes, Feinschliff an HeroUI-Komponenten und zusätzliche Symbole.
- **Übersetzungen:** Verbesserungen oder neue Sprachen in [`src/i18n.rs`](../src/i18n.rs) (inklusive vollständiger RTL-Unterstützung).
- **Issues:** Fehlerberichte, Funktionswünsche und Übersetzungskorrekturen über [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose).

Lies [CONTRIBUTING.md](../CONTRIBUTING.md) für den Einstieg, beachte unseren [Verhaltenskodex](../CODE_OF_CONDUCT.md) und sieh dir [SECURITY.md](../SECURITY.md) an, um Sicherheitslücken vertraulich zu melden.

Lizenz: [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE).

### Lizenzen und Danksagungen von Drittanbietern

- **Vendored GPUI Windows Crates** (`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`): Upstream [zed-industries/gpui](https://github.com/zed-industries/gpui), lizenziert unter [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE).
- **Solar Icons** (`assets/icons/packs/solar/`): erstellt von 480 Design, lizenziert unter [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **Pixelarticons** (`assets/icons/packs/pixelarticons/`): erstellt von Gerrit Halfmann ([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)), lizenziert unter der MIT-Lizenz.
- **Lucide Icons** (enthalten über `gpui-kit`): lizenziert unter der [ISC License](https://lucide.dev/license).
- **Windows Fluent Icons**: werden zur Laufzeit aus der lokalen Windows-11-Installation (`FileExplorerExtensions`) geladen und in diesem Repository nicht weiterverbreitet.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
