<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Unity 에디터를 위한 Codex CLI 도구">
</h1>

<p align="center">
  <strong>Codex로 Unity 씬 편집과 플레이 검증</strong>
</p>
<p align="center">
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe"><strong>↓ Windows 설치</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.2">v1.6.2 · ZIP</a> ·
  <a href="README.en.md">English</a>
</p>

## Unity MCP 대신 RAVE?

Codex가 `rave batch` 한 번으로 **오브젝트 64개의 X 좌표를 18.57 ms에** 읽었습니다. 같은 씬에서 연결을 유지한 isuzu MCP보다 **대기 시간이 57% 짧았습니다.**

| 도구 | 호출 | 중앙값 |
|---|---|---:|
| **RAVE** | 1회 | **18.57 ms** |
| isuzu MCP | 64회 | 43.17 ms |
| Unity MCP | 1회 | 7.00 s |

Windows x64 · Unity 6000.6.10f1 · 12회 측정. 공식 Unity MCP도 일괄 호출을 썼으며 위치 벡터 전체를 반환했습니다. RAVE와 isuzu는 X값만 읽었습니다. 단일 상태 조회는 연결된 MCP가 더 빨랐습니다. [측정 조건과 원본 데이터](docs/comparison.md)

수정 후에는 [바뀐 오브젝트만 다시 읽고](docs/cli.md#씬-변경-비교), [같은 플레이 검사를 재실행](docs/verification.md#이동-입력-중복-재현)하면 Codex가 실패한 단계와 실제 값을 함께 받습니다. 별도 MCP 서버 설정은 필요 없습니다.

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

기본 **Standard**로 씬 편집과 플레이 검증을 할 수 있습니다. **Full**은 신뢰하는 C# 코드를 에디터에서 직접 실행할 때 선택하세요. 973 KiB의 Rust CLI가 포함돼 있어 별도 런타임 설치가 필요 없습니다.

[설치·업데이트·제거](docs/setup.md) · [Unity 공식 MCP·isuzu UnityMCP 비교](docs/comparison.md) · [실시간 검증](docs/runtime.md) · [CLI](docs/cli.md) · [AGENTS.md 예시](docs/setup.md#프로젝트별-agentsmd-예시) · [기여하기](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP 기반 브리지와 출처](NOTICE.md) · [보안](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
