"""Exercise both release ZIPs with a private LOCALAPPDATA, CODEX_HOME and project."""
import json
import os
import subprocess
import tempfile
import tomllib
import zipfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
dist = root / "dist" / ("v" + version)
key = "dev.unitypilot.bridge"
with tempfile.TemporaryDirectory(prefix="PlayModeKit 설치 ") as temp:
    work = Path(temp)
    app = work / "local"
    codex = work / "codex"
    env = dict(os.environ, LOCALAPPDATA=str(app), CODEX_HOME=str(codex))
    project = work / "Unity project"
    for directory in ("Assets", "Packages", "ProjectSettings", "Temp"):
        (project / directory).mkdir(parents=True)
    (project / "ProjectSettings/ProjectVersion.txt").write_text("m_EditorVersion: 6000.6.10f1")
    agents = project / "AGENTS.md"
    agents.write_bytes(b"# existing project policy\n")
    old = project / "Packages/manifest.json.playmodekit.bak"
    old.write_bytes(b"old")
    manifest = project / "Packages/manifest.json"
    original = b'{"dependencies":{"test.local":"1.0.0"}}'
    manifest.write_bytes(original)
    lock = project / "Temp/UnityLockfile"
    skill = codex / "skills/playmodekit"
    archives = []
    for kind in ("PlayModeKit-win-x64", "PlayModeKit-Full-win-x64"):
        with zipfile.ZipFile(dist / (kind + ".zip")) as archive:
            assert archive.testzip() is None
            archive.extractall(work)
            assert not any("AGENTS.md" in p for p in archive.namelist())
        archives.append(work / kind / "playmodekit.exe")
    std, full = archives

    def run(*args, cli=std, code=0, outside=False):
        cmd = [cli] + ([] if outside else ["--project", project]) + list(args)
        r = subprocess.run(cmd, cwd=work, env=env, capture_output=True, timeout=30)
        assert r.returncode == code, (args, r.stdout, r.stderr)
        return json.loads(r.stdout)["error" if code else "result"]

    assert run("health", code=3)["local"]["bridge"] == "missing"
    for cmd in ("play", "stop", "call", "apply", "batch", "run", "watch", "verify", "cancel"):
        assert run(cmd, code=3, outside=True)["code"] == "project_required"
    lock.touch()
    assert run("install", "--codex", code=1)["code"] == "busy"
    assert not skill.exists() and manifest.read_bytes() == original
    lock.unlink()
    skill.mkdir(parents=True)
    (skill / "SKILL.md").write_bytes(b"custom")
    assert run("install", "--codex", code=1)["code"] == "conflict"
    assert (skill / "SKILL.md").read_bytes() == b"custom" and manifest.read_bytes() == original
    skill.rename(skill.with_name("custom"))
    only = run("install", "--codex", outside=True)
    assert only["scope"] == "codex_only" and manifest.read_bytes() == original
    first = run("install", "--codex")
    assert Path(first["backup"]).read_bytes() == original and old.read_bytes() == b"old"
    managed = Path(first["codex"]["cli"])
    assert managed.is_file() and app in managed.parents
    assert first["codex"]["cli"] in (skill / "SKILL.md").read_text("utf-8")
    assert not run("install", "--codex")["changed"]
    assert not run("install", "--codex", cli=managed)["changed"]
    assert run("health", cli=managed, code=3)["local"]["skill"] == "installed"
    (skill / "SKILL.md").unlink()
    assert run("install", "--codex")["codex"]["changed"]
    assert run("install", "--codex", cli=full, code=1)["code"] == "conflict"
    other = run("install", "--codex", "--replace", cli=full)
    assert first["backup"] != other["backup"] and other["edition"] == "full"
    assert run("health", code=3)["local"]["edition"] == "full"
    assert run("install", "--codex", "--replace")["edition"] == "standard"
    assert json.loads(manifest.read_bytes())["dependencies"]["test.local"] == "1.0.0"
    manifest.write_bytes(original)
    assert run("install", "--codex")["changed"]
    for uri in ("1.0.0", "https://example.invalid/bridge.git"):
        content = json.dumps({"dependencies":{key:uri}})
        manifest.write_text(content)
        assert run("install", "--replace", code=1)["code"] == "conflict"
        assert manifest.read_text() == content
    manifest.write_bytes(original)
    (project / "Packages" / key).mkdir()
    assert run("install", "--replace", code=1)["code"] == "conflict"
    assert agents.read_bytes() == b"# existing project policy\n"
    print("PASS installation, diagnostics, edition changes, policy and targeting checks")
