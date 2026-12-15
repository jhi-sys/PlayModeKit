use super::*;

pub fn run(c: &mut Client, cmd: &str, mut a: Vec<String>) -> Res<Value> {
    match cmd {
        "verify" => verify(c, a),
        "batch" => {
            let f = next(&mut a, "file")?;
            end(&a)?;
            batch::run(c, read_json(Path::new(&f))?)
        }
        "apply" => {
            let dry = flag(&mut a, "--dry-run");
            let plan = read_json(Path::new(&next(&mut a, "plan file")?))?;
            end(&a)?;
            c.call("pilot_apply", json!({"plan":plan,"dry":dry}))
        }
        _ => observe(c, Scenario::parse(cmd, a)?),
    }
}
fn verify(c: &mut Client, mut a: Vec<String>) -> Res<Value> {
    let compile = !flag(&mut a, "--no-compile");
    let mode = take(&mut a, "--test")?;
    let filter = take(&mut a, "--filter")?;
    let scenario = if let Some(path) = take(&mut a, "--plan")? {
        a.insert(0, path);
        Some(Scenario::parse("verify", a)?)
    } else {
        end(&a)?;
        None
    };
    if mode.as_deref().is_some_and(|s| s != "play" && s != "edit")
        || (filter.is_some() && mode.is_none())
    {
        return Err(usage("--test edit|play [--filter REGEX]"));
    }
    let Some(scenario) = scenario else {
        return checks(c, compile, mode, filter);
    };
    // A pre-existing Play session belongs to its user. Never start a test
    // runner or request a compile over it, even with --no-compile.
    let status = c.read("play_mode_status", json!({}))?;
    if status["isPlaying"] != false || !status["pending"].is_null() {
        return Err(err("busy", "verify --plan requires stable Edit Mode"));
    }
    let mut result = checks(c, compile, mode, filter).map_err(|mut e| {
        e["stage"] = json!(match e["code"].as_str() {
            Some("compile_failed") => "compile",
            Some("test_failed_or_empty" | "test_changed") => "tests",
            Some("console_errors" | "console_unavailable") => "console",
            _ => "checks",
        });
        e
    })?;
    let report = observe(c, scenario).map_err(|mut e| {
        if e.get("stage").is_none() {
            e["stage"] = json!("runtime");
        }
        e["checks"] = result.take();
        e
    })?;
    result["report"] = report;
    result["coverage"]["runtime"] = result["report"]["coverage"].clone();
    // Check errors logged during Play transitions too. The first gate could
    // only have passed with an empty console.
    let logs = console(c).map_err(|mut e| {
        e["stage"] = json!("console_after_play");
        e["detailsBeforeConsole"] = result.take();
        e
    })?;
    if logs["errors"] != 0 || logs["total"] != 0 {
        result["errorDelta"] = delta(&result["console"], &logs);
        result["console"] = logs;
        return Err(json!({"code":"console_errors","stage":"console_after_play","details":result}));
    }
    Ok(result)
}

fn checks(
    c: &mut Client,
    compile: bool,
    mode: Option<String>,
    filter: Option<String>,
) -> Res<Value> {
    let baseline = console(c)?;
    let mut result = json!({"coverage":{"console":true,"compile":compile,"tests":mode}});
    if !compile && mode.is_none() {
        result["errorDelta"] = delta(&baseline, &baseline);
        let errors = baseline["errors"] != 0 || baseline["total"] != 0;
        result["console"] = baseline;
        return if errors {
            Err(json!({"code":"console_errors","details":result}))
        } else {
            Ok(result)
        };
    }
    let stages = verify_stages(c, compile, mode, filter, &mut result);
    // Keep the primary failure (including compilation / test details) if
    // the second console read cannot be made, e.g. a transport failure.
    let final_logs = console(c);
    if let Ok(logs) = &final_logs {
        result["errorDelta"] = delta(&baseline, logs);
        result["console"] = logs.clone();
    }
    if let Err(mut e) = stages {
        if let Some(logs) = result.get("console") {
            e["console"] = logs.clone();
            e["errorDelta"] = result["errorDelta"].clone();
        } else {
            e["consoleUnavailable"] = json!(true);
        }
        return Err(e);
    }
    let logs = final_logs?;
    if logs["errors"].as_u64().unwrap_or(0) > 0 || logs["total"].as_u64().unwrap_or(0) > 0 {
        return Err(json!({"code":"console_errors","details":result}));
    }
    Ok(result)
}
fn console(c: &mut Client) -> Res<Value> {
    let logs = c.read("console_read_logs", json!({"type":"error","limit":32}))?;
    if !logs["error"].is_null()
        || !logs["logs"].is_array()
        || !logs["errors"].is_u64()
        || !logs["total"].is_u64()
    {
        return Err(json!({"code":"console_unavailable","details":logs}));
    }
    Ok(logs)
}

// Console has no stable event IDs. Compare visible newest-first snapshots
// only when the entire original suffix is intact. Never relax strict failure.
fn delta(before: &Value, after: &Value) -> Value {
    let mut summary = json!({"before":before["errors"],"after":after["errors"],"newErrors":null,"comparison":"unknown"});
    let complete = |v: &Value| {
        v["logs"].as_array().is_some_and(|entries| {
            v["errors"] == entries.len()
                && v["total"] == entries.len()
                && v["hiddenByConsoleFilter"].as_u64().unwrap_or(0) == 0
                && v["truncated"] != true
        })
    };
    if complete(before) && complete(after) {
        let old = before["logs"].as_array().unwrap();
        let new = after["logs"].as_array().unwrap();
        if new.ends_with(old) {
            summary["comparison"] = json!("visible_entries");
            summary["newErrors"] = json!(new.len() - old.len());
        }
    }
    summary
}
fn verify_stages(
    c: &mut Client,
    compile: bool,
    mode: Option<String>,
    filter: Option<String>,
    result: &mut Value,
) -> Res<()> {
    let status = |c: &mut Client| c.read("compile_status", json!({"limit":40}));
    if compile {
        if c.read("play_mode_status", json!({}))?["isPlaying"] == true {
            return Err(err("busy", "Stop Play Mode before requesting compilation"));
        }
        let before = status(c)?;
        let reply = c.call("compile_request", json!({}));
        // A domain reload can close this connection. Never reissue the write.
        if let Err(e) = reply
            && e["code"] != "transport"
        {
            return Err(e);
        }
        let mut delay = 50;
        loop {
            c.wait(delay)?;
            delay = (delay * 2).min(200);
            let s = status(c)?;
            if s["isCompiling"] == false
                && s["isUpdating"] == false
                && !s["completedAt"].is_null()
                && s["completedAt"] != before["completedAt"]
            {
                let ok = s["succeeded"] == true;
                result["compile"] = s;
                if !ok {
                    return Err(json!({"code":"compile_failed","details":result}));
                }
                break;
            }
        }
    }
    if let Some(mode) = mode {
        let mut params = json!({"mode":mode});
        if let Some(f) = filter {
            params["filter"] = json!(f)
        }
        let started = c.call("test_run", params)?;
        if started["started"] != true {
            return Err(err("busy", "Another test is running"));
        }
        let mut poll_ms = 50;
        loop {
            c.wait(poll_ms)?;
            poll_ms = (poll_ms * 2).min(200);
            let t = c.read("test_results", json!({"limit":50,"include_passed":false}))?;
            if t["runId"] != started["runId"] || t["runId"].is_null() {
                return Err(err(
                    "test_changed",
                    "The Editor changed test sessions during verification.",
                ));
            }
            if t["status"] != "running" {
                let passed = t["status"] == "completed"
                    && t["passed"].as_u64().unwrap_or(0) > 0
                    && t["failed"] == 0
                    && t["inconclusive"] == 0;
                result["tests"] = t;
                if !passed {
                    return Err(json!({"code":"test_failed_or_empty","details":result}));
                }
                break;
            }
        }
    }
    Ok(())
}

pub(crate) fn require_evidence(report: &mut Value, strict: bool) {
    if strict
        && report["passed"] == true
        && (report["evidence"]["streamComplete"] != true || report["journal"]["droppedLogs"] != 0)
    {
        report["passed"] = json!(false);
        report["reason"] = json!("Incomplete stream evidence");
    }
}

// Target less than one quarter of the ring per poll. Back off on a quiet
// monitor. Synchronous bursts may still overflow, so loss is always reported.
fn stream_cadence(plan: &Value) -> (u64, u64) {
    let capacity = plan["history"].as_u64().unwrap_or(512).clamp(24, 1024);
    let width = plan["watch"].as_object().map_or(0, |m| m.len() as u64);
    let hz = plan["sampleHz"]
        .as_f64()
        .filter(|v| *v > 0.0)
        .unwrap_or(600.0)
        .clamp(1.0, 1000.0)
        .ceil() as u64;
    let wait = (capacity * 250 / (width * hz).max(1)).clamp(3, 100);
    (capacity, wait)
}

struct Scenario {
    own: bool,
    keep: bool,
    capture: Option<String>,
    plan: Value,
    events: stream::Stream,
}

impl Scenario {
    fn parse(cmd: &str, mut a: Vec<String>) -> Res<Self> {
        let own = cmd != "watch";
        let keep = cmd == "run" && flag(&mut a, "--keep");
        let capture = take(&mut a, "--capture-on-fail")?;
        let events = stream::Stream::parse(&mut a)?;
        let seconds = take(&mut a, "--seconds")?;
        let mut plan = if !own && a.is_empty() {
            json!({})
        } else {
            read_json(Path::new(&next(&mut a, "scenario file")?))?
        };
        end(&a)?;
        if !plan.is_object() {
            return Err(usage("Expected scenario object"));
        }
        if let Some(s) = seconds {
            plan["seconds"] = json!(integer(&s, 1, 86400)?);
        }
        Ok(Self {
            own,
            keep,
            capture,
            plan,
            events,
        })
    }
}

#[derive(serde::Serialize)]
struct EventBlock<'a> {
    session: &'a str,
    events: &'a [Value],
    lost: u64,
}

fn observe(c: &mut Client, scenario: Scenario) -> Res<Value> {
    let Scenario {
        own,
        keep,
        capture,
        plan,
        events: mut sink,
    } = scenario;
    let stream = sink.enabled;
    let status = c.read("play_mode_status", json!({}))?;
    if status["isPlaying"] == own || !status["pending"].is_null() {
        return Err(err(
            "busy",
            if own {
                "run requires Edit Mode. Use watch to observe a running game."
            } else {
                "watch needs a running Play Mode session"
            },
        ));
    }
    if !own && status["isPaused"] == true {
        return Err(err(
            "paused",
            "Resume Play Mode to record real-time samples",
        ));
    }
    // Relative screenshot paths are resolved inside Unity's project.
    let screenshot = capture.as_ref().map(|p| c.root().join(p));
    sink.open(screenshot.as_deref())?;
    let (capacity, initial_wait) = stream_cadence(&plan);
    let start = c.call(
        "pilot_monitor",
        json!({"action":if own{"arm"}else{"start"},"plan":plan}),
    )?;
    let id = start["id"]
        .as_str()
        .ok_or_else(|| err("protocol", "Missing run id"))?;
    let mut requested = false;
    let outcome = (|| {
        if own {
            requested = true;
            c.call("play_mode_play", json!({}))?;
        }
        let mut after = 0_u64;
        let mut lost = 0_u64;
        let mut poll_ms = if stream { initial_wait } else { 50 };
        loop {
            let step = c.read(
                "pilot_monitor",
                json!({"action":"poll","session":id,"after":after,"stream":stream,"limit":capacity}),
            )?;
            if stream {
                let events = step["events"]
                    .as_array()
                    .ok_or_else(|| err("protocol", "Missing stream events"))?;
                let gap = step["lost"]
                    .as_u64()
                    .ok_or_else(|| err("protocol", "Missing stream loss counter"))?;
                let cursor = step["cursor"]
                    .as_u64()
                    .ok_or_else(|| err("protocol", "Missing stream cursor"))?;
                let latest = step["latest"]
                    .as_u64()
                    .ok_or_else(|| err("protocol", "Missing event count"))?;
                let first = after
                    .checked_add(gap)
                    .ok_or_else(|| err("protocol", "Invalid stream gap"))?;
                if first.checked_add(events.len() as u64) != Some(cursor)
                    || latest < cursor
                    || (events.is_empty() && (cursor != latest || gap != 0))
                    || events
                        .iter()
                        .enumerate()
                        .any(|(i, e)| e["seq"].as_u64() != Some(first + i as u64 + 1))
                {
                    return Err(err("protocol", "Inconsistent event sequence"));
                }
                if events.is_empty() {
                    poll_ms = (poll_ms * 2).min(100);
                } else {
                    if events.len() as u64 * 3 >= capacity {
                        poll_ms = (poll_ms / 2).max(3);
                    } else if events.len() as u64 * 8 < capacity {
                        poll_ms = (poll_ms + 3).min(100);
                    }
                    lost += gap;
                    let mut line = serde_json::to_vec(&EventBlock {
                        session: id,
                        events,
                        lost: gap,
                    })
                    .map_err(|e| err("protocol", e.to_string()))?;
                    line.push(b'\n');
                    sink.send(&line)?;
                    after = cursor;
                }
                if cursor < latest {
                    continue;
                }
            }
            if step["running"] == false {
                let mut report =
                    c.call("pilot_monitor", json!({"action":"report","session":id}))?;
                if stream {
                    report["evidence"]["streamLost"] = json!(lost);
                    report["evidence"]["streamComplete"] =
                        json!(lost == 0 && report["journal"]["latest"].as_u64() == Some(after));
                    require_evidence(&mut report, sink.strict);
                    sink.finish(&mut report)?;
                }
                if report["passed"] != true {
                    if let Some(path) = capture {
                        let shot = c
                            .call(
                                "capture_screenshot",
                                json!({"view":"game","save_path":path}),
                            )
                            .unwrap_or_else(|e| json!({"error":e}));
                        report["capture"] = shot;
                    }
                    return Err(json!({"code":"verification_failed","report":report}));
                }
                return Ok(report);
            }
            c.wait(poll_ms)?;
            if !stream {
                poll_ms = (poll_ms * 2).min(200);
            }
        }
    })();
    c.renew(30);
    // Only stop the exact scenario we armed. A timeout can occur after Play
    // already started, and a manual restart can replace the session entirely.
    let cleanup = if requested && !keep {
        match c.read("pilot_monitor", json!({"action":"poll","session":id})) {
            Ok(_) => true,
            Err(e) if outcome.is_ok() => {
                return Err(
                    json!({"code":"cleanup_unconfirmed","details":e,"report":outcome.ok()}),
                );
            }
            Err(_) => false,
        }
    } else {
        false
    };
    if outcome.is_err() {
        let _ = c.call("pilot_monitor", json!({"action":"cancel","session":id}));
    }
    if cleanup && let Err(e) = c.call("play_mode_stop", json!({})) {
        return Err(
            json!({"code":"cleanup_failed","error":e,"verification":outcome.unwrap_or_else(|e|e)}),
        );
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence_tracks_capacity_and_probe_rate() {
        assert_eq!(
            stream_cadence(&json!({"sampleHz":30,"watch":{"x":"x"}})),
            (512, 100)
        );
        let mut plan = json!({"watch":{}});
        for key in 0..32 {
            plan["watch"][key.to_string()] = json!("x");
        }
        assert_eq!(stream_cadence(&plan), (512, 6));
        plan["history"] = json!(24);
        assert_eq!(stream_cadence(&plan), (24, 3));
    }
    #[test]
    fn strict_evidence_preserves_original_failure() {
        let mut report = json!({"passed":true,"journal":{"droppedLogs":0,"overwritten":90},"evidence":{"streamComplete":true}});
        require_evidence(&mut report, true);
        assert_eq!(report["passed"], true);
        report["evidence"]["streamComplete"] = Value::Null;
        require_evidence(&mut report, true);
        assert_eq!(report["passed"], false);
        report["reason"] = json!("Runtime error");
        require_evidence(&mut report, true);
        assert_eq!(report["reason"], "Runtime error");
    }
    #[test]
    fn visible_console_delta_counts_duplicates_and_detects_loss() {
        let old = json!({"errors":1,"total":1,"logs":["same"]});
        let new = json!({"errors":2,"total":2,"logs":["same","same"]});
        assert_eq!(delta(&old, &new)["newErrors"], 1);
        assert_eq!(delta(&new, &old)["comparison"], "unknown");
        assert_eq!(delta(&old, &old)["newErrors"], 0);
        let clipped = json!({"errors":2,"total":2,"logs":["same"],"truncated":true});
        assert!(delta(&old, &clipped)["newErrors"].is_null());
    }
}
