param([switch]$Start,[switch]$EnableStartup,[string]$Source)
$ErrorActionPreference = 'Stop'
if (-not $Source) { $Source = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\release\zellij-theme-sync.exe' }
if (-not (Test-Path -LiteralPath $Source)) { throw 'Build the release executable first: cargo build --release' }
$Source = (Resolve-Path -LiteralPath $Source).Path
$dest = Join-Path $env:ProgramFiles 'ZellijThemeSync'
$exe = Join-Path $dest 'zellij-theme-sync.exe'

$helper = Join-Path $PSScriptRoot 'elevated-task.ps1'
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if ($isAdmin) {
    & $helper -Executable $exe -Source $Source
} else {
    $arguments = '-NoProfile -ExecutionPolicy Bypass -File "{0}" -Executable "{1}" -Source "{2}"' -f $helper,$exe,$Source
    $setup = Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList $arguments -Wait -PassThru -WindowStyle Hidden
    if ($setup.ExitCode -ne 0) { throw "Elevated task setup failed (exit $($setup.ExitCode))." }
}
if ($EnableStartup) { Start-Process -FilePath $exe -ArgumentList '--enable-startup' -Wait -WindowStyle Hidden }
if ($Start) { Start-Process -FilePath $exe -WindowStyle Hidden }
Write-Output "Installed: $exe"
