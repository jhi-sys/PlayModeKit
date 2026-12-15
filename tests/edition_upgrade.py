"""Check migration from the previous edition names and the last Core/Extended release."""
import os, json, hashlib, tempfile, subprocess, tomllib
from pathlib import Path
root=Path(__file__).resolve().parents[1]
v=tomllib.loads((root/"Cargo.toml").read_text("utf8"))["package"]["version"]
new=root/f'dist/v{v}/RAVE-Setup.exe'
def check(previous, old, kind):
 with tempfile.TemporaryDirectory(prefix='rave16-migration-') as t:
    w=Path(t).resolve()
    env=dict(os.environ, LOCALAPPDATA=str(w/'local'), APPDATA=str(w/'roaming'),CODEX_HOME=str(w/'codex'))
    prog=w/'local/Programs'
    cli=prog/'RAVE/rave.exe'
    project=w/'한글 프로젝트'
    for name in ['Assets','ProjectSettings','Packages']:(project/name).mkdir(parents=True)
    (project/'ProjectSettings/ProjectVersion.txt').write_text('m_EditorVersion: 6000.6.10f1\n')
    m=project/'Packages/manifest.json'
    m.write_bytes(b'\xef\xbb\xbf{\r\n "dependencies": {}\r\n}\r\n')
    def run(exe,*args,error=False):
        r=subprocess.run([exe,*args],env=env,cwd=w,capture_output=True,timeout=50)
        assert bool(r.returncode)==error, (args,r.returncode,r.stdout[-600:],r.stderr)
        if exe in (old,new):return
        return json.loads(r.stdout)['error' if error else 'result']
    def call(*args,error=False):
        return run(cli,'--project',project,*args,error=error)
    run(old,'--install-global','--codex')
    run(cli,'--project',project,'install','--edition',kind)
    saved=m.read_bytes()
    assert f'/RAVE/versions/{previous}-'.encode() in saved
    skill=w/'codex/skills/rave/SKILL.md'
    assert skill.exists()
    run(new,'--install-global','--codex')
    assert str(cli) in skill.read_text('utf8') and m.read_bytes()==saved
    data=call('projects','--discover')
    assert data['system']['cliVersion']==v
    row=next(p for p in data['projects'] if p['version']==previous)
    current={'standard':'core','full':'extended'}.get(kind,kind)
    assert row['edition']==current and data['system']['editions']=={'core':v,'extended':v}
    assert row['updateAvailable'] and row['managed']
    assert call('health','--check',error=True)['cliVersion']==previous
    updated=call('install','--update','--expect',row['revision'])
    installed=json.loads(m.read_bytes())["dependencies"]["dev.unitypilot.bridge"]
    meta=json.loads((Path(installed.removeprefix("file:"))/"package.json").read_bytes())
    assert meta["displayName"]=="RAVE "+current.title()
    assert updated['edition']==current and f"/RAVE/versions/{v}-{current}".encode() in m.read_bytes()
    assert call('health','--check',error=True)['cliVersion']==v
    reset=call('uninstall','--restore','--dry-run')
    call('uninstall','--restore','--confirm',reset['planId'])
    assert m.read_bytes()==saved
    assert call('health','--check',error=True)['cliVersion']==previous
    assert call('projects','--discover')['projects'][0]['edition']==current
    assert call('install','--edition',kind,'--replace')['edition']==current
    print('PASS',previous,kind,'=>',current,'upgrade, project isolation, skill, exact restore and CLI aliases')
for previous, digest, editions in [
    ("1.6.3", "7219c3a4ad286fdec7541dce7890ab1444ea92e5653557092ffbb68977a255b7", ("standard","full")),
    ("1.7.0", "ef632d3d8e1c8fdc0bad0dbac0fd8885226e45a0be8a1c35bebbcfc689c9da1e", ("core","extended")),
    ("1.7.1", "a36e388a2d2e1b5fa8b515e84458c45e1d5f7557245a98c2da6d5f2b00035f96", ("core","extended")),
    ("1.8.0", "036ee8b2534e2b29ab0eea8c670f23cebf45c79ef8def69d5dc42e739abd06a0", ("core","extended")),
    ("1.9.0", "60d322b7a60e6e0545e4ca8e708872e3df380f9c0f4f57787b2204e51acbd964", ("core","extended")),
]:
    installer = root / f"dist/v{previous}/RAVE-Setup.exe"
    if previous != "1.6.3" and not installer.exists():
        print("SKIP optional upgrade check, missing", installer)
        continue
    if hashlib.sha256(installer.read_bytes()).hexdigest() != digest:
        raise SystemExit(f"Unexpected installer digest for {previous}")
    for edition in editions:
        check(previous, installer, edition)
