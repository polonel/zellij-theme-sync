#![allow(non_snake_case)]
use crate::{
    session_status::{self, SessionStatus},
    tray::Control,
    windows,
};
use std::{
    ffi::c_void,
    mem,
    path::PathBuf,
    ptr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
    },
};
use zellij_theme_sync::{Theme, sync::Engine};
type H = *mut c_void;
const WIDTH: i32 = 430;
const HEIGHT: i32 = 540;
const WM_PAINT: u32 = 15;
const WM_ERASEBKGND: u32 = 20;
const WM_ACTIVATE: u32 = 6;
const WM_LBUTTONUP: u32 = 0x202;
const WM_KEYDOWN: u32 = 0x100;
const WM_SETCURSOR: u32 = 0x20;
const HTCLIENT: isize = 1;
const IDC_ARROW: usize = 32512;
const WM_CLOSE: u32 = 16;
const WM_DESTROY: u32 = 2;
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct Paint {
    hdc: H,
    erase: i32,
    paint: Rect,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}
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
struct MonitorInfo {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassW(wc: *const WndClass) -> u16;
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
    fn BeginPaint(hwnd: H, ps: *mut Paint) -> H;
    fn EndPaint(hwnd: H, ps: *const Paint) -> i32;
    fn FillRect(hdc: H, rect: *const Rect, brush: H) -> i32;
    fn DrawTextW(hdc: H, text: *const u16, count: i32, rect: *mut Rect, flags: u32) -> i32;
    fn SetBkMode(hdc: H, mode: i32) -> i32;
    fn SetTextColor(hdc: H, color: u32) -> u32;
    fn CreateFontW(
        height: i32,
        width: i32,
        esc: i32,
        orient: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> H;
    fn InvalidateRect(hwnd: H, rect: *const Rect, erase: i32) -> i32;
    fn SetWindowPos(hwnd: H, after: H, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn ShowWindow(hwnd: H, cmd: i32) -> i32;
    fn IsWindowVisible(hwnd: H) -> i32;
    fn SetForegroundWindow(hwnd: H) -> i32;
    fn MonitorFromPoint(point: Point, flags: u32) -> H;
    fn GetMonitorInfoW(monitor: H, info: *mut MonitorInfo) -> i32;
    fn FindWindowW(class: *const u16, title: *const u16) -> H;
    fn SendMessageTimeoutW(
        hwnd: H,
        msg: u32,
        wp: usize,
        lp: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    fn PostMessageW(hwnd: H, msg: u32, wp: usize, lp: isize) -> i32;
    fn MessageBoxW(hwnd: H, text: *const u16, title: *const u16, flags: u32) -> i32;
    fn LoadCursorW(instance: H, name: *const u16) -> H;
    fn SetCursor(cursor: H) -> H;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateSolidBrush(color: u32) -> H;
    fn DeleteObject(object: H) -> i32;
    fn SelectObject(hdc: H, object: H) -> H;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: H,
        verb: *const u16,
        file: *const u16,
        params: *const u16,
        dir: *const u16,
        show: i32,
    ) -> H;
}
struct Context {
    engine: Arc<Mutex<Engine>>,
    tx: Sender<Control>,
    dir: PathBuf,
    parent: usize,
}
static CONTEXT: OnceLock<Context> = OnceLock::new();
static WINDOW: AtomicUsize = AtomicUsize::new(0);
fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}
fn fill(dc: H, r: Rect, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, &r, brush);
        DeleteObject(brush);
    }
}
fn box_at(dc: H, x: i32, y: i32, w: i32, h: i32, color: u32) {
    fill(
        dc,
        Rect {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        },
        color,
    )
}
#[allow(clippy::too_many_arguments)]
fn label(dc: H, font: H, x: i32, y: i32, w: i32, h: i32, value: &str, color: u32) {
    let text = windows::wide(value);
    let mut rect = Rect {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    unsafe {
        let previous = SelectObject(dc, font);
        SetTextColor(dc, color);
        DrawTextW(dc, text.as_ptr(), -1, &mut rect, 0x20 | 0x4 | 0x8000);
        SelectObject(dc, previous);
    }
}
fn font(size: i32, bold: bool) -> H {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            if bold { 700 } else { 400 },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            windows::wide("Segoe UI").as_ptr(),
        )
    }
}
#[derive(Clone)]
struct Snapshot {
    theme: Option<Theme>,
    paused: bool,
    sessions: Vec<(String, SessionStatus)>,
    error: Option<String>,
    startup: bool,
    elevated: bool,
    stale: bool,
}
static CACHED: OnceLock<Mutex<Option<Snapshot>>> = OnceLock::new();
fn snapshot() -> Snapshot {
    let c = CONTEXT.get().unwrap();
    let Ok(e) = c.engine.try_lock() else {
        return CACHED
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| Snapshot {
                theme: windows::theme().ok(),
                paused: false,
                sessions: Vec::new(),
                error: Some("Checking sessions...".into()),
                startup: windows::startup_enabled().unwrap_or(false),
                elevated: windows::helper_ready(),
                stale: windows::helper_stale(),
            });
    };
    let helper_ready = windows::helper_ready();
    let mut sessions: Vec<_> = e
        .sessions
        .iter()
        .map(|(name, s)| {
            (
                name.clone(),
                session_status::classify(s, e.theme, helper_ready),
            )
        })
        .collect();
    sessions.sort_by(|a, b| a.0.cmp(&b.0));
    let state = Snapshot {
        theme: e.theme,
        paused: e.paused,
        sessions,
        error: e.last_error.clone(),
        startup: windows::startup_enabled().unwrap_or(false),
        elevated: helper_ready,
        stale: windows::helper_stale(),
    };
    *CACHED.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(state.clone());
    state
}
fn paint(hwnd: H) {
    let s = snapshot();
    let mut ps: Paint = unsafe { mem::zeroed() };
    let dc = unsafe { BeginPaint(hwnd, &mut ps) };
    if dc.is_null() {
        return;
    }
    let bg = rgb(22, 25, 34);
    let border = rgb(52, 60, 77);
    let muted = rgb(149, 158, 177);
    let white = rgb(237, 241, 248);
    let green = rgb(91, 196, 133);
    let gold = rgb(232, 179, 80);
    unsafe { SetBkMode(dc, 1) };
    box_at(dc, 0, 0, WIDTH, HEIGHT, border);
    box_at(dc, 1, 1, WIDTH - 2, HEIGHT - 2, bg);
    let title = font(20, true);
    let body = font(15, false);
    let strong = font(16, true);
    let small = font(13, false);
    label(dc, title, 22, 15, 270, 35, "Zellij Theme Sync", white);
    label(
        dc,
        small,
        22,
        48,
        250,
        20,
        concat!("v", env!("CARGO_PKG_VERSION"), " · Windows companion"),
        muted,
    );
    let attention = s.error.is_some()
        || s.stale
        || s.sessions
            .iter()
            .any(|(_, status)| status.needs_attention());
    label(
        dc,
        strong,
        329,
        22,
        85,
        28,
        if attention {
            "Attention"
        } else if s.paused {
            "Paused"
        } else {
            "Running"
        },
        if attention { gold } else { green },
    );
    box_at(dc, 18, 76, WIDTH - 36, 1, border);
    label(dc, small, 22, 91, 180, 20, "WINDOWS THEME", muted);
    label(dc, small, 230, 91, 180, 20, "ACTIVE SESSIONS", muted);
    label(
        dc,
        strong,
        22,
        118,
        170,
        30,
        match s.theme {
            Some(Theme::Dark) => "☾  Dark",
            Some(Theme::Light) => "☼  Light",
            None => "Unknown",
        },
        white,
    );
    label(
        dc,
        title,
        230,
        112,
        160,
        40,
        &s.sessions.len().to_string(),
        white,
    );
    box_at(dc, 18, 158, WIDTH - 36, 1, border);
    if s.sessions.is_empty() {
        label(
            dc,
            body,
            22,
            186,
            390,
            28,
            s.error.as_deref().unwrap_or("No active Zellij sessions"),
            muted,
        )
    }
    for (index, (name, status)) in s.sessions.iter().take(5).enumerate() {
        let y = 170 + index as i32 * 28;
        label(dc, body, 22, y, 240, 26, &format!("›  {name}"), white);
        label(
            dc,
            small,
            260,
            y,
            150,
            26,
            status.label(),
            if *status == SessionStatus::Accepted {
                green
            } else if status.needs_attention() {
                gold
            } else {
                muted
            },
        );
    }
    if s.sessions.len() > 5 {
        label(
            dc,
            small,
            22,
            305,
            380,
            20,
            &format!("+ {} more sessions", s.sessions.len() - 5),
            muted,
        );
    }
    box_at(dc, 18, 322, WIDTH - 36, 1, border);
    label(
        dc,
        body,
        22,
        333,
        380,
        30,
        &format!("{}  Start with Windows", if s.startup { "☑" } else { "□" }),
        white,
    );
    label(
        dc,
        body,
        22,
        365,
        380,
        30,
        &format!(
            "{}  Automatically synchronize themes",
            if s.paused { "□" } else { "☑" }
        ),
        white,
    );
    label(dc, body, 22, 397, 380, 30, "↻  Synchronize now", white);
    label(dc, body, 22, 429, 380, 30, "▤  View logs", white);
    label(
        dc,
        body,
        22,
        461,
        390,
        30,
        if s.stale {
            "Zellij updated - rerun Setup"
        } else if s.elevated {
            "Administrator sync helper ready"
        } else {
            "Set up administrator sync"
        },
        if s.elevated && !s.stale { green } else { gold },
    );
    box_at(dc, 18, 496, WIDTH - 36, 1, border);
    label(dc, body, 22, 502, 380, 30, "↪  Exit", white);
    unsafe {
        DeleteObject(title);
        DeleteObject(body);
        DeleteObject(strong);
        DeleteObject(small);
        EndPaint(hwnd, &ps);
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
fn action(hwnd: H, y: i32) {
    let c = CONTEXT.get().unwrap();
    match y {
        333..=364 => {
            let _ = windows::set_startup(!windows::startup_enabled().unwrap_or(false));
        }
        365..=396 => {
            let _ = c.tx.send(Control::TogglePause);
        }
        397..=428 => {
            let _ = c.tx.send(Control::Force);
        }
        429..=460 => open(&c.dir.join("logs")),
        461..=492 => {
            if windows::helper_stale() {
                unsafe {
                    MessageBoxW(
                        hwnd,
                        windows::wide("Your normal Zellij has changed since Setup installed the protected administrator copy. Rerun the current Setup installer and click Install to refresh it. This requires one Administrator approval for the update; theme changes and sign-in do not.").as_ptr(),
                        windows::wide("Update administrator Zellij copy").as_ptr(),
                        0x40,
                    );
                }
                return;
            }
            let result = if windows::helper_ready() {
                windows::start_elevated_task()
            } else {
                Err(std::io::Error::other(
                    "Install or repair the administrator helper with a trusted Zellij copy.",
                ))
            };
            if let Err(e) = result {
                unsafe {
                    MessageBoxW(
                        hwnd,
                        windows::wide(&e.to_string()).as_ptr(),
                        windows::wide("Administrator sync unavailable").as_ptr(),
                        0x10,
                    );
                }
            }
        }
        501..=539 => unsafe {
            PostMessageW(c.parent as H, WM_CLOSE, 0, 0);
        },
        _ => {}
    }
    unsafe {
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}
unsafe extern "system" fn wnd_proc(hwnd: H, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_ACTIVATE => {
            if wp & 0xffff == 0 {
                unsafe {
                    ShowWindow(hwnd, 0);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            action(hwnd, ((lp as u32 >> 16) as i16) as i32);
            0
        }
        WM_KEYDOWN if wp == 27 => {
            unsafe {
                ShowWindow(hwnd, 0);
            }
            0
        }
        WM_SETCURSOR if lp & 0xffff == HTCLIENT => {
            unsafe {
                SetCursor(LoadCursorW(
                    ptr::null_mut(),
                    ptr::without_provenance(IDC_ARROW),
                ));
            }
            1
        }
        WM_CLOSE => {
            unsafe {
                ShowWindow(hwnd, 0);
            }
            0
        }
        WM_DESTROY => {
            WINDOW.store(0, Ordering::Relaxed);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}
pub fn init(
    parent: usize,
    engine: Arc<Mutex<Engine>>,
    tx: Sender<Control>,
    dir: PathBuf,
) -> std::io::Result<()> {
    let class = windows::wide("ZellijThemeSyncFlyout");
    let wc = WndClass {
        style: 0,
        proc: Some(wnd_proc),
        cls_extra: 0,
        win_extra: 0,
        instance: ptr::null_mut(),
        icon: ptr::null_mut(),
        cursor: unsafe { LoadCursorW(ptr::null_mut(), ptr::without_provenance(IDC_ARROW)) },
        background: ptr::null_mut(),
        menu: ptr::null(),
        class: class.as_ptr(),
    };
    unsafe { RegisterClassW(&wc) };
    let hwnd = unsafe {
        CreateWindowExW(
            0x80 | 0x8,
            class.as_ptr(),
            class.as_ptr(),
            0x80000000_u32,
            0,
            0,
            WIDTH,
            HEIGHT,
            parent as H,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null(),
        )
    };
    if hwnd.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    let _ = CONTEXT.set(Context {
        engine,
        tx,
        dir,
        parent,
    });
    WINDOW.store(hwnd as usize, Ordering::Relaxed);
    Ok(())
}
pub fn toggle(x: i32, y: i32) {
    let hwnd = WINDOW.load(Ordering::Relaxed) as H;
    if hwnd.is_null() {
        return;
    }
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            ShowWindow(hwnd, 0);
            return;
        }
    }
    let monitor = unsafe { MonitorFromPoint(Point { x, y }, 2) };
    let mut info = MonitorInfo {
        size: mem::size_of::<MonitorInfo>() as u32,
        monitor: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        work: Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        flags: 0,
    };
    let work = if !monitor.is_null() && unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 {
        info.work
    } else {
        Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    };
    let position = bottom_right(work);
    dismiss_tray_overflow();
    unsafe {
        SetWindowPos(
            hwnd,
            (-1_isize) as H,
            position.x,
            position.y,
            WIDTH,
            HEIGHT,
            0x40,
        );
        ShowWindow(hwnd, 5);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, ptr::null(), 0);
    }
}
fn bottom_right(work: Rect) -> Point {
    const GAP: i32 = 12;
    Point {
        x: (work.right - WIDTH - GAP).max(work.left),
        y: (work.bottom - HEIGHT - GAP).max(work.top),
    }
}
fn dismiss_tray_overflow() {
    // The shell owns this popup. Request that it close, leaving its icon state intact.
    for class in ["NotifyIconOverflowWindow", "NotifyAreaOverflowWindow"] {
        let overflow = unsafe { FindWindowW(windows::wide(class).as_ptr(), ptr::null()) };
        if !overflow.is_null() && unsafe { IsWindowVisible(overflow) } != 0 {
            let mut result = 0;
            unsafe {
                // Finish the shell's close request before activating our flyout.
                SendMessageTimeoutW(overflow, WM_CLOSE, 0, 0, 0x0002, 200, &mut result);
            }
            break;
        }
    }
}
pub fn hide() {
    let hwnd = WINDOW.load(Ordering::Relaxed) as H;
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, 0);
        }
    }
}
#[cfg(debug_assertions)]
pub fn is_visible() -> bool {
    let hwnd = WINDOW.load(Ordering::Relaxed) as H;
    !hwnd.is_null() && unsafe { IsWindowVisible(hwnd) } != 0
}
pub fn refresh() {
    let hwnd = WINDOW.load(Ordering::Relaxed) as H;
    if !hwnd.is_null() {
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_above_taskbar_on_selected_monitor() {
        let position = bottom_right(Rect {
            left: 1920,
            top: 0,
            right: 3840,
            bottom: 1040,
        });
        assert_eq!((position.x, position.y), (3398, 488));
        let position = bottom_right(Rect {
            left: -1280,
            top: 0,
            right: 0,
            bottom: 680,
        });
        assert_eq!((position.x, position.y), (-442, 128));
    }
}
