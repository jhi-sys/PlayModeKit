use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use walkdir::WalkDir;

const PACKAGE: &str = "dev.unitypilot.bridge";
fn display(p: &Path) -> String {
    p.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/")
}
pub fn install(project: &Path, mut a: Vec<String>) -> Res<Value> {
    let dir = take(&mut a, "--package")?;
    end(&a)?;
    let pkg = if let Some(d) = dir {
        PathBuf::from(d)
    } else {
        let exe = env::current_exe().map_err(ioerr)?;
        exe.ancestors()
            .skip(1)
            .take(3)
            .map(|p| p.join("Packages/dev.unitypilot.bridge"))
            .find(|p| p.join("package.json").is_file())
            .ok_or_else(|| usage("Specify --package path/to/dev.unitypilot.bridge"))?
    };
    let pkg = pkg.canonicalize().map_err(ioerr)?;
    if read_json(&pkg.join("package.json"))?["name"] != PACKAGE {
        return Err(usage("Wrong local package"));
    }
    let file = project.join("Packages/manifest.json");
    let mut manifest = read_json(&file)?;
    let deps = manifest["dependencies"]
        .as_object_mut()
        .ok_or_else(|| usage("Missing manifest dependencies"))?;
    let uri = format!("file:{}", display(&pkg));
    if deps.get(PACKAGE).is_some_and(|v| v == &uri) {
        return Ok(json!({"installed":true,"changed":false}));
    }
    if deps.contains_key(PACKAGE) || project.join("Packages").join(PACKAGE).exists() {
        return Err(err(
            "conflict",
            "A different UnityPilot bridge is present. Resolve it in Package Manager.",
        ));
    }
    if project.join("Temp/UnityLockfile").exists() {
        return Err(err(
            "busy",
            "Close the project first or use Package Manager > Install package from disk",
        ));
    }
    deps.insert(PACKAGE.into(), json!(uri));
    let backup = file.with_extension("json.unitypilot.bak");
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&backup)
        .and_then(|mut f| f.write_all(&fs::read(&file)?))
        .map_err(|e| err("backup", format!("{}: {e}", backup.display())))?;
    write_atomic(&file, &serde_json::to_vec_pretty(&manifest).unwrap()).map_err(ioerr)?;
    Ok(json!({"installed":true,"changed":true,"backup":display(&backup),"package":display(&pkg)}))
}
fn write_atomic(p: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
    let mut h = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    h.write_all(bytes)?;
    h.sync_all()?;
    drop(h);
    fs::rename(tmp, p)
}

#[derive(Serialize, Deserialize)]
struct Node {
    stamp: [u64; 4],
    guid: Option<String>,
    deps: BTreeSet<String>,
    scanned: bool,
}
type Index = BTreeMap<String, Node>;
fn guid(s: &str) -> Option<String> {
    let s = s.trim_start();
    let id = s.get(..32)?;
    if !id.bytes().all(|b| b.is_ascii_hexdigit())
        || s.as_bytes().get(32).is_some_and(|b| b.is_ascii_hexdigit())
        || id.starts_with("0000000000000000")
    {
        return None;
    }
    Some(id.to_ascii_lowercase())
}
fn lines(p: &Path, mut fun: impl FnMut(&str)) -> io::Result<bool> {
    let mut file = BufReader::new(fs::File::open(p)?);
    if file.fill_buf()?.contains(&0) {
        return Ok(false);
    }
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if file.by_ref().take(1 << 20).read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        fun(&String::from_utf8_lossy(&buf));
    }
    Ok(true)
}
fn stamps(p: &Path) -> io::Result<[u64; 2]> {
    let metadata = p.metadata()?;
    Ok([
        metadata.len(),
        metadata
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64,
    ])
}
fn node(asset: &Path, meta: &Path, stamp: [u64; 4]) -> io::Result<Node> {
    let mut n = Node {
        stamp,
        guid: None,
        deps: BTreeSet::new(),
        scanned: false,
    };
    let extract = |s: &str, v: &mut BTreeSet<String>| {
        for x in s.split("guid:").skip(1).chain(s.split("GUID:").skip(1)) {
            if let Some(g) = guid(x) {
                v.insert(g);
            }
        }
    };
    if stamp[3] != 0 {
        lines(meta, |s| {
            if let Some(x) = s.trim_start_matches('\u{feff}').strip_prefix("guid:") {
                n.guid = guid(x)
            } else {
                extract(s, &mut n.deps)
            }
        })?;
    }
    let ext = asset
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "unity"
            | "prefab"
            | "mat"
            | "asset"
            | "controller"
            | "overridecontroller"
            | "anim"
            | "playable"
            | "asmdef"
            | "asmref"
            | "spriteatlas"
            | "physicmaterial"
            | "physicsmaterial2d"
            | "mask"
            | "rendertexture"
            | "guiskin"
            | "preset"
            | "vfx"
            | "lighting"
            | "terrainlayer"
    ) {
        n.scanned = lines(asset, |s| extract(s, &mut n.deps))?;
    }
    Ok(n)
}
fn scan(root: &Path, rebuild: bool) -> Res<(Index, usize, bool)> {
    let base = root.join("Assets");
    if !base.is_dir() {
        return Err(usage("No Assets directory under --project"));
    }
    let dir = root.join("Library/UnityPilot");
    let cache = dir.join("graph-v1.json");
    let mut old = if rebuild {
        Index::new()
    } else {
        fs::File::open(&cache)
            .ok()
            .and_then(|f| serde_json::from_reader(BufReader::new(f)).ok())
            .unwrap_or_default()
    };
    let mut nodes = Index::new();
    let mut updated = 0;
    for entry in WalkDir::new(base)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| !e.file_name().to_string_lossy().starts_with('.'))
    {
        let entry = entry.map_err(|e| err("walk", e.to_string()))?;
        if entry.path().extension().is_some_and(|s| s == "meta") || entry.file_type().is_symlink() {
            continue;
        }
        let p = entry.path();
        let key = display(
            p.strip_prefix(root)
                .map_err(|_| usage("Asset outside project"))?,
        );
        let mut meta = p.as_os_str().to_owned();
        meta.push(".meta");
        let meta = PathBuf::from(meta);
        let [size, mtime] = stamps(p).map_err(ioerr)?;
        let [ms, mt] = match stamps(&meta) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => [0, 0],
            Err(e) => return Err(ioerr(e)),
        };
        let stamp = [size, mtime, ms, mt];
        let n = if let Some(n) = old.remove(&key).filter(|n| n.stamp == stamp) {
            n
        } else {
            updated += 1;
            node(p, &meta, stamp).map_err(|e| err("io", format!("{key}: {e}")))?
        };
        nodes.insert(key, n);
    }
    let cached = (updated == 0 && old.is_empty() && cache.exists() && !rebuild)
        || fs::create_dir_all(&dir)
            .and_then(|_| write_atomic(&cache, &serde_json::to_vec(&nodes).unwrap()))
            .is_ok();
    Ok((nodes, updated, cached))
}
pub fn run(root: &Path, mut a: Vec<String>) -> Res<Value> {
    let limit = integer(&take(&mut a, "--limit")?.unwrap_or("30".into()), 1, 2000)? as usize;
    let full = flag(&mut a, "--rebuild");
    let action = if a.is_empty() {
        "summary".into()
    } else {
        next(&mut a, "action")?
    };
    let target = if matches!(action.as_str(), "find" | "refs" | "deps") {
        next(&mut a, "asset path")?.replace('\\', "/")
    } else {
        String::new()
    };
    end(&a)?;
    let (index, updated, cached) = scan(root, full)?;
    let mut by_guid = BTreeMap::new();
    let mut duplicates = Vec::new();
    for (path, n) in &index {
        if let Some(id) = &n.guid
            && let Some(other) = by_guid.insert(id, path)
        {
            duplicates.push([path, other]);
        }
    }
    let mut info = json!({"entries":index.len(),"indexedText":index.values().filter(|n|n.scanned).count(),"updated":updated,"cached":cached,"duplicates":duplicates.len(),"duplicateSample":duplicates.iter().take(5).collect::<Vec<_>>()});
    let mut results = Vec::new();
    let mut count = 0;
    let mut push = |v: Value| {
        count += 1;
        if results.len() < limit {
            results.push(v)
        }
    };
    match action.as_str() {
        "summary" => return Ok(info),
        "find" => {
            let q = target.to_lowercase();
            for path in index.keys().filter(|p| p.to_lowercase().contains(&q)) {
                push(json!(path))
            }
        }
        "refs" | "deps" => {
            let n = index
                .get(&target)
                .ok_or_else(|| err("not_found", format!("No exact asset path {target}")))?;
            if action == "refs" {
                let id = n
                    .guid
                    .as_ref()
                    .ok_or_else(|| err("missing_meta", "No .meta GUID"))?;
                for (path, node) in &index {
                    if node.deps.contains(id) {
                        push(json!(path))
                    }
                }
            } else {
                info["bodyScanned"] = json!(n.scanned);
                for id in &n.deps {
                    push(json!({"guid":id,"path":by_guid.get(id)}))
                }
            }
        }
        "missing" => {
            info["note"] = json!(
                "Unresolved candidates only. Packages and dynamically loaded assets are outside the Assets graph."
            );
            for (path, n) in &index {
                for id in &n.deps {
                    if !by_guid.contains_key(id) {
                        push(json!({"asset":path,"guid":id}))
                    }
                }
            }
        }
        _ => return Err(usage("graph summary|find|refs|deps|missing")),
    }
    info["total"] = json!(count);
    info["items"] = json!(results);
    info["truncated"] = json!(count > limit);
    Ok(info)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incremental() {
        let root = env::temp_dir().join(format!("pilot-graph-{}", std::process::id()));
        let p = root.join("Assets");
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("a.cs"), "// test").unwrap();
        fs::write(
            p.join("a.cs.meta"),
            "guid: 0123456789abcdef0123456789abcdef",
        )
        .unwrap();
        fs::write(
            p.join("s.unity"),
            "obj: {guid: 0123456789ABCDEF0123456789ABCDEF}",
        )
        .unwrap();
        assert_eq!(
            run(&root, vec!["refs".into(), "Assets/a.cs".into()]).unwrap()["total"],
            1
        );
        assert_eq!(scan(&root, false).unwrap().1, 0);
        fs::remove_file(p.join("a.cs")).unwrap();
        assert_eq!(run(&root, vec!["missing".into()]).unwrap()["total"], 1);
        for file in [
            "Assets/s.unity",
            "Assets/a.cs.meta",
            "Library/UnityPilot/graph-v1.json",
        ] {
            fs::remove_file(root.join(file)).unwrap();
        }
        for dir in ["Assets", "Library/UnityPilot", "Library", ""] {
            fs::remove_dir(root.join(dir)).unwrap();
        }
    }
}
