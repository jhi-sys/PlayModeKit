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
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.8.0/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="#rave-core-and-rave-extended">Editions</a> ·
  <a href="docs/comparison.en.md">Benchmarks</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.8.0">v1.8.0</a> ·
  <a href="README.md">한국어</a>
</p>

<p align="center">
  <picture>
    <source media="(max-width: 660px)" srcset="docs/images/rave-metrics-mobile.svg">
    <img src="docs/images/rave-metrics.svg" width="100%" alt="1,002 KiB Rust CLI, 71.8% lower median time for a 257-call batch, 87.1% fewer I/O bytes for 64 coordinates, 21,188 events in three minutes.">
  </picture>
</p>

## Why RAVE?

- **Batch scene reads.** RAVE v1.8.0 groups consecutive reads around other calls. With a compile status check between two groups of reads, median time for 257 calls fell from **126.39 ms on v1.7.1 to 35.63 ms**.
- **Send less JSON.** Specify a shared property once in [`batch`](skills/rave/SKILL.md) to read 64 coordinates. Combined input and output dropped from **14,572 B to 1,886 B**. [Method and 60 samples](tests/compare/README.md)
- **Verify in one command.** `verify --plan` checks gameplay after compilation and optional tests pass. Use `--stream-out` to write live events to a file and return one verdict. A [three-minute run](docs/results/stream-1.8.0.json) recorded 21,188 events without gaps and returned 805 bytes on stdout.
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

No extra runtime or MCP server setup is required.

**Give Codex CLI the repository link.** Open a personal Unity project folder on Windows x64 and paste this request. You can start before the `$rave` skill is installed.

```text
https://github.com/jhi-sys/RAVE
Follow docs/agent-setup.md to
install RAVE Core for this
project from the command line.
Check the Codex skill and the
Unity connection separately.
```

The [agent setup guide](docs/agent-setup.md) uses the Core ZIP, checks its SHA-256 digest and skips the interactive Windows installer.

1. **Once per user** — From the extracted ZIP, run `.\rave.exe install --global --codex` to install the CLI and skill. Other agents can omit `--codex`.
2. **Once per project** — Run `projects --discover` first. If the bridge is missing, save and close the project. Use `install --edition core` for a personal project or `install --team` for a [shared project](docs/setup.en.md#shared-projects-and-portable-installs).
3. **Verify the connection** — Reopen Unity and wait for compilation. Run `health --check` and confirm the expected project path and `result.verified` set to `true`.

For a keyboard menu, use [Windows Setup](docs/setup.en.md#install). Once installed, start a fresh Codex session and try this while the game is running.

> `$rave Watch logs for 10 seconds. Show the stack trace of any new exception and leave the game running.`

## RAVE Core and RAVE Extended

**Start with Core.** In v1.7.0, Standard became Core and Full became Extended. Both editions use the same Rust CLI. Choose Extended only when you need to compile and run C# on demand inside the Unity Editor.

| Feature | Core | Extended |
|---|:---:|:---:|
| Rust CLI and Codex skill | ✅ | ✅ |
| Scene and component editing | ✅ | ✅ |
| Bulk edits and undo | ✅ | ✅ |
| Asset dependency analysis | ✅ | ✅ |
| Live logs and events | ✅ | ✅ |
| Play Mode checks, tests and builds | ✅ | ✅ |
| Custom tools compiled into the project | ✅ | ✅ |
| Team Git install (`--team`) | ✅ | — |
| Run C# snippets (`execute_code`) | — | ✅ |
| Run C# files as `script` tools | — | ✅ |
| Bundled Roslyn compiler | — | ✅ |
| Download v1.8.0 ZIP | [1.42 MiB](https://github.com/jhi-sys/RAVE/releases/download/v1.8.0/RAVE-Core-win-x64.zip) | [4.91 MiB](https://github.com/jhi-sys/RAVE/releases/download/v1.8.0/RAVE-Extended-win-x64.zip) |

[SHA-256 checksums](https://github.com/jhi-sys/RAVE/releases/download/v1.8.0/SHA256SUMS) · [Upgrade an existing project](docs/setup.en.md#upgrading-an-existing-project)

> **Extended runs C# with Unity Editor privileges.** Run only reviewed code in trusted projects. [Security guide](SECURITY.md)

<details>
<summary><strong>Examples and installation guidance for AI agents</strong></summary>

- **Core** — Use Codex to write game scripts, let Unity compile them, then edit scenes or track exceptions during play. Writing C# files does not require Extended.
- **Extended** — Call Unity Editor APIs directly from a snippet for a one-off data migration or a project-specific check that existing commands cannot express.
- **AI agents** — Use Core for new personal projects and `install --team` for [shared projects](docs/setup.en.md#shared-projects-and-portable-installs). Preserve each project’s edition [when updating](docs/setup.en.md#upgrading-an-existing-project). Explain why Extended is needed and confirm with the user before switching.

</details>

[Setup and updates](docs/setup.en.md) · [Compare Unity MCP and isuzu UnityMCP](docs/comparison.en.md) · [Runtime checks](skills/rave/references/runtime.md) · [Codex skill](skills/rave/SKILL.md) · [AGENTS.md example](docs/setup.en.md#optional-project-instructions-for-agentsmd) · [Contribute](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP bridge credits](NOTICE.md) · [Security](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
