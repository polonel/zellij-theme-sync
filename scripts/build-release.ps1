param()
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo fmt --check
    if ($LASTEXITCODE -ne 0) { throw 'Formatting failed' }
    cargo clippy --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Clippy failed' }
    cargo test
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed' }
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    Write-Output (Resolve-Path 'target\release\zellij-theme-sync.exe')
} finally { Pop-Location }
