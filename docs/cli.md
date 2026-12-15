# RAVE CLI 사용 가이드

[한국어 README](../README.md) · [설치와 첫 검증](setup.md) · [프로젝트 도구 추가](extensions.md) · [English](../README.en.md)

Codex CLI에서 Unity 프로젝트를 편집하고 실제 게임 동작을 검증하는 Windows x64 도구입니다. Rust CLI와 Unity C# 패키지를 함께 사용합니다. Unity를 열지 않고도 파일 참조를 조사할 수 있습니다.

## 설치

v1.7.0부터 `--edition core`(이전 `standard`)와 `--edition extended`(이전 `full`)를 사용합니다. 이전 값도 입력으로 허용합니다. 새 CLI가 반환하는 에디션과 `system.editions` 키는 `core`와 `extended`입니다. 구버전 프로젝트에 위임한 명령은 해당 버전의 이름을 반환할 수 있습니다.

에이전트는 [Core ZIP 명령줄 설치](agent-setup.md)부터 시작하세요. [Windows 설치 도우미](setup.md#빠른-시작)를 내려받았다면 아래 명령으로 두 에디션을 설치할 수도 있습니다. Windows x64 터미널에서 실행한 `rave.exe`는 인자가 없으면 관리 화면을 엽니다. 파이프와 비대화형 실행에서는 도움말을 출력하고 종료합니다. 자동화할 때는 명령을 명시하세요.

### 사용자 설치와 프로젝트 등록

```powershell
# Setup이 있는 폴더에서 한 번만 실행합니다.
.\RAVE-Setup.exe --check-bundle
.\RAVE-Setup.exe --install-global --codex
$u = "$env:LOCALAPPDATA\Programs\RAVE\rave.exe"
$project = 'D:\Game'
# 닫힌 프로젝트마다 반복합니다.
& $u --project $project install --edition core
& $u projects --installed
# Unity를 연 뒤 실행합니다.
& $u projects
& $u --project $project health --check
```

- `--install-global`은 두 에디션을 사용자 폴더에 설치합니다. `--codex`는 `CODEX_HOME` 또는 기본 `%USERPROFILE%\.codex`의 스킬을 등록합니다. 바로가기는 대화형 화면에서 선택합니다. `install --global`은 작업 폴더가 Unity 프로젝트여도 프로젝트를 수정하지 않습니다.
- ZIP에서는 `.\rave.exe install --global --codex --shortcut`으로 해당 에디션과 바로가기를 설치합니다. 기존 `.\rave.exe --project $project install --codex`도 지원합니다. 기존 사용자 스킬을 수정했다면 덮어쓰지 않습니다. 스킬 등록을 해제한 상태로 설치하거나 수정본을 따로 보관하세요.
- ZIP에서 `.\rave.exe --project $project install`만 실행하면 압축을 푼 경로를 직접 연결합니다. `--package DIR`로 같은 버전의 패키지를 지정할 수도 있습니다. 원본 폴더를 이동하면 연결이 끊어집니다. `.\Install-CodexSkill.ps1`은 포터블 스킬 등록용입니다.
- 이미 같은 경로로 연결되었다면 manifest를 다시 쓰지 않습니다. 프로젝트 안팎 어디에서 실행하든 `--project`를 명령 앞에 두면 대상이 고정됩니다.

### 팀 프로젝트와 설치 기록

```powershell
# 아래 세 명령은 서로 다른 상황에서 각각 사용합니다.
& $u --project $project install --team
& $u --project $project install --register
& $u --project $project install --register --from 'D:\OldGame'
```

- `--team`은 닫혀 있고 브리지가 없는 프로젝트에 [Core Git 주소](setup.md#팀-프로젝트와-포터블-설치)를 추가합니다. 같은 주소는 다시 쓰지 않습니다. Git 설치는 이후 Unity Package Manager로 관리합니다.
- `--register`는 현재 사용자 설치와 일치하는 기존 연결을 manifest 변경 없이 등록합니다. `--from`은 사라진 경로의 이전 기록을 일치하는 새 프로젝트로 이전할 때 사용합니다.
- `projects --discover`의 `upmSource`, `requestedVersion`과 `resolvedCommit`은 의존성 종류, 요청한 버전과 일치하는 잠금 파일의 커밋을 구분합니다. 실제 로드된 버전은 `runningVersion`으로 확인하세요. 손상된 기록은 `warnings`에 별도로 표시됩니다. 전역 제거는 파악된 미등록 로컬 참조와 확인할 수 없는 기록이 남으면 중지됩니다.

### 업데이트와 복구

기존 UnityPilot 사용자는 새 사용자 설치부터 진행합니다. 이후 새 Setup에서 **글로벌 업데이트 · 복구 → 선택한 항목 적용**을 실행한 뒤 바꿀 프로젝트만 닫아 전환합니다. 다른 프로젝트가 사용 중인 버전 폴더는 유지합니다.

`projects --installed`는 관리 기록을 반환합니다. `projects --discover`는 이 기록에 Unity Hub, 실행 중인 에디터, 최근 프로젝트와 현재 폴더까지 더한 읽기 전용 조회입니다. `--project`를 지정하면 한 프로젝트만 표시합니다. `system`에는 CLI, 설치된 에디션과 Codex 스킬 버전이 들어갑니다. `version`은 디스크의 패키지, `runningVersion`은 에디터가 응답한 버전입니다. `online`만으로 실제 작업 가능 여부를 판단하지 말고 `health --check`의 `verified`도 확인하세요.

```powershell
# 1.0.0 포터블 설치도 경로를 직접 지정해 확인할 수 있습니다.
& $u --project $project projects --discover
# 변경을 승인했고 Unity를 닫았다면 기존 에디션을 유지해 업데이트합니다.
& $u --project $project install --update
```

`--update`는 사용자 설치에 같은 에디션의 새 패키지가 있을 때만 동작합니다. 원본 manifest를 프로젝트 밖에 백업하고 이전 로컬 참조를 기록합니다. 이전 패키지 폴더를 유지하면 [복원](#제거와-복원)할 수 있습니다. **에디션도 변경할 때**는 다음처럼 목적 에디션을 명시합니다.

```powershell
& $u --project $project install --edition extended --replace
```

`--replace`는 기존 로컬 `file:` 경로를 전환할 때 사용합니다. Git, 레지스트리, 내장 패키지는 Unity에서 직접 관리하세요. 로컬 경로가 저장되는 `Packages/manifest.json`을 팀에 공유하기 전 [기본판 Git 버전 고정](setup.md#팀-프로젝트와-포터블-설치)을 검토하세요.

### 패키지가 이미 빠진 프로젝트

`projects --discover`의 `state`가 `stale_record`이면 로컬 설치 기록만 남았습니다. `recordedProduct`, `recordedEdition`, `recordedVersion`은 과거 설치 정보입니다. Unity를 닫고 [관리자 복구](setup.md#패키지-없이-남은-설치-기록)를 사용하세요. CLI에서는 아래 두 작업 중 하나를 선택합니다.

- 다시 연결하려면 `& $u --project $project install --edition core --expect $revision`을 사용합니다. `$revision`에는 해당 프로젝트의 최신 `revision`을 넣으세요.
- 제거 상태를 유지하려면 `& $u --project $project uninstall --forget --dry-run`의 경로와 버전을 확인한 뒤 `& $u --project $project uninstall --forget --confirm $planId`로 방금 확인한 `planId`를 전달하세요. 명령은 관리 기록만 보관합니다.

### 제거와 복원

프로젝트를 저장하고 닫으세요. 미리보기의 대상과 `remove`, `references`를 검토한 뒤 다음 명령을 따로 실행합니다.

```powershell
$plan = (& $u --project $project uninstall --dry-run | ConvertFrom-Json).result
$plan | Format-List
```

```powershell
if ($plan.canRemove -and $plan.planId) {
    & $u --project $project uninstall --confirm $plan.planId
}
# 신뢰하는 프로젝트에서만 선택적으로 실행합니다. Unity가 프로젝트 코드를 실행합니다.
& $u --project $project uninstall --verify
```

- 미리보기와 실행에 같은 옵션을 사용하세요. 대상이나 파일이 바뀌면 새 계획을 받아야 합니다. `--restore`는 직전 로컬 패키지의 경로와 버전·에디션을 확인한 뒤 그 연결로 복원합니다. `--backups`는 이전 관리 백업을 함께 정리합니다. 방금 만든 복구본과 과거 버전의 출처가 불분명한 백업은 남습니다.
- 등록하지 않은 기존 로컬 패키지는 출처를 확인한 후 `--adopt`로 직접 의존성만 해제할 수 있습니다. 자동 정리는 생략합니다. 현재 관리 기록과 패키지 경로가 어긋나면 먼저 설치 출처를 확인하세요.
- `Assets`와 `Packages`의 C#·어셈블리·다른 패키지 참조가 발견되면 해당 파일을 먼저 검토하세요. 정적 검사는 보수적으로 동작하며 동적 참조나 프로젝트 밖의 코드를 완전히 판별할 수 없습니다. 잠금 파일과 Unity의 전역 캐시는 직접 지우지 않습니다.
- 변경 전 원본은 `%LOCALAPPDATA%\UnityPilot\managed\backups`에 SHA-256으로 구분해 저장합니다. 프로젝트의 `Library/UnityPilot/graph-v1.json`, 인증 왕복에서 키를 확인한 해당 프로젝트의 토큰·종료된 인스턴스만 정리합니다. 연결을 확인하지 못한 인증 정보, 사용자 도구·녹화·캡처·보고서와 공유 설정은 보존합니다.
- `projects --installed`는 닫힌 프로젝트도 표시합니다. `registered`는 등록, `removed_pending`은 연결 해제, `resolution_pending`은 남은 패키지, `unlinked`는 잠금 파일에서 사라진 상태를 뜻합니다. `removed_verified`는 새 배치 실행, 컴파일 로그와 잠금 파일까지 확인했습니다. `--verify`는 기본 Hub 설치 경로의 에디터와 `packages-lock.json`이 필요합니다. Unity가 없거나 증거가 부족하면 직접 확인하세요.
- 사용자 설치 제거는 다른 프로젝트가 참조 중이면 차단됩니다. 모든 관리 메뉴를 닫고 다운로드한 Setup에서 실행하세요. 자동화에서는 **설치 폴더 밖의 ZIP CLI**로 `uninstall --global --dry-run` 후 `uninstall --global --confirm ID`를 사용합니다. 등록하지 않은 프로젝트의 참조는 수동으로 확인하세요. 설치 이후 변경된 파일, 백업과 사용자 데이터는 남습니다.

### 연결 진단

`projects`에는 인스턴스 응답이, `projects --installed`에는 등록 이력이 표시됩니다. `health`는 브리지 버전과 준비 상태를 확인합니다. `health --check`는 에디터 PID와 프로젝트 키를 검증하고 메인 스레드에서 재생 상태까지 읽습니다. `verified`와 `roundTripMs`를 확인하세요. `lastCheckUnixMs`는 과거 성공 시각입니다. 실제 Codex 호출은 새 세션에서 확인합니다. 오프라인 또는 버전 불일치는 종료 코드 3이며 `error.local`을 확인하세요. `other_cli`는 다른 CLI를 가리키는 스킬이고 `modified`는 관리 파일이 변경된 경우입니다.

### 요구 사항

- Windows x64와 Unity 6000.6.10f1에서 검증했습니다. 패키지의 선언된 최저 버전은 Unity 2022.3입니다. 다른 버전과 운영체제는 실측 범위 밖입니다.
- Unity에서 Newtonsoft JSON을 UPM 의존성으로 해석합니다. 테스트, uGUI, Timeline, Recorder는 해당 Unity 패키지가 있어야 활성화됩니다.
- 이전 UnityMCP와 설치 경로, 패키지명, 어셈블리, 네임스페이스, 상태 폴더와 기본 포트 범위를 분리했습니다. 기존 UnityMCP 프로젝트에 자동으로 연결하지 않습니다. 원본 CLI를 설치할 필요가 없습니다.

## Codex에서 사용

> $rave 현재 프로젝트의 플레이어 이동을 검증해 줘. 컴파일, 에러 로그, 이동 전후 위치를 확인하고 실패하면 화면과 스택을 남겨 줘.

작업 폴더가 Unity 프로젝트 안이면 경로를 자동 선택합니다. 프로젝트 밖에서는 에디터가 하나일 때도 편집, 플레이 제어, `call`, `batch`, `verify`, `run`, `watch`에 `--project`가 필요합니다. `query`, `status`, `logs` 같은 제한된 조회만 단일 에디터를 자동 선택합니다. 현재 프로젝트가 닫혔을 때 다른 프로젝트로 전환하지 않습니다.

```powershell
& $u --project 'D:\Game' status
# 아래 명령은 의도한 Unity 프로젝트 루트에서 실행
& $u verify
& $u verify --test edit --filter 'Inventory'
& $u verify --no-compile --test play --filter 'Movement'
& $u --timeout 240 --out result.json verify --test edit --plan movement.json --strict-evidence --stream-out events.ndjson
& $u logs --type 'error,warning' --stack-trace --limit 10
& $u query --name Player
& $u inspect --object-path /Player
& $u call inspect_read --object-path /Player --component-type Rigidbody --property-path m_Mass
& $u capture --view game
& $u tools prefab
& $u tools prefab_instantiate
```

`verify`는 실제 컴파일 종료 시점이 갱신될 때까지 기다리고 전체 콘솔의 기존 오류도 실패로 처리합니다. 테스트가 0건이거나 결과가 미확정이면 통과시키지 않습니다. `verify --no-compile`은 컴파일을 요청하지 않습니다. 복잡한 인자는 UTF-8 파일로 작성해 `call TOOL --args-file FILE`로 넘기세요. 표준 입력은 파일명 대신 `-`를 사용합니다. Windows PowerShell에서는 한글을 파일로 전달하는 편이 안전합니다.

`verify --plan FILE`은 Edit Mode에서 기존 `run` 시나리오를 사용합니다. 파일 또는 표준 입력(`-`)으로 JSON 객체를 넘기세요. 컴파일, 선택한 테스트와 콘솔 검사가 통과한 뒤에만 플레이를 시작하고, 플레이를 종료한 후 콘솔을 다시 검사합니다. 시나리오의 세부 조건은 Unity에서 실행을 준비할 때 검증합니다. 성공 시 `result.tests`(선택), `result.report`와 `result.coverage.runtime`을 확인하세요. `observation`은 명시적인 게임 동작 단언이 없다는 뜻입니다. 실패 시 `error.code`와 `error.stage`를 확인하세요. 런타임 판정 실패는 `error.report`에, 플레이 종료 후 콘솔 오류는 `error.details`에 기록됩니다. 기존 플레이 세션에는 `watch`를 사용하세요.

`errorDelta`는 `verify` 시작 직전과 종료 시점의 Console 오류를 비교합니다. 두 시점의 필터 결과가 완전하고 기존 항목이 순서대로 남아 있을 때 추가된 항목을 `newErrors`에 표시합니다. 각각 최신 오류 32개까지 비교하며, 초기화·필터·잘림이 감지되면 `comparison: unknown`, `newErrors: null`입니다. Console은 안정적인 이벤트 ID를 제공하지 않으므로 같은 내용의 오류가 사라졌다 다시 나타난 경우를 구별하지 못합니다. 로그를 지우지 않으며 기존 오류도 계속 실패로 처리합니다.

## 씬 변경 비교

같은 필터와 조회 범위를 유지해야 합니다. 기본 조회 제한은 20개입니다. 아래 예제에서는 필터에 해당하는 전체 결과를 요청합니다.

```powershell
$reply = & $u query --name Player --fields name,path,active --limit 0 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Query failed' }
$before = if ($reply.truncated) { $reply.summary } else { $reply.result }
# 비교할 작업을 수행한 후
if ($before.canDiff -and $before.snapshotId) {
    & $u query --name Player --fields name,path,active --since $before.snapshotId
}
```

`--since`에는 페이지 제한이 자동 적용되지 않습니다. `canDiff`가 거짓이면 범위를 좁히거나 전체를 다시 읽습니다. 큰 결과는 반환된 `file`에서 읽으세요. `sinceExpired`는 비교 기준이 사라졌다는 뜻이며 이때 반환된 트리는 새 기준입니다. 계층과 요청한 필드만 비교합니다. 개별 직렬화 속성은 `call inspect_read`로 전후 값을 가져오세요.

## 런타임 검증

```powershell
# 압축을 푼 ZIP에서 실행할 때는 $base를 해당 폴더로 바꿉니다.
$info = (& $u --project $project health --check | ConvertFrom-Json).result
$base = Join-Path (Split-Path $u) "versions\$($info.bridgeVersion)-$($info.edition)"
# 같은 버전의 별도 복구본이면 실제 버전 폴더 이름을 사용합니다.
& $u --timeout 60 --out run.json run "$base\examples\smoke.json" --capture-on-fail Temp/fail.png
& $u watch --seconds 10 --stream
& $u events --after 0 --limit 20
& $u call render_profile_frame --frames 120
& $u player 'D:\Build\Game.exe' "$base\examples\smoke.json" --headless --stream
& $u tail 'D:\Logs\Player.log' --lines 50
```

| 명령 | 세션 동작 |
|---|---|
| `run PLAN` | Edit Mode에서 시작합니다. 씬 로드 전부터 로그를 수집하고 검증 후 직접 시작한 플레이만 종료합니다. `--keep`은 플레이를 유지합니다. |
| `watch [PLAN]` | 이미 실행 중이며 정지하지 않은 Play Mode에 연결합니다. 연결 이전 로그는 `logs`로 확인합니다. |
| `events`, `report`, `cancel` | 현재 도메인의 기록, 결과 조회와 감시 취소에 사용합니다. `cancel --session ID`로 본인이 시작한 감시만 취소하세요. 매칭되지 않으면 `cancelled: false`를 반환합니다. ID를 생략하면 현재 감시가 취소되며 플레이 자체는 계속됩니다. |
| `play --paused`, `step --count 30`, `resume`, `stop` | 프레임을 직접 진행해 관찰합니다. 실시간 감시와 구분하세요. |
| `player EXE PLAN` | 자체 관찰기가 들어 있는 Windows Development Build를 시작합니다. 결과와 Player.log 경로를 반환하고 제한 시간이 지나면 직접 실행한 자식 프로세스를 종료합니다. |
| `tail FILE` | 기존 로그 끝부분을 최대 1 MiB 범위에서 읽습니다. |

[시나리오 작성법](runtime.md) · [Codex용 요약](../skills/rave/references/runtime.md)

`smoke.json`은 짧은 시간 동안 수집된 오류만 검사합니다. 나머지 런타임 예제의 PilotTarget, PilotButton과 입력 이벤트는 테스트용입니다. 게임에 맞는 대상과 조건으로 바꿔야 합니다. `--stream`은 실시간 이벤트 묶음과 마지막 결과를 NDJSON으로 출력합니다. `--out`은 마지막 결과만 저장합니다.

## 속성 조건으로 찾기

RAVE v1.9.0의 `query --where`는 에디터에서 조건에 맞는 오브젝트를 골라 `result.items`로 반환합니다. 조건에 맞지 않는 부모는 목록에서 제외합니다. 예를 들어 `Enemy` 컴포넌트의 `health`가 0 이하이고 부모까지 활성화된 적만 찾을 수 있습니다.

```powershell
& $u query --component Enemy --where "health <= 0" --active true --fields path,value
& $u query --component Rigidbody --where "m_UseGravity == false" --limit 10
& $u query --component Transform --where "m_LocalPosition.x >= 5" --name Unit --limit 20 --offset 20
```

- `--component`는 대소문자가 일치하는 짧은 타입명입니다. 같은 타입이 여러 개면 첫 번째를 읽습니다. 직렬화된 숫자 한 개에 `<`, `<=`, `>`, `>=`, `==`, `!=`를 사용할 수 있고 불리언은 `==`, `!=`만 지원합니다. 실수는 해당 필드의 정밀도로 비교하며 근사 오차를 자동으로 허용하지 않습니다. 조건에 맞는 컴포넌트가 하나도 없다면 `examined`는 0이며 속성의 유효성까지 확인하지 못한 상태입니다.
- `--active true|false`는 부모까지 고려합니다. `--active-only`는 오브젝트 자체의 활성 상태를 뜻합니다. 두 옵션을 동시에 쓸 수 없습니다. `--active`에는 `--where`가 필요합니다.
- `items`의 기본 키는 `path`, `instanceId`, `value`입니다. `--fields path,health`처럼 비교한 속성 이름을 쓰면 값은 `value`에 들어갑니다. `total`은 조건에 맞는 전체 개수, `examined`는 속성을 검사한 개수입니다. `next.offset`으로 다음 페이지를 조회하세요.
- 깊이 기본값은 5입니다. `belowMaxDepth`가 있으면 더 깊은 대상이 있을 수 있습니다. 페이지를 자르기 전에 후보가 500개를 넘으면 오류를 반환합니다. `--name`이나 `--object-path`로 범위를 좁히세요. `--since`는 일반 계층 조회에만 사용할 수 있습니다.

## 같은 프로퍼티 일괄 조회

씬 오브젝트 여러 개의 같은 속성을 읽을 때 `batch`에 다음 JSON 객체를 전달합니다. 경로를 실제 씬에 맞게 바꿔 `positions.json`에 저장하고 `& $u batch positions.json`으로 실행하세요.

```json
{
  "tool": "inspect_read",
  "paths": ["/Unit0", "/Unit1"],
  "component_type": "Transform",
  "property_path": "m_LocalPosition.x"
}
```

v1.9.0부터 브리지도 공통 속성을 묶어서 받고 값만 순서대로 보냅니다. 구버전에서 새 처리 경로를 지원하지 않으면 기존 호출 배열로 돌아갑니다. 경로 탐색 결과는 한 번의 동기 처리 구간에서만 재사용합니다. 구간 사이에 씬이 달라질 수 있으므로 원자적 스냅샷으로 간주하지 마세요.

`result.rows`는 입력 순서대로 `[경로, 값]`을 반환합니다. `component`, `property`와 `type`은 공통입니다. 경로는 1~500개이며 중복도 유지합니다. 다른 종류의 결과가 필요하면 기존 호출 배열을 사용하세요. 개별 호출 실패 시 `failedIndex`(0부터), `failedPath`, `completed`와 원인을 확인하세요. 서로 다른 속성 형식이 반환되면 `incompatible_rows`로 중단합니다.

## 일괄 편집

```powershell
& $u apply "$base\examples\grid.json" --dry-run
& $u apply "$base\examples\grid.json"
& $u batch "$base\examples\batch.json"
```

[grid.json](../examples/grid.json)은 실제로 큐브 100개를 만들고 Rigidbody 질량을 지정합니다. 편집할 씬에서만 실행하세요.

- `apply`는 한 번의 Editor 요청과 Undo 그룹으로 처리합니다. 선택 사항인 최상위 `scene`은 활성 씬 경로가 일치할 때만 실행하게 합니다. `operations`의 각 행은 `tool`, `args`를 받습니다. `repeat`는 1~1000이며 문자열 인자의 `{i}`는 0부터 시작하는 번호입니다. 생성 시 `grid`는 XZ 평면 배치, `components`는 컴포넌트별 초기 속성입니다. 컴포넌트를 합쳐 최대 2000개입니다.
- 허용 작업은 `gameobject_create`, `gameobject_duplicate`, `gameobject_reparent`, `gameobject_set_transform`, `gameobject_set_active`, `gameobject_add_component`, 씬 대상 `inspect_write`입니다.
- `--dry-run`은 구조, 인자 바인딩, 현재 대상과 컴포넌트 타입을 검사합니다. 기존 오브젝트의 `inspect_write`는 직렬화 버퍼에서 속성 경로와 값 변환까지 확인한 뒤 적용하지 않고 버립니다. 새 컴포넌트 초기화와 아직 없는 대상 등 실행 시 확인할 사항은 `deferredCount`와 최대 8개의 `deferred` 예시로 반환합니다. 전체 계획을 시뮬레이션하지 않으므로 이름이나 부모 변경 후 경로에 의존하는 편집은 단계를 나눠 다시 조회하세요. 실패하면 현재 Undo 그룹을 되돌립니다. 사용자 스크립트가 수행한 파일 쓰기 같은 부수 효과는 되돌릴 수 없습니다. 저장은 별도 `call scene_save`로 수행합니다.
- 다른 편집자가 함께 작업한다면 아래처럼 `apply` 최상위 `expect`에 기존 씬 속성과 기대값을 지정하세요. 최대 128개의 스칼라 조건을 첫 변경 전에 확인합니다. 값이 달라지면 `conflict`가 반환됩니다. `--dry-run`과 실제 실행 사이에 씬을 잠그지는 않습니다.

```json
{
  "expect": [{"object_path":"/Player","component_type":"Stats","property_path":"health","value":100}],
  "operations": [{"tool":"inspect_write","args":{"object_path":"/Player","component_type":"Stats","property_path":"health","value":120}}]
}
```

- `batch`는 한 프로세스와 재사용 가능한 연결에서 최대 500개 도구를 순차 호출합니다. v1.8.0부터 다른 호출 사이에서도 연속된 씬 `inspect_read`와 `play_mode_status`를 최대 32건씩 묶어 전달합니다. 쓰기, 에셋 조회, 커스텀 도구를 건너뛰어 묶거나 순서를 바꾸지 않습니다. 약 3ms를 쓴 뒤 다음 호출부터 별도 요청으로 넘기므로 여러 프레임에 걸칠 수 있습니다. 구버전 브리지에서는 순차 호출로 돌아갑니다. 실패 시 앞서 완료된 작업을 반환하며 자동으로 되돌리지 않습니다. 긴 작업의 ID가 남았을 때는 `job ID --wait`로 추적합니다.

## 오프라인 분석

```powershell
& $u graph summary
& $u graph find Hero
& $u graph refs Assets/Prefabs/Hero.prefab
& $u graph deps Assets/Scenes/Main.unity
& $u graph missing --limit 30
```

`Assets` 아래의 경로, 메타 GUID와 대표적인 Unity 텍스트 에셋의 직접 참조를 읽습니다. 캐시는 `Library/UnityPilot/graph-v1.json`에 저장되며 파일 크기와 수정 시간이 같은 항목은 재사용합니다. 파일 크기와 수정 시각을 보존하는 복원·동기화 뒤에는 `--rebuild`를 추가합니다. `missing`은 후보 목록입니다. 패키지, 바이너리 직렬화, 런타임 로딩, 동적 참조는 판정 범위 밖입니다. 자동 삭제에는 사용하지 마세요.

## 출력과 운영

- 기본 출력은 UTF-8 JSON 한 줄입니다. 성공은 `ok: true`와 `result`, 실패는 `ok: false`와 `error`입니다. 종료 코드 0은 성공, 1은 검증 또는 작업 실패, 2는 입력 오류, 3은 연결 또는 선택 실패, 4는 시간 제한입니다.
- 전역 옵션은 명령 앞에 둡니다. `--budget` 기본값은 16384바이트입니다. 큰 결과는 임시 파일에 기록하고 경로와 미리보기를 전달합니다. `--out FILE`은 실행 전에 임시 파일을 같은 폴더에 확보하고 완료 후 대상 파일을 교체합니다. 상위 폴더는 미리 만들어야 합니다. `error.operationStarted: false`는 출력 준비 단계에서 멈춘 경우입니다. `stage: output_delivery`에서 `operationExit: 0`이면 작업 자체는 성공했으므로 재실행하지 마세요. 잘린 결과는 `summary`에 실패 이유, 대상과 실제 값 등 핵심 필드를 예산에 맞게 먼저 담습니다. 미리보기 본문은 최대 1,024바이트입니다. 반환된 `file`이 전체 결과입니다. 실시간 이벤트는 이 크기 제한에 포함되지 않으므로 긴 검사에는 `--stream-out`을 권장합니다.
- `--timeout`의 기본값은 120초입니다. 플레이 정리에는 최대 30초를 추가로 사용합니다. 연결이 끊긴 쓰기 요청은 자동 재전송하지 않습니다. 프로세스를 강제 종료한 경우 `status`, `report`로 남은 상태를 확인하세요.
- Unity의 **Tools → RAVE** 메뉴에서 로컬 브리지와 시작 시 실행 설정을 관리합니다. 에디터의 루프백 HTTP 서버는 기본 28200~28999 범위를 사용합니다. `%LOCALAPPDATA%\UnityPilot`의 토큰과 인스턴스 파일은 자격 증명입니다. 공유하지 마세요. 로컬 프로젝트와 도구 정의를 신뢰할 수 있을 때만 사용하세요.
- [에디터 도구](upstream/tools.md) · [입력 기능](upstream/input-tools.md) · [JSON 도구 정의](upstream/defined-tools.md) 문서는 원본 참고용입니다. 실제 사용 가능한 스키마는 `tools NAME`으로 확인합니다. Extended에서 C# 스니펫은 `call execute_code --file snippet.cs`로 실행합니다.
- [출처와 변경 사항](../NOTICE.md) · [MIT 라이선스](../LICENSE) · [Rust 의존성 고지](../THIRD_PARTY.md)
