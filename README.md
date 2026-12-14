<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Unity 에디터를 위한 Codex CLI 도구">
</h1>

<p align="center">
  <strong>Codex로 Unity 씬 편집부터 플레이 검증까지</strong>
</p>
<p align="center">
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe"><strong>↓ Windows 설치</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.2">v1.6.2 · ZIP</a> ·
  <a href="README.en.md">English</a>
</p>

## 입력은 한 번, 이동은 두 번?

**RAVE**는 Play Mode에서 같은 동작을 재현하고 이벤트와 게임 상태를 검사합니다. [테스트 씬](tests/fixture/PilotTarget.cs)에 이동 함수를 두 번 등록하고, 수정 전후에 [이동 명령을 한 번씩](examples/probe.json) 보냈습니다.

| 실행 | 이동량 | 횟수 | 판정 |
|---|---:|---:|---|
| 수정 전 | +4 | 2회 | **실패** |
| 수정 후 | +2 | 1회 | **통과** |

두 실행 모두 **콘솔 오류는 0건**이었고 `moved` 이벤트도 발생했습니다. RAVE는 이동 함수가 정확히 한 번 호출됐는지 검사해 중복을 잡아냈습니다.

[실험 재현 방법](docs/verification.md#이동-입력-중복-재현) · [내 게임 동작 연결하기](docs/runtime.md#게임-동작-연결)

## 빠른 시작

1. **사용자 계정에 한 번** — 서명되지 않은 [설치 파일](https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe)의 [SHA-256을 확인](docs/setup.md#요구-사항)하고 **한국어 → 설치 시작**을 선택하세요. Codex 스킬은 기본으로 설치됩니다.
2. **프로젝트마다 한 번** — 저장 후 프로젝트를 닫고 시작 메뉴에서 **RAVE**를 여세요. 프로젝트를 골라 **브리지 설치 → 개인 프로젝트 (Standard) → 적용**을 선택하세요. [팀 프로젝트는 Git 설치](docs/setup.md#팀-프로젝트와-포터블-설치)를 권장합니다.
3. **연결 확인** — Unity에서 프로젝트를 다시 열고 컴파일이 끝나면 **Tools → RAVE → Check connection**을 실행하세요.

이제 Play Mode를 시작하고 프로젝트 폴더에서 새 Codex 세션을 여세요. 로그 관찰에는 게임 코드를 추가할 필요가 없습니다.

```text
$rave 10초간 로그를 관찰해 줘.
새 예외가 뜨면 스택을 보여 줘.
게임은 계속 실행해 둬.
```

## Standard와 Full

기본 **Standard**로 씬 편집과 플레이 검증을 할 수 있습니다. **Full**은 신뢰하는 C# 코드를 에디터에서 직접 실행할 때 선택하세요. 별도의 Rust·Node.js·Python 설치나 MCP 서버 설정은 필요 없습니다.

CLI 실행 파일은 **973 KiB**입니다. Windows x64와 Unity 6000.6.10f1에서 Standard CLI를 매번 새로 실행해 상태를 30회 조회한 [중앙값은 **9.55 ms**](docs/results/standard-1.6.2.json)였습니다.

[설치·업데이트·제거](docs/setup.md) · [Unity 공식 MCP·isuzu UnityMCP 비교](docs/comparison.md) · [실시간 검증](docs/runtime.md) · [CLI](docs/cli.md) · [AGENTS.md 예시](docs/setup.md#프로젝트별-agentsmd-예시) · [기여하기](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP 기반 브리지와 출처](NOTICE.md) · [보안](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
