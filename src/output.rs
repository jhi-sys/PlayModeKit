use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) struct Output {
    pub path: PathBuf,
    staging: PathBuf,
    file: Option<fs::File>,
    committed: bool,
}

impl Output {
    // Reserve the delivery path before contacting Unity. Never truncate the
    // destination just to test writability or if the process is interrupted.
    pub fn reserve(path: PathBuf) -> io::Result<Self> {
        match fs::symlink_metadata(&path) {
            Ok(m) if !m.is_file() || m.permissions().readonly() => {
                return Err(io::Error::other("Expected a writable regular --out file"));
            }
            Ok(_) => {
                fs::OpenOptions::new().write(true).open(&path)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        if path.file_name().is_none() || path.to_string_lossy().ends_with(['/', '\\']) {
            return Err(io::Error::other("Invalid --out filename"));
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let staging = path.with_file_name(format!(".rave-{}-{stamp}.tmp", std::process::id()));
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)?;
        Ok(Self {
            path,
            staging,
            file: Some(file),
            committed: false,
        })
    }

    pub fn commit(&mut self, data: &[u8]) -> io::Result<()> {
        let mut file = self
            .file
            .take()
            .ok_or_else(|| io::Error::other("Result already written"))?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&self.staging, &self.path)?;
        self.committed = true;
        Ok(())
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.committed {
            let _ = fs::remove_file(&self.staging);
        }
    }
}

fn short(value: &Value) -> Value {
    match value {
        Value::String(s) if s.len() > 200 => {
            json!(format!("{}…", s.chars().take(120).collect::<String>()))
        }
        Value::Array(_) | Value::Object(_) => json!("[see file]"),
        _ => value.clone(),
    }
}

pub fn summary(result: &Value) -> Value {
    let body = result.get("result").unwrap_or(&result["error"]);
    let r = body
        .get("report")
        .or_else(|| body.pointer("/details/report"))
        .or_else(|| body.get("details"))
        .unwrap_or(body);
    let mut out = json!({});
    for key in [
        "reason",
        "failedStep",
        "passed",
        "id",
        "applied",
        "saved",
        "planned",
        "deferredCount",
        "total",
        "examined",
        "property",
        "belowMaxDepth",
        "failedIndex",
        "failedPath",
        "message",
        "snapshotId",
        "canDiff",
        "sinceExpired",
        "samples",
        "latest",
        "cursor",
        "lost",
    ] {
        if let Some(item) = r.get(key).filter(|v| !v.is_null()) {
            out[key] = short(item);
        }
    }
    for key in ["coverage", "evidence", "next", "errorDelta"] {
        if let Some(item) = r.get(key).filter(|v| !v.is_null()) {
            out[key] = item.clone();
        }
    }
    if let Some(stage) = body.get("stage") {
        out["stage"] = short(stage);
    }
    if let Some(rows) = r
        .as_array()
        .or_else(|| r["completed"].as_array())
        .or_else(|| r["rows"].as_array())
    {
        out["completedCount"] = json!(rows.len());
    }
    if let Some(code) = r.pointer("/error/code") {
        out["failureCode"] = short(code);
    }
    let checks = body
        .get("details")
        .or_else(|| body.get("checks"))
        .unwrap_or(body);
    if let Some(errors) = checks.pointer("/console/errors") {
        out["consoleErrors"] = errors.clone();
    }
    if let Some(first) = checks
        .pointer("/compile/errors/0")
        .or_else(|| checks.pointer("/console/logs/0"))
    {
        for key in ["file", "line", "message"] {
            if let Some(item) = first.get(key) {
                out[key] = short(item);
            }
        }
    }
    let rule = if !r["failedGuard"].is_null() {
        &r["failedGuard"]
    } else {
        &r["nextStep"]
    };
    if let Some(name) = rule["expect"].as_str() {
        out["probe"] = short(&rule["expect"]);
        out["actual"] = short(&r["values"][name]);
        out["expected"] = short(&rule["value"]);
        out["op"] = json!(rule["op"].as_str().unwrap_or("=="));
    } else if rule["event"].is_string() {
        out["event"] = short(&rule["event"]);
    }
    if let Some(s) = r
        .get("tests")
        .or_else(|| checks.get("tests"))
        .filter(|v| v.is_object())
    {
        out["tests"] = json!({"passed":s["passed"],"failed":s["failed"],"total":s["total"]});
    }
    out
}

pub fn preview(result: &Value, line: &str, file: &Path, budget: usize) -> Value {
    let mut v = json!({"ok":result["ok"],"code":result["error"]["code"],"bytes":line.len(),"file":file,"truncated":true,"preview":null});
    let details = summary(result);
    // Put the failure and session first even under a tight output budget.
    for key in [
        "stage",
        "reason",
        "snapshotId",
        "canDiff",
        "next",
        "sinceExpired",
        "failedIndex",
        "completedCount",
        "failureCode",
        "failedPath",
        "failedStep",
        "id",
        "passed",
        "probe",
        "actual",
        "expected",
        "op",
        "event",
        "applied",
        "saved",
        "planned",
        "deferredCount",
        "consoleErrors",
        "errorDelta",
        "file",
        "line",
        "samples",
        "latest",
        "cursor",
        "lost",
        "evidence",
        "coverage",
        "tests",
        "total",
        "message",
    ] {
        if let Some(item) = details.get(key) {
            v["summary"][key] = item.clone();
            if v.to_string().len() > budget {
                v["summary"].as_object_mut().unwrap().remove(key);
            }
        }
    }
    // The preview embeds JSON inside a JSON string. Only a quote and a
    // backslash need a second byte of escaping in a compact JSON document.
    let mut left = budget.saturating_sub(v.to_string().len()).min(1024);
    let mut n = 0;
    for ch in line.chars() {
        let cost = ch.len_utf8() + usize::from(matches!(ch, '"' | '\\'));
        if cost > left {
            break;
        }
        n += ch.len_utf8();
        left -= cost;
    }
    if n > 0 {
        v["preview"] = json!(&line[..n]);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stage_before_delivery() {
        let path = env::temp_dir().join(format!("pmk-test-out-{}", std::process::id()));
        assert!(Output::reserve(path.join("missing/answer")).is_err());
        let mut out = Output::reserve(path.clone()).unwrap();
        assert!(!path.exists());
        out.commit(b"one").unwrap();
        let temp = {
            let reserved = Output::reserve(path.clone()).unwrap();
            reserved.staging.clone()
        };
        assert!(!temp.exists());
        assert_eq!(fs::read(&path).unwrap(), b"one");
        Output::reserve(path.clone())
            .unwrap()
            .commit(b"two")
            .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn keeps_cursor_and_partial_progress() {
        let r = json!({"ok":true,"result":{"canDiff":false,"snapshotId":"abc","total":400,"next":{"offset":200,"limit":200},"scenes":["한글\\`".repeat(400)]}});
        let p = preview(&r, &r.to_string(), Path::new("r.json"), 512);
        assert!(p.to_string().len() <= 512);
        assert_eq!(p["summary"]["snapshotId"], "abc");
        assert_eq!(p["summary"]["canDiff"], false);
        assert_eq!(p["summary"]["next"]["offset"], 200);
        let f = json!({"ok":false,"error":{"code":"batch_failed","failedIndex":20,"completed":vec!["big";20],"error":{"code":"invalid_params"}}});
        let summary = summary(&f);
        assert_eq!(summary["completedCount"], 20);
        assert_eq!(summary["failureCode"], "invalid_params");
    }

    #[test]
    fn failed_step_survives_budget() {
        let r = json!({"ok":false,"error":{"code":"verification_failed","report":{"failedStep":2,"reason":"deadline","journal":{"events":"한".repeat(4000)},"values":{"x":3},"nextStep":{"expect":"x","value":4}}}});
        let p = preview(&r, &r.to_string(), Path::new("r.json"), 512);
        assert!(p.to_string().len() <= 512);
        assert_eq!(p["summary"]["reason"], "deadline");
        assert_eq!(p["summary"]["actual"], 3);
        assert_eq!(p["summary"]["expected"], 4);
    }
}
