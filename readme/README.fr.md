<div align="center">

<br/>

<img height="112" alt="Logo LynxMenu" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Remplaçant rapide et natif du menu contextuel de Windows 11, conçu en Rust avec GPUI et un hook Explorer résistant aux plantages.**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Communauté Discord" height="30"></a>
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <b>Français</b> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="Menu contextuel et sous-menu LynxMenu" width="100%">

</div>

Windows 11 scinde les actions du clic droit entre un menu XAML lent et l'ancien menu « Afficher plus d'options », sans possibilité de réorganiser les éléments, de changer de thème ou d'isoler les extensions shell défectueuses. LynxMenu le remplace par un menu surgissant Rust + GPUI accéléré par GPU qui conserve toutes vos actions shell, ajoute l'édition en direct par glisser-déposer et 8 thèmes visuels, et revient proprement au menu Windows dès que vous le souhaitez.

**Accès rapide :** [Benchmarks de performances](#benchmarks-de-performances) · [Menu contextuel et intégration shell](#menu-contextuel-et-intégration-shell) · [Thèmes, icônes et animations](#thèmes-icônes-et-animations) · [Mode d'édition en direct](#mode-dédition-en-direct) · [Espace de travail et localisation](#espace-de-travail-et-localisation) · [Installation](#installation) · [Développement et architecture](#développement-et-architecture)

---

## Benchmarks de performances

LynxMenu est conçu pour des clics droits instantanés avec une empreinte mémoire minimale dans l'Explorateur. Lors des benchmarks en version release face au moteur classique `IContextMenu` de Windows 11 (sous-menus initialisés), il s'ouvre **2,2× à 9,4× plus vite** dès le premier clic droit et affiche les actions principales **4,1× à 24,3× plus vite**, tout en limitant la DLL de hook dans Explorer à **0,27 Mo**.

<img src="./lynxmenu_benchmark.gif" alt="Benchmark de performances LynxMenu vs Windows 11" width="100%">

> **Configuration de test :** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15,9 Go RAM · compilation `--release` fraîche (`commit 2beb2e3`). Comparé au moteur public `IContextMenu` de Windows (et non au menu XAML privé de Windows 11). Le chemin critique de LynxMenu n'ajoute que **0,6–1,0 ms** par clic ; les sous-menus lents (`WinRAR`, `Nouveau` natif, `New+`, `Accorder l'accès à`) se chargent à la demande au survol tandis que `Nouveau ›` et `Envoyer vers` mis en cache apparaissent immédiatement.

---

## Menu contextuel et intégration shell

LynxMenu associe une minuscule DLL de hook insensible aux plantages dans `explorer.exe` à un processus bureau GPUI persistant via Named Pipe IPC (`\\.\pipe\LynxMenu`), déportant tout le travail lourd d'interface et de shell hors de l'Explorateur.

### Couverture système et repli sécurisé

- **Toutes les surfaces de l'Explorateur :** Intercepte le clic droit sur les fichiers, dossiers, arrière-plans de dossiers, le Bureau, les lecteurs, les boîtes de dialogue standard Ouvrir/Enregistrer (`DefView`) et les menus système des fenêtres.
- **Barre des tâches et menu `Win+X` :** Remplacements thématisés optionnels pour le menu contextuel de la barre des tâches Windows 11 et le menu rapide `Win+X`.
- **Contournement instantané et exclusions :** Maintenez `Ctrl` en faisant un clic droit à tout moment pour ouvrir immédiatement le menu Windows d'origine, ou configurez des règles d'exclusion par dossier et par processus pour toujours utiliser le menu natif à certains endroits ou dans certaines applications.
- **Conception anti-plantage :** Chaque point d'entrée FFI de `lynxmenu_hook.dll` est protégé par `catch_unwind` et rend automatiquement la main à Windows en cas d'erreur, de délai dépassé ou de désactivation.

### Hôte shell isolé et performances adaptatives

- **Hôte shell hors processus :** Les extensions COM classiques, gestionnaires `ExplorerCommand` et verbes du registre sont interrogés dans un processus auxiliaire dédié (avec un processus de secours préchauffé) afin qu'une extension tierce défaillante ne puisse jamais figer l'Explorateur de fichiers.
- **Menus `Nouveau` et `Envoyer vers` directs :** Analyse directement les modèles de fichiers installés et les cibles `Envoyer vers` / lecteurs amovibles avec mise en cache en arrière-plan, évitant les lenteurs d'énumération du shell.
- **Apprentissage adaptatif :** Préchauffe automatiquement les types de fichiers récemment utilisés, bascule les sous-menus lents vers un chargement paresseux au survol et mémorise les gestionnaires bloqués pour préserver la réactivité.
- **Navigation clavier prioritaire :** Prend en charge la navigation complète aux flèches, les sous-menus imbriqués, la sélection par frappe directe et des repères de raccourcis configurables (`Désactivé`, `Souligné`, `Accent` ou `Touches`).

---

## Thèmes, icônes et animations

Personnalisez le menu contextuel et la fenêtre Paramètres avec aperçu en temps réel, curseurs d'opacité indépendants et adaptation à la couleur d'accentuation Windows (ou teinte RGB personnalisée).

<img src="./lynxmenu_themes.png" alt="Présentation des thèmes LynxMenu" width="100%">

<img src="./lynxmenu_appearance.png" alt="Paramètres d'apparence de LynxMenu" width="100%">

### 8 thèmes de menu intégrés

| Thème | Surface et style de rendu |
| --- | --- |
| **Windows 11** | Surface translucide native DWM Acrylic assortie au style Fluent de Windows 11 |
| **Lynx** | DWM Acrylic natif avec accents de la marque Lynx et contraste renforcé inspiré de HeroUI |
| **Liquid Glass** | Moteur de réfraction optique personnalisé et flou mip à 6 niveaux sur l'arrière-plan en direct |
| **Interface spatiale** | Panneaux de verre translucides profonds avec ombres portées larges |
| **Material 3 Expressive** | Hiérarchie de surfaces tonales Material avec teinte d'accentuation adaptative |
| **Bento Grid** | Surfaces en cartes structurées à fort contraste avec séparation modulaire nette |
| **Minimaliste** | Surface translucide simple aux bordures fines |
| **Terminal / Mono** | Coins droits conçus pour les polices à chasse fixe et les environnements de développement |

### Packs d'icônes, typographie et animations

- **4 packs d'icônes intégrés :** Choisissez entre Windows Fluent, Solar, Lucide et Pixelarticons.
- **Personnalisation bicolore Solar :** Choisissez les styles `Plein`, `Plein bicolore`, `Linéaire` ou `Linéaire bicolore` et teintez la couche secondaire avec la couleur courante, l'accentuation, le bleu Windows ou une couleur RGB personnalisée via le sélecteur intégré.
- **ClearType sur verre translucide :** Inclut des crates GPUI patchées pour DirectWrite et Direct3D 11 offrant un rendu ClearType 3x et des fondus GPU fluides en bord de défilement sur fond Acrylic ou verre.
- **Typographie et densité flexibles :** Basculez entre police par défaut adaptée à la langue, police système Windows (`Segoe UI Variable`), n'importe quelle police installée ou un fichier `.ttf` / `.otf` / `.ttc` personnalisé, en densité `Standard` ou `Compact`.
- **Animations configurables :** Choisissez l'animation d'ouverture parmi `Aucune`, `Windows`, `Fondu`, `Glissement` ou `En cascade` à vitesse `Vif`, `Doux` ou `Détendu`.

---

## Mode d'édition en direct

Réorganisez votre menu contextuel directement depuis n'importe quel menu ouvert, sans éditeur séparé ni modification manuelle du registre.

<img src="./lynxmenu_live_edit.png" alt="Menu contextuel de fichier et mode d'édition en direct LynxMenu" width="100%">

- **Déclenchement flexible :** Affichez le bouton Éditer sous forme de pastille compacte dans le coin en maintenant `Ctrl` (par défaut), en ligne fixe en bas du menu, uniquement via `Ctrl+E`, ou désactivez-le complètement.
- **Agencement par glisser-déposer :** Réordonnez les éléments dans le menu principal ou tout sous-menu, et déplacez des actions entre les sous-menus et le premier niveau.
- **Sous-menus personnalisés et masquage :** Créez vos propres sous-menus imbriqués pour regrouper les outils peu utilisés, masquez n'importe quel élément ou bouton d'action rapide supérieur et réinitialisez l'agencement à tout moment.
- **Stockage par profils :** Les personnalisations sont enregistrées atomiquement dans des profils nommés au sein de `config.json`.

---

## Espace de travail et localisation

| Domaine | Capacités |
| --- | --- |
| **Langues et RTL** | 13 langues intégrées : anglais, persan (فارسی), arabe (العربية), chinois simplifié, chinois traditionnel, espagnol, français, allemand, japonais, coréen, portugais, russe et turc, avec détection automatique et prise en charge complète du RTL. |
| **Contrôle du hook par utilisateur** | Enregistrement propre sous `HKCU` sans élévation administrateur. Activez/désactivez, installez/désinstallez le hook ou redémarrez l'Explorateur depuis les Paramètres ou la zone de notification. |
| **Portabilité et configuration** | Stocke les paramètres dans `%APPDATA%\LynxMenu\config.json` pour les copies installées, ou passe automatiquement en mode portable (`config.json` à côté de `lynx-menu.exe`) si lancé hors du dossier d'installation ou si un `config.json` local est présent. |
| **Zone de notification et diagnostics** | Démarrage optionnel avec Windows, lancement réduit dans la barre système, fermeture vers la barre système et journaux de débogage activables dans `%TEMP%\lynxmenu_hook.log`. |

---

## Installation

Nécessite **Windows 11 (`x64`)**. Téléchargez la dernière version depuis [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest) :

- **Installateur (recommandé, `LynxMenu-<version>-Setup.exe`) :** Assistant auto-extractible intégrant `lynxmenu_hook.dll`, installation par utilisateur ou pour tous les utilisateurs, démarrage automatique et enregistrement du hook optionnels, et désinstalleur standard Windows.
- **Portable (`LynxMenu-<version>-Portable.zip`) :** Archive autonome (`lynx-menu.exe` et `lynxmenu_hook.dll`). Extrayez-la dans un dossier accessible en écriture, lancez `lynx-menu.exe` et activez le hook dans **Paramètres → Intégration**. La configuration est enregistrée automatiquement à côté de l'exécutable.

### Sécurité, SmartScreen et confidentialité

Les binaires publiés ne sont pas encore signés numériquement et `lynxmenu_hook.dll` s'attache à `explorer.exe` ; Windows SmartScreen ou un antivirus peut donc afficher un avertissement au premier lancement. Chaque version est compilée publiquement sur GitHub Actions avec des empreintes `.sha256`, ou vous pouvez compiler localement depuis les sources avec `cargo build --release --workspace`. LynxMenu ne collecte aucune télémétrie. Sa seule requête réseau sortante est la vérification optionnelle des mises à jour sur GitHub Releases (`api.github.com`), désactivable dans **Paramètres → Intégration**.

> [!TIP]
> Maintenez `Ctrl` pendant un clic droit pour ouvrir le menu Windows 11 d'origine sur ce clic. LynxMenu ignore alors l'interception et laisse Windows afficher son menu par défaut.

---

## Développement et architecture

LynxMenu est écrit en Rust (édition 2024) avec GPUI (`gpui-kit`), une couche de composants HeroUI v3 dédiée, des crates Windows DirectWrite / D3D11 patchées, du hooking Win32 COM / IAT et Named Pipe IPC.

| Chemin | Responsabilité |
| --- | --- |
| [`src/`](../src) | Application GPUI persistante (`lynx-menu.exe`) : interface Paramètres (`src/heroui/`), menu contextuel, mode d'édition en direct, verre optique, hôte shell isolé, menus de barre des tâches, zone de notification, i18n et installateur intégré |
| [`crates/hook/`](../crates/hook) | DLL minimale chargée via COM (`lynxmenu_hook.dll`) dans `explorer.exe` : patchs IAT pour `NtUserTrackPopupMenuEx`, `IUnknown_QueryService` et `CoCreateInstance` avec repli anti-plantage |
| [`crates/protocol/`](../crates/protocol) | Structures IPC partagées, utilitaires de nettoyage d'étiquettes/séparateurs et constantes de registre `HKCU` / CLSID |
| [`vendor/`](../vendor/README.md) | Crates patchées `gpui_platform_windows` et `gpui_renderer_d3d11` pour le rendu de glyphes ClearType 3x sur Acrylic/verre et les fondus GPU en bord de défilement |
| [`scripts/`](../scripts/package-installer.ps1) | Script d'empaquetage qui compile les binaires release et génère `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip` et les sommes `.sha256` |

### Démarrage rapide

Nécessite [Rust](https://rustup.rs/) (chaîne stable, cible MSVC) et Visual Studio C++ Build Tools / Windows 11 SDK.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Commandes utiles :

- `cargo test --workspace` exécute les tests unitaires de l'application, du protocole et du hook.
- `cargo build --release --workspace` compile les binaires release optimisés pour `lynx-menu.exe` et `lynxmenu_hook.dll`.
- `.\scripts\package-installer.ps1` compile les binaires release et génère `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip` et leurs sommes `.sha256`.

> [!NOTE]
> Tant que le hook est actif, `explorer.exe` garde un handle ouvert sur `lynxmenu_hook.dll`. Désactivez ou désinstallez le hook depuis LynxMenu (ou renommez l'ancienne DLL avant de recompiler) lorsque vous modifiez `crates/hook`.

---

## Contribution et licence

Les Pull Requests, idées de thèmes, traductions et rapports de bogues sont les bienvenus :

- **Cœur et hook :** Améliorations de compatibilité shell, optimisation des performances et cas particuliers de l'Explorateur Windows 11.
- **Thèmes, interface et icônes :** Nouveaux thèmes de menu, finitions des composants HeroUI et couverture d'icônes.
- **Traductions :** Améliorations ou nouvelles langues dans [`src/i18n.rs`](../src/i18n.rs) (prise en charge RTL complète incluse).
- **Tickets :** Rapports de bogues, demandes de fonctionnalités et corrections de traduction via [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose).

Lisez [CONTRIBUTING.md](../CONTRIBUTING.md) pour commencer, respectez notre [Code de conduite](../CODE_OF_CONDUCT.md) et consultez [SECURITY.md](../SECURITY.md) pour signaler une faille de sécurité en privé.

Licence : [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE).

### Licences tierces et crédits

- **Crates GPUI Windows vendored** (`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`) : projet amont [zed-industries/gpui](https://github.com/zed-industries/gpui), sous licence [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE).
- **Solar Icons** (`assets/icons/packs/solar/`) : créées par 480 Design, sous licence [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **Pixelarticons** (`assets/icons/packs/pixelarticons/`) : créées par Gerrit Halfmann ([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)), sous licence MIT.
- **Lucide Icons** (fournies via `gpui-kit`) : sous licence [ISC License](https://lucide.dev/license).
- **Windows Fluent Icons** : chargées à l'exécution depuis l'installation locale de Windows 11 (`FileExplorerExtensions`) et non redistribuées dans ce dépôt.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
