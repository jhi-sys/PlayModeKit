use crate::*;
use std::{
    thread::sleep,
    time::{Duration, Instant},
};
use ureq::{Agent, config::Config};

#[derive(Clone)]
struct Target {
    path: PathBuf,
    name: String,
    port: u16,
    token: String,
    pid: u64,
}

fn identity(p: &Path) -> String {
    let s = p
        .canonicalize()
        .unwrap_or_else(|_| p.to_owned())
        .to_string_lossy()
        .replace('\\', "/");
    let s = s.trim_start_matches("//?/").trim_end_matches('/');
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_owned()
    }
}
pub fn local_project() -> Option<PathBuf> {
    env::current_dir()
        .ok()?
        .ancestors()
        .find(|p| p.join("ProjectSettings/ProjectVersion.txt").is_file())
        .map(Path::to_owned)
}
fn instances() -> Vec<Target> {
    let dir = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|s| PathBuf::from(s).join(".local/share")))
    };
    let Some(dir) = dir else { return vec![] };
    let Ok(files) = fs::read_dir(dir.join("UnityPilot/instances")) else {
        return vec![];
    };
    files
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "json" {
                return None;
            }
            let d = read_json(&p).ok()?;
            let path = PathBuf::from(d["projectPath"].as_str()?);
            let token = d["token"].as_str()?;
            if !path.is_absolute()
                || token.len() < 16
                || !token.bytes().all(|b| b.is_ascii_graphic())
            {
                return None;
            }
            Some(Target {
                path: if path.ends_with("Assets") {
                    path.parent()?.to_owned()
                } else {
                    path
                },
                name: d["projectName"].as_str()?.to_string(),
                port: d["port"].as_u64()?.try_into().ok()?,
                token: token.into(),
                pid: d["pid"].as_u64()?,
            })
        })
        .collect()
}
fn select(targets: Vec<Target>, path: Option<&Path>) -> Res<Target> {
    let candidates: Vec<_> = targets
        .into_iter()
        .filter(|t| path.is_none_or(|p| identity(&t.path) == identity(p)))
        .collect();
    match candidates.len() {
        1 => Ok(candidates.into_iter().next().unwrap()),
        0 => Err(err(
            "offline",
            format!(
                "No RAVE Editor for {}. Open the project with dev.unitypilot.bridge installed; run rave projects.",
                path.map_or_else(|| "this selection".into(), |p| p.display().to_string())
            ),
        )),
        _ => Err(err(
            "ambiguous",
            "Multiple Editors. Use --project <absolute path>.",
        )),
    }
}
fn agent() -> Agent {
    Config::builder()
        .proxy(None)
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}
pub fn known_paths() -> impl Iterator<Item = PathBuf> {
    instances().into_iter().map(|t| t.path)
}
pub fn projects() -> Value {
    projects_for(None)
}
pub fn projects_for(root: Option<&Path>) -> Value {
    let a = agent();
    let wanted = root.map(identity);
    Value::Array(
        instances()
            .into_iter()
            .filter(|t| wanted.as_ref().is_none_or(|key| identity(&t.path) == *key))
            .map(|t| {
                let info = request(&a, &t, "/health", None, Duration::from_millis(700))
                    .ok()
                    .filter(|h| h["editorPid"].as_u64().is_none_or(|pid| pid == t.pid));
                let mut result =
                    json!({"name":t.name,"path":t.path,"pid":t.pid,"online":info.is_some()});
                if let Some(h) = info {
                    result["bridgeVersion"] = h.get("bridgeVersion").unwrap_or(&h["v"]).clone();
                    result["edition"] = install::edition_value(&h["edition"]);
                }
                result
            })
            .collect(),
    )
}
pub fn health(project: Option<&Path>, timeout: u64, check: bool) -> Res<Value> {
    let version = env!("CARGO_PKG_VERSION");
    let local = install::diagnose(project);
    let result = Client::new(project, timeout).and_then(|mut c| {
        let mut info = c.get("/health")?;
        let bridge = info["bridgeVersion"]
            .as_str()
            .or_else(|| info["v"].as_str())
            .map(str::to_owned);
        let compatible = bridge.as_deref() == Some(version);
        if !info["edition"].is_string() {
            let list = c.get("/tools")?;
            if let Some(tools) = list["tools"].as_array() {
                info["edition"] = json!(if tools.iter().any(|x| x["name"] == "execute_code") {
                    "extended"
                } else {
                    "core"
                });
            }
        }
        info["edition"] = install::edition_value(&info["edition"]);
        info["bridgeVersion"] = json!(bridge);
        info["cliVersion"] = json!(version);
        info["compatible"] = json!(compatible);
        info["online"] = json!(true);
        info["path"] = json!(c.root());
        info["pid"] = json!(c.t.pid);
        if let Some(id) = info["editorPid"].as_u64()
            && id != c.t.pid
        {
            return Err(err("restarted", "The Editor changed during discovery"));
        }
        info["local"] = if project.is_some() {
            local.clone()
        } else {
            install::diagnose(Some(c.root()))
        };
        info["ready"] = json!(
            compatible
                && info["state"] == "running"
                && info["compiling"] != true
                && info["mainThread"]["dialog"].is_null()
                && info["mainThread"]["stalledMs"].as_u64().unwrap_or(0) < 5000
        );
        if !compatible {
            info["code"] = json!("incompatible");
            info["message"] = json!("Use the matching CLI and Editor bridge release.");
            return Err(info);
        }
        if check {
            if info["ready"] != true {
                return Err(json!({"code":"busy","message":"Editor is not ready","details":info}));
            }
            if info["local"]["bridge"] == "present"
                && discovery::package_mismatch(&info["local"], &info)
            {
                return Err(err(
                    "incompatible",
                    "This Editor has not loaded the selected bridge. Reopen the project.",
                ));
            }
            let start = Instant::now();
            let pid = c.t.pid;
            let status = c.read("play_mode_status", json!({}))?;
            if info["editorPid"] != pid
                || !status["isPlaying"].is_boolean()
                || status["isCompiling"] != false
                || c.t.pid != pid
                || info["projectKey"] != lifecycle::unity_key(c.root())
            {
                return Err(err(
                    "conflict",
                    "Editor identity or main-thread status changed. Retry after loading.",
                ));
            }
            info["roundTripMs"] = json!(start.elapsed().as_micros() as f64 / 1000.);
            info["verified"] = json!(true);
            info["status"] = status;
            if let Err(problem) = lifecycle::verified(c.root(), &info) {
                info["historyWarning"] = problem;
            }
        }
        Ok(info)
    });
    result.map_err(|mut e| {
        if e.get("online").is_none() {
            e["online"] = json!(false);
            e["ready"] = json!(false);
            e["cliVersion"] = json!(version);
            e["local"] = local;
        }
        e
    })
}

fn request(a: &Agent, t: &Target, path: &str, body: Option<&Value>, left: Duration) -> Res<Value> {
    let url = format!("http://127.0.0.1:{}{}", t.port, path);
    let auth = format!("Bearer {}", t.token);
    let timeout = Some(left.min(Duration::from_secs(15)));
    let res = match body {
        Some(obj) => a
            .post(url)
            .header("Authorization", auth)
            .header("Content-Type", "application/json")
            .config()
            .timeout_global(timeout)
            .build()
            .send(obj.to_string()),
        None => a
            .get(url)
            .header("Authorization", auth)
            .config()
            .timeout_global(timeout)
            .build()
            .call(),
    };
    let mut response = res.map_err(|e| {
        err(
            "transport",
            format!(
                "Editor request failed ({e}). A write might have run; inspect before retrying."
            ),
        )
    })?;
    let code = response.status().as_u16();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| err("transport", e.to_string()))?;
    if code == 401 {
        return Err(err(
            "auth",
            "Editor authentication changed; reselect the project.",
        ));
    }
    let mut v: Value = serde_json::from_slice(&bytes).map_err(|_| {
        err(
            "transport",
            format!("Missing JSON response (HTTP {code}) during Editor reload or disconnect."),
        )
    })?;
    if !(200..300).contains(&code) || v["status"] == "error" {
        return Err(if v["error"].is_object() {
            v["error"].take()
        } else {
            err("http", format!("Editor returned HTTP {code}"))
        });
    }
    if v.get("result").is_some() {
        let mut result = v["result"].take();
        if result.is_object() {
            for key in ["next", "truncated"] {
                if let Some(x) = v.get(key) {
                    result[key] = x.clone();
                }
            }
        }
        Ok(result)
    } else {
        Ok(v)
    }
}

pub struct Client {
    agent: Agent,
    t: Target,
    end: Instant,
}
pub fn name(s: &str) -> Res<()> {
    if !(1..=80).contains(&s.len())
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(err("usage", "Invalid tool or job id"));
    }
    Ok(())
}
impl Client {
    pub fn new(project: Option<&Path>, seconds: u64) -> Res<Self> {
        let t = select(instances(), project.or(local_project().as_deref()))?;
        Ok(Self {
            agent: agent(),
            t,
            end: Instant::now() + Duration::from_secs(seconds),
        })
    }
    pub fn root(&self) -> &Path {
        &self.t.path
    }
    pub fn renew(&mut self, seconds: u64) {
        self.end = Instant::now() + Duration::from_secs(seconds);
    }
    pub fn wait(&self, ms: u64) -> Res<()> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(err(
                "timeout",
                "Timed out. Work may still be running. Inspect status before retrying.",
            ));
        }
        sleep(left.min(Duration::from_millis(ms)));
        Ok(())
    }
    fn send(&mut self, path: &str, body: Option<&Value>, read: bool) -> Res<Value> {
        let start = Instant::now();
        loop {
            let left = self.end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(err("timeout", "Deadline exceeded; inspect Editor state."));
            }
            match request(&self.agent, &self.t, path, body, left) {
                Err(e)
                    if read
                        && matches!(
                            e["code"].as_str(),
                            Some("transport" | "auth" | "server_stopped")
                        )
                        && start.elapsed() < Duration::from_secs(40) =>
                {
                    self.wait(180)?;
                    if let Ok(t) = select(instances(), Some(&self.t.path)) {
                        if t.pid != self.t.pid {
                            return Err(err(
                                "restarted",
                                "Editor process changed during this operation.",
                            ));
                        }
                        self.t = t;
                    }
                }
                x => return x,
            }
        }
    }
    pub fn get(&mut self, path: &str) -> Res<Value> {
        self.send(path, None, true)
    }
    pub fn read_batch(&mut self, calls: &[Value]) -> Res<Value> {
        self.read_slice("/read-batch", &json!({"calls":calls}))
    }
    pub fn read_column(&mut self, body: &Value) -> Res<Value> {
        self.read_slice("/read-column", body)
    }
    fn read_slice(&mut self, path: &str, body: &Value) -> Res<Value> {
        let mut reply = self.send(path, Some(body), false)?;
        if reply["state"] == "running"
            && let Some(id) = reply["jobId"].as_str()
        {
            reply = self.job(id, true)?;
        }
        Ok(reply)
    }
    pub fn read(&mut self, tool: &str, args: Value) -> Res<Value> {
        name(tool)?;
        self.send(&format!("/tools/{tool}"), Some(&args), true)
    }
    pub fn job(&mut self, id: &str, follow: bool) -> Res<Value> {
        name(id)?;
        let path = format!("/jobs/{id}");
        let mut delay = 20;
        loop {
            let mut v = self.get(&path).map_err(|mut e| {
                e["jobId"] = json!(id);
                e
            })?;
            if !follow {
                return Ok(v);
            }
            match v["status"].as_str() {
                Some("running" | "pending") => {
                    self.wait(delay).map_err(|mut e| {
                        e["jobId"] = json!(id);
                        e
                    })?;
                    delay = (delay * 2).min(150);
                }
                Some("completed") => return Ok(v["result"].take()),
                _ => return Err(json!({"code":"job_failed","jobId":id,"details":v})),
            }
        }
    }
    pub fn call(&mut self, tool: &str, args: Value) -> Res<Value> {
        name(tool)?;
        if !args.is_object() {
            return Err(err("usage", "Tool input must be a JSON object"));
        }
        let mut v = self.send(&format!("/tools/{tool}"), Some(&args), false)?;
        if v["state"] == "running"
            && let Some(id) = v["jobId"].as_str()
        {
            v = self.job(id, true)?;
        }
        if matches!(tool, "play_mode_play" | "play_mode_stop") && v["deferred"] == true {
            let play = tool == "play_mode_play";
            let mut delay = 20;
            loop {
                self.wait(delay)?;
                delay = (delay * 2).min(100);
                let s = self.read("play_mode_status", json!({}))?;
                if !s["refused"].is_null() && s["pending"].is_null() {
                    return Err(json!({"code":"play_refused","details":s}));
                }
                if s["isPlaying"] == play
                    && s["pending"].is_null()
                    && (!play || args["paused"] != true || s["isPaused"] == true)
                {
                    return Ok(s);
                }
            }
        }
        if (!v["error"].is_null() && v["error"] != false && v["error"] != "")
            || v["success"] == false
            || v["succeeded"] == false && tool == "build_player"
        {
            return Err(json!({"code":"tool_error","tool":tool,"details":v}));
        }
        Ok(v)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_fallback_to_other_project() {
        let t = Target {
            path: env::current_dir().unwrap(),
            name: "x".into(),
            port: 123,
            token: String::new(),
            pid: 0,
        };
        assert!(select(vec![t.clone(), t.clone()], None).is_err());
        assert!(select(vec![t], Some(Path::new("other"))).is_err());
        assert!(name("../job").is_err());
    }
}
