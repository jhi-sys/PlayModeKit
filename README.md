<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Unity 에디터를 위한 Codex CLI 도구">
</h1>

<p align="center">
  <strong>Smaller commands. Less context. Verified&nbsp;results.</strong><br>
  AI 에이전트가 Unity 씬을 편집하고 플레이를 검증하는 Rust CLI입니다.
</p>
<p align="center">
  <a href="#빠른-시작"><strong>빠른 시작</strong></a> ·
  <a href="docs/agent-setup.md">에이전트 설치 가이드</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.7.1/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="#rave-core와-rave-extended">에디션 비교</a> ·
  <a href="docs/comparison.md">성능 비교</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.7.1">v1.7.1</a> ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <picture>
    <source media="(max-width: 660px)" srcset="docs/images/rave-metrics-mobile.svg">
    <img src="docs/images/rave-metrics.svg" width="100%" alt="Rust CLI 974.5 KiB, 버전 확인 중앙값 9.10 ms, 변경분 응답 크기 97.2% 감소, 3분간 이벤트 20,924건 수신">
  </picture>
</p>

## 왜 RAVE인가요?

- **가벼운 실행** — 별도 런타임 설치나 MCP 서버 설정이 필요 없습니다. v1.7.0의 [974.5 KiB Rust CLI](docs/results/core-1.7.0.json)로 `rave --version`을 실행하는 데 9.10 ms가 걸렸습니다(Windows x64, 30회 중앙값).
- **변경분만 조회** — 큐브 100개 중 하나를 끄고 v1.6.3의 `query --since`로 변경분만 읽자 응답이 [15,262 B에서 422 B](docs/results/grid-1.6.3.json)로 줄었습니다. 에이전트는 [JSON과 종료 코드](docs/cli.md#출력과-운영)로 다음 동작을 결정합니다.
- **플레이 검증** — `watch`로 [3분간 상태 변화 20,924건](docs/results/stream-1.6.2.json)을 순번 누락 없이 받았습니다(v1.6.2). `--strict-evidence`를 켜면 누락도 실패로 판정합니다. [Windows 개발 빌드](docs/results/core-1.7.0.json)에서도 이동을 검증하고 오류를 잡았습니다.
- **한 번에 실행 취소** — `apply --dry-run`으로 계획을 미리 확인하세요. `expect`로 지정한 값이 바뀌면 첫 변경 전에 멈춥니다. 적용 도중 실패하면 [해당 계획의 편집만 되돌립니다](docs/verification.md).

## RAVE와 Unity MCP 비교

| 도구 | 큐브 100개 생성 | 좌표 64개 조회 |
|---|---:|---:|
| **RAVE** | **40.13 ms** | **17.66 ms** |
| Unity MCP | 45.79 ms | 7.02 s |
| isuzu MCP | 305.85 ms | 44.26 ms |

RAVE는 `repeat`와 `grid`로 10×10 격자를 지정해 JSON 인자 **137 B**로 큐브 100개를 배치했습니다. 공식 Unity MCP는 960 B, isuzu MCP는 6,790 B였습니다. 이 격자에서 RAVE의 생성 시간은 각각 **12.4%**, **86.9%** 짧았습니다.

좌표 64개 조회는 isuzu보다 **60.1%** 짧게 걸렸습니다. 단일 상태 조회는 연결된 두 MCP가 더 빨랐습니다. 좌표 조회에서 공식 MCP는 위치 벡터를, 나머지는 X값만 반환했습니다.

Windows x64 · Unity 6000.6.10f1 · RAVE v1.6.3 · 생성 24회, 조회 12회 중앙값 · [측정 조건과 원본 데이터](docs/comparison.md) · [이전 버전 대비 생성 시간 40.6% 단축](docs/verification.md)

## 빠른 시작

Windows x64에서 개인 Unity 프로젝트 폴더를 열고 **Codex CLI에 아래 요청을 붙여 넣으세요.** 처음에는 `$rave` 스킬이 없어도 됩니다.

```text
https://github.com/jhi-sys/RAVE
docs/agent-setup.md를 읽고
이 프로젝트에 RAVE Core를
명령줄로 설치해 줘. Codex 스킬 등록과
Unity 에디터 연결도 각각 확인해 줘.
```

[에이전트용 명령줄 가이드](docs/agent-setup.md)에는 Core ZIP 다운로드부터 SHA-256 확인, 설치, 연결 검사까지 필요한 PowerShell 명령이 있습니다.

1. **사용자 계정에 한 번** — ZIP을 푼 폴더에서 `.\rave.exe install --global --codex`로 CLI와 스킬을 설치합니다. 다른 에이전트는 `--codex`를 생략하세요.
2. **프로젝트마다 한 번** — `projects --discover`로 먼저 확인합니다. 브리지가 없다면 프로젝트를 저장하고 닫은 뒤 개인용은 `install --edition core`, [팀용](docs/setup.md#팀-프로젝트와-포터블-설치)은 `install --team`을 사용합니다.
3. **연결 확인** — Unity에서 컴파일이 끝나면 `health --check`로 프로젝트 경로가 맞는지, `result.verified`가 `true`인지 확인합니다.

키보드 메뉴를 선호하면 [Windows 설치 도우미](docs/setup.md#빠른-시작)를 사용하세요. 설치 후에는 게임을 재생하고 새 Codex 세션에서 이렇게 요청해 보세요.

> `$rave 10초간 로그를 관찰해 줘. 새 예외가 뜨면 스택을 보여 주고 게임은 계속 실행해 둬.`

## RAVE Core와 RAVE Extended

**처음에는 Core를 추천합니다.** v1.7.0부터 Standard는 Core로, Full은 Extended로 이름이 바뀌었습니다. 두 에디션은 같은 Rust CLI를 사용합니다. Unity 에디터에서 C# 코드를 즉석에서 컴파일하고 실행해야 할 때만 Extended를 선택하세요.

| 기능 | Core | Extended |
|---|:---:|:---:|
| Rust CLI · Codex 스킬 | ✅ | ✅ |
| 씬 편집 · 컴포넌트 수정 | ✅ | ✅ |
| 일괄 편집 · 실행 취소 | ✅ | ✅ |
| 에셋 의존성 분석 | ✅ | ✅ |
| 실시간 로그 · 이벤트 관찰 | ✅ | ✅ |
| Play Mode 검증 · 테스트 · 빌드 | ✅ | ✅ |
| 프로젝트에 컴파일된 커스텀 도구 | ✅ | ✅ |
| 팀 프로젝트 Git 설치 (`--team`) | ✅ | — |
| C# 즉시 실행 (`execute_code`) | — | ✅ |
| C# 파일을 실행하는 `script` 도구 | — | ✅ |
| Roslyn 컴파일러 포함 | — | ✅ |
| v1.7.1 ZIP 다운로드 | [1.40 MiB](https://github.com/jhi-sys/RAVE/releases/download/v1.7.1/RAVE-Core-win-x64.zip) | [4.90 MiB](https://github.com/jhi-sys/RAVE/releases/download/v1.7.1/RAVE-Extended-win-x64.zip) |

[SHA-256 확인](https://github.com/jhi-sys/RAVE/releases/download/v1.7.1/SHA256SUMS) · [기존 설치 업데이트](docs/setup.md#기존-프로젝트-업데이트)

> **Extended는 Unity 에디터 권한으로 C#을 실행합니다.** 신뢰할 수 있는 프로젝트에서 검토한 코드만 실행하세요. [보안 안내](SECURITY.md)

<details>
<summary><strong>작업별 선택 예시와 AI 에이전트 설치 기준</strong></summary>

- **Core** — Codex로 게임 스크립트를 작성하고 Unity에서 컴파일한 뒤, 씬을 편집하거나 플레이 중 예외를 추적할 수 있습니다. C# 파일을 작성하는 데 Extended는 필요 없습니다.
- **Extended** — 기존 명령으로 처리하기 어려운 일회성 데이터 변환이나 프로젝트 전용 검사를 위해 Unity Editor API를 C# 코드로 바로 호출할 때 사용합니다.
- **AI 에이전트** — 새 개인 프로젝트는 Core로 시작하고 [팀 프로젝트](docs/setup.md#팀-프로젝트와-포터블-설치)는 `install --team`을 사용하세요. [업데이트](docs/setup.md#기존-프로젝트-업데이트)할 때는 해당 프로젝트의 에디션을 유지합니다. Extended로 전환하기 전에 필요한 이유를 설명하고 사용자에게 확인하세요.

</details>

[설치·업데이트·제거](docs/setup.md) · [Unity 공식 MCP·isuzu UnityMCP 비교](docs/comparison.md) · [실시간 검증](docs/runtime.md) · [CLI](docs/cli.md) · [AGENTS.md 예시](docs/setup.md#프로젝트별-agentsmd-예시) · [기여하기](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP 기반 브리지와 출처](NOTICE.md) · [보안](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
