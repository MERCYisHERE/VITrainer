<div align="center">

<img alt="VISE, VI Script Extender" src="docs/assets/banner.jpg" width="100%">

<br/>

[![최신 릴리스](https://img.shields.io/github/v/release/letilav0/VISE?style=flat-square&label=Download&color=ec4899)](https://github.com/letilav0/VISE/releases/latest)
[![Fluxer 커뮤니티](https://img.shields.io/badge/Fluxer-Join%20Community-5865F2?style=flat-square)](https://fluxer.gg/qVj9nZUv)
[![Windows + Linux CI](https://img.shields.io/github/actions/workflow/status/letilav0/VISE/offline-smoke.yml?branch=main&style=flat-square&label=CI&logo=githubactions&logoColor=white)](https://github.com/letilav0/VISE/actions/workflows/offline-smoke.yml)
[![네이티브 함수](https://img.shields.io/badge/1.0.2.1%20Natives-6%2C829%2F6%2C829%20Verified-f59e0b?style=flat-square)](https://letilav0.github.io/VISE/)
[![C ABI](https://img.shields.io/badge/C%2FC%2B%2B%20SDK-ABI%201.7-06b6d4?style=flat-square)](docs/abi.md)
[![플랫폼](https://img.shields.io/badge/Windows%20%7C%20Linux-45%2B%20Runners%20%C2%B7%208%20Launchers-6366f1?style=flat-square)](#설치)
[![라이선스](https://img.shields.io/github/license/letilav0/VISE?style=flat-square&color=10b981)](LICENSE)

<br/>

[English](README.md) | [Русский](README.ru.md) | [Türkçe](README.tr.md) | **한국어** | [العربية](README.ar.md)

<br/>

[설치](#설치) &nbsp;&middot;&nbsp;
[메뉴 미리보기](#vise-메뉴-미리보기) &nbsp;&middot;&nbsp;
[조작법](#조작법) &nbsp;&middot;&nbsp;
[모드 설치](#모드-설치) &nbsp;&middot;&nbsp;
[모드 만들기](#모드-만들기) &nbsp;&middot;&nbsp;
[Fluxer 커뮤니티](https://fluxer.gg/qVj9nZUv) &nbsp;&middot;&nbsp;
[네이티브 함수 DB](https://letilav0.github.io/VISE/) &nbsp;&middot;&nbsp;
[변경 이력](CHANGELOG.md) &nbsp;&middot;&nbsp;
[기술 개요](#기술-개요)

</div>

---

**VISE** (*VI Script Extender*)는 GTA VI `1.0.2.1` 오프라인 싱글 플레이용 오픈 소스 모드 로더입니다. 내장 트레이너 메뉴(`vise-menu.asi`)와 스크립트 개발 환경을 제공합니다. 실행 중 다시 불러올 수 있는 **Luau**, **C++ `.asi`/`.so`** 플러그인, **ViceHook 및 ScriptHook-VI** 모드를 지원합니다.

**VODKA**, **LarpCity**, **CNF-Larp**, **DILIH**, **Jaxe**, **Sousa**, **LARPSLOP**, **ReVIctory**, **Vesper**, **VIctory**, **Linux(`PengVIn` / `xmem`)**에서 사용할 수 있습니다. **VODKA Launcher**와 **AmericasLauncher** 빌드도 지원합니다. 게임 실행 파일을 수정하거나 추가 프로그램을 설치할 필요 없이 파일을 복사하면 됩니다. 모드 소식과 문제 해결, 스크립트 관련 대화는 [VISE 공식 Fluxer 커뮤니티](https://fluxer.gg/qVj9nZUv)에서 확인하세요.

---

## 설치

> **한국어로 바꾸기**
>
> VISE 메뉴를 열고 **Settings → Language → 한국어**를 선택하세요. 목록에 없다면 [ko-KR.json](plugins/vise-menu/locales/ko-KR.json)을 러너의 `plugins/locales/`에 넣고 **Settings → Reload Locale Files**를 선택한 뒤 언어를 다시 고르세요.

### Windows

설치 프로그램은 Aura, VODKA, VODKA RDNA, LarpCity, CNF-Larp, Larp-AMD, DILIH, Jaxe, Sousa, MiniXS, LARPSLOP, GIMZZY, ReVIctory, Vesper, VIctory, Foxhound, Darner, OceanDrive와 DarlingLucia, JustCity, Clancy, Kestrel-Next, Project ReVIve 등 파생 버전을 인식합니다.

- **VODKA `0.7.0` 이상**에서는 **Mods → VISE** 탭을 엽니다. **Ignition `1.3.11`**에서는 **Mods** 탭에서 한 번에 VISE를 설치하거나 업데이트할 수 있습니다.
- **직접 설치하거나 설치 프로그램 사용하기**
  1. [최신 릴리스](https://github.com/letilav0/VISE/releases/latest)에서 **`VISE-Runner-Bundle-*-windows-x64.zip`**을 받으세요. VISE Core, VISE 메뉴, PC 마우스와 키보드(`vise-mnk.asi`), 런타임 VFS(`vise-vfs.asi`), 텍스처(`vise-textures.asi`), Luau 스크립트 로더, ViceHook 및 ScriptHook-VI 호환 기능, `Install-VISE.cmd`가 포함됩니다.
  2. **ZIP 전체를 풀고 `Install-VISE.cmd`를 두 번 클릭하세요.** 기존 `xinput1_4.dll`은 백업하고 `vise.ini`, 플러그인 설정, 사용자 모드는 유지합니다. 명령줄에서 `Install-VISE.cmd /install "<dir>"` 또는 `Install-VISE.cmd /uninstall "<dir>"`를 사용하거나, 러너 실행 파일 옆에 직접 복사해도 됩니다.

VODKA Launcher, AmericasLauncher, Ignition, XSEmu, VILauncher, ViceLauncher, MiniXS Launcher, LARP Launcher를 자동으로 찾습니다. 러너 표시가 있는 `bin\` 폴더나 AmericasLauncher 빌드 폴더에 조건에 맞는 실행 파일이 하나뿐이면 이름이 바뀌어도 찾을 수 있습니다. GTA VI 게임 데이터만 들어 있는 폴더를 골랐다면 러너 실행 파일이 있는 폴더로 바꾸세요.

| 러너 | 파일을 넣을 위치 |
| :--- | :--- |
| **VODKA / VODKA Launcher** | `vodka.exe`가 있는 폴더 (`Install-VISE.cmd`가 자동 탐색) |
| **Aura** | v1.1.0의 `AURA\engine\`, `aura.exe` 옆 |
| **LarpCity / CNF-Larp / Larp** | `Larp\bin\`, `larp.exe` 옆 |
| **DILIH / Jaxe / Sousa / MiniXS** | 패키지의 `bin\` 등 러너 실행 파일이 있는 폴더 |
| **AmericasLauncher** | `%LOCALAPPDATA%\AmericasLauncher\sources\<runner>\` 또는 직접 설정한 러너 폴더 아래, 설치하거나 빌드한 실행 파일 옆 |
| **LARPSLOP** | `LARPSLOP\`, `larp.exe` 옆 |
| **ReVIctory / VIctory** | `revictory.exe` 또는 `victory.exe`가 있는 폴더 |
| **Vesper** | `vesper\`, `vesper.exe` 옆 |
| **Linux (`PengVIn` / `xmem` / Linux Vesper)** | `./Install-VISE.sh` 실행 (아래 PengVIn Proton `run.sh` 또는 네이티브 `LD_PRELOAD` 참고) |

러너의 `.exe` 옆에 `xinput1_4.dll`, `vise_core.dll`, `vise.ini`, `profiles/`, `plugins/`, `scripts/`가 있는지 확인하세요.
**평소처럼 게임을 실행하세요.** 트레이너를 설치했다면 셰이더 컴파일이 끝난 뒤 `Insert`를 눌러 VISE 메뉴를 엽니다. 기존 설치를 업데이트했다면 `F4` 설정이 유지됩니다.

[VODKA 0.7.0](https://github.com/skuza-oss/vodka/blob/v0.7.0/README.md#mods)에서는 설치 후 **Mods → VISE**에서 로더와 플러그인, Luau 스크립트를 관리합니다. 런처의 **Native mods** 스위치는 별도의 `mods/` 로더를 제어합니다.

`Install-VISE.cmd`에서 위아래 키로 **VISE Menu**, **Kerosene + VISE Menu**, **Kerosene only**, **None** 중 하나를 선택합니다. Kerosene은 배포본에 포함된 지정 버전의 `optional/kerosene.zip`에서 오프라인으로 설치합니다. 선택을 건너뛰려면 `--no-trainer`를 사용하세요. Kerosene(`F4`)과 VISE 메뉴(`Insert`)를 함께 쓸 수 있도록 `ViceHook.ini`의 다시 불러오기 키를 Scroll Lock(`reload_key=145`)으로 설정합니다. 새 `vise.ini`의 `[vise]`에는 `enable_overlay = true`와 `game_tick = frame`이, `[luau]`에는 `max_scripts = 64`가 적용됩니다.

**로더 충돌 방지**를 위해 러너 옆에 VISE의 `xinput1_4.dll`을 그대로 두세요. 다른 로더의 같은 이름 파일을 넣으면 덮어씁니다. 일반 `.asi` 모드는 `plugins/`에, `.luau` 파일은 `scripts/`에 넣습니다.

**배포 파일**은 Windows 또는 Wine/Proton에는 `VISE-Runner-Bundle-<version>-windows-x64.zip`, 네이티브 Linux 러너에는 `VISE-Linux-Runner-Bundle-<version>-linux-x64.tar.gz`를 사용하세요. `VISE-Offline-Luau-<version>-windows-x64.zip`에는 모드 개발과 테스트용 SDK 및 오프라인 호스트가 들어 있습니다.

> 처음 실행한 뒤 러너 `.exe` 옆에 생긴 `vise.log`에서 **설치 결과**를 확인하세요. `matched target image: build='1.0.2.1'`을 찾으세요. 트레이너를 설치했다면 `loaded plugin 'vise-menu.asi'`도 표시됩니다.

### Linux (`PengVIn` / `xmem` / Linux Vesper)

1. [최신 릴리스](https://github.com/letilav0/VISE/releases/latest)에서 환경에 맞는 압축 파일을 받아 풀고 설치 프로그램을 실행하세요. **PengVIn**의 Proton/Wine `run.sh`에서 DX12 오버레이를 쓰려면 **`VISE-Runner-Bundle-*-windows-x64.zip`**, 네이티브 Linux ELF `pengvin` 또는 `xmem`에는 **`VISE-Linux-Runner-Bundle-*-linux-x64.tar.gz`**를 사용합니다.
   ```bash
   ./Install-VISE.sh --install /path/to/runner   # ./Install-VISE.sh만 실행하면 PengVIn 또는 xmem 자동 탐색
   ```
2. 사용 중인 러너를 실행합니다.
   ```bash
   # PengVIn (Proton / Wine run.sh)
   cd ~/Games/PengVIn && ./run.sh play 'WINEDLLOVERRIDES=mmdevapi=b;d3dcompiler_47=n,b;xinput1_4=n,b;winemenubuilder.exe=d'

   # 네이티브 Linux ELF (PengVIn 네이티브 / xmem)
   cd /path/to/native-runner && LD_PRELOAD="$PWD/libvise_core.so" ./xmem
   ```
   PengVIn 설정, SteamOS 실행 옵션과 문제 해결 방법은 [Linux 러너 안내](docs/linux-runner-guide.md)를 참고하세요.

---

## 조작법

| 동작 | 키보드 | 컨트롤러 (Xbox / PlayStation DualSense) |
| :--- | :--- | :--- |
| **VISE 메뉴 열기 / 닫기** | `Insert`(신규 설치) 또는 `F4`(업데이트) | `LB / L1 + 방향 패드 오른쪽` 또는 `RB + 방향 패드 왼쪽` (변경 가능) |
| **공용 모드 허브 (UI Kit)** | [`F7` (기본값)](docs/ui/kit.md#one-mods-menu-for-every-mod) | `LB + RB` / `L1 + R1` |
| **게임 내 네이티브 콘솔** | `~` (`vise-console.asi` 활성화 필요) | 없음 |
| **이동** | 화살표 키 또는 숫자 키패드 `8 / 2 / 4 / 6` | 방향 패드 / 왼쪽 스틱 |
| **선택 / 전환** | `Enter` 또는 숫자 키패드 `5` | `A` / `×` |
| **뒤로** | `Backspace` 또는 숫자 키패드 `0` | `B` / `○` |
| **빠른 스크롤 / 이동** | `PageUp` / `PageDown` / `Home` / `End` | 없음 |
| **즐겨찾기 / 보조 동작** | `F7` 또는 숫자 키패드 `*` | `X` / `□` |
| **단축키** | 다른 모드와의 충돌을 피하기 위해 기본은 꺼짐입니다. **설정 → 단축키**에서 노클립, 자유 카메라, 1인칭 시점, 웨이포인트 순간이동, 회복 및 수리를 지정하세요. | 없음 |
| **마우스 시점 고정 (`vise-mnk.asi`)** | `F2` (기본 켜짐). 왼쪽 버튼은 사격/가속, 오른쪽 버튼은 조준/제동입니다. QTE에서는 `X`를 Xbox `X`로 보냅니다. 마우스와 키보드를 기본 지원하는 러너나 실제 컨트롤러를 쓰면 자동 대기합니다. | 자동 우선 적용 |

모든 키 조합과 조준 감도 조정, `plugins/vise-mnk.ini` 설정은 [PC 마우스 및 키보드 조작 안내](docs/mnk-controls.md)에서 확인하세요.

---

## 모드 설치

- **C++ / C 모드**는 Windows의 `.asi`나 Linux의 `.so` 파일을 러너 옆 **`plugins/`**에 넣습니다. VISE SDK 없이 만든 일반 ASI 모드도 이곳에 넣습니다. VISE는 해당 모드를 불러온 상태로 유지하며 직접 호출하지 않습니다.
- **Luau 모드**는 `.luau` 파일을 **`scripts/`**에 넣습니다. 편집하면 게임을 재시작하지 않아도 자동으로 다시 불러옵니다.
- **개별 에셋과 데이터 교체**는 `plugins/vise-vfs.asi`가 담당합니다.
  - **마운트 경로 교체**는 `mods/<mount>/<path>`에 `.meta`, `.xml`, `.ymt`, `.rpf`를 넣습니다. `mods/common/data/handling.meta`는 `common:/data/handling.meta`를, `mods/platform/...`과 `mods/g/...`는 각각 `platform:/...`과 `g:/...`를 대체합니다.
  - **스트리밍 파일 교체 및 애드온 추가**는 `mods/stream/`이나 그 하위 폴더에 RAGE9 파일(`.zft`, `.zdr`, `.ztd`, `.zcd`, `.zdd`, `.zbn`, `.zmap`, `.ztyp`, `.zmt` 등)을 넣습니다. `.rpf`를 복사할 필요가 없습니다. [VFS 및 스트리밍 모드 안내](docs/vfs-modding-guide.md)를 참고하세요.
- **소품과 무기 텍스처**는 `scripts/stream-texture/stream_texture.py`로 PNG와 기본 템플릿에서 `.dgtex`를 만들어 `mods/textures/`에 넣습니다. `stream_texture.py slot`으로 복제한 모델의 슬롯에 연결합니다. `plugins/vise-textures.asi`가 게임 파일을 수정하지 않고 적용합니다. [사용자 텍스처 안내](docs/custom-textures.md)를 참고하세요.
- 모드 파일을 보관한 채 끄려면 `plugins/disabled/` 또는 `scripts/disabled/`로 옮기세요. VISE 메뉴에서도 스크립트와 VFS 경로 변경을 켜고 끌 수 있습니다.

---

## VISE 메뉴 미리보기

VISE의 공개 SDK로 만든 내장 트레이너 `plugins/vise-menu.asi`는 `KERNEL32.dll`만 정적으로 가져옵니다. 아래 화면은 기본 테마와 바이스의 황혼 테마입니다.

- **차량 402종, 25개 등급**에는 기본 모델 329종과 경찰, 서비스, 군용 모델 73종이 있습니다. 이름이나 `0xHash`로 소환하고 내 차고에 저장합니다. 조작성, 드리프트, 차체 자세, 개조, 도색, 번호판, 무한 니트로와 연료를 설정할 수 있습니다.
- **스토리 진행**에는 이름이 있는 임무 220개와 단계 266개, 스크립트 스테이지 목록 105개가 있습니다. 애니메이션 재생기는 프리셋 48개 이상과 사용자 사전 및 클립을 지원합니다.
- **NPC 모델 변경, 옷장 및 저장 보호**는 NPC 2,319종과 아이템 6,311종, 무작위 복장과 슬롯 고정을 지원합니다. 소품을 소환하고 배치를 세트로 저장할 수도 있습니다.
- 시나리오 742개, 무기 117종과 특수 효과 총, 훈련 및 체력 관리, 샌드박스 기능 17종, Leonida 주요 장소 2,757곳이 있습니다.
- 주인공 기본 능력치, 무한 집중력, 범죄 성향, 수배와 추적, Jason과 Lucia의 관계, 지갑과 은행 및 은닉처의 현금과 이체를 관리합니다.
- 자유 카메라와 사진 모드에서 기울기, 시야각, 시간 고정과 HUD 숨기기를 조절합니다. 플러그인 성능 분석, DualSense/DualShock 버튼 안내, 테마 5종과 게임 내 Luau 스크립트 관리자도 제공합니다.
- **10개 언어**(`en`, `zh-CN`, `zh-TW`, `es`, `pt-BR`, `de`, `fr`, `ru`, `tr`, `ko-KR`)를 지원합니다. 언어 파일은 `plugins/locales/`에 넣으세요.

<table>
  <tr>
    <td align="center" width="49%">
      <img src="docs/assets/vise-menu-preview.png" alt="VISE 메뉴 클래식 블루 테마" width="100%">
      <br/>
      <sub><strong>클래식 블루</strong> · GTA 기본 색상과 정보 HUD</sub>
    </td>
    <td align="center" width="49%">
      <img src="docs/assets/vise-menu-vicedusk.png" alt="VISE 메뉴 바이스의 황혼 테마" width="100%">
      <br/>
      <sub><strong>바이스의 황혼</strong> · 네온 노을 색상과 정보 HUD</sub>
    </td>
  </tr>
</table>

---

## 기술 개요

**VISE**는 MIT 라이선스로 배포하는 GTA VI `1.0.2.1` 모드 개발 플랫폼입니다. 경량 코어(`vise_core.dll` / `libvise_core.so`), 기존 항목을 유지하고 뒤에만 추가하는 **C11/C++20 SDK(ABI 1.7)**, 격리된 **Luau 0.748** 엔진, **2단계 VFS**, 게임 내 콘솔과 실시간 네이티브 호출 추적기, **ViceHook 0.10.1**(내보내기 77개, Kerosene 호환)과 **ScriptHook-VI** 호환 계층으로 구성됩니다. 게임 실행 파일을 수정하지 않으며 게임 파일도 포함하지 않습니다. 함께 배포하는 `.asi` 플러그인 7개는 모두 `KERNEL32.dll`만 정적으로 가져옵니다.

| 구성 요소 | 주요 기능 |
| :--- | :--- |
| **C/C++ SDK(ABI 1.7) 및 후크** | ABI 1.0부터 1.7까지 기존 구조 뒤에만 항목을 추가합니다. 호스트 로그 순환 버퍼(`read_log`, 1.7), 네이티브 함수 후크(`register_hook` / `unregister_hook`, x64 트램펄린 자동 생성, RIP 상대 주소 재작성, 스레드 일시 정지와 해제 시 정리, [후크 문서](docs/hooks.md)), 협력형 파이버(1.4), ImGui 없이 사용하는 2D HUD API, 키보드 및 일시 정지 메뉴 콜백(1.5), C++과 Luau의 양방향 JSON 이벤트 버스(1.3), `vise_menu_ext_v1`(1.2), `vise_core_get_gameui_api` [C 함수 표](docs/ui/c-abi.md)를 제공합니다. |
| **실시간 분석, 콘솔 및 호출 추적** | [게임 내 네이티브 콘솔](docs/native-console.md)(`~`, `vise-console.asi`)은 `vise.log` 실시간 표시(ABI 1.7), 1.0.2.1 네이티브 함수 6,829개 전체의 Tab 자동 완성, `me`/`veh`/`pos`/`$last` 변수, 형식별 인수 변환과 오류 보호가 적용된 메모리 `peek`을 지원합니다. [호출 추적기](docs/native-tracer.md)는 게임 스크립트와 모드 호출을 기록합니다. `unnamed_only` 필터, 허용 및 차단 목록, 해시별 빈도 제한, `.log`/`.jsonl` 출력을 지원합니다. ABI 차이 1,051건과 바이너리에서 확인한 무명 함수 648개는 [네이티브 DB 포털](https://letilav0.github.io/VISE/)에서 검색할 수 있습니다. |
| **ViceHook 0.10.1(Kerosene) 및 SHVI 호환** | 독립적으로 구현한 MIT `ViceHook.dll`은 내보내기 77개와 이전 순번을 유지합니다 (`getHookVersion`은 `0x000A01`). DX12 GPU 텍스처(`createTexture`/`drawImage`), DirectWrite 글꼴과 오버레이 확장(`drawTextFont`/`drawPoly`/`drawImageAdd`), 소환 핸들 조회, 다중 모니터 `gameInView()`, `plugins/`의 ScriptHook-VI ABI 1.0~1.14 로더를 지원합니다. 외부 `ViceHook.dll`과 공존하고 일반 `.asi`를 보존합니다. [호환 계층](docs/compat-layer.md)과 [예제 및 C/C++ 이전용 헤더](docs/migrating-to-vise.md)를 참고하세요. |
| **Luau 0.748 실시간 갱신 및 모드 테스트 키트** | 격리된 `vise-luau.asi`(`KERNEL32.dll`만 사용)와 `libvise-luau.so`는 60 FPS 이상의 `game_tick = frame`, `require()` 표준 라이브러리(`world_nav`, `mission_flow`, `npc_director`, `body_prop`, `ui_kit`, `debug_draw`, `spawn_hooks`), 새로고침 시 상태 보존(`vise.hot`), 모드 간 기능 공유(`vise.exports`), `vise.time`, `vise.story.*`, 오류를 격리하는 [NPC 및 차량 소환 처리](docs/spawn-intercept.md)(`vise.spawn.*`), 3D 공간 음향(`.wav`/`.opus`, `vise.audio.play_at`), 모드별 저장 데이터(`save_get`/`save_set`)를 지원합니다. `VISE::_ADD_CASH`, `_CREATE_PED`, `_CREATE_VEHICLE`, `_CREATE_OBJECT`, `_START_GPS_ROUTE`, `_SHOW_SUBTITLE`, `_WARDROBE_*`, `_FLOW_RUN`, `_FLOW_PASS_NODE`가 있습니다. 엄격 검사를 통과한 스크립트 85개, VS Code IntelliSense(`sdk/vscode/`), [오프라인 모드 테스트 키트](docs/mod-testing.md)(`vise-manage test` 및 GitHub Actions)를 제공합니다. |
| **게임 UI, 휴대폰, 지도 및 라디오** | 게임과 같은 스타일의 일시 정지 화면, 설정 항목, HUD 알림과 안내, 동적 텍스트 해시(`text_set` / `text_clear`), 휴대폰 홈 화면 상태 관리(`phone_screen_state` / `phone_overlay_set`, Luau `vise.gameui.phone.screen_state` / `overlay_set`), 여러 페이지로 구성된 iFruit 앱 최대 32개, 60~144 FPS RGBA8 캔버스와 `UiCallScreen` 통화 후크를 지원합니다. [휴대폰](docs/ui/phone.md), [일시 정지 지도의 필터, 하위 그룹, 블립과 목적지](docs/ui/map.md), [사용자 방송국](docs/ui/radio.md)을 참고하세요. |
| **초기 VFS 및 스트리밍** | `vise-vfs.asi`는 플러그인을 불러올 때 연결됩니다. 1단계에서는 `fiDevice`로 `mods/<mount>/<path>`를 적용하고, 2단계에서는 `mods/stream/`의 RAGE9 개별 파일을 대체하거나 시작할 때 `addon/`의 `.zdr` 모델을 등록합니다. `.rpf` 재패키징이 필요 없습니다. [VFS 안내](docs/vfs-modding-guide.md) |
| **실행 중 텍스처 추가 (`vise-textures.asi`)** | 게임의 DirectStorage 텍스처 풀 읽기 과정에서 `mods/textures/`의 `.dgtex`를 제공해 원본 파일을 건드리지 않고 텍스처를 추가하거나 교체합니다. `scripts/stream-texture`가 PNG와 기본 템플릿으로 파일을 만들고 복제한 `.zdr`의 셰이더 슬롯을 연결합니다. [텍스처 안내](docs/custom-textures.md) |
| **플랫폼별 코어, 오버레이 및 입력** | Windows x64(`xinput1_4.dll` 프록시, SEH 스택 오버플로 보호)와 Linux x86_64(`LD_PRELOAD`, `libvise_core.so`, POSIX 신호 보호)를 지원합니다. DX12 ImGui 오버레이는 `Present1`/`ResizeBuffers1` 후크, `_TYPELESS` RTV/PSO 정규화, 글꼴 SRV 보존, 독립된 8슬롯 프레임 버퍼, ReShade 6.8+, RenoDX HDR, OptiScaler, Streamline, AMD FSR FG 환경의 스왑 체인 자동 복구를 제공합니다. PlayStation DualSense/DualShock SDL3와 `vise-mnk.asi`를 지원합니다. |
| **실제 게임 및 자동 검증** | [VISE의 1.0.2.1 게임 검증표](docs/live-verification.md)에는 CNF-Larp, Larp, LarpCity, LARPSLOP, ReVIctory, Vesper, VIctory, VODKA, Linux(`xmem`) 결과가 있습니다. 네이티브 핸들러 6,829개 전체(`skipped=0`), DX12/ReShade/HDR/AMD FSR FG 오버레이, DualSense SDL3, 초기 VFS 마운트, 스토리 진행과 저장 보호, 모드별 저장 데이터를 다룹니다. Windows MSVC `/WX`, Linux GCC ASan+UBSan+LSan, Linux Clang `-Werror`에서 CTest를 실행하며 저장소 무결성 검사 11개와 CLI 단위 테스트도 사용합니다. |

<details>
<summary><strong>구현 현황 및 구조도 보기</strong></summary>

### 구현 현황

아래 표는 원 프로젝트에서 공개한 검증 결과입니다. 한국어 메뉴의 게임 내 표시 여부는 별도로 확인해야 합니다.

| 구성 요소 | 상태 | 검증 범위 |
| :--- | :--- | :--- |
| 공개 C11 ABI(`1.7`) 및 C++20 SDK(`sdk/`) | **게임 검증 완료** | 기존 구조 뒤에만 추가하는 ABI 1.0~1.7(`log_read`, `hooks`, `pause_menu`, `fibers`, `overlay_draw`, `keyboard`, `events`), C11 x64 `_Static_assert` 레이아웃 검사, `<vise_natives.hpp>` 상수 6,829개, `<vise_game.hpp>`, `<vise_story.hpp>`, `vise_menu_ext_v1` ABI 1.2, `vise_core_get_gameui_api`, ViceHook/SHVI 호환 헤더(`sdk/compat/`), VS Code 도구(`sdk/vscode/` 및 `sdk/luau/vise.d.luau`) |
| Windows 코어 (`core/`, `adapters/xinput1_4/`) | **게임 검증 완료** | 스크립트 스레드 연결(`0x03DE2550`), 128B AVX2 반환 버퍼, `.pdata` 경계 내 네이티브 함수 6,829개 검증(`skipped=0`), ReShade 6.8+, RenoDX HDR, OptiScaler 자동 복구를 지원하는 DX12 `Present1`/`ResizeBuffers1` 오버레이, 실시간 호출 추적, Win32 파이버, `SetThreadStackGuarantee`와 SEH 기반 오류 복구, 순번 7개의 `xinput1_4.dll` 프록시 |
| Linux 네이티브 코어 및 Luau (`adapters/linux_preload/`, `plugins/luau/`) | **CI 검증 완료 (`ubuntu-latest`)** | `libvise_core.so` 및 `libvise-luau.so` ELF64 `-Werror` 빌드와 내보내기 심벌 검사, `/proc/self/maps` PE64 스캐너, `ms_abi`와 128B AVX2 연동, W^X `mmap`, X11 없이 연동되는 `evdev` 입력, POSIX 신호(`SIGSEGV`/`SIGBUS`/`SIGILL`/`SIGFPE`) 오류 격리와 `dladdr` 진단, `vise.adapter.linux_portability` |
| ViceHook 및 ScriptHook-VI 호환 (`compat/`) | **게임 검증 완료** | 독립 구현한 MIT `ViceHook.dll`과 SHVI ABI 1.0~1.14 내장 로더, 외부 `ViceHook.dll`과의 공존 및 간접 의존성 검사, `vise.compat.*`와 `vise.compat.stress.*` CTest |
| 1.0.2.1 네이티브 검토, 심층 분석 13건, ECS 지도 (`profiles/`, `docs/`) | **100% 검토** | 네임스페이스 58개에서 6,829개 전부 검토, 하위 시스템 심층 문서 13건, ABI 차이 1,051건(`ragetools-diff-report.md`, `ragetools-pr-patches.json`), 세 차례에 걸쳐 확인한 무명 함수 648개(349 + 110 + 189), 고정 도메인 ECS 접근자 494개(ID 159개), 다형 접근자 357개(전역 ID 68개) |
| 트레이너 `vise-menu.asi`와 콘솔 `vise-console.asi` (`plugins/`) | **빌드 및 검증 완료** | 차량 402종(기본 329종과 경찰, 서비스, 군용 프리셋 73종, 이름/`0xHash` 소환, 내 차고), 무기 117종, 훈련 및 체력 관리, 샌드박스 기능 17종, 소품 세트 저장, 스토리 진행(이름 있는 임무 220개, 단계 266개, 스테이지 목록 105개), 저장 보호, 애니메이션 48종 이상, 차량 설정, 자유 카메라와 사진 모드, 성능 분석, 10개 언어와 `plugins/locales/`, DualSense SDL3 안내, 무작위 복장 및 슬롯 고정, 범죄 기록과 성향, 관계, 지갑과 은행 및 은닉처, `vise.log`를 실시간 표시하는 `~` 콘솔. 배포 플러그인 7개가 모두 `KERNEL32.dll`만 정적으로 가져오는지 확인 |
| Luau 런타임, 엄격 검사 스크립트 85개, 모드 테스트 키트 (`plugins/luau/`, `scripts/`, `hosts/mod-test/`) | **게임 검증 완료** | Luau 0.748 기반 `vise-luau.asi`와 `libvise-luau.so`, `vise.hot`, `vise.exports`, `vise.time`, `vise.story`, `vise.spawn.*`, `vise.audio.play_at`, `vise.gameui`, `debug_draw`, 게임 라이브러리(`world_nav`, `mission_flow`, `npc_director`, `body_prop`), `validate-luau-scripts.py --strict --check`를 통과한 `.luau` 85개, `vise-mod-test` 오프라인 실행기(`vise-manage test`) |
| 도구, 예제, 개발자 포털 및 CI (`scripts/`, `examples/`, `site/`) | **CI 검증 완료** | `vise-manage.{py,ps1,sh}`(`install`/`doctor`/`mods`/`toggle`/`mnk`/`diff`/`plugins`/`scripts`/`new-mod`/`test`/`lookup`/`validate`), `Install-VISE.cmd`(러너 45개 이상, 런처 8개), [GitHub Pages 포털](site/), Windows 및 Linux CTest 152개(MSVC `/WX`, GCC ASan+UBSan+LSan, Clang `-Werror`), 저장소 무결성 검사 11개, CLI 단위 테스트 83개 |

### 구조도

```mermaid
flowchart LR
    subgraph WinLive["Windows x64 런타임 (1.0.2.1 게임 검증)"]
        WinRunner["Windows 러너 (파생 버전 45개 이상 / 런처 8개)"] --> 프록시["xinput1_4.dll 프록시"]
        프록시 --> CoreDLL["vise_core.dll + SEH 보호 + 네이티브 추적기 + DX12 Present1 오버레이"]
        CoreDLL -- "x64 인라인 후크 (0x03DE2550)" --> ScriptThread["게임 스크립트 스레드 + 검증한 네이티브 함수 6,829개"]
    end

    subgraph LinuxLive["Linux x64 런타임 (ubuntu-latest CI 검증)"]
        LinuxRunner["Linux 러너 (xmem / Linux Vesper)"] -- "LD_PRELOAD" --> CoreSO["libvise_core.so (POSIX 신호 보호 + ms_abi)"]
        CoreSO -- "W^X 인라인 후크 (0x03DE2550)" --> ScriptThread
    end

    subgraph Offline["자동 테스트 (CTest 152개, Windows 및 Linux CI)"]
        OfflineHost["오프라인 호스트 (smoke / mod-test / sdk-host / dx12-fixture)"] --> OfflineCore["vise::offline_core"]
    end

    CoreDLL -- "C ABI 1.7" --> ViseMenu["vise-menu.asi (차량 402종, 임무, DualSense SDL3)"]
    CoreDLL -- "C ABI 1.7" --> ViseConsole["vise-console.asi (~ 실시간 네이티브 콘솔 및 로그)"]
    CoreDLL -- "C ABI 1.7" --> ViseVfs["vise-vfs.asi (초기 1단계 + 2단계 스트리밍 및 애드온)"]
    CoreDLL -- "C ABI 1.7" --> Compat["ViceHook.dll (0.10.1 / 내보내기 77개) + ScriptHook-VI 플러그인"]
    CoreDLL -- "C ABI 1.7" --> NativeMods["plugins/*.asi (C11 / C++20)"]
    CoreSO -- "C ABI 1.7" --> LinuxMods["plugins/*.so (C11 / C++20)"]
    CoreDLL -- "C ABI 1.7" --> LuauASI["vise-luau.asi (KERNEL32-only)"]
    CoreSO -- "C ABI 1.7" --> LuauSO["libvise-luau.so"]
    OfflineCore -- "C ABI 1.7" --> NativeMods
    OfflineCore -- "C ABI 1.7" --> LuauASI
    OfflineCore -- "C ABI 1.7" --> LuauSO
    LuauASI --> Scripts["scripts/*.luau (실시간 갱신 + 게임 UI + 소환 후크 + 3D 음향)"]
    LuauSO --> Scripts
```

설계, 객체 수명 규칙과 GTA VI 엔진 내부 구조는 [docs/architecture.md](docs/architecture.md), [docs/architecture/gta6-scarlett-ecs-reference.md](docs/architecture/gta6-scarlett-ecs-reference.md), [docs/abi.md](docs/abi.md), [docs/hooks.md](docs/hooks.md), [docs/natives-abi-1.1.md](docs/natives-abi-1.1.md), [docs/linux-runner-guide.md](docs/linux-runner-guide.md) 문서를 참고하세요.

</details>

---

## 빠른 설치 및 진단 (`vise-manage`)

**한국어를 지원하지 않는 버전으로 되돌리는 경우**

구버전 도구로 설치 기록을 덮어쓰면 한국어 파일의 복원 정보가 사라질 수 있습니다. 현재 버전의 `vise-manage.py uninstall --target "<러너 경로>" --dry-run`으로 변경 사항을 확인한 뒤 `--dry-run`을 빼고 실행하십시오. 이전에 사용하던 `plugins/locales/ko-KR.json`이 있었다면 복원 여부를 확인한 뒤 구버전을 설치하십시오.

추가 패키지가 필요 없는 Python 3 CLI(`scripts/vise-manage.py`, `vise-manage.ps1` 또는 `vise-manage.sh`로 실행)로 VISE를 설치하고 러너 상태와 `vise.log`를 진단합니다. 플러그인과 스크립트 전환, 새 모드 생성, 1.0.2.1 네이티브 및 에셋 오프라인 검색(`lookup`), Luau 엄격 검사(`validate`)도 지원합니다. [설치 CLI](docs/installer-cli.md)와 [시작 안내](docs/getting-started.md)를 참고하세요.

```powershell
# Windows (VODKA / LarpCity / DILIH / ReVIctory) 설치 미리보기, 설치, 진단, 오프라인 함수 검색
.\scripts\vise-manage.ps1 install  --target "F:\gta6\VODKA" --bundle .\VISE-Runner-Bundle-0.6.0-windows-x64.zip --dry-run
.\scripts\vise-manage.ps1 install  --target "F:\gta6\VODKA" --bundle .\VISE-Runner-Bundle-0.6.0-windows-x64.zip
.\scripts\vise-manage.ps1 doctor   --target "F:\gta6\VODKA"
.\scripts\vise-manage.ps1 lookup   SET_PLAYER_WANTED_LEVEL
.\scripts\vise-manage.ps1 validate --strict --check
```

```bash
# Linux (PengVIn / xmem / Linux Vesper) 압축 패키지 설치, 진단, 실행
./scripts/vise-manage.sh install --target /opt/xmem --bundle ./VISE-Linux-Runner-Bundle-0.6.0-linux-x64.tar.gz
./scripts/vise-manage.sh doctor  --target /opt/xmem
LD_PRELOAD=/opt/xmem/libvise_core.so /opt/xmem/xmem --game /path/to/game_scarlett_master.exe
```

---

## 모드 만들기

> **처음 모드를 만든다면** [5분 모드 제작 입문](docs/modder-quickstart.md)부터 시작하세요. `--with-vscode`로 작업 폴더를 만들고 격리된 `require()`로 `scripts/lib/`를 재사용해 `vise-menu`에 직접 만든 조작 항목을 넣을 수 있습니다. 버전별 변경과 ABI 추가 사항은 [변경 이력](CHANGELOG.md)에서 확인하세요.

### 명령 하나로 모드 뼈대 만들기 (C++20 / C11 / Luau)

[PowerShell](scripts/create-vise-mod.ps1), [Bash](scripts/create-vise-mod.sh) 또는 `vise-manage new-mod --with-vscode`로 바로 빌드할 수 있는 C++20 또는 C11 모드나 VS Code `luau-lsp`가 설정된 Luau 모드를 생성합니다.

```powershell
# Windows PowerShell에서 -Language cpp | c | luau 지원
.\scripts\create-vise-mod.ps1 -Name MyMod -Language cpp -OutDir .\my-mod -Author "YourName"
.\scripts\create-vise-mod.ps1 -Name MyLuauMod -Language luau -OutDir .\my-luau-mod -Author "YourName"
```

```bash
# Linux Bash에서 --lang cpp | c | luau 지원
./scripts/create-vise-mod.sh --name MyMod --lang cpp --out ./my-mod --author "YourName"
./scripts/create-vise-mod.sh --name MyLuauMod --lang luau --out ./my-luau-mod --author "YourName"
```

### Luau 스크립트 (실시간 새로고침, `require()`, `vise.menu` 및 검증된 스크립트 27개 이상)

Windows(`vise-luau.asi`, `KERNEL32.dll`만 사용)나 Linux(`libvise-luau.so`)의 `scripts/`에 `.luau` 파일을 넣으세요. 편집이 끝난 뒤 다음 틱에 다시 불러오며 문법 오류와 실행 오류는 스크립트별로 격리합니다. [Luau 모드 예제집](docs/luau-cookbook.md)에 1.0.2.1용 예제가 있습니다. [권장 설정](sdk/vscode/settings.recommended.json)과 [코드 조각](sdk/vscode/)을 복사하거나 `vise-manage new-mod`에 `--with-vscode`를 주면 [형식 정의](sdk/luau/vise.d.luau)에 포함된 네이티브 함수 6,829개에 `luau-lsp` 자동 완성을 쓸 수 있습니다. 실행 전에는 다음 명령으로 정적 검사를 진행하세요.

```bash
python scripts/validate-luau-scripts.py --strict --check
```

[`scripts/lib/`](scripts/lib/)에는 `require()`로 쓸 수 있는 표준 모듈 6개(`vise_helpers.luau`, `math_helpers.luau`, `vehicle_helpers.luau`, `menu_bridge.luau`, `prompt_helpers.luau`, `list_menu_helpers.luau`)가 있습니다. 엄격 검사를 통과한 `.luau` 예제 27개 이상의 [전체 단축키 표](scripts/examples/README.md)와 아래 예제를 참고하세요.
- [`leonida_tour.luau`](scripts/examples/leonida_tour.luau) · `vise.storage`에 상태를 저장하고 `vise.events`로 소식을 보내며 1.0.2.1에서 확인한 Leonida 명소 10곳을 안내합니다.
- [`stunt_vehicle_plus.luau`](scripts/examples/stunt_vehicle_plus.luau) · 로켓 부스트, 차량 점프, 즉시 바로 세우기, 타이어 6개 수리와 사이렌 및 상향등 연출을 제공합니다.
- [`storm_director.luau`](scripts/examples/storm_director.luau) · Vice Coast 허리케인과 파도(보퍼트 0~12)를 조절하며 해안에서는 `leonida_tour:arrived`와 연동합니다.
- [`gravity_sandbox.luau`](scripts/examples/gravity_sandbox.luau) · 카메라 조준점에 중력 우물을 만들고 무중력 부양과 불릿 타임을 적용합니다 (`GET_GAMEPLAY_CAM_ROT`은 라디안).
- [`native_inspector.luau`](scripts/examples/native_inspector.luau) · 대상, 좌표, 방향, 모델, 주인공을 실시간으로 확인하며 JSON 북마크와 `"inspector:snapshot"` 이벤트를 지원합니다.
- [`protagonist_switcher.luau`](scripts/examples/protagonist_switcher.luau) · `PLAYER::_CHANGE_PLAYER_TO_PED`를 사용해 TLS 충돌을 피하는 A 방식으로 Jason과 Lucia를 동기 전환합니다.
- 그 밖의 예제로 [`super_powers.luau`](scripts/examples/super_powers.luau), [`session_logger_hud.luau`](scripts/examples/session_logger_hud.luau), [`freecam.luau`](scripts/examples/freecam.luau), [`chaos_guns.luau`](scripts/examples/chaos_guns.luau), [`world_director.luau`](scripts/examples/world_director.luau), [`vehicle_sandbox.luau`](scripts/examples/vehicle_sandbox.luau), [`ped_companions.luau`](scripts/examples/ped_companions.luau), [`vise_trainer.luau`](scripts/examples/vise_trainer.luau), [`custom_hud_example.luau`](scripts/examples/custom_hud_example.luau), [`heartbeat.luau`](scripts/examples/heartbeat.luau), [`state_machine.luau`](scripts/examples/state_machine.luau)가 있습니다.

```lua
if not vise.native.available() then
    vise.log("natives unavailable; running offline")
    return
end

vise.on_tick(function()
    if vise.input.just_pressed("F8") then
        local ok_h, h = pcall(vise.native.call, "CLOCK::GET_CLOCK_HOURS", "->i32")
        local ok_m, m = pcall(vise.native.call, "CLOCK::GET_CLOCK_MINUTES", "->i32")
        if ok_h and ok_m then
            local next_h = (h + 2) % 24
            pcall(vise.native.call, "CLOCK::SET_CLOCK_TIME", "i32,i32,i32,b->", next_h, m, 0, false)
            vise.storage.set("last_hour", next_h)
            vise.events.emit("clock:advanced", { hour = next_h, minute = m })
            vise.log(string.format("Clock -> %02d:%02d", next_h, m))
        end
    end
end)
```

### 네이티브 C++20 플러그인 (`.asi` / `.so`, `<vise_game.hpp>` 및 `<vise_natives.hpp>`)

[C/C++ SDK 입문](docs/sdk-quickstart.md)을 따라가거나 `create-vise-mod`로 시작하세요. 독립적인 C++20 예제인 [네이티브 모드](examples/cpp-native-mod/)와 [정보 HUD](examples/cpp-telemetry-hud/)도 제공합니다. 헤더 전용 [`<vise_game.hpp>`](sdk/include/vise_game.hpp)에서 다음 클래스를 사용합니다. `Protagonist`, `Player`, `Ped`, `Entity`, `Vehicle`, `Fire`, `Audio`, `Object`, `Graphics`, `Camera`, `Map`, `Streaming`, `Weapon`, `Inventory`, `Water`, `Clock`, `World`, `Task`.

```cpp
#include <vise_game.hpp>

namespace {

vise::Host g_host(nullptr);
vise_handle_t g_tick{};

void VISE_CALL on_tick(void*, double)
{
    const vise::game::NativeInvoker inv(g_host);
    if (!inv.ready())
        return;

    const auto player = vise::game::Player::local(inv);
    if (const auto veh = player.current_vehicle(); veh.valid()) {
        veh.add_mod_item("NITROUS_BOOST_BASIC"); // 1.0.2.1 해시 기반 개조소
        veh.repair();
    }
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;
    if (!api.has_capability("script_tick"))
        return VISE_ERR_NOT_SUPPORTED;
    if (const auto status = vise::fill_info(info, "example-asi", "0.2.0", "author");
        status != VISE_OK)
        return status;
    if (const auto status = api.register_tick(&on_tick, nullptr, &g_tick);
        status != VISE_OK)
        return status;

    g_host = api;
    g_host.log(VISE_LOG_INFO, "example-asi loaded");
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    if (g_host.get() != host)
        return;
    g_host.unregister_tick(g_tick);
    g_host = vise::Host(nullptr);
}
```

<details>
<summary><strong>순수 C11 플러그인 예제</strong></summary>

```c
#include <vise.h>
#include <string.h>

static const vise_host_api_v1 *g_host;
static vise_handle_t g_tick;

static vise_str_view_t str_view(const char *s)
{
    const vise_str_view_t v = {s, strlen(s)};
    return v;
}

static void VISE_CALL on_tick(void *user, double dt_seconds)
{
    (void)user;
    if (dt_seconds > 0.0)
        g_host->log(g_host->ctx, VISE_LOG_INFO, str_view("c11 tick"));
}

VISE_PLUGIN_ENTRY(const vise_host_api_v1 *host, vise_plugin_info_v1 *info)
{
    vise_status_t status;
    if (!vise_host_compatible(host))
        return VISE_ERR_ABI_MISMATCH;
    if (!info || !host->log || !host->register_tick || !host->unregister_tick)
        return VISE_ERR_INVALID_ARG;

    status = host->register_tick(host->ctx, on_tick, NULL, &g_tick);
    if (status != VISE_OK)
        return status;

    *info = (vise_plugin_info_v1){
        sizeof(*info), VISE_ABI_MAJOR, VISE_ABI_MINOR,
        str_view("example-c11"), str_view("0.2.0"), str_view("author")
    };
    g_host = host;
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1 *host)
{
    if (!g_host || host != g_host)
        return;
    host->unregister_tick(host->ctx, g_tick);
    g_host = NULL;
}
```

</details>

---

## 빌드 및 테스트

**Windows x64**에는 Visual Studio 2022(`MSVC 19.44+`), CMake `3.24+`가 필요합니다.
**Linux x64**에는 C++20을 지원하는 GCC `11+` 또는 Clang `14+`와 CMake `3.24+`가 필요합니다.

```powershell
# Windows x64 전체 구성 (코어, 어댑터, 호스트, vise-menu.asi, Luau, DX12 오버레이)
cmake -S . -B build -A x64 `
  -DVISE_BUILD_HOSTS=ON `
  -DVISE_BUILD_PLUGINS=ON `
  -DVISE_BUILD_ADAPTERS=ON `
  -DVISE_BUILD_LUAU_TESTS=ON `
  -DVISE_BUILD_LUAU_PLUGIN=ON `
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON

# Release 빌드와 오프라인, ABI, 퍼징 및 단위 테스트 152개 실행
cmake --build build --config Release --parallel 4
ctest --test-dir build -C Release --output-on-failure --no-tests=error

# 저장소 무결성 검사, Python 검증기, 프로파일러 및 CLI 단위 테스트
python scripts/check-repo-integrity.py
python scripts/validate-luau-scripts.py --strict --check
python scripts/test-validate-luau.py
python scripts/test-luau-prof.py
python scripts/test-vise-manage.py
```

```bash
# Linux x64 네이티브 libvise_core.so (LD_PRELOAD), libvise-luau.so, 오프라인 호스트와 Linux 및 Luau CTest 빌드
cmake -S . -B build-linux -DCMAKE_BUILD_TYPE=Release \
  -DVISE_BUILD_HOSTS=ON -DVISE_BUILD_PLUGINS=ON -DVISE_BUILD_ADAPTERS=ON \
  -DVISE_BUILD_LUAU_PLUGIN=ON -DVISE_BUILD_LUAU_TESTS=ON \
  -DCMAKE_COMPILE_WARNING_AS_ERROR=ON
cmake --build build-linux --parallel 4
ctest --test-dir build-linux --output-on-failure --no-tests=error
```

<details>
<summary><strong>러너에 배치하기, CMake 옵션, 독립 패키징 및 SDK 설치</strong></summary>

#### 호환되는 Windows x64 러너 폴더에 VISE 배치

```powershell
# 설치 목록을 기록하고 되돌릴 수 있도록 xinput1_4.dll, vise_core.dll, 프로필, vise-menu.asi, vise-luau.asi, 스크립트 복사
powershell -ExecutionPolicy Bypass -File ./scripts/stage-victory-test.ps1 `
  -StageDir "F:\path\to\runner" -BuildDir build -Config Release -IncludeLuau -IncludeMenu

# VISE가 배치한 파일만 제거
powershell -ExecutionPolicy Bypass -File ./scripts/stage-victory-test.ps1 `
  -StageDir "F:\path\to\runner" -Clean
```

#### CMake 옵션

| 옵션 | 기본값 | 설명 |
| :--- | :---: | :--- |
| `VISE_BUILD_CORE` | `OFF` | 정적 라이브러리 `vise::offline_core`와 Windows용 `vise::dx12_overlay` 빌드 |
| `VISE_BUILD_HOSTS` | `OFF` | 오프라인 테스트 호스트, CTest 모음 및 Windows DX12 테스트 환경 빌드 |
| `VISE_BUILD_PLUGINS` | `OFF` | 네이티브 플러그인 빌드 (Windows에서는 `hello.asi`, `vise-menu.asi`) |
| `VISE_BUILD_MENU_PLUGIN` | `ON` (Win) | 독립 구현한 `vise-menu.asi` 트레이너, 단위 테스트 및 미리보기 CLI 빌드 (`VISE_BUILD_PLUGINS` 필요) |
| `VISE_BUILD_VFS_PLUGIN` | `ON` | 2단계 개별 파일 VFS와 `mods/stream/` 플러그인 빌드 (`vise-vfs.asi`, `VISE_BUILD_PLUGINS` 필요) |
| `VISE_BUILD_MNK_PLUGIN` | `ON` | PC 마우스 및 키보드 가상 게임패드 플러그인 빌드 (`vise-mnk.asi`, `VISE_BUILD_PLUGINS` 필요) |
| `VISE_BUILD_TEXTURES_PLUGIN` | `ON` (Win) | 런타임 텍스처 추가 플러그인 빌드 (`vise-textures.asi`, `VISE_BUILD_PLUGINS` 필요) |
| `VISE_BUILD_ADAPTERS` | `OFF` | Windows `xinput1_4.dll` 프록시와 `vise_core.dll` 또는 Linux `libvise_core.so`(`LD_PRELOAD`) 빌드 |
| `VISE_BUILD_LUAU_PLUGIN` | `OFF` | Windows `vise-luau.asi` 또는 Linux `libvise-luau.so`, 오프라인 CLI 호스트와 CPack ZIP 구성 빌드 |
| `VISE_BUILD_LUAU_TESTS` | `OFF` | Windows와 Linux에서 해시로 버전을 고정한 Luau `0.748` 오프라인 테스트 활성화 (`VISE_BUILD_HOSTS` 필요) |
| `VISE_ENABLE_IMGUI_OVERLAY` | `ON` (Win) | Dear ImGui `v1.91.6` 선택형 DX12 오버레이 렌더러를 `vise::dx12_overlay`에 포함 |

#### 배포용 압축 파일 생성 및 검증

```powershell
# 오프라인 Luau 및 SDK 독립 ZIP (KERNEL32.dll만 정적으로 가져오는 바이너리)
cpack --config build/CPackConfig.cmake -C Release -B build/dist
./scripts/verify-offline-luau-package.ps1 `
  -Archive build/dist/VISE-Offline-Luau-0.1.0-windows-x64.zip `
  -BuiltPlugin build/plugins/luau/Release/vise-luau.asi `
  -BuiltDemo build/hosts/offline-demo/Release/vise-offline-demo.exe `
  -BuiltSdkHost build/hosts/offline-demo/Release/vise-sdk-host.exe

# Windows 러너용 ZIP (1.0.2.1 네이티브 함수 6,829개 목록, vise-menu.asi, Luau 스크립트 포함)
powershell -ExecutionPolicy Bypass -File ./scripts/package-runner-bundle.ps1 -BuildDir build -Config Release
```

```bash
# Linux 러너용 압축 파일 (libvise_core.so, libvise-luau.so, 프로필, 스크립트)
./scripts/package-linux-bundle.sh --build-dir build-linux
```

#### 헤더 전용 SDK 설치 (`find_package(VISE 0.1 CONFIG REQUIRED)`)

```powershell
cmake -S . -B build/sdk
cmake --install build/sdk --prefix "C:/path/to/VISE-SDK"
```

</details>

---

## 저장소 구조

<details>
<summary><strong>저장소 폴더 보기 (<code>sdk/</code>, <code>core/</code>, <code>compat/</code>, <code>plugins/</code>, <code>scripts/</code>, <code>docs/</code>)</strong></summary>

| 경로 | 용도 |
| :--- | :--- |
| [`sdk/`](sdk/) | 공개 C11 ABI 1.7(`vise.h`), C++20 래퍼(`vise.hpp`), 네이티브 함수 6,829개(`vise_natives.hpp`), 상위 C++20 SDK(`vise_game.hpp`, `vise_story.hpp`), ViceHook/SHVI 이전 헤더(`sdk/compat/`), Luau LSP 형식(`sdk/luau/vise.d.luau`), VS Code 도구(`sdk/vscode/`), CMake 패키지 설정 |
| [`core/`](core/) | 정적 `vise::offline_core`(스캐너, 인라인 후크, 128B AVX2 반환 버퍼, `vise.ini`, 네이티브 레지스트리와 호출 추적, Win32 파이버, Windows SEH 및 Linux POSIX 오류 보호와 충돌 진단), DX12 `Present1`/`ResizeBuffers1` ImGui 오버레이, `vise_core.dll` |
| [`compat/`](compat/) | 독립 구현한 MIT ViceHook(`ViceHook.dll`, 외부 로더와 공존)과 ScriptHook-VI(ABI 1.0~1.14) 호환 계층 및 부하 테스트 |
| [`adapters/`](adapters/) | Windows `xinput1_4.dll` 프록시(`adapters/xinput1_4/`), Linux `LD_PRELOAD` 런타임 `libvise_core.so`(`adapters/linux_preload/`) |
| [`plugins/vise-menu/`](plugins/vise-menu/) | MIT 내장 트레이너(`vise-menu.asi`, `KERNEL32.dll`만 정적으로 사용). 차량 402종(경찰, 서비스, 군용 73종 포함)과 내 차고, 무기 117종, 훈련 및 체력 관리, 샌드박스 기능 17종, 저장한 소품 세트, 스토리 진행(임무 220개, 단계 266개, 스테이지 105개), 저장 보호, 애니메이션, 조작성, 드리프트, 차체 자세, 자유 카메라와 사진 모드, 성능 분석, 10개 언어와 `plugins/locales/`, DualSense SDL3 안내, 무작위 복장, 자금, 실시간 정보 HUD 및 Luau 관리자 |
| [`plugins/vise-console/`](plugins/vise-console/) | 게임 내 네이티브 콘솔(`vise-console.asi`, `~`). 6,829개 함수의 Tab 자동 완성, 동적 변수 `me`/`veh`/`pos`/`$last`, 형식별 인수 변환, `find`, `hash`, 오류 보호가 적용된 `peek` |
| [`plugins/luau/`](plugins/luau/) | 실행 범위가 제한된 Luau 0.748 플러그인(Windows `vise-luau.asi`, Linux `libvise-luau.so`). `vise.hot`, `vise.exports`, `vise.time`, `vise.spawn`, `vise.audio.play_at`, `vise.gameui`, `vise.events`, `vise.storage`, `vise.input`, `vise.native`, `vise.ui`, 편집 후 자동 새로고침 |
| [`plugins/vise-vfs/`](plugins/vise-vfs/) | 시작 시 연결하는 2단계 VFS 및 스트리밍 로더(`vise-vfs.asi`). 1단계 `mods/<mount>/<path>` 가상 경로 변경(`fiDevice`), 2단계 `mods/stream/` RAGE9 파일 교체와 `addon/` 모델 등록. `.rpf` 복사 불필요 |
| [`plugins/vise-mnk/`](plugins/vise-mnk/) | PC 마우스와 키보드 플러그인(`vise-mnk.asi`). `SDL3.dll`과 `xinput1_4.dll` 가상 게임패드 연결, 기본 입력 지원 러너와 실제 컨트롤러 사용 시 자동 대기, `F2` 시점 고정, 메뉴에서 실시간 조정(`plugins/vise-mnk.ini`) |
| [`plugins/vise-textures/`](plugins/vise-textures/) | 텍스처 추가 플러그인(`vise-textures.asi`). `mods/textures/`의 `.dgtex`를 읽고 게임의 DirectStorage 대기열에서 텍스처 풀에 추가하거나 교체할 레코드와 픽셀을 제공합니다. 원본 파일을 수정하지 않습니다. |
| [`plugins/hello-asi/`](plugins/hello-asi/) | 최소 구성 네이티브 `.asi` 플러그인 예제 |
| [`examples/`](examples/) | 독립 C++20 모드 예제와 ViceHook/SHVI 호환 샘플 · [`examples/cpp-native-mod/`](examples/cpp-native-mod/), [`examples/cpp-telemetry-hud/`](examples/cpp-telemetry-hud/), [`examples/cpp-fiber-hud-mod/`](examples/cpp-fiber-hud-mod/), [`examples/cpp-hook-mod/`](examples/cpp-hook-mod/), [`examples/cpp-v032-messenger/`](examples/cpp-v032-messenger/) |
| [`profiles/`](profiles/) | 빌드별 JSON 프로필(`1.0.2.1.json`)과 동기화한 네이티브 함수 6,829개 목록(`natives.1.0.2.1.json`) |
| [`hosts/`](hosts/) | 오프라인 기본 동작 검사 호스트, Luau 테스트 실행기 `vise-mod-test`, CTest 152개, `vise-offline-demo`, `vise-sdk-host`, 독립 DX12 테스트 환경 |
| [`scripts/`](scripts/) | `vise-manage.{py,ps1,sh}` CLI, `Install-VISE.cmd`, `Install-VISE.sh`, `stream-prop/`, `stream-texture/`, `create-vise-mod.{ps1,sh}`, `validate-luau-scripts.py`, `check-repo-integrity.py`, [표준 라이브러리](scripts/lib/)와 엄격 검사를 통과한 [Luau 예제 85개](scripts/examples/) |
| [`site/`](site/) | GitHub Pages 개발자 포털. 네이티브 함수 6,829개 검색, 무명 함수 648개, 프레임워크 및 호환성 탐색, 에셋, 차량, 무기, 지도와 ECS 표 |
| [`docs/`](docs/) | 설치 및 모드 제작 입문, ABI 1.7과 후크, 네이티브 콘솔과 호출 추적, ViceHook/SHVI 호환 및 이전, 소환 처리, 게임 라이브러리, 모드 테스트, 게임 UI, 휴대폰, 지도, 라디오, `ragetools` ABI 전수 비교, GTA VI ECS 및 하위 시스템 심층 분석 13건 |

</details>

## 문서

### 입문 및 모드 제작 안내

| 대상 | 안내서 | 주요 내용 |
| :--- | :--- | :--- |
| **마우스와 키보드 사용자** | [PC 조작법](docs/mnk-controls.md) | 러너별 `vise-mnk.asi` 키 지정, 조준 감도와 데드존, `X` QTE 수정, `plugins/vise-mnk.ini` |
| **에셋 제작자** | [런타임 VFS 및 스트리밍](docs/vfs-modding-guide.md) | 1단계 `mods/<mount>/` 경로 교체와 2단계 `mods/stream/` 개별 파일 스트리밍 |
| **Luau 개발자** | [Luau 모드 예제집](docs/luau-cookbook.md) | 실시간 갱신, 안전한 1.0.2.1 함수 호출, `menu_bridge` 하위 메뉴, 타이머, 패키징 |
| **에셋 및 Luau 제작자** | [사용자 소품](docs/custom-props.md) | `scripts/stream-prop`으로 OBJ를 `mods/stream/addon/`용 모델로 만들고 `body_prop`으로 NPC의 가슴이나 원하는 뼈에 고정 |
| **텍스처 제작자** | [사용자 텍스처](docs/custom-textures.md) | `scripts/stream-texture`로 PNG와 템플릿에서 `.dgtex`를 만들고 복제한 `.zdr` 슬롯에 연결. `vise-textures.asi`가 `mods/textures/`에서 제공 |
| **차량 제작자** | [Vehicle Forge 애드온](docs/vehicle-addons.md) | [Vehicle Forge](https://github.com/zexrox/vehicle-forge)로 만든 GLB/glTF 차량 설치 및 소환, 시작 VFS와 `vise-vfs` 탐색, 애드온 차량 페이지 |
| **Luau 개발자** | [모드 테스트](docs/mod-testing.md) | `vise-manage test`로 가상 게임 환경에서 오프라인 테스트, 모드 저장소용 GitHub 검사 |
| **C/C++ 플러그인 개발자** | [C/C++ SDK 입문](docs/sdk-quickstart.md) | C11/C++20 ABI 1.7, `find_package(VISE)`, `vise-sdk-host`, `<vise_game.hpp>`, `vise_menu_ext_v1`, `register_hook` |
| **분석 및 디버깅** | [네이티브 콘솔](docs/native-console.md) 및 [실시간 호출 추적기](docs/native-tracer.md) | `~` 콘솔에서 함수 6,829개 사용, 메모리 `peek`, `unnamed_only` 추적과 `.jsonl` 출력 |
| **모드 이전** | [ViceHook 및 SHVI 호환](docs/compat-layer.md) 및 [이전 안내](docs/migrating-to-vise.md) | `.asi`/`.so` 호환, 외부 `ViceHook.dll` 공존 및 한 장으로 보는 C++ 이전 방법 |
| **런처 개발자** | [런처 및 모드 관리자 연동](docs/launcher-integration.md) | `vise-bundle.json`, `Install-VISE.cmd`, `vise-manage.py --json`, 러너 폴더 탐색 |

- [5분 모드 제작 입문](docs/modder-quickstart.md) · `--with-vscode`로 시작하고 `require()`로 `scripts/lib/`를 불러오는 방법, `vise.ini` 설정과 `vise-menu` 하위 메뉴 추가
- [변경 이력](CHANGELOG.md) · 전체 버전 이력과 배포 일정
- [시작 안내](docs/getting-started.md) · Windows와 Linux 설치(`vise-manage` 또는 직접 복사), 키보드와 Xbox/DualSense 메뉴 조작, Luau 실행 및 검사, 첫 모드 만들기
- [릴리스 노트 (`v0.6.0`)](docs/releases/v0.6.0.md), [(`v0.5.2`)](docs/releases/v0.5.2.md), [(`v0.5.0`)](docs/releases/v0.5.0.md), [(`v0.4.0`)](docs/releases/v0.4.0.md), [(`v0.3.2`)](docs/releases/v0.3.2.md), [(`v0.3.1`)](docs/releases/v0.3.1.md), [(`v0.3.0`)](docs/releases/v0.3.0.md), [(`v0.2.0`)](docs/releases/v0.2.0.md) · Kerosene 호환과 트레이너 선택, PengVIn과 `Install-VISE.sh`, 스토리 진행, 차고, 소품 세트, 샌드박스 기능, ABI 1.7 콘솔 로그, `game_tick = frame`, `stream-prop`, 여러 페이지의 휴대폰 앱과 지도 필터, DX12/VFS/메뉴 수정
- [소환 처리 (`vise.spawn.*`)](docs/spawn-intercept.md), [게임 라이브러리](docs/gameplay-libs.md), [GPS 경로](docs/gps-route.md), [모드 개발 도구](docs/modder-dx.md) · 오류를 격리하는 NPC 및 차량 소환 후크, `world_nav`/`mission_flow`/`npc_director`, `VISE::_START_GPS_ROUTE`, 모드별 성능 분석과 `debug_draw`
- [모드 제작 안내](docs/modding-guide.md) · 명령 하나로 모드 생성, Luau API(`require`/`menu`/`events`/`storage`/`input`/`stats`/`native`/`ui`), VS Code 도구(`sdk/vscode/`), 정적 검사기, C++20 `<vise_game.hpp>`와 C11 모드, GTA VI 1.0.2.1 주의 사항, `vise.ini`와 충돌 진단
- [설치, 진단 및 모드 관리 CLI (`vise-manage`)](docs/installer-cli.md) · `install`, `doctor`, `diff`, `plugins`, `scripts`, `mods`, `toggle`, `mnk`, `new-mod`, `lookup`, `validate` 및 `--json` 자동화 형식
- [VISE 메뉴 (`vise-menu.asi`)](plugins/vise-menu/README.md) · 조작법, 테마, 메뉴 구조, 빌드 및 테스트 명령
- [개별 파일 VFS와 스트리밍 교체 로더 (`vise-vfs.asi`)](plugins/vise-vfs/README.md) · 1단계 `mods/<mount>/<path>` 경로 교체, 2단계 `mods/stream/` 개별 파일 교체 및 애드온 에셋 등록. `.rpf` 복사 불필요
- [Vehicle Forge 차량 애드온](docs/vehicle-addons.md) · 사용자 GLB/glTF 차량 설치와 소환, 시작 VFS 규약, `vise-vfs` 탐색, 애드온 차량 페이지와 Luau 검색
- [Luau 모드 입문 팩 및 보조 라이브러리](scripts/examples/README.md) · [`scripts/lib/`](scripts/lib/) 표준 라이브러리, `.luau` 예제 모드와 단축키
- [게임 UI 참고 자료 (`vise_gameui_api_v1` / `vise.gameui`)](docs/ui/README.md) · HUD 알림, 안내, 그림, 경고 화면, 일시 정지 및 설정 항목, 휴대폰 배경과 앱, 라디오 휠
- [게임 함수 후크 (C ABI 1.6)](docs/hooks.md) · `register_hook` / `unregister_hook`, 이미지 오프셋 기반 C/C++ 함수 연결, 예상 바이트 확인과 자동 해제
- [C++20 게임 함수 후크 예제](examples/cpp-hook-mod/README.md) · `MISC::GET_GAME_TIMER` 호출 횟수를 세는 독립 `.asi`
- [C++20 네이티브 모드 템플릿](examples/cpp-native-mod/README.md) · `<vise_game.hpp>`와 `<vise_natives.hpp>`를 쓰는 독립 `.asi`
- [C++20 정보 HUD 예제](examples/cpp-telemetry-hud/README.md) · ImGui 없이 라디안을 방위로 환산하고 Leonida 지역을 표시하는 HUD와 단위 테스트
- [C++20 휴대폰 메신저 예제](examples/cpp-v032-messenger/README.md) · `VISE::_ADD_TEXT_MESSAGE`와 `vise_menu_ext_v1`을 연동한 독립 플러그인
- [Linux 러너 호환 안내 (`PengVIn` / `LD_PRELOAD`)](docs/linux-runner-guide.md) · `Install-VISE.sh`, PengVIn Proton과 네이티브 ELF 설정, Linux x86_64(PengVIn, xmem, Linux Vesper)용 `libvise_core.so`와 `libvise-luau.so` 빌드 및 실행

### GTA VI `1.0.2.1` 역공학 및 네이티브 목록 (심층 분석 문서 13개)
- [GTA VI 1.0.2.1 ECS 및 엔진 구조](docs/architecture/gta6-scarlett-ecs-reference.md) · `scrThread` VM(`0x03DE2550`), 고정 도메인 접근자 494개(ID 159개), 다형 접근자 357개(전역 ID 68개), MM3-64와 JOAAT32, 비동기 차량 생성, 인벤토리와 지갑 및 무기 처리
- [GTA VI 1.0.2.1 ABI 종합 비교 (`ragetools/vi-natives`)](docs/ragetools-diff-report.md) · 네임스페이스 58개에서 6,829개 전수 검토. 중복을 제거한 차이 1,051건에 충돌 및 오버플로 위험 55건, 64비트 해시 수정 119건, 동작 없는 함수 및 상수 스텁 109건이 포함되며 `signature-differs` 11건은 모두 해결
- [자동으로 가져올 수 있는 `vi-natives` ABI 패치 (`ragetools-pr-patches.json`)](docs/ragetools-pr-patches.json) · [내보내기 스크립트](scripts/export-vi-natives-patch.py)로 생성한 재현 가능한 `vise.vi-natives-abi-audit.v1` JSON 목록
- [바이너리로 확인한 무명 함수 648개](docs/re-deep/discovered-unnamed-natives.md) · 1차 349개(높음 244, 중간 105), [2차](docs/re-deep/discovered-unnamed-natives-pass2.md) 110개(높음 86, 중간 24), [3차](docs/re-deep/discovered-unnamed-natives-pass3.md) 189개(높음 97, 중간 92) 및 [v0.3 승격 후보](docs/re-deep/promotion-candidates-v0.3.md)
- [심층 분석 1. NPC, 차량 329종과 Leonida 지도](docs/re-deep/scarlett-1.0.2.1-assets.md) · 등급 25개, 동작하지 않는 `SET_PLAYER_MODEL` 순환 버퍼, `PED::_CREATE_PED_OUTFIT` 및 지도 범위(`X ∈ [-10156, +4712], Y ∈ [-8574, +10742]`)
- [심층 분석 2. Jason과 Lucia 전환, `PersChar`와 차량 개조소](docs/re-deep/player-swap-and-mods-1.0.2.1.md) · 전환 핵심부(`0x01EBA830`), A/B 방식, `scriptResourceId = -1` 충돌 주의점과 `CVehicleModComponent` 오프셋 힙 목록
- [심층 분석 3. 폭발, 라디오, 무기와 탄약](docs/re-deep/explosions-radio-weapons-1.0.2.1.md) · `eExplosionTag` 69개(이중 해시 검증 59개), 7셀 `FIRE::ADD_EXPLOSION`, `RadioGenre` 79개, JOAAT32 `AUDIO::` API, 무기 및 탄약 레지스트리
- [심층 분석 4. 시간대 필터, AnimPostFX, 실내, IPL과 소품](docs/re-deep/interiors-props-timecycles-1.0.2.1.md) · 시간대 해시 17개, 효과 해시 39개, `INTERIOR::` 함수 27개 전체, 64비트 MM3-64 IPL과 `OBJECT::CREATE_OBJECT`의 `+0x28` 패딩
- [심층 분석 5. 지명수배, 경찰 출동과 샌드박스 ABI](docs/re-deep/law-peds-world-1.0.2.1.md) · 수배 0~6단계(`CPedECS_C4A`, `CIncident`), 캐릭터 핸들 기반 `PLAYER::` 수배 ABI, `DispatchType` 14개(K9/도보/비행기), `PED::SET_PED_ARMOUR` 만료 시간과 6개 부위 방탄복, 잠금 없는 `alignas(16)` 지면 높이
- [심층 분석 6. 카메라, HUD, 블립, 웨이포인트와 스트리밍](docs/re-deep/cam-hud-streaming-1.0.2.1.md) · `CAMERA::`/`MAP::`/`HUD::`/`STREAMING::` 함수 100개, 회전 라디안과 시야각 1~130도, `SET_CAM_COORD`/`ROT`의 변경 표시, `HUD::_SET_NEW_WAYPOINT_AT_COORD`의 `f32` 처리 및 `NEW_LOAD_SCENE_STOP` 명칭 문제
- [심층 분석 7. 차량 물리, 조작성, 니트로, 연료, 문, 창문과 조명](docs/re-deep/vehicle-physics-controls-1.0.2.1.md) · `VEHICLE::` 함수 90개, 엔진과 차체 및 연료 탱크 내구도와 오염도(0~1), `SET_VEHICLE_LIGHTS`의 1/2 제한, 다중 연료 탱크 및 `CVehicleECS_C12` 니트로, `parEnumData` 표 10개(`eVehicleClass` 0~29)
- [심층 분석 8. 인벤토리, 무기 슬롯, 자금과 전투 치트](docs/re-deep/inventory-weapons-combat-1.0.2.1.md) · `INVENTORY::` 함수 97개, 장총과 단총 각 2개 제한(`_SET_LONGARM_CARRY_LIMIT` 2~50), `MONEY::` 대신 쓰는 `PATHSET_PLAYER_CURRENCY*`, `CPlayerInfo+0x10A` 폭발탄과 소이탄, `SET_AMMO_IN_CLIP`의 `Guid*` 호환성, 받는 피해에만 적용되는 `_SET_TOTAL_PED_DAMAGE_MODIFIER`
- [심층 분석 9. 날씨, 바람, 물기, 시계와 바다](docs/re-deep/weather-time-water-1.0.2.1.md) · `MISC::` 함수 64개, 인수 7개인 `SET_WEATHER_TYPE`, 연결이 끊긴 `SET_RAIN`, 이름과 달리 물기를 바꾸는 `SET_WIND_DIRECTION`, 인수 4개인 `CLOCK::SET_CLOCK_TIME`(기본 하루 2시간), 보퍼트 파도(-1~12)와 Leonida 전체 수위
- [심층 분석 10. NPC 설정과 전투, 래그돌, Euphoria, 애니메이션 및 시나리오](docs/re-deep/ped-flags-anims-tasks-1.0.2.1.md) · `ePedScriptConfigFlags` 1,116개(6 안전벨트, 51 자리 이동 방지, 209 치명타 방지, 211 익사, 540 무한 스태미나), `SET_PED_RESET_FLAG`와 `TASK_PLAY_ANIM` 삭제, `eCombatAttributes` 163개, JOAAT32 애니메이션 사전과 동작 ABI 주의점
- [RAGE9 `fiDevice` VFS, `RawStreamer`와 `strPackfileManager` (1.0.2.1)](docs/re-deep/rage9-fidevice-vfs-1.0.2.1.md) · 1단계 `fiDevice::GetDevice` 및 81슬롯 `fiDeviceLocal` 가상 함수 표, 2단계 `RawStreamer::sm_Instance`와 `fiCollection`, `strPackfileManager::RegisterStreamingFile` 상대 가상 주소
- [옷장, NPC 모델 및 물체 소환기 (1.0.2.1)](docs/re-deep/wardrobe-ped-models-1.0.2.1.md) · 함수 36개 ABI, `g_RawPedPool` 및 `CModelInfo` 대상 목록, `COutfitManager` 프리셋과 아이템 및 키트, 작동하지 않는 `SET_PLAYER_MODEL` 버퍼 분석
- [네이티브 목록 동기화 (`ragetools/vi-natives`)](docs/ragetools-sync.md) · 동기화 순서, 신뢰도 등급, `vise_natives.hpp`와 `vise.d.luau`
- [디스어셈블리로 확인한 GTA VI 1.0.2.1 함수](docs/natives-verified-1.0.2.1.md) · [하위 시스템별 분석 문서 9개](docs/re-shards/)의 요약과 색인

### 프레임워크 내부 구조와 검증
- [게임 검증표 (`v0.6.0`)](docs/live-verification.md) · Windows(CNF-Larp, Larp, LarpCity, LARPSLOP, ReVIctory, Vesper, VIctory, Vodka) 및 Linux(xmem) 러너와 기능별 검증 결과
- [스토리 진행 및 저장 보호](docs/story-flow.md) · 스토리 단계 266개(이름 있는 임무 220개), `vise.story.*` 스크립트 API와 NPC 변신 중 저장 보호
- [네이티브 및 인터페이스 호출 (C ABI 1.1)](docs/natives-abi-1.1.md) · 기존 항목 뒤에 추가하는 함수 및 형식 지정 인터페이스 호출 규격과 JSON 함수 매핑
- [구조 개요](docs/architecture.md) · 프로세스 모델, 시작 순서, 프로필, 스크립트 스레드 후크와 오버레이 설계
- [C ABI 명세](docs/abi.md) · 버전 관리, 호출 규약, 진입과 종료 계약, 핸들 및 문자열 뷰
- [러너 연동 안내](docs/runner-integration.md) · `xinput1_4.dll` 배치, 매핑한 PE의 시작 과정, DX12 호스트와 되돌릴 수 있는 파일 배치
- [오프라인 코어 규약](core/README.md) · 세션 소유권, 코어 내부 동작, 오류 격리, DX12 오버레이 호스트 및 `vise_core.dll` 런타임
- [오프라인 테스트 호스트와 DX12 테스트 환경](hosts/README.md) · CTest 실행, 진단 환경, 오버레이 및 가상 함수 표 테스트, DX12 창
- [Luau 플러그인 및 Windows 데모](plugins/luau/README.md) · 시작 절차, 실시간 새로고침 동작, `WAIT` 제한과 외부 SDK 빌드
- [오프라인 릴리스 체크리스트](docs/offline-release-checklist.md) · Windows x64 배포 후보 패키지 검증 단계
- [기여 안내](CONTRIBUTING.md) · 로컬 작업 절차, 코딩 규칙 및 풀 리퀘스트 체크리스트

---

## 기여자 및 라이선스

- **reditec** ([SparkIV](https://github.com/reditec/SparkIV) & [OpenRage](https://github.com/reditec/openrage), MIT) · GTA VI 1.0.2.1 네이티브 핸들러와 RVA 표의 기초가 된 공개 연구입니다. VISE의 x64 분석 결과와 함께 사용했습니다.
- **zexrox** ([vise-forge](https://github.com/zexrox/vise-forge), MIT & [vehicle-forge](https://github.com/zexrox/vehicle-forge)) · 애드온 차량의 시작 VFS, 탐색, 소환 구조를 VISE에 기여했습니다. [Vehicle Forge 차량 애드온](docs/vehicle-addons.md)을 참고하세요.
- **ragetools** ([vi-natives](https://github.com/ragetools/vi-natives) & [rage.tools](https://rage.tools/#/gta6/natives)) · 바이너리에서 확인한 1.0.2.1 핸들러 6,829개의 표준 함수 이름, 네임스페이스와 신뢰도 정보를 맞추는 데 사용했습니다.
- **DeadlineEm** ([RAGE-Tools](https://github.com/Deadlineem/RAGE-Tools) & [ragetools.stt.to](https://ragetools.stt.to/)) · 최초 RAGE-Tools 프로젝트를 만들고 [`ragetools/vi-natives`](https://github.com/ragetools/vi-natives)와 함께 초기 GTA VI 네이티브 목록을 공개했습니다.
- **ikt32** ([GTAVMenuBase](https://github.com/ikt32/GTAVMenuBase), MIT) · 독립적으로 만든 [`vise-menu.asi`](plugins/vise-menu/)의 전통적인 GTA 상호작용 메뉴 비율과 조작 방식을 참고했습니다.
- **ACDevkit** ([Kerosene](https://github.com/ACDevkit/Kerosene) & [ViceHook](https://github.com/ACDevkit/ViceHook), MIT) · NPC 모델 변경의 TLS 작업 토큰 기반 비동기 소환 방식을 참고했습니다. 훈련 및 체력 관리와 샌드박스 기능은 MIT 라이선스에 따라 VISE 메뉴로 옮겼습니다.
- **joeplenty** ([menyoo-dx12](https://github.com/joeplenty/menyoo-dx12), MIT) · 물체 소환기에 쓰는 `g_ObjectPool`(`0x0ABBE2E8`)의 AABB 기반 소품 크기 필터를 참고했습니다.
- **shyncf-source** ([gta6-runtime-hashes](https://github.com/shyncf-source/gta6-runtime-hashes)) · 1.0.2.1 실행 중 수집한 Leonida 주요 장소와 상점, 이름 해시, 레지스트리에서 확인한 NPC 시나리오 742개를 메뉴에 반영했습니다. 공식 `en-US` 이름은 1.0.2.1 텍스트 표에서 확인했습니다.
- **ApolloVulpez** ([QuicksilverVI](https://github.com/ApolloVulpez/QuicksilverVI), MIT) · 1.0.2.1에서 확인한 물리 적분기, 접촉 처리, 회전 복원, 충돌체 속도 상한, 애니메이션 시간 간격 후크를 빠른 달리기에 사용했습니다.
- **Dear ImGui** ([ocornut/imgui](https://github.com/ocornut/imgui), MIT) 및 **Luau** ([luau-lang/luau](https://github.com/luau-lang/luau), MIT) · 내장 UI 렌더링과 격리된 스크립트 실행 환경을 제공합니다.
- **커뮤니티** · 지원, 예제 스크립트 및 릴리스 소식은 [공식 VISE Fluxer 서버](https://fluxer.gg/qVj9nZUv)에서 확인하세요.
- VISE는 [MIT 라이선스](LICENSE)를 따르며 **오프라인 싱글 플레이 전용**입니다. 저장소에는 게임 바이너리, 에셋, 덤프, 키나 게임 실행용 호환 계층이 포함되지 않습니다. 게임은 정식으로 소유해야 합니다.

---

## 개발 후원

VISE는 MIT 라이선스로 무료 배포하는 오픈 소스 프로젝트입니다. 개발을 후원하려면 아래 주소로 자율 기부할 수 있습니다.

- **USDT (BEP-20 / BNB Smart Chain)** `0x27B959eFc6901b918d0Dd203A33DbeE77a98B44F`
