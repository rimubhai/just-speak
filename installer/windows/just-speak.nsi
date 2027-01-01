; Just Speak installer for Windows. Only for this user: no administrator.
Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"
!include "LogicLib.nsh"

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Just Speak"
!define ROOT "..\.."

Name "Just Speak"
OutFile "${ROOT}\target\installer\JustSpeak-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Just Speak"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "Just Speak ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Just Speak"
VIAddVersionKey "FileDescription" "Just Speak installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License"

!define MUI_ICON "${ROOT}\assets\just-speak.ico"
!define MUI_UNICON "${ROOT}\assets\just-speak.ico"
!define MUI_WELCOMEPAGE_TITLE "Install Just Speak"
!define MUI_WELCOMEPAGE_TEXT "Click any text field, press Ctrl + Alt, speak, and release (or press again in Tap-to-Toggle mode). Just Speak runs silently in the system tray with no taskbar window.$\r$\n$\r$\nJust Speak downloads English on first run (~33 MB) and additional languages on demand. Everything is transcribed locally on your computer."
!define MUI_FINISHPAGE_RUN "$INSTDIR\just-speak.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Start Just Speak"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; Ask a running Just Speak to close, and wait for it.
!macro CloseJustSpeak un
Function ${un}CloseJustSpeak
  StrCpy $1 0
  ${Do}
    FindWindow $0 "JustSpeakWindow"
    ${If} $0 = 0
      ${ExitDo}
    ${EndIf}
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=2000
    IntOp $1 $1 + 1
    ${If} $1 > 20
      MessageBox MB_OK|MB_ICONEXCLAMATION "Quit Just Speak from its icon near the clock, then try again." /SD IDOK
      Abort
    ${EndIf}
    Sleep 250
  ${Loop}
  Sleep 500
FunctionEnd
!macroend
!insertmacro CloseJustSpeak ""
!insertmacro CloseJustSpeak "un."

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "Just Speak needs 64-bit Windows 10 or 11." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section "Just Speak"
  Call CloseJustSpeak
  SetOutPath "$INSTDIR"
  File "${ROOT}\target\x86_64-pc-windows-gnu\release\just-speak.exe"
  File "${ROOT}\target\x86_64-pc-windows-gnu\release\WebView2Loader.dll"
  File "${ROOT}\LICENSE"
  File "${ROOT}\THIRD-PARTY-NOTICES.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Just Speak.lnk" "$INSTDIR\just-speak.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Just Speak"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\just-speak.exe"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Call un.CloseJustSpeak
  Delete "$INSTDIR\just-speak.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Just Speak.lnk"
  Delete "$APPDATA\Just Speak\settings.txt"
  RMDir /r "$LOCALAPPDATA\Just Speak\languages"
  RMDir /r "$LOCALAPPDATA\Just Speak\web"
  RMDir "$LOCALAPPDATA\Just Speak"
  IfFileExists "$APPDATA\Just Speak\words.json" 0 +3
    MessageBox MB_YESNO|MB_ICONQUESTION "Delete your saved notes and transcripts too?" /SD IDNO IDNO +2
    Delete "$APPDATA\Just Speak\words.json"
  RMDir "$APPDATA\Just Speak"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Just Speak"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
