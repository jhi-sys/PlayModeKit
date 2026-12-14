# PlayModeKit, official Unity MCP and isuzu UnityMCP

> PlayModeKit was previously called UnityPilot. The measurements here use the original versions listed below. [Current release checks](verification.md)

[English README](../README.en.md) · [한국어](comparison.md) · [All measurements](results/comparison.json) · [Reproduce](../tests/compare/README.md)

Compared on December 14, 2026. Unity deprecated the MCP component of `com.unity.ai.assistant`. We used [Unity's supported replacement, `unity mcp` with Pipeline](https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli), and timed the direct `unity command` path separately.

## Choosing a workflow

| Area | UnityPilot 1.2.0 | [Unity CLI 1.3.0](https://docs.unity.com/en-us/unity-cli/release-notes/2026/december) + Pipeline 1.1.0 | [isuzu UnityMCP 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/README.en.md) |
|---|---|---|---|
| Good fit | Repeating gameplay checks after Codex edits | Editor and module installation, project creation, CI builds | Several MCP clients, Editor work and C# extensions |
| Connection | Rust CLI and an Editor bridge that retains HTTP MCP | Direct commands or `unity mcp` over stdio | Native CLI or HTTP MCP served by the Editor |
| Setup | Per-user Windows installer, per-project editions, restore and removal checks | [Install Pipeline and locate running Editors](https://docs.unity.com/en-us/unity-cli/unity-pipeline/unity-pipeline-package) | Git or VPM installation, setup commands for multiple clients |
| Play Mode | Plans with assertions, deadlines and failure evidence. Development Player checks via `player` | [Test runs, recompilation and waiting for operations](https://docs.unity.com/en-us/unity-cli/reference/editor-project-commands), Pipeline commands and scripts | [Frame-by-frame changes via `play_mode_step`](https://github.com/isuzu-shiranui/UnityMCP/blob/v4.4.2/docs/en/tools.md), input replay and console queries |
| Platforms | Windows x64 release. Package declares 2022.3, integration tests used 6000.6.10f1 | [Windows, macOS and Linux](https://docs.unity.com/en-us/unity-cli/use-unity-cli). Editor control through Pipeline requires Unity 6 or newer | Windows, macOS and Linux CLI. Unity 2022.3 or newer |

UnityPilot [derives its Editor bridge from isuzu](../NOTICE.md). The HTTP server, tool calls, jobs and C# extensions are shared capabilities. All three products support shell commands.

### Why choose UnityPilot?

- **Recheck the same bug.** The [movement example](../examples/probe.json) records a baseline, sends `advance`, waits for `moved`, checks displacement of at least two units and requires an action count of one. One `run` reports the failed step and reason. Other tools can script the same conditions or run a custom test.
- **Observe an active game.** Attach `watch` to a session the user started, stream event batches and evaluate assertions without restarting the game.
- **Inspect less of a large scene.** `query --since` requests changes against an earlier hierarchy snapshot. With the Editor closed, `graph refs` can locate serialized GUID references. Dynamic references and arbitrary property changes require other checks.

### Why keep another tool?

- The official Unity CLI covers Editor installation and CI across operating systems. In this test an initialized official MCP session answered faster than launching UnityPilot for each query.
- Keep isuzu if you rely on its multi-client setup, VPM installation and frame stepping. Latency differences between the two HTTP endpoints were small.
- Local UnityPilot installs write an absolute dependency path. Review [Git installation for shared projects](setup.en.md#shared-projects-and-portable-installs). Gameplay checks need appropriate [watch paths and hooks](../skills/playmodekit/references/runtime.md). A `send` action invokes a registered game hook and leaves OS-level input untested.

## Windows x64 measurements

We read Play Mode and compilation state in one idle Unity 6000.6.10f1 test Editor with all three packages installed. Each timing shows **median / P95 in milliseconds**. P95 is the 171st smallest of 180 measurements.

| Operation | UnityPilot | isuzu | Unity |
|---|---:|---:|---:|
| Launch, print `--version` and exit | 9.122 / 11.944 | 18.601 / 22.614 | 59.864 / 69.559 |
| Launch, read status and exit | 14.238 / 16.224 | 23.594 / 27.118 | 572.349 / 618.361 |
| Status via initialized MCP client | 0.609 / 2.026 | 0.605 / 1.696 | 3.333 / 5.637 |
| CLI executable alone | 891,392 B | 6,977,536 B | 50,673,072 B |

**Fresh CLI process.** UnityPilot's median was 9.36 ms (39.7%) below isuzu's and 558.11 ms (97.5%) below the official CLI's. Unity's `editor status` includes additional fields such as the project path, heartbeat and domain reload state. Process startup and exit, connection, command processing and output all contribute to these numbers.

**Initialized MCP client.** isuzu's median was 0.004 ms lower than UnityPilot's and its P95 was 0.330 ms lower. UnityPilot had the lower median in the first two trials and isuzu in the third. There is little evidence of a consistent advantage. UnityPilot's median was 2.72 ms below the official MCP result. The transports and returned fields differ.

**Executable size.** UnityPilot's CLI was 87.2% smaller than isuzu's and 98.2% smaller than Unity's. We excluded the manager, Editor packages, Full's Roslyn compiler and other auxiliary files. These figures measure neither installed footprint nor memory consumption.

## Method and limits

1. We used Windows x64, Python 3.11.9 and Unity 6000.6.10f1 in batch mode with D3D11. UnityPilot used Standard. isuzu skips automatic startup in batch mode, so [a fixture](../tests/compare/CompareEditor.cs) started its listener in this test project. The three packages were unmodified.
2. Python timed each executable from process launch through output capture and process exit. The commands were `unitypilot status`, `isuzu-unity-cli call play_mode_status` and `unity command editor status --json`. No shell startup or Codex model time is included.
3. We timed `tools/call` after MCP initialization. UnityPilot and isuzu exposed `play_mode_status` over local HTTP. The official `unity mcp` server exposed `editor_status` over stdio. Session creation and tool discovery were excluded.
4. We cycled through all six execution orders. Each trial included six warmups and 60 measured calls per tool and operation. We pooled the raw samples from three trials. Time savings equal `(other time − UnityPilot time) / other time`.
5. The results describe one machine and a repeated status query. They cannot predict scene edits, full test runs, build time, FPS, model token cost or agent success rates. [UnityPilot's integration tests](verification.md) were separate runs under different conditions.
