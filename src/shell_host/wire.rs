use std::path::PathBuf;

use lynxmenu_protocol::MenuEntry;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::core::GUID;

use super::com_block;
use crate::shell_host::learned::Warmer;
use crate::shell_menu::{ExplorerTarget, HoistedSlots, ViewSnapshot};
use crate::shell_send_to::SendToTarget;

pub(super) const WARM_REPLY: u64 = 0;
pub(super) const STUCK_REPLY: u64 = u64::MAX;
pub(super) const WARMING_REPLY: u64 = u64::MAX - 2;
pub(super) const WARMED_DATA_REPLY: u64 = u64::MAX - 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct TargetWire {
    folder: PathBuf,
    selected: Vec<PathBuf>,
    is_desktop: bool,
    defview_hwnd: isize,
    top_hwnd: isize,
    source_hwnd: isize,
    lparam: isize,
    view_mode: Option<(i32, i32)>,
    folder_flags: u32,
    sort_col: Option<(u32, u16, u16, [u8; 8], u32, i32)>,
    has_slideshow: bool,
}

impl TargetWire {
    pub(super) fn from_target(t: &ExplorerTarget) -> Self {
        Self {
            folder: t.folder.clone(),
            selected: t.selected.clone(),
            is_desktop: t.is_desktop,
            defview_hwnd: t.defview_hwnd,
            top_hwnd: t.top_hwnd,
            source_hwnd: t.source_hwnd,
            lparam: t.lparam,
            view_mode: t.view.view_mode,
            folder_flags: t.view.folder_flags,
            sort_col: t.view.sort_col.map(|(pk, dir)| {
                (
                    pk.fmtid.data1,
                    pk.fmtid.data2,
                    pk.fmtid.data3,
                    pk.fmtid.data4,
                    pk.pid,
                    dir,
                )
            }),
            has_slideshow: t.view.has_slideshow,
        }
    }

    pub(super) fn into_target(self) -> ExplorerTarget {
        ExplorerTarget {
            folder: self.folder,
            selected: self.selected,
            is_desktop: self.is_desktop,
            defview_hwnd: self.defview_hwnd,
            top_hwnd: self.top_hwnd,
            source_hwnd: self.source_hwnd,
            lparam: self.lparam,
            view: ViewSnapshot {
                view_mode: self.view_mode,
                folder_flags: self.folder_flags,
                sort_col: self.sort_col.map(|(d1, d2, d3, d4, pid, dir)| {
                    (
                        PROPERTYKEY {
                            fmtid: GUID::from_values(d1, d2, d3, d4),
                            pid,
                        },
                        dir,
                    )
                }),
                has_slideshow: self.has_slideshow,
                open_icon: None,
            },
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum HostRequest {
    Warm {
        menus: Vec<Warmer>,
        #[serde(default)]
        defer: Vec<String>,
        #[serde(default)]
        blocked: Vec<String>,
        #[serde(default)]
        lang: u8,
    },
    Query {
        id: u64,
        seq: u64,
        target: TargetWire,
        can_paste: bool,
        extended: bool,
        defer: Vec<String>,
        #[serde(default)]
        blocked: Vec<String>,
        #[serde(default)]
        profile: bool,
        #[serde(default)]
        lang: u8,
    },
    QuerySendTo {
        id: u64,
        seq: u64,
    },
    FillSubmenu {
        id: u64,
        seq: u64,
        norm_label: String,
    },
    Invoke {
        id: u64,
        seq: u64,
        win32_id: u32,
    },
    SendToInvoke {
        id: u64,
        target: PathBuf,
        selected: Vec<PathBuf>,
    },
    Release {
        seq: u64,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Reply {
    Warm,
    Warming(usize),
    WarmedKind {
        key: String,
        hoisted: Box<HoistedSlots>,
        slow_submenus: Vec<String>,
    },
    WarmedSendTo {
        targets: Vec<SendToTarget>,
    },
    Stuck {
        secs: u64,
        phase: String,
        modules: Vec<String>,
    },
    Menu {
        seq: u64,
        hoisted: Box<HoistedSlots>,
        classic_items: Vec<MenuEntry>,
        lazy_submenus: Vec<String>,
        slow_submenus: Vec<String>,
        elapsed_ms: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        timings: Vec<com_block::ExtensionTiming>,
    },
    SendTo {
        seq: u64,
        targets: Vec<SendToTarget>,
    },
    SubmenuFilled {
        seq: u64,
        norm_label: String,
        children: Vec<MenuEntry>,
        elapsed_ms: u64,
    },
    Invoked,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct HostReply {
    pub(super) id: u64,
    pub(super) result: Result<Reply, String>,
}
