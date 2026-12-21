<div align="center">

<br/>

<img height="112" alt="LynxMenu 標誌" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**快速、原生的 Windows 11 右鍵選單取代工具，以 Rust、GPUI 與防當機檔案總管掛鉤打造。**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Discord 社群" height="30"></a>
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="README.fa.md">فارسی</a> ·
  <a href="README.ar.md">العربية</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <b>繁體中文</b> ·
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

<img src="./lynxmenu_screenshot.png" alt="LynxMenu 右鍵選單與子選單" width="100%">

</div>

Windows 11 將右鍵動作拆分在緩慢的 XAML 彈出選單與舊版「顯示其他選項」選單之間，既不能重新排序項目或切換佈景主題，也無法隔離異常的外殼延伸模組。LynxMenu 以 GPU 加速的 Rust + GPUI 彈出選單取而代之：完整保留系統外殼功能，加入即時拖放編輯與 8 款視覺佈景主題，並可隨時無縫切回 Windows 原生選單。

**快速前往：** [效能基準測試](#效能基準測試) · [右鍵選單與外殼整合](#右鍵選單與外殼整合) · [佈景主題、圖示與動態效果](#佈景主題圖示與動態效果) · [即時編輯模式](#即時編輯模式) · [工作區與在地化](#工作區與在地化) · [安裝](#安裝) · [開發與架構](#開發與架構)

---

## 效能基準測試

LynxMenu 專為即時開啟右鍵選單與極低的檔案總管記憶體開銷而設計。在 Release 版本對比 Windows 11 經典 `IContextMenu` 引擎（含子選單初始化）的基準測試中，首次右鍵開啟速度加快 **2.2× 至 9.4×**，核心動作顯示速度加快 **4.1× 至 24.3×**，同時處理程序內的掛鉤 DLL 僅佔 **0.27 MB**。

<img src="./lynxmenu_benchmark.gif" alt="LynxMenu 與 Windows 11 效能基準對比" width="100%">

> **測試環境：** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15.9 GB RAM · 全新 `--release` 建置 (`commit 2beb2e3`)。對比對象為 Windows 公開的 `IContextMenu` 引擎（非私有的 Windows 11 XAML 飛出選單）。LynxMenu 本身的熱路徑程式碼每次點擊僅增加 **0.6–1.0 ms**；較慢的預留子選單（`WinRAR`、原生 `新增`、`New+`、`授與存取權`）會在游標懸停時延遲載入，而快取的 `新增 ›` 與 `傳送到` 項目會立即呈現。

---

## 右鍵選單與外殼整合

LynxMenu 將 `explorer.exe` 內極精巧且防當機的掛鉤 DLL 與常駐 GPUI 桌面處理程序透過命名管線 IPC（`\\.\pipe\LynxMenu`）連接，讓繁重的 UI 與外殼查詢完全脫離檔案總管。

### 全系統涵蓋與安全回退

- **涵蓋所有檔案總管介面：** 攔截檔案、資料夾、資料夾空白處、桌面、磁碟機、標準開啟/儲存檔案對話方塊（`DefView`）以及視窗系統選單上的右鍵點擊。
- **工作列與 `Win+X` 選單：** 可選啟用套用佈景主題的 Windows 11 工作列右鍵選單與 `Win+X` 快速連結選單取代介面。
- **即時略過與排除規則：** 右鍵點擊時按住 `Ctrl` 即可立即開啟 Windows 原生選單，亦可設定個別資料夾或處理程序的排除規則，讓特定位置或應用程式始終使用原生選單。
- **零當機設計：** `lynxmenu_hook.dll` 中的每個 FFI 進入點均以 `catch_unwind` 包覆，遇任何錯誤、逾時或停用狀態皆會自動交還控制權給 Windows。

### 隔離外殼主機與自適應效能

- **獨立處理程序外殼主機：** 經典 COM 外殼延伸模組、`ExplorerCommand` 處理常式與登錄檔動詞皆在專用輔助處理程序（附預熱備用工作程序）中查詢，異常的第三方延伸模組絕不會卡死檔案總管。
- **直連 `新增` 與 `傳送到` 選單：** 透過背景快取直接掃描已安裝的檔案範本與 `傳送到` / 可卸除磁碟機目標，避免緩慢的外殼列舉延遲。
- **自適應學習：** 自動預熱近期使用的檔案類型，將較慢的子選單切換為懸停延遲載入，並記住卡住的處理常式以保持選單流暢。
- **鍵盤優先導覽：** 完整支援方向鍵導覽、多層子選單、鍵入選取與可自訂的快速鍵提示（`關閉`、`底線`、`強調色` 或 `按鍵膠囊`）。

---

## 佈景主題、圖示與動態效果

即時預覽並自訂右鍵彈出選單與設定視窗，支援獨立透明度滑桿與 Windows 強調色自適應（或自訂 RGB 色調）。

<img src="./lynxmenu_themes.png" alt="LynxMenu 佈景主題展示" width="100%">

<img src="./lynxmenu_appearance.png" alt="LynxMenu 外觀設定" width="100%">

### 8 款內建選單佈景主題

| 佈景主題 | 表面與算繪風格 |
| --- | --- |
| **Windows 11** | 原生 DWM Acrylic 半透明表面，契合 Windows 11 Fluent 風格 |
| **Lynx** | 原生 DWM Acrylic 搭配 Lynx 品牌強調色與更高的 HeroUI 風格對比度 |
| **液態玻璃** | 自訂光學玻璃折射與即時背景 6 階 mip 模糊算繪器 |
| **空間介面** | 深色半透明玻璃面板搭配大範圍陰影 |
| **Material 3 表現力** | Material 色調表面層級搭配自適應強調色著色 |
| **便當網格** | 結構化高對比卡片表面與俐落模組分隔 |
| **極簡** | 簡潔半透明表面與細邊框 |
| **終端 / 等寬** | 直角無圓角設計，適合等寬字體與開發環境 |

### 圖示包、字型排版與動畫

- **4 套內建圖示包：** 可於 Windows Fluent、Solar、Lucide 與 Pixelarticons 之間選擇。
- **Solar 雙色自訂：** 支援 `粗體`、`粗體雙色`、`線性` 或 `線性雙色` 樣式，並可透過內建調色盤將第二層設為目前色彩、強調色、Windows 藍或任意自訂 RGB 色彩。
- **半透明玻璃上的 ClearType：** 內含修補過的 DirectWrite 與 Direct3D 11 GPUI crate，於 Acrylic 與玻璃背景上提供 3 倍 ClearType 濾波字形光柵化及平滑 GPU 捲動邊緣淡出。
- **彈性的字型與密度：** 可切換依語言最佳化的預設字型、Windows 系統 UI 字型（`Segoe UI Variable`）、任意已安裝系統字型或自訂 `.ttf` / `.otf` / `.ttc` 字型檔，並搭配 `標準` 或 `緊湊` 密度。
- **可調式動態效果：** 開啟動畫支援 `無`、`Windows`、`淡入`、`滑動` 或 `交錯`，速度可選 `俐落`、`流暢` 或 `舒緩`。

---

## 即時編輯模式

直接在任何開啟中的右鍵選單裡整理項目，無須另開設定編輯器或手動修改登錄檔。

<img src="./lynxmenu_live_edit.png" alt="LynxMenu 檔案右鍵選單與即時編輯模式" width="100%">

- **彈性觸發方式：** 可設為按住 `Ctrl` 時於角落顯示精巧編輯膠囊（預設）、固定顯示於底部列、僅透過 `Ctrl+E` 快速鍵觸發，或完全停用。
- **拖放式版面配置：** 於主選單或任意子選單內重新排序項目，並可在子選單與頂層之間移動動作。
- **自訂子選單與隱藏：** 建立專屬巢狀子選單來歸類少用工具，隱藏任意選單項目或頂部快速動作按鈕，並可隨時重設版面自訂。
- **設定檔儲存：** 自訂內容會以原子寫入方式儲存在 `config.json` 的具名設定檔中。

---

## 工作區與在地化

| 面向 | 功能特色 |
| --- | --- |
| **語言與 RTL** | 內建 13 種語言：英語、波斯語 (فارسی)、阿拉伯語 (العربية)、簡體中文、繁體中文、西班牙語、法語、德語、日語、韓語、葡萄牙語、俄語與土耳其語，支援自動偵測與完整 RTL 版面。 |
| **使用者層級掛鉤控制** | 乾淨註冊於 `HKCU` 下，無須系統管理員權限。可直接從設定或系統匣啟用/停用、安裝/解除安裝外殼掛鉤或重新啟動檔案總管。 |
| **可攜模式與設定** | 安裝版會將設定儲存於 `%APPDATA%\LynxMenu\config.json`；於安裝資料夾外啟動或同目錄存在本機 `config.json` 時，則自動以可攜模式運作（將 `config.json` 存於 `lynx-menu.exe` 旁）。 |
| **系統匣與診斷** | 支援開機自動啟動、啟動時最小化至系統匣、關閉至系統匣，以及可切換的掛鉤除錯記錄（寫入 `%TEMP%\lynxmenu_hook.log`）。 |

---

## 安裝

需要 **Windows 11 (`x64`)**。請從 [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest) 下載最新版本：

- **安裝程式（推薦，`LynxMenu-<version>-Setup.exe`）：** 自解壓安裝精靈，內嵌 `lynxmenu_hook.dll`，支援目前使用者或所有使用者安裝、可選開機啟動與掛鉤註冊，並提供標準 Windows「應用程式與功能」解除安裝程式。
- **可攜版（`LynxMenu-<version>-Portable.zip`）：** 獨立封存檔（含 `lynx-menu.exe` 與 `lynxmenu_hook.dll`）。解壓至任意可寫資料夾後執行 `lynx-menu.exe`，再於 **設定 → 整合** 中啟用掛鉤。設定會自動儲存於執行檔旁。

### 安全性、SmartScreen 與隱私權

釋出版本的執行檔目前尚未進行數位簽章，且 `lynxmenu_hook.dll` 會掛鉤 `explorer.exe`，因此首次執行時 Windows SmartScreen 或防毒軟體啟發式偵測可能會顯示警告。每個版本皆透過 GitHub Actions 公開建置並附上 `.sha256` 雜湊檔，您也可以自行使用 `cargo build --release --workspace` 從原始碼編譯。LynxMenu 不收集任何遙測資料，唯一的對外網路連線僅為可選的 GitHub Releases 更新檢查（`api.github.com`），可在 **設定 → 整合** 中關閉。

> [!TIP]
> 右鍵點擊時按住 `Ctrl` 鍵即可單次開啟原本的 Windows 11 選單。LynxMenu 會在該次點擊略過攔截，讓 Windows 顯示預設選單。

---

## 開發與架構

LynxMenu 使用 Rust（2024 edition）開發，結合 GPUI（`gpui-kit`）、自訂 HeroUI v3 元件層、修補版 Windows DirectWrite / D3D11 算繪 crate、Win32 COM / IAT 掛鉤與命名管線 IPC。

| 路徑 | 職責 |
| --- | --- |
| [`src/`](../src) | 常駐 GPUI 應用程式（`lynx-menu.exe`）：設定介面（`src/heroui/`）、彈出選單、即時編輯模式、光學玻璃、隔離外殼主機、工作列選單、系統匣、多語系與內建安裝程式 |
| [`crates/hook/`](../crates/hook) | 於 `explorer.exe` 內透過 COM 載入的精簡 DLL（`lynxmenu_hook.dll`）：針對 `NtUserTrackPopupMenuEx`、`IUnknown_QueryService` 與 `CoCreateInstance` 的 IAT 掛鉤與防當機回退 |
| [`crates/protocol/`](../crates/protocol) | 共用 IPC 通訊協定結構、標籤/分隔線清理輔助工具以及 `HKCU` 登錄檔/CLSID 常數 |
| [`vendor/`](../vendor/README.md) | 修補版 `gpui_platform_windows` 與 `gpui_renderer_d3d11` crate，實現 Acrylic/玻璃上的 3 倍 ClearType 字形算繪與 GPU 捲動邊緣淡出 |
| [`scripts/`](../scripts/package-installer.ps1) | 打包指令碼，建置 Release 執行檔並封裝 `dist/LynxMenu-<version>-Setup.exe`、`dist/LynxMenu-<version>-Portable.zip` 與 `.sha256` 雜湊檔 |

### 快速開始

需要 [Rust](https://rustup.rs/)（stable 工具鏈、MSVC 目標）與 Visual Studio C++ Build Tools / Windows 11 SDK。

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

常用指令：

- `cargo test --workspace` 執行應用程式、通訊協定與掛鉤 crate 的單元測試。
- `cargo build --release --workspace` 編譯 `lynx-menu.exe` 與 `lynxmenu_hook.dll` 的最佳化 Release 執行檔。
- `.\scripts\package-installer.ps1` 建置 Release 執行檔並打包 `dist\LynxMenu-<version>-Setup.exe`、`dist\LynxMenu-<version>-Portable.zip` 與其 `.sha256` 雜湊檔。

> [!NOTE]
> 掛鉤啟用期間，`explorer.exe` 會鎖定 `lynxmenu_hook.dll`。開發 `crates/hook` 時，請先在 LynxMenu 中停用或解除安裝掛鉤（或於重新建置前重新命名舊 DLL）。

---

## 貢獻與授權

歡迎提交 Pull Request、佈景主題點子、翻譯與錯誤回報：

- **核心與掛鉤：** 外殼相容性改善、效能調校與 Windows 11 檔案總管邊界案例處理。
- **佈景主題、UI 與圖示：** 新選單佈景主題、HeroUI 元件打磨與圖示涵蓋擴充。
- **翻譯：** 於 [`src/i18n.rs`](../src/i18n.rs) 改進現有翻譯或新增語言（含完整 RTL 支援）。
- **問題回報：** 透過 [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose) 回報錯誤、提出功能建議與修正翻譯。

請先閱讀 [CONTRIBUTING.md](../CONTRIBUTING.md)，遵守 [行為準則](../CODE_OF_CONDUCT.md)，並參考 [SECURITY.md](../SECURITY.md) 私下回報安全性弱點。

授權條款：[GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE)。

### 第三方授權與致謝

- **Vendored GPUI Windows crates**（`vendor/gpui_platform_windows`、`vendor/gpui_renderer_d3d11`）：源自上游 [zed-industries/gpui](https://github.com/zed-industries/gpui)，採 [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE) 授權。
- **Solar Icons**（`assets/icons/packs/solar/`）：由 480 Design 製作，採 [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 授權。
- **Pixelarticons**（`assets/icons/packs/pixelarticons/`）：由 Gerrit Halfmann（[halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)）製作，採 MIT 授權。
- **Lucide Icons**（透過 `gpui-kit` 內附）：採 [ISC License](https://lucide.dev/license) 授權。
- **Windows Fluent Icons**：於執行時期從本機 Windows 11 安裝（`FileExplorerExtensions`）載入，未於本儲存庫重新散佈。

---

<div align="center">

**© 2026 LynxMenu.**

</div>
