# RAVE 1.9.0 performance tests

[Live Editor samples](../../docs/results/live-1.9.0.json) · [Standalone C# samples](../../docs/results/direct-1.9.0.json) · [Scaling samples](../../docs/results/scale-1.9.0.json) · [한국어](../../docs/comparison.md) · [English](../../docs/comparison.en.md)

Use the v1.9.0 checkout on Windows x64 with a licensed Unity 6000.6.10f1 Editor, D3D11, Git, Python 3.11+ and the [build tools](../../CONTRIBUTING.md). The runners use the Python standard library. Run each command separately with a fresh output filename.

Build v1.9.0 and put the [v1.8.0 Core ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.8.0/RAVE-Core-win-x64.zip) under `dist/v1.8.0/` for the version comparison. Keep a local checkout of [isuzu UnityMCP v4.4.2](https://github.com/isuzu-shiranui/UnityMCP/tree/v4.4.2) and the [signed Windows Unity CLI 1.3.0](https://public-cdn.cloud.unity3d.com/hub/prod/cli/1.3.0/unity-windows-x64.exe) for the live comparison. The runner exports the pinned package commit to a temporary directory and checks the CLI SHA-256. Unity resolves Pipeline 1.1.0 during project setup.

```powershell
.\build.ps1
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
$official = "$HOME\Downloads\unity-windows-x64.exe"
$source = '..\UnityMCP'
python tests/compare/live.py --unity $editor --official $official --isuzu $source --out live.json
python tests/compare/direct.py --unity $editor --out direct.json
python tests/compare/scale.py --unity $editor --out scale.json
```

- [Live](live.py) runs on a new Editor per task scene with all three packages installed. Two warm-ups precede 12 trials per scene task and 30 per status check. The six client orders rotate. The timer covers the full RAVE process or connected MCP calls through parsing the result. [GridCheck](GridCheck.cs) checks the scene after each write, outside the timer. Reads check all 64 X values against 1 through 64.
- [Direct](direct.py) runs an [agent-written Editor script](Direct.cs) in a project with no RAVE or MCP packages. One warm-up per task prepares the project cache. Six measurements per task alternate order. `processMs` includes launch, scene setup, running and checking the operation, shutdown and reading the output. `bodyMs` times just the Unity API loop in that same process. The script is in place before timing.
- [Scale](scale.py) compares complete Core ZIPs in the order 1.8, 1.9, 1.9, 1.8. Each uses a separate project, CLI and matching bridge. The first two sessions start with the base scene, the last two with the large one. The large scene adds 3,000 empty roots before the grid. Each case has three warm-ups and 12 timed trials in shuffled order. Pool both sessions per version for the median and nearest-rank p95. Timing ends when stdout is collected, before decoding JSON. A 1 MiB budget avoids spilling the mixed response to a file.

All runners use disposable projects. No model inference, authoring or token cost is measured. To reproduce older results, check out the corresponding release tag first.

# RAVE v1.8.0 CLI comparison

[60 paired samples](../../docs/results/agent-1.8.0.json) · [Runner](agent.py) · [검증 기록](../../docs/verification.md)

Use Windows x64, a licensed Unity 6000.6.10f1 Editor and the [source build prerequisites](../../CONTRIBUTING.md). Put the [published Core ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.7.1/RAVE-Core-win-x64.zip) in `dist/v1.7.1/`. The runner checks the SHA-256 before extracting the old CLI.

```powershell
.\build.ps1
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
python tests/e2e.py --unity $editor --compare-171 --tag First
python tests/e2e.py --unity $editor --compare-171 --tag Second
```

Each run creates a disposable Core project and records `agent.json` under `.build/reports/`. Both CLI versions use the same v1.8.0 bridge and grid scene. Each measurement includes one process launch, a 1 MiB output budget and reading stdout. Checking the result happens outside the timed section. Each run uses seed 180, three warm-ups and 30 timed trials per case in shuffled order. Pool the 60 samples per case for the median and nearest-rank p95. Input bytes measure compact JSON on stdin. Output bytes include the newline. The measurements exclude model tokens and Editor HTTP traffic.

- `mixed65` reads 32 coordinates, calls `compile_status`, then reads another 32. `mixed257` repeats the 64-object sequence twice on each side. Every coordinate is checked.
- `reads64` uses an array of individual operations. `shared64` asks for the same 64 X coordinates in one shared-property object. `tools` searches for `prefab` and compares the names.
- The earlier MCP measurements below used other releases and workloads. Compare only within each experiment.

# RAVE v1.6.3 and two connected MCP clients

[한국어 비교](../../docs/comparison.md) · [English comparison](../../docs/comparison.en.md) · [Reads](../../docs/results/reads-1.6.3.json) · [Writes](../../docs/results/grid-1.6.3.json)

Use a fresh checkout on Windows x64, a licensed Unity 6000.6.10f1 Editor, Git, Python 3.11+ and Unity CLI 1.3.0. The test scene is temporary. The commands below run from the repository root. Check the [RAVE release hashes](https://github.com/jhi-sys/RAVE/releases/download/v1.6.3/SHA256SUMS) before extracting the Standard ZIP.

Run once per fresh checkout. Select `reads` to time status and X coordinates, or `grid` to place 100 cubes and compare RAVE query response sizes. The grid fixture opens a new empty scene after each trial. Keep it out of real projects.

```powershell
$case = 'reads' # Change to 'grid' for the write benchmark.
if ($case -notin 'reads','grid') { throw 'Unknown benchmark' }
$fixture = if ($case -eq 'grid') { 'GridFixture' } else { 'ReadFixture' }
$ErrorActionPreference = 'Stop'
$tools = Join-Path $PWD '.build\compare-tools'
$p = if ($case -eq 'grid') { Join-Path $PWD '.build\grid162' } else { Join-Path $PWD '.build\compare162' }
if ((Test-Path $p) -or (Test-Path $tools)) { throw 'Use a fresh checkout.' }
New-Item -ItemType Directory -Path $tools,"$p\Assets\Editor","$p\Packages","$p\ProjectSettings" | Out-Null
Copy-Item "$HOME\Downloads\unity-windows-x64.exe" "$tools\unity.exe"
Expand-Archive "$HOME\Downloads\RAVE-win-x64.zip" $tools
git clone --depth 1 --branch v4.4.2 https://github.com/isuzu-shiranui/UnityMCP.git "$tools\isuzu-source"
if ($LASTEXITCODE) { throw 'Clone failed.' }
Copy-Item tests/compare/CompareEditor.cs "$p\Assets\Editor"
Copy-Item tests/compare/GridCheck.cs "$p\Assets\Editor"
Copy-Item "tests/compare/$fixture.cs" "$p\Assets\Editor"
if ($case -eq 'grid') { New-Item -ItemType File -Path "$p\grid.test" | Out-Null }
Set-Content "$p\ProjectSettings\ProjectVersion.txt" 'm_EditorVersion: 6000.6.10f1' -Encoding Ascii
New-Item -ItemType File -Path "$p\benchmark.test" | Out-Null
$manifest = Get-Content tests/manifest.json -Raw | ConvertFrom-Json
$local = $tools.Replace('\','/')
$manifest.dependencies | Add-Member -NotePropertyName 'com.unity.pipeline' -NotePropertyValue '1.1.0'
$manifest.dependencies | Add-Member -NotePropertyName 'dev.unitypilot.bridge' -NotePropertyValue "file:$local/RAVE-win-x64/Packages/dev.unitypilot.bridge"
$manifest.dependencies | Add-Member -NotePropertyName 'jp.shiranui-isuzu.unity-mcp' -NotePropertyValue "file:$local/isuzu-source/jp.shiranui-isuzu.unity-mcp"
[IO.File]::WriteAllText("$p\Packages\manifest.json", ($manifest | ConvertTo-Json -Depth 5))
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
$arguments = @('-batchmode','-force-d3d11','-unityPilotServer','-projectPath',"`"$p`"",
               '-logFile',"`"$p\bench.log`"",'-executeMethod',"$fixture.Start")
$proc = Start-Process -FilePath $editor -ArgumentList $arguments -WindowStyle Hidden -PassThru
try {
    $deadline = (Get-Date).AddMinutes(6)
    while (!(Test-Path "$p\ready.test") -and !$proc.HasExited -and (Get-Date) -lt $deadline) {
        Start-Sleep -Seconds 1
    }
    if ((Get-Content "$p\ready.test") -ne $proc.Id) { throw 'Check bench.log.' }
    python -B "tests/compare/$case.py"
    if ($LASTEXITCODE) { throw 'Read comparison failed.' }
} finally {
    New-Item -ItemType File -Path "$p\finish.test" | Out-Null
}
```

[GridFixture.cs](GridFixture.cs) checks 100 unique names, all positions, cube meshes and box colliders. [grid.py](grid.py) saves timings and byte counts in `.build/grid-1.6.3.json`. For the [published grid comparison](../../docs/results/grid-1.6.3.json), run the grid fixture four times in separate clean workspaces using matching Standard ZIPs in the order 1.6.2, 1.6.3, 1.6.3, 1.6.2. Each run writes 12 samples per client after two warmups. Pool the two sets of samples per version and client and take the median of all 24 values. The file retains both sets as `firstMs` and `secondMs`. The status and read measurements use one run with 1.6.3.

For the separate [v1.6.2 strict stream run](../../docs/results/stream-1.6.2.json), build the source with `.\build.ps1` and run `python -B tests/e2e.py --unity $editor --tag Stream --soak-seconds 180` with a fresh tag. See [pressure.py](../pressure.py) for sequence checks.

[ReadFixture.cs](ReadFixture.cs) creates 64 root objects with local X positions 1 through 64. [reads.py](reads.py) validates all values on every run. It writes only tool versions and timings to `.build/reads-1.6.3.json`. See the [pinned CLI build](https://public-cdn.cloud.unity3d.com/hub/prod/cli/1.3.0/unity-windows-x64.exe) for the official executable used here.

---

# Historical status timings · 이전 버전 상태 조회

[한국어 비교](../../docs/comparison.md) · [Comparison](../../docs/comparison.en.md) · [Published samples](../../docs/results/comparison.json)

이 검사는 전용 테스트 프로젝트에서만 진행하세요. Windows x64에서 Unity 6000.6.10f1, Python 3.11.9, UnityPilot Standard 1.2.0, isuzu 4.4.2, Unity CLI 1.3.0, Pipeline 1.1.0을 사용했습니다. 아래 명령은 새 체크아웃의 저장소 루트에서 실행합니다. `check`는 응답 형식만 확인하며 측정 표본에는 포함하지 않습니다.

## Prepare a disposable project

Use a fresh checkout on Windows x64 with Git, Python 3.11+, a licensed Unity 6000.6.10f1 Editor and [isuzu-unity-cli 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/releases/tag/v4.4.2) on PATH. Run PowerShell from the repository root. Use the x64 [Unity CLI 1.3.0 binary](https://public-cdn.cloud.unity3d.com/hub/prod/cli/1.3.0/unity-windows-x64.exe) and the [UnityPilot Standard ZIP](https://github.com/jhi-sys/RAVE/releases/download/v1.2.0/UnityPilot-win-x64.zip). Adjust the two download paths if needed.

```powershell
$ErrorActionPreference = 'Stop'
$tools = Join-Path $PWD '.build\compare-tools'
$p = Join-Path $PWD '.build\compare12'
if ((Test-Path $p) -or (Test-Path $tools)) { throw 'Use a fresh checkout.' }
New-Item -ItemType Directory -Path $tools,"$p\Assets\Editor","$p\Packages","$p\ProjectSettings" | Out-Null
Copy-Item "$HOME\Downloads\unity-windows-x64.exe" "$tools\unity.exe"
Expand-Archive "$HOME\Downloads\UnityPilot-win-x64.zip" $tools
$expected = (Get-Content docs/results/comparison.json -Raw | ConvertFrom-Json).executables
$pilot = "$tools\UnityPilot-win-x64\unitypilot.exe"
$isuzu = (Get-Command isuzu-unity-cli.exe).Source
if ((Get-FileHash $pilot).Hash -ne $expected.unitypilot.sha256 -or
    (Get-FileHash $isuzu).Hash -ne $expected.isuzu.sha256 -or
    (Get-FileHash "$tools\unity.exe").Hash -ne $expected.unity.sha256) {
    throw 'Binary differs from the measured release.'
}
git clone --depth 1 --branch v4.4.2 https://github.com/isuzu-shiranui/UnityMCP.git "$tools\upstream"
if ($LASTEXITCODE) { throw 'Clone failed.' }
Copy-Item tests/compare/CompareEditor.cs "$p\Assets\Editor"
Set-Content "$p\ProjectSettings\ProjectVersion.txt" 'm_EditorVersion: 6000.6.10f1' -Encoding Ascii
New-Item -ItemType File -Path "$p\benchmark.test" | Out-Null
$manifest = Get-Content tests/manifest.json -Raw | ConvertFrom-Json
$manifest.dependencies | Add-Member -NotePropertyName 'com.unity.pipeline' -NotePropertyValue '1.1.0'
$local = $tools.Replace('\','/')
$manifest.dependencies | Add-Member -NotePropertyName 'dev.unitypilot.bridge' -NotePropertyValue "file:$local/UnityPilot-win-x64/Packages/dev.unitypilot.bridge"
$manifest.dependencies | Add-Member -NotePropertyName 'jp.shiranui-isuzu.unity-mcp' -NotePropertyValue "file:$local/upstream/jp.shiranui-isuzu.unity-mcp"
[IO.File]::WriteAllText("$p\Packages\manifest.json", ($manifest | ConvertTo-Json -Depth 5))
```

The [Editor fixture](CompareEditor.cs) starts the upstream isuzu listener explicitly because its normal startup skips batch mode. It only runs via `-executeMethod` with the test marker in place. No installed package source changes are needed. The two Editor-hosted MCP clients use the dedicated project's own loopback credentials. Only timings and version metadata go into the report.

## Run the comparison

```powershell
$editor = 'C:\Program Files\Unity\Hub\Editor\6000.6.10f1\Editor\Unity.exe'
$arguments = @('-batchmode','-force-d3d11','-unityPilotServer','-projectPath',"`"$p`"",
               '-logFile',"`"$p\bench.log`"",'-executeMethod','CompareEditor.Start')
$proc = Start-Process -FilePath $editor -ArgumentList $arguments -WindowStyle Hidden -PassThru
```

Wait for `.build/compare12/ready.test` and check `bench.log` for startup errors. The Editor exits when it sees `finish.test` or after 15 minutes. Keep other workloads stable. Run the following block in the same shell.

```powershell
if ((Get-Content "$p\ready.test") -ne $proc.Id) { throw 'Unexpected test Editor.' }
try {
    foreach ($trial in 'check','1','2','3') {
        python tests/compare/status.py $trial
        if ($LASTEXITCODE) { throw "Trial $trial failed." }
    }
} finally {
    New-Item -ItemType File -Path "$p\finish.test" | Out-Null
}
```

The [runner](status.py) validates all three CLI and MCP replies. The `check` pass tests the connections. The three measured runs create `.build/status-1.json` through `status-3.json` without overwriting existing reports. For each combination of operation and tool, pool the 60 `samplesMs` values from each file. Take the median and the 171st smallest value of the 180 samples. The [published dataset](../../docs/results/comparison.json) stores these arrays by trial under `trialSamplesMs`. No time spent starting an MCP session is included in its status timing.
