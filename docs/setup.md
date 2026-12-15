# RAVE v1.9.1 설치와 첫 검증

[README](../README.md) · [English](setup.en.md) · [에이전트용 명령줄 설치](agent-setup.md) · [CLI와 자동화](cli.md) · [제거와 복원](cli.md#제거와-복원)

## 요구 사항

공개 릴리스는 GitHub 로그인 없이 받을 수 있습니다. v1.9.1 Setup은 코드 서명이 없습니다. 다운로드 후 PowerShell의 `Get-FileHash .\RAVE-Setup.exe` 결과를 [SHA256SUMS](https://github.com/zb2b/RAVE/releases/download/v1.9.1/SHA256SUMS)와 대조하세요.

- Windows x64. 배포용 실행 파일에는 별도 Rust, Python, Node.js 설치가 필요 없습니다.
- Unity 패키지의 선언된 최저 버전은 2022.3입니다. **Unity 6000.6.10f1**에서 에디터와 Windows 빌드를 검증했습니다.
- Unity Package Manager가 Newtonsoft JSON 의존성을 처리합니다. 테스트, uGUI, Timeline, Recorder 기능은 각 패키지가 있어야 사용할 수 있습니다.

## 빠른 시작

### 1. 사용자 설치는 한 번만

1. [RAVE-Setup.exe](https://github.com/zb2b/RAVE/releases/download/v1.9.1/RAVE-Setup.exe)를 열고 **한국어 → 설치 시작**을 선택합니다. 기본값은 Codex 스킬과 시작 메뉴 바로가기를 포함합니다. ↑↓로 이동하고 Space로 옵션을 전환한 뒤 **설치 시작**에서 Enter를 누르세요. Esc로 취소합니다.
2. 현재 사용자 폴더에 CLI와 두 에디션의 패키지를 설치합니다. Codex가 아직 없어도 진행할 수 있습니다. PATH, MCP 설정, 프로젝트의 `AGENTS.md`와 패키지 목록은 그대로 둡니다.

### 2. 프로젝트마다 등록

1. 변경 사항을 저장하고 **추가할 프로젝트**를 닫습니다. 시작 메뉴에서 **RAVE**를 엽니다.
2. 목록에서 전체 경로를 확인합니다. 목록에 없으면 **프로젝트 추가**에서 프로젝트 폴더를 끌어놓거나 경로를 붙여넣으세요. `Assets` 아래 폴더에서도 루트를 찾습니다.
3. **브리지 설치 → 개인 프로젝트 (Core) → 적용**을 선택합니다. Extended는 신뢰한 C# 코드를 직접 실행해야 할 때만 선택하세요.
4. **Unity 열고 연결 확인**을 누르거나 나중에 Unity Hub에서 프로젝트를 여세요. Hub의 기본 설치 위치에서 에디터를 찾지 못하면 직접 열면 됩니다.

다른 프로젝트는 2단계부터 반복합니다. 여러 Codex 세션에서 같은 프로젝트를 사용할 수 있습니다. 같은 씬을 변경하거나 Play Mode를 조작하는 작업은 순서대로 실행하세요. 다른 에디션으로 바꾸려면 해당 프로젝트만 닫고 다시 선택하세요. 개인 설치는 `Packages/manifest.json`에 절대 경로를 기록하므로 팀 저장소에 커밋하기 전에 변경 사항을 검토하세요.

![프로젝트별 버전과 연결 상태를 보여 주는 설치 관리자](images/manager-ko.png)

### 3. Unity 연결과 Codex 호출 확인

컴파일이 끝나면 Unity의 **Tools → RAVE → Check connection**을 실행합니다. 관리 메뉴의 **실시간 연결 확인**도 같은 검사를 합니다. 프로젝트 경로와 에디터 PID가 맞고 인증된 메인 스레드 응답이 올 때만 연결 성공으로 표시합니다. 검사 중에 게임을 시작하지 않습니다.

```powershell
$project = 'D:\Game'
$u = "$env:LOCALAPPDATA\Programs\RAVE\rave.exe"
& $u projects --discover
& $u projects --installed
& $u --project $project health --check
```

`verified`가 `true`이면 Unity 왕복이 성공했습니다. `local.skill`은 스킬 등록 상태입니다. Codex에서도 실제 호출을 확인하려면 프로젝트 폴더에서 **새 Codex 세션**을 열고 다음을 요청하세요.

> `$rave` 현재 프로젝트의 경로, 에디터 PID, 에디션과 재생 상태를 확인해 줘. 프로젝트는 변경하지 마.

### 4. 첫 번째 런타임 검증

작업을 저장하고 Unity를 Edit Mode로 둡니다. 앞에서 정의한 `$u`와 `$project`를 같은 PowerShell 창에서 사용하세요.

> `$rave` 컴파일 오류를 확인해 줘. 오류가 없으면 플레이 모드를 5초 동안 실행하고 예외가 발생했는지 알려 줘.

```powershell
$smoke = '{"seconds":5,"failOn":"error","history":256}'
& $u --project $project verify
if ($LASTEXITCODE -eq 0) {
    $smoke | & $u --project $project run - --capture-on-fail "$project\Temp\failure.png"
}
```

`run`은 직접 시작한 플레이만 종료합니다. 이 예제는 실행 중 오류가 기록됐는지만 검사합니다. 점프 높이, 착지, 버튼 반응 등은 [시나리오](runtime.md)에 조건을 추가하세요.

## 패키지 없이 남은 설치 기록

Unity에서 패키지를 직접 제거하면 RAVE에 이전 로컬 설치 정보가 남을 수 있습니다. 이 경우 **패키지 없음 · 기록 남음**과 이전 에디션, 버전이 표시됩니다. 프로젝트를 저장하고 닫은 뒤 관리자에서 `R`로 새로고침하세요.

![이전 v1.6.3 설치 기록이 있는 예시 프로젝트의 복구 화면](images/recovery-ko.png)

- **브리지 다시 설치 · Core**는 현재 `Packages/manifest.json`을 백업하고 이 PC의 패키지 경로를 등록합니다. 신뢰하는 C# 코드를 직접 실행해야 할 때만 **Extended**을 선택하세요. 적용 후 **Unity 열고 연결 확인**을 선택합니다.
- **이전 설치 기록만 정리**는 기록을 `%LOCALAPPDATA%\UnityPilot\managed\retired`로 옮깁니다. 프로젝트 파일, 설치 패키지와 기존 백업은 그대로입니다. 이후 팀 Git 설치도 선택할 수 있습니다.
- **상세 진단**은 변경 없이 원인을 보여 줍니다. `Esc`로 돌아갈 수 있습니다.

기존 로컬 경로가 깨진 경우, Git 및 임베디드 패키지에는 이 절차를 사용하지 않습니다. Unity Package Manager에서 등록한 경로와 버전을 먼저 확인하세요.

## 기존 프로젝트 업데이트

v1.7.0부터 **Standard → Core**, **Full → Extended**입니다. `RAVE-Setup.exe` 하나에 두 에디션이 들어 있습니다. 사용자 설치를 업데이트해도 프로젝트는 그대로입니다. 기존 프로젝트는 아래 절차로 에디션을 유지하면서 업데이트하세요. 팀 Git 설치에는 Core를 사용합니다. 패키지 ID는 `dev.unitypilot.bridge`로 유지됩니다.

**PlayModeKit 또는 UnityPilot 사용자**는 새 사용자 설치를 한 번 진행하세요. 실행 파일은 `rave.exe`, 새 스킬은 `$rave`입니다. 이전 CLI와 스킬, 패키지 폴더를 그대로 둡니다. 새 세션에서 새 스킬을 명시하세요. 패키지 ID `dev.unitypilot.bridge`, C# 어셈블리 이름과 기존 관리 기록 경로는 호환성을 위해 유지합니다. 예전 버전으로 복원하려면 이전 파일이 필요합니다.

RAVE는 `%LOCALAPPDATA%\Programs\RAVE`에 설치됩니다. 관리자는 이전 설치 기록과 파일 해시가 일치할 때만 기존 버전을 표시합니다. 관리자가 설치한 구버전 패키지에 연결할 때는 대응하는 이전 CLI가 필요합니다. 팀 프로젝트는 아래 Git 주소로 별도 업데이트하세요. 기존 Git 의존성은 자동으로 바뀌지 않습니다.

1. [최신 Setup](https://github.com/zb2b/RAVE/releases/latest)을 엽니다. **글로벌 업데이트 · 복구**에서 CLI와 Codex 스킬 버전을 따로 확인합니다. **다른 CLI**는 스킬이 예전 포터블 파일을 가리킨다는 뜻입니다. 기존 배포본과 일치하는 스킬은 선택해서 다시 연결할 수 있습니다. 수정한 스킬은 그대로 둡니다.
2. **선택한 항목 적용**으로 사용자 설치를 업데이트합니다. 프로젝트별 패키지는 이때 바뀌지 않습니다. 이 화면은 내려받은 Setup과 로컬 설치를 비교합니다. GitHub의 새 버전을 자동 조회하지 않습니다.
3. 프로젝트 이름이나 경로를 `/`로 검색합니다. 브리지가 실행 중인 에디터, 관리 기록, Unity Hub 목록, 현재 폴더와 최근에 선택한 프로젝트를 모아 표시합니다. 찾지 못했다면 **프로젝트 추가**로 경로를 입력하세요.
4. 대상 프로젝트를 Unity에서 저장하고 닫은 뒤 `R`로 새로고침합니다. **에디션 유지 업데이트**에서 예를 들어 `Extended 1.0.0 → Extended 1.9.1`을 확인합니다. 기본 선택은 **취소**입니다. ↓로 **업데이트**를 선택하고 Enter를 누르세요.
5. **Unity 열고 연결 확인**으로 실제 연결까지 검사합니다. 되돌릴 때는 Unity를 닫고 **이전 패키지 복원**을 선택합니다. 복원하려면 이전 패키지 파일이 원래 경로에 있어야 합니다. 구버전으로 복원한 경우 해당 버전의 CLI가 필요할 수 있습니다.

이전과 같은 버전의 로컬 패키지는 **기존 설치 등록**으로 연결 정보만 기록합니다. 폴더를 이동했다면 이전 경로가 사라졌고 manifest가 일치하는 경우에 **이전 경로에서 기록 이전**을 확인하세요. 잘못된 기록은 `W`로 확인할 수 있습니다.

**에디터 감지**는 실행 중인 브리지가 응답했다는 뜻입니다. 실제 작업 가능 여부는 **실시간 연결 확인**으로 검사하세요. 실행 중인 패키지 버전과 디스크의 버전이 다르면 프로젝트를 다시 엽니다. Git, 레지스트리, 임베디드 패키지는 Unity에서 관리합니다.

관리자는 언어와 최근 프로젝트 경로 최대 32개를 `%LOCALAPPDATA%\UnityPilot\managed\menu.json`에 보관합니다. 언어 변경은 **설정 및 도움말 → Language · 언어**에서 할 수 있습니다. `↑↓` 또는 `j/k`로 이동하고, 긴 설명은 `PgUp/PgDn`으로 읽습니다. `NO_COLOR` 환경 변수를 설정하면 색상을 끕니다.

## 팀 프로젝트와 포터블 설치

- 열린 프로젝트에는 Unity Package Manager의 **Install package from disk**에서 `Packages/dev.unitypilot.bridge/package.json`을 선택합니다. ZIP에서 압축을 푼 패키지 폴더를 계속 유지하세요.
- **팀 프로젝트**는 각 PC에 Git을 설치하세요. 한 명이 프로젝트를 닫고 **브리지 설치 → 팀 프로젝트 (Core · Git) → 적용**을 선택합니다. 다른 PC에서는 같은 Git 주소를 다시 추가할 필요가 없습니다. 각자 CLI와 스킬만 설치하면 됩니다.
- Unity에서 프로젝트를 다시 열고 패키지 해석과 컴파일이 끝나면 **실시간 연결 확인**을 실행하세요. `Packages/manifest.json`과 `Packages/packages-lock.json`의 변경을 검토해 함께 커밋하세요. 주소 저장만으로 연결이 검증되지는 않습니다.
- 이미 다른 패키지가 연결된 경우 자동 교체하지 않습니다. 개인 설치는 먼저 제거합니다. 팀 버전 변경이나 제거는 Unity Package Manager에서 처리한 뒤 두 파일의 변경을 공유하세요. Git 설치는 Core만 지원합니다.
- 이전 저장소 주소로 설치한 팀은 프로젝트를 다시 설치할 필요가 없습니다. 다음 업데이트 때 아래 URL을 사용하세요. 기존 버전을 유지하려면 `#` 뒤에 기존 태그를 그대로 두세요. Unity에서 패키지 버전을 확인한 뒤 매니페스트와 잠금 파일을 함께 커밋하세요.
- **Install package from git URL**로 직접 추가할 때는 아래 주소를 사용하세요. [Unity의 Git 의존성 안내](https://docs.unity3d.com/6000.0/Documentation/Manual/upm-git.html)

```text
https://github.com/zb2b/RAVE.git?path=/Packages/dev.unitypilot.bridge#v1.9.1
```

- 압축을 푼 폴더에서 `.\rave.exe install --global --codex`를 실행하면 사용자용 CLI와 해당 에디션, 스킬을 설치합니다. `result.scope`가 `global`이면 프로젝트 파일은 그대로입니다.
- 포터블로 사용할 때는 압축을 푼 위치를 유지하고 `install`에서 `--codex`를 생략합니다. 선택적으로 `.\Install-CodexSkill.ps1`을 실행해 해당 경로의 스킬만 등록할 수 있습니다.

## 중지와 제거

| 목적 | 실행할 작업 |
|---|---|
| 잠시 중지 | Unity에서 **Tools → RAVE → Stop local bridge**를 선택합니다. 자동 시작 설정은 모든 프로젝트에 적용됩니다. |
| 업데이트·에디션 전환 취소 | 해당 프로젝트를 닫고 **이전 패키지 복원**으로 이전 의존성을 확인합니다. |
| 한 프로젝트만 제거 | 프로젝트를 닫고 **프로젝트에서 제거**에서 정리 목록을 검토합니다. 확인 후 선택하면 Unity를 배치 모드로 열어 패키지 해석과 컴파일 결과를 다시 검사합니다. |
| 사용자 설치 제거 | 연결한 프로젝트들을 먼저 해제하고 관리 메뉴도 닫습니다. 다운로드한 **RAVE-Setup.exe → 설정 및 도움말 → 사용자 설치 제거**에서 남은 경로를 확인합니다. |

제거는 다른 프로젝트의 연결, 직접 만든 도구·녹화·보고서, 수정한 스킬 파일을 유지합니다. 소스의 직접 참조가 남으면 제거를 보류합니다. [제거 범위, 백업 및 자동화 명령](cli.md#제거와-복원)

## 자주 쓰는 명령

아래 예제는 Unity 프로젝트 루트에서 실행합니다. 프로젝트 밖에서는 명령 앞에 `--project $project`를 넣으세요.

| 작업 | PowerShell |
|---|---|
| 씬에서 오브젝트 검색 | `& $u query --name Player` |
| 컴포넌트 확인 | `& $u inspect --object-path /Player` |
| 컴파일과 EditMode 테스트 | `& $u verify --test edit --filter Inventory` |
| PlayMode 테스트 | `& $u verify --no-compile --test play --filter Movement` |
| 예외와 스택 확인 | `& $u logs --stack-trace --limit 10` |
| 진행 중인 플레이에 연결 | `& $u watch --seconds 10 --stream` |
| 게임 카메라 캡처 | `& $u capture --view game` |
| 에셋을 참조하는 파일 조회 | `& $u graph refs Assets/Prefabs/Hero.prefab` |
| 도구 검색과 인자 확인 | `& $u tools prefab` → `& $u tools prefab_instantiate` |

입력 기록과 재생은 `input_record`, `input_replay`, 화면 비교는 `render_compare`, 프레임 분석은 `render_profile_frame`, 깨진 참조 검사는 `asset_broken_references`를 사용합니다. 예를 들어 `& $u tools render_compare`로 현재 브리지의 인자를 확인한 뒤 `& $u call render_compare --args-file compare.json`을 실행합니다.

## 보안 및 배포

브리지는 로컬 주소 `127.0.0.1`에서 동작합니다. `%LOCALAPPDATA%\UnityPilot`의 토큰과 인스턴스 파일을 공유하지 마세요. Extended의 `execute_code`는 에디터 권한으로 코드를 실행합니다. 신뢰할 수 있는 코드만 사용하세요.

Unity 메뉴 **Tools → RAVE**에서 브리지를 중지하거나 자동 시작 설정을 변경할 수 있습니다. 런타임 관찰기는 Editor와 Development Build에 포함되며 일반 배포 빌드에서는 제외됩니다.

[입력 기록과 재생](upstream/input-tools.md) · [기반 도구 목록](upstream/tools.md) · [JSON 도구 정의](upstream/defined-tools.md)

## 프로젝트별 AGENTS.md 예시

설치 프로그램은 `AGENTS.md`를 수정하지 않습니다. 팀의 기존 규칙과 맞는 항목을 직접 선택하세요.

```markdown
## Unity 작업

- Unity 에디터 조작에는 rave 스킬을 사용한다.
- 변경 전에 프로젝트 경로와 현재 상태를 확인한다.
- 사용자가 시작한 플레이는 유지한다.
- 실패한 조건, 새 오류, 검증하지 못한 동작을 구분해 보고한다.
```
