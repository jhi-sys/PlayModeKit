"""Optional measurements inside the disposable Editor started by tests/e2e.py."""

import json
import statistics
import subprocess
from pathlib import Path


def measure(invoke, cli, project, artifacts, seconds):
    if invoke("status")["isPlaying"]:
        raise RuntimeError("Expected the disposable fixture in Edit Mode")
    assert invoke("call", "fixture_setup")["saved"]
    probe = "/PilotTarget:PilotTarget:tick"

    def profile(hz):
        session = None
        if hz is not None:
            plan = {"seconds": 30, "sampleHz": hz, "history": 512,
                    "watch": {f"v{i}": probe for i in range(32)}}
            session = invoke("call", "pilot_monitor", "--args-file", "-",
                             data={"action": "start", "plan": plan})["id"]
        try:
            metrics = invoke("call", "render_profile_frame", "--frames", "300")["counters"]
        finally:
            if session:
                cancelled = invoke("cancel", "--session", session)
                assert cancelled["cancelled"] and cancelled["id"] == session
        if session:
            report = invoke("--budget", "16777216", "report", "--session", session)
            assert report["samples"] > 0 and report["journal"]["latest"] == 32 * report["samples"]
        return {k: metrics[k] for k in ("gcAllocatedBytes", "gcAllocations", "mainThreadMs", "cpuFrameMs")}

    invoke("play")
    try:
        profile(0)
        modes = [("off", None), ("hz30", 30), ("every", 0)]
        windows = {key: [] for key, _ in modes}
        for i in range(6):
            order = modes[i % 3:] + modes[:i % 3]
            for name, hz in (reversed(order) if i % 2 else order):
                windows[name].append(profile(hz))
        medians = {key: statistics.median(w["gcAllocatedBytes"]["median"] for w in rows)
                   for key, rows in windows.items()}
        print("Median GC bytes/frame", medians, flush=True)
        plan = {"seconds": seconds, "warmupFrames": 5, "sampleHz": 30, "history": 512,
                "watch": {f"v{i}": probe for i in range(4)},
                "always": [{"expect": "v0", "op": ">", "value": 0}]}
        # Keep the event file separate from the agent-facing reply.
        trace = artifacts / "stream.ndjson"
        proc = subprocess.run([cli, "--project", project, "--timeout", str(seconds + 60),
                               "watch", "-", "--strict-evidence", "--stream-out", trace],
                              input=json.dumps(plan).encode(), capture_output=True, timeout=seconds + 95)
        assert len(proc.stdout.splitlines()) == 1 and len(proc.stdout) <= 16386
        final = json.loads(proc.stdout)
        with trace.open("rb") as stream:
            after = received = lost = 0
            for line in stream:
                block = json.loads(line)
                lost += block["lost"]
                after += block["lost"]
                for event in block["events"]:
                    after += 1
                    received += 1
                    assert event["seq"] == after
            r = final["result"] if final["ok"] else final["error"]["report"]
            summary = {k: r[k] for k in ("passed", "reason", "samples", "measuredSeconds", "performance", "evidence")}
            assert Path(summary["evidence"].pop("streamFile")) == trace
            summary.update(received=received, lost=lost, latest=r["journal"]["latest"],
                           stdoutBytes=len(proc.stdout), eventBytes=trace.stat().st_size)
            output = {"gcBytes": medians, "windows": windows, "stream": summary}
            Path(artifacts / "load.json").write_text(json.dumps(output, indent=2), encoding="utf8")
            print("Stream", summary, flush=True)
            assert proc.returncode == 0 and r["passed"] and r["evidence"]["streamComplete"]
            assert lost == 0 and after == r["journal"]["latest"]
    finally:
        invoke("stop")
