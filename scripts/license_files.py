from pathlib import Path
import subprocess, json
metadata=json.loads(subprocess.check_output(["cargo","metadata","--format-version","1","--locked","--offline"]))
notes=["# RAVE CLI third-party license texts",""]
for crate in sorted(metadata["packages"], key=lambda c:c["name"]):
    if crate["id"]==metadata["resolve"]["root"]: continue
    path=Path(crate["manifest_path"]).parent
    candidates=[p for p in path.iterdir() if p.name.upper() in {"LICENSE-MIT","LICENSE-MIT.TXT","LICENSE","LICENSE.MD","LICENSE-UNICODE"}]
    assert candidates, path
    notes.append(f'## {path.name}')
    for f in sorted(candidates):
        notes.extend(["",f.read_text(encoding="utf8").strip(),""])
Path("THIRD_PARTY.md").write_text("\n".join(notes),encoding="utf8",newline="\n")
