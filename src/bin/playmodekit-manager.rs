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
const CLI: &str = "playmodekit.exe";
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
        .map(|p| p.join("Programs").join("PlayModeKit"))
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
            "PlayModeKit-{}-{}",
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
    if main == user_home()?.join(CLI) {
        let system = call(&main, None, &["projects", "--discover"])?;
        let active = &system["system"]["editions"];
        if active[STD] != VERSION && active[FULL] == VERSION {
            args.extend(["--edition", FULL]);
        }
    }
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
#[path = "manager/dashboard.rs"]
mod dashboard;
#[path = "manager/preferences.rs"]
mod preferences;
#[path = "../team.rs"]
mod team;
#[path = "manager/terminal.rs"]
mod term;
#[path = "manager/view.rs"]
mod view;
use term::Key;
use view::{Cursor, Row, Screen, Tone::*};

fn items(v: &Value) -> String {
    match v.as_array() {
        Some(arr) if arr.is_empty() => "—".into(),
        Some(arr) => arr
            .iter()
            .map(|v| {
                format!(
                    "• {}",
                    v.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_string())
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        None => v.to_string(),
    }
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
    probe: PathBuf,
    color: bool,
    bundled: bool,
}
impl Ui {
    fn t<'a>(&self, kr: &'a str, en: &'a str) -> &'a str {
        if self.ko { kr } else { en }
    }
    fn page(&self, title: &str, desc: &str) {
        let mut frame = Screen::new(title).with_text(desc);
        frame.footer(self.t("처리 중…", "Working…"));
        self.draw(&frame, &mut Cursor::default());
    }
    fn menu(&self, title: &str, desc: &str, choices: &[&str]) -> Option<usize> {
        let mut frame = Screen::new(title).with_text(desc);
        for choice in choices {
            frame.push(Row::new(choice));
        }
        self.choose(&frame, &mut Cursor::default())
    }
    fn working<T: Send>(
        &self,
        title: &str,
        desc: &str,
        run: impl FnOnce() -> Result<T> + Send,
    ) -> Result<T> {
        thread::scope(|scope| {
            let task = scope.spawn(run);
            let start = Instant::now();
            let mut frame = Screen::new(title).with_text(desc);
            let steps = ['◐', '◓', '◑', '◒'];
            while !task.is_finished() {
                let t = start.elapsed();
                frame.footer(&format!(
                    "{}  {}  ·  {}s",
                    steps[(t.as_millis() / 120) as usize % 4],
                    self.t("처리 중", "Working"),
                    t.as_secs()
                ));
                self.draw(&frame, &mut Cursor::default());
                thread::sleep(Duration::from_millis(120));
            }
            task.join().map_err(|_| "Task interrupted")?
        })
    }
    fn show(&self, msg: &str) {
        self.menu("PlayModeKit", msg, &[self.t("확인", "OK")]);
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
    fn test(&self, root: &Path, mut wait: bool) -> Result<()> {
        loop {
            let start = Instant::now();
            let response = loop {
                let mut frame = Screen::new(self.t("연결 진단", "Connection diagnostics"))
                    .with_text(root.display().to_string());
                frame.row(
                    Row::new(self.t("에디터 응답 대기", "Waiting for the Editor"))
                        .tag(format!("{} s", start.elapsed().as_secs()), Iris),
                );
                frame.footer(self.t("Esc  돌아가기", "Esc  Back"));
                self.draw(&frame, &mut Cursor::default());
                match call(&self.cli, Some(root), &["health", "--check"]) {
                    Err(e)
                        if wait
                            && start.elapsed().as_secs() < 120
                            && !e.starts_with("incompatible") =>
                    {
                        for _ in 0..10 {
                            if term::pending() && term::key() == Key::Back {
                                return Ok(());
                            }
                            thread::sleep(Duration::from_millis(100));
                        }
                    }
                    other => break other,
                }
            };
            let data = self.scan(Some(root))?;
            let p = &data["projects"][0];
            let mut screen = Screen::new(self.t("연결 진단", "Connection diagnostics"));
            self.status(&mut screen, &data["system"], false);
            if let Ok(h) = &response
                && h["verified"] == true
            {
                screen.title = self
                    .t("✓  실시간 연결 확인", "✓  Connection verified")
                    .into();
                screen.row(
                    Row::new(dashboard::name(root)).tag(format!("{} ms", h["roundTripMs"]), Mint),
                );
                screen.row(
                    Row::new(format!("Unity {}", text(&h["unity"])))
                        .tag(format!("PID {}", h["pid"]), Dim),
                );
                screen.row(
                    Row::new(format!(
                        "{}  {}",
                        text(&h["edition"]),
                        text(&h["bridgeVersion"])
                    ))
                    .tag(format!("{} tools", h["toolCount"]), Iris),
                );
                screen.row(
                    Row::new(self.t("인증 · 메인 스레드", "Auth · main thread"))
                        .tag(self.t("응답 확인", "Verified"), Mint),
                );
                let skill = if data["system"]["skill"]["state"] == "installed" {
                    self.t(
                        "새 Codex 세션에서 $playmodekit 으로 이 프로젝트 상태를 확인해 줘",
                        "In a new Codex session try $playmodekit check this project.",
                    )
                } else {
                    self.t(
                        "Codex 스킬은 글로벌 설정에서 확인하세요.",
                        "Check the Codex skill in User setup.",
                    )
                };
                screen.body = format!("{}\n\n{skill}", text(&h["path"]));
                screen.push(Row::new(self.t("확인", "OK")));
                self.choose(&screen, &mut Cursor::default());
                return Ok(());
            }
            let reason = response.err().unwrap_or_else(|| "unverified".into());
            let tip = if reason.starts_with("incompatible") || p["mismatch"] == true {
                self.t(
                    "저장 후 Unity를 다시 여세요. CLI와 패키지 버전이 다르면 해당 버전을 맞추세요.",
                    "Save and reopen Unity. Check that the CLI and bridge releases match.",
                )
            } else if reason.starts_with("busy") {
                self.t(
                    "컴파일 완료 후 열린 대화상자를 닫고 다시 검사하세요.",
                    "Wait for compilation and close any pending Editor dialog.",
                )
            } else if p["upmSource"] == "git" {
                self.t(
                    "Git 설치와 Unity의 패키지 해석 결과를 확인하세요.",
                    "Check Git on PATH and package resolution in Unity.",
                )
            } else {
                self.t("대상 프로젝트에서 Tools → PlayModeKit을 확인하고 컴파일 완료 후 다시 검사하세요.","Check Tools → PlayModeKit in the target project and retry after compilation.")
            };
            screen.row(
                Row::new(self.t("메인 스레드", "Main thread"))
                    .tag(self.t("미확인", "Not verified"), Rose),
            );
            screen.body = format!("{}\n{tip}\n\n{reason}", root.display());
            screen.push(Row::new(self.t("다시 검사", "Retry")));
            screen.push(Row::new(self.t("돌아가기", "Back")));
            if self.choose(&screen, &mut Cursor::default()) != Some(0) {
                return Ok(());
            }
            wait = false;
        }
    }

    fn verify_removal(&self, root: &Path) -> Result<()> {
        if self.yes("PlayModeKit",&format!("{}\n{}",root.display(), self.t("신뢰하는 프로젝트에서만 실행하세요. Unity가 배치 모드로 프로젝트를 열고 패키지와 컴파일을 확인합니다.","Only for trusted projects. Unity will open this project in batch mode to check packages and compilation.")),self.t("Unity에서 확인","Verify in Unity")) {
            let result=self.working("PlayModeKit",self.t("패키지 및 컴파일 확인 중…","Checking package resolution and compilation…"),
            ||call(&self.cli,Some(root),&["uninstall","--verify"]))?;
            self.show(&format!("✓ {}\n{}",self.t("제거 확인 · Unity 컴파일 성공","Removal verified · Unity compilation passed"),text(&result["log"])));
        }
        Ok(())
    }
    fn uninstall(&self, root: &Path, restore: bool) -> Result<()> {
        let Some(option) = (if restore {
            Some(2)
        } else {
            self.menu(
                self.t("프로젝트에서 제거", "Remove from this project"),
                &root.display().to_string(),
                &[
                    self.t("검사 · 기존 복구본 보존", "Preview · keep previous backups"),
                    self.t(
                        "검사 · 기존 관리 백업도 정리",
                        "Preview · also clean previous managed backups",
                    ),
                ],
            )
        }) else {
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
                    "PlayModeKit",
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
                items(&plan["references"])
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
            if self.yes("PlayModeKit", &desc, self.t("복원", "Restore")) {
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
            items(&plan["remove"])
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
                items(&r["retained"])
            ));
            self.verify_removal(root)?;
        }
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
                items(&plan["blockedBy"])
            ));
            return Ok(false);
        }
        let desc=format!("{}\n{} {}\n{} {}\n{}",user_home()?.display(),self.t("제거할 파일","Files to remove"),plan["fileCount"],
            self.t("보존","Keep"),items(&plan["preserve"]),self.t("등록하지 않은 프로젝트도 이 경로를 쓰는지 확인하세요. 백업과 사용자 데이터는 유지됩니다.","Check unregistered projects before removal. Backups and user data stay."));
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
            .is_none_or(|n| !n.eq_ignore_ascii_case("playmodekit-manager.exe"))
    {
        return Err("Missing installer payload. Download PlayModeKit-Setup.exe again.".into());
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
            "This menu needs an interactive terminal. Use playmodekit.exe --help for automation."
                .into(),
        );
    }
    let _terminal = term::Mode::start()?;
    let probe = bundle.map_or_else(|| exe.with_file_name(CLI), |tmp| tmp.0.join(STD).join(CLI));
    let mut ui = Ui {
        ko: true,
        cli: user_home()?.join(CLI),
        probe,
        color: env::var_os("NO_COLOR").is_none(),
        bundled: bundle.is_some(),
    };
    ui.run_menu(&exe, bundle, selected)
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
