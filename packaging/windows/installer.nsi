; RelicView Windows installer (NSIS 3).
; Build with scripts/package-windows.sh, or by hand:
;   makensis -DVERSION=0.1.0 -DBINDIR=<dir with the .exe files> -DOUTFILE=<installer.exe> installer.nsi
;
; Installs per user (no admin prompt) into %LOCALAPPDATA%\Programs\RelicView, like
; VS Code's user installer. User data in %APPDATA%\relicview is left alone on uninstall.
;
; Installing over an earlier version is a clean reinstall: the installer waits for
; RelicView to close, runs the old version's uninstaller (which keeps user data), then
; installs. The earlier choices for the PATH entry and desktop shortcut are kept.
;
; RelicView updates itself by running this installer as `setup.exe /S /UPDATE`: silent,
; and RelicView is started again when it's done.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "Sections.nsh"
!include "StrFunc.nsh"
!include "WinMessages.nsh"
${Using:StrFunc} StrStr
${Using:StrFunc} UnStrRep

!ifndef VERSION
  !error "pass -DVERSION=x.y.z"
!endif
!ifndef BINDIR
  !error "pass -DBINDIR=<folder containing relicview.exe and relicview-cli.exe>"
!endif
!ifndef OUTFILE
  !define OUTFILE "RelicView-${VERSION}-setup.exe"
!endif

!define APPNAME "RelicView"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}"
; NSIS strings are limited to 1024 characters. A longer PATH would come back truncated,
; and writing it back would destroy it, so PATH is only edited below this length.
!define PATH_SAFE_LEN 1000

Name "${APPNAME}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APPNAME}"
InstallDirRegKey HKCU "Software\${APPNAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APPNAME} installer"
VIAddVersionKey "LegalCopyright" ""

!define MUI_ICON "..\..\assets\icon.ico"
!define MUI_UNICON "..\..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\relicview.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APPNAME}"

!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "${APPNAME} (required)" SecMain
  SectionIn RO
  Call WaitForAppToClose
  Call UninstallPrevious
  SetOutPath "$INSTDIR"
  File "${BINDIR}\relicview.exe"
  File "${BINDIR}\relicview-cli.exe"
  File "..\..\LICENSE-MIT"
  File "..\..\LICENSE-APACHE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortcut "$SMPROGRAMS\${APPNAME}.lnk" "$INSTDIR\relicview.exe"

  WriteRegStr HKCU "Software\${APPNAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\relicview.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Add relicview-cli to PATH" SecPath
  ReadRegStr $0 HKCU "Environment" "Path"
  StrLen $1 $0
  ${If} $1 >= ${PATH_SAFE_LEN}
    DetailPrint "PATH is too long to edit safely; add $INSTDIR to PATH manually."
    Goto done
  ${EndIf}
  ; Match whole entries only (";entry;"), so C:\...\RelicView2 doesn't count as ours.
  ${StrStr} $2 ";$0;" ";$INSTDIR;"
  ${If} $2 == ""
    ${If} $0 == ""
      WriteRegExpandStr HKCU "Environment" "Path" "$INSTDIR"
    ${Else}
      WriteRegExpandStr HKCU "Environment" "Path" "$0;$INSTDIR"
    ${EndIf}
    WriteRegDWORD HKCU "Software\${APPNAME}" "AddedToPath" 1
    SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
  ${EndIf}
  done:
SectionEnd

Section /o "Desktop shortcut" SecDesktop
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\relicview.exe"
SectionEnd

; ---- Reinstalls and updates -------------------------------------------------------------

Function .onInit
  ; Installing over an earlier version: keep its PATH and desktop shortcut choices.
  ReadRegStr $0 HKCU "Software\${APPNAME}" "InstallDir"
  ${If} $0 != ""
    ReadRegDWORD $1 HKCU "Software\${APPNAME}" "AddedToPath"
    ${If} $1 != 1
      !insertmacro UnselectSection ${SecPath}
    ${EndIf}
    ${If} ${FileExists} "$DESKTOP\${APPNAME}.lnk"
      !insertmacro SelectSection ${SecDesktop}
    ${EndIf}
  ${EndIf}
FunctionEnd

; RelicView starts this installer just before it closes, so its files may still be in use
; for a moment. Wait up to 15 seconds for them to be free.
Function WaitForAppToClose
  StrCpy $R0 0
  ${DoWhile} $R0 < 75
    ClearErrors
    ; Delete sets the error flag only for a file that exists and can't be deleted.
    Delete "$INSTDIR\relicview.exe"
    Delete "$INSTDIR\relicview-cli.exe"
    ${IfNot} ${Errors}
      ${Break}
    ${EndIf}
    Sleep 200
    IntOp $R0 $R0 + 1
  ${Loop}
FunctionEnd

; Run the installed version's own uninstaller, silently and in place (_?= makes ExecWait
; wait for it), so files that version had and this one doesn't are removed too.
Function UninstallPrevious
  ${If} ${FileExists} "$INSTDIR\uninstall.exe"
    DetailPrint "Removing the previous version"
    ExecWait '"$INSTDIR\uninstall.exe" /S _?=$INSTDIR'
    Delete "$INSTDIR\uninstall.exe"
  ${EndIf}
FunctionEnd

Function .onInstSuccess
  ; Started by RelicView's updater: open the new version.
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    Exec '"$INSTDIR\relicview.exe"'
  ${EndIf}
FunctionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "The RelicView app and the relicview-cli command-line tool."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPath} "Lets you run relicview-cli from any terminal."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Put a RelicView shortcut on the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  ReadRegDWORD $0 HKCU "Software\${APPNAME}" "AddedToPath"
  ${If} $0 == 1
    ReadRegStr $1 HKCU "Environment" "Path"
    StrLen $2 $1
    ${If} $2 < ${PATH_SAFE_LEN}
      ; Remove whole entries only: wrap in ";", replace ";entry;" with ";", unwrap.
      ; (A plain substring replace would also cut into e.g. C:\...\RelicView2.)
      StrCpy $1 ";$1;"
      ${UnStrRep} $1 "$1" ";$INSTDIR;" ";"
      StrCpy $3 $1 1
      ${If} $3 == ";"
        StrCpy $1 $1 "" 1
      ${EndIf}
      StrCpy $3 $1 "" -1
      ${If} $3 == ";"
        StrCpy $1 $1 -1
      ${EndIf}
      WriteRegExpandStr HKCU "Environment" "Path" "$1"
      SendMessage ${HWND_BROADCAST} ${WM_SETTINGCHANGE} 0 "STR:Environment" /TIMEOUT=5000
    ${EndIf}
  ${EndIf}

  Delete "$INSTDIR\relicview.exe"
  Delete "$INSTDIR\relicview-cli.exe"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APPNAME}.lnk"
  Delete "$DESKTOP\${APPNAME}.lnk"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\${APPNAME}"
SectionEnd
