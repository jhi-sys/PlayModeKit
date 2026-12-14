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

**Read 64 local X coordinates in 18.57 ms.** In the same scene, RAVE took **57% less time** than a connected isuzu MCP client. Codex can request all 64 properties in a single CLI command.

| Tool | Calls | Median |
|---|---|---:|
| **RAVE** | 1 batch | **18.57 ms** |
| isuzu MCP | 64 reads | 43.17 ms |
| Unity MCP | 1 batch | 7.00 s |

Windows x64 · Unity 6000.6.10f1 · 12 trials. Official Unity MCP read Transform properties and returned position vectors. RAVE and isuzu read X only. Connected MCP clients were faster for a single status check. [Method and data](docs/comparison.en.md)

On the next edit, Codex can request just the scene changes with `query --since` and [rerun the same Play Mode checks](docs/verification.md#reproduce-the-double-input). A failed check returns the failing step and actual values. No separate MCP server setup is required.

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
