# RAVE setup for AI agents

[한국어 README](../README.md) · [English README](../README.en.md) · [CLI](cli.md) · [Codex skill](../skills/rave/SKILL.md)

RAVE lets agents inspect and edit Unity scenes and verify gameplay. A **Rust CLI per Windows user** talks to a **C# bridge per Unity project**. Codex adds an optional skill. Other agents use the same CLI and JSON responses.

Use **Windows x64 PowerShell**. The Core ZIP needs no clone, build or Setup wizard. Use the installed executable's full path to avoid name collisions. Leave PATH, MCP settings and project `AGENTS.md` untouched.

**[Choose an edition](../README.en.md#rave-core-and-rave-extended).** Start with Core for new installations, including Git-based team installs. Preserve the current edition during updates. Writing game scripts does not require Extended. If the task needs `execute_code` or a `script` tool that compiles C# at invocation, explain the need and confirm with the user before installing Extended. Only run reviewed code in a trusted project.

In v1.7.0, Standard became Core and Full became Extended. Use `--edition core` or `--edition extended`. Old option values `standard` and `full` remain aliases. Read `core` and `extended` in discovery results since v1.7.0. Older project CLIs and bridges can still report the old names.

## 1. Check for an existing CLI

```powershell
$u = Join-Path $env:LOCALAPPDATA 'Programs\RAVE\rave.exe'
if (Test-Path -LiteralPath $u) { & $u --version }
```

If present, skip to step 3. Preserve working installations and customized skills. For version conflicts see [upgrades and recovery](setup.en.md#upgrading-an-existing-project).

## 2. Install Core for this user

For a new install, verify the release ZIP before extraction. **Omit `--codex` for other agents.**

```powershell
$ErrorActionPreference = 'Stop'
$base = 'https://github.com/jhi-sys/RAVE/releases/download/v1.9.0'
$work = Join-Path $env:TEMP ("rave-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$zip = Join-Path $work 'RAVE-Core-win-x64.zip'
Invoke-WebRequest -UseBasicParsing -Uri "$base/RAVE-Core-win-x64.zip" -OutFile $zip
$sums = Join-Path $work 'SHA256SUMS'
Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sums
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
if ((Get-Content -LiteralPath $sums -Encoding Ascii) -notcontains "$hash  RAVE-Core-win-x64.zip") {
    throw 'RAVE Core checksum mismatch'
}
Expand-Archive -LiteralPath $zip -DestinationPath $work
$bootstrap = Join-Path $work 'RAVE-Core-win-x64\rave.exe'
& $bootstrap install --global --codex
if ($LASTEXITCODE -ne 0) { throw 'User install failed' }
$u = Join-Path $env:LOCALAPPDATA 'Programs\RAVE\rave.exe'
& $u --version
```

Expect `result.scope` to be `global` and version `1.9.0`. This leaves project files untouched. Use the installed `$u` from here on. For a user-only install, check `& $u projects --discover` for CLI and skill status, then stop.

## 3. Inspect the requested Unity project

Replace the sample path with the root containing `Assets`, `Packages/manifest.json` and `ProjectSettings`. If unclear, list candidates with `& $u projects --discover` and confirm the target before writing. Restore `$u` and `$project` in new shells.

```powershell
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$u = Join-Path $env:LOCALAPPDATA 'Programs\RAVE\rave.exe'
$project = (Resolve-Path -LiteralPath 'D:\My Game').Path
$scan = & $u --project $project projects --discover | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or !$scan.ok) { throw 'Discovery failed' }
$row = $scan.result.projects[0]
$scan.result | ConvertTo-Json -Depth 6
```

- Check `system.cliVersion` and `system.editions.core`. For Codex, expect `system.skill.state` to be `installed` with a matching version. If only the skill is missing on a managed Core install, run `& $u install --global --codex` and check again.
- Confirm `$row.path`. If already attached, keep the existing package and go to step 5. For stale records, broken paths or conflicts, follow [recovery guidance](setup.en.md#missing-bridge-and-an-old-record). Avoid automatic `--replace`.
- Before adding a bridge, save and close the target in Unity and repeat discovery. Never force-close the Editor.

## 4. Attach one bridge

For a personal project, run this block after step 3. For a [shared project](setup.en.md#shared-projects-and-portable-installs), **substitute** `install --team --expect $row.revision` for `install --edition core --expect $row.revision`. The revision check rejects a stale plan.

```powershell
if ($row.state -ne 'missing' -or $row.open) { throw 'Review project state first' }
& $u --project $project install --edition core --expect $row.revision
if ($LASTEXITCODE -ne 0) { throw 'Bridge install failed' }
```

This adds `dev.unitypilot.bridge` to `Packages/manifest.json`. Personal installs use an absolute `file:` path that should stay local. Team installs pin the Core Git URL and require Git on each machine.

## 5. Verify the live Editor

Open the trusted project in its matching Unity Editor. Wait for package resolution and compilation, then run the following. A new Codex session is only needed to load the skill.

```powershell
$reply = & $u --project $project health --check | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or !$reply.ok -or $reply.result.verified -ne $true) {
    $reply.error
    throw 'Editor connection not verified'
}
$reply.result | Select-Object path, pid, cliVersion, bridgeVersion, edition, verified, status
```

Match the path, PID, bridge version and edition to the target. If offline after installation, report **installed, connection unverified**. If busy, wait for compilation and retry the check. Report CLI, skill, bridge and live connection separately, including changed files and any remaining step.

When the project uses v1.8.0 or later, prefer shared-property `batch` for multiple objects, `verify --plan` for combined checks, and `--stream-out` with a fresh path for long runtime checks. Older managed projects may delegate to their own CLI version.

On a verified 1.9+ bridge, `query --component Enemy --where "health <= 0" --active true --fields path,value` filters on one serialized numeric or boolean property. Replace the sample names with the actual component and property. Inspect `examined` and `next` before assuming the result is complete.

For the next task, use [`query`, `batch` and `apply --dry-run`](../skills/rave/SKILL.md) for scene work. Use [`run` from Edit Mode or `watch` during Play Mode](../skills/rave/references/runtime.md). Preserve any play session started by the user.
