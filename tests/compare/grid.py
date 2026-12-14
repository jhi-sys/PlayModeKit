"""Build the same 10 x 10 grid in a disposable batch Editor. See README.md."""

import json
import subprocess
import time
from contextlib import ExitStack, closing

import status as bench
from reads import CLI, measure, tool

PROJECT = bench.root / ".build/grid162"
POSITIONS = [[i % 10 * 2, 0, i // 10 * 2] for i in range(100)]
PLAN = {"operations": [{
    "tool": "gameobject_create", "args": {"name": "Tile{i}", "primitive": "Cube"},
    "repeat": 100, "grid": {"columns": 10, "spacing": 2},
}]}
UNITY = dict(name="Tile", primitive="cube", count=100, positions=POSITIONS)
ISUZU = [
    dict(name=f"Tile{i}", primitive="Cube", position=dict(x=x, y=y, z=z))
    for i, (x, y, z) in enumerate(POSITIONS)
]


def compact(data):
    return json.dumps(data, separators=(",", ":")).encode()


def validate():
    """The Editor verifies and clears each grid outside the timed interval."""
    flag = PROJECT / "checked.test"
    (PROJECT / "validate.test").touch(exist_ok=False)
    deadline = time.monotonic() + 20
    while not flag.is_file():
        if time.monotonic() >= deadline:
            raise TimeoutError("GridFixture did not respond")
        time.sleep(0.01)
    verdict = flag.read_text()
    flag.unlink()
    if verdict != "pass":
        raise ValueError(verdict)


def create_rave():
    raw = subprocess.check_output(
        [CLI, "--project", PROJECT, "apply", "-"], cwd=PROJECT,
        input=compact(PLAN), timeout=30,
    )
    assert json.loads(raw)["result"]["applied"] == len(POSITIONS)


def create_isuzu(client):
    for args in ISUZU:
        tool(client, "gameobject_create", **args)


def create_unity(client):
    tool(client, "gameobject_create_many", **UNITY)


def delta_size():
    """Compare complete stdout for two RAVE queries of the same changed scene."""
    def run(*args):
        raw = subprocess.check_output(
            [CLI, "--project", PROJECT, "--budget", "1048576", *args],
            cwd=PROJECT, timeout=30,
        )
        return json.loads(raw)["result"], len(raw)

    create_rave()
    query = ("query", "--name", "Tile", "--limit", "0")
    initial, initial_bytes = run(*query)
    assert initial["total"] == 100 and initial["canDiff"]
    run("call", "gameobject_set_active", "--object-path", "/Tile0", "--active", "false")
    diff, diff_bytes = run(*query, "--since", initial["snapshotId"])
    full, full_bytes = run(*query)
    rows = full["scenes"][0]["gameObjects"]
    assert len(rows) == 100 and not full["truncated"] and not diff["truncated"]
    assert not diff["added"] and not diff["removed"] and diff["unchanged"] == 99
    assert len(diff["changed"]) == 1
    tile = diff["changed"][0]
    assert tile["path"] == "/Tile0" and tile["active"] is False
    assert any(r["instanceId"] == tile["instanceId"] and r.get("active") is False for r in rows)
    validate()
    return {"initialBytes": initial_bytes, "fullBytes": full_bytes, "deltaBytes": diff_bytes,
            "changed": 1, "unchanged": 99}


def main():
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    for marker in ("benchmark.test", "ready.test", "grid.test"):
        assert (PROJECT / marker).is_file()
    assert not (PROJECT / "finish.test").exists()
    bench.editor = PROJECT
    version = subprocess.check_output([CLI, "--version"]).decode().strip()
    output = PROJECT.parent / f"grid-{version}.json"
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
            "compactArgumentBytes": {
                "raveCli": len(compact(PLAN)),
                "isuzuMcp": sum(len(compact(a)) for a in ISUZU),
                "unityMcp": len(compact(UNITY)),
            },
        }
        assert bridge.hello["serverInfo"]["version"] == info["rave"]
        print(info, flush=True)
        info["create100"] = measure({
            "raveCli": create_rave,
            "isuzuMcp": lambda: create_isuzu(isuzu),
            "unityMcp": lambda: create_unity(unity),
        }, None, 12, validate=validate)
        info["raveQuery"] = delta_size()
    with output.open("x", encoding="utf-8") as out:
        json.dump(info, out, indent=2)
        out.write("\n")
    print({k: v["medianMs"] for k, v in info["create100"].items()})


if __name__ == "__main__":
    main()
