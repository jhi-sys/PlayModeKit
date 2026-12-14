# UnityPilot

[![Release](https://img.shields.io/badge/release-v1.0.0-2563eb)](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.0.0)
![Windows](https://img.shields.io/badge/Windows-x64-0078D4)
![Unity](https://img.shields.io/badge/Unity-6000.6.10f1-222222)
![Rust](https://img.shields.io/badge/CLI-Rust-b94718)
[![License](https://img.shields.io/badge/license-MIT-16805e)](LICENSE)

**한국어** · [English](README.en.md) · [다운로드](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.0.0) · [CLI 가이드](docs/cli.md) · [검증 기록](docs/verification.md)

UnityPilot은 Codex CLI에서 Unity 씬을 편집하고, 게임을 실행해 예상한 동작이 일어났는지 확인하는 도구입니다. Rust CLI가 실행 중인 Unity Editor를 찾아 C# 브리지에 연결합니다.

> `$unitypilot`으로 플레이어의 점프를 확인해 줘. 점프 직전 높이를 기록하고, 1초 안에 0.5 이상 올라가는지 검사해. 실패하면 로그와 게임 화면을 남겨 줘.

- **에디터 작업** — 씬과 프리팹을 조회하고 여러 오브젝트를 하나의 Undo 그룹으로 편집합니다.
- **런타임 검증** — 플레이 중 변수 변화와 예외를 수집합니다. 조건이 깨지면 일시정지하거나 화면을 저장할 수 있습니다.
- **오프라인 분석** — Unity를 열지 않고 에셋의 GUID로 참조하는 씬과 프리팹을 찾습니다.
- **에이전트 연동** — 결과는 JSON, 실시간 이벤트는 NDJSON으로 출력합니다. 큰 결과는 파일에 저장하고 경로를 반환합니다.

## 다운로드

| Windows x64 | 포함 기능 | 선택 기준 |
|---|---|---|
| [기본판 ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.0.0/UnityPilot-win-x64.zip) | CLI, Codex 스킬, Editor 브리지, 런타임 관찰기 | **권장** · 편집, 테스트, 실시간 검증 |
| [Full ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.0.0/UnityPilot-Full-win-x64.zip) | 기본판 전체와 Roslyn 컴파일러 | 임의의 C# 스니펫이나 JSON `script` 도구를 실행할 때 |

두 버전의 CLI는 같습니다. Unity 패키지는 한 프로젝트에 한 버전만 설치하세요. GitHub에서 저장소 접근 권한이 있는 계정으로 로그인해야 다운로드할 수 있습니다. [SHA256SUMS](https://github.com/jhi-sys/UnityPilot/releases/download/v1.0.0/SHA256SUMS)와 `Get-FileHash`로 ZIP을 확인할 수 있습니다.

## 요구 사항

- Windows x64. 배포용 실행 파일에는 별도 Rust, Python, Node.js 설치가 필요 없습니다.
- Unity 패키지의 선언된 최저 버전은 2022.3입니다. **Unity 6000.6.10f1**에서 에디터와 Windows 빌드를 검증했습니다.
- Unity Package Manager가 Newtonsoft JSON 의존성을 처리합니다. 테스트, uGUI, Timeline, Recorder 기능은 각 패키지가 있어야 사용할 수 있습니다.

## 빠른 시작

### 1. Unity 프로젝트 연결

ZIP을 풀고 `unitypilot.exe`가 있는 폴더를 계속 사용할 위치에 둡니다. Unity에서 **Window → Package Manager → + → Install package from disk**를 열고 압축을 푼 폴더의 다음 파일을 선택하세요.

```text
Packages/dev.unitypilot.bridge/package.json
```

<details>
<summary>다른 설치 방법 · 팀 프로젝트의 Git URL 또는 닫힌 프로젝트</summary>

팀에서 **기본판** 버전을 고정하려면 Package Manager의 **Install package from git URL**에 아래 주소를 입력하세요. Unity가 사용하는 Git에 비공개 저장소 읽기 권한이 필요합니다. [Unity의 Git 의존성 안내](https://docs.unity3d.com/6000.0/Documentation/Manual/upm-git.html)를 참고하세요. CLI와 스킬은 ZIP에서 사용합니다.

```text
https://github.com/jhi-sys/UnityPilot.git?path=/Packages/dev.unitypilot.bridge#v1.0.0
```

닫힌 로컬 프로젝트에는 배포 폴더에서 다음 명령을 실행할 수 있습니다.

```powershell
.\unitypilot.exe --project 'D:\Game' install
```

이 명령은 `Packages/manifest.json`을 백업하고 로컬 절대 경로를 등록합니다. 팀에 공유할 manifest에는 개인 경로가 포함되지 않도록 주의하세요.

</details>

### 2. Codex 스킬 설치

`unitypilot.exe`가 있는 폴더에서 PowerShell을 엽니다.

```powershell
.\Install-CodexSkill.ps1
$u = (Resolve-Path .\unitypilot.exe).Path
& $u projects
```

설치기는 사용자 스킬 폴더에 CLI 경로를 기록합니다. PATH나 MCP 설정은 변경하지 않습니다. Unity 프로젝트를 연 뒤 `projects`에서 해당 경로와 `online: true`를 확인합니다.

### 3. 첫 번째 검증

새 Codex 세션을 Unity 프로젝트 폴더에서 시작하고 다음과 같이 요청하세요.

> `$unitypilot`으로 컴파일 오류를 확인해 줘. 오류가 없으면 플레이 모드를 5초 동안 실행하고 예외가 발생했는지 알려 줘.

같은 PowerShell 창에서 직접 실행할 수도 있습니다. 예시의 프로젝트 경로를 바꿔 주세요.

```powershell
$project = 'D:\Game'
$smoke = Join-Path (Split-Path $u) 'examples\smoke.json'

& $u --project $project verify
if ($LASTEXITCODE -eq 0) {
    & $u --project $project run $smoke --seconds 5 --capture-on-fail Temp/failure.png
}
```

`run`은 Edit Mode에서 시작하고 검사 후 직접 시작한 플레이만 종료합니다. 이 예제는 실행 중 오류가 기록됐는지만 검사합니다. 점프 높이, 착지, 버튼 반응은 [시나리오](docs/runtime.md)에 검증 조건을 추가하세요.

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
