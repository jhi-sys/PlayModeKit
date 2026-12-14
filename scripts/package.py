"""Build each release ZIP from a fresh staging tree. Never patch an installed folder."""

import hashlib
import json
import posixpath
import re
import shutil
import struct
import subprocess
import tempfile
import tomllib
import zipfile
import zlib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / "Cargo.toml").read_text("utf-8"))["package"]["version"]
pkg = Path("Packages/dev.unitypilot.bridge")
if json.loads((root / pkg / "package.json").read_text("utf-8"))["version"] != version:
    raise SystemExit("CLI and bridge versions differ")
dist = root / "dist" / ("v" + version)
dist.mkdir(exist_ok=True, parents=True)
hashes = []
manager = root / "target/release/rave-manager.exe"
# Archive only version-controlled inputs. Never sweep a local working directory
# into a public release. Source downloads without Git use the same file list.
catalog = root / "scripts/package-files.txt"
sources = catalog.read_text("utf-8").splitlines()
if (root / ".git").exists():
    tracked = set(
        subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
        .decode("utf-8")
        .split("\0")
    )
    for member in sources:
        if member not in tracked:
            raise SystemExit(f"Untracked release input: {member}")
for member in sources:
    f = root / member
    if not f.is_file() or not f.resolve().is_relative_to(root) or f.is_symlink():
        raise SystemExit(f"Invalid release input: {member}")
    if any(s in member for s in ("..", "\\", ":")) or Path(member).is_absolute():
        raise SystemExit(f"Unsafe release path: {member}")


def stage_document(member, dest):
    """Keep guides offline and pin evidence links to the corresponding release."""

    def link(match):
        target, sep, fragment = match[1].partition("#")
        path = posixpath.normpath(posixpath.join(posixpath.dirname(member), target))
        if (
            path.startswith(("docs/results/", "tests/"))
            or path == "docs/verification.md"
        ):
            if not (root / path).is_file():
                raise SystemExit(f"Broken evidence link in {member}: {target}")
            return f"](https://github.com/jhi-sys/RAVE/blob/v{version}/{path}{sep}{fragment})"
        return match[0]

    text = (root / member).read_bytes().decode("utf-8")
    dest.write_bytes(re.sub(r"\]\(([^():\s]+)\)", link, text).encode("utf-8"))


# Both installer editions share unchanged files in a single compressed table.
payload = bytearray()
index = {}
offsets = {}
for full in (False, True):
    edition = "Extended" if full else "Core"
    name = f"RAVE-{edition}-win-x64"
    archive = dist / (name + ".zip")
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        out = Path(temp) / name
        out.mkdir()
        shutil.copy2(root / "target/release/rave.exe", out / "rave.exe")
        shutil.copy2(manager, out / manager.name)
        for member in sources:
            dest = Path(member)
            if member.startswith("extras/extended/"):
                if not full:
                    continue
                dest = pkg / Path(member).relative_to("extras/extended")
            (out / dest).parent.mkdir(parents=True, exist_ok=True)
            if member.endswith(".md") and (
                member.startswith("docs/") or "/" not in member
            ):
                stage_document(member, out / dest)
            else:
                shutil.copyfile(root / member, out / dest)
        if (out / pkg / "Editor/Handlers/CodeExecutor.cs").is_file() != full:
            raise SystemExit("Unexpected edition")
        meta = json.loads((out / pkg / "package.json").read_bytes())
        if (
            meta["name"] != pkg.name
            or meta["version"] != version
            or meta["displayName"] != "RAVE " + edition
        ):
            raise SystemExit("Bridge metadata does not match edition or CLI version")
        staged = Path(temp) / archive.name
        with zipfile.ZipFile(
            staged, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9
        ) as z:
            for f in sorted(out.rglob("*")):
                if f.is_file():
                    data = f.read_bytes()
                    entry = zipfile.ZipInfo(
                        f.relative_to(temp).as_posix(), date_time=(2026, 1, 1, 0, 0, 0)
                    )
                    entry.compress_type = zipfile.ZIP_DEFLATED
                    z.writestr(entry, data, compresslevel=9)
                    digest = hashlib.sha256(data).digest()
                    if digest not in offsets:
                        offsets[digest] = len(payload)
                        payload.extend(data)
                    prefix = edition.lower() + "/"
                    index[prefix + f.relative_to(out).as_posix()] = (
                        offsets[digest],
                        len(data),
                    )
        staged.replace(archive)
    hashes.append(
        hashlib.sha256(archive.read_bytes()).hexdigest() + "  " + archive.name
    )
    print(f"{archive.name} {archive.stat().st_size:,} bytes")
header = json.dumps(index, separators=(",", ":")).encode()
bundle = zlib.compress(struct.pack("<I", len(header)) + header + payload, level=9)
setup = dist / "RAVE-Setup.exe"
setup.write_bytes(
    manager.read_bytes()
    + bundle
    + hashlib.sha256(bundle).digest()
    + struct.pack("<Q", len(bundle))
    + b"UPSET120"
)
hashes.append(hashlib.sha256(setup.read_bytes()).hexdigest() + "  " + setup.name)
print(f"{setup.name} {setup.stat().st_size:,} bytes")
(dist / "SHA256SUMS").write_text("\n".join(hashes) + "\n", encoding="ascii")
