"""Test the actual offline Setup and two isolated, identically named projects."""
import argparse
import hashlib
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import subprocess
from workspace import Run
import time
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
DIST = ROOT / "dist" / ("v" + VERSION)
SETUP = DIST / "RAVE-Setup.exe"
KEY = "dev.unitypilot.bridge"
parser = argparse.ArgumentParser()
parser.add_argument("--unity", type=Path, help="Optional Unity 6000.6.10f1 Editor")
parser.add_argument("--keep-artifacts", action="store_true")
options = parser.parse_args()
unity = options.unity
workspace = Run("ab", options.keep_artifacts)
work = workspace.path
app, codex, roaming = work / "local", work / "codex", work / "roaming"
env = dict(os.environ, LOCALAPPDATA=str(app), CODEX_HOME=str(codex), APPDATA=str(roaming))
home = app / "Programs/RAVE"
state = app / "UnityPilot"
skill = codex / "skills/rave/SKILL.md"
cli = home / "rave.exe"
a, b = (work / s / "같은 이름" for s in ("A", "B"))
rel = "Packages/manifest.json"
original = (ROOT / "tests/manifest.json").read_bytes()
for p in (a, b):
    for sub in ("Assets/Editor", "ProjectSettings", "Packages", "Temp"):
        (p / sub).mkdir(parents=True)
    (p / "ProjectSettings/ProjectVersion.txt").write_text("m_EditorVersion: 6000.6.10f1\n")
    (p / rel).write_bytes(original)
    (p / "AGENTS.md").write_bytes(b"keep")
    (p / "Assets/Editor/Fixture.cs").write_text("""
using UnityEditor;
using System.IO;
public static class Fixture {
    [InitializeOnLoadMethod] static void Start() {
        EditorApplication.update += () => {
            if (File.Exists("finish.test")) EditorApplication.Exit(0);
        };
    }
    public static void Check() {
        foreach (var p in UnityEditor.PackageManager.PackageInfo.GetAllRegisteredPackages())
            if (p.name == "dev.unitypilot.bridge") File.WriteAllText("has.test", p.version);
        File.WriteAllText("compiled.test", "ok");
    }
}
""")

def run(*args, project=None, fail=False, exe=cli, live=False):
    cmd = [exe] + ([] if project is None else ["--project", project]) + list(args)
    r = subprocess.run(cmd, cwd=work, env=None if live else env, capture_output=True, timeout=330)
    assert bool(r.returncode) == fail, (cmd, r.stdout[-800:], r.stderr)
    return json.loads(r.stdout)["error" if fail else "result"]

def open_a(present):
    for fn in ("compiled.test", "has.test"):
        (a / fn).unlink(missing_ok=True)
    log = work / ("install.log" if present else "reopen.log")
    r = subprocess.run([unity, "-batchmode", "-quit", "-projectPath", a, "-logFile", log,
                        "-executeMethod", "Fixture.Check"], timeout=240, creationflags=subprocess.CREATE_NO_WINDOW)
    assert r.returncode == 0 and (a / "compiled.test").is_file(), log
    assert (a / "has.test").is_file() == present
    assert (KEY in json.loads((a / "Packages/packages-lock.json").read_bytes())["dependencies"]) == present
    print("PASS A compiled with package" if present else "PASS A reopened and compiled without package")

def test_b():
    proc = subprocess.Popen([unity, "-batchmode", "-unityPilotServer", "-projectPath", b,
                             "-logFile", work / "b.log"], creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        for _ in range(200):
            if proc.poll() is not None:
                raise RuntimeError(work / "b.log")
            if any(t["pid"] == proc.pid and t["online"] for t in run("projects", live=True)):
                break
            time.sleep(1)
        h = run("health", "--check", project=b, live=True)
        assert h["pid"] == proc.pid and h["edition"] == "core" and h["verified"]
        assert run("status", project=b, live=True)["isPlaying"] is False
        print("PASS B live health and status after detaching A", h["roundTripMs"], "ms")
    finally:
        (b / "finish.test").touch()
        proc.wait(timeout=60)

def dry(p, *extra):
    return run("uninstall", "--dry-run", *extra, project=p)

def detach(p, *extra):
    plan = dry(p, *extra)
    assert plan["canRemove"], plan
    return run("uninstall", "--confirm", plan["planId"], *extra, project=p)

damaged = work / "damaged-setup.exe"
payload = bytearray(SETUP.read_bytes())
payload[-52] ^= 1
damaged.write_bytes(payload)
assert subprocess.run([damaged, "--check-bundle"], env=env, capture_output=True, timeout=10).returncode
assert not cli.exists()
for args in (["--check-bundle"], ["--install-global", "--codex"]):
    r = subprocess.run([SETUP, *args], cwd=a, env=env, capture_output=True, timeout=40)
    assert r.returncode == 0, (r.stdout, r.stderr)
assert (a / rel).read_bytes() == original and str(cli) in skill.read_text("utf-8")
assert not subprocess.run([cli], env=env, capture_output=True, timeout=5).returncode
with zipfile.ZipFile(DIST / "RAVE-Core-win-x64.zip") as archive:
    archive.extractall(work)
portable = work / "RAVE-Core-win-x64/rave.exe"
link = Path(run("install", "--global", "--shortcut", exe=portable)["global"]["shortcut"])
assert link.is_relative_to(roaming) and link.is_file()
print("PASS setup, shortcut, non-interactive help, no implicit project edit")
unchanged = [p.read_bytes() for p in (cli, skill)]
for project in (a, b):
    assert run("install", "--edition", "core", project=project)["manifestChanged"]
assert (a / rel).read_bytes() == (b / rel).read_bytes()
assert len(run("projects", "--installed")) == 2
previous_b = (b / rel).read_bytes()
run("install", "--edition", "extended", project=a, fail=True)
assert run("install", "--edition", "full", "--replace", project=a)["edition"] == "extended"
assert (b / rel).read_bytes() == previous_b and unchanged == [p.read_bytes() for p in (cli, skill)]
assert not dry(None, "--global")["canRemove"]
assert detach(a, "--restore")["restored"].startswith("file:")
assert (a / rel).read_bytes() == previous_b
run("install", "--edition", "extended", "--replace", project=a)
lock = a / "Temp/UnityLockfile"
lock.touch()
assert run("uninstall", "--dry-run", project=a, fail=True)["code"] == "busy"
lock.unlink()
for name, content in [("Code.cs", "using UnityPilot.Observer;"), ("Test.asmref", '{"reference":"GUID:5ebcca867f80529bb9d12ead954e8321"}')]:
    path = a / "Assets" / name
    path.write_text(content)
    assert not dry(a)["canRemove"]
    path.unlink()
print("PASS edition isolation, shared file protection, dependency and lock checks")
probe = dry(a)
updated = json.loads((a / rel).read_bytes())
updated["dependencies"]["com.unity.modules.wind"] = "1.0.0"
(a / rel).write_text(json.dumps(updated, indent=2))
assert run("uninstall", "--confirm", probe["planId"], project=a, fail=True)["code"] == "conflict"
if unity:
    open_a(True)

cache = a / "Library/UnityPilot/graph-v1.json"
cache.parent.mkdir(exist_ok=True, parents=True)
cache.write_bytes(b"cache")
user = cache.with_name("user.txt")
user.write_bytes(b"keep")
# Simulate the exact-identity handshake in the sandbox. Verify that another
# project's state survives, and unobserved credentials are never claimed.
key = hashlib.sha256((a / "Assets").as_posix().encode()).hexdigest()[:16]
instance = state / "instances" / (key + ".json")
token = state / "tokens" / (key + ".token")
other = token.with_name("other.token")
token.parent.mkdir(exist_ok=True)
instance.parent.mkdir(exist_ok=True)
token.write_bytes(b"fixture-token-only")
other.write_bytes(b"other")
assert token.as_posix() not in dry(a)["remove"]
class FakeEditor(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def answer(self, data):
        assert self.headers["Authorization"] == "Bearer fixture-token-only"
        self.send_response(200)
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())

    def do_GET(self):
        self.answer(dict(bridgeVersion=VERSION, editorPid=self.server.editor_pid,
                         projectKey=key, state="running", compiling=False, edition="full"))
    def do_POST(self):
        assert self.path == "/tools/play_mode_status"
        self.answer(dict(isPlaying=False, isCompiling=False))
with HTTPServer(("127.0.0.1", 0), FakeEditor) as server:
    instance.write_text(json.dumps(dict(projectName="fixture", projectPath=(a / "Assets").as_posix(),
                                     pid=1234, port=server.server_port, token="fixture-token-only")))
    server.editor_pid = 5678
    threading.Thread(target=server.serve_forever, daemon=True).start()
    assert run("health", "--check", project=a, fail=True)["code"] == "restarted"
    server.editor_pid = 1234
    assert run("health", "--check", project=a)["verified"]
    info = run("projects", "--discover", project=a)["projects"][0]
    assert info["online"] and info["runningVersion"] == VERSION and not info["mismatch"]
    assert run("uninstall", "--dry-run", project=a, fail=True)["code"] == "busy"
    server.shutdown()

assert token.as_posix() in dry(a)["remove"]
assert not detach(a, "--backups")["retained"]
assert not token.exists() and not instance.exists() and other.read_bytes() == b"other"
print("PASS editor identity and scoped token cleanup")
assert not cache.exists() and user.read_bytes() == b"keep"
assert (b / rel).read_bytes() == previous_b
updated["dependencies"].pop(KEY)
assert updated == json.loads((a / rel).read_bytes())
assert (a / "AGENTS.md").read_bytes() == b"keep"
print("PASS stale plan rejected, precise detach and user data retained")
if unity:
    open_a(False)
    assert run("uninstall", "--verify", project=a)["verified"]
    assert any(row["state"] == "removed_verified" for row in run("projects", "--installed"))
    print("PASS automatic removal verification using fresh batch log and lock")
    test_b()
    (b / "finish.test").unlink()

run("install", project=a)
assert not dry(None, "--global")["canRemove"]
detach(a)
detach(b)
if unity:
    assert run("uninstall", "--verify", project=b)["verified"]
assert (b / rel).read_bytes() == original
legacy = work / "old"
for folder in ("Assets", "Packages", "ProjectSettings", "Library/UnityPilot"):
    (legacy / folder).mkdir(parents=True)
(legacy / rel).write_bytes(previous_b)
(legacy / "ProjectSettings/ProjectVersion.txt").write_bytes((a / "ProjectSettings/ProjectVersion.txt").read_bytes())
external_data = legacy / "Library/UnityPilot/graph-v1.json"
external_data.write_bytes(b"keep")
assert run("uninstall", "--dry-run", project=legacy, fail=True)["code"] == "conflict"
assert detach(legacy, "--adopt")["detached"]
assert external_data.read_bytes() == b"keep"
assert not dry(legacy)["remove"]
# Simulate interruption after replacement but before recording completion.
path = next(p for p in (state / "managed/projects").glob("*.json")
            if json.loads(p.read_bytes())["path"] == b.as_posix())
receipt = json.loads(path.read_bytes())
journal = dict(path=b.as_posix(), pending=dict(before="old", after=receipt["after"], committed=receipt))
path.write_text(json.dumps(journal))
assert dry(b)["alreadyDetached"]
(b / rel).write_bytes(original + b" ")
assert run("uninstall", "--dry-run", project=b, fail=True)["code"] == "conflict"
(b / rel).write_bytes(original)
print("PASS legacy opt-in and interrupted journal reconciliation")
skill.write_bytes(b"custom")
assert run("install", "--global", "--codex", exe=portable, fail=True)["code"] == "conflict"
plan = dry(None, "--global")
assert plan["canRemove"] and plan["preserve"], plan
run("uninstall", "--global", "--confirm", plan["planId"], exe=portable)
assert not cli.exists() and not link.exists() and skill.read_bytes() == b"custom"
print("PASS reinstall, global removal and custom skill preservation")
workspace.finish()
