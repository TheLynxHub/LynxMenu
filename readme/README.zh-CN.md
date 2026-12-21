<div align="center">

<br/>

<img height="112" alt="LynxMenu 徽标" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**快速、原生的 Windows 11 右键菜单替代工具，基于 Rust、GPUI 与防崩溃资源管理器钩子构建。**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Discord 社区" height="30"></a>
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.ar.md">العربية</a> ·
  <b>简体中文</b> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="LynxMenu 右键菜单与子菜单" width="100%">

</div>

Windows 11 将右键操作拆分到了缓慢的 XAML 弹出菜单和旧版“显示更多选项”菜单中，既无法调整菜单项顺序或更换主题，也无法隔离异常的 Shell 扩展。LynxMenu 用基于 Rust + GPUI 的 GPU 加速弹出菜单取而代之：完整保留系统外壳操作，带来实时拖放编辑与 8 款视觉主题，并可随时平滑回退到 Windows 原生菜单。

**快速跳转：** [性能基准](#性能基准) · [右键菜单与外壳集成](#右键菜单与外壳集成) · [主题、图标与动效](#主题图标与动效) · [实时编辑模式](#实时编辑模式) · [工作区与本地化](#工作区与本地化) · [安装](#安装) · [开发与架构](#开发与架构)

---

## 性能基准

LynxMenu 专为即时响应右键点击与极低资源管理器内存占用而打造。在 Release 版本与 Windows 11 经典 `IContextMenu` 引擎（含子菜单初始化）的基准测试中，首次右键打开速度提升 **2.2× 至 9.4×**，核心操作呈现速度提升 **4.1× 至 24.3×**，同时进程内钩子 DLL 仅占 **0.27 MB**。

<img src="./lynxmenu_benchmark.gif" alt="LynxMenu 与 Windows 11 性能基准对比" width="100%">

> **测试环境：** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15.9 GB RAM · 全新 `--release` 构建 (`commit 2beb2e3`)。对比基准为 Windows 公开的 `IContextMenu` 引擎（而非私有的 Windows 11 XAML 浮出菜单）。LynxMenu 自身的热路径代码每次点击仅增加 **0.6–1.0 ms**；较慢的占位子菜单（`WinRAR`、原生 `新建`、`New+`、`授予访问权限`）在悬停时延迟加载，而缓存的 `新建 ›` 与 `发送到` 项则会立即显示。

---

## 右键菜单与外壳集成

LynxMenu 将 `explorer.exe` 内极小的防崩溃钩子 DLL 与常驻 GPUI 桌面进程通过命名管道 IPC（`\\.\pipe\LynxMenu`）相连，把繁重的 UI 与外壳查询工作完全移出资源管理器进程。

### 全系统覆盖与安全回退

- **覆盖所有资源管理器场景：** 拦截文件、文件夹、文件夹空白处、桌面、驱动器、标准打开/保存文件对话框（`DefView`）以及窗口系统菜单上的右键操作。
- **任务栏与 `Win+X` 菜单：** 可选为 Windows 11 任务栏右键菜单和 `Win+X` 快捷菜单启用主题化替代界面。
- **即时绕过与排除规则：** 随时按住 `Ctrl` 再右键即可立刻打开 Windows 原生菜单，也可按文件夹或进程配置排除规则，让特定位置或应用始终使用原生菜单。
- **零崩溃设计：** `lynxmenu_hook.dll` 中的所有 FFI 入口均使用 `catch_unwind` 保护，遇到任何错误、超时或禁用状态都会自动交还给 Windows 处理。

### 隔离外壳宿主与自适应性能

- **独立进程外壳宿主：** 经典 COM Shell 扩展、`ExplorerCommand` 处理程序及注册表动词均在专用辅助进程（配预热备用工作进程）中查询，异常第三方扩展绝不会卡死文件资源管理器。
- **直连 `新建` 与 `发送到` 菜单：** 通过后台缓存直接扫描已安装的文件模板与 `发送到` / 可移动驱动器目标，避开缓慢的外壳枚举延迟。
- **自适应学习：** 自动预热近期使用的文件类型，将缓慢子菜单切换为悬停延迟加载，并记住卡死的处理程序以维持菜单流畅。
- **键盘优先导航：** 完整支持方向键导航、多级子菜单、键入首字母跳转及可配置的快捷键提示（`关闭`、`下划线`、`强调色` 或 `按键徽章`）。

---

## 主题、图标与动效

实时预览并定制右键弹出菜单与设置窗口，支持独立透明度滑块与 Windows 强调色适配（或自定义 RGB 色调）。

<img src="./lynxmenu_themes.png" alt="LynxMenu 主题展示" width="100%">

<img src="./lynxmenu_appearance.png" alt="LynxMenu 外观设置" width="100%">

### 8 款内置菜单主题

| 主题 | 表面与渲染风格 |
| --- | --- |
| **Windows 11** | 原生 DWM Acrylic 半透明表面，契合 Windows 11 Fluent 视觉风格 |
| **Lynx** | 原生 DWM Acrylic 搭配 Lynx 品牌强调色与更高的 HeroUI 风格对比度 |
| **液态玻璃** | 自定义光学玻璃折射与实时背景 6 级 mip 模糊渲染器 |
| **空间界面** | 深色半透明玻璃面板搭配大范围投影 |
| **Material 3 表现力** | Material 色调表面层级配自适应强调色着色 |
| **便当网格** | 结构化高对比卡片表面，模块化分区清晰 |
| **极简** | 简洁半透明表面与细边框 |
| **终端 / 等宽** | 直角无圆角设计，适合等宽字体与开发环境 |

### 图标包、字体排版与动画

- **4 套内置图标包：** 可在 Windows Fluent、Solar、Lucide 与 Pixelarticons 之间切换。
- **Solar 双色定制：** 支持 `粗体`、`粗体双色`、`线性` 或 `线性双色` 风格，可通过内置取色器将第二层着色为当前颜色、强调色、Windows 蓝或任意自定义 RGB 颜色。
- **半透明玻璃上的 ClearType：** 内置打过补丁的 DirectWrite 与 Direct3D 11 GPUI crate，在 Acrylic 与玻璃背景上实现 3 倍 ClearType 滤波字形光栅化及平滑 GPU 滚动边缘渐隐。
- **灵活的字体与密度：** 可切换按语言适配的默认字体、Windows 系统界面字体（`Segoe UI Variable`）、任意已安装系统字体或自定义 `.ttf` / `.otf` / `.ttc` 字体文件，并搭配 `标准` 或 `紧凑` 密度。
- **可配置动效：** 打开动画可选 `无`、`Windows`、`淡入`、`滑动` 或 `交错`，速度支持 `利落`、`柔和` 或 `舒缓`。

---

## 实时编辑模式

直接在任意已打开的右键菜单中整理菜单项，无需独立配置编辑器或手动修改注册表。

<img src="./lynxmenu_live_edit.png" alt="LynxMenu 文件右键菜单与实时编辑模式" width="100%">

- **灵活触发方式：** 可选择按住 `Ctrl` 时在角落显示紧凑编辑胶囊（默认）、始终显示底部编辑栏、仅使用 `Ctrl+E` 快捷键，或完全禁用。
- **拖放式布局：** 在主菜单或任意子菜单内重排菜单项，并在子菜单与顶层之间自由移动操作。
- **自定义子菜单与隐藏：** 创建专属嵌套子菜单以归类低频工具，隐藏任意菜单项或顶部快捷操作按钮，并可随时重置布局定制。
- **配置文件存储：** 所有定制均以原子方式保存为 `config.json` 中的命名配置文件。

---

## 工作区与本地化

| 领域 | 功能特性 |
| --- | --- |
| **语言与 RTL** | 内置 13 种语言：英语、波斯语 (فارسی)、阿拉伯语 (العربية)、简体中文、繁体中文、西班牙语、法语、德语、日语、韩语、葡萄牙语、俄语和土耳其语，支持自动检测与完整 RTL 布局。 |
| **当前用户级钩子控制** | 干净地注册在 `HKCU` 下，无需管理员权限。可直接在设置或系统托盘中启用/禁用、安装/卸载外壳钩子或重启资源管理器。 |
| **便携模式与配置** | 安装版将设置保存在 `%APPDATA%\LynxMenu\config.json`；当在安装目录之外启动或同目录存在本地 `config.json` 时，自动以便携模式运行（将 `config.json` 保存在 `lynx-menu.exe` 旁）。 |
| **托盘与诊断** | 支持开机自启、启动时最小化到托盘、关闭到托盘，以及可开关的钩子调试日志（输出至 `%TEMP%\lynxmenu_hook.log`）。 |

---

## 安装

需要 **Windows 11 (`x64`)**。前往 [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest) 下载最新版本：

- **安装程序（推荐，`LynxMenu-<version>-Setup.exe`）：** 自解压安装向导，内置 `lynxmenu_hook.dll`，支持当前用户或所有用户安装、可选开机自启与钩子注册，并提供标准 Windows“应用和功能”卸载程序。
- **便携版（`LynxMenu-<version>-Portable.zip`）：** 独立压缩包（含 `lynx-menu.exe` 与 `lynxmenu_hook.dll`）。解压到任意可写目录后运行 `lynx-menu.exe`，在 **设置 → 集成** 中启用钩子即可。设置会自动保存在可执行文件旁。

### 安全、SmartScreen 与隐私

发布版二进制文件目前未进行代码签名，且 `lynxmenu_hook.dll` 会挂钩 `explorer.exe`，因此首次运行时 Windows SmartScreen 或杀毒软件启发式检测可能会发出警告。每个版本均通过 GitHub Actions 公开构建并附带 `.sha256` 校验文件，您也可以自行使用 `cargo build --release --workspace` 从源码构建。LynxMenu 不收集任何遥测数据，唯一的对外网络请求是可选的 GitHub Releases 更新检查（`api.github.com`），可在 **设置 → 集成** 中关闭。

> [!TIP]
> 右键点击时按住 `Ctrl` 键即可单次打开原生 Windows 11 菜单。LynxMenu 会在本次点击中跳过拦截，直接显示 Windows 默认菜单。

---

## 开发与架构

LynxMenu 使用 Rust（2024 edition）编写，结合 GPUI（`gpui-kit`）、自定义 HeroUI v3 组件层、打补丁的 Windows DirectWrite / D3D11 渲染 crate、Win32 COM / IAT 钩子以及命名管道 IPC。

| 路径 | 职责 |
| --- | --- |
| [`src/`](../src) | 常驻 GPUI 应用（`lynx-menu.exe`）：设置界面（`src/heroui/`）、弹出菜单、实时编辑模式、光学玻璃、隔离外壳宿主、任务栏菜单、系统托盘、多语言与内置安装程序 |
| [`crates/hook/`](../crates/hook) | 注入 `explorer.exe` 的极简 COM 加载 DLL（`lynxmenu_hook.dll`）：针对 `NtUserTrackPopupMenuEx`、`IUnknown_QueryService` 与 `CoCreateInstance` 的 IAT 钩子及防崩溃回退 |
| [`crates/protocol/`](../crates/protocol) | 共享 IPC 协议结构体、标签/分隔符清理辅助工具及 `HKCU` 注册表/CLSID 常量 |
| [`vendor/`](../vendor/README.md) | 经过修补的 `gpui_platform_windows` 与 `gpui_renderer_d3d11` crate，提供 Acrylic/玻璃上的 3 倍 ClearType 字形渲染与 GPU 滚动边缘渐隐 |
| [`scripts/`](../scripts/package-installer.ps1) | 打包脚本，编译 Release 二进制并生成 `dist/LynxMenu-<version>-Setup.exe`、`dist/LynxMenu-<version>-Portable.zip` 及 `.sha256` 校验文件 |

### 快速开始

需要 [Rust](https://rustup.rs/)（stable 工具链，MSVC 目标）以及 Visual Studio C++ Build Tools / Windows 11 SDK。

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

常用命令：

- `cargo test --workspace` 运行应用、协议与钩子 crate 的全部单元测试。
- `cargo build --release --workspace` 编译 `lynx-menu.exe` 与 `lynxmenu_hook.dll` 的优化 Release 二进制文件。
- `.\scripts\package-installer.ps1` 构建 Release 二进制并打包 `dist\LynxMenu-<version>-Setup.exe`、`dist\LynxMenu-<version>-Portable.zip` 及对应 `.sha256` 校验文件。

> [!NOTE]
> 钩子处于启用状态时，`explorer.exe` 会持有 `lynxmenu_hook.dll` 的文件句柄。修改 `crates/hook` 时，请先在 LynxMenu 中禁用或卸载钩子（或在重新构建前重命名旧 DLL）。

---

## 贡献与许可证

欢迎提交 Pull Request、主题创意、翻译和问题反馈：

- **核心与钩子：** Shell 兼容性改进、性能调优与 Windows 11 资源管理器边界情况处理。
- **主题、UI 与图标：** 新菜单主题、HeroUI 组件打磨与图标覆盖扩展。
- **翻译：** 在 [`src/i18n.rs`](../src/i18n.rs) 中改进现有翻译或新增语言（含完整 RTL 支持）。
- **问题反馈：** 通过 [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose) 提交错误报告、功能请求与翻译修正。

请参阅 [CONTRIBUTING.md](../CONTRIBUTING.md) 了解参与方式，遵守 [行为准则](../CODE_OF_CONDUCT.md)，并通过 [SECURITY.md](../SECURITY.md) 私下报告安全漏洞。

许可证：[GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE)。

### 第三方许可与致谢

- **Vendored GPUI Windows crates**（`vendor/gpui_platform_windows`、`vendor/gpui_renderer_d3d11`）：源自上游 [zed-industries/gpui](https://github.com/zed-industries/gpui)，采用 [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE) 许可。
- **Solar Icons**（`assets/icons/packs/solar/`）：由 480 Design 创作，采用 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 许可。
- **Pixelarticons**（`assets/icons/packs/pixelarticons/`）：由 Gerrit Halfmann（[halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)）创作，采用 MIT 许可。
- **Lucide Icons**（通过 `gpui-kit` 集成）：采用 [ISC License](https://lucide.dev/license) 许可。
- **Windows Fluent Icons**：在运行时直接从本地 Windows 11 安装（`FileExplorerExtensions`）加载，不在本仓库中重新分发。

---

<div align="center">

**© 2026 LynxMenu.**

</div>
