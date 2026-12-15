"""Check hashes, file lists and payload parity before publishing Windows binaries."""

import hashlib
import json
import posixpath
import re
import struct
import tomllib
import zipfile
import zlib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text("utf-8"))["package"]["version"]
dist = root / "dist" / ("v" + version)
names = ["RAVE-Core-win-x64", "RAVE-Extended-win-x64"]
checks = (dist / "SHA256SUMS").read_text("ascii").splitlines()
assert len(checks) == 3
for line, asset in zip(checks, [n + ".zip" for n in names] + ["RAVE-Setup.exe"]):
    assert (
        line == hashlib.sha256((dist / asset).read_bytes()).hexdigest() + "  " + asset
    )
raw = (dist / "RAVE-Setup.exe").read_bytes()
assert raw[-8:] == b"UPSET120"
length = struct.unpack("<Q", raw[-16:-8])[0]
bundle = raw[-length - 48 : -48]
assert hashlib.sha256(bundle).digest() == raw[-48:-16]
assert raw[: -length - 48] == (root / "target/release/rave-manager.exe").read_bytes()
data = zlib.decompress(bundle)
start = struct.unpack("<I", data[:4])[0] + 4
index = json.loads(data[4:start])
catalog = (root / "scripts/package-files.txt").read_text("utf-8").splitlines()
assert len({p.lower() for p in catalog}) == len(catalog)
for folder in ("Packages/dev.unitypilot.bridge", "extras/extended"):
    for script in (root / folder).rglob("*.cs"):
        member = script.relative_to(root).as_posix()
        # Extended overrides share the Core script GUID.
        meta = member + ".meta"
        assert member in catalog and (meta in catalog or
            meta.replace("extras/extended/", "Packages/dev.unitypilot.bridge/") in catalog), member
assert not any(
    p.startswith(("tests/", "docs/results/")) or p == "docs/verification.md"
    for p in catalog
)


def check_document(path, source, packaged, files):
    # Only the destinations of links to omitted files may change.
    def expected(match):
        dest, sep, fragment = match[1].decode().partition("#")
        if not dest:
            return match[0]
        resolved = posixpath.normpath(posixpath.join(posixpath.dirname(path), dest))
        if resolved in files:
            return match[0]
        assert (root / resolved).is_file(), (path, resolved)
        return f"](https://github.com/jhi-sys/RAVE/blob/v{version}/{resolved}{sep}{fragment})".encode()

    assert re.sub(rb"\]\(([^():\s]+)\)", expected, source) == packaged, path


for edition, name in zip(("core", "extended"), names):
    files = {n: root / "target/release" / n for n in ("rave.exe", "rave-manager.exe")}
    for path in catalog:
        dest = path
        if path.startswith("extras/extended/"):
            if edition == "core":
                continue
            dest = "Packages/dev.unitypilot.bridge/" + path.removeprefix(
                "extras/extended/"
            )
        files[dest] = root / path
    assert (
        "Packages/dev.unitypilot.bridge/Editor/Handlers/CodeExecutor.cs" in files
    ) == (edition == "extended")
    assert "skills/rave/SKILL.md" in files
    with zipfile.ZipFile(dist / (name + ".zip")) as archive:
        assert sorted(archive.namelist()) == sorted(f"{name}/{p}" for p in files)
        meta = json.loads(
            archive.read(f"{name}/Packages/dev.unitypilot.bridge/package.json")
        )
        assert (
            meta["displayName"] == "RAVE " + edition.title()
            and meta["version"] == version
        )
        for p, local in files.items():
            offset, size = index.pop(f"{edition}/{p}")
            packed = archive.read(f"{name}/{p}")
            assert packed == data[start + offset : start + offset + size], p
            if p.endswith(".md") and (p.startswith("docs/") or "/" not in p):
                check_document(p, local.read_bytes(), packed, files)
            else:
                assert local.read_bytes() == packed, p
    print("PASS", edition, len(files), "packaged files")
assert not index
print("PASS hashes, archive membership and setup payload equality")
