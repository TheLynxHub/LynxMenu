use super::*;

pub fn is_copy_relative_cmd(id: u32) -> bool {
    (CMD_COPY_RELATIVE_BASE..=CMD_COPY_RELATIVE_END).contains(&id)
        || id == CMD_COPY_RELATIVE_PICK
        || id == CMD_COPY_RELATIVE_HEADER
}

/// Horizontal step (in logical px) used to indent both icon and label for each folder level.
pub fn copy_relative_indent_px(id: u32) -> f32 {
    if (CMD_COPY_RELATIVE_BASE..=CMD_COPY_RELATIVE_END).contains(&id) {
        ((id - CMD_COPY_RELATIVE_BASE).min(6) as f32) * 12.0
    } else {
        0.0
    }
}

pub(super) fn active_copy_path_default() -> crate::config::CopyPathFormat {
    match EXTRA_COPY_PATH_DEFAULT.load(Ordering::Acquire) {
        1 => crate::config::CopyPathFormat::Unquoted,
        2 => crate::config::CopyPathFormat::ForwardSlashes,
        _ => crate::config::CopyPathFormat::Quoted,
    }
}


pub(super) fn default_copy_path_cmd(fmt: crate::config::CopyPathFormat) -> u32 {
    match fmt {
        crate::config::CopyPathFormat::Quoted => CMD_COPY_PATH_QUOTED,
        crate::config::CopyPathFormat::Unquoted => CMD_COPY_PATH_UNQUOTED,
        crate::config::CopyPathFormat::ForwardSlashes => CMD_COPY_PATH_FORWARD,
    }
}

pub(super) fn build_copy_path_submenu_inner(
    target: &ExplorerTarget,
    default_fmt: crate::config::CopyPathFormat,
    dev_formats: bool,
) -> MenuEntry {
    let s = crate::i18n::active_language().strings();
    let paths: &[PathBuf] = if target.selected.is_empty() {
        std::slice::from_ref(&target.folder)
    } else {
        &target.selected
    };
    let has_parent = paths
        .iter()
        .any(|p| p.parent().is_some_and(|par| !par.as_os_str().is_empty()));
    let has_file = paths.iter().any(|p| !p.is_dir());
    let has_ext = paths
        .iter()
        .any(|p| !p.is_dir() && p.extension().is_some_and(|e| !e.is_empty()));
    let is_single_lnk = paths.len() == 1
        && paths[0]
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));

    let mut primary = [
        (CMD_COPY_PATH_QUOTED, s.copy_path_quoted, "link"),
        (CMD_COPY_PATH_UNQUOTED, s.copy_path_unquoted, "copy"),
        (CMD_COPY_PATH_FORWARD, s.copy_path_forward, "external-link"),
    ];
    let default_cmd = default_copy_path_cmd(default_fmt);
    if let Some(pos) = primary.iter().position(|(id, _, _)| *id == default_cmd)
        && pos > 0
    {
        primary.swap(0, pos);
    }

    let mut children = Vec::with_capacity(12);
    for (idx, (id, label, icon_name)) in primary.into_iter().enumerate() {
        let sc = (idx == 0).then_some("Ctrl+Shift+C");
        children.push(item(id, label, sc, false, icon_name));
    }
    children.push(item(
        CMD_COPY_PATH_FILE_URI,
        s.copy_path_file_uri,
        None,
        false,
        "external-link",
    ));
    children.push(MenuEntry::Separator);

    if has_parent {
        children.push(item(
            CMD_COPY_PATH_PARENT,
            s.copy_path_parent,
            None,
            false,
            "folder",
        ));
    }
    children.push(item(
        CMD_COPY_PATH_NAME,
        s.copy_path_name,
        None,
        false,
        "file-text",
    ));
    if has_file {
        children.push(item(
            CMD_COPY_PATH_STEM,
            s.copy_path_stem,
            None,
            false,
            "file-text",
        ));
    }
    if has_ext {
        children.push(item(
            CMD_COPY_PATH_EXT,
            s.copy_path_ext,
            None,
            false,
            "file-text",
        ));
    }
    if is_single_lnk {
        children.push(item(
            CMD_COPY_PATH_SHORTCUT_TARGET,
            s.copy_path_shortcut_target,
            None,
            false,
            "external-link",
        ));
    }

    if dev_formats {
        children.push(MenuEntry::Separator);
        children.push(item(
            CMD_COPY_PATH_WSL,
            s.copy_path_wsl,
            None,
            false,
            "square-terminal",
        ));
        children.push(item(
            CMD_COPY_PATH_ESCAPED,
            s.copy_path_escaped,
            None,
            false,
            "file-text",
        ));
        children.push(item(
            CMD_COPY_PATH_CD,
            s.copy_path_cd,
            None,
            false,
            "square-terminal",
        ));
    }

    MenuEntry::Submenu {
        label: s.menu_copy_as_path.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("link".into())),
        mnemonic: Some('p'),
        children: tidy_entries(children),
    }
}

pub(super) fn to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let encoded: String = trimmed
        .chars()
        .flat_map(|ch| match ch {
            ' ' => "%20".chars().collect::<Vec<_>>(),
            '%' => "%25".chars().collect(),
            '#' => "%23".chars().collect(),
            '?' => "%3F".chars().collect(),
            '[' => "%5B".chars().collect(),
            ']' => "%5D".chars().collect(),
            _ => vec![ch],
        })
        .collect();
    if let Some(unc) = encoded.strip_prefix("//") {
        format!("file://{unc}")
    } else {
        format!("file:///{encoded}")
    }
}

pub(super) fn to_wsl_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let trimmed = raw.strip_prefix("//?/").unwrap_or(&raw);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = (bytes[0] as char).to_ascii_lowercase();
        let rest = trimmed[2..].trim_start_matches('/');
        if rest.is_empty() {
            format!("/mnt/{drive}/")
        } else {
            format!("/mnt/{drive}/{rest}")
        }
    } else {
        trimmed.to_string()
    }
}

pub(super) fn format_copy_paths(target: &ExplorerTarget, cmd: u32) -> Option<String> {
    let paths: &[PathBuf] = if target.selected.is_empty() {
        std::slice::from_ref(&target.folder)
    } else {
        &target.selected
    };
    if cmd == CMD_COPY_PATH_CD {
        let dir = if paths.len() == 1 && paths[0].is_dir() {
            &paths[0]
        } else if let Some(parent) = paths[0].parent().filter(|p| !p.as_os_str().is_empty()) {
            parent
        } else {
            &target.folder
        };
        return Some(format!("cd /d \"{}\"", dir.display()));
    }
    if cmd == CMD_COPY_PATH_SHORTCUT_TARGET {
        return paths.first().and_then(|p| resolve_shortcut_target(p));
    }

    let lines: Vec<String> = paths
        .iter()
        .filter_map(|p| match cmd {
            CMD_COPY_PATH_QUOTED => Some(format!("\"{}\"", p.display())),
            CMD_COPY_PATH_UNQUOTED => Some(p.to_string_lossy().into_owned()),
            CMD_COPY_PATH_FORWARD => Some(p.to_string_lossy().replace('\\', "/")),
            CMD_COPY_PATH_FILE_URI => Some(to_file_uri(p)),
            CMD_COPY_PATH_PARENT => p
                .parent()
                .filter(|par| !par.as_os_str().is_empty())
                .map(|par| par.to_string_lossy().into_owned()),
            CMD_COPY_PATH_NAME => Some(
                p.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.to_string_lossy().into_owned()),
            ),
            CMD_COPY_PATH_STEM => (!p.is_dir())
                .then(|| p.file_stem())
                .flatten()
                .map(|n| n.to_string_lossy().into_owned()),
            CMD_COPY_PATH_EXT => (!p.is_dir())
                .then(|| p.extension())
                .flatten()
                .filter(|e| !e.is_empty())
                .map(|e| format!(".{}", e.to_string_lossy())),
            CMD_COPY_PATH_WSL => Some(to_wsl_path(p)),
            CMD_COPY_PATH_ESCAPED => Some(p.to_string_lossy().replace('\\', "\\\\")),
            _ => None,
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

pub(super) fn hash_algorithm_for_cmd(cmd: u32) -> Option<crate::updater::HashAlgorithm> {
    use crate::updater::HashAlgorithm;
    match cmd {
        CMD_COPY_HASH_MD5 => Some(HashAlgorithm::Md5),
        CMD_COPY_HASH_SHA1 => Some(HashAlgorithm::Sha1),
        CMD_COPY_HASH_SHA256 => Some(HashAlgorithm::Sha256),
        CMD_COPY_HASH_SHA512 => Some(HashAlgorithm::Sha512),
        _ => None,
    }
}

pub(super) fn build_copy_hash_submenu(selected: &[PathBuf]) -> Option<MenuEntry> {
    if !selected.iter().take(MAX_ATTR_INSPECT).any(|p| p.is_file()) {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    Some(MenuEntry::Submenu {
        label: s.menu_copy_hash.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("copy".into())),
        mnemonic: None,
        children: vec![
            item(CMD_COPY_HASH_SHA256, "SHA-256", None, false, "copy"),
            item(CMD_COPY_HASH_SHA512, "SHA-512", None, false, "copy"),
            item(CMD_COPY_HASH_SHA1, "SHA-1", None, false, "copy"),
            item(CMD_COPY_HASH_MD5, "MD5", None, false, "copy"),
        ],
    })
}

pub(super) fn format_file_hashes_with_progress(
    paths: &[PathBuf],
    algorithm: crate::updater::HashAlgorithm,
    on_progress: &mut dyn FnMut(u64) -> bool,
) -> Option<String> {
    let files: Vec<&Path> = paths
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| p.is_file())
        .collect();
    if files.is_empty() {
        return None;
    }
    if files.len() == 1 {
        return crate::updater::hash_file_with_progress(files[0], algorithm, on_progress)
            .ok()
            .flatten();
    }
    let mut lines = Vec::with_capacity(files.len());
    let mut completed_bytes = 0u64;
    for file in files {
        let file_len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let mut last_file_bytes = 0u64;
        let res = crate::updater::hash_file_with_progress(file, algorithm, &mut |bytes| {
            last_file_bytes = bytes;
            on_progress(completed_bytes.saturating_add(bytes))
        });
        match res {
            Ok(Some(digest)) => {
                completed_bytes = completed_bytes.saturating_add(file_len.max(last_file_bytes));
                let name = file
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| file.to_string_lossy().into_owned());
                lines.push(format!("{digest}  {name}"));
            }
            Ok(None) => return None,
            Err(_) => {
                completed_bytes = completed_bytes.saturating_add(file_len);
                continue;
            }
        }
    }
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

#[cfg(test)]
pub(super) fn format_file_hashes(
    paths: &[PathBuf],
    algorithm: crate::updater::HashAlgorithm,
) -> Option<String> {
    format_file_hashes_with_progress(paths, algorithm, &mut |_| true)
}

pub(super) fn copy_file_hashes(target: &ExplorerTarget, cmd: u32) {
    let Some(algorithm) = hash_algorithm_for_cmd(cmd) else {
        return;
    };
    let my_gen = HASH_JOB_GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let s = crate::i18n::active_language().strings();
    let alg_label = algorithm.label();

    let files: Vec<&Path> = target
        .selected
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| p.is_file())
        .collect();
    let total_bytes: u64 = files
        .iter()
        .filter_map(|p| p.metadata().ok().map(|m| m.len()))
        .fold(0u64, u64::saturating_add);
    let subtitle = if files.len() == 1 {
        files[0]
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        s.util_change_ext_multi_tpl
            .replace("{count}", &files.len().to_string())
    };

    let started = std::time::Instant::now();
    let mut last_push = std::time::Instant::now();
    let mut notified = false;
    let mut cancelled = false;

    let result = format_file_hashes_with_progress(&target.selected, algorithm, &mut |done_bytes| {
        if HASH_JOB_GEN.load(Ordering::Acquire) != my_gen {
            cancelled = true;
            return false;
        }
        let elapsed = started.elapsed();
        let should_push = (!notified && elapsed >= SLOW_HASH_NOTIFY_DELAY)
            || (notified && last_push.elapsed() >= HASH_PROGRESS_THROTTLE);
        if should_push {
            notified = true;
            last_push = std::time::Instant::now();
            let progress = (total_bytes > 0).then(|| (done_bytes as f64 / total_bytes as f64) as f32);
            crate::hash_toast::send(crate::hash_toast::ToastEvent::Progress {
                job_id: my_gen,
                algorithm: alg_label,
                subtitle: subtitle.clone(),
                progress,
            });
        }
        true
    });

    if cancelled || HASH_JOB_GEN.load(Ordering::Acquire) != my_gen {
        return;
    }
    if let Some(text) = result {
        set_clipboard_text(&text);
        if notified {
            crate::hash_toast::send(crate::hash_toast::ToastEvent::Done {
                job_id: my_gen,
                algorithm: alg_label,
                subtitle,
            });
        }
    } else {
        crate::hash_toast::send(crate::hash_toast::ToastEvent::Error {
            job_id: my_gen,
            subtitle,
        });
    }
}

pub(super) fn file_ext_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

pub(super) fn is_image_extension(path: &Path) -> bool {
    matches!(
        file_ext_lower(path).as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "jfif"
            | "bmp"
            | "dib"
            | "gif"
            | "tif"
            | "tiff"
            | "webp"
            | "ico"
            | "cur"
            | "heic"
            | "heif"
            | "avif"
            | "jxl"
            | "jxr"
            | "wdp"
            | "hdp"
    )
}

pub(super) fn is_known_binary_extension(path: &Path) -> bool {
    matches!(
        file_ext_lower(path).as_str(),
        "exe"
            | "dll"
            | "sys"
            | "drv"
            | "ocx"
            | "lib"
            | "obj"
            | "pdb"
            | "msi"
            | "msp"
            | "cab"
            | "zip"
            | "7z"
            | "rar"
            | "tar"
            | "gz"
            | "bz2"
            | "xz"
            | "zst"
            | "mp3"
            | "wav"
            | "flac"
            | "ogg"
            | "opus"
            | "m4a"
            | "aac"
            | "wma"
            | "mp4"
            | "mkv"
            | "avi"
            | "mov"
            | "wmv"
            | "webm"
            | "flv"
            | "m4v"
            | "iso"
            | "img"
            | "vhd"
            | "vhdx"
            | "wim"
            | "esd"
            | "dmg"
            | "ttf"
            | "otf"
            | "woff"
            | "woff2"
            | "eot"
            | "pdf"
            | "doc"
            | "docx"
            | "xls"
            | "xlsx"
            | "ppt"
            | "pptx"
            | "db"
            | "sqlite"
            | "sqlite3"
            | "class"
            | "pyc"
            | "so"
            | "dylib"
    )
}

pub(super) fn is_png_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

pub(super) fn looks_like_image_magic(bytes: &[u8]) -> bool {
    is_png_magic(bytes)
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"BM")
        || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || bytes.starts_with(&[b'I', b'I', 0x2A, 0x00])
        || bytes.starts_with(&[b'M', b'M', 0x00, 0x2A])
        || bytes.starts_with(&[0x00, 0x00, 0x01, 0x00])
        || bytes.starts_with(&[0x00, 0x00, 0x02, 0x00])
}

pub(super) fn build_copy_file_contents_entry(selected: &[PathBuf]) -> Option<MenuEntry> {
    if selected.len() != 1 {
        return None;
    }
    let path = &selected[0];
    if is_known_binary_extension(path) {
        return None;
    }
    let s = crate::i18n::active_language().strings();
    let (label, icon) = if is_image_extension(path) {
        (s.menu_copy_image, "copy")
    } else {
        (s.menu_copy_file_contents, "file-text")
    };
    Some(item(CMD_COPY_FILE_CONTENTS, label, None, false, icon))
}

pub(super) fn decode_text_bytes(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return Some(String::new());
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        if rest.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        if rest.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    let utf8_slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if !utf8_slice.contains(&0)
        && let Ok(text) = std::str::from_utf8(utf8_slice)
    {
        return Some(text.to_string());
    }
    // Fall back to system ANSI code page only for non-NUL text with minimal control bytes.
    if bytes.contains(&0) {
        return None;
    }
    let control_count = bytes
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\t' | b'\r' | b'\n' | 0x0C))
        .count();
    if control_count * 100 > bytes.len() {
        return None;
    }
    let Ok(in_len) = i32::try_from(bytes.len()) else {
        return None;
    };
    unsafe {
        let wide_len = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        if wide_len <= 0 {
            return None;
        }
        let mut wide = vec![0u16; wide_len as usize];
        let written = MultiByteToWideChar(
            CP_ACP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut wide),
        );
        if written <= 0 || in_len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&wide[..written as usize]))
    }
}

pub(super) fn format_cf_html(html: &str) -> Vec<u8> {
    const START_MARK: &str = "<!--StartFragment-->";
    const END_MARK: &str = "<!--EndFragment-->";
    const HEADER_TEMPLATE: &str = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n";

    let body = if html.contains(START_MARK) && html.contains(END_MARK) {
        html.to_string()
    } else if let Some(body_start) = html.to_ascii_lowercase().find("<body")
        && let Some(tag_end_rel) = html[body_start..].find('>')
        && let Some(body_close) = html.to_ascii_lowercase().rfind("</body>")
        && body_start + tag_end_rel + 1 <= body_close
    {
        let inner_start = body_start + tag_end_rel + 1;
        format!(
            "{}{START_MARK}{}{END_MARK}{}",
            &html[..inner_start],
            &html[inner_start..body_close],
            &html[body_close..]
        )
    } else {
        format!("{START_MARK}{html}{END_MARK}")
    };

    let header_len = HEADER_TEMPLATE.len();
    let start_html = header_len;
    let end_html = header_len + body.len();
    let start_frag = body
        .find(START_MARK)
        .map(|i| header_len + i + START_MARK.len())
        .unwrap_or(start_html);
    let end_frag = body
        .find(END_MARK)
        .map(|i| header_len + i)
        .unwrap_or(end_html);

    let mut out = format!(
        "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_frag:010}\r\nEndFragment:{end_frag:010}\r\n{body}"
    )
    .into_bytes();
    out.push(0);
    out
}

pub(super) fn utf16_nul_bytes(text: &str) -> Vec<u8> {
    let wide = wide_null(text);
    let mut bytes = Vec::with_capacity(wide.len() * 2);
    for unit in wide {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
}

pub(super) fn register_clipboard_fmt(name: &str) -> u32 {
    let wide = wide_null(name);
    unsafe { RegisterClipboardFormatW(PCWSTR(wide.as_ptr())) }
}

pub(super) fn exif_transform_option(orientation: u16) -> WICBitmapTransformOptions {
    match orientation {
        2 => WICBitmapTransformFlipHorizontal,
        3 => WICBitmapTransformRotate180,
        4 => WICBitmapTransformFlipVertical,
        5 => WICBitmapTransformOptions(WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0),
        6 => WICBitmapTransformRotate90,
        7 => WICBitmapTransformOptions(WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0),
        8 => WICBitmapTransformRotate270,
        _ => WICBitmapTransformOptions(0),
    }
}

pub(super) fn decode_image_to_clipboard_formats(bytes: &[u8], is_png: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    with_com_sta(|| unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;

        let in_hmem = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
        let in_ptr = GlobalLock(in_hmem);
        if in_ptr.is_null() {
            let _ = GlobalFree(Some(in_hmem));
            return None;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), in_ptr.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(in_hmem);

        let in_stream = match CreateStreamOnHGlobal(in_hmem, true) {
            Ok(s) => s,
            Err(_) => {
                let _ = GlobalFree(Some(in_hmem));
                return None;
            }
        };

        let decoder = factory
            .CreateDecoderFromStream(&in_stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;

        // Honor EXIF orientation when present so phone JPEGs paste upright.
        let mut transform = WICBitmapTransformOptions(0);
        if let Ok(reader) = frame.GetMetadataQueryReader() {
            let mut pv = PROPVARIANT::default();
            if reader
                .GetMetadataByName(w!("System.Photo.Orientation"), &raw mut pv)
                .is_ok()
            {
                if pv.Anonymous.Anonymous.vt.0 == 18 /* VT_UI2 */ {
                    transform = exif_transform_option(pv.Anonymous.Anonymous.Anonymous.uiVal);
                }
                let _ = PropVariantClear(&raw mut pv);
            }
        }

        let source: IWICBitmapSource = if transform.0 != 0 {
            let rotator: IWICBitmapFlipRotator = factory.CreateBitmapFlipRotator().ok()?;
            rotator.Initialize(&frame, transform).ok()?;
            rotator.cast().ok()?
        } else {
            frame.cast().ok()?
        };

        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &source,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;

        let mut width = 0u32;
        let mut height = 0u32;
        converter.GetSize(&raw mut width, &raw mut height).ok()?;
        if width == 0 || height == 0 || (width as u64) * (height as u64) > MAX_COPY_IMAGE_PIXELS {
            return None;
        }
        let stride = width.checked_mul(4)?;
        let pixel_bytes = (stride as usize).checked_mul(height as usize)?;
        let mut pixels = vec![0u8; pixel_bytes];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut pixels)
            .ok()?;

        // Bottom-up 32-bit BI_RGB CF_DIB works across legacy and modern Windows apps.
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: height as i32,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: pixel_bytes as u32,
            ..Default::default()
        };
        let mut dib = Vec::with_capacity(size_of::<BITMAPINFOHEADER>() + pixel_bytes);
        let hdr_bytes = std::slice::from_raw_parts(
            (&raw const header).cast::<u8>(),
            size_of::<BITMAPINFOHEADER>(),
        );
        dib.extend_from_slice(hdr_bytes);
        let row_len = stride as usize;
        for y in (0..height as usize).rev() {
            let start = y * row_len;
            dib.extend_from_slice(&pixels[start..start + row_len]);
        }

        // Preserve exact PNG bytes untouched when the file is already PNG with no rotation.
        let png_bytes = if is_png && transform.0 == 0 {
            bytes.to_vec()
        } else {
            let out_stream = CreateStreamOnHGlobal(Default::default(), true).ok()?;
            let encoder = factory
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
                .ok()?;
            encoder
                .Initialize(&out_stream, WICBitmapEncoderNoCache)
                .ok()?;
            let mut frame_enc = None;
            let mut props = None;
            encoder
                .CreateNewFrame(&raw mut frame_enc, &raw mut props)
                .ok()?;
            let frame_enc = frame_enc?;
            frame_enc.Initialize(props.as_ref()).ok()?;
            frame_enc.SetSize(width, height).ok()?;
            let bgra_source: IWICBitmapSource = converter.cast().ok()?;
            frame_enc.WriteSource(&bgra_source, std::ptr::null()).ok()?;
            frame_enc.Commit().ok()?;
            encoder.Commit().ok()?;

            let out_hmem = GetHGlobalFromStream(&out_stream).ok()?;
            let out_len = GlobalSize(out_hmem);
            let out_ptr = GlobalLock(out_hmem);
            if out_ptr.is_null() || out_len == 0 {
                return None;
            }
            let data = std::slice::from_raw_parts(out_ptr.cast::<u8>(), out_len).to_vec();
            let _ = GlobalUnlock(out_hmem);
            data
        };

        Some((png_bytes, dib))
    })
}

pub(super) fn copy_file_contents_action(target: &ExplorerTarget) {
    let Some(path) = target.selected.first() else {
        return;
    };
    let s = crate::i18n::active_language().strings();
    let subtitle = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let notify = |title: &str, is_error: bool| {
        crate::hash_toast::send(crate::hash_toast::ToastEvent::Notice {
            title: title.to_string(),
            subtitle: subtitle.clone(),
            is_error,
        });
    };

    let Ok(meta) = std::fs::metadata(path) else {
        notify(s.copy_contents_failed, true);
        return;
    };
    if !meta.is_file() {
        return;
    }

    let ext = file_ext_lower(path);
    let is_img_ext = is_image_extension(path);
    let file_len = meta.len();

    // Sniff magic bytes before imposing the smaller text limit so misnamed images still copy as images.
    let mut header = [0u8; 16];
    let head_len = std::fs::File::open(path)
        .ok()
        .and_then(|mut f| std::io::Read::read(&mut f, &mut header).ok())
        .unwrap_or(0);
    let head = &header[..head_len];
    let try_image = is_img_ext || looks_like_image_magic(head);

    let max_bytes = if try_image {
        MAX_COPY_IMAGE_BYTES
    } else {
        MAX_COPY_TEXT_BYTES
    };
    if file_len > max_bytes {
        notify(s.copy_contents_too_large, true);
        return;
    }

    let Ok(bytes) = std::fs::read(path) else {
        notify(s.copy_contents_failed, true);
        return;
    };

    if try_image {
        let is_png = is_png_magic(&bytes);
        if let Some((png_bytes, dib_bytes)) = decode_image_to_clipboard_formats(&bytes, is_png) {
            let png_fmt = register_clipboard_fmt("PNG");
            let mut formats: Vec<(u32, &[u8])> = Vec::with_capacity(2);
            if png_fmt != 0 {
                formats.push((png_fmt, &png_bytes));
            }
            formats.push((CF_DIB_FMT, &dib_bytes));
            if set_clipboard_formats(&formats) {
                notify(s.copy_contents_copied_image, false);
            } else {
                notify(s.copy_contents_failed, true);
            }
            return;
        }
        if is_img_ext {
            notify(s.copy_contents_failed, true);
            return;
        }
    }

    let Some(text) = decode_text_bytes(&bytes) else {
        notify(s.copy_contents_binary, true);
        return;
    };

    let wide_bytes = utf16_nul_bytes(&text);
    let mut owned_extra: Vec<(u32, Vec<u8>)> = Vec::new();
    match ext.as_str() {
        "html" | "htm" => {
            let fmt = register_clipboard_fmt("HTML Format");
            if fmt != 0 {
                owned_extra.push((fmt, format_cf_html(&text)));
            }
        }
        "rtf" => {
            let fmt = register_clipboard_fmt("Rich Text Format");
            if fmt != 0 {
                let mut rtf_bytes = bytes;
                if rtf_bytes.last() != Some(&0) {
                    rtf_bytes.push(0);
                }
                owned_extra.push((fmt, rtf_bytes));
            }
        }
        "csv" => {
            let fmt = register_clipboard_fmt("Csv");
            if fmt != 0 {
                let mut csv_bytes = text.as_bytes().to_vec();
                csv_bytes.push(0);
                owned_extra.push((fmt, csv_bytes));
            }
        }
        _ if ext == "svg"
            || (text.trim_start().starts_with("<svg")
                || (text.trim_start().starts_with("<?xml") && text.contains("<svg"))) =>
        {
            let fmt = register_clipboard_fmt("image/svg+xml");
            if fmt != 0 {
                owned_extra.push((fmt, text.as_bytes().to_vec()));
            }
        }
        _ => {}
    }

    let mut formats: Vec<(u32, &[u8])> = Vec::with_capacity(1 + owned_extra.len());
    for (fmt, buf) in &owned_extra {
        formats.push((*fmt, buf.as_slice()));
    }
    formats.push((CF_UNICODETEXT_FMT, &wide_bytes));

    if set_clipboard_formats(&formats) {
        notify(s.copy_contents_copied_text, false);
    } else {
        notify(s.copy_contents_failed, true);
    }
}

pub(super) fn copy_paths_for_cmd(target: &ExplorerTarget, cmd: u32) {
    if let Some(text) = format_copy_paths(target, cmd) {
        set_clipboard_text(&text);
    }
}

pub(super) fn copy_relative_targets(target: &ExplorerTarget) -> &[PathBuf] {
    if target.selected.is_empty() {
        std::slice::from_ref(&target.folder)
    } else {
        &target.selected
    }
}

pub(super) fn component_key(comp: std::path::Component<'_>) -> String {
    comp.as_os_str().to_string_lossy().to_lowercase()
}

pub(super) fn common_ancestor_dir(paths: &[PathBuf], is_bg_folder: bool) -> Option<PathBuf> {
    if paths.is_empty() {
        return None;
    }
    let parent_of = |p: &Path| -> Option<PathBuf> {
        p.parent()
            .filter(|par| !par.as_os_str().is_empty())
            .map(Path::to_path_buf)
    };
    let bases: Vec<PathBuf> = if is_bg_folder {
        vec![parent_of(&paths[0])?]
    } else {
        let mut out = Vec::with_capacity(paths.len());
        for p in paths {
            out.push(parent_of(p)?);
        }
        out
    };

    let first_comps: Vec<_> = bases[0].components().collect();
    if first_comps.is_empty()
        || !first_comps
            .iter()
            .any(|c| matches!(c, std::path::Component::RootDir))
    {
        return None;
    }
    let mut shared_len = first_comps.len();
    for other in &bases[1..] {
        let other_comps: Vec<_> = other.components().collect();
        let mut matched = 0;
        for (a, b) in first_comps.iter().take(shared_len).zip(other_comps.iter()) {
            if component_key(*a) == component_key(*b) {
                matched += 1;
            } else {
                break;
            }
        }
        shared_len = matched;
        if shared_len == 0 {
            return None;
        }
    }
    let mut common = PathBuf::new();
    for comp in first_comps.into_iter().take(shared_len) {
        common.push(comp.as_os_str());
    }
    if !common
        .components()
        .any(|c| matches!(c, std::path::Component::RootDir))
    {
        return None;
    }
    Some(common)
}

pub(super) fn relative_ancestor_bases(target: &ExplorerTarget) -> (Vec<PathBuf>, bool) {
    let paths = copy_relative_targets(target);
    let Some(deepest) = common_ancestor_dir(paths, target.selected.is_empty()) else {
        return (Vec::new(), false);
    };
    let mut full: Vec<PathBuf> = deepest
        .ancestors()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .collect();
    full.reverse();
    if full.len() <= MAX_RELATIVE_ANCESTORS {
        (full, false)
    } else {
        let keep_tail = MAX_RELATIVE_ANCESTORS.saturating_sub(1);
        let tail_start = full.len() - keep_tail;
        let mut capped = Vec::with_capacity(MAX_RELATIVE_ANCESTORS);
        capped.push(full[0].clone());
        capped.extend(full[tail_start..].iter().cloned());
        (capped, true)
    }
}

pub(super) fn relative_path_between(target: &Path, base_dir: &Path, forward_slashes: bool) -> String {
    let sep = if forward_slashes { "/" } else { "\\" };
    let t_comps: Vec<_> = target.components().collect();
    let b_comps: Vec<_> = base_dir.components().collect();

    let mut common = 0;
    for (a, b) in t_comps.iter().zip(b_comps.iter()) {
        if component_key(*a) == component_key(*b) {
            common += 1;
        } else {
            break;
        }
    }
    // Cross-drive or non-matching root: no relative path exists on Windows.
    if common == 0 {
        let s = target.to_string_lossy();
        return if forward_slashes {
            s.replace('\\', "/")
        } else {
            s.into_owned()
        };
    }

    let mut parts = Vec::new();
    for comp in &b_comps[common..] {
        if !matches!(
            comp,
            std::path::Component::RootDir | std::path::Component::CurDir
        ) {
            parts.push("..".to_string());
        }
    }
    for comp in &t_comps[common..] {
        if !matches!(
            comp,
            std::path::Component::RootDir | std::path::Component::CurDir
        ) {
            parts.push(comp.as_os_str().to_string_lossy().into_owned());
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join(sep)
    }
}

pub(super) fn format_relative_paths(
    paths: &[PathBuf],
    base_dir: &Path,
    forward_slashes: bool,
) -> Option<String> {
    let lines: Vec<String> = paths
        .iter()
        .map(|p| relative_path_between(p, base_dir, forward_slashes))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}

pub(super) fn format_relative_preview(
    paths: &[PathBuf],
    base_dir: &Path,
    forward_slashes: bool,
) -> String {
    let sep = if forward_slashes { '/' } else { '\\' };
    let first = relative_path_between(&paths[0], base_dir, forward_slashes);
    let shortened = if first.chars().count() <= RELATIVE_PREVIEW_MAX_CHARS {
        first
    } else {
        let parts: Vec<&str> = first.split(sep).collect();
        if parts.len() >= 3 {
            let head = parts[0];
            let tail_two = format!("{}{sep}{}", parts[parts.len() - 2], parts[parts.len() - 1]);
            let with_two = format!("{head}{sep}…{sep}{tail_two}");
            if with_two.chars().count() <= RELATIVE_PREVIEW_MAX_CHARS {
                with_two
            } else {
                format!("{head}{sep}…{sep}{}", parts[parts.len() - 1])
            }
        } else {
            let chars: Vec<char> = first.chars().collect();
            let keep = RELATIVE_PREVIEW_MAX_CHARS.saturating_sub(1);
            let head_len = keep / 3;
            let tail_len = keep - head_len;
            let head: String = chars[..head_len].iter().collect();
            let tail: String = chars[chars.len() - tail_len..].iter().collect();
            format!("{head}…{tail}")
        }
    };
    if paths.len() > 1 {
        format!("{shortened} (+{})", paths.len() - 1)
    } else {
        shortened
    }
}

pub(super) fn is_local_drive_for_git_probe(root: &Path) -> bool {
    let s = root.to_string_lossy();
    // Skip UNC paths (`\\server\share`) and verbatim UNC (`\\?\UNC\...`).
    if (s.starts_with(r"\\") && !s.starts_with(r"\\?\"))
        || s.to_ascii_lowercase().starts_with(r"\\?\unc\")
    {
        return false;
    }
    let mut normalized = s.into_owned();
    if !normalized.ends_with('\\') {
        normalized.push('\\');
    }
    let wide = wide_null(&normalized);
    // DRIVE_REMOVABLE = 2, DRIVE_FIXED = 3, DRIVE_RAMDISK = 6.
    matches!(unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) }, 2 | 3 | 6)
}

pub(super) fn ancestor_display_name(dir: &Path, is_root: bool) -> String {
    if is_root {
        let s = dir.to_string_lossy().into_owned();
        if s.starts_with(r"\\") {
            s.trim_end_matches('\\').to_string()
        } else {
            s
        }
    } else {
        dir.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| dir.to_string_lossy().into_owned())
    }
}

pub(super) fn build_copy_relative_submenu_inner(
    target: &ExplorerTarget,
    default_fmt: crate::config::CopyPathFormat,
    probe_git: bool,
) -> Option<MenuEntry> {
    let (ancestors, truncated) = relative_ancestor_bases(target);
    if ancestors.is_empty() {
        return None;
    }
    let paths = copy_relative_targets(target);
    let forward_slashes = matches!(default_fmt, crate::config::CopyPathFormat::ForwardSlashes);
    let allow_git = probe_git && is_local_drive_for_git_probe(&ancestors[0]);
    let s = crate::i18n::active_language().strings();

    let mut children = Vec::with_capacity(ancestors.len() + 5);
    children.push(MenuEntry::Item {
        id: CMD_COPY_RELATIVE_HEADER,
        label: s.copy_relative_header_base.into(),
        shortcut: Some(s.copy_relative_header_preview.into()),
        disabled: true,
        checked: false,
        radio: false,
        icon: None,
        mnemonic: None,
    });
    children.push(MenuEntry::Separator);

    let last_idx = ancestors.len() - 1;
    for (idx, dir) in ancestors.iter().enumerate() {
        if truncated && idx == 1 {
            children.push(MenuEntry::Item {
                id: 0,
                label: "…".into(),
                shortcut: None,
                disabled: true,
                checked: false,
                radio: false,
                icon: Some(MenuIcon::Named("ellipsis".into())),
                mnemonic: None,
            });
        }
        let is_root = idx == 0;
        let is_git = allow_git && dir.join(".git").exists();
        let mut label = ancestor_display_name(dir, is_root);
        if is_git {
            label.push_str(" (.git)");
        }
        let icon_name = if is_git {
            "star"
        } else if idx == last_idx {
            "folder-open"
        } else {
            "folder"
        };
        let preview = format_relative_preview(paths, dir, forward_slashes);
        // Build directly without parse_menu_label so folder names containing `&` stay intact.
        children.push(MenuEntry::Item {
            id: CMD_COPY_RELATIVE_BASE + idx as u32,
            label,
            shortcut: Some(preview),
            disabled: false,
            checked: false,
            radio: false,
            icon: Some(MenuIcon::Named(icon_name.into())),
            mnemonic: None,
        });
    }

    children.push(MenuEntry::Separator);
    children.push(item(
        CMD_COPY_RELATIVE_PICK,
        s.copy_relative_pick,
        None,
        false,
        "folder-plus",
    ));

    Some(MenuEntry::Submenu {
        label: s.menu_copy_relative_path.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("folder-open".into())),
        mnemonic: None,
        children,
    })
}

pub(super) fn copy_relative_for_index(target: &ExplorerTarget, id: u32) {
    let idx = (id - CMD_COPY_RELATIVE_BASE) as usize;
    let (ancestors, _) = relative_ancestor_bases(target);
    let Some(base_dir) = ancestors.get(idx) else {
        return;
    };
    let forward_slashes = matches!(
        active_copy_path_default(),
        crate::config::CopyPathFormat::ForwardSlashes
    );
    if let Some(text) = format_relative_paths(copy_relative_targets(target), base_dir, forward_slashes)
    {
        set_clipboard_text(&text);
    }
}

pub(super) fn pick_and_copy_relative_path(target: &ExplorerTarget) {
    let paths = copy_relative_targets(target).to_vec();
    let initial = common_ancestor_dir(&paths, target.selected.is_empty())
        .unwrap_or_else(|| target.folder.clone());
    let owner_hwnd = target.top_hwnd;
    let forward_slashes = matches!(
        active_copy_path_default(),
        crate::config::CopyPathFormat::ForwardSlashes
    );
    let title = crate::i18n::active_language()
        .strings()
        .copy_relative_pick_title
        .to_string();

    std::thread::spawn(move || {
        if let Some(picked) =
            crate::installer::ops::pick_folder_dialog(owner_hwnd, &title, Some(&initial))
            && let Some(text) = format_relative_paths(&paths, &picked, forward_slashes)
        {
            set_clipboard_text(&text);
        }
    });
}

pub(super) fn resolve_shortcut_target(lnk_path: &Path) -> Option<String> {
    with_com_sta(|| unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL).ok()?;
        let persist: IPersistFile = link.cast().ok()?;
        let wide = wide_null(&lnk_path.to_string_lossy());
        persist.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let resolved = String::from_utf16_lossy(&buf[..len]);
        (!resolved.is_empty()).then_some(resolved)
    })
}

pub(crate) fn set_clipboard_formats(formats: &[(u32, &[u8])]) -> bool {
    if formats.is_empty() {
        return false;
    }
    unsafe {
        let mut opened = false;
        for attempt in 0..4 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            if attempt < 3 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        if !opened {
            return false;
        }
        let _ = EmptyClipboard();
        let mut ok = false;
        for &(fmt, data) in formats {
            if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, data.len()) {
                let ptr = GlobalLock(hmem);
                if !ptr.is_null() {
                    if !data.is_empty() {
                        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u8>(), data.len());
                    }
                    let _ = GlobalUnlock(hmem);
                    if SetClipboardData(fmt, Some(HANDLE(hmem.0))).is_ok() {
                        ok = true;
                    } else {
                        let _ = GlobalFree(Some(hmem));
                    }
                } else {
                    let _ = GlobalFree(Some(hmem));
                }
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

pub(crate) fn set_clipboard_text(text: &str) {
    let wide = utf16_nul_bytes(text);
    set_clipboard_formats(&[(CF_UNICODETEXT_FMT, &wide)]);
}

