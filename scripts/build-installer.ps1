param([string]$Compiler = 'C:\Program Files (x86)\NSIS\Bin\makensis.exe')
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    cargo build --release --target-dir target\installer-build
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    if (-not (Test-Path -LiteralPath $Compiler)) { throw "NSIS compiler not found: $Compiler" }
    $metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read Cargo package version.' }
    $appVersion = ($metadata.packages | Where-Object { $_.name -eq 'zellij-theme-sync' } | Select-Object -First 1).version
    if (-not $appVersion) { throw 'Zellij Theme Sync package version not found.' }
    $appIcon = Get-ChildItem 'target\installer-build\release\build' -Directory -Filter 'zellij-theme-sync-*' |
        ForEach-Object { Get-Item -LiteralPath (Join-Path $_.FullName 'out\app.ico') -ErrorAction SilentlyContinue } |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    if (-not $appIcon) { throw 'Generated app icon not found after release build.' }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    & $Compiler '/WX' '/DAPP_EXE=target\installer-build\release\zellij-theme-sync.exe' "/DAPP_ICON=$($appIcon.FullName)" "/DAPP_VERSION=$appVersion" 'installer\ZellijThemeSync.nsi'
    if ($LASTEXITCODE -ne 0) { throw "NSIS compile failed (exit $LASTEXITCODE)." }
    Get-Item "dist\ZellijThemeSyncSetup-$appVersion.exe"
} finally {
    Pop-Location
}
