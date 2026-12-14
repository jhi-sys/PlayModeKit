# Add an Editor tool · 프로젝트 전용 도구 추가

[한국어 README](../README.md) · [English README](../README.en.md) · [JSON tool definitions](upstream/defined-tools.md)

## 활성 씬의 이름과 루트 수 읽기

Standard와 Full 모두 컴파일된 프로젝트 도구를 지원합니다. 신뢰하는 프로젝트에서 아래 파일을 `Assets/Editor/PilotSceneTools.cs`로 저장하고 Unity 컴파일이 끝날 때까지 기다리세요. 별도 어셈블리를 쓰면 `UnityPilot.Editor` 참조가 필요합니다.

Both editions discover compiled Editor tools. Save this file as `Assets/Editor/PilotSceneTools.cs` in a trusted project, then wait for compilation. Reference `UnityPilot.Editor` if the script belongs to a custom assembly.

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

## 호출과 정리 · Call and remove

Unity 프로젝트 루트에서 실행합니다. Run these commands from the project root.

```powershell
$u = "$env:LOCALAPPDATA\Programs\PlayModeKit\playmodekit.exe"
& $u tools active_scene_summary
& $u call active_scene_summary
```

응답에서 씬 이름, 경로와 루트 수를 확인하세요. 이 스크립트는 브리지에 직접 의존하므로 제거 전에 참조를 정리해야 합니다. 기존 명령을 연결하려면 [JSON 정의](upstream/defined-tools.md)의 `sequence`를 사용해도 됩니다. `script`와 `execute_code`는 Full 전용입니다.

The reply contains the scene name, path and root count. This file directly references the bridge. Resolve that dependency before uninstalling. To chain existing commands, use a `sequence` in a [JSON tool definition](upstream/defined-tools.md). The `script` and `execute_code` options require Full.
