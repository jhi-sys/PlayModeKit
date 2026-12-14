# UnityPilot CLI 사용 가이드

[한국어 README](../README.md) · [English](../README.en.md)

Codex CLI에서 Unity 프로젝트를 편집하고 실제 게임 동작을 검증하는 Windows x64 도구입니다. Rust CLI와 Unity C# 패키지를 함께 사용합니다. Unity를 열지 않고도 파일 참조를 조사할 수 있습니다.

## 설치

개인 프로젝트에서 사용하는 권장 방법입니다. ZIP을 풀고 대상 프로젝트를 닫은 다음 배포 폴더의 PowerShell에서 실행합니다. `--project`는 항상 명령 앞에 둡니다.

```powershell
$project = 'D:\Game'
.\unitypilot.exe --project $project install --codex
```

- `--codex`는 배포 폴더의 CLI, 패키지, 예제, 문서, 스킬을 `%LOCALAPPDATA%\Programs\UnityPilot\1.1.0-standard` 또는 `1.1.0-full`에 설치합니다. 내용이 다른 같은 버전이 있으면 번호를 붙여 기존 설치본을 보존합니다. 같은 배포본을 다시 실행하면 동일한 복사본을 재사용합니다.
- 스킬은 `$env:CODEX_HOME\skills\unitypilot` 또는 `$HOME\.codex\skills\unitypilot`에 설치합니다. 설치 표식이 없는 사용자 스킬은 보존합니다. CLI 경로와 스킬은 한 사용자 환경에서 공유하며, 브리지 버전은 각 프로젝트에서 선택합니다.
- 프로젝트 폴더 밖에서 프로젝트를 지정하지 않고 `install --codex`를 실행하면 사용자 환경만 설정합니다. Unity 프로젝트 안에서는 해당 프로젝트가 선택됩니다. `scope`와 `manifestChanged`로 작업 범위를 확인하세요.
- `install`만 실행하면 현재 배포 폴더의 패키지 경로를 연결합니다. 개발 중에는 `install --package DIR`로 패키지 폴더를 지정할 수 있습니다. 이 두 방식은 원본 폴더를 유지해야 합니다. 포터블 스킬 등록에는 `.\Install-CodexSkill.ps1`을 사용합니다.
- 열린 프로젝트에서 패키지를 교체해야 할 때는 Unity를 닫거나 Package Manager에서 직접 변경합니다. 동일한 경로에 이미 연결돼 있으면 다시 쓰지 않습니다. 설치 직후에는 Unity를 열고 `health`를 실행합니다.

### 업데이트와 복구

새 ZIP을 풀고 전환할 로컬 프로젝트를 닫은 뒤 실행합니다.

```powershell
.\unitypilot.exe --project $project install --codex --replace
```

`--replace`는 기존 로컬 `file:` 의존성만 교체합니다. Git, 레지스트리, 내장 패키지는 Unity에서 직접 관리하세요. 로컬 설치가 프로젝트에 절대 경로를 기록하므로 공유 프로젝트에는 [README의 고정 Git URL](../README.md#빠른-시작)을 권장합니다. Full은 ZIP으로 배포합니다.

변경 전 원본은 매번 `Library/UnityPilot/backups`에 별도 저장됩니다. Unity의 Library를 지우면 백업도 사라집니다. 연결을 되돌리려면 다른 의존성을 유지한 채 UnityPilot 항목만 원래 값으로 복구하세요. Unity에서 제거하려면 Package Manager에서 해당 패키지를 제거합니다. 설치본을 참조 중인 프로젝트나 사용자 스킬이 있는 동안 설치 폴더는 유지하세요.

### 연결 진단

`health`는 연결된 에디터의 경로, 버전, 에디션, 재생·컴파일 상태를 확인합니다. `ready`는 연결 준비 상태입니다. 개별 작업은 실행 모드 등 추가 조건을 확인하세요. 오프라인이거나 버전이 맞지 않으면 코드 3으로 종료합니다. `error.local.bridge`에서 패키지 누락, 끊어진 경로, UPM 관리, manifest 조회 불가 등을 구분합니다. `other_cli`는 스킬이 다른 위치의 CLI를 사용한다는 뜻입니다.

### 요구 사항

- Windows x64와 Unity 6000.6.10f1에서 검증했습니다. 패키지의 선언된 최저 버전은 Unity 2022.3입니다. 다른 버전과 운영체제는 실측 범위 밖입니다.
- Unity에서 Newtonsoft JSON을 UPM 의존성으로 해석합니다. 테스트, uGUI, Timeline, Recorder는 해당 Unity 패키지가 있어야 활성화됩니다.
- 이전 UnityMCP와 설치 경로, 패키지명, 어셈블리, 네임스페이스, 상태 폴더와 기본 포트 범위를 분리했습니다. 기존 UnityMCP 프로젝트에 자동으로 연결하지 않습니다. 원본 CLI를 설치할 필요가 없습니다.

## Codex에서 사용

> $unitypilot으로 현재 프로젝트의 플레이어 이동을 검증해 줘. 컴파일, 에러 로그, 이동 전후 위치를 확인하고 실패하면 화면과 스택을 남겨 줘.

작업 폴더가 Unity 프로젝트 안이면 경로를 자동 선택합니다. 프로젝트 밖에서는 에디터가 하나일 때도 편집, 플레이 제어, `call`, `batch`, `verify`, `run`, `watch`에 `--project`가 필요합니다. `query`, `status`, `logs` 같은 제한된 조회만 단일 에디터를 자동 선택합니다. 현재 프로젝트가 닫혔을 때 다른 프로젝트로 전환하지 않습니다.

```powershell
& $u --project 'D:\Game' status
# 아래 명령은 의도한 Unity 프로젝트 루트에서 실행
& $u verify
& $u verify --test edit --filter 'Inventory'
& $u verify --no-compile --test play --filter 'Movement'
& $u logs --type 'error,warning' --stack-trace --limit 10
& $u query --name Player
& $u inspect --object-path /Player
& $u call inspect_read --object-path /Player --component-type Rigidbody --property-path m_Mass
& $u capture --view game
& $u tools prefab
& $u tools prefab_instantiate
```

`verify`는 실제 컴파일 종료 시점이 갱신될 때까지 기다리고 전체 콘솔의 기존 오류도 실패로 처리합니다. 테스트가 0건이거나 결과가 미확정이면 통과시키지 않습니다. `verify --no-compile`은 컴파일을 요청하지 않습니다. 복잡한 인자는 UTF-8 파일로 작성해 `call TOOL --args-file FILE`로 넘기세요. 표준 입력은 파일명 대신 `-`를 사용합니다. Windows PowerShell에서는 한글을 파일로 전달하는 편이 안전합니다.

`errorDelta`는 `verify` 시작 직전과 종료 시점의 Console 오류를 비교합니다. 두 시점의 필터 결과가 완전하고 기존 항목이 순서대로 남아 있을 때 추가된 항목을 `newErrors`에 표시합니다. 각각 최신 오류 32개까지 비교하며, 초기화·필터·잘림이 감지되면 `comparison: unknown`, `newErrors: null`입니다. Console은 안정적인 이벤트 ID를 제공하지 않으므로 같은 내용의 오류가 사라졌다 다시 나타난 경우를 구별하지 못합니다. 로그를 지우지 않으며 기존 오류도 계속 실패로 처리합니다.

## 씬 변경 비교

같은 필터와 조회 범위를 유지해야 합니다. 기본 조회 제한은 20개입니다. 아래 예제에서는 필터에 해당하는 전체 결과를 요청합니다.

```powershell
$before = (& $u query --name Player --limit 0 | ConvertFrom-Json).result
# 비교할 작업을 수행한 후
if ($before.canDiff) {
    & $u query --name Player --since $before.snapshotId
}
```

`--since`에는 페이지 제한이 자동 적용되지 않습니다. `canDiff`가 거짓이면 범위를 좁히거나 전체를 다시 읽습니다. 큰 결과는 반환된 `file`에서 읽으세요. `sinceExpired`는 비교 기준이 사라졌다는 뜻이며 이때 반환된 트리는 새 기준입니다. 계층과 요청한 필드만 비교합니다. 개별 직렬화 속성은 `call inspect_read`로 전후 값을 가져오세요.

## 런타임 검증

```powershell
$base = Split-Path $u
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
| `events`, `report`, `cancel` | 현재 도메인의 기록, 결과 조회와 감시 취소에 사용합니다. `cancel`은 플레이 자체를 종료하지 않습니다. |
| `play --paused`, `step --count 30`, `resume`, `stop` | 프레임을 직접 진행해 관찰합니다. 실시간 감시와 구분하세요. |
| `player EXE PLAN` | 자체 관찰기가 들어 있는 Windows Development Build를 시작합니다. 결과와 Player.log 경로를 반환하고 제한 시간이 지나면 직접 실행한 자식 프로세스를 종료합니다. |
| `tail FILE` | 기존 로그 끝부분을 최대 1 MiB 범위에서 읽습니다. |

[시나리오 작성법](runtime.md) · [Codex용 요약](../skills/unitypilot/references/runtime.md)

`smoke.json`은 짧은 시간 동안 수집된 오류만 검사합니다. 나머지 런타임 예제의 PilotTarget, PilotButton과 입력 이벤트는 테스트용입니다. 게임에 맞는 대상과 조건으로 바꿔야 합니다. `--stream`은 실시간 이벤트 묶음과 마지막 결과를 NDJSON으로 출력합니다. `--out`은 마지막 결과만 저장합니다.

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
- `batch`는 한 프로세스와 재사용 가능한 연결에서 최대 500개 도구를 순차 호출합니다. 실패 시 앞서 완료된 작업을 반환하며 자동으로 되돌리지 않습니다. 긴 작업의 ID가 남았을 때는 `job ID --wait`로 추적합니다.

## 오프라인 분석

```powershell
& $u graph summary
& $u graph find Hero
& $u graph refs Assets/Prefabs/Hero.prefab
& $u graph deps Assets/Scenes/Main.unity
& $u graph missing --limit 30
```

`Assets` 아래의 경로, 메타 GUID와 대표적인 Unity 텍스트 에셋의 직접 참조를 읽습니다. 캐시는 `Library/UnityPilot/graph-v1.json`에 저장되며 파일 크기와 수정 시간이 같은 항목은 재사용합니다. 필요하면 `--rebuild`를 추가합니다. `missing`은 후보 목록입니다. 패키지, 바이너리 직렬화, 런타임 로딩, 동적 참조는 판정 범위 밖입니다. 자동 삭제에는 사용하지 마세요.

## 출력과 운영

- 기본 출력은 UTF-8 JSON 한 줄입니다. 성공은 `ok: true`와 `result`, 실패는 `ok: false`와 `error`입니다. 종료 코드 0은 성공, 1은 검증 또는 작업 실패, 2는 입력 오류, 3은 연결 또는 선택 실패, 4는 시간 제한입니다.
- 전역 옵션은 명령 앞에 둡니다. `--budget` 기본값은 16384바이트입니다. 큰 결과는 임시 파일에 기록하고 경로와 미리보기를 전달합니다. `--out FILE`은 지정한 파일을 덮어씁니다. 스트리밍 이벤트에는 이 크기 제한이 적용되지 않습니다.
- `--timeout`의 기본값은 120초입니다. 플레이 정리에는 최대 30초를 추가로 사용합니다. 연결이 끊긴 쓰기 요청은 자동 재전송하지 않습니다. 프로세스를 강제 종료한 경우 `status`, `report`로 남은 상태를 확인하세요.
- Unity의 **Tools → UnityPilot** 메뉴에서 로컬 브리지와 시작 시 실행 설정을 관리합니다. 에디터의 루프백 HTTP 서버는 기본 28200~28999 범위를 사용합니다. `%LOCALAPPDATA%\UnityPilot`의 토큰과 인스턴스 파일은 자격 증명입니다. 공유하지 마세요. 로컬 프로젝트와 도구 정의를 신뢰할 수 있을 때만 사용하세요.
- [에디터 도구](upstream/tools.md) · [입력 기능](upstream/input-tools.md) · [JSON 도구 정의](upstream/defined-tools.md) 문서는 원본 참고용입니다. 실제 사용 가능한 스키마는 `tools NAME`으로 확인합니다. Full에서 C# 스니펫은 `call execute_code --file snippet.cs`로 실행합니다.
- [출처와 변경 사항](../NOTICE.md) · [MIT 라이선스](../LICENSE) · [Rust 의존성 고지](../THIRD_PARTY.md)
