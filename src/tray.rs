#![allow(non_snake_case)]
use crate::{flyout, session_status, windows};
use std::{
    ffi::c_void,
    mem,
    path::PathBuf,
    ptr,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::Sender,
    },
};
use zellij_theme_sync::{Theme, sync::Engine};

type H = *mut c_void;
const WM_DESTROY: u32 = 2;
const WM_COMMAND: u32 = 0x111;
const WM_APP: u32 = 0x8000;
const WM_TRAY: u32 = WM_APP + 1;
pub const WM_REFRESH: u32 = WM_APP + 2;
const WM_RBUTTONUP: usize = 0x205;
const WM_LBUTTONUP: usize = 0x202;
const WM_CONTEXTMENU: usize = 0x007B;
const NIN_SELECT: usize = 0x0400;
const NIN_KEYSELECT: usize = 0x0401;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const NIF_INFO: u32 = 0x10;
const MF_STRING: u32 = 0;
const MF_SEPARATOR: u32 = 0x800;
const MF_GRAYED: u32 = 1;
const MF_CHECKED: u32 = 8;
const MF_POPUP: u32 = 0x10;
const ID_SYNC: usize = 100;
const ID_PAUSE: usize = 101;
const ID_START: usize = 102;
const ID_NOTIFY: usize = 103;
const ID_CONFIG: usize = 104;
const ID_LOG: usize = 105;
const ID_ABOUT: usize = 106;
const ID_EXIT: usize = 107;
#[repr(C)]
struct WndClass {
    style: u32,
    proc: Option<unsafe extern "system" fn(H, u32, usize, isize) -> isize>,
    cls_extra: i32,
    win_extra: i32,
    instance: H,
    icon: H,
    cursor: H,
    background: H,
    menu: *const u16,
    class: *const u16,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Msg {
    hwnd: H,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    lprivate: u32,
}
#[repr(C)]
struct Guid {
    a: u32,
    b: u16,
    c: u16,
    d: [u8; 8],
}
#[repr(C)]
struct NotifyIcon {
    size: u32,
    hwnd: H,
    id: u32,
    flags: u32,
    callback: u32,
    icon: H,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: Guid,
    balloon: H,
}
impl NotifyIcon {
    fn new(hwnd: H) -> Self {
        let mut n: Self = unsafe { mem::zeroed() };
        n.size = mem::size_of::<Self>() as u32;
        n.hwnd = hwnd;
        n.id = 1;
        n.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.callback = WM_TRAY;
        n.version = 4;
        n
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(class: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        instance: H,
        param: *const c_void,
    ) -> H;
    fn DefWindowProcW(hwnd: H, msg: u32, wp: usize, lp: isize) -> isize;
    fn DestroyWindow(hwnd: H) -> i32;
    fn PostQuitMessage(code: i32);
    fn GetMessageW(msg: *mut Msg, hwnd: H, min: u32, max: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostMessageW(hwnd: H, msg: u32, wp: usize, lp: isize) -> i32;
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn LoadIconW(instance: H, name: *const u16) -> H;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: usize, label: *const u16) -> i32;
    fn DestroyMenu(menu: H) -> i32;
    fn SetForegroundWindow(hwnd: H) -> i32;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn TrackPopupMenu(
        menu: H,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        hwnd: H,
        rect: *const c_void,
    ) -> i32;
    fn MessageBoxW(hwnd: H, text: *const u16, title: *const u16, flags: u32) -> i32;
    fn LoadCursorW(instance: H, name: *const u16) -> H;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *mut NotifyIcon) -> i32;
    fn ShellExecuteW(
        hwnd: H,
        operation: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> H;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> H;
}

pub enum Control {
    Tick,
    Force,
    TogglePause,
    Stop,
}
struct Context {
    tx: Sender<Control>,
    engine: std::sync::Arc<Mutex<Engine>>,
    dir: PathBuf,
    taskbar: u32,
}
static CONTEXT: OnceLock<Context> = OnceLock::new();
static WINDOW: AtomicUsize = AtomicUsize::new(0);
static VERSION4: AtomicBool = AtomicBool::new(false);
fn ctx() -> &'static Context {
    CONTEXT.get().expect("tray context")
}
pub fn refresh(notification: bool) {
    let hwnd = WINDOW.load(Ordering::Relaxed);
    if hwnd != 0 {
        unsafe {
            PostMessageW(hwnd as H, WM_REFRESH, notification as usize, 0);
        }
    }
}
pub fn request_close() {
    for _ in 0..50 {
        let hwnd = WINDOW.load(Ordering::Relaxed);
        if hwnd != 0 {
            unsafe {
                PostMessageW(hwnd as H, 0x10, 0, 0);
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
fn icon_id(engine: &Engine, helper_ready: bool, helper_stale: bool) -> usize {
    if engine.paused {
        4
    } else if engine.last_error.is_some()
        || helper_stale
        || engine
            .sessions
            .values()
            .any(|s| session_status::classify(s, engine.theme, helper_ready).needs_attention())
    {
        5
    } else {
        match engine.theme {
            Some(Theme::Light) => 2,
            Some(Theme::Dark) => 3,
            None => 1,
        }
    }
}
fn icon(engine: &Engine) -> H {
    let id = icon_id(engine, windows::helper_ready(), windows::helper_stale());
    unsafe { LoadIconW(GetModuleHandleW(ptr::null()), ptr::without_provenance(id)) }
}
fn notify(hwnd: H, op: u32) {
    let engine = ctx().engine.try_lock().ok();
    if engine.is_none() && op != NIM_ADD {
        return;
    }
    let mut n = NotifyIcon::new(hwnd);
    let tip = if let Some(e) = engine.as_ref() {
        n.icon = icon(e);
        let mode = match e.theme {
            Some(Theme::Light) => "Light",
            Some(Theme::Dark) => "Dark",
            None => "Unknown",
        };
        format!(
            "Zellij Theme Sync - {mode} - {} session(s){}",
            e.sessions.len(),
            if e.paused { " - Paused" } else { "" }
        )
    } else {
        n.icon = unsafe { LoadIconW(GetModuleHandleW(ptr::null()), ptr::without_provenance(1)) };
        "Zellij Theme Sync - checking sessions".to_owned()
    };
    let wide = windows::wide(&tip);
    n.tip[..wide.len().min(128)].copy_from_slice(&wide[..wide.len().min(128)]);
    unsafe {
        Shell_NotifyIconW(op, &mut n);
        if op == NIM_ADD {
            VERSION4.store(
                Shell_NotifyIconW(NIM_SETVERSION, &mut n) != 0,
                Ordering::Relaxed,
            );
        }
    }
}
fn balloon(hwnd: H) {
    let e = ctx().engine.lock().unwrap();
    if !e.config.show_notifications {
        return;
    }
    let mut n = NotifyIcon::new(hwnd);
    n.flags = NIF_INFO;
    let title = windows::wide("Zellij Theme Sync");
    n.info_title[..title.len()].copy_from_slice(&title);
    let info = windows::wide(&format!(
        "Windows appearance: {:?}. {} active session(s).",
        e.theme,
        e.sessions.len()
    ));
    n.info[..info.len().min(256)].copy_from_slice(&info[..info.len().min(256)]);
    unsafe {
        Shell_NotifyIconW(NIM_MODIFY, &mut n);
    }
}
fn item(menu: H, id: usize, label: &str, flags: u32) {
    let label = label.replace('&', "&&");
    unsafe {
        AppendMenuW(menu, MF_STRING | flags, id, windows::wide(&label).as_ptr());
    }
}
fn sep(menu: H) {
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
    }
}
fn menu(hwnd: H) {
    let engine = ctx().engine.try_lock().ok();
    let root = unsafe { CreatePopupMenu() };
    item(root, 0, "Zellij Theme Sync", MF_GRAYED);
    sep(root);
    if let Some(e) = engine.as_ref() {
        item(
            root,
            0,
            &format!(
                "Windows Appearance: {}",
                match e.theme {
                    Some(Theme::Light) => "Light",
                    Some(Theme::Dark) => "Dark",
                    None => "Unknown",
                }
            ),
            MF_GRAYED,
        );
        item(
            root,
            0,
            &format!("Active Sessions: {}", e.sessions.len()),
            MF_GRAYED,
        );
        let sub = unsafe { CreatePopupMenu() };
        for (name, state) in &e.sessions {
            let status = session_status::classify(state, e.theme, windows::helper_ready());
            item(sub, 0, &format!("{name} - {}", status.label()), MF_GRAYED)
        }
        if e.sessions.is_empty() {
            item(sub, 0, "None", MF_GRAYED)
        }
        unsafe {
            AppendMenuW(
                root,
                MF_POPUP,
                sub as usize,
                windows::wide("Active Sessions").as_ptr(),
            );
        }
        sep(root);
        item(root, ID_SYNC, "Synchronize Now", 0);
        item(
            root,
            ID_PAUSE,
            if e.paused {
                "Resume Automatic Synchronization"
            } else {
                "Pause Automatic Synchronization"
            },
            0,
        );
        sep(root);
        item(
            root,
            ID_START,
            "Start with Windows",
            if windows::startup_enabled().unwrap_or(false) {
                MF_CHECKED
            } else {
                0
            },
        );
        item(
            root,
            ID_NOTIFY,
            "Show Notifications",
            if e.config.show_notifications {
                MF_CHECKED
            } else {
                0
            },
        );
        sep(root);
        item(root, ID_CONFIG, "Open Configuration Folder", 0);
        item(root, ID_LOG, "View Logs", 0);
        item(root, ID_ABOUT, "About", 0);
        sep(root);
        item(root, ID_EXIT, "Exit", 0);
    } else {
        item(root, 0, "Checking sessions...", MF_GRAYED);
        sep(root);
        item(root, ID_EXIT, "Exit", 0);
    }
    drop(engine);
    let mut p = Point { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(root, 2, p.x, p.y, 0, hwnd, ptr::null());
        DestroyMenu(root);
    }
}
fn open(path: &std::path::Path) {
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            windows::wide("open").as_ptr(),
            windows::wide(&path.to_string_lossy()).as_ptr(),
            ptr::null(),
            ptr::null(),
            1,
        );
    }
}
unsafe extern "system" fn window_proc(hwnd: H, msg: u32, wp: usize, lp: isize) -> isize {
    if let Some(c) = CONTEXT.get()
        && msg == c.taskbar
    {
        notify(hwnd, NIM_ADD);
        return 0;
    }
    match msg {
        WM_TRAY => {
            let v4 = VERSION4.load(Ordering::Relaxed);
            let event = if v4 {
                (lp as usize) & 0xffff
            } else {
                lp as usize
            };
            let mut p = Point { x: 0, y: 0 };
            unsafe {
                GetCursorPos(&mut p);
            }
            if (v4 && event == WM_CONTEXTMENU) || (!v4 && event == WM_RBUTTONUP) {
                flyout::hide();
                menu(hwnd)
            } else if (v4 && (event == NIN_SELECT || event == NIN_KEYSELECT))
                || (!v4 && event == WM_LBUTTONUP)
            {
                flyout::toggle(p.x, p.y)
            }
            0
        }
        WM_REFRESH => {
            notify(hwnd, NIM_MODIFY);
            flyout::refresh();
            if wp != 0 {
                balloon(hwnd)
            }
            0
        }
        WM_COMMAND => {
            let c = ctx();
            match wp & 0xffff {
                ID_SYNC => {
                    let _ = c.tx.send(Control::Force);
                }
                ID_PAUSE => {
                    let _ = c.tx.send(Control::TogglePause);
                }
                ID_START => {
                    let _ = windows::set_startup(!windows::startup_enabled().unwrap_or(false));
                }
                ID_NOTIFY => {
                    let mut e = c.engine.lock().unwrap();
                    e.config.show_notifications = !e.config.show_notifications;
                    let _ = e.config.save(&c.dir);
                }
                ID_CONFIG => open(&c.dir),
                ID_LOG => open(&c.dir.join("logs")),
                ID_ABOUT => unsafe {
                    MessageBoxW(
                        hwnd,
                        windows::wide(concat!(
                            "Zellij Theme Sync ",
                            env!("CARGO_PKG_VERSION"),
                            "\nNative Windows companion for Zellij\nMIT License"
                        ))
                        .as_ptr(),
                        windows::wide("About").as_ptr(),
                        0,
                    );
                },
                ID_EXIT => unsafe {
                    DestroyWindow(hwnd);
                },
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            flyout::hide();
            let mut n = NotifyIcon::new(hwnd);
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &mut n);
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
pub fn run(
    engine: std::sync::Arc<Mutex<Engine>>,
    tx: Sender<Control>,
    dir: PathBuf,
) -> Result<usize, std::io::Error> {
    let class = windows::wide("ZellijThemeSyncHiddenWindow");
    let wc = WndClass {
        style: 0,
        proc: Some(window_proc),
        cls_extra: 0,
        win_extra: 0,
        instance: ptr::null_mut(),
        icon: ptr::null_mut(),
        cursor: unsafe { LoadCursorW(ptr::null_mut(), ptr::without_provenance(32512)) },
        background: ptr::null_mut(),
        menu: ptr::null(),
        class: class.as_ptr(),
    };
    unsafe { RegisterClassW(&wc) };
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    WINDOW.store(hwnd as usize, Ordering::Relaxed);
    let _ = CONTEXT.set(Context {
        tx: tx.clone(),
        engine: engine.clone(),
        dir: dir.clone(),
        taskbar: unsafe { RegisterWindowMessageW(windows::wide("TaskbarCreated").as_ptr()) },
    });
    flyout::init(hwnd as usize, engine, tx, dir)?;
    if ctx().engine.lock().unwrap().config.show_tray_icon {
        notify(hwnd, NIM_ADD)
    }
    #[cfg(debug_assertions)]
    if std::env::var_os("ZTS_UI_SMOKE").is_some() {
        let event = if VERSION4.load(Ordering::Relaxed) {
            NIN_SELECT
        } else {
            WM_LBUTTONUP
        };
        unsafe {
            window_proc(hwnd, WM_TRAY, 1, event as isize);
        }
        let dir = ctx().dir.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(350));
            let _ = std::fs::write(
                dir.join("ui-smoke.txt"),
                format!(
                    "flyout_visible={} version4={}\n",
                    flyout::is_visible(),
                    VERSION4.load(Ordering::Relaxed)
                ),
            );
            request_close();
        });
    }
    // Worker startup needs a window handle; hand it to the caller via an initial callback.
    let mut message: Msg = unsafe { mem::zeroed() };
    while unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    WINDOW.store(0, Ordering::Relaxed);
    Ok(hwnd as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zellij_theme_sync::{config::Config, sync::SessionState};

    #[test]
    fn administrator_session_does_not_mark_the_tray_as_broken() {
        let mut engine = Engine::new(Config::default());
        engine.theme = Some(Theme::Dark);
        engine.sessions.insert(
            "admin-session".into(),
            SessionState {
                error: Some("Access is denied. (os error 5)".into()),
                ..SessionState::default()
            },
        );
        assert_eq!(icon_id(&engine, true, false), 3);
        assert_eq!(icon_id(&engine, false, false), 5);
        assert_eq!(icon_id(&engine, true, true), 5);
    }
}
