"""Time the shipped RAVE CLI and two initialized MCP clients on one Editor."""

import argparse
import hashlib
import json
from contextlib import ExitStack, closing
from pathlib import Path

import grid
import reads
import status
from benchproject import EDITOR, ISUZU, editor

VERSION = "1.9.0"
UNITY_SHA256 = "30842a29752a182fc618106bf376385659cb1b64b1fc295da4a2ca047df0d107"
parser = argparse.ArgumentParser()
parser.add_argument("--unity", type=Path, required=True)
parser.add_argument("--isuzu", type=Path, required=True)
parser.add_argument("--official", type=Path, required=True)
parser.add_argument("--out", type=Path, required=True)
args = parser.parse_args()
if not __debug__ or args.out.exists():
    raise SystemExit("Choose a fresh output and enable assertions")
status.official = args.official.resolve()
assert hashlib.sha256(status.official.read_bytes()).hexdigest() == UNITY_SHA256
report = {
    "editor": EDITOR,
    "platform": "Windows x64 D3D11",
    "rave": VERSION,
    "warmups": 2,
    "isuzuCommit": ISUZU,
    "unityCliSha256": UNITY_SHA256,
}
shared = {
    "tool": "inspect_read",
    "paths": [r["args"]["object_path"] for r in reads.OPS],
    "component_type": "Transform",
    "property_path": "m_LocalPosition.x",
}
payload = grid.compact(shared)


def coordinates():
    rows = reads.rave(["batch", "-"], payload)["rows"]
    assert [r[0] for r in rows] == shared["paths"]
    return [r[1] for r in rows]


for task in ("create100", "read64"):
    with editor(args.unity, VERSION, task, args.isuzu) as (project, cli), ExitStack() as stack:
        grid.PROJECT = reads.PROJECT = status.editor = project
        grid.CLI = reads.CLI = cli
        lock = json.loads((project / "Packages/packages-lock.json").read_bytes())
        isuzu = stack.enter_context(closing(status.EditorMcp("UnityMCP")))
        unity = stack.enter_context(closing(status.Mcp()))
        versions = {
            "pipeline": lock["dependencies"]["com.unity.pipeline"]["version"],
            "unity": unity.hello["serverInfo"]["version"],
            "isuzu": isuzu.hello["serverInfo"]["version"],
        }
        print(task, versions, flush=True)
        assert versions == report.setdefault("versions", versions)
        if task == "create100":
            results = reads.measure(
                {
                    "raveCli": grid.create_rave,
                    "isuzuMcp": lambda isuzu=isuzu: grid.create_isuzu(isuzu),
                    "unityMcp": lambda unity=unity: grid.create_unity(unity),
                },
                None,
                12,
                validate=grid.validate,
            )
        else:
            report["status"] = reads.measure(
                {
                    "raveCli": lambda: reads.rave(["status"])["isPlaying"],
                    "isuzuMcp": lambda isuzu=isuzu: reads.tool(isuzu, "play_mode_status")[
                        "isPlaying"
                    ],
                    "unityMcp": lambda unity=unity: (
                        reads.tool(unity, "editor_status")["playMode"] != "stopped"
                    ),
                },
                False,
                30,
            )
            results = reads.measure(
                {
                    "raveCli": coordinates,
                    "isuzuMcp": lambda isuzu=isuzu: [
                        reads.tool(isuzu, op["tool"], **op["args"])["property"]["value"]
                        for op in reads.OPS
                    ],
                    "unityMcp": lambda unity=unity: reads.unity_batch(unity),
                },
                reads.EXPECTED,
                12,
            )
        report[task] = results
        print(task, {k: v["medianMs"] for k, v in results.items()}, flush=True)

with args.out.open("x", encoding="utf-8", newline="\n") as output:
    json.dump(report, output, indent=2)
    output.write("\n")
