use std::{env, fs, path::PathBuf, process::Command};
#[path = "src/icon_art.rs"]
mod icon_art;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=src/icon_art.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icons = [
        "app",
        "tray-light",
        "tray-dark",
        "tray-paused",
        "tray-error",
    ];
    for (variant, name) in icons.iter().enumerate() {
        icon_art::write_icon(&out.join(format!("{name}.ico")), variant as u8).unwrap();
    }
    let manifest = PathBuf::from("assets/app.manifest").canonicalize().unwrap();
    let rc = out.join("app.rc");
    let path = |p: &std::path::Path| p.display().to_string().replace('\\', "\\\\");
    let version = env!("CARGO_PKG_VERSION");
    let v: Vec<_> = version.split('.').collect();
    let nums = format!("{},{},{},0", v[0], v[1], v[2]);
    let mut resources = String::new();
    for (i, name) in icons.iter().enumerate() {
        resources.push_str(&format!(
            "{} ICON \"{}\"\n",
            i + 1,
            path(&out.join(format!("{name}.ico")))
        ));
    }
    fs::write(&rc,format!("{resources}1 24 \"{}\"\n1 VERSIONINFO\nFILEVERSION {nums}\nPRODUCTVERSION {nums}\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904B0\"\n  BEGIN\n   VALUE \"FileDescription\", \"Zellij Theme Sync\\0\"\n   VALUE \"ProductName\", \"Zellij Theme Sync\\0\"\n   VALUE \"FileVersion\", \"{version}\\0\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x0409, 1200\n END\nEND\n",path(&manifest))).unwrap();
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut paths: Vec<_> = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    let tool = env::var_os("RC")
        .map(PathBuf::from)
        .or_else(|| paths.pop())
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    let res = out.join("app.res");
    let status = Command::new(tool)
        .arg("/nologo")
        .arg(format!("/fo{}", res.display()))
        .arg(&rc)
        .status()
        .expect("Windows resource compiler is required");
    assert!(status.success(), "rc.exe failed");
    println!("cargo:rustc-link-arg={}", res.display());
}
