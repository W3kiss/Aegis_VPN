; ---------------------------------------------------------------------------
; Aegis VPN - web installer (bootstrapper)
;
; Build:  makensis [-DAPP_REPO=owner/repo] [-DAPP_ASSET=Name.exe] [-DOUT_FILE=path] aegis-installer.nsi
; Downloads at install time: WebView2 runtime -> Aegis VPN (Tauri NSIS setup) -> sing-box + wintun.
; Switches (besides /S): /NOCORE  - never download sing-box/wintun.
; ---------------------------------------------------------------------------
Unicode true
ManifestDPIAware true
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!ifndef APP_REPO
  !define APP_REPO "W3kiss/Aegis_VPN"
!endif
!ifndef APP_ASSET
  !define APP_ASSET "Aegis-VPN-Setup.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "Aegis-VPN-Installer.exe"
!endif
!ifndef APP_VERSION
  !define APP_VERSION "0.1.0"
!endif

!define APP_NAME     "Aegis VPN"
!define APP_URL      "https://github.com/${APP_REPO}/releases/latest/download/${APP_ASSET}"
!define WV2_URL      "https://go.microsoft.com/fwlink/p/?LinkId=2124703"
!define WV2_KEY      "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define WV2_KEY_WOW  "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define PS_ARGS      "-NoProfile -NonInteractive -ExecutionPolicy Bypass"
!define HERE         "${__FILEDIR__}"

Name "${APP_NAME}"
Caption "${APP_NAME}"
OutFile "${OUT_FILE}"
BrandingText "${APP_NAME} web installer"
ShowInstDetails show
Icon "${HERE}\..\src-tauri\icons\icon.ico"

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME} web installer"
VIAddVersionKey "FileDescription" "${APP_NAME} web installer"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "CompanyName" "Aegis"
VIAddVersionKey "LegalCopyright" "Aegis"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "Sections.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"
!include "TextFunc.nsh"

!insertmacro GetParameters
!insertmacro GetOptions
!insertmacro TrimNewLines

Var DlUrl
Var DlOut
Var DlMin
Var DlMagic
Var DlRc
Var PSExe
Var AppDir
Var CoreForce
Var StWV2
Var StApp
Var StCore
Var LogMsg

; ---- MUI setup ----
!define MUI_ICON "${HERE}\..\src-tauri\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_BITMAP "${HERE}\assets\header.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${HERE}\assets\welcome.bmp"
!define MUI_WELCOMEPAGE_TITLE "$(WELCOME_TITLE)"
!define MUI_WELCOMEPAGE_TEXT "$(WELCOME_TEXT)"
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_NOAUTOCLOSE
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "$(FINISH_RUN)"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchApp

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "English"

; ---- Russian ----
LangString WELCOME_TITLE ${LANG_RUSSIAN} "Установка Aegis VPN"
LangString WELCOME_TEXT ${LANG_RUSSIAN} "Этот мастер скачает из интернета и установит Aegis VPN и всё необходимое для его работы.$\r$\n$\r$\nНужно подключение к интернету. Нажмите «Далее», чтобы продолжить."
LangString FINISH_RUN ${LANG_RUSSIAN} "Запустить Aegis VPN"
LangString SEC_WV2 ${LANG_RUSSIAN} "Microsoft WebView2 Runtime"
LangString SEC_APP ${LANG_RUSSIAN} "Aegis VPN"
LangString SEC_CORE ${LANG_RUSSIAN} "Ядро sing-box и wintun"
LangString DESC_WV2 ${LANG_RUSSIAN} "Компонент Microsoft для отображения интерфейса приложения. Отмечен, только если ещё не установлен."
LangString DESC_APP ${LANG_RUSSIAN} "Основная программа Aegis VPN (обязательный компонент)."
LangString DESC_CORE ${LANG_RUSSIAN} "Сетевое ядро sing-box (1.12 или новее) и драйвер-библиотека wintun. Отмечено, только если ядра ещё нет."
LangString ERR_X64 ${LANG_RUSSIAN} "Aegis VPN работает только в 64-разрядной Windows."
LangString MSG_WV2_DL ${LANG_RUSSIAN} "Скачиваю Microsoft WebView2 Runtime..."
LangString MSG_WV2_RUN ${LANG_RUSSIAN} "Устанавливаю Microsoft WebView2 Runtime (это может занять минуту)..."
LangString MSG_WV2_OK ${LANG_RUSSIAN} "WebView2 Runtime установлен."
LangString MSG_APP_DL ${LANG_RUSSIAN} "Скачиваю Aegis VPN..."
LangString MSG_APP_RUN ${LANG_RUSSIAN} "Устанавливаю Aegis VPN..."
LangString MSG_APP_OK ${LANG_RUSSIAN} "Aegis VPN установлен."
LangString MSG_CORE_SKIP ${LANG_RUSSIAN} "Ядро sing-box и wintun уже на месте - пропускаю."
LangString MSG_CORE_RUN ${LANG_RUSSIAN} "Скачиваю и устанавливаю ядро sing-box и wintun..."
LangString MSG_CORE_OK ${LANG_RUSSIAN} "Ядро sing-box и wintun установлено."
LangString MSG_DONE ${LANG_RUSSIAN} "Готово. Журнал установки: $TEMP\Aegis-VPN-Installer.log"
LangString ERR_WV2_DL ${LANG_RUSSIAN} "Не удалось скачать Microsoft WebView2 Runtime.$\r$\n$\r$\nПроверьте подключение к интернету (адрес: https://go.microsoft.com/fwlink/p/?LinkId=2124703).$\r$\n$\r$\nПовторить попытку?"
LangString ERR_WV2_RUN ${LANG_RUSSIAN} "Установщик WebView2 Runtime завершился с ошибкой.$\r$\n$\r$\nПовторить попытку?"
LangString ERR_APP_DL ${LANG_RUSSIAN} "Не удалось скачать Aegis VPN.$\r$\n$\r$\nПроверьте подключение к интернету и убедитесь, что на GitHub опубликован релиз с файлом ${APP_ASSET}:$\r$\nhttps://github.com/${APP_REPO}/releases/latest$\r$\n$\r$\nПовторить попытку?"
LangString ERR_APP_RUN ${LANG_RUSSIAN} "Установщик Aegis VPN завершился с ошибкой.$\r$\n$\r$\nПовторить попытку?"
LangString ERR_CORE_DL ${LANG_RUSSIAN} "Не удалось скачать или установить ядро sing-box / wintun.$\r$\n$\r$\nПроверьте подключение к интернету (источники: github.com/SagerNet/sing-box и wintun.net). Подробности - в окне установки.$\r$\n$\r$\nПовторить попытку?"
LangString ERR_CORE_VER ${LANG_RUSSIAN} "Скачанная версия sing-box старше 1.12, а Aegis VPN требует 1.12 или новее. Ядро не установлено."

; ---- English ----
LangString WELCOME_TITLE ${LANG_ENGLISH} "Aegis VPN setup"
LangString WELCOME_TEXT ${LANG_ENGLISH} "This wizard downloads and installs Aegis VPN and everything it needs from the internet.$\r$\n$\r$\nAn internet connection is required. Click Next to continue."
LangString FINISH_RUN ${LANG_ENGLISH} "Run Aegis VPN"
LangString SEC_WV2 ${LANG_ENGLISH} "Microsoft WebView2 Runtime"
LangString SEC_APP ${LANG_ENGLISH} "Aegis VPN"
LangString SEC_CORE ${LANG_ENGLISH} "sing-box core and wintun"
LangString DESC_WV2 ${LANG_ENGLISH} "Microsoft component used to render the app UI. Selected only if it is not installed yet."
LangString DESC_APP ${LANG_ENGLISH} "The Aegis VPN application (required)."
LangString DESC_CORE ${LANG_ENGLISH} "sing-box network core (1.12 or newer) and the wintun library. Selected only if the core is missing."
LangString ERR_X64 ${LANG_ENGLISH} "Aegis VPN requires 64-bit Windows."
LangString MSG_WV2_DL ${LANG_ENGLISH} "Downloading Microsoft WebView2 Runtime..."
LangString MSG_WV2_RUN ${LANG_ENGLISH} "Installing Microsoft WebView2 Runtime (may take a minute)..."
LangString MSG_WV2_OK ${LANG_ENGLISH} "WebView2 Runtime installed."
LangString MSG_APP_DL ${LANG_ENGLISH} "Downloading Aegis VPN..."
LangString MSG_APP_RUN ${LANG_ENGLISH} "Installing Aegis VPN..."
LangString MSG_APP_OK ${LANG_ENGLISH} "Aegis VPN installed."
LangString MSG_CORE_SKIP ${LANG_ENGLISH} "sing-box core and wintun are already present - skipping."
LangString MSG_CORE_RUN ${LANG_ENGLISH} "Downloading and installing the sing-box core and wintun..."
LangString MSG_CORE_OK ${LANG_ENGLISH} "sing-box core and wintun installed."
LangString MSG_DONE ${LANG_ENGLISH} "Done. Install log: $TEMP\Aegis-VPN-Installer.log"
LangString ERR_WV2_DL ${LANG_ENGLISH} "Could not download Microsoft WebView2 Runtime.$\r$\n$\r$\nCheck your internet connection (URL: https://go.microsoft.com/fwlink/p/?LinkId=2124703).$\r$\n$\r$\nTry again?"
LangString ERR_WV2_RUN ${LANG_ENGLISH} "The WebView2 Runtime installer failed.$\r$\n$\r$\nTry again?"
LangString ERR_APP_DL ${LANG_ENGLISH} "Could not download Aegis VPN.$\r$\n$\r$\nCheck your internet connection and make sure a GitHub release containing ${APP_ASSET} exists:$\r$\nhttps://github.com/${APP_REPO}/releases/latest$\r$\n$\r$\nTry again?"
LangString ERR_APP_RUN ${LANG_ENGLISH} "The Aegis VPN installer failed.$\r$\n$\r$\nTry again?"
LangString ERR_CORE_DL ${LANG_ENGLISH} "Could not download or install the sing-box core / wintun.$\r$\n$\r$\nCheck your internet connection (sources: github.com/SagerNet/sing-box and wintun.net). See the install window for details.$\r$\n$\r$\nTry again?"
LangString ERR_CORE_VER ${LANG_ENGLISH} "The downloaded sing-box is older than 1.12, but Aegis VPN needs 1.12 or newer. The core was not installed."

; ---------------------------------------------------------------------------
; Helpers
; ---------------------------------------------------------------------------
Function LogMsg
  Push $9
  ClearErrors
  FileOpen $9 "$TEMP\Aegis-VPN-Installer.log" a
  ${IfNot} ${Errors}
    FileSeek $9 0 END
    FileWrite $9 "$LogMsg$\r$\n"
    FileClose $9
  ${EndIf}
  Pop $9
FunctionEnd

; Downloads $DlUrl to $DlOut via PowerShell. $DlRc = "0" on success.
Function DoDownload
  Delete "$DlOut"
  nsExec::ExecToLog /TIMEOUT=1800000 '"$PSExe" ${PS_ARGS} -File "$PLUGINSDIR\dl.ps1" -Url "$DlUrl" -Out "$DlOut" -MinBytes $DlMin -Magic $DlMagic'
  Pop $DlRc
  ${If} $DlRc == "0"
  ${AndIfNot} ${FileExists} "$DlOut"
    StrCpy $DlRc "missing"
  ${EndIf}
FunctionEnd

; $0 = 1 if WebView2 Runtime is installed, else 0. Clobbers $1.
!macro _WV2Probe ROOT KEY
  ReadRegStr $1 ${ROOT} "${KEY}" "pv"
  ${If} $1 != ""
  ${AndIf} $1 != "0.0.0.0"
    StrCpy $0 1
  ${EndIf}
!macroend

Function DetectWV2
  Push $1
  StrCpy $0 0
  !insertmacro _WV2Probe HKLM "${WV2_KEY_WOW}"
  !insertmacro _WV2Probe HKLM "${WV2_KEY}"
  !insertmacro _WV2Probe HKCU "${WV2_KEY}"
  Pop $1
FunctionEnd

Function LaunchApp
  ${If} ${FileExists} "$AppDir\Aegis VPN.exe"
    Exec '"$AppDir\Aegis VPN.exe"'
  ${ElseIf} ${FileExists} "$AppDir\aegis-vpn.exe"
    Exec '"$AppDir\aegis-vpn.exe"'
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------------------
; Sections (execution order: WebView2 -> app -> core)
; ---------------------------------------------------------------------------
Section "$(SEC_WV2)" SecWV2
  SetDetailsPrint both
  StrCpy $StWV2 "failed"
wv2_try:
  DetailPrint "$(MSG_WV2_DL)"
  StrCpy $DlUrl "${WV2_URL}"
  StrCpy $DlOut "$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe"
  StrCpy $DlMin 500000
  StrCpy $DlMagic "MZ"
  Call DoDownload
  ${If} $DlRc != "0"
    Delete "$DlOut"
    StrCpy $LogMsg "WebView2: download failed ($DlRc)"
    Call LogMsg
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ERR_WV2_DL)" /SD IDCANCEL IDRETRY wv2_try
    Abort
  ${EndIf}
  DetailPrint "$(MSG_WV2_RUN)"
  ExecWait '"$DlOut" /silent /install' $0
  Delete "$DlOut"
  ${If} $0 != "0"
    ; Some exit codes still mean "already there" - trust the registry.
    Call DetectWV2
    ${If} $0 != "1"
      StrCpy $LogMsg "WebView2: installer failed"
      Call LogMsg
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ERR_WV2_RUN)" /SD IDCANCEL IDRETRY wv2_try
      Abort
    ${EndIf}
  ${EndIf}
  DetailPrint "$(MSG_WV2_OK)"
  StrCpy $StWV2 "installed"
  StrCpy $LogMsg "WebView2: installed"
  Call LogMsg
SectionEnd

Section "$(SEC_APP)" SecApp
  SectionIn RO
  SetDetailsPrint both
  StrCpy $StApp "failed"
app_try:
  DetailPrint "$(MSG_APP_DL)"
  StrCpy $DlUrl "${APP_URL}"
  StrCpy $DlOut "$PLUGINSDIR\${APP_ASSET}"
  StrCpy $DlMin 1000000
  StrCpy $DlMagic "MZ"
  Call DoDownload
  ${If} $DlRc != "0"
    Delete "$DlOut"
    StrCpy $LogMsg "App: download failed ($DlRc) ${APP_URL}"
    Call LogMsg
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ERR_APP_DL)" /SD IDCANCEL IDRETRY app_try
    Abort
  ${EndIf}
  DetailPrint "$(MSG_APP_RUN)"
  ; NSIS rule: /D= must be the LAST argument and must not be quoted.
  ExecWait '"$DlOut" /S /D=$AppDir' $0
  Delete "$DlOut"
  ${If} $0 != "0"
    StrCpy $LogMsg "App: installer exit code $0"
    Call LogMsg
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ERR_APP_RUN)" /SD IDCANCEL IDRETRY app_try
    Abort
  ${EndIf}
  DetailPrint "$(MSG_APP_OK)"
  StrCpy $StApp "installed"
  StrCpy $LogMsg "App: installed to $AppDir"
  Call LogMsg
SectionEnd

Section "$(SEC_CORE)" SecCore
  SetDetailsPrint both
  StrCpy $StCore "skipped"
  ; The app installer from CI already bundles the core; do not download it again
  ; unless the user explicitly re-ticked it on a machine that already had the core.
  ${If} $CoreForce == "0"
  ${AndIf} ${FileExists} "$AppDir\resources\sing-box.exe"
  ${AndIf} ${FileExists} "$AppDir\resources\wintun.dll"
    DetailPrint "$(MSG_CORE_SKIP)"
    StrCpy $StCore "skipped (already present)"
    Goto core_done
  ${EndIf}
  StrCpy $StCore "failed"
core_try:
  DetailPrint "$(MSG_CORE_RUN)"
  Delete "$PLUGINSDIR\corever.txt"
  nsExec::ExecToLog /TIMEOUT=1800000 '"$PSExe" ${PS_ARGS} -File "$PLUGINSDIR\core.ps1" -Work "$PLUGINSDIR\core" -Dest "$AppDir\resources" -VerFile "$PLUGINSDIR\corever.txt"'
  Pop $0
  ${If} $0 == "3"
    StrCpy $StCore "failed (sing-box older than 1.12)"
    StrCpy $LogMsg "Core: $StCore"
    Call LogMsg
    MessageBox MB_OK|MB_ICONSTOP "$(ERR_CORE_VER)" /SD IDOK
    SetErrorLevel 2
    Goto core_done
  ${ElseIf} $0 != "0"
    StrCpy $LogMsg "Core: failed (exit code $0)"
    Call LogMsg
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(ERR_CORE_DL)" /SD IDCANCEL IDRETRY core_try
    SetErrorLevel 2
    Goto core_done
  ${EndIf}
  ; Success: read the version the script recorded.
  StrCpy $1 ""
  ClearErrors
  FileOpen $2 "$PLUGINSDIR\corever.txt" r
  ${IfNot} ${Errors}
    FileRead $2 $1
    FileClose $2
  ${EndIf}
  ${TrimNewLines} "$1" $1
  DetailPrint "$(MSG_CORE_OK)"
  StrCpy $StCore "installed (sing-box $1)"
  StrCpy $LogMsg "Core: $StCore"
  Call LogMsg
core_done:
SectionEnd

Section "-Summary"
  SetDetailsPrint both
  StrCpy $LogMsg "Summary: WebView2=$StWV2; App=$StApp; Core=$StCore"
  Call LogMsg
  DetailPrint "$(MSG_DONE)"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecWV2} "$(DESC_WV2)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "$(DESC_APP)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "$(DESC_CORE)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; ---------------------------------------------------------------------------
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "$(ERR_X64)" /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  InitPluginsDir

  StrCpy $AppDir "$PROGRAMFILES64\Aegis VPN"
  StrCpy $PSExe "$WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe"
  ${IfNot} ${FileExists} "$PSExe"
    StrCpy $PSExe "powershell.exe"
  ${EndIf}
  StrCpy $StWV2 "skipped"
  StrCpy $StApp "skipped"
  StrCpy $StCore "skipped"

  ; fresh log
  FileOpen $0 "$TEMP\Aegis-VPN-Installer.log" w
  FileWrite $0 "Aegis VPN web installer log$\r$\n"
  FileClose $0

  File "/oname=$PLUGINSDIR\lib.ps1" "${HERE}\ps\lib.ps1"
  File "/oname=$PLUGINSDIR\dl.ps1" "${HERE}\ps\dl.ps1"
  File "/oname=$PLUGINSDIR\core.ps1" "${HERE}\ps\core.ps1"

  ; WebView2: pre-select only when missing
  Call DetectWV2
  ${If} $0 == "1"
    SectionSetFlags ${SecWV2} 0
  ${Else}
    SectionSetFlags ${SecWV2} ${SF_SELECTED}
  ${EndIf}

  ; core: pre-select only when sing-box.exe is missing
  ${If} ${FileExists} "$AppDir\resources\sing-box.exe"
    StrCpy $CoreForce "1"
    SectionSetFlags ${SecCore} 0
  ${Else}
    StrCpy $CoreForce "0"
    SectionSetFlags ${SecCore} ${SF_SELECTED}
  ${EndIf}

  ; /NOCORE switch
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/NOCORE" $R1
  ${IfNot} ${Errors}
    SectionSetFlags ${SecCore} 0
  ${EndIf}
FunctionEnd
