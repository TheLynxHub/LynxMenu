use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;

use rustclick_protocol::{
    FALLBACK_CONTEXTMENU_MSG, MenuEntry, MenuIcon, clean_menu_label, tidy_entries,
};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW,
    HBITMAP, HGDIOBJ, ReleaseDC,
};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, IsClipboardFormatAvailable, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_HDROP, IObjectWithSite, OleInitialize, OleUninitialize};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    CMF_EXPLORE, CMF_EXTENDEDVERBS, CMF_NORMAL, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX,
    CSIDL_DESKTOP, IContextMenu, IContextMenu2, IContextMenu3, IFolderView2, IPersistFolder2,
    IShellBrowser, IShellFolder, IShellItem, IShellItemArray, IShellWindows, SEE_MASK_UNICODE,
    SHBindToObject, SHCreateItemFromIDList, SHParseDisplayName, SID_STopLevelBrowser,
    SIGDN_FILESYSPATH, SVGIO_SELECTION, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellExecuteW,
    ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    GetMenuItemCount, GetMenuItemInfoW, HMENU, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED,
    MFS_GRAYED, MFT_SEPARATOR, MIIM_BITMAP, MIIM_CHECKMARKS, MIIM_FTYPE, MIIM_ID, MIIM_STATE,
    MIIM_STRING, MIIM_SUBMENU, MSG, PM_REMOVE, PeekMessageW, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SW_SHOWNORMAL, SetForegroundWindow, TranslateMessage, WINDOW_EX_STYLE,
    WM_COMMAND, WM_INITMENUPOPUP, WNDCLASSW, WS_POPUP,
};
use windows::core::{Interface as _, PCSTR, PCWSTR, PWSTR, w};

/// Core instant action command IDs (below `CMD_SHELL_EXT_BASE`).
pub const CMD_OPEN: u32 = 1;
pub const CMD_OPEN_TERMINAL: u32 = 2;
pub const CMD_CUT: u32 = 3;
pub const CMD_COPY: u32 = 4;
pub const CMD_COPY_PATH: u32 = 5;
pub const CMD_PASTE: u32 = 6;
pub const CMD_UNDO: u32 = 7;
pub const CMD_RENAME: u32 = 8;
pub const CMD_DELETE: u32 = 9;
pub const CMD_REFRESH: u32 = 10;
pub const CMD_PROPERTIES: u32 = 11;
pub const CMD_DISPLAY_SETTINGS: u32 = 14;
pub const CMD_PERSONALIZE: u32 = 15;

/// Any selected command ID `>= CMD_SHELL_EXT_BASE` maps to a live Windows `IContextMenu` item
/// (`win32_id = id - CMD_SHELL_EXT_BASE`) held by the background STA thread.
pub const CMD_SHELL_EXT_BASE: u32 = 0x10000;

/// Label of the asynchronously populated native Windows `"New"` submenu.
pub const NEW_MENU_LABEL: &str = "New";
/// Label of the asynchronously populated Windows shell extensions submenu.
pub const MORE_OPTIONS_LABEL: &str = "More options";

// Standard Windows ShellView (`SHELLDLL_DefView`) WM_COMMAND IDs (shlobj/shell32).
const FCIDM_SHVIEW_DELETE: usize = 0x7011;
const FCIDM_SHVIEW_RENAME: usize = 0x7012;
const FCIDM_SHVIEW_PROPERTIES: usize = 0x7013;
const FCIDM_SHVIEW_CUT: usize = 0x7018;
const FCIDM_SHVIEW_COPY: usize = 0x7019;
const FCIDM_SHVIEW_PASTE: usize = 0x701A;
const FCIDM_SHVIEW_UNDO: usize = 0x701B;
const FCIDM_SHVIEW_REFRESH: usize = 0x7103;

const CF_UNICODETEXT_FMT: u32 = 13;
const MAX_EXT_DEPTH: usize = 3;
const MAX_EXT_ITEMS: usize = 200;

static FALLBACK_MSG_ID: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Debug)]
pub struct ExplorerTarget {
    pub folder: PathBuf,
    pub selected: Vec<PathBuf>,
    pub is_desktop: bool,
    pub defview_hwnd: isize,
    pub top_hwnd: isize,
}

pub struct MoreOptionsUpdate {
    pub seq: u64,
    pub entries: Vec<MenuEntry>,
    pub new_entries: Option<Vec<MenuEntry>>,
}

struct ResolveJob {
    defview_hwnd: isize,
    top_hwnd: isize,
    is_desktop: bool,
    reply: mpsc::SyncSender<Option<(ExplorerTarget, bool)>>,
}

enum ExtJob {
    Load {
        seq: u64,
        target: ExplorerTarget,
        extended: bool,
    },
    Invoke {
        seq: u64,
        win32_id: u32,
    },
    Release {
        seq: u64,
    },
}

/// Persistent two-thread COM STA backend:
/// - `resolve_tx`: resolves Explorer's current folder & selection in ~1-3 ms (never blocked by extensions).
/// - `ext_tx`: loads Windows `IContextMenu` (`7-Zip`, `PowerRename`, `Open with`, `Send to`, etc.)
///   asynchronously and invokes chosen extension commands.
pub struct ShellBackend {
    resolve_tx: mpsc::Sender<ResolveJob>,
    ext_tx: mpsc::Sender<ExtJob>,
}

impl ShellBackend {
    pub fn start() -> (Self, async_channel::Receiver<MoreOptionsUpdate>) {
        let (resolve_tx, resolve_rx) = mpsc::channel::<ResolveJob>();
        let (ext_tx, ext_rx) = mpsc::channel::<ExtJob>();
        let (more_tx, more_rx) = async_channel::unbounded::<MoreOptionsUpdate>();

        std::thread::Builder::new()
            .name("rustclick-shell-resolve".into())
            .spawn(move || resolve_sta_loop(resolve_rx))
            .expect("spawn shell resolve STA thread");

        std::thread::Builder::new()
            .name("rustclick-shell-ext".into())
            .spawn(move || ext_sta_loop(ext_rx, more_tx))
            .expect("spawn shell ext STA thread");

        (Self { resolve_tx, ext_tx }, more_rx)
    }

    /// Resolves `(ExplorerTarget, can_paste)` for `defview_hwnd` on the warm COM STA thread.
    /// Returns `None` for virtual folders (Recycle Bin, This PC, Home, etc.).
    pub fn resolve_target(
        &self,
        defview_hwnd: isize,
        top_hwnd: isize,
        is_desktop: bool,
    ) -> Option<(ExplorerTarget, bool)> {
        let (reply, rx) = mpsc::sync_channel(1);
        self.resolve_tx
            .send(ResolveJob {
                defview_hwnd,
                top_hwnd,
                is_desktop,
                reply,
            })
            .ok()?;
        rx.recv().ok().flatten()
    }

    /// Starts loading Windows `IContextMenu` extensions asynchronously for `"More options ›"`.
    pub fn load_more_options(&self, seq: u64, target: ExplorerTarget, extended: bool) {
        let _ = self.ext_tx.send(ExtJob::Load {
            seq,
            target,
            extended,
        });
    }

    /// Invokes a Windows `IContextMenu` extension item from `"More options ›"`.
    pub fn invoke_extension(&self, seq: u64, win32_id: u32) {
        let _ = self.ext_tx.send(ExtJob::Invoke { seq, win32_id });
    }

    /// Releases the active `IContextMenu` COM session once a menu is dismissed.
    pub fn release_extensions(&self, seq: u64) {
        let _ = self.ext_tx.send(ExtJob::Release { seq });
    }
}

/// Replays `WM_CONTEXTMENU` back into `SHELLDLL_DefView` when the target is a virtual shell object
/// so Explorer's classic pipeline + our `TrackPopupMenuEx` fallback handle it natively.
pub fn post_fallback_context_menu(defview_hwnd: isize, source_hwnd: isize, lparam: isize) {
    if defview_hwnd == 0 {
        return;
    }
    let msg = fallback_msg_id();
    if msg == 0 {
        return;
    }
    unsafe {
        let _ = PostMessageW(
            Some(HWND(defview_hwnd as *mut _)),
            msg,
            WPARAM(source_hwnd as usize),
            LPARAM(lparam),
        );
    }
}

fn fallback_msg_id() -> u32 {
    let cached = FALLBACK_MSG_ID.load(Ordering::Relaxed);
    if cached != 0 {
        return cached;
    }
    let name = wide_null(FALLBACK_CONTEXTMENU_MSG);
    let id = unsafe { RegisterWindowMessageW(PCWSTR(name.as_ptr())) };
    if id != 0 {
        FALLBACK_MSG_ID.store(id, Ordering::Relaxed);
    }
    id
}

fn loading_placeholder() -> MenuEntry {
    MenuEntry::Item {
        id: 0,
        label: "Loading…".into(),
        shortcut: None,
        disabled: true,
        checked: false,
        icon: None,
    }
}

/// Builds the instant core menu in < 0.05 ms with real clickable items and async `"New ›"` /
/// `"More options ›"` submenus that fill in from Windows `IContextMenu` in the background.
pub fn build_instant_entries(target: &ExplorerTarget, can_paste: bool) -> Vec<MenuEntry> {
    let more_options = MenuEntry::Submenu {
        label: MORE_OPTIONS_LABEL.into(),
        disabled: false,
        icon: Some(MenuIcon::Named("ellipsis".into())),
        children: vec![loading_placeholder()],
    };

    if target.selected.is_empty() {
        let new_sub = MenuEntry::Submenu {
            label: NEW_MENU_LABEL.into(),
            disabled: false,
            icon: Some(MenuIcon::Named("plus".into())),
            children: vec![loading_placeholder()],
        };

        let mut entries = vec![
            new_sub,
            item(
                CMD_PASTE,
                "Paste",
                Some("Ctrl+V"),
                !can_paste,
                "clipboard-paste",
            ),
            item(CMD_UNDO, "Undo", Some("Ctrl+Z"), false, "undo-2"),
            MenuEntry::Separator,
            item(CMD_REFRESH, "Refresh", Some("F5"), false, "refresh-cw"),
            item(
                CMD_OPEN_TERMINAL,
                "Open in Terminal",
                None,
                false,
                "square-terminal",
            ),
        ];

        if target.is_desktop {
            entries.extend([
                MenuEntry::Separator,
                item(
                    CMD_DISPLAY_SETTINGS,
                    "Display settings",
                    None,
                    false,
                    "monitor",
                ),
                item(CMD_PERSONALIZE, "Personalize", None, false, "palette"),
            ]);
        } else {
            entries.extend([
                item(CMD_COPY_PATH, "Copy folder path", None, false, "link"),
                MenuEntry::Separator,
                item(
                    CMD_PROPERTIES,
                    "Properties",
                    Some("Alt+Enter"),
                    false,
                    "sliders-horizontal",
                ),
            ]);
        }

        entries.push(MenuEntry::Separator);
        entries.push(more_options);
        return entries;
    }

    let single = target.selected.len() == 1;
    let single_dir = single && target.selected[0].is_dir();
    let open_icon = if single_dir {
        "folder-open"
    } else {
        "external-link"
    };

    let mut entries = vec![item(CMD_OPEN, "Open", Some("Enter"), false, open_icon)];
    if single_dir {
        entries.push(item(
            CMD_OPEN_TERMINAL,
            "Open in Terminal",
            None,
            false,
            "square-terminal",
        ));
    }

    entries.extend([
        MenuEntry::Separator,
        item(CMD_CUT, "Cut", Some("Ctrl+X"), false, "scissors"),
        item(CMD_COPY, "Copy", Some("Ctrl+C"), false, "copy"),
        item(
            CMD_COPY_PATH,
            "Copy as path",
            Some("Ctrl+Shift+C"),
            false,
            "link",
        ),
        MenuEntry::Separator,
    ]);

    if single {
        entries.push(item(CMD_RENAME, "Rename", Some("F2"), false, "pencil"));
    }
    entries.extend([
        item(CMD_DELETE, "Delete", Some("Del"), false, "trash"),
        MenuEntry::Separator,
        item(
            CMD_PROPERTIES,
            "Properties",
            Some("Alt+Enter"),
            false,
            "sliders-horizontal",
        ),
        MenuEntry::Separator,
        more_options,
    ]);

    entries
}

fn item(
    id: u32,
    label: &str,
    shortcut: Option<&str>,
    disabled: bool,
    icon_name: &str,
) -> MenuEntry {
    MenuEntry::Item {
        id,
        label: label.into(),
        shortcut: shortcut.map(str::to_owned),
        disabled,
        checked: false,
        icon: Some(MenuIcon::Named(icon_name.into())),
    }
}

/// Executes a chosen instant menu item (`CMD_*` natively, or delegates `>= CMD_SHELL_EXT_BASE`
/// to the live `IContextMenu` session).
pub fn execute_action(id: u32, seq: u64, target: &ExplorerTarget, backend: &ShellBackend) {
    if id == 0 {
        backend.release_extensions(seq);
        return;
    }
    if id >= CMD_SHELL_EXT_BASE {
        backend.invoke_extension(seq, id - CMD_SHELL_EXT_BASE);
        return;
    }

    backend.release_extensions(seq);

    match id {
        CMD_OPEN => {
            for path in &target.selected {
                shell_open(path, None);
            }
        }
        CMD_OPEN_TERMINAL => {
            let dir = if target.selected.len() == 1 && target.selected[0].is_dir() {
                &target.selected[0]
            } else {
                &target.folder
            };
            open_terminal_in(dir);
        }
        CMD_CUT => send_defview_cmd(target, FCIDM_SHVIEW_CUT),
        CMD_COPY => send_defview_cmd(target, FCIDM_SHVIEW_COPY),
        CMD_COPY_PATH => copy_paths_to_clipboard(target),
        CMD_PASTE => send_defview_cmd(target, FCIDM_SHVIEW_PASTE),
        CMD_UNDO => send_defview_cmd(target, FCIDM_SHVIEW_UNDO),
        CMD_RENAME => send_defview_cmd(target, FCIDM_SHVIEW_RENAME),
        CMD_DELETE => send_defview_cmd(target, FCIDM_SHVIEW_DELETE),
        CMD_REFRESH => send_defview_cmd(target, FCIDM_SHVIEW_REFRESH),
        CMD_PROPERTIES => send_defview_cmd(target, FCIDM_SHVIEW_PROPERTIES),
        CMD_DISPLAY_SETTINGS => shell_open_str("ms-settings:display", None),
        CMD_PERSONALIZE => shell_open_str("ms-settings:personalization", None),
        _ => {}
    }
}

fn send_defview_cmd(target: &ExplorerTarget, cmd: usize) {
    if target.top_hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(target.top_hwnd as *mut _));
        }
    }
    if target.defview_hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(target.defview_hwnd as *mut _)),
                WM_COMMAND,
                WPARAM(cmd),
                LPARAM(0),
            );
        }
    }
}

fn with_com_sta<T>(f: impl FnOnce() -> T) -> T {
    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let out = f();
    if init.is_ok() {
        unsafe { CoUninitialize() };
    }
    out
}

fn shell_open(path: &Path, args: Option<&str>) {
    shell_open_str(&path.to_string_lossy(), args);
}

fn shell_open_str(target: &str, args: Option<&str>) {
    let file_w = wide_null(target);
    let args_w = args.map(wide_null);
    let args_ptr = args_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    with_com_sta(|| unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file_w.as_ptr()),
            args_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    });
}

fn open_terminal_in(dir: &Path) {
    // Direct CreateProcessW avoids ShellExecuteW's file-association/COM overhead.
    if std::process::Command::new("wt.exe")
        .arg("-d")
        .arg(dir)
        .spawn()
        .is_err()
    {
        let _ = std::process::Command::new("powershell.exe")
            .current_dir(dir)
            .spawn();
    }
}

fn copy_paths_to_clipboard(target: &ExplorerTarget) {
    let text = if target.selected.is_empty() {
        format!("\"{}\"", target.folder.display())
    } else {
        target
            .selected
            .iter()
            .map(|p| format!("\"{}\"", p.display()))
            .collect::<Vec<_>>()
            .join("\r\n")
    };
    set_clipboard_text(&text);
}

fn set_clipboard_text(text: &str) {
    let wide = wide_null(text);
    let bytes = wide.len() * size_of::<u16>();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let ptr = GlobalLock(hmem);
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(CF_UNICODETEXT_FMT, Some(HANDLE(hmem.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ───────────────────── Thread 1: Fast Explorer Resolver STA ─────────────────────

fn resolve_sta_loop(rx: mpsc::Receiver<ResolveJob>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut shell_windows = create_shell_windows();

    while let Ok(job) = rx.recv() {
        let mut resolved = shell_windows
            .as_ref()
            .and_then(|sw| resolve_via_shell_windows(sw, &job));

        // If Explorer restarted, IShellWindows proxy goes stale; reconnect once.
        if resolved.is_none() {
            shell_windows = create_shell_windows();
            resolved = shell_windows
                .as_ref()
                .and_then(|sw| resolve_via_shell_windows(sw, &job));
        }

        let can_paste = unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_ok();
        let _ = job.reply.send(resolved.map(|t| (t, can_paste)));
    }

    drop(shell_windows);
    unsafe { CoUninitialize() };
}

fn create_shell_windows() -> Option<IShellWindows> {
    unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER) }.ok()
}

fn resolve_via_shell_windows(sw: &IShellWindows, job: &ResolveJob) -> Option<ExplorerTarget> {
    let view = if job.is_desktop {
        find_desktop_folder_view(sw)?
    } else {
        find_tab_folder_view(sw, HWND(job.defview_hwnd as *mut _))?
    };

    let folder_persist: IPersistFolder2 = unsafe { view.GetFolder() }.ok()?;
    let folder_pidl = unsafe { folder_persist.GetCurFolder() }.ok()?;
    let folder_path = pidl_to_fs_path(folder_pidl);
    unsafe { CoTaskMemFree(Some(folder_pidl.cast())) };
    let folder = folder_path?;

    let mut selected = Vec::new();
    if let Ok(items) = unsafe { view.Items::<IShellItemArray>(SVGIO_SELECTION) } {
        let count = unsafe { items.GetCount() }.unwrap_or(0);
        for i in 0..count {
            let Ok(shell_item) = (unsafe { items.GetItemAt(i) }) else {
                return None;
            };
            // Any virtual item (e.g. Recycle Bin / This PC icon on Desktop) triggers classic fallback.
            let path = shell_item_fs_path(&shell_item)?;
            selected.push(path);
        }
    }

    Some(ExplorerTarget {
        folder,
        selected,
        is_desktop: job.is_desktop,
        defview_hwnd: job.defview_hwnd,
        top_hwnd: job.top_hwnd,
    })
}

fn find_desktop_shell_view(sw: &IShellWindows) -> Option<windows::Win32::UI::Shell::IShellView> {
    let mut hwnd = 0i32;
    let loc = VARIANT::from(CSIDL_DESKTOP as i32);
    let empty = VARIANT::default();
    let disp = unsafe {
        sw.FindWindowSW(
            &loc,
            &empty,
            SWC_DESKTOP,
            &raw mut hwnd,
            SWFO_NEEDDISPATCH,
        )
    }
    .ok()?;
    let sp: IServiceProvider = disp.cast().ok()?;
    let browser: IShellBrowser = unsafe { sp.QueryService(&SID_STopLevelBrowser) }.ok()?;
    unsafe { browser.QueryActiveShellView() }.ok()
}

fn find_desktop_folder_view(sw: &IShellWindows) -> Option<IFolderView2> {
    find_desktop_shell_view(sw)?.cast::<IFolderView2>().ok()
}

fn find_tab_shell_view(
    sw: &IShellWindows,
    target_defview: HWND,
) -> Option<windows::Win32::UI::Shell::IShellView> {
    let count = unsafe { sw.Count() }.ok()?;
    for i in 0..count {
        let Ok(disp) = (unsafe { sw.Item(&VARIANT::from(i)) }) else {
            continue;
        };
        let Ok(sp) = disp.cast::<IServiceProvider>() else {
            continue;
        };
        let Ok(browser) = (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) })
        else {
            continue;
        };
        let Ok(shell_view) = (unsafe { browser.QueryActiveShellView() }) else {
            continue;
        };
        if let Ok(view_hwnd) = unsafe { shell_view.GetWindow() }
            && view_hwnd == target_defview
        {
            return Some(shell_view);
        }
    }
    None
}

fn find_tab_folder_view(sw: &IShellWindows, target_defview: HWND) -> Option<IFolderView2> {
    find_tab_shell_view(sw, target_defview)?
        .cast::<IFolderView2>()
        .ok()
}

fn pidl_to_fs_path(pidl: *const ITEMIDLIST) -> Option<PathBuf> {
    if pidl.is_null() {
        return None;
    }
    let item: IShellItem = unsafe { SHCreateItemFromIDList(pidl) }.ok()?;
    shell_item_fs_path(&item)
}

fn shell_item_fs_path(item: &IShellItem) -> Option<PathBuf> {
    let pwstr = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }.ok()?;
    let path = unsafe { pwstr.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(pwstr.0.cast())) };
    path.filter(|s| !s.is_empty()).map(PathBuf::from)
}

// ────────────────── Thread 2: Background IContextMenu STA ──────────────────

struct ExtSession {
    seq: u64,
    cm: IContextMenu,
    hmenu: HMENU,
    top_hwnd: HWND,
}

impl Drop for ExtSession {
    fn drop(&mut self) {
        if !self.hmenu.is_invalid() {
            let _ = unsafe { DestroyMenu(self.hmenu) };
        }
    }
}

fn ext_sta_loop(rx: mpsc::Receiver<ExtJob>, more_tx: async_channel::Sender<MoreOptionsUpdate>) {
    let _ = unsafe { OleInitialize(None) };
    let owner_hwnd = create_ext_owner_window();
    let mut shell_windows = create_shell_windows();
    let mut active: Option<ExtSession> = None;

    while let Ok(mut job) = rx.recv() {
        pump_sta_messages();
        // Drain superseded queued Load jobs so we only build the latest right-click's extensions.
        while let Ok(next) = rx.try_recv() {
            match (&job, &next) {
                (ExtJob::Load { .. }, ExtJob::Load { .. }) => job = next,
                _ => {
                    handle_ext_job(job, owner_hwnd, &mut shell_windows, &mut active, &more_tx);
                    job = next;
                }
            }
        }
        handle_ext_job(job, owner_hwnd, &mut shell_windows, &mut active, &more_tx);
        pump_sta_messages();
    }

    drop(active);
    drop(shell_windows);
    if !owner_hwnd.is_invalid() {
        let _ = unsafe { DestroyWindow(owner_hwnd) };
    }
    unsafe { OleUninitialize() };
}

unsafe extern "system" fn ext_owner_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn create_ext_owner_window() -> HWND {
    let class = w!("RustClickExtMenuOwner");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(ext_owner_wndproc),
        lpszClassName: class,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&raw const wc);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )
        .unwrap_or(HWND::default())
    }
}

fn pump_sta_messages() {
    let mut msg = MSG::default();
    while unsafe { PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
        let _ = unsafe { TranslateMessage(&raw const msg) };
        unsafe { DispatchMessageW(&raw const msg) };
    }
}

fn handle_ext_job(
    job: ExtJob,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
    active: &mut Option<ExtSession>,
    more_tx: &async_channel::Sender<MoreOptionsUpdate>,
) {
    match job {
        ExtJob::Load {
            seq,
            target,
            extended,
        } => {
            *active = None;
            let entries = match build_ext_session(seq, &target, extended, owner_hwnd, shell_windows)
            {
                Some((session, entries)) => {
                    *active = Some(session);
                    entries
                }
                None => Vec::new(),
            };
            let (entries, new_entries) = if target.selected.is_empty() {
                let (rest, new_children) = extract_new_submenu(entries);
                (rest, Some(new_children))
            } else {
                (entries, None)
            };
            let _ = more_tx.send_blocking(MoreOptionsUpdate {
                seq,
                entries,
                new_entries,
            });
        }
        ExtJob::Invoke { seq, win32_id } => {
            if let Some(session) = active.as_ref().filter(|s| s.seq == seq) {
                invoke_ext_command(session, win32_id);
                pump_sta_messages();
            }
            *active = None;
        }
        ExtJob::Release { seq } => {
            if active.as_ref().is_some_and(|s| s.seq == seq) {
                *active = None;
            }
        }
    }
}

fn attach_explorer_view_site(
    cm: &IContextMenu,
    target: &ExplorerTarget,
    shell_windows: &mut Option<IShellWindows>,
) {
    let Ok(with_site) = cm.cast::<IObjectWithSite>() else {
        return;
    };
    let find_view = |sw: &IShellWindows| {
        if target.is_desktop {
            find_desktop_shell_view(sw)
        } else if target.defview_hwnd != 0 {
            find_tab_shell_view(sw, HWND(target.defview_hwnd as *mut _))
        } else {
            None
        }
    };
    let mut view = shell_windows.as_ref().and_then(find_view);
    if view.is_none() {
        *shell_windows = create_shell_windows();
        view = shell_windows.as_ref().and_then(find_view);
    }
    if let Some(view) = view {
        // Explorer's ShellView provides IServiceProvider / IFolderView so background shell
        // extensions (PowerToys New+, Sharing/"Give access to", etc.) resolve the target folder.
        let _ = unsafe { with_site.SetSite(&view) };
    }
}

fn build_ext_session(
    seq: u64,
    target: &ExplorerTarget,
    extended: bool,
    owner_hwnd: HWND,
    shell_windows: &mut Option<IShellWindows>,
) -> Option<(ExtSession, Vec<MenuEntry>)> {
    let top_hwnd = HWND(target.top_hwnd as *mut _);
    let query_hwnd = if owner_hwnd.is_invalid() {
        top_hwnd
    } else {
        owner_hwnd
    };
    let cm = query_context_menu_interface(target, query_hwnd)?;
    if target.selected.is_empty() {
        attach_explorer_view_site(&cm, target, shell_windows);
    }
    let hmenu = unsafe { CreatePopupMenu() }.ok()?;

    let mut flags = CMF_NORMAL | CMF_EXPLORE;
    if extended {
        flags |= CMF_EXTENDEDVERBS;
    }
    let hr = unsafe { cm.QueryContextMenu(hmenu, 0, 1, 0x7FFF, flags) };
    if hr.is_err() {
        let _ = unsafe { DestroyMenu(hmenu) };
        return None;
    }

    let cm2 = cm.cast::<IContextMenu2>().ok();
    let cm3 = cm.cast::<IContextMenu3>().ok();
    let mut budget = MAX_EXT_ITEMS;
    let raw = unsafe { read_ext_hmenu(hmenu, cm2.as_ref(), cm3.as_ref(), 0, &mut budget) };
    let entries = tidy_entries(raw);

    Some((
        ExtSession {
            seq,
            cm,
            hmenu,
            top_hwnd,
        },
        entries,
    ))
}

fn query_context_menu_interface(
    target: &ExplorerTarget,
    top_hwnd: HWND,
) -> Option<IContextMenu> {
    let folder_pidl = parse_pidl(&target.folder)?;
    let folder: IShellFolder = unsafe { SHBindToObject(None, folder_pidl.ptr, None) }.ok()?;

    if target.selected.is_empty() {
        return unsafe { folder.CreateViewObject::<IContextMenu>(top_hwnd) }.ok();
    }

    // Parse full PIDLs for all selected items; keep them alive while child pointers reference them.
    let mut owned_pidls = Vec::with_capacity(target.selected.len());
    let mut child_ptrs: Vec<*const ITEMIDLIST> = Vec::with_capacity(target.selected.len());
    for path in &target.selected {
        let full = parse_pidl(path)?;
        let last = il_find_last_id(full.ptr);
        if last.is_null() {
            return None;
        }
        child_ptrs.push(last);
        owned_pidls.push(full);
    }

    let cm = unsafe { folder.GetUIObjectOf::<IContextMenu>(top_hwnd, &child_ptrs, None) }.ok();
    drop(owned_pidls);
    cm
}

struct OwnedPidl {
    ptr: *mut ITEMIDLIST,
}

impl Drop for OwnedPidl {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe { CoTaskMemFree(Some(self.ptr.cast())) };
        }
    }
}

fn parse_pidl(path: &Path) -> Option<OwnedPidl> {
    let wide = wide_null(&path.to_string_lossy());
    let mut ptr: *mut ITEMIDLIST = std::ptr::null_mut();
    let res = unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &raw mut ptr, 0, None) };
    if res.is_ok() && !ptr.is_null() {
        Some(OwnedPidl { ptr })
    } else {
        None
    }
}

/// Pure-Rust equivalent of `ILFindLastID`: walks a PIDL chain to the final child `SHITEMID`.
fn il_find_last_id(mut pidl: *const ITEMIDLIST) -> *const ITEMIDLIST {
    if pidl.is_null() {
        return std::ptr::null();
    }
    let mut last = pidl;
    loop {
        let cb = unsafe { (*pidl).mkid.cb };
        if cb == 0 {
            break;
        }
        last = pidl;
        pidl = unsafe { (pidl.cast::<u8>()).add(usize::from(cb)).cast() };
    }
    last
}

unsafe fn read_ext_hmenu(
    hmenu: HMENU,
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    depth: usize,
    budget: &mut usize,
) -> Vec<MenuEntry> {
    if hmenu.is_invalid() || depth > MAX_EXT_DEPTH || *budget == 0 {
        return Vec::new();
    }
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    let mut stack_buf = [0u16; 128];
    for pos in 0..(count as u32) {
        if *budget == 0 {
            break;
        }
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE
                | MIIM_STATE
                | MIIM_ID
                | MIIM_SUBMENU
                | MIIM_STRING
                | MIIM_BITMAP
                | MIIM_CHECKMARKS,
            dwTypeData: PWSTR(stack_buf.as_mut_ptr()),
            cch: stack_buf.len() as u32,
            ..Default::default()
        };
        if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_err() {
            continue;
        }
        if (info.fType & MFT_SEPARATOR) == MFT_SEPARATOR {
            out.push(MenuEntry::Separator);
            continue;
        }
        let raw_label = if info.cch == 0 {
            String::new()
        } else if (info.cch as usize) < stack_buf.len() - 1 {
            String::from_utf16_lossy(&stack_buf[..info.cch as usize])
        } else {
            let mut len_info = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_STRING,
                ..Default::default()
            };
            if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok()
                && len_info.cch > 0
            {
                let mut heap_buf = vec![0u16; len_info.cch as usize + 1];
                len_info.dwTypeData = PWSTR(heap_buf.as_mut_ptr());
                len_info.cch = heap_buf.len() as u32;
                if unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut len_info) }.is_ok() {
                    String::from_utf16_lossy(&heap_buf[..len_info.cch as usize])
                } else {
                    String::new()
                }
            } else {
                String::from_utf16_lossy(&stack_buf[..info.cch as usize])
            }
        };

        let (label, shortcut) = clean_menu_label(&raw_label);
        if label.is_empty() {
            continue;
        }

        let disabled = (info.fState & (MFS_DISABLED | MFS_GRAYED)).0 != 0;
        let checked = (info.fState & MFS_CHECKED) == MFS_CHECKED;
        let icon = hbitmap_to_ico(info.hbmpItem)
            .or_else(|| hbitmap_to_ico(info.hbmpUnchecked))
            .map(MenuIcon::Ico);
        *budget -= 1;

        if !info.hSubMenu.is_invalid() {
            // Always send WM_INITMENUPOPUP before reading submenus: Windows' "New", "Send to",
            // "Open with", "New+", and "WinRAR" may start empty or with a dummy placeholder item.
            let mut self_emptied = false;
            if depth < MAX_EXT_DEPTH {
                self_emptied = init_ext_submenu(cm2, cm3, info.hSubMenu, pos);
            }
            if self_emptied {
                continue;
            }
            let children = unsafe { read_ext_hmenu(info.hSubMenu, cm2, cm3, depth + 1, budget) };
            out.push(MenuEntry::Submenu {
                label,
                disabled,
                children,
                icon,
            });
        } else if info.wID >= 1 {
            out.push(MenuEntry::Item {
                id: CMD_SHELL_EXT_BASE.saturating_add(info.wID),
                label,
                shortcut,
                disabled,
                checked,
                icon,
            });
        }
    }
    out
}

/// Hoists Windows' native `"New"` submenu out of `"More options"` so it lives at the top level
/// (with all registered `ShellNew` templates and native Explorer inline rename) without duplication.
// shortcut: matches English "New" label; non-English Windows locales fall back to keeping it in More options.
fn extract_new_submenu(entries: Vec<MenuEntry>) -> (Vec<MenuEntry>, Vec<MenuEntry>) {
    let mut new_children = Vec::new();
    let mut rest = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            MenuEntry::Submenu {
                ref label,
                children,
                ..
            } if new_children.is_empty() && label.eq_ignore_ascii_case(NEW_MENU_LABEL) => {
                new_children = children;
            }
            other => rest.push(other),
        }
    }
    (tidy_entries(rest), new_children)
}

fn invoke_ext_command(session: &ExtSession, win32_id: u32) {
    if win32_id == 0 {
        return;
    }
    if !session.top_hwnd.is_invalid() {
        unsafe {
            let _ = SetForegroundWindow(session.top_hwnd);
        }
    }
    // QueryContextMenu was called with idCmdFirst = 1, so verb offset is (win32_id - 1).
    let offset = (win32_id - 1) as usize;
    let info = CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_UNICODE,
        hwnd: session.top_hwnd,
        lpVerb: PCSTR(offset as *const u8),
        lpVerbW: PCWSTR(offset as *const u16),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let _ = unsafe {
        session
            .cm
            .InvokeCommand((&raw const info).cast::<CMINVOKECOMMANDINFO>())
    };
}

fn submenu_has_text(hmenu: HMENU) -> bool {
    let count = unsafe { GetMenuItemCount(Some(hmenu)) };
    (0..count.max(0) as u32).any(|pos| {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_STRING | MIIM_SUBMENU,
            ..Default::default()
        };
        unsafe { GetMenuItemInfoW(hmenu, pos, true, &raw mut info) }.is_ok()
            && (info.fType & MFT_SEPARATOR) != MFT_SEPARATOR
            && (info.cch > 0 || !info.hSubMenu.is_invalid())
    })
}

/// Sends `WM_INITMENUPOPUP` and pumps STA messages briefly if the submenu populates
/// asynchronously. Returns `true` only if the extension explicitly removed its placeholder
/// (`before > 0 && after <= 0`) and still has 0 items after pumping.
fn init_ext_submenu(
    cm2: Option<&IContextMenu2>,
    cm3: Option<&IContextMenu3>,
    submenu: HMENU,
    pos: u32,
) -> bool {
    let before = unsafe { GetMenuItemCount(Some(submenu)) };
    let wparam = WPARAM(submenu.0 as usize);
    let lparam = LPARAM(pos as isize);
    let send_init = || {
        if let Some(cm3) = cm3 {
            let mut lres = windows::Win32::Foundation::LRESULT(0);
            let _ = unsafe {
                cm3.HandleMenuMsg2(WM_INITMENUPOPUP, wparam, lparam, Some(&raw mut lres))
            };
        } else if let Some(cm2) = cm2 {
            let _ = unsafe { cm2.HandleMenuMsg(WM_INITMENUPOPUP, wparam, lparam) };
        }
    };

    send_init();
    if submenu_has_text(submenu) {
        return false;
    }
    if before == 0 && unsafe { GetMenuItemCount(Some(submenu)) } <= 0 {
        return false;
    }

    // Some extensions (e.g. PowerToys New+, Send to) delete a placeholder and populate
    // asynchronously on the STA message loop; pump briefly before deciding it is empty.
    for delay_ms in [5u64, 10, 15, 20] {
        pump_sta_messages();
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        send_init();
        if submenu_has_text(submenu) {
            return false;
        }
    }

    let after = unsafe { GetMenuItemCount(Some(submenu)) };
    before > 0 && after <= 0
}

fn is_valid_menu_bitmap(raw: isize) -> bool {
    !(-1..=11).contains(&raw)
}

/// Extracts a shell extension menu item's `HBITMAP` (e.g. WinRAR, Notepad++, Zed, PowerRename)
/// into a 32-bit BGRA `.ico` byte buffer that GPUI's `Image::from_bytes(ImageFormat::Ico, ...)`
/// renders with full alpha transparency.
fn hbitmap_to_ico(hbmp: HBITMAP) -> Option<Vec<u8>> {
    // Skip NULL, HBMMENU_CALLBACK (-1), and system pseudo-bitmap sentinels (1..=11).
    // Note: 64-bit HBITMAP handles frequently have bit 63 set (negative isize < -1), so never use `<= 11`.
    if !is_valid_menu_bitmap(hbmp.0 as isize) {
        return None;
    }

    let mut bm = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some((&raw mut bm).cast()),
        )
    };
    if got == 0 || bm.bmWidth <= 0 || bm.bmHeight == 0 {
        return None;
    }
    let w = bm.bmWidth as u32;
    let h = bm.bmHeight.unsigned_abs();
    if w > 128 || h > 128 {
        return None;
    }

    let mut pixels = vec![0u8; (w * h * 4) as usize];
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: h as i32, // Positive = bottom-up, matching ICO DIB layout.
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let hdc = unsafe { GetDC(None) };
    if hdc.is_invalid() {
        return None;
    }
    let lines = unsafe {
        GetDIBits(
            hdc,
            hbmp,
            0,
            h,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut bmi,
            DIB_RGB_COLORS,
        )
    };
    unsafe { ReleaseDC(None, hdc) };
    if lines == 0 {
        return None;
    }

    encode_bgra_as_ico(w, h, &mut pixels)
}

/// Encodes bottom-up 32-bit BGRA pixels (handling Win32 `PARGB32` premultiplied alpha and legacy
/// all-zero-alpha bitmaps) into a minimal 1-image `.ico` buffer.
fn encode_bgra_as_ico(width: u32, height: u32, bgra: &mut [u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > 256 || height > 256 {
        return None;
    }
    if bgra.len() != (width * height * 4) as usize {
        return None;
    }

    let mut any_alpha = false;
    let mut any_rgb = false;
    for px in bgra.chunks_exact(4) {
        if px[3] != 0 {
            any_alpha = true;
        }
        if px[0] != 0 || px[1] != 0 || px[2] != 0 {
            any_rgb = true;
        }
    }
    if !any_alpha && !any_rgb {
        return None;
    }

    if !any_alpha {
        // Legacy 24/32-bit opaque GDI bitmap without alpha channel.
        for px in bgra.chunks_exact_mut(4) {
            px[3] = 255;
        }
    } else {
        // Win32 menu bitmaps (Vista+) are typically premultiplied PARGB32; un-premultiply for
        // straight-alpha decoding when all channels fit within their pixel's alpha.
        let looks_premultiplied = bgra
            .chunks_exact(4)
            .all(|px| px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3]);
        if looks_premultiplied {
            for px in bgra.chunks_exact_mut(4) {
                let a = u32::from(px[3]);
                if a > 0 && a < 255 {
                    px[0] = ((u32::from(px[0]) * 255 + a / 2) / a).min(255) as u8;
                    px[1] = ((u32::from(px[1]) * 255 + a / 2) / a).min(255) as u8;
                    px[2] = ((u32::from(px[2]) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }

    let and_stride = (width as usize).div_ceil(32) * 4;
    let and_size = and_stride * height as usize;
    let image_size = 40 + bgra.len() + and_size;

    let mut out = Vec::with_capacity(22 + image_size);
    // ICONDIR (6 bytes): reserved=0, type=1 (ICO), count=1
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    // ICONDIRENTRY (16 bytes)
    out.push(if width == 256 { 0 } else { width as u8 });
    out.push(if height == 256 { 0 } else { height as u8 });
    out.push(0); // color count
    out.push(0); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bit count
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes()); // image offset

    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&((height * 2) as i32).to_le_bytes()); // XOR + AND height
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bit count
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&((bgra.len() + and_size) as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // ppm + colors

    out.extend_from_slice(bgra);
    out.resize(out.len() + and_size, 0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_file_folder_and_desktop_instant_menus() {
        let bg = ExplorerTarget {
            folder: PathBuf::from(r"C:\Users\Test\Desktop"),
            selected: Vec::new(),
            is_desktop: true,
            defview_hwnd: 0,
            top_hwnd: 0,
        };
        let bg_items = build_instant_entries(&bg, false);
        assert!(bg_items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_PERSONALIZE, .. })));
        assert!(bg_items.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == MORE_OPTIONS_LABEL)));

        let file = ExplorerTarget {
            folder: PathBuf::from(r"C:\Temp"),
            selected: vec![PathBuf::from(r"C:\Temp\demo.txt")],
            is_desktop: false,
            defview_hwnd: 0,
            top_hwnd: 0,
        };
        let file_items = build_instant_entries(&file, true);
        assert!(file_items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_OPEN, .. })));
        assert!(file_items.iter().any(|e| matches!(e, MenuEntry::Item { id: CMD_RENAME, .. })));
    }

    #[test]
    fn encodes_premultiplied_and_legacy_bgra_bitmaps_as_ico() {
        // Premultiplied 2x2 pixel (B=64, G=0, R=128, A=128 -> straight B=128, G=0, R=255, A=128).
        let mut premul = vec![
            64, 0, 128, 128, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        let ico = encode_bgra_as_ico(2, 2, &mut premul).expect("valid ico");
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 2);
        assert_eq!(ico[7], 2);
        assert_eq!(&ico[62..66], &[128, 0, 255, 128]);

        // Legacy 1x1 opaque bitmap with alpha=0 becomes alpha=255.
        let mut legacy = vec![10, 20, 30, 0];
        let legacy_ico = encode_bgra_as_ico(1, 1, &mut legacy).expect("legacy ico");
        assert_eq!(&legacy_ico[62..66], &[10, 20, 30, 255]);

        // Sentinel HBITMAP values (-1..=11) are rejected, while negative 64-bit GDI handles pass.
        assert!(!is_valid_menu_bitmap(0));
        assert!(!is_valid_menu_bitmap(-1));
        assert!(!is_valid_menu_bitmap(11));
        assert!(is_valid_menu_bitmap(0x0505_18e7));
        assert!(is_valid_menu_bitmap(0xffff_ffff_8b05_12f2_u64 as isize));
    }

    #[test]
    fn hoists_native_new_submenu_out_of_more_options() {
        let raw = vec![
            item(CMD_SHELL_EXT_BASE + 1, "Open with Zed", None, false, "file"),
            MenuEntry::Separator,
            MenuEntry::Submenu {
                label: "New".into(),
                disabled: false,
                icon: None,
                children: vec![
                    item(CMD_SHELL_EXT_BASE + 10, "Folder", None, false, "folder-plus"),
                    item(CMD_SHELL_EXT_BASE + 11, "Text Document", None, false, "file-text"),
                ],
            },
            MenuEntry::Separator,
            item(CMD_SHELL_EXT_BASE + 2, "Properties", None, false, "settings"),
        ];
        let (more, new_items) = extract_new_submenu(raw);
        assert_eq!(new_items.len(), 2);
        assert!(!more.iter().any(|e| matches!(e, MenuEntry::Submenu { label, .. } if label == "New")));
        // Adjacent separators collapsed to one.
        assert_eq!(
            more.iter().filter(|e| matches!(e, MenuEntry::Separator)).count(),
            1
        );
    }
}
