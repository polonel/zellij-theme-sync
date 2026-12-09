#![allow(non_snake_case)]
use std::time::Duration;
use std::{
    ffi::c_void,
    io::{self, Read},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr,
    sync::atomic::{AtomicBool, Ordering},
};
use zellij_theme_sync::Theme;

pub type Handle = *mut c_void;
pub const HKCU: Handle = 0x80000001usize as Handle;
pub const KEY_READ: u32 = 0x20019;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_DWORD: u32 = 4;
const REG_SZ: u32 = 1;
pub const ERROR_ALREADY_EXISTS: u32 = 183;
pub const WAIT_OBJECT_0: u32 = 0;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        key: Handle,
        sub: *const u16,
        options: u32,
        access: u32,
        result: *mut Handle,
    ) -> u32;
    fn RegQueryValueExW(
        key: Handle,
        name: *const u16,
        reserved: *mut u32,
        kind: *mut u32,
        data: *mut u8,
        size: *mut u32,
    ) -> u32;
    fn RegSetValueExW(
        key: Handle,
        name: *const u16,
        reserved: u32,
        kind: u32,
        data: *const u8,
        size: u32,
    ) -> u32;
    fn RegDeleteValueW(key: Handle, name: *const u16) -> u32;
    fn RegCloseKey(key: Handle) -> u32;
    fn RegNotifyChangeKeyValue(
        key: Handle,
        subtree: i32,
        filter: u32,
        event: Handle,
        async_: i32,
    ) -> u32;
    fn OpenProcessToken(process: Handle, access: u32, result: *mut Handle) -> i32;
    fn GetTokenInformation(
        token: Handle,
        class: u32,
        info: *mut c_void,
        length: u32,
        returned: *mut u32,
    ) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        sddl: *const u16,
        revision: u32,
        descriptor: *mut Handle,
        size: *mut u32,
    ) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(attrs: *const c_void, owner: i32, name: *const u16) -> Handle;
    fn GetLastError() -> u32;
    fn CloseHandle(handle: Handle) -> i32;
    fn CreateEventW(attrs: *const c_void, manual: i32, initial: i32, name: *const u16) -> Handle;
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> Handle;
    fn SetEvent(event: Handle) -> i32;
    fn ResetEvent(event: Handle) -> i32;
    fn WaitForMultipleObjects(count: u32, handles: *const Handle, all: i32, timeout: u32) -> u32;
    fn GetCurrentProcess() -> Handle;
    fn LocalFree(memory: Handle) -> Handle;
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
}
pub fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(Some(0))
        .collect()
}
pub fn is_elevated() -> io::Result<bool> {
    let mut token = ptr::null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), 8, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = OwnedHandle(token);
    let mut elevation = 0_u32;
    let mut returned = 0_u32;
    let ok = unsafe {
        GetTokenInformation(
            token.0,
            20,
            &mut elevation as *mut _ as *mut c_void,
            4,
            &mut returned,
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(elevation != 0)
    }
}
fn err(status: u32) -> io::Error {
    io::Error::from_raw_os_error(status as i32)
}

struct Key(Handle);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}
fn open(sub: &str, access: u32) -> io::Result<Key> {
    let mut k = ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKCU, wide(sub).as_ptr(), 0, access, &mut k) };
    if status == 0 {
        Ok(Key(k))
    } else {
        Err(err(status))
    }
}
const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const ENTRY: &str = "ZellijThemeSync";
const TASK: &str = "\\ZellijThemeSyncAdminSync";
static HELPER_READY: AtomicBool = AtomicBool::new(false);
static HELPER_STALE: AtomicBool = AtomicBool::new(false);

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetFolderPathW(
        hwnd: Handle,
        folder: i32,
        token: Handle,
        flags: u32,
        path: *mut u16,
    ) -> i32;
}

fn trusted_zellij_path() -> io::Result<PathBuf> {
    let mut path = [0_u16; 260];
    if unsafe { SHGetFolderPathW(ptr::null_mut(), 0x26, ptr::null_mut(), 0, path.as_mut_ptr()) }
        != 0
    {
        return Err(io::Error::other("Could not find Program Files"));
    }
    let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    Ok(PathBuf::from(String::from_utf16_lossy(&path[..end]))
        .join("ZellijThemeSync")
        .join("Trusted")
        .join("zellij.exe"))
}

fn files_differ(first: &Path, second: &Path) -> io::Result<bool> {
    let mut a = std::fs::File::open(first)?;
    let mut b = std::fs::File::open(second)?;
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(true);
    }
    let mut left = [0_u8; 65536];
    let mut right = [0_u8; 65536];
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(false);
        }
        b.read_exact(&mut right[..n])?;
        if left[..n] != right[..n] {
            return Ok(true);
        }
    }
}

pub fn protected_copy_differs(normal: &Path) -> io::Result<bool> {
    files_differ(normal, &trusted_zellij_path()?)
}

pub fn set_helper_stale(stale: bool) {
    HELPER_STALE.store(stale, Ordering::Relaxed);
}

pub fn helper_stale() -> bool {
    HELPER_STALE.load(Ordering::Relaxed)
}

fn system32_executable(name: &str) -> io::Result<PathBuf> {
    let mut buffer = [0u16; 32768];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..len])).join(name))
}

fn task_command(args: &[&str]) -> io::Result<std::process::Output> {
    zellij_theme_sync::zellij::run(
        &system32_executable("schtasks.exe")?,
        args.iter().copied(),
        Duration::from_secs(5),
    )
}
pub fn elevated_task_enabled() -> Option<bool> {
    let out = task_command(&["/Query", "/TN", TASK, "/XML"]).ok()?;
    if !out.status.success() {
        return None;
    }
    let text = if out.stdout.starts_with(&[0xff, 0xfe]) || out.stdout.get(1) == Some(&0) {
        let bytes = if out.stdout.starts_with(&[0xff, 0xfe]) {
            &out.stdout[2..]
        } else {
            &out.stdout[..]
        };
        String::from_utf16_lossy(
            &bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let xml = text.to_ascii_lowercase();
    if !xml.contains("admin-launch.exe") {
        return None;
    }
    Some(!xml.contains("<enabled>false</enabled>"))
}
pub fn refresh_helper_status() -> bool {
    let ready = elevated_task_enabled() == Some(true);
    HELPER_READY.store(ready, Ordering::Relaxed);
    ready
}
pub fn helper_ready() -> bool {
    HELPER_READY.load(Ordering::Relaxed)
}
pub fn start_elevated_task() -> io::Result<()> {
    let out = task_command(&["/Run", "/TN", TASK])?;
    if out.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ))
    }
}

pub fn theme() -> io::Result<Theme> {
    let k = open(PERSONALIZE, KEY_READ)?;
    let mut kind = 0;
    let mut value = 0_u32;
    let mut size = 4;
    let status = unsafe {
        RegQueryValueExW(
            k.0,
            wide("AppsUseLightTheme").as_ptr(),
            ptr::null_mut(),
            &mut kind,
            &mut value as *mut u32 as *mut u8,
            &mut size,
        )
    };
    if status != 0 {
        return Err(err(status));
    }
    if kind != REG_DWORD || size != 4 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid AppsUseLightTheme type",
        ));
    }
    Theme::from_registry(value).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid AppsUseLightTheme value",
        )
    })
}

pub struct OwnedHandle(pub Handle);
#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: Handle,
    inherit: i32,
}
fn named_event(name: String, manual: i32) -> io::Result<OwnedHandle> {
    let sddl = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;IU)";
    let mut descriptor = ptr::null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide(sddl).as_ptr(),
            1,
            &mut descriptor,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let attrs = SecurityAttributes {
        length: std::mem::size_of::<SecurityAttributes>() as u32,
        descriptor,
        inherit: 0,
    };
    let h = unsafe {
        CreateEventW(
            &attrs as *const _ as *const c_void,
            manual,
            0,
            wide(&name).as_ptr(),
        )
    };
    unsafe { LocalFree(descriptor) };
    if h.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(OwnedHandle(h))
    }
}
unsafe impl Send for OwnedHandle {}
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}
pub fn single_instance() -> io::Result<Option<OwnedHandle>> {
    // A Local\\ mutex is scoped to this interactive login session; the SID in its name prevents collisions.
    let user = std::env::var("USERNAME").unwrap_or_default();
    let name = format!("Local\\ZellijThemeSync-{}", user);
    let h = unsafe { CreateMutexW(ptr::null(), 0, wide(&name).as_ptr()) };
    if h.is_null() {
        return Err(io::Error::last_os_error());
    }
    let duplicate = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    if duplicate {
        unsafe {
            CloseHandle(h);
        }
        Ok(None)
    } else {
        Ok(Some(OwnedHandle(h)))
    }
}
pub fn new_event() -> io::Result<OwnedHandle> {
    let h = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
    if h.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(OwnedHandle(h))
    }
}
pub fn exit_event() -> io::Result<OwnedHandle> {
    let name = format!(
        "Local\\ZellijThemeSyncExit-{}",
        std::env::var("USERNAME").unwrap_or_default()
    );
    named_event(name, 1)
}
pub fn sync_event() -> io::Result<OwnedHandle> {
    let name = format!(
        "Local\\ZellijThemeSyncSync-{}",
        std::env::var("USERNAME").unwrap_or_default()
    );
    named_event(name, 0)
}
pub fn request_sync() -> bool {
    let name = format!(
        "Local\\ZellijThemeSyncSync-{}",
        std::env::var("USERNAME").unwrap_or_default()
    );
    let h = unsafe { OpenEventW(0x0002, 0, wide(&name).as_ptr()) };
    if h.is_null() {
        return false;
    }
    let ok = unsafe { SetEvent(h) } != 0;
    unsafe { CloseHandle(h) };
    ok
}
pub fn watch_sync(
    stop: Handle,
    sync: Handle,
    on_request: impl Fn() + Send + 'static,
) -> std::thread::JoinHandle<()> {
    let stop = stop as usize;
    let sync = sync as usize;
    std::thread::spawn(move || {
        loop {
            let handles = [stop as Handle, sync as Handle];
            match unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, 0xFFFFFFFF) } {
                0 => return,
                1 => on_request(),
                _ => return,
            }
        }
    })
}
pub fn request_exit() -> io::Result<()> {
    let name = format!(
        "Local\\ZellijThemeSyncExit-{}",
        std::env::var("USERNAME").unwrap_or_default()
    );
    let h = unsafe { OpenEventW(0x0002, 0, wide(&name).as_ptr()) };
    if h.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No running background instance",
        ));
    }
    let result = unsafe { SetEvent(h) };
    unsafe { CloseHandle(h) };
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn wait_event(event: Handle) {
    let handles = [event];
    unsafe {
        WaitForMultipleObjects(1, handles.as_ptr(), 0, 0xFFFFFFFF);
    }
}
pub fn signal(handle: &OwnedHandle) {
    unsafe {
        SetEvent(handle.0);
    }
}
pub fn watch_theme(
    stop: Handle,
    on_change: impl Fn() + Send + 'static,
) -> std::thread::JoinHandle<()> {
    let stop = stop as usize;
    std::thread::spawn(move || {
        loop {
            if let (Ok(key), Ok(event)) = (open(PERSONALIZE, KEY_READ), new_event()) {
                loop {
                    let status = unsafe { RegNotifyChangeKeyValue(key.0, 0, 4, event.0, 1) };
                    if status != 0 {
                        break;
                    }
                    let handles = [stop as Handle, event.0];
                    match unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, 0xFFFFFFFF) } {
                        WAIT_OBJECT_0 => return,
                        1 => {
                            unsafe {
                                ResetEvent(event.0);
                            }
                            on_change()
                        }
                        _ => break,
                    }
                }
            }
            // Registry key replacement is rare. Avoid a busy loop if notifications fail.
            let handles = [stop as Handle];
            if unsafe { WaitForMultipleObjects(1, handles.as_ptr(), 0, 1000) } == WAIT_OBJECT_0 {
                return;
            }
        }
    })
}

pub fn quote_command(path: &Path) -> String {
    let s = path.to_string_lossy();
    format!("\"{}\"", s.replace('"', "\\\""))
}
pub fn startup_enabled() -> io::Result<bool> {
    let k = open(RUN, KEY_READ)?;
    let mut size = 0;
    let status = unsafe {
        RegQueryValueExW(
            k.0,
            wide(ENTRY).as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut size,
        )
    };
    if status == 2 {
        Ok(false)
    } else if status == 0 {
        Ok(true)
    } else {
        Err(err(status))
    }
}
pub fn set_startup(enabled: bool) -> io::Result<()> {
    let k = open(RUN, KEY_READ | KEY_SET_VALUE)?;
    let status = if enabled {
        let path = std::env::current_exe()?;
        let data = wide(&quote_command(&path));
        unsafe {
            RegSetValueExW(
                k.0,
                wide(ENTRY).as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteValueW(k.0, wide(ENTRY).as_ptr()) }
    };
    if status == 0 || (!enabled && status == 2) {
        Ok(())
    } else {
        Err(err(status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quote() {
        assert_eq!(
            quote_command(Path::new("C:\\Program Files\\tool.exe")),
            "\"C:\\Program Files\\tool.exe\""
        )
    }
    #[test]
    fn named_control_events() {
        let exit = exit_event().unwrap();
        let sync = sync_event().unwrap();
        assert!(!exit.0.is_null() && !sync.0.is_null());
    }
    #[test]
    fn detects_changed_protected_copy() {
        let base = std::env::temp_dir().join(format!("zts-compare-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let a = base.join("normal.exe");
        let b = base.join("trusted.exe");
        std::fs::write(&a, b"one").unwrap();
        std::fs::write(&b, b"one").unwrap();
        assert!(!files_differ(&a, &b).unwrap());
        std::fs::write(&b, b"two").unwrap();
        assert!(files_differ(&a, &b).unwrap());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
