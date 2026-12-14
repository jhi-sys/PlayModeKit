//! Read-only inventory. A discovery hint is never an installation receipt.
use super::*;
use graph::display;
use install::{MARKER, PACKAGE, REL, VERSION};
use semver::Version;
use std::collections::BTreeMap;

fn metadata(pkg: &Path) -> Option<String> {
    let meta = read_json(&pkg.join("package.json")).ok()?;
    let value = meta["version"].as_str()?;
    Version::parse(value).ok()?;
    (meta["name"] == PACKAGE).then(|| value.to_owned())
}

pub fn cli_version(v: &Value) -> Option<String> {
    // 1.2 didn't store a CLI version. Identify the release by the stable
    // executable's recorded digest, never by running a command from a marker.
    global::registered(v, "unitypilot.exe").ok()?;
    if let Some(version) = v["cliVersion"].as_str() {
        return Version::parse(version).ok().map(|ver| ver.to_string());
    }
    v["active"].as_object()?.values().find_map(|item| {
        let dir = item.as_str()?;
        let rel = format!("versions/{dir}");
        if v["files"][format!("{rel}/unitypilot.exe")] != v["files"]["unitypilot.exe"] {
            return None;
        }
        let file = global::registered(v, &format!("{rel}/{REL}/package.json")).ok()?;
        metadata(file.parent()?)
    })
}
pub fn newer(target: &str, installed: &str) -> bool {
    matches!((Version::parse(target), Version::parse(installed)),(Ok(a),Ok(b)) if a.cmp_precedence(&b).is_gt())
}
fn environment() -> Res<Value> {
    let v = global::data()?;
    let cli = cli_version(&v);
    let mut editions = json!({});
    for kind in ["standard", "full"] {
        let Some(dir) = v["active"][kind].as_str() else {
            continue;
        };
        let name = format!("versions/{dir}/{REL}/package.json");
        if let Ok(file) = global::registered(&v, &name)
            && let Some(pkg) = file.parent()
            && install::edition(pkg) == kind
        {
            editions[kind] = json!(metadata(pkg));
        }
    }
    let stable = global::home()?.join("unitypilot.exe");
    let skill_dir = install::skill_dir();
    let mut skill = json!({"state":"missing"});
    if let Some(dir) = skill_dir.as_ref()
        && dir.exists()
    {
        let marker = fs::read_to_string(dir.join(MARKER)).ok();
        let link = marker.as_deref().map(str::trim).map(Path::new);
        let managed = link.is_some_and(|p| p == stable);
        let version = if managed {
            v["skillVersions"][display(dir)]
                .as_str()
                .map(str::to_owned)
                .or_else(|| cli.clone())
        } else {
            link.filter(|p| {
                p.is_absolute()
                    && p.file_name()
                        .is_some_and(|s| s.eq_ignore_ascii_case("unitypilot.exe"))
            })
            .and_then(Path::parent)
            .and_then(|dir| metadata(&dir.join(REL)))
        };
        let state = if marker.is_none() {
            "custom"
        } else if !dir.join("SKILL.md").is_file() || !link.is_some_and(Path::is_file) {
            "broken"
        } else if global::skill_changed(dir)
            || (!managed && global::preflight(true, false).is_err())
        {
            "modified"
        } else if !managed {
            "other_cli"
        } else if version != cli {
            "outdated"
        } else {
            "installed"
        };
        skill = json!({"state":state,"version":version});
    }
    Ok(
        json!({"cliVersion":cli,"availableVersion":VERSION,"cliPresent":stable.is_file(),
        "editions":editions,"skill":skill,"canRegisterSkill":global::preflight(true,false).is_ok()}),
    )
}

#[derive(Default)]
struct Candidate {
    path: PathBuf,
    record: Value,
    live: Value,
    origins: Vec<&'static str>,
}
type Candidates = BTreeMap<String, Candidate>;

fn include<'a>(
    rows: &'a mut Candidates,
    path: &Path,
    origin: &'static str,
) -> Option<&'a mut Candidate> {
    if !path.is_absolute() {
        return None;
    }
    let path = match path.canonicalize() {
        Ok(p) => p,
        Err(_) if origin == "managed" => path.to_owned(),
        _ => return None,
    };
    if origin != "managed"
        && (!path.join("ProjectSettings/ProjectVersion.txt").is_file()
            || !path.join("Assets").is_dir()
            || !path.join("Packages/manifest.json").is_file())
    {
        return None;
    }
    let row = rows
        .entry(display(&path).to_lowercase())
        .or_insert_with(|| Candidate {
            path,
            ..Default::default()
        });
    if !row.origins.contains(&origin) {
        row.origins.push(origin);
    }
    Some(row)
}

fn hub(rows: &mut Candidates) {
    let Some(roaming) = env::var_os("APPDATA") else {
        return;
    };
    let Ok(v) = read_json(&PathBuf::from(roaming).join("UnityHub/projects-v1.json")) else {
        return;
    };
    if let Some(entries) = v["data"].as_object() {
        for (key, val) in entries {
            let path = val["path"].as_str().unwrap_or(key);
            include(rows, Path::new(path), "hub");
        }
    } else if let Some(entries) = v["data"].as_array() {
        for path in entries.iter().filter_map(|v| v["path"].as_str()) {
            include(rows, Path::new(path), "hub");
        }
    }
}

pub fn scan(explicit: Option<&Path>) -> Res<Value> {
    let system = environment()?;
    let mut rows = Candidates::new();
    for reg in lifecycle::list()?.as_array().unwrap() {
        if let Some(p) = reg["path"].as_str()
            && let Some(row) = include(&mut rows, Path::new(p), "managed")
        {
            row.record = reg.clone();
        }
    }
    if explicit.is_none() {
        hub(&mut rows);
        if let Some(root) = bridge::local_project() {
            include(&mut rows, &root, "cwd");
        }
        if let Ok(settings) = lifecycle::load(&lifecycle::state()?.join("menu.json"), json!({}))
            && let Some(recent) = settings["recent"].as_array()
        {
            for path in recent.iter().filter_map(Value::as_str).take(32) {
                include(&mut rows, Path::new(path), "recent");
            }
        }
    }
    for running in bridge::projects_for(explicit).as_array().unwrap() {
        if let Some(p) = running["path"].as_str()
            && let Some(row) = include(&mut rows, Path::new(p), "editor")
            && (row.live["online"] != true || running["online"] == true)
        {
            row.live = running.clone();
        }
    }
    if let Some(root) = explicit {
        let key = display(root).to_lowercase();
        include(&mut rows, root, "selected").ok_or_else(|| usage("Select a Unity project root"))?;
        rows.retain(|k, _| *k == key);
    }
    let mut projects = Vec::new();
    for Candidate {
        path,
        record,
        live,
        origins,
    } in rows.into_values()
    {
        let info = install::inspect(&path);
        let version = info["bridgeVersion"].as_str().unwrap_or_default();
        let kind = info["edition"].as_str().unwrap_or_default();
        let target = system["editions"][kind].as_str();
        let local = info["source"] == "local" && info["bridge"] == "present";
        let open =
            path.join("Temp/UnityLockfile").try_exists().unwrap_or(true) || live["online"] == true;
        let unregistered = local && record["state"] != "registered";
        let mismatch = live["online"] == true
            && ((live["bridgeVersion"].is_string()
                && live["bridgeVersion"] != info["bridgeVersion"])
                || (live["edition"].is_string() && live["edition"] != info["edition"]));
        let upgrade = local && target == Some(VERSION) && newer(VERSION, version);
        let issue = match info["source"].as_str() {
            Some("embedded" | "upm") => "external",
            _ if info["bridge"] == "broken_path" || info["bridge"] == "manifest_unavailable" => {
                "broken"
            }
            _ if mismatch => "reload",
            _ if upgrade => "update",
            _ if local && Version::parse(version).is_err() => "unknown",
            _ if local && newer(version, VERSION) => "newer",
            _ if local && target.is_none() => "edition_unavailable",
            _ if unregistered => "unregistered",
            _ if record["state"].is_string() => record["state"].as_str().unwrap(),
            _ => "missing",
        };
        let prior = if record["state"] == "registered" {
            lifecycle::record(&path).ok()
        } else {
            None
        };
        projects.push(json!({
            "path":display(&path),"origins":origins,"state":issue,"managed":record["state"]=="registered",
            "version":info["bridgeVersion"],"edition":info["edition"],"source":info["source"],
            "targetVersion":target,"updateAvailable":upgrade,"open":open,"online":live["online"]==true,
            "runningVersion":live["bridgeVersion"],"runningEdition":live["edition"],"pid":live["pid"],
            "mismatch":mismatch,"revision":install::review(&info),"lastCheckUnixMs":record["lastCheckUnixMs"],
            "previousVersion":prior.as_ref().map(|v|&v["previousVersion"]),
            "previousEdition":prior.as_ref().map(|v|&v["previousEdition"])
        }));
    }
    Ok(json!({"system":system,"projects":projects}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_releases_without_guessing() {
        assert!(newer("1.10.1", "1.9.9"));
        assert!(newer("1.3.0", "1.3.0-rc.1"));
        assert!(!newer("1.3.0", "1.3.0+local"));
        assert!(!newer("1.3.0", "unknown"));
        assert!(!newer("1.3.0", "2.0.0"));
    }
}
