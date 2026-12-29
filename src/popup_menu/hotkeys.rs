use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HotkeyTarget {
    Item(usize),
    Submenu(usize),
    TopAction(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HotkeyAction {
    ActivateItem(u32),
    OpenSubmenu(usize),
    HighlightItem(usize),
}

pub(super) fn lowercase_char(ch: char) -> char {
    ch.to_lowercase().next().unwrap_or(ch)
}

pub(super) fn extract_hotkey_char(keystroke: &Keystroke) -> Option<char> {
    if let Some(kc) = keystroke.key_char.as_deref() {
        let mut chars = kc.chars();
        if let (Some(c), None) = (chars.next(), chars.next())
            && c.is_alphanumeric()
        {
            return Some(lowercase_char(c));
        }
    }
    let mut chars = keystroke.key.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_alphanumeric()
    {
        return Some(lowercase_char(c));
    }
    None
}

pub(super) fn find_hotkey_action(
    top_actions: &[TopAction],
    items: &[MenuEntry],
    highlighted: Option<usize>,
    ch: char,
    is_root: bool,
) -> Option<HotkeyAction> {
    let target_ch = lowercase_char(ch);

    let collect_matches = |explicit_only: bool| -> Vec<HotkeyTarget> {
        let mut out = Vec::new();
        if is_root {
            for action in top_actions {
                if action.disabled {
                    continue;
                }
                let matched = if explicit_only {
                    action.mnemonic.map(lowercase_char) == Some(target_ch)
                } else {
                    action
                        .label
                        .chars()
                        .find(|c| c.is_alphanumeric())
                        .is_some_and(|c| lowercase_char(c) == target_ch)
                };
                if matched {
                    out.push(HotkeyTarget::TopAction(action.id));
                }
            }
        }
        for (idx, entry) in items.iter().enumerate() {
            match entry {
                MenuEntry::Item {
                    disabled: false,
                    label,
                    mnemonic,
                    ..
                } => {
                    let matched = if explicit_only {
                        mnemonic.map(lowercase_char) == Some(target_ch)
                    } else {
                        label
                            .chars()
                            .find(|c| c.is_alphanumeric())
                            .is_some_and(|c| lowercase_char(c) == target_ch)
                    };
                    if matched {
                        out.push(HotkeyTarget::Item(idx));
                    }
                }
                MenuEntry::Submenu {
                    disabled: false,
                    children,
                    label,
                    mnemonic,
                    ..
                } if !children.is_empty() => {
                    let matched = if explicit_only {
                        mnemonic.map(lowercase_char) == Some(target_ch)
                    } else {
                        label
                            .chars()
                            .find(|c| c.is_alphanumeric())
                            .is_some_and(|c| lowercase_char(c) == target_ch)
                    };
                    if matched {
                        out.push(HotkeyTarget::Submenu(idx));
                    }
                }
                _ => {}
            }
        }
        out
    };

    let mut matches = collect_matches(true);
    if matches.is_empty() {
        matches = collect_matches(false);
    }
    if matches.is_empty() {
        return None;
    }

    if matches.len() == 1 {
        return match matches[0] {
            HotkeyTarget::TopAction(id) => Some(HotkeyAction::ActivateItem(id)),
            HotkeyTarget::Item(idx) => match items.get(idx) {
                Some(MenuEntry::Item { id, .. }) => Some(HotkeyAction::ActivateItem(*id)),
                _ => None,
            },
            HotkeyTarget::Submenu(idx) => Some(HotkeyAction::OpenSubmenu(idx)),
        };
    }

    let row_indices: Vec<usize> = matches
        .iter()
        .filter_map(|m| match m {
            HotkeyTarget::Item(idx) | HotkeyTarget::Submenu(idx) => Some(*idx),
            HotkeyTarget::TopAction(_) => None,
        })
        .collect();
    if !row_indices.is_empty() {
        let next_idx = match highlighted {
            Some(curr) => row_indices
                .iter()
                .copied()
                .find(|&idx| idx > curr)
                .unwrap_or(row_indices[0]),
            None => row_indices[0],
        };
        return Some(HotkeyAction::HighlightItem(next_idx));
    }

    matches.iter().find_map(|m| match m {
        HotkeyTarget::TopAction(id) => Some(HotkeyAction::ActivateItem(*id)),
        _ => None,
    })
}

pub(super) fn keystroke_matches_shortcut(keystroke: &Keystroke, shortcut: &str) -> bool {
    let mut need_ctrl = false;
    let mut need_alt = false;
    let mut need_shift = false;
    let mut target_key: Option<&str> = None;

    for raw_part in shortcut.split('+') {
        let part = raw_part.trim();
        if part.eq_ignore_ascii_case("ctrl") || part.eq_ignore_ascii_case("control") {
            need_ctrl = true;
        } else if part.eq_ignore_ascii_case("alt") {
            need_alt = true;
        } else if part.eq_ignore_ascii_case("shift") {
            need_shift = true;
        } else if !part.is_empty() {
            target_key = Some(part);
        }
    }

    let Some(target) = target_key else {
        return false;
    };
    let mods = keystroke.modifiers;
    if mods.platform
        || mods.control != need_ctrl
        || mods.alt != need_alt
        || mods.shift != need_shift
    {
        return false;
    }

    let k = keystroke.key.as_str();
    if k.eq_ignore_ascii_case(target) {
        return true;
    }
    matches!(
        (target.to_ascii_lowercase().as_str(), k),
        ("del", "delete") | ("esc", "escape") | ("return", "enter")
    )
}

pub(super) fn match_shortcut_action(
    top_actions: &[TopAction],
    items: &[MenuEntry],
    keystroke: &Keystroke,
    is_root: bool,
) -> Option<u32> {
    for entry in items {
        if let MenuEntry::Item {
            id,
            disabled: false,
            shortcut: Some(sc),
            ..
        } = entry
            && !crate::shell_menu::is_copy_relative_cmd(*id)
            && keystroke_matches_shortcut(keystroke, sc)
        {
            return Some(*id);
        }
    }
    if is_root {
        for action in top_actions {
            if action.disabled {
                continue;
            }
            let sc = match crate::shell_menu::normalize_label(&action.label).as_str() {
                "cut" => Some("Ctrl+X"),
                "copy" => Some("Ctrl+C"),
                "paste" => Some("Ctrl+V"),
                "rename" => Some("F2"),
                "delete" => Some("Delete"),
                _ => None,
            };
            if let Some(sc) = sc
                && keystroke_matches_shortcut(keystroke, sc)
            {
                return Some(action.id);
            }
        }
    }
    None
}

