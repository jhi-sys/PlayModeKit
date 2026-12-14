use super::*;
use graph::display;
use lifecycle::{Project, conflict};
use walkdir::WalkDir;

pub const PACKAGE: &str = "dev.unitypilot.bridge";
pub const REL: &str = "Packages/dev.unitypilot.bridge";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MARKER: &str = ".rave-install";

pub fn skill_dir() -> Option<PathBuf> {
    env::var_os("CODEX_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("USERPROFILE")
                .or_else(|| env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join(".codex"))
        })
        .map(|p| p.join("skills").join("rave"))
}
pub fn local_package(root: &Path, uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file:")?;
    Some(root.join("Packages").join(path))
}
// Older CLIs, manifests and live Editors may still use the v1.6 labels.
// Translate at the boundary without rewriting a receipt or its plan hash.
pub fn canonical(kind: &str) -> &str {
    match kind {
        "standard" => "core",
        "full" => "extended",
        other => other,
    }
}
pub fn edition_value(v: &Value) -> Value {
    match v.as_str() {
        Some(k) => json!(canonical(k)),
        None => v.clone(),
    }
}
pub fn edition(pkg: &Path) -> &'static str {
    if pkg.join("Editor/Handlers/CodeExecutor.cs").is_file() {
        "extended"
    } else {
        "core"
    }
}
pub fn diagnose(project: Option<&Path>) -> Value {
    let mut result = json!({});
    if let Some(dir) = skill_dir() {
        let marker = fs::read_to_string(dir.join(MARKER)).ok();
        result["skill"] = json!(match marker {
            Some(exe) if !Path::new(exe.trim()).is_file() || !dir.join("SKILL.md").is_file() =>
                "broken",
            Some(exe)
                if env::current_exe().is_ok_and(
                    |p| p.canonicalize().ok() != Path::new(exe.trim()).canonicalize().ok()
                ) =>
                "other_cli",
            Some(_) if global::skill_changed(&dir) => "modified",
            Some(_) => "installed",
            None if dir.exists() => "custom",
            None => "missing",
        });
    }
    if let Some(root) = project {
        result
            .as_object_mut()
            .unwrap()
            .extend(inspect(root).as_object().unwrap().clone());
    }
    result
}
// A confirmation is valid only for the reviewed package and manifest.
// Portable distributions can be replaced without a manifest edit.
pub fn review(info: &Value) -> String {
    lifecycle::hash(json!([info["revision"], info["bridgeVersion"], info["edition"]]).to_string())
}
pub fn inspect(root: &Path) -> Value {
    let mut result = json!({});
    result["project"] = json!(display(root));
    let Ok(raw) = fs::read(root.join("Packages/manifest.json")) else {
        result["bridge"] = json!("manifest_unavailable");
        return result;
    };
    result["revision"] = json!(lifecycle::hash(&raw));
    let Ok(manifest) =
        serde_json::from_slice::<Value>(raw.strip_prefix(&[239, 187, 191]).unwrap_or(&raw))
    else {
        result["bridge"] = json!("manifest_unavailable");
        return result;
    };
    let pkg = if root.join(REL).is_dir() {
        result["source"] = json!("embedded");
        root.join(REL)
    } else if let Some(uri) = manifest["dependencies"][PACKAGE].as_str() {
        let Some(path) = local_package(root, uri) else {
            result["source"] = json!("upm");
            result["bridge"] = json!("managed_by_upm");
            // A Git revision is a request, not proof of the installed version.
            // Do not echo arbitrary repository URLs or embedded credentials.
            let git = uri.contains(".git") || uri.starts_with("git+");
            result["upmSource"] = json!(if git { "git" } else { "registry" });
            let pin = if git {
                uri.rsplit_once('#')
                    .map(|(_, tag)| tag.trim_start_matches('v'))
            } else {
                Some(uri)
            };
            result["requestedVersion"] = json!(pin.filter(|v| semver::Version::parse(v).is_ok()));
            if let Ok(lock) = read_json(&root.join("Packages/packages-lock.json")) {
                let entry = &lock["dependencies"][PACKAGE];
                if entry["version"] == uri
                    && entry["source"] == "git"
                    && let Some(commit) = entry["hash"].as_str()
                    && commit.len() == 40
                    && commit.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    result["resolvedCommit"] = json!(commit);
                }
            }
            return result;
        };
        result["source"] = json!("local");
        result["package"] = json!(display(&path));
        path
    } else {
        result["bridge"] = json!("missing");
        return result;
    };
    if let Ok(info) = read_json(&pkg.join("package.json"))
        && info["name"] == PACKAGE
    {
        result["bridge"] = json!("present");
        result["bridgeVersion"] = info["version"].clone();
        result["edition"] = json!(edition(&pkg));
    } else {
        result["bridge"] = json!("broken_path");
    }
    result
}

fn distribution(
    exe: &Path,
    pkg: &Path,
    kind: &str,
    project: Option<&Project>,
    replace: bool,
) -> Res<PathBuf> {
    let home = global::home()?
        .join("versions")
        .join(format!("{VERSION}-{kind}"));
    lifecycle::guard(&home)?;
    let base = exe.parent().unwrap();
    let mut files = std::collections::BTreeMap::new();
    for item in [
        "rave.exe",
        "rave-manager.exe",
        REL,
        "examples",
        "skills/rave",
        "LICENSE",
        "NOTICE.md",
        "THIRD_PARTY.md",
        "README.md",
        "README.en.md",
        "docs",
    ] {
        let src = if item == REL {
            pkg.to_owned()
        } else {
            base.join(item)
        };
        for entry in WalkDir::new(&src).follow_root_links(false) {
            let entry =
                entry.map_err(|e| err("package", format!("Use an extracted release ZIP: {e}")))?;
            if entry.file_type().is_dir() {
                continue;
            }
            if !entry.file_type().is_file() {
                return Err(usage("Unexpected link in distribution"));
            }
            let mut path = PathBuf::from(item);
            if entry.path() != src {
                path.push(entry.path().strip_prefix(&src).unwrap());
            }
            files.insert(path, entry.into_path());
        }
    }
    // Never patch a package another project could have open. Reuse exact copies.
    let same = |dir: &Path| -> bool {
        if !dir.is_dir() {
            return false;
        }
        let mut count = 0;
        for f in WalkDir::new(dir).follow_root_links(false) {
            let Ok(f) = f else { return false };
            if f.file_type().is_dir() {
                continue;
            }
            let Some(src) = files.get(f.path().strip_prefix(dir).unwrap()) else {
                return false;
            };
            if !f.file_type().is_file()
                || !matches!((fs::read(f.path()),fs::read(src)), (Ok(a),Ok(b)) if a==b)
            {
                return false;
            }
            count += 1;
        }
        count == files.len()
    };
    for i in 0..100 {
        let dest = if i == 0 {
            home.clone()
        } else {
            home.with_file_name(format!("{VERSION}-{kind}-{i}"))
        };
        lifecycle::guard(&dest)?;
        if same(&dest) {
            return Ok(dest);
        }
        if dest.exists() {
            continue;
        }
        if let Some(p) = project
            && p.uri.as_deref() != Some(&format!("file:{}", display(&dest.join(REL))))
        {
            if p.uri.is_some() && !replace {
                return Err(conflict("Use --replace to switch this local package"));
            }
            p.closed()?;
        }
        let tmp = dest.with_file_name(format!(".stage-{}-{}", std::process::id(), stamp()));
        fs::create_dir_all(dest.parent().unwrap()).map_err(ioerr)?;
        fs::create_dir(&tmp).map_err(ioerr)?;
        for (rel, src) in &files {
            let out = tmp.join(rel);
            fs::create_dir_all(out.parent().unwrap()).map_err(ioerr)?;
            fs::copy(src, out).map_err(ioerr)?;
        }
        fs::rename(tmp, &dest).map_err(ioerr)?;
        return Ok(dest);
    }
    Err(err(
        "conflict",
        "Too many different local builds for this version",
    ))
}
pub fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

pub fn run(project: Option<&Path>, mut a: Vec<String>) -> Res<Value> {
    let user = flag(&mut a, "--global");
    let codex = flag(&mut a, "--codex");
    let shortcut = flag(&mut a, "--shortcut");
    if shortcut && !user {
        return Err(usage("--shortcut requires --global"));
    }
    let team = flag(&mut a, "--team");
    let update = flag(&mut a, "--update");
    let register = flag(&mut a, "--register");
    let from = take(&mut a, "--from")?;
    let expected = take(&mut a, "--expect")?;
    let replace = flag(&mut a, "--replace");
    let custom = take(&mut a, "--package")?;
    let mut selected = take(&mut a, "--edition")?.map(|s| canonical(&s).to_owned());
    end(&a)?;
    if team && (register || update || from.is_some()) {
        return Err(usage("Use --project ROOT install --team by itself."));
    }
    if (register && update) || (from.is_some() && !register) {
        return Err(usage(
            "Use --project ROOT install --register [--from OLD_ROOT]",
        ));
    }
    if ((update || register || team)
        && (project.is_none()
            || user
            || codex
            || custom.is_some()
            || selected.is_some()
            || replace))
        || (expected.is_some() && (user || codex || project.is_none() || custom.is_some()))
    {
        return Err(usage(
            "Use --project ROOT and one install mode without edition or global options",
        ));
    }
    let replace = replace || update;
    if user && replace || (project.is_none() && !user && (!codex || replace)) {
        return Err(usage(
            "Use --project ROOT before install, or install --global",
        ));
    }
    if custom.is_some() && (user || codex || selected.is_some())
        || selected
            .as_deref()
            .is_some_and(|k| !matches!(k, "core" | "extended"))
    {
        return Err(usage("Choose --package DIR or --edition core|extended"));
    }
    // An exact portable no-op can run against an open Editor without writing
    // any registry data or acquiring a user installation lock.
    if let (Some(root), Some(dir)) = (project, custom.as_ref())
        && let Ok(pkg) = Path::new(dir).canonicalize()
        && let Ok(info) = read_json(&pkg.join("package.json"))
        && info["name"] == PACKAGE
        && info["version"] == VERSION
        && root.join("Temp/UnityLockfile").exists()
        && Project::open(root)?.uri.as_deref() == Some(&format!("file:{}", display(&pkg)))
    {
        return Ok(
            json!({"installed":true,"changed":false,"manifestChanged":false,"scope":"project","package":display(&pkg),"version":VERSION,"edition":edition(&pkg),"health":bridge::health(Some(root),3,false).unwrap_or_else(|e|e)}),
        );
    }
    let _lock = lifecycle::exclusive()?;
    if team && let Some(root) = project {
        let uri = crate::team::url();
        let observed = inspect(root);
        if observed["source"] == "upm" && expected.as_ref().is_some_and(|e| *e != review(&observed))
        {
            return Err(conflict(
                "Project changed. Review the new manifest before team setup.",
            ));
        }
        if observed["source"] == "upm"
            && read_json(&root.join("Packages/manifest.json"))?["dependencies"][PACKAGE] == uri
        {
            return Ok(
                json!({"scope":"team","source":"git","manifestChanged":false,"changed":false,"requestedVersion":VERSION,"edition":"core","package":uri}),
            );
        }
    }
    let project = if user {
        None
    } else {
        project.map(Project::open).transpose()?
    };
    if let Some(p) = project.as_ref() {
        if let Some(expected) = expected {
            let current = inspect(&p.root);
            if current["revision"] != p.revision()
                || expected != p.stale_revision().unwrap_or_else(|| review(&current))
            {
                return Err(conflict(
                    "The manifest or package changed. Refresh the project and review the new version.",
                ));
            }
        }
        if team {
            if p.uri.is_some() {
                return Err(conflict(
                    "Existing package preserved. Review it in Unity before changing source.",
                ));
            }
            let uri = crate::team::url();
            let backup=p.apply(Some(&uri),json!({"version":VERSION,"edition":"core","external":true,"installedAt":stamp().to_string()}))?;
            return Ok(
                json!({"scope":"team","source":"git","manifestChanged":true,"changed":true,"requestedVersion":VERSION,"edition":"core","package":uri,"backup":display(&backup),"next":"Reopen in Unity with Git on PATH. Verify the resolved package and check health."}),
            );
        }
        if register {
            return lifecycle::register(p, from.as_deref());
        }
        if update {
            p.closed()?;
            let pkg = p
                .uri
                .as_deref()
                .and_then(|s| local_package(&p.root, s))
                .ok_or_else(|| conflict("No local bridge to update"))?;
            let info = read_json(&pkg.join("package.json"))?;
            let old = info["version"].as_str().unwrap_or_default();
            if info["name"] != PACKAGE || !discovery::newer(VERSION, old) {
                return Err(conflict(
                    "Only a recognized, older local bridge can be updated.",
                ));
            }
            selected = Some(edition(&pkg).into());
        }
    }
    let exe = env::current_exe().map_err(ioerr)?;
    let managed = exe.parent() == Some(global::home()?.as_path());
    let requested = selected.as_deref().unwrap_or("core");
    let mut pkg = if let Some(dir) = custom {
        PathBuf::from(dir)
    } else if managed || selected.is_some() {
        global::package(requested)?
    } else {
        exe.ancestors()
            .skip(1)
            .take(3)
            .map(|p| p.join(REL))
            .find(|p| p.join("package.json").is_file())
            .ok_or_else(|| usage("Use a release ZIP or specify --package DIR"))?
    }
    .canonicalize()
    .map_err(ioerr)?;
    let package = read_json(&pkg.join("package.json"))?;
    if package["name"] != PACKAGE || package["version"] != VERSION {
        return Err(usage("Use a matching RAVE bridge package"));
    }
    let kind = edition(&pkg);
    if selected.as_deref().is_some_and(|required| kind != required) {
        return Err(conflict(
            "Package edition mismatch. Repair the user install.",
        ));
    }
    let deploy = user || codex;
    if let Some(p) = &project {
        if replace
            && let Some(uri) = p.uri.as_deref()
            && p.record["uri"] != uri
        {
            let old = local_package(&p.root, uri)
                .ok_or_else(|| conflict("Review the previous package in Unity"))?;
            if read_json(&old.join("package.json"))
                .ok()
                .is_none_or(|v| v["name"] != PACKAGE)
            {
                return Err(conflict(
                    "Cannot identify the previous local package. Review it in Unity.",
                ));
            }
        }
        if p.uri.is_none() {
            p.closed()?;
        }
        if p.uri.is_some()
            && !replace
            && !deploy
            && p.uri.as_deref() != Some(&format!("file:{}", display(&pkg)))
        {
            return Err(conflict(
                "Explicit --replace required to change a local package",
            ));
        }
    }
    if deploy {
        global::preflight(codex, shortcut)?;
        if managed || selected.is_some() {
            pkg = global::package(kind)?;
        } else {
            let base = distribution(&exe, &pkg, kind, project.as_ref(), replace)?;
            pkg = base.join(REL);
        }
    }
    let mut result = json!({"package":display(&pkg),"edition":kind,"version":VERSION});
    let uri = format!("file:{}", display(&pkg));
    if let Some(p) = &project
        && p.uri.as_ref() != Some(&uri)
    {
        if p.uri.is_some() && !replace {
            return Err(conflict("Use --replace to switch this local package"));
        }
        p.closed()?;
    }
    let mut global_changed = false;
    if deploy {
        let base = pkg.parent().unwrap().parent().unwrap();
        let data = global::activate(base, kind, codex, shortcut)?;
        global_changed = data["changed"] == true;
        result["global"] = data.clone();
        if codex {
            result["codex"] = data;
        }
    }
    let Some(p) = project else {
        result["changed"] = json!(global_changed);
        result["scope"] = json!(if user { "global" } else { "codex_only" });
        return Ok(result);
    };
    let changed = p.uri.as_ref() != Some(&uri);
    if !changed && replace && !deploy && p.record["uri"] != uri {
        return lifecycle::register(&p, None);
    }
    if changed {
        let mut record = json!({"version":VERSION,"edition":kind,"previous":p.uri,"installedAt":stamp().to_string()});
        if let Some(old) = p.uri.as_deref().and_then(|u| local_package(&p.root, u))
            && let Ok(meta) = read_json(&old.join("package.json"))
            && meta["name"] == PACKAGE
        {
            record["previousEdition"] = json!(edition(&old));
            record["previousVersion"] = meta["version"].clone();
        }
        let backup = p.apply(Some(&uri), record)?;
        result["backup"] = json!(display(&backup));
    }
    result["installed"] = json!(true);
    result["changed"] = json!(changed || global_changed);
    result["manifestChanged"] = json!(changed);
    result["scope"] = json!("project");
    if !changed && p.root.join("Temp/UnityLockfile").exists() {
        result["health"] = bridge::health(Some(&p.root), 3, false).unwrap_or_else(|e| e);
    } else {
        result["next"] =
            json!("Open this project and run health --check after Unity resolves packages.");
    }
    Ok(result)
}
