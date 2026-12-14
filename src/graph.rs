use super::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};

pub(crate) fn display(p: &Path) -> String {
    p.to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "/")
}
pub(crate) fn write_atomic(p: &Path, bytes: &[u8]) -> io::Result<()> {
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
fn stamps(metadata: &fs::Metadata) -> io::Result<[u64; 2]> {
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
    // Directories have no serialized asset body, even when named e.g. Set.prefab.
    if stamp[0] == u64::MAX {
        return Ok(n);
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
    // Windows supplies attributes with each directory entry. Pair the asset
    // and meta in this directory instead of reopening both paths per query.
    let mut pending = vec![base];
    while let Some(folder) = pending.pop() {
        let mut assets = Vec::new();
        let mut metas = HashMap::new();
        for entry in fs::read_dir(&folder).map_err(ioerr)? {
            let entry = entry.map_err(ioerr)?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.')
                || entry.file_type().map_err(ioerr)?.is_symlink()
            {
                continue;
            }
            let metadata = entry.metadata().map_err(ioerr)?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if metadata.file_attributes() & 0x400 != 0 {
                    continue;
                }
            }
            // Directory mtime can lag the creation of a child on Windows.
            // Children are walked independently and only the .meta describes this node.
            let stamp = if metadata.is_dir() {
                [u64::MAX, 0]
            } else {
                stamps(&metadata).map_err(ioerr)?
            };
            let path = entry.path();
            if metadata.is_dir() {
                pending.push(path.clone());
            } else if path
                .extension()
                .is_some_and(|s| s == "meta" || (cfg!(windows) && s.eq_ignore_ascii_case("meta")))
            {
                if let Some(stem) = path.file_stem() {
                    metas.insert(stem.to_os_string(), (path, stamp));
                }
                continue;
            }
            assets.push((name, path, stamp));
        }
        for (name, path, [size, mtime]) in assets {
            let p = path.as_path();
            let key = display(
                p.strip_prefix(root)
                    .map_err(|_| usage("Asset outside project"))?,
            );
            let (meta, [ms, mt]) = if let Some(pair) = metas.remove(&name) {
                pair
            } else {
                let mut m = p.as_os_str().to_owned();
                m.push(".meta");
                let meta = PathBuf::from(m);
                // NTFS often matches a differently cased file stem.
                #[cfg(windows)]
                let stamp = match fs::symlink_metadata(&meta) {
                    Ok(m) if m.is_file() => stamps(&m).map_err(ioerr)?,
                    Ok(_) => [0, 0],
                    Err(e) if e.kind() == io::ErrorKind::NotFound => [0, 0],
                    Err(e) => return Err(ioerr(e)),
                };
                #[cfg(not(windows))]
                let stamp = [0, 0];
                (meta, stamp)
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
        let sub = p.join("한글");
        fs::create_dir(&sub).unwrap();
        fs::write(
            sub.join("nested.prefab"),
            "guid: 0123456789abcdef0123456789abcdef",
        )
        .unwrap();
        let refs = || run(&root, vec!["refs".into(), "Assets/a.cs".into()]).unwrap();
        assert_eq!(refs()["total"], 2);
        assert_eq!(refs()["updated"], 0);
        fs::rename(sub.join("nested.prefab"), sub.join("renamed.prefab")).unwrap();
        assert!(
            refs()["items"]
                .as_array()
                .unwrap()
                .contains(&json!("Assets/한글/renamed.prefab"))
        );
        fs::remove_file(sub.join("renamed.prefab")).unwrap();
        fs::remove_dir(sub).unwrap();
        assert_eq!(refs()["total"], 1);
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
