"""Fresh, throwaway Unity project for release and MCP comparisons."""

import hashlib
import json
import shutil
import subprocess
import sys
import time
import zipfile
from contextlib import contextmanager
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from workspace import ROOT, Run

EDITOR = "6000.6.10f1"
PREVIOUS = "a411d6c0b55849135bac43d545e2142e9a7ba19ce465bf714ceecec60cab0150"
ISUZU = "444f1a3cb10d7a3d49694cb8a4902343b124b635"


@contextmanager
def editor(unity, version, case, isuzu=None):
    if not __debug__:
        raise ValueError("Assertions required")
    run = Run("ab")
    folder = run.path
    project = folder / "Project"
    for sub in ("Assets/Editor", "ProjectSettings", "Packages"):
        (project / sub).mkdir(parents=True)
    (project / "ProjectSettings/ProjectVersion.txt").write_text(f"m_EditorVersion: {EDITOR}\n")
    archive = ROOT / f"dist/v{version}/RAVE-Core-win-x64.zip"
    if version == "1.8.0":
        assert hashlib.sha256(archive.read_bytes()).hexdigest() == PREVIOUS
    with zipfile.ZipFile(archive) as src:
        src.extractall(folder)
    release = folder / "RAVE-Core-win-x64"
    manifest = json.loads((ROOT / "tests/manifest.json").read_bytes())
    deps = manifest["dependencies"]
    package = "dev.unitypilot.bridge"
    deps[package] = "file:" + (release / "Packages" / package).as_posix()
    args = []
    if isuzu:
        package = "jp.shiranui-isuzu.unity-mcp"
        src = folder / "isuzu.zip"
        subprocess.run(
            ["git", "-C", isuzu, "archive", "--format=zip", "-o", src, ISUZU, "--", package],
            check=True,
        )
        with zipfile.ZipFile(src) as files:
            files.extractall(folder)
        deps[package] = "file:" + (folder / package).as_posix()
        deps["com.unity.pipeline"] = "1.1.0"
        fixture = {"read64": "ReadFixture", "create100": "GridFixture"}[case]
        for name in ("CompareEditor", "GridCheck", fixture):
            shutil.copyfile(HERE / (name + ".cs"), project / "Assets/Editor" / (name + ".cs"))
        (project / "benchmark.test").touch()
        if case == "create100":
            (project / "grid.test").touch()
        args = ["-executeMethod", fixture + ".Start"]
    else:
        shutil.copytree(ROOT / "tests/fixture", project / "Assets", dirs_exist_ok=True)
    (project / "Packages/manifest.json").write_text(json.dumps(manifest))
    exe = release / "rave.exe"
    proc = subprocess.Popen(
        [
            unity,
            "-batchmode",
            "-force-d3d11",
            "-unityPilotServer",
            "-projectPath",
            project,
            "-logFile",
            folder / "bench.log",
            *args,
        ],
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    try:
        deadline = time.monotonic() + 240
        while time.monotonic() < deadline and proc.poll() is None:
            if not isuzu or (project / "ready.test").exists():
                reply = subprocess.run(
                    [exe, "--project", project, "health", "--check"],
                    capture_output=True,
                    check=False,
                    timeout=30,
                )
                if reply.returncode == 0:
                    h = json.loads(reply.stdout)["result"]
                    if h.get("ready") and h["verified"]:
                        assert h["pid"] == proc.pid and h["bridgeVersion"] == version
                        assert h["edition"] == "core" and h["unity"].startswith(EDITOR)
                        break
            time.sleep(1)
        else:
            raise TimeoutError("See " + str(folder / "bench.log"))
        yield project, exe
    finally:
        if proc.poll() is None:
            if isuzu:
                (project / "finish.test").touch()
            else:
                subprocess.run(
                    [exe, "--project", project, "call", "fixture_quit"],
                    capture_output=True,
                    check=False,
                    timeout=30,
                )
            try:
                proc.wait(timeout=30)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=30)
                raise
    assert proc.returncode == 0
    run.finish()
