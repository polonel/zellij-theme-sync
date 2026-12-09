$ErrorActionPreference = 'Stop'
$root = Join-Path $env:ProgramW6432 'ZellijThemeSync'
if (Test-Path -LiteralPath $root) {
    $item = Get-Item -LiteralPath $root -Force
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'The installation directory is redirected or is not a directory.'
    }
} else {
    [void](New-Item -ItemType Directory -Path $root)
}
$acl = Get-Acl -LiteralPath $root
$acl.SetSecurityDescriptorSddlForm('O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;BU)')
Set-Acl -LiteralPath $root -AclObject $acl
