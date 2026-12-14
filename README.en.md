<div align="center">

# UnityPilot

**Edit Unity scenes from Codex CLI and check what actually happens in Play Mode.**

[![Release v1.3.0](https://img.shields.io/badge/release-v1.3.0-2563eb)](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.3.0)
![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4)
[![Tested on Unity 6000.6.10f1](https://img.shields.io/badge/tested_on-Unity_6000.6.10f1-333333)](docs/verification.md)
[![License MIT](https://img.shields.io/badge/license-MIT-16805e)](LICENSE)

**[Download Windows Setup](https://github.com/jhi-sys/UnityPilot/releases/download/v1.3.0/UnityPilot-Setup.exe)** · [Quick start](#quick-start) · [Compare tools](#which-tool-fits) · [한국어](README.md)

</div>

> `$unitypilot` Watch my current Play Mode session for ten seconds. Report any new exceptions with their stacks. Leave the game running.

Use `watch` to observe a session you started. Use `run` to start a test, evaluate conditions and capture the screen on failure. Save the steps as JSON to repeat the same check after the next edit.

## Quick start

![UnityPilot showing an available update for Full 1.0.0 and an up-to-date Standard project](docs/images/manager-en.png)

**Upgrading an existing installation?** Open the [new Setup](https://github.com/jhi-sys/UnityPilot/releases/download/v1.3.0/UnityPilot-Setup.exe) and select **Update user setup → Apply changes**. Search with `/`. Save and close the project in Unity, press `R` and choose **Update · keep edition**. [Upgrade from 1.0.0 or restore your previous package](docs/setup.en.md#upgrading-an-existing-project)

1. **Once per user**, open [UnityPilot-Setup.exe](https://github.com/jhi-sys/UnityPilot/releases/download/v1.3.0/UnityPilot-Setup.exe). Choose **English → Install for this user** with ↑↓ and Enter. The Codex skill and Start menu shortcut are selected by default.
2. **For each project**, save and close it. Open **UnityPilot** from Start. Pick your project or choose **Add project**. Select **Install bridge → Standard → Apply**.
3. **Check the connection.** Open the project in Unity. Once compilation finishes, choose **Tools → UnityPilot → Check connection**. Confirm the path and Editor PID.
4. **Start a fresh Codex session in the project directory** and paste this request.

```text
$unitypilot Check the current project path and Editor PID.
In Edit Mode, verify compilation and, if it passes, play for five seconds.
Save logs and a screenshot on failure. If the game is already running, leave it running.
```

Start with **Standard** for editing, tests and runtime checks. Choose **Full** to run trusted C# snippets directly in the Editor. Setup includes both editions.

[Setup guide](docs/setup.en.md) · [Shared projects and Git](docs/setup.en.md#shared-projects-and-portable-installs) · [Remove or restore](docs/setup.en.md#remove-or-restore) · [SHA-256](https://github.com/jhi-sys/UnityPilot/releases/download/v1.3.0/SHA256SUMS)

## Which tool fits?

| Your main task | Start with | Trade-off |
|---|---|---|
| Repeat a gameplay check after a Codex edit | **UnityPilot** | Keep actions, deadlines, assertions and failure evidence in one plan. The release targets Windows x64 and needs a bridge in each project. |
| Manage Editor versions, modules and CI builds | **[Unity CLI and official MCP](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli)** | Unity supplies the management commands and the Pipeline integration. Driving the Editor through Pipeline needs Unity 6 or later. |
| Edit from several MCP clients, macOS or Linux | **[isuzu-shiranui/UnityMCP](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md)** | The Editor hosts MCP directly and a native CLI is available. If you already use its MCP connection, latency alone is a weak reason to migrate. |

### How long does a status check take?

We read **Play Mode and compilation state** in the same Unity 6000.6.10f1 Editor on Windows x64. Timings are medians of 180 calls each. Sizes cover the CLI executable alone.

This comparison uses the v1.2.0 benchmark. See the [v1.3.0 verification results](docs/verification.md) for the current release.

| Metric | UnityPilot 1.2.0 | isuzu 4.4.2 | Unity CLI 1.3.0 |
|---|---:|---:|---:|
| New CLI process per call | **14.24 ms** | 23.59 ms | 572.35 ms |
| Initialized MCP client | 0.609 ms | 0.605 ms | 3.333 ms |
| CLI executable | **0.89 MB** | 6.98 MB | 50.67 MB |

For a shell command, UnityPilot took **about 40% less time** than isuzu. With initialized MCP clients, the two medians differed by 0.004 ms. Unity's official status command returns more Editor information. These measurements exclude builds, model latency and token costs.

[Method and trade-offs](docs/comparison.en.md) · [All samples](docs/results/comparison.json) · [Reproduce](tests/compare/README.md)

## What can you verify?

| Question | Check |
|---|---|
| Did the movement event arrive within 0.5 seconds? | [Movement plan](examples/probe.json) checks event order, displacement from a baseline and the action count. |
| Did a button actually change state? | [uGUI plan](examples/click.json) requires `pressed` to become true within one second of the click. |
| Can I undo a bulk edit? | Preview the [100-cube grid](examples/grid.json) and apply it as one Undo group. |
| Which assets refer to a prefab while Unity is closed? | Use `graph refs` to find GUID references in files. See [CLI examples](docs/setup.en.md#first-check). |

The runtime examples target the test scene. Adapt [watch paths and input hooks](skills/unitypilot/references/runtime.md) to your own game. The observer stays out of non-development Player builds.

## Docs and downloads

- **Codex** · [Skill](skills/unitypilot/SKILL.md) · [Setup and CLI examples](docs/setup.en.md) · [Add a project tool](docs/extensions.md)
- **Verification** · [Runtime plans](skills/unitypilot/references/runtime.md) · [47 Standard checks](docs/results/standard-1.3.0.json) · [43 Full checks](docs/results/full-1.3.0.json) · [Build and tests, Korean](docs/verification.md#소스에서-재현)
- **Portable** · [Standard ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.3.0/UnityPilot-win-x64.zip) · [Full ZIP](https://github.com/jhi-sys/UnityPilot/releases/download/v1.3.0/UnityPilot-Full-win-x64.zip) · [Releases](https://github.com/jhi-sys/UnityPilot/releases/tag/v1.3.0)

<details>
<summary>Optional project instructions for AGENTS.md</summary>

Setup leaves `AGENTS.md` untouched. Add the lines that fit your project's existing rules.

```markdown
## Unity development

- Use the unitypilot skill for Unity Editor operations.
- Confirm the project path and inspect the current state before editing.
- Verify compilation and test the changed behavior in Play Mode.
- Preserve Play Mode sessions started by the user.
- Report failed assertions, new errors and anything left unverified.
```

</details>

---

UnityPilot is an independent project with a Rust CLI and runtime observer. Its C# Editor bridge is derived from [UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md). [MIT](LICENSE) · [Origin and modifications](NOTICE.md) · [Dependency licenses](THIRD_PARTY.md)
