"""Optional Windows console regression. Test dependency only: pywinpty."""
import os
from pathlib import Path
import tempfile
import threading
import time
import tomllib
from winpty import PtyProcess

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text())["package"]["version"]
setup = root / "dist" / ("v" + version) / "UnityPilot-Setup.exe"
up, down, enter, esc = "\x1b[A", "\x1b[B", "\r", "\x1b"
work = Path(tempfile.mkdtemp(dir=root / ".build", prefix="pty-"))
env = dict(os.environ, LOCALAPPDATA=str(work / "local"), CODEX_HOME=str(work / "codex"),
           APPDATA=str(work / "roaming"))
cli = work / "local/Programs/UnityPilot/unitypilot.exe"

def session(exe, steps):
    child = PtyProcess.spawn([str(exe)], cwd=str(work), env=env, dimensions=(20, 54))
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
                if needle and needle in "".join(chunks):
                    chunks.clear()
                    for key in keys:
                        child.write(key)
                        time.sleep(0.18)
                    break
                time.sleep(0.04)
            else:
                raise AssertionError((needle, repr("".join(chunks)[-650:])))
    finally:
        child.close(force=True)

session(setup, [("Language", [enter]), ("사용자 설치", [esc])])
assert not cli.exists()
print("PASS Korean menu and cancellation")
session(setup, [("Language", [down, enter]), ("User setup", [enter]),
                ("Installed", [enter]), ("Projects", [esc])])
assert cli.is_file() and (work / "codex/skills/unitypilot/SKILL.md").is_file()
assert list((work / "roaming").rglob("UnityPilot.lnk"))
print("PASS keyboard Setup in English with a narrow terminal")
session(cli, [("Language", [enter]), ("프로젝트 추가", [up, enter])])
print("PASS interactive CLI launcher and keyboard exit")
