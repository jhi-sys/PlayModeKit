use super::*;
use graph::{display, write_atomic};
use walkdir::WalkDir;

const PACKAGE: &str = "dev.unitypilot.bridge";
const REL: &str = "Packages/dev.unitypilot.bridge";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const MARKER: &str = ".unitypilot-install";

fn skill_dir() -> Option<PathBuf> {
    env::var_os("CODEX_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("USERPROFILE")
                .or_else(|| env::var_os("HOME"))
                .map(|h| PathBuf::from(h).join(".codex"))
        })
        .map(|p| p.join("skills").join("unitypilot"))
}
fn local_package(root: &Path, uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file:")?;
    Some(root.join("Packages").join(path))
}
fn edition(pkg: &Path) -> &'static str {
    if pkg.join("Editor/Handlers/CodeExecutor.cs").is_file() {
        "full"
    } else {
        "standard"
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
            Some(_) => "installed",
            None if dir.exists() => "custom",
            None => "missing",
        });
    }
    let Some(root) = project else { return result };
    result["project"] = json!(display(root));
    let Ok(manifest) = read_json(&root.join("Packages/manifest.json")) else {
        result["bridge"] = json!("manifest_unavailable");
        return result;
    };
    let pkg = if root.join(REL).is_dir() {
        root.join(REL)
    } else if let Some(uri) = manifest["dependencies"][PACKAGE].as_str() {
        let Some(path) = local_package(root, uri) else {
            result["bridge"] = json!("managed_by_upm");
            return result;
        };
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

fn distribution(exe: &Path, pkg: &Path, kind: &str) -> Res<PathBuf> {
    let home = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| usage("LOCALAPPDATA must be an absolute path"))?
        .join("Programs")
        .join("UnityPilot")
        .join(format!("{VERSION}-{kind}"));
    let base = exe.parent().unwrap();
    let mut files = std::collections::BTreeMap::new();
    for item in [
        "unitypilot.exe",
        REL,
        "examples",
        "skills/unitypilot",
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
        if same(&dest) {
            return Ok(dest);
        }
        if dest.exists() {
            continue;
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
fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn register(base: &Path) -> Res<Value> {
    let dir = skill_dir()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| usage("Use an absolute Codex home directory"))?;
    if dir.exists() && !dir.join(MARKER).is_file() {
        return Err(err("conflict", "Refusing to replace a custom Codex skill"));
    }
    let exe = base.join("unitypilot.exe");
    let path = exe
        .to_str()
        .ok_or_else(|| usage("Unsupported install path"))?;
    let source = base.join("skills/unitypilot");
    let mut updates = Vec::new();
    for name in [
        "agents/openai.yaml",
        "references/runtime.md",
        "SKILL.md",
        MARKER,
    ] {
        let mut data = if name == MARKER {
            path.to_string()
        } else {
            fs::read_to_string(source.join(name)).map_err(ioerr)?
        };
        if name == "SKILL.md" {
            data = data.replace(
                "'unitypilot.exe'",
                &format!("'{}'", path.replace('\'', "''")),
            );
        }
        let out = dir.join(name);
        if fs::read_to_string(&out).ok().as_ref() != Some(&data) {
            updates.push((out, data));
        }
    }
    for (out, data) in &updates {
        fs::create_dir_all(out.parent().unwrap()).map_err(ioerr)?;
        write_atomic(out, data.as_bytes()).map_err(ioerr)?;
    }
    Ok(json!({"changed":!updates.is_empty(),"cli":exe,"skill":dir}))
}

pub fn run(project: Option<&Path>, mut a: Vec<String>) -> Res<Value> {
    let codex = flag(&mut a, "--codex");
    let replace = flag(&mut a, "--replace");
    let custom = take(&mut a, "--package")?;
    end(&a)?;
    if project.is_none() && (!codex || replace) {
        return Err(usage("Pass --project ROOT before install"));
    }
    if codex && custom.is_some() {
        return Err(usage("Use --codex from a release ZIP without --package"));
    }
    let exe = env::current_exe().map_err(ioerr)?;
    let mut pkg = if let Some(dir) = custom {
        PathBuf::from(dir)
    } else {
        exe.ancestors()
            .skip(1)
            .take(3)
            .map(|p| p.join(REL))
            .find(|p| p.join("package.json").is_file())
            .ok_or_else(|| usage("Specify --package path/to/dev.unitypilot.bridge"))?
    }
    .canonicalize()
    .map_err(ioerr)?;
    let package = read_json(&pkg.join("package.json"))?;
    if package["name"] != PACKAGE || package["version"] != VERSION {
        return Err(usage("Use a matching UnityPilot bridge package"));
    }
    let kind = edition(&pkg);
    let base = if codex {
        let base = distribution(&exe, &pkg, kind)?;
        pkg = base.join(REL);
        Some(base)
    } else {
        None
    };
    let mut result = json!({"package":display(&pkg),"edition":kind,"version":VERSION});
    let Some(root) = project else {
        result["codex"] = register(base.as_ref().unwrap())?;
        result["changed"] = result["codex"]["changed"].clone();
        result["scope"] = json!("codex_only");
        return Ok(result);
    };
    if !root.join("ProjectSettings/ProjectVersion.txt").is_file() {
        return Err(usage(
            "Expected a Unity project root with ProjectSettings/ProjectVersion.txt",
        ));
    }
    let file = root.join("Packages/manifest.json");
    let raw = fs::read(&file).map_err(ioerr)?;
    let mut manifest: Value =
        serde_json::from_slice(raw.strip_prefix(&[239, 187, 191]).unwrap_or(&raw))
            .map_err(|e| err("usage", e.to_string()))?;
    let deps = manifest["dependencies"]
        .as_object_mut()
        .ok_or_else(|| usage("Missing manifest dependencies"))?;
    let uri = format!("file:{}", display(&pkg));
    let changed = deps.get(PACKAGE).is_none_or(|v| v != &uri);
    if root.join(REL).exists()
        || changed
            && deps
                .get(PACKAGE)
                .is_some_and(|v| !replace || !v.as_str().is_some_and(|s| s.starts_with("file:")))
    {
        return Err(err(
            "conflict",
            "Only --replace can switch existing file: dependencies. Manage Git, registry or embedded packages in Unity.",
        ));
    }
    let locked = || root.join("Temp/UnityLockfile").exists();
    if changed && locked() {
        return Err(
            json!({"code":"busy","message":"Close the project first or use Package Manager > Install package from disk. No project or skill changes.","package":display(&pkg.join("package.json"))}),
        );
    }
    if let Some(base) = base {
        result["codex"] = register(&base)?;
    }
    if changed {
        deps.insert(PACKAGE.into(), json!(uri));
        let backups = root.join("Library/UnityPilot/backups");
        fs::create_dir_all(&backups).map_err(ioerr)?;
        let backup = backups.join(format!("manifest-{}-{}.json", stamp(), std::process::id()));
        let mut h = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&backup)
            .map_err(ioerr)?;
        h.write_all(&raw)
            .and_then(|_| h.sync_all())
            .map_err(ioerr)?;
        if locked() || fs::read(&file).map_err(ioerr)? != raw {
            return Err(err(
                "conflict",
                "Project opened or manifest changed. Recheck health before retrying.",
            ));
        }
        let mut content = serde_json::to_vec_pretty(&manifest).unwrap();
        if raw.ends_with(b"\n") {
            content.push(b'\n');
        }
        write_atomic(&file, &content).map_err(ioerr)?;
        result["backup"] = json!(display(&backup));
    }
    result["installed"] = json!(true);
    result["changed"] = json!(changed || result["codex"]["changed"] == true);
    result["manifestChanged"] = json!(changed);
    result["scope"] = json!("project");
    if !changed && locked() {
        result["health"] = bridge::health(Some(root), 3).unwrap_or_else(|e| e);
    } else {
        result["next"] =
            json!("Open this project and check health after Unity resolves the package.");
    }
    Ok(result)
}
