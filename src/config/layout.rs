use std::collections::{BTreeMap, HashMap, HashSet};

use lynxmenu_protocol::{MenuEntry, tidy_entries};
use serde::{Deserialize, Serialize};

/// User-created submenu folder inside a menu profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomSubmenu {
    pub label: String,
    /// Normalized parent submenu path (`""` for the root context menu).
    pub parent: String,
}

/// Optional separator attached to a menu item or submenu (dropped when the item is hidden/pruned).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeparatorPlacement {
    Before,
    After,
    Both,
}

/// How the Edit menu button is exposed on normal (non-editing) context menus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditButtonMode {
    /// Compact floating pill shown over the bottom corner only while holding Ctrl.
    #[default]
    HoldCtrl,
    /// Always show the Edit menu row at the bottom of the root menu.
    Always,
    /// Never show an Edit button; press Ctrl+E to enter Edit mode.
    HotkeyOnly,
    /// Disable Edit button and Ctrl+E completely.
    Disabled,
}

/// Named menu customization profile (ordering, moved items, custom submenus, hidden entries, renames, and shortcuts).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuProfile {
    pub hidden_items: Vec<String>,
    pub item_order: Vec<String>,
    /// Per-context root item order (e.g. `"drive"`, `"desktop_bg"`, `"folder_bg"`, `"virtual_bg"`, `"file"`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub context_orders: BTreeMap<String, Vec<String>>,
    pub submenu_orders: BTreeMap<String, Vec<String>>,
    /// Maps normalized item/submenu label -> target menu path (`""` = root, `"view"` = submenu).
    pub item_moves: BTreeMap<String, String>,
    /// User-created submenus for organizing items.
    pub custom_submenus: Vec<CustomSubmenu>,
    /// Maps normalized original item/submenu label -> custom display label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_renames: BTreeMap<String, String>,
    /// Maps normalized item/submenu key -> attached separator placement (`before` / `after` / `both`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_separators: BTreeMap<String, SeparatorPlacement>,
    pub shortcuts: BTreeMap<String, String>,
    /// Third-party shell extension CLSIDs blocked before COM instantiation in `--shell-host`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_extensions: Vec<String>,
}

impl MenuProfile {
    pub fn has_layout_customizations(&self) -> bool {
        !self.hidden_items.is_empty()
            || !self.item_order.is_empty()
            || !self.context_orders.is_empty()
            || !self.submenu_orders.is_empty()
            || !self.item_moves.is_empty()
            || !self.custom_submenus.is_empty()
            || !self.item_renames.is_empty()
            || !self.item_separators.is_empty()
    }

    pub fn clear_layout(&mut self) {
        self.hidden_items.clear();
        self.item_order.clear();
        self.context_orders.clear();
        self.submenu_orders.clear();
        self.item_moves.clear();
        self.custom_submenus.clear();
        self.item_renames.clear();
        self.item_separators.clear();
    }

    pub fn root_order(&self, context: &str) -> &[String] {
        if !context.is_empty()
            && let Some(order) = self.context_orders.get(context)
        {
            return order.as_slice();
        }
        self.item_order.as_slice()
    }

    pub fn save_root_order(&mut self, context: &str, menu_keys: &[String]) {
        if context.is_empty() {
            self.item_order = merge_item_order(&self.item_order, menu_keys);
        } else {
            let existing = self
                .context_orders
                .get(context)
                .map_or(&[] as &[String], Vec::as_slice);
            let merged = merge_item_order(existing, menu_keys);
            self.context_orders.insert(context.to_string(), merged);
        }
    }

    pub fn is_item_hidden(&self, label: &str) -> bool {
        let key = normalize_item_key(label);
        !key.is_empty()
            && self
                .hidden_items
                .iter()
                .any(|h| normalize_item_key(h) == key)
    }

    /// Toggles visibility of a menu entry by label. Returns `true` if the item is now hidden.
    pub fn toggle_hidden_item(&mut self, label: &str) -> bool {
        let key = normalize_item_key(label);
        if key.is_empty() {
            return false;
        }
        let before = self.hidden_items.len();
        self.hidden_items.retain(|h| normalize_item_key(h) != key);
        if self.hidden_items.len() == before {
            self.hidden_items.push(key);
            true
        } else {
            false
        }
    }

    pub fn is_custom_submenu(&self, parent_path: &str, label: &str) -> bool {
        let p = normalize_item_key(parent_path);
        let l = normalize_item_key(label);
        self.custom_submenus
            .iter()
            .any(|s| normalize_item_key(&s.parent) == p && normalize_item_key(&s.label) == l)
    }

    pub fn display_label<'a>(&'a self, label: &'a str) -> &'a str {
        display_label_from(&self.item_renames, label)
    }

    /// Sets or clears a custom display label for `orig_label`. Returns `true` if changed.
    pub fn set_item_rename(&mut self, orig_label: &str, new_label: &str) -> bool {
        let key = normalize_item_key(orig_label);
        if key.is_empty() {
            return false;
        }
        let trimmed = new_label.trim();
        if trimmed.is_empty() || trimmed == orig_label.trim() {
            self.item_renames.remove(&key).is_some()
        } else {
            let prev = self.item_renames.insert(key, trimmed.to_string());
            prev.as_deref() != Some(trimmed)
        }
    }
    /// Returns the attached separator placement for `label`, if any.
    #[cfg(test)]
    pub fn separator_for(&self, label: &str) -> Option<SeparatorPlacement> {
        separator_for_map(&self.item_separators, label)
    }

    /// Sets or clears an item-attached separator for `label`. Returns `true` if changed.
    #[cfg(test)]
    pub fn set_item_separator(
        &mut self,
        label: &str,
        placement: Option<SeparatorPlacement>,
    ) -> bool {
        let key = normalize_item_key(label);
        if key.is_empty() {
            return false;
        }
        match placement {
            Some(p) => self.item_separators.insert(key, p) != Some(p),
            None => self.item_separators.remove(&key).is_some(),
        }
    }
}

fn separator_for_map(
    separators: &BTreeMap<String, SeparatorPlacement>,
    label: &str,
) -> Option<SeparatorPlacement> {
    if separators.is_empty() {
        return None;
    }
    let key = normalize_item_key(label);
    if let Some(&p) = separators.get(&key) {
        return Some(p);
    }
    let raw = label.trim().to_lowercase();
    if raw != key {
        return separators.get(&raw).copied();
    }
    None
}

pub(super) fn apply_item_separators(
    entries: Vec<MenuEntry>,
    separators: &BTreeMap<String, SeparatorPlacement>,
) -> Vec<MenuEntry> {
    if separators.is_empty() {
        return entries;
    }
    let mut out = Vec::with_capacity(entries.len() * 2);
    for entry in entries {
        let placement = match &entry {
            MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                separator_for_map(separators, label)
            }
            MenuEntry::Separator | MenuEntry::Header { .. } => None,
        };
        if matches!(
            placement,
            Some(SeparatorPlacement::Before | SeparatorPlacement::Both)
        ) {
            out.push(MenuEntry::Separator);
        }
        out.push(entry);
        if matches!(
            placement,
            Some(SeparatorPlacement::After | SeparatorPlacement::Both)
        ) {
            out.push(MenuEntry::Separator);
        }
    }
    tidy_entries(out)
}

fn has_empty_submenu(entries: &[MenuEntry]) -> bool {
    entries.iter().any(|entry| match entry {
        MenuEntry::Submenu { children, .. } => {
            children.iter().all(|c| matches!(c, MenuEntry::Separator))
                || has_empty_submenu(children)
        }
        _ => false,
    })
}

pub(super) fn prune_empty_submenus(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
                mnemonic,
            } => {
                let pruned = prune_empty_submenus(children);
                if pruned.is_empty() {
                    continue;
                }
                out.push(MenuEntry::Submenu {
                    label,
                    disabled,
                    children: pruned,
                    icon,
                    mnemonic,
                });
            }
            other => out.push(other),
        }
    }
    tidy_entries(out)
}

/// Resolves an item's display label from a rename map without allocating when empty.
pub fn display_label_from<'a>(renames: &'a BTreeMap<String, String>, label: &'a str) -> &'a str {
    if renames.is_empty() {
        return label;
    }
    let key = normalize_item_key(label);
    if let Some(renamed) = renames.get(&key) {
        return renamed.as_str();
    }
    let raw = label.trim().to_lowercase();
    if raw != key
        && let Some(renamed) = renames.get(&raw)
    {
        return renamed.as_str();
    }
    label
}


/// Canonical comparison key for matching menu entries across sessions, file types, and Windows locales.
pub fn normalize_item_key(label: &str) -> String {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(canon) = crate::mui::canonical_key(trimmed) {
        return canon.to_owned();
    }
    if let Some(canon) = crate::i18n::canonical_menu_key(trimmed) {
        return canon.to_owned();
    }
    trimmed.to_lowercase()
}

/// Joins a parent submenu path (`""` for root) and a child label into a normalized path key.
pub fn join_menu_path(parent: &str, label: &str) -> String {
    let p = parent.trim();
    let c = normalize_item_key(label);
    if p.is_empty() {
        c
    } else if c.is_empty() {
        p.to_string()
    } else {
        format!("{p} > {c}")
    }
}

/// Returns true if `target_path` equals `submenu_path` or sits inside it.
pub fn is_same_or_descendant_path(submenu_path: &str, target_path: &str) -> bool {
    let s = submenu_path.trim();
    let t = target_path.trim();
    if s.is_empty() {
        return false;
    }
    t == s || t.starts_with(&format!("{s} > "))
}

/// Checks whether a normalized item key can safely move into `target_path` without cycles.
pub fn can_move_item(item_path: Option<&str>, target_path: &str) -> bool {
    match item_path {
        Some(sub_path) => !is_same_or_descendant_path(sub_path, target_path),
        None => true,
    }
}

/// Splits a normalized menu path into `(parent_path, label_key)`.
fn split_menu_path(path: &str) -> (&str, &str) {
    match path.rsplit_once(" > ") {
        Some((parent, leaf)) => (parent, leaf),
        None => ("", path),
    }
}

/// Returns the target path for a moved entry at `item_path` with normalized label `label_key`.
/// Exact path-qualified keys (`"parent > label"`) take precedence over legacy unqualified keys
/// (`"label"`). Legacy unqualified keys skip `"open with"` so moving an app submenu never pulls
/// its same-named `Open with` twin.
pub fn item_move_target<'a>(
    item_moves: &'a BTreeMap<String, String>,
    item_path: &str,
    label_key: &str,
) -> Option<&'a str> {
    if let Some(dest) = item_moves.get(item_path) {
        return Some(dest.trim());
    }
    if item_path != label_key && !is_same_or_descendant_path("open with", item_path) {
        return item_moves.get(label_key).map(|s| s.trim());
    }
    None
}

/// Records moving `key` from `src_parent` into `dest_path` using a path-qualified source key.
/// If an existing move already placed `key` at `src_parent`, that rule is updated (or removed
/// when returning the entry to its original parent).
pub fn record_item_move(profile: &mut MenuProfile, src_parent: &str, key: &str, dest_path: &str) {
    let src_p = normalize_item_key(src_parent);
    let dest_p = normalize_item_key(dest_path);
    let k_norm = normalize_item_key(key);
    if k_norm.is_empty() {
        return;
    }

    let existing_key = profile.item_moves.iter().find_map(|(k, dest)| {
        let (_, leaf) = split_menu_path(k);
        (leaf == k_norm && normalize_item_key(dest) == src_p).then(|| k.clone())
    });
    if let Some(orig_key) = existing_key {
        let (orig_parent, _) = split_menu_path(&orig_key);
        if orig_key.contains(" > ") && orig_parent == dest_p {
            profile.item_moves.remove(&orig_key);
        } else {
            profile.item_moves.insert(orig_key, dest_p);
        }
        return;
    }

    let src_path = join_menu_path(&src_p, &k_norm);
    if src_p == dest_p {
        profile.item_moves.remove(&src_path);
    } else {
        profile.item_moves.insert(src_path, dest_p);
    }
}

/// Replaces `old_prefix` at the start of a normalized menu path with `new_prefix`.
fn remap_path_prefix(path: &str, old_prefix: &str, new_prefix: &str) -> Option<String> {
    let p = path.trim();
    if p == old_prefix {
        Some(new_prefix.to_string())
    } else if let Some(rest) = p.strip_prefix(&format!("{old_prefix} > ")) {
        Some(if new_prefix.is_empty() {
            rest.to_string()
        } else {
            format!("{new_prefix} > {rest}")
        })
    } else {
        None
    }
}

/// Moves a custom submenu from `old_parent` into `new_parent`, remapping nested paths.
/// Returns `true` if a matching custom submenu was found and moved.
pub fn move_custom_submenu(
    profile: &mut MenuProfile,
    old_parent: &str,
    key: &str,
    new_parent: &str,
) -> bool {
    let old_p = normalize_item_key(old_parent);
    let new_p = normalize_item_key(new_parent);
    let k_norm = normalize_item_key(key);
    let Some(idx) = profile.custom_submenus.iter().position(|s| {
        normalize_item_key(&s.parent) == old_p && normalize_item_key(&s.label) == k_norm
    }) else {
        return false;
    };
    if old_p == new_p {
        return true;
    }
    let old_sub_path = join_menu_path(&old_p, &k_norm);
    if is_same_or_descendant_path(&old_sub_path, &new_p) {
        return false;
    }
    let new_sub_path = join_menu_path(&new_p, &k_norm);
    profile.custom_submenus[idx].parent = new_p.clone();
    profile.item_moves.remove(&k_norm);
    profile.item_moves.remove(&old_sub_path);

    let conflict = profile.custom_submenus.iter().enumerate().any(|(i, s)| {
        i != idx && normalize_item_key(&s.parent) == new_p && normalize_item_key(&s.label) == k_norm
    });
    if conflict {
        profile.custom_submenus.remove(idx);
    }

    for (i, sub) in profile.custom_submenus.iter_mut().enumerate() {
        if i == idx && !conflict {
            continue;
        }
        let parent_norm = normalize_item_key(&sub.parent);
        if let Some(remapped) = remap_path_prefix(&parent_norm, &old_sub_path, &new_sub_path) {
            sub.parent = remapped;
        }
    }
    for dest in profile.item_moves.values_mut() {
        let dest_norm = normalize_item_key(dest);
        if let Some(remapped) = remap_path_prefix(&dest_norm, &old_sub_path, &new_sub_path) {
            *dest = remapped;
        }
    }
    let old_orders = std::mem::take(&mut profile.submenu_orders);
    for (k, v) in old_orders {
        let k_low = normalize_item_key(&k);
        let new_k = remap_path_prefix(&k_low, &old_sub_path, &new_sub_path).unwrap_or(k);
        profile.submenu_orders.insert(new_k, v);
    }
    true
}

/// Applies the full profile layout: custom submenus, cross-menu moves, hidden items, and ordering.
/// When `include_empty_custom` is `false` (normal mode), hidden items and empty custom submenus stay hidden.
#[cfg(test)]
pub fn apply_menu_layout(
    entries: Vec<MenuEntry>,
    profile: &MenuProfile,
    include_empty_custom: bool,
) -> Vec<MenuEntry> {
    apply_menu_layout_for_context(entries, profile, "", include_empty_custom)
}

/// Applies the full profile layout using the root order scoped to `menu_context`.
pub fn apply_menu_layout_for_context(
    entries: Vec<MenuEntry>,
    profile: &MenuProfile,
    menu_context: &str,
    include_empty_custom: bool,
) -> Vec<MenuEntry> {
    if !profile.has_layout_customizations() {
        return if !include_empty_custom && has_empty_submenu(&entries) {
            prune_empty_submenus(entries)
        } else {
            entries
        };
    }

    // Track submenus matched by legacy unqualified move keys so an Item twin (e.g. Open with >
    // WinRAR) isn't pulled alongside its submenu (App extensions > WinRAR), even on non-English OS.
    let legacy_submenus: HashSet<String> = if profile.item_moves.keys().any(|k| !k.contains(" > ")) {
        fn collect_legacy_submenus(
            entries: &[MenuEntry],
            current_path: &str,
            item_moves: &BTreeMap<String, String>,
            found: &mut HashSet<String>,
        ) {
            for entry in entries {
                if let MenuEntry::Submenu {
                    label, children, ..
                } = entry
                {
                    let key = normalize_item_key(label);
                    let sub_path = join_menu_path(current_path, label);
                    if !item_moves.contains_key(&sub_path) && item_moves.contains_key(&key) {
                        found.insert(key);
                    }
                    collect_legacy_submenus(children, &sub_path, item_moves, found);
                }
            }
        }
        let mut found = HashSet::new();
        collect_legacy_submenus(&entries, "", &profile.item_moves, &mut found);
        found
    } else {
        HashSet::new()
    };

    let mut moved_buckets: HashMap<String, Vec<MenuEntry>> = HashMap::new();

    fn extract_moves(
        entries: Vec<MenuEntry>,
        current_path: &str,
        item_moves: &BTreeMap<String, String>,
        legacy_submenus: &HashSet<String>,
        moved_buckets: &mut HashMap<String, Vec<MenuEntry>>,
    ) -> Vec<MenuEntry> {
        let mut out = Vec::with_capacity(entries.len());
        for entry in entries {
            match entry {
                MenuEntry::Separator => out.push(MenuEntry::Separator),
                header @ MenuEntry::Header { .. } => out.push(header),
                MenuEntry::Item {
                    id,
                    label,
                    shortcut,
                    disabled,
                    checked,
                    radio,
                    icon,
                    mnemonic,
                } => {
                    let key = normalize_item_key(&label);
                    let item_path = join_menu_path(current_path, &label);
                    let target = match item_moves.get(&item_path) {
                        Some(dest) => Some(dest.trim()),
                        None if !legacy_submenus.contains(&key) => {
                            item_move_target(item_moves, &item_path, &key)
                        }
                        None => None,
                    };
                    let entry_full = MenuEntry::Item {
                        id,
                        label,
                        shortcut,
                        disabled,
                        checked,
                        radio,
                        icon,
                        mnemonic,
                    };
                    if let Some(dest) = target
                        && dest != current_path
                    {
                        moved_buckets
                            .entry(dest.to_string())
                            .or_default()
                            .push(entry_full);
                    } else {
                        out.push(entry_full);
                    }
                }
                MenuEntry::Submenu {
                    label,
                    disabled,
                    children,
                    icon,
                    mnemonic,
                } => {
                    let sub_path = join_menu_path(current_path, &label);
                    let new_children = extract_moves(
                        children,
                        &sub_path,
                        item_moves,
                        legacy_submenus,
                        moved_buckets,
                    );
                    let sub_key = normalize_item_key(&label);
                    let target = item_move_target(item_moves, &sub_path, &sub_key);
                    let sub_entry = MenuEntry::Submenu {
                        label,
                        disabled,
                        children: new_children,
                        icon,
                        mnemonic,
                    };
                    if let Some(dest) = target
                        && dest != current_path
                        && can_move_item(Some(&sub_path), dest)
                    {
                        moved_buckets
                            .entry(dest.to_string())
                            .or_default()
                            .push(sub_entry);
                    } else {
                        out.push(sub_entry);
                    }
                }
            }
        }
        out
    }

    let root_entries = extract_moves(
        entries,
        "",
        &profile.item_moves,
        &legacy_submenus,
        &mut moved_buckets,
    );

    fn finalize_level(
        mut entries: Vec<MenuEntry>,
        current_path: &str,
        menu_context: &str,
        profile: &MenuProfile,
        moved_buckets: &mut HashMap<String, Vec<MenuEntry>>,
        include_empty_custom: bool,
        depth: usize,
    ) -> Vec<MenuEntry> {
        // Attach custom submenus belonging to this level if not already present.
        for custom in &profile.custom_submenus {
            let parent = custom.parent.trim();
            if normalize_item_key(parent) != current_path {
                continue;
            }
            let c_norm = normalize_item_key(&custom.label);
            if c_norm.is_empty() {
                continue;
            }
            let exists = entries.iter().any(|e| {
                matches!(e, MenuEntry::Submenu { label, .. } if normalize_item_key(label) == c_norm)
            });
            if !exists {
                entries.push(MenuEntry::Submenu {
                    label: custom.label.clone(),
                    disabled: false,
                    children: Vec::new(),
                    icon: Some(lynxmenu_protocol::MenuIcon::Named("folder".into())),
                    mnemonic: None,
                });
            }
        }

        // Attach items/submenus moved into this level (deduplicating against existing labels).
        if let Some(arrived) = moved_buckets.remove(current_path) {
            for item in arrived {
                entries.push(item);
            }
        }

        if !include_empty_custom && !profile.hidden_items.is_empty() {
            entries.retain(|entry| match entry {
                MenuEntry::Separator | MenuEntry::Header { .. } => true,
                MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                    !profile.is_item_hidden(label)
                }
            });
        }

        // Recurse into submenus (bounded depth prevents any malformed-config cycles).
        if depth < 4 {
            let mut processed = Vec::with_capacity(entries.len());
            for entry in entries {
                match entry {
                    MenuEntry::Submenu {
                        label,
                        disabled,
                        children,
                        icon,
                        mnemonic,
                    } => {
                        let sub_path = join_menu_path(current_path, &label);
                        let final_children = finalize_level(
                            children,
                            &sub_path,
                            menu_context,
                            profile,
                            moved_buckets,
                            include_empty_custom,
                            depth + 1,
                        );
                        if !include_empty_custom && final_children.is_empty() {
                            continue;
                        }
                        processed.push(MenuEntry::Submenu {
                            label,
                            disabled,
                            children: final_children,
                            icon,
                            mnemonic,
                        });
                    }
                    other => processed.push(other),
                }
            }
            entries = processed;
        } else if !include_empty_custom {
            entries = prune_empty_submenus(entries);
        }

        let order: &[String] = if current_path.is_empty() {
            profile.root_order(menu_context)
        } else {
            profile
                .submenu_orders
                .get(current_path)
                .map_or(&[], Vec::as_slice)
        };
        let ordered = apply_item_order(tidy_entries(entries), order);
        apply_item_separators(ordered, &profile.item_separators)
    }

    finalize_level(
        root_entries,
        "",
        menu_context,
        profile,
        &mut moved_buckets,
        include_empty_custom,
        0,
    )
}

/// Updates ordering for keys present in `menu_keys` while keeping unseen keys from `existing`
/// in place so edits to one variant don't push unrelated items to the bottom.
pub fn merge_item_order(existing: &[String], menu_keys: &[String]) -> Vec<String> {
    let mut menu_norm = Vec::with_capacity(menu_keys.len());
    let mut menu_set = HashSet::with_capacity(menu_keys.len());
    for key in menu_keys {
        let norm = normalize_item_key(key);
        if !norm.is_empty() && menu_set.insert(norm.clone()) {
            menu_norm.push(norm);
        }
    }
    let mut existing_norm = Vec::with_capacity(existing.len());
    let mut existing_set = HashSet::with_capacity(existing.len());
    for key in existing {
        let norm = normalize_item_key(key);
        if !norm.is_empty() && existing_set.insert(norm.clone()) {
            existing_norm.push(norm);
        }
    }

    let mut out = Vec::with_capacity(existing_norm.len() + menu_norm.len());
    let mut mi = 0usize;
    for ek in existing_norm {
        if !menu_set.contains(&ek) {
            out.push(ek);
            continue;
        }
        while mi < menu_norm.len() && !existing_set.contains(&menu_norm[mi]) {
            out.push(menu_norm[mi].clone());
            mi += 1;
        }
        if mi < menu_norm.len() {
            out.push(menu_norm[mi].clone());
            mi += 1;
        }
    }
    while mi < menu_norm.len() {
        out.push(menu_norm[mi].clone());
        mi += 1;
    }
    out
}

/// Applies saved `item_order` to a menu while preserving clean group separators and keeping
/// unmatched items in their original slots.
pub fn apply_item_order(entries: Vec<MenuEntry>, order: &[String]) -> Vec<MenuEntry> {
    if order.is_empty() {
        return entries;
    }
    let mut rank: HashMap<String, usize> = HashMap::with_capacity(order.len());
    for (i, key) in order.iter().enumerate() {
        let norm = normalize_item_key(key);
        if !norm.is_empty() {
            rank.entry(norm).or_insert(i);
        }
    }

    let mut slots: Vec<(bool, Option<MenuEntry>)> = Vec::with_capacity(entries.len());
    let mut matched_slots: Vec<usize> = Vec::new();
    let mut matched_items: Vec<(usize, usize, bool, MenuEntry)> = Vec::new();
    let mut had_sep_before = false;
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                had_sep_before = true;
            }
            MenuEntry::Header { .. } => {
                had_sep_before = false;
            }
            item => {
                let key = match &item {
                    MenuEntry::Item { label, .. } | MenuEntry::Submenu { label, .. } => {
                        normalize_item_key(label)
                    }
                    MenuEntry::Separator | MenuEntry::Header { .. } => unreachable!(),
                };
                let slot_idx = slots.len();
                if let Some(&r) = rank.get(&key) {
                    matched_slots.push(slot_idx);
                    matched_items.push((r, slot_idx, had_sep_before, item));
                    slots.push((false, None));
                } else {
                    slots.push((had_sep_before, Some(item)));
                }
                had_sep_before = false;
            }
        }
    }

    // Require at least two matching items so an unrelated menu sharing one generic label
    // (such as "Properties") never gets scrambled by another context's saved order.
    if matched_items.len() < 2 {
        for (_, slot_idx, sep, item) in matched_items {
            slots[slot_idx] = (sep, Some(item));
        }
    } else {
        matched_items.sort_by_key(|(r, orig_idx, _, _)| (*r, *orig_idx));
        for (slot_idx, (_, _, sep, item)) in matched_slots.into_iter().zip(matched_items) {
            slots[slot_idx] = (sep, Some(item));
        }
    }

    let mut out = Vec::with_capacity(slots.len() * 2);
    for (sep, item) in slots {
        let Some(item) = item else { continue };
        if sep && !out.is_empty() {
            out.push(MenuEntry::Separator);
        }
        out.push(item);
    }
    tidy_entries(out)
}

