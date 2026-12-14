"""Build each release ZIP from a fresh staging tree. Never patch an installed folder."""
import hashlib
import json
import shutil
import tempfile
import tomllib
import zipfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
version = tomllib.loads((root / 'Cargo.toml').read_text('utf-8'))['package']['version']
pkg = Path('Packages/dev.unitypilot.bridge')
if json.loads((root / pkg / 'package.json').read_text('utf-8'))['version'] != version:
    raise SystemExit('CLI and bridge versions differ')
dist = root / 'dist' / ('v' + version)
dist.mkdir(exist_ok=True, parents=True)
hashes = []
for full in (False, True):
    name = 'UnityPilot-' + ('Full-' if full else '') + 'win-x64'
    archive = dist / (name + '.zip')
    with tempfile.TemporaryDirectory(dir=dist) as temp:
        out = Path(temp) / name
        out.mkdir()
        shutil.copy2(root / 'target/release/unitypilot.exe', out / 'unitypilot.exe')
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
        staged.replace(archive)
    hashes.append(hashlib.sha256(archive.read_bytes()).hexdigest() + '  ' + archive.name)
    print(f'{archive.name} {archive.stat().st_size:,} bytes')
(dist / 'SHA256SUMS').write_text('\n'.join(hashes) + '\n', encoding='ascii')
