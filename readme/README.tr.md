<div align="center">

<br/>

<img height="112" alt="LynxMenu Logosu" src="../assets/icons/lynxmenu.svg">

# LynxMenu

**Rust, GPUI ve çökmeye dayanıklı Explorer kancasıyla geliştirilmiş hızlı, yerel Windows 11 sağ tık menüsü alternatifi.**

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
  <a href="https://discord.gg/e8rBzhtcnK"><img src="./button-discord.svg" alt="Discord Topluluğu" height="30"></a>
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
  <a href="README.pt.md">Português</a> ·
  <a href="README.ru.md">Русский</a> ·
  <b>Türkçe</b>
</p>

<br/>

<img src="./lynxmenu_screenshot.png" alt="LynxMenu Bağlam Menüsü ve Alt Menü" width="100%">

</div>

Windows 11, sağ tık eylemlerini yavaş bir XAML açılır menüsü ile eski "Daha fazla seçenek göster" menüsü arasında böler; öğeleri yeniden sıralama, tema değiştirme veya sorun çıkaran kabuk uzantılarını yalıtma imkânı sunmaz. LynxMenu bunun yerine GPU hızlandırmalı bir Rust + GPUI açılır menüsü getirir: tüm kabuk eylemlerinizi korur, sürükle-bırak canlı düzenleme ve 8 görsel tema ekler, istediğiniz her an Windows'un kendi menüsüne sorunsuzca geri döner.

**Bölümlere git:** [Performans Karşılaştırmaları](#performans-karşılaştırmaları) · [Bağlam Menüsü ve Kabuk Entegrasyonu](#bağlam-menüsü-ve-kabuk-entegrasyonu) · [Temalar, Simgeler ve Hareket](#temalar-simgeler-ve-hareket) · [Canlı Düzenleme Modu](#canlı-düzenleme-modu) · [Çalışma Alanı ve Yerelleştirme](#çalışma-alanı-ve-yerelleştirme) · [Kurulum](#kurulum) · [Geliştirme ve Mimari](#geliştirme-ve-mimari)

---

## Performans Karşılaştırmaları

LynxMenu, Explorer içinde en düşük bellek tüketimiyle anında sağ tık açılışı için tasarlanmıştır. Windows 11'in klasik `IContextMenu` motoruna (alt menüler başlatılmış hâlde) karşı yapılan release testlerinde ilk sağ tıkta **2,2× ila 9,4× daha hızlı** açılır ve temel eylemleri **4,1× ila 24,3× daha hızlı** gösterir; işlem içi kanca DLL boyutu yalnızca **0,27 MB** düzeyindedir.

<img src="./lynxmenu_benchmark.gif" alt="LynxMenu ve Windows 11 Performans Karşılaştırması" width="100%">

> **Test ortamı:** Windows 11 Pro 26H2 (Build 26300.10075) · Intel Core i5-8400 (6C/6T) · 15,9 GB RAM · taze `--release` derlemesi (`commit 2beb2e3`). Özel Windows 11 XAML menüsü yerine Windows'un herkese açık `IContextMenu` motoruyla karşılaştırılmıştır. LynxMenu'nun kendi sıcak yol kodu tıklama başına yalnızca **0,6–1,0 ms** ekler; yavaş yer tutucu alt menüler (`WinRAR`, yerel `Yeni`, `New+`, `Erişim izni ver`) fare üzerine geldiğinde tembel yüklenirken önbelleğe alınan `Yeni ›` ve `Gönder` öğeleri anında görünür.

---

## Bağlam Menüsü ve Kabuk Entegrasyonu

LynxMenu, `explorer.exe` içindeki küçücük ve çökmeye karşı korumalı kanca DLL'ini Named Pipe IPC (`\\.\pipe\LynxMenu`) üzerinden kalıcı GPUI masaüstü uygulamasına bağlayarak tüm ağır arayüz ve kabuk işlerini Explorer'ın tamamen dışına taşır.

### Sistem Genelinde Kapsam ve Güvenli Geri Dönüş

- **Tüm Explorer yüzeyleri:** Dosyalar, klasörler, klasör arka planları, Masaüstü, sürücüler, standart Aç/Kaydet dosya iletişim kutuları (`DefView`) ve pencere sistem menülerindeki sağ tıklamaları yakalar.
- **Görev çubuğu ve `Win+X` menüleri:** Windows 11 görev çubuğu sağ tık menüsü ve `Win+X` hızlı bağlantı menüsü için isteğe bağlı temalı alternatifler.
- **Anında atlama ve hariç tutmalar:** İstediğiniz an `Ctrl` tuşunu basılı tutarak sağ tıklayıp doğrudan orijinal Windows menüsünü açabilir, belirli klasör veya uygulamaların her zaman yerel menüyü kullanması için hariç tutma kuralları tanımlayabilirsiniz.
- **Çökmesiz tasarım:** `lynxmenu_hook.dll` içindeki her FFI giriş noktası `catch_unwind` ile korunur; herhangi bir hata, zaman aşımı veya devre dışı durumda kontrolü otomatik olarak Windows'a geri verir.

### Yalıtılmış Kabuk Ana Bilgisayarı ve Uyarlanabilir Performans

- **İşlem dışı kabuk ana bilgisayarı:** Klasik COM kabuk uzantıları, `ExplorerCommand` işleyicileri ve kayıt defteri fiilleri özel bir yardımcı işlemde (önceden ısıtılmış yedek çalışan ile) sorgulanır; böylece hatalı bir üçüncü taraf uzantı Dosya Gezgini'ni asla kilitleyemez.
- **Doğrudan `Yeni` ve `Gönder` menüleri:** Kurulu dosya şablonlarını ve `Gönder` / çıkarılabilir sürücü hedeflerini arka plan önbelleğiyle doğrudan tarayarak yavaş kabuk listeleme gecikmelerini ortadan kaldırır.
- **Uyarlanabilir öğrenme:** Son kullanılan dosya türlerini otomatik ısıtır, yavaş alt menüleri fareyle üzerine gelindiğinde yüklemeye geçirir ve takılan işleyicileri hatırlayarak menüyü akıcı tutar.
- **Klavye odaklı gezinme:** Tam yön tuşu desteği, iç içe alt menüler, yazarak seçim ve yapılandırılabilir erişim tuşu ipuçları (`Kapalı`, `Altı çizili`, `Vurgulu` veya `Tuş başlığı`).

---

## Temalar, Simgeler ve Hareket

Hem sağ tık menüsünü hem de Ayarlar penceresini gerçek zamanlı önizleme, bağımsız opaklık kaydırıcıları ve Windows vurgu rengi uyumu (veya özel RGB tonu) ile özelleştirin.

<img src="./lynxmenu_themes.png" alt="LynxMenu Tema Vitrini" width="100%">

<img src="./lynxmenu_appearance.png" alt="LynxMenu Görünüm Ayarları" width="100%">

### 8 Yerleşik Menü Teması

| Tema | Yüzey ve Çizim Stili |
| --- | --- |
| **Windows 11** | Windows 11 Fluent tasarımına uyumlu yerel DWM Acrylic yarı saydam yüzey |
| **Lynx** | Lynx marka vurguları ve HeroUI esintili daha yüksek kontrastlı yerel DWM Acrylic |
| **Liquid Glass** | Canlı arka plan üzerinde özel optik cam kırılması ve 6 kademeli mip bulanıklaştırma motoru |
| **Uzamsal Arayüz** | Geniş gölgelere sahip derin yarı saydam cam paneller |
| **Material 3 Expressive** | Uyarlanabilir vurgu renklendirmeli tonlu Material yüzey hiyerarşisi |
| **Bento Izgara** | Net modüler ayrımlı, yüksek kontrastlı yapısal kart yüzeyleri |
| **Minimalist** | İnce kenarlıklı sade yarı saydam yüzey |
| **Terminal / Mono** | Eşit aralıklı yazı tipleri ve geliştirici ortamları için köşeli tasarım |

### Simge Paketleri, Tipografi ve Animasyonlar

- **4 yerleşik simge paketi:** Windows Fluent, Solar, Lucide ve Pixelarticons arasında seçim yapın.
- **Solar çift ton özelleştirmesi:** `Kalın`, `Kalın Çift Ton`, `Çizgisel` veya `Çizgisel Çift Ton` stillerini seçin ve yerleşik renk seçiciyle ikincil katmanı geçerli renk, vurgu rengi, Windows mavisi veya özel RGB rengiyle renklendirin.
- **Yarı saydam cam üzerinde ClearType:** Acrylic ve cam arka planlar üzerinde 3x ClearType filtreli yazı çizimi ve pürüzsüz GPU alfa kaydırma kenarı solmaları için yamalanmış DirectWrite ve Direct3D 11 GPUI paketleri içerir.
- **Esnek tipografi ve yoğunluk:** Dile duyarlı varsayılanlar, Windows Sistem Arayüzü (`Segoe UI Variable`), kurulu herhangi bir sistem yazı tipi veya özel `.ttf` / `.otf` / `.ttc` dosyası arasında geçiş yapın; `Standart` veya `Kompakt` yoğunluk seçin.
- **Ayarlanabilir hareketler:** `Yok`, `Windows`, `Solma`, `Kayma` veya `Basamaklı` açılış animasyonlarını `Çevik`, `Yumuşak` veya `Rahat` hızlarda kullanın.

---

## Canlı Düzenleme Modu

Ayrı bir yapılandırma düzenleyiciye veya elle kayıt defteri düzenlemeye gerek kalmadan bağlam menünüzü doğrudan açık herhangi bir sağ tık menüsünün içinde düzenleyin.

<img src="./lynxmenu_live_edit.png" alt="LynxMenu Dosya Bağlam Menüsü ve Canlı Düzenleme Modu" width="100%">

- **Esnek tetikleyici:** Düzenle düğmesini `Ctrl` basılıyken köşede küçük bir hap olarak (varsayılan), alt kısımda her zaman görünür bir satır olarak, yalnızca `Ctrl+E` kısayoluyla gösterin ya da tamamen kapatın.
- **Sürükle-bırak düzenleme:** Ana menüdeki veya herhangi bir alt menüdeki öğeleri yeniden sıralayın ve eylemleri alt menüler ile üst düzey arasında taşıyın.
- **Özel alt menüler ve gizleme:** Nadiren kullanılan araçları gruplamak için kendi iç içe alt menülerinizi oluşturun, herhangi bir öğeyi veya üst hızlı eylem düğmesini gizleyin ve düzen özelleştirmelerini dilediğiniz zaman sıfırlayın.
- **Profil depolama:** Özelleştirmeler `config.json` içindeki adlandırılmış profillere atomik olarak kaydedilir.

---

## Çalışma Alanı ve Yerelleştirme

| Alan | Özellikler |
| --- | --- |
| **Diller ve RTL** | 13 yerleşik dil: İngilizce, Farsça (فارسی), Arapça (العربية), Basitleştirilmiş Çince, Geleneksel Çince, İspanyolca, Fransızca, Almanca, Japonca, Korece, Portekizce, Rusça ve Türkçe; otomatik algılama ve tam RTL düzen desteğiyle. |
| **Kullanıcı Bazlı Kanca Kontrolü** | Yönetici izni gerektirmeden `HKCU` altına temiz biçimde kaydolur. Kancayı etkinleştirme/devre dışı bırakma, kurma/kaldırma veya Explorer'ı yeniden başlatma işlemlerini doğrudan Ayarlar'dan veya sistem tepsisinden yapın. |
| **Taşınabilirlik ve Ayarlar** | Kurulu kopyalar için ayarları `%APPDATA%\LynxMenu\config.json` konumuna kaydeder; kurulum klasörü dışında çalıştırıldığında veya yanında yerel `config.json` bulunduğunda otomatik olarak taşınabilir modda (`lynx-menu.exe` yanında) çalışır. |
| **Tepsi ve Tanılama** | İsteğe bağlı Windows başlangıcında çalışma, tepsiye simge durumunda başlama, tepsiye kapatma ve `%TEMP%\lynxmenu_hook.log` dosyasına yazılan açılıp kapatılabilir kanca hata ayıklama günlükleri. |

---

## Kurulum

**Windows 11 (`x64`)** gerektirir. En son sürümü [GitHub Releases](https://github.com/TheLynxHub/LynxMenu/releases/latest) sayfasından indirin:

- **Kurulum Sihirbazı (Önerilen, `LynxMenu-<version>-Setup.exe`):** Gömülü `lynxmenu_hook.dll` içeren kendiliğinden açılan kurulum sihirbazı, tek kullanıcı veya tüm kullanıcılar kurulumu, isteğe bağlı başlangıç ve kanca kaydı ile standart Windows Uygulamalar ve Özellikler kaldırıcısı.
- **Taşınabilir (`LynxMenu-<version>-Portable.zip`):** Bağımsız arşiv (`lynx-menu.exe` ve `lynxmenu_hook.dll`). Yazılabilir herhangi bir klasöre çıkarın, `lynx-menu.exe` dosyasını çalıştırın ve **Ayarlar → Entegrasyon** bölümünden kancayı etkinleştirin. Ayarlar otomatik olarak uygulamanın yanına kaydedilir.

### Güvenlik, SmartScreen ve Gizlilik

Yayınlanan ikili dosyalar şu anda dijital olarak imzalanmamıştır ve `lynxmenu_hook.dll`, `explorer.exe` sürecine bağlanır; bu nedenle ilk çalıştırmada Windows SmartScreen veya antivirüs sezgisel taraması uyarı gösterebilir. Her sürüm `.sha256` doğrulama özetleriyle GitHub Actions üzerinden herkese açık olarak derlenir veya `cargo build --release --workspace` komutuyla kaynaktan kendiniz derleyebilirsiniz. LynxMenu hiçbir telemetri verisi toplamaz. Dışarıya yaptığı tek ağ isteği isteğe bağlı GitHub Releases güncelleme denetimidir (`api.github.com`) ve **Ayarlar → Entegrasyon** bölümünden kapatılabilir.

> [!TIP]
> Tek seferlik olarak orijinal Windows 11 menüsünü açmak için sağ tıklarken `Ctrl` tuşunu basılı tutun. LynxMenu o tıklama için devre dışı kalır ve Windows'un varsayılan menüsünü göstermesine izin verir.

---

## Geliştirme ve Mimari

LynxMenu, GPUI (`gpui-kit`), özel bir HeroUI v3 bileşen katmanı, yamalanmış Windows DirectWrite / D3D11 çizim paketleri, Win32 COM / IAT kancaları ve Named Pipe IPC kullanılarak Rust (2024 sürümü) ile yazılmıştır.

| Yol | Sorumluluk |
| --- | --- |
| [`src/`](../src) | Kalıcı GPUI uygulaması (`lynx-menu.exe`): Ayarlar arayüzü (`src/heroui/`), açılır menü, canlı düzenleme modu, optik cam, yalıtılmış kabuk ana bilgisayarı, görev çubuğu menüleri, tepsi, i18n ve yerleşik kurucu |
| [`crates/hook/`](../crates/hook) | `explorer.exe` içinde COM ile yüklenen minimal DLL (`lynxmenu_hook.dll`): çökmesiz geri dönüşle `NtUserTrackPopupMenuEx`, `IUnknown_QueryService` ve `CoCreateInstance` için IAT yamaları |
| [`crates/protocol/`](../crates/protocol) | Paylaşılan IPC protokol yapıları, etiket/ayırıcı temizleme yardımcıları ve `HKCU` kayıt defteri / CLSID sabitleri |
| [`vendor/`](../vendor/README.md) | Acrylic/cam üzerinde 3x ClearType yazı çizimi ve GPU kaydırma kenarı solmaları için yamalanmış `gpui_platform_windows` ve `gpui_renderer_d3d11` paketleri |
| [`scripts/`](../scripts/package-installer.ps1) | Release ikililerini derleyip `dist/LynxMenu-<version>-Setup.exe`, `dist/LynxMenu-<version>-Portable.zip` ve `.sha256` özetlerini oluşturan paketleme betiği |

### Hızlı Başlangıç

[Rust](https://rustup.rs/) (stable araç zinciri, MSVC hedefi) ve Visual Studio C++ Build Tools / Windows 11 SDK gerektirir.

```powershell
git clone https://github.com/TheLynxHub/LynxMenu
cd LynxMenu
cargo build --workspace
cargo run
```

Faydalı komutlar:

- `cargo test --workspace` uygulama, protokol ve kanca paketlerindeki birim testlerini çalıştırır.
- `cargo build --release --workspace` hem `lynx-menu.exe` hem de `lynxmenu_hook.dll` için optimize edilmiş release ikililerini derler.
- `.\scripts\package-installer.ps1` release ikililerini derler ve `dist\LynxMenu-<version>-Setup.exe`, `dist\LynxMenu-<version>-Portable.zip` ile `.sha256` özetlerini paketler.

> [!NOTE]
> Kanca etkinken `explorer.exe`, `lynxmenu_hook.dll` üzerinde açık bir tutamaç tutar. `crates/hook` üzerinde geliştirme yaparken yeniden derlemeden önce LynxMenu içinden kancayı devre dışı bırakın veya kaldırın (ya da eski DLL'i yeniden adlandırın).

---

## Katkıda Bulunma ve Lisans

Pull Request'ler, tema fikirleri, çeviriler ve hata bildirimleri memnuniyetle karşılanır:

- **Çekirdek ve Kanca:** Kabuk uyumluluğu iyileştirmeleri, performans ayarları ve Windows 11 Explorer uç durumları.
- **Temalar, Arayüz ve Simgeler:** Yeni menü temaları, HeroUI bileşen iyileştirmeleri ve simge kapsamı.
- **Çeviriler:** [`src/i18n.rs`](../src/i18n.rs) içinde iyileştirmeler veya yeni diller (tam RTL desteği dâhil).
- **Sorunlar:** Hata bildirimleri, özellik istekleri ve çeviri düzeltmeleri için [GitHub Issues](https://github.com/TheLynxHub/LynxMenu/issues/new/choose).

Başlamak için [CONTRIBUTING.md](../CONTRIBUTING.md) dosyasını okuyun, [Davranış Kuralları](../CODE_OF_CONDUCT.md) belgesine uyun ve güvenlik açıklarını gizlice bildirmek için [SECURITY.md](../SECURITY.md) dosyasına bakın.

Lisans: [GNU Affero General Public License v3.0 or later (AGPL-3.0-or-later)](../LICENSE).

### Üçüncü Taraf Lisansları ve Katkılar

- **Vendored GPUI Windows paketleri** (`vendor/gpui_platform_windows`, `vendor/gpui_renderer_d3d11`): kaynak proje [zed-industries/gpui](https://github.com/zed-industries/gpui), [Apache-2.0](../vendor/gpui_platform_windows/LICENSE-APACHE) lisansı altındadır.
- **Solar Icons** (`assets/icons/packs/solar/`): 480 Design tarafından oluşturulmuştur, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) lisansı altındadır.
- **Pixelarticons** (`assets/icons/packs/pixelarticons/`): Gerrit Halfmann ([halfmage/pixelarticons](https://github.com/halfmage/pixelarticons)) tarafından oluşturulmuştur, MIT Lisansı altındadır.
- **Lucide Icons** (`gpui-kit` ile birlikte gelir): [ISC License](https://lucide.dev/license) altındadır.
- **Windows Fluent Icons**: çalışma zamanında yerel Windows 11 kurulumundan (`FileExplorerExtensions`) yüklenir ve bu depoda yeniden dağıtılmaz.

---

<div align="center">

**© 2026 LynxMenu.**

</div>
