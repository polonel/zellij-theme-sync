param(
    [Parameter(Mandatory)][string]$Executable,
    [string]$Source,
    [switch]$Uninstall,
    [switch]$KeepFiles
)
$ErrorActionPreference = 'Stop'
$taskName = 'ZellijThemeSyncElevated'
$folder = Split-Path -Parent $Executable
$task = Get-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue

if (Test-Path -LiteralPath $Executable) {
    Start-Process -FilePath $Executable -ArgumentList '--exit' -Wait -WindowStyle Hidden
    for ($i = 0; $i -lt 100; $i++) {
        $running = Get-CimInstance Win32_Process -Filter "Name='zellij-theme-sync.exe'" |
            Where-Object { $_.ExecutablePath -eq $Executable }
        if (-not $running) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($running) { throw 'The utility did not exit cleanly. Use its flyout Exit action and retry.' }
}

if ($Uninstall) {
    if ($task) { Unregister-ScheduledTask -TaskName $taskName -Confirm:$false }
    if (-not $KeepFiles -and (Test-Path -LiteralPath $folder)) { Remove-Item -LiteralPath $folder -Recurse -Force }
    return
}

if (-not $Source -or -not (Test-Path -LiteralPath $Source)) { throw 'Release executable not found.' }
$expected = Join-Path $env:ProgramFiles 'ZellijThemeSync'
if (-not [string]::Equals([IO.Path]::GetFullPath($folder).TrimEnd('\'), [IO.Path]::GetFullPath($expected).TrimEnd('\'), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'The elevated executable must be installed under Program Files\ZellijThemeSync.'
}
New-Item -ItemType Directory -Path $folder -Force | Out-Null
Copy-Item -LiteralPath $Source -Destination $Executable -Force

$identity = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
$action = New-ScheduledTaskAction -Execute $Executable -Argument '--replace-elevated'
$principal = New-ScheduledTaskPrincipal -UserId $identity -LogonType Interactive -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit (New-TimeSpan -Seconds 0) -MultipleInstances IgnoreNew -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
$definition = New-ScheduledTask -Action $action -Principal $principal -Settings $settings -Description 'On-demand elevated Zellij Theme Sync. Login startup remains optional.'
Register-ScheduledTask -TaskName $taskName -InputObject $definition -Force | Out-Null
