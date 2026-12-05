param([switch]$RemoveData)
$ErrorActionPreference = 'Stop'
$dest = Join-Path $env:ProgramFiles 'ZellijThemeSync'
$exe = Join-Path $dest 'zellij-theme-sync.exe'
if (Test-Path -LiteralPath $exe) {
    Start-Process -FilePath $exe -ArgumentList '--disable-startup' -Wait -WindowStyle Hidden
}
$task = Get-ScheduledTask -TaskName 'ZellijThemeSyncElevated' -ErrorAction SilentlyContinue
if ($task) {
    $helper = Join-Path $PSScriptRoot 'elevated-task.ps1'
    $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    if ($isAdmin) {
        & $helper -Executable $exe -Uninstall
    } else {
        $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -Executable "{1}" -Uninstall' -f $helper,$exe
        $cleanup = Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList $arguments -Wait -PassThru -WindowStyle Hidden
        if ($cleanup.ExitCode -ne 0) { throw "Elevated cleanup failed (exit $($cleanup.ExitCode))." }
    }
} elseif (Test-Path -LiteralPath $exe) {
    Start-Process -FilePath $exe -ArgumentList '--exit' -Wait -WindowStyle Hidden
    for ($i = 0; $i -lt 50; $i++) {
        $running = Get-CimInstance Win32_Process -Filter "Name='zellij-theme-sync.exe'" | Where-Object { $_.ExecutablePath -eq $exe }
        if (-not $running) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($running) { throw 'The utility is still running. Exit it from the flyout and retry.' }
    Remove-Item -LiteralPath $dest -Recurse -Force
}
if ($RemoveData) { Remove-Item -LiteralPath (Join-Path $env:LOCALAPPDATA 'ZellijThemeSync') -Recurse -Force -ErrorAction SilentlyContinue }
Write-Output 'Uninstalled.'
