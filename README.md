# UnityPilot

[![Release](https://img.shields.io/badge/release-v1.1.0-2563eb)](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.1.0)
![Windows](https://img.shields.io/badge/Windows-x64-0078D4)
![Unity](https://img.shields.io/badge/Unity-6000.6.10f1-222222)
![Rust](https://img.shields.io/badge/CLI-Rust-b94718)
[![License](https://img.shields.io/badge/license-MIT-16805e)](LICENSE)

**한국어** · [English](README.en.md) · [다운로드](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.1.0) · [CLI 가이드](docs/cli.md) · [검증 기록](docs/verification.md)

UnityPilot은 Codex CLI에서 Unity 씬을 편집하고, 게임을 실행해 예상한 동작이 일어났는지 확인하는 도구입니다. Rust CLI가 실행 중인 Unity Editor를 찾아 C# 브리지에 연결합니다.

> `$unitypilot`으로 플레이어의 점프를 확인해 줘. 점프 직전 높이를 기록하고, 1초 안에 0.5 이상 올라가는지 검사해. 실패하면 로그와 게임 화면을 남겨 줘.

- **에디터 작업** — 씬과 프리팹을 조회하고 여러 오브젝트를 하나의 Undo 그룹으로 편집합니다.
- **런타임 검증** — 플레이 중 변수 변화와 예외를 수집합니다. 조건이 깨지면 일시정지하거나 화면을 저장할 수 있습니다.
- **오프라인 분석** — Unity를 열지 않고 에셋의 GUID로 참조하는 씬과 프리팹을 찾습니다.
- **에이전트 연동** — 결과는 JSON, 실시간 이벤트는 NDJSON으로 출력합니다. 큰 결과는 파일에 저장하고 경로를 반환합니다.

## 다운로드

| Windows x64 | 포함 기능 | 선택 기준 |
|---|---|---|
| [기본판 ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.1.0/UnityPilot-win-x64.zip) | CLI, Codex 스킬, Editor 브리지, 런타임 관찰기 | **권장** · 편집, 테스트, 실시간 검증 |
| [Full ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.1.0/UnityPilot-Full-win-x64.zip) | 기본판 전체와 Roslyn 컴파일러 | 임의의 C# 스니펫이나 JSON `script` 도구를 실행할 때 |

두 버전의 CLI는 같습니다. Unity 패키지는 한 프로젝트에 한 버전만 설치하세요. GitHub에서 저장소 접근 권한이 있는 계정으로 로그인해야 다운로드할 수 있습니다. [SHA256SUMS](https://github.com/jhi-sys/UnityPilot/releases/download/v1.1.0/SHA256SUMS)와 `Get-FileHash`로 ZIP을 확인할 수 있습니다.

## 요구 사항

- Windows x64. 배포용 실행 파일에는 별도 Rust, Python, Node.js 설치가 필요 없습니다.
- Unity 패키지의 선언된 최저 버전은 2022.3입니다. **Unity 6000.6.10f1**에서 에디터와 Windows 빌드를 검증했습니다.
- Unity Package Manager가 Newtonsoft JSON 의존성을 처리합니다. 테스트, uGUI, Timeline, Recorder 기능은 각 패키지가 있어야 사용할 수 있습니다.

## 빠른 시작

### 1. 설치

**개인 프로젝트**라면 Unity에서 해당 프로젝트를 닫고 ZIP을 푼 폴더에서 PowerShell을 엽니다. 프로젝트 경로를 바꿔 실행하세요.

```powershell
$project = 'D:\Game'
.\unitypilot.exe --project $project install --codex
```

이 명령은 CLI와 브리지를 `%LOCALAPPDATA%\Programs\UnityPilot` 아래에 버전·에디션별로 복사하고, Codex 스킬을 등록하고, 프로젝트의 `Packages/manifest.json`에 로컬 패키지를 연결합니다. 설치가 끝나면 압축을 푼 원본을 옮겨도 됩니다. PATH, MCP 설정, AGENTS.md는 변경하지 않습니다.

**업데이트 또는 기본판 ↔ Full 전환** 시 새 ZIP에서 위 명령 끝에 `--replace`를 붙입니다. 기존 `file:` 연결에만 적용합니다. 다른 프로젝트에서 쓰고 있는 설치본은 보존합니다. [백업과 복구](docs/cli.md#설치)

<details>
<summary>열려 있는 프로젝트, 팀 프로젝트, 포터블 설치</summary>

- 열린 프로젝트에는 Unity Package Manager의 **Install package from disk**에서 `Packages/dev.unitypilot.bridge/package.json`을 선택합니다. 이때는 패키지 폴더를 계속 유지하세요.
- 팀 프로젝트에는 개인 PC의 절대 경로를 커밋하지 마세요. 기본판은 **Install package from git URL**로 버전을 고정할 수 있습니다. Unity가 사용하는 Git 계정에 저장소 읽기 권한이 필요합니다. [Unity의 Git 의존성 안내](https://docs.unity3d.com/6000.0/Documentation/Manual/upm-git.html)

```text
https://github.com/jhi-sys/UnityPilot.git?path=/Packages/dev.unitypilot.bridge#v1.1.0
```

- Unity 프로젝트 **밖에서** `.\unitypilot.exe install --codex`를 실행하면 프로젝트를 수정하지 않고 사용자용 CLI와 스킬만 설치합니다. 결과의 `scope`가 `codex_only`인지 확인합니다.
- 포터블로 사용할 때는 압축을 푼 위치를 유지하고 `install`에서 `--codex`를 생략합니다. 선택적으로 `.\Install-CodexSkill.ps1`을 실행해 해당 경로의 스킬만 등록할 수 있습니다.

</details>

### 2. 연결 확인

Unity에서 프로젝트를 다시 열고 컴파일이 끝나면 같은 PowerShell 창에서 확인합니다.

```powershell
$u = (Resolve-Path .\unitypilot.exe).Path
& $u --project $project health
```

`ready`, `compatible`이 모두 `true`이고 `path`가 올바른 프로젝트인지 확인합니다. 오프라인일 때는 `error.local`에 설치 상태가 표시됩니다. 배포 폴더에서 검사하면 스킬이 관리 폴더의 실행 파일을 가리켜 `other_cli`로 표시될 수 있습니다.

### 3. 첫 번째 검증

Unity 프로젝트 폴더에서 새 Codex 세션을 시작합니다.

> `$unitypilot`으로 컴파일 오류를 확인해 줘. 오류가 없으면 플레이 모드를 5초 동안 실행하고 예외가 발생했는지 알려 줘.

```powershell
$smoke = Join-Path (Split-Path $u) 'examples\smoke.json'
& $u --project $project verify
if ($LASTEXITCODE -eq 0) {
    & $u --project $project run $smoke --seconds 5 --capture-on-fail Temp/failure.png
}
```

`run`은 직접 시작한 플레이만 종료합니다. 이 예제는 실행 중 오류가 기록됐는지만 검사합니다. 점프 높이, 착지, 버튼 반응 등은 [시나리오](docs/runtime.md)에 조건을 추가하세요.

### 선택 사항 · AGENTS.md

프로젝트에서 UnityPilot을 우선 사용하려면 기존 지침과 맞는 항목만 직접 추가하세요. 이 설정 없이도 `$unitypilot`을 지정해 사용할 수 있습니다.

```markdown
## Unity development

- Prefer the unitypilot skill for Unity Editor operations.
- Confirm the target project and inspect existing state before edits.
- Prefer structured tools over arbitrary C# snippets.
- Verify compilation after script edits and test changed gameplay behavior.
- Preserve user-owned Play Mode sessions.
- Report new errors, failed assertions and anything left unverified.
```

## 자주 쓰는 명령

아래 예제는 Unity 프로젝트 루트에서 실행합니다. 프로젝트 밖에서는 명령 앞에 `--project $project`를 넣으세요.

| 작업 | PowerShell |
|---|---|
| 씬에서 오브젝트 검색 | `& $u query --name Player` |
| 컴포넌트 확인 | `& $u inspect --object-path /Player` |
| 컴파일과 EditMode 테스트 | `& $u verify --test edit --filter Inventory` |
| PlayMode 테스트 | `& $u verify --no-compile --test play --filter Movement` |
| 예외와 스택 확인 | `& $u logs --stack-trace --limit 10` |
| 진행 중인 플레이에 연결 | `& $u watch --seconds 10 --stream` |
| 게임 카메라 캡처 | `& $u capture --view game` |
| 에셋을 참조하는 파일 조회 | `& $u graph refs Assets/Prefabs/Hero.prefab` |
| 도구 검색과 인자 확인 | `& $u tools prefab` → `& $u tools prefab_instantiate` |

입력 기록과 재생은 `input_record`, `input_replay`, 화면 비교는 `render_compare`, 프레임 분석은 `render_profile_frame`, 깨진 참조 검사는 `asset_broken_references`를 사용합니다. 예를 들어 `& $u tools render_compare`로 현재 브리지의 인자를 확인한 뒤 `& $u call render_compare --args-file compare.json`을 실행합니다.

## 프로젝트 전용 도구 추가

기본판에서도 `Assets/Editor/PilotSceneTools.cs`에 정적 메서드를 추가할 수 있습니다. 브리지가 메서드에서 도구 이름과 인자 스키마를 읽습니다.

```csharp
using UnityEngine.SceneManagement;
using UnityPilot.Editor.Core;
using UnityPilot.Editor.Core.Attributes;

internal static class PilotSceneTools
{
    [McpTool("active_scene_summary", "Read the active scene and its root count.",
        Idempotency = McpIdempotency.Safe)]
    public static object Summary()
    {
        var scene = SceneManager.GetActiveScene();
        return new { scene.name, scene.path, scene.rootCount };
    }
}
```

컴파일이 끝난 뒤 `& $u call active_scene_summary`로 호출합니다. 여러 기존 명령을 연결하려면 [JSON 도구 정의](docs/upstream/defined-tools.md)의 `sequence`를 사용할 수 있습니다.

## 문서

- [CLI 사용법과 종료 코드](docs/cli.md) · [일괄 편집 예제](examples/grid.json) · [Codex 스킬](skills/unitypilot/SKILL.md)
- [런타임 시나리오와 입력 연결](docs/runtime.md) · [입력 기록과 재생](docs/upstream/input-tools.md)
- [기반 도구 목록](docs/upstream/tools.md) · [소스 빌드, 통합 검사와 성능 측정](docs/verification.md)

## 보안 및 배포

브리지는 로컬 주소 `127.0.0.1`에서 동작합니다. `%LOCALAPPDATA%\UnityPilot`의 토큰과 인스턴스 파일을 공유하지 마세요. Full의 `execute_code`는 에디터 권한으로 코드를 실행합니다. 신뢰할 수 있는 코드만 사용하세요.

Unity 메뉴 **Tools → UnityPilot**에서 브리지를 중지하거나 자동 시작 설정을 변경할 수 있습니다. 런타임 관찰기는 Editor와 Development Build에 포함되며 일반 배포 빌드에서는 제외됩니다.

## 라이선스와 출처

[MIT](LICENSE) · [변경 사항과 저작권 고지](NOTICE.md) · [의존성 라이선스](THIRD_PARTY.md)

UnityPilot은 [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/tree/7647bcab0ef8af53aff4c8f76cda502343d501ce)의 에디터 코드를 기반으로 개발한 독립 프로젝트입니다. Rust CLI, 실시간 관찰기, 배치 편집과 게임 동작 검증 기능을 추가했습니다.
