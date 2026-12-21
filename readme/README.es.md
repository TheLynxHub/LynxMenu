<div align="center">

<br/>

<img height="112" alt="Logotipo de LynxMenu" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Reemplazo rápido y nativo del menú contextual de Windows 11, creado con Rust, GPUI y un hook seguro contra bloqueos para el Explorador.**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Comunidad de Discord" height="30"></a>
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <b>Español</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="Menú contextual y submenú de LynxMenu" width="100%">

</div>

Windows 11 divide las acciones del clic derecho entre un menú XAML lento y el menú clásico «Mostrar más opciones», sin forma de reordenar elementos, cambiar de tema ni aislar extensiones de shell problemáticas. LynxMenu lo sustituye por un menú emergente en Rust + GPUI con aceleración por GPU que conserva todas tus acciones del shell, añade edición en vivo con arrastrar y soltar y 8 temas visuales, y vuelve limpiamente al menú original de Windows cuando quieras.

**Ir a:** [Pruebas de rendimiento](#pruebas-de-rendimiento) · [Menú contextual e integración con el shell](#menú-contextual-e-integración-con-el-shell) · [Temas, iconos y animaciones](#temas-iconos-y-animaciones) · [Modo de edición en vivo](#modo-de-edición-en-vivo) · [Espacio de trabajo y localización](#espacio-de-trabajo-y-localización) · [Instalación](#instalación) · [Desarrollo y arquitectura](#desarrollo-y-arquitectura)

---

## Pruebas de rendimiento

LynxMenu está diseñado para abrir el clic derecho al instante con un uso mínimo de memoria dentro del Explorador. En pruebas de versión release frente al motor clásico `IContextMenu` de Windows 11 (con submenús inicializados), abre entre **2,2× y 9,4× más rápido** en el primer clic derecho y muestra las acciones principales entre **4,1× y 24,3× más rápido**, manteniendo la DLL del hook dentro del proceso en solo **0,27 MB**.

<img src="./lynxmenu_benchmark.gif" alt="Comparativa de rendimiento entre LynxMenu y Windows 11" width="100%">

> **Entorno de prueba:** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15,9 GB RAM · compilación `--release` limpia (`commit 2beb2e3`). Comparado frente al motor público `IContextMenu` de Windows (no el menú XAML privado de Windows 11). La ruta crítica de LynxMenu añade solo **0,6–1,0 ms** por clic; los submenús lentos (`WinRAR`, `Nuevo` nativo, `New+`, `Conceder acceso a`) se cargan bajo demanda al pasar el cursor, mientras que `Nuevo ›` y `Enviar a` en caché aparecen de inmediato.

---

## Menú contextual e integración con el shell

LynxMenu combina una minúscula DLL de hook a prueba de fallos dentro de `explorer.exe` con un proceso de escritorio GPUI persistente mediante Named Pipe IPC (`\\.\pipe\LynxMenu`), sacando todo el trabajo pesado de interfaz y shell fuera del Explorador.

### Cobertura en todo el sistema y respaldo seguro

- **Todas las superficies del Explorador:** Intercepta clics derechos en archivos, carpetas, fondos de carpeta, Escritorio, unidades, cuadros de diálogo estándar Abrir/Guardar (`DefView`) y menús de sistema de las ventanas.
- **Barra de tareas y menú `Win+X`:** Reemplazos opcionales con temas para el menú contextual de la barra de tareas de Windows 11 y el menú de acceso rápido `Win+X`.
- **Omisión instantánea y exclusiones:** Mantén pulsada `Ctrl` al hacer clic derecho en cualquier momento para abrir inmediatamente el menú original de Windows, o configura reglas de exclusión por carpeta o proceso para usar siempre el menú nativo en ubicaciones o aplicaciones concretas.
- **Diseño a prueba de fallos:** Cada punto de entrada FFI en `lynxmenu_hook.dll` está envuelto en `catch_unwind` y devuelve el control automáticamente a Windows ante cualquier error, tiempo de espera agotado o estado desactivado.

### Host de shell aislado y rendimiento adaptativo

- **Host de shell fuera de proceso:** Las extensiones COM clásicas, los controladores `ExplorerCommand` y los verbos del registro se consultan en un proceso auxiliar dedicado (con un proceso de reserva precalentado) para que una extensión de terceros defectuosa nunca bloquee el Explorador de archivos.
- **Menús directos `Nuevo` y `Enviar a`:** Explora directamente las plantillas de archivo instaladas y los destinos de `Enviar a` / unidades extraíbles con caché en segundo plano, evitando demoras lentas de enumeración del shell.
- **Aprendizaje adaptativo:** Precalienta automáticamente los tipos de archivo usados recientemente, pasa los submenús lentos a carga diferida al pasar el cursor y recuerda los controladores bloqueados para mantener el menú ágil.
- **Navegación pensada para el teclado:** Compatible con navegación completa con flechas, submenús anidados, selección escribiendo y sugerencias configurables de teclas de acceso (`Desactivado`, `Subrayado`, `Acento` o `Teclas`).

---

## Temas, iconos y animaciones

Personaliza tanto el menú emergente como la ventana de Configuración con vista previa en tiempo real, controles de opacidad independientes y adaptación al color de acento de Windows (o un tinte RGB personalizado).

<img src="./lynxmenu_themes.png" alt="Muestra de temas de LynxMenu" width="100%">

<img src="./lynxmenu_appearance.png" alt="Configuración de Apariencia de LynxMenu" width="100%">

### 8 temas de menú integrados

| Tema | Superficie y estilo de renderizado |
| --- | --- |
| **Windows 11** | Superficie translúcida nativa DWM Acrylic adaptada al estilo Fluent de Windows 11 |
| **Lynx** | DWM Acrylic nativo con acentos de marca Lynx y mayor contraste inspirado en HeroUI |
| **Liquid Glass** | Renderizador propio de refracción de vidrio óptico y desenfoque mip de 6 niveles sobre el fondo en vivo |
| **Interfaz espacial** | Paneles de vidrio translúcido profundo con sombras amplias |
| **Material 3 Expressive** | Jerarquía de superficies tonales Material con tinte de acento adaptativo |
| **Bento Grid** | Superficies tipo tarjeta estructuradas de alto contraste con separación modular limpia |
| **Minimalista** | Superficie translúcida sencilla con bordes finos |
| **Terminal / Mono** | Esquinas rectas pensadas para fuentes monoespaciadas y entornos de desarrollo |

### Paquetes de iconos, tipografía y animaciones

- **4 paquetes de iconos integrados:** Elige entre Windows Fluent, Solar, Lucide y Pixelarticons.
- **Personalización bitono de Solar:** Selecciona los estilos `Sólido`, `Sólido bitono`, `Lineal` o `Lineal bitono` y tiñe la capa secundaria con el color actual, acento, azul de Windows o cualquier color RGB con el selector integrado.
- **ClearType sobre vidrio translúcido:** Incluye crates GPUI parcheados para DirectWrite y Direct3D 11 con rasterización de glifos ClearType 3x y fundidos suaves por GPU en los bordes de desplazamiento sobre Acrylic y vidrio.
- **Tipografía y densidad flexibles:** Alterna entre valores predeterminados según idioma, fuente del sistema de Windows (`Segoe UI Variable`), cualquier fuente instalada o un archivo `.ttf` / `.otf` / `.ttc` propio, junto con densidad `Estándar` o `Compacto`.
- **Animaciones configurables:** Elige animaciones de apertura `Ninguna`, `Windows`, `Desvanecer`, `Deslizar` o `Escalonada` a velocidad `Rápida`, `Suave` o `Relajada`.

---

## Modo de edición en vivo

Organiza tu menú contextual directamente dentro de cualquier menú abierto, sin un editor de configuración aparte ni ediciones manuales del registro.

<img src="./lynxmenu_live_edit.png" alt="Menú contextual de archivo y modo de edición en vivo de LynxMenu" width="100%">

- **Activación flexible:** Muestra el botón Editar como una píldora compacta en la esquina al mantener `Ctrl` (predeterminado), como fila inferior siempre visible, solo mediante `Ctrl+E` o desactívalo por completo.
- **Diseño con arrastrar y soltar:** Reordena elementos dentro del menú principal o de cualquier submenú y mueve acciones entre submenús y el nivel superior.
- **Submenús personalizados y ocultación:** Crea tus propios submenús anidados para agrupar herramientas poco usadas, oculta cualquier elemento o botón superior de acción rápida y restablece el diseño cuando quieras.
- **Perfiles guardados:** Las personalizaciones se guardan de forma atómica en perfiles con nombre dentro de `config.json`.

---

## Espacio de trabajo y localización

| Área | Capacidades |
| --- | --- |
| **Idiomas y RTL** | 13 idiomas integrados: inglés, persa (فارسی), árabe (العربية), chino simplificado, chino tradicional, español, francés, alemán, japonés, coreano, portugués, ruso y turco, con detección automática y soporte completo de diseño RTL. |
| **Control del hook por usuario** | Se registra limpiamente en `HKCU` sin permisos de administrador. Activa/desactiva, instala/desinstala el hook o reinicia el Explorador directamente desde Configuración o la bandeja del sistema. |
| **Portabilidad y configuración** | Guarda la configuración en `%APPDATA%\LynxMenu\config.json` en copias instaladas, o se ejecuta automáticamente en modo portable (guardando `config.json` junto a `lynx-menu.exe`) si se inicia fuera de la carpeta instalada o existe un `config.json` local. |
| **Bandeja y diagnóstico** | Inicio opcional con Windows, iniciar minimizado en la bandeja, cerrar a la bandeja y registros de depuración del hook activables en `%TEMP%\lynxmenu_hook.log`. |

---

## Instalación

Requiere **Windows 11 (`x64`)**. Descarga la última versión desde [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest):

- **Instalador (recomendado, `LynxMenu-<version>-Setup.exe`):** Asistente autoextraíble con `lynxmenu_hook.dll` integrado, instalación por usuario o para todos los usuarios, inicio automático y registro del hook opcionales, y desinstalador estándar en Aplicaciones y características de Windows.
- **Portable (`LynxMenu-<version>-Portable.zip`):** Archivo independiente (`lynx-menu.exe` y `lynxmenu_hook.dll`). Extráelo en cualquier carpeta con permisos de escritura, ejecuta `lynx-menu.exe` y activa el hook en **Configuración → Integración**. La configuración se guarda automáticamente junto al ejecutable.

### Seguridad, SmartScreen y privacidad

Los binarios publicados no están firmados digitalmente todavía y `lynxmenu_hook.dll` se engancha a `explorer.exe`, por lo que Windows SmartScreen o el antivirus pueden mostrar una advertencia en la primera ejecución. Cada versión se compila públicamente en GitHub Actions con sumas `.sha256` adjuntas, o puedes compilar localmente desde el código fuente con `cargo build --release --workspace`. LynxMenu no recopila telemetría; su única petición de red saliente es la comprobación opcional de actualizaciones en GitHub Releases (`api.github.com`), desactivable en **Configuración → Integración**.

> [!TIP]
> Mantén pulsada `Ctrl` al hacer clic derecho para abrir el menú original de Windows 11 en un solo clic. LynxMenu omite la intercepción en ese clic y deja que Windows muestre su menú predeterminado.

---

## Desarrollo y arquitectura

LynxMenu está escrito en Rust (edición 2024) usando GPUI (`gpui-kit`), una capa propia de componentes HeroUI v3, crates parcheados de renderizado Windows DirectWrite / D3D11, hooking Win32 COM / IAT y Named Pipe IPC.

| Ruta | Responsabilidad |
| --- | --- |
| [`src/`](../src) | Aplicación GPUI persistente (`lynx-menu.exe`): interfaz de Configuración (`src/heroui/`), menú emergente, modo de edición en vivo, vidrio óptico, host de shell aislado, menús de barra de tareas, bandeja, i18n e instalador integrado |
| [`crates/hook/`](../crates/hook) | DLL mínima cargada por COM (`lynxmenu_hook.dll`) dentro de `explorer.exe`: parches IAT para `NtUserTrackPopupMenuEx`, `IUnknown_QueryService` y `CoCreateInstance` con respaldo seguro contra fallos |
| [`crates/protocol/`](../crates/protocol) | Estructuras compartidas del protocolo IPC, utilidades de limpieza de etiquetas/separadores y constantes de registro `HKCU` / CLSID |
| [`vendor/`](../vendor/README.md) | Crates parcheados `gpui_platform_windows` y `gpui_renderer_d3d11` para renderizado de glifos ClearType 3x sobre Acrylic/vidrio y fundido de bordes de desplazamiento por GPU |
| [`scripts/`](../scripts/package-installer.ps1) | Script de empaquetado que compila los binarios release y genera `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip` y las sumas `.sha256` |

### Inicio rápido

Requiere [Rust](https://rustup.rs/) (cadena de herramientas stable, destino MSVC) y Visual Studio C++ Build Tools / Windows 11 SDK.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Comandos útiles:

- `cargo test --workspace` ejecuta pruebas unitarias en la aplicación, el protocolo y el crate del hook.
- `cargo build --release --workspace` compila binarios release optimizados para `lynx-menu.exe` y `lynxmenu_hook.dll`.
- `.\scripts\package-installer.ps1` compila los binarios release y empaqueta `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip` y sus sumas `.sha256`.

> [!NOTE]
> Mientras el hook está activo, `explorer.exe` mantiene abierto un identificador sobre `lynxmenu_hook.dll`. Desactiva o desinstala el hook desde LynxMenu (o renombra la DLL anterior antes de recompilar) al trabajar en `crates/hook`.

---

## Contribuciones y licencia

Se agradecen Pull Requests, ideas de temas, traducciones e informes de errores:

- **Núcleo y hook:** Mejoras de compatibilidad con el shell, optimización de rendimiento y casos límite del Explorador de Windows 11.
- **Temas, interfaz e iconos:** Nuevos temas de menú, mejoras en componentes HeroUI y mayor cobertura de iconos.
- **Traducciones:** Mejoras o nuevos idiomas en [`src/i18n.rs`](../src/i18n.rs) (incluyendo soporte RTL completo).
- **Incidencias:** Informes de errores, solicitudes de funciones y correcciones de traducción en [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose).

Lee [CONTRIBUTING.md](../CONTRIBUTING.md) para empezar, sigue nuestro [Código de conducta](../CODE_OF_CONDUCT.md) y consulta [SECURITY.md](../SECURITY.md) para reportar vulnerabilidades de seguridad de forma privada.

Licencia: [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE).

### Licencias y créditos de terceros

- **Crates GPUI Windows en `vendor`** (`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`): proyecto original [zed-industries/gpui](https://github.com/zed-industries/gpui), licencia [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE).
- **Solar Icons** (`assets/icons/packs/solar/`): creados por 480 Design, licencia [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **Pixelarticons** (`assets/icons/packs/pixelarticons/`): creados por Gerrit Halfmann ([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)), licencia MIT.
- **Lucide Icons** (incluidos vía `gpui-kit`): licencia [ISC License](https://lucide.dev/license).
- **Windows Fluent Icons**: cargados en tiempo de ejecución desde la instalación local de Windows 11 (`FileExplorerExtensions`) y no redistribuidos en este repositorio.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
