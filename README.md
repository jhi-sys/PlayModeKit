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
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="#rave-core와-rave-extended">에디션 비교</a> ·
  <a href="docs/comparison.md">성능 비교</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.9.0">v1.9.0</a> ·
  <a href="README.en.md">English</a>
</p>

## RAVE · Unity MCP · 직접 작성한 C# 비교

**X 좌표 64개 조회 13.68ms, 큐브 100개 배치 40.63ms.** RAVE는 열린 Unity 에디터에서 각 작업을 명령 한 번으로 처리합니다. 별도의 MCP 서버나 상주 프로세스, 스크립트 런타임을 설치할 필요가 없습니다.

<picture>
  <source media="(max-width: 660px)" srcset="docs/images/rave-metrics-mobile.svg">
  <img src="docs/images/rave-metrics.svg" width="100%" alt="RAVE / Unity MCP / isuzu MCP · 64 X (ms) 13.68 / 6661.98 / 47.53 · 100 cubes (ms) 40.63 / 50.10 / 341.80 · Play Mode (ms) 10.13 / 2.92 / 0.57 · Direct C# with Unity launch 6.31 s / 6.41 s">
</picture>

큐브 배치 시간은 공식 Unity MCP보다 **18.9%**, isuzu보다 **88.1%** 짧았습니다. 각 그래프는 막대가 짧을수록 빠릅니다. 좌표 조회에서 `//`는 60ms를 넘은 막대의 생략 표시입니다.

- **RAVE**는 씬을 반복해서 읽고 수정할 때 유리합니다. `batch`로 같은 속성을 묶어 읽고 `apply`로 편집한 내용은 한 번에 실행 취소할 수 있습니다. `verify --plan`으로 컴파일부터 테스트, 플레이 검증까지 이어서 확인합니다.
- **연결된 MCP**는 짧은 상태 조회에 유리했습니다. 재생 여부 한 건은 두 MCP가 모두 빨랐습니다. RAVE는 매번 CLI를 새로 실행하는 시간까지 포함합니다.
- **직접 작성한 C#**은 전용 스크립트가 준비돼 있을 때 효율적입니다. 에이전트가 작성한 코드 자체는 조회 **0.76ms**, 생성 **4.24ms**였습니다. RAVE와 MCP 없이 셸에서 Unity를 새로 실행해 결과를 받을 때는 각각 **6.31초**, **6.41초**였습니다.

Windows x64 · Unity 6000.6.10f1 · 씬 작업별 12회, 상태 조회 30회, 별도 C# 실행은 작업별 6회 중앙값입니다. 공식 Unity MCP는 `job_batch`로 위치 벡터를, RAVE와 isuzu는 X만 요청했습니다. 모델 추론과 코드 작성 시간은 제외했습니다. [측정 방법과 원본 데이터](docs/comparison.md)

**v1.9의 변화** · 대상 앞에 루트 오브젝트가 3,000개 있는 씬에서 공통 속성 64개 조회가 v1.8.0의 **76.99ms에서 16.05ms**로 줄었습니다. [24회 비교 결과](docs/verification.md) · [속성 조건으로 찾기](docs/cli.md#속성-조건으로-찾기)

```powershell
# 예시 프로젝트에서 부모까지 활성화돼 있고 체력이 0 이하인 적만 조회
& "$env:LOCALAPPDATA\Programs\RAVE\rave.exe" query --component Enemy --where "health <= 0" --active true
```

## 빠른 시작

별도 런타임이나 MCP 서버 설정이 필요 없습니다. Windows x64에서 개인 Unity 프로젝트 폴더를 열고 **Codex CLI에 아래 요청을 붙여 넣으세요.** 처음에는 `$rave` 스킬이 없어도 됩니다.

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

**처음에는 Core를 추천합니다.** 두 에디션은 같은 Rust CLI를 사용합니다. Unity 에디터에서 C# 코드를 즉석에서 컴파일하고 실행해야 할 때만 Extended를 선택하세요.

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
| v1.9.0 ZIP 다운로드 | [Core ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/RAVE-Core-win-x64.zip) | [Extended ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/RAVE-Extended-win-x64.zip) |

[SHA-256 확인](https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/SHA256SUMS) · [기존 설치 업데이트](docs/setup.md#기존-프로젝트-업데이트)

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
