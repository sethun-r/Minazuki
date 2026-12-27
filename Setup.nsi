Unicode True
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
Name "Minazuki"
OutFile "Minazuki-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Minazuki"
RequestExecutionLevel user
ManifestDPIAware True
SetCompressor /SOLID lzma
AllowSkipFiles off
ShowInstDetails nevershow
ShowUninstDetails nevershow
BrandingText "Minazuki  2.2.1"
VIProductVersion "2.2.1.0"
VIAddVersionKey "ProductName" "Minazuki"
VIAddVersionKey "FileDescription" "Minazuki Live Wallpaper Setup"
VIAddVersionKey "FileVersion" "2.2.1"
VIAddVersionKey "ProductVersion" "2.2.1"
VIAddVersionKey "LegalCopyright" "Minazuki | Personal wallpaper"
!define MUI_ICON "app\Minazuki.ico"
!define MUI_UNICON "app\Minazuki.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Install Minazuki"
!define MUI_WELCOMEPAGE_TEXT "Use your laptop power mode to change your animated desktop.$\r$\n$\r$\nImport your own videos, animated images or local web wallpapers. Assign a wallpaper to each mode, or keep the original Minazuki animation.$\r$\n$\r$\nSetup adds a desktop shortcut and a Start menu entry for your Windows account. On your first install, Minazuki starts automatically when you sign in. You can change this in settings."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Minazuki.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Minazuki"
!define MUI_FINISHPAGE_TEXT "Choose Add wallpaper to import your own files. Choose your laptop brand under Power sync. Close settings to keep the wallpaper running.$\r$\n$\r$\nReopen settings from the system tray or desktop shortcut."
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Uninstall Minazuki and remove its settings and imported wallpaper copies? Your original files will stay in their original folders."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
!define REGAPP "Software\Microsoft\Windows\CurrentVersion\Uninstall\Minazuki"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Function .onInit
 ${IfNot} ${RunningX64}
   MessageBox MB_OK|MB_ICONSTOP "Minazuki requires 64-bit Windows."
   Abort
 ${EndIf}
 SetRegView 64
 SetShellVarContext current
 StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Minazuki"
FunctionEnd
Function un.onInit
 SetRegView 64
 SetShellVarContext current
 StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Minazuki"
FunctionEnd

!macro StopApp
 ${If} ${FileExists} "$INSTDIR\Minazuki.exe"
  retry_close:
  StrCpy $0 1
  ClearErrors
  ExecWait '"$INSTDIR\Minazuki.exe" --exit' $0
  ${If} ${Errors}
  ${OrIf} $0 != 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Exit Minazuki in the system tray, then click Retry." /SD IDCANCEL IDRETRY retry_close
    SetErrorLevel 1
    Abort
  ${EndIf}
  Sleep 350
 ${EndIf}
!macroend
Section "Install"
 SetRegView 64
 StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Minazuki"
 ReadRegStr $1 HKCU "${REGAPP}" "DisplayVersion"
 !insertmacro StopApp
 SetOutPath "$INSTDIR"
 ; Stage the new executable alongside the existing file. Replace it in one
 ; operation after extracting the assets. A busy executable must never cause
 ; silent setup to report a successful security update with the old binary.
 SetOverwrite on
 File /oname=Minazuki.next "target\payload\Minazuki.exe"
 File /r /x Minazuki.exe "target\payload\*"
 retry_replace:
 StrCpy $3 32
 try_replace:
 System::Call 'kernel32::MoveFileExW(w "$INSTDIR\Minazuki.next", w "$INSTDIR\Minazuki.exe", i 9) i .r2'
 IntCmp $2 0 still_busy installed installed
 still_busy:
 Sleep 250
 IntOp $3 $3 - 1
 IntCmp $3 0 replace_failed replace_failed try_replace
 replace_failed:
 MessageBox MB_RETRYCANCEL|MB_ICONSTOP "Minazuki could not be updated. Close the app and click Retry." /SD IDCANCEL IDRETRY retry_replace
 Delete "$INSTDIR\Minazuki.next"
 SetErrorLevel 1
 Abort
 installed:
 ; Retire only the v1 application binaries after installing the replacement.
 Delete "$INSTDIR\Minazuki.exe.config"
 Delete "$INSTDIR\Microsoft.Web.WebView2.WinForms.dll"
 Delete "$INSTDIR\Microsoft.Web.WebView2.Core.dll"
 Delete "$INSTDIR\runtimes\win-x64\native\WebView2Loader.dll"
 RMDir "$INSTDIR\runtimes\win-x64\native"
 RMDir "$INSTDIR\runtimes\win-x64"
 RMDir "$INSTDIR\runtimes"
 Delete "$INSTDIR\NAudio.Core.dll"
 Delete "$INSTDIR\NAudio.Wasapi.dll"
 Delete "$INSTDIR\NAudio-LICENSE.txt"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$DESKTOP\Minazuki.lnk" "$INSTDIR\Minazuki.exe"
 CreateShortcut "$SMPROGRAMS\Minazuki.lnk" "$INSTDIR\Minazuki.exe"
 ${If} $1 == ""
    WriteRegStr HKCU "${RUNKEY}" "Minazuki" '"$INSTDIR\Minazuki.exe" --startup'
 ${EndIf}
 WriteRegStr HKCU "${REGAPP}" "DisplayName" "Minazuki Live Wallpaper"
 WriteRegStr HKCU "${REGAPP}" "DisplayVersion" "2.2.1"
 WriteRegStr HKCU "${REGAPP}" "DisplayIcon" "$INSTDIR\Minazuki.exe"
 WriteRegStr HKCU "${REGAPP}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${REGAPP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegDWORD HKCU "${REGAPP}" "NoModify" 1
 WriteRegDWORD HKCU "${REGAPP}" "NoRepair" 1
SectionEnd

Section "Uninstall"
 SetRegView 64
 StrCpy $INSTDIR "$LOCALAPPDATA\Programs\Minazuki"
 !insertmacro StopApp
 DeleteRegValue HKCU "${RUNKEY}" "Minazuki"
 DeleteRegKey HKCU "${REGAPP}"
 Delete "$DESKTOP\Minazuki.lnk"
 Delete "$SMPROGRAMS\Minazuki.lnk"
 Delete "$INSTDIR\Minazuki.exe"
 Delete "$INSTDIR\Minazuki.next"
 Delete "$INSTDIR\Minazuki.exe.config"
 Delete "$INSTDIR\Microsoft.Web.WebView2.WinForms.dll"
 Delete "$INSTDIR\Microsoft.Web.WebView2.Core.dll"
 Delete "$INSTDIR\runtimes\win-x64\native\WebView2Loader.dll"
 RMDir "$INSTDIR\runtimes\win-x64\native"
 RMDir "$INSTDIR\runtimes\win-x64"
 RMDir "$INSTDIR\runtimes"
 Delete "$INSTDIR\WebView2-LICENSE.txt"
 Delete "$INSTDIR\WebView2-NOTICE.txt"
 Delete "$INSTDIR\Rust-LICENSES.txt"
 Delete "$INSTDIR\NAudio.Core.dll"
 Delete "$INSTDIR\NAudio.Wasapi.dll"
 Delete "$INSTDIR\NAudio-LICENSE.txt"
 Delete "$INSTDIR\web\wallpaper\index.html"
 Delete "$INSTDIR\web\wallpaper\assets\figure.js"
 Delete "$INSTDIR\web\wallpaper\fonts\atlas.js"
 Delete "$INSTDIR\web\wallpaper\shaders\field.js"
 Delete "$INSTDIR\web\wallpaper\css\base.css"
 Delete "$INSTDIR\web\wallpaper\js\main.js"
 Delete "$INSTDIR\web\wallpaper\js\player.js"
 Delete "$INSTDIR\web\wallpaper\js\web-pause.js"
 RMDir "$INSTDIR\web\wallpaper\assets"
 RMDir "$INSTDIR\web\wallpaper\css"
 RMDir "$INSTDIR\web\wallpaper\fonts"
 RMDir "$INSTDIR\web\wallpaper\js"
 RMDir "$INSTDIR\web\wallpaper\shaders"
 RMDir "$INSTDIR\web\wallpaper"
 Delete "$INSTDIR\web\ui\index.html"
 Delete "$INSTDIR\web\ui\style.css"
 Delete "$INSTDIR\web\ui\settings.js"
 Delete "$INSTDIR\web\ui\appearance.js"
 Delete "$INSTDIR\web\ui\mark.svg"
 RMDir "$INSTDIR\web\ui"
 RMDir "$INSTDIR\web"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
 Delete "$LOCALAPPDATA\Minazuki\settings.json"
 Delete "$LOCALAPPDATA\Minazuki\settings.json.tmp"
 Delete "$LOCALAPPDATA\Minazuki\app.log"
 Delete "$LOCALAPPDATA\Minazuki\app.old.log"
 Delete "$LOCALAPPDATA\Minazuki\settings.unreadable.json"
 RMDir /r "$LOCALAPPDATA\Minazuki\Wallpapers"
 RMDir /r "$LOCALAPPDATA\Minazuki\WebView2"
 RMDir "$LOCALAPPDATA\Minazuki"
SectionEnd
