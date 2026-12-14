<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE for the Unity Editor">
</h1>

<p align="center">
  <strong>Rust-powered Automation, Verification &amp; Editing</strong><br>
  <strong>한국어</strong> · <a href="README.en.md">English</a> &nbsp; / &nbsp;
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.1/RAVE-Setup.exe"><strong>Windows 설치 파일 ↓</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.1">v1.6.1</a> · <a href="LICENSE">MIT</a>
</p>

**RAVE**는 Codex CLI에서 Unity 씬을 편집하고 변경한 동작을 Play Mode에서 검증하는 Windows용 도구입니다. 입력 뒤에 어떤 이벤트가 언제 발생했는지, 실제 게임 상태가 어떻게 달라졌는지 검사할 수 있습니다.

> `$rave 지금 플레이 중인 게임을 10초간 관찰해 줘. 새 예외가 생기면 첫 번째 예외의 스택을 보여 줘. 끝나도 게임은 계속 실행해 둬.`

**v1.6.1**에서 [패키지 없이 남은 설치 기록](docs/setup.md#패키지-없이-남은-설치-기록)을 복구할 수 있습니다. Unity에서 브리지를 제거했다면 관리자를 열고 재설치하거나 기록만 정리하세요. PlayModeKit 사용자는 [RAVE로 이전](docs/setup.md#기존-프로젝트-업데이트)할 수 있습니다.

[빠른 시작](#빠른-시작) · [동작 검증](#동작-검증) · [성능](#성능) · [다른 도구와 비교](#다른-도구와-비교) · [문서](#문서)

## 빠른 시작

**Windows x64**에서 Rust, Python, Node.js 설치 없이 실행됩니다. Unity 패키지의 선언된 최소 버전은 2022.3이며, 실제 검증은 6000.6.10f1에서 진행했습니다.

1. **사용자 계정에 한 번 설치합니다.** [RAVE-Setup.exe](https://github.com/jhi-sys/RAVE/releases/download/v1.6.1/RAVE-Setup.exe)를 열고 **한국어 → 설치 시작**을 선택하세요. Codex 스킬과 시작 메뉴 바로가기가 기본 선택됩니다. 설치 파일은 서명되지 않았으므로 실행 전에 [SHA-256 확인 방법](docs/setup.md#요구-사항)을 참고하세요.
2. **프로젝트마다 브리지를 연결합니다.** 작업을 저장하고 대상 프로젝트를 닫으세요. 시작 메뉴에서 **RAVE**를 열고 `/`로 프로젝트를 찾거나 **프로젝트 추가**에 폴더를 끌어놓으세요. **브리지 설치 → 개인 프로젝트 (Standard) → 적용**을 선택합니다. 팀에서 공유할 프로젝트라면 [Git 설치](docs/setup.md#팀-프로젝트와-포터블-설치)를 사용하세요.
3. **연결을 확인합니다.** **Unity 열고 연결 확인**을 선택하고 컴파일이 끝날 때까지 기다리세요. 에디터에서 **Tools → RAVE → Check connection**을 실행해 프로젝트 경로와 에디터 PID가 맞는지 확인합니다.

다음 프로젝트는 2단계부터 반복하세요. 같은 프로젝트에 여러 Codex 세션을 연결할 수 있습니다. 씬 편집과 재생 제어는 한 번에 한 세션에서 진행하세요.

설치한 스킬은 `rave.exe`의 절대 경로를 사용합니다. 다른 `rave` 명령과 충돌하지 않도록 설치 프로그램은 PATH를 변경하지 않습니다.

프로젝트 폴더에서 **새 Codex 세션**을 열고 다음 요청부터 실행해 보세요. 플레이를 시작하거나 씬을 수정하지 않고 연결만 검사합니다.

```text
$rave 현재 프로젝트의 연결을 검사해 줘.
프로젝트 경로, 에디터 PID, 에디션, 재생 상태를 알려 줘. 프로젝트는 변경하지 마.
```

<details>
<summary>PowerShell에서 직접 확인하기</summary>

프로젝트 루트에서 실행합니다. `verified`가 `true`이면 인증과 에디터 메인 스레드 응답을 확인한 것입니다.

```powershell
$u = "$env:LOCALAPPDATA\Programs\RAVE\rave.exe"
& $u --project "$PWD" health --check
```

에디터에서 게임이 재생 중이면 다음 명령으로 10초간 로그를 관찰할 수 있습니다. 관찰이 끝나도 플레이는 유지됩니다.

```powershell
& $u --project "$PWD" watch --seconds 10 --strict-evidence
```

</details>

<details>
<summary>설치 화면과 에디션 선택</summary>

![여러 프로젝트의 버전과 연결 상태를 보여주는 설치 관리자](docs/images/manager-ko.png)

위 화면의 경로와 프로젝트는 예시입니다.

**Standard**는 씬 편집, 테스트, 런타임 검증을 지원합니다. **Full**은 신뢰하는 C# 코드를 에디터에서 직접 실행할 때 선택하세요.

[기존 버전 업데이트](docs/setup.md#기존-프로젝트-업데이트) · [제거 및 복원](docs/setup.md#중지와-제거) · [Standard ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.6.1/RAVE-win-x64.zip) · [Full ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.6.1/RAVE-Full-win-x64.zip)

</details>

## 동작 검증

게임이 이미 실행 중이면 `watch`로 관찰합니다. Edit Mode에서 같은 동작을 반복 검사하려면 `run`을 사용하세요. `run`이 시작한 플레이는 검사가 끝나면 기본적으로 종료됩니다. 검사 조건을 JSON으로 저장해 다음 수정 후 같은 검사를 실행하고, 실패 시 로그와 화면을 남길 수 있습니다.

| 확인하고 싶은 동작 | 검사하는 값 |
|---|---|
| [이동 입력이 한 번만 처리됐나?](examples/probe.json) | `advance` 호출 후 0.5초 이내 `moved` 발생, X 위치가 시작점보다 2 이상 증가, 호출 횟수 1 |
| [버튼을 눌렀을 때 반응했나?](examples/click.json) | uGUI 버튼을 누른 뒤 1초 이내 `pressed`가 `true`로 변경 |
| [다른 작업자가 값을 바꿨나?](docs/cli.md#일괄-편집) | `apply`에 지정한 `expect`와 현재 속성이 다르면 첫 변경 전에 중단 |

첫 두 예제는 [테스트 씬](tests/fixture)용입니다. 자신의 게임에서는 [관찰할 속성과 입력 처리](docs/runtime.md#게임-동작-연결)를 프로젝트에 맞게 설정하세요. `advance`는 게임에 등록한 함수 호출이므로 키보드 입력 경로는 검사하지 않습니다. 로그만 확인한 실행으로는 이동이나 클릭이 성공했다고 판단할 수 없습니다. 일반 배포용 플레이어에는 관찰기 어셈블리가 포함되지 않습니다.

`--stream`은 동작 검사 결과와 이벤트 누락 여부를 따로 보고합니다. 이벤트가 하나라도 누락되었을 때 검사를 실패로 처리하려면 `--strict-evidence`를 사용하세요. [PlayModeKit v1.5.0의 10분 연속 검사](docs/verification.md)에서 값 4개를 최대 30Hz로 관찰해 이벤트 **70,040개**를 모두 받았습니다.

## 성능

**RAVE v1.6.1**에서 에디터 상태 조회에 걸린 시간의 중앙값은 [Standard](docs/results/standard-1.6.1.json)에서 **9.12 ms**, [Full](docs/results/full-1.6.1.json)에서 **9.82 ms**였습니다. 같은 테스트 씬에서 각각 CLI를 30번 실행했습니다. 두 에디션의 속도 차이를 판단하기 위한 비교 실험은 아닙니다.

아래 표는 이전 PlayModeKit 두 버전에서 측정한 값입니다. Windows x64에서 Standard 에디션과 별도 테스트 씬, 합성 에셋을 사용했습니다. 캐시가 있는 역참조 조회의 중앙값은 **약 87%** 줄었습니다.

| 작업 | v1.4.0 | v1.5.0 |
|---|---:|---:|
| 같은 정수에 별칭 32개를 붙여 매 프레임 관찰할 때 에디터 전체 GC 할당 | 74,389 B/프레임 | **8,597 B/프레임** |
| 에셋 5,000개에서 캐시를 사용한 역참조 조회 | 338.75 ms | **42.89 ms** |
| `batch`로 같은 씬 속성 30회 읽기 | 25.39 ms | **13.36 ms** |

표는 중앙값입니다. GC는 스트리밍을 끄고, `batch`는 같은 v1.5.0 브리지에 두 버전의 CLI를 연결해 측정했습니다. 고빈도 전송은 프레임 지연을 늘릴 수 있습니다. 에셋 최초 색인과 실제 게임의 FPS는 위 수치로 추정할 수 없습니다.

[측정 조건과 한계](docs/verification.md) · [원자료](docs/results/performance-1.5.0.json) · [Standard 검사 67개](docs/results/standard-1.6.1.json) · [Full 검사 63개](docs/results/full-1.6.1.json)

## 다른 도구와 비교

| 주로 하는 일 | 먼저 살펴볼 도구 |
|---|---|
| Codex로 씬을 수정하고 입력·이벤트·상태를 반복 검사 | **RAVE** · Windows CLI, 프로젝트별 로컬 브리지, 선택적 HTTP MCP |
| 에디터 버전과 모듈 관리, 프로젝트 생성, CI 빌드 | [공식 Unity CLI 및 MCP](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli) · Pipeline 연동 |
| 여러 MCP 클라이언트에서 편집하거나 macOS·Linux 사용 | [isuzu UnityMCP](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md) · 에디터 내 MCP 서버와 네이티브 CLI |

[세 도구 비교 실험](docs/comparison.md)에서 상태 조회마다 CLI를 새로 실행했을 때 걸린 시간의 중앙값은 UnityPilot 1.2.0이 14.24 ms, isuzu 4.4.2가 23.59 ms, 공식 Unity CLI 1.3.0이 572.35 ms였습니다. 연결을 유지한 MCP에서는 앞의 두 도구 차이가 0.004 ms였습니다. UnityPilot은 이 프로젝트의 이전 이름이며, 비교 당시 공식 명령은 더 많은 정보를 반환했습니다.

## 문서

[설치·업데이트·제거](docs/setup.md) · [CLI 사용법](docs/cli.md) · [실시간 검증](docs/runtime.md) · [Codex 스킬](skills/rave/SKILL.md) · [도구 확장](docs/extensions.md) · [기여하기](CONTRIBUTING.md) · [보안 제보](SECURITY.md)

<details>
<summary>선택 사항 · 프로젝트의 AGENTS.md에 넣을 예시</summary>

설치 프로그램은 `AGENTS.md`를 수정하지 않습니다. 팀의 기존 규칙과 맞는 항목을 직접 선택하세요.

```markdown
## Unity 작업

- Unity 에디터 조작에는 rave 스킬을 사용한다.
- 변경 전에 프로젝트 경로와 현재 상태를 확인한다.
- 사용자가 시작한 플레이는 유지한다.
- 실패한 조건, 새 오류, 검증하지 못한 동작을 구분해 보고한다.
```

</details>

---

RAVE는 [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md)에서 파생한 C# 브리지에 Rust CLI와 런타임 관찰기를 결합한 독립 프로젝트입니다. [MIT](LICENSE) · [출처 및 변경 사항](NOTICE.md) · [의존성 라이선스](THIRD_PARTY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
