<div align="center">

<br/>

<img height="112" alt="LynxMenu ロゴ" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Rust、GPUI、クラッシュ安全な Explorer フックで構築された、高速・ネイティブな Windows 11 コンテキストメニュー代替アプリ。**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Discord コミュニティ" height="30"></a>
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
  <b>日本語</b> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <a href="README.tr.md">Türkçe</a>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="LynxMenu コンテキストメニューとサブメニュー" width="100%">

</div>

Windows 11 では右クリック操作が重い XAML フライアウトと旧来の「その他のオプションを表示」メニューに分断されており、項目の並べ替えやテーマ変更、不具合のあるシェル拡張の隔離もできません。LynxMenu はこれを GPU アクセラレーション対応の Rust + GPUI ポップアップに置き換え、シェルの全アクションを維持したままライブドラッグ＆ドロップ編集と 8 種類のビジュアルテーマを追加し、必要なときはいつでも Windows 標準メニューへ安全にフォールバックできます。

**目次：** [パフォーマンスベンチマーク](#パフォーマンスベンチマーク) · [コンテキストメニューとシェル統合](#コンテキストメニューとシェル統合) · [テーマ・アイコン・モーション](#テーマアイコンモーション) · [ライブ編集モード](#ライブ編集モード) · [ワークスペースとローカライズ](#ワークスペースとローカライズ) · [インストール](#インストール) · [開発とアーキテクチャ](#開発とアーキテクチャ)

---

## パフォーマンスベンチマーク

LynxMenu は Explorer 内のメモリ消費を最小限に抑えながら、右クリックを瞬時に開くよう設計されています。Windows 11 の従来型 `IContextMenu` エンジン（サブメニュー初期化込み）と比較したリリースベンチマークでは、初回右クリックで **2.2×〜9.4× 高速** に開き、主要アクションを **4.1×〜24.3× 高速** に表示しながら、インプロセスフック DLL のメモリ占有を **0.27 MB** に抑えています。

<img src="./lynxmenu_benchmark.gif" alt="LynxMenu と Windows 11 のパフォーマンスベンチマーク比較" width="100%">

> **テスト環境：** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15.9 GB RAM · 新規 `--release` ビルド (`commit 2beb2e3`)。比較対象は Windows の公開 `IContextMenu` エンジン（非公開の Windows 11 XAML フライアウトではありません）。LynxMenu 自身のホットパス処理は 1 クリックあたり **0.6–1.0 ms** のみ。重いプレースホルダーサブメニュー（`WinRAR`、標準 `新規作成`、`New+`、`アクセスを許可する`）はホバー時に遅延読み込みし、キャッシュ済みの `新規作成 ›` と `送る` は即座に表示します。

---

## コンテキストメニューとシェル統合

LynxMenu は `explorer.exe` 内の極小かつクラッシュ安全なフック DLL と、常駐 GPUI デスクトッププロセスを名前付きパイプ IPC（`\\.\pipe\LynxMenu`）で連携させ、重い UI やシェル処理を Explorer の外に完全分離します。

### システム全体のカバーと安全なフォールバック

- **Explorer のあらゆる箇所に対応：** ファイル、フォルダー、フォルダー背景、デスクトップ、ドライブ、標準の開く/保存ダイアログ（`DefView`）、ウィンドウシステムメニューでの右クリックをフックします。
- **タスクバーと `Win+X` メニュー：** Windows 11 タスクバーの右クリックメニューや `Win+X` クイックリンクメニューを、オプションでテーマ対応メニューに置き換えられます。
- **即時バイパスと除外設定：** 右クリック時に `Ctrl` キーを押したままにすればいつでも Windows 標準メニューを直接開けるほか、フォルダー単位・プロセス単位の除外ルールで特定の場所やアプリを常に標準メニューにできます。
- **クラッシュゼロ設計：** `lynxmenu_hook.dll` の全 FFI エントリーポイントは `catch_unwind` で保護され、エラー・タイムアウト・無効化時には自動的に Windows へ制御を返します。

### 隔離シェルホストと適応型パフォーマンス

- **プロセス外シェルホスト：** 従来の COM シェル拡張、`ExplorerCommand` ハンドラー、レジストリ動詞は専用のヘルパープロセス（事前ウォーム済み予備ワーカー付き）で照会するため、不具合のあるサードパーティ拡張がエクスプローラーをフリーズさせることはありません。
- **ダイレクトな `新規作成` と `送る` メニュー：** インストール済みファイルテンプレートや `送る` / リムーバブルドライブ先をバックグラウンドキャッシュで直接スキャンし、遅いシェル列挙を回避します。
- **適応学習：** 最近使ったファイル種別を自動ウォームし、遅いサブメニューをホバー遅延読み込みへ切り替え、ハングするハンドラーを記憶して応答性を保ちます。
- **キーボードファースト操作：** 矢印キーによる完全ナビゲーション、多層サブメニュー、タイプ選択、カスタマイズ可能なアクセスキー表示（`オフ`、`下線`、`アクセント`、`キーキャップ`）に対応します。

---

## テーマ・アイコン・モーション

リアルタイムプレビュー、個別の不透明度スライダー、Windows アクセントカラー連動（またはカスタム RGB ティント）を使って、右クリックメニューと設定ウィンドウの両方をカスタマイズできます。

<img src="./lynxmenu_themes.png" alt="LynxMenu テーマ一覧" width="100%">

<img src="./lynxmenu_appearance.png" alt="LynxMenu 外観設定" width="100%">

### 8 種類の内蔵メニューテーマ

| テーマ | サーフェスとレンダリングスタイル |
| --- | --- |
| **Windows 11** | Windows 11 Fluent デザインに調和するネイティブ DWM Acrylic 半透明サーフェス |
| **Lynx** | ネイティブ DWM Acrylic に Lynx ブランドアクセントと高めの HeroUI 風コントラストを適用 |
| **リキッドグラス** | ライブ背景に対する独自光学ガラス屈折＆ 6 段階 mip ブラーレンダラー |
| **空間UI** | 奥行きのある半透明ガラスパネルと広めのドロップシャドウ |
| **Material 3 Expressive** | 適応アクセント着色を備えた Material トーナルサーフェス階層 |
| **ベントーグリッド** | 明快なモジュール分割を備えた構造的高コントラストカードサーフェス |
| **ミニマル** | 細い枠線のシンプルな半透明サーフェス |
| **ターミナル / 等幅** | 等幅フォントや開発者環境向けの角丸なしデザイン |

### アイコンパック・タイポグラフィ・アニメーション

- **4 種類の内蔵アイコンパック：** Windows Fluent、Solar、Lucide、Pixelarticons から選択可能。
- **Solar デュオトーン設定：** `ボールド`、`ボールド・デュオトーン`、`リニア`、`リニア・デュオトーン` を選べ、内蔵カラーピッカーでセカンダリレイヤーを現在の色、アクセント、Windows ブルー、または任意の RGB カラーに着色できます。
- **半透明ガラス上の ClearType：** パッチ適用済みの DirectWrite / Direct3D 11 GPUI クレートを搭載し、Acrylic やガラス背景上でも 3 倍 ClearType フィルタリング文字描画と滑らかな GPU アルファスクロール端フェードを実現。
- **柔軟なタイポグラフィと密度：** 言語別デフォルト、Windows システム UI（`Segoe UI Variable`）、インストール済みシステムフォント、カスタム `.ttf` / `.otf` / `.ttc` フォントを切り替えでき、密度は `標準` または `コンパクト` を選択可能。
- **カスタマイズ可能なモーション：** 開くアニメーションは `なし`、`Windows`、`フェード`、`スライド`、`順次表示`、速度は `キビキビ`、`スムーズ`、`リラックス` から選べます。

---

## ライブ編集モード

別画面の設定エディターや手動のレジストリ編集なしで、開いている右クリックメニューから直接項目を整理できます。

<img src="./lynxmenu_live_edit.png" alt="LynxMenu ファイルコンテキストメニューとライブ編集モード" width="100%">

- **柔軟な起動方法：** `Ctrl` キー押下中に隅へ表示するコンパクトなピル（既定）、常時表示フッター行、`Ctrl+E` ショートカットのみ、または完全無効化から選択可能。
- **ドラッグ＆ドロップ配置：** ルートメニューや任意のサブメニュー内で項目を並べ替え、サブメニューとトップレベル間で自由に移動できます。
- **カスタムサブメニューと非表示：** 頻度の低いツールをまとめる独自サブメニューを作成したり、任意の項目や上部のクイックアクションボタンを非表示にしたり、いつでもレイアウトをリセットできます。
- **プロファイル保存：** カスタマイズ内容は `config.json` 内の名前付きプロファイルへアトミックに保存されます。

---

## ワークスペースとローカライズ

| 分野 | 機能 |
| --- | --- |
| **言語と RTL** | 13 言語を内蔵（英語、ペルシア語 (فارسی)、アラビア語 (العربية)、簡体字中国語、繁体字中国語、スペイン語、フランス語、ドイツ語、日本語、韓国語、ポルトガル語、ロシア語、トルコ語）。自動検出と完全な RTL レイアウトに対応。 |
| **ユーザー単位のフック制御** | 管理者権限なしで `HKCU` にクリーン登録。設定画面やタスクトレイから直接、有効/無効の切り替え、フックのインストール/アンインストール、Explorer の再起動が可能。 |
| **ポータブル動作と設定** | インストール版は `%APPDATA%\LynxMenu\config.json` に保存。インストールフォルダー外で起動した場合や同階層に `config.json` がある場合は自動的にポータブル動作し、`lynx-menu.exe` の横に保存されます。 |
| **トレイと診断** | Windows 起動時の自動起動、トレイへ最小化起動、トレイへ閉じる設定、および `%TEMP%\lynxmenu_hook.log` へ出力する切り替え式フックデバッグログを搭載。 |

---

## インストール

**Windows 11 (`x64`)** が必要です。[GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest) から最新版をダウンロードしてください：

- **インストーラー（推奨、`LynxMenu-<version>-Setup.exe`）：** `lynxmenu_hook.dll` を内蔵した自己展開セットアップウィザード。ユーザー単位または全ユーザーインストール、自動起動・フック登録オプション、標準の Windows「アプリと機能」アンインストーラーを備えています。
- **ポータブル版（`LynxMenu-<version>-Portable.zip`）：** 単体アーカイブ（`lynx-menu.exe` と `lynxmenu_hook.dll`）。書き込み可能な任意フォルダーに展開し、`lynx-menu.exe` を起動して **設定 → 統合** からフックを有効にしてください。設定は実行ファイルと同じフォルダーに自動保存されます。

### セキュリティ・SmartScreen・プライバシー

リリースバイナリは現在未署名であり、`lynxmenu_hook.dll` が `explorer.exe` をフックするため、初回起動時に Windows SmartScreen やウイルス対策ソフトのヒューリスティック警告が表示される場合があります。各リリースは `.sha256` チェックサム付きで GitHub Actions 上にて公開ビルドされており、`cargo build --release --workspace` でローカルビルドも可能です。LynxMenu はテレメトリを一切収集しません。外部への通信はオプションの GitHub Releases 更新確認（`api.github.com`）のみで、**設定 → 統合** からオフにできます。

> [!TIP]
> 一度だけ標準の Windows 11 メニューを使いたいときは、`Ctrl` キーを押しながら右クリックしてください。そのクリックだけフックをバイパスし、Windows 標準メニューが表示されます。

---

## 開発とアーキテクチャ

LynxMenu は Rust（2024 edition）で実装され、GPUI（`gpui-kit`）、独自の HeroUI v3 コンポーネント層、パッチ適用済み Windows DirectWrite / D3D11 レンダリングクレート、Win32 COM / IAT フック、名前付きパイプ IPC を組み合わせています。

| パス | 役割 |
| --- | --- |
| [`src/`](../src) | 常駐 GPUI アプリ（`lynx-menu.exe`）：設定 UI（`src/heroui/`）、ポップアップメニュー、ライブ編集モード、光学ガラス、隔離シェルホスト、タスクバーメニュー、トレイ、多言語対応、内蔵インストーラー |
| [`crates/hook/`](../crates/hook) | `explorer.exe` 内に COM ロードされる極小 DLL（`lynxmenu_hook.dll`）：クラッシュ安全なフォールバックを備えた `NtUserTrackPopupMenuEx`、`IUnknown_QueryService`、`CoCreateInstance` の IAT パッチ |
| [`crates/protocol/`](../crates/protocol) | 共有 IPC プロトコル構造体、ラベル・区切り線整形ヘルパー、`HKCU` レジストリ／CLSID 定数 |
| [`vendor/`](../vendor/README.md) | Acrylic／ガラス上の 3 倍 ClearType グリフ描画と GPU スクロール端フェード向けパッチ適用済み `gpui_platform_windows` および `gpui_renderer_d3d11` クレート |
| [`scripts/`](../scripts/package-installer.ps1) | リリースバイナリをビルドし、`dist/LynxMenu-<version>-Setup.exe`、`dist/LynxMenu-<version>-Portable.zip`、`.sha256` チェックサムをパッケージ化するスクリプト |

### クイックスタート

[Rust](https://rustup.rs/)（stable ツールチェーン、MSVC ターゲット）および Visual Studio C++ Build Tools / Windows 11 SDK が必要です。

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

よく使うコマンド：

- `cargo test --workspace` アプリ、プロトコル、フック各クレートの単体テストを実行します。
- `cargo build --release --workspace` `lynx-menu.exe` と `lynxmenu_hook.dll` の最適化リリースバイナリをビルドします。
- `.\scripts\package-installer.ps1` リリースバイナリをビルドし、`dist\LynxMenu-<version>-Setup.exe`、`dist\LynxMenu-<version>-Portable.zip` と `.sha256` チェックサムを生成します。

> [!NOTE]
> フックが有効な間、`explorer.exe` は `lynxmenu_hook.dll` のハンドルを保持します。`crates/hook` を開発する際は、リビルド前に LynxMenu からフックを無効化・アンインストールするか、古い DLL をリネームしてください。

---

## コントリビューションとライセンス

Pull Request、テーマのアイデア、翻訳、バグ報告を歓迎します：

- **コア＆フック：** シェル互換性の改善、パフォーマンス最適化、Windows 11 Explorer のエッジケース対応。
- **テーマ・UI・アイコン：** 新しいメニューテーマ、HeroUI コンポーネントの洗練、アイコン拡充。
- **翻訳：** [`src/i18n.rs`](../src/i18n.rs) での既存翻訳の改善や新言語の追加（完全な RTL 対応を含む）。
- **Issue：** バグ報告・機能要望・翻訳修正は [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose) へお寄せください。

参加方法は [CONTRIBUTING.md](../CONTRIBUTING.md) を参照し、[行動規範](../CODE_OF_CONDUCT.md) に従ってください。セキュリティ脆弱性の非公開報告については [SECURITY.md](../SECURITY.md) をご覧ください。

ライセンス：[GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE)

### サードパーティライセンスとクレジット

- **Vendored GPUI Windows クレート**（`vendor/gpui_platform_windows`、`vendor/gpui_renderer_d3d11`）：アップストリーム [zed-industries/gpui](https://github.com/zed-industries/gpui)、[Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE) ライセンス。
- **Solar Icons**（`assets/icons/packs/solar/`）：480 Design 制作、[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) ライセンス。
- **Pixelarticons**（`assets/icons/packs/pixelarticons/`）：Gerrit Halfmann（[halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)）制作、MIT ライセンス。
- **Lucide Icons**（`gpui-kit` 同梱）：[ISC License](https://lucide.dev/license)。
- **Windows Fluent Icons**：実行時にローカルの Windows 11 環境（`FileExplorerExtensions`）から読み込み、本リポジトリでは再配布していません。

---

<div align="center">

**© 2026 LynxMenu.**

</div>
