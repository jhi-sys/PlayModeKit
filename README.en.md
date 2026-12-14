<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE for the Unity Editor">
</h1>

<p align="center">
  <strong>Rust-powered Automation, Verification &amp; Editing</strong><br>
  <a href="README.md">한국어</a> · <strong>English</strong> &nbsp; / &nbsp;
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.0/RAVE-Setup.exe"><strong>Download for Windows ↓</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.0">v1.6.0</a> · <a href="LICENSE">MIT</a>
</p>

**RAVE** lets Codex CLI edit a scene in the Unity Editor and test the change in Play Mode. Check which event fired after an input, how long it took, and whether the game state changed as expected.

> `$rave Watch my current Play Mode session for 10 seconds. Show the stack trace for the first new exception, if any. Leave the game running.`

**PlayModeKit is now RAVE.** Starting with v1.6.0, use `rave.exe` and `$rave`. If you already use PlayModeKit, [install RAVE once and upgrade each project](docs/setup.en.md#upgrading-an-existing-project) when ready. Each project keeps its existing package until you update it.

[Quick start](#quick-start) · [Gameplay checks](#gameplay-checks) · [Performance](#performance) · [Compare tools](#compare-tools) · [Docs](#docs)

## Quick start

**Windows x64.** The binaries run without Rust, Python or Node.js. The package declares Unity Editor 2022.3 as its minimum. We tested on 6000.6.10f1.

1. **Install once per user.** Open [RAVE-Setup.exe](https://github.com/jhi-sys/RAVE/releases/download/v1.6.0/RAVE-Setup.exe) and choose **English → Install for this user**. The Codex skill and Start menu shortcut are selected by default. Setup is unsigned. [Check its SHA-256](docs/setup.en.md) before running it.
2. **Connect each project.** Save your work and close the target project. Open **RAVE** from Start. Press `/` to search or drop a folder into **Add project**. Choose **Install bridge → Personal project (Standard) → Apply**. For shared projects use the [Git setup](docs/setup.en.md#shared-projects-and-portable-installs).
3. **Verify the connection.** Choose **Open Unity and check**. After compilation, open **Tools → RAVE → Check connection** in the Editor. Confirm the project path and Editor PID.

Repeat steps 2 and 3 for each additional project. Multiple Codex sessions can connect to one project. Use one session at a time for edits and Play Mode control.

The installed skill calls `rave.exe` by its absolute path. Setup leaves PATH unchanged so you can keep other tools named `rave`.

Open a **new Codex session** in the project folder and try this read-only request.

```text
$rave Check this project's connection. Report the project path, Editor PID,
edition and Play Mode state. Leave the project and Play Mode state unchanged.
```

<details>
<summary>Check directly from PowerShell</summary>

From the project root, look for `verified` set to `true`. This confirms that authentication succeeded and the Editor main thread responded.

```powershell
$u = "$env:LOCALAPPDATA\Programs\RAVE\rave.exe"
& $u --project "$PWD" health --check
```

If the game is already playing, watch its logs for 10 seconds and leave it running.

```powershell
& $u --project "$PWD" watch --seconds 10 --strict-evidence
```

</details>

<details>
<summary>See the installer and choose an edition</summary>

![Manager showing project versions and connection status](docs/images/manager-en.png)

Project names and paths in this example are illustrative.

**Standard** covers editing, tests and runtime checks. Choose **Full** only when you need to run trusted C# snippets in the Editor.

[Upgrade](docs/setup.en.md#upgrading-an-existing-project) · [Remove or restore](docs/setup.en.md#remove-or-restore) · [Standard ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.6.0/RAVE-win-x64.zip) · [Full ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.6.0/RAVE-Full-win-x64.zip)

</details>

## Gameplay checks

Use `watch` for a game that is already running. Start from Edit Mode with `run` to repeat a scenario. By default, `run` stops the session it started. Save the checks in a JSON file to rerun them after each edit and capture logs and a screenshot on failure.

| Question | What the check verifies |
|---|---|
| [Did one move input trigger one action?](examples/probe.json) | `moved` arrives within 0.5 s of calling `advance`, X increases by at least 2, and the action count is 1. |
| [Did a click change the UI?](examples/click.json) | `pressed` becomes `true` within 1 s of clicking the uGUI button. |
| [Did someone edit this value?](docs/cli.md#일괄-편집) | An optional `expect` condition stops `apply` before its first write if a serialized value has changed. |

The first two examples use the [test fixture](tests/fixture). [Connect your own fields and input handlers](skills/rave/references/runtime.md) to check gameplay in your project. The `advance` call invokes a registered game hook and leaves keyboard input untested. An error-free log alone cannot establish that a move or click worked. The observer assembly stays out of non-development Player builds.

Use `--stream` to report the outcome of a check separately from missing events. Add `--strict-evidence` when a gap must fail the check. In a [10-minute PlayModeKit v1.5.0 test](docs/results/performance-1.5.0.json) with four changing values sampled at up to 30 Hz, the CLI received all **70,040 events**.

## Performance

**RAVE v1.6.0** returned Editor status in a median **10.00 ms** on [Standard](docs/results/standard-1.6.0.json) and **9.82 ms** on [Full](docs/results/full-1.6.0.json). Each run launched the CLI 30 times against the same fixture. These runs do not establish a speed difference between editions.

The table below compares two earlier PlayModeKit versions. We measured medians on Windows x64 using Standard, an isolated test scene and synthetic assets. The cached reverse lookup took **about 87% less time**.

| Workload | v1.4.0 | v1.5.0 |
|---|---:|---:|
| Total Editor GC allocation while watching one changing integer under 32 aliases every frame | 74,389 B/frame | **8,597 B/frame** |
| Cached reverse references across 5,000 assets | 338.75 ms | **42.89 ms** |
| 30 reads of one scene property in a `batch` | 25.39 ms | **13.36 ms** |

Streaming was off for the GC test. Both versions of the CLI used the same v1.5.0 bridge for `batch`. High-frequency streaming can increase frame time. These measurements exclude first-time indexing and do not predict game FPS.

[Test conditions and data](docs/results/performance-1.5.0.json) · [67 Standard checks](docs/results/standard-1.6.0.json) · [63 Full checks](docs/results/full-1.6.0.json) · [Reproduction notes in Korean](docs/verification.md)

## Compare tools

| Primary task | Start with |
|---|---|
| Edit scenes with Codex and repeat checks for input, events and game state | **RAVE** · Windows CLI, a local bridge per project and optional HTTP MCP |
| Manage Editor versions, modules, project creation and CI builds | [Official Unity CLI and MCP](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli) · Pipeline integration |
| Edit from several MCP clients or use macOS or Linux | [isuzu UnityMCP](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md) · in-Editor MCP server and native CLI |

In an [earlier comparison](docs/comparison.en.md), starting a CLI for each status read took a median of 14.24 ms with UnityPilot 1.2.0, 23.59 ms with isuzu 4.4.2 and 572.35 ms with Unity CLI 1.3.0. With initialized MCP connections the first two differed by 0.004 ms. UnityPilot was the previous name of this project. The official command returned more information.

## Docs

[Installation and CLI examples](docs/setup.en.md) · [Runtime checks](skills/rave/references/runtime.md) · [Codex skill](skills/rave/SKILL.md) · [Custom tools](docs/extensions.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

<details>
<summary>Optional project instructions for AGENTS.md</summary>

Setup leaves `AGENTS.md` untouched. Pick the lines that fit your team's workflow.

```markdown
## Unity development

- Use the rave skill for Unity Editor operations.
- Confirm the project path and current state before editing.
- Preserve Play Mode sessions started by the user.
- Report failed assertions, new errors and anything left unverified separately.
```

</details>

---

RAVE is an independent project combining a Rust CLI and runtime observer with a C# bridge derived from [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md). [MIT](LICENSE) · [Origin and changes](NOTICE.md) · [Dependency licenses](THIRD_PARTY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
