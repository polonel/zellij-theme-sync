param([switch]$LibraryOnly)
$ErrorActionPreference = 'Stop'
$systemDir = [Environment]::SystemDirectory
$windowsDir = [IO.Directory]::GetParent($systemDir).FullName
$env:PSModulePath = Join-Path $systemDir 'WindowsPowerShell\v1.0\Modules'
$env:PATH = "$systemDir;$windowsDir"
Set-Location -LiteralPath $systemDir

# The scheduled task supplies no arguments. This file and Trusted\zellij.exe are
# installed with administrator-only write access; no user setting selects a binary.
function Assert-ProtectedItem([string]$candidate) {
    $allowed = @('S-1-5-18', 'S-1-5-32-544', 'S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464')
    $write = [int64]0x500D0156 # Write/create, delete, WRITE_DAC, WRITE_OWNER, generic write/all.
    $item = Get-Item -LiteralPath $candidate -Force
    if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw "Reparse point in privileged executable path: $candidate"
    }
    $acl = Get-Acl -LiteralPath $candidate
    $owner = (New-Object Security.Principal.NTAccount($acl.Owner)).Translate([Security.Principal.SecurityIdentifier]).Value
    if ($owner -notin $allowed) { throw "Untrusted owner on $candidate" }
    foreach ($rule in $acl.Access) {
        if ($rule.AccessControlType -ne 'Allow' -or (([int64]$rule.FileSystemRights -band $write) -eq 0)) { continue }
        try { $sid = $rule.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value }
        catch { throw "Unresolvable writer on $candidate" }
        if ($sid -eq 'S-1-3-0' -and $rule.PropagationFlags.ToString().Contains('InheritOnly')) {
            # Program Files gives a future file's creator rights only on that
            # future file; our installed subtree explicitly has admin owners.
            continue
        }
        if ($sid -notin $allowed) {
            throw "Ordinary-user write access on $candidate ($sid)"
        }
    }
}
function Assert-TrustedZellijPath {
    param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$InstallRoot)
    $root = [IO.Path]::GetFullPath($InstallRoot).TrimEnd('\')
    $expected = [IO.Path]::GetFullPath((Join-Path $root 'Trusted\zellij.exe'))
    $actual = [IO.Path]::GetFullPath($Path)
    if (-not [string]::Equals($actual, $expected, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'The privileged Zellij executable must be the provisioned Trusted\zellij.exe.'
    }
    $programFiles = [IO.Path]::GetFullPath([Environment]::GetFolderPath('ProgramFiles')).TrimEnd('\')
    if (-not $root.StartsWith($programFiles + '\', [StringComparison]::OrdinalIgnoreCase)) {
        throw 'The helper must reside beneath Program Files.'
    }
    foreach ($candidate in @($programFiles, $root, (Join-Path $root 'Trusted'), $expected, (Join-Path $root 'admin-sync.ps1'))) {
        Assert-ProtectedItem $candidate
    }
    return $expected
}

function Get-ActiveSessionNames([string]$Output) {
    if ($Output.Trim() -eq 'No active zellij sessions found.') { return }
    foreach ($line in $Output -split '\r?\n') {
        $line = $line.Trim()
        if (-not $line) { continue }
        if ($line -notmatch '^(.+) \[Created [^\]]*\](.*)$') { throw 'Unexpected session list format.' }
        $name = $Matches[1]
        $status = $Matches[2]
        if ($status -match '\[EXITED\]|\(exited\)|\(exited -') { continue }
        if ($name.Length -gt 256 -or $name -match '[\x00-\x1f]') { throw 'Invalid session name.' }
        $name
    }
}

if ($LibraryOnly) { return }
if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'The helper requires its elevated scheduled task.' }

$root = Split-Path -Parent $PSCommandPath
$trusted = Assert-TrustedZellijPath -Path (Join-Path $root 'Trusted\zellij.exe') -InstallRoot $root
# Validate the task's script as well as the executable before launching anything.
if (-not [string]::Equals([IO.Path]::GetFullPath($PSCommandPath), (Join-Path $root 'admin-sync.ps1'), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Unexpected helper path.'
}
$theme = (Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -Name AppsUseLightTheme).AppsUseLightTheme
if ($theme -notin @(0, 1)) { throw 'Unknown Windows application theme.' }
$action = if ($theme -eq 1) { 'set-light-theme' } else { 'set-dark-theme' }

function Quote-ProcessArgument([string]$Text) {
    $result = '"'; $slashes = 0
    foreach ($ch in $Text.ToCharArray()) {
        if ($ch -eq '\') { $slashes++; continue }
        if ($ch -eq '"') { $result += ('\' * ($slashes * 2 + 1)) + '"'; $slashes = 0; continue }
        $result += ('\' * $slashes) + $ch; $slashes = 0
    }
    return $result + ('\' * ($slashes * 2)) + '"'
}
function Invoke-TrustedZellij([string]$Arguments) {
    # Recheck before every command, including session enumeration.
    $path = Assert-TrustedZellijPath -Path $trusted -InstallRoot $root
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $path
    $start.Arguments = $Arguments
    $start.WorkingDirectory = Join-Path $root 'Trusted'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $start.EnvironmentVariables['PATH'] = "$systemDir;$windowsDir"
    $start.EnvironmentVariables['SystemRoot'] = $windowsDir
    $start.EnvironmentVariables['WINDIR'] = $windowsDir
    $p = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $p.StandardOutput.ReadToEndAsync()
        $stderr = $p.StandardError.ReadToEndAsync()
        if (-not $p.WaitForExit(5000)) { $p.Kill(); throw 'Trusted Zellij command timed out.' }
        return [pscustomobject]@{ Code = $p.ExitCode; Out = $stdout.Result; Err = $stderr.Result }
    } finally { $p.Dispose() }
}

# Preserve the status suffix so exited/resurrectable sessions are excluded.
$list = Invoke-TrustedZellij 'list-sessions --no-formatting'
if ($list.Code -ne 0 -and $list.Out.Trim() -ne 'No active zellij sessions found.' -and
    $list.Err.Trim() -ne 'No active zellij sessions found.') { throw "Session enumeration failed: $($list.Err)" }
if ($list.Out.Trim() -eq 'No active zellij sessions found.' -or
    $list.Err.Trim() -eq 'No active zellij sessions found.') { return }
foreach ($name in @(Get-ActiveSessionNames $list.Out)) {
    $result = Invoke-TrustedZellij ('--session ' + (Quote-ProcessArgument $name) + ' action ' + $action)
    if ($result.Code -ne 0) { [Console]::Error.WriteLine("Session $name failed: $($result.Err)") }
}
