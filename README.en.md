<h1 align="center">
  <img src="docs/images/rave-hero.svg" width="100%" alt="RAVE · Codex CLI tools for the Unity Editor">
</h1>

<p align="center">
  <strong>Edit Unity scenes with Codex and verify the fix in Play Mode.</strong>
</p>
<p align="center">
  <a href="https://github.com/jhi-sys/RAVE/releases/download/v1.6.2/RAVE-Setup.exe"><strong>↓ Windows Setup</strong></a> ·
  <a href="https://github.com/jhi-sys/RAVE/releases/tag/v1.6.2">v1.6.2 · ZIPs</a> ·
  <a href="README.md">한국어</a>
</p>

## One input, two moves?

**RAVE** checks which events fired and how the game state changed after an action in Play Mode. We registered a movement handler twice in a [test scene](tests/fixture/PilotTarget.cs) and sent [one movement command](examples/probe.json) before and after the fix.

| Run | ΔX | Calls | Result |
|---|---:|---:|---|
| Before | +4 | 2 | **Fail** |
| After | +2 | 1 | **Pass** |

Both runs had **zero console errors**. Both emitted `moved`. RAVE caught the duplicate by checking that the handler ran exactly once.

[Reproduce the result](docs/verification.md#reproduce-the-double-input) · [Connect your own actions](skills/rave/references/runtime.md)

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

**Standard** handles scene edits and Play Mode checks. Choose **Full** to run trusted C# snippets directly in the Editor. Neither edition requires a Rust, Node.js or Python install or a separate MCP server configuration.

The CLI executable is **973 KiB**. A status query took [**9.55 ms** at the median](docs/results/standard-1.6.2.json) over 30 fresh Standard CLI launches on Windows x64 with Unity 6000.6.10f1.

[Setup and updates](docs/setup.en.md) · [Compare Unity MCP and isuzu UnityMCP](docs/comparison.en.md) · [Runtime checks](skills/rave/references/runtime.md) · [Codex skill](skills/rave/SKILL.md) · [AGENTS.md example](docs/setup.en.md#optional-project-instructions-for-agentsmd) · [Contribute](CONTRIBUTING.md)

---

RAVE · Rust-powered Automation, Verification & Editing · [MIT](LICENSE) · [UnityMCP bridge credits](NOTICE.md) · [Security](SECURITY.md)

RAVE is not sponsored by or affiliated with Unity Technologies or its affiliates. Unity is a trademark or registered trademark of Unity Technologies or its affiliates in the U.S. and elsewhere.
