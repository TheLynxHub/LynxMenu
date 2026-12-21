<div align="center">

<br/>

<img height="112" alt="LynxMenu 로고" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Rust, GPUI, 그리고 충돌에 안전한 탐색기 훅으로 만든 빠르고 네이티브한 Windows 11 컨텍스트 메뉴 대체 앱.**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Discord 커뮤니티" height="30"></a>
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
  <b>한국어</b> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="LynxMenu 컨텍스트 메뉴 및 하위 메뉴" width="100%">

</div>

Windows 11은 우클릭 작업을 느린 XAML 플라이아웃과 구형 "더 많은 옵션 표시" 메뉴로 분리해 두었으며, 항목 순서 변경이나 테마 교체, 문제가 있는 셸 확장의 격리도 지원하지 않습니다. LynxMenu는 이를 GPU 가속 Rust + GPUI 팝업으로 대체하여 모든 셸 기능을 그대로 유지하면서 실시간 드래그 앤 드롭 편집과 8가지 비주얼 테마를 제공하고, 원할 때 언제든 기본 Windows 메뉴로 깔끔하게 되돌릴 수 있습니다.

**바로가기:** [성능 벤치마크](#성능-벤치마크) · [컨텍스트 메뉴 및 셸 통합](#컨텍스트-메뉴-및-셸-통합) · [테마, 아이콘 및 모션](#테마-아이콘-및-모션) · [실시간 편집 모드](#실시간-편집-모드) · [작업 공간 및 현지화](#작업-공간-및-현지화) · [설치](#설치) · [개발 및 아키텍처](#개발-및-아키텍처)

---

## 성능 벤치마크

LynxMenu는 탐색기 내부 메모리 부담을 최소화하면서 우클릭 메뉴를 즉시 열도록 설계되었습니다. Windows 11의 기본 `IContextMenu` 엔진(하위 메뉴 초기화 포함)과 비교한 릴리스 벤치마크에서 첫 우클릭 시 **2.2×~9.4× 더 빠르게** 열리고 핵심 작업을 **4.1×~24.3× 더 빠르게** 표시하며, 프로세스 내 훅 DLL 크기를 **0.27 MB**로 유지합니다.

<img src="./lynxmenu_benchmark.gif" alt="LynxMenu vs Windows 11 성능 벤치마크" width="100%">

> **테스트 환경:** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15.9 GB RAM · 신규 `--release` 빌드 (`commit 2beb2e3`). 비공개 Windows 11 XAML 플라이아웃이 아닌 Windows 공개 `IContextMenu` 엔진과 비교했습니다. LynxMenu 자체 핫 패스 코드는 클릭당 **0.6–1.0 ms**만 추가하며, 느린 자리 표시자 하위 메뉴(`WinRAR`, 기본 `새로 만들기`, `New+`, `액세스 권한 부여`)는 마우스를 올릴 때 지연 로드하고 캐시된 `새로 만들기 ›` 및 `보내기` 항목은 즉시 표시합니다.

---

## 컨텍스트 메뉴 및 셸 통합

LynxMenu는 `explorer.exe` 내부의 초경량 충돌 방지 훅 DLL과 상주 GPUI 데스크톱 프로세스를 Named Pipe IPC(`\\.\pipe\LynxMenu`)로 연결해 무거운 UI와 셸 작업을 탐색기 밖으로 완전히 분리합니다.

### 시스템 전역 지원 및 안전한 폴백

- **모든 탐색기 영역 지원:** 파일, 폴더, 폴더 배경, 바탕 화면, 드라이브, 표준 열기/저장 파일 대화 상자(`DefView`), 창 시스템 메뉴의 우클릭을 가로챕니다.
- **작업 표시줄 및 `Win+X` 메뉴:** Windows 11 작업 표시줄 우클릭 메뉴와 `Win+X` 빠른 링크 메뉴를 선택적으로 테마가 적용된 메뉴로 대체합니다.
- **즉시 우회 및 제외 규칙:** 우클릭할 때 `Ctrl` 키를 누르고 있으면 언제든 즉시 기본 Windows 메뉴가 열리며, 폴더별·프로세스별 제외 규칙을 설정해 특정 위치나 앱에서는 항상 기본 메뉴를 사용하도록 할 수 있습니다.
- **무충돌 설계:** `lynxmenu_hook.dll`의 모든 FFI 진입점은 `catch_unwind`로 감싸져 있어 오류, 시간 초과 또는 비활성화 상태에서 자동으로 Windows에 제어권을 넘깁니다.

### 격리된 셸 호스트 및 적응형 성능

- **별도 프로세스 셸 호스트:** 기존 COM 셸 확장, `ExplorerCommand` 처리기, 레지스트리 동사를 전용 보조 프로세스(사전 예열된 예비 워커 포함)에서 조회하므로 불안정한 서드파티 확장이 파일 탐색기를 멈추게 할 수 없습니다.
- **직접 `새로 만들기` 및 `보내기` 메뉴:** 설치된 파일 템플릿과 `보내기` / 이동식 드라이브 대상을 백그라운드 캐시로 직접 스캔해 느린 셸 열거 지연을 피합니다.
- **적응형 학습:** 최근 사용한 파일 형식을 자동 예열하고, 느린 하위 메뉴를 호버 시 지연 로드로 전환하며, 멈추는 처리기를 기억해 메뉴 반응 속도를 유지합니다.
- **키보드 우선 탐색:** 방향키 탐색, 중첩 하위 메뉴, 타이핑 선택, 사용자 지정 가능한 단축키 힌트(`끄기`, `밑줄`, `강조`, `키캡`)를 완벽히 지원합니다.

---

## 테마, 아이콘 및 모션

실시간 미리보기, 개별 불투명도 슬라이더, Windows 강조 색 연동(또는 사용자 지정 RGB 색조)으로 우클릭 팝업과 설정 창을 모두 원하는 대로 꾸밀 수 있습니다.

<img src="./lynxmenu_themes.png" alt="LynxMenu 테마 미리보기" width="100%">

<img src="./lynxmenu_appearance.png" alt="LynxMenu 모양 설정" width="100%">

### 8가지 내장 메뉴 테마

| 테마 | 표면 및 렌더링 스타일 |
| --- | --- |
| **Windows 11** | Windows 11 Fluent 스타일에 맞춘 네이티브 DWM Acrylic 반투명 표면 |
| **Lynx** | Lynx 브랜드 강조 색과 더 높은 HeroUI 스타일 대비를 적용한 네이티브 DWM Acrylic |
| **리퀴드 글래스** | 실시간 배경 위의 커스텀 광학 유리 굴절 및 6단계 mip 블러 렌더러 |
| **공간 UI** | 넓은 그림자가 적용된 깊이 있는 반투명 유리 패널 |
| **Material 3 Expressive** | 적응형 강조 색조가 적용된 Material 톤 표면 계층 |
| **벤토 그리드** | 깔끔한 모듈형 구획의 구조적 고대비 카드 표면 |
| **미니멀** | 얇은 테두리의 단순한 반투명 표면 |
| **터미널 / 모노** | 고정폭 글꼴과 개발자 환경에 맞춘 직각 모서리 디자인 |

### 아이콘 팩, 타이포그래피 및 애니메이션

- **4가지 내장 아이콘 팩:** Windows Fluent, Solar, Lucide, Pixelarticons 중에서 선택할 수 있습니다.
- **Solar 듀오톤 사용자 지정:** `볼드`, `볼드 듀오톤`, `리니어`, `리니어 듀오톤` 스타일을 선택하고 내장 색상 선택기로 보조 레이어를 현재 색상, 강조 색, Windows 파란색 또는 사용자 지정 RGB 색상으로 설정할 수 있습니다.
- **반투명 유리 위의 ClearType:** 패치된 DirectWrite 및 Direct3D 11 GPUI 크레이트를 포함하여 Acrylic 및 유리 배경에서도 3배 ClearType 필터 글리프 렌더링과 부드러운 GPU 알파 스크롤 가장자리 페이드를 구현합니다.
- **유연한 글꼴 및 밀도:** 언어별 기본 글꼴, Windows 시스템 UI(`Segoe UI Variable`), 설치된 시스템 글꼴, 사용자 지정 `.ttf` / `.otf` / `.ttc` 파일 간 전환이 가능하며 `표준` 또는 `좁게` 밀도를 지원합니다.
- **사용자 지정 모션:** 열기 애니메이션을 `없음`, `Windows`, `페이드`, `슬라이드`, `계단식` 중에서, 속도를 `빠름`, `부드럽게`, `여유롭게` 중에서 선택할 수 있습니다.

---

## 실시간 편집 모드

별도의 설정 편집기나 수동 레지스트리 수정 없이 열려 있는 우클릭 메뉴 안에서 바로 항목을 정리하세요.

<img src="./lynxmenu_live_edit.png" alt="LynxMenu 파일 컨텍스트 메뉴 및 실시간 편집 모드" width="100%">

- **유연한 실행 방식:** `Ctrl` 키를 누를 때 모서리에 작은 편집 알약 버튼 표시(기본값), 항상 보이는 하단 표시줄, `Ctrl+E` 단축키 전용, 또는 완전 비활성화 중 선택할 수 있습니다.
- **드래그 앤 드롭 배치:** 기본 메뉴나 하위 메뉴 내부에서 항목 순서를 바꾸고, 하위 메뉴와 최상위 메뉴 간에 작업을 자유롭게 이동할 수 있습니다.
- **사용자 지정 하위 메뉴 및 숨기기:** 자주 쓰지 않는 도구를 묶는 중첩 하위 메뉴를 만들고, 항목이나 상단 빠른 작업 버튼을 숨기며, 언제든 레이아웃을 초기화할 수 있습니다.
- **프로필 저장:** 사용자 지정 내용은 `config.json`의 이름 지정 프로필에 원자적으로 저장됩니다.

---

## 작업 공간 및 현지화

| 영역 | 기능 |
| --- | --- |
| **언어 및 RTL** | 13개 언어 내장: 영어, 페르시아어 (فارسی), 아랍어 (العربية), 중국어 간체, 중국어 번체, 스페인어, 프랑스어, 독일어, 일본어, 한국어, 포르투갈어, 러시아어, 튀르키예어. 자동 언어 감지 및 완전한 RTL 레이아웃을 지원합니다. |
| **사용자별 훅 제어** | 관리자 권한 없이 `HKCU`에 깔끔하게 등록됩니다. 설정 또는 시스템 트레이에서 바로 활성화/비활성화, 훅 설치/제거, 탐색기 재시작이 가능합니다. |
| **포터블 및 설정** | 설치 버전은 `%APPDATA%\LynxMenu\config.json`에 설정을 저장하며, 설치 폴더 밖에서 실행하거나 옆에 로컬 `config.json`이 있으면 자동으로 포터블 모드로 동작해 `lynx-menu.exe` 옆에 저장합니다. |
| **트레이 및 진단** | Windows 시작 시 자동 실행, 트레이로 최소화 시작, 트레이로 닫기, 그리고 `%TEMP%\lynxmenu_hook.log`에 기록되는 전환형 훅 디버그 로그를 제공합니다. |

---

## 설치

**Windows 11 (`x64`)**이 필요합니다. [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest)에서 최신 버전을 다운로드하세요.

- **설치 프로그램(권장, `LynxMenu-<version>-Setup.exe`):** `lynxmenu_hook.dll`이 내장된 자체 압축 해제 설치 마법사. 현재 사용자 또는 모든 사용자 설치, 시작 프로그램 및 훅 등록 옵션, 표준 Windows 앱 및 기능 제거 프로그램을 제공합니다.
- **포터블(`LynxMenu-<version>-Portable.zip`):** 독립 실행 압축 파일(`lynx-menu.exe` 및 `lynxmenu_hook.dll`). 쓰기 가능한 폴더에 압축을 풀고 `lynx-menu.exe`를 실행한 뒤 **설정 → 통합**에서 훅을 활성화하세요. 설정은 실행 파일 옆에 자동 저장됩니다.

### 보안, SmartScreen 및 개인정보 보호

릴리스 바이너리는 현재 코드 서명이 되어 있지 않고 `lynxmenu_hook.dll`이 `explorer.exe`에 후킹되므로 첫 실행 시 Windows SmartScreen이나 백신 휴리스틱 경고가 표시될 수 있습니다. 모든 릴리스는 `.sha256` 체크섬과 함께 GitHub Actions에서 공개 빌드되며, `cargo build --release --workspace`로 소스에서 직접 빌드할 수도 있습니다. LynxMenu는 어떠한 원격 측정 데이터도 수집하지 않습니다. 유일한 외부 네트워크 요청은 선택적 GitHub Releases 업데이트 확인(`api.github.com`)이며 **설정 → 통합**에서 끌 수 있습니다.

> [!TIP]
> 한 번만 기본 Windows 11 메뉴를 열려면 `Ctrl` 키를 누른 채 우클릭하세요. LynxMenu가 해당 클릭만 우회하여 Windows 기본 메뉴를 표시합니다.

---

## 개발 및 아키텍처

LynxMenu는 Rust(2024 edition)로 작성되었으며 GPUI(`gpui-kit`), 커스텀 HeroUI v3 컴포넌트 레이어, 패치된 Windows DirectWrite / D3D11 렌더링 크레이트, Win32 COM / IAT 훅, Named Pipe IPC를 사용합니다.

| 경로 | 역할 |
| --- | --- |
| [`src/`](../src) | 상주 GPUI 앱(`lynx-menu.exe`): 설정 UI(`src/heroui/`), 팝업 메뉴, 실시간 편집 모드, 광학 유리, 격리 셸 호스트, 작업 표시줄 메뉴, 트레이, 다국어, 내장 설치 프로그램 |
| [`crates/hook/`](../crates/hook) | `explorer.exe` 내부에 COM으로 로드되는 초경량 DLL(`lynxmenu_hook.dll`): 충돌 안전 폴백을 갖춘 `NtUserTrackPopupMenuEx`, `IUnknown_QueryService`, `CoCreateInstance` IAT 패치 |
| [`crates/protocol/`](../crates/protocol) | 공유 IPC 프로토콜 구조체, 라벨/구분선 정리 도우미, `HKCU` 레지스트리/CLSID 상수 |
| [`vendor/`](../vendor/README.md) | Acrylic/유리 위 3배 ClearType 글리프 렌더링과 GPU 스크롤 가장자리 페이드를 위해 패치된 `gpui_platform_windows` 및 `gpui_renderer_d3d11` 크레이트 |
| [`scripts/`](../scripts/package-installer.ps1) | 릴리스 바이너리를 빌드하고 `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip`, `.sha256` 체크섬을 패키징하는 스크립트 |

### 빠른 시작

[Rust](https://rustup.rs/)(stable 툴체인, MSVC 타깃)와 Visual Studio C++ Build Tools / Windows 11 SDK가 필요합니다.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

유용한 명령어:

- `cargo test --workspace` 앱, 프로토콜, 훅 크레이트 전반의 단위 테스트를 실행합니다.
- `cargo build --release --workspace` `lynx-menu.exe`와 `lynxmenu_hook.dll`의 최적화된 릴리스 바이너리를 컴파일합니다.
- `.\scripts\package-installer.ps1` 릴리스 바이너리를 빌드하고 `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip` 및 `.sha256` 체크섬을 패키징합니다.

> [!NOTE]
> 훅이 활성화된 동안 `explorer.exe`가 `lynxmenu_hook.dll`의 파일 핸들을 점유합니다. `crates/hook`을 수정해 다시 빌드할 때는 LynxMenu에서 훅을 비활성화하거나 제거한 뒤(또는 기존 DLL 이름을 바꾼 뒤) 진행하세요.

---

## 기여 및 라이선스

Pull Request, 테마 아이디어, 번역, 버그 리포트를 환영합니다.

- **코어 및 훅:** 셸 호환성 개선, 성능 튜닝, Windows 11 탐색기 엣지 케이스 대응.
- **테마, UI 및 아이콘:** 새로운 메뉴 테마, HeroUI 컴포넌트 개선, 아이콘 확장.
- **번역:** [`src/i18n.rs`](../src/i18n.rs)의 기존 번역 개선 또는 새 언어 추가(완전한 RTL 지원 포함).
- **이슈:** 버그 리포트, 기능 요청, 번역 수정은 [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose)를 이용해 주세요.

시작하려면 [CONTRIBUTING.md](../CONTRIBUTING.md)를 읽고 [행동 강령](../CODE_OF_CONDUCT.md)을 준수해 주세요. 보안 취약점의 비공개 제보는 [SECURITY.md](../SECURITY.md)를 참고하세요.

라이선스: [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE).

### 서드파티 라이선스 및 크레딧

- **Vendored GPUI Windows 크레이트**(`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`): 업스트림 [zed-industries/gpui](https://github.com/zed-industries/gpui), [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE) 라이선스.
- **Solar Icons**(`assets/icons/packs/solar/`): 480 Design 제작, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 라이선스.
- **Pixelarticons**(`assets/icons/packs/pixelarticons/`): Gerrit Halfmann([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)) 제작, MIT 라이선스.
- **Lucide Icons**(`gpui-kit` 포함): [ISC License](https://lucide.dev/license).
- **Windows Fluent Icons**: 실행 시 로컬 Windows 11 설치(`FileExplorerExtensions`)에서 로드되며 본 저장소에 재배포되지 않습니다.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
