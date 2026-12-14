# Reproduce the status timings · 상태 조회 성능 재현

[한국어 비교](../../docs/comparison.md) · [Comparison](../../docs/comparison.en.md) · [Published samples](../../docs/results/comparison.json)

이 검사는 전용 테스트 프로젝트에서만 진행하세요. Windows x64에서 Unity 6000.6.10f1, Python 3.11.9, UnityPilot Standard 1.2.0, isuzu 4.4.2, Unity CLI 1.3.0, Pipeline 1.1.0을 사용했습니다. 아래 명령은 새 체크아웃의 저장소 루트에서 실행합니다. `check`는 응답 형식만 확인하며 측정 표본에는 포함하지 않습니다.

## Prepare a disposable project

Use a fresh checkout on Windows x64 with Git, Python 3.11+, a licensed Unity 6000.6.10f1 Editor and [isuzu-unity-cli 4.4.2](https://github.com/isuzu-shiranui/UnityMCP/releases/tag/v4.4.2) on PATH. Run PowerShell from the repository root. Use the x64 [Unity CLI 1.3.0 binary](https://public-cdn.cloud.unity3d.com/hub/prod/cli/1.3.0/unity-windows-x64.exe) and the [UnityPilot Standard ZIP](https://github.com/jhi-sys/PlayModeKit/releases/download/v1.2.0/UnityPilot-win-x64.zip). Adjust the two download paths if needed.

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
