Unicode True
!cd ".."
!ifndef APP_ICON
  !define APP_ICON "assets\app.ico"
!endif
!define MUI_ICON "${APP_ICON}"
!define MUI_UNICON "${APP_ICON}"
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "nsDialogs.nsh"
!include "FileFunc.nsh"

!ifndef APP_EXE
  !define APP_EXE "target\release\zellij-theme-sync.exe"
!endif
!ifndef LAUNCHER_EXE
  !define LAUNCHER_EXE "target\release\admin-launch.exe"
!endif
!ifndef APP_VERSION
  !define APP_VERSION "0.1.1"
!endif
!ifndef BOOTSTRAP
  !error "Build with scripts\build-installer.ps1 so the protected-root bootstrap is embedded."
!endif

Name "Zellij Theme Sync"
OutFile "dist\ZellijThemeSyncSetup-${APP_VERSION}.exe"
InstallDir "$PROGRAMFILES64\ZellijThemeSync"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Start Zellij Theme Sync now"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchApp

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
Page custom ZellijSourcePage ZellijSourceLeave
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Var ZellijSource
Var SourcePathLabel
Var PreviousInstall
Var SourceLabel

Function LaunchApp
  ; The installer is elevated, but the tray must run under the desktop shell's
  ; normal token. Never launch it directly from this process.
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Sta -ExecutionPolicy Bypass -File "$INSTDIR\launch-app.ps1"'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONEXCLAMATION "Zellij Theme Sync was installed, but could not be started (exit $0). Launch it from the Start Menu."
  ${EndIf}
FunctionEnd

Function ZellijSourcePage
  !insertmacro MUI_HEADER_TEXT "Zellij location" "Choose the Zellij program for Administrator session sync."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 37u "Setup needs your Zellij program (zellij.exe) to sync Administrator sessions. It copies the file into a protected folder; your original stays where it is."
  Pop $0
  ${NSD_CreateLabel} 0 42u 100% 26u "$SourceLabel"
  Pop $0
  ${If} $ZellijSource == ""
    IfFileExists "$INSTDIR\Trusted\zellij.exe" 0 +2
      StrCpy $ZellijSource "$INSTDIR\Trusted\zellij.exe"
  ${EndIf}
  ${If} $ZellijSource == ""
    ${NSD_CreateLabel} 0 74u 77% 36u "No Zellij file selected yet."
  ${Else}
    ${NSD_CreateLabel} 0 74u 77% 36u "Selected: $ZellijSource"
  ${EndIf}
  Pop $SourcePathLabel
  ${NSD_CreateButton} 80% 77u 20% 16u "Browse..."
  Pop $0
  ${NSD_OnClick} $0 BrowseZellij
  ${NSD_CreateLabel} 0 112u 100% 39u "If Zellij is elsewhere, choose Browse. You can run (Get-Command zellij).Source in PowerShell to find it. Setup never runs the original as Administrator."
  Pop $0
  nsDialogs::Show
FunctionEnd

Function BrowseZellij
  StrCpy $1 $ZellijSource
  ${If} $1 == ""
    ReadEnvStr $2 LOCALAPPDATA
    ${If} $2 != ""
      StrCpy $1 "$2\Zellij\zellij.exe"
    ${EndIf}
  ${EndIf}
  nsDialogs::SelectFileDialog open "$1" "Zellij program|zellij.exe|Applications|*.exe"
  Pop $0
  ${If} $0 != ""
    StrCpy $ZellijSource $0
    ${NSD_SetText} $SourcePathLabel "Selected: $ZellijSource"
  ${EndIf}
FunctionEnd

Function ZellijSourceLeave
  ${If} $ZellijSource == ""
    IfFileExists "$INSTDIR\Trusted\zellij.exe" done
    MessageBox MB_ICONSTOP "Choose zellij.exe with Browse, or run (Get-Command zellij).Source in PowerShell to find it."
    Abort
  ${EndIf}
  IfFileExists "$ZellijSource" +3
  MessageBox MB_ICONSTOP "The selected zellij.exe does not exist."
  Abort
  ${GetFileName} $ZellijSource $0
  ${If} $0 != "zellij.exe"
    MessageBox MB_ICONSTOP "Select the file named zellij.exe."
    Abort
  ${EndIf}
  done:
FunctionEnd

Section "Application and elevated launcher" SEC_CORE
  SectionIn RO
  ; Secure the fixed installation root before extracting or executing any script.
  ; An old install may have inherited an ordinary-user writable ACL.
  ; Keep the command below nsExec's 1024-character limit. The fixed bootstrap
  ; runs from memory before extracting into a potentially user-writable folder.
  nsExec::ExecToLog `"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$m=[IO.MemoryStream]::new([Convert]::FromBase64String('${BOOTSTRAP}'));$$z=[IO.Compression.GZipStream]::new($$m,[IO.Compression.CompressionMode]::Decompress);iex([IO.StreamReader]::new($$z).ReadToEnd())"`
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Could not secure the installation directory (exit $0). Installation stopped."
    Abort
  ${EndIf}
  Delete "$INSTDIR\setup-admin-sync.ps1"
  IfFileExists "$INSTDIR\setup-admin-sync.ps1" 0 +3
    MessageBox MB_ICONSTOP "Could not replace the previous setup helper. Installation stopped."
    Abort
  Delete "$INSTDIR\launch-app.ps1"
  IfFileExists "$INSTDIR\launch-app.ps1" 0 +3
    MessageBox MB_ICONSTOP "Could not replace the previous launch helper. Installation stopped."
    Abort
  SetOutPath "$INSTDIR"
  File /oname=setup-admin-sync.ps1 "scripts\setup-admin-sync.ps1"
  File /oname=launch-app.ps1 "scripts\launch-app.ps1"
  DetailPrint "Stopping the previous application and removing the legacy elevated task..."
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\setup-admin-sync.ps1" -Prepare'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Administrator account check or upgrade preparation failed (exit $0). Installation stopped."
    Abort
  ${EndIf}
  Delete "$INSTDIR\zellij-theme-sync.exe"
  Delete "$INSTDIR\admin-sync.ps1"
  Delete "$INSTDIR\admin-launch.exe"
  IfFileExists "$INSTDIR\zellij-theme-sync.exe" 0 +3
    MessageBox MB_ICONSTOP "Could not replace the previous app. Installation stopped."
    Abort
  IfFileExists "$INSTDIR\admin-sync.ps1" 0 +3
    MessageBox MB_ICONSTOP "Could not replace the previous administrator helper. Installation stopped."
    Abort
  IfFileExists "$INSTDIR\admin-launch.exe" 0 +3
    MessageBox MB_ICONSTOP "Could not replace the previous administrator launcher. Installation stopped."
    Abort
  SetOutPath "$INSTDIR"
  File /oname=zellij-theme-sync.exe "${APP_EXE}"
  File /oname=admin-sync.ps1 "scripts\admin-sync.ps1"
  File /oname=admin-launch.exe "${LAUNCHER_EXE}"
  Delete "$INSTDIR\elevated-task.ps1"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ZellijThemeSync"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Zellij Theme Sync"
  CreateShortCut "$SMPROGRAMS\Zellij Theme Sync\Zellij Theme Sync.lnk" "$INSTDIR\zellij-theme-sync.exe"
  CreateShortCut "$SMPROGRAMS\Zellij Theme Sync\Uninstall.lnk" "$INSTDIR\Uninstall.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "DisplayName" "Zellij Theme Sync"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "Publisher" "Zellij Theme Sync"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "DisplayIcon" "$INSTDIR\zellij-theme-sync.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "NoRepair" 1
  DetailPrint "Provisioning protected Zellij and registering the administrator-only helper..."
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\setup-admin-sync.ps1" -Install -ZellijSource "$ZellijSource"'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Administrator helper setup failed (exit $0). Installation stopped."
    Abort
  ${EndIf}
SectionEnd

Section "Start with Windows" SEC_STARTUP
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ZellijThemeSync" '"$INSTDIR\zellij-theme-sync.exe"'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_CORE} "Install the normal tray and a protected, on-demand administrator session helper. One UAC approval is required."
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_STARTUP} "Launch automatically when you sign in to Windows. You can change this later from the tray flyout."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\setup-admin-sync.ps1" -Uninstall'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Could not stop the application or remove its elevated task (exit $0). Uninstall stopped."
    Abort
  ${EndIf}
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ZellijThemeSync"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync"
  Delete "$SMPROGRAMS\Zellij Theme Sync\Zellij Theme Sync.lnk"
  Delete "$SMPROGRAMS\Zellij Theme Sync\Uninstall.lnk"
  RMDir "$SMPROGRAMS\Zellij Theme Sync"
  Delete "$INSTDIR\zellij-theme-sync.exe"
  Delete "$INSTDIR\admin-sync.ps1"
  Delete "$INSTDIR\admin-launch.exe"
  Delete "$INSTDIR\setup-admin-sync.ps1"
  Delete "$INSTDIR\launch-app.ps1"
  Delete "$INSTDIR\elevated-task.ps1"
  Delete "$INSTDIR\Trusted\zellij.exe"
  RMDir "$INSTDIR\Trusted"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd

Function .onInit
  SetRegView 64
  SetShellVarContext all
  StrCpy $INSTDIR "$PROGRAMFILES64\ZellijThemeSync"
  ${GetParameters} $0
  ${GetOptions} $0 "/ZELLIJ=" $ZellijSource
  ReadRegStr $PreviousInstall HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\ZellijThemeSync" "DisplayVersion"
  ${If} $PreviousInstall != ""
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ZellijThemeSync"
    ${If} $0 == ""
      SectionSetFlags ${SEC_STARTUP} 0
    ${Else}
      SectionSetFlags ${SEC_STARTUP} 1
    ${EndIf}
  ${EndIf}
  IfSilent silent_check normal_check
  silent_check:
    ${If} $ZellijSource == ""
      IfFileExists "$INSTDIR\Trusted\zellij.exe" +2
      Abort
    ${EndIf}
    Goto init_done
  normal_check:
    ${If} $ZellijSource == ""
      ReadEnvStr $1 LOCALAPPDATA
      ${If} $1 != ""
        IfFileExists "$1\Zellij\zellij.exe" 0 +3
          StrCpy $ZellijSource "$1\Zellij\zellij.exe"
          Goto source_found
      ${EndIf}
      ReadEnvStr $1 USERPROFILE
      ${If} $1 != ""
        IfFileExists "$1\.cargo\bin\zellij.exe" 0 +3
          StrCpy $ZellijSource "$1\.cargo\bin\zellij.exe"
          Goto source_found
      ${EndIf}
    ${EndIf}
    ${If} $ZellijSource != ""
      StrCpy $SourceLabel "Selected Zellij will be copied into the protected folder when you click Install."
      Goto init_done
    ${EndIf}
    IfFileExists "$INSTDIR\Trusted\zellij.exe" has_trusted no_trusted
    has_trusted:
      StrCpy $SourceLabel "A protected Zellij copy is installed. Click Install to keep it, or Browse to select your updated zellij.exe."
      Goto init_done
    no_trusted:
      StrCpy $SourceLabel "Choose zellij.exe with Browse. Run (Get-Command zellij).Source in PowerShell if you need to find it."
      Goto init_done
    source_found:
      StrCpy $SourceLabel "Found your current Zellij. Click Install to copy it into the protected folder, refreshing an older copy if needed."
  init_done:
FunctionEnd
