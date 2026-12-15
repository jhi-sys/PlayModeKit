# RAVE, Unity MCP, 직접 작성한 C# 비교

[README](../README.md) · [English](comparison.en.md) · [에디터 측정값](results/live-1.9.0.json) · [C# 측정값](results/direct-1.9.0.json) · [재현 절차](../tests/compare/README.md)

## v1.9.0 · 열린 에디터에서 작업할 때

에이전트가 이미 알고 있는 경로로 로컬 X 좌표 64개를 읽거나, 빈 씬에 큐브 100개를 간격 2의 10×10 격자로 배치했습니다. Windows x64, Unity 6000.6.10f1, D3D11 배치 모드에서 각 작업의 중앙값을 비교했습니다.

| 실행 방식 | 좌표 64개 | 큐브 100개 | 재생 상태 1회 |
|---|---:|---:|---:|
| RAVE Core 1.9.0 | **13.676 ms** | **40.635 ms** | 10.134 ms |
| Unity CLI 1.3.0의 MCP · Pipeline 1.1.0 | 6,661.982 ms | 50.100 ms | 2.921 ms |
| isuzu UnityMCP 4.4.2 | 47.529 ms | 341.799 ms | **0.574 ms** |

- **호출** — RAVE는 공통 속성 `batch` 또는 `apply` 한 번을 새 프로세스로 실행했습니다. 공식 MCP는 `job_batch` 안에 `component get_properties` 64개를 담거나 `gameobject_create_many` 한 번을 호출했습니다. isuzu는 `inspect_read` 64회 또는 `gameobject_create` 100회를 순차 호출했습니다. 상태 조회는 각각 `status`, `editor_status`, `play_mode_status` 한 번입니다.
- **측정** — [같은 프로젝트](../tests/compare/benchproject.py)에 세 패키지를 넣고 생성과 조회 실험은 별도 에디터에서 실행했습니다. [클라이언트 순서](../tests/compare/live.py) 6가지를 순환했습니다. 항목당 2회 예열 후 씬 작업은 12회, 상태 조회는 30회 측정했습니다. MCP는 연결과 초기화를 마쳤고 RAVE는 프로세스 시작과 종료를 포함합니다. Python에서 요청을 시작해 결과를 해석할 때까지 쟀습니다.
- **검사** — [좌표](../tests/compare/reads.py)는 1부터 64까지 순서대로 일치해야 합니다. 공식 MCP는 위치 벡터를 반환해 X만 추출했고 나머지는 X만 읽었습니다. [격자](../tests/compare/GridCheck.cs)는 루트 100개, 이름의 고유성, 모든 좌표, 큐브 메시와 BoxCollider를 검사했습니다. 검증과 씬 초기화 시간은 제외했습니다. 이름 접미사는 각 도구의 기본 규칙을 따릅니다.

이 조건에서 RAVE는 큐브 배치 시간이 공식 MCP보다 **18.9%**, isuzu보다 **88.1%** 짧았습니다. 좌표 조회는 isuzu보다 **71.2%** 짧았습니다. 단일 상태 조회는 연결된 두 MCP가 유리했습니다. 공식 MCP의 좌표 조회 시간에는 선택한 배치 구현과 반환 형식의 영향이 함께 들어 있습니다. 다른 명령, 병렬 호출, 즉석 코드 실행 또는 MCP 프로토콜 일반에 같은 차이가 난다고 볼 수 없습니다.

## 에이전트가 RAVE와 MCP 없이 직접 처리할 때

에이전트가 작성한 [Unity Editor C#](../tests/compare/Direct.cs)을 두 브리지 모두 없는 별도 프로젝트에 저장했습니다. [실행기](../tests/compare/direct.py)가 `Unity.exe -batchmode -quit -executeMethod Direct.Run`을 호출했습니다. 작업별 1회 예열 후 순서를 번갈아 6회씩 측정했습니다.

| 시간을 잰 구간 | 좌표 64개 | 큐브 100개 |
|---|---:|---:|
| 이미 로드된 C#의 Unity API 작업 본문 | **0.763 ms** | **4.238 ms** |
| 셸에서 Unity를 실행해 결과 파일을 읽기까지 | 6.309 s | 6.414 s |

두 행은 같은 실행에서 잰 구간으로, 합산하지 않습니다. C#은 루트를 한 번 순회해 Transform 값을 직접 읽고, 생성 시 실행 취소 그룹을 만들지 않습니다. 본문 시간은 씬 준비, 명령 전달과 결과 파일 기록을 제외합니다. 전체 시간에는 에디터 시작, 테스트 씬 준비, 작업, 결과 기록, 종료와 파일 읽기가 포함됩니다. 큐브 검사는 전체 시간에 포함되고, 좌표 검사는 파일을 읽은 직후 별도로 수행합니다.

자주 쓰는 전용 스크립트가 이미 에디터에 로드돼 있다면 직접 실행하는 편이 빠릅니다. 새 프로세스로 Unity를 실행하는 경우는 열린 에디터를 사용하는 도구와 비용 구조가 다릅니다. 단순 소스 편집, 저장된 YAML 분석, AI 모델의 추론·코드 작성 시간, 토큰과 과제 성공률은 측정하지 않았습니다. [대규모 씬에서 v1.8.0과 비교](verification.md)

---

## RAVE 1.6.3와 연결된 MCP 두 가지

[당시 조회 표본](results/reads-1.6.3.json)

Codex가 씬 경로를 이미 알고 있을 때, 64개 오브젝트의 로컬 X 좌표를 모두 가져오는 시간을 쟀습니다. 같은 에디터에서 재생 상태도 한 번씩 확인했습니다. 아래 수치는 각각 12회와 30회의 중앙값입니다.

| 측정 경로 | 좌표 64개 | 재생 상태 1회 |
|---|---:|---:|
| RAVE Standard 1.6.3 · CLI | **17.663 ms** | 10.431 ms |
| isuzu UnityMCP 4.4.2 · HTTP | 44.259 ms | **0.598 ms** |
| Unity CLI 1.3.0 · MCP 표준 입출력 · Pipeline 1.1.0 | 7,020.074 ms | 3.024 ms |

좌표 64개를 읽을 때 RAVE는 isuzu보다 26.596 ms(60.1%) 짧게 걸렸습니다. 반대로 상태를 한 번만 확인하면 프로세스가 이미 떠 있는 두 MCP 경로가 빨랐습니다. 단순 조회가 대부분인 팀은 이 결과만으로 도구를 바꿀 이유가 적습니다.

### 같은 작업을 어떻게 요청했나요?

- **RAVE**는 매번 새 프로세스를 시작해 `batch -`로 `inspect_read` 64건을 보냈습니다. CLI 호출 1회 안에서도 브리지는 읽기를 최대 32건씩 나눠 처리합니다. 상태 조회는 `status`를 사용했습니다.
- **isuzu**는 연결된 HTTP MCP에서 같은 `inspect_read`를 64회 순차 호출했습니다. 두 도구 모두 `Transform.m_LocalPosition.x`를 요청했습니다. 상태 조회는 `play_mode_status`입니다.
- **공식 Unity MCP**는 `job_batch` 1회에 `component get_properties` 64건을 담았습니다. 트랜잭션을 끄고 `result-fields`로 `m_LocalPosition`만 반환하게 했습니다. Transform 속성을 조회해 위치 벡터 전체를 반환하므로 스칼라 하나를 읽는 앞의 두 경로와 처리량이 다릅니다. 상태 조회는 `editor_status`입니다.

### 큐브 100개 배치

같은 버전의 에디터에서 별도 빈 씬에 큐브 100개를 간격 2인 10×10 격자로 배치했습니다. 매회 [Unity 검사 코드](../tests/compare/GridFixture.cs)가 루트 오브젝트 100개, 이름의 고유성, 모든 위치, 큐브 메시와 BoxCollider를 확인하고 씬을 초기화했습니다. 이름의 숫자 접미사는 도구별 기본 방식을 따릅니다. 결과 검사와 씬 초기화는 시간에서 제외했습니다. 조회 실험과 별개로 실행했습니다.

| 경로 | 요청 | 생성 시간 중앙값 | JSON 인자 합계 |
|---|---|---:|---:|
| RAVE CLI | `apply` 1회, `repeat`와 `grid`로 배치 | **40.129 ms** | 137 B |
| isuzu MCP | 위치를 지정한 `gameobject_create` 100회 순차 실행 | 305.848 ms | 6,790 B |
| 공식 Unity MCP | 좌표 배열을 지정한 `gameobject_create_many` 1회 | 45.791 ms | 960 B |

두 번의 독립 실행에서 도구별로 매번 두 차례 예열하고 12회 측정했습니다. 24개 표본의 중앙값 기준으로 RAVE는 공식 Unity MCP보다 12.4%, isuzu보다 86.9% 짧게 걸렸습니다. [버전별 재측정](verification.md)에서 v1.6.2는 67.59 ms, v1.6.3은 40.13 ms였습니다.

기존 `apply` 명령을 그대로 사용합니다. v1.6.3은 단순 반복 생성 시 종류를 한 번만 해석하고 하나의 실행 취소 그룹에 생성 기록을 모읍니다. 마지막 큐브만 선택하며 각 오브젝트의 상세 JSON을 만들지 않습니다. 컴포넌트 초기화가 있으면 개별 선택을 유지합니다. 부모나 개별 변환을 지정하면 기존 처리 경로를 사용합니다.

입력 크기는 [실험 코드](../tests/compare/grid.py)에 있는 JSON 인자를 공백 없이 UTF-8로 직렬화한 길이의 합입니다. RAVE의 `apply` 계획에는 내부 도구 이름이 포함됩니다. 셸과 RPC 포장, 응답, 프롬프트와 토큰은 제외합니다. [생성 표본과 응답 크기](results/grid-1.6.3.json)

### RAVE 자체 검사

- **변경분 조회** — 100개 큐브의 첫 스냅샷을 만든 다음 `/Tile0`만 비활성화했습니다. 같은 씬에서 `query --name Tile --limit 0`의 전체 표준 출력은 15,262 B, `--since`를 붙인 결과는 422 B였습니다. 한 번의 비교에서 변경 1개와 미변경 99개를 확인했습니다. 최초 스냅샷 비용은 별도이며, isuzu도 계층 변경 비교를 지원합니다.
- [편집 충돌과 플레이 검증 결과](verification.md#rave-편집과-실행-검증)에서 미리보기와 적용 사이에 값이 달라진 경우, 3분 스트림 수집, 개발 빌드 오류 감지를 확인할 수 있습니다.

### 측정 범위

Windows x64 PC 한 대, Unity 6000.6.10f1, D3D11 배치 모드에서 각 실험마다 세 도구가 같은 Edit Mode 씬을 사용했습니다. 좌표 조회 실험의 경로는 `/Probe0`부터 `/Probe63`까지입니다. 각 작업에서 도구별로 두 번 예열하고 여섯 가지 순서를 순환했습니다. 조회 실험에서는 매회 좌표 64개가 1부터 64까지 순서대로 일치하는지 검증했습니다.

Python에서 요청을 시작해 응답을 해석하고 값을 꺼낼 때까지 측정했습니다. RAVE는 실행과 종료가 포함되며 MCP는 연결과 초기화를 미리 마쳤습니다. 호출 수는 외부 명령 또는 MCP 도구 호출 기준입니다. 병렬 호출, 별도 C# 스크립트, 모델의 추론 시간과 토큰 사용량은 측정하지 않았습니다. 이 수치로 MCP 프로토콜 자체의 속도나 프로젝트 전체 작업 시간을 비교할 수는 없습니다.

[플레이 검증 사례](verification.md#이동-입력-중복-재현) · [씬 변경 비교](cli.md#씬-변경-비교) · [검사 코드](../tests/compare/reads.py)

---

## 이전 버전 비교 · UnityPilot 1.2.0

> 이 프로젝트는 UnityPilot과 PlayModeKit을 거쳐 RAVE로 이름을 바꿨습니다. 이 문서는 당시 버전의 측정값을 그대로 보존합니다. [현재 버전 검증](verification.md)

[README](../README.md) · [English](comparison.en.md) · [전체 측정값](results/comparison.json) · [재현 방법](../tests/compare/README.md)

2026년 12월 14일 기준입니다. Unity가 지원 종료 대상으로 지정한 것은 `com.unity.ai.assistant` 패키지의 내장 MCP 서버입니다. 공식 비교 대상은 현재 Unity가 권장하는 [Unity CLI의 `unity mcp`와 Pipeline](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli)입니다. 셸에서 직접 쓸 수 있는 `unity command`도 따로 측정했습니다.

## 사용 방식에 따른 선택

| 기준 | UnityPilot 1.2.0 | [공식 Unity CLI 1.3.0](https://docs.unity.com/en-us/unity-cli/release-notes/2026/december) + Pipeline 1.1.0 | [isuzu UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md) |
|---|---|---|---|
| 가장 잘 맞는 작업 | Codex로 편집 후 게임 동작을 반복 검증 | 에디터·모듈 관리, 프로젝트 생성, 빌드와 CI | 여러 에이전트의 공용 에디터 도구, C# 확장 |
| 연결 방식 | Rust CLI와 에디터의 로컬 브리지. 기존 HTTP MCP 엔드포인트도 유지 | `unity command` 또는 `unity mcp`를 통한 표준 입출력 연결 | 에디터가 직접 제공하는 HTTP MCP와 네이티브 CLI |
| 설치와 대상 관리 | Windows 키보드 메뉴에서 프로젝트별 등록, 전환, 복원과 제거 확인 | [CLI로 Pipeline 설치와 실행 중인 에디터 확인](https://docs.unity.com/en-us/unity-cli/unity-pipeline/unity-pipeline-package) | Git·VPM 설치, CLI로 여러 클라이언트 등록 |
| 플레이 검사 | `run`·`watch`로 조건과 기한을 판정하고 실패 증거 수집. 개발 빌드에는 `player` 사용 | [테스트 실행, 컴파일과 작업 완료 대기](https://docs.unity.com/en-us/unity-cli/reference/editor-project-commands), Pipeline 명령과 스크립트 조합 | [`play_mode_step`으로 프레임별 값 변화 확인](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/docs/en/tools.md), 입력 재생과 콘솔 조회 |
| 지원 범위 | Windows x64 배포. 패키지 최저 선언은 2022.3, 실제 통합 검사는 6000.6.10f1 | [Windows·macOS·Linux](https://docs.unity.com/en-us/unity-cli/use-unity-cli). Pipeline으로 에디터를 제어하려면 Unity 6 이상 | Windows·macOS·Linux용 CLI, Unity 2022.3 이상 |

UnityPilot은 isuzu의 에디터 코드를 기반으로 합니다. 에디터 안의 HTTP 서버, 도구 호출, 작업 처리와 C# 확장은 [공유하는 기능](../NOTICE.md)입니다. 세 도구 모두 셸 명령을 지원합니다.

### UnityPilot을 선택할 이유

- **같은 버그를 다시 검사할 때** [이동 예제](../examples/probe.json)는 시작 위치를 기록하고 `advance`를 보낸 뒤 `moved` 이벤트, 최소 이동 거리 2, 호출 횟수 1을 차례로 확인합니다. 한 번의 `run`으로 실행하고 실패한 단계와 이유를 받습니다. 다른 두 도구에서도 테스트 코드나 여러 명령을 조합해 같은 조건을 검사할 수 있습니다.
- **이미 플레이 중일 때** `watch`는 현재 세션에 붙습니다. `--stream`으로 로그를 받아 보면서 상태와 조건을 검사하고 세션을 유지합니다. 수동 디버깅 중 게임을 다시 시작할 필요가 없습니다.
- **Codex가 큰 씬을 반복해서 읽을 때** `query --since`로 이전 스냅샷과의 변경분을 요청할 수 있습니다. 에디터를 닫은 상태에서도 `graph refs`로 파일에 기록된 GUID를 추적합니다. [변경 비교의 범위](cli.md#씬-변경-비교)와 [오프라인 분석의 한계](cli.md#오프라인-분석)를 확인하세요.

### 다른 도구를 유지할 이유

- 여러 운영체제에서 에디터 설치와 빌드 환경까지 통일하려면 공식 Unity CLI가 더 넓게 대응합니다. 초기화된 공식 MCP는 이 측정에서 UnityPilot CLI를 매번 새로 실행하는 것보다 빨랐습니다.
- isuzu MCP로 씬을 편집하고 프레임 단위로 상태를 읽는 팀이라면 연결을 유지한 상태에서의 속도 차이는 작습니다. VPM 배포와 여러 클라이언트 등록도 isuzu의 장점입니다.
- UnityPilot의 개인 설치는 프로젝트에 로컬 절대 경로를 남깁니다. 공유 저장소에서는 [Git 설치](setup.md#팀-프로젝트와-포터블-설치)를 검토하세요. 게임별 동작을 호출하려면 관찰 대상과 [입력 연결](runtime.md#게임-동작-연결)이 필요합니다. `send`가 OS 키보드 입력을 재현하지는 않습니다.

## Windows x64 실측

한 대의 PC에서 동일한 Unity 6000.6.10f1 테스트 에디터를 사용했습니다. 같은 테스트 프로젝트 안에 세 패키지를 설치하고, Edit Mode에서 재생과 컴파일이 모두 중지된 상태인지 매번 확인했습니다.

각 칸은 **중앙값 / P95**이며 단위는 밀리초입니다. P95는 180개 표본을 작은 순서로 정렬했을 때 171번째 값입니다.

| 측정 | UnityPilot | isuzu | 공식 Unity |
|---|---:|---:|---:|
| `--version`으로 시작 후 종료 | 9.122 / 11.944 | 18.601 / 22.614 | 59.864 / 69.559 |
| CLI를 실행해 상태 조회 후 종료 | 14.238 / 16.224 | 23.594 / 27.118 | 572.349 / 618.361 |
| 초기화된 MCP 클라이언트에서 상태 조회 | 0.609 / 2.026 | 0.605 / 1.696 | 3.333 / 5.637 |
| CLI 실행 파일 하나의 크기 | 891,392 B | 6,977,536 B | 50,673,072 B |

**단발 CLI**에서 UnityPilot의 상태 조회 시간은 isuzu보다 9.36 ms(39.7%), 공식 CLI보다 558.11 ms(97.5%) 짧았습니다. 공식 `editor status`는 프로젝트 경로, 하트비트, 도메인 리로드 등 더 많은 정보를 돌려줍니다. 이 차이에는 프로세스 시작·종료, 연결, 명령 처리와 출력 비용이 함께 들어 있습니다.

**MCP 연결 유지** 시에는 isuzu가 UnityPilot보다 중앙값 기준 0.004 ms, P95 기준 0.330 ms 짧았습니다. 첫 두 회차에는 UnityPilot의 중앙값이 낮았고 마지막 회차에는 isuzu가 낮았습니다. 이 정도 차이로 두 브리지의 성능 순위를 단정하기 어렵습니다. 공식 MCP와 UnityPilot의 중앙값 차이는 2.72 ms였습니다. 표준 입출력과 HTTP의 전송 경로도 다릅니다.

**실행 파일 크기**는 UnityPilot이 isuzu보다 87.2%, 공식 CLI보다 98.2% 작습니다. UnityPilot의 관리 프로그램, 에디터 패키지, Full의 Roslyn과 다른 도구의 추가 패키지는 제외했습니다. 이 값으로 전체 설치 용량이나 메모리 사용량을 추정할 수 없습니다.

## 측정 조건과 한계

1. Windows x64, Python 3.11.9, Unity 6000.6.10f1 배치 모드와 D3D11을 사용했습니다. UnityPilot은 Standard입니다. isuzu는 배치 모드에서 자동 시작하지 않으므로 [테스트 코드](../tests/compare/CompareEditor.cs)가 전용 프로젝트 안에서 해당 리스너를 시작했습니다. 세 패키지의 소스는 수정하지 않았습니다.
2. 셸 비교에는 `unitypilot status`, `isuzu-unity-cli call play_mode_status`, `unity command editor status --json`을 사용했습니다. Python에서 실행 파일을 직접 시작해 표준 출력을 받고 프로세스가 종료될 때까지 측정했습니다. 별도 PowerShell 시작이나 Codex 요청 시간은 제외했습니다.
3. MCP 비교는 클라이언트 초기화 이후의 `tools/call` 왕복을 측정했습니다. UnityPilot과 isuzu는 로컬 HTTP의 `play_mode_status`, 공식 도구는 `unity mcp`의 표준 입출력으로 `editor_status`를 호출합니다. 세션 생성과 도구 검색은 제외했습니다.
4. 각 회차와 항목마다 세 도구의 가능한 여섯 순서를 순환했습니다. 도구별로 6회 예열한 뒤 60회씩 기록했습니다. 총 3회차의 180개 표본을 합산해 중앙값과 P95를 계산했습니다. 단축률은 `(비교 대상 시간 − UnityPilot 시간) / 비교 대상 시간`입니다.
5. 이 결과는 한 PC에서 같은 상태를 반복 조회한 기록입니다. 씬 변경, 대규모 프로젝트, 테스트 전체 실행, 빌드, FPS, 모델 토큰 비용과 에이전트 성공률은 비교하지 않았습니다. [UnityPilot 자체 통합 검사](verification.md)는 별도 실행으로 측정 환경이 다릅니다.
