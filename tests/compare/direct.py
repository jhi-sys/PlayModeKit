"""Time agent-written C# in a project without an automation bridge."""

import argparse
import json
import statistics
import subprocess
import sys
import time
from pathlib import Path

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parent))
from workspace import ROOT, Run

parser = argparse.ArgumentParser()
parser.add_argument("--unity", type=Path, required=True)
parser.add_argument("--out", type=Path, required=True)
args = parser.parse_args()
if not __debug__ or args.out.exists():
    raise SystemExit("Use a new output path and enable assertions")
run = Run("ab")
project = run.path / "direct"
for folder in ("Assets/Editor", "ProjectSettings", "Packages"):
    (project / folder).mkdir(parents=True)
(project / "ProjectSettings/ProjectVersion.txt").write_text("m_EditorVersion: 6000.6.10f1\n")
(project / "Packages/manifest.json").write_bytes((ROOT / "tests/manifest.json").read_bytes())
(project / "benchmark.test").touch()
for name in ("Direct.cs", "GridCheck.cs"):
    (project / "Assets/Editor" / name).write_bytes((here / name).read_bytes())
cmd = [
    args.unity,
    "-batchmode",
    "-force-d3d11",
    "-quit",
    "-projectPath",
    project,
    "-logFile",
    run.path / "direct.log",
    "-executeMethod",
    "Direct.Run",
]
flag = project / "grid.test"
reply = project / "direct.json"
report = {"warmupsPerTask": 1, "editor": "6000.6.10f1", "platform": "Windows x64 D3D11"}
for i in range(-1, 6):
    for task in ("create100", "read64") if i % 2 else ("read64", "create100"):
        if task == "create100":
            flag.touch()
        else:
            flag.unlink(missing_ok=True)
        start = time.perf_counter_ns()
        subprocess.run(cmd, check=True, timeout=300, creationflags=subprocess.CREATE_NO_WINDOW)
        data = json.loads(reply.read_bytes())
        ms = round((time.perf_counter_ns() - start) / 1e6, 3)
        reply.unlink()
        assert data["grid"] if task == "create100" else data["values"] == list(range(1, 65))
        print(task, i, ms, data["bodyMs"], flush=True)
        if i >= 0:
            row = report.setdefault(task, {"processMs": [], "bodyMs": []})
            row["processMs"].append(ms)
            row["bodyMs"].append(data["bodyMs"])
for task in ("create100", "read64"):
    row = report[task]
    for key in ("processMs", "bodyMs"):
        row["median" + key[0].upper() + key[1:]] = round(statistics.median(row[key]), 5)
with args.out.open("x", encoding="utf-8", newline="\n") as output:
    json.dump(report, output, indent=2)
    output.write("\n")
run.finish()
