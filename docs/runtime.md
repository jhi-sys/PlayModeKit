# 실시간 검증 계획

계획 파일은 UTF-8 JSON 객체입니다. 다음 예시는 체력과 높이를 읽고 체력이 음수가 되는지 확인합니다. 플레이어 이름과 필드 경로를 실제 게임에 맞추세요.

```json
{
  "seconds": 5,
  "warmupFrames": 2,
  "watch": {
    "hp": "/Player:PlayerController:health",
    "y": "/Player:Transform:position.y"
  },
  "always": [{"expect":"hp","op":">=","value":0}],
  "steps": [
    {"record":"y","as":"start"},
    {"send":"Jump"},
    {"expect":"y","op":">","value":{"from":"start","add":0.5},"within":1},
    {"event":"Landed","within":3}
  ],
  "failOn":"error",
  "history":512,
  "pauseOnFail":true
}
```

## 시간과 관찰 범위

- `seconds`는 첫 측정 프레임부터 실제 시계로 잰 기간입니다. 기본 5초이며 모든 단계가 끝나도 해당 시간까지 감시합니다. `warmupFrames`는 측정 시작 전 제외할 프레임 수로 최대 600입니다. 시작 로그는 이 기간에도 수집합니다. CLI 시간 제한에는 로딩 시간과 워밍업도 포함됩니다.
- 장시간 추세를 볼 때는 `"sampleHz": 30`처럼 관찰 빈도를 제한하면 매 프레임 검사하는 비용을 줄일 수 있습니다. [3분 관찰과 프레임 할당량 측정](verification.md)
- `sampleHz`가 0이거나 없으면 LateUpdate마다 검사합니다. 양수는 샘플링 빈도의 상한입니다. `always`는 매 샘플에서 확인합니다. `steps`는 프레임당 최대 한 단계씩 완료됩니다. `event`와 `wait`는 샘플 사이에도 진행됩니다. `event`의 기한은 표식이 찍힌 시각으로 판정합니다. `expect`와 `record`는 기한 안에 샘플이 있어야 하므로 짧은 기한에는 `sampleHz`를 0으로 두세요. 프레임 내부에서 바뀌었다가 되돌아간 값은 보이지 않을 수 있습니다. 꼭 봐야 하는 전환은 이벤트로 명시하세요.
- 최대 32개 `watch` 항목을 지원합니다. 로드된 일반 씬의 절대 경로, 컴포넌트의 짧은 이름 또는 전체 타입 이름, 필드나 공개 속성 경로를 콜론으로 연결합니다. 동일 이름 대상은 구분할 수 있도록 이름을 바꾸거나 다른 고유 경로를 사용합니다. 비활성 오브젝트도 찾습니다. 중복 경로, 여러 동일 컴포넌트, DontDestroyOnLoad 전용 씬, 컬렉션 인덱스는 지원하지 않습니다.
- 스칼라 값으로 끝나는 경로를 지정하세요. 예를 들면 `/Canvas/Panel:GameObject:activeInHierarchy`, `/Player:Transform:position.y`입니다. 읽는 행위 자체로 상태를 바꾸는 getter는 피하세요. 문자열은 원본으로 비교하고 이벤트와 최종 출력에는 최대 512 UTF-16 코드 단위를 담습니다. 잘린 원본 길이는 `valueLength`와 `valueLengths`에서 확인하세요. 정수끼리의 비교와 정수 `add`는 64비트 정밀도를 보존합니다. 문자열과 숫자, 안전 정수 범위를 벗어난 정수와 실수의 혼합 비교는 실패합니다. IL2CPP와 코드 스트리핑 환경에서는 Reflection으로만 접근하는 게임 필드 보존 설정이 필요할 수 있습니다.
- `always`에서 아직 생성되지 않은 대상을 참조하면 실패합니다. 생성 대기가 필요하면 `steps`의 `expect`를 먼저 사용하세요. 끝날 때 읽을 수 없는 관찰값이 남아 있으면 실패합니다.
- `op`는 `==`, `!=`, `>`, `>=`, `<`, `<=`입니다. 기본은 동일 비교입니다. 부동소수점은 임곗값 비교를 권장합니다. `within`은 직전 단계가 성공한 시점부터의 초 단위 제한입니다.
- `wait`는 대기할 초, `record`는 현재 값 저장, `expect`는 비교입니다. `event`는 기록 순서대로 표식을 찾습니다. `send`나 `click`이 있으면 해당 동작을 호출하기 직전부터 검사하므로 이전 동작의 표식은 제외하고 동기 콜백은 포함합니다. 같은 이름의 표식 두 개도 각각 한 번씩 소비합니다. 검색 중 지나간 다른 표식은 다시 쓰지 않습니다. 필요한 이력이 덮어써지면 실패합니다. `click`은 에디터 uGUI에서만 동작합니다. 버튼이 다른 UI에 가려져 있으면 실패합니다.
- `minFps`와 `maxP95Ms`는 선택 사항입니다. 평균 FPS와 최악 지연은 전체 측정 구간, P95와 P99는 최근 최대 8192개 프레임 간격 기준입니다. CPU 또는 GPU 개별 시간은 에디터에서 별도로 `call render_profile_frame`으로 확인하세요. 헤드리스 결과를 실제 그래픽 성능으로 해석하지 마세요.

## 게임 동작 연결

`send`는 게임에 등록한 C# 동작을 호출합니다. 실제 키보드나 게임패드 드라이버를 검증하지 않습니다. 아래 코드를 기존 컴포넌트의 수명 주기에 맞춰 합치고 게임의 실제 점프 기능과 착지 이벤트로 연결합니다. 자체 asmdef를 사용한다면 관찰기와 같은 조건으로 제한한 별도 어댑터 어셈블리에서 `UnityPilot.Runtime`과 게임 어셈블리를 참조하세요.

```csharp
#if UNITY_EDITOR || DEVELOPMENT_BUILD
void OnEnable() => UnityPilot.Observer.Input += OnPilotInput;
void OnDisable() => UnityPilot.Observer.Input -= OnPilotInput;
void OnPilotInput(string action)
{
    if (action == "Jump") Jump();
}
void OnLandedForTest() => UnityPilot.Observer.Mark("Landed");
#endif
```

`Mark`는 메인 스레드에서 호출합니다. UI 검증에는 게임 입력 어댑터 없이 `{"click":"/Canvas/Go"}`를 쓸 수 있습니다. 실제 게임 로직 검증에서는 클릭 성공 외에 씬 상태, 변수, 버튼 결과를 확인하는 후속 조건을 넣으세요.

## 실패와 증거

`coverage`가 `scenario`이면 계획에 `expect`, `event` 또는 `always` 조건이 있습니다. `observation`은 동작에 대한 명시적 단언이 없다는 뜻입니다. 성공 여부는 `passed`로 확인하세요. 단계 자체가 실패하면 `failedStep`은 0부터 시작하는 번호입니다. `reason`, `steps`, `nextStep`, `journal`을 함께 확인하세요. `--out report.json`을 명령 앞에 두면 도메인 리로드 후에도 최종 결과를 읽을 수 있습니다.

`failOn`은 기본 `error`로 오류, 예외, Assert를 실패로 처리합니다. `warning`은 경고도 포함하고 `none`은 로그를 기록만 합니다. 작업 스레드의 로그는 프레임을 추측하지 않고 `frame: -1`과 실제 경과 시간을 기록합니다. 로그 시각은 기록 시작 기준이고 단계의 시각은 워밍업 이후 기준입니다.

### 이벤트 파일과 최종 결과

`run`, `watch`, `player`, `verify --plan`에서 `--stream-out events.ndjson`을 지정하면 실행 중 이벤트는 파일에 기록하고 표준 출력에는 최종 JSON만 보냅니다. `--stream`과 동시에 사용할 수 없습니다. 기존 파일을 덮어쓰지 않으므로 매번 새 파일명을 사용하세요. `--out`과 캡처 파일은 별도 경로로 지정합니다.

```powershell
$events = "trace-$([guid]::NewGuid()).ndjson"
& $u --out result.json verify --plan movement.json --strict-evidence --stream-out $events
```

`evidence.streamFile`은 이벤트 경로입니다. 전송이 완전하면 중복된 `journal.events`는 최종 보고서에서 생략하고 실패 시 최근 이벤트 최대 8개를 `journal.recentEvents`에 담습니다. 기록이 중단될 수 있으므로 파일 존재만으로 통과를 판단하지 마세요. 표준 출력에 실시간 이벤트도 필요할 때는 `--stream`을 사용하세요.

`--strict-evidence`를 붙이면 스트림을 활성화하고 유실도 실패로 처리합니다. 기본 `--stream`에서는 필수 표식과 로그 큐를 계속 검사하되, 독립적인 상태 검사가 통과하면 스트림 유실을 별도 보고합니다. 최종 CLI 응답의 `evidence.streamLost`는 전송 누락 합계이고 `streamComplete`는 스트림 완전성입니다. 스트리밍하지 않은 경우 두 값은 `null`입니다. `historyOverwritten`은 이미 전송한 기록도 포함할 수 있습니다. `droppedLogs`는 수집 전 큐에서 누락된 로그 수입니다. 스트림 완전성은 모든 프레임에서 상태를 관측했다는 의미까지 보장하지 않습니다.

기록 버퍼는 기본 512개, 설정 가능 범위 24~4096개입니다. 이전 이벤트가 덮어써지면 `overwritten`, 클라이언트가 놓친 구간은 `lost`로 표시합니다. 로그 큐 1024개를 초과해 유실되면 검증은 실패합니다. 원문 메시지는 1024자, 스택은 2048자까지 수집합니다. 요약 그룹은 최대 160개이고 집계에서 빠진 건수는 `ungrouped`입니다. 기본 플레이어에서 스트리밍 파일은 약 64 MiB로 제한합니다. 긴 검사에는 샘플링 빈도를 낮추세요.

`pauseOnFail`은 에디터에서 실패를 감지한 시점에 일시정지합니다. `--keep`으로 상태를 유지하거나 `--capture-on-fail Temp/fail.png`로 게임 카메라를 캡처합니다. 캡처는 실패 판정 후 수행하므로 정확히 같은 렌더링 프레임을 보장하지 않습니다. 카메라 캡처에 Screen Space Overlay UI가 빠질 수 있습니다. 해당 UI는 보이는 에디터의 `capture --view game_view_window`나 UI 상태로 확인하세요.

일반 플레이어에는 관찰기 어셈블리를 넣지 않습니다. 개발 빌드에서도 CLI가 계획과 보고서 경로를 넘겼을 때만 동작하며, 플레이어에 별도 네트워크 서버를 열지 않습니다. `--stream`은 로컬 파일을 통해 이벤트를 전달합니다. CLI 종료 후에도 플레이어 로그 및 결과가 OS 임시 폴더에 남습니다. 세션이 시작되기 전 네이티브 크래시나 종료 뒤 로그는 Player.log를 함께 확인하세요.
