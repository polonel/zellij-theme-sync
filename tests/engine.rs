#![cfg(windows)]
use std::{fs, process::Command};
use zellij_theme_sync::{Theme, config::Config, sync::Engine, zellij};
#[test]
fn dynamic_sessions_pause_theme_changes_and_retry() {
    let temp = std::env::temp_dir().join(format!("zts-test-{}", std::process::id()));
    fs::create_dir_all(&temp).unwrap();
    let exe = temp.join("mock_zellij.exe");
    let result = Command::new("rustc")
        .args(["--edition=2024", "tests/fixtures/mock_zellij.rs", "-o"])
        .arg(&exe)
        .status()
        .unwrap();
    assert!(result.success());
    unsafe {
        std::env::set_var("ZTS_MOCK_LOG", temp.join("hang.log"));
    }
    let hang = zellij::run(
        &exe,
        ["--session", "hanging", "action", "set-dark-theme"],
        std::time::Duration::from_millis(50),
    );
    assert_eq!(hang.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
    let list = temp.join("list.txt");
    let log = temp.join("actions.txt");
    fs::write(&list, "alpha\nwith spaces\n").unwrap();
    unsafe {
        std::env::set_var("ZTS_MOCK_LIST", &list);
        std::env::set_var("ZTS_MOCK_LOG", &log);
    }
    let c = Config {
        executable_path: exe.to_string_lossy().into_owned(),
        ..Config::default()
    };
    let mut engine = Engine::new(c);
    engine.tick(Some(Theme::Dark), false);
    assert_eq!(engine.sessions.len(), 2);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 2);
    engine.tick(Some(Theme::Dark), false);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 2);
    fs::write(&list, "alpha\nwith spaces\nnew\nfailing\n").unwrap();
    engine.tick(Some(Theme::Dark), false);
    assert_eq!(engine.sessions.len(), 4);
    assert!(engine.sessions["failing"].error.is_some());
    let before = fs::read_to_string(&log).unwrap().lines().count();
    engine.tick(Some(Theme::Dark), false);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), before);
    engine.set_paused(true);
    engine.tick(Some(Theme::Light), false);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), before);
    engine.set_paused(false);
    engine.tick(Some(Theme::Light), false);
    assert_eq!(engine.sessions["alpha"].theme, Some(Theme::Light));
    fs::write(&list, "new\n").unwrap();
    engine.tick(Some(Theme::Light), false);
    assert_eq!(engine.sessions.len(), 1);
    fs::write(&list, "new\n").unwrap();
    let prior = fs::read_to_string(&log).unwrap().lines().count();
    let c = Config {
        executable_path: exe.to_string_lossy().into_owned(),
        sync_on_startup: false,
        ..Config::default()
    };
    let mut delayed = Engine::new(c);
    delayed.tick(Some(Theme::Dark), false);
    delayed.tick(Some(Theme::Dark), false);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), prior);
    delayed.tick(Some(Theme::Light), false);
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), prior + 1);
    unsafe {
        std::env::remove_var("ZTS_MOCK_LIST");
        std::env::remove_var("ZTS_MOCK_LOG");
    }
    let _ = fs::remove_dir_all(&temp);
}
