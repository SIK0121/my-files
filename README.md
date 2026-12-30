# Filebrook

[한국어](#한국어) | [English](#english)

## 한국어

Filebrook은 Windows용 파일 관리 프로그램입니다. 파일 관리, 중복 파일 찾기, 포맷 변환, 자동 정리, 저장 공간 분석 기능을 제공합니다. 1.0.0까지의 이름은 My Files입니다.

- 지원 운영 체제: Windows 10, Windows 11(64비트)
- 지원 언어: 한국어, 영어, 일본어, 태국어, 스페인어, 인도네시아어. 설치 화면과 프로그램은 Windows 표시 언어로 시작하며, 지원하지 않는 언어이면 영어로 표시됩니다.
- 라이선스: PolyForm Shield 1.0.0. 개인과 회사 모두 무료로 사용할 수 있습니다. 자세한 내용은 [라이선스](#라이선스)를 참조하세요.

### 주요 기능

| 구분 | 기능 |
|---|---|
| 파일 관리 | 이동, 복사, 복제, 일괄 이름 바꾸기, 휴지통으로 보내기, 완전히 삭제, 실행 취소, 작업 기록 |
| 검색 및 분류 | 파일 이름 및 문서 내용 검색, 태그, 즐겨찾기 및 그룹, 모아보기 |
| 정리 | 중복 파일 및 비슷한 사진 찾기, 빈 폴더 및 깨진 바로 가기 찾기, 자동 정리 규칙, 작업 예약 |
| 변환 | 이미지, 음악, 동영상 포맷 변환, 압축 및 압축 풀기, PDF 합치기 및 나누기 |
| 저장 공간 | 드라이브별 파일 구성, 사용량 기록, 드라이브 상태, 저장소 분석(폴더별, 큰 파일, 조건별) |
| 보호 및 백업 | 보호 목록, 폴더 비교 및 동기화, 설정과 태그 백업, 항목별 및 전체 초기화 |

예약된 작업과 자동 정리 규칙은 파일을 완전히 삭제하지 않습니다. 삭제 대상은 휴지통으로 이동합니다.

### 설치

[Releases](https://github.com/SIK0121/my-files/releases/latest) 페이지에서 `Filebrook-<버전>-setup.exe` 파일을 다운로드하여 실행합니다.

- 현재 사용자 계정에 설치되며 관리자 권한이 필요하지 않습니다.
- 설치 파일에 코드 서명이 없으므로 Windows SmartScreen 경고가 표시될 수 있습니다. **추가 정보**를 선택한 후 **실행**을 선택하면 설치가 시작됩니다.
- My Files 1.0.0이 설치된 PC에서는 Filebrook으로 교체되며, 설정, 태그, 즐겨찾기는 유지됩니다.
- WebView2가 설치되어 있지 않은 PC에서는 설치 중에 Microsoft에서 WebView2를 다운로드합니다.

### 외부 전송 항목

아래의 네트워크 연결 외에는 그 어떤 정보도 PC 외부로 보내지 않습니다. 수신처는 모두 GitHub입니다.

| 용도 | 송신 시점 | 수신처 |
|---|---|---|
| 새 버전 확인 | 하루에 한 번(설정에서 끌 수 있음), 도구 메뉴의 "업데이트 확인" 선택 시 | api.github.com |
| 업데이트 다운로드 | "지금 업데이트"를 누를 경우 | github.com, release-assets.githubusercontent.com |
| FFmpeg 다운로드 | 포맷 변환 시 "다운로드"를 누를 경우 | github.com, release-assets.githubusercontent.com |

송신 항목은 IP 주소, 요청 주소(URL), 프로그램 이름(`Filebrook`), 수신 데이터 형식입니다. 파일과 폴더의 이름과 내용, 사용 기록, 사용자 이름, 장치 번호, 현재 버전은 절대 외부로 보내지 않으며, 통계 수집과 오류 자동 전송도 없습니다. 모든 연결은 정보 창의 "외부 전송 기록"에 기록되고, 이 기록은 PC에만 보관됩니다. 최신 버전 여부는 GitHub에서 받은 버전 번호를 이 PC 내에서 비교하여 확인합니다.

브라우저로 여는 페이지와 Windows 자체의 네트워크 연결은 기록되지 않습니다.

### 라이선스

Filebrook의 소스는 공개되어 있으며, [PolyForm Shield 1.0.0](LICENSE) 라이선스로 배포됩니다. 이 라이선스는 오픈 소스 라이선스가 아닙니다.

| 구분 | 내용 |
|---|---|
| 허용 | 개인 및 회사의 무료 사용, 소스 열람 및 수정, 라이선스 조건에 따른 배포 |
| 허용하지 않음 | 수정한 프로그램의 판매 등 Filebrook과 경쟁하는 제품의 제공(무료 제공 포함) |

위의 표는 요약이며, 법적 효력은 [LICENSE](LICENSE)의 영어 원문에 있습니다. 프로그램에 포함된 오픈 소스에는 각각의 라이선스가 적용됩니다. 해당 라이선스는 정보 창에서 확인할 수 있습니다.

음악 및 동영상 변환에는 [FFmpeg](https://ffmpeg.org)(LGPL 빌드)를 사용합니다. FFmpeg는 프로그램에 포함되어 있지 않으며, 처음 변환할 때 사용자의 확인을 받아 GitHub에서 다운로드한 후 별도의 프로그램으로 실행합니다. 다운로드한 파일은 SHA-256 해시 값이 일치하는 경우에만 사용합니다.

빌드, 테스트, 릴리스 방법은 [개발자 문서](docs/development.md)를 참조하세요.

## English

Filebrook is a file manager for Windows. It provides file management, duplicate finding, format conversion, automatic organizing, and storage analysis. It was named My Files up to version 1.0.0.

- Supported operating systems: Windows 10 and Windows 11 (64-bit)
- Supported languages: Korean, English, Japanese, Thai, Spanish, and Indonesian. The installer and the program start in the Windows display language, or in English if that language is not supported.
- License: PolyForm Shield 1.0.0. Individuals and companies can use Filebrook free of charge. For details, see [License](#license).

### Features

| Category | Features |
|---|---|
| File management | Move, copy, duplicate, bulk rename, move to Recycle Bin, permanently delete, undo, history |
| Search and grouping | Search by file name and document text, tags, favorites and groups, combined view |
| Cleanup | Find duplicate files and similar photos, find empty folders and broken shortcuts, auto-organize rules, scheduled tasks |
| Conversion | Convert images, music, and videos, compress and extract, combine and split PDFs |
| Storage | File composition by drive, usage history, drive health, storage usage (by folder, large files, by condition) |
| Protection and backup | Protected items, folder comparison and sync, backup of settings and tags, individual and full reset |

Scheduled tasks and auto-organize rules never permanently delete files. Files to be deleted are moved to the Recycle Bin.

### Installation

Download `Filebrook-<version>-setup.exe` from the [Releases](https://github.com/SIK0121/my-files/releases/latest) page and run it.

- Filebrook is installed for the current user and does not require administrator rights.
- The installer is not code-signed, so a Windows SmartScreen warning may appear. Select **More info**, and then select **Run anyway** to start the installation.
- If My Files 1.0.0 is installed, it is replaced with Filebrook. Your settings, tags, and favorites are kept.
- If WebView2 is not installed on the PC, the installer downloads it from Microsoft.

### External connections

Apart from the network connections below, no information is sent outside your PC. All connections are made to GitHub.

| Purpose | When | Destination |
|---|---|---|
| Check for a new version | Once a day (can be turned off in Settings), or when you select "Check for updates" on the Tools menu | api.github.com |
| Download an update | When you select "Update now" | github.com, release-assets.githubusercontent.com |
| Download FFmpeg | When you select "Download" while converting a file | github.com, release-assets.githubusercontent.com |

The information sent consists of the IP address, the requested address (URL), the program name (`Filebrook`), and the accepted data format. The names and contents of files and folders, usage records, the user name, device identifiers, and the current version are never sent outside your PC. Filebrook does not collect statistics or send error reports automatically. Every connection is recorded under "External connections" in the About window, and these records are kept only on your PC. Whether you have the latest version is determined on your PC by comparing the version number received from GitHub.

Pages opened in a browser and network connections made by Windows itself are not recorded.

### License

The source code of Filebrook is publicly available and is distributed under the [PolyForm Shield License 1.0.0](LICENSE). This license is not an open source license.

| Category | Description |
|---|---|
| Permitted | Free use by individuals and companies, viewing and modifying the source code, distribution under the license terms |
| Not permitted | Providing a product that competes with Filebrook, such as selling a modified version of it, including when it is provided free of charge |

This table is a summary. Only the text of the [LICENSE](LICENSE) file is legally binding. Open source components included in the program are subject to their own licenses, which are listed in the About window.

Music and video conversion uses [FFmpeg](https://ffmpeg.org) (LGPL build). FFmpeg is not included in Filebrook. With your confirmation, it is downloaded from GitHub the first time you convert a file and runs as a separate program. The downloaded file is used only if its SHA-256 hash matches.

For information about building, testing, and releasing, see the [developer guide](docs/development.md) (mainly in Korean).
