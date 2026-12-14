//! Interactive UI only. Project and skill mutations always go through the JSON CLI.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
const VERSION: &str = env!("CARGO_PKG_VERSION");
const CLI: &str = "unitypilot.exe";
const FOOTER: &[u8] = b"UPSET120";
const STD: &str = "standard";
const FULL: &str = "full";
fn io_error(e: io::Error) -> String {
    e.to_string()
}
fn user_home() -> Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Programs").join("UnityPilot"))
        .ok_or("LOCALAPPDATA unavailable".into())
}
struct Bundle(PathBuf);
impl Drop for Bundle {
    fn drop(&mut self) {
        // Only an exclusively created, private staging directory.
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Bundle {
    fn extract(exe: &Path) -> Result<Option<Self>> {
        let file = fs::read(exe).map_err(io_error)?;
        if !file.ends_with(FOOTER) {
            return Ok(None);
        }
        let damaged = "Setup data is damaged. Download the release again.";
        let end = file.len().checked_sub(48).ok_or(damaged)?;
        let len = u64::from_le_bytes(file[end + 32..end + 40].try_into().unwrap()) as usize;
        let blob = &file[end.checked_sub(len).ok_or(damaged)?..end];
        if Sha256::digest(blob)[..] != file[end..end + 32] {
            return Err(damaged.into());
        }
        let body = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(blob, 128 * 1024 * 1024)
            .map_err(|_| damaged)?;
        let header =
            u32::from_le_bytes(body.get(..4).ok_or(damaged)?.try_into().unwrap()) as usize + 4;
        let table: std::collections::BTreeMap<String, (usize, usize)> =
            serde_json::from_slice(body.get(4..header).ok_or(damaged)?).map_err(|_| damaged)?;
        let dir = env::temp_dir().join(format!(
            "UnityPilot-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir(&dir).map_err(io_error)?;
        let tmp = Self(dir);
        for (name, (offset, size)) in table {
            if name.contains([':', '\\'])
                || !(name.starts_with("standard/") || name.starts_with("full/"))
                || name
                    .split('/')
                    .any(|n| n.is_empty() || n == "." || n == "..")
            {
                return Err(damaged.into());
            }
            let path = tmp.0.join(&name);
            fs::create_dir_all(path.parent().unwrap()).map_err(io_error)?;
            let bytes = body[header..]
                .get(offset..offset.checked_add(size).ok_or(damaged)?)
                .ok_or(damaged)?;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut f| f.write_all(bytes))
                .map_err(io_error)?;
        }
        Ok(Some(tmp))
    }
}
fn call(exe: &Path, root: Option<&Path>, args: &[&str]) -> Result<Value> {
    let mut cmd = Command::new(exe);
    cmd.args(["--timeout", "5", "--budget", "8388608"]);
    if let Some(p) = root {
        cmd.arg("--project").arg(p);
    }
    let out = cmd.args(args).output().map_err(io_error)?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "No CLI response")?;
    if out.status.success() && v["ok"] == true {
        return Ok(v["result"].clone());
    }
    let err = &v["error"];
    Err(format!(
        "{} · {}",
        err["code"].as_str().unwrap_or("error"),
        err["message"]
            .as_str()
            .unwrap_or("Check installation and retry.")
    ))
}
fn deploy(exe: &Path, bundle: Option<&Bundle>, skill: bool, shortcut: bool) -> Result<Value> {
    let mut dirs = if let Some(tmp) = bundle {
        vec![tmp.0.join(FULL).join(CLI), tmp.0.join(STD).join(CLI)]
    } else {
        vec![exe.with_file_name(CLI)]
    };
    let main = dirs.pop().unwrap();
    let mut args = vec!["install", "--global"];
    if skill {
        args.push("--codex")
    }
    if shortcut {
        args.push("--shortcut")
    }
    let result = call(&main, None, &args)?;
    for file in dirs {
        call(&file, None, &["install", "--global"])?;
    }
    let output = Command::new(user_home()?.join(CLI))
        .arg("--version")
        .output()
        .map_err(io_error)?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != VERSION {
        return Err("CLI version mismatch".into());
    }
    Ok(result)
}
#[cfg(windows)]
mod term {
    use std::ffi::c_void;
    #[link(name = "msvcrt")]
    unsafe extern "C" {
        fn _getwch() -> u16;
        fn _kbhit() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(id: u32) -> *mut c_void;
        fn GetConsoleMode(h: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut c_void, mode: u32) -> i32;
    }
    pub struct Mode(*mut c_void, u32);
    impl Mode {
        pub fn start() -> Self {
            // Only stdout's ANSI rendering mode changes. Keyboard input stays cooked for paths.
            unsafe {
                let handle = GetStdHandle(-11i32 as u32);
                let mut old = 0;
                if GetConsoleMode(handle, &mut old) != 0 {
                    SetConsoleMode(handle, old | 4);
                }
                Mode(handle, old)
            }
        }
    }
    impl Drop for Mode {
        fn drop(&mut self) {
            if self.1 != 0 {
                unsafe {
                    SetConsoleMode(self.0, self.1);
                }
            }
        }
    }
    pub fn key() -> u16 {
        // The Windows CRT returns a prefix followed by a scan code for arrows.
        unsafe {
            match _getwch() {
                0 | 224 => _getwch() + 256,
                k => k,
            }
        }
    }
    pub fn escape() -> bool {
        unsafe { _kbhit() != 0 && key() == 27 }
    }
}
#[cfg(not(windows))]
mod term {
    pub struct Mode;
    impl Mode {
        pub fn start() -> Self {
            Self
        }
    }
    pub fn key() -> u16 {
        27
    }
    pub fn escape() -> bool {
        true
    }
}
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("-")
}
fn pick(root: &Path) -> Option<PathBuf> {
    let path = root.canonicalize().ok()?;
    let p = path.ancestors().find(|dir| {
        dir.join("ProjectSettings/ProjectVersion.txt").is_file()
            && dir.join("Packages/manifest.json").is_file()
            && dir.join("Assets").is_dir()
    })?;
    Some(PathBuf::from(
        p.to_string_lossy().trim_start_matches(r"\\?\"),
    ))
}
#[path = "../editor.rs"]
mod editor;
fn unity(root: &Path) -> Result<()> {
    let exe = editor::editor_path(root)?;
    Command::new(exe)
        .arg("-projectPath")
        .arg(root)
        .spawn()
        .map_err(io_error)?;
    Ok(())
}

struct Ui {
    ko: bool,
    cli: PathBuf,
}
impl Ui {
    fn t<'a>(&self, kr: &'a str, en: &'a str) -> &'a str {
        if self.ko { kr } else { en }
    }
    fn page(&self, title: &str, desc: &str) {
        print!(
            "\x1b[2J\x1b[H\n  \x1b[96m◆ UnityPilot\x1b[0m  v{VERSION}     {}\n\n",
            clean(title)
        );
        for line in desc.lines() {
            println!("  {}", clean(line))
        }
        println!();
    }
    fn menu(&self, title: &str, desc: &str, choices: &[&str]) -> Option<usize> {
        let mut selection = 0;
        loop {
            self.page(title, desc);
            let start = selection / 8 * 8;
            for (i, line) in choices.iter().enumerate().skip(start).take(8) {
                let label = clean(line);
                if i == selection {
                    println!("  \x1b[96m❯ {label}\x1b[0m");
                } else {
                    println!("    {label}");
                }
            }
            println!(
                "\n  \x1b[90m{}   {}/{}\x1b[0m",
                self.t(
                    "↑↓ 이동   Enter 선택   Esc 뒤로",
                    "↑↓ Move   Enter Select   Esc Back"
                ),
                selection + 1,
                choices.len()
            );
            let _ = io::stdout().flush();
            match term::key() {
                328 | 107 => selection = (selection + choices.len() - 1) % choices.len(),
                336 | 106 => selection = (selection + 1) % choices.len(),
                13 | 32 => return Some(selection),
                27 | 3 => return None,
                _ => (),
            }
        }
    }
    fn show(&self, msg: &str) {
        self.menu("UnityPilot", msg, &[self.t("확인", "OK")]);
    }
    fn yes(&self, title: &str, msg: &str, action: &str) -> bool {
        self.menu(title, msg, &[self.t("취소", "Cancel"), action]) == Some(1)
    }
    fn error(&self, e: &str) {
        let hint = if e.starts_with("busy") {
            self.t(
                "작업을 저장하고 해당 Unity 프로젝트를 닫은 뒤 다시 시도하세요.",
                "Save and close the target project, then retry.",
            )
        } else if e.starts_with("offline") {
            self.t(
                "Unity를 열고 컴파일이 끝나면 다시 확인하세요.",
                "Open Unity and wait for compilation.",
            )
        } else if e.starts_with("conflict") {
            self.t(
                "기존 설치와 사용자 파일을 확인하세요. 다른 패키지는 Unity에서 관리합니다.",
                "Review existing files and the package source.",
            )
        } else if e.starts_with("incompatible") {
            self.t(
                "에디터와 CLI의 버전이 다릅니다. 설치 버전을 확인하세요.",
                "Check the CLI and Editor versions.",
            )
        } else {
            self.t(
                "설치 경로와 프로젝트 상태를 확인하세요.",
                "Check paths and project state.",
            )
        };
        self.show(&format!("{hint}\n{e}"));
    }
    fn test(&self, root: &Path, wait: bool) -> Result<()> {
        let start = Instant::now();
        loop {
            self.page(
                self.t("연결 확인", "Connection"),
                &format!("{}\n{}s    Esc", root.display(), start.elapsed().as_secs()),
            );
            match call(&self.cli, Some(root), &["health", "--check"]) {
                Ok(h) => {
                    self.show(&format!("✓ {}    {} ms\n{}\nUnity {}   {}   v{}\nPID {}   {} tools\nCodex Skill  {}\n\n{}",
                        self.t("연결 확인","Connected"),h["roundTripMs"],text(&h["path"]),text(&h["unity"]),text(&h["edition"]),text(&h["bridgeVersion"]),
                        h["pid"],h["toolCount"],text(&h["local"]["skill"]),
                        self.t("새 Codex 세션에서 $unitypilot 으로 현재 프로젝트 상태를 확인해 줘","Try in a new Codex session: $unitypilot check this project's status")));
                    return Ok(());
                }
                Err(e)
                    if !wait
                        || start.elapsed().as_secs() > 120
                        || e.starts_with("incompatible") =>
                {
                    return Err(e);
                }
                _ => (),
            }
            for _ in 0..10 {
                if term::escape() {
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    fn verify_removal(&self, root: &Path) -> Result<()> {
        if self.yes("UnityPilot",&format!("{}\n{}",root.display(), self.t("신뢰하는 프로젝트에서만 실행하세요. Unity가 배치 모드로 프로젝트를 열고 패키지와 컴파일을 확인합니다.","Only for trusted projects. Unity will open this project in batch mode to check packages and compilation.")),self.t("Unity에서 확인","Verify in Unity")) {
            self.page("UnityPilot",self.t("패키지 및 컴파일 확인 중…","Checking package resolution and compilation…"));
            let result=call(&self.cli,Some(root),&["uninstall","--verify"])?;
            self.show(&format!("✓ {}\n{}",self.t("제거 확인 · Unity 컴파일 성공","Removal verified · Unity compilation passed"),text(&result["log"])));
        }
        Ok(())
    }
    fn uninstall(&self, root: &Path) -> Result<()> {
        let Some(option) = self.menu(
            self.t("프로젝트에서 제거", "Remove from this project"),
            &root.display().to_string(),
            &[
                self.t("검사 · 기존 복구본 보존", "Preview · keep previous backups"),
                self.t(
                    "검사 · 기존 관리 백업도 정리",
                    "Preview · also clean previous managed backups",
                ),
                self.t(
                    "이전 로컬 연결 복원 검토",
                    "Preview restoring previous local package",
                ),
            ],
        ) else {
            return Ok(());
        };
        let mut args = vec!["uninstall"];
        if option == 1 {
            args.push("--backups")
        } else if option == 2 {
            args.push("--restore")
        }
        let preview = |a: &[&str]| {
            let mut v = a.to_vec();
            v.push("--dry-run");
            call(&self.cli, Some(root), &v)
        };
        let plan = match preview(&args) {
            Err(e) if e.contains("--adopt") => {
                if !self.yes(
                    "UnityPilot",
                    &format!(
                        "{}\n{}",
                        root.display(),
                        self.t(
                            "외부 로컬 연결입니다. manifest 항목만 제거할지 검토합니다.",
                            "External local package. Review the direct dependency only."
                        )
                    ),
                    self.t("검사", "Inspect"),
                ) {
                    return Ok(());
                }
                args.push("--adopt");
                preview(&args)?
            }
            other => other?,
        };
        if plan["canRemove"] != true {
            self.show(&format!(
                "{}\n{}",
                self.t(
                    "코드 또는 패키지 참조가 남았습니다. 제거를 중단합니다.",
                    "Resolve these references before removal."
                ),
                plan["references"]
            ));
            return Ok(());
        }
        if option == 2 {
            let desc = format!(
                "{}\n{}\n→ {}\n{}",
                root.display(),
                text(&plan["previous"]),
                text(&plan["restore"]),
                self.t(
                    "브리지 연결만 되돌립니다. 프로젝트의 다른 변경은 유지합니다.",
                    "Only restore the previous local dependency. Preserve other changes."
                )
            );
            if self.yes("UnityPilot", &desc, self.t("복원", "Restore")) {
                args.extend(["--confirm", text(&plan["planId"])]);
                call(&self.cli, Some(root), &args)?;
                self.show(self.t(
                    "복원 완료 · 프로젝트를 다시 열어 확인하세요.",
                    "Restored. Reopen the project and verify.",
                ));
            }
            return Ok(());
        }
        let description = format!(
            "{}\n{}\n{}\n{}\n{}\n{}",
            root.display(),
            text(&plan["previous"]),
            self.t(
                "변경   Packages/manifest.json · dev.unitypilot.bridge 항목만",
                "Change   packages manifest · bridge entry only"
            ),
            self.t(
                "유지   공통 설치, 다른 프로젝트, 사용자 코드 및 녹화",
                "Keep   shared install, other projects, source and recordings"
            ),
            self.t("정리 대상", "Cleanup"),
            plan["remove"]
        );
        if self.yes(
            self.t("제거 미리보기", "Removal preview"),
            &description,
            self.t("이 프로젝트에서 제거", "Remove from this project"),
        ) {
            args.extend(["--confirm", text(&plan["planId"])]);
            let r = call(&self.cli, Some(root), &args)?;
            self.show(&format!(
                "{}\n{}\n{} {}",
                self.t(
                    "직접 연결 해제됨 · Unity에서 확인 대기",
                    "Detached · Unity verification pending"
                ),
                self.t(
                    "프로젝트를 다시 열고 패키지와 컴파일 결과를 확인하세요.",
                    "Reopen the project and check packages and compilation."
                ),
                self.t("정리 보류", "Retained"),
                r["retained"]
            ));
            self.verify_removal(root)?;
        }
        Ok(())
    }
    fn project(&self, root: &Path) -> Result<()> {
        let Some(p) = pick(root) else {
            return Err(self
                .t(
                    "Assets와 Packages가 있는 폴더를 선택하세요.",
                    "Select a project with Assets and Packages.",
                )
                .into());
        };
        let previous = fs::read(p.join("Packages/manifest.json"))
            .ok()
            .and_then(|b| {
                serde_json::from_slice::<Value>(b.strip_prefix(&[239, 187, 191]).unwrap_or(&b)).ok()
            });
        let dep = previous
            .as_ref()
            .and_then(|v| v["dependencies"]["dev.unitypilot.bridge"].as_str());
        let summary = format!(
            "{}\n{}",
            p.display(),
            dep.filter(|s| s.starts_with("file:"))
                .unwrap_or(if dep.is_some() { "UPM" } else { "-" })
        );
        let Some(i) = self.menu(
            self.t("프로젝트 관리", "Project"),
            &summary,
            &[
                self.t(
                    "설치 · 업데이트 · 복구 · 에디션 전환",
                    "Install · update · repair · switch edition",
                ),
                self.t("연결 테스트", "Check connection"),
                self.t("Unity 열기 및 연결 테스트", "Open Unity and test"),
                self.t("프로젝트에서 제거", "Remove from project"),
                self.t("제거 후 컴파일 확인", "Verify removal in Unity"),
            ],
        ) else {
            return Ok(());
        };
        match i {
            1 => self.test(&p, false),
            2 => {
                if !p.join("Temp/UnityLockfile").exists() {
                    unity(&p)?
                }
                self.test(&p, true)
            }
            3 => self.uninstall(&p),
            4 => self.verify_removal(&p),
            _ => {
                let Some(choice) = self.menu(
                    self.t("에디션", "Edition"),
                    &summary,
                    &[
                        self.t(
                            "Standard  ·  편집 및 게임 검증 (권장)",
                            "Standard  ·  editing and tests (recommended)",
                        ),
                        self.t(
                            "Full      ·  신뢰한 C# 코드 직접 실행",
                            "Full      ·  trusted C# execution",
                        ),
                    ],
                ) else {
                    return Ok(());
                };
                let kind = [STD, FULL][choice];
                let msg = format!(
                    "{summary}\n\n→ {kind} v{VERSION}\nPackages/manifest.json\n{}",
                    self.t(
                        "원본을 백업합니다. Git에 개인 PC 경로가 포함될 수 있으니 확인하세요.",
                        "A backup is saved. Check for machine-specific paths before committing."
                    )
                );
                if self.yes(
                    self.t("설치 확인", "Confirm install"),
                    &msg,
                    self.t("적용", "Apply"),
                ) {
                    let mut args = vec!["install", "--edition", kind];
                    if dep.is_some() {
                        args.push("--replace")
                    }
                    self.page(
                        "UnityPilot",
                        self.t(
                            "패키지 확인 및 연결 중…",
                            "Checking package and registering…",
                        ),
                    );
                    call(&self.cli, Some(&p), &args)?;
                    if self.menu(
                        self.t(
                            "등록 완료 · 연결 확인 대기",
                            "Registered · verification pending",
                        ),
                        &p.display().to_string(),
                        &[
                            self.t("Unity 실행 및 확인", "Open Unity and verify"),
                            self.t("나중에", "Later"),
                        ],
                    ) == Some(0)
                    {
                        if !p.join("Temp/UnityLockfile").exists() {
                            unity(&p)?
                        }
                        self.test(&p, true)?;
                    }
                }
                Ok(())
            }
        }
    }
    fn projects(&self) -> Result<()> {
        let installed = call(&self.cli, None, &["projects", "--installed"])?;
        let running = call(&self.cli, None, &["projects"])?;
        let mut paths = std::collections::BTreeMap::new();
        if let Ok(dir) = env::var("APPDATA") {
            let file = Path::new(&dir).join("UnityHub/projects-v1.json");
            if let Ok(data) = fs::read(file)
                && let Ok(v) = serde_json::from_slice::<Value>(&data)
                && let Some(items) = v["data"].as_object()
            {
                for item in items.values() {
                    let path = Path::new(text(&item["path"]));
                    if path.is_absolute()
                        && let Some(p) = pick(path)
                    {
                        paths.insert(p, "Hub".to_string());
                    }
                }
            }
        }
        if let Some(p) = env::current_dir().ok().and_then(|d| pick(&d)) {
            paths.insert(p, self.t("현재 프로젝트", "Current").into());
        }
        for v in installed.as_array().ok_or("Invalid registration list")? {
            let last = if v["state"] == "registered"
                && let Some(stamp) = v["lastCheckUnixMs"].as_u64()
            {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let minutes = now.saturating_sub(stamp / 1000) / 60;
                if self.ko {
                    format!(" · 마지막 확인 {minutes}분 전")
                } else {
                    format!(" · checked {minutes}m ago")
                }
            } else {
                String::new()
            };
            paths.insert(
                PathBuf::from(text(&v["path"])),
                format!(
                    "{} {} · {}{last}",
                    text(&v["edition"]),
                    text(&v["version"]),
                    match text(&v["state"]) {
                        "registered" => self.t("등록됨", "Registered"),
                        "resolution_pending" => self.t("패키지 확인 필요", "Check packages"),
                        "removed_pending" | "unlinked" =>
                            self.t("제거 확인 대기", "Verify removal"),
                        "removed_verified" => self.t("제거 확인됨", "Removal verified"),
                        "changed" => self.t("연결 변경됨", "Changed"),
                        "unresolved" => self.t("경로 확인 필요", "Check path"),
                        s => s,
                    }
                ),
            );
        }
        for v in running.as_array().ok_or("Invalid instance list")? {
            if v["online"] == true {
                paths.insert(
                    PathBuf::from(text(&v["path"])),
                    self.t("브리지 응답", "Bridge online").into(),
                );
            }
        }
        let mut choices = vec![
            self.t(
                "+ 프로젝트 경로 입력 또는 폴더 끌어놓기",
                "+ Type or drop project folder",
            )
            .to_string(),
        ];
        choices.extend(
            paths
                .iter()
                .map(|(p, status)| format!("{status}    {}", p.display())),
        );
        let Some(i) = self.menu(
            self.t("프로젝트", "Projects"),
            "",
            &choices.iter().map(String::as_str).collect::<Vec<_>>(),
        ) else {
            return Ok(());
        };
        if i == 0 {
            print!("\n  {} > ", self.t("폴더 경로", "Folder"));
            io::stdout().flush().map_err(io_error)?;
            let mut line = String::new();
            io::stdin().read_line(&mut line).map_err(io_error)?;
            let path = line.trim().trim_matches(['"', '\'']);
            if !path.is_empty() {
                self.project(Path::new(path))?
            }
            Ok(())
        } else {
            self.project(paths.keys().nth(i - 1).unwrap())
        }
    }
    fn setup(&mut self, exe: &Path, bundle: Option<&Bundle>) -> Result<()> {
        let mut skill = true;
        let mut shortcut = true;
        let codex = env::var_os("PATH").is_some_and(|path| {
            env::split_paths(&path).any(|p| {
                ["codex.exe", "codex.cmd"]
                    .iter()
                    .any(|name| p.join(name).is_file())
            })
        });
        loop {
            let desc = format!(
                "{}\nCodex CLI · {}\n{}",
                user_home()?.display(),
                if codex {
                    self.t("경로 발견", "Found")
                } else {
                    self.t(
                        "PATH에서 찾지 못함 · 나중에 설치 가능",
                        "Not on PATH · optional",
                    )
                },
                self.t(
                    "현재 사용자 전용 · 프로젝트 및 PATH 변경 없음",
                    "Current user only · projects and PATH stay unchanged"
                )
            );
            let sk = format!("[{}] Codex Skill", if skill { "x" } else { " " });
            let link = format!(
                "[{}] {}",
                if shortcut { "x" } else { " " },
                self.t("시작 메뉴 바로가기", "Start menu shortcut")
            );
            match self.menu(
                self.t("사용자 설치", "User setup"),
                &desc,
                &[self.t("설치 / 복구", "Install / repair"), &sk, &link],
            ) {
                Some(0) => break,
                Some(1) => skill = !skill,
                Some(2) => shortcut = !shortcut,
                _ => return Ok(()),
            }
        }
        self.page(
            "UnityPilot",
            self.t("CLI 및 패키지 설치 중…", "Installing CLI and packages…"),
        );
        let installed = deploy(exe, bundle, skill, shortcut)?;
        self.cli = user_home()?.join(CLI);
        self.show(&format!(
            "✓ {}   v{VERSION}\n{}\nCodex Skill   {}",
            self.t("사용자 설치 완료", "Installed"),
            text(&installed["cli"]),
            text(&installed["skill"])
        ));
        Ok(())
    }
    fn remove_user(&self, external: &Path) -> Result<bool> {
        let plan = call(external, None, &["uninstall", "--global", "--dry-run"])?;
        if plan["canRemove"] != true {
            self.show(&format!(
                "{}\n{}",
                self.t(
                    "연결된 프로젝트 또는 확인할 경로가 남아 있습니다.",
                    "Review the remaining installations first."
                ),
                plan["blockedBy"]
            ));
            return Ok(false);
        }
        let desc=format!("{}\n{} {}\n{} {}\n{}",user_home()?.display(),self.t("제거할 파일","Files to remove"),plan["fileCount"],
            self.t("보존","Keep"),plan["preserve"],self.t("등록하지 않은 프로젝트도 이 경로를 쓰는지 확인하세요. 백업과 사용자 데이터는 유지됩니다.","Check unregistered projects before removal. Backups and user data stay."));
        if self.yes(
            self.t("사용자 설치 제거", "Remove user installation"),
            &desc,
            self.t("제거", "Remove"),
        ) {
            if external.parent() == Some(user_home()?.as_path()) {
                self.show(self.t("실행 중인 파일을 지우려면 다운로드한 Setup.exe에서 사용자 설치 제거를 선택하세요.","Run the downloaded Setup and select Remove to free the running executables."));
                return Ok(false);
            }
            call(
                external,
                None,
                &["uninstall", "--global", "--confirm", text(&plan["planId"])],
            )?;
            self.show(self.t("관리 파일을 제거했습니다.", "Managed files removed."));
            return Ok(true);
        }
        Ok(false)
    }
}

fn run() -> Result<()> {
    let exe = env::current_exe().map_err(io_error)?;
    let args = env::args().skip(1).collect::<Vec<_>>();
    let bundled = Bundle::extract(&exe)?;
    let bundle = bundled.as_ref();
    if bundle.is_none()
        && exe
            .file_name()
            .is_none_or(|n| !n.eq_ignore_ascii_case("unitypilot-manager.exe"))
    {
        return Err("Missing installer payload. Download UnityPilot-Setup.exe again.".into());
    }
    if args == ["--check-bundle"] {
        if bundle.is_none() {
            return Err("No payload".into());
        }
        println!("{}", json!({"ok":true,"version":VERSION}));
        return Ok(());
    }
    if args == ["--install-global"] || args == ["--install-global", "--codex"] {
        println!("{}", deploy(&exe, bundle, args.len() == 2, false)?);
        return Ok(());
    }
    let selected = match args.as_slice() {
        [] => None,
        [flag, path] if flag == "--project" => Some(PathBuf::from(path)),
        _ => {
            return Err(
                "Use Setup interactively, --check-bundle, or --install-global [--codex]".into(),
            );
        }
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(
            "This menu needs an interactive terminal. Use unitypilot.exe --help for automation."
                .into(),
        );
    }
    let _terminal = term::Mode::start();
    let external = bundle.map_or_else(
        || exe.with_file_name(CLI),
        |tmp| tmp.0.join("standard").join(CLI),
    );
    let installed = user_home()?.join(CLI);
    let mut ui = Ui {
        ko: true,
        cli: if installed.is_file() {
            installed
        } else {
            external.clone()
        },
    };
    let Some(lang) = ui.menu("Language / 언어", "", &["한국어", "English"]) else {
        return Ok(());
    };
    ui.ko = lang == 0;
    if let Some(p) = selected
        && let Err(e) = ui.project(&p)
    {
        ui.error(&e)
    }
    if !user_home()?.join(CLI).exists() {
        if let Err(e) = ui.setup(&exe, bundle) {
            ui.error(&e);
        }
        if !user_home()?.join(CLI).exists() {
            return Ok(());
        }
    }
    loop {
        let desc = ui.t("사용자 CLI 설치됨", "User CLI installed");
        let action = match ui.menu(
            "UnityPilot",
            desc,
            &[
                ui.t(
                    "프로젝트 추가 · 관리 · 연결 확인",
                    "Projects · add, manage, check",
                ),
                ui.t(
                    "사용자 설치 · 업데이트 · 복구",
                    "User setup · update · repair",
                ),
                ui.t("사용자 설치 제거", "Remove user install"),
                ui.t("사용 가이드", "Guide"),
                ui.t("종료", "Exit"),
            ],
        ) {
            Some(0) => ui.projects(),
            Some(1) => ui.setup(&exe, bundle),
            Some(2) => match ui.remove_user(&external) {
                Ok(true) => break,
                Ok(false) => continue,
                Err(e) => Err(e),
            },
            Some(3) => {
                ui.show(ui.t("Unity 프로젝트를 닫고 추가한 다음 다시 여세요.\n연결 확인 후 새 Codex 세션에서 다음을 요청하세요.\n\n$unitypilot 으로 이 프로젝트 상태를 확인해 줘.","Close the project before installation, reopen it and test the connection.\nIn a new Codex session try:\n\n$unitypilot check this project's status."));
                continue;
            }
            _ => break,
        };
        if let Err(e) = action {
            ui.error(&e)
        }
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", json!({"ok":false,"error":e}));
            ExitCode::FAILURE
        }
    }
}
