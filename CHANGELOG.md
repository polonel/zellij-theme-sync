# Changelog

## 0.1.0

- Initial Windows application appearance synchronization for active Zellij sessions.
- Native registry change watcher, tray menu, per-user startup, single instance, diagnostics, and portable build.
- Terminal and sun project icon, with matching light, dark, paused, and error tray variants.
- Readable small tray artwork, left-click status flyout, corrected Windows tray callback handling, and on-demand elevated launcher for administrator Zellij sessions.
- Keep the flyout and Exit menu responsive while session discovery or theme commands are running; queue pause changes on the synchronization worker.
- Explicitly use the standard arrow cursor over the flyout so Windows startup feedback does not linger until the tray menu opens.
- Anchor the flyout at the bottom right of the selected monitor's work area and request dismissal of an open tray overflow popup.
- Add graphical NSIS installer source with an optional Windows sign-in checkbox, Start Menu and Apps uninstall entries, and protected Program Files placement for the elevated executable.
