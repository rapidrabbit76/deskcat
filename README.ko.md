# DeskCat: 터치, 음악, 코딩 에이전트에 반응하는 ESP32-S3 책상 고양이

[English](README.md) | 한국어

![ESP32-S3 터치스크린을 얼굴로 쓰는 3D 프린팅 고양이 DeskCat](docs/banner.png)

DeskCat은 [Waveshare ESP32-S3-Touch-LCD-1.69](https://docs.waveshare.com/ESP32-S3-Touch-LCD-1.69)를 눈이 움직이는 책상 고양이로 만든다. USB 전원만 연결해도 깜빡이고, 주변을 살피고, 터치에 반응한다. Apple Silicon Mac과 Bluetooth로 연결하면 음악과 Claude Code, OpenCode, Codex 세션에도 반응한다.

[DeskCat 웹사이트](https://rapidrabbit76.github.io/deskcat/)에서 색과 표정을 바꿔 보고, 고른 색으로 3MF 프로젝트를 내려받을 수 있다.

## 저장소 구성

| 경로 | 내용 |
|---|---|
| `firmware/` | ESP32-S3용 Rust 펌웨어(ESP-IDF 5.4.4, NimBLE) |
| `shared/` | 얼굴 렌더러와 명령 해석기. 펌웨어, 앱 미리보기, 이 문서의 GIF가 같은 코드를 쓴다 |
| `app/manager/` | Apple Silicon Mac용 메뉴 막대 앱(Rust, GPUI) |
| `app/mac/` | Bluetooth와 USB를 쓰는 `deskcat` 명령줄 클라이언트 |
| `app/hooks/` | Claude Code, OpenCode, Codex 훅 |
| `hardware/` | 3D 프린팅 케이스와 독, Bambu Studio 프로젝트 |
| `site/` | DeskCat 웹사이트 소스 |

## 준비물

- Waveshare ESP32-S3-Touch-LCD-1.69 터치 모델과 USB-C 데이터 케이블. 배터리는 선택 사항이다.
- 앱과 명령줄 클라이언트를 쓸 Apple Silicon Mac. 펌웨어를 설치한 뒤에는 Mac 없이도 동작한다.
- 케이스가 필요하면 3D 프린터.

## 설치

[최신 릴리스](https://github.com/rapidrabbit76/deskcat/releases/latest)에서 파일을 내려받는다.

| 파일 | 내용 |
|---|---|
| `DeskCat-<버전>-arm64.dmg` | Mac 앱 |
| `DeskCat-<버전>-macOS-arm64.zip` | Mac 앱, `deskcat` CLI, 에이전트 훅, `deskcat-app.bin` |
| `deskcat-app.bin` | `0x50000`에 쓰는 펌웨어 앱 이미지 |
| `deskcat-s3.bin` | 부트로더와 파티션 표를 포함해 `0x0`에 쓰는 전체 펌웨어 이미지 |
| `DeskCat.3mf` | 케이스와 독의 Bambu Studio 프로젝트 |

### 펌웨어 설치

`cargo install espflash`로 [espflash](https://github.com/esp-rs/espflash) 4.x를 설치한다. 보드를 USB로 연결하고 포트를 확인한다.

```sh
espflash list-ports
```

아래 명령의 `/dev/cu.usbmodem1101`은 확인한 포트로 바꾼다. 기록하기 전에 16 MB 플래시 전체를 백업한다.

```sh
espflash read-flash -p /dev/cu.usbmodem1101 0x0 0x1000000 backup.bin
```

펌웨어는 기존 부트로더와 파티션을 유지하고 앱 이미지만 기록한 보드에서 확인했다. 파티션 표를 읽어 같은 구성인지 확인한다.

```sh
espflash read-flash -p /dev/cu.usbmodem1101 0x8000 0xc00 partitions.bin
espflash partition-table partitions.bin
```

`factory` 파티션이 `0x50000`에서 시작하고 크기가 `0x280000`이면 앱 이미지를 기록한다.

```sh
espflash write-bin -p /dev/cu.usbmodem1101 0x50000 deskcat-app.bin
```

구성이 다르면 `deskcat-s3.bin`이 부트로더와 파티션 표를 ESP-IDF 기본값으로 바꾼다. `0x0`에만 쓰고 `0x50000`에는 쓰지 않는다. 이 방법은 실기기에서 확인하지 않았다.

```sh
espflash write-bin -p /dev/cu.usbmodem1101 0x0 deskcat-s3.bin
```

리셋하면 저장한 눈 모양으로 깨어난다.

### Mac 앱 설치

1. DMG를 열고 **DeskCat**을 **응용 프로그램** 폴더로 끌어 놓는다.
2. DeskCat을 연다. 릴리스는 임시 서명이고 공증을 받지 않아 macOS가 첫 실행을 막는다. **시스템 설정 → 개인정보 보호 및 보안**에서 **그래도 열기**를 누른다.
3. 사용할 언어를 고른다. 시스템 기본값, 한국어, 영어, 일본어, 중국어 간체와 번체를 지원한다.
4. **Bluetooth 허용 및 검색**을 누르고 macOS가 요청하면 허용한다.

거부했다면 **권한 및 진단 → 시스템 설정 열기**에서 DeskCat을 허용하고 **다시 확인**을 누른다. Bluetooth가 꺼졌다면 먼저 켠다. **나중에 연결**을 선택하면 기기 없이도 설정을 살펴볼 수 있다.

![첫 실행](docs/pair.png)

### 기기 페어링

1. USB 전원을 연결하고 DeskCat을 연다. 앱이 4초 동안 주변 DeskCat을 찾는다.
2. **주변 기기**에서 고양이의 **페어링**을 누른다. 기기 이름은 `Cat-` 뒤에 Bluetooth 주소 끝의 16진수 네 자리가 붙는다. 예: `Cat-0916`. macOS에서 요청하면 승인한다.
3. 앱이 암호화된 설정을 읽은 뒤 **내 기기**에 저장한다.
4. 다른 기기를 추가하려면 **기기 다시 찾기**를 누른다. **내 기기**에서 다른 기기를 선택하면 기존 연결을 닫고 선택한 한 대만 제어한다.

![DeskCat 관리 창](docs/manager.png)

Bluetooth 인증을 기다리는 동안 고양이는 좌우를 살핀다. 첫 연결과 재연결 모두 인증이 끝나면 양옆에 번개가 나타나고 눈이 0.56초 동안 떨린다.

## Mac 없이 사용하기

![실제 Rust 렌더러로 만든 눈 미리보기](docs/eyes.gif)

고양이는 스스로 깜빡이고 주변을 살핀다. 아래 조작은 정면에서 USB-C가 아래로 향하는 케이스 기준이다.

| 입력 | 반응 |
|---|---|
| 화면 터치 후 이동 | 손가락 방향으로 시선을 옮김 |
| 짧게 터치 후 떼기 | 볼을 붉히며 웃음 |
| 약 1초 이상 터치 후 떼기 | 놀란 표정 |
| 짧게 두세 번 흔들기 | 양쪽 눈이 소용돌이 모양으로 2초간 돌고 원래 눈으로 돌아옴. 수면 중에는 무시 |
| 왼쪽 PWR | 전원 회로용. 펌웨어는 별도 동작을 지정하지 않음 |
| 가운데 BOOT 짧게 | 떼면 윙크 |
| 가운데 BOOT 1초 | 타원 → 동그라미 → 네모 → 고양이 → 픽셀 → 하트 → 별 → 다이아 → 반달 → 가로형 순서로 변경 |
| 오른쪽 RST | 재부팅 |

![눈 모양 10종](docs/styles.png)

평상시에는 자동으로 잠들지 않는다. `sleep` 명령으로 재우면 터치나 버튼으로 깨지 않는다. `wake`를 보내거나, 리셋하거나, 전원을 다시 넣는다. 리셋할 때 BOOT를 누르고 있으면 다운로드 모드로 진입한다.

한동안 만지지 않으면 두 번 올려다보며 놀아 달라고 조른다. 이때 화면을 만지면 웃고, 그대로 두면 6초 뒤 원래 표정으로 돌아간다.

![먼저 놀아 달라고 조르는 모습](docs/beg.gif)

## Mac 앱 사용하기

앱을 실행하면 관리 창과 macOS 메뉴 막대의 고양이 아이콘이 함께 나타난다. 창을 닫거나 `⌘W`를 누르면 창만 숨기고 Bluetooth 연결을 유지한다. 메뉴 막대에서 **DeskCat 관리 창 열기**를 선택하면 같은 창으로 돌아온다. 앱을 종료하려면 **DeskCat 종료**를 선택하거나 창에서 `⌘Q`를 누른다.

![연결, 음악, 에이전트 반응](docs/reactions.gif)

### 눈 꾸미기

**눈 꾸미기**에서 눈 모양 10종 중 하나를 고르고 **눈 크기**를 60~140%로 정한다. R, G, B 슬라이더를 각각 0부터 255까지 움직여 눈 색을 섞는다. 드래그하면 앱 미리보기와 기기 화면이 함께 바뀌고, 손을 떼면 해당 기기에 색을 저장한다. **기본색 복원**은 `#38E4FF`로 되돌린다. 검은색을 선택하면 검은 배경에 눈이 보이지 않는다.

![다크 모드와 RGB 조절](docs/manager-dark.png)

- 슬라이더 오른쪽 숫자를 클릭하고 0~255를 입력한 뒤 Enter를 누른다. Esc는 입력을 취소한다.
- 슬라이더에 포커스를 두고 방향키를 누르면 1씩, Shift와 함께 누르면 10씩 바뀐다.
- **팔레트**에서는 색조 바와 색상판을 움직이거나 추천색을 선택한 뒤 **적용**을 누른다.
- 밝기와 좌우 위치도 슬라이더로 조절한다.
- 눈 프리셋은 기기마다 따로 저장한다.

![색상 팔레트](docs/palette.png)

눈 모양, 크기, 색상, 무관심 시간은 기기에 저장되어 재부팅해도 유지된다.

**무관심 시간**은 고양이가 놀아 달라고 조르기 전까지 기다리는 시간이다. 기기마다 1~120분으로 정하고, 0은 자동 조르기를 끈다. 기본값은 10분이다. 마지막으로 만지거나 버튼을 누르거나 명령을 보낸 뒤 설정 시간에 0~50%를 무작위로 더해 기다린다. 예를 들어 10분이면 10~15분 뒤에 조른다. 상태 조회는 타이머를 초기화하지 않는다. **미리 보기**를 누르면 바로 기기에서 확인할 수 있다. 수면 중에는 조르지 않고, Mac과 연결을 끊어도 작동한다.

### 모션 재생

![모션 화면](docs/motions.png)

**모션**에서 통통, 댄스, 끄덕끄덕, 도리도리, 빼꼼, 갸우뚱, 수줍음, 두근두근, 반짝반짝, 꾸벅꾸벅, 시무룩, 깔깔을 선택하면 약 2.6초 후 기본 표정으로 돌아온다.

### 음악에 반응하기

음악 반응에는 macOS 14.2 이상이 필요하다. **음악**에서 **음악 반응**을 켜고 **시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹음**에서 DeskCat을 허용한다. **반응 모드**에서 **이퀄라이저** 또는 **리듬 모션**을 고르고 **감도**와 **반응 강도**를 조절한다.

![음악 연동 화면](docs/integrations.png)

- 음악뿐 아니라 알림과 통화 등 Mac에서 재생되는 소리 전체에 반응한다. 원음은 저장하지 않는다.
- Mac에서 7개 주파수 대역의 세기를 분석해 약 80ms마다 보낸다. 양쪽 눈에 설정한 색상으로 막대가 움직인다.
- 무음이 되면 0.5초 안에 원래 표정으로 돌아간다.
- 감도는 소리의 증폭 정도, 반응 강도는 막대의 높이다.
- 끄거나 연결을 해제하면 캡처를 종료한다.
- 0.7.1 펌웨어에서는 이퀄라이저 대신 기존 리듬 동작으로 반응한다.

음악과 잠금 연동은 기본으로 꺼져 있다. **Mac 잠금 시 수면**은 잠긴 동안 기기 화면을 끈다. 잠금이 풀려도 직접 수면으로 설정한 기기는 깨우지 않는다. 배터리 없이 USB 전원만으로도 음악, 잠금, 에이전트 반응을 사용할 수 있다.

앱은 기기가 GPIO1에서 약 15초마다 읽은 전압과 1셀 리튬 배터리의 대략적인 잔량도 표시한다. USB 연결 중에는 실제 배터리 유무나 충전 상태를 구분할 수 없다.

### 앱 설정 바꾸기

![일반 설정](docs/general.png)

**일반**에서 테마와 언어, **로그인 시 자동 실행**(macOS 13 이상), **메뉴 막대에 유지**, **시작할 때 창 숨기기**, **마지막 기기 자동 연결**, **연결이 끊기면 다시 시도**를 설정한다. 수동 연결 해제는 자동 재시도를 취소한다. `⌘,`로 일반 설정을 열고 `Esc`로 이전 화면으로 돌아간다.

설정은 `~/Library/Application Support/DeskCat/settings.json`에 저장하고 이전 `integrations.txt`도 읽는다. **설정 초기화**는 기기 등록과 설치한 훅을 유지한다.

장치 이름 아래 8자리는 Mac에서 할당한 기기 ID의 앞부분이다. **목록에서 삭제**는 `~/Library/Application Support/DeskCat/devices.tsv`에서 해당 항목을 지운다. 시스템의 페어링 기록도 지우려면 macOS Bluetooth 설정에서 기기를 지운다.

### 문제 해결

- 기기가 보이지 않으면 `deskcat watch` 등 다른 Bluetooth 연결을 종료하고 다시 검색한다.
- 설정 특성이 없다고 나오면 펌웨어를 갱신한다.
- **재우기**를 누르면 연결을 끊어도 화면이 꺼져 있다. 다시 연결해 **깨우기**를 누르거나 USB로 `wake`를 보낸다.
- 임시 서명으로 재빌드하면 macOS가 권한을 다시 요청할 수 있다. 인증서로 서명하려면 `DESKCAT_SIGN_IDENTITY`를 지정하고 `app/manager/package.sh`를 실행한다.

## Claude Code, OpenCode, Codex 연동

![에이전트 화면](docs/agents-dark.png)

**에이전트**에서 CLI 감지 여부와 DeskCat 연동 설치 상태를 확인하고, 위쪽 아이콘을 선택해 이벤트별 반응을 설정한다. **설치** 또는 **복구** 후 해당 에이전트의 새 세션을 연다. Codex는 `/hooks`에서 각 DeskCat 명령을 확인하고 신뢰해야 한다.

| 상황 | Claude Code | OpenCode 2 | Codex | 표정 |
|---|---|---|---|---|
| 작업 시작 | `UserPromptSubmit` | `session.execution.started` | `UserPromptSubmit` | 위를 바라봄 |
| 도구 실행 성공 | `PostToolUse` | `session.tool.success` | `PostToolUse` | 윙크, 최대 12초에 한 번 |
| 도구 실행 실패 | `PostToolUseFailure` | `session.tool.failed` | 지원 안 함 | 어질어질 |
| 승인 대기 | `PermissionRequest` | `permission.asked`, `form.created` | `PermissionRequest` | 조르기 |
| 응답 완료 | `Stop` | `session.execution.succeeded` | `Stop` | 웃기 |
| 실행 오류 | `StopFailure` | `session.execution.failed` | 지원 안 함 | 어질어질 |

완료는 응답이 끝났다는 의미다. 테스트 결과나 답변 내용을 분석하지 않는다. 훅은 이벤트 이름만 `~/Library/Application Support/DeskCat/hooks/events.sock`으로 보낸다. 작업 중 표정이 너무 자주 바뀌지 않도록 짧은 시간에 겹치는 신호를 제한한다.

- **표정 테스트**는 연결된 기기로 직접 보낸다. 실제 훅 실행 여부는 마지막 수신 시간으로 확인한다. 표시되는 시간은 앱 실행 이후 기준이다.
- 에이전트별 색상은 앱의 구분 점에만 사용한다. 기기 눈은 지정한 색을 유지한다.
- 음악이 들리면 에이전트 표정보다 이퀄라이저가 우선한다. 에이전트 표정을 먼저 보려면 **음악**에서 **음악 우선**을 끈다. 무음이 되면 진행 중인 작업이나 아직 유효한 반응이 다시 보인다.
- 이벤트가 끊기면 최대 5분 뒤 작업 표시를 끝낸다.
- 수면과 직접 터치가 음악보다 우선한다.
- 반응을 끄면 훅 설치를 유지한다. **제거**하면 해당 에이전트의 DeskCat 연동만 지운다.

앱은 내장 설치 스크립트를 `/usr/bin/python3`로 실행한다. macOS가 명령줄 개발자 도구 설치를 요청하면 먼저 설치한다.

터미널에서는 저장소에서 `python3 app/hooks/install.py --agent codex`를, 압축을 푼 `DeskCat` 폴더에서 `python3 hooks/install.py --agent codex`를 실행한다. `--agent` 값은 `claude`, `opencode`, `codex`이며 생략하면 Claude Code와 OpenCode 훅을 설치한다. `--status`로 확인하고 `--remove`로 제거한다. 기존 Claude Code 설정과 Codex의 `$CODEX_HOME/hooks.json`(기본 `~/.codex/hooks.json`)은 변경 전에 `~/Library/Application Support/DeskCat/backups/`에 백업한다.

Claude Code와 Codex는 `~/.local/bin/deskcat-event`를 공유한다. 다른 `CODEX_HOME`에서도 사용할 수 있어 연동을 제거해도 이 실행 파일은 남는다. 기기가 연결된 상태에서 `~/.local/bin/deskcat-event done`을 실행하면 고양이가 웃는다.

## 터미널에서 표정 바꾸기

`deskcat` CLI는 릴리스 ZIP과 소스 빌드의 `dist/` 폴더에 있다. 압축을 푼 `DeskCat` 폴더나 저장소 루트에서 실행한다.

```sh
./dist/deskcat status
./dist/deskcat happy
./dist/deskcat eyes cat
./dist/deskcat rgb 237 81 146
./dist/deskcat look -70 15
./dist/deskcat watch
```

CLI는 기본적으로 처음 발견한 DeskCat에 Bluetooth로 연결한다. 여러 대 중 하나를 선택할 때는 앱을 사용한다. 처음 사용할 때 **시스템 설정 → 개인정보 보호 및 보안 → Bluetooth**에서 터미널에 권한을 허용한다. `watch`는 `Ctrl+C`를 누를 때까지 상태 변경을 출력한다. 기기당 Bluetooth 연결은 하나이므로 `watch`를 종료한 다음 다른 Bluetooth 명령을 보내거나, 두 번째 터미널에서 USB를 사용한다.

```sh
./dist/deskcat --usb status
./dist/deskcat --usb surprise
```

`--usb`는 Espressif `303A:1001` 포트를 자동으로 찾는다. 보드가 여러 개면 `DESKCAT_PORT=/dev/cu.usbmodem1101 ./dist/deskcat --usb status`처럼 지정한다. 직렬 모니터가 포트를 사용 중이면 종료한다.

| 명령 | 범위 또는 의미 |
|---|---|
| `eyes 이름` | `oval`, `round`, `square`, `cat`, `pixel`, `heart`, `star`, `diamond`, `moon`, `wide` 중 선택 |
| `size N`, `scale N` | 눈 크기 60~140%. `size`는 저장하고 `scale`은 미리보기만 적용 |
| `attention N`, `beg` | 무관심 시간 1~120분, 0은 끄기. `beg`는 즉시 조르기 |
| `rgb R G B`, `tint R G B` | 각 채널 0~255. `rgb`는 저장하고 `tint`는 미리보기만 적용 |
| `happy`, `wink`, `surprise`, `dizzy` | 일시적인 표정. `dizzy`는 흔들림 반응을 재생한다. 이후 자동 복귀 |
| `idle` | 현재 표정을 끝내고 자율 동작으로 복귀 |
| `sleep`, `wake` | 화면과 백라이트 끄기, 다시 켜기. 수면 중에도 Bluetooth와 USB는 동작함 |
| `look X Y` | 각 축 -100~100. 오른쪽과 아래가 양수 |
| `light N` | 백라이트 PWM 1~100%. 재부팅 시 35% |
| `offset N` | 좌우 기준점 -20~20픽셀. 양수는 오른쪽. 재부팅 시 +11 |
| `status`, `watch` | 현재 표정 한 번 읽기, 상태 변경 구독 |

Waveshare 3D 도면에서 표시 영역 중심은 유리 중심보다 왼쪽으로 약 1.273 mm다. `1.273 × 280 / 32.634 ≈ 11`이므로 기본값 +11에서 정면 기준 눈 중앙은 x=151이다. `offset 8`과 `offset 14`를 비교해 실제 조립 오차를 확인할 수 있다.

## 소스에서 빌드하기

릴리스는 Apple Silicon Mac에서 Rust stable, [espup](https://github.com/esp-rs/espup)의 `esp` 툴체인, `ldproxy`, espflash 4.7, ESP-IDF 5.4.4로 빌드했다. GPUI 0.3.0 앱에는 Rust nightly와 Xcode가 필요하다.

```sh
cargo test --locked --manifest-path shared/Cargo.toml
cargo test --locked --manifest-path app/mac/Cargo.toml
cargo +nightly test --release --locked --manifest-path app/manager/Cargo.toml
python3 app/hooks/test_hooks.py
bash build.sh
bash app/manager/package.sh
```

- `build.sh`는 `~/export-esp.sh`가 있으면 읽고 CLI와 펌웨어를 `dist/`에 만든다.
- `app/manager/package.sh`는 앱에 임시 서명을 적용하고 `dist/DeskCat-macOS-arm64.zip`과 DMG를 만든다. ZIP에 CLI와 펌웨어가 들어가므로 `build.sh`를 먼저 실행한다.
- `cargo run --locked --release --manifest-path shared/Cargo.toml --example preview`는 펌웨어 렌더러로 `docs/eyes.gif`를 만든다. `-- --reactions`를 붙이면 `docs/reactions.gif`를 만든다.
- 화면이 뒤집혀 보이면 `bash build.sh --features flip`으로 화면과 터치 좌표를 함께 180° 회전한 이미지를 만든다. 빌드만으로는 기기에 적용되지 않으므로 새 이미지를 기록한다.

실기기 테스트는 앱의 연결을 해제하고 대상 기기의 이름으로 아래 명령을 실행한다. 이 테스트는 눈 모양을 한 단계 바꾼 뒤 원래대로 돌리고 재연결한다.

```sh
DESKCAT_BLE_NAME=Cat-0916 cargo +nightly test --release --locked --manifest-path app/manager/Cargo.toml live_control -- --ignored --nocapture
```

## 케이스 출력

`hardware/print/DeskCat.3mf`를 Bambu Studio에서 프로젝트로 열고 슬라이스한 뒤 출력한다. 베드 구성, 자석, 조립 순서, 배터리용 뒷판, 출력 파일 재생성은 [hardware/README.ko.md](hardware/README.ko.md)에, ㄱ자 USB-C 케이블용 저상 독은 [hardware/DOCK.ko.md](hardware/DOCK.ko.md)에 정리했다.

## 연결 규약

`shared/src/lib.rs`의 `Request`가 공통 명령을 해석한다. `shared/src/render.rs`는 RGB565를 생성하고, `firmware/src`에서 화면, 터치, USB, Bluetooth를 처리한다.

NimBLE는 Just Works 페어링과 본딩을 사용한다. 상태 알림을 구독하면 암호화를 시작한다. 읽기와 제어 쓰기에는 암호화가 필요하다. 별도 PIN이나 소유자 제한은 없다. 한 번에 최대 20바이트 ASCII로 명령 하나를 쓴다. 쓰기 성공은 큐에 들어갔다는 뜻이다.

| GATT | UUID |
|---|---|
| Service | `13e8c610-35dd-45c2-981f-52be8f844c70` |
| Control, write with response | `13e8c611-35dd-45c2-981f-52be8f844c70` |
| Status, read + notify | `13e8c612-35dd-45c2-981f-52be8f844c70` |
| Settings, read + notify | `13e8c613-35dd-45c2-981f-52be8f844c70` |

설정은 10바이트다. 순서대로 버전 `3`, 눈 모양 `0..9`, 밝기 `1..100`, 좌우 보정 `i8`, 수면 여부 `0` 또는 `1`, R, G, B, 눈 크기, 무관심 시간이다. 0.5.0 이후 앱은 이전 5바이트와 8바이트 설정도 읽고 지원되는 기능만 표시한다. 구형 앱은 새 패킷을 읽지 못하므로 앱도 함께 업데이트한다. LCD는 RGB565로 표시하므로 가까운 색이 같아 보일 수 있다.

USB Serial/JTAG는 같은 명령 뒤에 LF를 붙인다. 시작에 `0x02`를 넣으면 이전 연결에서 남은 줄을 버린다. `OK <현재 표정>` 또는 `ERR command`로 응답한다. 상태 이벤트는 `DeskCat: <표정>`으로 출력되며, 시작 로그와 섞일 수 있다. `watch`는 맥 클라이언트 기능이다.

펌웨어는 [보드 자료](https://docs.waveshare.com/ESP32-S3-Touch-LCD-1.69)와 [공식 예제](https://github.com/waveshareteam/ESP32-S3-Touch-LCD-1.69/tree/f24f10d53d4cff5c2e2ac47a2e23da39a82454a6/examples/arduino/examples)를 참고했다.

## 라이선스

소프트웨어는 [MIT 라이선스](LICENSE)를 따른다. `hardware/`의 케이스와 독 파일, `site/assets/kit.zip`의 3MF 키트는 [CC BY-NC-SA 4.0](hardware/LICENSE)을 따른다. `site/fflate.js`는 자체 MIT 라이선스를 따르는 [fflate](https://github.com/101arrowz/fflate)다.
