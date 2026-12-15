"""Exercise pre-manager Full/Standard packages, mixed sources and safe migration."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
SETUP = ROOT / "dist" / ("v" + VERSION) / "RAVE-Setup.exe"
KEY = "dev.unitypilot.bridge"
REL = Path("Packages") / KEY
PROBE = ROOT / "target/release/rave.exe"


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


with tempfile.TemporaryDirectory(prefix="RAVE update ") as temp:
    # Windows runners can spell TEMP with an 8.3 alias. Discovery returns
    # canonical project roots, even when Hub reports a short path.
    w = Path(temp).resolve()
    user = w / "local/Programs/RAVE"
    cli = user / "rave.exe"
    skill = w / "codex/skills/rave"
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
    old = portable / "rave.exe"
    package(portable / REL)
    # This is deliberately not executable. Discovery must read metadata only.
    old.write_bytes(b"do not execute")
    shutil.copytree(ROOT / "skills/rave", portable / "skills/rave")
    shutil.copytree(portable / "skills/rave", skill)
    template = (skill / "SKILL.md").read_bytes()
    (skill / "SKILL.md").write_bytes(
        template.replace(b"'rave.exe'", f"'{old}'".encode())
    )
    (skill / ".rave-install").write_text(str(old))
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
        {"data": {str(p): {"path": str(Path(temp) / p.relative_to(w))} for p in dirs}},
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
        template.replace(b"'rave.exe'", f"'{old}'".encode())
    )
    # Older global installs own their CLI and skill independently. A valid
    # receipt allows read-only discovery even when their binaries can't run.
    state = w / "local/UnityPilot/managed"
    previous = [
        ("PlayModeKit", "playmodekit-global.json", "1.5.0"),
        ("UnityPilot", "global.json", "1.3.0"),
    ]
    for name, receipt, version in previous:
        legacy = user.with_name(name) / (name.lower() + ".exe")
        legacy.parent.mkdir(parents=True)
        legacy.write_bytes(name.encode())
        write(
            state / receipt,
            {"cliVersion": version, "files": {legacy.name: hashlib.sha256(name.encode()).hexdigest()}},
        )
    custom = skill.with_name("playmodekit") / "SKILL.md"
    custom.parent.mkdir(parents=True)
    custom.write_bytes(b"customized PlayModeKit skill")
    setup()
    system = scan()["system"]
    assert system["legacySkill"] and system["previousInstalls"] == [
        {"name": name, "version": version} for name, _, version in previous
    ]
    assert str(cli) in (skill / "SKILL.md").read_text("utf-8")
    assert custom.read_bytes() == b"customized PlayModeKit skill"
    legacy.write_bytes(b"changed")
    assert [p["name"] for p in scan()["system"]["previousInstalls"]] == ["PlayModeKit"]
    print("PASS previous installs, receipt verification, independent CLI and Codex skill")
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
    run("install", "--update", "--edition", "core", root=a, error="usage")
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
    for p, m, original, kind in [(a, ma, initial, "extended"), (b, mb, other, "core")]:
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
        "PASS explicit selection, open editor, stale review, Extended/Core upgrade and exact BOM/CRLF restore"
    )

    def preview():
        return run("uninstall", "--global", "--dry-run", exe=PROBE)

    team = w / "Shared"
    mt = project(team, "")
    clean = b'\xef\xbb\xbf{\r\n "dependencies": {"other":"1.0.0"}\r\n}'
    mt.write_bytes(clean)
    pin = f"https://github.com/zb2b/RAVE.git?path=/Packages/{KEY}#v{VERSION}"
    run("install", "--team", error="usage")
    for extra in (["--replace"], ["--update"], ["--edition", "extended"]):
        run("install", "--team", *extra, root=team, error="usage")
    for existing in (a, git, embedded):
        run("install", "--team", root=existing, error="conflict")
    # The repository transfer must not silently migrate a team's pinned dependency.
    legacy = w / "Previous owner"
    previous = f"https://github.com/jhi-sys/RAVE.git?path=/Packages/{KEY}#v1.9.0"
    old_manifest = project(legacy, previous)
    saved = old_manifest.read_bytes()
    run("install", "--team", root=legacy, error="conflict")
    assert old_manifest.read_bytes() == saved
    old_row = scan(legacy)["projects"][0]
    assert old_row["state"] == "external" and old_row["requestedVersion"] == "1.9.0"
    tlock = team / "Temp/UnityLockfile"
    tlock.touch()
    run("install", "--team", root=team, error="busy")
    tlock.unlink()
    assert mt.read_bytes() == clean
    install = run(
        "install",
        "--team",
        "--expect",
        scan(team)["projects"][0]["revision"],
        root=team,
    )
    assert (
        install["edition"] == "core"
        and Path(install["backup"]).read_bytes() == clean
    )
    pinned = mt.read_bytes()
    assert json.loads(pinned)["dependencies"] == {"other": "1.0.0", KEY: pin}
    assert (
        not run("install", "--team", root=team)["changed"] and mt.read_bytes() == pinned
    )
    row = scan(team)["projects"][0]
    assert row["state"] == "external" and row["upmSource"] == "git"
    assert row["requestedVersion"] == VERSION and not row["resolvedCommit"]
    for entry, expected in [(pin + "-other", None), (pin, "a" * 40)]:
        write(
            mt.with_name("packages-lock.json"),
            {
                "dependencies": {
                    KEY: {"version": entry, "source": "git", "hash": "a" * 40}
                }
            },
        )
        assert scan(team)["projects"][0]["resolvedCommit"] == expected
    assert preview()["canRemove"]
    print(
        "PASS Team Git pin, no overwrite, matching lock only, idempotence and independent removal"
    )

    # A manually copied file: entry is still a real reference. A separate
    # portable package must not pin this machine's user installation.
    assert preview()["canRemove"]
    permit = preview()["planId"]
    existing = w / "Copied folder"
    home_pkg = user / "versions" / (VERSION + "-core") / REL
    manifest = project(existing, "file:" + home_pkg.as_posix())
    original = manifest.read_bytes()
    hubfile = w / "roaming/UnityHub/projects-v1.json"
    write(hubfile, {"data": [{"path": str(existing)}, {"path": str(a)}]})
    assert not scan(existing)["projects"][0]["managed"]
    assert preview()["blockedBy"] == [existing.as_posix()]
    run("uninstall", "--global", "--confirm", permit, exe=PROBE, error="conflict")
    assert cli.exists() and manifest.read_bytes() == original
    registered = run("install", "--edition", "standard", "--replace", root=existing)
    assert registered["registered"] and not registered["manifestChanged"]
    assert (
        scan(existing)["projects"][0]["managed"] and manifest.read_bytes() == original
    )
    moved = w / "Renamed project"
    existing.rename(moved)
    assert scan(moved)["projects"][0]["movedFrom"] == existing.as_posix()
    movedfile = moved / "Packages/manifest.json"
    movedfile.write_bytes(original + b" ")
    run("install", "--register", "--from", existing, root=moved, error="conflict")
    movedfile.write_bytes(original)
    transfer = run("install", "--register", "--from", existing, root=moved)
    assert transfer["movedFrom"] == existing.as_posix()
    assert scan(moved)["projects"][0]["managed"] and movedfile.read_bytes() == original
    assert preview()["blockedBy"] == [moved.as_posix()]
    run("install", "--register", error="usage")
    run("install", "--register", "--update", root=moved, error="usage")
    print(
        "PASS shared package references, stale global plan, record-only adoption and explicit move"
    )
    corrupt = w / "local/UnityPilot/managed/projects/invalid.json"
    write(corrupt, {})
    assert scan()["warnings"][0]["state"] == "invalid_record"
    assert not scan(moved)["warnings"] and scan(moved)["projects"][0]["managed"]
    assert corrupt.as_posix() in preview()["blockedBy"]
    corrupt.write_text("{")
    assert scan()["warnings"] and len(scan()["projects"]) >= 2
    assert run("projects", "--installed", root=moved)[0]["state"] == "registered"
    assert not preview()["canRemove"]
    print(
        "PASS corrupt records isolated for discovery and retained as blockers for shared removal"
    )

    # A user removed the previous package in Unity, without using RAVE.
    stale = w / "Detached"
    mf = project(stale, "file:../unused")
    empty = b'\xef\xbb\xbf{\r\n "dependencies": {"other": "1.2.3"}\r\n}'
    mf.write_bytes(empty)
    key = hashlib.sha256(stale.as_posix().lower().encode()).hexdigest()
    receipt = state / "projects" / (key + ".json")
    old_pkg = user.parent / "PlayModeKit/versions/1.5.0-standard" / REL
    prior = dict(path=stale.as_posix(), version="1.5.0", edition="standard",
                 uri="file:" + old_pkg.as_posix())
    write(receipt, prior)

    def stale_row():
        return scan(stale)["projects"][0]

    row = stale_row()
    assert row["state"] == "stale_record" and not row["managed"]
    assert row["recordedProduct"] == "PlayModeKit"
    assert row["recordedEdition"] == "core" and row["recordedVersion"] == "1.5.0"
    assert run("projects", "--installed", root=stale)[0]["state"] == "stale_record"
    plan = run("uninstall", "--forget", "--dry-run", root=stale)
    assert not plan["manifestChanged"] and plan["remove"] == []
    assert plan["revision"] == row["revision"]
    confirm = ("uninstall", "--forget", "--confirm", plan["planId"])
    reinstall = ("install", "--edition", "core", "--expect", row["revision"])
    lock = stale / "Temp/UnityLockfile"
    lock.touch()
    assert stale_row()["open"]
    run(*confirm, root=stale, error="busy")
    run(*reinstall, root=stale, error="busy")
    lock.unlink()
    for opt in ["--restore", "--backups", "--global", "--adopt"]:
        run("uninstall", "--forget", "--dry-run", opt, root=stale, error="usage")
    for changed in (dict(prior, edition="full"), dict(prior, version="1.4.0")):
        write(receipt, changed)
        run(*confirm, root=stale, error="conflict")
        run(*reinstall, root=stale, error="conflict")
    for changed in (dict(prior, external=True), dict(prior, uri="https://example.invalid/x.git"),
                    dict(prior, version="bad"), dict(prior, pending={}), dict(prior, path="other")):
        write(receipt, changed)
        assert stale_row()["state"] != "stale_record"
        run(*confirm, root=stale, error="conflict")
    write(receipt, prior)
    for replacement in (empty + b" ", b'{"dependencies":{"dev.unitypilot.bridge":"file:../missing"}}'):
        mf.write_bytes(replacement)
        run(*confirm, root=stale, error="conflict")
        run(*reinstall, root=stale, error="conflict")
        assert mf.read_bytes() == replacement
    mf.write_bytes(empty)
    package(stale / REL)
    assert stale_row()["state"] == "external"
    run(*confirm, root=stale, error="conflict")
    (stale / REL / "package.json").unlink()
    (stale / REL).rmdir()
    before = receipt.read_bytes()
    archived = run(*confirm, root=stale)
    assert not receipt.exists() and Path(archived["archived"]).read_bytes() == before
    assert mf.read_bytes() == empty and stale_row()["state"] == "missing"
    run(*confirm, root=stale, error="conflict")
    for edition in ["core", "extended"]:
        write(receipt, prior)
        result = run("install", "--edition", edition, "--expect", stale_row()["revision"], root=stale)
        assert result["edition"] == edition and Path(result["backup"]).read_bytes() == empty
        assert stale_row()["state"] == "registered"
        run(*confirm, root=stale, error="conflict")
        assert json.loads(mf.read_bytes())["dependencies"]["other"] == "1.2.3"
        mf.write_bytes(empty)
    print("PASS stale local record detection, review guards, archive and both reinstall paths")
