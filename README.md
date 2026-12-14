<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Unity 에디터를 위한 Codex CLI 도구">
</h1>

<p align="center">
  <strong>Codex로 Unity 씬 편집과 플레이 검증</strong>
</p>
<p align="center">
  <a href="docs/agent-setup.md"><strong>에이전트용 CLI</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.3/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.3">v1.6.3</a> ·
  <a href="README.en.md">English</a>
</p>

## Unity MCP 대신 RAVE를 쓰는 이유

Codex에 **씬 편집부터 플레이 검증까지** 맡길 수 있습니다. 별도 MCP 서버 설정 없이 같은 작업을 반복할 수 있습니다. 변경분만 확인하고 편집 전체를 한 번에 취소할 수도 있습니다.

**v1.6.3에서 큐브 100개를 배치하는 시간이 40.6% 줄었습니다.** 같은 10×10 격자를 만드는 데 [이전 버전은 67.59 ms, 이번 버전은 40.13 ms](docs/verification.md)가 걸렸습니다.

| 도구 | 큐브 100개 생성 | 좌표 64개 조회 |
|---|---:|---:|
| **RAVE** | **40.13 ms** | **17.66 ms** |
| Unity MCP | 45.79 ms | 7.02 s |
| isuzu MCP | 305.85 ms | 44.26 ms |

이 격자에서 RAVE의 생성 시간은 공식 Unity MCP보다 **12.4%**, isuzu MCP보다 **86.9%** 짧았습니다. `repeat`와 `grid`로 배치 규칙을 지정해 JSON 인자도 **137 B**면 충분했습니다. 공식 MCP는 960 B, isuzu는 6,790 B였습니다.

좌표 64개 조회는 isuzu보다 **60.1%** 짧게 걸렸습니다. 단일 상태 조회는 이미 연결된 두 MCP가 더 빨랐습니다. 좌표 조회에서 공식 MCP는 위치 벡터를, 나머지는 X값만 반환했습니다.

Windows x64 · Unity 6000.6.10f1 · 생성 24회, 조회 12회 중앙값 · [측정 조건과 원본 데이터](docs/comparison.md)

### RAVE 자체 테스트에서 확인한 것

- **변경분만 다시 읽기** — 큐브 100개 중 하나를 끈 뒤 `query --since`로 변경분만 요청하자 응답 크기가 [15,262 B에서 422 B로](docs/results/grid-1.6.3.json) **97%** 줄었습니다.
- **내 편집 보호** — 미리보기 뒤 `expect`로 지정한 값이 달라지면 `apply`가 충돌을 감지해 [첫 변경 전에 중단](docs/verification.md#rave-편집과-실행-검증)합니다.
- **플레이 검증** — v1.6.2에서 `watch`로 [3분간 상태 변화 20,924건](docs/results/stream-1.6.2.json)을 순번 누락 없이 받았습니다. `--strict-evidence`를 켜면 누락도 실패로 판정합니다.
- **개발 빌드까지 검사** — Windows 개발 빌드에서 이동을 검증하고 테스트용 오류를 잡았습니다. [일반 빌드에는 관찰기 DLL이 포함되지 않았습니다.](docs/results/standard-1.6.3.json)

## 빠른 시작

Windows x64에서 개인 Unity 프로젝트 폴더를 열고 **Codex CLI에 아래 요청을 붙여 넣으세요.** 처음에는 `$rave` 스킬이 없어도 됩니다.

```text
https://github.com/jhi-sys/RAVE
docs/agent-setup.md를 읽고
이 프로젝트에 RAVE Standard를
명령줄로 설치해 줘. Codex 스킬 등록과
Unity 에디터 연결도 각각 확인해 줘.
```

[에이전트용 명령줄 가이드](docs/agent-setup.md)에는 Standard ZIP 다운로드부터 SHA-256 확인, 설치, 연결 검사까지 필요한 PowerShell 명령이 있습니다.

1. **사용자 계정에 한 번** — ZIP을 푼 폴더에서 `.\rave.exe install --global --codex`로 CLI와 스킬을 설치합니다. 다른 에이전트는 `--codex`를 생략하세요.
2. **프로젝트마다 한 번** — `projects --discover`로 먼저 확인합니다. 브리지가 없다면 프로젝트를 저장하고 닫은 뒤 개인용은 `install --edition standard`, [팀용](docs/setup.md#팀-프로젝트와-포터블-설치)은 `install --team`을 사용합니다.
3. **연결 확인** — Unity에서 컴파일이 끝나면 `health --check`로 프로젝트 경로가 맞는지, `result.verified`가 `true`인지 확인합니다.

키보드 메뉴를 선호하면 [Windows 설치 도우미](docs/setup.md#빠른-시작)를 사용하세요. 설치 후에는 게임을 재생하고 새 Codex 세션에서 이렇게 요청해 보세요.

> `$rave 10초간 로그를 관찰해 줘. 새 예외가 뜨면 스택을 보여 주고 게임은 계속 실행해 둬.`

## Standard와 Full

기본 **Standard**로 씬 편집과 플레이 검증을 할 수 있습니다. **Full**은 신뢰하는 C# 코드를 에디터에서 직접 실행할 때 선택하세요. 973 KiB의 Rust CLI가 포함돼 있어 별도 런타임 설치가 필요 없습니다.

[설치·업데이트·제거](docs/setup.md) · [Unity 공식 MCP·isuzu UnityMCP 비교](docs/comparison.md) · [실시간 검증](docs/runtime.md) · [CLI](docs/cli.md) · [AGENTS.md 예시](docs/setup.md#프로젝트별-agentsmd-예시) · [기여하기](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP 기반 브리지와 출처](NOTICE.md) · [보안](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
