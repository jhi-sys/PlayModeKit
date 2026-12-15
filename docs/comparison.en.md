# RAVE, Unity MCP and direct C#

[English README](../README.en.md) · [한국어](comparison.md) · [Live samples](results/live-1.9.0.json) · [C# samples](results/direct-1.9.0.json) · [Reproduce](../tests/compare/README.md)

## v1.9.0 · Working in an open Editor

We read local X coordinates at 64 known paths, placed 100 cubes in a 10×10 grid with two units of spacing and checked Play Mode status. These are medians from one Windows x64 machine running Unity 6000.6.10f1 in D3D11 batch mode.

| Client | 64 coordinates | 100 cubes | One status check |
|---|---:|---:|---:|
| RAVE Core 1.9.0 | **13.676 ms** | **40.635 ms** | 10.134 ms |
| Unity CLI 1.3.0 MCP · Pipeline 1.1.0 | 6,661.982 ms | 50.100 ms | 2.921 ms |
| isuzu UnityMCP 4.4.2 | 47.529 ms | 341.799 ms | **0.574 ms** |

- **Operations** — RAVE started one process per task using a shared-property `batch` or `apply`. Unity MCP ran one `job_batch` containing 64 `component get_properties` operations or one `gameobject_create_many` call. The isuzu client issued 64 `inspect_read` or 100 `gameobject_create` calls sequentially. Status used `status`, `editor_status` or `play_mode_status` once.
- **Timing** — Each [test project](../tests/compare/benchproject.py) included all three packages. Reads and writes used separate Editors. The [runner](../tests/compare/live.py) rotated the six client orders. After two warm-ups per task, we recorded 12 trials per scene operation and 30 per status check. Timing started in Python at invocation and ended after extracting the result. MCP clients were connected and initialized. RAVE includes process start and exit.
- **Correctness** — [Reads](../tests/compare/reads.py) had to return 1 through 64 in order. Unity MCP returned position vectors and the client extracted X. RAVE and isuzu requested X alone. [Grid verification](../tests/compare/GridCheck.cs) checked 100 roots, unique names, every position, cube meshes and BoxColliders. Name suffixes followed each tool’s defaults. Validation and scene reset were outside the timed interval.

RAVE took **18.9% less time** than Unity MCP and **88.1% less** than isuzu to create the grid. It took **71.2% less time** than isuzu to read 64 X values. Both connected MCP clients answered a single status check faster. The official read result depends on the selected batch implementation and response shape. These figures cannot predict other commands, concurrent requests, code execution or general MCP overhead.

## When an agent writes C# directly

The agent wrote a [Unity Editor script](../tests/compare/Direct.cs) and saved it in a separate project without RAVE or either MCP package. The [runner](../tests/compare/direct.py) invoked `Unity.exe -batchmode -quit -executeMethod Direct.Run`. One warm-up per task preceded six timed runs per task in alternating order.

| Timed interval | 64 coordinates | 100 cubes |
|---|---:|---:|
| Unity API work inside the loaded C# script | **0.763 ms** | **4.238 ms** |
| Launch Unity from the shell through reading the result file | 6.309 s | 6.414 s |

These intervals overlap. The code directly traverses the roots once for reads and creates cubes without an Undo group. The inner timer excludes setup, invocation and result delivery. The process timer includes opening Unity, setting up the fixture, performing the task, writing the response, closing Unity and reading the file. It includes grid validation. The runner validates the coordinates after reading the file.

An already loaded custom script was fastest for the operations themselves. Starting a new Editor has a different cost from using an open session. The experiments exclude source editing, offline YAML analysis, model inference, code generation, tokens and task success rates. [Large-scene comparison with v1.8.0](verification.md)

---

## RAVE 1.6.3 and two connected MCP clients

[Read samples](results/reads-1.6.3.json)

Given 64 known scene paths, how long does it take to read all 64 local X coordinates? We also checked Play Mode status once per invocation in the same Editor. Times are medians of 12 and 30 trials respectively.

| Client | 64 coordinates | One status check |
|---|---:|---:|
| RAVE Standard 1.6.3 · CLI | **17.663 ms** | 10.431 ms |
| isuzu UnityMCP 4.4.2 · HTTP | 44.259 ms | **0.598 ms** |
| Unity CLI 1.3.0 · MCP over stdio · Pipeline 1.1.0 | 7,020.074 ms | 3.024 ms |

RAVE saved 26.596 ms (60.1%) over isuzu on 64 reads. Both connected MCP clients were faster for a single status check. If your work consists mostly of single queries, these results offer little reason to switch.

### What each client requested

- **RAVE** launched a fresh process for each `batch -` command containing 64 `inspect_read` operations. Internally the bridge handles groups of up to 32 reads. The status command was `status`.
- **isuzu** ran the same 64 `inspect_read` calls sequentially over an open HTTP MCP connection. Both clients requested `Transform.m_LocalPosition.x`. The status tool was `play_mode_status`.
- **Official Unity MCP** ran 64 `component get_properties` operations in one `job_batch` call. Transactions were disabled and `result-fields` projected only `m_LocalPosition`. This path reads Transform properties and returns full position vectors, which is more work than fetching one scalar. The status tool was `editor_status`.

### Place 100 cubes

In a separate empty scene in the same Editor version, each tool placed 100 cubes on a 10×10 grid with two units of spacing. After each trial, the [Editor fixture](../tests/compare/GridFixture.cs) verified 100 roots, unique names, all positions, cube meshes and box colliders, then reset the scene. Numeric suffixes follow each tool's convention. Timing excludes validation and reset.

| Client | Request | Median time | JSON argument bytes |
|---|---|---:|---:|
| RAVE CLI | One `apply` plan using `repeat` and `grid` | **40.129 ms** | 137 B |
| isuzu MCP | 100 sequential `gameobject_create` calls with positions | 305.848 ms | 6,790 B |
| Official Unity MCP | One `gameobject_create_many` call with a position array | 45.791 ms | 960 B |

In each of two sessions, we warmed up each tool twice and timed 12 trials. Across all 24 trials per tool, RAVE took 12.4% less time than official Unity MCP and 86.9% less than isuzu. The [version comparison](verification.md) measured 67.59 ms for v1.6.2 and 40.13 ms for v1.6.3.

The same `apply` command now parses the primitive once, uses one undo group, selects only the last cube and skips detailed per-object JSON for simple repeats. Component initialization still selects each object for callbacks. Parenting or custom transforms use the existing path.

The [runner](../tests/compare/grid.py) sums the UTF-8 lengths of compact JSON arguments, including the nested tool name in RAVE's plan. This excludes shell syntax, RPC envelopes, responses and prompts. It does not measure model tokens. [Raw samples and response sizes](results/grid-1.6.3.json)

### RAVE checks outside the client comparison

- **Scene changes** — After a baseline snapshot of 100 cubes, we disabled only `/Tile0`. On that same scene, `query --name Tile --limit 0` produced 15,262 B on stdout. Adding `--since` returned 422 B with one changed object and 99 unchanged. This single comparison excludes baseline creation. isuzu also supports hierarchy diffs.
- See [edit and runtime checks](verification.md#edit-and-runtime-checks) for a stale edit, a three-minute stream and error detection in a development build.

### Scope

One Windows x64 PC ran Unity 6000.6.10f1 in D3D11 batch mode. All three clients shared a scene within each experiment. The read fixture used root paths `/Probe0` through `/Probe63`. After two warmups per client and workload, the runner cycled all six client orders. Every timed read had to return all 64 values in order, from 1 to 64.

Python timed each request through response decoding and value extraction. RAVE includes process launch and exit. Both MCP clients were initialized beforehand. Calls count CLI invocations or MCP tool requests. The test excludes parallel requests, custom C# scripts, model reasoning and token costs. These timings describe specific commands on one machine and cannot predict overall agent speed or isolate protocol overhead.

[Play Mode example](verification.md#reproduce-the-double-input) · [Runner](../tests/compare/reads.py)

---

## Historical comparison · UnityPilot 1.2.0

> RAVE was previously released as UnityPilot and PlayModeKit. The measurements here use the original versions listed below. [Current release checks](verification.md)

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
- Local UnityPilot installs write an absolute dependency path. Review [Git installation for shared projects](setup.en.md#shared-projects-and-portable-installs). Gameplay checks need appropriate [watch paths and hooks](../skills/rave/references/runtime.md). A `send` action invokes a registered game hook and leaves OS-level input untested.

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
