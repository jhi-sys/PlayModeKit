# UnityPilot v1.2.0 setup and first check

[English README](../README.en.md) · [한국어](setup.md) · [Runtime plans](../skills/unitypilot/references/runtime.md) · [Extend the Editor](extensions.md)

Windows x64 packages include the Rust executables. The Unity package declares 2022.3 as its minimum. Editor and Player tests used 6000.6.10f1. Unity Package Manager resolves Newtonsoft JSON. Test, uGUI, Timeline and Recorder commands depend on the corresponding Unity packages.

Sign in to GitHub with access to this private repository. Setup v1.2.0 is unsigned. Compare `Get-FileHash .\UnityPilot-Setup.exe` with [SHA256SUMS](https://github.com/jhi-sys/UnityPilot/releases/download/v1.2.0/SHA256SUMS) before running it.

## Install

1. **Once per Windows user**, open [Setup](https://github.com/jhi-sys/UnityPilot/releases/download/v1.2.0/UnityPilot-Setup.exe) and choose English. Move with ↑↓, select with Enter, and go back with Esc. Select **Install / repair**. Codex skill registration and a Start menu shortcut are optional. This step leaves project files, PATH, MCP settings and AGENTS.md untouched.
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

## First check

In the same shell, set the path to the open project. Start in Edit Mode.

```powershell
$project = 'D:\Game'
$smoke = '{"seconds":5,"failOn":"error","history":256}'
& $u --project $project verify
if ($LASTEXITCODE -eq 0) {
    $smoke | & $u --project $project run - --capture-on-fail "$project\Temp\failure.png"
}
```

This checks compilation and watches for runtime errors for five seconds. To verify gameplay, add explicit [assertions and input hooks](../skills/unitypilot/references/runtime.md). Use `watch` to observe an existing Play Mode session without stopping it.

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

## Remove or restore

- **Stop local bridge** stops the current listener. **Start on launch** is shared by all projects.
- Close the target and select **Remove from project**. Preview the scope and confirm. Select the previous local package option to undo a switch. With a direct code dependency, resolve the listed references first. The manager keeps source files, recordings, reports and other projects. Only confirmed project credentials are eligible for cleanup.
- For trusted projects, **Verify removal in Unity** runs a fresh batch Editor and checks the package lock and compiler log. Until then the result is pending. Backups live under `%LOCALAPPDATA%\UnityPilot\managed\backups`.
- To uninstall shared files, detach projects and close the installed manager. Open the downloaded **UnityPilot-Setup.exe → Remove user install**. Review references and modified files. Check unregistered projects manually. Backups and user data stay.

## Shared projects and portable installs

- For an open project, select **Install package from disk** in Unity Package Manager and choose `Packages/dev.unitypilot.bridge/package.json`. Keep the package at that path.
- For team projects, keep machine-specific paths out of source control. Install the user tools, skip local project registration and pin Standard using **Install package from git URL** with repository read access.

```text
https://github.com/jhi-sys/UnityPilot.git?path=/Packages/dev.unitypilot.bridge#v1.2.0
```

- Running `.\unitypilot.exe install --codex` **outside a Unity project** sets up the user distribution and skill. Confirm the returned `scope` is `codex_only`.
- For a portable installation, omit `--codex` and keep the extracted directory in place. Optionally use `.\Install-CodexSkill.ps1` to point Codex at that executable.

## Local access and builds

The Editor bridge listens on loopback. Keep the files in `%LOCALAPPDATA%\UnityPilot` private. Use **Tools → UnityPilot** to stop the bridge or change startup behavior. Full can execute arbitrary C# with Editor privileges. Only run trusted code. The observer assembly is excluded from non-development Player builds.

[Input recording and replay](upstream/input-tools.md) · [Upstream tools](upstream/tools.md) · [JSON definitions](upstream/defined-tools.md)
