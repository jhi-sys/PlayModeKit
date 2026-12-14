# UnityPilot

[![Release](https://img.shields.io/badge/release-v1.0.0-2563eb)](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.0.0)
![Windows](https://img.shields.io/badge/Windows-x64-0078D4)
![Unity](https://img.shields.io/badge/Unity-6000.6.10f1-222222)
![Rust](https://img.shields.io/badge/CLI-Rust-b94718)
[![License](https://img.shields.io/badge/license-MIT-16805e)](LICENSE)

[한국어](README.md) · **English** · [Releases](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.0.0) · [Runtime plans](skills/unitypilot/references/runtime.md)

UnityPilot lets Codex CLI edit a Unity scene, run the game and check what happened. A native Rust executable connects to a C# bridge inside the Editor. No separate server process is required.

> Use `$unitypilot` to check the player's jump. Record the starting height, trigger a jump and verify that the player rises at least 0.5 units within one second. Save a screenshot and the log if the check fails.

- Inspect objects, edit prefabs and group multiple scene operations into one Undo step.
- Track field changes and exceptions during Play Mode or in a Windows Development Build.
- Search asset references by GUID with the Editor closed.
- Get compact JSON results, newline-delimited events and file paths for larger reports.

## Requirements and downloads

Windows x64 and Unity Editor. The package declares Unity 2022.3 as its minimum. We tested Unity 6000.6.10f1. Unity Package Manager resolves Newtonsoft JSON. Tests, uGUI, Timeline and Recorder tools depend on their respective Unity packages.

Sign in with a GitHub account that has access to this private repository.

| Download | Use it for |
|---|---|
| [Standard ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.0.0/UnityPilot-win-x64.zip) | Recommended for editing, testing and monitoring gameplay |
| [Full ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.0.0/UnityPilot-Full-win-x64.zip) | Includes Roslyn for `execute_code` and JSON `script` definitions |

Both archives contain the same CLI. Choose one bridge per project. Compare the ZIP's `Get-FileHash` output with [SHA256SUMS](https://github.com/jhi-sys/UnityPilot/releases/download/v1.0.0/SHA256SUMS).

## Install

1. Unzip the archive to a permanent directory. In Unity, choose **Package Manager → + → Install package from disk** and select `Packages/dev.unitypilot.bridge/package.json` inside that directory.
2. Open PowerShell beside `unitypilot.exe`. Run the installer and check that your project is online.

```powershell
.\Install-CodexSkill.ps1
$u = (Resolve-Path .\unitypilot.exe).Path
& $u projects
```

3. Start a new Codex session in the Unity project folder and try `$unitypilot`. The installer records the CLI path in the user skill directory and leaves PATH and MCP settings unchanged.

For a closed project, `& $u --project 'D:\Game' install` backs up the manifest and adds a local absolute package path. For a shared project, you can instead pin the Standard package using **Install package from git URL**. Unity's Git client needs read access to the repository. The CLI and skill still come from the ZIP.

```text
https://github.com/jhi-sys/UnityPilot.git?path=/Packages/dev.unitypilot.bridge#v1.0.0
```

## First check

In the same shell, set the path to the open project. Start in Edit Mode.

```powershell
$project = 'D:\Game'
$smoke = Join-Path (Split-Path $u) 'examples\smoke.json'
& $u --project $project verify
if ($LASTEXITCODE -eq 0) {
    & $u --project $project run $smoke --seconds 5 --capture-on-fail Temp/failure.png
}
```

This checks compilation and watches for runtime errors for five seconds. To verify gameplay, add explicit [assertions and input hooks](skills/unitypilot/references/runtime.md). Use `watch` to observe an existing Play Mode session without stopping it.

| Task | Run from the project root |
|---|---|
| Find a scene object | `& $u query --name Player` |
| Inspect components | `& $u inspect --object-path /Player` |
| Run PlayMode tests | `& $u verify --no-compile --test play --filter Movement` |
| Inspect exceptions | `& $u logs --stack-trace --limit 10` |
| Stream a running game | `& $u watch --seconds 10 --stream` |
| Capture the game camera | `& $u capture --view game` |
| Find references offline | `& $u graph refs Assets/Prefabs/Hero.prefab` |
| Discover a tool | `& $u tools prefab` then `& $u tools prefab_instantiate` |

## Extend the Editor

Save this example as `Assets/Editor/PilotSceneTools.cs`. Once Unity finishes compiling, run `& $u call active_scene_summary`. Both editions discover attributed methods.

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

## Documentation and scope

- [Codex skill](skills/unitypilot/SKILL.md) · [Runtime plans](skills/unitypilot/references/runtime.md) · [Batch example](examples/batch.json)
- [Upstream tool reference](docs/upstream/tools.md) · [Input recording](docs/upstream/input-tools.md) · [JSON tool definitions](docs/upstream/defined-tools.md)
- [Build and verification, Korean](docs/verification.md) · [Standard results](docs/results/standard.json) · [Full results](docs/results/full.json)

The Editor bridge listens on loopback. Keep the files in `%LOCALAPPDATA%\UnityPilot` private. Use **Tools → UnityPilot** to stop the bridge or change startup behavior. Full can execute arbitrary C# with Editor privileges. Only run trusted code. The observer assembly is excluded from non-development Player builds.

## License

[MIT](LICENSE). The Editor bridge is derived from [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/tree/7647bcab0ef8af53aff4c8f76cda502343d501ce). See [NOTICE.md](NOTICE.md) and [third-party licenses](THIRD_PARTY.md).
