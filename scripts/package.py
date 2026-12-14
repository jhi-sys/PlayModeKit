"""Assemble portable Windows distributions from the local sources."""
import hashlib, shutil, zipfile
from pathlib import Path
root=Path(__file__).resolve().parents[1]
dist=root/'dist'
dist.mkdir(exist_ok=True)
hashes=[]
for full in (False,True):
    name='UnityPilot-'+('Full-' if full else '')+'win-x64'
    out=dist/name
    out.mkdir(exist_ok=True)
    shutil.copy2(root/'target/release/unitypilot.exe',out/'unitypilot.exe')
    for f in ['LICENSE','README.md','README.en.md','Install-CodexSkill.ps1','NOTICE.md','THIRD_PARTY.md']:
        shutil.copy2(root/f,out/f)
    for folder in ['Packages','examples','skills','docs']:
        shutil.copytree(root/folder,out/folder,dirs_exist_ok=True)
    if full:
        shutil.copytree(root/'extras/full',out/'Packages/dev.unitypilot.bridge',dirs_exist_ok=True)
    archive=dist/(name+'.zip')
    with zipfile.ZipFile(archive,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
        for f in sorted(out.rglob('*')):
            if f.is_file():
                z.write(f,f.relative_to(dist))
    hashes.append(hashlib.sha256(archive.read_bytes()).hexdigest()+'  '+archive.name)
    print(f'{archive.name} {archive.stat().st_size:,} bytes')
(dist/'SHA256SUMS').write_text('\n'.join(hashes)+'\n',encoding='ascii')
