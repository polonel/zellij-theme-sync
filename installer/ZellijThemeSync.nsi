Unicode True
!cd ".."
!ifndef APP_ICON
  !define APP_ICON "assets\app.ico"
!endif
!define MUI_ICON "${APP_ICON}"
!define MUI_UNICON "${APP_ICON}"
!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef APP_EXE
  !define APP_EXE "target\release\zellij-theme-sync.exe"
!endif
!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif

Name "Zellij Theme Sync"
OutFile "dist\ZellijThemeSyncSetup-${APP_VERSION}.exe"
InstallDir "$PROGRAMFILES64\ZellijThemeSync"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchApp
!define MUI_FINISHPAGE_RUN_TEXT "Launch Zellij Theme Sync now"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  SetRegView 64
  SetShellVarContext all
  StrCpy $INSTDIR "$PROGRAMFILES64\ZellijThemeSync"
FunctionEnd

Function un.onInit
  SetRegView 64
  SetShellVarContext all
FunctionEnd

Function LaunchApp
  Exec '"$INSTDIR\zellij-theme-sync.exe" --replace-elevated'
FunctionEnd

Section "Application and elevated launcher" SEC_CORE
  SectionIn RO
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=zellij-theme-sync.exe "${APP_EXE}"
  File /oname=elevated-task.ps1 "scripts\elevated-task.ps1"
  DetailPrint "Installing application and registering elevated launcher..."
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$PLUGINSDIR\elevated-task.ps1" -Executable "$INSTDIR\zellij-theme-sync.exe" -Source "$PLUGINSDIR\zellij-theme-sync.exe"'
  Pop $0
  ${If} $0 != 0
    MessageBox MB_ICONSTOP "Elevated launcher setup failed (exit $0). Installation stopped."
    Abort
  ${EndIf}

  ; An unchecked startup box removes a previous setting during upgrades.
  SetOutPath "$INSTDIR"
  File /oname=elevated-task.ps1 "scripts\elevated-task.ps1"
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
SectionEnd

Section "Start with Windows" SEC_STARTUP
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "ZellijThemeSync" '"$INSTDIR\zellij-theme-sync.exe"'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_CORE} "Install the application in Program Files and register an on-demand elevated task. One UAC approval is required."
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_STARTUP} "Launch automatically when you sign in to Windows. You can change this later from the tray flyout."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\elevated-task.ps1" -Executable "$INSTDIR\zellij-theme-sync.exe" -Uninstall -KeepFiles'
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
  Delete "$INSTDIR\elevated-task.ps1"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
