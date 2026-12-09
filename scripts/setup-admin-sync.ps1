param(
    [switch]$Prepare,
    [switch]$Install,
    [switch]$Uninstall,
    [string]$ZellijSource
)
$ErrorActionPreference = 'Stop'
$systemDir = [Environment]::SystemDirectory
$env:PSModulePath = Join-Path $systemDir 'WindowsPowerShell\v1.0\Modules'
$env:PATH = "$systemDir;$([IO.Directory]::GetParent($systemDir).FullName)"
Set-Location -LiteralPath $systemDir
$taskName = 'ZellijThemeSyncAdminSync'
$legacyTask = 'ZellijThemeSyncElevated'
$root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'ZellijThemeSync'
$app = Join-Path $root 'zellij-theme-sync.exe'
$helper = Join-Path $root 'admin-sync.ps1'
$launcher = Join-Path $root 'admin-launch.exe'
$trustedDir = Join-Path $root 'Trusted'
$trustedExe = Join-Path $trustedDir 'zellij.exe'

if (-not ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)) { throw 'Administrator approval is required for setup.' }

# UAC over-the-shoulder elevation changes account. Refuse to install a task
# for that other account instead of silently binding it to the wrong profile.
$session = (Get-Process -Id $PID).SessionId
$shells = @(Get-CimInstance Win32_Process -Filter "Name='explorer.exe' AND SessionId=$session")
if ($shells.Count -ne 1) { throw 'An unambiguous interactive Windows shell was not found in this session.' }
$shellProcess = $shells[0]
$shellSid = (Invoke-CimMethod -InputObject $shellProcess -MethodName GetOwnerSid).Sid
$currentSid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
if (-not $shellSid -or $shellSid -ne $currentSid) {
    throw "Setup is running as a different account from the Windows desktop. Sign in as an administrator ($shellSid) and retry."
}

function Protect-Item([string]$Path, [bool]$IsDirectory) {
    $admins = New-Object Security.Principal.SecurityIdentifier('S-1-5-32-544')
    $system = New-Object Security.Principal.SecurityIdentifier('S-1-5-18')
    $users = New-Object Security.Principal.SecurityIdentifier('S-1-5-32-545')
    $acl = if ($IsDirectory) { New-Object Security.AccessControl.DirectorySecurity } else { New-Object Security.AccessControl.FileSecurity }
    $acl.SetOwner($admins)
    $acl.SetAccessRuleProtection($true, $false)
    $inherit = if ($IsDirectory) { [Security.AccessControl.InheritanceFlags]::ContainerInherit -bor [Security.AccessControl.InheritanceFlags]::ObjectInherit } else { [Security.AccessControl.InheritanceFlags]::None }
    foreach ($identity in @($admins, $system)) {
        $rule = New-Object Security.AccessControl.FileSystemAccessRule($identity, [Security.AccessControl.FileSystemRights]::FullControl, $inherit, [Security.AccessControl.PropagationFlags]::None, [Security.AccessControl.AccessControlType]::Allow)
        $acl.AddAccessRule($rule)
    }
    $read = New-Object Security.AccessControl.FileSystemAccessRule($users, [Security.AccessControl.FileSystemRights]::ReadAndExecute, $inherit, [Security.AccessControl.PropagationFlags]::None, [Security.AccessControl.AccessControlType]::Allow)
    $acl.AddAccessRule($read)
    Set-Acl -LiteralPath $Path -AclObject $acl
}
function Stop-Legacy {
    foreach ($name in @($legacyTask, $taskName)) {
        $task = Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue
        if ($task) {
            Stop-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue
            Unregister-ScheduledTask -TaskName $name -Confirm:$false
        }
    }
    # Do not execute the old app under the setup token: v0.1.0 reads a
    # user-writable configuration and may have been replaced on disk.
    $running = Get-CimInstance Win32_Process -Filter "Name='zellij-theme-sync.exe'" |
        Where-Object { [string]::Equals($_.ExecutablePath, $app, [StringComparison]::OrdinalIgnoreCase) }
    $running | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction Stop }
    for ($attempt = 0; $attempt -lt 100; $attempt++) {
        $running = Get-CimInstance Win32_Process -Filter "Name='zellij-theme-sync.exe'" |
            Where-Object { [string]::Equals($_.ExecutablePath, $app, [StringComparison]::OrdinalIgnoreCase) }
        if (-not $running) { break }
        Start-Sleep -Milliseconds 100
    }
    if ($running) { throw 'The previous application did not stop.' }
}

if ($Prepare) { Stop-Legacy; return }
if ($Uninstall) { Stop-Legacy; return }
if (-not $Install) { throw 'Specify -Prepare, -Install, or -Uninstall.' }

if (-not (Test-Path -LiteralPath $helper)) { throw 'The protected admin helper is missing.' }
if (-not (Test-Path -LiteralPath $launcher)) { throw 'The protected admin launcher is missing.' }
if (-not (Test-Path -LiteralPath $trustedExe) -and -not $ZellijSource) {
    throw 'Select zellij.exe in Setup or provision a trusted copy with the administrator repair script.'
}
foreach ($path in @($root, $trustedDir)) {
    if (Test-Path -LiteralPath $path) {
        if (((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "Refusing reparse point: $path" }
    } else { New-Item -ItemType Directory -Path $path | Out-Null }
    Protect-Item $path $true
}
if (Test-Path -LiteralPath $trustedExe) {
    if (((Get-Item -LiteralPath $trustedExe -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'Refusing a redirected trusted Zellij executable.'
    }
}
if ($ZellijSource) {
    if (-not [string]::Equals([IO.Path]::GetFullPath($ZellijSource), [IO.Path]::GetFullPath($trustedExe), [StringComparison]::OrdinalIgnoreCase)) {
        if (-not (Test-Path -LiteralPath $ZellijSource -PathType Leaf)) { throw 'Selected Zellij executable was not found.' }
        if (((Get-Item -LiteralPath $ZellijSource -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw 'Refusing a redirected Zellij source.' }
        if (Test-Path -LiteralPath $trustedExe) { Remove-Item -LiteralPath $trustedExe -Force }
        Copy-Item -LiteralPath $ZellijSource -Destination $trustedExe -Force
    }
}
foreach ($file in @(Get-ChildItem -LiteralPath $root -File -Force) + @(Get-ChildItem -LiteralPath $trustedDir -File -Force)) {
    if (($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw "Refusing redirected file: $($file.FullName)" }
    Protect-Item $file.FullName $false
}
# Validate the exact runtime trust boundary before registering any elevated task.
. $helper -LibraryOnly
[void](Assert-TrustedZellijPath -Path $trustedExe -InstallRoot $root)
Assert-ProtectedItem $launcher
$action = New-ScheduledTaskAction -Execute $launcher -WorkingDirectory $trustedDir
$identity = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$principal = New-ScheduledTaskPrincipal -UserId $identity -LogonType Interactive -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit (New-TimeSpan -Minutes 1) -MultipleInstances IgnoreNew -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
$task = New-ScheduledTask -Action $action -Principal $principal -Settings $settings -Description 'On-demand theme sync for administrator Zellij sessions only.'
Register-ScheduledTask -TaskName $taskName -InputObject $task -Force | Out-Null
try {
    $service = New-Object -ComObject 'Schedule.Service'
    $service.Connect()
    $registered = $service.GetFolder('\').GetTask($taskName)
    # SYSTEM and Administrators manage the task; only this desktop user's
    # filtered token can query/run it. No other interactive user is granted IPC.
    # Task Scheduler otherwise appends a second principal ACE, so the exact
    # three-entry DACL below fails verification on a normal installation.
    # The desktop principal already has explicit read/execute access here.
    $registered.SetSecurityDescriptor("O:BAG:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FRFX;;;$currentSid)", 0x10)
    $verified = New-Object Security.AccessControl.RawSecurityDescriptor($registered.GetSecurityDescriptor(7))
    if ($verified.Owner.Value -ne 'S-1-5-32-544') { throw 'Scheduled task owner is not Administrators.' }
    if (-not (($verified.ControlFlags -band [Security.AccessControl.ControlFlags]::DiscretionaryAclProtected) -and
        $verified.DiscretionaryAcl.Count -eq 3)) {
        throw "Scheduled task permissions were not protected (flags: $($verified.ControlFlags); entries: $($verified.DiscretionaryAcl.Count))."
    }
    $expected = @{ 'S-1-5-18' = 0x1F01FF; 'S-1-5-32-544' = 0x1F01FF; $currentSid = 0x1200A9 }
    foreach ($ace in $verified.DiscretionaryAcl) {
        $sid = $ace.SecurityIdentifier.Value
        if (-not $expected.ContainsKey($sid) -or $ace.AceType -ne [Security.AccessControl.AceType]::AccessAllowed -or
            $ace.AccessMask -ne $expected[$sid]) { throw "Unexpected scheduled task permission for $sid." }
        $expected.Remove($sid)
    }
    if ($expected.Count -ne 0) { throw 'The desktop account cannot run the administrator helper.' }
} catch {
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
    throw
}
