param([string]$Compiler = 'C:\Program Files (x86)\NSIS\Bin\makensis.exe')
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent $PSScriptRoot
Push-Location $project
try {
    $metadata = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read Cargo package version.' }
    $package = $metadata.packages | Where-Object { $_.name -eq 'zellij-theme-sync' } | Select-Object -First 1
    $appVersion = $package.version
    if (-not $appVersion) { throw 'Zellij Theme Sync package version not found.' }
    $buildOutput = @(cargo build --release --target-dir target\installer-build --message-format=json)
    $buildExitCode = $LASTEXITCODE
    $buildMessages = $buildOutput | ForEach-Object { $_ | ConvertFrom-Json }
    $buildMessages | Where-Object { $_.reason -eq 'compiler-message' -and $_.message.rendered } |
        ForEach-Object { Write-Host $_.message.rendered }
    if ($buildExitCode -ne 0) { throw 'Release build failed.' }
    if (-not (Test-Path -LiteralPath $Compiler)) { throw "NSIS compiler not found: $Compiler" }
    $appBuild = $buildMessages | Where-Object { $_.reason -eq 'build-script-executed' -and $_.package_id -eq $package.id } | Select-Object -Last 1
    $iconPath = if ($appBuild) { Join-Path $appBuild.out_dir 'app.ico' } else { $null }
    if (-not $iconPath -or -not (Test-Path -LiteralPath $iconPath)) {
        $iconPath = (Resolve-Path -LiteralPath 'assets\app.ico').Path
        Write-Warning 'Cargo did not report its generated icon; using the checked-in app icon.'
    }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    # nsExec has a 1024-character command buffer. Compress the fixed bootstrap
    # before embedding it so the complete PowerShell invocation fits.
    $bootstrapBytes = [Text.Encoding]::UTF8.GetBytes((Get-Content -LiteralPath 'scripts\bootstrap-admin-sync.ps1' -Raw))
    $stream = New-Object IO.MemoryStream
    $gzip = New-Object IO.Compression.GZipStream($stream, [IO.Compression.CompressionMode]::Compress)
    try { $gzip.Write($bootstrapBytes, 0, $bootstrapBytes.Length) }
    finally { $gzip.Dispose() }
    $bootstrap = [Convert]::ToBase64String($stream.ToArray())
    $stream.Dispose()
    # Reserve room for the PowerShell path and the decompression expression.
    if ($bootstrap.Length -gt 650) { throw 'Protected-root bootstrap exceeds the NSIS command length budget.' }
    # Both binaries are built by Cargo; the scheduled task runs the GUI launcher.
    & $Compiler '/WX' "/DBOOTSTRAP=$bootstrap" '/DAPP_EXE=target\installer-build\release\zellij-theme-sync.exe' '/DLAUNCHER_EXE=target\installer-build\release\admin-launch.exe' "/DAPP_ICON=$iconPath" "/DAPP_VERSION=$appVersion" 'installer\ZellijThemeSync.nsi'
    if ($LASTEXITCODE -ne 0) { throw "NSIS compile failed (exit $LASTEXITCODE)." }
    Get-Item "dist\ZellijThemeSyncSetup-$appVersion.exe"
} finally {
    Pop-Location
}
