# My Files

[한국어](#한국어) | [English](#english)

## 한국어

My Files는 Windows용 파일 관리 프로그램입니다. 파일 관리, 중복 파일 찾기, 포맷 변환, 자동 정리, 저장 공간 분석 기능을 제공합니다.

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

[Releases](https://github.com/SIK0121/my-files/releases/latest) 페이지에서 `MyFiles-<버전>-setup.exe` 파일을 다운로드하여 실행합니다.

- 현재 사용자 계정에 설치되며 관리자 권한이 필요하지 않습니다.
- 설치 파일에 코드 서명이 없으므로 Windows SmartScreen 경고가 표시될 수 있습니다. **추가 정보**를 선택한 후 **실행**을 선택하면 설치가 시작됩니다.
- WebView2가 설치되어 있지 않은 PC에서는 설치 중에 Microsoft에서 WebView2를 다운로드합니다.

### 외부 전송 항목

아래의 네트워크 연결 외에는 그 어떤 정보도 PC 외부로 보내지 않습니다. 수신처는 모두 GitHub입니다.

| 용도 | 송신 시점 | 수신처 |
|---|---|---|
| 새 버전 확인 | 하루에 한 번(설정에서 끌 수 있음), 도구 메뉴의 "업데이트 확인" 선택 시 | api.github.com |
| 업데이트 다운로드 | "지금 업데이트"를 누를 경우 | github.com, release-assets.githubusercontent.com |
| FFmpeg 다운로드 | 포맷 변환 시 "다운로드"를 누를 경우 | github.com, release-assets.githubusercontent.com |

송신 항목은 IP 주소, 요청 주소(URL), 프로그램 이름(`MyFiles`), 수신 데이터 형식입니다. 파일과 폴더의 이름과 내용, 사용 기록, 사용자 이름, 장치 번호, 현재 버전은 절대 외부로 보내지 않으며, 통계 수집과 오류 자동 전송도 없습니다. 모든 연결은 정보 창의 "외부 전송 기록"에 기록되고, 이 기록은 PC에만 보관됩니다. 최신 버전 여부는 GitHub에서 받은 버전 번호를 이 PC 내에서 비교하여 확인합니다.

브라우저로 여는 페이지와 Windows 자체의 네트워크 연결은 기록되지 않습니다.

### 개발

#### 요구 사항

- Rust, Node.js
- Tauri 2 CLI(`npx @tauri-apps/cli@2`)
- 화면 테스트: Playwright

#### 빌드

`app` 폴더에서 다음 명령을 실행합니다.

```
npx @tauri-apps/cli@2 build
```

#### 테스트

```
cargo test -p myfiles-core      # 핵심 기능
node app/lang-check.js          # 언어 파일
node app/licenses.js --check    # 라이선스 목록
node app/test/ui.test.js        # 화면
node app/test/align.js          # 언어별 위치 (여섯 언어에서 항목의 위치가 같은지 확인)
```

| 환경 변수 | 대상 | 설명 |
|---|---|---|
| `FF`, `AV` | 핵심 기능 | FFmpeg 경로와 테스트 파일 폴더를 지정하면 음악 및 동영상 변환을 테스트합니다. |
| `NET=1` | 핵심 기능 | FFmpeg 다운로드를 테스트합니다. |
| `PART=1/4` | 화면 | 테스트를 네 부분으로 나누어 첫 번째 부분만 실행합니다. |
| `ONLY=이름` | 화면 | 이름이 일치하는 테스트만 실행합니다. |

화면 테스트는 가상 데이터를 사용하므로 실제 파일을 변경하지 않습니다.

Windows 통합 테스트(`app/test/win/run.js`)는 `windows-test` 브랜치에 푸시하면 GitHub Actions에서 실행됩니다. 이 테스트는 프로그램을 설치하고 휴지통을 비우므로 사용 중인 PC에서 실행하지 마세요. 테스트 결과는 [Windows 테스트 현황](docs/check-on-windows.md)을 참조하세요.

#### 프로젝트 구조

`core`는 파일 처리와 데이터 관리를, `app`은 창과 화면을 담당합니다.

| 경로 | 역할 |
|---|---|
| `core/src/ops.rs` | 파일 이동, 복사, 삭제, 실행 취소. 파일을 변경하는 모든 작업은 이 모듈에서 처리하며, 보호 목록도 이 모듈에서 적용합니다. |
| `core/src/jobs.rs`, `history.rs`, `bin.rs` | 작업 대기열, 작업 기록, 휴지통 |
| `core/src/dupes.rs`, `clean.rs` | 중복 파일 및 비슷한 사진, 정리 도우미 |
| `core/src/text.rs`, `naming.rs`, `marks.rs` | 문서 내용 검색, 일괄 이름 바꾸기, 즐겨찾기와 그룹, 태그 |
| `core/src/auto.rs` | 작업 예약, 자동 정리 규칙, 작업 묶음, 스냅샷. 보호 목록과 온라인 전용 파일은 처리 대상에서 제외합니다. |
| `core/src/links.rs`, `backup.rs` | 이동된 파일 다시 연결, 설정과 태그 백업 |
| `core/src/health.rs`, `usage.rs` | 드라이브 상태(S.M.A.R.T.), 사용량 기록 |
| `core/src/place.rs`, `core/places` | 찍은 장소. 사진의 좌표를 프로그램에 포함된 지명 목록과 비교하며 외부로 전송하지 않습니다. 지명 목록은 `core/places/make.js`로 생성합니다. |
| `core/src/net.rs`, `news.rs` | 네트워크 연결, 새 버전 확인. 모든 연결은 `net.rs`를 거치며, 연결하기 전에 외부 전송 기록(`net.jsonl`)에 기록합니다. 기록할 수 없는 경우에는 연결하지 않습니다. |
| `app/src/update.rs` | 업데이트. 서명이 일치하는 파일만 설치하며, 진행 중인 작업이 완료된 후 설치합니다. |
| `app/src/web.rs` | 창 생성, WebView2의 네트워크 연결 및 오류 자동 전송 차단 |
| `app/src/drive.rs`, `about.rs` | 개요, 정보 창과 외부 전송 기록 |
| `app/ui`, `app/ui/lang` | 화면, 언어 파일. `lang` 폴더에 파일을 추가하면 언어가 추가됩니다. |
| `app/licenses.js` | 오픈 소스 라이선스 목록(`app/ui/licenses.json`) 생성. 구성 요소나 버전을 변경한 후 다시 실행합니다. |
| `app/installer.nsh` | 제거 시 우클릭 메뉴, 자동 실행, 오류 보고 제외 등록 삭제 |

`net.rs` 이외의 코드에서 네트워크에 연결하면 `core/tests/net.rs` 테스트가 실패합니다.

#### 릴리스

1. `Cargo.toml`의 `version`과 `docs/release-notes.md`의 내용을 변경하고, `main` 브랜치의 커밋을 `release` 브랜치에 푸시합니다.
2. `.github/workflows/release.yml`이 설치 파일을 빌드하고 서명한 후 릴리스 초안을 생성합니다.
3. GitHub의 Releases 페이지에서 초안을 확인하고 **Publish release**를 선택합니다. 릴리스가 공개되면 버전 번호의 태그(예: `v1.0.1`)가 생성되고, 사용자에게 새 버전 알림이 표시됩니다.

새 버전 알림과 업데이트는 저장소가 공개된 상태에서만 작동합니다.

##### 업데이트 서명 키

| 항목 | 저장 위치 |
|---|---|
| 공개 키 | `app/tauri.conf.json`의 `pubkey` |
| 개인 키 | GitHub Actions secrets의 `TAURI_SIGNING_PRIVATE_KEY` |
| 개인 키 암호 | GitHub Actions secrets의 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` |

개인 키는 별도의 안전한 위치에도 보관하고 저장소에는 포함하지 마세요. **개인 키를 분실하면 이미 설치된 프로그램에 업데이트를 제공할 수 없습니다.** 공개 키가 비어 있으면 "지금 업데이트" 버튼은 다운로드 페이지를 엽니다.

### 라이선스

My Files의 소스는 공개되어 있으며, [PolyForm Shield 1.0.0](LICENSE) 라이선스로 배포됩니다. 이 라이선스는 오픈 소스 라이선스가 아닙니다.

| 구분 | 내용 |
|---|---|
| 허용 | 개인 및 회사의 무료 사용, 소스 열람 및 수정, 라이선스 조건에 따른 배포 |
| 허용하지 않음 | 수정한 프로그램의 판매 등 My Files와 경쟁하는 제품의 제공(무료 제공 포함) |

위의 표는 요약이며, 법적 효력은 [LICENSE](LICENSE)의 영어 원문에 있습니다. 프로그램에 포함된 오픈 소스에는 각각의 라이선스가 적용됩니다. 해당 라이선스는 정보 창에서 확인할 수 있습니다.

음악 및 동영상 변환에는 [FFmpeg](https://ffmpeg.org)(LGPL 빌드)를 사용합니다. FFmpeg는 프로그램에 포함되어 있지 않으며, 처음 변환할 때 사용자의 확인을 받아 GitHub에서 다운로드한 후 별도의 프로그램으로 실행합니다. 다운로드한 파일은 SHA-256 해시 값이 일치하는 경우에만 사용합니다.

## English

My Files is a file manager for Windows. It provides file management, duplicate finding, format conversion, automatic organizing, and storage analysis.

- Supported operating systems: Windows 10 and Windows 11 (64-bit)
- Supported languages: Korean, English, Japanese, Thai, Spanish, and Indonesian. The installer and the program start in the Windows display language, or in English if that language is not supported.
- License: PolyForm Shield 1.0.0. Individuals and companies can use My Files free of charge. For details, see [License](#license).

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

Download `MyFiles-<version>-setup.exe` from the [Releases](https://github.com/SIK0121/my-files/releases/latest) page and run it.

- My Files is installed for the current user and does not require administrator rights.
- The installer is not code-signed, so a Windows SmartScreen warning may appear. Select **More info**, and then select **Run anyway** to start the installation.
- If WebView2 is not installed on the PC, the installer downloads it from Microsoft.

### External connections

Apart from the network connections below, no information is sent outside your PC. All connections are made to GitHub.

| Purpose | When | Destination |
|---|---|---|
| Check for a new version | Once a day (can be turned off in Settings), or when you select "Check for updates" on the Tools menu | api.github.com |
| Download an update | When you select "Update now" | github.com, release-assets.githubusercontent.com |
| Download FFmpeg | When you select "Download" while converting a file | github.com, release-assets.githubusercontent.com |

The information sent consists of the IP address, the requested address (URL), the program name (`MyFiles`), and the accepted data format. The names and contents of files and folders, usage records, the user name, device identifiers, and the current version are never sent outside your PC. My Files does not collect statistics or send error reports automatically. Every connection is recorded under "External connections" in the About window, and these records are kept only on your PC. Whether you have the latest version is determined on your PC by comparing the version number received from GitHub.

Pages opened in a browser and network connections made by Windows itself are not recorded.

### Development

Building My Files requires Rust, Node.js, and the Tauri 2 CLI. To build the installer, run the following command in the `app` folder. Testing and release procedures are described in the Korean section.

```
npx @tauri-apps/cli@2 build
```

### License

The source code of My Files is publicly available and is distributed under the [PolyForm Shield License 1.0.0](LICENSE). This license is not an open source license.

| Category | Description |
|---|---|
| Permitted | Free use by individuals and companies, viewing and modifying the source code, distribution under the license terms |
| Not permitted | Providing a product that competes with My Files, such as selling a modified version of it, including when it is provided free of charge |

This table is a summary. Only the text of the [LICENSE](LICENSE) file is legally binding. Open source components included in the program are subject to their own licenses, which are listed in the About window.

Music and video conversion uses [FFmpeg](https://ffmpeg.org) (LGPL build). FFmpeg is not included in My Files. With your confirmation, it is downloaded from GitHub the first time you convert a file and runs as a separate program. The downloaded file is used only if its SHA-256 hash matches.
