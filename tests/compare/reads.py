"""Read the same 64 Transform X values in one disposable Editor. See README.md."""

import itertools
import json
import statistics
import subprocess
import time
from contextlib import ExitStack, closing

import status as bench

PROJECT = bench.root / ".build/compare162"
CLI = bench.tools / "RAVE-win-x64/rave.exe"
EXPECTED = list(range(1, 65))
OPS = [
    {
        "tool": "inspect_read",
        "args": {
            "object_path": f"/Probe{i}",
            "component_type": "Transform",
            "property_path": "m_LocalPosition.x",
        },
    }
    for i in range(len(EXPECTED))
]
STDIN = json.dumps(OPS).encode()
UNITY_OPS = [
    {
        "command": "component get_properties",
        "params": {"target": op["args"]["object_path"], "type": "Transform"},
    }
    for op in OPS
]
FIELDS = {str(i): ["properties.m_LocalPosition"] for i in range(len(OPS))}


def tool(client, name, /, **kwargs):
    reply = client.call("tools/call", {"name": name, "arguments": kwargs})
    if reply.get("isError"):
        raise RuntimeError(f"{name} failed")
    return json.loads(reply["content"][0]["text"])


def rave(command, data=None):
    raw = subprocess.check_output(
        [CLI, *command], input=data, cwd=PROJECT, timeout=30
    )
    return json.loads(raw)["result"]


def unity_batch(client):
    data = tool(
        client, "job_batch", operations=UNITY_OPS, transactional=False,
        **{"result-fields": FIELDS},
    )
    assert data["applied"] == len(OPS) and not data["reverted"]
    return [
        r["result"]["properties.m_LocalPosition"][0] for r in data["results"]
    ]


def measure(methods, expected, rounds, validate=None):
    orders = list(itertools.permutations(methods))
    samples = {k: [] for k in methods}
    for run in range(-2, rounds):
        for name in orders[run % len(orders)]:
            start = time.perf_counter_ns()
            result = methods[name]()
            elapsed = (time.perf_counter_ns() - start) / 1e6
            assert result == expected, (name, result)
            if validate is not None:
                validate()
            if run >= 0:
                samples[name].append(round(elapsed, 6))
        if rounds == 12:
            print("Warmup" if run < 0 else f"Round {run + 1} of {rounds}", flush=True)
    return {
        k: {"medianMs": round(statistics.median(v), 3), "samplesMs": v}
        for k, v in samples.items()
    }


def main():
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    for marker in ("benchmark.test", "ready.test"):
        assert (PROJECT / marker).is_file()
    assert not (PROJECT / "finish.test").exists()
    bench.editor = PROJECT
    version = subprocess.check_output([CLI, "--version"]).decode().strip()
    output = PROJECT.parent / f"reads-{version}.json"
    assert not output.exists()
    lock = json.loads((PROJECT / "Packages/packages-lock.json").read_bytes())
    with ExitStack() as stack:
        isuzu = stack.enter_context(closing(bench.EditorMcp("UnityMCP")))
        bridge = stack.enter_context(closing(bench.EditorMcp("UnityPilot")))
        unity = stack.enter_context(closing(bench.Mcp()))
        info = {
            "editor": (PROJECT / "ProjectSettings/ProjectVersion.txt")
            .read_text().splitlines()[0].split()[-1],
            "pipeline": lock["dependencies"]["com.unity.pipeline"]["version"],
            "rave": version,
            "isuzu": isuzu.hello["serverInfo"]["version"],
            "unity": unity.hello["serverInfo"]["version"],
            "warmups": 2,
        }
        assert bridge.hello["serverInfo"]["version"] == info["rave"]
        print(info, flush=True)
        info["status"] = measure({
            "raveCli": lambda: rave(["status"])["isPlaying"],
            "isuzuMcp": lambda: tool(isuzu, "play_mode_status")["isPlaying"],
            "unityMcp": lambda: tool(unity, "editor_status")["playMode"] != "stopped",
        }, False, 30)
        info["read64"] = measure({
            "raveCli": lambda: [
                r["property"]["value"] for r in rave(["batch", "-"], STDIN)
            ],
            "isuzuMcp": lambda: [
                tool(isuzu, op["tool"], **op["args"])["property"]["value"]
                for op in OPS
            ],
            "unityMcp": lambda: unity_batch(unity),
        }, EXPECTED, 12)
    with output.open("x", encoding="utf-8") as out:
        json.dump(info, out, indent=2)
        out.write("\n")
    for task in ("status", "read64"):
        print(task, {k: v["medianMs"] for k, v in info[task].items()})


if __name__ == "__main__":
    main()
