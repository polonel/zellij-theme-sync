use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};
pub fn log(dir: &Path, enabled: bool, max_mb: u64, rotations: usize, level: &str, message: &str) {
    if !enabled {
        return;
    }
    let folder = dir.join("logs");
    if fs::create_dir_all(&folder).is_err() {
        return;
    }
    let file = folder.join("zellij-theme-sync.log");
    if file
        .metadata()
        .map(|m| m.len() > max_mb * 1024 * 1024)
        .unwrap_or(false)
    {
        for i in (1..=rotations).rev() {
            let source = if i == 1 {
                file.clone()
            } else {
                folder.join(format!("zellij-theme-sync.{}.log", i - 1))
            };
            let target = folder.join(format!("zellij-theme-sync.{i}.log"));
            let _ = fs::remove_file(&target);
            let _ = fs::rename(source, target);
        }
        if rotations == 0 {
            let _ = fs::remove_file(&file);
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "[{}] [{level}] {message}", timestamp());
    }
}
#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemTime(time: *mut SystemTime);
}
fn timestamp() -> String {
    let mut t = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
    };
    unsafe { GetSystemTime(&mut t) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}
