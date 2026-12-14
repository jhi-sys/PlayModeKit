use super::*;

// Only built-in, synchronous scene reads may share dispatcher slices.
// A mixed plan keeps the original per-call semantics including its completed prefix.
fn can_group(calls: &[Value]) -> bool {
    calls.len() >= 2
        && calls.iter().all(|item| {
            matches!(
                item["tool"].as_str(),
                Some("inspect_read" | "play_mode_status")
            ) && item["args"].get("asset_path").is_none()
        })
}

fn grouped_reads(c: &mut Client, calls: &[Value]) -> Res<Option<Value>> {
    let mut done = Vec::with_capacity(calls.len());
    while done.len() < calls.len() {
        let slice = &calls[done.len()..(done.len() + 32).min(calls.len())];
        let mut data = match c.read_batch(slice) {
            Ok(reply) => reply,
            Err(e) if done.is_empty() && e["code"] == "handler_not_found" => return Ok(None),
            Err(e) => {
                return Err(
                    json!({"code":"batch_failed","failedIndex":done.len(),"error":e,"completed":done}),
                );
            }
        };
        let Some(rows) = data["rows"].as_array_mut() else {
            return Err(err("protocol", "Missing read batch results"));
        };
        let n = rows.len();
        if n > slice.len() {
            return Err(err("protocol", "Invalid read batch length"));
        }
        done.append(rows);
        if !data["failure"].is_null() {
            return Err(
                json!({"code":"batch_failed","failedIndex":done.len(),"error":data["failure"],"completed":done}),
            );
        }
        if n == 0 {
            return Err(err("protocol", "Empty read batch"));
        }
    }
    Ok(Some(Value::Array(done)))
}

pub fn run(c: &mut Client, cmd: &str, mut a: Vec<String>) -> Res<Value> {
    match cmd {
        "verify" => verify(c, a),
        "batch" => {
            let f = next(&mut a, "file")?;
            end(&a)?;
            let plan = read_json(Path::new(&f))?;
            let calls = plan
                .as_array()
                .filter(|v| (1..=500).contains(&v.len()))
                .ok_or_else(|| usage("Expected 1..500 {tool,args} entries"))?;
            for item in calls {
                bridge::name(item["tool"].as_str().unwrap_or(""))?;
                if item.get("args").is_some_and(|a| !a.is_object())
                    || item
                        .as_object()
                        .unwrap()
                        .keys()
                        .any(|k| k != "tool" && k != "args")
                {
                    return Err(usage("Only tool and args are accepted"));
                }
            }
            if can_group(calls)
                && let Some(result) = grouped_reads(c, calls)?
            {
                return Ok(result);
            }
            let mut results = Vec::new();
            for item in calls {
                match c.call(
                    item["tool"].as_str().unwrap(),
                    item.get("args").cloned().unwrap_or(json!({})),
                ) {
                    Ok(r) => results.push(r),
                    Err(e) => {
                        return Err(
                            json!({"code":"batch_failed","failedIndex":results.len(),"error":e,"completed":results}),
                        );
                    }
                }
            }
            Ok(json!(results))
        }
        "apply" => {
            let dry = flag(&mut a, "--dry-run");
            let plan = read_json(Path::new(&next(&mut a, "plan file")?))?;
            end(&a)?;
            c.call("pilot_apply", json!({"plan":plan,"dry":dry}))
        }
        _ => observe(c, cmd, a),
    }
}
fn verify(c: &mut Client, mut a: Vec<String>) -> Res<Value> {
    let compile = !flag(&mut a, "--no-compile");
    let mode = take(&mut a, "--test")?;
    let filter = take(&mut a, "--filter")?;
    end(&a)?;
    if mode.as_deref().is_some_and(|s| s != "play" && s != "edit")
        || (filter.is_some() && mode.is_none())
    {
        return Err(usage("--test edit|play [--filter REGEX]"));
    }
    let baseline = console(c)?;
    let mut result = json!({"coverage":{"console":true,"compile":compile,"tests":mode}});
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
        loop {
            c.wait(200)?;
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
        loop {
            c.wait(200)?;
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

fn observe(c: &mut Client, cmd: &str, mut a: Vec<String>) -> Res<Value> {
    let own = cmd == "run";
    let keep = own && flag(&mut a, "--keep");
    let capture = take(&mut a, "--capture-on-fail")?;
    let strict = flag(&mut a, "--strict-evidence");
    let stream = flag(&mut a, "--stream") || strict;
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
        let mut after = 0;
        let mut lost = 0_u64;
        let mut poll_ms = initial_wait;
        loop {
            let step = c.read(
                "pilot_monitor",
                json!({"action":"poll","session":id,"after":after,"stream":stream,"limit":capacity}),
            )?;
            if stream
                && let Some(events) = step["events"].as_array()
                && !events.is_empty()
            {
                if events.len() as u64 * 3 >= capacity {
                    poll_ms = (poll_ms / 2).max(3);
                } else if events.len() as u64 * 8 < capacity {
                    poll_ms = (poll_ms + 3).min(100);
                }
                lost += step["lost"]
                    .as_u64()
                    .ok_or_else(|| err("protocol", "Missing stream loss counter"))?;
                emit(&json!({"session":id,"events":events,"lost":step["lost"]}))?;
                after = step["cursor"].as_u64().unwrap_or(after);
            } else if stream {
                poll_ms = (poll_ms * 2).min(100);
            }
            if stream && step["cursor"].as_u64() < step["latest"].as_u64() {
                continue;
            }
            if step["running"] == false {
                let mut report =
                    c.call("pilot_monitor", json!({"action":"report","session":id}))?;
                if stream {
                    report["evidence"]["streamLost"] = json!(lost);
                    report["evidence"]["streamComplete"] = json!(lost == 0);
                    require_evidence(&mut report, strict);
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
            c.wait(if stream { poll_ms } else { 200 })?;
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
    fn group_only_independent_builtin_scene_reads() {
        let status = json!({"tool":"play_mode_status"});
        let probe = json!({"tool":"inspect_read","args":{"object_path":"/Player"}});
        assert!(can_group(&[status.clone(), probe.clone()]));
        for other in [
            json!({"tool":"gameobject_create"}),
            json!({"tool":"user_tool"}),
            json!({"tool":"inspect_read","args":{"asset_path":"Assets/Example.prefab"}}),
        ] {
            assert!(!can_group(&[status.clone(), other, probe.clone()]));
        }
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
