# UnityPilot

[![Release](https://img.shields.io/badge/release-v1.2.0-2563eb)](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.2.0)
![Windows](https://img.shields.io/badge/Windows-x64-0078D4)
![Unity](https://img.shields.io/badge/Unity-6000.6.10f1-222222)
![Rust](https://img.shields.io/badge/CLI-Rust-b94718)
[![License](https://img.shields.io/badge/license-MIT-16805e)](LICENSE)

[한국어](README.md) · **English** · [Releases](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.2.0) · [Runtime plans](skills/unitypilot/references/runtime.md)

UnityPilot lets Codex CLI edit a Unity scene, run the game and check what happened. A native Rust executable connects to a C# bridge inside the Editor. No separate server process is required.

> Use `$unitypilot` to check the player's jump. Record the starting height, trigger a jump and verify that the player rises at least 0.5 units within one second. Save a screenshot and the log if the check fails.

- Inspect objects, edit prefabs and group multiple scene operations into one Undo step.
- Track field changes and exceptions during Play Mode or in a Windows Development Build.
- Search asset references by GUID with the Editor closed.
- Get compact JSON results, newline-delimited events and file paths for larger reports.

## Requirements and downloads

Windows x64 and Unity Editor. The package declares Unity 2022.3 as its minimum. We tested Unity 6000.6.10f1. Unity Package Manager resolves Newtonsoft JSON. Tests, uGUI, Timeline and Recorder tools depend on their respective Unity packages.

Sign in with a GitHub account that has access to this private repository.

**[Download UnityPilot-Setup.exe](https://github.com/jhi-sys/UnityPilot/releases/download/v1.2.0/UnityPilot-Setup.exe)** for the guided Windows installer. It includes both editions. Use a ZIP if you need a portable copy.

| Download | Use it for |
|---|---|
| [Standard ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.2.0/UnityPilot-win-x64.zip) | Recommended for editing, testing and monitoring gameplay |
| [Full ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.2.0/UnityPilot-Full-win-x64.zip) | Includes Roslyn for `execute_code` and JSON `script` definitions |

Both archives contain the same CLI. Choose one bridge per project. Compare the download's `Get-FileHash` output with [SHA256SUMS](https://github.com/jhi-sys/UnityPilot/releases/download/v1.2.0/SHA256SUMS).

## Install

1. **Once per Windows user**, open Setup and choose English. Move with ↑↓, select with Enter, and go back with Esc. Select **Install / repair**. Codex skill registration and a Start menu shortcut are optional. This step leaves project files, PATH, MCP settings and AGENTS.md untouched.
2. **For each project**, save and close it. Open **UnityPilot → Projects** from Start. Select the exact path or drop a project folder into the path prompt. Select **Install → Standard → Apply**. Choose Full only for trusted code. Changing editions affects just this project. Review absolute `file:` paths before committing a manifest.
3. Choose **Open Unity and verify** or open it later through Unity Hub. After compilation, use **Tools → UnityPilot → Check connection** in Unity. You can also use **Check connection** in the manager. The launch option expects the exact version in the default Hub location.
4. Start a fresh Codex session in the project and ask `$unitypilot` for the current project's path, Editor PID, edition and Play Mode state. The skill indicator only reports its installation. Multiple sessions may target the same project. Serialize changes and Play Mode control.

```powershell
$project = 'D:\Game'
$u = "$env:LOCALAPPDATA\Programs\UnityPilot\unitypilot.exe"
& $u projects --installed
& $u --project $project health --check
```

Check the path and `verified`. This confirms the authenticated Editor and main thread responded, without starting Play Mode. When offline, inspect `error.local`.

### Remove or restore

- **Stop local bridge** stops the current listener. **Start on launch** is shared by all projects.
- Close the target and select **Remove from project**. Preview the scope and confirm. Select the previous local package option to undo a switch. With a direct code dependency, resolve the listed references first. The manager keeps source files, recordings, reports and other projects. Only confirmed project credentials are eligible for cleanup.
- For trusted projects, **Verify removal in Unity** runs a fresh batch Editor and checks the package lock and compiler log. Until then the result is pending. Backups live under `%LOCALAPPDATA%\UnityPilot\managed\backups`.
- To uninstall shared files, detach projects and close the installed manager. Open the downloaded **UnityPilot-Setup.exe → Remove user install**. Review references and modified files. Check unregistered projects manually. Backups and user data stay.

<details>
<summary>Open projects, shared projects and portable installs</summary>

- For an open project, select **Install package from disk** in Unity Package Manager and choose `Packages/dev.unitypilot.bridge/package.json`. Keep the package at that path.
- For team projects, keep machine-specific paths out of source control. Pin Standard using **Install package from git URL** with repository read access.

```text
https://github.com/jhi-sys/UnityPilot.git?path=/Packages/dev.unitypilot.bridge#v1.2.0
```

- Running `.\unitypilot.exe install --codex` **outside a Unity project** installs the CLI and skill only. Check for `scope: codex_only`.
- For a portable installation, omit `--codex` and keep the extracted directory in place. Optionally use `.\Install-CodexSkill.ps1` to point Codex at that executable.

</details>

### Optional project instructions

If your team prefers UnityPilot, copy the relevant lines into your project's AGENTS.md. The installer never edits this file.

```markdown
## Unity development

- Prefer the unitypilot skill for Unity Editor operations.
- Confirm the target project and inspect existing state before edits.
- Prefer structured tools over arbitrary C# snippets.
- Verify compilation after script edits and test changed gameplay behavior.
- Preserve user-owned Play Mode sessions.
- Report new errors, failed assertions and anything left unverified.
```

## First check

In the same shell, set the path to the open project. Start in Edit Mode.

```powershell
$project = 'D:\Game'
$smoke = '{"seconds":5,"failOn":"error","history":256}'
& $u --project $project verify
if ($LASTEXITCODE -eq 0) {
    $smoke | & $u --project $project run - --capture-on-fail Temp/failure.png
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
