"""Real Editor regression suite. The only mutable targets are dedicated disposable fixtures."""
import zipfile, tomllib
import argparse, json, os, statistics, subprocess, time, shutil
from pathlib import Path
from workspace import Run, inside
ROOT=Path(__file__).resolve().parents[1]
os.chdir(ROOT)
parser=argparse.ArgumentParser()
parser.add_argument("--unity",type=Path,help="Start a fresh 6000.6.10f1 fixture with this Editor")
parser.add_argument("--tag",default="",help="Optional suffix for a fresh fixture directory")
parser.add_argument("--soak-seconds",type=int,default=0,help="Add optional profiler and strict-stream checks on a fresh fixture")
parser.add_argument("--extended","--full",dest="full",action="store_true")
parser.add_argument("--builds",action="store_true")
parser.add_argument("--compare-171",action="store_true",help="Benchmark against the published v1.7.1 Core ZIP")
parser.add_argument("--keep-artifacts",action="store_true",help="Keep the named project and all player builds for manual replay")
parser.add_argument("--cli",default=ROOT/"target/release/rave.exe",type=Path)
args=parser.parse_args()
cli=args.cli.resolve()
if args.tag and not args.tag.isalnum(): raise SystemExit("Invalid fixture tag")
if args.compare_171 and (not args.unity or args.full):raise SystemExit("Use --compare-171 with a fresh Core --unity fixture")
if args.soak_seconds and (not args.unity or not 1<=args.soak_seconds<=3600):
    raise SystemExit("Use --soak-seconds 1..3600 with --unity")
workspace=Run("e2e") if args.unity and not args.keep_artifacts else None
base=workspace.path if workspace else ROOT/".build"
base.mkdir(exist_ok=True)
inside(ROOT,base)
project=base/(("full-test" if args.full else "project")+args.tag)
artifacts=project.parent/(project.name+"-artifacts")
if args.unity and (project.exists() or artifacts.exists()):
    raise SystemExit("Choose a fresh --tag for this fixture")
if not args.unity:
    inside(ROOT,project)
artifacts.mkdir(exist_ok=not args.unity,parents=True)
inside(ROOT,artifacts)
passed=[]
def check(t,label):
    if not t: raise AssertionError(label)
    passed.append(label)
    print("ok",label,flush=True)
def invoke(*cmd,expected=0,data=None):
    # Keep player logs and intermediate reports inside the disposable fixture.
    env=dict(os.environ,TEMP=str(artifacts),TMP=str(artifacts)) if cmd[0]=="player" else None
    res=subprocess.run([cli,"--project",project,*cmd],input=json.dumps(data).encode() if data is not None else None,
                       capture_output=True,timeout=380,env=env)
    if res.returncode!=expected: raise RuntimeError((cmd,res.returncode,res.stdout[-1800:],res.stderr[-500:]))
    lines=[json.loads(x) for x in res.stdout.splitlines()]
    if "--stream" in cmd: check(any(x.get("events") for x in lines[:-1]),"streamed "+str(cmd[0]))
    if "--stream-out" in cmd: assert len(lines)==1, "stream-out leaked events into stdout"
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
    name="RAVE-Extended-win-x64" if args.full else "RAVE-Core-win-x64"
    version=tomllib.loads((ROOT/"Cargo.toml").read_text())["package"]["version"]
    with zipfile.ZipFile(ROOT/"dist"/("v"+version)/(name+".zip")) as archive:
        archive.extractall(artifacts)
    release=artifacts/name
    # Exercise the exact release installer. Keep its managed folder and skill
    # under this fixture, and use the normal Editor instance registry afterwards.
    sandbox=dict(os.environ,LOCALAPPDATA=str(artifacts/"local"),CODEX_HOME=str(artifacts/"codex"))
    proc_install=subprocess.run([release/"rave.exe","--project",project,"install","--codex"],
                                env=sandbox,capture_output=True,check=True)
    installed=json.loads(proc_install.stdout)["result"]
    assert installed["manifestChanged"] and Path(installed["codex"]["cli"]).is_file()
    assert (artifacts/"codex/skills/rave/SKILL.md").is_file()
    proc=subprocess.Popen([args.unity,"-batchmode","-force-d3d11","-unityPilotServer","-projectPath",project,"-logFile",artifacts/"unity.log"],creationflags=subprocess.CREATE_NO_WINDOW)
    deadline=time.monotonic()+240
    while time.monotonic()<deadline and proc.poll() is None:
        if any(p["pid"]==proc.pid and p["online"] for p in invoke("projects")):return proc
        time.sleep(1)
    if proc.poll() is None:proc.terminate()
    raise RuntimeError(f"Editor unavailable. See {artifacts}/unity.log")
def bulk_regressions():
    def history(action="inspect"):
        return invoke("call","fixture_history","--action",action)
    def apply(*ops,expected=0):
        return invoke("apply","-",data={"operations":list(ops)},expected=expected)
    def total():
        return invoke("query","--name","Bulk","--limit","0")["total"]
    create={"tool":"gameobject_create","args":{"name":"Prior"}}
    bulk=dict(create,args={"name":"Bulk{i}","primitive":"Cube"},repeat=100,grid={"columns":10,"spacing":2})
    apply(create)
    check(history()["selected"]=="Prior","single create selection")
    result=apply(bulk)
    state=history()
    check(state["selected"]=="Bulk99" and state["cube"] and state["placed"] and total()==100 and
          result["applied"]==100 and result["pathsSample"]==[f"/Bulk{i}" for i in range(5)],"bulk selection, transforms and path sample")
    check(history("undo")["prior"] and total()==0,"one undo removes just the grid")
    state=history("redo")
    check(state["placed"] and state["cube"] and total()==100,"one redo restores the grid")
    history("undo")
    bad={"tool":"gameobject_add_component","args":{"object_path":"/Bulk99","component_type":"MissingPilotComponent"}}
    check(apply(bulk,bad,expected=1)["code"]=="apply_failed" and history()["prior"] and total()==0,
          "later failure rolls back all repeated objects")
    fail=dict(bulk,components={"Rigidbody":{"missingProperty":2}})
    check(apply(fail,expected=1)["code"]=="apply_failed" and total()==0,"invalid component rolls back repeated create")
    huge=dict(bulk,grid={"columns":2,"spacing":3e38})
    check(apply(huge,expected=2)["code"]=="invalid_params" and total()==0,"reject overflowing grid before creation")
    check(not history("undo")["prior"],"failed batches preserve earlier undo")
    small=dict(bulk,repeat=3,args=dict(bulk["args"],collider=False),components={"Rigidbody":{"m_Mass":7}})
    def mass():
        return invoke("call","inspect_read","--object-path","/Bulk2","--component-type","Rigidbody","--property-path","m_Mass")["property"]["value"]
    check(apply(small)["applied"]==6 and mass()==7 and history()["selected"]=="Bulk2","repeated component initialization")
    history("undo")
    check(total()==0 and history("redo")["noCollider"] and total()==3 and mass()==7,"redo preserves collider removal and component values")
    history("undo")
    plain=dict(create,args={"name":"Bulk{i}"},repeat=2)
    check(apply(plain)["pathsSample"]==["/Bulk0","/Bulk1"] and history()["selected"]=="Bulk1","repeated empty objects without a grid")
    history("undo")
    check(apply(dict(bulk,args={"name":"Bulk{i}","primitive":"BadType"}),expected=1)["code"]=="apply_failed" and total()==0,
          "reject invalid repeated primitive without mutation")
    parented=dict(bulk,repeat=2,args=dict(bulk["args"],parent_path="/Prior"))
    check(apply(create,parented)["pathsSample"]==["/Prior","/Prior/Bulk0","/Prior/Bulk1"],"parented repeat uses normal binding")
    check(not history("undo")["prior"] and total()==0,"mixed apply undoes in one step")

def editing_regressions():
    a={"object_path":"/PilotTarget","component_type":"PilotTarget","property_path":"count"}
    calls=[{"tool":"inspect_read","args":a} for _ in range(65)]
    reads=invoke("batch","-",data=calls)
    check(len(reads)==65 and all(r["property"]["value"]==0 for r in reads),"bounded reads preserve order across slices")
    calls[35]={"tool":"inspect_read","args":dict(a,property_path="missing")}
    failure=invoke("batch","-",data=calls,expected=1)
    check(failure["failedIndex"]==35 and len(failure["completed"])==35,"batch stops at exact failure")
    create={"tool":"gameobject_create","args":{"name":"MustNotExist"}}
    mixed=[calls[0]]*33+[{"tool":"compile_status"}]+calls+[create]
    problem=invoke("batch","-",data=mixed,expected=1)
    check(problem["failedIndex"]==69 and len(problem["completed"])==69
          and invoke("query","--name","MustNotExist")["total"]==0,"mixed batch stops at global failure index")
    writes=[calls[0]]*2+[{"tool":"inspect_write","args":dict(a,value=18)}]+[calls[0]]*2
    rows=invoke("batch","-",data=writes)
    check([rows[i]["property"]["value"] for i in (0,1,3,4)]==[0,0,18,18],"mixed read/write barriers preserve order")
    invoke("call","inspect_write","--args-file","-",data=dict(a,value=0))
    path=artifacts/"not-created"/"answer.json"
    err=invoke("--out",path,"apply","-",data={"operations":[create]},expected=1)
    check(err["operationStarted"] is False and invoke("query","--name","MustNotExist")["total"]==0,"output preflight prevents mutation")
    plan={"expect":[dict(a,value=0)],"operations":[create]}
    check(invoke("apply","-","--dry-run",data=plan)["planned"]==1,"guarded preview")
    def set_value(n):
        invoke("apply","-",data={"operations":[{"tool":"inspect_write","args":dict(a,value=n)}]})
    set_value(17)
    check(invoke("apply","-",data=plan,expected=1)["code"]=="conflict" and
          invoke("query","--name","MustNotExist")["total"]==0,"intervening edit blocked before first mutation")
    set_value(0)

def runtime_regressions():
    def watch(steps,exit=0,**params):
        plan={"seconds":0.32,"steps":steps,**params}
        r=invoke("watch","-",data=plan,expected=exit)
        return r["report"] if exit==1 else r
    s=invoke("call","pilot_monitor","--args-file","-",data={"action":"start","plan":{"seconds":6}})["id"]
    check(invoke("cancel","--session","other")["cancelled"] is False and invoke("report","--session",s)["running"],"wrong cancellation id leaves monitor alive")
    check(invoke("cancel","--session",s)["id"]==s and not invoke("cancel","--session",s)["cancelled"],"cancel confirms only live session")
    event={"event":"moved","within":0.05}
    check(watch([{"send":"twice"},event,event],sampleHz=5)["passed"],"same-frame events accepted under low sample rate")
    check("deadline" in watch([{"send":"late"},event],1,sampleHz=5)["reason"],"late event rejected even when already recorded")
    check(watch([{"wait":0.32}])["passed"],"wait exactly at duration")
    for invalid in ({"send":""},{"click":" "}):
        check(watch([invalid],2)["code"]=="invalid_params","reject empty "+next(iter(invalid)))
    check(watch([],2,history=24.5)["code"]=="invalid_params","strict integer inputs")
    fields={"big":"/PilotTarget:PilotTarget:bag","text":"/PilotTarget:PilotTarget:longText"}
    check(not watch([{"expect":"big","value":9007199254740992,"within":0.04}],1,watch=fields)["passed"],"exact large integer mismatch")
    check(watch([{"expect":"big","value":9007199254740993},{"record":"big","as":"n"},
                 {"expect":"big","op":"<","value":{"from":"n","add":1}}],watch=fields)["passed"],"integer record and addition")
    check(not watch([{"expect":"big","op":"!=","value":"123"}],1,watch=fields)["passed"],"reject mixed type comparison")
    text=watch([{"expect":"text","value":"a"*512,"within":0.04}],1,watch=fields)
    check(text["valueLengths"]["text"]==516 and len(text["values"]["text"])==512,"compare original and clip only exported string")
    plan={"seconds":0.25,"history":24,"steps":[{"send":"overflow"}]}
    r=invoke("watch","-","--stream",data=plan)
    check(r["passed"] and r["evidence"]["streamLost"]==16 and not r["evidence"]["streamComplete"],"separate scenario and evidence verdicts")
    r=invoke("watch","-","--strict-evidence",data=plan,expected=1)["report"]
    check(not r["passed"] and r["evidence"]["streamLost"]==16,"strict stream loss fails")
    lost=artifacts/"loss.ndjson"
    r=invoke("watch","-","--strict-evidence","--stream-out",lost,data=plan,expected=1)["report"]
    check(r["evidence"]["streamLost"]==16 and not r["passed"] and lost.stat().st_size>0,"file streaming preserves strict loss verdict")
    check(invoke("verify","--no-compile","--plan","examples/probe.json",expected=1)["code"]=="busy"
          and invoke("status")["isPlaying"],"verify plan preserves user session")

def agent_reads():
    paths=[f"/Unit{i}" for i in range(64)]
    plan=dict(tool="inspect_read",paths=paths,component_type="Transform",property_path="m_LocalPosition.x")
    result=invoke("batch","-",data=plan)
    check(result["rows"]==[[p,(i%10)*2] for i,p in enumerate(paths)] and result["type"]=="Float","shared property rows match all 64 coordinates")
    bad=invoke("batch","-",data=dict(plan,paths=paths[:40]+["/Missing"]+paths[40:]),expected=1)
    check(bad["failedPath"]=="/Missing" and bad["failedIndex"]==40 and len(bad["completed"])==40,"shared property failure includes path and completed prefix")
    check(invoke("batch","-",data=dict(plan,tool="inspect_write"),expected=2)["code"]=="usage","shared property form refuses writes")
    result_file=artifacts/"query.json"
    res=subprocess.run([cli,"--project",project,"--budget","512","--out",result_file,"query","--name","Unit","--limit","0"],capture_output=True,check=True)
    preview=json.loads(res.stdout)
    base=json.loads(result_file.read_bytes())["result"]
    check(preview["truncated"] and preview["summary"]["snapshotId"]==base["snapshotId"] and preview["summary"]["canDiff"]
          and len(res.stdout.rstrip())<=512,"small budget retains usable snapshot cursor")
    delta=invoke("query","--name","Unit","--since",preview["summary"]["snapshotId"])
    check("sinceExpired" not in delta and delta["canDiff"],"delta from truncated output")

def scene_queries():
    args=("query","--name","Unit","--component","Transform","--where","m_LocalPosition.x >= 18")
    page=invoke(*args,"--active","true","--fields","path,value","--limit","2")
    check(page["examined"]==100 and page["total"]==10 and page["truncated"] and page["next"]["offset"]==2 and
          page["items"]==[{"path":"/Unit9","value":18},{"path":"/Unit19","value":18}],"filtered numeric page and cursor")
    rest=invoke(*args,"--offset","2","--fields","path,m_LocalPosition.x")
    check(len(rest["items"])==8 and rest["items"][0]["path"]=="/Unit29" and not rest["truncated"],"condition applies before pagination")
    flags=invoke("query","--name","Unit","--component","Rigidbody","--where","m_UseGravity == true")
    check(flags["total"]==100 and flags["items"][0]["value"] is True,"typed boolean comparison")
    for extra in [("--where","m_LocalPosition.x > 0"),("--component","Transform","--where","m_LocalPosition.x <= true"),
                  ("--component","Transform","--where","m_LocalPosition.x <= 1 || true"),
                  ("--component","Transform","--where","missing < 1"),("--component","Transform","--where","m_LocalPosition.x > 0","--since","old")]:
        check(invoke("query","--name","Unit",*extra,expected=2)["code"]=="invalid_params","reject invalid or incompatible property query")
    assert invoke("call","fixture_duplicates")["created"]
    paths=["/Group/Twin[1]","/Group/Twin",r"/Group/Esc\/Node","/Group/Twin[1]"]
    props=dict(component_type="Transform",property_path="m_LocalPosition.x")
    col=dict(tool="inspect_read",paths=paths,**props)
    vals=invoke("batch","-",data=col)
    check([v for _,v in vals["rows"]]==[4,3,5,4],"shared reads preserve duplicate, escaped and inactive paths")
    calls=[dict(tool="inspect_read",args=dict(object_path=p,**props)) for p in paths]
    check([x["property"]["value"] for x in invoke("batch","-",data=calls)]==[4,3,5,4],"array reads honor sibling indices")
    branch=("query","--object-path","/Group","--name","Twin")
    check(invoke(*branch,"--component","Transform","--where","m_LocalPosition.y == 0.1")["total"]==2,
          "compare decimal literal at Unity float precision")
    check(invoke(*branch,"--component","Transform","--where","m_LocalPosition.z == 1e-99",expected=2)["code"]=="invalid_params",
          "reject silent underflow to zero")
    conditions=("--component","Transform","--where","m_LocalPosition.x > 1")
    check(invoke(*branch,*conditions,"--active","true")["total"]==0 and
          invoke(*branch,*conditions,"--active","false")["total"]==2,"active considers inactive parent and filters ancestors")
    snap=invoke(*branch,"--limit","0")
    projected=invoke(*branch,"--fields","name,active","--limit","0")
    group=snap["scenes"][0]["gameObjects"][0]
    check(group["name"]=="Group" and group["childrenNotShown"]==1 and len(group["children"])==2,"filtered tree and omitted children")
    invoke("call","gameobject_set_active","--object-path","/Group","--active","true")
    delta=invoke(*branch,"--since",snap["snapshotId"])
    check(len(delta["changed"])==1 and delta["unchanged"]==2 and delta["changed"][0]["path"]=="/Group","ancestor delta reflects a real edit")
    reduced=invoke(*branch,"--fields","name,active","--since",projected["snapshotId"])
    check(reduced["unchanged"]==2 and reduced["changed"]==[{"instanceId":group["instanceId"],"name":"Group","childrenNotShown":1}],
          "narrow delta includes identity and omitted child count")
    check(invoke(*branch,*conditions,"--active","true")["total"]==2,"property search reflects previous edit")
    depth=invoke(*branch,"--max-depth","0")
    check(depth["total"]==0 and depth["belowMaxDepth"]==3,"depth bound counts omitted children")
    fill={"tool":"gameobject_create","args":{"name":"Cap{i}"},"repeat":501}
    invoke("apply","-",data={"operations":[fill]})
    cap=invoke("query","--component","Transform","--name","Cap","--where","m_LocalPosition.x == 0","--limit","1",expected=2)
    check(cap["code"]=="invalid_params" and "500" in cap["message"],"candidate limit refuses partial answers")

def check_stream(path,report):
    events=[e for line in path.read_bytes().splitlines() for e in json.loads(line)["events"]]
    check(events and [e["seq"] for e in events]==list(range(1,report["journal"]["latest"]+1))
          and report["evidence"]["streamComplete"] and "events" not in report["journal"]
          and Path(report["evidence"]["streamFile"])==path,"complete stream in "+path.name)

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
    health=invoke("health","--check")
    check(health["verified"] and health["roundTripMs"]>=0,"authenticated editor round trip")
    check(health["compatible"] and not health["playing"] and not health["compiling"] and health["ready"] and health["edition"]==("extended" if args.full else "core"),"live version and edition")
    scan=invoke("projects","--discover")["projects"]
    check(len(scan)==1 and scan[0]["online"] and scan[0]["version"]==health["bridgeVersion"]==scan[0]["runningVersion"]
          and scan[0]["runningEdition"]==health["edition"] and not scan[0]["mismatch"],"live project discovery")
    if args.unity:
        dependency=json.loads((project/"Packages/manifest.json").read_bytes())["dependencies"]["dev.unitypilot.bridge"]
        location=Path(dependency.removeprefix("file:"))
        assert location.is_relative_to(artifacts)
        repeat=invoke("install","--package",location)
        check(not repeat["manifestChanged"] and repeat["health"]["compatible"],"repeat install while live")
    check(invoke("tools","fixture_setup")["name"]=="fixture_setup","fixture selected")
    info=invoke("tools")
    check(len(info["matches"])>=100 and not info["errors"],"catalog")
    check(invoke("tools","prefab")["matches"]==[n for n in info["matches"] if "prefab" in n]
          and not invoke("tools","missing_tool_keyword")["matches"],"filtered tool discovery")
    check(("execute_code" in info["matches"])==args.full,"variant")
    if args.full:check(invoke("call","execute_code","--code","return 6 * 7;")["returnValue"]==42,"Roslyn")
    check(invoke("call","fixture_setup")["saved"],"scene")
    trace=artifacts/"verify.ndjson"
    both=invoke("verify","--test","edit","--filter","PilotEditTest","--plan","examples/probe.json","--strict-evidence","--stream-out",trace)
    check(both["tests"]["passed"]==1 and both["report"]["passed"] and both["coverage"]["runtime"]=="scenario","verify compile, tests and runtime")
    check_stream(trace,both["report"])
    saved=trace.read_bytes()
    check(invoke("run","examples/probe.json","--stream-out",trace,expected=2)["code"]=="usage"
          and trace.read_bytes()==saved,"refuse existing stream file")
    check(invoke("--out",trace,"run","examples/probe.json","--stream-out",trace,expected=2)["code"]=="usage"
          and trace.read_bytes()==saved,"reject colliding output before writing error JSON")
    blocked=artifacts/"blocked.ndjson"
    stopped=invoke("verify","--no-compile","--test","edit","--filter","NoSuchPilotTest","--plan","examples/probe.json","--stream-out",blocked,expected=1)
    check(stopped["stage"]=="tests" and not blocked.exists() and not invoke("status")["isPlaying"],"failed checks gate runtime")
    check(invoke("verify","--test","edit","--filter","PilotEditTest")["tests"]["passed"]==1,"compile + EditMode")
    check(invoke("verify","--no-compile","--test","play","--filter","PilotPlayTest")["tests"]["passed"]==1,"PlayMode across reload")
    check(invoke("verify","--no-compile","--test","edit","--filter","NoSuchPilotTest",expected=1)["code"]=="test_failed_or_empty","empty selection")
    check(invoke("call","fixture_setup")["saved"],"scene restored")
    check("Assets/Pilot.unity" in invoke("graph","refs","Assets/PilotTarget.cs")["items"],"GUID reverse refs")
    check(invoke("graph","summary")["updated"]==0,"incremental cache")
    check(len(invoke("batch","examples/batch.json"))==3,"batch")
    preview=invoke("apply","examples/grid.json","--dry-run")
    check(preview["planned"]==200 and preview["deferred"],"new component checks deferred")
    def dry(tool,params,expected=0):
        return invoke("apply","-","--dry-run",data={"operations":[{"tool":tool,"args":params}]},expected=expected)
    check(dry("gameobject_set_active",{"object_path":"/NoSuchObject","active":True},2)["code"]=="invalid_params","reject missing object")
    check(invoke("apply","examples/rollback.json","--dry-run",expected=2)["code"]=="invalid_params","reject missing component type")
    target={"object_path":"/PilotTarget","component_type":"PilotTarget"}
    check(dry("inspect_write",dict(target,values={"badField":1}),2)["code"]=="invalid_params","reject missing field")
    check(dry("inspect_write",dict(target,values={"count":"invalid"}),2)["code"]=="invalid_params","reject invalid value")
    check(not dry("inspect_write",dict(target,values={"count":42}))["deferred"] and
          invoke("call","inspect_read","--object-path","/PilotTarget","--component-type","PilotTarget","--property-path","count")["property"]["value"]==0,"serialized preview untouched")
    bulk_regressions()
    snap=invoke("query","--name","Unit99","--limit","0")
    check(snap["canDiff"] and not invoke("query","--limit","1")["canDiff"],"snapshot coverage")
    check("sinceExpired" in invoke("query","--since","expired"),"expired snapshot explicit")
    check(invoke("query","--name","Unit99")["total"]==0,"dry run untouched")
    check(invoke("apply","examples/rollback.json",expected=1)["code"]=="apply_failed" and invoke("query","--name","RevertMe")["total"]==0,"undo failure")
    editing_regressions()
    bench=benchmark()
    t=time.perf_counter()
    grid=invoke("apply","examples/grid.json")
    bench["gridMs"]=round((time.perf_counter()-t)*1000,3)
    check(grid["applied"]==200 and invoke("call","inspect_read","--object-path","/Unit99","--component-type","Rigidbody","--property-path","m_Mass")["property"]["value"]==2,"grid and mass")
    change=invoke("query","--name","Unit99","--since",snap["snapshotId"])
    check("sinceExpired" not in change and len(change["added"])==1 and change["canDiff"],"unpaged delta with default CLI args")
    agent_reads()
    if args.compare_171:
        from compare.agent import compare
        compare(ROOT,project,cli,artifacts,health)
    scene_queries()
    invoke("call","fixture_setup")
    check(invoke("play","--paused")["isPaused"],"play paused")
    check(invoke("step","--count","3","--changes","--paths","@scene:/PilotTarget/Transform/position")["steppedFrames"]==3,"stepping")
    invoke("resume")
    runtime_regressions()
    check(invoke("watch","examples/probe.json")["values"]["count"]==1 and invoke("status")["isPlaying"],"watch preserves existing play")
    check(len(invoke("events","--after","3","--limit","2")["events"])==2,"cursor")
    invoke("stop")
    report=invoke("run","examples/probe.json","--stream")
    check(report["values"]=={"count":1,"x":2} and report["journal"]["logs"][0]["count"]==3,"actions, event, assertions, log grouping")
    def events(steps,expected):
        plan={"warmupFrames":2,"seconds":1.5,"history":24,"steps":steps}
        r=invoke("run","-",data=plan,expected=expected)
        return r["report"] if expected else r
    moved={"event":"moved","within":0.35}
    r=events([{"send":"twice"},{"send":"noop"},moved],1)
    check(r["failedStep"]==2 and "deadline" in r["reason"],"stale events rejected")
    check(events([{"send":"twice"},moved,moved],0)["passed"],"synchronous duplicate events consumed separately")
    check("history lost" in events([{"send":"overflow"},moved],1)["reason"],"missing event history fails closed")
    check(invoke("run","examples/click.json")["values"]["pressed"],"uGUI")
    failure=invoke("verify","--no-compile","--plan","examples/invariant.json","--stream-out",artifacts/"fail.ndjson",expected=1)
    check(failure["stage"]=="runtime" and not failure["report"]["passed"] and not invoke("status")["isPlaying"],"runtime failure stage and cleanup")
    check(invoke("run","-",data={"invalid":True},expected=2)["code"]=="invalid_params","reject invalid plan")
    check(invoke("run","examples/invariant.json","--keep",expected=1)["code"]=="verification_failed" and invoke("status")["isPaused"],"early fail and pause")
    invoke("stop")
    shot=artifacts/"failure.png"
    r=invoke("run","examples/thread.json","--capture-on-fail",shot,expected=1)["report"]
    check(r["journal"]["errors"]==1 and r["journal"]["logs"][0]["frame"]==-1 and shot.read_bytes().startswith(b"\x89PNG"),"worker exception evidence")
    check(not invoke("status")["isPlaying"],"owned session cleanup")
    invoke("call","fixture_error")
    verify=invoke("verify","--no-compile",expected=1)
    check(verify["code"]=="console_errors" and verify["details"]["errorDelta"]["before"]>=1 and
          verify["details"]["errorDelta"]["newErrors"]==0,"existing console errors remain strict")
    invoke("call","console_clear")
    # The previous test deliberately leaves an error in the disposable Editor.
    # Exercise the post-play gate only after checking and clearing that baseline.
    post=invoke("verify","--no-compile","--plan","-",data={"seconds":0.5,"failOn":"none","steps":[{"send":"error"},{"wait":0.1}]},expected=1)
    check(post["stage"]=="console_after_play" and post["code"]=="console_errors","verify checks console again after scenario")
    invoke("call","console_clear")
    if args.builds:
        for dev in (True,False):
            exe=artifacts/("dev" if dev else "release")/"Player.exe"
            build=invoke("--timeout","300","call","build_player","--output-path",exe,"--development",str(dev).lower())
            check(build["succeeded"] and (exe.parent/"Player_Data/Managed/UnityPilot.Runtime.dll").exists()==dev,"player assembly gate development="+str(dev))
            if dev:
                check(invoke("player",exe,"examples/probe.json","--headless","--stream")["report"]["passed"],"development player live")
                trace=artifacts/"player.ndjson"
                check_stream(trace,invoke("player",exe,"examples/probe.json","--headless","--strict-evidence","--stream-out",trace)["report"])
                check(invoke("player",exe,"examples/error.json","--headless",expected=1)["details"]["report"]["journal"]["errors"]==1,"development player error")
    result=dict(checks=passed,bench=bench,version=invoke("health")["unity"],cliBytes=cli.stat().st_size)
    (artifacts/"results.json").write_text(json.dumps(result,indent=2))
    print("PASS",len(passed),bench)
if __name__=="__main__":
    proc=prepare() if args.unity else None
    try:
        suite()
        if args.soak_seconds:
            from pressure import measure
            measure(invoke,cli,project,artifacts,args.soak_seconds)
    finally:
        if proc:
            try:invoke("call","fixture_quit")
            except Exception:pass
            try:proc.wait(timeout=30)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait(timeout=30)
                raise
    if workspace:
        reports=ROOT/".build/reports"
        reports.mkdir(exist_ok=True)
        inside(ROOT,reports)
        report=reports/(project.name+"-"+workspace.path.name)
        report.mkdir()
        for name in ("results.json","failure.png","load.json","agent.json"):
            if (artifacts/name).is_file():
                shutil.copyfile(artifacts/name,report/name)
        print("Reports",report,flush=True)
        workspace.finish()
