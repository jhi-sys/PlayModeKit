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
    installed_version(&global::CURRENT, v)
}
fn installed_version(product: &global::Product, v: &Value) -> Option<String> {
    let exe = product.cli;
    // 1.2 didn't store a CLI version. Identify the release by the stable
    // executable's recorded digest, never by running a command from a marker.
    product.verified(v, exe).ok()?;
    if let Some(version) = v["cliVersion"].as_str() {
        return Version::parse(version).ok().map(|ver| ver.to_string());
    }
    v["active"].as_object()?.values().find_map(|item| {
        let dir = item.as_str()?;
        let rel = format!("versions/{dir}");
        if v["files"][format!("{rel}/{exe}")] != v["files"][exe] {
            return None;
        }
        let file = product
            .verified(v, &format!("{rel}/{REL}/package.json"))
            .ok()?;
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
    for kind in ["core", "extended"] {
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
    let stable = global::home()?.join("rave.exe");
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
                        .is_some_and(|s| s.eq_ignore_ascii_case("rave.exe"))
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
    let legacy_skill = skill_dir.as_ref().is_some_and(|dir| {
        ["playmodekit", "unitypilot"]
            .iter()
            .any(|name| dir.with_file_name(name).join("SKILL.md").is_file())
    });
    let previous = global::PREVIOUS
        .iter()
        .filter_map(|product| {
            let version = installed_version(product, &product.inventory().ok()?)?;
            Some(json!({"name":product.name,"version":version}))
        })
        .collect::<Vec<_>>();
    let legacy_version = previous.first().and_then(|item| item["version"].as_str());
    Ok(
        json!({"previousInstalls":previous,"legacyCliVersion":legacy_version,"legacySkill":legacy_skill,"cliVersion":cli,"availableVersion":VERSION,"cliPresent":stable.is_file(),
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

fn hints(rows: &mut Candidates) -> Res<()> {
    if let Some(root) = bridge::local_project() {
        include(rows, &root, "cwd");
    }
    let menu = lifecycle::state()?.join("menu.json");
    let settings = lifecycle::load(&menu, json!({}))?;
    if let Some(recent) = settings["recent"].as_array() {
        for path in recent.iter().filter_map(Value::as_str).take(32) {
            include(rows, Path::new(path), "recent");
        }
    }
    let Some(roaming) = env::var_os("APPDATA") else {
        return Ok(());
    };
    let file = PathBuf::from(roaming).join("UnityHub/projects-v1.json");
    if !file.try_exists().map_err(ioerr)? {
        return Ok(());
    }
    let v = read_json(&file)?;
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
    Ok(())
}

// Discovery is a hint for reads. Shared uninstall has stricter rules. Rebuild
// dependencies from manifests on both preview and confirmation, without
// connecting to Editors or treating an unregistered folder as owned.
pub fn removal_blockers(inventory: &Value) -> Res<Vec<Value>> {
    use std::collections::BTreeSet;
    let mut rows = Candidates::new();
    let mut blocked = BTreeSet::new();
    for row in lifecycle::list()?.as_array().unwrap() {
        if row["state"] == "invalid_record" {
            blocked.insert(
                row["file"]
                    .as_str()
                    .unwrap_or("Invalid project record")
                    .to_owned(),
            );
        } else if let Some(p) = row["path"].as_str() {
            if matches!(
                row["state"].as_str(),
                Some("unresolved" | "interrupted" | "resolution_pending")
            ) {
                blocked.insert(p.to_owned());
            }
            include(&mut rows, Path::new(p), "managed");
        }
    }
    hints(&mut rows)?;
    for path in bridge::known_paths() {
        include(&mut rows, &path, "editor");
    }
    let root = global::home()?;
    let owned = inventory["files"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|name| {
            name.starts_with("versions/") && name.ends_with(&format!("/{REL}/package.json"))
        })
        .map(|name| {
            display(
                &root
                    .join(name)
                    .parent()
                    .unwrap()
                    .canonicalize()
                    .unwrap_or_else(|_| root.join(name).parent().unwrap().to_path_buf()),
            )
            .to_lowercase()
        })
        .collect::<BTreeSet<_>>();
    for row in rows.into_values() {
        let path = &row.path;
        let Ok(data) = read_json(&path.join("Packages/manifest.json")) else {
            blocked.insert(display(path));
            continue;
        };
        let Some(deps) = data["dependencies"].as_object() else {
            blocked.insert(display(path));
            continue;
        };
        let Some(uri) = deps.get(PACKAGE) else {
            continue;
        };
        let Some(uri) = uri.as_str() else {
            blocked.insert(display(path));
            continue;
        };
        if let Some(pkg) = install::local_package(path, uri) {
            let pkg = pkg.canonicalize().unwrap_or(pkg);
            if owned.contains(&display(&pkg).to_lowercase()) {
                blocked.insert(display(path));
            }
        }
    }
    Ok(blocked.into_iter().map(Value::String).collect())
}

pub fn package_mismatch(disk: &Value, live: &Value) -> bool {
    ["bridgeVersion", "edition"]
        .iter()
        .any(|&key| match (disk[key].as_str(), live[key].as_str()) {
            (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => {
                if key == "edition" {
                    install::canonical(a) != install::canonical(b)
                } else {
                    a != b
                }
            }
            _ => false,
        })
}

pub fn scan(explicit: Option<&Path>) -> Res<Value> {
    let system = environment()?;
    let mut rows = Candidates::new();
    let mut warnings = Vec::new();
    for reg in lifecycle::list_for(explicit)?.as_array().unwrap() {
        if reg["state"] == "invalid_record" {
            warnings.push(reg.clone());
            continue;
        }
        if let Some(p) = reg["path"].as_str()
            && let Some(row) = include(&mut rows, Path::new(p), "managed")
        {
            row.record = reg.clone();
        }
    }
    if explicit.is_none()
        && let Err(problem) = hints(&mut rows)
    {
        warnings.push(json!({"state":"discovery_warning","error":problem}));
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
        if !warnings.is_empty()
            && let Some(row) = rows.get_mut(&key)
        {
            row.record = warnings[0].clone();
        }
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
        let mismatch = live["online"] == true && package_mismatch(&info, &live);
        let upgrade = local && target == Some(VERSION) && newer(VERSION, version);
        let stale = record["state"] == "stale_record" && info["bridge"] == "missing";
        let issue = match info["source"].as_str() {
            _ if record["state"] == "invalid_record" => "invalid_record",
            _ if record["state"] == "unresolved" => "unresolved",
            Some("embedded" | "upm") => "external",
            _ if info["bridge"] == "broken_path" || info["bridge"] == "manifest_unavailable" => {
                "broken"
            }
            _ if record["state"] == "stale_record" && !stale => "changed",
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
            "movedFrom":if unregistered && explicit.is_some(){lifecycle::moved_from(&path,&info)}else{None},
            "requestedVersion":info["requestedVersion"],"resolvedCommit":info["resolvedCommit"],"upmSource":info["upmSource"],
            "targetVersion":target,"updateAvailable":upgrade,"open":open,"online":live["online"]==true,
            "runningVersion":live["bridgeVersion"],"runningEdition":live["edition"],"pid":live["pid"],
            "mismatch":mismatch,"revision":if stale {record["recoveryRevision"].clone()} else {json!(install::review(&info))},
            "recordedVersion":if stale {&record["version"]} else {&Value::Null},
            "recordedEdition":if stale {&record["edition"]} else {&Value::Null},
            "recordedProduct":record["recordedProduct"],"lastCheckUnixMs":record["lastCheckUnixMs"],
            "previousVersion":prior.as_ref().map(|v|&v["previousVersion"]),
            "previousEdition":prior.as_ref().map(|v|&v["previousEdition"])
        }));
    }
    Ok(json!({"system":system,"projects":projects,"warnings":warnings}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_only_observed_package_fields() {
        let live = json!({"edition":"standard","bridgeVersion":"1.4.0"});
        assert!(!package_mismatch(
            &json!({"source":"upm","requestedVersion":"1.3.0"}),
            &live
        ));
        assert!(!package_mismatch(
            &json!({"source":"local","edition":"standard"}),
            &live
        ));
        assert!(package_mismatch(&json!({"bridgeVersion":"1.3.0"}), &live));
        assert!(package_mismatch(&json!({"edition":"full"}), &live));
    }
    #[test]
    fn legacy_edition_labels_match_without_crossing_editions() {
        for (legacy, current) in [("standard", "core"), ("full", "extended")] {
            let old = json!({"edition":legacy});
            let new = json!({"edition":current});
            assert!(!package_mismatch(&old, &new));
            assert!(!package_mismatch(&new, &old));
        }
        assert!(package_mismatch(
            &json!({"edition":"standard"}),
            &json!({"edition":"extended"})
        ));
    }
    #[test]
    fn compares_releases_without_guessing() {
        assert!(newer("1.10.1", "1.9.9"));
        assert!(newer("1.3.0", "1.3.0-rc.1"));
        assert!(!newer("1.3.0", "1.3.0+local"));
        assert!(!newer("1.3.0", "unknown"));
        assert!(!newer("1.3.0", "2.0.0"));
    }
}
