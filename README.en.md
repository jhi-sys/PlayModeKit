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
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="#rave-core-and-rave-extended">Editions</a> ·
  <a href="docs/comparison.en.md">Benchmarks</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.9.0">v1.9.0</a> ·
  <a href="README.md">한국어</a>
</p>

## RAVE vs Unity MCP vs direct C#

**Read 64 X coordinates in 13.68 ms. Place 100 cubes in 40.63 ms.** RAVE runs one command per task against the open Editor. It needs no separate MCP server, daemon or scripting runtime.

<picture>
  <source media="(max-width: 660px)" srcset="docs/images/rave-metrics-mobile.svg">
  <img src="docs/images/rave-metrics.svg" width="100%" alt="RAVE / Unity MCP / isuzu MCP · 64 X (ms) 13.68 / 6661.98 / 47.53 · 100 cubes (ms) 40.63 / 50.10 / 341.80 · Play Mode (ms) 10.13 / 2.92 / 0.57 · Direct C# with Unity launch 6.31 s / 6.41 s">
</picture>

Grid creation took **18.9% less time** than Unity MCP and **88.1% less** than isuzu. Each chart has its own scale. The `//` mark clips the read bar at 60 ms.

- **RAVE** for repeated scene work. A single `batch` reads the same property across objects. `apply` groups edits for Undo. `verify --plan` checks compilation, tests and gameplay and returns a verdict with evidence.
- **Connected MCP** for quick status checks. Both MCP clients answered the single Play Mode question faster. RAVE includes a fresh process launch in every measurement.
- **Direct C#** for a specialized script you already have. The agent-written code alone took **0.76 ms** to read and **4.24 ms** to create. Running it from a shell with a separate Unity launch took **6.31 s** and **6.41 s**. This workflow needs neither RAVE nor MCP.

Windows x64 · Unity 6000.6.10f1 · medians of 12 live trials per scene task, 30 status checks and 6 standalone runs per task. Unity MCP returned position vectors via `job_batch`. RAVE and isuzu requested X only. The timer excludes model inference and code generation. [Methods and raw data](docs/comparison.en.md)

**New in v1.9** · With 3,000 extra scene roots before the targets, 64 shared-property reads fell from **76.99 to 16.05 ms** versus v1.8.0. [See the 24-trial comparison](docs/verification.md). Use `query --component Enemy --where "health <= 0" --active true` to find active enemies with no health in one request. Replace the example component and property with yours.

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

**Start with Core.** Both editions use the same Rust CLI. Choose Extended only when you need to compile and run C# on demand inside the Unity Editor.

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
| Download v1.9.0 ZIP | [Core ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/RAVE-Core-win-x64.zip) | [Extended ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/RAVE-Extended-win-x64.zip) |

[SHA-256 checksums](https://github.com/jhi-sys/RAVE/releases/download/v1.9.0/SHA256SUMS) · [Upgrade an existing project](docs/setup.en.md#upgrading-an-existing-project)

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
