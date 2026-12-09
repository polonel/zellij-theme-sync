#![windows_subsystem = "windows"]
mod flyout;
mod logging;
mod session_status;
mod tray;
mod windows;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use zellij_theme_sync::{
    config::{self, Config},
    sync::Engine,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(pid: u32) -> i32;
    fn GetStdHandle(kind: u32) -> *mut std::ffi::c_void;
    fn WriteConsoleW(
        handle: *mut std::ffi::c_void,
        buffer: *const u16,
        len: u32,
        written: *mut u32,
        reserved: *const std::ffi::c_void,
    ) -> i32;
}
fn output(text: &str) {
    unsafe {
        AttachConsole(0xFFFFFFFF);
        let h = GetStdHandle(0xFFFFFFF5);
        let data = windows::wide(&format!("\r\n{text}\r\n"));
        let mut written = 0;
        WriteConsoleW(
            h,
            data.as_ptr(),
            (data.len() - 1) as u32,
            &mut written,
            std::ptr::null(),
        );
    }
}
fn report(dir: &std::path::Path, engine: &Engine) -> String {
    let mut result = format!(
        "Zellij Theme Sync {}\nWindows appearance: {:?}\nZellij: {}\nVersion: {}\nNormal sessions: {}\nTray elevated: {}\nAdministrator helper: {}\nStartup: {}\nAutomatic sync: {}\nConfiguration: {}\n",
        env!("CARGO_PKG_VERSION"),
        engine.theme,
        engine
            .executable
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Unavailable".into()),
        engine.version.as_deref().unwrap_or("Unavailable"),
        engine.sessions.len(),
        windows::is_elevated().unwrap_or(true),
        windows::elevated_task_enabled() == Some(true),
        windows::startup_enabled().unwrap_or(false),
        !engine.paused,
        dir.display()
    );
    for (name, s) in &engine.sessions {
        result.push_str(&format!(
            "  {name}: {:?}{}\n",
            s.theme,
            s.error
                .as_ref()
                .map(|e| format!(" ({e})"))
                .unwrap_or_default()
        ));
    }
    if let Some(e) = &engine.last_error {
        result.push_str(&format!("Last error: {e}\n"));
    }
    result
}
fn log(dir: &std::path::Path, engine: &Engine, level: &str, message: &str) {
    logging::log(
        dir,
        engine.config.logging_enabled,
        engine.config.max_file_size_mb,
        engine.config.max_rotated_files,
        level,
        message,
    )
}
fn main() {
    // No tray or one-shot mode ever runs with an elevated token. The scheduled
    // task starts only the fixed, protected administrator session helper.
    if !matches!(windows::is_elevated(), Ok(false)) {
        output(
            "Launch Zellij Theme Sync normally. Administrator sessions use the installed helper.",
        );
        return;
    }
    let dir = config::app_dir();
    let mut config = Config::load(&dir);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|s| s == "--help") {
        output(
            "Usage: zellij-theme-sync.exe [--help|--version|--status|--diagnostics|--sync-now|--enable-startup|--disable-startup|--no-tray|--exit]",
        );
        return;
    }
    if args.iter().any(|s| s == "--version") {
        output(env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.iter().any(|s| s == "--exit") {
        output(&format!("Exit: {:?}", windows::request_exit()));
        return;
    }
    if args
        .iter()
        .any(|s| s == "--enable-startup" || s == "--disable-startup")
    {
        let on = args.iter().any(|s| s == "--enable-startup");
        output(&format!("Startup: {:?}", windows::set_startup(on)));
        return;
    }
    let oneshot = args
        .iter()
        .any(|s| s == "--status" || s == "--diagnostics" || s == "--sync-now");
    if args.iter().any(|s| s == "--sync-now") && windows::request_sync() {
        output("Synchronization requested from the running instance.");
        return;
    }
    if oneshot {
        let mut e = Engine::new(config);
        e.theme = windows::theme().ok();
        let sync = args.iter().any(|s| s == "--sync-now");
        if sync {
            e.set_paused(false)
        } else {
            e.paused = true
        }
        e.tick(e.theme, sync);
        if sync && windows::elevated_task_enabled() == Some(true) {
            let _ = windows::start_elevated_task();
        }
        if !sync {
            e.paused = !e.config.automatic_sync
        }
        let summary = report(&dir, &e);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("diagnostics.txt"), &summary);
        output(&summary);
        return;
    }
    if args.iter().any(|s| s == "--no-tray") {
        config.show_tray_icon = false
    }
    let _instance = match windows::single_instance() {
        Ok(Some(h)) => h,
        Ok(None) => return,
        Err(e) => {
            output(&format!("Single instance check failed: {e}"));
            return;
        }
    };
    let exit_event = match windows::exit_event() {
        Ok(h) => h,
        Err(e) => {
            output(&e.to_string());
            return;
        }
    };
    let sync_event = match windows::sync_event() {
        Ok(h) => h,
        Err(e) => {
            output(&e.to_string());
            return;
        }
    };
    let exit_handle = exit_event.0 as usize;
    let exit_watcher = thread::spawn(move || {
        windows::wait_event(exit_handle as windows::Handle);
        tray::request_close();
    });
    let engine = Arc::new(Mutex::new(Engine::new(config)));
    let (tx, rx) = mpsc::channel();
    let stop = match windows::new_event() {
        Ok(h) => h,
        Err(e) => {
            output(&e.to_string());
            return;
        }
    };
    let watcher_tx = tx.clone();
    let watcher = windows::watch_theme(stop.0, move || {
        let _ = watcher_tx.send(tray::Control::Tick);
    });
    let sync_tx = tx.clone();
    let sync_watcher = windows::watch_sync(stop.0, sync_event.0, move || {
        let _ = sync_tx.send(tray::Control::Force);
    });
    let worker_engine = Arc::clone(&engine);
    let worker_dir = dir.clone();
    let worker = thread::spawn(move || {
        let interval = Duration::from_secs(worker_engine.lock().unwrap().config.discovery_seconds);
        let mut last_copy_check = Instant::now() - Duration::from_secs(61);
        loop {
            let event = rx.recv_timeout(interval).unwrap_or(tray::Control::Tick);
            if matches!(event, tray::Control::Stop) {
                break;
            }
            let theme = windows::theme().ok();
            let mut e = worker_engine.lock().unwrap();
            let old_theme = e.theme;
            let old_error = e.last_error.clone();
            let old: std::collections::HashMap<_, _> = e
                .sessions
                .iter()
                .map(|(k, v)| (k.clone(), (v.theme, v.error.clone())))
                .collect();
            let mut force = matches!(event, tray::Control::Force);
            if matches!(event, tray::Control::TogglePause) {
                let paused = !e.paused;
                e.set_paused(paused);
                e.config.automatic_sync = !paused;
                let _ = e.config.save(&worker_dir);
                force = !paused;
            }
            e.tick(theme, force);
            let helper_ready = windows::refresh_helper_status();
            if helper_ready && last_copy_check.elapsed() >= Duration::from_secs(60) {
                if let Some(path) = &e.executable {
                    match windows::protected_copy_differs(path) {
                        Ok(stale) => {
                            if stale && !windows::helper_stale() {
                                log(
                                    &worker_dir,
                                    &e,
                                    "WARN",
                                    "The administrator Zellij copy differs from the current Zellij. Rerun Setup to refresh it.",
                                );
                            }
                            windows::set_helper_stale(stale);
                        }
                        Err(err) => log(
                            &worker_dir,
                            &e,
                            "WARN",
                            &format!("Could not compare Zellij copies: {err}"),
                        ),
                    }
                }
                last_copy_check = Instant::now();
            } else if !helper_ready {
                windows::set_helper_stale(false);
            }
            if !e.paused
                && theme.is_some()
                && helper_ready
                && let Err(err) = windows::start_elevated_task()
            {
                log(
                    &worker_dir,
                    &e,
                    "WARN",
                    &format!("Administrator session helper: {err}"),
                );
            }
            let theme_changed = old_theme != e.theme;
            if theme_changed {
                log(
                    &worker_dir,
                    &e,
                    "INFO",
                    &format!("Windows appearance: {:?}", e.theme),
                );
            }
            if old_error != e.last_error
                && let Some(err) = &e.last_error
            {
                log(&worker_dir, &e, "WARN", err);
            }
            for (name, state) in &e.sessions {
                let prior = old.get(name);
                if prior != Some(&(state.theme, state.error.clone())) {
                    let message = if let Some(err) = &state.error {
                        format!("Session {name} failed: {err}")
                    } else {
                        format!("Session {name} accepted {:?}", state.theme)
                    };
                    log(
                        &worker_dir,
                        &e,
                        if state.error.is_some() {
                            "WARN"
                        } else {
                            "INFO"
                        },
                        &message,
                    );
                }
            }
            drop(e);
            tray::refresh(theme_changed);
        }
    });
    {
        let e = engine.lock().unwrap();
        log(
            &dir,
            &e,
            "INFO",
            &format!(
                "Zellij Theme Sync started (elevated: {})",
                windows::is_elevated().unwrap_or(true)
            ),
        );
    }
    let _ = tx.send(tray::Control::Tick);
    if let Err(e) = tray::run(Arc::clone(&engine), tx.clone(), PathBuf::from(&dir)) {
        output(&format!("Tray failed: {e}"));
    }
    windows::signal(&stop);
    windows::signal(&exit_event);
    let _ = tx.send(tray::Control::Stop);
    let _ = watcher.join();
    let _ = sync_watcher.join();
    let _ = exit_watcher.join();
    let _ = worker.join();
    let e = engine.lock().unwrap();
    log(&dir, &e, "INFO", "Zellij Theme Sync stopped");
}
