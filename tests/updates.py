"""Exercise pre-manager Full/Standard packages, mixed sources and safe migration."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
SETUP = ROOT / "dist" / ("v" + VERSION) / "UnityPilot-Setup.exe"
KEY = "dev.unitypilot.bridge"
REL = Path("Packages") / KEY
PROBE = ROOT / "target/release/unitypilot.exe"


def write(file, data):
    file.parent.mkdir(exist_ok=True, parents=True)
    file.write_text(json.dumps(data), encoding="utf-8")


def package(folder, v="1.0.0", full=False):
    write(folder / "package.json", {"name": KEY, "version": v})
    if full:
        cs = folder / "Editor/Handlers/CodeExecutor.cs"
        cs.parent.mkdir(parents=True, exist_ok=True)
        cs.touch()


def project(path, uri):
    for folder in ("Assets", "Packages", "ProjectSettings", "Temp"):
        (path / folder).mkdir(parents=True)
    (path / "ProjectSettings/ProjectVersion.txt").write_text(
        "m_EditorVersion: 6000.6.10f1"
    )
    m = path / "Packages/manifest.json"
    m.write_bytes(
        b'\xef\xbb\xbf{\r\n "dependencies": {"other": "1.2.3", "dev.unitypilot.bridge": '
        + json.dumps(uri).encode()
        + b"}\r\n}"
    )
    return m


with tempfile.TemporaryDirectory(prefix="UnityPilot update ") as temp:
    w = Path(temp)
    user = w / "local/Programs/UnityPilot"
    cli = user / "unitypilot.exe"
    skill = w / "codex/skills/unitypilot"
    env = dict(
        os.environ,
        LOCALAPPDATA=str(w / "local"),
        APPDATA=str(w / "roaming"),
        CODEX_HOME=str(w / "codex"),
    )

    def run(*args, root=None, exe=cli, error=None):
        cmd = (
            [exe, "--budget", "1048576"]
            + ([] if root is None else ["--project", root])
            + list(args)
        )
        proc = subprocess.run(cmd, cwd=w, env=env, capture_output=True, timeout=30)
        value = json.loads(proc.stdout)
        if error:
            assert proc.returncode and value["error"]["code"] == error, (cmd, value)
            return value["error"]
        assert not proc.returncode and value["ok"], (cmd, value, proc.stderr)
        return value["result"]

    def scan(root=None):
        return run("projects", "--discover", root=root, exe=PROBE)

    def setup():
        p = subprocess.run(
            [SETUP, "--install-global", "--codex"],
            cwd=w,
            env=env,
            capture_output=True,
            timeout=40,
        )
        assert not p.returncode, (p.stdout, p.stderr)

    portable = w / "Portable"
    old = portable / "unitypilot.exe"
    package(portable / REL)
    # This is deliberately not executable. Discovery must read metadata only.
    old.write_bytes(b"do not execute")
    shutil.copytree(ROOT / "skills/unitypilot", portable / "skills/unitypilot")
    shutil.copytree(portable / "skills/unitypilot", skill)
    template = (skill / "SKILL.md").read_bytes()
    (skill / "SKILL.md").write_bytes(
        template.replace(b"'unitypilot.exe'", f"'{old}'".encode())
    )
    (skill / ".unitypilot-install").write_text(str(old))
    full = w / "Full archive" / REL
    package(full, full=True)
    a, b = w / "A/테스트", w / "B/테스트"
    ma = project(a, "file:" + full.as_posix())
    mb = project(b, "file:../../../Portable/" + REL.as_posix())
    initial, other = ma.read_bytes(), mb.read_bytes()
    git = w / "Git"
    embedded = w / "Embedded"
    future = w / "Future"
    broken = w / "Broken"
    unknown = w / "Unknown"
    project(git, "https://example.invalid/bridge.git")
    project(embedded, "file:" + full.as_posix())
    package(embedded / REL)
    for p, v in [(future, "99.0.0"), (broken, None), (unknown, "invalid")]:
        project(p, "file:../legacy")
        if v:
            package(p / "legacy", v)
    dirs = [a, b, git, embedded, future, broken, unknown]
    write(
        w / "roaming/UnityHub/projects-v1.json",
        {"data": {str(p): {"path": str(p)} for p in dirs}},
    )
    sys = scan()["system"]
    assert (
        sys["skill"] == {"state": "other_cli", "version": "1.0.0"}
        and sys["canRegisterSkill"]
    )
    assert not (w / "local").exists()
    (skill / "SKILL.md").write_bytes(b"local edits")
    assert scan()["system"]["skill"]["state"] == "modified"
    assert not scan()["system"]["canRegisterSkill"]
    conflict = subprocess.run(
        [SETUP, "--install-global", "--codex"],
        cwd=w,
        env=env,
        capture_output=True,
        timeout=40,
    )
    assert (
        conflict.returncode
        and not cli.exists()
        and (skill / "SKILL.md").read_bytes() == b"local edits"
    )
    (skill / "SKILL.md").write_bytes(
        template.replace(b"'unitypilot.exe'", f"'{old}'".encode())
    )
    setup()
    assert ma.read_bytes() == initial and mb.read_bytes() == other
    assert scan()["system"]["skill"] == {"state": "installed", "version": VERSION}
    assert run("projects", "--installed") == []
    print(
        "PASS read-only legacy discovery, portable skill migration, custom skill preservation"
    )
    write(
        w / "local/UnityPilot/managed/menu.json",
        {"format": "unitypilot-menu-v1", "recent": [str(a), str(a)]},
    )
    rows = scan()["projects"]
    assert len(rows) == len(dirs)
    by_path = {Path(r["path"]): r for r in rows}
    assert set(by_path[a]["origins"]) == {"hub", "recent"}
    for p, why in [
        (git, "external"),
        (embedded, "external"),
        (broken, "broken"),
        (unknown, "unknown"),
        (future, "newer"),
    ]:
        assert by_path[p]["state"] == why, (p, by_path[p])
        previous = (p / "Packages/manifest.json").read_bytes()
        failure = subprocess.run(
            [cli, "--project", p, "install", "--update"],
            cwd=w,
            env=env,
            capture_output=True,
            timeout=10,
        )
        assert (
            failure.returncode
            and previous == (p / "Packages/manifest.json").read_bytes()
        )
    print(
        "PASS deduplication and Git, embedded, broken, unknown and newer package protection"
    )
    run("install", "--update", error="usage")
    run("install", "--update", "--edition", "standard", root=a, error="usage")
    revision = by_path[a]["revision"]
    lock = a / "Temp/UnityLockfile"
    lock.touch()
    assert scan(a)["projects"][0]["open"]
    run("install", "--update", root=a, error="busy")
    lock.unlink()
    ma.write_bytes(initial + b"\r\n")
    run("install", "--update", "--expect", revision, root=a, error="conflict")
    assert ma.read_bytes() == initial + b"\r\n"
    ma.write_bytes(initial)
    marker = full / "Editor/Handlers/CodeExecutor.cs"
    marker.unlink()
    run("install", "--update", "--expect", revision, root=a, error="conflict")
    assert ma.read_bytes() == initial
    marker.touch()
    for p, m, original, kind in [(a, ma, initial, "full"), (b, mb, other, "standard")]:
        info = scan(p)["projects"]
        assert (
            len(info) == 1
            and info[0]["state"] == "update"
            and info[0]["edition"] == kind
        )
        assert info[0]["version"] == "1.0.0" and not info[0]["managed"]
        result = run("install", "--update", "--expect", info[0]["revision"], root=p)
        assert (
            result["edition"] == kind
            and Path(result["backup"]).read_bytes() == original
        )
        assert (f"{VERSION}-{kind}").encode() in m.read_bytes()
        updated = scan(p)["projects"][0]
        assert (
            updated["version"] == VERSION
            and updated["previousVersion"] == "1.0.0"
            and updated["managed"]
        )
        run("install", "--update", root=p, error="conflict")
        plan = run("uninstall", "--restore", "--dry-run", root=p)
        run("uninstall", "--restore", "--confirm", plan["planId"], root=p)
        assert m.read_bytes() == original
        assert ma.read_bytes() == initial and mb.read_bytes() == other
    print(
        "PASS explicit selection, open editor, stale review, Full/Standard upgrade and exact BOM/CRLF restore"
    )
