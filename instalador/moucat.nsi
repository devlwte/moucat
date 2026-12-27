; Instalador de Moucat para el usuario actual, sin permisos de administrador.
; Se compila con instalador\compilar.ps1, que define VERSION, PROGRAMA y SALIDA.
Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "Sections.nsh"
!include "WinMessages.nsh"
!include "WinVer.nsh"
!include "x64.nsh"

!define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Moucat"
!define WEB "https://github.com/devlwte/moucat"

Name "Moucat"
OutFile "${SALIDA}"
InstallDir "$LOCALAPPDATA\Programs\Moucat"
InstallDirRegKey HKCU "${CLAVE}" "InstallLocation"
BrandingText "KyrnForge"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Moucat"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Instalador de Moucat"
VIAddVersionKey "CompanyName" "KyrnForge"
VIAddVersionKey "LegalCopyright" "© 2026 KyrnForge (devlwte)"

!define MUI_ICON "..\assets\moucat.ico"
!define MUI_UNICON "..\assets\moucat.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "lateral.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "lateral.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "cabecera.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "cabecera.bmp"
!define MUI_COMPONENTSPAGE_NODESC
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TEXT "Moucat es un gato de escritorio que acompaña al puntero del mouse.$\r$\n$\r$\nSe instala solo para tu usuario y no necesita permisos de administrador. Si ya lo tienes abierto, se cerrará para actualizarlo; tus ajustes se conservan.$\r$\n$\r$\nPulsa Siguiente para continuar."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\moucat.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Moucat"
!define MUI_FINISHPAGE_LINK "Página de Moucat"
!define MUI_FINISHPAGE_LINK_LOCATION "${WEB}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Spanish"

; Pide al gato que se cierre, para que devuelva el puntero, y espera a que Windows suelte el programa.
!macro CERRAR un
Function ${un}Cerrar
  FindWindow $0 "Moucat"
  ${If} $0 <> 0
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=5000
  ${EndIf}
  ${IfNot} ${FileExists} "$INSTDIR\moucat.exe"
    Return
  ${EndIf}
  ${For} $1 1 50
    ClearErrors
    FileOpen $0 "$INSTDIR\moucat.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      Return
    ${EndIf}
    Sleep 200
  ${Next}
  MessageBox MB_ICONSTOP "No se pudo cerrar Moucat. Ciérralo desde su icono, junto al reloj, y vuelve a intentarlo." /SD IDOK
  SetErrorLevel 2
  Abort
FunctionEnd
!macroend
!insertmacro CERRAR ""
!insertmacro CERRAR "un."

Section "Moucat" PROGRAMA_SEC
  SectionIn RO
  Call Cerrar
  SetOutPath "$INSTDIR\assets"
  File "..\assets\*.wav"
  SetOutPath "$INSTDIR"
  File "/oname=moucat.exe" "${PROGRAMA}"
  File "/oname=LICENSE.txt" "..\LICENSE"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\Moucat.lnk" "$INSTDIR\moucat.exe" "" "" "" "" "" "Gato de escritorio que acompaña al puntero"

  WriteRegStr HKCU "${CLAVE}" "DisplayName" "Moucat"
  WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\moucat.exe"
  WriteRegStr HKCU "${CLAVE}" "Publisher" "KyrnForge"
  WriteRegStr HKCU "${CLAVE}" "URLInfoAbout" "${WEB}"
  WriteRegStr HKCU "${CLAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegStr HKCU "${CLAVE}" "QuietUninstallString" '"$INSTDIR\desinstalar.exe" /S'
  WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
  SectionGetSize ${PROGRAMA_SEC} $0
  WriteRegDWORD HKCU "${CLAVE}" "EstimatedSize" $0
SectionEnd

Section "Acceso directo en el escritorio" ESCRITORIO_SEC
  CreateShortcut "$DESKTOP\Moucat.lnk" "$INSTDIR\moucat.exe"
SectionEnd

Section /o "Abrir al iniciar Windows" INICIO_SEC
  CreateShortcut "$SMSTARTUP\Moucat.lnk" "$INSTDIR\moucat.exe"
SectionEnd

; Lo que se desmarca al actualizar se quita.
Section "-"
  ${IfNot} ${SectionIsSelected} ${ESCRITORIO_SEC}
    Delete "$DESKTOP\Moucat.lnk"
  ${EndIf}
  ${IfNot} ${SectionIsSelected} ${INICIO_SEC}
    Delete "$SMSTARTUP\Moucat.lnk"
  ${EndIf}
SectionEnd

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "Moucat necesita Windows 10 u 11 de 64 bits." /SD IDOK
    Abort
  ${EndIf}
  ; al actualizar, las casillas salen como quedaron la última vez
  ${If} ${FileExists} "$INSTDIR\desinstalar.exe"
    ${IfNot} ${FileExists} "$DESKTOP\Moucat.lnk"
      !insertmacro UnselectSection ${ESCRITORIO_SEC}
    ${EndIf}
    ${If} ${FileExists} "$SMSTARTUP\Moucat.lnk"
      !insertmacro SelectSection ${INICIO_SEC}
    ${EndIf}
  ${EndIf}
FunctionEnd

Section "Uninstall"
  Call un.Cerrar
  Delete "$DESKTOP\Moucat.lnk"
  Delete "$SMSTARTUP\Moucat.lnk"
  Delete "$SMPROGRAMS\Moucat.lnk"
  ; solo lo que puso el instalador: la carpeta podría tener algo del usuario
  Delete "$INSTDIR\assets\kyra_?.wav"
  Delete "$INSTDIR\assets\naty_?.wav"
  Delete "$INSTDIR\assets\ronroneo.wav"
  RMDir "$INSTDIR\assets"
  Delete "$INSTDIR\moucat.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\desinstalar.exe"
  ${If} ${FileExists} "$INSTDIR\moucat.ini"
  ${AndIf} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "¿Borrar también los ajustes de tus gatos (nombres, edad, gustos y casa)?$\r$\n$\r$\nSi eliges No, los encontrarás al volver a instalar Moucat." /SD IDNO IDYES`
    Delete "$INSTDIR\moucat.ini"
    Delete "$INSTDIR\moucat.key"
  ${EndIf}
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${CLAVE}"
SectionEnd
