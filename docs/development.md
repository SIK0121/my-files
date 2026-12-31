# Filebrook 개발자 문서

이 문서는 Filebrook을 빌드, 테스트, 릴리스하는 개발자를 위한 문서입니다. 프로그램을 설치하여 사용하는 경우에는 [README](../README.md)를 참조하세요.

[English summary](#english-summary)

## 요구 사항

- Rust, Node.js
- Tauri 2 CLI(`npx @tauri-apps/cli@2`)
- 화면 테스트: Playwright

## 빌드

`app` 폴더에서 다음 명령을 실행합니다.

```
npx @tauri-apps/cli@2 build
```

## 테스트

```
cargo test -p filebrook-core      # 핵심 기능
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

Windows 통합 테스트(`app/test/win/run.js`)는 `windows-test` 브랜치에 푸시하면 GitHub Actions에서 실행됩니다. 이 테스트는 프로그램을 설치하고 휴지통을 비우므로 사용 중인 PC에서 실행하지 마세요. 테스트 결과는 [Windows 테스트 현황](check-on-windows.md)을 참조하세요.

## 프로젝트 구조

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
| `core/src/store.rs`, `app/src/update_store.rs`, `shell`, `store` | Microsoft Store 버전. [Microsoft Store 버전](#microsoft-store-버전)을 참조하세요. |
| `app/installer.nsh` | 사용권 계약의 언어별 표시, My Files 1.0.0 설치의 교체, 제거 시 우클릭 메뉴, 자동 실행, 오류 보고 제외 등록 삭제 |

`net.rs` 이외의 코드에서 네트워크에 연결하면 `core/tests/net.rs` 테스트가 실패합니다.

### 이전 이름을 유지하는 항목

1.0.0까지의 프로그램 이름은 My Files입니다. 다음 항목은 화면에 표시되지 않으며, 변경하면 기존 사용자의 데이터나 업데이트에 문제가 발생하므로 이전 이름을 유지합니다.

| 항목 | 변경할 경우의 문제 |
|---|---|
| `identifier`(`io.github.sik0121.myfiles`) | 설정 폴더의 위치가 바뀌어 설정, 태그, 즐겨찾기를 읽을 수 없습니다. |
| 백업 파일의 `app` 값(`My Files`) | 이전 버전에서 만든 백업을 가져올 수 없습니다. |
| 레지스트리의 우클릭 메뉴(`MyFiles`)와 자동 실행(`My Files`) 이름 | 등록이 중복되거나 자동 실행의 사용 여부가 초기화됩니다. |
| `.myfiles-old` 폴더와 `.myfiles-` 임시 파일 | 이전 버전에서 만든 폴더와 파일을 인식할 수 없습니다. |
| 업데이트 주소의 저장소 이름(`my-files`) | My Files 1.0.0은 이 저장소 이름의 릴리스만 새 버전으로 인식합니다. |

## 릴리스

1. `Cargo.toml`의 `version`과 `docs/release-notes.md`의 내용을 변경하고, `main` 브랜치의 커밋을 `release` 브랜치에 푸시합니다.
2. `.github/workflows/release.yml`이 설치 파일을 빌드하고 서명한 후 릴리스 초안을 생성합니다.
3. GitHub의 Releases 페이지에서 초안을 확인하고 **Publish release**를 선택합니다. 릴리스가 공개되면 버전 번호의 태그(예: `v1.0.1`)가 생성되고, 사용자에게 새 버전 알림이 표시됩니다.

새 버전 알림과 업데이트는 저장소가 공개된 상태에서만 작동합니다.

### 업데이트 서명 키

서명 키는 Filebrook을 릴리스하는 배포자에게만 필요합니다. 프로그램을 사용하는 경우에는 필요하지 않습니다.

| 항목 | 저장 위치 |
|---|---|
| 공개 키 | `app/tauri.conf.json`의 `pubkey` |
| 개인 키 | GitHub Actions secrets의 `TAURI_SIGNING_PRIVATE_KEY` |
| 개인 키 암호 | GitHub Actions secrets의 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` |

개인 키는 별도의 안전한 위치에도 보관하고 저장소에는 포함하지 마세요. **개인 키를 분실하면 이미 설치된 프로그램에 업데이트를 제공할 수 없습니다.** 공개 키가 비어 있으면 "지금 업데이트" 버튼은 다운로드 페이지를 엽니다.

## Microsoft Store 버전

Microsoft Store 버전은 `store` 기능을 켜고 빌드하는 MSIX 패키지입니다. 이 기능은 기본적으로 꺼져 있으며, GitHub 버전의 동작에는 영향을 주지 않습니다.

| 항목 | GitHub 버전과의 차이 | 위치 |
|---|---|---|
| 업데이트 | Microsoft Store에서 설치합니다. 프로그램에는 새 버전 확인과 업데이트 기능이 없습니다. | `app/src/update_store.rs` |
| 네트워크 연결 | FFmpeg를 다운로드할 때만 연결합니다. 다운로드 방법은 GitHub 버전과 같습니다. | `core/src/convert.rs` |
| 우클릭 메뉴 | 레지스트리 대신 패키지에 등록한 DLL이 설정 폴더의 `menu.txt`를 읽어 표시합니다. | `shell` |
| 자동 실행 | Windows의 시작 작업(StartupTask)을 사용합니다. | `core/src/store.rs` |
| AppData | Local, Roaming, 각 폴더의 Microsoft, 시작 메뉴의 바로 아래에는 새 항목을 만들지 않습니다. MSIX에서는 이러한 항목이 패키지 전용 위치에 저장되고 프로그램을 제거할 때 삭제되기 때문입니다. | `core/src/store.rs`, `ops.rs` |
| WebView2 | 설치되어 있지 않으면 Microsoft 다운로드 페이지를 안내합니다. | `app/src/web.rs` |

`.github/workflows/store.yml`은 `store` 브랜치에 푸시하면 패키지를 빌드하고, 테스트용 인증서로 서명한 패키지를 설치하여 `store/test/run.js`를 실행합니다. 제출 파일은 실행 결과의 `Filebrook-Store`에 들어 있는 `Filebrook_<버전>_x64.msix`이며, 제출한 후 Microsoft가 서명합니다. 커밋 메시지에 다음 표시를 넣으면 일부만 실행합니다.

| 표시 | 설명 |
|---|---|
| `[가볍게]` | 최적화하지 않은 테스트용 패키지를 빌드합니다. 제출하지 마세요. |
| `[시험만]` | 마지막으로 빌드한 패키지로 테스트만 실행합니다. |
| `[사진]` | 마지막으로 빌드한 패키지로 Store에 등록할 스크린샷을 6개 언어로 캡처합니다(`store/shots`). |

패키지 버전은 `Cargo.toml`의 `version` 뒤에 `.0`을 붙인 번호입니다. Store에 다시 제출하려면 이전보다 높은 버전이 필요합니다.

## English summary

This document is for developers who build, test, or release Filebrook. To install and use the program, see the [README](../README.md#english).

- Requirements: Rust, Node.js, and the Tauri 2 CLI. The user interface tests also require Playwright.
- Build: Run `npx @tauri-apps/cli@2 build` in the `app` folder.
- Test: Run the commands listed under [테스트](#테스트). Do not run `app/test/win/run.js` on a PC that you use, because it installs the program and empties the Recycle Bin.
- Structure: `core` handles files and data, and `app` contains the window and the user interface. All network connections go through `core/src/net.rs`.
- Microsoft Store edition: Built with the `store` feature as an MSIX package. It has no update feature and connects to the internet only to download FFmpeg after the user confirms.
- Update signing key: Used only by the publisher of Filebrook to sign releases. It is not needed to use or build the program.
