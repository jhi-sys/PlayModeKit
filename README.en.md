<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Codex CLI tools for the Unity Editor">
</h1>

<p align="center">
  <strong>Batch Unity edits and verify gameplay with Codex CLI.</strong>
</p>
<p align="center">
  <a href="docs/agent-setup.md"><strong>Agent setup</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe">Setup.exe</a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.2">v1.6.2</a> ·
  <a href="README.md">한국어</a>
</p>

## When to choose RAVE over Unity MCP

Choose RAVE when you want Codex to **edit in bulk, review only the changes and replay gameplay checks**. Reuse the same plans without configuring a separate MCP server.

| Tool | Read 64 positions | Create 100 cubes |
|---|---:|---:|
| **RAVE** | **18.57 ms** | 76.23 ms |
| isuzu MCP | 43.17 ms | 355.38 ms |
| Unity MCP | 7.00 s | **52.53 ms** |

RAVE took **57% less time** to read and **79% less time** to create than isuzu MCP. Official Unity MCP created the grid fastest. Both connected MCP clients were faster for one status check.

**Smaller commands for repeated edits.** RAVE uses `repeat` and `grid` to lay out 100 cubes in a 10×10 grid. JSON arguments totaled **137 B** for RAVE, 960 B for Unity MCP and 6,790 B for isuzu MCP.

Windows x64 · Unity 6000.6.10f1 · medians of 12 trials per task. Official Unity MCP returned position vectors. The others returned X only. [Method and data](docs/comparison.en.md)

### What we tested in RAVE

- **Read just the changes.** With one of 100 cubes disabled, `query --since` cut the response size by **97%**, [from 15,262 B to 422 B](docs/results/grid-1.6.2.json).
- **Protect work in progress.** When a checked value changed after preview, `apply` with `expect` [stopped before the first write](docs/verification.md#edit-and-runtime-checks).
- **Verify gameplay.** In [three minutes of Play Mode](docs/results/stream-1.6.2.json), `watch` received 20,924 changes with no sequence gaps. `--strict-evidence` fails the check if stream data goes missing.
- **Test a development build.** RAVE verified movement and caught an injected error in a Windows development build. [The non-development build excluded the observer DLL.](docs/verification.md#edit-and-runtime-checks)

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

**Standard** handles scene edits and Play Mode checks. Choose **Full** to run trusted C# snippets directly in the Editor. Both include a 973 KiB Rust CLI and require no additional language runtime.

[Setup and updates](docs/setup.en.md) · [Compare Unity MCP and isuzu UnityMCP](docs/comparison.en.md) · [Runtime checks](skills/rave/references/runtime.md) · [Codex skill](skills/rave/SKILL.md) · [AGENTS.md example](docs/setup.en.md#optional-project-instructions-for-agentsmd) · [Contribute](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP bridge credits](NOTICE.md) · [Security](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
