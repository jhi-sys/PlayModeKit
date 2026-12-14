<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Codex CLI tools for the Unity Editor">
</h1>

<p align="center">
  <strong>Batch Unity edits and verify gameplay with Codex CLI.</strong>
</p>
<p align="center">
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe"><strong>↓ Windows Setup</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.2">v1.6.2 · ZIPs</a> ·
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

1. **Once per Windows user** — [Check the SHA-256 digest](docs/setup.en.md) of the unsigned [installer](https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe). Choose **English → Install for this user**. The Codex skill is selected by default.
2. **Once per project** — Save and close the project. Open **RAVE** from Start, select the project, then choose **Install bridge → Personal project (Standard) → Apply**. For shared projects, use the [Git install](docs/setup.en.md#shared-projects-and-portable-installs).
3. **Check the connection** — Reopen the project in Unity, wait for compilation, then select **Tools → RAVE → Check connection**.

Enter Play Mode and start a fresh Codex session in your project folder. You can watch logs without adding game code.

```text
$rave Watch logs for 10 seconds.
If a new exception occurs,
show its stack trace.
Leave the game running.
```

## Standard and Full

**Standard** handles scene edits and Play Mode checks. Choose **Full** to run trusted C# snippets directly in the Editor. Both include a 973 KiB Rust CLI and require no additional language runtime.

[Setup and updates](docs/setup.en.md) · [Compare Unity MCP and isuzu UnityMCP](docs/comparison.en.md) · [Runtime checks](skills/rave/references/runtime.md) · [Codex skill](skills/rave/SKILL.md) · [AGENTS.md example](docs/setup.en.md#optional-project-instructions-for-agentsmd) · [Contribute](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP bridge credits](NOTICE.md) · [Security](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
