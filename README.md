<div align="center">

# PlayModeKit

**Codex CLI로 Unity 씬을 편집하고, 플레이 중에 게임이 의도대로 동작하는지 확인하세요.**

[![Release v1.5.0](https://img.shields.io/badge/release-v1.5.0-2563eb)](https://github.com/jhi-sys/PlayModeKit/releases/tag/v1.5.0)
![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4)
[![Tested on Unity 6000.6.10f1](https://img.shields.io/badge/tested_on-Unity_6000.6.10f1-333333)](docs/verification.md)
[![License MIT](https://img.shields.io/badge/license-MIT-16805e)](LICENSE)

**[Windows 설치 파일 다운로드](https://github.com/jhi-sys/PlayModeKit/releases/download/v1.5.0/PlayModeKit-Setup.exe)** · [빠른 시작](#빠른-시작) · [세 도구 비교](#어떤-도구를-선택할까) · [English](README.en.md)

</div>

> `$playmodekit` 지금 플레이 중인 게임을 10초 동안 지켜봐 줘. 새 예외가 생기면 스택과 함께 알려 주고, 끝나도 플레이는 계속 유지해 줘.

이미 시작한 플레이에는 `watch`로 연결합니다. 자동 테스트는 `run`으로 시작해 조건을 검사하고, 실패하면 로그와 화면을 남길 수 있습니다. 같은 검사를 JSON 파일로 저장하면 다음 수정 후에도 그대로 실행할 수 있습니다.

## v1.5.0에서 달라진 점

- **동작을 더 정확히 검증합니다.** 같은 프레임에 도착한 이벤트는 실제 발생 시각으로 판정합니다. 긴 문자열과 큰 정수를 원본으로 비교합니다.
- **전체 기록이 필요한 실행에 `--strict-evidence`를 붙이세요.** 이벤트가 누락되면 실패를 반환합니다. 기본 `--stream`에서는 동작의 성공과 기록 누락을 따로 보고합니다.
- **동시에 편집할 때는 `apply`의 [기대값 조건](docs/cli.md)을 사용하세요.** 확인한 값이 달라졌다면 씬을 변경하기 전에 멈춥니다.

[격리된 테스트](docs/verification.md)에서 매 프레임 32개 값이 바뀔 때 GC 할당 중앙값은 **74,389 → 8,597 B/프레임**, 캐시가 있는 에셋 5,000개 역참조 조회는 **339 → 43ms**였습니다. v1.4.0과 비교한 결과이며 실제 프로젝트에 따라 달라집니다.

## 빠른 시작

**Windows x64**에서 [PlayModeKit-Setup.exe](https://github.com/jhi-sys/PlayModeKit/releases/download/v1.5.0/PlayModeKit-Setup.exe) 하나로 시작할 수 있습니다. 별도 Rust, Python, Node.js 설치가 필요 없습니다. 설치 파일은 서명되지 않았습니다. 실행 전에 [SHA-256 확인 방법](docs/setup.md#요구-사항)을 참고하세요.

1. **PC에서 한 번** · Setup을 열고 **한국어 → 설치 시작**을 선택합니다. ↑↓로 이동하고 Enter로 선택하세요. Codex 스킬과 시작 메뉴 바로가기가 기본 선택됩니다.
2. **프로젝트마다** · 작업을 저장하고 Unity에서 대상 프로젝트를 닫습니다. 시작 메뉴의 **PlayModeKit**에서 `/`로 프로젝트를 찾거나 **프로젝트 추가**에 폴더를 끌어놓습니다. **브리지 설치**에서 개인용은 **개인 프로젝트**, 팀용은 **팀 프로젝트**를 고르고 **적용**합니다.
3. **연결 확인** · **Unity 열고 연결 확인**을 누릅니다. 컴파일이 끝나면 경로와 에디터 PID, 인증과 메인 스레드 응답을 확인하세요. Unity의 **Tools → PlayModeKit → Check connection**에서도 검사할 수 있습니다.
4. **첫 검증** · 프로젝트 폴더에서 새 Codex 세션을 열고 아래처럼 요청하세요.

```text
$playmodekit 현재 프로젝트 경로와 에디터 PID를 확인해 줘.
Edit Mode라면 컴파일 오류가 없는지 확인한 뒤 5초간 플레이해 봐.
이미 플레이 중이면 중지하지 말고 관찰만 해 줘. 새 예외가 생기면 로그와 화면을 남겨 줘.
```

![PlayModeKit에서 Full 1.0.0의 업데이트 가능 여부와 Standard 설치 상태를 확인하는 예시](docs/images/manager-ko.png)

**어떤 설치를 고를까요?** 편집, 테스트, 런타임 검증에는 **Standard**면 충분합니다. 개인용은 이 PC의 경로를 기록합니다. 팀용은 Git으로 버전을 고정해 다른 PC에서도 같은 패키지를 받습니다. **Full**은 신뢰하는 C# 코드를 에디터에서 직접 실행할 때 선택하세요.

**UnityPilot을 사용 중이라면** 새 Setup으로 사용자 설치 후 프로젝트를 선택하세요. **에디션 유지 업데이트**로 Full 1.0.0도 전환할 수 있습니다. 이전 CLI와 스킬은 보존됩니다. [기존 설치 이전과 복원](docs/setup.md#기존-프로젝트-업데이트) · [팀의 Git 설치](docs/setup.md#팀-프로젝트와-포터블-설치) · [제거](docs/setup.md#중지와-제거)

## 어떤 도구를 선택할까

| 주로 하는 일 | 추천 | 선택 기준 |
|---|---|---|
| Codex로 수정하고 같은 플레이 동작을 반복 검증 | **PlayModeKit** | 입력, 제한 시간, 게임 상태, 실패 증거를 한 계획으로 관리합니다. Windows x64용이며 프로젝트마다 브리지를 연결합니다. |
| 에디터·모듈 설치부터 CI 빌드까지 관리 | **[공식 Unity CLI와 MCP](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli)** | Unity가 제공하는 관리 명령과 Pipeline을 함께 씁니다. 에디터 제어에는 Unity 6 이상이 필요합니다. |
| 여러 MCP 클라이언트나 macOS·Linux에서 편집 | **[isuzu-shiranui/UnityMCP](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md)** | 에디터가 MCP를 직접 제공하고 네이티브 CLI도 있습니다. 기존 MCP 연결을 잘 쓰고 있다면 속도만으로 옮길 이점은 작습니다. |

### 같은 에디터에서 얼마나 걸렸나

아래는 이전 이름인 UnityPilot v1.2.0의 측정 기록입니다. v1.5.0의 성능 향상률로 해석할 수 없습니다. [v1.5.0 검증 결과](docs/verification.md)도 확인할 수 있습니다.

Windows x64, Unity 6000.6.10f1에서 **재생·컴파일 상태를 읽는 시간**을 측정했습니다. 시간은 각각 180회의 중앙값이고 크기는 CLI 실행 파일만 비교했습니다.

| 비교 항목 | UnityPilot 1.2.0 | isuzu 4.4.2 | 공식 Unity CLI 1.3.0 |
|---|---:|---:|---:|
| 매번 CLI 실행 | **14.24 ms** | 23.59 ms | 572.35 ms |
| MCP 연결 유지 | 0.609 ms | 0.605 ms | 3.333 ms |
| CLI 실행 파일 | **0.89 MB** | 6.98 MB | 50.67 MB |

Codex가 셸 명령을 한 번씩 실행할 때 UnityPilot의 조회 시간은 isuzu보다 **약 40% 짧았습니다**. MCP 연결을 유지하면 두 도구의 차이는 0.004 ms였습니다. 공식 도구는 더 많은 에디터 정보를 반환합니다. 빌드 시간, 모델 응답 시간, 토큰 비용은 이 측정에 포함되지 않습니다.

[측정 조건과 장단점](docs/comparison.md) · [전체 표본](docs/results/comparison.json) · [재현 방법](tests/compare/README.md)

## PlayModeKit으로 검증할 수 있는 것

| 질문 | 확인 방법 |
|---|---|
| 이동 명령 후 0.5초 안에 이벤트가 왔나? | [동작 검증 예제](examples/probe.json)에서 이벤트 순서, 시작점 대비 이동 거리와 호출 횟수를 검사합니다. |
| 버튼을 눌렀을 때 실제 상태가 바뀌었나? | [uGUI 예제](examples/click.json)는 클릭 후 1초 안에 `pressed` 값이 바뀌어야 통과합니다. |
| 씬을 대량 편집할 때 되돌릴 수 있나? | [큐브 100개 예제](examples/grid.json)를 미리 검사하고 한 Undo 그룹으로 적용합니다. |
| 에디터를 닫고도 프리팹의 사용처를 찾을 수 있나? | [에셋 그래프](docs/cli.md#오프라인-분석)로 파일에 기록된 GUID 참조를 찾습니다. |

런타임 예제는 테스트 씬의 오브젝트를 사용합니다. 프로젝트의 [관찰 대상과 입력](docs/runtime.md)에 맞게 바꾸세요. 관찰기는 일반 배포 빌드에서 제외됩니다.

## 문서와 다운로드

- **Codex** · [스킬](skills/playmodekit/SKILL.md) · [CLI와 자동화](docs/cli.md) · [프로젝트 전용 도구 추가](docs/extensions.md)
- **검증** · [런타임 계획](docs/runtime.md) · [기본판 67개와 Full 63개 통합 검사](docs/verification.md) · [소스 빌드](docs/verification.md#소스에서-재현)
- **포터블** · [Standard ZIP](https://github.com/jhi-sys/PlayModeKit/releases/download/v1.5.0/PlayModeKit-win-x64.zip) · [Full ZIP](https://github.com/jhi-sys/PlayModeKit/releases/download/v1.5.0/PlayModeKit-Full-win-x64.zip) · [릴리스](https://github.com/jhi-sys/PlayModeKit/releases/tag/v1.5.0)
- **참여** · [기여 안내](CONTRIBUTING.md) · [비공개 보안 제보](SECURITY.md)

<details>
<summary>선택 사항 · 프로젝트의 AGENTS.md에 사용 지침 추가</summary>

설치 프로그램은 `AGENTS.md`를 변경하지 않습니다. 기존 프로젝트 규칙과 맞는 항목만 직접 추가하세요.

```markdown
## Unity development

- Use the playmodekit skill for Unity Editor operations.
- Confirm the project path and inspect the current state before editing.
- Verify compilation and test the changed behavior in Play Mode.
- Preserve Play Mode sessions started by the user.
- Report failed assertions, new errors and anything left unverified.
```

</details>

---

PlayModeKit은 [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md)의 C# 에디터 브리지를 기반으로 Rust CLI와 런타임 관찰기를 개발한 독립 프로젝트입니다. [MIT](LICENSE) · [출처와 변경 사항](NOTICE.md) · [의존성 라이선스](THIRD_PARTY.md)

PlayModeKit is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
