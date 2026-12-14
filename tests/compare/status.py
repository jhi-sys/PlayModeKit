"""Compare fresh CLI processes and initialized MCP clients against the same test Editor.

Use the isolated project in tests/compare/README.md. Python 3.11+, standard library only.
No project configuration, credentials, stdout from the Editor or full paths are saved.
"""

import argparse
import hashlib
import http.client
import itertools
import json
import os
import platform
import shutil
import statistics
import subprocess
import time
from pathlib import Path

root = Path(__file__).resolve().parents[2]
editor = root / ".build/compare12"
tools = root / ".build/compare-tools"
official = tools / "unity.exe"
pilot = tools / "UnityPilot-win-x64/unitypilot.exe"
isuzu = Path(shutil.which("isuzu-unity-cli") or "isuzu-unity-cli.exe")


class Mcp:
    def __init__(self):
        self.p = subprocess.Popen(
            [official, "mcp", "--project-path", editor],
            cwd=editor,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
        )
        self.seq = 0
        self.hello = self.call(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "status-timing", "version": "1.0"},
            },
        )
        self.call("notifications/initialized", {}, notify=True)

    def call(self, method, params, notify=False):
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        self.seq += 1
        if not notify:
            message["id"] = self.seq
        self.p.stdin.write(json.dumps(message).encode() + b"\n")
        self.p.stdin.flush()
        if notify:
            return
        for line in self.p.stdout:
            entry = json.loads(line)
            if entry.get("id") == self.seq:
                assert "result" in entry, entry.get("error")
                return entry["result"]
        raise RuntimeError("The MCP process stopped.")

    def close(self):
        self.p.stdin.close()
        try:
            self.p.wait(timeout=8)
        except subprocess.TimeoutExpired:
            self.p.terminate()
            self.p.wait(timeout=8)


class EditorMcp:
    def __init__(self, folder):
        asset_path = (editor / "Assets").as_posix()
        key = hashlib.sha256(asset_path.encode()).hexdigest()[:16]
        file = Path(os.environ["LOCALAPPDATA"]) / folder / "instances" / (key + ".json")
        info = json.loads(file.read_bytes())
        if info["projectPath"] != asset_path or int(info["pid"]) != int(
            (editor / "ready.test").read_text()
        ):
            raise ValueError("Unexpected project or Editor instance")
        self.connection = http.client.HTTPConnection("127.0.0.1", int(info["port"]), timeout=10)
        self.headers = {
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
            "Authorization": "Bearer " + info["token"],
        }
        self.seq = 0
        self.hello = self.call(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "status-timing", "version": "1.0"},
            },
        )
        self.headers["MCP-Protocol-Version"] = self.hello["protocolVersion"]
        self.call("notifications/initialized", {}, notify=True)

    def call(self, method, params, notify=False):
        self.seq += 1
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if not notify:
            message["id"] = self.seq
        self.connection.request(
            "POST", "/mcp", body=json.dumps(message).encode(), headers=self.headers
        )
        response = self.connection.getresponse()
        body = response.read()
        if response.status not in (200, 202, 204):
            raise RuntimeError("Unexpected HTTP status " + str(response.status))
        if not notify:
            entry = json.loads(body)
            assert entry["id"] == self.seq
            return entry["result"]

    def close(self):
        self.connection.close()


N = 60
WARMUP = 6
EXE = {"unitypilot": pilot, "isuzu": isuzu, "unity": official}
COMMANDS = {
    "unitypilot": ["status"],
    "isuzu": ["call", "play_mode_status"],
    "unity": ["command", "editor", "status", "--json"],
}


def check(name, payload):
    if name == "unity":
        assert Path(payload["projectPath"]).samefile(editor)
        assert payload["playMode"] == "stopped" and payload["compiling"] is False
    else:
        assert payload["isPlaying"] is False and payload["isCompiling"] is False


def measure(label, run):
    orders = list(itertools.permutations(EXE))
    result = {name: [] for name in EXE}
    for i in range(N + WARMUP):
        for name in orders[i % len(orders)]:
            elapsed = run(name)
            if i >= WARMUP:
                result[name].append(round(elapsed, 6))
    summary = {}
    for name, samples in result.items():
        summary[name] = {
            "medianMs": round(statistics.median(samples), 3),
            "p95Ms": round(sorted(samples)[(95 * N + 99) // 100 - 1], 3),
            "samplesMs": samples,
        }
        print(label, name, summary[name]["medianMs"], summary[name]["p95Ms"], flush=True)
    return summary


def cli(name, version=False):
    cmd = [EXE[name]] + (["--version"] if version else COMMANDS[name])
    start = time.perf_counter_ns()
    proc = subprocess.run(cmd, cwd=editor, capture_output=True, check=True, timeout=20)
    elapsed = (time.perf_counter_ns() - start) / 1e6
    if version:
        assert proc.stdout.decode().strip() == versions[name]["version"]
    else:
        payload = json.loads(proc.stdout)
        check(name, payload["result"] if name == "unitypilot" else payload)
    return elapsed


def mcp(name):
    tool = "editor_status" if name == "unity" else "play_mode_status"
    start = time.perf_counter_ns()
    payload = clients[name].call("tools/call", {"name": tool, "arguments": {}})
    elapsed = (time.perf_counter_ns() - start) / 1e6
    assert not payload.get("isError")
    check(name, json.loads(payload["content"][0]["text"]))
    return elapsed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", choices=("check", "1", "2", "3"))
    args = parser.parse_args()
    if not __debug__:
        raise SystemExit("Run with assertions enabled.")
    if args.trial == "check":
        N, WARMUP = 6, 0
    if not all((editor / f).is_file() for f in ("benchmark.test", "ready.test")):
        raise SystemExit("Start the isolated comparison fixture first.")
    if (editor / "finish.test").exists():
        raise SystemExit("The test session is closed.")
    if not all(p.is_file() for p in EXE.values()):
        raise SystemExit("Check the three executables in tests/compare/README.md")
    version = (
        (editor / "ProjectSettings/ProjectVersion.txt")
        .read_text(encoding="utf-8")
        .splitlines()[0]
        .split(":", 1)[1]
        .strip()
    )
    version_path = editor / "Packages/packages-lock.json"
    versions = {
        name: {
            "version": subprocess.check_output([exe, "--version"], cwd=editor).decode().strip(),
            "bytes": exe.stat().st_size,
            "sha256": hashlib.sha256(exe.read_bytes()).hexdigest(),
        }
        for name, exe in EXE.items()
    }
    versions["unity"]["pipeline"] = json.loads(version_path.read_bytes())["dependencies"][
        "com.unity.pipeline"
    ]["version"]
    info = {
        "os": platform.platform(),
        "python": platform.python_version(),
        "editor": version,
        "executables": versions,
        "warmups": WARMUP,
        "samples": N,
        "order": "cycle all six permutations",
        "p95": "nearest rank",
    }
    info["version"] = measure("version", lambda name: cli(name, True))
    info["statusCli"] = measure("statusCli", cli)
    clients = {}
    try:
        clients["unity"] = Mcp()
        clients["unitypilot"] = EditorMcp("UnityPilot")
        clients["isuzu"] = EditorMcp("UnityMCP")
        for name, client in clients.items():
            assert client.hello["serverInfo"]["version"] == versions[name]["version"]
        info["statusMcp"] = measure("statusMcp", mcp)
    finally:
        for client in clients.values():
            client.close()
    print("All responses validated.")
    if args.trial != "check":
        report = root / ".build" / f"status-{args.trial}.json"
        with report.open("x", encoding="utf-8") as out:
            json.dump(info, out, indent=2)
        print(report.name)
