use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Config {
    pub automatic_sync: bool,
    pub show_tray_icon: bool,
    pub show_notifications: bool,
    pub executable_path: String,
    pub discovery_seconds: u64,
    pub timeout_seconds: u64,
    pub retry_seconds: u64,
    pub sync_on_startup: bool,
    pub sync_new_sessions: bool,
    pub logging_enabled: bool,
    pub max_file_size_mb: u64,
    pub max_rotated_files: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            automatic_sync: true,
            show_tray_icon: true,
            show_notifications: false,
            executable_path: String::new(),
            discovery_seconds: 5,
            timeout_seconds: 5,
            retry_seconds: 10,
            sync_on_startup: true,
            sync_new_sessions: true,
            logging_enabled: true,
            max_file_size_mb: 5,
            max_rotated_files: 3,
        }
    }
}
impl Config {
    pub fn load(dir: &Path) -> Self {
        let mut c = Self::default();
        match fs::read_to_string(dir.join("config.toml")) {
            Ok(s) => {
                for line in s.lines() {
                    let line = line.split('#').next().unwrap_or("").trim();
                    let Some((key, value)) = line.split_once('=') else {
                        continue;
                    };
                    let key = key.trim();
                    let value = value.trim().trim_matches('"');
                    let flag = || value.parse::<bool>().ok();
                    let number = || value.parse::<u64>().ok();
                    match key {
                        "automatic_sync" => {
                            if let Some(v) = flag() {
                                c.automatic_sync = v
                            }
                        }
                        "show_tray_icon" => {
                            if let Some(v) = flag() {
                                c.show_tray_icon = v
                            }
                        }
                        "show_notifications" => {
                            if let Some(v) = flag() {
                                c.show_notifications = v
                            }
                        }
                        "executable_path" => c.executable_path = value.replace("\\\\", "\\"),
                        "session_discovery_interval_seconds" => {
                            if let Some(v) = number() {
                                c.discovery_seconds = v.clamp(1, 3600)
                            }
                        }
                        "command_timeout_seconds" => {
                            if let Some(v) = number() {
                                c.timeout_seconds = v.clamp(1, 120)
                            }
                        }
                        "retry_interval_seconds" => {
                            if let Some(v) = number() {
                                c.retry_seconds = v.clamp(1, 3600)
                            }
                        }
                        "sync_on_startup" => {
                            if let Some(v) = flag() {
                                c.sync_on_startup = v
                            }
                        }
                        "sync_new_sessions" => {
                            if let Some(v) = flag() {
                                c.sync_new_sessions = v
                            }
                        }
                        "enabled" => {
                            if let Some(v) = flag() {
                                c.logging_enabled = v
                            }
                        }
                        "max_file_size_mb" => {
                            if let Some(v) = number() {
                                c.max_file_size_mb = v.clamp(1, 100)
                            }
                        }
                        "max_rotated_files" => {
                            if let Some(v) = number() {
                                c.max_rotated_files = (v as usize).min(20)
                            }
                        }
                        _ => {}
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let _ = c.save(dir);
            }
            Err(e) => eprintln!("Config read failed: {e}"),
        }
        c
    }
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join("config.toml");
        let temp = dir.join("config.toml.tmp");
        let escaped = self
            .executable_path
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let s = format!(
            "[general]\nautomatic_sync = {}\nshow_tray_icon = {}\nshow_notifications = {}\n\n[zellij]\nexecutable_path = \"{}\"\nsession_discovery_interval_seconds = {}\ncommand_timeout_seconds = {}\n\n[synchronization]\nsync_on_startup = {}\nsync_new_sessions = {}\nretry_interval_seconds = {}\n\n[logging]\nenabled = {}\nmax_file_size_mb = {}\nmax_rotated_files = {}\n",
            self.automatic_sync,
            self.show_tray_icon,
            self.show_notifications,
            escaped,
            self.discovery_seconds,
            self.timeout_seconds,
            self.sync_on_startup,
            self.sync_new_sessions,
            self.retry_seconds,
            self.logging_enabled,
            self.max_file_size_mb,
            self.max_rotated_files
        );
        fs::write(&temp, s)?;
        let atomic_result = if path.exists() {
            #[cfg(windows)]
            {
                use std::os::windows::ffi::OsStrExt;
                let wide =
                    |p: &Path| -> Vec<u16> { p.as_os_str().encode_wide().chain(Some(0)).collect() };
                unsafe extern "system" {
                    fn ReplaceFileW(
                        a: *const u16,
                        b: *const u16,
                        c: *const u16,
                        flags: u32,
                        d: *const u8,
                        e: *const u8,
                    ) -> i32;
                }
                if unsafe {
                    ReplaceFileW(
                        wide(&path).as_ptr(),
                        wide(&temp).as_ptr(),
                        std::ptr::null(),
                        0,
                        std::ptr::null(),
                        std::ptr::null(),
                    )
                } == 0
                {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(())
                }
            }
            #[cfg(not(windows))]
            {
                fs::rename(&temp, &path)
            }
        } else {
            fs::rename(&temp, &path)
        };
        if atomic_result.is_err() {
            // Some redirected application-data volumes prohibit rename but allow writes.
            fs::copy(&temp, &path)?;
            let _ = fs::remove_file(&temp);
        }
        Ok(())
    }
}
pub fn app_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("ZellijThemeSync")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults() {
        let c = Config::default();
        assert_eq!(c.discovery_seconds, 5);
        assert!(c.automatic_sync)
    }
    #[test]
    fn saves_and_replaces_configuration() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("config-test-{}", std::process::id()));
        let mut c = Config::default();
        c.save(&dir).unwrap();
        c.discovery_seconds = 17;
        c.save(&dir).unwrap();
        assert_eq!(Config::load(&dir).discovery_seconds, 17);
        let _ = fs::remove_dir_all(dir);
    }
}
