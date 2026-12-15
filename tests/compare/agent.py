"""Paired Windows CLI comparison in the isolated tests/e2e.py grid scene."""

import hashlib
import json
import math
import random
import statistics
import subprocess
import time
import zipfile

PRIOR_SHA256 = "f48a0f63c6ba7344855f62bd058f5380efc64319bd7a6a80a2bd9dd7b98a6c63"


def compare(root, project, cli, artifacts, health):
    archive = root / "dist/v1.7.1/RAVE-Core-win-x64.zip"
    if hashlib.sha256(archive.read_bytes()).hexdigest() != PRIOR_SHA256:
        raise ValueError("Expected the published v1.7.1 Core ZIP")
    with zipfile.ZipFile(archive) as source:
        previous = artifacts / "previous.exe"
        previous.write_bytes(source.read("RAVE-Core-win-x64/rave.exe"))
    versions = {
        subprocess.check_output([exe, "--version"], text=True).strip(): exe
        for exe in (previous, cli)
    }
    assert list(versions) == ["1.7.1", health["bridgeVersion"]] and len(versions) == 2
    paths = [f"/Unit{i}" for i in range(64)]
    props = {"component_type": "Transform", "property_path": "m_LocalPosition.x"}
    shared = {"tool": "inspect_read", "paths": paths, **props}
    calls = [
        {"tool": "inspect_read", "args": {"object_path": path, **props}}
        for path in paths
    ]
    barrier = [{"tool": "compile_status"}]
    expected = [[path, float(i % 10 * 2)] for i, path in enumerate(paths)]
    cases = {
        "tools": (["tools", "prefab"], None),
        "reads64": (["batch", "-"], calls),
        "mixed65": (["batch", "-"], calls[:32] + barrier + calls[32:]),
        "mixed257": (["batch", "-"], calls * 2 + barrier + calls * 2),
        "shared64": (["batch", "-"], shared),
    }
    runs = 30
    warmup = 3
    rng = random.Random(180)
    output = {
        "unity": health["unity"],
        "bridge": health["bridgeVersion"],
        "edition": health["edition"],
        "runs": runs,
        "warmup": warmup,
        "seed": 180,
        "measurements": {},
    }
    matches = None
    for iteration in range(warmup + runs):
        for key in rng.sample(list(cases), len(cases)):
            args, data = cases[key]
            payload = json.dumps(data, separators=(",", ":")).encode() if data else b""
            for version in rng.sample(list(versions), 2):
                if key == "shared64" and version == "1.7.1":
                    continue
                command = [
                    versions[version],
                    "--project",
                    project,
                    "--budget",
                    "1048576",
                    *args,
                ]
                start = time.perf_counter_ns()
                response = subprocess.run(
                    command, capture_output=True, input=payload, check=True, timeout=30
                )
                elapsed = round((time.perf_counter_ns() - start) / 1e6, 3)
                result = json.loads(response.stdout)["result"]
                if key == "tools":
                    if matches is None:
                        matches = result["matches"]
                    assert matches and result["matches"] == matches
                elif key == "shared64":
                    assert result["rows"] == expected and result["type"] == "Float"
                else:
                    if key.startswith("mixed"):
                        status = result.pop(len(result) // 2)
                        assert status["isCompiling"] is False
                    assert [r["property"]["value"] for r in result] == [
                        v for _, v in expected
                    ] * (4 if key == "mixed257" else 1)
                if iteration < warmup:
                    continue
                row = (
                    output["measurements"]
                    .setdefault(key, {})
                    .setdefault(
                        version,
                        {"inputBytes": len(payload), "stdoutBytes": [], "ms": []},
                    )
                )
                row["ms"].append(elapsed)
                row["stdoutBytes"].append(len(response.stdout))
    for key, group in output["measurements"].items():
        for version, row in group.items():
            row["medianMs"] = round(statistics.median(row["ms"]), 3)
            row["p95Ms"] = sorted(row["ms"])[math.ceil(0.95 * runs) - 1]
            row["stdoutBytes"] = statistics.median(row["stdoutBytes"])
            print(
                key,
                version,
                row["medianMs"],
                row["p95Ms"],
                row["inputBytes"],
                row["stdoutBytes"],
                flush=True,
            )
    (artifacts / "agent.json").write_text(
        json.dumps(output, indent=2) + "\n", encoding="utf8"
    )
