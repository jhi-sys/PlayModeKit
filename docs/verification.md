# 검증 기록과 재현 방법

Windows x64, Unity 6000.6.10f1, Rust 1.100.1 MSVC, CPU/GPU 카운터를 제공하는 D3D11 에디터를 사용했습니다. 사용자 게임과 분리된 작은 씬에 카메라, 큐브, 입력을 받는 컴포넌트와 uGUI 버튼을 넣었습니다.

## RAVE v1.9.0 · 씬 규모별 비교

[측정 표본](results/scale-1.9.0.json) · [테스트 실행기](../tests/compare/scale.py) · [재현 절차](../tests/compare/README.md) · [MCP 및 직접 작성한 C#과 비교](comparison.md)

두 버전의 Core ZIP에서 각 버전에 맞는 CLI와 브리지를 함께 사용했습니다. v1.8.0 → v1.9.0 → v1.9.0 → v1.8.0 순서로 매번 새 프로젝트를 열었습니다. 기본 테스트 씬에 큐브 100개를 만들고, 큰 씬에서는 큐브 앞에 빈 루트 오브젝트 3,000개를 추가했습니다. 각 항목은 프로젝트마다 3회 예열 후 12회 측정했습니다. 버전당 표본 24개를 합친 중앙값과 P95이며 단위는 ms입니다.

| 작업 | 앞에 추가한 루트 | v1.8.0 중앙값 / P95 | v1.9.0 중앙값 / P95 | 중앙값 변화 |
|---|---:|---:|---:|---:|
| 조회 배열 64건 | 0 | 19.20 / 26.99 | 16.45 / 20.87 | 14.3% 단축 |
| 공통 속성 64건 | 0 | 17.15 / 24.35 | 13.09 / 17.64 | 23.7% 단축 |
| 변경분 100개 · 전체 필드 | 0 | 14.78 / 21.81 | 15.69 / 20.96 | 6.2% 증가 |
| 변경분 100개 · 이름과 활성 상태 | 0 | 15.09 / 20.44 | 13.28 / 20.28 | 12.0% 단축 |
| 혼합 257건 | 0 | 39.71 / 52.53 | 34.98 / 47.59 | 11.9% 단축 |
| 조회 배열 64건 | 3,000 | 76.15 / 95.82 | 24.05 / 35.65 | 68.4% 단축 |
| 공통 속성 64건 | 3,000 | 76.99 / 101.79 | 16.05 / 27.06 | 79.2% 단축 |
| 변경분 100개 · 전체 필드 | 3,000 | 21.58 / 26.16 | 18.72 / 21.84 | 13.3% 단축 |
| 변경분 100개 · 이름과 활성 상태 | 3,000 | 23.10 / 30.18 | 15.90 / 18.72 | 31.2% 단축 |

조회는 경로로 지정한 64개의 로컬 X 좌표를 순서대로 검사했습니다. 혼합 작업은 64개 좌표를 두 번씩 읽는 두 구간 사이에 `compile_status`를 한 번 넣었습니다. 변경분은 `query --name Unit --since ID`로 대상 100개가 모두 그대로인지 확인했습니다. 필드를 지정한 경우 `--fields name,active`를 사용했습니다. CLI 실행부터 표준 출력 수신까지 측정했으며 예산은 1 MiB입니다.

작은 씬의 전체 필드 변경분은 중앙값이 약 0.91ms 늘었습니다. 바뀌지 않은 씬에서도 현재 상태를 다시 확인합니다. 큰 씬에서 같은 속성을 반복 조회할 때 이득이 가장 컸습니다. 계층 구성, 중복 이름, 에디터 부하에 따라 차이가 달라집니다.

### Unity 회귀 검사

Windows x64, Unity 6000.6.10f1에서 Core 118개와 Extended 113개 검사를 통과했습니다. 새 검사에는 비활성 부모, 이름이 같은 형제, 경로 구분자가 들어간 이름, 조건 오류와 페이지 처리, 필드 제한과 편집 후 변경 감지가 포함됩니다. Core는 Windows 개발 플레이어의 스트림과 일반 빌드의 관찰기 제외를, Extended는 Roslyn 코드 실행을 확인했습니다.

v1.6.3, v1.7.0, v1.7.1, v1.8.0의 두 에디션에서 [업그레이드 및 복원](../tests/edition_upgrade.py)을 확인했습니다. v1.9.0 CLI를 v1.8.0 브리지에 직접 연결해 기존 CLI와 좌표 64개의 값이 같은지 검사했습니다. 중간에 없는 경로를 넣자 앞의 37개 결과와 실패 위치가 유지됐고, 지원하지 않는 `--where`는 명시적으로 거부됐습니다.

## RAVE v1.8.0 · 에이전트 작업 비교

동일한 v1.8.0 Core 브리지에서 두 CLI를 번갈아 실행했습니다. 별도 Unity 프로젝트 두 개에서 항목마다 세 번 예열하고 30회씩 측정했습니다. 아래 표는 총 60회 중앙값과 95백분위수입니다. 프로세스 시작부터 표준 출력 수신까지 포함합니다. [원본 표본](results/agent-1.8.0.json) · [측정 코드와 재현 방법](../tests/compare/README.md)

| 작업 | v1.7.1 중앙값 / P95 | v1.8.0 중앙값 / P95 |
|---|---:|---:|
| 혼합 257건 | 126.39 / 139.35 ms | 35.63 / 42.58 ms |
| 혼합 65건 | 39.03 / 43.04 ms | 16.26 / 22.48 ms |
| 좌표 64개, 호출 배열 | 15.54 / 21.01 ms | 15.32 / 19.77 ms |
| 좌표 64개, 공통 속성 지정 | 지원 전 | 15.73 / 20.79 ms |
| `tools prefab` | 10.68 / 12.78 ms | 9.58 / 12.24 ms |

혼합 작업은 같은 좌표를 읽다가 중간에 컴파일 상태를 한 번 조회했습니다. 257건은 서로 다른 물체 64개의 X 좌표를 앞뒤로 두 번씩 읽었습니다. 출력 한도는 1 MiB로 통일했습니다. 각 작업의 반환값과 순서를 검사했습니다.

v1.8.0에서 64개 좌표의 공통 속성을 지정하면 요청은 7,799 → 728 B, 응답은 6,773 → 1,158 B입니다. 합계 14,572 → 1,886 B로 87.1% 줄었습니다. 공통 속성 형식의 처리 시간은 기존 배열과 비슷했습니다. 수치는 표준 입출력의 UTF-8 바이트 기준이며 에디터 내부 통신량, 모델 토큰 수, Codex의 과제 완료 시간은 측정하지 않았습니다.

### 실시간 기록과 관찰 비용

Core에서 매 프레임 변하는 정수 하나를 별칭 4개로 3분 동안 최대 30Hz로 관찰했습니다. `watch --strict-evidence --stream-out`으로 저장한 파일에서 이벤트 21,188건의 순번을 모두 확인했습니다. 누락과 수집 로그 유실은 0건이었습니다. 최근 512건만 남기는 이력에서 이전 20,676건이 밀려났지만 파일에는 모두 기록됐습니다. 파일은 1,885,984 B, 표준 출력은 경로가 포함된 최종 JSON 한 줄 805 B였습니다. 경로와 결과에 따라 출력 길이는 달라집니다.

별도 부하 검사에서 같은 값을 별칭 32개로 관찰했습니다. 각 조건을 교차해 300프레임씩 6회 측정한 결과, 프레임당 GC 할당량 중앙값의 중앙값은 관찰 중지와 30Hz 모두 7,957 B, 매 프레임 관찰 시 8,597 B였습니다. 30Hz에서도 샘플을 수집하는 프레임에는 비용이 들고 샘플 사이 변화는 놓칠 수 있습니다. [측정 결과](results/stream-1.8.0.json) · [검증 코드](../tests/pressure.py)

```powershell
python tests/e2e.py --unity $editor --tag Trace180 --soak-seconds 180
```

### 호환성과 회귀 검사

- Unity 6000.6.10f1에서 Core 99개, Extended 94개 검사를 통과했습니다. 호출 순서와 실패 위치, 제한된 출력에서의 스냅샷 ID, 기존 플레이 세션 보존, 플레이 종료 후 콘솔 오류, 이벤트 누락 시 실패 처리를 확인했습니다. Core의 Windows 개발 빌드는 이벤트를 기록했고 일반 빌드에서는 관찰기 DLL이 제외됐습니다.
- v1.6.3, v1.7.0, v1.7.1 설치 파일을 각각 `dist/v버전/`에 두고 `python tests/edition_upgrade.py`를 실행했습니다. 두 에디션씩 여섯 조합에서 업그레이드와 원상 복구를 확인했습니다.

## RAVE v1.7.1 · 배포 및 정리 검증

- **Unity** — Core 81개와 Extended 77개 검사를 통과했습니다. Core의 Windows 개발 빌드에서 이동과 의도한 오류를 확인했고 일반 빌드에서는 관찰기 DLL이 제외됐습니다. Extended에서 Roslyn 실행을 확인했습니다.
- **업데이트** — [v1.6.3](https://github.com/jhi-sys/RAVE/releases/download/v1.6.3/RAVE-Setup.exe)과 [v1.7.0](https://github.com/jhi-sys/RAVE/releases/download/v1.7.0/RAVE-Setup.exe)의 설치 파일을 각각 `dist/v1.6.3/`, `dist/v1.7.0/`에 두고 `python tests/edition_upgrade.py`를 실행했습니다. 네 조합 모두 에디션을 유지했고 프로젝트 매니페스트를 원본과 동일하게 복원했습니다.
- **배포 파일** — [패키지 검사](../tests/package.py)는 ZIP과 설치 관리자에 같은 파일이 들어가는지, 제외한 검증 자료 링크가 해당 릴리스 태그를 가리키는지 확인합니다. [정리 검사](../tests/cleanup.py)는 보존 설정, 만료 기간, 잠금 파일, 외부 폴더 연결을 검사합니다.

## RAVE v1.7.0 · Core와 Extended

- **에디션별 검사** — [Core 81개](results/core-1.7.0.json), [Extended 77개](results/extended-1.7.0.json), Rust 테스트 17개를 통과했습니다. Core에서 Windows 개발 빌드와 일반 빌드를 확인했습니다. Extended에서는 Roslyn으로 `6 * 7`을 실행해 42를 받았습니다.
- **설치 호환성** — [업데이트 검사](../tests/edition_upgrade.py)는 실제 v1.6.3 설치 프로그램으로 만든 프로젝트를 사용합니다. Standard는 Core로, Full은 Extended로 업데이트했고 복원한 프로젝트 매니페스트가 원본과 바이트 단위로 일치했습니다.
- **CLI** — 두 ZIP의 `rave.exe`는 동일한 997,888바이트입니다. Windows x64의 Core 검사에서 `rave --version`을 30회 실행한 중앙값은 9.095 ms입니다. 아래 씬 비교와 장시간 스트림 검사는 각 항목에 표기된 이전 릴리스에서 측정했습니다.

Both ZIPs contain the same 974.5 KiB CLI. The Core suite includes Windows Player builds. Extended adds the Roslyn execution test. To reproduce the migration check, place the [previous installer](https://github.com/jhi-sys/RAVE/releases/download/v1.6.3/RAVE-Setup.exe) in `dist/v1.6.3`, build the current release and run `python tests/edition_upgrade.py`. The test uses a temporary profile and disposable projects.

## RAVE v1.6.3 반복 생성

Unity에서 [Standard 81개](results/standard-1.6.3.json)와 [Full 77개](results/full-1.6.3.json) 검사를 통과했습니다. 큐브 100개를 한 번에 실행 취소하고 다시 실행해 위치와 콜라이더를 확인했습니다. 뒤따르는 작업이 실패하면 이번 계획만 되돌리고 이전 편집의 실행 취소 기록은 보존했습니다. Windows 개발 빌드에서는 의도한 오류를 감지했고 일반 빌드에는 관찰기 DLL이 없었습니다.

[큐브 100개 배치 실험](../tests/compare/README.md)을 1.6.2 → 1.6.3 → 1.6.3 → 1.6.2 순서로 실행했습니다. 버전별로 Standard CLI와 브리지를 함께 교체했고 각 실행에서 두 번 예열한 뒤 도구별로 12번 측정했습니다. 실행마다 에디터를 다시 시작했습니다. [원본 표본](results/grid-1.6.3.json)의 버전별 측정값 24개에서 중앙값을 구했습니다.

| 같은 빈 씬에 10×10 배치 | RAVE CLI | 공식 Unity MCP | isuzu MCP |
|---|---:|---:|---:|
| 1.6.2와 함께 측정 | 67.59 ms | 46.99 ms | 300.40 ms |
| 1.6.3과 함께 측정 | 40.13 ms | 45.79 ms | 305.85 ms |

단순 반복 생성에서는 하나의 실행 취소 그룹을 사용하고 마지막 오브젝트만 선택합니다. 이 조건에서 기존 버전보다 40.6% 짧게 걸렸습니다. 컴포넌트 초기화가 있으면 각 오브젝트를 선택하고, 부모나 개별 변환을 지정한 요청은 기존 경로를 사용합니다. 이런 작업과 복잡한 씬에서 같은 개선 폭을 기대할 수는 없습니다.

For each Standard build, we pooled two sets of 12 timed runs. The [runner](../tests/compare/grid.py) starts a fresh RAVE process per plan and reuses connected MCP clients. The [Editor fixture](../tests/compare/GridFixture.cs) checks names, positions, meshes and colliders after each run, outside the timer. This measures the simple 100-cube grid on one PC. The [Editor suite](../tests/e2e.py) separately checks selection, undo, redo, component values and rollback after a later operation fails.

## RAVE v1.6.2 검증 결과

[Standard 67개](results/standard-1.6.2.json)와 [Full 63개](results/full-1.6.2.json), Rust 테스트 16개가 통과했습니다. Standard에서는 Windows 개발 빌드와 배포 빌드도 검사했습니다. 에디터가 열린 상태에서 각 에디션의 CLI를 30회 새로 실행해 `status`를 측정했습니다. 중앙값은 Standard 9.552 ms, Full 10.359 ms였습니다. `rave.exe`는 996,352바이트이며 설치 관리자와 브리지는 별도입니다.

### RAVE 편집과 실행 검증

다음은 RAVE 자체 검사입니다. 64개 좌표 조회 및 큐브 100개 생성의 [세 도구 비교](comparison.md)와 구분합니다.

- **편집 충돌** — `apply --dry-run`으로 확인한 `count`가 0에서 17로 바뀐 뒤 `expect`가 0을 요구하는 계획을 실행했습니다. 첫 쓰기 전에 `conflict`를 반환했고 생성 예정이던 오브젝트는 없었습니다. 사용자가 조건을 지정한 값에만 적용됩니다.
- **실행 검증** — [3분 측정 결과](results/stream-1.6.2.json)에서 `watch --strict-evidence`가 매 프레임 갱신되는 정수 하나를 별칭 4개로 최대 30Hz에서 5,231회 표본화했습니다. 20,924개 이벤트의 순번이 모두 이어졌고, `streamLost`와 `droppedLogs`는 0이었습니다. 최근 512건을 유지하는 버퍼에서는 20,412건이 교체됐습니다. 다른 부하에서 무손실을 보장하지 않습니다. [별도 유실 검사](../tests/e2e.py)에서는 전송이 빠지면 엄격 모드가 실패했습니다.
- **실패 원인과 빌드** — 작업 스레드에서 발생시킨 오류와 PNG 화면을 확인했습니다. Windows 개발 빌드에서는 이동 조건이 통과했고 의도적으로 발생시킨 오류가 검출됐습니다. 일반 Windows 빌드에는 `UnityPilot.Runtime.dll`이 없었습니다. [Standard 검사 목록](results/standard-1.6.2.json)

### Edit and runtime checks

These tests exercise RAVE only. [Three-client measurements](comparison.en.md) cover the scene reads and grid creation.

- **Stale edit** — After preview, `count` changed from 0 to 17. An `apply` plan expecting 0 returned `conflict` before creating its first object. Only explicit `expect` conditions receive this protection.
- **Play Mode** — Over [180 seconds](results/stream-1.6.2.json), `watch --strict-evidence` sampled four aliases of one changing integer at up to 30 Hz. The client checked all 20,924 sequence numbers across 5,231 samples. No stream gaps or dropped logs occurred. The 512-entry history recycled 20,412 entries. Higher loads can lose events. A separate [loss test](../tests/e2e.py) confirmed strict mode rejected incomplete delivery.
- **Debugging and builds** — The [Standard suite](results/standard-1.6.2.json) checked a worker-thread error and a PNG capture. A Windows development build passed a movement check and reported an injected error. The non-development build excluded `UnityPilot.Runtime.dll`.

### 이동 입력 중복 재현

[이동 시나리오](../examples/probe.json)는 시작 X 좌표를 저장하고 게임에 등록된 `advance` 액션을 한 번 보냅니다. 이후 `moved` 이벤트, X 증가량 2 이상, `count` 1을 순서대로 검사합니다. 각 조건의 기한은 0.5초입니다. 키보드 드라이버는 이 실험의 검사 범위에 포함되지 않습니다.

[테스트용 컴포넌트](../tests/fixture/PilotTarget.cs)의 `OnEnable`과 `OnDisable`에서 같은 핸들러를 두 번씩 등록하고 해제하는 복사본과 원본을 각각 새 프로젝트에서 실행했습니다. 두 실행 모두 `journal.errors`와 `journal.lost`는 0이었습니다. 중복 등록한 쪽은 앞의 두 조건을 통과한 뒤 마지막 조건에서 실패했습니다. 결과의 `failedStep`은 0부터 셉니다.

```json
[
  {"coverage": "scenario", "passed": false, "failedStep": 4, "reason": "Step 4 deadline missed", "values": {"count": 2, "x": 4.0}},
  {"coverage": "scenario", "passed": true, "failedStep": null, "reason": null, "values": {"count": 1, "x": 2.0}}
]
```

### Reproduce the double input

Use a disposable test project only. [Build from source](#소스에서-재현) and run `python tests/e2e.py --unity $editor --tag Replay --keep-artifacts`. Open `.build/projectReplay` in Unity. In its copy of `Assets/PilotTarget.cs`, repeat the subscription inside `OnEnable` and the matching unsubscription inside `OnDisable`. Wait for compilation. Run these commands in the repository root, remove the duplicate lines in the test project, then rerun the commands.

```powershell
$project = (Resolve-Path .build/projectReplay).Path
$cli = (Resolve-Path target/release/rave.exe).Path
& $cli --project $project call fixture_setup
& $cli --project $project run examples/probe.json --stream
```

The plan sends one registered game action. Both runs emit `moved` and travel at least two units with zero logged errors. Only the fixed version satisfies `count == 1`. The JSON above shows selected fields from both reports, failing run first.

## RAVE v1.6.1 검증 결과

- [Standard 67개](results/standard-1.6.1.json), [Full 63개](results/full-1.6.1.json), Rust 테스트 15개가 통과했습니다. 상태 조회는 각 에디션에서 30회 실행한 결과입니다.
- `tests/updates.py`에서 브리지만 빠진 프로젝트를 재현했습니다. 두 에디션의 재설치, 원래 manifest 백업, 관리 기록 보관을 검사했습니다. 열린 프로젝트, 등록 정보 불일치, 확인 후 파일 변경, 임베디드 패키지에 대해서는 복구가 차단되는지 확인했습니다.
- `tests/terminal.py`에서 키보드로 상세 진단, 취소, 재설치, 기록 보관을 실행했습니다. 기록만 정리한 뒤 manifest가 원본과 일치했습니다.

## RAVE v1.6.0 검증 결과

| 검사 | 결과 | 확인한 내용 |
|---|---|---|
| [Standard](results/standard-1.6.0.json) | 67개 통과 | 씬 편집, 입력·이벤트 검증, 누락 감지, Windows 개발 및 배포 빌드 |
| [Full](results/full-1.6.0.json) | 63개 통과 | 공통 동작과 Roslyn 코드 실행 |
| Rust | 15개 통과 | CLI 13개와 설치 관리자 2개 |
| 버전 전환 | Standard·Full | 격리 환경에서 PlayModeKit v1.5.0을 설치하고 RAVE로 업데이트한 뒤 이전 manifest를 바이트 단위로 복원 |
| 설치 관리 | 실제 Unity 에디터 | 프로젝트 A에서 패키지를 제거하고 재컴파일한 뒤 B에서 인증과 상태 응답을 확인 |

기존 스킬에 사용자 변경을 추가하고, 이전 실행 파일을 변경한 경우에도 검사했습니다. 새 스킬은 별도 경로에 설치되며 이전 실행 파일의 해시가 설치 기록과 다르면 구버전 호출이 거부됩니다. 두 에디션의 상태 조회 수치는 별도 실행에서 각각 30번의 CLI 호출을 측정했습니다. 아래 이전 버전의 10분 기록 및 비교 실험은 해당 버전에서 수집한 값입니다.

## PlayModeKit v1.5.0 검증 결과

| 검사 | 결과 | 재현한 동작 |
|---|---|---|
| [Standard](results/standard-1.5.0.json) | 67개 통과 | 컴파일과 플레이, 경계값 비교, 세션 취소, 편집 충돌, 스트림 유실, Windows 개발용·일반 빌드 |
| [Full](results/full-1.5.0.json) | 63개 통과 | Standard와 겹치는 에디터 검사 및 Roslyn 실행 |
| Rust | 15개 통과 | 그래프와 한글 경로, 묶음 조회 대상, 출력 준비, 오류 요약, 스트림 수집 주기와 엄격 검증 등 |
| 설치 | 격리된 사용자 환경 | 에디션 유지, 팀 설치, 기존 스킬 보존, BOM과 줄바꿈 복원, 프로젝트 A 제거 후 B 연결 유지 |

기한보다 먼저 도착한 동기 이벤트 두 개를 5Hz에서 각각 소비했고, 기한이 지난 표식은 거절했습니다. 서로 다른 64비트 정수, 앞 512자만 같은 문자열, 소수로 입력한 이력 크기를 각각 검사했습니다. 없는 출력 폴더를 지정한 `apply`는 씬을 변경하지 않았습니다. `expect`가 있으면 미리보기 뒤 달라진 속성을 확인하고 첫 변경 전에 중단합니다. `expect`가 없는 계획은 이전과 동일하게 실행됩니다.

### v1.4.0과 비교한 측정 결과

[성능 측정값과 시험 조건](results/performance-1.5.0.json) · Windows x64, Unity 6000.6.10f1 Standard, D3D11 배치 에디터, 별도 합성 장면. 다른 프로젝트와 디스크에서는 측정값이 달라질 수 있습니다.

| 측정 항목 | v1.4.0 | v1.5.0 | 조건 |
|---|---:|---:|---|
| 관찰 중 GC 할당 중앙값 | 74,389 B/프레임 | 8,597 B/프레임 | 매 프레임 바뀌는 정수에 별칭 32개, 스트리밍 끔, 각 300프레임 × 6구간 |
| `graph refs` 반복 조회 중앙값 | 338.75ms | 42.89ms | 텍스트 프리팹 5,000개와 메타 파일, 동일한 캐시, 14쌍 |
| `batch` 속성 30회 조회 중앙값 | 25.39ms | 13.36ms | 같은 v1.5 브리지에 각 CLI로 동일 속성을 읽는 30쌍 |
| `batch` 상태 30회 조회 중앙값 | 23.73ms | 11.99ms | 위와 같은 조건 |

GC 할당은 에디터 전체 수치입니다. 관찰을 끈 기준선은 양쪽 모두 7,957 B/프레임입니다. 결과를 전송하는 비용은 이 GC 비교에 포함되지 않습니다. 역참조 조회는 캐시가 있는 재실행에 한정했습니다. 최초 색인에서는 파일 읽기 비용이 컸습니다. 파일 크기와 수정 시간이 모두 유지되는 동기화 후에는 `graph --rebuild`를 사용하세요. 시간은 CLI 프로세스 시작과 응답 수신을 포함합니다. Codex의 토큰 비용이나 실제 게임의 FPS를 추정한 값은 아닙니다.

### 이벤트를 놓치지 않으려면

`--stream`을 사용하면 CLI가 버퍼 용량과 관찰 값 수에 맞춰 요청 간격을 조정합니다. 같은 v1.5 브리지에서 매 프레임 변경 32건, 이력 512건, 0.65초씩 각 6회를 교차 측정했습니다. 개발 과정에서 사용한 고정 100ms 방식의 누락 중앙값은 10,016건이었고 최종 방식에서는 여섯 번 모두 0건이었습니다. 구간별 프레임 간격 P95의 중앙값은 1.86ms에서 3.27ms로 늘었습니다. 부하가 큰 스트리밍은 게임의 실행 시간에도 영향을 줍니다.

- 프레임 성능을 측정할 때는 스트리밍을 끄고 같은 장면에서 관찰을 끈 기준선을 함께 측정하세요.
- 전송 기록이 중요하면 `--strict-evidence`를 사용하세요. 한 프레임에 이력 크기보다 많은 표식이 발생하면 적응식 수집에도 누락이 생길 수 있습니다. 이 경우 엄격 모드는 실패합니다. 불필요한 상태 관찰을 줄이거나 `history`를 늘리세요.
- 별도 10분 시험은 매 프레임 바뀌는 정수 4개를 최대 30Hz로 관찰하고, 전송 묶음별 순번 경계와 수신 건수를 확인했습니다. [최종 측정값](results/performance-1.5.0.json)의 `strictStream`에 스트림 누락, 수집 로그 유실, 순환 버퍼 덮어쓰기 횟수를 구분했습니다. P95·P99는 마지막 최대 8,192개 프레임 간격 기준입니다.

다시 측정하려면 소스 빌드 후 새 태그의 전용 테스트 프로젝트를 사용하세요. 아래 검사는 `.build/projectLoad15-artifacts`에 `load.json`과 `stream.ndjson`을 남깁니다. 재실행할 때는 새 태그를 선택하세요.

```powershell
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
python tests/e2e.py --unity $editor --tag Load15 --soak-seconds 600 --keep-artifacts
```

## PlayModeKit v1.4.0 검증 결과

| 환경 | 결과 | 확인한 동작 |
|---|---|---|
| [Standard](results/standard-1.4.0.json) | 47개 통과 | 인증과 에디터 PID, Play Mode 도메인 재로딩, 게임 이벤트, 예외, 로그, Windows 개발용·일반 빌드 |
| [Full](results/full-1.4.0.json) | 43개 통과 | Standard와 겹치는 에디터 검사와 Roslyn C# 실행 |
| Rust | 10개 통과 | 프로젝트 선택, 버전·에디션 판정, 그래프, 오류 변화, manifest 복원, 한글 너비와 유니코드 키 입력 등 |
| 설치 | 별도 사용자 환경 | 로컬 Full 1.0.0 감지와 1.4.0 전환, 원본 바이트 복원, 기존 CLI·스킬 보존, Git 주소 고정, 중복 방지, 등록 이전, 미등록 참조 보호 |
| 제거 | 독립된 A·B 프로젝트 | A에서 실제 제거 후 패키지 해석과 재컴파일, B에서 인증된 상태 조회 |
| 키보드 | Windows 가상 터미널 | 언어 전환, 좁은 창, 한글 검색과 경로 입력, 취소, 에디션 유지 업데이트, 복원, 팀 설치와 연결 진단 |

[예외 발생 예제](../examples/thread.json)에서는 워커 스레드의 오류를 의도적으로 발생시켜 로그와 [실패 시점의 화면](results/failure.png)을 확인했습니다. 런타임 동작을 검사하는 [이동 예제](../examples/probe.json)는 입력 이후 들어온 이벤트와 실제 위치 변화를 확인합니다. Windows 개발용 플레이어는 정상 동작과 실패를 모두 검사했습니다. 일반 빌드에서는 관찰기 어셈블리가 빠지는지 검사했습니다.

CLI 파일은 965,120바이트, 관리자는 490,496바이트입니다. 통합 검사 중 다른 에디터가 동시에 실행된 환경에서 상태 조회 30회의 중앙값은 Standard 19.768ms, Full 18.514ms였습니다. [세 도구 비교](comparison.md)는 이전 제품명으로 수행한 v1.2.0의 별도 실험입니다. 위 검사 수에는 공통 항목이 포함되며 사용자 게임, 타 플랫폼 및 Codex의 자연어 이해 성공률은 검증 범위 밖입니다.

## v1.3.0 검증 결과

| 검사 | 결과 |
|---|---|
| Rust 단위 테스트 | 인자 변환, 프로젝트 선택, 그래프 캐시, 조회 제한, 오류 비교, manifest 원본 바이트 복원, 버전 비교와 한글 화면 너비 8개 통과 |
| Rust 정적 검사 | rustfmt 및 Clippy 경고를 오류로 설정한 검사 통과 |
| [기본판 통합 검사](results/standard-1.3.0.json) | 47개 통과. Windows Development Build와 일반 빌드 포함 |
| [Full 통합 검사](results/full-1.3.0.json) | 43개 통과. 기본판과 공통 항목 포함. Roslyn으로 실제 C# 실행 확인 |
| 설치 및 스킬 | ZIP을 별도 사용자 경로에 설치하고 기본판과 Full 전환, 복구, 한글 경로, 사용자 스킬 및 AGENTS.md 보존 확인 |
| 실행 대상 | 프로젝트 밖에서 대상 없는 편집·실행 명령 9가지가 종료 코드 3으로 차단됨 |
| 실시간 이벤트 | 입력 전 표식 거부, 동기 콜백의 같은 이름 표식 2회 소비, 덮어써진 증거로 검증 시 실패 |
| 편집 | 잘못된 대상·타입·속성·값 사전 거부, 미리보기 후 원본 값 유지, 계층 비교와 만료 확인 |

오류를 넣은 테스트에서는 예상한 실패 코드와 로그, PNG, 일시정지, 정리 상태를 검사했습니다. [테스트 장면 캡처](results/failure.png)는 워커 스레드에서 의도적으로 오류를 발생시킨 직후의 게임 카메라입니다. 로그가 실제 오류의 증거이며 화면 자체에는 예외 메시지를 그리지 않습니다.

## v1.3.0 설치 관리자와 구버전 전환

- 같은 이름을 가진 두 프로젝트에서 상대 경로의 Standard와 절대 경로의 Full 1.0.0을 구분했습니다. 두 에디션 모두 업데이트 후 원래 연결을 복원하고 BOM과 CRLF를 포함한 manifest 원본 바이트를 비교했습니다.
- 별도 사용자 폴더에서 1.2.0 CLI, 1.0.0 포터블 스킬과 미등록 Full 1.0.0의 조합을 재현했습니다. CLI와 스킬을 먼저 올린 뒤 프로젝트는 따로 업데이트했습니다. 수정한 스킬, 잠긴 프로젝트, 확인 후 바뀐 manifest 또는 에디션, 외부 패키지와 더 높은 버전은 자동 변경하지 않았습니다.
- Windows 가상 터미널에서 54열 × 20행을 포함한 화면 크기로 언어 선택과 기억, 무색상 출력, 검색, 한글 경로 입력, 연결 변경 취소, 업데이트와 복원까지 검사했습니다. README 화면은 테스트 프로젝트를 사용한 터미널 출력 예시이며 경로는 예시용으로 바꿨습니다.
- Unity에서 프로젝트를 실제로 열어 디스크의 버전과 응답한 에디터의 버전 및 에디션을 대조했습니다. 한 프로젝트를 제거하고 다시 컴파일한 뒤 다른 프로젝트의 연결과 상태 조회를 확인했습니다.
- 배포용 CLI는 931,840바이트, 별도 관리자는 475,648바이트입니다. 두 에디션을 동시에 검사한 결과에는 공통 항목이 포함됩니다. [이전 Standard](results/standard.json)와 [이전 Full](results/full.json)의 수치는 이전 버전의 기록으로 유지했습니다.

## v1.2.0 설치와 제거 검사

- 격리한 사용자 폴더와 이름이 같은 A·B 프로젝트를 사용했습니다. Setup을 프로젝트 안에서 호출해도 사용자 설치만으로는 manifest가 바뀌지 않았습니다.
- 두 프로젝트를 Standard로 연결하고 A만 Full로 전환했습니다. A에 추가한 다른 패키지와 사용자 파일을 유지하면서 UnityPilot을 제거했습니다. A를 다시 열고 등록 패키지 목록, 컴파일, 독립적인 배치 로그와 잠금 파일을 확인했습니다. B의 CLI는 해당 에디터 PID로 인증된 `health --check`와 `status`를 계속 실행할 수 있었습니다.
- 별도 임시 환경에서 미리보기 이후 파일 변경, 잠긴 프로젝트, 코드·어셈블리 참조, 이전 로컬 연결 복원, 구형 수동 설치, 수정한 스킬, 중단된 기록 복구를 확인했습니다. 로컬 테스트 서버에서 PID가 다른 응답을 거부하고 확인된 프로젝트의 토큰만 삭제하는지도 검사했습니다.
- Windows 가상 터미널 54열 × 20행에서 한국어 취소, 영어 설치, 설치된 CLI에서 관리 메뉴 열기와 종료를 확인했습니다. 대화형 화면의 모든 경로를 자동으로 조작한 것은 아닙니다.

## v1.2.0 통합 검사 중 측정값

공식 Unity MCP 및 isuzu와 같은 에디터에서 측정한 수치는 [세 도구 비교](comparison.md)에 있습니다. 아래 표는 UnityPilot의 두 에디션을 각각 통합 검사하면서 기록한 결과입니다. 실행 환경과 표본 수가 다르므로 각 표 안에서 비교하세요.

| Windows x64 | 기본판 | Full |
|---|---:|---:|
| 버전 조회 중앙값 / P95 | 9.305 / 10.243ms | 9.520 / 10.950ms |
| 상태 조회 중앙값 / P95 | 11.471 / 14.247ms | 14.503 / 16.320ms |
| 큐브 100개 생성과 Rigidbody 100개 추가 | 125.868ms | 159.483ms |

각 조회는 워밍업 3회 후 30회 실행했습니다. 배치 편집은 한 번씩 측정하고 마지막 오브젝트의 질량까지 확인했습니다. 두 판의 CLI는 891,392바이트로 동일합니다. 별도 관리 프로그램은 387,072바이트입니다. 일부 검사는 두 에디터를 동시에 실행한 환경에서 측정했습니다. 통합 검사에는 공통 항목이 있으며, 측정 환경과 시점이 달라 버전 간 성능 차이를 단정할 수 없습니다. 설치 검사는 임시 사용자 폴더와 실제 배포 ZIP을 사용했습니다. Codex에 자연어로 작업을 지시한 전체 과정의 성공률은 측정하지 않았습니다.

## v1.0.0 [이전 성능 측정](results/profile.json)

| 측정 | 중앙값 | P95 |
|---|---:|---:|
| 기존 isuzu-unity-cli 4.4.2 버전 조회 | 13.331ms | 15.103ms |
| UnityPilot 버전 조회 | 6.247ms | 7.124ms |
| UnityPilot 기본판 실행부터 Play Mode 상태 조회 후 종료 | 9.601ms | 10.581ms |

버전 조회는 워밍업 3회 이후 30회씩 교차 실행했습니다. Unity에 접근하지 않는 프로세스 비용입니다. 상태 조회는 통합 검사 중 따로 30회 측정했습니다. 빌드, 컴파일, 씬 로딩을 포함하는 전체 워크플로 개선율로 해석할 수 없습니다.

UnityPilot 초기 개발 빌드의 100개 Cube 생성과 100개 Rigidbody 추가 작업은 약 9.10초였습니다. 전체 어셈블리 열거를 Unity TypeCache와 도메인별 타입 캐시로 바꾼 뒤 같은 개발 빌드 조건에서 0.157초였습니다. v1.0.0 기본판 통합 검사에서는 0.134초였고, 마지막 오브젝트의 질량이 2인지 검증했습니다. 각각 단일 실행입니다. 기존 UnityMCP에 동일한 배치 명령은 없어 원본 대비 배수로 비교하지 않았습니다.

실시간 감시를 끄거나 일정한 스칼라 두 개를 LateUpdate마다 읽는 조건을 번갈아 각 4회, 회당 120프레임 측정했습니다. 구간 중앙값 4개의 중앙값은 메인 스레드 0.2995ms와 0.3065ms, 프레임당 GC 할당 7957바이트와 8025바이트입니다. 작은 테스트 씬의 관찰치이며 이벤트 폭주, 많은 변수 변화, 모바일, IL2CPP, XR 및 사용자 게임 성능은 확인하지 않았습니다. Timeline과 Recorder 등 선택 기능의 전체 조합도 검증 대상에 포함하지 않았습니다.

## 소스에서 재현

Python 3.11+, MSVC C++ 빌드 도구, Rust stable MSVC와 rustfmt, clippy가 필요합니다. 실행 파일을 사용하는 사람은 Rust를 설치할 필요가 없습니다.

```powershell
# 소스 루트
.\build.ps1
# Rust가 없으면 .\build.ps1 -Bootstrap 으로 이 폴더 아래에 도구를 설치할 수 있습니다.
python tests/package.py
python tests/install.py
python tests/updates.py
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
python tests/lifecycle.py --unity $editor
# 아래 터미널 검사는 테스트 전용 pywinpty가 필요합니다.
python tests/terminal.py
python tests/e2e.py --unity $editor --builds
python tests/e2e.py --unity $editor --extended
```

`tests/lifecycle.py`는 이름이 같은 두 프로젝트를 격리해 설치와 제거를 검사합니다. 자동 제거 검사에는 기본 Unity Hub 위치의 6000.6.10f1을 사용합니다. 에디터 없이 설치만 검증하려면 `python tests/lifecycle.py`를 실행하세요.

`tests/e2e.py --unity`는 현재 버전의 ZIP을 임시 사용자 폴더에 설치합니다. 배치 모드에서 서버를 시작하려면 `-unityPilotServer`가 필요합니다. `fixture_setup`은 테스트 씬을 다시 만드므로 테스트용 Assets를 실제 게임에 복사하지 마세요.

### 검증 자료 관리

- 자동 검사는 `.build/runs/` 안에 새 작업 폴더를 만듭니다. 성공하면 해당 폴더만 제거합니다. Unity 통합 검사는 결과 JSON, 실패 화면과 선택적 부하 측정 JSON을 `.build/reports/` 아래에 남깁니다.
- 실패한 폴더는 7일 동안 보존합니다. 그 뒤 다음 자동 검사나 `.\scripts\clean.ps1` 실행 시 정리됩니다. [정리 범위와 미리보기](../CONTRIBUTING.md#test-workspaces)
- 직접 재현할 때는 `--keep-artifacts`를 추가하세요. Unity 테스트 프로젝트는 `.build/project` 또는 `.build/full-test`에, 로그와 빌드는 이름 뒤에 `-artifacts`를 붙인 폴더에 남습니다. 기존 경로가 있으면 `--tag B`처럼 새 접미사를 선택하세요. 해당 프로젝트를 직접 열고 같은 태그로 `--unity` 없이 실행하면 자동 삭제되지 않습니다.

프로파일을 다시 측정하려면 `--keep-artifacts`로 만든 태그 없는 Core 프로젝트를 Unity로 연 뒤 테스트 씬을 활성화하고 Edit Mode에서 `python tests/measure.py`를 실행합니다. 결과는 `.build/project-artifacts` 아래에 생성됩니다. GUI 장치가 없는 에디터는 첫 Play 전환에서 그래픽 오류를 기록할 수 있어 D3D11을 사용했습니다. 개발용 플레이어의 `--headless` 검사는 별도로 통과했습니다.
