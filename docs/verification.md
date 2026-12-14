# 검증 기록과 재현 방법

Windows x64, Unity 6000.6.10f1, Rust 1.100.1 MSVC, CPU/GPU 카운터를 제공하는 D3D11 에디터를 사용했습니다. 사용자 게임과 분리된 작은 씬에 카메라, 큐브, 입력을 받는 컴포넌트와 uGUI 버튼을 넣었습니다.

| 검사 | 결과 |
|---|---|
| Rust 단위 테스트 | 인자 변환, 잘못된 프로젝트 선택 방지, 그래프 캐시 갱신 3개 통과 |
| Rust 정적 검사 | rustfmt 및 Clippy 경고를 오류로 설정한 검사 통과 |
| [기본판 통합 검사](results/standard.json) | 31개 통과. Windows Development Build와 일반 빌드 포함 |
| [Full 통합 검사](results/full.json) | 27개 통과. 기본판과 공통 항목 포함. Roslyn으로 실제 C# 실행 확인 |
| Codex 스킬 | frontmatter 검사 및 독립 설치 경로 확인 |
| 시간 제한 | 진행 중이던 자체 플레이를 정리한 뒤 코드 4로 종료 |
| 다중 프로젝트 | 2개 에디터에서 프로젝트를 생략한 외부 호출 거부, 경로 지정 후 정상 동작 |

오류를 넣은 테스트에서는 예상한 실패 코드와 로그, PNG, 일시정지, 정리 상태를 검사했습니다. [테스트 장면 캡처](results/failure.png)는 워커 스레드에서 의도적으로 오류를 발생시킨 직후의 게임 카메라입니다. 로그가 실제 오류의 증거이며 화면 자체에는 예외 메시지를 그리지 않습니다.

## [성능 측정](results/profile.json)

| 측정 | 중앙값 | P95 |
|---|---:|---:|
| 기존 isuzu-unity-cli 4.4.2 버전 조회 | 13.331ms | 15.103ms |
| UnityPilot 버전 조회 | 6.247ms | 7.124ms |
| UnityPilot 기본판 실행부터 Play Mode 상태 조회 후 종료 | 9.601ms | 10.581ms |

버전 조회는 워밍업 3회 이후 30회씩 교차 실행했습니다. Unity에 접근하지 않는 프로세스 비용입니다. 상태 조회는 통합 검사 중 따로 30회 측정했습니다. 빌드, 컴파일, 씬 로딩을 포함하는 전체 워크플로 개선율로 해석할 수 없습니다.

UnityPilot 초기 개발 빌드의 100개 Cube 생성과 100개 Rigidbody 추가 작업은 약 9.10초였습니다. 전체 어셈블리 열거를 Unity TypeCache와 도메인별 타입 캐시로 바꾼 뒤 같은 개발 빌드 조건에서 0.157초였습니다. 최종 기본판 통합 검사에서는 0.134초였고, 마지막 오브젝트의 질량이 2인지 검증했습니다. 각각 단일 실행입니다. 기존 UnityMCP에 동일한 배치 명령은 없어 원본 대비 배수로 비교하지 않았습니다.

실시간 감시를 끄거나 일정한 스칼라 두 개를 LateUpdate마다 읽는 조건을 번갈아 각 4회, 회당 120프레임 측정했습니다. 구간 중앙값 4개의 중앙값은 메인 스레드 0.2995ms와 0.3065ms, 프레임당 GC 할당 7957바이트와 8025바이트입니다. 작은 테스트 씬의 관찰치이며 이벤트 폭주, 많은 변수 변화, 모바일, IL2CPP, XR 및 사용자 게임 성능은 확인하지 않았습니다. Timeline과 Recorder 등 선택 기능의 전체 조합도 검증 대상에 포함하지 않았습니다.

## 소스에서 재현

Python 3.11+, MSVC C++ 빌드 도구, Rust stable MSVC와 rustfmt, clippy가 필요합니다. 실행 파일을 사용하는 사람은 Rust를 설치할 필요가 없습니다.

```powershell
# 소스 루트
.\build.ps1
# Rust가 없으면 .\build.ps1 -Bootstrap 으로 이 폴더 아래에 도구를 설치할 수 있습니다.
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
python tests/e2e.py --unity $editor --builds
python tests/e2e.py --unity $editor --full
```

`--unity`는 새 `.build/project` 또는 `.build/full-test` 폴더만 만듭니다. 기존 폴더가 있으면 덮어쓰지 않습니다. 해당 테스트 프로젝트를 직접 열어둔 경우 `--unity`를 생략해 재실행할 수 있습니다. 자동 실행은 배치 모드와 `-unityPilotServer`를 함께 사용합니다. 일반 배치 빌드에서는 서버가 시작되지 않습니다. 테스트 전용 fixture_setup은 테스트 씬을 다시 만드므로 테스트용 Assets를 실제 게임에 복사하지 마세요.

프로파일을 다시 측정하려면 기본판 테스트 프로젝트를 Unity로 연 뒤 테스트 씬을 활성화하고 Edit Mode에서 `python tests/measure.py`를 실행합니다. 결과는 `.build/project-artifacts` 아래에 생성됩니다. GUI 장치가 없는 에디터는 첫 Play 전환에서 그래픽 오류를 기록할 수 있어 D3D11을 사용했습니다. 개발용 플레이어의 `--headless` 검사는 별도로 통과했습니다.
