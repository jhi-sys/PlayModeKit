use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn editor_path(root: &Path) -> Result<PathBuf, String> {
    let cfg = fs::read_to_string(root.join("ProjectSettings/ProjectVersion.txt"))
        .map_err(|e| e.to_string())?;
    let v = cfg
        .lines()
        .find_map(|l| l.strip_prefix("m_EditorVersion:"))
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
                && *s != ".."
                && *s != "."
        })
        .ok_or("Check ProjectVersion.txt")?;
    let exe = Path::new(r"C:\Program Files\Unity\Hub\Editor")
        .join(v)
        .join(r"Editor\Unity.exe");
    if !exe.is_file() {
        return Err(format!("Open the project in Unity Hub ({v})"));
    }
    Ok(exe)
}
