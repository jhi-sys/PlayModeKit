use super::*;

// Live NDJSON is independent of the atomic final --out document. Refuse
// existing destinations so a failed or interrupted run cannot replace evidence.
pub(crate) struct Stream {
    pub enabled: bool,
    pub strict: bool,
    path: Option<PathBuf>,
    file: Option<fs::File>,
}

fn destination(path: &Path) -> Res<PathBuf> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| usage("Expected a file path"))?;
    #[cfg(windows)]
    if name.to_string_lossy().ends_with([' ', '.']) || name.to_string_lossy().contains(':') {
        return Err(usage("Invalid stream destination"));
    }
    Ok(parent.canonicalize().map_err(ioerr)?.join(name))
}

/// Check before reserving --out, since even a usage error would otherwise
/// replace an existing stream with its own JSON error.
pub fn distinct(first: &Path, second: &Path) -> Res<()> {
    let first = destination(first)?;
    let second = destination(second)?;
    if first == second
        || cfg!(windows)
            && first.to_string_lossy().to_lowercase() == second.to_string_lossy().to_lowercase()
    {
        return Err(usage(
            "Use separate files for --stream-out, --out and --capture-on-fail",
        ));
    }
    Ok(())
}

impl Stream {
    pub fn parse(a: &mut Vec<String>) -> Res<Self> {
        let strict = flag(a, "--strict-evidence");
        let stdout = flag(a, "--stream");
        let path = take(a, "--stream-out")?.map(PathBuf::from);
        if let Some(p) = &path {
            if stdout {
                return Err(usage("Choose --stream or --stream-out FILE"));
            }
            destination(p)?;
            if p.try_exists().map_err(ioerr)? {
                return Err(usage("--stream-out requires a new file"));
            }
        }
        Ok(Self {
            enabled: stdout || strict || path.is_some(),
            strict,
            path,
            file: None,
        })
    }

    pub fn open(&mut self, capture: Option<&Path>) -> Res<()> {
        if let (Some(path), Some(shot)) = (&self.path, capture) {
            distinct(path, shot)?;
        }
        if let Some(path) = &self.path {
            self.file = Some(
                fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(path)
                    .map_err(
                        |e| json!({"code":"io","stage":"stream_preflight","message":e.to_string()}),
                    )?,
            );
        }
        Ok(())
    }

    pub fn send(&mut self, bytes: &[u8]) -> Res<()> {
        let result = if let Some(f) = &mut self.file {
            f.write_all(bytes)
        } else {
            io::stdout().lock().write_all(bytes)
        };
        result.map_err(|e|json!({"code":"io","stage":"stream_delivery","message":e.to_string(),"streamFile":self.path}))
    }

    pub fn finish(&self, report: &mut Value) -> Res<()> {
        if let Some(file) = &self.file {
            file.sync_all().map_err(|e|json!({"code":"io","stage":"stream_delivery","message":e.to_string(),"streamFile":self.path}))?;
            report["evidence"]["streamFile"] = json!(self.path);
            // Keep a short failure context without copying the whole live
            // stream back into stdout. Retain the ring if delivery was lossy.
            if report["evidence"]["streamComplete"] == true {
                let failed = report["passed"] != true;
                if let Some(journal) = report["journal"].as_object_mut()
                    && let Some(Value::Array(mut events)) = journal.remove("events")
                    && failed
                {
                    journal.insert(
                        "recentEvents".into(),
                        Value::Array(events.split_off(events.len().saturating_sub(8))),
                    );
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_stream_preserves_prior_evidence_and_rejects_aliases() {
        let path = env::temp_dir().join(format!("rave-stream-{}.json", std::process::id()));
        let args = || vec!["--stream-out".into(), path.display().to_string()];
        assert!(distinct(&path, &path).is_err());
        let mut s = Stream::parse(&mut args()).unwrap();
        assert!(s.open(Some(&path)).is_err());
        s.open(None).unwrap();
        s.send(b"{}\n").unwrap();
        let mut report = json!({"passed":false,"evidence":{"streamComplete":true},"journal":{"events":(0..25).collect::<Vec<_>>()}});
        s.finish(&mut report).unwrap();
        assert_eq!(report["journal"]["recentEvents"][0], 17);
        assert!(report["journal"].get("events").is_none());
        drop(s);
        assert!(Stream::parse(&mut args()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{}\n");
        fs::remove_file(path).unwrap();
    }
}
