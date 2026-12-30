; 사용권 계약을 설치 언어로 표시합니다. 번역문 아래에 영어 원문이 함께 나옵니다. 지원하지 않는 언어에서는 첫 줄의 영어가 나옵니다.
LicenseLangString myLicense 1033 "${__FILEDIR__}\licenses\filebrook\en.txt"
LicenseLangString myLicense 1042 "${__FILEDIR__}\licenses\filebrook\ko.txt"
LicenseLangString myLicense 1041 "${__FILEDIR__}\licenses\filebrook\ja.txt"
LicenseLangString myLicense 1054 "${__FILEDIR__}\licenses\filebrook\th.txt"
LicenseLangString myLicense 1034 "${__FILEDIR__}\licenses\filebrook\es.txt"
LicenseLangString myLicense 1057 "${__FILEDIR__}\licenses\filebrook\id.txt"
!macroundef MUI_PAGE_LICENSE
!macro MUI_PAGE_LICENSE FILE
  !insertmacro MUI_PAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_LICENSE "$(myLicense)"
!macroend

; 1.0.0까지의 이름은 My Files입니다. 이름이 다르면 설치 프로그램은 다른 프로그램으로 보므로, 이전 설치를 찾아 이어받고 남는 것을 지웁니다.
; 설정 폴더는 identifier로 정해지므로 그대로입니다. 레지스트리의 우클릭 메뉴와 자동 실행 이름(MyFiles, My Files)은 화면에 보이지 않아 바꾸지 않습니다.
!define OLD_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\My Files"
!define OLD_PIN "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\My Files.lnk"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define MENU_KEY "Software\Classes\AllFilesystemObjects\shell\MyFiles"
!define WER_KEY "Software\Microsoft\Windows\Windows Error Reporting\ExcludedApplications"
Var OldDir

Function FindOld
  ReadRegStr $OldDir HKCU "${OLD_KEY}" "InstallLocation"
  StrCpy $0 $OldDir 1
  ${If} $0 == '"'
    StrCpy $OldDir $OldDir -1 1
  ${EndIf}
FunctionEnd

; 이전 설치 위치를 사용자가 정했으면 그 폴더에 이어서 설치합니다.
!define MUI_CUSTOMFUNCTION_GUIINIT KeepOldDir
Function KeepOldDir
  Call FindOld
  ${If} $OldDir != ""
  ${AndIf} $OldDir != "$LOCALAPPDATA\My Files"
  ${AndIf} $INSTDIR == "$LOCALAPPDATA\Filebrook"
  ${AndIf} ${FileExists} "$OldDir\my-files.exe"
    StrCpy $INSTDIR $OldDir
  ${EndIf}
FunctionEnd

!macro SetLink LINK
  CreateShortcut "${LINK}" "$INSTDIR\filebrook.exe"
  !insertmacro SetLnkAppUserModelId "${LINK}"
!macroend
; 있던 바로 가기만 새 이름으로 바꿉니다. 새 바로 가기가 이미 있으면 이전 것을 지웁니다.
!macro MoveLink DIR
  !insertmacro IsShortcutTarget "${DIR}\My Files.lnk" "$OldDir\my-files.exe"
  Pop $0
  ${If} $0 = 1
    ${If} ${FileExists} "${DIR}\Filebrook.lnk"
      Delete "${DIR}\My Files.lnk"
    ${Else}
      Rename "${DIR}\My Files.lnk" "${DIR}\Filebrook.lnk"
      !insertmacro SetLink "${DIR}\Filebrook.lnk"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  Call FindOld
  ${If} $OldDir != ""
    !insertmacro CheckIfAppIsRunning "$OldDir\my-files.exe" "My Files"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; 자동 실행은 켜 둔 경우에만 새 파일을 가리키게 합니다.
  ReadRegStr $0 HKCU "${RUN_KEY}" "My Files"
  ${If} $0 != ""
    StrCpy $1 $0 "" -9
    ${If} $1 != " --hidden"
      StrCpy $1 ""
    ${EndIf}
    WriteRegStr HKCU "${RUN_KEY}" "My Files" '"$INSTDIR\filebrook.exe"$1'
  ${EndIf}
  ${If} $OldDir != ""
    !insertmacro MoveLink "$SMPROGRAMS"
    !insertmacro MoveLink "$DESKTOP"
    ; 작업 표시줄은 고정한 바로 가기를 파일 이름으로 찾으므로 이름은 두고 대상만 바꿉니다.
    !insertmacro IsShortcutTarget "${OLD_PIN}" "$OldDir\my-files.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro SetLink "${OLD_PIN}"
    ${EndIf}
    ; 우클릭 메뉴는 프로그램이 시작할 때 새 경로로 다시 만듭니다.
    DeleteRegKey HKCU "${MENU_KEY}"
    DeleteRegValue HKCU "${WER_KEY}" "my-files.exe"
    DeleteRegKey HKCU "${OLD_KEY}"
    DeleteRegKey HKCU "Software\My Files\My Files"
    DeleteRegKey /ifempty HKCU "Software\My Files"
    ${For} $0 1 10
      Delete "$OldDir\my-files.exe"
      ${IfNot} ${FileExists} "$OldDir\my-files.exe"
        ${Break}
      ${EndIf}
      Sleep 300
    ${Next}
    ${If} $OldDir != $INSTDIR
      Delete "$OldDir\uninstall.exe"
      RMDir "$OldDir"
    ${EndIf}
  ${EndIf}
!macroend

; 제거할 때 Filebrook이 레지스트리에 넣은 것(파일 탐색기 우클릭 메뉴, 자동 실행, 오류 보고 제외)과 이전 이름으로 고정한 바로 가기를 함께 지웁니다.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MENU_KEY}"
    DeleteRegValue HKCU "${RUN_KEY}" "My Files"
    DeleteRegValue HKCU "${WER_KEY}" "filebrook.exe"
    !insertmacro IsShortcutTarget "${OLD_PIN}" "$INSTDIR\filebrook.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro UnpinShortcut "${OLD_PIN}"
      Delete "${OLD_PIN}"
    ${EndIf}
  ${EndIf}
!macroend
