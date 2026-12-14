<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Codex CLI tools for the Unity Editor">
</h1>

<p align="center">
  <strong>Smaller commands. Less context. Verified&nbsp;results.</strong><br>
  A Rust CLI for AI agents to edit Unity scenes and verify gameplay.
</p>
<p align="center">
  <a href="#quick-start"><strong>Quick start</strong></a> ·
  <a href="docs/agent-setup.md">Agent setup</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.3/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="docs/comparison.en.md">Benchmarks</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.3">v1.6.3</a> ·
  <a href="README.md">한국어</a>
</p>

<p align="center">
  <picture>
    <source media="(max-width: 660px)" srcset="docs/images/rave-metrics-mobile.svg">
    <img src="docs/images/rave-metrics.svg" width="100%" alt="973 KiB Rust CLI, 6.16 ms median version check, 97.2% smaller scene reply and 20,924 events in 3 minutes.">
  </picture>
</p>

## Why RAVE?

- **Run on demand.** No extra runtime or separate MCP server setup. The [973 KiB Rust CLI](docs/results/standard-1.6.3.json) ran `rave --version` in 6.16 ms (median of 30 launches on Windows x64).
- **Read only the changes.** With one of 100 cubes disabled, `query --since` cut the reply [from 15,262 B to 422 B](docs/results/grid-1.6.3.json). Agents can act on JSON results and exit codes.
- **Verify gameplay.** On v1.6.2, `watch` received [20,924 changes in three minutes](docs/results/stream-1.6.2.json) with no sequence gaps. `--strict-evidence` treats missing events as failures. We also verified movement and caught an injected error in a [Windows development build](docs/results/standard-1.6.3.json).
- **Undo a plan in one step.** Preview with `apply --dry-run`. If a value guarded by `expect` changes, RAVE stops before the first write. A failure during the edit [rolls back only that plan](docs/verification.md).

## RAVE vs Unity MCP

| Tool | Create 100 cubes | Read 64 positions |
|---|---:|---:|
| **RAVE** | **40.13 ms** | **17.66 ms** |
| Unity MCP | 45.79 ms | 7.02 s |
| isuzu MCP | 305.85 ms | 44.26 ms |

With `repeat` and `grid`, the 10×10 layout took **137 B** of JSON arguments in RAVE, 960 B in official Unity MCP and 6,790 B in isuzu MCP. On this grid, RAVE took **12.4% less time** than Unity MCP and **86.9% less** than isuzu.

Reading 64 positions took **60.1% less time** than isuzu. Both connected MCP clients were faster for a single status check. For position reads, official Unity MCP returned vectors while the others returned X only.

Windows x64 · Unity 6000.6.10f1 · RAVE v1.6.3 · Medians of 24 grid trials and 12 read trials · [Method and data](docs/comparison.en.md) · [40.6% less grid time than v1.6.2](docs/verification.md)

## Quick start

**Give Codex CLI the repository link.** Open a personal Unity project folder on Windows x64 and paste this request. You can start before the `$rave` skill is installed.

```text
https://github.com/jhi-sys/RAVE
Follow docs/agent-setup.md to
install RAVE Standard for this
project from the command line.
Check the Codex skill and the
Unity connection separately.
```

The [agent setup guide](docs/agent-setup.md) uses the Standard ZIP, checks its SHA-256 digest and skips the interactive Windows installer.

1. **Once per user** — From the extracted ZIP, run `.\rave.exe install --global --codex` to install the CLI and skill. Other agents can omit `--codex`.
2. **Once per project** — Run `projects --discover` first. If the bridge is missing, save and close the project. Use `install --edition standard` for a personal project or `install --team` for a [shared project](docs/setup.en.md#shared-projects-and-portable-installs).
3. **Verify the connection** — Reopen Unity and wait for compilation. Run `health --check` and confirm the expected project path and `result.verified` set to `true`.

For a keyboard menu, use [Windows Setup](docs/setup.en.md#install). Once installed, start a fresh Codex session and try this while the game is running.

> `$rave Watch logs for 10 seconds. Show the stack trace of any new exception and leave the game running.`

## Standard and Full

**Standard** handles scene edits and Play Mode checks. Choose **Full** to run trusted C# snippets directly in the Editor.

[Setup and updates](docs/setup.en.md) · [Compare Unity MCP and isuzu UnityMCP](docs/comparison.en.md) · [Runtime checks](skills/rave/references/runtime.md) · [Codex skill](skills/rave/SKILL.md) · [AGENTS.md example](docs/setup.en.md#optional-project-instructions-for-agentsmd) · [Contribute](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP bridge credits](NOTICE.md) · [Security](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
