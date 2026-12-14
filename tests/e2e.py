"""Real Editor regression suite. The only mutable targets are dedicated disposable fixtures."""
import argparse, json, os, statistics, subprocess, time, shutil, tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
os.chdir(ROOT)
parser=argparse.ArgumentParser()
parser.add_argument("--unity",type=Path,help="Start a fresh 6000.6.10f1 fixture with this Editor")
parser.add_argument("--full",action="store_true")
parser.add_argument("--builds",action="store_true")
parser.add_argument("--cli",default=ROOT/"target/release/unitypilot.exe",type=Path)
args=parser.parse_args()
cli=args.cli.resolve()
project=ROOT/".build"/("full-test" if args.full else "project")
artifacts=project.parent/(project.name+"-artifacts")
artifacts.mkdir(exist_ok=True,parents=True)
passed=[]
def check(t,label):
    if not t: raise AssertionError(label)
    passed.append(label)
    print("ok",label,flush=True)
def invoke(*cmd,expected=0,data=None):
    res=subprocess.run([cli,"--project",project,*cmd],input=json.dumps(data).encode() if data is not None else None,capture_output=True,timeout=380)
    if res.returncode!=expected: raise RuntimeError((cmd,res.returncode,res.stdout[-1800:],res.stderr[-500:]))
    lines=[json.loads(x) for x in res.stdout.splitlines()]
    if "--stream" in cmd: check(any(x.get("events") for x in lines[:-1]),"streamed "+str(cmd[0]))
    result=lines[-1]
    if result.get("ok")!=(expected==0): raise AssertionError(result)
    return result.get("result",result.get("error",result))
def prepare():
    if project.exists(): raise SystemExit("A test fixture directory already exists. Use a fresh checkout or attach to its test Editor.")
    shutil.copytree(ROOT/"tests/fixture",project/"Assets")
    (project/"ProjectSettings").mkdir()
    (project/"ProjectSettings/ProjectVersion.txt").write_text("m_EditorVersion: 6000.6.10f1\n")
    (project/"Packages").mkdir()
    cache=json.loads((ROOT/"tests/manifest.json").read_text())
    (project/"Packages/manifest.json").write_text(json.dumps(cache))
    pkg=(ROOT/"dist/UnityPilot-Full-win-x64" if args.full else ROOT)/"Packages/dev.unitypilot.bridge"
    invoke("install","--package",pkg)
    proc=subprocess.Popen([args.unity,"-batchmode","-force-d3d11","-unityPilotServer","-projectPath",project,"-logFile",artifacts/"unity.log"],creationflags=subprocess.CREATE_NO_WINDOW)
    deadline=time.monotonic()+240
    while time.monotonic()<deadline and proc.poll() is None:
        if any(p["pid"]==proc.pid and p["online"] for p in invoke("projects")):return proc
        time.sleep(1)
    if proc.poll() is None:proc.terminate()
    raise RuntimeError(f"Editor unavailable. See {artifacts}/unity.log")
def benchmark():
    def times(cmd):
        samples=[]
        for i in range(33):
            t=time.perf_counter()
            subprocess.run(cmd,capture_output=True,check=True)
            if i>=3:samples.append(1000*(time.perf_counter()-t))
        return dict(n=len(samples),median=round(statistics.median(samples),3),p95=round(sorted(samples)[28],3))
    return dict(versionMs=times([cli,"--version"]),statusMs=times([cli,"--project",project,"status"]))
def suite():
    fixture=project/"Assets/Editor/PilotFixtureTools.cs"
    if fixture.read_bytes()!=Path("tests/fixture/Editor/PilotFixtureTools.cs").read_bytes():raise RuntimeError("Unexpected project")
    check(invoke("tools","fixture_setup")["name"]=="fixture_setup","fixture selected")
    info=invoke("tools")
    check(len(info["matches"])>=100 and not info["errors"],"catalog")
    check(("execute_code" in info["matches"])==args.full,"variant")
    if args.full:check(invoke("call","execute_code","--code","return 6 * 7;")["returnValue"]==42,"Roslyn")
    check(invoke("call","fixture_setup")["saved"],"scene")
    check(invoke("verify","--test","edit","--filter","PilotEditTest")["tests"]["passed"]==1,"compile + EditMode")
    check(invoke("verify","--no-compile","--test","play","--filter","PilotPlayTest")["tests"]["passed"]==1,"PlayMode across reload")
    check(invoke("verify","--no-compile","--test","edit","--filter","NoSuchPilotTest",expected=1)["code"]=="test_failed_or_empty","empty selection")
    check(invoke("call","fixture_setup")["saved"],"scene restored")
    check("Assets/Pilot.unity" in invoke("graph","refs","Assets/PilotTarget.cs")["items"],"GUID reverse refs")
    check(invoke("graph","summary")["updated"]==0,"incremental cache")
    check(len(invoke("batch","examples/batch.json"))==3,"batch")
    check(invoke("apply","examples/grid.json","--dry-run")["planned"]==200,"preflight")
    check(invoke("query","--name","Unit99")["total"]==0,"dry run untouched")
    check(invoke("apply","examples/rollback.json",expected=1)["code"]=="apply_failed" and invoke("query","--name","RevertMe")["total"]==0,"undo failure")
    bench=benchmark()
    t=time.perf_counter()
    grid=invoke("apply","examples/grid.json")
    bench["gridMs"]=round((time.perf_counter()-t)*1000,3)
    check(grid["applied"]==200 and invoke("call","inspect_read","--object-path","/Unit99","--component-type","Rigidbody","--property-path","m_Mass")["property"]["value"]==2,"grid and mass")
    invoke("call","fixture_setup")
    check(invoke("play","--paused")["isPaused"],"play paused")
    check(invoke("step","--count","3","--changes","--paths","@scene:/PilotTarget/Transform/position")["steppedFrames"]==3,"stepping")
    invoke("resume")
    check(invoke("watch","examples/probe.json")["values"]["count"]==1 and invoke("status")["isPlaying"],"watch preserves existing play")
    check(len(invoke("events","--after","3","--limit","2")["events"])==2,"cursor")
    invoke("stop")
    report=invoke("run","examples/probe.json","--stream")
    check(report["values"]=={"count":1,"x":2} and report["journal"]["logs"][0]["count"]==3,"actions, event, assertions, log grouping")
    check(invoke("run","examples/click.json")["values"]["pressed"],"uGUI")
    check(invoke("run","-",data={"invalid":True},expected=2)["code"]=="invalid_params","reject invalid plan")
    check(invoke("run","examples/invariant.json","--keep",expected=1)["code"]=="verification_failed" and invoke("status")["isPaused"],"early fail and pause")
    invoke("stop")
    shot=artifacts/"failure.png"
    r=invoke("run","examples/thread.json","--capture-on-fail",shot,expected=1)["report"]
    check(r["journal"]["errors"]==1 and r["journal"]["logs"][0]["frame"]==-1 and shot.read_bytes().startswith(b"\x89PNG"),"worker exception evidence")
    check(not invoke("status")["isPlaying"],"owned session cleanup")
    invoke("call","console_clear")
    if args.builds:
        for dev in (True,False):
            exe=artifacts/("dev" if dev else "release")/"Player.exe"
            build=invoke("--timeout","300","call","build_player","--output-path",exe,"--development",str(dev).lower())
            check(build["succeeded"] and (exe.parent/"Player_Data/Managed/UnityPilot.Runtime.dll").exists()==dev,"player assembly gate development="+str(dev))
            if dev:
                check(invoke("player",exe,"examples/probe.json","--headless","--stream")["report"]["passed"],"development player live")
                check(invoke("player",exe,"examples/error.json","--headless",expected=1)["details"]["report"]["journal"]["errors"]==1,"development player error")
    result=dict(checks=passed,bench=bench,version=invoke("health")["unity"],cliBytes=cli.stat().st_size)
    (artifacts/"results.json").write_text(json.dumps(result,indent=2))
    print("PASS",len(passed),bench)
if __name__=="__main__":
    proc=prepare() if args.unity else None
    try: suite()
    finally:
        if proc:
            try:invoke("call","fixture_quit")
            except Exception:pass
            try:proc.wait(timeout=30)
            except subprocess.TimeoutExpired:proc.terminate()
