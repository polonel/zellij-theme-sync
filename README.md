# Zellij Theme Sync

A small Windows utility that applies Windows **application** light or dark appearance to every running Zellij session. It uses Zellij's own `theme_light` and `theme_dark` mappings; it never edits Zellij or Windows Terminal configuration.

The utility reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`, watches that key with `RegNotifyChangeKeyValue`, and discovers sessions with `zellij list-sessions --short --no-formatting`. Zellij 0.46.1 supports these flags. It treats the CLI's exit code 1 plus “No active zellij sessions found.” as an empty list. Earlier CLI versions can use the formatted list fallback. Exited or resurrectable sessions are never attached or restarted.

Project identity: repository `zellij-theme-sync`, executable `zellij-theme-sync.exe`, Rust, MIT, initial version 0.1.0. The application icon has a dark terminal half and a full-height light sun half within one continuous border. The tray icon uses a larger, simplified terminal and sun mark for readability at 16 pixels. Multi-size transparent Windows icons are in `assets/`; the dependency-free renderer in `src/icon_art.rs` regenerates the embedded application and tray resources on build.

## Build

Windows 11 x64, stable Rust, Cargo, and the Windows SDK resource compiler (`rc.exe`) are required. The application has no third-party runtime or Cargo dependencies. The resource compiler is discovered under `C:\Program Files (x86)\Windows Kits\10\bin` or via the `RC` environment variable.

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

The portable executable is `target\release\zellij-theme-sync.exe`. Run it normally to show a tray icon; it uses the Windows GUI subsystem and starts without a console. Zellij child processes use `CREATE_NO_WINDOW` and have a configurable timeout.
If a running copy locks the release executable during a rebuild, use `cargo build --release --target-dir target\update` and pass `-Source .\target\update\release\zellij-theme-sync.exe` to the PowerShell installer.

## Install and use

The graphical setup is defined in `installer/ZellijThemeSync.nsi`. Build it with NSIS 3:

```powershell
.\scripts\build-installer.ps1
```

The setup filename and Windows Apps version follow `Cargo.toml`. GitHub Actions builds the portable executable and setup on pushes and pull requests; both are downloadable from the run's **Artifacts** section. To publish a GitHub Release, update the Cargo package version, push the changes, then push a matching `v` tag (for example, `v0.1.0` for version `0.1.0`):

```powershell
git tag v0.1.0
git push origin v0.1.0
```

The tagged run checks that the tag matches `Cargo.toml`, builds and checks the application, and publishes a release with `ZellijThemeSyncSetup-<version>.exe` attached. Publishing uses the workflow's `GITHUB_TOKEN` with release permission; no personal token is needed.

The setup has a **Start with Windows** checkbox and a finish-page launch option. It installs under `%ProgramFiles%\ZellijThemeSync`, registers an on-demand highest-privilege task for the administrator account that runs Setup, adds Start Menu and Windows Apps uninstall entries, and removes the task and program files on uninstall. Settings and logs under `%LOCALAPPDATA%\ZellijThemeSync` are retained. The program files must stay in a protected location because the scheduled task launches the executable elevated. One UAC approval is required at installation; later launches use the task without another prompt. The task has no login trigger. This setup targets an administrator's own interactive account; approving UAC with another account would install for that account.
The NSIS compiler cannot start in this restricted development shell (Windows reports `Illegal System DLL Relocation`). It has compiled in a normal PowerShell session; rebuild after source changes and verify the resulting `dist\ZellijThemeSyncSetup-<version>.exe` before distributing it. Installer execution, task registration, startup, and uninstall still need a live check.

The PowerShell installer remains available for development and follows the same protected installation path:

```powershell
.\scripts\install.ps1 -Start -EnableStartup
```

Omit `-EnableStartup` if you do not want login startup. You can also toggle **Start with Windows** in the flyout later. For portable use, run the release executable directly; a normal process cannot control Zellij sessions started from administrator consoles.

Left-click the tray icon for the native dark flyout: Windows appearance, session count and status, startup and automatic sync toggles, Synchronize Now, View Logs, administrator status, and Exit. Right-click opens a native fallback menu with Exit and additional options. "Accepted" means Zellij exited successfully; visual appearance is not independently queried. When a session reports access denied, use **Restart as administrator** in the flyout. On an installed copy this uses the on-demand task; on a portable copy Windows displays UAC.
The flyout opens in the bottom-right of the monitor containing the clicked icon, above the taskbar, and requests that an open notification overflow panel close.
The flyout retains its last status snapshot while Zellij commands run, so session checks do not hold up painting or Exit.

For portable use, run the release executable directly. Its default launch is unelevated until you approve UAC from the flyout. If you move an installed executable, reinstall to update the task action and toggle **Start with Windows** off and on to update its stored path. To stop a hidden `--no-tray` instance, use `--exit` from the same privilege level.

Uninstall through Windows Apps for the graphical setup, or run `.\scripts\uninstall.ps1` after a PowerShell installation. Uninstall requests a graceful exit, removes the elevated launcher and startup entry, removes installed program files, and retains configuration and logs. Removing the elevated task may require UAC. Use the script's `-RemoveData` option to remove settings and logs too.

## Configuration

The application creates `%LOCALAPPDATA%\ZellijThemeSync\config.toml` on first launch. Restart after manually editing it. Tray changes to pause, notifications, and startup take effect immediately; pause and notification preferences are persisted. Startup registration is stored in the Windows current-user Run key. A path with backslashes should use TOML-style doubled backslashes.

| Setting | Default | Meaning |
| --- | --- | --- |
| `general.automatic_sync` | `true` | Run automatically; tray pause updates this value |
| `general.show_tray_icon` | `true` | Display a tray icon |
| `general.show_notifications` | `false` | Balloon notice on appearance changes |
| `zellij.executable_path` | `""` | Optional explicit `zellij.exe` path; empty searches PATH, LocalAppData and Cargo bin |
| `zellij.session_discovery_interval_seconds` | `5` | Discovery cadence, clamped to 1–3600 seconds |
| `zellij.command_timeout_seconds` | `5` | Timeout for each CLI call, clamped to 1–120 seconds |
| `synchronization.sync_on_startup` | `true` | Synchronize existing sessions on utility startup |
| `synchronization.sync_new_sessions` | `true` | Synchronize newly discovered sessions |
| `synchronization.retry_interval_seconds` | `10` | Initial failure retry delay, exponentially backed off |
| `logging.enabled` | `true` | Write local logs |
| `logging.max_file_size_mb` | `5` | Maximum size of current log before rotation |
| `logging.max_rotated_files` | `3` | Number of rotated logs |

Unknown settings are ignored; invalid values retain their defaults. Appearance readings other than 0 or 1 are left unsynchronized. Logs are stored in `%LOCALAPPDATA%\ZellijThemeSync\logs` and contain only utility and Zellij CLI status, never terminal contents. No telemetry or networking is used.

## Command line

`--help`, `--version`, `--status`, `--diagnostics`, `--sync-now`, `--enable-startup`, `--disable-startup`, `--no-tray`, and `--exit` are available. `--sync-now` signals an already running instance; otherwise it makes a one-shot discovery and synchronization. `--status` and `--diagnostics` discover sessions without applying themes.

A GUI-subsystem program may not be waited on by PowerShell's `&` operator, and console attachment differs between terminal hosts. The diagnostics commands also write `%LOCALAPPDATA%\ZellijThemeSync\diagnostics.txt`, which can be read reliably:

```powershell
Start-Process .\target\release\zellij-theme-sync.exe -ArgumentList '--diagnostics' -Wait -WindowStyle Hidden
Get-Content (Join-Path $env:LOCALAPPDATA 'ZellijThemeSync\diagnostics.txt')
```

## Validation and limits

Automated tests use a mock Zellij executable for session discovery, names with spaces, new/removal cases, pause, changes, failure, and retries. Live theme switching needs active Zellij sessions in the same Windows login context as the utility. After starting the app, switch Windows **Apps** appearance and verify the sessions respond; create a new Zellij session and verify it follows within five seconds. Check `%LOCALAPPDATA%\ZellijThemeSync\logs` for CLI failures. The utility targets native Windows Zellij. It does not inspect session rendering or map Zellij's theme names itself.

The Windows session API currently gives a session name but no stable generation identifier; a session recreated with the same name between discovery cycles can retain a cached accepted state. Rapid appearance changes eventually apply the latest observed appearance, though an in-flight CLI call may complete first. The registry watcher retries on notification failures and routine discovery rechecks the appearance. Windows requires an elevated utility to control administrator Zellij sessions. The scheduled-task setup and graphical installer have not been exercised in this restricted development shell and need a live installation check.
