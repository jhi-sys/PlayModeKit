"""Optional Windows console regression. Test dependency only: pywinpty."""

import os
import json
import re
from pathlib import Path
import argparse
from workspace import Run
import threading
import time
import tomllib
from winpty import PtyProcess

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
setup = root / "dist" / ("v" + version) / "RAVE-Setup.exe"
up, down, enter, esc = "\x1b[A", "\x1b[B", "\r", "\x1b"
parser = argparse.ArgumentParser()
parser.add_argument("--keep-artifacts", action="store_true")
workspace = Run("pty", parser.parse_args().keep_artifacts)
work = workspace.path
env = dict(
    os.environ,
    NO_COLOR="1",
    LOCALAPPDATA=str(work / "local"),
    CODEX_HOME=str(work / "codex"),
    APPDATA=str(work / "roaming"),
)
cli = work / "local/Programs/RAVE/rave.exe"


def session(exe, steps, dimensions=(20, 54)):
    child = PtyProcess.spawn([str(exe)], cwd=str(work), env=env, dimensions=dimensions)
    chunks = []

    def drain():
        try:
            while True:
                chunks.append(child.read(4096))
        except (EOFError, OSError):
            pass

    threading.Thread(target=drain, daemon=True).start()
    try:
        for needle, keys in [*steps, (None, None)]:
            deadline = time.monotonic() + 18
            while time.monotonic() < deadline:
                if needle is None and not child.isalive():
                    assert child.exitstatus == 0
                    return
                if needle and needle in re.sub(r"\x1b\[[\d;]*m", "", "".join(chunks)):
                    if needle == "Language" and "NO_COLOR" in env:
                        assert "[38;2;" not in "".join(chunks)
                    if needle == "Cloud Atelier" and "NO_COLOR" not in env:
                        assert "[38;2;" in "".join(chunks)
                    chunks.clear()
                    for key in keys:
                        child.write(key)
                        time.sleep(0.18)
                    break
                time.sleep(0.04)
            else:
                raise AssertionError(
                    (needle, re.sub(r"\x1b\[[\d;]*[mKH]", "", "".join(chunks))[-1700:])
                )
    finally:
        child.close(force=True)


session(setup, [("Language", [enter]), ("사용자 설치", [esc])])
assert not cli.exists()
print("PASS Korean menu and cancellation")
session(
    setup,
    [
        ("Language", [down, enter]),
        ("User setup", [enter]),
        ("Installed", [enter]),
        ("Projects", [esc]),
    ],
)
assert cli.is_file() and (work / "codex/skills/rave/SKILL.md").is_file()
assert list((work / "roaming").rglob("RAVE.lnk"))
print("PASS keyboard Setup in English with a narrow terminal")
session(cli, [("Add project", [up, enter])])
print("PASS saved language and CLI keyboard exit")

project = work / "Cloud Atelier"
for folder in (
    "Assets",
    "ProjectSettings",
    "Packages",
    "Temp",
    "Previous/Editor/Handlers",
):
    (project / folder).mkdir(parents=True)
(project / "ProjectSettings/ProjectVersion.txt").write_text(
    "m_EditorVersion: 6000.6.10f1"
)
(project / "Previous/Editor/Handlers/CodeExecutor.cs").touch()
name = "dev.unitypilot.bridge"
(project / "Previous/package.json").write_text(
    json.dumps({"name": name, "version": "1.0.0"})
)
manifest = project / "Packages/manifest.json"
old = json.dumps({"dependencies": {name: "file:../Previous"}}).encode()
manifest.write_bytes(old)
hub = work / "roaming/UnityHub/projects-v1.json"
hub.parent.mkdir(parents=True)
hub.write_text(json.dumps({"data": {"entry": {"path": str(project)}}}))
lock = project / "Temp/UnityLockfile"
lock.touch()
env.pop("NO_COLOR", None)
session(
    cli,
    [("Cloud Atelier", ["/", "atelier", enter]), ("save and close", [esc, esc, esc])],
    (25, 88),
)
assert manifest.read_bytes() == old
print("PASS color dashboard, search and open-project protection")
lock.unlink()
session(
    cli,
    [
        ("Cloud Atelier", [enter]),
        ("keep edition", [enter]),
        ("Cancel", [enter]),
        ("keep edition", [esc, esc]),
    ],
)
assert manifest.read_bytes() == old
session(
    cli,
    [
        ("Cloud Atelier", [enter]),
        ("keep edition", [enter]),
        ("Cancel", [down, enter]),
        ("Package updated", [enter]),
        ("Restore previous", [down, enter]),
        ("Cancel", [down, enter]),
        ("Restored.", [enter]),
        ("keep edition", [esc, esc]),
    ],
    (27, 94),
)
assert manifest.read_bytes() == old
print("PASS cancel, edition-preserving update and restore at the keyboard")

external = work / "외부 프로젝트"
for f in ("ProjectSettings", "Packages", "Assets"):
    (external / f).mkdir(parents=True)
(external / "ProjectSettings/ProjectVersion.txt").touch()
(external / "Packages/manifest.json").write_bytes(b'{"dependencies":{}}')
session(
    cli,
    [
        ("Cloud Atelier", [down, enter]),
        ("Drop a Unity", [f'"{external}"', enter]),
        ("Install bridge", [esc]),
        ("외부 프로젝트", [esc]),
    ],
    (24, 86),
)
assert (external / "Packages/manifest.json").read_bytes() == b'{"dependencies":{}}'
print(
    "PASS pasted Korean path, rediscovery after returning and no implicit registration"
)

session(
    cli,
    [
        ("Cloud Atelier", ["/", "외부"]),
        ("/ 외부", [enter]),
        ("Install bridge", [enter]),
        ("Team project", [down, enter]),
        ("Cancel", [down, enter]),
        ("Git URL saved", [enter]),
        ("Connection diagnostics", [down, enter]),
        ("Retry", [esc, esc, esc, esc]),
    ],
    (27, 94),
)
assert json.loads((external / "Packages/manifest.json").read_bytes())["dependencies"][
    name
] == (f"https://github.com/jhi-sys/RAVE.git?path=/Packages/{name}#v{version}")
print("PASS keyboard team install and offline diagnostics")

# Simulate removal via Unity after restoring the 1.0.0 Full fixture.
empty = b'{"dependencies":{"untouched":"1.0.0"}}'
manifest.write_bytes(empty)
find_project = [("Cloud Atelier", ["/", "atelier", enter])]
session(
    cli,
    find_project + [
        ("Reinstall Core", [down, down, down, enter]),
        ("dev.unitypilot.bridge", [enter]),
        ("Show details", [down, down, enter]),
        ("Cancel", [enter]),
        ("Archive old record", [esc, esc, esc]),
    ],
    (28, 94),
)
assert manifest.read_bytes() == empty
session(
    cli,
    find_project + [
        ("Reinstall Extended", [enter]),
        ("Cancel", [down, enter]),
        ("Package updated", [enter]),
        ("Remove from project", [esc, esc, esc]),
    ],
    (28, 94),
)
assert f"{version}-core" in json.loads(manifest.read_bytes())["dependencies"][name]
manifest.write_bytes(empty)
session(
    cli,
    find_project + [
        ("Archive old record", [down, down, enter]),
        ("Cancel", [down, enter]),
        ("Old record archived", [enter]),
        ("Install bridge", [esc, esc, esc]),
    ],
    (28, 94),
)
assert manifest.read_bytes() == empty
print("PASS detached bridge details, cancellation, reinstall and record-only recovery")
workspace.finish()
