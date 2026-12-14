"""Exercise retention and safety checks in a disposable root, never the checkout."""

import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from workspace import FAILED, WEEK, Run, clean

with tempfile.TemporaryDirectory() as temp:
    root = Path(temp).resolve()
    runs = root / ".build/runs"
    kept = Run("pty", keep=True, root=root)
    kept.finish()
    success = Run("ab", root=root)
    success.finish()
    assert kept.path.is_dir() and not success.path.exists()
    failure = subprocess.run(
        [
            sys.executable,
            "-B",
            "-c",
            "import sys; from pathlib import Path; from workspace import Run; Run('ab', root=Path(sys.argv[1])); sys.exit(1)",
            str(root),
        ],
        cwd=Path(__file__).parent,
        capture_output=True,
        check=False,
    )
    assert failure.returncode == 1, failure.stderr
    (failed,) = runs.glob("ab-*")
    assert (failed / FAILED).read_bytes() == failed.name.encode()
    outside = root / "other-project"
    outside.mkdir()
    sentinel = outside / "important"
    sentinel.write_bytes(b"keep")

    def fixture(name, *, age=WEEK + 60, valid=True):
        path = runs / name
        path.mkdir()
        marker = path / FAILED
        marker.write_bytes(name.encode() if valid else b"unrecognized")
        stamp = time.time() - age
        os.utime(marker, (stamp, stamp))
        return path

    expired = fixture("ab-12345678")
    recent = fixture("pty-12345678", age=60)
    foreign = fixture("ab-87654321", valid=False)
    unknown = fixture("other")
    active = fixture("e2e-12345678")
    (active / "UnityLockfile").touch()
    linked = fixture("pty-87654321")
    link = linked / "junction"
    if os.name == "nt":
        subprocess.run(
            ["cmd.exe", "/d", "/c", "mklink", "/J", link, outside], check=True
        )
    else:
        link.symlink_to(outside, target_is_directory=True)
    debug = root / "target/debug"
    debug.mkdir(parents=True)
    (debug / ".cargo-lock").touch()
    (debug / ".fingerprint").mkdir()
    (debug / "cache").write_bytes(b"debug")
    release = root / "target/release"
    release.mkdir()
    assert clean(root, dry_run=True, deep=True) == len(expired.name) + 5
    assert debug.exists() and expired.exists()
    assert clean(root) == len(expired.name)
    assert not expired.exists() and debug.exists()
    assert clean(root, deep=True) == 5
    assert not debug.exists() and release.is_dir()
    assert all(
        p.is_dir()
        for p in (kept.path, failed, recent, foreign, unknown, active, linked)
    )
    assert sentinel.read_bytes() == b"keep"
    print(
        "PASS successful, retained, expired, active, linked and unrelated directories"
    )
