//! Optional local UI state. Never used as ownership or permission to modify a project.
use super::*;

fn path() -> Option<PathBuf> {
    let path = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)?
        .join("UnityPilot/managed/menu.json");
    if !path.is_absolute() {
        return None;
    }
    for parent in path.ancestors() {
        match fs::symlink_metadata(parent) {
            Ok(meta) => {
                #[cfg(windows)]
                if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
                    return None;
                }
                if meta.is_symlink() {
                    return None;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(_) => return None,
        }
    }
    Some(path)
}
fn read(path: &Path) -> Option<Value> {
    let raw = fs::read(path).ok()?;
    let v: Value = serde_json::from_slice(&raw).ok()?;
    (v["format"] == "unitypilot-menu-v1").then_some(v)
}
pub fn language() -> Option<bool> {
    match read(&path()?)?["language"].as_str()? {
        "ko" => Some(true),
        "en" => Some(false),
        _ => None,
    }
}
pub fn remember(ko: bool, root: Option<&Path>) {
    let Some(file) = path() else { return };
    let mut data = if file.exists() {
        let Some(v) = read(&file) else { return };
        v
    } else {
        json!({"format":"unitypilot-menu-v1","recent":[]})
    };
    data["language"] = json!(if ko { "ko" } else { "en" });
    if let Some(p) = root {
        let s = p.to_string_lossy().replace('\\', "/");
        let Some(paths) = data["recent"].as_array_mut() else {
            return;
        };
        paths.retain(|v| !text(v).eq_ignore_ascii_case(&s));
        paths.insert(0, json!(s));
        paths.truncate(32);
    }
    if fs::create_dir_all(file.parent().unwrap()).is_err() {
        return;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    let Ok(mut out) = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
    else {
        return;
    };
    let saved = out.write_all(data.to_string().as_bytes()).is_ok();
    drop(out);
    if !saved || fs::rename(&tmp, &file).is_err() {
        let _ = fs::remove_file(tmp);
    }
}
