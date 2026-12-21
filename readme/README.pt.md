<div align="center">

<br/>

<img height="112" alt="Logo do LynxMenu" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Substituto rápido e nativo para o menu de contexto do Windows 11, feito com Rust, GPUI e um hook seguro contra travamentos no Explorer.**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Comunidade no Discord" height="30"></a>
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <b>Português</b> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="Menu de contexto e submenu do LynxMenu" width="100%">

</div>

O Windows 11 divide as ações do clique direito entre um menu XAML lento e o antigo menu "Mostrar mais opções", sem forma de reordenar itens, trocar temas ou isolar extensões de shell problemáticas. O LynxMenu substitui isso por um menu pop-up em Rust + GPUI acelerado por GPU que mantém todas as suas ações do shell, adiciona edição ao vivo por arrastar e soltar e 8 temas visuais, e volta de forma limpa ao menu do Windows sempre que você quiser.

**Ir para:** [Benchmarks de desempenho](#benchmarks-de-desempenho) · [Menu de contexto e integração com o shell](#menu-de-contexto-e-integração-com-o-shell) · [Temas, ícones e animações](#temas-ícones-e-animações) · [Modo de edição ao vivo](#modo-de-edição-ao-vivo) · [Espaço de trabalho e localização](#espaço-de-trabalho-e-localização) · [Instalação](#instalação) · [Desenvolvimento e arquitetura](#desenvolvimento-e-arquitetura)

---

## Benchmarks de desempenho

O LynxMenu foi criado para cliques direitos instantâneos com uso mínimo de memória dentro do Explorer. Em benchmarks da compilação release contra o motor clássico `IContextMenu` do Windows 11 (com submenus inicializados), ele abre **2,2× a 9,4× mais rápido** no primeiro clique direito e exibe as ações principais **4,1× a 24,3× mais rápido**, mantendo a DLL de hook no processo em apenas **0,27 MB**.

<img src="./lynxmenu_benchmark.gif" alt="Benchmark de desempenho LynxMenu vs Windows 11" width="100%">

> **Ambiente de teste:** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15,9 GB RAM · build `--release` recente (`commit 2beb2e3`). Comparado ao motor público `IContextMenu` do Windows (não ao flyout XAML privado do Windows 11). O caminho quente do próprio LynxMenu adiciona apenas **0,6–1,0 ms** por clique; submenus lentos (`WinRAR`, `Novo` nativo, `New+`, `Conceder acesso a`) carregam sob demanda ao passar o mouse, enquanto itens em cache de `Novo ›` e `Enviar para` aparecem imediatamente.

---

## Menu de contexto e integração com o shell

O LynxMenu combina uma minúscula DLL de hook à prova de falhas dentro do `explorer.exe` com um processo de desktop GPUI persistente via Named Pipe IPC (`\\.\pipe\LynxMenu`), mantendo todo o trabalho pesado de interface e shell completamente fora do Explorer.

### Cobertura em todo o sistema e retorno seguro

- **Todas as áreas do Explorer:** Intercepta cliques direitos em arquivos, pastas, fundo de pastas, Área de Trabalho, unidades, caixas de diálogo padrão Abrir/Salvar (`DefView`) e menus de sistema de janelas.
- **Barra de tarefas e menu `Win+X`:** Substituições opcionais com temas para o menu de contexto da barra de tarefas do Windows 11 e o menu rápido `Win+X`.
- **Desvio instantâneo e exclusões:** Segure `Ctrl` ao clicar com o botão direito a qualquer momento para abrir imediatamente o menu original do Windows, ou configure regras de exclusão por pasta e por processo para que locais ou aplicativos específicos usem sempre o menu nativo.
- **Design livre de travamentos:** Todos os pontos de entrada FFI em `lynxmenu_hook.dll` são protegidos com `catch_unwind` e devolvem automaticamente o controle ao Windows em caso de erro, tempo limite ou desativação.

### Host de shell isolado e desempenho adaptativo

- **Host de shell fora do processo:** Extensões COM clássicas, manipuladores `ExplorerCommand` e verbos do registro são consultados em um processo auxiliar dedicado (com um worker reserva pré-aquecido) para que uma extensão de terceiros com defeito nunca trave o Explorador de Arquivos.
- **Menus `Novo` e `Enviar para` diretos:** Verifica diretamente modelos de arquivo instalados e destinos de `Enviar para` / unidades removíveis com cache em segundo plano, evitando atrasos lentos de enumeração do shell.
- **Aprendizado adaptativo:** Pré-aquece automaticamente os tipos de arquivo usados recentemente, move submenus lentos para carregamento sob demanda ao passar o mouse e lembra manipuladores travados para manter a resposta rápida.
- **Navegação focada no teclado:** Suporta navegação completa por setas, submenus aninhados, seleção por digitação e dicas configuráveis de teclas de acesso (`Desativado`, `Sublinhado`, `Destaque` ou `Teclas`).

---

## Temas, ícones e animações

Personalize tanto o menu pop-up quanto a janela de Configurações com pré-visualização em tempo real, controles independentes de opacidade e adaptação à cor de destaque do Windows (ou uma tonalidade RGB personalizada).

<img src="./lynxmenu_themes.png" alt="Mostruário de temas do LynxMenu" width="100%">

<img src="./lynxmenu_appearance.png" alt="Configurações de Aparência do LynxMenu" width="100%">

### 8 temas de menu integrados

| Tema | Superfície e estilo de renderização |
| --- | --- |
| **Windows 11** | Superfície translúcida nativa DWM Acrylic alinhada ao estilo Fluent do Windows 11 |
| **Lynx** | DWM Acrylic nativo com cores de destaque da marca Lynx e maior contraste inspirado no HeroUI |
| **Liquid Glass** | Renderizador próprio de refração óptica de vidro e desfoque mip de 6 níveis sobre o fundo ao vivo |
| **Interface espacial** | Painéis de vidro translúcido profundo com sombras amplas |
| **Material 3 Expressive** | Hierarquia tonal de superfícies Material com tonalização de destaque adaptativa |
| **Bento Grid** | Superfícies em cartões estruturados de alto contraste com separação modular limpa |
| **Minimalista** | Superfície translúcida simples com bordas finas |
| **Terminal / Mono** | Cantos retos feitos para fontes monoespaçadas e ambientes de desenvolvimento |

### Pacotes de ícones, tipografia e animações

- **4 pacotes de ícones integrados:** Escolha entre Windows Fluent, Solar, Lucide e Pixelarticons.
- **Personalização Duotone do Solar:** Escolha os estilos `Negrito`, `Negrito Duotone`, `Linear` ou `Linear Duotone` e tinja a camada secundária com a cor atual, cor de destaque, azul do Windows ou uma cor RGB personalizada no seletor integrado.
- **ClearType sobre vidro translúcido:** Inclui crates GPUI modificadas para DirectWrite e Direct3D 11 com rasterização de glifos ClearType 3x e esmaecimento suave nas bordas de rolagem via GPU sobre fundos Acrylic e vidro.
- **Tipografia e densidade flexíveis:** Alterne entre padrões por idioma, fonte do sistema Windows (`Segoe UI Variable`), qualquer fonte instalada ou um arquivo `.ttf` / `.otf` / `.ttc` personalizado, com densidade `Padrão` ou `Compacto`.
- **Animações configuráveis:** Escolha animações de abertura `Nenhuma`, `Windows`, `Esmaecer`, `Deslizar` ou `Em cascata` nas velocidades `Ágil`, `Suave` ou `Relaxado`.

---

## Modo de edição ao vivo

Organize seu menu de contexto diretamente dentro de qualquer menu aberto, sem editor externo nem alterações manuais no registro.

<img src="./lynxmenu_live_edit.png" alt="Menu de contexto de arquivo e modo de edição ao vivo do LynxMenu" width="100%">

- **Acionamento flexível:** Exiba o botão Editar como uma pílula compacta no canto ao segurar `Ctrl` (padrão), como linha de rodapé sempre visível, apenas pelo atalho `Ctrl+E`, ou desative-o por completo.
- **Layout por arrastar e soltar:** Reordene itens no menu principal ou em qualquer submenu e mova ações entre submenus e o nível superior.
- **Submenus personalizados e ocultação:** Crie seus próprios submenus aninhados para agrupar ferramentas menos usadas, oculte qualquer item ou botão superior de ação rápida e restaure o layout quando quiser.
- **Armazenamento em perfis:** As personalizações são salvas de forma atômica em perfis nomeados dentro de `config.json`.

---

## Espaço de trabalho e localização

| Área | Recursos |
| --- | --- |
| **Idiomas e RTL** | 13 idiomas integrados: inglês, persa (فارسی), árabe (العربية), chinês simplificado, chinês tradicional, espanhol, francês, alemão, japonês, coreano, português, russo e turco, com detecção automática e suporte completo a layout RTL. |
| **Controle do hook por usuário** | Registra-se de forma limpa em `HKCU` sem permissão de administrador. Ative/desative, instale/desinstale o hook ou reinicie o Explorer direto nas Configurações ou na bandeja do sistema. |
| **Portabilidade e configuração** | Salva configurações em `%APPDATA%\LynxMenu\config.json` para cópias instaladas, ou roda automaticamente em modo portátil (`config.json` ao lado de `lynx-menu.exe`) sempre que iniciado fora da pasta instalada ou quando há um `config.json` local. |
| **Bandeja e diagnóstico** | Inicialização opcional com o Windows, iniciar minimizado na bandeja, fechar para a bandeja e logs de depuração do hook ativáveis em `%TEMP%\lynxmenu_hook.log`. |

---

## Instalação

Requer **Windows 11 (`x64`)**. Baixe a versão mais recente em [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest):

- **Instalador (Recomendado, `LynxMenu-<version>-Setup.exe`):** Assistente autoextraível com `lynxmenu_hook.dll` embutida, instalação por usuário ou para todos os usuários, inicialização automática e registro do hook opcionais, além de desinstalador padrão em Aplicativos e Recursos do Windows.
- **Portátil (`LynxMenu-<version>-Portable.zip`):** Arquivo independente (`lynx-menu.exe` e `lynxmenu_hook.dll`). Extraia em qualquer pasta gravável, execute `lynx-menu.exe` e ative o hook em **Configurações → Integração**. As configurações são salvas automaticamente ao lado do executável.

### Segurança, SmartScreen e privacidade

Os binários de lançamento ainda não são assinados digitalmente e `lynxmenu_hook.dll` conecta-se ao `explorer.exe`, portanto o Windows SmartScreen ou heurísticas de antivírus podem exibir um aviso na primeira execução. Cada lançamento é compilado publicamente via GitHub Actions com somas `.sha256` anexadas, ou você pode compilar localmente a partir do código-fonte com `cargo build --release --workspace`. O LynxMenu não coleta telemetria. Sua única requisição de rede externa é a verificação opcional de atualizações no GitHub Releases (`api.github.com`), que pode ser desativada em **Configurações → Integração**.

> [!TIP]
> Segure `Ctrl` ao clicar com o botão direito para abrir o menu original do Windows 11 em um único clique. O LynxMenu ignora a interceptação naquele clique e deixa o Windows mostrar o menu padrão.

---

## Desenvolvimento e arquitetura

O LynxMenu é escrito em Rust (edição 2024) com GPUI (`gpui-kit`), uma camada própria de componentes HeroUI v3, crates Windows DirectWrite / D3D11 modificadas, hooking Win32 COM / IAT e Named Pipe IPC.

| Caminho | Responsabilidade |
| --- | --- |
| [`src/`](../src) | App GPUI persistente (`lynx-menu.exe`): interface de Configurações (`src/heroui/`), menu pop-up, modo de edição ao vivo, vidro óptico, host de shell isolado, menus da barra de tarefas, bandeja, i18n e instalador embutido |
| [`crates/hook/`](../crates/hook) | DLL mínima carregada via COM (`lynxmenu_hook.dll`) dentro do `explorer.exe`: patches IAT para `NtUserTrackPopupMenuEx`, `IUnknown_QueryService` e `CoCreateInstance` com fallback seguro contra travamentos |
| [`crates/protocol/`](../crates/protocol) | Estruturas compartilhadas do protocolo IPC, utilitários de limpeza de rótulos/separadores e constantes de registro `HKCU` / CLSID |
| [`vendor/`](../vendor/README.md) | Crates modificadas `gpui_platform_windows` e `gpui_renderer_d3d11` para renderização de glifos ClearType 3x sobre Acrylic/vidro e esmaecimento GPU nas bordas de rolagem |
| [`scripts/`](../scripts/package-installer.ps1) | Script de empacotamento que compila os binários release e gera `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip` e somas `.sha256` |

### Início rápido

Requer [Rust](https://rustup.rs/) (toolchain stable, alvo MSVC) e Visual Studio C++ Build Tools / Windows 11 SDK.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Comandos úteis:

- `cargo test --workspace` executa testes unitários no aplicativo, protocolo e crate de hook.
- `cargo build --release --workspace` compila binários release otimizados para `lynx-menu.exe` e `lynxmenu_hook.dll`.
- `.\scripts\package-installer.ps1` compila binários release e empacota `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip` e suas somas `.sha256`.

> [!NOTE]
> Enquanto o hook estiver ativo, o `explorer.exe` mantém um handle aberto em `lynxmenu_hook.dll`. Desative ou desinstale o hook pelo LynxMenu (ou renomeie a DLL antiga antes de recompilar) ao trabalhar em `crates/hook`.

---

## Contribuições e licença

Pull Requests, ideias de temas, traduções e relatos de bugs são bem-vindos:

- **Núcleo e hook:** Melhorias de compatibilidade com o shell, ajustes de desempenho e casos extremos do Explorer do Windows 11.
- **Temas, interface e ícones:** Novos temas de menu, refinamento de componentes HeroUI e cobertura de ícones.
- **Traduções:** Melhorias ou novos idiomas em [`src/i18n.rs`](../src/i18n.rs) (incluindo suporte completo a RTL).
- **Issues:** Relatos de bugs, pedidos de recursos e correções de tradução via [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose).

Leia [CONTRIBUTING.md](../CONTRIBUTING.md) para começar, siga nosso [Código de Conduta](../CODE_OF_CONDUCT.md) e veja [SECURITY.md](../SECURITY.md) para relatar vulnerabilidades de segurança em sigilo.

Licença: [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE).

### Licenças e créditos de terceiros

- **Crates GPUI Windows em `vendor`** (`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`): upstream [zed-industries/gpui](https://github.com/zed-industries/gpui), licenciado sob [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE).
- **Solar Icons** (`assets/icons/packs/solar/`): criados por 480 Design, licenciados sob [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **Pixelarticons** (`assets/icons/packs/pixelarticons/`): criados por Gerrit Halfmann ([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)), licenciados sob a Licença MIT.
- **Lucide Icons** (incluídos via `gpui-kit`): licenciados sob a [ISC License](https://lucide.dev/license).
- **Windows Fluent Icons**: carregados em tempo de execução da instalação local do Windows 11 (`FileExplorerExtensions`) e não redistribuídos neste repositório.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
