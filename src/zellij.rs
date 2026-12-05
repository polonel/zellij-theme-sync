#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    ffi::OsStr,
    io,
    path::PathBuf,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn run<I, S>(path: &std::path::Path, args: I, timeout: Duration) -> io::Result<Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = Command::new(path);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            return child.wait_with_output();
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Zellij command timed out",
            ));
        }
        thread::sleep(Duration::from_millis(20));
    }
}

pub fn locate(configured: &str, timeout: Duration) -> io::Result<(PathBuf, String)> {
    let mut candidates = Vec::new();
    if !configured.is_empty() {
        candidates.push(PathBuf::from(configured));
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for p in std::env::split_paths(&paths) {
            candidates.push(p.join("zellij.exe"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(PathBuf::from(local).join("Zellij").join("zellij.exe"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        candidates.push(
            PathBuf::from(home)
                .join(".cargo")
                .join("bin")
                .join("zellij.exe"),
        );
    }
    for p in candidates {
        if !p.is_file() {
            continue;
        }
        let Ok(out) = run(&p, ["--version"], timeout) else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let v = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if v.starts_with("zellij ") {
            return Ok((p, v));
        }
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "zellij.exe unavailable; set executable_path in config.toml",
    ))
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for x in chars.by_ref() {
                    if ('@'..='~').contains(&x) {
                        break;
                    }
                }
            }
        } else {
            out.push(c)
        }
    }
    out
}

pub fn parse_sessions(output: &str, short: bool) -> io::Result<Vec<String>> {
    let clean = strip_ansi(output);
    let text = clean.trim();
    if text == "No active zellij sessions found." || text.is_empty() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for line in clean.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let name = if short {
            line
        } else {
            if line.contains("[EXITED]") || line.contains("(exited)") {
                continue;
            }
            let Some((name, _)) = line.split_once(" [Created ") else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Unexpected session list format",
                ));
            };
            name
        };
        if name.is_empty()
            || name.chars().any(char::is_control)
            || name.starts_with("error:")
            || name.starts_with("No active ")
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid session name in CLI output",
            ));
        }
        names.push(name.to_owned());
    }
    names.sort();
    names.dedup();
    Ok(names)
}

pub fn sessions(path: &std::path::Path, timeout: Duration) -> io::Result<Vec<String>> {
    for (args, short) in [
        (&["list-sessions", "--short", "--no-formatting"][..], true),
        (&["list-sessions", "--no-formatting"][..], false),
    ] {
        let out = run(path, args.iter().copied(), timeout)?;
        if out.status.success() {
            return parse_sessions(&String::from_utf8_lossy(&out.stdout), short);
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        if stdout.trim() == "No active zellij sessions found."
            || err.trim() == "No active zellij sessions found."
        {
            return Ok(Vec::new());
        }
        if short && err.contains("unexpected argument") {
            continue;
        }
        return Err(io::Error::other(format!(
            "list-sessions failed: {}",
            err.trim()
        )));
    }
    Err(io::Error::other("No supported list-sessions format"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parsing() {
        assert_eq!(
            parse_sessions("one name\ntwo\n", true).unwrap(),
            vec!["one name", "two"]
        );
        assert!(parse_sessions("error: failed", true).is_err());
        assert!(
            parse_sessions("No active zellij sessions found.\n", true)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            parse_sessions(
                "\u{1b}[32mhi\u{1b}[0m [Created 2h ago]\nold [Created 1d ago] [EXITED]",
                false
            )
            .unwrap(),
            vec!["hi"]
        );
    }
    #[test]
    fn timeout() {
        let p = PathBuf::from("not-a-real-executable.exe");
        assert!(run(&p, ["--version"], Duration::from_millis(10)).is_err());
    }
}
