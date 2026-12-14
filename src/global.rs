//! User-owned installations. Never execute an arbitrary path read from a Unity project.
use super::*;
use graph::{display, write_atomic};
use install::{MARKER, REL, VERSION, skill_dir};
use lifecycle::{conflict, guard, hash, load, local, save, state};
use std::process::Command;
use walkdir::WalkDir;
const CLI: &str = "playmodekit.exe";
const MANAGER: &str = "playmodekit-manager.exe";
const SKILL_FILES: [&str; 4] = [
    "SKILL.md",
    "agents/openai.yaml",
    "references/runtime.md",
    MARKER,
];

pub fn home() -> Res<PathBuf> {
    Ok(local()?.join("Programs").join("PlayModeKit"))
}
fn index() -> Res<PathBuf> {
    // Keep the pre-rename distribution, shortcut and Codex skill independent.
    Ok(state()?.join("playmodekit-global.json"))
}
pub(crate) fn legacy_home() -> Res<PathBuf> {
    Ok(local()?.join("Programs/UnityPilot"))
}
pub(crate) fn legacy_data() -> Res<Value> {
    load(&state()?.join("global.json"), json!({}))
}
pub(crate) fn legacy_file(v: &Value, name: &str) -> Res<PathBuf> {
    let p = safe(&legacy_home()?, name)?;
    if v["files"][name] != hash(fs::read(&p).map_err(ioerr)?) {
        return Err(conflict("Legacy installation changed."));
    }
    Ok(p)
}
pub(crate) fn data() -> Res<Value> {
    let v = load(&index()?, json!({"files":{},"skills":{},"active":{}}))?;
    if ["files", "skills", "active"]
        .iter()
        .any(|s| !v[s].is_object())
    {
        return Err(conflict("Invalid install inventory"));
    }
    Ok(v)
}
fn safe(base: &Path, name: &str) -> Res<PathBuf> {
    let rel = Path::new(name);
    if name.contains(':')
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(conflict("Unexpected path in receipt"));
    }
    let p = base.join(rel);
    guard(&p)?;
    Ok(p)
}
pub(crate) fn registered(v: &Value, relative: &str) -> Res<PathBuf> {
    let p = safe(&home()?, relative)?;
    if v["files"][relative] != hash(fs::read(&p).map_err(ioerr)?) {
        return Err(conflict("Managed file changed. Re-run Setup."));
    }
    Ok(p)
}
pub fn package(kind: &str) -> Res<PathBuf> {
    let v = data()?;
    let dir = v["active"][kind]
        .as_str()
        .ok_or_else(|| usage("Edition not installed. Run PlayModeKit-Setup.exe."))?;
    let rel = format!("versions/{dir}/{REL}");
    let pkg = safe(&home()?, &rel)?;
    for file in WalkDir::new(&pkg) {
        let f = file.map_err(|e| err("package", e.to_string()))?;
        if f.file_type().is_dir() {
            continue;
        }
        let name = display(f.path().strip_prefix(home()?).unwrap());
        registered(&v, &name)?;
    }
    for name in v["files"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|p| p.starts_with(&format!("{rel}/")))
    {
        if !safe(&home()?, name)?.is_file() {
            return Err(conflict("Incomplete package. Run Setup to repair."));
        }
    }
    Ok(pkg)
}
pub fn skill_changed(dir: &Path) -> bool {
    let Ok(v) = data() else {
        return true;
    };
    let rec = &v["skills"][display(dir)];
    rec.is_object()
        && SKILL_FILES.iter().any(|name| {
            let path = dir.join(name);
            !path.is_file() || check_owned(&path, &rec[name]).is_err()
        })
}
pub fn manager() -> Res<PathBuf> {
    let local = env::current_exe().map_err(ioerr)?.with_file_name(MANAGER);
    if local.is_file() && local.parent() != Some(home()?.as_path()) {
        return Ok(local);
    }
    registered(&data()?, MANAGER)
}
pub fn dispatch(args: &[String]) -> Option<ExitCode> {
    let mut iter = args.iter();
    let mut root = None;
    loop {
        let s = iter.next()?.as_str();
        match s {
            "--project" => root = Some(PathBuf::from(iter.next()?).canonicalize().ok()?),
            "--timeout" | "--out" | "--budget" => {
                iter.next()?;
            }
            "install" | "uninstall" | "projects" | "graph" | "player" | "tail" => return None,
            s if s.starts_with('-') => return None,
            _ => break,
        }
    }
    if env::current_exe().ok()? != home().ok()?.join(CLI) {
        return None;
    }
    let root = root.or_else(bridge::local_project)?;
    let rec = lifecycle::record(&root).ok()?;
    if rec["version"] == VERSION || rec["uri"].is_null() || rec["external"] == true {
        return None;
    }
    let resolve = || -> Option<PathBuf> {
        let version = rec["version"].as_str()?;
        let edition = rec["edition"].as_str()?;
        let pkg = install::local_package(&root, rec["uri"].as_str()?)?;
        let old = pkg.starts_with(legacy_home().ok()?);
        let base = if old {
            legacy_home().ok()?
        } else {
            home().ok()?
        }
        .join("versions");
        let name = pkg
            .strip_prefix(&base)
            .ok()?
            .components()
            .next()?
            .as_os_str()
            .to_str()?;
        if !name.starts_with(&format!("{version}-{edition}")) || pkg != base.join(name).join(REL) {
            return None;
        }
        if old {
            legacy_file(
                &legacy_data().ok()?,
                &format!("versions/{name}/unitypilot.exe"),
            )
            .ok()
        } else {
            registered(&data().ok()?, &format!("versions/{name}/{CLI}")).ok()
        }
    };
    let Some(exe) = resolve() else {
        println!(
            "{}",
            json!({"ok":false,"error":{"code":"incompatible","message":"Matching managed CLI not found. Use the matching portable CLI or update this project."}})
        );
        return Some(ExitCode::from(3));
    };
    Some(match Command::new(exe).args(args).status() {
        Ok(s) => ExitCode::from(s.code().unwrap_or(1) as u8),
        Err(_) => ExitCode::FAILURE,
    })
}
fn skill() -> Res<PathBuf> {
    skill_dir()
        .filter(|p| p.is_absolute())
        .ok_or_else(|| usage("Use an absolute Codex home directory"))
}
fn check_owned(f: &Path, expected: &Value) -> Res<()> {
    guard(f)?;
    if f.exists() && expected != &hash(fs::read(f).map_err(ioerr)?) {
        return Err(conflict(&format!(
            "User-modified or unowned file preserved: {}",
            display(f)
        )));
    }
    Ok(())
}
fn shortcut_path() -> Res<PathBuf> {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Microsoft/Windows/Start Menu/Programs/PlayModeKit.lnk"))
        .ok_or_else(|| usage("APPDATA must be an absolute path"))
}
fn make_shortcut(link: &Path, root: &Path) -> Res<Vec<u8>> {
    let tmp = state()?.join(format!(
        "shortcut-{}-{}.lnk",
        std::process::id(),
        install::stamp()
    ));
    guard(&tmp)?;
    let win = env::var_os("SystemRoot").ok_or_else(|| usage("SystemRoot unavailable"))?;
    let mut cmd =
        Command::new(Path::new(&win).join("System32/WindowsPowerShell/v1.0/powershell.exe"));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x08000000);
    let output = cmd
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"
            $ErrorActionPreference='Stop'
            $sh=New-Object -ComObject WScript.Shell
            $lnk=$sh.CreateShortcut($env:UP_LINK)
            $lnk.TargetPath=$env:UP_MANAGER
            $lnk.WorkingDirectory=$env:UP_HOME
            $lnk.Description='PlayModeKit'
            $lnk.Save()
        "#,
        ])
        .env("UP_LINK", &tmp)
        .env("UP_MANAGER", root.join(MANAGER))
        .env("UP_HOME", root)
        .output()
        .map_err(ioerr)?;
    if !output.status.success() {
        return Err(conflict(&format!(
            "Cannot create {}. Retry without shortcut.",
            display(link)
        )));
    }
    let bytes = fs::read(&tmp).map_err(ioerr)?;
    fs::remove_file(tmp).map_err(ioerr)?;
    Ok(bytes)
}
pub fn preflight(codex: bool, shortcut: bool) -> Res<()> {
    let v = data()?;
    if crate::discovery::cli_version(&v).is_some_and(|old| crate::discovery::newer(&old, VERSION)) {
        return Err(conflict("Newer CLI installed. Use the latest Setup."));
    }
    for name in [CLI, MANAGER] {
        check_owned(&home()?.join(name), &v["files"][name])?;
    }
    if shortcut {
        check_owned(&shortcut_path()?, &v["shortcut"])?;
    }
    if !codex {
        return Ok(());
    }
    let dir = skill()?;
    guard(&dir)?;
    let sk = &v["skills"][display(&dir)];
    if dir.exists() && !dir.join(MARKER).is_file() && sk.is_null() {
        return Err(conflict("Custom Codex skill preserved"));
    }
    for name in SKILL_FILES {
        let p = dir.join(name);
        guard(&p)?;
        if !p.exists() {
            continue;
        }
        // Migrate a v1.0/1.1 skill only when it still matches its referenced distribution.
        if sk.is_null() && dir.join(MARKER).is_file() {
            let old = fs::read_to_string(dir.join(MARKER)).map_err(ioerr)?;
            let old = Path::new(old.trim());
            if old.is_absolute() && old.file_name().is_some_and(|s| s == CLI) && old.is_file() {
                if name == MARKER {
                    continue;
                }
                let src = old.parent().unwrap().join("skills/playmodekit").join(name);
                if let Ok(mut bytes) = fs::read_to_string(src) {
                    if name == "SKILL.md" {
                        bytes = bytes.replace("'playmodekit.exe'", &format!("'{}'", old.display()))
                    }
                    if fs::read_to_string(&p).ok() == Some(bytes) {
                        continue;
                    }
                }
            }
        }
        check_owned(&p, &sk[name])?;
    }
    Ok(())
}
fn put(p: &Path, bytes: &[u8]) -> Res<bool> {
    guard(p)?;
    if fs::read(p).ok().as_deref() == Some(bytes) {
        return Ok(false);
    }
    fs::create_dir_all(p.parent().unwrap()).map_err(ioerr)?;
    write_atomic(p, bytes).map_err(ioerr)?;
    if fs::read(p).map_err(ioerr)? != bytes {
        return Err(conflict("Installed file verification failed"));
    }
    Ok(true)
}
pub fn activate(base: &Path, kind: &str, codex: bool, shortcut: bool) -> Res<Value> {
    let mut v = data()?;
    let root = home()?;
    let exe = root.join(CLI);
    let dir = base.file_name().unwrap().to_string_lossy();
    let mut changed = v["active"][kind] != dir.as_ref();
    // Keep the older skill's actual release when the user upgrades the CLI alone.
    let prior = crate::discovery::cli_version(&v);
    if let Some(previous) = prior {
        for key in v["skills"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
        {
            if v["skillVersions"][&key].is_null() {
                v["skillVersions"][&key] = json!(previous);
            }
        }
    }
    v["cliVersion"] = json!(VERSION);
    v["active"][kind] = json!(dir);
    for entry in WalkDir::new(base) {
        let f = entry.map_err(|e| err("package", e.to_string()))?;
        if f.file_type().is_dir() {
            continue;
        }
        let p = f.path();
        let name = display(
            p.strip_prefix(&root)
                .map_err(|_| conflict("Unexpected release location"))?,
        );
        guard(p)?;
        v["files"][name] = json!(hash(fs::read(p).map_err(ioerr)?));
    }
    let mut writes = Vec::new();
    for name in [CLI, MANAGER] {
        let bytes = fs::read(base.join(name)).map_err(ioerr)?;
        v["files"][name] = json!(hash(&bytes));
        writes.push((root.join(name), bytes));
    }
    let mut answer = json!({"cli":exe,"manager":root.join(MANAGER)});
    if codex {
        let skill = skill()?;
        let path = exe.to_str().ok_or_else(|| usage("Unsupported path"))?;
        for name in SKILL_FILES {
            let mut text = if name == MARKER {
                path.to_owned()
            } else {
                fs::read_to_string(base.join("skills/playmodekit").join(name)).map_err(ioerr)?
            };
            if name == "SKILL.md" {
                text = text.replace(
                    "'playmodekit.exe'",
                    &format!("'{}'", path.replace('\'', "''")),
                )
            }
            v["skills"][display(&skill)][name] = json!(hash(&text));
            writes.push((skill.join(name), text.into_bytes()));
        }
        v["skillVersions"][display(&skill)] = json!(VERSION);
        answer["skill"] = json!(skill);
    }
    preflight(codex, shortcut)?;
    if shortcut {
        let path = shortcut_path()?;
        if !path.try_exists().map_err(ioerr)? {
            let bytes = make_shortcut(&path, &root)?;
            v["shortcut"] = json!(hash(&bytes));
            writes.push((path.clone(), bytes));
        }
        answer["shortcut"] = json!(path);
    }
    let mut undo = Vec::new();
    let result = (|| {
        for (path, bytes) in writes {
            let old = fs::read(&path).ok();
            if put(&path, &bytes)? {
                changed = true;
                undo.push((path, old));
            }
        }
        save(&index()?, &v)
    })();
    if let Err(e) = result {
        for (p, old) in undo.into_iter().rev() {
            if let Some(b) = old {
                let _ = write_atomic(&p, &b);
            } else {
                let _ = fs::remove_file(p);
            }
        }
        return Err(e);
    }
    answer["changed"] = json!(changed);
    Ok(answer)
}

pub fn remove(confirm: Option<String>) -> Res<Value> {
    let _lock = if confirm.is_some() {
        Some(lifecycle::exclusive()?)
    } else {
        None
    };
    let v = data()?;
    let root = home()?;
    let mut blockers = discovery::removal_blockers(&v)?;
    let mut files = vec![];
    let mut keep = vec![];
    let mut inspect = |p: PathBuf, expected: &Value| -> Res<()> {
        guard(&p)?;
        if !p.try_exists().map_err(ioerr)? {
            return Ok(());
        }
        if check_owned(&p, expected).is_ok() {
            files.push((p, expected.clone()))
        } else {
            keep.push(display(&p))
        }
        Ok(())
    };
    for (rel, sig) in v["files"]
        .as_object()
        .ok_or_else(|| conflict("Invalid file inventory"))?
    {
        if rel != CLI && rel != MANAGER && !rel.starts_with("versions/") {
            return Err(conflict("Invalid inventory path"));
        }
        inspect(safe(&root, rel)?, sig)?;
    }
    if v["shortcut"].is_string() {
        inspect(shortcut_path()?, &v["shortcut"])?;
    }
    let dir = skill()?;
    for (key, items) in v["skills"]
        .as_object()
        .ok_or_else(|| conflict("Invalid skill inventory"))?
    {
        if key != &display(&dir) {
            blockers.push(json!(key));
            continue;
        }
        for name in SKILL_FILES {
            inspect(dir.join(name), &items[name])?
        }
    }
    let id = hash(json!([display(&root), v, blockers, files, keep]).to_string());
    let preview = json!({"scope":"global","blockedBy":blockers,"preserve":keep,"fileCount":files.len(),
        "canRemove":blockers.is_empty(),"planId":if blockers.is_empty(){Some(&id)}else{None}});
    let Some(confirm) = confirm else {
        return Ok(preview);
    };
    if !blockers.is_empty() || id != confirm {
        return Err(json!({"code":"conflict","plan":preview}));
    }
    if files
        .iter()
        .any(|(p, _)| Some(p) == env::current_exe().ok().as_ref())
    {
        return Err(conflict(
            "Use the standalone Setup or a portable CLI to remove running files",
        ));
    }
    // Check all targets before deleting the first shared file. A running manager
    // or a locked assembly must not leave the install half removed.
    #[cfg(windows)]
    for (p, _) in &files {
        use std::os::windows::fs::OpenOptionsExt;
        if fs::metadata(p).map_err(ioerr)?.permissions().readonly()
            || fs::OpenOptions::new()
                .access_mode(0x10000)
                .share_mode(0)
                .open(p)
                .is_err()
        {
            return Err(err(
                "busy",
                format!(
                    "Close PlayModeKit and Unity, then retry from Setup. File in use or read-only: {}",
                    display(p)
                ),
            ));
        }
    }
    if !discovery::removal_blockers(&v)?.is_empty() {
        return Err(conflict(
            "Project references changed. Review shared removal again.",
        ));
    }
    let mut dirs = std::collections::BTreeSet::new();
    for (p, sig) in &files {
        check_owned(p, sig)?;
        fs::remove_file(p).map_err(ioerr)?;
        for d in p
            .ancestors()
            .skip(1)
            .take_while(|d| d.starts_with(&root) || d.starts_with(&dir))
        {
            dirs.insert(d.to_owned());
        }
    }
    for d in dirs.into_iter().rev() {
        let _ = fs::remove_dir(d);
    }
    if index()?.exists() {
        fs::remove_file(index()?).map_err(ioerr)?;
    }
    Ok(json!({"removedFiles":files.len(),"preserved":keep,"scope":"global"}))
}
