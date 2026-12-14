"""Optional paired Windows benchmark. Only operates on the dedicated test project."""
import json, subprocess, statistics, time, shutil
from pathlib import Path

root=Path(__file__).resolve().parents[1]
exe=root/"target/release/playmodekit.exe"
project=root/".build/project"
assert (project/"Assets/Editor/PilotFixtureTools.cs").read_bytes()==(root/"tests/fixture/Editor/PilotFixtureTools.cs").read_bytes()
def call(*a,obj=None):
    r=subprocess.run([exe,"--project",project,*a],check=True,capture_output=True,input=json.dumps(obj).encode() if obj else None,timeout=60)
    return json.loads(r.stdout)["result"]
def measure():
    windows=[]
    call("play")
    try:
        for i in range(4):
            for on in ([False,True] if i%2==0 else [True,False]):
                if on:call("call","pilot_monitor","--args-file","-",obj={"action":"start","plan":{"seconds":20,"watch":{"x":"/PilotTarget:Transform:position.x","c":"/PilotTarget:PilotTarget:count"}}})
                r=call("call","render_profile_frame","--frames","120")
                if on:call("cancel")
                windows.append(dict(watching=on,**{key:v['median'] for key,v in r['counters'].items() if key in ('mainThreadMs','gcAllocatedBytes','cpuFrameMs','gcAllocations')}))
    finally: call("stop")
    tools=[exe]
    if t:=shutil.which("isuzu-unity-cli"):tools.append(Path(t))
    launch={p.name:[] for p in tools}
    for i in range(33):
        for path in (tools if i%2==0 else tools[::-1]):
            start=time.perf_counter()
            subprocess.run([path,"--version"],capture_output=True,check=True)
            if i>=3:launch[path.name].append(1000*(time.perf_counter()-start))
    return {"launchMs":{k:{"median":round(statistics.median(v),3),"p95":round(sorted(v)[28],3)} for k,v in launch.items()},
            "windows":windows,"windowMedians":{str(on):{k:statistics.median(w[k] for w in windows if w["watching"]==on) for k in ["mainThreadMs","gcAllocatedBytes","cpuFrameMs","gcAllocations"]} for on in [False,True]}}
if __name__=="__main__":
    r=measure()
    (root/".build/project-artifacts/profile.json").write_text(json.dumps(r,indent=2))
    print(r["launchMs"],r["windowMedians"])
