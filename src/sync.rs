use crate::{Theme, config::Config, zellij};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub struct SessionState {
    pub theme: Option<Theme>,
    pub last_success: Option<Instant>,
    pub error: Option<String>,
    pub failures: u32,
    pub next_retry: Instant,
    pub suppressed_for: Option<Theme>,
}
impl Default for SessionState {
    fn default() -> Self {
        Self {
            theme: None,
            last_success: None,
            error: None,
            failures: 0,
            next_retry: Instant::now(),
            suppressed_for: None,
        }
    }
}

pub struct Engine {
    pub config: Config,
    pub executable: Option<PathBuf>,
    pub version: Option<String>,
    pub theme: Option<Theme>,
    pub sessions: HashMap<String, SessionState>,
    pub last_error: Option<String>,
    pub paused: bool,
    initialized: bool,
}
impl Engine {
    pub fn new(config: Config) -> Self {
        let paused = !config.automatic_sync;
        Self {
            config,
            executable: None,
            version: None,
            theme: None,
            sessions: HashMap::new(),
            last_error: None,
            paused,
            initialized: false,
        }
    }
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.config.timeout_seconds)
    }
    pub fn tick(&mut self, theme: Option<Theme>, force: bool) {
        if self.theme != theme {
            self.theme = theme;
            for state in self.sessions.values_mut() {
                state.next_retry = Instant::now();
            }
        }
        if self.executable.is_none() {
            match zellij::locate(&self.config.executable_path, self.timeout()) {
                Ok((path, v)) => {
                    self.executable = Some(path);
                    self.version = Some(v);
                    self.last_error = None
                }
                Err(e) => {
                    self.last_error = Some(e.to_string());
                    return;
                }
            }
        }
        let path = self.executable.as_ref().unwrap().clone();
        let timeout = self.timeout();
        let names = match zellij::sessions(&path, timeout) {
            Ok(s) => {
                self.last_error = None;
                s
            }
            Err(e) => {
                self.last_error = Some(e.to_string());
                self.executable = None;
                return;
            }
        };
        let seen: HashSet<_> = names.iter().cloned().collect();
        self.sessions.retain(|name, _| seen.contains(name));
        let initial = !self.initialized;
        self.initialized = true;
        for name in names {
            let new = !self.sessions.contains_key(&name);
            let state = self.sessions.entry(name.clone()).or_default();
            if !force
                && ((initial && !self.config.sync_on_startup)
                    || (new && !self.config.sync_new_sessions))
            {
                state.suppressed_for = theme;
            }
            if state.suppressed_for == theme && !force {
                continue;
            }
            state.suppressed_for = None;
            if (self.paused && !force)
                || (state.theme.is_some() && !force && state.theme == theme)
                || (Instant::now() < state.next_retry && !force)
            {
                continue;
            }
            let Some(theme) = theme else { continue };
            let args = ["--session", name.as_str(), "action", theme.action()];
            let result = zellij::run(&path, args, timeout).and_then(|out| {
                if out.status.success() {
                    Ok(())
                } else {
                    Err(std::io::Error::other(
                        String::from_utf8_lossy(&out.stderr).trim().to_owned(),
                    ))
                }
            });
            match result {
                Ok(()) => {
                    state.theme = Some(theme);
                    state.last_success = Some(Instant::now());
                    state.error = None;
                    state.failures = 0;
                }
                Err(e) => {
                    state.theme = None;
                    state.error = Some(e.to_string());
                    state.failures = state.failures.saturating_add(1);
                    let backoff = self
                        .config
                        .retry_seconds
                        .saturating_mul(1_u64 << state.failures.saturating_sub(1).min(5));
                    state.next_retry = Instant::now() + Duration::from_secs(backoff);
                }
            }
        }
    }
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if !paused {
            for state in self.sessions.values_mut() {
                state.theme = None;
                state.next_retry = Instant::now();
                state.suppressed_for = None;
            }
        }
    }
}
