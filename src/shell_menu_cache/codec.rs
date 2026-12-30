use super::*;

pub(super) fn is_loading_placeholder_entry(entry: &MenuEntry) -> bool {
    matches!(
        entry,
        MenuEntry::Item {
            id: 0,
            disabled: true,
            ..
        }
    )
}

pub(super) fn replace_cached_submenu_children(
    entries: &mut [CachedEntry],
    norm_label: &str,
    next_children: &[CachedEntry],
) -> bool {
    let mut changed = false;
    for entry in entries.iter_mut() {
        if let CachedEntry::Submenu {
            label, children, ..
        } = entry
        {
            if normalize_label(label) == norm_label {
                if children.as_slice() != next_children {
                    *children = next_children.to_vec();
                    changed = true;
                }
            } else if replace_cached_submenu_children(children, norm_label, next_children) {
                changed = true;
            }
        }
    }
    changed
}

pub(super) fn preserve_list_submenu_children(new_entries: &mut [CachedEntry], old_entries: &[CachedEntry]) {
    for entry in new_entries.iter_mut() {
        if let CachedEntry::Submenu {
            label, children, ..
        } = entry
        {
            let norm = normalize_label(label);
            if let Some(CachedEntry::Submenu {
                children: old_children,
                ..
            }) = old_entries.iter().find(|e| {
                matches!(e, CachedEntry::Submenu { label: ol, .. } if normalize_label(ol) == norm)
            }) {
                if children.is_empty() && !old_children.is_empty() {
                    *children = old_children.clone();
                } else if !children.is_empty() && !old_children.is_empty() {
                    preserve_list_submenu_children(children, old_children);
                }
            }
        }
    }
}

pub(super) fn preserve_kind_submenu_children(new_snap: &mut KindSnapshot, old_snap: &KindSnapshot) {
    preserve_list_submenu_children(&mut new_snap.drive_actions, &old_snap.drive_actions);
    preserve_list_submenu_children(&mut new_snap.primary_app_verbs, &old_snap.primary_app_verbs);
    preserve_list_submenu_children(&mut new_snap.app_extensions, &old_snap.app_extensions);
    if let (Some(nw), Some(ow)) = (new_snap.open_with.as_mut(), old_snap.open_with.as_ref()) {
        preserve_list_submenu_children(std::slice::from_mut(nw), std::slice::from_ref(ow));
    }
    if let (Some(nc), Some(oc)) = (new_snap.compress_to.as_mut(), old_snap.compress_to.as_ref()) {
        preserve_list_submenu_children(std::slice::from_mut(nc), std::slice::from_ref(oc));
    }
}

pub(super) fn to_cached_entry(
    entry: &MenuEntry,
    icons: &mut HashMap<String, Vec<u8>>,
    depth: usize,
) -> Option<CachedEntry> {
    if depth > MAX_SUBMENU_DEPTH {
        return None;
    }
    match entry {
        MenuEntry::Separator => Some(CachedEntry::Separator),
        MenuEntry::Header { .. } => None,
        MenuEntry::Item {
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
            ..
        } => {
            if is_loading_placeholder_entry(entry) {
                return None;
            }
            Some(CachedEntry::Item {
                label: label.clone(),
                shortcut: shortcut.clone(),
                disabled: *disabled,
                checked: *checked,
                radio: *radio,
                icon: icon.as_ref().and_then(|i| to_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
        MenuEntry::Submenu {
            label,
            disabled,
            children,
            icon,
            mnemonic,
        } => {
            let cached_children = if depth >= MAX_SUBMENU_DEPTH
                || (children.len() == 1 && is_loading_placeholder_entry(&children[0]))
            {
                Vec::new()
            } else {
                children
                    .iter()
                    .filter_map(|c| to_cached_entry(c, icons, depth + 1))
                    .collect()
            };
            Some(CachedEntry::Submenu {
                label: label.clone(),
                disabled: *disabled,
                children: cached_children,
                icon: icon.as_ref().and_then(|i| to_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
    }
}

pub(super) fn from_cached_entry(
    entry: &CachedEntry,
    icons: &HashMap<String, Vec<u8>>,
    parent_path: &str,
    cached_labels: &mut Vec<String>,
) -> Option<MenuEntry> {
    match entry {
        CachedEntry::Separator => Some(MenuEntry::Separator),
        CachedEntry::Item {
            label,
            shortcut,
            disabled,
            checked,
            radio,
            icon,
            mnemonic,
        } => {
            let id = if *disabled {
                0
            } else {
                let idx = cached_labels.len() as u32;
                let max_ids = CMD_CACHED_EXT_END - CMD_CACHED_EXT_BASE;
                if idx <= max_ids {
                    let norm = normalize_label(label);
                    let path = if parent_path.is_empty() {
                        norm
                    } else {
                        format!("{parent_path}{PATH_SEP}{norm}")
                    };
                    cached_labels.push(path);
                    CMD_CACHED_EXT_BASE + idx
                } else {
                    0
                }
            };
            Some(MenuEntry::Item {
                id,
                label: label.clone(),
                shortcut: shortcut.clone(),
                disabled: *disabled,
                checked: *checked,
                radio: *radio,
                icon: icon.as_ref().and_then(|i| from_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
        CachedEntry::Submenu {
            label,
            disabled,
            children,
            icon,
            mnemonic,
        } => {
            let norm = normalize_label(label);
            let sub_path = if parent_path.is_empty() {
                norm
            } else {
                format!("{parent_path}{PATH_SEP}{norm}")
            };
            let resolved_children = if children.is_empty() {
                vec![loading_placeholder()]
            } else {
                children
                    .iter()
                    .filter_map(|c| from_cached_entry(c, icons, &sub_path, cached_labels))
                    .collect()
            };
            Some(MenuEntry::Submenu {
                label: label.clone(),
                disabled: *disabled,
                children: resolved_children,
                icon: icon.as_ref().and_then(|i| from_cached_icon(i, icons)),
                mnemonic: *mnemonic,
            })
        }
    }
}

pub(super) fn to_cached_icon(icon: &MenuIcon, icons: &mut HashMap<String, Vec<u8>>) -> Option<CachedIcon> {
    match icon {
        MenuIcon::Named(name) => Some(CachedIcon::Named(name.clone())),
        MenuIcon::Ico(bytes) => intern_icon(icons, bytes).map(CachedIcon::IcoHash),
    }
}

pub(super) fn from_cached_icon(icon: &CachedIcon, icons: &HashMap<String, Vec<u8>>) -> Option<MenuIcon> {
    match icon {
        CachedIcon::Named(name) => Some(MenuIcon::Named(name.clone())),
        CachedIcon::IcoHash(hash) => icons.get(hash).cloned().map(MenuIcon::Ico),
    }
}

pub(super) fn intern_icon(icons: &mut HashMap<String, Vec<u8>>, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    let hash = fnv1a_hex(bytes);
    if !icons.contains_key(&hash) {
        if icons.len() >= MAX_ICONS * 2 {
            // Keep memory bounded between disk GCs.
            return None;
        }
        icons.insert(hash.clone(), bytes.to_vec());
    }
    Some(hash)
}

pub(super) fn collect_entry_icons(entries: &[CachedEntry], keep: &mut impl FnMut(&str)) {
    for e in entries {
        collect_one_entry_icons(e, keep);
    }
}

pub(super) fn collect_one_entry_icons(entry: &CachedEntry, keep: &mut impl FnMut(&str)) {
    match entry {
        CachedEntry::Item { icon, .. } => {
            if let Some(CachedIcon::IcoHash(h)) = icon {
                keep(h);
            }
        }
        CachedEntry::Submenu { icon, children, .. } => {
            if let Some(CachedIcon::IcoHash(h)) = icon {
                keep(h);
            }
            collect_entry_icons(children, keep);
        }
        CachedEntry::Separator => {}
    }
}

pub(super) fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

const B64_ENC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) fn b64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ENC[((n >> 18) & 63) as usize] as char);
        out.push(B64_ENC[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ENC[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ENC[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub(super) fn b64_decode(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a' + 26)),
            b'0'..=b'9' => Some(u32::from(b - b'0' + 52)),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks_exact(4) {
        let v0 = val(chunk[0])?;
        let v1 = val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if pad2 && !pad3 {
            return None;
        }
        let v2 = if pad2 { 0 } else { val(chunk[2])? };
        let v3 = if pad3 { 0 } else { val(chunk[3])? };
        let n = (v0 << 18) | (v1 << 12) | (v2 << 6) | v3;
        out.push(((n >> 16) & 0xFF) as u8);
        if !pad2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !pad3 {
            out.push((n & 0xFF) as u8);
        }
    }
    Some(out)
}

