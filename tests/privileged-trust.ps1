$ErrorActionPreference = 'Stop'
$originalPath = $env:PATH
$originalModulePath = $env:PSModulePath
$originalDirectory = (Get-Location).Path
try {
    . (Join-Path $PSScriptRoot '..\scripts\admin-sync.ps1') -LibraryOnly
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
