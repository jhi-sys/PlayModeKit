mod batch;
mod bridge;
mod discovery;
mod editor;
mod global;
mod graph;
mod install;
mod lifecycle;
mod output;
mod player;
mod stream;
mod team;
mod workflow;
use bridge::Client;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
type Res<T> = Result<T, Value>;
fn err(code: &str, message: impl AsRef<str>) -> Value {
    json!({"code":code,"message":message.as_ref()})
}
fn ioerr(e: io::Error) -> Value {
    err("io", e.to_string())
}
fn read_json(p: &Path) -> Res<Value> {
    let bytes = if p == Path::new("-") {
        let mut buf = Vec::new();
        io::stdin()
            .take(8 * 1024 * 1024 + 1)
            .read_to_end(&mut buf)
            .map_err(ioerr)?;
        buf
    } else {
        fs::read(p).map_err(|e| err("io", format!("{}: {e}", p.display())))?
    };
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(err("usage", "Input exceeds 8 MiB"));
    }
    serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(&bytes))
        .map_err(|e| err("usage", format!("{}: {e}", p.display())))
}
fn usage(msg: &str) -> Value {
    err("usage", msg)
}
fn take(a: &mut Vec<String>, key: &str) -> Res<Option<String>> {
    if let Some(i) = a.iter().position(|v| v == key) {
        a.remove(i);
        if i == a.len() || a[i].starts_with("--") {
            return Err(usage(&format!("Value needed after {key}")));
        }
        Ok(Some(a.remove(i)))
    } else {
        Ok(None)
    }
}
fn flag(a: &mut Vec<String>, key: &str) -> bool {
    if let Some(i) = a.iter().position(|v| v == key) {
        a.remove(i);
        true
    } else {
        false
    }
}
fn next(a: &mut Vec<String>, what: &str) -> Res<String> {
    if a.is_empty() || a[0].starts_with("--") {
        Err(usage(&format!("Expected {what}")))
    } else {
        Ok(a.remove(0))
    }
}
fn end(a: &[String]) -> Res<()> {
    if a.is_empty() {
        Ok(())
    } else {
        Err(usage(&format!("Unexpected argument: {}", a[0])))
    }
}
fn integer(s: &str, lo: u64, hi: u64) -> Res<u64> {
    s.parse::<u64>()
        .ok()
        .filter(|n| *n >= lo && *n <= hi)
        .ok_or_else(|| usage(&format!("Expected integer {lo}..{hi}, got {s}")))
}
fn scalar(s: &str) -> Value {
    if let Some(s) = s.strip_prefix("str:") {
        return json!(s);
    }
    serde_json::from_str(s).unwrap_or_else(|_| json!(s))
}
fn args(mut a: Vec<String>) -> Res<Value> {
    let mut v = if let Some(f) = take(&mut a, "--args-file")? {
        read_json(Path::new(&f))?
    } else {
        json!({})
    };
    if !v.is_object() {
        return Err(usage("Input must be an object"));
    }
    while !a.is_empty() {
        let k = a.remove(0);
        let raw = k
            .strip_prefix("--")
            .ok_or_else(|| usage("Use --key value, --args-file path or --args-file -"))?;
        let (raw, s) = if let Some((k, s)) = raw.split_once('=') {
            (k, s.to_owned())
        } else if a.is_empty() || a[0].starts_with("--") {
            (raw, "true".into())
        } else {
            (raw, a.remove(0))
        };
        if raw.is_empty() {
            return Err(usage("Empty argument name"));
        }
        let (key, prop) = raw
            .split_once('.')
            .map_or((raw, None), |(x, y)| (x, Some(y)));
        let key = key.replace('-', "_");
        let mut x = scalar(&s);
        if matches!(key.as_str(), "position" | "scale" | "rotation")
            && s.contains(',')
            && x.is_string()
        {
            let nums: Vec<_> = s.split(',').map(|n| scalar(n.trim())).collect();
            if nums.len() == 3 && nums.iter().all(Value::is_number) {
                x = json!({"x":nums[0],"y":nums[1],"z":nums[2]});
            } else if nums.len() == 2 && nums.iter().all(Value::is_number) {
                x = json!(nums);
            }
        }
        if let Some(prop) = prop {
            if v[&key].is_null() {
                v[&key] = json!({})
            }
            if !v[&key].is_object() {
                return Err(usage("Expected object"));
            }
            v[&key][prop] = x;
        } else if let Some(old) = v.get_mut(&key) {
            if let Some(list) = old.as_array_mut() {
                list.push(x)
            } else {
                *old = json!([old, x]);
            }
        } else if matches!(
            key.as_str(),
            "paths" | "animators" | "object_paths" | "markers"
        ) && !x.is_array()
        {
            v[&key] = json!([x]);
        } else {
            v[&key] = x;
        }
    }
    Ok(v)
}

const HELP: &str = r#"Rust-powered Automation, Verification & Editing for the Unity Editor
rave [--project ROOT] [--timeout 120] [--out FILE] [--budget BYTES] COMMAND
  projects | status | health | tools [NAME or keyword] | job ID [--wait]
  call TOOL [--key VALUE ... | --args-file FILE|-]    --values.m_Mass 2
  query [--name TEXT] [--limit 20 | --since ID] | inspect --object-path /Player
  query --component TYPE --where "health <= 0" [--active true] [--fields path,value]
  logs [--type error,warning --limit 20 --stack-trace] | capture --view game
  play [--paused] | stop | pause | resume | step [--count N --paths PATH --changes]
  verify [--no-compile] [--test edit|play] [--filter REGEX] [--plan SCENARIO.json]
  apply PLAN.json [--dry-run] | batch CALLS.json    array or {tool:"inspect_read",paths,component_type,property_path}
  run PLAN.json [--keep] [--stream] [--capture-on-fail PATH]   start play, verify, clean up
  watch [PLAN.json] [--seconds N] [--stream]      already playing, NDJSON stream
  events [--after N] [--limit N] | report | cancel [--session ID]
  player EXE PLAN.json [--headless] [--stream] | tail Player.log [--lines N]
  --strict-evidence on run, watch, player or verify --plan streams events and fails on loss.
  --stream-out NEW.ndjson writes events to a new file instead of stdout.
  graph [summary|find TEXT|refs ASSET|deps ASSET|missing] [--limit 30] [--rebuild]
  install [--global] [--codex] [--shortcut] [--replace] [--package DIR | --edition core|extended]
  uninstall --global (--dry-run | --confirm PLAN_ID)
  --project ROOT uninstall --dry-run [--backups] [--adopt] [--restore]
  --project ROOT uninstall --confirm PLAN_ID [--backups] [--adopt] [--restore]
  --project ROOT uninstall --forget (--dry-run | --confirm PLAN_ID)   archive a stale record only
  --project ROOT uninstall --verify
  projects --installed | projects --discover | health [--check]
  --project ROOT install --update     upgrade a local bridge and keep its edition
  --project ROOT install --team       add the pinned Git package for a shared project
  --project ROOT install --register [--from OLD_ROOT]   record an existing local package
    --codex copies the distribution and registers the skill. Outside a project it only sets up Codex.
    --replace explicitly switches a closed project's existing local bridge.
Use --project before the command. Prefix a numeric-looking string with str:.
Exit 0 success, 1 validation/tool failure, 2 usage, 3 offline, 4 timeout."#;

fn run(opts: &Options, mut a: Vec<String>) -> Res<Value> {
    let cmd = next(&mut a, "command")?;
    let project = opts.project.as_deref();
    match cmd.as_str() {
        "uninstall" => return lifecycle::uninstall(project, a),
        "projects" => {
            let installed = flag(&mut a, "--installed");
            let discover = flag(&mut a, "--discover");
            end(&a)?;
            if discover {
                if installed {
                    return Err(usage("Choose --installed or --discover"));
                }
                return discovery::scan(project);
            }
            if installed {
                return lifecycle::list_for(project);
            }
            return Ok(bridge::projects());
        }
        "graph" | "install" | "health" => {
            let root = opts.project.clone().or_else(bridge::local_project);
            return match cmd.as_str() {
                "install" => {
                    if a.iter().any(|s| s == "--global") && project.is_some() {
                        return Err(usage("--global cannot target a project"));
                    }
                    if project.is_none()
                        && a.iter()
                            .any(|s| matches!(s.as_str(), "--update" | "--register" | "--team"))
                    {
                        return Err(usage("Use --project ROOT for project installation modes"));
                    }
                    install::run(root.as_deref(), a)
                }
                "health" => {
                    let check = flag(&mut a, "--check");
                    end(&a)?;
                    bridge::health(root.as_deref(), opts.timeout, check)
                }
                _ => graph::run(&root.ok_or_else(|| usage("Pass --project ROOT"))?, a),
            };
        }
        "player" | "tail" => return player::run(&cmd, a, opts.timeout),
        _ => {}
    }
    // Raw calls, plans and even watch scenarios can mutate state. Only these
    // fixed, read-only commands may auto-select a single unrelated Editor.
    if !matches!(
        cmd.as_str(),
        "tools" | "job" | "status" | "query" | "inspect" | "logs" | "events" | "report"
    ) && project.is_none()
        && bridge::local_project().is_none()
    {
        return Err(err(
            "project_required",
            "Run from the Unity project or specify --project ROOT before this command.",
        ));
    }
    let mut c = Client::new(project, opts.timeout)?;
    match cmd.as_str() {
        "job" => {
            let id = next(&mut a, "job id")?;
            let wait = flag(&mut a, "--wait");
            end(&a)?;
            c.job(&id, wait)
        }
        "tools" => {
            let q = if a.is_empty() {
                String::new()
            } else {
                next(&mut a, "tool name")?
            };
            end(&a)?;
            // Older bridges ignore lookup and return the complete catalog.
            let lookup = if q.is_empty() || bridge::name(&q).is_ok() {
                format!("/tools?lookup={q}")
            } else {
                "/tools".into()
            };
            let catalog = c.get(&lookup)?;
            if let Some(entry) = catalog.get("entry") {
                return Ok(entry.clone());
            }
            if catalog["matches"].is_array() {
                return Ok(catalog);
            }
            let items = catalog["tools"]
                .as_array()
                .ok_or_else(|| err("protocol", "No tool catalog"))?;
            if let Some(x) = items.iter().find(|x| x["name"] == q) {
                return Ok(x.clone());
            }
            let matches: Vec<_> = items
                .iter()
                .filter_map(|x| x["name"].as_str())
                .filter(|n| n.contains(&q))
                .collect();
            Ok(json!({"matches":matches,"errors":catalog["discoveryErrors"]}))
        }
        "run" | "watch" | "verify" | "batch" | "apply" => workflow::run(&mut c, &cmd, a),
        "events" | "report" | "cancel" => {
            let mut v = args(a)?;
            v["action"] = json!(cmd);
            c.call("pilot_monitor", v)
        }
        _ => {
            let tool = match cmd.as_str() {
                "call" => next(&mut a, "tool name")?,
                "status" => "play_mode_status".into(),
                "play" => "play_mode_play".into(),
                "stop" => "play_mode_stop".into(),
                "pause" => "play_mode_pause".into(),
                "resume" => "play_mode_unpause".into(),
                "step" => "play_mode_step".into(),
                "logs" => "console_read_logs".into(),
                "capture" => "capture_screenshot".into(),
                "query" => "scene_browse_hierarchy".into(),
                "inspect" => "inspect_list".into(),
                _ => return Err(usage("Unknown command; see rave --help")),
            };
            let mut v = args(a)?;
            defaults(&cmd, &mut v);
            if tool == "execute_code"
                && let Some(file) = v.as_object_mut().and_then(|o| o.remove("file"))
            {
                if v.get("code").is_some() || v.get("code_base64").is_some() {
                    return Err(usage("Choose --file or --code"));
                }
                let text =
                    fs::read_to_string(file.as_str().ok_or_else(|| usage("Expected --file path"))?)
                        .map_err(ioerr)?;
                v["code"] = json!(text.trim_start_matches('\u{feff}'));
            }
            if tool == "capture_screenshot" && v.get("save_path").is_none() {
                let name = format!(
                    "capture-{}-{}.png",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                );
                v["save_path"] = json!(c.root().join("Temp/RAVE").join(name));
            }
            let paged = v["offset"].as_i64().is_some_and(|n| n > 0);
            let mut result = c.call(&tool, v)?;
            if cmd == "query" && result["snapshotId"].is_string() {
                result["canDiff"] = json!(!paged && result["truncated"] != true);
            }
            Ok(result)
        }
    }
}
fn defaults(cmd: &str, v: &mut Value) {
    if (cmd == "logs" || cmd == "query" && v.get("since").is_none()) && v.get("limit").is_none() {
        v["limit"] = json!(20);
    }
    if cmd == "logs" && v.get("type").is_none() {
        v["type"] = json!("error,warning");
    }
}

struct Options {
    project: Option<PathBuf>,
    timeout: u64,
    out: Option<output::Output>,
    budget: usize,
}
fn execute(opts: &mut Options, mut a: Vec<String>) -> Res<Value> {
    let mut destination = None;
    while a.first().is_some_and(|s| s.starts_with("--")) {
        let k = a.remove(0);
        let value = next(&mut a, "option value")?;
        match k.as_str() {
            "--project" => opts.project = Some(PathBuf::from(value).canonicalize().map_err(ioerr)?),
            "--timeout" => opts.timeout = integer(&value, 1, 86400)?,
            "--out" => destination = Some(PathBuf::from(value)),
            "--budget" => opts.budget = integer(&value, 512, 67108864)? as usize,
            _ => return Err(usage("Unknown global option. See --help")),
        }
    }
    if let Some(path) = destination {
        if matches!(
            a.first().map(String::as_str),
            Some("verify" | "run" | "watch" | "player")
        ) {
            for pair in a.windows(2).filter(|pair| pair[0] == "--stream-out") {
                stream::distinct(&path, Path::new(&pair[1]))?;
            }
        }
        opts.out=Some(output::Output::reserve(path).map_err(|e| {
            json!({"code":"io","stage":"output_preflight","operationStarted":false,"message":e.to_string()})
        })?);
    }
    run(opts, a)
}
fn emit(v: &Value) -> Res<()> {
    writeln!(io::stdout().lock(), "{v}").map_err(ioerr)
}
fn main() -> ExitCode {
    let a: Vec<_> = env::args().skip(1).collect();
    if a.is_empty()
        && io::IsTerminal::is_terminal(&io::stdin())
        && io::IsTerminal::is_terminal(&io::stdout())
        && let Ok(manager) = global::manager()
    {
        return match std::process::Command::new(manager).status() {
            Ok(s) if s.success() => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        };
    }
    if let Some(code) = global::dispatch(&a) {
        return code;
    }
    match a.first().map(String::as_str) {
        None | Some("--help" | "help" | "-h") => {
            println!("RAVE {}\n{HELP}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--version" | "-V") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => (),
    }
    let mut opts = Options {
        project: None,
        timeout: 120,
        out: None,
        budget: 16384,
    };
    let (result, code) = match execute(&mut opts, a) {
        Ok(v) => (json!({"ok":true,"result":v}), 0),
        Err(e) => {
            let code = match e["code"].as_str() {
                Some("usage" | "invalid_params") => 2,
                Some(
                    "offline" | "project_required" | "incompatible" | "ambiguous" | "transport"
                    | "auth",
                ) => 3,
                Some("timeout") => 4,
                _ => 1,
            };
            (json!({"ok":false,"error":e}), code)
        }
    };
    let line = result.to_string();
    if let Some(f) = &mut opts.out
        && let Err(e) = f.commit(line.as_bytes())
    {
        let _ = emit(
            &json!({"ok":false,"error":ioerr(e),"operationExit":code,"stage":"output_delivery","retry":"inspect_before_retry","summary":output::summary(&result)}),
        );
        return ExitCode::FAILURE;
    }
    let output = if line.len() <= opts.budget {
        result
    } else {
        let mut p = opts.out.as_ref().map(|out| out.path.clone());
        if p.is_none() {
            let f = std::env::temp_dir().join(format!(
                "rave-{}-{}.json",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos()
            ));
            if fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&f)
                .and_then(|mut h| h.write_all(line.as_bytes()))
                .is_ok()
            {
                p = Some(f)
            }
        }
        let Some(path) = p else {
            let _ = emit(
                &json!({"ok":false,"operationExit":code,"stage":"output_delivery","retry":"inspect_before_retry","summary":output::summary(&result),"error":{"code":"io","message":"Cannot store the full result. Inspect before retrying."}}),
            );
            return ExitCode::FAILURE;
        };
        output::preview(&result, &line, &path, opts.budget)
    };
    if emit(&output).is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::from(code)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_deltas_are_never_implicitly_paged() {
        let mut q = json!({"since":"snap-id"});
        defaults("query", &mut q);
        assert!(q.get("limit").is_none());
        let mut q = json!({});
        defaults("query", &mut q);
        assert_eq!(q["limit"], 20);
    }

    #[test]
    fn inputs() {
        let v = args(
            "--name str:001 --paths a --paths b --position 1,2,3 --values.m_Mass 5 --changes"
                .split_whitespace()
                .map(String::from)
                .collect(),
        )
        .unwrap();
        assert_eq!(
            v,
            json!({"name":"001","paths":["a","b"],"position":{"x":1,"y":2,"z":3},"values":{"m_Mass":5},"changes":true})
        );
        assert!(args(vec!["--x".into(), "1".into(), "--x.y".into()]).is_err());
    }
}
