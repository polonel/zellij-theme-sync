$ErrorActionPreference = 'Stop'
$originalPath = $env:PATH
$originalModulePath = $env:PSModulePath
$originalDirectory = (Get-Location).Path
try {
    . (Join-Path $PSScriptRoot '..\scripts\admin-sync.ps1') -LibraryOnly
    $names = @(Get-ActiveSessionNames @'
adamant-jellyfish [Created 1d ago] (EXITED - attach to resurrect)
glowing-echidna [Created 1m ago]
old [Created 2d ago] [EXITED]
older [Created 3d ago] (exited)
with spaces [Created 2s ago]
name [EXITED] [Created 2s ago]
'@)
    if (($names -join '|') -cne 'glowing-echidna|with spaces|name [EXITED]') {
        throw 'Active session filtering failed.'
    }
    if (@(Get-ActiveSessionNames 'old [Created 1d ago] (EXITED - attach to resurrect)').Count -ne 0 -or
        @(Get-ActiveSessionNames 'No active zellij sessions found.').Count -ne 0) {
        throw 'Expected no active sessions.'
    }
    try {
        Get-ActiveSessionNames 'unexpected output'
        throw 'Malformed session output was accepted.'
    } catch {
        if ($_.Exception.Message -ne 'Unexpected session list format.') { throw }
    }
    Write-Output 'Active and exited session filtering passed'
    $root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'ZellijThemeSync'
    Assert-ProtectedItem ([Environment]::GetFolderPath('ProgramFiles'))
    $rejected = 0
    foreach ($untrusted in @(
        (Join-Path $env:LOCALAPPDATA 'Zellij\zellij.exe'),
        (Join-Path $root '..\OtherApp\zellij.exe'),
        'zellij.exe'
    )) {
        try {
            [void](Assert-TrustedZellijPath -Path $untrusted -InstallRoot $root)
            throw "Untrusted path was accepted: $untrusted"
        } catch {
            if ($_.Exception.Message -like 'Untrusted path was accepted*') { throw }
            $rejected++
        }
    }
    if ($rejected -ne 3) { throw 'Expected all untrusted executable paths to fail before any launch.' }
    $untrustedFile = Join-Path $env:TEMP 'zts-untrusted-acl-test.txt'
    Set-Content -LiteralPath $untrustedFile -Value 'test'
    try {
        try {
            Assert-ProtectedItem $untrustedFile
            throw 'User-writable file ACL was accepted.'
        } catch {
            if ($_.Exception.Message -eq 'User-writable file ACL was accepted.') { throw }
            $rejected++
        }
    } finally { Remove-Item -LiteralPath $untrustedFile -Force }
    Write-Output "Trusted path and ACL rejection: $rejected cases passed"
} finally {
    $env:PATH = $originalPath
    $env:PSModulePath = $originalModulePath
    Set-Location -LiteralPath $originalDirectory
}
