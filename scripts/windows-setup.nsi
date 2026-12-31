; One file that installs Adora for the current user, without administrator rights.
; makensis -DEXE=... -DFFMPEG=... -DVERSION=0.4.0 -DOUT=... scripts/windows-setup.nsi
Unicode true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Adora"
Name "Adora"
OutFile "${OUT}"
; The library lives in %LOCALAPPDATA%\Adora. The program never shares that folder.
InstallDir "$LOCALAPPDATA\Programs\Adora"
RequestExecutionLevel user
ManifestDPIAware true
BrandingText "Adora ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Adora"
VIAddVersionKey "FileDescription" "Instalador de Adora"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Adora"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\adora.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Adora"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

; A program that is open cannot be replaced.
!macro CLOSED
  retry:
  IfFileExists "$INSTDIR\adora.exe" 0 closed
  ClearErrors
  FileOpen $0 "$INSTDIR\adora.exe" a
  IfErrors 0 free
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Adora está abierta. Ciérrala y pulsa Reintentar." /SD IDCANCEL IDRETRY retry
  Abort
  free:
  FileClose $0
  closed:
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "Adora necesita Windows 10 u 11 de 64 bits." /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section
  !insertmacro CLOSED
  SetOutPath "$INSTDIR"
  File "/oname=adora.exe" "${EXE}"
  File "/oname=ffmpeg.exe" "${FFMPEG}"
  File "/oname=LICENCIAS.txt" "${NOTICE}"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Adora.lnk" "$INSTDIR\adora.exe"
  CreateShortcut "$DESKTOP\Adora.lnk" "$INSTDIR\adora.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Adora"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "Adora"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\adora.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
SectionEnd

; Songs, pictures and settings stay in %LOCALAPPDATA%\Adora.
Section "Uninstall"
  !insertmacro CLOSED
  Delete "$INSTDIR\adora.exe"
  Delete "$INSTDIR\ffmpeg.exe"
  Delete "$INSTDIR\LICENCIAS.txt"
  Delete "$INSTDIR\Desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Adora.lnk"
  Delete "$DESKTOP\Adora.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
