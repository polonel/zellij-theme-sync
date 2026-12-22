# Zellij Theme Sync

A small Windows utility that applies Windows **application** light or dark appearance to every running Zellij session. It uses Zellij's own `theme_light` and `theme_dark` mappings; it never edits Zellij or Windows Terminal configuration.

The utility reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`, watches that key with `RegNotifyChangeKeyValue`, and discovers sessions with `zellij list-sessions --no-formatting`. Zellij 0.46.1 supports this flag. It treats the CLI's exit code 1 plus "No active zellij sessions found." as an empty list. Both the tray and administrator helper retain the session status metadata to exclude exited or resurrectable sessions, including those saved after a crash or reboot. The utility never attaches, restarts, or deletes those sessions.

Project identity: repository `zellij-theme-sync`, executable `zellij-theme-sync.exe`, Rust, MIT. The initial release was 0.1.0. The application icon has a dark terminal half and a full-height light sun half within one continuous border. The tray icon uses a larger, simplified terminal and sun mark for readability at 16 pixels. Multi-size transparent Windows icons are in `assets/`; the dependency-free renderer in `src/icon_art.rs` regenerates the embedded application and tray resources on build.

## Build

Windows 11 x64, stable Rust, Cargo, and the Windows SDK resource compiler (`rc.exe`) are required. The application has no third-party runtime or Cargo dependencies. The resource compiler is discovered under `C:\Program Files (x86)\Windows Kits\10\bin` or via the `RC` environment variable.

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

The portable executable is `target\release\zellij-theme-sync.exe`. Run it normally to show a tray icon; it uses the Windows GUI subsystem and starts without a console. Zellij child processes use `CREATE_NO_WINDOW` and have a configurable timeout.
If a running copy locks the release executable during a rebuild, use `cargo build --release --target-dir target\update` and use the graphical Setup to install an update.

## Install and use

The administrator session task runs through a protected GUI launcher, which starts its PowerShell child without a console window. It checks Administrator Zellij sessions on each discovery cycle, including newly started sessions. The tray stays under the normal user token.

The graphical setup is defined in `installer/ZellijThemeSync.nsi`. Build it with NSIS 3:

```powershell
.\scripts\build-installer.ps1
```

The setup filename and Windows Apps version follow `Cargo.toml`. GitHub Actions checks formatting, lint, tests, the portable build, and the installer build on pushes to `main`, pull requests targeting `main`, and manual runs. These runs do not upload build artifacts. After validation, push a new `v*` tag that matches the Cargo package version to create a release:

```powershell
git tag vX.Y.Z
git push origin vX.Y.Z
```

The tagged run checks that the tag matches `Cargo.toml`, builds and checks the application, uploads the installer for the release job, and publishes a release with only `ZellijThemeSyncSetup-<version>.exe` attached. Publishing uses the workflow's `GITHUB_TOKEN` with release permission; no personal token is needed.

Setup detects Zellij in common locations, shows the file it found, and copies it to `%ProgramFiles%\ZellijThemeSync\Trusted\zellij.exe` when you click **Install**. If Zellij is elsewhere, click **Browse**; `(Get-Command zellij).Source` in PowerShell shows its location. On upgrades, Setup detects and refreshes a common user-local installation; if it cannot find one, it keeps the protected copy unless you browse to a replacement. Setup locks the helper, its copy and parent directories against ordinary-user writes, and registers an on-demand highest-privilege task for the **same account as the interactive Windows desktop**. A Zellij copy in `%LOCALAPPDATA%` can be an installation source, but is never run elevated in place. On the finish page, **Start Zellij Theme Sync now** is selected by default; uncheck it to start the tray later from the Start Menu. The installer launches the tray through the normal desktop shell so it remains unelevated. Silent installs do not launch the tray. The helper runs only a fixed list-sessions command and light/dark actions with a protected working directory and system-only PATH. It reads the current Windows Apps theme when requested by the tray. Setup refuses UAC approval with alternate credentials instead of binding the task to another account. One UAC approval during setup is expected; normal launches and theme changes use the on-demand task without another prompt.

If your normal Zellij executable changes later, the protected copy does **not** update automatically. The unelevated tray compares the two files once a minute and shows **Zellij updated - rerun Setup** when they differ. Rerun the current installer and review the displayed Zellij source to refresh the protected copy. This repair needs one UAC approval for that update; sign-in and theme changes do not. A silent repair must pass `/ZELLIJ="C:\path\to\zellij.exe"` to refresh it; otherwise it keeps the protected copy. The comparison is an update notice, not a trust check; the privileged helper still validates its own executable path and permissions before each command.

The **Start with Windows** checkbox is optional and an upgrade retains its existing state, including `/S` upgrades. For a silent fresh install or a v0.1.0 upgrade without a trusted copy, specify `/ZELLIJ="C:\path\to\zellij.exe"` to provision the copy. Existing protected copies are retained unless you select another source. To repair or replace the provisioned copy later, run the installed `setup-admin-sync.ps1 -Install -ZellijSource "C:\path\to\zellij.exe"` from an administrator PowerShell session signed in as the same desktop user.

The NSIS compiler cannot start in this restricted development shell (Windows reports `Illegal System DLL Relocation`). Rebuild in a normal PowerShell session and test the resulting installer in a disposable VM before distributing it. Fresh installation, upgrade, sign-in and uninstall have not been verified here.

Left-click the tray icon for the native dark flyout: Windows appearance, normal-session count and status, startup and automatic sync toggles, Synchronize Now, View Logs, helper availability, and Exit. Right-click opens a native fallback menu. "Accepted" means Zellij exited successfully; visual appearance is not independently queried. The helper synchronizes administrator sessions separately; the tray does not currently display their individual statuses.
The flyout opens in the bottom-right of the monitor containing the clicked icon, above the taskbar, and requests that an open notification overflow panel close.
The flyout retains its last status snapshot while Zellij commands run, so session checks do not hold up painting or Exit.

For portable use, run the release executable directly and unelevated. Administrator sessions require the protected helper installed by Setup; the portable executable will not elevate itself or silently use your user-local Zellij copy for them. To stop a hidden `--no-tray` instance, use `--exit` from the same account.

Uninstall through Windows Apps. The uninstaller stops the tray, removes the helper and legacy task, startup entry, and protected program files. Configuration and logs under `%LOCALAPPDATA%\ZellijThemeSync` remain.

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

A session that the normal tray cannot access is labeled **Via admin helper** when the administrator helper is available. This indicates the handoff path, not a direct reading of the Administrator pane's appearance. A missing helper or unrelated session error still raises an alert.

Automated tests use a mock Zellij executable for session discovery, names with spaces, new/removal cases, pause, changes, failure, and retries. Live theme switching needs active Zellij sessions in the same Windows login context as the utility. After starting the app, switch Windows **Apps** appearance and verify the sessions respond; create a new Zellij session and verify it follows within five seconds. Check `%LOCALAPPDATA%\ZellijThemeSync\logs` for CLI failures. The utility targets native Windows Zellij. It does not inspect session rendering or map Zellij's theme names itself.

The Windows session API currently gives a session name but no stable generation identifier; a session recreated with the same name between discovery cycles can retain a cached accepted state. Rapid appearance changes eventually apply the latest observed appearance, though an in-flight CLI call may complete first. The registry watcher retries on notification failures and routine discovery rechecks the appearance. Administrator sessions require the protected scheduled helper. Its installer, task registration, startup and uninstall still require disposable-VM verification with both normal and Administrator Zellij sessions before the installer can be called ready.

### Disposable VM acceptance check (not yet run)

Use a Windows account that is a member of Administrators with UAC enabled. Install a trusted copy by selecting `zellij.exe` in Setup; verify `ZellijThemeSyncAdminSync` runs only when that same account triggers it and that the tray's process has a filtered token. In two consoles under that account, start a normal Zellij session and an Administrator Zellij session. Change Windows **Apps** appearance light → dark → light while both stay open; inspect both existing panes after each change and confirm there is no additional UAC prompt. Start a new session of each kind, then repeat. Check the helper task's Last Run Result and the application log when a pane does not update.

Take VM snapshots before each installation case: a fresh install, a v0.1.0 upgrade with Start with Windows enabled, and a v0.1.0 upgrade with it disabled. Repeat both upgrade cases with `/S /ZELLIJ="C:\path\to\zellij.exe"`, checking the HKCU Run entry stays in its original state. Sign out and back in to confirm the tray starts only when selected, remains unelevated, and synchronizes both session types without UAC. For an alternate-credential UAC test, install while signed in as a non-administrator account and verify that Setup fails rather than registering a task for the approving account. Finally uninstall and confirm both `ZellijThemeSyncElevated` and `ZellijThemeSyncAdminSync`, the HKCU Run entry, and installed helper files are gone.
