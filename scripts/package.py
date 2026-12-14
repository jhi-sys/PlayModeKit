"""Build each release ZIP from a fresh staging tree. Never patch an installed folder."""
import hashlib
import json
import shutil
import tempfile
import tomllib
import zipfile
import struct
import zlib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / 'Cargo.toml').read_text('utf-8'))['package']['version']
pkg = Path('Packages/dev.unitypilot.bridge')
if json.loads((root / pkg / 'package.json').read_text('utf-8'))['version'] != version:
    raise SystemExit('CLI and bridge versions differ')
dist = root / 'dist' / ('v' + version)
dist.mkdir(exist_ok=True, parents=True)
hashes = []
manager = root / 'target/release/unitypilot-manager.exe'
# Both installer editions share unchanged files in a single compressed table.
payload = bytearray()
index = {}
offsets = {}
for full in (False, True):
    name = 'UnityPilot-' + ('Full-' if full else '') + 'win-x64'
    archive = dist / (name + '.zip')
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        out = Path(temp) / name
        out.mkdir()
        shutil.copy2(root / 'target/release/unitypilot.exe', out / 'unitypilot.exe')
        shutil.copy2(manager, out / manager.name)
        for f in ('LICENSE', 'README.md', 'README.en.md', 'Install-CodexSkill.ps1', 'NOTICE.md', 'THIRD_PARTY.md'):
            shutil.copy2(root / f, out / f)
        for folder in ('Packages', 'examples', 'skills', 'docs'):
            shutil.copytree(root / folder, out / folder)
        if full:
            shutil.copytree(root / 'extras/full', out / pkg, dirs_exist_ok=True)
        if (out / pkg / 'Editor/Handlers/CodeExecutor.cs').is_file() != full:
            raise SystemExit('Unexpected edition')
        staged = Path(temp) / archive.name
        with zipfile.ZipFile(staged, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for f in sorted(out.rglob('*')):
                if f.is_file():
                    z.write(f, f.relative_to(temp))
                    data = f.read_bytes()
                    digest = hashlib.sha256(data).digest()
                    if digest not in offsets:
                        offsets[digest] = len(payload)
                        payload.extend(data)
                    prefix = 'full/' if full else 'standard/'
                    index[prefix + f.relative_to(out).as_posix()] = (offsets[digest], len(data))
        staged.replace(archive)
    hashes.append(hashlib.sha256(archive.read_bytes()).hexdigest() + '  ' + archive.name)
    print(f'{archive.name} {archive.stat().st_size:,} bytes')
header = json.dumps(index, separators=(',', ':')).encode()
bundle = zlib.compress(struct.pack('<I', len(header)) + header + payload, level=9)
setup = dist / 'UnityPilot-Setup.exe'
setup.write_bytes(manager.read_bytes() + bundle + hashlib.sha256(bundle).digest() +
                  struct.pack('<Q', len(bundle)) + b'UPSET120')
hashes.append(hashlib.sha256(setup.read_bytes()).hexdigest() + '  ' + setup.name)
print(f'{setup.name} {setup.stat().st_size:,} bytes')
(dist / 'SHA256SUMS').write_text('\n'.join(hashes) + '\n', encoding='ascii')
