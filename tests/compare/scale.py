"""Time each Core ZIP with its own CLI, bridge and fresh Unity project."""

import argparse
import json
import math
import random
import statistics
import subprocess
import time
from pathlib import Path

from benchproject import EDITOR, ROOT, editor

paths = [f"/Unit{i}" for i in range(64)]
expected = [[p, 2 * (i % 10)] for i, p in enumerate(paths)]
props = {"component_type": "Transform", "property_path": "m_LocalPosition.x"}
column = {"tool": "inspect_read", "paths": paths, **props}
calls = [{"tool": "inspect_read", "args": {"object_path": p, **props}} for p in paths]
mixed = calls * 2 + [{"tool": "compile_status"}] + calls * 2


def measure(project, exe, version, count, rng):
    def run(*cmd, data=None):
        payload = None if data is None else json.dumps(data, separators=(",", ":")).encode()
        start = time.perf_counter_ns()
        raw = subprocess.check_output(
            [exe, "--project", project, "--budget", "1048576", *cmd],
            input=payload,
            cwd=ROOT,
            timeout=60,
        )
        ms = round((time.perf_counter_ns() - start) / 1e6, 4)
        return json.loads(raw)["result"], ms

    assert run("call", "fixture_setup")[0]["saved"]
    for i in range(count // 1000):
        op = {"tool": "gameobject_create", "args": {"name": f"Pad{i}_" + "{i}"}, "repeat": 1000}
        assert run("apply", "-", data={"operations": [op]})[0]["applied"] == 1000
    assert run("apply", "examples/grid.json")[0]["applied"] == 200
    base = run("query", "--name", "Unit", "--limit", "0")[0]
    assert base["total"] == 100 and base["canDiff"]
    last = base["snapshotId"]
    thin = ("query", "--name", "Unit", "--fields", "name,active")
    thin_last = run(*thin, "--limit", "0")[0]["snapshotId"]
    cases = ["array64", "shared64", "delta100", "thinDelta100"]
    if not count:
        cases.append("mixed257")
    samples = {key: [] for key in cases}
    for iteration in range(-3, 12):
        for key in rng.sample(cases, len(cases)):
            if key == "thinDelta100":
                reply, ms = run(*thin, "--since", thin_last)
                assert reply["unchanged"] == 100 and not any(
                    reply[k] for k in ("added", "removed", "changed")
                )
                thin_last = reply["snapshotId"]
            elif key == "delta100":
                reply, ms = run("query", "--name", "Unit", "--since", last)
                assert reply["unchanged"] == 100 and not any(
                    reply[k] for k in ("added", "removed", "changed")
                )
                last = reply["snapshotId"]
            elif key == "shared64":
                reply, ms = run("batch", "-", data=column)
                assert reply["rows"] == expected and reply["type"] == "Float"
            else:
                many = key == "mixed257"
                rows, ms = run("batch", "-", data=mixed if many else calls)
                if many:
                    assert rows.pop(128)["isCompiling"] is False
                assert [r["property"]["value"] for r in rows] == [x[1] for x in expected] * (
                    4 if many else 1
                )
            if iteration >= 0:
                samples[key].append(ms)
    print(
        version, count, {k: round(statistics.median(v), 3) for k, v in samples.items()}, flush=True
    )
    return samples


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--unity", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if args.out.exists() or not __debug__:
        raise SystemExit("Use a new output path and enable assertions")
    rng = random.Random(190)
    order = ["1.8.0", "1.9.0", "1.9.0", "1.8.0"]
    data = {
        "platform": "Windows x64 D3D11",
        "editor": EDITOR,
        "order": order,
        "seed": 190,
        "warmupsPerCase": 3,
        "trialsPerSession": 12,
        "measurements": {},
    }
    for i, version in enumerate(order):
        with editor(args.unity, version, "scale") as (project, exe):
            for n in [0, 3000] if i < 2 else [3000, 0]:
                results = measure(project, exe, version, n, rng)
                for task, rows in results.items():
                    case = data["measurements"].setdefault(f"{task}_padding{n}", {})
                    case.setdefault(version, {"sessionsMs": []})["sessionsMs"].append(rows)
    for task, by_version in data["measurements"].items():
        for v, row in by_version.items():
            samples = sorted(ms for session in row["sessionsMs"] for ms in session)
            row["medianMs"] = round(statistics.median(samples), 4)
            row["p95Ms"] = samples[math.ceil(0.95 * len(samples)) - 1]
            print(task, v, row["medianMs"], row["p95Ms"])
    with args.out.open("x", encoding="utf-8", newline="\n") as out:
        json.dump(data, out, indent=2)
        out.write("\n")


if __name__ == "__main__":
    main()
