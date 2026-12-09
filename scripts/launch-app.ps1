$ErrorActionPreference = 'Stop'

$root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'ZellijThemeSync'
$app = Join-Path $root 'zellij-theme-sync.exe'
if (-not (Test-Path -LiteralPath $app -PathType Leaf)) {
    throw 'Zellij Theme Sync is not installed.'
}

# Setup is elevated, so a direct Start-Process would give the tray an elevated
# token. Use the desktop folder's Explorer automation object instead.
$session = (Get-Process -Id $PID).SessionId
$shells = @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe' AND SessionId=$session")
if ($shells.Count -ne 1) { throw 'The interactive desktop shell is unavailable.' }
$shellSid = (Invoke-CimMethod -InputObject $shells[0] -MethodName GetOwnerSid).Sid
$currentSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
if (-not $shellSid -or $shellSid -ne $currentSid) {
    throw 'The desktop shell belongs to a different Windows account.'
}

$shell = New-Object -ComObject Shell.Application
$hwnd = 0
$desktop = $shell.Windows().FindWindowSW(0, 0, 8, [ref]$hwnd, 1)
if (-not $desktop -or -not $desktop.Document -or -not $desktop.Document.Application) {
    throw 'Could not reach the interactive Explorer desktop.'
}
$desktop.Document.Application.ShellExecute($app, '', $root, 'open', 1)
