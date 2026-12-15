use super::*;
use std::{
    io::{Seek, SeekFrom},
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};
fn tail(p: &Path, n: usize) -> Res<Value> {
    let mut f = fs::File::open(p).map_err(ioerr)?;
    let start = f.metadata().map_err(ioerr)?.len().saturating_sub(1 << 20);
    f.seek(SeekFrom::Start(start)).map_err(ioerr)?;
    let mut buf = Vec::new();
    f.take(1 << 20).read_to_end(&mut buf).map_err(ioerr)?;
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<_> = text.lines().rev().take(n).collect();
    lines.reverse();
    Ok(json!({"lines":lines,"byteLimitHit":start>0}))
}
pub fn run(cmd: &str, mut a: Vec<String>, timeout: u64) -> Res<Value> {
    if cmd == "tail" {
        let n = take(&mut a, "--lines")?.unwrap_or("40".into());
        let p = next(&mut a, "log file")?;
        end(&a)?;
        return tail(Path::new(&p), integer(&n, 1, 5000)? as usize);
    }
    let mut events = stream::Stream::parse(&mut a)?;
    let stream = events.enabled;
    let headless = flag(&mut a, "--headless");
    let exe = PathBuf::from(next(&mut a, "Player executable")?)
        .canonicalize()
        .map_err(ioerr)?;
    let plan = PathBuf::from(next(&mut a, "scenario JSON")?)
        .canonicalize()
        .map_err(ioerr)?;
    end(&a)?;
    if !read_json(&plan)?.is_object() {
        return Err(usage("Scenario must be a JSON object"));
    }
    events.open(None)?;
    let dir = env::temp_dir().join(format!(
        "rave-player-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir(&dir).map_err(ioerr)?;
    let report = dir.join("report.json");
    let log = dir.join("player.log");
    let mut child = Command::new(&exe);
    child
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if headless {
        child.args(["-batchmode", "-nographics"]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if headless {
            child.creation_flags(0x08000000);
        }
    }
    if stream {
        child.arg("-pilotStream");
    }
    let mut child = child
        .arg("-pilotPlan")
        .arg(plan)
        .arg("-pilotReport")
        .arg(&report)
        .arg("-logFile")
        .arg(&log)
        .spawn()
        .map_err(ioerr)?;
    let start = Instant::now();
    let event_path = dir.join("report.json.ndjson");
    let mut offset = 0;
    let mut interval = 15;
    let status = loop {
        if stream
            && event_path.exists()
            && let Err(e) = drain(&event_path, &mut offset, &mut events)
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        if let Some(s) = child.try_wait().map_err(ioerr)? {
            break s;
        }
        if start.elapsed() >= Duration::from_secs(timeout) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(
                json!({"code":"timeout","message":"Player exceeded timeout. Use a Development Build with RAVE enabled.","log":log}),
            );
        }
        sleep(Duration::from_millis(interval));
        interval = (interval * 2).min(60);
    };
    if stream && event_path.exists() {
        let end = event_path.metadata().map_err(ioerr)?.len();
        while offset < end {
            let before = offset;
            drain(&event_path, &mut offset, &mut events)?;
            if before == offset {
                return Err(err("protocol", "Incomplete player event stream"));
            }
        }
    }
    let mut report =
        read_json(&report).unwrap_or_else(|e| json!({"missingReport":e,"tail":tail(&log,15).ok()}));
    if stream && !event_path.exists() && report["evidence"].is_object() {
        report["evidence"]["streamComplete"] = json!(false);
    }
    workflow::require_evidence(&mut report, events.strict);
    events.finish(&mut report)?;
    let pass = status.success() && report["passed"] == true;
    let result = json!({"report":report,"exit":status.code(),"log":log});
    if pass {
        Ok(result)
    } else {
        Err(json!({"code":"player_failed","details":result}))
    }
}

// Consume complete NDJSON records only, including when a UTF-8 character straddles writes.
fn drain(path: &Path, offset: &mut u64, events: &mut stream::Stream) -> Res<()> {
    let mut file = fs::File::open(path).map_err(ioerr)?;
    file.seek(SeekFrom::Start(*offset)).map_err(ioerr)?;
    let mut bytes = vec![];
    file.take(16 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(ioerr)?;
    if let Some(end) = bytes.iter().rposition(|&b| b == b'\n') {
        events.send(&bytes[..=end])?;
        *offset += end as u64 + 1;
    }
    Ok(())
}
