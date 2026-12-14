//! Project mutations and receipts. The registry is separate from running Editors.
use super::*;
use graph::{display, write_atomic};
use install::{PACKAGE, REL};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use walkdir::WalkDir;

pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes.as_ref()))
}
pub fn unity_key(root: &Path) -> String {
    hash(display(&root.join("Assets")))[..16].to_owned()
}
pub fn conflict(s: &str) -> Value {
    err("conflict", s)
}
pub fn local() -> Res<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| usage("LOCALAPPDATA must be an absolute path"))
}
pub fn state() -> Res<PathBuf> {
    Ok(local()?.join("UnityPilot").join("managed"))
}
pub fn guard(path: &Path) -> Res<()> {
    for p in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        match fs::symlink_metadata(p) {
            Ok(m) => {
                #[cfg(windows)]
                let link = std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 != 0;
                #[cfg(not(windows))]
                let link = m.is_symlink();
                if link {
                    return Err(conflict(&format!(
                        "Linked path requires manual review: {}",
                        display(p)
                    )));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(ioerr(e)),
        }
    }
    Ok(())
}
pub fn load(file: &Path, empty: Value) -> Res<Value> {
    guard(file)?;
    if !file.try_exists().map_err(ioerr)? {
        return Ok(empty);
    }
    let data = read_json(file)?;
    if !data.is_object() {
        return Err(conflict("Invalid installation record"));
    }
    Ok(data)
}
pub fn save(file: &Path, v: &Value) -> Res<()> {
    guard(file)?;
    fs::create_dir_all(file.parent().unwrap()).map_err(ioerr)?;
    write_atomic(file, &serde_json::to_vec_pretty(v).unwrap()).map_err(ioerr)
}
pub fn exclusive() -> Res<fs::File> {
    let file = state()?.join("operation.lock");
    guard(&file)?;
    fs::create_dir_all(file.parent().unwrap()).map_err(ioerr)?;
    let h = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(file)
        .map_err(ioerr)?;
    h.try_lock()
        .map_err(|_| err("busy", "Another RAVE setup is active"))?;
    Ok(h)
}
fn key(root: &Path) -> String {
    hash(display(root).to_lowercase())
}
pub fn record(root: &Path) -> Res<Value> {
    let rec = read_json(&receipt(root)?)?;
    if rec["path"] != display(root)
        || read_json(&manifest(root))?["dependencies"][PACKAGE] != rec["uri"]
    {
        return Err(conflict("Project registration changed"));
    }
    Ok(rec)
}
// Only store identities observed over the authenticated local connection.
pub fn verified(root: &Path, info: &Value) -> Res<()> {
    let path = receipt(root)?;
    if !path.is_file() {
        return Ok(());
    }
    let _lock = exclusive()?;
    let mut rec = record(root)?;
    if rec["external"] == true {
        return Ok(());
    }
    if rec["uri"].is_null()
        || rec["version"] != info["bridgeVersion"]
        || install::edition_value(&rec["edition"]) != info["edition"]
    {
        return Err(conflict("Live bridge differs from registration"));
    }
    rec["unityKey"] = info["projectKey"].clone();
    rec["lastCheckUnixMs"] = json!(install::stamp() / 1_000_000);
    save(&path, &rec)
}
fn receipt(root: &Path) -> Res<PathBuf> {
    Ok(state()?
        .join("projects")
        .join(format!("{}.json", key(root))))
}
fn backups(root: &Path) -> Res<PathBuf> {
    Ok(state()?.join("backups").join(key(root)))
}
fn manifest(root: &Path) -> PathBuf {
    root.join("Packages/manifest.json")
}
fn parse(raw: &[u8]) -> Res<Value> {
    let data: Value = serde_json::from_slice(raw.strip_prefix(&[239, 187, 191]).unwrap_or(raw))
        .map_err(|e| usage(&e.to_string()))?;
    if !data["dependencies"].is_object() {
        return Err(usage("Missing manifest dependencies"));
    }
    Ok(data)
}

// Edit the original token span only. Avoid reformatting the rest of the
// manifest, including later user additions and escaped paths.
fn patch(raw: &[u8], value: Option<&str>) -> Res<Vec<u8>> {
    let bytes = raw.strip_prefix(&[239, 187, 191]).unwrap_or(raw);
    fn object(s: &[u8]) -> Res<HashMap<String, &RawValue>> {
        serde_json::from_slice(s).map_err(|_| usage("Invalid dependency map"))
    }
    let top = object(bytes)?;
    let deps = top
        .get("dependencies")
        .ok_or_else(|| usage("Missing dependencies"))?
        .get();
    let map = object(deps.as_bytes())?;
    let start = deps.as_ptr() as usize - raw.as_ptr() as usize;
    let mut result = raw.to_vec();
    let encode = |v: &str| serde_json::to_string(v).unwrap();
    let mut expected = parse(raw)?;
    if let Some(uri) = value {
        expected["dependencies"][PACKAGE] = json!(uri)
    } else {
        expected["dependencies"]
            .as_object_mut()
            .unwrap()
            .remove(PACKAGE);
    }
    if let Some(item) = map.get(PACKAGE) {
        let i = item.get().as_ptr() as usize - raw.as_ptr() as usize;
        let end = i + item.get().len();
        if let Some(uri) = value {
            result.splice(i..end, encode(uri).bytes());
        } else {
            let previous = map
                .values()
                .map(|v| v.get().as_ptr() as usize - raw.as_ptr() as usize + v.get().len())
                .filter(|n| *n <= i)
                .max();
            let after = if previous.is_none() && map.len() > 1 {
                end + raw[end..start + deps.len()]
                    .iter()
                    .position(|&b| b == b',')
                    .ok_or_else(|| conflict("Bad separator"))?
                    + 1
            } else {
                end
            };
            result.drain(previous.unwrap_or(start + 1)..after);
        }
    } else if let Some(uri) = value {
        let body = &deps[1..deps.len() - 1];
        let space = &body[..body.len() - body.trim_start().len()];
        let comma = if map.is_empty() { "" } else { "," };
        let line = format!("{space}\"{PACKAGE}\": {}{comma}", encode(uri));
        result.splice(start + 1..start + 1, line.bytes());
    }
    if parse(&result)? != expected {
        return Err(conflict("Manifest has ambiguous dependencies"));
    }
    Ok(result)
}

pub struct Project {
    pub root: PathBuf,
    raw: Vec<u8>,
    pub uri: Option<String>,
    pub record: Value,
}
impl Project {
    pub fn revision(&self) -> String {
        hash(&self.raw)
    }
    pub fn open(root: &Path) -> Res<Self> {
        if !root.join("ProjectSettings/ProjectVersion.txt").is_file()
            || !root.join("Assets").is_dir()
        {
            return Err(usage(
                "Select the Unity project folder containing Assets, Packages and ProjectSettings",
            ));
        }
        let file = manifest(root);
        guard(&file)?;
        if root.join(REL).try_exists().map_err(ioerr)? {
            return Err(conflict(
                "Embedded package: manage this installation in Unity",
            ));
        }
        let raw = fs::read(file).map_err(ioerr)?;
        let data = parse(&raw)?;
        let uri = match data["dependencies"].get(PACKAGE) {
            None => None,
            Some(v) => Some(
                v.as_str()
                    .filter(|s| s.starts_with("file:"))
                    .ok_or_else(|| conflict("Manage Git and registry dependencies in Unity"))?
                    .to_owned(),
            ),
        };
        let file = receipt(root)?;
        let mut record = load(&file, json!({}))?;
        if file.try_exists().map_err(ioerr)?
            && (record["path"] != display(root)
                || (record.get("uri").is_none() && record.get("pending").is_none()))
        {
            return Err(conflict(
                "Invalid receipt. Review the saved project record before changing this project.",
            ));
        }
        if let Some(tx) = record.get("pending") {
            let current = hash(&raw);
            if tx["after"] == current {
                record = tx["committed"].clone()
            } else if tx["before"] == current {
                record.as_object_mut().unwrap().remove("pending");
            } else {
                return Err(conflict(
                    "Interrupted setup and manifest changed. Review the project backup.",
                ));
            }
        }
        Ok(Self {
            root: root.to_owned(),
            raw,
            uri,
            record,
        })
    }
    // Only a confirmed, previously local dependency can be recovered here.
    // Project::open already checks the manifest, embedded packages and identity.
    pub fn stale_revision(&self) -> Option<String> {
        let r = &self.record;
        if self.uri.is_some()
            || r["path"] != display(&self.root)
            || !r["external"].is_null() && r["external"] != false
            || !matches!(
                r["edition"].as_str().map(install::canonical),
                Some("core" | "extended")
            )
            || r["uri"].as_str()?.strip_prefix("file:")?.trim().is_empty()
            || semver::Version::parse(r["version"].as_str()?).is_err()
            || r.get("pending").is_some()
            || read_json(&receipt(&self.root).ok()?).ok()? != *r
        {
            return None;
        }
        // Bind both the missing dependency and the prior record to the review.
        Some(hash(json!(["recover", self.revision(), r]).to_string()))
    }
    pub fn closed(&self) -> Res<()> {
        if self
            .root
            .join("Temp/UnityLockfile")
            .try_exists()
            .map_err(ioerr)?
            || bridge::projects_for(Some(&self.root))
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["online"] == true)
        {
            return Err(err("busy", "Save and close this project, then retry."));
        }
        Ok(())
    }
    pub fn apply(&self, next: Option<&str>, mut record: Value) -> Res<PathBuf> {
        self.closed()?;
        let root = &self.root;
        let file = manifest(root);
        let target = patch(&self.raw, next)?;
        let folder = backups(root)?;
        let backup = folder.join(format!("{}.json", hash(&self.raw)));
        guard(&backup)?;
        fs::create_dir_all(&folder).map_err(ioerr)?;
        if !backup.exists() {
            write_atomic(&backup, &self.raw).map_err(ioerr)?;
        }
        if fs::read(&backup).map_err(ioerr)? != self.raw {
            return Err(conflict("The recovery copy is damaged"));
        }
        record["path"] = json!(display(root));
        record["uri"] = json!(next);
        record["before"] = json!(hash(&self.raw));
        record["after"] = json!(hash(&target));
        if record["external"] != true
            && self.record["unityKey"] == unity_key(root)
            && self.record["path"] == display(root)
        {
            record["unityKey"] = self.record["unityKey"].clone();
        }
        let mut tx = self.record.clone();
        tx["path"] = record["path"].clone();
        tx["pending"] = json!({"before":hash(&self.raw),"after":hash(&target),"committed":record});
        let receipt = receipt(root)?;
        save(&receipt, &tx)?;
        self.closed()?;
        guard(&file)?;
        if fs::read(&file).map_err(ioerr)? != self.raw {
            return Err(conflict("The manifest changed. Review before retrying."));
        }
        write_atomic(&file, &target).map_err(ioerr)?;
        if fs::read(&file).map_err(ioerr)? != target {
            return Err(conflict("Could not verify the manifest after replacement"));
        }
        if let Err(error) = save(&receipt, &record) {
            // Undo only our own write. The durable pending record also covers a
            // crash or an editor reopening before the final receipt is saved.
            if self.closed().is_ok()
                && guard(&file).is_ok()
                && fs::read(&file).is_ok_and(|current| current == target)
                && write_atomic(&file, &self.raw).is_ok()
            {
                tx.as_object_mut().unwrap().remove("pending");
                tx["uri"] = json!(self.uri);
                let _ = save(&receipt, &tx);
                return Err(error);
            }
            return Err(conflict(&format!(
                "Cannot finalize the change. Review manifest and backup at {}",
                display(&backup)
            )));
        }
        Ok(backup)
    }
}
// Matching a missing path is only a proposal. A copy and a move can
// have identical manifests. Only the explicit --from operation retires a record.
fn matches_move(old: &Value, p: &Project, info: &Value) -> bool {
    old.get("pending").is_none()
        && old["uri"] == json!(p.uri)
        && old["after"] == p.revision()
        && old["version"] == info["bridgeVersion"]
        && install::edition_value(&old["edition"]) == info["edition"]
        && old["external"] != true
}
pub fn moved_from(root: &Path, info: &Value) -> Option<String> {
    let p = Project::open(root).ok()?;
    if !p.record["path"].is_null() {
        return None;
    }
    let mut previous = None;
    let dir = state().ok()?.join("projects");
    guard(&dir).ok()?;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") || guard(&path).is_err() {
            continue;
        }
        let Ok(rec) = read_json(&path) else { continue };
        let Some(old) = rec["path"].as_str().map(Path::new) else {
            continue;
        };
        if old.is_absolute()
            && receipt(old).ok()? == path
            && matches_move(&rec, &p, info)
            && old.try_exists().ok() == Some(false)
        {
            if previous.is_some() {
                return None;
            }
            previous = Some(display(old));
        }
    }
    previous
}

pub fn register(p: &Project, from: Option<&str>) -> Res<Value> {
    p.closed()?;
    let info = install::inspect(&p.root);
    if info["source"] != "local"
        || info["bridge"] != "present"
        || info["bridgeVersion"]
            .as_str()
            .is_none_or(|v| semver::Version::parse(v).is_err())
        || info["revision"] != p.revision()
        || p.uri.is_none()
    {
        return Err(conflict(
            "Registration requires a known local bridge with an unchanged manifest.",
        ));
    }
    let current = receipt(&p.root)?;
    let mut rec = json!({"path":display(&p.root),"uri":p.uri,"after":p.revision(),
        "version":info["bridgeVersion"],"edition":info["edition"],"installedAt":install::stamp().to_string()});
    let mut archive = None;
    if let Some(previous) = from {
        let old = Path::new(previous);
        if !old.is_absolute()
            || old.try_exists().map_err(ioerr)?
            || display(old).eq_ignore_ascii_case(&display(&p.root))
        {
            return Err(conflict(
                "The original folder must be absent before transferring its record.",
            ));
        }
        let old_file = receipt(old)?;
        let saved = load(&old_file, json!({}))?;
        if saved["path"] != display(old)
            || !matches_move(&saved, p, &info)
            || (!p.record.is_null()
                && p.record["path"].is_string()
                && p.record["movedFrom"] != display(old))
        {
            return Err(conflict(
                "Previous path, package or manifest does not match the reviewed project.",
            ));
        }
        for key in [
            "previous",
            "previousVersion",
            "previousEdition",
            "before",
            "installedAt",
        ] {
            if let Some(value) = saved.get(key) {
                rec[key] = value.clone();
            }
        }
        rec["movedFrom"] = json!(display(old));
        let retired =
            state()?
                .join("moved")
                .join(format!("{}-{}.json", key(old), install::stamp()));
        guard(&retired)?;
        fs::create_dir_all(retired.parent().unwrap()).map_err(ioerr)?;
        archive = Some((old_file, retired));
    } else if p.record["uri"] == rec["uri"]
        && p.record["version"] == rec["version"]
        && install::edition_value(&p.record["edition"]) == rec["edition"]
    {
        return Ok(
            json!({"registered":true,"installed":true,"changed":false,"manifestChanged":false,"edition":rec["edition"],"version":rec["version"]}),
        );
    }
    p.closed()?;
    if fs::read(manifest(&p.root)).map_err(ioerr)? != p.raw
        || install::review(&info) != install::review(&install::inspect(&p.root))
    {
        return Err(conflict("Project changed during registration."));
    }
    save(&current, &rec)?;
    if let Some((old_file, retired)) = archive {
        fs::rename(old_file, retired).map_err(ioerr)?;
    }
    Ok(
        json!({"registered":true,"installed":true,"changed":true,"manifestChanged":false,
       "scope":"project","edition":rec["edition"],"version":rec["version"],"movedFrom":rec["movedFrom"]}),
    )
}

fn describe(path: &Path) -> Res<Option<Value>> {
    guard(path)?;
    let mut record = read_json(path)?;
    if record.get("pending").is_some()
        && let Some(root) = record["path"].as_str()
        && let Ok(p) = Project::open(Path::new(root))
    {
        if p.record["path"].is_null() {
            return Ok(None);
        }
        record = p.record;
    }
    let root = Path::new(
        record["path"]
            .as_str()
            .ok_or_else(|| conflict("Invalid project receipt"))?,
    );
    if !root.is_absolute()
        || receipt(root)? != path
        || (record.get("uri").is_none() && record.get("pending").is_none())
    {
        return Err(conflict("Invalid project receipt identity"));
    }
    let actual = read_json(&manifest(root)).ok();
    let stale = actual
        .as_ref()
        .filter(|a| a["dependencies"].is_object() && a["dependencies"].get(PACKAGE).is_none())
        .filter(|_| record["uri"].is_string())
        .and_then(|_| Project::open(root).ok())
        .filter(|p| p.record == record)
        .and_then(|p| p.stale_revision());
    let mut state = if record.get("pending").is_some() {
        "interrupted"
    } else if actual.is_none() {
        "unresolved"
    } else if root.join(REL).exists() || (record["external"] == true && record["uri"].is_string()) {
        "external"
    } else if stale.is_some() {
        "stale_record"
    } else if actual.as_ref().unwrap()["dependencies"][PACKAGE] != record["uri"] {
        "changed"
    } else if record["uri"].is_null() {
        "removed_pending"
    } else {
        "registered"
    };
    if state == "removed_pending"
        && let Ok(lock) = read_json(&root.join("Packages/packages-lock.json"))
    {
        state = if lock["dependencies"].get(PACKAGE).is_some() {
            "resolution_pending"
        } else {
            let proof = &record["verification"];
            if proof.is_object()
                && fs::read(manifest(root)).is_ok_and(|b| proof["manifest"] == hash(b))
                && fs::read(root.join("Packages/packages-lock.json"))
                    .is_ok_and(|b| proof["lock"] == hash(b))
            {
                "removed_verified"
            } else {
                "unlinked"
            }
        };
    }
    let mut row = json!({"path":record["path"],"state":state,"lastCheckUnixMs":record["lastCheckUnixMs"],
        "version":record["version"],"edition":install::edition_value(&record["edition"]),"local":install::diagnose(Some(root))});
    if let Some(id) = stale {
        row["recoveryRevision"] = json!(id);
        if let Some(pkg) = record["uri"]
            .as_str()
            .and_then(|s| install::local_package(root, s))
            && let Some(product) =
                global::PREVIOUS
                    .iter()
                    .chain([&global::CURRENT])
                    .find(|product| {
                        product
                            .home()
                            .is_ok_and(|h| pkg.starts_with(h.join("versions")))
                    })
        {
            row["recordedProduct"] = json!(product.name);
        }
    }
    Ok(Some(row))
}
pub fn list() -> Res<Value> {
    list_for(None)
}
pub fn list_for(root: Option<&Path>) -> Res<Value> {
    let dir = state()?.join("projects");
    guard(&dir)?;
    let paths = if let Some(root) = root {
        let path = receipt(root)?;
        if !path.try_exists().map_err(ioerr)? {
            return Ok(json!([]));
        }
        vec![path]
    } else if dir.try_exists().map_err(ioerr)? {
        fs::read_dir(&dir)
            .map_err(ioerr)?
            .map(|e| e.map(|e| e.path()).map_err(ioerr))
            .collect::<Res<Vec<_>>>()?
    } else {
        return Ok(json!([]));
    };
    let mut rows = Vec::new();
    for path in paths {
        if path.extension().is_none_or(|s| s != "json") {
            continue;
        }
        match describe(&path) {
            Ok(Some(row)) => rows.push(row),
            Ok(None) => (),
            Err(e) => {
                rows.push(json!({"state":"invalid_record","file":display(&path),"error":e["code"]}))
            }
        }
    }
    Ok(Value::Array(rows))
}

const ASSEMBLIES: &[&str] = &[
    "5ebcca867f80529bb9d12ead954e8321",
    "2cd624f432f65a9591c8393d2dbb2cd4",
    "509503be86e25738a9ccd7f0677a79f8",
    "f30d6e7b2e55577a8942a63b0b5eb919",
    "18823acd810a5960be220008eb193d86",
    "3355820ee275d2447b01a04d03d79d4c",
];

fn references(root: &Path) -> Res<Vec<String>> {
    let mut found = vec![];
    for folder in ["Assets", "Packages"] {
        for entry in WalkDir::new(root.join(folder)).follow_root_links(false) {
            let entry = entry.map_err(|e| err("scan", e.to_string()))?;
            let p = entry.path();
            if entry.file_type().is_dir() {
                continue;
            }
            if entry.file_type().is_symlink() {
                return Err(conflict(
                    "Linked source directory needs manual dependency review",
                ));
            }
            let ext = p
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            let package =
                entry.file_name() == "package.json" || entry.file_name() == "packages-lock.json";
            if !package && !matches!(ext.as_str(), "cs" | "asmdef" | "asmref" | "rsp") {
                continue;
            }
            let text = fs::read_to_string(p).map_err(ioerr)?;
            let dependency = if package {
                let meta: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
                    .map_err(|_| conflict("Cannot check package dependencies"))?;
                if entry.file_name() == "packages-lock.json" {
                    meta["dependencies"].as_object().is_some_and(|deps| {
                        deps.values()
                            .any(|d| d["dependencies"].get(PACKAGE).is_some())
                    })
                } else {
                    meta["dependencies"].get(PACKAGE).is_some()
                }
            } else {
                text.lines().any(|line| {
                    let code = line.split("//").next().unwrap_or("").trim();
                    code.contains("UnityPilot.")
                        || code.contains("using UnityPilot;")
                        || ASSEMBLIES.iter().any(|g| code.contains(g))
                })
            };
            if dependency {
                found.push(display(p.strip_prefix(root).unwrap()));
            }
        }
    }
    found.sort();
    Ok(found)
}

fn cleanup_files(project: &Project, purge: bool) -> Res<Vec<PathBuf>> {
    let mut paths = vec![];
    let root = &project.root;
    let k = unity_key(root);
    if project.record["unityKey"] == k {
        let data = local()?.join("UnityPilot");
        let instance = data.join("instances").join(format!("{k}.json"));
        guard(&instance)?;
        if instance.exists() {
            let desc = read_json(&instance)?;
            if desc["projectPath"] != display(&root.join("Assets")) {
                return Err(conflict("Instance identity changed"));
            }
            // A live editor always holds the project lock. Never sweep other instances.
            paths.push(instance);
        }
        paths.push(data.join("tokens").join(format!("{k}.token")));
    }
    paths.push(root.join("Library/UnityPilot/graph-v1.json"));
    if purge {
        let dir = backups(root)?;
        guard(&dir)?;
        if dir.exists() {
            for entry in fs::read_dir(dir).map_err(ioerr)? {
                let p = entry.map_err(ioerr)?.path();
                guard(&p)?;
                if p.is_file()
                    && p.file_stem().unwrap().to_string_lossy() != hash(&project.raw)
                    && p.file_name().unwrap().to_string_lossy()
                        == format!("{}.json", hash(fs::read(&p).map_err(ioerr)?))
                {
                    paths.push(p);
                }
            }
        }
    }
    for path in &paths {
        guard(path)?;
    }
    paths.retain(|p| p.is_file());
    paths.sort();
    Ok(paths)
}
// The bridge is absent by design. Use a fresh Editor exit, its own log and
// the resolved package lock instead of interpreting "offline" as success.
fn verify_removal(root: &Path) -> Res<Value> {
    let _lock = exclusive()?;
    let p = Project::open(root)?;
    p.closed()?;
    if p.uri.is_some()
        || p.record["path"] != display(root)
        || !p.record["uri"].is_null()
        || p.record["removedAt"].is_null()
    {
        return Err(conflict(
            "Detach this registered project before checking removal.",
        ));
    }
    let exe = editor::editor_path(root).map_err(|e| usage(&e))?;
    let log = state()?
        .join("checks")
        .join(format!("{}-{}.log", key(root), install::stamp()));
    guard(&log)?;
    fs::create_dir_all(log.parent().unwrap()).map_err(ioerr)?;
    let mut child = std::process::Command::new(exe)
        .args(["-batchmode", "-quit", "-projectPath"])
        .arg(display(root))
        .arg("-logFile")
        .arg(&log)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(ioerr)?;
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(result) = child.try_wait().map_err(ioerr)? {
            break result;
        }
        if start.elapsed().as_secs() > 300 {
            return Err(err(
                "timeout",
                format!(
                    "Verification pending. Unity is still running. See {}",
                    display(&log)
                ),
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    };
    let text = fs::read(&log).map_err(ioerr)?;
    let text = String::from_utf8_lossy(&text);
    let lock = root.join("Packages/packages-lock.json");
    guard(&lock)?;
    let failed = || {
        err(
            "pending",
            format!(
                "Removal could not be verified. Check Unity and {}",
                display(&log)
            ),
        )
    };
    let packages = read_json(&lock).map_err(|_| failed())?;
    if !packages["dependencies"].is_object() || packages["dependencies"].get(PACKAGE).is_some() {
        return Err(err(
            "dependency",
            "Inspect remaining dependencies in Package Manager.",
        ));
    }
    if !status.success()
        || !text.contains("Exiting batchmode successfully")
        || text.contains("error CS")
        || text.contains("Scripts have compiler errors")
        || text.contains("Error resolving packages")
        || !text.contains("[Package Manager]")
        || Project::open(root)?.uri.is_some()
    {
        return Err(failed());
    }
    let mut rec = p.record;
    rec["verification"] = json!({"lock":hash(fs::read(&lock).map_err(ioerr)?),"manifest":hash(fs::read(manifest(root)).map_err(ioerr)?),"timeUnixMs":install::stamp()/1_000_000,"log":display(&log)});
    save(&receipt(root)?, &rec)?;
    Ok(json!({"state":"removed_verified","log":display(&log),"verified":true}))
}
// Keep the old receipt as a recovery copy outside the active project index.
// No project files, tokens, package folders or manifest backups are removed.
fn forget(p: &Project, confirm: Option<String>) -> Res<Value> {
    let stale = p
        .stale_revision()
        .ok_or_else(|| conflict("No stale local package record. Refresh this project."))?;
    let id = hash(format!("archive:{stale}"));
    let Some(confirmed) = confirm else {
        return Ok(
            json!({"scope":"record","revision":stale,"project":display(&p.root),"version":p.record["version"],
            "edition":install::edition_value(&p.record["edition"]),"manifestChanged":false,"remove":[],"canRemove":true,"planId":id}),
        );
    };
    if confirmed != id {
        return Err(conflict(
            "The record or project changed. Review a new preview.",
        ));
    }
    let path = receipt(&p.root)?;
    let archived =
        state()?
            .join("retired")
            .join(format!("{}-{}.json", key(&p.root), install::stamp()));
    guard(&archived)?;
    fs::create_dir_all(archived.parent().unwrap()).map_err(ioerr)?;
    let current = Project::open(&p.root)?;
    current.closed()?;
    if current.stale_revision().as_ref() != Some(&stale) || archived.try_exists().map_err(ioerr)? {
        return Err(conflict(
            "The record or project changed. Refresh this project.",
        ));
    }
    fs::rename(path, &archived).map_err(ioerr)?;
    Ok(
        json!({"scope":"record","changed":true,"manifestChanged":false,"archived":display(&archived)}),
    )
}

pub fn uninstall(project: Option<&Path>, mut a: Vec<String>) -> Res<Value> {
    if a == ["--verify"] {
        return verify_removal(project.ok_or_else(|| usage("Specify --project ROOT"))?);
    }
    let dry = flag(&mut a, "--dry-run");
    let purge = flag(&mut a, "--backups");
    let restore = flag(&mut a, "--restore");
    let adopt = flag(&mut a, "--adopt");
    let forget_only = flag(&mut a, "--forget");
    let global = flag(&mut a, "--global");
    let confirm = take(&mut a, "--confirm")?;
    end(&a)?;
    if forget_only && (global || purge || restore || adopt) {
        return Err(usage(
            "--forget only archives a missing local bridge record. Use it alone with --dry-run or --confirm.",
        ));
    }
    if dry == confirm.is_some() {
        return Err(usage("Use --dry-run or --confirm PLAN_ID"));
    }
    if global {
        if project.is_some() || purge || adopt || restore {
            return Err(usage("Global removal cannot target a project"));
        }
        return global::remove(confirm);
    }
    let root = project.ok_or_else(|| usage("Removal requires an explicit --project ROOT"))?;
    let _lock = if dry { None } else { Some(exclusive()?) };
    let p = Project::open(root)?;
    p.closed()?;
    if forget_only {
        return forget(&p, confirm);
    }
    let detached = p.uri.is_none();
    let owned = p.record["external"] != true
        && p.record["path"] == display(root)
        && p.record["uri"] == json!(p.uri);
    if !detached && !owned {
        let dir = install::local_package(root, p.uri.as_deref().unwrap()).unwrap();
        if !adopt
            || read_json(&dir.join("package.json"))
                .ok()
                .is_none_or(|v| v["name"] != PACKAGE)
        {
            return Err(conflict(
                "Unmanaged or changed package. Review it in Unity or use --adopt for an identified local bridge.",
            ));
        }
    }
    if restore && (!owned || detached || purge || adopt) {
        return Err(usage(
            "Restore requires an active managed installation without cleanup flags",
        ));
    }
    let previous = if restore {
        let previous = p.record["previous"]
            .as_str()
            .ok_or_else(|| conflict("No previous local package was recorded"))?;
        let path = install::local_package(root, previous)
            .ok_or_else(|| conflict("Previous package is external"))?;
        guard(&path)?;
        let meta = read_json(&path.join("package.json"))?;
        if meta["name"] != PACKAGE
            || !meta["version"].is_string()
            || meta["version"] != p.record["previousVersion"]
            || install::edition(&path) != install::edition_value(&p.record["previousEdition"])
        {
            return Err(conflict("Previous package changed. Inspect it in Unity."));
        }
        Some(previous)
    } else {
        None
    };
    let blockers = if detached || restore {
        vec![]
    } else {
        references(root)?
    };
    let files = if owned && !restore {
        cleanup_files(&p, purge)?
    } else {
        vec![]
    };
    let signatures = files
        .iter()
        .map(|f| fs::read(f).map(hash).map_err(ioerr))
        .collect::<Res<Vec<_>>>()?;
    let id = hash(
        json!([
            display(root),
            hash(&p.raw),
            p.record,
            adopt,
            restore,
            purge,
            files,
            signatures,
            blockers
        ])
        .to_string(),
    );
    let plan = json!({"project":display(root),"alreadyDetached":detached,"managed":owned,"previous":p.uri,"restore":previous,
        "remove":files.iter().map(|f|display(f)).collect::<Vec<_>>(),"references":blockers,
        "canRemove":blockers.is_empty(),"planId":if blockers.is_empty(){Some(&id)}else{None}});
    if dry {
        return Ok(plan);
    }
    if !blockers.is_empty() || confirm.as_ref() != Some(&id) {
        return Err(
            json!({"code":"conflict","message":"Dependency found or plan changed. Inspect a new preview.","plan":plan}),
        );
    }
    if let Some(uri) = previous {
        let rec = json!({"version":p.record["previousVersion"],"edition":p.record["previousEdition"],"installedAt":install::stamp().to_string()});
        let backup = p.apply(Some(uri), rec)?;
        return Ok(
            json!({"restored":uri,"backup":display(&backup),"state":"check_in_unity","changed":true}),
        );
    }
    let mut backup = None;
    if !detached {
        let mut record = if owned {
            p.record.clone()
        } else {
            json!({"external":true})
        };
        record["removedAt"] = json!(install::stamp().to_string());
        backup = Some(p.apply(None, record)?);
    }
    let mut retained = vec![];
    for (path, sig) in files.iter().zip(signatures) {
        if p.closed().is_err()
            || guard(path).is_err()
            || !fs::read(path).is_ok_and(|bytes| hash(bytes) == sig)
            || fs::remove_file(path).is_err()
        {
            retained.push(display(path));
        }
    }
    if owned && !files.is_empty() {
        let _ = fs::remove_dir(root.join("Library/UnityPilot"));
    }
    Ok(
        json!({"detached":true,"changed":!detached||files.len()>retained.len(),"backup":backup.map(|b|display(&b)),
        "retained":retained,"state":"check_in_unity","next":"Reopen in Unity and check package resolution and compilation."}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn surgical_manifest_round_trip() {
        for doc in [
            "{\"dependencies\":{}}",
            "{\r\n  \"dependencies\": { \r\n \"unrelated\": \"✓\" },\"other\":[]}",
        ] {
            let original = [&[239, 187, 191][..], doc.as_bytes()].concat();
            let added = patch(&original, Some("file:C:/some dir")).unwrap();
            let changed = patch(&added, Some("file:C:/new")).unwrap();
            assert_eq!(patch(&changed, None).unwrap(), original);
        }
    }
}
