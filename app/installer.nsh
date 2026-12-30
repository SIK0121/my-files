; 사용권 계약을 설치 언어로 표시합니다. 번역문 아래에 영어 원문이 함께 나옵니다. 지원하지 않는 언어에서는 첫 줄의 영어가 나옵니다.
LicenseLangString myLicense 1033 "${__FILEDIR__}\licenses\my-files\en.txt"
LicenseLangString myLicense 1042 "${__FILEDIR__}\licenses\my-files\ko.txt"
LicenseLangString myLicense 1041 "${__FILEDIR__}\licenses\my-files\ja.txt"
LicenseLangString myLicense 1054 "${__FILEDIR__}\licenses\my-files\th.txt"
LicenseLangString myLicense 1034 "${__FILEDIR__}\licenses\my-files\es.txt"
LicenseLangString myLicense 1057 "${__FILEDIR__}\licenses\my-files\id.txt"
!macroundef MUI_PAGE_LICENSE
!macro MUI_PAGE_LICENSE FILE
  !insertmacro MUI_PAGE_INIT
  !insertmacro MUI_PAGEDECLARATION_LICENSE "$(myLicense)"
!macroend

; 제거할 때 My Files가 레지스트리에 넣은 것(파일 탐색기 우클릭 메뉴, 자동 실행, 오류 보고 제외)을 함께 지웁니다.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\AllFilesystemObjects\shell\MyFiles"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "My Files"
    DeleteRegValue HKCU "Software\Microsoft\Windows\Windows Error Reporting\ExcludedApplications" "my-files.exe"
  ${EndIf}
!macroend
