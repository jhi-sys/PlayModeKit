"""Check hashes, file lists and payload parity before publishing Windows binaries."""

import hashlib
import json
from pathlib import Path
import struct
import tomllib
import zipfile
import zlib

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
assert (
    raw[: -length - 48]
    == (root / "target/release/rave-manager.exe").read_bytes()
)
data = zlib.decompress(bundle)
start = struct.unpack("<I", data[:4])[0] + 4
index = json.loads(data[4:start])
catalog = (root / "scripts/package-files.txt").read_text("utf-8").splitlines()
assert len(set(p.lower() for p in catalog)) == len(catalog)
for edition, name in zip(("core", "extended"), names):
    files = {
        n: root / "target/release" / n
        for n in ("rave.exe", "rave-manager.exe")
    }
    for path in catalog:
        dest = path
        if path.startswith("extras/full/"):
            if edition == "core":
                continue
            dest = "Packages/dev.unitypilot.bridge/" + path.removeprefix("extras/full/")
        files[dest] = root / path
    assert (
        "Packages/dev.unitypilot.bridge/Editor/Handlers/CodeExecutor.cs" in files
    ) == (edition == "extended")
    assert "skills/rave/SKILL.md" in files
    with zipfile.ZipFile(dist / (name + ".zip")) as archive:
        assert sorted(archive.namelist()) == sorted(f"{name}/{p}" for p in files)
        meta=json.loads(archive.read(f"{name}/Packages/dev.unitypilot.bridge/package.json"))
        assert meta["displayName"] == "RAVE " + edition.title() and meta["version"] == version
        for p, local in files.items():
            offset, size = index.pop(f"{edition}/{p}")
            assert (
                local.read_bytes()
                == archive.read(f"{name}/{p}")
                == data[start + offset : start + offset + size]
            ), p
    print("PASS", edition, len(files), "packaged files")
assert not index
print("PASS hashes, archive membership and setup payload equality")
