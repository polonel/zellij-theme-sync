# Changelog

## 0.1.2

- Exclude exited and resurrectable Zellij sessions from the active-session count and administrator theme sync, preventing stale session errors after a shutdown or crash.

## 0.1.1

- Show Administrator sessions handled by the helper as neutral in the flyout, tray icon, and context menu.
- Run the administrator session helper through a GUI launcher to stop PowerShell from flashing on each discovery cycle.
- Offer to start the unelevated tray from the installer's finish page.
- Keep the tray unelevated and replace the v0.1.0 elevated tray task with an on-demand administrator session helper.
- Require an explicitly provisioned, ACL-protected Zellij copy for privileged session commands; reject user-writable or redirected paths.
- Check the interactive desktop account during setup and limit task run access to that account.
- Preserve Start with Windows on upgrades and remove both current and legacy tasks on uninstall.
- Detect when the normal Zellij binary changes, warn in the tray, and let a reviewed Setup rerun refresh the protected copy.

## 0.1.0

- Initial Windows application appearance synchronization for active Zellij sessions.
- Native registry change watcher, tray menu, per-user startup, single instance, diagnostics, and portable build.
- Terminal and sun project icon, with matching light, dark, paused, and error tray variants.
- Readable small tray artwork, left-click status flyout, corrected Windows tray callback handling, and on-demand elevated launcher for administrator Zellij sessions.
- Keep the flyout and Exit menu responsive while session discovery or theme commands are running; queue pause changes on the synchronization worker.
- Explicitly use the standard arrow cursor over the flyout so Windows startup feedback does not linger until the tray menu opens.
- Anchor the flyout at the bottom right of the selected monitor's work area and request dismissal of an open tray overflow popup.
- Add graphical NSIS installer source with an optional Windows sign-in checkbox, Start Menu and Apps uninstall entries, and protected Program Files placement for the elevated executable.
