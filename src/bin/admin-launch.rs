#![windows_subsystem = "windows"]

use std::{
    io,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::PathBuf,
    process::{Command, Stdio},
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
}

fn system_powershell() -> io::Result<PathBuf> {
    let mut buffer = [0_u16; 32768];
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    if len == 0 || len >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    let system = std::ffi::OsString::from_wide(&buffer[..len]);
    Ok(PathBuf::from(system).join("WindowsPowerShell\\v1.0\\powershell.exe"))
}

fn run() -> io::Result<i32> {
    let root = std::env::current_exe()?
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation directory"))?
        .to_path_buf();
    let helper = root.join("admin-sync.ps1");
    let trusted = root.join("Trusted");
    // This executable has the GUI subsystem, and CREATE_NO_WINDOW prevents
    // the PowerShell child from creating a console before its script starts.
    let status = Command::new(system_powershell()?)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(helper)
        .current_dir(trusted)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .status()?;
    Ok(status.code().unwrap_or(1))
}

fn main() {
    let exit = run().unwrap_or(1);
    std::process::exit(exit);
}
