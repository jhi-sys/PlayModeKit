# RAVE v1.9.1 setup and first check

[English README](../README.en.md) · [한국어](setup.md) · [Command-line setup for agents](agent-setup.md) · [Runtime plans](../skills/rave/references/runtime.md) · [Extend the Editor](extensions.md)

Windows x64 packages include the Rust executables. The Unity package declares 2022.3 as its minimum. Editor and Player tests used 6000.6.10f1. Unity Package Manager resolves Newtonsoft JSON. Test, uGUI, Timeline and Recorder commands depend on the corresponding Unity packages.

Public downloads require no GitHub account. Setup v1.9.1 is unsigned. Compare `Get-FileHash .\RAVE-Setup.exe` with [SHA256SUMS](https://github.com/zb2b/RAVE/releases/download/v1.9.1/SHA256SUMS) before running it.

## Install

1. **Once per Windows user**, open [Setup](https://github.com/zb2b/RAVE/releases/download/v1.9.1/RAVE-Setup.exe) and choose English. Move with ↑↓, select with Enter, and go back with Esc. Use Space to toggle options and select **Install for this user**. Codex skill registration and a Start menu shortcut are optional. This step leaves project files, PATH, MCP settings and AGENTS.md untouched.
2. **For each project**, save and close it. Open **RAVE** from Start. Pick the exact path or use **Add project** to drop a folder or paste its path. Choose **Install bridge → Personal project (Core) → Apply**. Choose Extended only for trusted code. Changing editions affects just this project. Review absolute `file:` paths before committing a manifest.
3. Choose **Open Unity and check** or open it later through Unity Hub. After compilation, use **Tools → RAVE → Check connection** in Unity. You can also use **Check live connection** in the manager. The launch option expects the exact version in the default Hub location.
4. Start a fresh Codex session in the project and ask `$rave` for the current project's path, Editor PID, edition and Play Mode state. The skill indicator only reports its installation. Multiple sessions may target the same project. Serialize changes and Play Mode control.

![The manager shows the installed version and connection status for each project](images/manager-en.png)

```powershell
$project = 'D:\Game'
$u = "$env:LOCALAPPDATA\Programs\RAVE\rave.exe"
& $u projects --discover
& $u projects --installed
& $u --project $project health --check
```

Check the path and `verified`. This confirms the authenticated Editor and main thread responded, without starting Play Mode. When offline, inspect `error.local`.

## Missing bridge and an old record

After removing a package in Unity, you may see **Missing · record kept** in RAVE. The previous local edition and version appear under **Previous**. Save and close the project, then press `R` in the manager.

![Recovery options for a sample project previously on v1.6.3](images/recovery-en.png)

- **Reinstall Core** backs up the current `Packages/manifest.json` and writes a local dependency. Choose **Reinstall Extended** only for trusted C# execution. Then select **Open Unity and check**.
- **Archive old record** moves just the registration into `%LOCALAPPDATA%\UnityPilot\managed\retired`. Project files, installed packages and backups stay intact. After archiving, you can also choose a team Git install.
- **Show details** explains the state without changing it. Press Esc to go back.

If the manifest still points to a broken path, a Git package or an embedded package, check its source in Unity Package Manager first.

## Upgrading an existing project

In v1.7.0 **Standard became Core** and **Full became Extended**. One `RAVE-Setup.exe` includes both. Updating the user installation leaves projects untouched. Follow the steps below to keep each project's edition. Team Git installs use Core. The package ID stays `dev.unitypilot.bridge`.

**Coming from PlayModeKit or UnityPilot?** Choose **Install for this user** first. Start a new Codex session with `$rave`. Setup keeps the old CLI, skill and package folders separate. Keep them for rollback. RAVE installs into `%LOCALAPPDATA%\Programs\RAVE`. The manager lists previous installations whose executable matches its recorded hash. Projects pinned to an older managed package still need its matching CLI. Update team projects separately using the Git URL below. Setup leaves Git dependencies alone. The package ID `dev.unitypilot.bridge`, C# assembly names and shared state directory retain their original names for compatibility.

1. Download the [latest Setup](https://github.com/zb2b/RAVE/releases/latest) and select **Update or repair**. The dashboard compares local versions with this download. It does not poll GitHub.
2. Check the CLI and Codex skill separately. **Other CLI** can indicate a portable install. Setup can relink an unchanged skill whose original distribution still matches. It preserves customized files. **Apply changes** updates the selected user tools and leaves project dependencies alone.
3. Search by name or path with `/`. The list combines managed records, running Editors, Unity Hub, the current directory and recently selected folders. Use **Add project** if yours is missing.
4. Save and close the target in Unity. Press `R` to refresh. Select **Update · keep edition**, check the path and version (for example `Extended 1.0.0 → Extended 1.9.1`), move from **Cancel** to **Update** and press Enter. Manage Git, registry and embedded packages in Unity.
5. Choose **Open Unity and check**. A detected Editor can still be loading. **Check live connection** verifies a round trip. Reopen the project if the loaded version differs from disk. To undo a switch, close Unity and choose **Restore previous package**. Keep the previous folder intact. Restored versions may need their matching CLI.

Use **Register existing package** to record a matching local install without changing the manifest. **Transfer previous record** is available for a moved project when the previous path is missing and the manifest matches. Review damaged records with `W`.

Use ↑↓ or `j/k` to navigate and PgUp/PgDn for long descriptions. Under **Settings and help**, choose **Language · 언어** to switch languages. The manager saves this preference and up to 32 recent paths in `%LOCALAPPDATA%\UnityPilot\managed\menu.json`. Set `NO_COLOR` to disable color.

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

This checks compilation and watches for runtime errors for five seconds. To verify gameplay, add explicit [assertions and input hooks](../skills/rave/references/runtime.md). Use `watch` to observe an existing Play Mode session without stopping it.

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
- To uninstall shared files, detach projects and close the installed manager. Open the downloaded **RAVE-Setup.exe → Settings and help → Remove user installation**. Review references and modified files. Check unregistered projects manually. Backups and user data stay.

## Shared projects and portable installs

- For an open project, select **Install package from disk** in Unity Package Manager and choose `Packages/dev.unitypilot.bridge/package.json`. Keep the package at that path.
- Install Git on each machine. With Unity closed, one teammate chooses **Install bridge → Team project (Core · Git) → Apply**. This writes a pinned URL to an unconfigured project. An existing dependency is preserved. Remove a personal installation before switching.
- Reopen Unity, wait for package resolution and compilation, then select **Check live connection**. Review and commit `Packages/manifest.json` and `Packages/packages-lock.json` together. Other teammates only need their own user setup. Update or remove the dependency in Unity Package Manager and commit both files again.
- If the project uses the previous repository URL, switch to the URL below on your next update. To keep the installed version, retain the existing tag after `#`. Verify the resolved version in Unity and commit both files together.
- For manual installation use **Install package from git URL** with this address. Git installs provide Core only.

```text
https://github.com/zb2b/RAVE.git?path=/Packages/dev.unitypilot.bridge#v1.9.1
```

- From the extracted ZIP, run `.\rave.exe install --global --codex` to install that edition and the skill for the current user. Check for `result.scope` set to `global`. Project files stay untouched.
- For a portable installation, omit `--codex` and keep the extracted directory in place. Optionally use `.\Install-CodexSkill.ps1` to point Codex at that executable.

## Local access and builds

The Editor bridge listens on loopback. Keep the files in `%LOCALAPPDATA%\UnityPilot` private. Use **Tools → RAVE** to stop the bridge or change startup behavior. Extended can execute arbitrary C# with Editor privileges. Only run trusted code. The observer assembly is excluded from non-development Player builds.

[Input recording and replay](upstream/input-tools.md) · [Upstream tools](upstream/tools.md) · [JSON definitions](upstream/defined-tools.md)

## Optional project instructions for AGENTS.md

Setup leaves `AGENTS.md` untouched. Pick the lines that fit your team's workflow.

```markdown
## Unity development

- Use the rave skill for Unity Editor operations.
- Confirm the project path and current state before editing.
- Preserve Play Mode sessions started by the user.
- Report failed assertions, new errors and anything left unverified separately.
```
