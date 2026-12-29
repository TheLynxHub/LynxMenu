use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};
use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage, LCIDToLocaleName};

/// User-facing language preference stored in `config.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePreference {
    #[default]
    System,
    English,
    Persian,
    Arabic,
    ChineseSimplified,
    ChineseTraditional,
    Spanish,
    French,
    German,
    Japanese,
    Korean,
    Portuguese,
    Russian,
    Turkish,
}

impl LanguagePreference {
    pub const ALL: [Self; 14] = [
        Self::System,
        Self::English,
        Self::Persian,
        Self::Arabic,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Japanese,
        Self::Korean,
        Self::Portuguese,
        Self::Russian,
        Self::Turkish,
    ];

    /// Resolves `System` to the active Windows UI language, or returns the chosen language.
    pub fn resolve(self) -> Language {
        match self {
            Self::System => detect_system_language(),
            Self::English => Language::English,
            Self::Persian => Language::Persian,
            Self::Arabic => Language::Arabic,
            Self::ChineseSimplified => Language::ChineseSimplified,
            Self::ChineseTraditional => Language::ChineseTraditional,
            Self::Spanish => Language::Spanish,
            Self::French => Language::French,
            Self::German => Language::German,
            Self::Japanese => Language::Japanese,
            Self::Korean => Language::Korean,
            Self::Portuguese => Language::Portuguese,
            Self::Russian => Language::Russian,
            Self::Turkish => Language::Turkish,
        }
    }

    pub fn display_label(self, active: Language) -> String {
        match self {
            Self::System => {
                let detected = detect_system_language();
                format!("{} ({})", active.strings().lang_system, detected.native_name())
            }
            _ => self.resolve().native_name().to_string(),
        }
    }
}

/// Resolved concrete UI language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Persian,
    Arabic,
    ChineseSimplified,
    ChineseTraditional,
    Spanish,
    French,
    German,
    Japanese,
    Korean,
    Portuguese,
    Russian,
    Turkish,
}

impl Language {
    #[cfg(test)]
    pub const ALL: [Self; 13] = [
        Self::English,
        Self::Persian,
        Self::Arabic,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Japanese,
        Self::Korean,
        Self::Portuguese,
        Self::Russian,
        Self::Turkish,
    ];

    pub const fn is_rtl(self) -> bool {
        matches!(self, Self::Persian | Self::Arabic)
    }

    /// Prioritized font family candidates for each language on Windows 11.
    pub const fn font_candidates(self) -> &'static [&'static str] {
        match self {
            Self::Persian | Self::Arabic => &[
                "Vazirmatn",
                "Segoe UI Variable",
                "Segoe UI",
                "Tahoma",
            ],
            Self::ChineseSimplified => &[
                "Microsoft YaHei UI",
                "Microsoft YaHei",
                "Segoe UI Variable",
                "Segoe UI",
            ],
            Self::ChineseTraditional => &[
                "Microsoft JhengHei UI",
                "Microsoft JhengHei",
                "Segoe UI Variable",
                "Segoe UI",
            ],
            Self::Japanese => &[
                "Yu Gothic UI",
                "Meiryo UI",
                "Meiryo",
                "Segoe UI Variable",
                "Segoe UI",
            ],
            Self::Korean => &["Malgun Gothic", "Segoe UI Variable", "Segoe UI"],
            Self::English
            | Self::Spanish
            | Self::French
            | Self::German
            | Self::Portuguese
            | Self::Turkish
            | Self::Russian => &["Segoe UI Variable", "Segoe UI Variable Text", "Segoe UI"],
        }
    }

    pub(crate) const fn to_u8(self) -> u8 {
        match self {
            Self::English => 0,
            Self::Persian => 1,
            Self::Arabic => 2,
            Self::ChineseSimplified => 3,
            Self::ChineseTraditional => 4,
            Self::Spanish => 5,
            Self::French => 6,
            Self::German => 7,
            Self::Japanese => 8,
            Self::Korean => 9,
            Self::Portuguese => 10,
            Self::Russian => 11,
            Self::Turkish => 12,
        }
    }

    pub(crate) const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Persian,
            2 => Self::Arabic,
            3 => Self::ChineseSimplified,
            4 => Self::ChineseTraditional,
            5 => Self::Spanish,
            6 => Self::French,
            7 => Self::German,
            8 => Self::Japanese,
            9 => Self::Korean,
            10 => Self::Portuguese,
            11 => Self::Russian,
            12 => Self::Turkish,
            _ => Self::English,
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Persian => "فارسی",
            Self::Arabic => "العربية",
            Self::ChineseSimplified => "简体中文",
            Self::ChineseTraditional => "繁體中文",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
            Self::Portuguese => "Português",
            Self::Russian => "Русский",
            Self::Turkish => "Türkçe",
        }
    }

    pub fn from_locale_tag(tag: &str) -> Self {
        let lower = tag.trim().to_ascii_lowercase().replace('_', "-");
        let primary = lower.split('-').next().unwrap_or("");
        match primary {
            "fa" => Self::Persian,
            "ar" => Self::Arabic,
            "zh" => {
                if lower.contains("hant")
                    || lower.contains("-tw")
                    || lower.contains("-hk")
                    || lower.contains("-mo")
                {
                    Self::ChineseTraditional
                } else {
                    Self::ChineseSimplified
                }
            }
            "es" => Self::Spanish,
            "fr" => Self::French,
            "de" => Self::German,
            "ja" => Self::Japanese,
            "ko" => Self::Korean,
            "pt" => Self::Portuguese,
            "ru" => Self::Russian,
            "tr" => Self::Turkish,
            _ => Self::English,
        }
    }

    pub const fn strings(self) -> &'static Strings {
        match self {
            Self::English => &EN,
            Self::Persian => &FA,
            Self::Arabic => &AR,
            Self::ChineseSimplified => &ZH_CN,
            Self::ChineseTraditional => &ZH_TW,
            Self::Spanish => &ES,
            Self::French => &FR,
            Self::German => &DE,
            Self::Japanese => &JA,
            Self::Korean => &KO,
            Self::Portuguese => &PT,
            Self::Russian => &RU,
            Self::Turkish => &TR,
        }
    }

    pub fn fmt_status_line(self, status: &str) -> String {
        match self {
            Self::English => format!("Status: {status}"),
            Self::Persian => format!("وضعیت: {status}"),
            Self::Arabic => format!("الحالة: {status}"),
            Self::ChineseSimplified => format!("状态：{status}"),
            Self::ChineseTraditional => format!("狀態：{status}"),
            Self::Spanish => format!("Estado: {status}"),
            Self::French => format!("État : {status}"),
            Self::German => format!("Status: {status}"),
            Self::Japanese => format!("状態: {status}"),
            Self::Korean => format!("상태: {status}"),
            Self::Portuguese => format!("Status: {status}"),
            Self::Russian => format!("Статус: {status}"),
            Self::Turkish => format!("Durum: {status}"),
        }
    }

    pub fn fmt_found_path(self, path: &str) -> String {
        match self {
            Self::English => format!("Found · {path}"),
            Self::Persian => format!("یافت شد · {path}"),
            Self::Arabic => format!("موجود · {path}"),
            Self::ChineseSimplified => format!("已找到 · {path}"),
            Self::ChineseTraditional => format!("已找到 · {path}"),
            Self::Spanish => format!("Encontrado · {path}"),
            Self::French => format!("Trouvé · {path}"),
            Self::German => format!("Gefunden · {path}"),
            Self::Japanese => format!("検出 · {path}"),
            Self::Korean => format!("찾음 · {path}"),
            Self::Portuguese => format!("Encontrado · {path}"),
            Self::Russian => format!("Найден · {path}"),
            Self::Turkish => format!("Bulundu · {path}"),
        }
    }

    pub fn fmt_missing_path(self, path: &str) -> String {
        match self {
            Self::English => format!("Missing · {path}"),
            Self::Persian => format!("یافت نشد · {path}"),
            Self::Arabic => format!("مفقود · {path}"),
            Self::ChineseSimplified => format!("缺失 · {path}"),
            Self::ChineseTraditional => format!("遺失 · {path}"),
            Self::Spanish => format!("Faltante · {path}"),
            Self::French => format!("Manquant · {path}"),
            Self::German => format!("Fehlt · {path}"),
            Self::Japanese => format!("見つかりません · {path}"),
            Self::Korean => format!("없음 · {path}"),
            Self::Portuguese => format!("Ausente · {path}"),
            Self::Russian => format!("Отсутствует · {path}"),
            Self::Turkish => format!("Eksik · {path}"),
        }
    }

    pub fn fmt_registered_path(self, path: &str) -> String {
        match self {
            Self::English => format!("Registered · {path}"),
            Self::Persian => format!("ثبت‌شده · {path}"),
            Self::Arabic => format!("مسجّل · {path}"),
            Self::ChineseSimplified => format!("已注册 · {path}"),
            Self::ChineseTraditional => format!("已註冊 · {path}"),
            Self::Spanish => format!("Registrado · {path}"),
            Self::French => format!("Enregistré · {path}"),
            Self::German => format!("Registriert · {path}"),
            Self::Japanese => format!("登録済み · {path}"),
            Self::Korean => format!("등록됨 · {path}"),
            Self::Portuguese => format!("Registrado · {path}"),
            Self::Russian => format!("Зарегистрирован · {path}"),
            Self::Turkish => format!("Kayıtlı · {path}"),
        }
    }

    pub fn fmt_mismatch_path(self, path: &str) -> String {
        match self {
            Self::English => format!("Path mismatch · {path}"),
            Self::Persian => format!("عدم تطابق مسیر · {path}"),
            Self::Arabic => format!("عدم تطابق المسار · {path}"),
            Self::ChineseSimplified => format!("路径不匹配 · {path}"),
            Self::ChineseTraditional => format!("路徑不符 · {path}"),
            Self::Spanish => format!("Ruta no coincide · {path}"),
            Self::French => format!("Chemin différent · {path}"),
            Self::German => format!("Pfad stimmt nicht überein · {path}"),
            Self::Japanese => format!("パス不一致 · {path}"),
            Self::Korean => format!("경로 불일치 · {path}"),
            Self::Portuguese => format!("Caminho divergente · {path}"),
            Self::Russian => format!("Несовпадение пути · {path}"),
            Self::Turkish => format!("Yol uyuşmazlığı · {path}"),
        }
    }

    pub fn fmt_log_size(self, size: &str) -> String {
        format!("{size} · %TEMP%\\lynxmenu_hook.log")
    }

    pub fn fmt_log_empty(self) -> String {
        let empty = self.strings().log_empty;
        format!("{empty} · %TEMP%\\lynxmenu_hook.log")
    }

    pub fn fmt_import_confirm_body(self, filename: &str) -> String {
        match self {
            Self::English => format!(
                "Importing {filename} will replace your current preferences, menu layout, and blocked extensions."
            ),
            Self::Persian => format!(
                "درون‌ریزی {filename} تنظیمات فعلی، چیدمان منو و افزونه‌های مسدودشده را جایگزین می‌کند."
            ),
            Self::Arabic => format!(
                "سيؤدي استيراد {filename} إلى استبدال التفضيلات الحالية وتخطيط القائمة والملحقات المحظورة."
            ),
            Self::ChineseSimplified => format!(
                "导入 {filename} 将替换当前的偏好设置、菜单布局和已屏蔽的扩展。"
            ),
            Self::ChineseTraditional => format!(
                "匯入 {filename} 將取代目前的偏好設定、選單配置與已封鎖的擴充功能。"
            ),
            Self::Spanish => format!(
                "Importar {filename} reemplazará tus preferencias actuales, el diseño del menú y las extensiones bloqueadas."
            ),
            Self::French => format!(
                "Importer {filename} remplacera vos préférences actuelles, la disposition du menu et les extensions bloquées."
            ),
            Self::German => format!(
                "Das Importieren von {filename} ersetzt Ihre aktuellen Einstellungen, das Menülayout und blockierte Erweiterungen."
            ),
            Self::Japanese => format!(
                "{filename} をインポートすると、現在の設定、メニュー配置、ブロック済み拡張機能が置き換えられます。"
            ),
            Self::Korean => format!(
                "{filename}을(를) 가져오면 현재 기본 설정, 메뉴 레이아웃 및 차단된 확장 프로그램이 바뀝니다."
            ),
            Self::Portuguese => format!(
                "Importar {filename} substituirá suas preferências atuais, o layout do menu e as extensões bloqueadas."
            ),
            Self::Russian => format!(
                "Импорт {filename} заменит текущие настройки, раскладку меню и заблокированные расширения."
            ),
            Self::Turkish => format!(
                "{filename} dosyasını içe aktarmak mevcut tercihlerinizi, menü düzeninizi ve engellenen uzantıları değiştirecek."
            ),
        }
    }
}

static ACTIVE_LANGUAGE: AtomicU8 = AtomicU8::new(0);

/// Sets the process-wide active UI language for background threads (tray, shell menu, taskbar).
pub fn set_active_language(lang: Language) {
    ACTIVE_LANGUAGE.store(lang.to_u8(), Ordering::Release);
}

/// Returns the currently active UI language.
pub fn active_language() -> Language {
    Language::from_u8(ACTIVE_LANGUAGE.load(Ordering::Acquire))
}

/// Returns the canonical English menu key for a LynxMenu-owned localized label
/// (checking the active UI language, then English) without heap allocations.
pub fn canonical_menu_key(label: &str) -> Option<&'static str> {
    let trimmed = label.trim().trim_end_matches("...").trim_end_matches('…').trim();
    if trimmed.is_empty() {
        return None;
    }
    let active = active_language();
    if let Some(key) = match_menu_key(active.strings(), trimmed) {
        return Some(key);
    }
    if active != Language::English {
        return match_menu_key(&EN, trimmed);
    }
    None
}

fn match_menu_key(s: &Strings, label: &str) -> Option<&'static str> {
    let eq = |candidate: &str| candidate.eq_ignore_ascii_case(label) || candidate == label;
    if eq(s.menu_cut) { return Some("cut"); }
    if eq(s.menu_copy) { return Some("copy"); }
    if eq(s.menu_paste) { return Some("paste"); }
    if eq(s.menu_rename) { return Some("rename"); }
    if eq(s.menu_share) { return Some("share"); }
    if eq(s.menu_delete) { return Some("delete"); }
    if eq(s.menu_view) { return Some("view"); }
    if eq(s.menu_sort_by) { return Some("sort by"); }
    if eq(s.menu_refresh) { return Some("refresh"); }
    if eq(s.menu_undo) { return Some("undo"); }
    if eq(s.menu_next_background) { return Some("next desktop background"); }
    if eq(s.menu_new) { return Some("new"); }
    if eq(s.menu_display_settings) { return Some("display settings"); }
    if eq(s.menu_personalize) { return Some("personalize"); }
    if eq(s.menu_open) { return Some("open"); }
    if eq(s.menu_open_new_tab) { return Some("open in new tab"); }
    if eq(s.menu_open_new_window) { return Some("open in new window"); }
    if eq(s.menu_run_as_admin) { return Some("run as administrator"); }
    if eq(s.menu_open_with) { return Some("open with"); }
    if eq(s.menu_send_to) { return Some("send to"); }
    if eq(s.menu_copy_as_path) { return Some("copy as path"); }
    if eq(s.menu_compress_to) { return Some("compress to"); }
    if eq(s.menu_pin_quick_access) { return Some("pin to quick access"); }
    if eq(s.menu_pin_start) { return Some("pin to start"); }
    if eq(s.menu_add_favorites) { return Some("add to favorites"); }
    if eq(s.menu_properties) { return Some("properties"); }
    if eq(s.menu_open_terminal) { return Some("open in terminal"); }
    if eq(s.menu_app_extensions) { return Some("app extensions"); }
    if eq(s.menu_show_more_options) { return Some("show more options"); }
    if eq(s.menu_folder_size) { return Some("folder size"); }
    None
}

/// Detects the current Windows UI language (falling back to user locale, then English).
pub fn detect_system_language() -> Language {
    let mut buf = [0u16; 85];
    unsafe {
        let lang_id = GetUserDefaultUILanguage();
        let len = LCIDToLocaleName(u32::from(lang_id), Some(&mut buf), 0);
        if len > 1 {
            let tag = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            return Language::from_locale_tag(&tag);
        }
        let len = GetUserDefaultLocaleName(&mut buf);
        if len > 1 {
            let tag = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
            return Language::from_locale_tag(&tag);
        }
    }
    Language::English
}

/// Wraps non-empty text in Unicode RLE/PDF (`\u{202B}...\u{202C}`) when `rtl` is true
/// so Windows DirectWrite shapes mixed RTL + Latin phrases in right-to-left reading order.
pub fn rtl_text(text: impl Into<gpui_kit::SharedString>, rtl: bool) -> gpui_kit::SharedString {
    let s = text.into();
    if !rtl || s.is_empty() || s.starts_with('\u{202B}') {
        return s;
    }
    gpui_kit::SharedString::from(format!("\u{202B}{s}\u{202C}"))
}

/// Breaks a logical paragraph into reading-order lines using a caller-provided width measurer,
/// ensuring wrapped RTL paragraphs flow top-to-bottom in logical order instead of GPUI 0.3's
/// visual left-to-right run splitting (which puts the end of an RTL sentence on line 1).
fn split_logical_lines_with<T>(
    paragraph: &str,
    max_width: f32,
    mut shape_and_measure: impl FnMut(&str) -> (T, f32),
) -> Vec<T> {
    let trimmed = paragraph.trim();
    if trimmed.is_empty() {
        let (empty, _) = shape_and_measure("");
        return vec![empty];
    }
    let (full, full_w) = shape_and_measure(trimmed);
    if full_w <= max_width + 0.5 {
        return vec![full];
    }

    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() <= 1 {
        return vec![full];
    }

    let mut out = Vec::new();
    let mut current = String::new();
    let mut current_shaped: Option<T> = None;

    for word in words {
        if current.is_empty() {
            current.push_str(word);
            let (shaped, _) = shape_and_measure(&current);
            current_shaped = Some(shaped);
            continue;
        }
        let prev_len = current.len();
        current.push(' ');
        current.push_str(word);
        let (candidate_shaped, candidate_w) = shape_and_measure(&current);
        if candidate_w <= max_width + 0.5 {
            current_shaped = Some(candidate_shaped);
        } else {
            if let Some(prev) = current_shaped.take() {
                out.push(prev);
            }
            current.truncate(prev_len);
            current.clear();
            current.push_str(word);
            let (single_shaped, _) = shape_and_measure(&current);
            current_shaped = Some(single_shaped);
        }
    }
    if let Some(last) = current_shaped {
        out.push(last);
    }
    out
}

struct RtlParagraph {
    text: gpui_kit::SharedString,
    align: gpui_kit::TextAlign,
}

impl gpui_kit::Element for RtlParagraph {
    type RequestLayoutState = (
        gpui_kit::Pixels,
        std::rc::Rc<std::cell::RefCell<Vec<gpui_kit::ShapedLine>>>,
    );
    type PrepaintState = ();

    fn id(&self) -> Option<gpui_kit::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&gpui_kit::GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        window: &mut gpui_kit::Window,
        _cx: &mut gpui_kit::App,
    ) -> (gpui_kit::LayoutId, Self::RequestLayoutState) {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = window.pixel_snap(
            text_style
                .line_height
                .to_pixels(font_size.into(), window.rem_size()),
        );
        let text = self.text.clone();
        let lines_slot = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let lines_for_measure = std::rc::Rc::clone(&lines_slot);

        let layout_id = window.request_measured_layout(
            gpui_kit::Style::default(),
            move |known_dimensions, available_space, window, _cx| {
                let max_width = known_dimensions.width.or_else(|| match available_space.width {
                    gpui_kit::AvailableSpace::Definite(w) => Some(w),
                    gpui_kit::AvailableSpace::MinContent => Some(gpui_kit::px(1.)),
                    gpui_kit::AvailableSpace::MaxContent => None,
                });
                let ts = window.text_system();
                let mut shaped_lines = Vec::new();
                for para in text.split('\n') {
                    let shape_one = |chunk: &str| {
                        let wrapped = rtl_text(chunk.to_string(), true);
                        let run = text_style.to_run(wrapped.len());
                        let line = ts.shape_line(wrapped, font_size, &[run], None);
                        let w = f32::from(line.width);
                        (line, w)
                    };
                    if let Some(mw) = max_width {
                        let mut lines =
                            split_logical_lines_with(para, f32::from(mw).max(1.0), shape_one);
                        shaped_lines.append(&mut lines);
                    } else {
                        let (line, _) = shape_one(para);
                        shaped_lines.push(line);
                    }
                }
                let mut total = gpui_kit::Size::<gpui_kit::Pixels>::default();
                for line in &shaped_lines {
                    total.width = total.width.max(line.width).ceil();
                    total.height += line_height;
                }
                *lines_for_measure.borrow_mut() = shaped_lines;
                total
            },
        );
        (layout_id, (line_height, lines_slot))
    }

    fn prepaint(
        &mut self,
        _id: Option<&gpui_kit::GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        _bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _window: &mut gpui_kit::Window,
        _cx: &mut gpui_kit::App,
    ) -> Self::PrepaintState {
    }

    fn paint(
        &mut self,
        _id: Option<&gpui_kit::GlobalElementId>,
        _inspector_id: Option<&gpui_kit::InspectorElementId>,
        bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
        (line_height, lines_slot): &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) {
        let lines = lines_slot.borrow();
        let line_h = *line_height;
        let align = self.align;
        for (ix, line) in lines.iter().enumerate() {
            let origin = gpui_kit::point(bounds.origin.x, bounds.origin.y + line_h * (ix as f32));
            let _ = line.paint(
                origin,
                line_h,
                align,
                Some(bounds.size.width),
                window,
                cx,
            );
        }
    }
}

/// Renders wrapping text cleanly in both LTR and RTL. In RTL mode, breaks logical words into
/// top-to-bottom reading-order lines so multi-line Persian/Arabic paragraphs never invert lines.
pub fn rtl_paragraph(text: impl Into<gpui_kit::SharedString>, rtl: bool) -> gpui_kit::AnyElement {
    use gpui_kit::IntoElement as _;
    let text = text.into();
    if !rtl || text.is_empty() {
        text.into_any_element()
    } else {
        RtlParagraph {
            text,
            align: gpui_kit::TextAlign::Right,
        }
        .into_any_element()
    }
}

/// Centered variant of [`rtl_paragraph`] for empty states and centered helper messages.
pub fn rtl_paragraph_centered(
    text: impl Into<gpui_kit::SharedString>,
    rtl: bool,
) -> gpui_kit::AnyElement {
    use gpui_kit::IntoElement as _;
    let text = text.into();
    if !rtl || text.is_empty() {
        text.into_any_element()
    } else {
        RtlParagraph {
            text,
            align: gpui_kit::TextAlign::Center,
        }
        .into_any_element()
    }
}

mod locales;
mod strings;

use locales::{AR, DE, EN, ES, FA, FR, JA, KO, PT, RU, TR, ZH_CN, ZH_TW};
pub use strings::Strings;

#[cfg(test)]
mod tests {
    use super::{Language, LanguagePreference};

    #[test]
    fn maps_locale_tags_and_rtl() {
        assert_eq!(Language::from_locale_tag("fa-IR"), Language::Persian);
        assert_eq!(Language::from_locale_tag("ar-SA"), Language::Arabic);
        assert_eq!(Language::from_locale_tag("zh-CN"), Language::ChineseSimplified);
        assert_eq!(Language::from_locale_tag("zh-TW"), Language::ChineseTraditional);
        assert_eq!(Language::from_locale_tag("zh-Hant-HK"), Language::ChineseTraditional);
        assert_eq!(Language::from_locale_tag("es-ES"), Language::Spanish);
        assert_eq!(Language::from_locale_tag("fr-FR"), Language::French);
        assert_eq!(Language::from_locale_tag("de-DE"), Language::German);
        assert_eq!(Language::from_locale_tag("ja-JP"), Language::Japanese);
        assert_eq!(Language::from_locale_tag("ko-KR"), Language::Korean);
        assert_eq!(Language::from_locale_tag("pt-BR"), Language::Portuguese);
        assert_eq!(Language::from_locale_tag("ru-RU"), Language::Russian);
        assert_eq!(Language::from_locale_tag("tr-TR"), Language::Turkish);
        assert_eq!(Language::from_locale_tag("en-US"), Language::English);

        assert!(Language::Persian.is_rtl());
        assert!(Language::Arabic.is_rtl());
        assert!(!Language::English.is_rtl());
    }

    #[test]
    fn all_languages_have_non_empty_core_strings() {
        for lang in Language::ALL {
            let s = lang.strings();
            assert!(!lang.native_name().is_empty());
            assert!(!lang.font_candidates().is_empty());
            assert!(!s.page_general_title.is_empty());
            assert!(!s.sidebar_search_placeholder.is_empty());
            assert!(!s.sidebar_search_empty.is_empty());
            assert!(!s.sidebar_collapse.is_empty());
            assert!(!s.sidebar_expand.is_empty());
            assert!(!s.shortcut_search_title.is_empty());
            assert!(!s.shortcut_sidebar_title.is_empty());
            assert!(!s.card_font.is_empty());
            assert!(!s.card_icons.is_empty());
            assert!(!s.icon_pack_solar.is_empty());
            assert!(!s.solar_style_bold_duotone.is_empty());
            assert!(!s.font_choose_file.is_empty());
            assert!(!s.menu_show_more_options.is_empty());
            assert!(!s.menu_cut.is_empty());
            assert!(!s.menu_copy.is_empty());
            assert!(!s.menu_paste.is_empty());
            assert!(!s.menu_rename.is_empty());
            assert!(!s.menu_share.is_empty());
            assert!(!s.menu_delete.is_empty());
            assert!(!s.menu_view.is_empty());
            assert!(!s.menu_view_extra_large.is_empty());
            assert!(!s.menu_view_large.is_empty());
            assert!(!s.menu_view_medium.is_empty());
            assert!(!s.menu_view_small.is_empty());
            assert!(!s.menu_view_list.is_empty());
            assert!(!s.menu_view_details.is_empty());
            assert!(!s.menu_view_tiles.is_empty());
            assert!(!s.menu_view_content.is_empty());
            assert!(!s.menu_view_auto_arrange.is_empty());
            assert!(!s.menu_view_align_grid.is_empty());
            assert!(!s.menu_view_show_desktop_icons.is_empty());
            assert!(!s.menu_sort_by.is_empty());
            assert!(!s.menu_sort_name.is_empty());
            assert!(!s.menu_sort_size.is_empty());
            assert!(!s.menu_sort_item_type.is_empty());
            assert!(!s.menu_sort_type.is_empty());
            assert!(!s.menu_sort_date_modified.is_empty());
            assert!(!s.menu_sort_ascending.is_empty());
            assert!(!s.menu_sort_descending.is_empty());
            assert!(!s.menu_refresh.is_empty());
            assert!(!s.menu_undo.is_empty());
            assert!(!s.menu_next_background.is_empty());
            assert!(!s.menu_new.is_empty());
            assert!(!s.menu_new_folder.is_empty());
            assert!(!s.menu_new_shortcut.is_empty());
            assert!(!s.menu_display_settings.is_empty());
            assert!(!s.menu_personalize.is_empty());
            assert!(!s.menu_open.is_empty());
            assert!(!s.menu_open_new_tab.is_empty());
            assert!(!s.menu_open_new_window.is_empty());
            assert!(!s.menu_run_as_admin.is_empty());
            assert!(!s.menu_open_with.is_empty());
            assert!(!s.menu_send_to.is_empty());
            assert!(!s.menu_copy_as_path.is_empty());
            assert!(!s.menu_compress_to.is_empty());
            assert!(!s.menu_zip_file.is_empty());
            assert!(!s.menu_pin_quick_access.is_empty());
            assert!(!s.menu_pin_start.is_empty());
            assert!(!s.menu_add_favorites.is_empty());
            assert!(!s.menu_properties.is_empty());
            assert!(!s.menu_open_terminal.is_empty());
            assert!(!s.menu_hidden_items.is_empty());
            assert!(!s.menu_file_extensions.is_empty());
            assert!(!s.menu_system_files.is_empty());
            assert!(!s.menu_item_checkboxes.is_empty());
            assert!(!s.menu_select_submenu.is_empty());
            assert!(!s.menu_select_all.is_empty());
            assert!(!s.menu_select_ext_tpl.is_empty());
            assert!(s.menu_select_ext_tpl.contains("{ext}"));
            assert!(!s.card_extra_select.is_empty());
            assert!(!s.extra_select_title.is_empty());
            assert!(!s.card_extra_attr.is_empty());
            assert!(!s.extra_attr_title.is_empty());
            assert!(!s.menu_attr_submenu.is_empty());
            assert!(!s.menu_attr_hidden.is_empty());
            assert!(!s.menu_attr_touch.is_empty());
            assert!(!s.card_extra_utils.is_empty());
            assert!(!s.extra_utils_title.is_empty());
            assert!(!s.menu_util_change_ext.is_empty());
            assert!(!s.menu_util_take_ownership.is_empty());
            assert!(!s.menu_util_reg_dll.is_empty());
            assert!(!s.menu_util_unblock_file.is_empty());
            assert!(!s.extra_util_unblock_file_title.is_empty());
            assert!(!s.extra_util_unblock_file_desc.is_empty());
            assert!(!s.menu_util_folder_options.is_empty());
            assert!(!s.menu_util_dated_folder.is_empty());
            assert!(!s.card_extra_go_to.is_empty());
            assert!(!s.extra_go_to_title.is_empty());
            assert!(!s.menu_goto.is_empty());
            assert!(!s.menu_goto_downloads.is_empty());
            assert!(!s.menu_goto_appsfolder.is_empty());
            assert!(!s.menu_goto_settings.is_empty());
            assert!(!s.menu_goto_tools.is_empty());
            assert!(!s.card_extra_taskbar_power.is_empty());
            assert!(!s.extra_tb_power_title.is_empty());
            assert!(!s.menu_tb_windows.is_empty());
            assert!(!s.menu_tb_cascade.is_empty());
            assert!(!s.menu_tb_restart_explorer.is_empty());
            assert!(!s.menu_tb_power.is_empty());
            assert!(!s.menu_tb_lock.is_empty());
            assert!(!s.menu_tb_end_unresponsive.is_empty());
            assert!(s.util_change_ext_multi_tpl.contains("{count}"));
            assert!(s.menu_attr_files_size_tpl.contains("{count}"));
            assert!(!s.card_extra_folder_size.is_empty());
            assert!(!s.extra_folder_size_title.is_empty());
            assert!(!s.extra_folder_size_desc.is_empty());
            assert!(!s.extra_folder_size_style_desc.is_empty());
            assert!(!s.extra_folder_size_show_size_title.is_empty());
            assert!(!s.extra_folder_size_show_files_title.is_empty());
            assert!(!s.extra_folder_size_show_folders_title.is_empty());
            assert!(!s.extra_folder_size_show_items_title.is_empty());
            assert!(!s.menu_folder_size.is_empty());
            assert!(!s.menu_folder_files.is_empty());
            assert!(!s.menu_folder_folders.is_empty());
            assert!(!s.menu_folder_items.is_empty());
            assert!(!s.menu_folder_size_partial.is_empty());
            assert!(!s.page_menu_tools_title.is_empty());
            assert!(!s.menu_tools_group_files.is_empty());
            assert!(!s.menu_tools_group_taskbar.is_empty());
            assert!(!s.menu_tools_clipboard_summary.is_empty());
            assert!(!s.menu_tools_view_summary.is_empty());
            assert!(!s.menu_tools_select_summary.is_empty());
            assert!(!s.menu_tools_attr_summary.is_empty());
            assert!(!s.menu_tools_folder_size_summary.is_empty());
            assert!(!s.menu_tools_utils_summary.is_empty());
            assert!(!s.menu_tools_taskbar_summary.is_empty());
            assert!(!s.menu_tools_options.is_empty());
            assert!(!s.menu_tools_more_clipboard.is_empty());
            assert!(!s.menu_tools_file_utilities.is_empty());
            assert!(!s.menu_tools_admin_utilities.is_empty());
            assert!(!s.select_style_submenu_desc.is_empty());
            assert!(!s.select_style_inline_desc.is_empty());
            assert!(!s.folder_size_submenu_desc.is_empty());
            assert!(!s.folder_size_inline_desc.is_empty());
            assert!(!s.folder_size_details_title.is_empty());
            assert!(!s.page_go_to_title.is_empty());
            assert!(!s.go_to_section_content.is_empty());
            assert!(!s.go_to_section_surfaces.is_empty());
            assert!(!s.go_to_section_behavior.is_empty());
            assert!(!s.go_to_surface_explorer.is_empty());
            assert!(!s.go_to_surface_desktop.is_empty());
            assert!(!s.go_to_surface_taskbar.is_empty());
            assert!(!s.go_to_surface_items.is_empty());
            assert!(!s.go_to_builtins_nav_desc.is_empty());
            assert!(!s.go_to_section_dynamic.is_empty());
            assert!(!s.go_to_section_groups.is_empty());
            assert!(!s.go_to_customize_items.is_empty());
            assert!(!s.go_to_show_all.is_empty());
            assert!(!s.go_to_field_target.is_empty());
            assert!(!s.go_to_field_label.is_empty());
            assert!(!s.go_to_field_group.is_empty());
            assert!(!s.go_to_action_edit.is_empty());
            assert!(!s.go_to_action_move_up.is_empty());
            assert!(!s.go_to_action_move_down.is_empty());
            assert!(!s.go_to_action_remove.is_empty());
            assert!(!s.go_to_custom_none.is_empty());
            assert!(!s.go_to_item_singular.is_empty());
            assert!(s.go_to_items_tpl.contains("{count}"));
            assert!(!s.page_extensions_title.is_empty());
            assert!(!s.ext_filter_all.is_empty());
            assert!(!s.ext_filter_slow.is_empty());
            assert!(!s.ext_filter_blocked.is_empty());
            assert!(!s.ext_search_placeholder.is_empty());
            assert!(!s.ext_status_very_slow.is_empty());
            assert!(!s.ext_status_pending.is_empty());
            assert!(!s.ext_empty_title.is_empty());
            assert!(!s.ext_no_matches_title.is_empty());
            assert!(!s.ext_reset_filters.is_empty());
            assert!(!s.ext_profiling_live.is_empty());
            assert!(!s.ext_profiling_paused.is_empty());
            assert!(!s.ext_hook_required_title.is_empty());
            assert!(!s.ext_hook_not_installed_desc.is_empty());
            assert!(!s.ext_hook_paused_desc.is_empty());
            assert!(!s.ext_open_system.is_empty());
            assert!(!s.ext_count_singular.is_empty());
            assert!(s.ext_count_tpl.contains("{count}"));
            assert!(s.ext_showing_tpl.contains("{shown}"));
            assert!(s.ext_showing_tpl.contains("{total}"));
            assert!(!s.page_system_title.is_empty());
            assert!(!s.sys_section_maintenance.is_empty());
            assert!(!s.sys_cache_nav_desc.is_empty());
            assert!(!s.sys_diagnostics_nav_desc.is_empty());
            assert!(!s.sys_status_waiting.is_empty());
            assert!(!s.sys_status_mismatch.is_empty());
            assert!(!s.sys_diag_healthy.is_empty());
            assert!(!s.sys_diag_attention.is_empty());
            assert!(!s.page_updates_title.is_empty());
            assert!(!s.update_section_auto.is_empty());
            assert!(!s.additional_surfaces_title.is_empty());
            assert!(!s.edit_mode_hold_ctrl_desc.is_empty());
            assert!(!s.card_extra_clipboard.is_empty());
            assert!(!s.extra_tb_requires_taskbar_note.is_empty());
            assert!(!s.extra_tb_open_general.is_empty());
            assert!(!s.extra_view_toggles_title.is_empty());
            assert!(!s.extra_view_system_files_title.is_empty());
            assert!(!s.extra_view_desktop_title.is_empty());
            assert!(!s.extra_view_checkboxes_title.is_empty());
            assert!(!s.extra_copy_path_title.is_empty());
            assert!(!s.copy_path_quoted.is_empty());
            assert!(!s.copy_path_wsl.is_empty());
            assert!(!s.winx_restart.is_empty());
            assert!(!lang.fmt_status_line("x").is_empty());
            assert!(!lang.fmt_found_path("p").is_empty());
            assert!(!lang.fmt_missing_path("p").is_empty());
            assert!(!lang.fmt_registered_path("p").is_empty());
            assert!(!lang.fmt_mismatch_path("p").is_empty());
        }
        assert_eq!(LanguagePreference::default(), LanguagePreference::System);
        for lang in [
            Language::English,
            Language::Spanish,
            Language::French,
            Language::German,
            Language::Portuguese,
            Language::Turkish,
        ] {
            assert_eq!(lang.font_candidates()[0], "Segoe UI Variable");
        }
        assert_eq!(Language::Russian.font_candidates()[0], "Segoe UI Variable");
        assert_eq!(super::rtl_text("Hold Ctrl", false).as_ref(), "Hold Ctrl");
        assert_eq!(super::rtl_text("", true).as_ref(), "");
        assert_eq!(
            super::rtl_text("نگه‌داشتن Ctrl", true).as_ref(),
            "\u{202B}نگه‌داشتن Ctrl\u{202C}"
        );
        let wrapped = super::split_logical_lines_with(
            "فقط هنگام نگه‌داشتن نشانگر اسکن می‌کند تا کلیک راست فوری بماند",
            30.0,
            |chunk| (chunk.to_string(), chunk.chars().count() as f32),
        );
        assert!(wrapped.len() >= 2);
        assert!(wrapped[0].starts_with("فقط هنگام"));
        assert!(wrapped.last().unwrap().ends_with("بماند"));
    }
}
