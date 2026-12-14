//! Dashboard state and interaction. The CLI owns discovery, validation and writes.
use super::*;
use view::Tone;

pub(super) fn kind(v: &Value) -> &'static str {
    match v.as_str() {
        Some(EXTENDED | "full") => "Extended",
        Some(CORE | "standard") => "Core",
        _ => "—",
    }
}
pub(super) fn name(path: &Path) -> &str {
    path.file_name().and_then(|s| s.to_str()).unwrap_or("Unity")
}
fn pasted_project(buf: &str) -> Option<PathBuf> {
    let typed = buf
        .trim()
        .trim_start_matches('&')
        .trim()
        .trim_matches(['"', '\'']);
    if typed.is_empty() {
        None
    } else {
        pick(Path::new(typed))
    }
}
fn older(version: &str) -> bool {
    semver::Version::parse(version).is_ok_and(|v| {
        v.cmp_precedence(&semver::Version::parse(VERSION).unwrap())
            .is_lt()
    })
}
fn delta(current: &Value) -> String {
    match current.as_str() {
        Some(v) if older(v) => format!("{v} → {VERSION}"),
        Some(v) => v.to_owned(),
        _ => VERSION.into(),
    }
}
fn rows(data: &Value) -> &[Value] {
    data["projects"].as_array().map_or(&[], Vec::as_slice)
}

impl Ui {
    pub(super) fn scan(&self, project: Option<&Path>) -> Result<Value> {
        call(&self.probe, project, &["projects", "--discover"])
    }
    pub(super) fn status(&self, s: &mut Screen, system: &Value, setup: bool) {
        let ver = &system["cliVersion"];
        let (tag, tone) = if ver == VERSION {
            (VERSION.to_owned(), Mint)
        } else if ver.is_string() {
            (delta(ver), Gold)
        } else if system["cliPresent"] == true {
            (self.t("확인 필요", "Review files").into(), Rose)
        } else if setup {
            (VERSION.into(), Iris)
        } else {
            (self.t("미설치", "Not installed").into(), Dim)
        };
        s.row(Row::new(self.t("글로벌 CLI", "User CLI")).tag(tag, tone));
        let skill = &system["skill"];
        let (label, tone) = match text(&skill["state"]) {
            "installed" if ver == VERSION => (self.t("연결됨", "Linked"), Mint),
            "other_cli" => (self.t("다른 CLI", "Other CLI"), Gold),
            "custom" | "modified" => (self.t("사용자 파일 유지", "Custom · kept"), Rose),
            "broken" => (self.t("경로 확인", "Check path"), Rose),
            "missing" => (self.t("미설치", "Not installed"), Dim),
            _ => (self.t("업데이트 가능", "Update available"), Gold),
        };
        let v = &skill["version"];
        let label = if v.is_string() {
            format!(
                "{label}  {}",
                if setup && system["canRegisterSkill"] == true {
                    delta(v)
                } else {
                    text(v).to_owned()
                }
            )
        } else {
            label.to_owned()
        };
        s.row(Row::new("Codex Skill").tag(label, tone));
    }
    fn setup(&self, exe: &Path, bundle: Option<&Bundle>, system: &Value) -> Result<bool> {
        let allowed = system["canRegisterSkill"] == true;
        let updating = system["cliPresent"] == true;
        let (mut codex, mut shortcut) = (allowed, true);
        let mut cur = Cursor::default();
        let title = if updating {
            self.t("글로벌 업데이트 · 복구", "Update or repair")
        } else {
            self.t("사용자 설치", "User setup")
        };
        let tick = |on: bool| if on { "[x]" } else { "[ ]" };
        loop {
            let mut s = Screen::new(title);
            self.status(&mut s, system, codex);
            for old in system["previousInstalls"].as_array().into_iter().flatten() {
                let v = text(&old["version"]);
                s.row(Row::new(text(&old["name"])).tag(
                    format!("{}  {v}", self.t("기존 설치 유지", "Kept separately")),
                    Dim,
                ));
            }
            s.row(Row::new(self.t("설치 위치", "Location")).tag(
                view::tail(
                    &user_home()?.display().to_string(),
                    term::size().0.clamp(32, 84) - 23,
                ),
                Dim,
            ));
            s.body = self
                .t(
                    "프로젝트별 패키지는 그대로 유지됩니다.",
                    "Each project keeps its current package.",
                )
                .into();
            if system["legacySkill"] == true && codex {
                s.body.push_str(self.t(
                    "\n기존 스킬은 유지됩니다. 새 세션에서 사용할 스킬은 $rave 입니다.",
                    "\nKeep the old skill. Use $rave in a new session.",
                ));
            }
            s.push(
                Row::new(if updating {
                    self.t("선택한 항목 적용", "Apply changes")
                } else {
                    self.t("설치 시작", "Install for this user")
                })
                .tag(
                    if bundle.is_some() {
                        "Core + Extended"
                    } else {
                        "CLI"
                    },
                    Mint,
                )
                .hint(self.t(
                    "설치가 끝나면 프로젝트를 선택하세요.",
                    "Choose a project once setup finishes.",
                )),
            );
            if allowed {
                s.push(
                    Row::new(format!("{}  Codex Skill", tick(codex))).hint(self.t(
                        "새 Codex 세션에서 $rave 사용",
                        "Use $rave in a new Codex session",
                    )),
                );
            } else {
                s.body.push_str(self.t(
                    "\n기존 Codex 스킬은 덮어쓰지 않습니다.",
                    "\nThe existing Codex skill will be preserved.",
                ));
            }
            s.push(
                Row::new(format!(
                    "{}  {}",
                    tick(shortcut),
                    self.t("시작 메뉴 바로가기", "Start menu shortcut")
                ))
                .hint(self.t("시작 메뉴에서 RAVE 검색", "Search for RAVE in Start")),
            );
            s.footer(self.t(
                "↑↓ 이동   Space 전환   Enter 선택   Esc 취소",
                "↑↓ Move   Space Toggle   Enter Select   Esc Back",
            ));
            self.draw(&s, &mut cur);
            match term::key() {
                Key::Back | Key::Left => return Ok(false),
                Key::Enter | Key::Right if cur.at == 0 => break,
                Key::Char(' ') | Key::Enter | Key::Right if cur.at > 0 => {
                    if allowed && cur.at == 1 {
                        codex = !codex;
                    } else {
                        shortcut = !shortcut;
                    }
                }
                key => cur.step(key, s.choices.len()),
            }
        }
        let after = self.working(
            title,
            self.t(
                "CLI와 패키지를 설치하고 파일을 확인하고 있습니다…",
                "Installing and checking the CLI and packages…",
            ),
            || {
                deploy(exe, bundle, codex, shortcut)?;
                self.scan(None)
            },
        )?;
        let check = &after["system"];
        if check["cliVersion"] != VERSION
            || (codex && check["skill"]["state"] != "installed")
            || (bundle.is_some()
                && [CORE, EXTENDED]
                    .iter()
                    .any(|k| check["editions"][*k] != VERSION))
        {
            return Err("Installation incomplete. Run Setup to repair.".into());
        }
        preferences::remember(self.ko, None);
        for p in rows(&after) {
            if p["online"] == true && p["source"] == "local" && p["managed"] != true {
                preferences::remember(self.ko, Some(Path::new(text(&p["path"]))));
            }
        }
        let mut s = Screen::new(self.t("✓  설치 완료", "✓  Installed"));
        self.status(&mut s, check, false);
        s.body = self
            .t(
                "다음 단계에서 프로젝트를 선택해 브리지를 설치하거나 업데이트하세요.",
                "Select a project to install or update its bridge.",
            )
            .into();
        s.push(Row::new(self.t("프로젝트 보기", "View projects")).tag("Enter", Mint));
        self.choose(&s, &mut Cursor::default());
        Ok(true)
    }

    fn version(&self, row: &Value) -> (String, Tone) {
        let ver = &row["version"];
        let s = text(&row["state"]);
        if s == "stale_record" {
            return (
                self.t("패키지 없음 · 기록 남음", "Missing · record kept")
                    .into(),
                Gold,
            );
        }
        if s == "external" {
            let origin = match (text(&row["source"]), text(&row["upmSource"])) {
                ("embedded", _) => "Embedded",
                (_, "git") => "Git",
                _ => "UPM",
            };
            let version = if row["runningVersion"].is_string() {
                format!(
                    "{} {}",
                    kind(&row["runningEdition"]),
                    text(&row["runningVersion"])
                )
            } else if ver.is_string() {
                text(ver).to_owned()
            } else if let Some(pin) = row["requestedVersion"].as_str() {
                format!("#{pin}")
            } else {
                self.t("Unity 관리", "Unity managed").into()
            };
            return (format!("{origin}  {version}"), Iris);
        }
        if matches!(
            s,
            "broken" | "unresolved" | "interrupted" | "changed" | "invalid_record"
        ) {
            return (self.t("경로 확인", "Check path").into(), Rose);
        }
        if s == "unknown" {
            return (self.t("버전 확인", "Check version").into(), Gold);
        }
        if ver.is_null() {
            return (
                match s {
                    "removed_verified" => self.t("제거 확인됨", "Removed"),
                    "removed_pending" | "resolution_pending" | "unlinked" => {
                        self.t("제거 확인 대기", "Verify removal")
                    }
                    _ => self.t("미설치", "Not installed"),
                }
                .into(),
                Dim,
            );
        }
        let mut value = format!("{}  {}", kind(&row["edition"]), text(ver));
        if older(text(ver)) && (self.bundled || row["targetVersion"] == VERSION) {
            value.push_str(&format!(" → {VERSION}"));
            return (value, Gold);
        }
        (
            value,
            if row["managed"] == true && ver == VERSION {
                Mint
            } else {
                Gold
            },
        )
    }

    fn connection(&self, p: &Value) -> &str {
        if p["mismatch"] == true {
            self.t("재시작 필요", "Reload")
        } else if p["online"] == true {
            self.t("에디터 감지", "Detected")
        } else if p["open"] == true {
            self.t("열림", "Open")
        } else {
            self.t("닫힘", "Closed")
        }
    }
    fn path_input(&self) -> Option<PathBuf> {
        let mut buf = String::new();
        loop {
            let mut s = Screen::new(self.t("프로젝트 추가", "Add a project")).with_text(self.t(
                "Unity 프로젝트 폴더를 끌어놓거나 경로를 붙여넣으세요.",
                "Drop a Unity project folder here or paste its path.",
            ));
            let path = pasted_project(&buf);
            let w = term::size().0.clamp(24, 88) - 15;
            s.push(
                Row::new(format!("{}▏", view::tail(&buf, w))).hint(if let Some(p) = &path {
                    format!("✓  {}", p.display())
                } else {
                    self.t(
                        "Assets · Packages · ProjectSettings 폴더 필요",
                        "Needs Assets, Packages and ProjectSettings",
                    )
                    .to_owned()
                }),
            );
            s.footer(self.t("Enter 열기    Esc 취소", "Enter Open    Esc Cancel"));
            self.draw(&s, &mut Cursor::default());
            // Coalesce paste events. Resolve once per batch, not per character.
            loop {
                match term::key() {
                    Key::Enter => {
                        if let Some(p) = pasted_project(&buf) {
                            return Some(p);
                        }
                        break;
                    }
                    Key::Back => return None,
                    Key::Delete => {
                        buf.pop();
                    }
                    Key::Char(ch) if buf.len() < 32768 => buf.push(ch),
                    _ => (),
                }
                if !term::pending() {
                    break;
                }
            }
        }
    }

    fn install_project(
        &self,
        root: &Path,
        p: &Value,
        system: &Value,
        update: bool,
        reinstall: Option<&str>,
    ) -> Result<()> {
        let old = &p["edition"];
        let edition = if let Some(selected) = reinstall {
            selected
        } else if update {
            text(old)
        } else {
            let fresh = p["source"].is_null();
            let mut screen = Screen::new(if fresh {
                self.t("프로젝트 설치 방식", "Project setup")
            } else {
                self.t("에디션 선택", "Choose edition")
            });
            let mut kinds = Vec::new();
            for (id, label, tag, hint, tone) in [
                (
                    CORE,
                    if fresh {
                        self.t("개인 프로젝트", "Personal project")
                    } else {
                        "Core"
                    },
                    self.t("Core · 권장", "Core · recommended"),
                    self.t(
                        "오프라인 설치 · 이 PC의 절대 경로를 사용합니다.",
                        "Offline · uses an absolute path on this PC.",
                    ),
                    Mint,
                ),
                (
                    "git",
                    self.t("팀 프로젝트", "Team project"),
                    "Core · Git",
                    self.t(
                        "버전 태그 고정 · 팀원 모두 Git이 필요합니다.",
                        "Pinned release · requires Git for each teammate.",
                    ),
                    Iris,
                ),
                (
                    EXTENDED,
                    if fresh {
                        self.t("개인 프로젝트 · C# 실행", "Personal · C# execution")
                    } else {
                        "Extended"
                    },
                    "Extended",
                    self.t(
                        "신뢰하는 코드만 실행하세요. 이 PC의 절대 경로를 사용합니다.",
                        "Trusted code only · uses an absolute path on this PC.",
                    ),
                    Gold,
                ),
            ] {
                if (id == "git" && fresh) || (id != "git" && system["editions"][id] == VERSION) {
                    kinds.push(id);
                    screen.push(Row::new(label).tag(tag, tone).hint(hint));
                }
            }
            if kinds.is_empty() {
                return Err("Run RAVE-Setup.exe".into());
            }
            let mut cur = Cursor {
                at: kinds.iter().position(|k| old == *k).unwrap_or(0),
                ..Cursor::default()
            };
            let Some(index) = self.choose(&screen, &mut cur) else {
                return Ok(());
            };
            kinds[index]
        };
        let action = if reinstall.is_some() {
            self.t("다시 설치", "Reinstall")
        } else if update {
            self.t("업데이트", "Update")
        } else {
            self.t("적용", "Apply")
        };
        let to = if edition == EXTENDED {
            "Extended"
        } else {
            "Core"
        };
        let from = if p["version"].is_string() {
            format!("{} {}  →  ", kind(old), text(&p["version"]))
        } else {
            String::new()
        };
        let msg = if reinstall.is_some() {
            let warning = if edition == EXTENDED {
                self.t(
                    "\nExtended는 에디터에서 C# 코드를 실행할 수 있습니다. 신뢰하는 코드만 사용하세요.",
                    "\nExtended can execute C# in the Editor. Only run trusted code.",
                )
            } else {
                ""
            };
            format!("{}\n{to} {VERSION}\n\n{}{warning}",root.display(),
                self.t("현재 manifest를 백업하고 이 PC의 로컬 경로로 다시 연결합니다. 팀 저장소에 이 경로를 커밋하지 마세요.",
                "Back up the current manifest and reconnect using a local path. Keep this path out of team commits."))
        } else if edition == "git" {
            format!("{}\nCore  {VERSION}  ·  Git\n{}\n\n{}",root.display(),team::url(),
                self.t("manifest에 공유 주소를 기록합니다. Unity에서 Git으로 내려받은 후 연결을 확인하세요.",
                "Write the shared URL to the manifest. Let Unity fetch it with Git, then check the connection."))
        } else {
            format!("{}\n{from}{to} {VERSION}\n\n{}",root.display(),self.t(
            "manifest에 이 PC의 절대 경로를 기록합니다. 팀 저장소에 공유하지 마세요. 원본은 프로젝트 밖에 백업합니다.",
            "Writes a path specific to this PC. Keep it out of shared commits. The original is backed up outside the project."))
        };
        if !self.yes(name(root), &msg, action) {
            return Ok(());
        }
        let mut args = vec!["install", "--expect", text(&p["revision"])];
        if update {
            args.push("--update")
        } else if edition == "git" {
            args.push("--team");
        } else {
            args.extend(["--edition", edition]);
            if p["source"] == "local" {
                args.push("--replace")
            }
        }
        self.page(action, &format!("{to} {VERSION}"));
        let applied = call(&self.cli, Some(root), &args)?;
        let check = self.scan(Some(root))?;
        let now = &check["projects"][0];
        if edition == "git" {
            if now["upmSource"] != "git"
                || now["requestedVersion"] != VERSION
                || applied["package"] != team::url()
            {
                return Err("Check the Git dependency and recovery copy.".into());
            }
        } else if now["edition"] != edition || now["version"] != VERSION {
            return Err("Check the package version and recovery copy.".into());
        }
        let mut s = Screen::new(if edition == "git" {
            self.t(
                "✓  Git 주소 저장 · Unity에서 확인 대기",
                "✓  Git URL saved · check in Unity",
            )
        } else if applied["manifestChanged"] == true {
            self.t("✓  패키지 연결 변경 완료", "✓  Package updated")
        } else {
            self.t("✓  이미 설치됨", "✓  Already installed")
        });
        s.row(Row::new(name(root)).tag(format!("{to} {VERSION}"), Mint));
        s.body = self
            .t(
                "Unity에서 프로젝트를 다시 열면 컴파일 후 연결을 확인할 수 있습니다.",
                "Reopen in Unity and let compilation finish to verify the connection.",
            )
            .into();
        if let Some(backup) = applied["backup"].as_str() {
            s.body
                .push_str(&format!("\n\n{}  {backup}", self.t("복구본", "Backup")));
        }
        s.push(Row::new(self.t("나중에 확인", "Check later")));
        s.push(Row::new(
            self.t("Unity 열고 연결 확인", "Open Unity and check"),
        ));
        if self.choose(&s, &mut Cursor::default()) == Some(1) {
            unity(root)?;
            self.test(root, true)?;
        }
        Ok(())
    }

    fn register(&self, root: &Path, p: &Value) -> Result<()> {
        let mut args = vec!["install", "--register", "--expect", text(&p["revision"])];
        let (label, review) = if let Some(old) = p["movedFrom"].as_str() {
            args.extend(["--from", old]);
            (
                self.t("설치 기록 이전", "Transfer record"),
                format!("{old}\n→ {}", root.display()),
            )
        } else {
            (
                self.t("관리 목록에 등록", "Register existing package"),
                root.display().to_string(),
            )
        };
        let msg = format!(
            "{review}\n{} {}\n\n{}",
            kind(&p["edition"]),
            text(&p["version"]),
            self.t(
                "설치 기록만 저장합니다. 프로젝트 파일과 원본 백업은 유지합니다.",
                "Only save the installation record. Keep project files and existing backups."
            )
        );
        if self.yes(label, &msg, label) {
            call(&self.cli, Some(root), &args)?;
            self.show(self.t("설치 기록을 저장했습니다.", "Installation record saved."));
        }
        Ok(())
    }

    fn forget_record(&self, root: &Path, p: &Value) -> Result<()> {
        let preview = call(
            &self.cli,
            Some(root),
            &["uninstall", "--forget", "--dry-run"],
        )?;
        if preview["scope"] != "record"
            || preview["revision"] != p["revision"]
            || !preview["planId"].is_string()
        {
            return Err(self
                .t(
                    "기록이 바뀌었습니다. 새로고침하세요.",
                    "Record changed. Refresh and review.",
                )
                .into());
        }
        let title = self.t("이전 설치 기록만 정리", "Archive old record");
        let msg=format!("{}\n{} {}\n\n{}",root.display(),kind(&preview["edition"]),text(&preview["version"]),
            self.t("이전 기록을 보관 폴더로 옮깁니다. 프로젝트, 설치 파일, 백업은 그대로 둡니다.",
            "Move the old record to the archive. Project files, installed tools and backups stay in place."));
        if self.yes(title, &msg, self.t("기록 정리", "Archive")) {
            let result = call(
                &self.cli,
                Some(root),
                &[
                    "uninstall",
                    "--forget",
                    "--confirm",
                    text(&preview["planId"]),
                ],
            )?;
            self.show(&format!(
                "{}\n{}",
                self.t("이전 기록을 보관했습니다.", "Old record archived."),
                text(&result["archived"])
            ));
        }
        Ok(())
    }

    fn project(&self, root: &Path, exe: &Path, bundle: Option<&Bundle>) -> Result<()> {
        enum Action {
            Setup,
            Register,
            Reinstall(&'static str),
            Forget,
            Details,
            Install,
            Update,
            Restore,
            Remove,
            Verify,
            Health,
            Open,
            Refresh,
        }
        use Action::*;
        let mut cur = Cursor::default();
        let mut first = true;
        loop {
            let data = self.scan(Some(root))?;
            let sys = &data["system"];
            let p = &data["projects"][0];
            if p.is_null() {
                return Err("Project missing".into());
            }
            if first && sys["cliVersion"].is_string() {
                preferences::remember(self.ko, Some(root));
                first = false;
            }
            let mut s = Screen::new(name(root));
            let (v, tone) = self.version(p);
            s.row(Row::new(self.t("패키지", "Package")).tag(v, tone));
            let running = if p["runningVersion"].is_string() && !p["runningEdition"].is_string() {
                format!("{}  ·  {}", self.connection(p), text(&p["runningVersion"]))
            } else if p["runningVersion"].is_string() {
                format!(
                    "{}  ·  {} {}",
                    self.connection(p),
                    kind(&p["runningEdition"]),
                    text(&p["runningVersion"])
                )
            } else {
                self.connection(p).to_owned()
            };
            s.row(Row::new("Unity").tag(running, if p["mismatch"] == true { Rose } else { Ink }));
            if let Some(hash) = p["resolvedCommit"].as_str() {
                s.row(
                    Row::new(self.t("확인된 커밋", "Resolved commit"))
                        .tag(&hash[..hash.len().min(10)], Iris),
                );
            }
            if p["source"] == "local" {
                let registered = p["managed"] == true;
                s.row(Row::new(self.t("설치 기록", "Install record")).tag(
                    if registered {
                        self.t("등록됨", "Managed")
                    } else {
                        self.t("기존 설치 감지 · 미등록", "Unregistered local package")
                    },
                    if registered { Mint } else { Gold },
                ));
            }
            let stale = p["state"] == "stale_record";
            if stale {
                let product = p["recordedProduct"]
                    .as_str()
                    .unwrap_or(self.t("로컬", "Local"));
                s.row(Row::new(self.t("이전 설치", "Previous")).tag(
                    format!(
                        "{product}  {} {}",
                        kind(&p["recordedEdition"]),
                        text(&p["recordedVersion"])
                    ),
                    Gold,
                ));
            }
            s.body = root.display().to_string();
            let mut actions = Vec::new();
            let mut add = |action, label: &str, tag: &str, tone| {
                actions.push(action);
                s.choices.push(Row::new(label).tag(tag, tone));
            };
            let state = text(&p["state"]);
            let closed = p["open"] != true;
            let ready = sys["cliVersion"] == VERSION;
            let avail = p["targetVersion"] == VERSION;
            let local = p["source"] == "local";
            let blocked = matches!(
                state,
                "broken"
                    | "external"
                    | "unknown"
                    | "newer"
                    | "changed"
                    | "unresolved"
                    | "interrupted"
                    | "invalid_record"
            );
            let instruction = if state == "external" {
                self.t(
                    "패키지 변경은 Unity Package Manager에서 진행하세요.",
                    "Manage this package in Unity Package Manager.",
                )
            } else if blocked {
                self.t(
                    "경로나 버전을 Unity에서 확인하세요. 자동 변경은 중단했습니다.",
                    "Review the package source and version in Unity. Changes are disabled.",
                )
            } else if p["mismatch"] == true {
                self.t(
                    "디스크와 실행 중인 버전이 다릅니다. 저장 후 Unity를 다시 여세요.",
                    "The loaded package differs from disk. Save and reopen Unity.",
                )
            } else if !ready {
                self.t(
                    "글로벌 CLI를 먼저 설치하거나 업데이트하세요.",
                    "Install or update the user CLI first.",
                )
            } else if !closed {
                self.t(
                    "패키지 변경 전 Unity에서 저장하고 프로젝트를 닫은 다음 R을 누르세요.",
                    "To change the package, save and close the project, then press R.",
                )
            } else if stale {
                self.t("다시 연결하려면 브리지를 설치하세요. 제거 상태를 유지하려면 기록만 정리하세요.",
                    "Reinstall to reconnect, or archive the record to keep the bridge removed.")
            } else if local && !avail {
                self.t(
                    "같은 에디션을 설치하려면 새 Setup을 실행하세요.",
                    "Run Setup to install the same edition.",
                )
            } else {
                ""
            };
            if !instruction.is_empty() {
                s.body.push_str(&format!("\n\n{instruction}"));
            }
            if !ready || (local && !avail && bundle.is_some()) {
                add(
                    Setup,
                    self.t("글로벌 설치 · 업데이트", "User setup · update"),
                    VERSION,
                    Iris,
                );
            }
            if ready && !blocked && closed && avail && p["updateAvailable"] == true {
                add(
                    Update,
                    self.t("에디션 유지 업데이트", "Update · keep edition"),
                    kind(&p["edition"]),
                    Gold,
                );
            }
            if stale {
                if ready && closed {
                    for (id, label, tone) in [
                        (
                            CORE,
                            self.t("브리지 다시 설치 · Core", "Reinstall Core"),
                            Mint,
                        ),
                        (
                            EXTENDED,
                            self.t("브리지 다시 설치 · Extended", "Reinstall Extended"),
                            Gold,
                        ),
                    ] {
                        if sys["editions"][id] == VERSION {
                            add(Reinstall(id), label, VERSION, tone);
                        }
                    }
                    add(
                        Forget,
                        self.t("이전 설치 기록만 정리", "Archive old record"),
                        "",
                        Dim,
                    );
                }
                add(Details, self.t("상세 진단", "Show details"), "", Iris);
            }
            if ready && !blocked && closed && !local && !stale {
                add(
                    Install,
                    self.t("브리지 설치", "Install bridge"),
                    VERSION,
                    Mint,
                );
            }
            if ready && local && !blocked && closed && p["managed"] != true {
                add(
                    Register,
                    if p["movedFrom"].is_string() {
                        self.t("이전 경로에서 기록 이전", "Transfer previous record")
                    } else {
                        self.t("기존 설치 등록", "Register existing package")
                    },
                    "",
                    Iris,
                );
            }
            if ready && (local || state == "external") {
                if closed {
                    add(
                        Open,
                        self.t("Unity 열고 연결 확인", "Open Unity and check"),
                        "health",
                        Mint,
                    );
                } else {
                    add(
                        Health,
                        self.t("실시간 연결 확인", "Check live connection"),
                        "health",
                        Mint,
                    );
                }
            }
            if ready
                && closed
                && matches!(state, "removed_pending" | "resolution_pending" | "unlinked")
            {
                add(
                    Verify,
                    self.t("Unity에서 제거 결과 확인", "Verify removal in Unity"),
                    "",
                    Mint,
                );
            }
            if ready && closed && !blocked && local {
                if p["previousVersion"].is_string() {
                    add(
                        Restore,
                        self.t("이전 패키지 복원", "Restore previous package"),
                        &format!(
                            "{} {}",
                            kind(&p["previousEdition"]),
                            text(&p["previousVersion"])
                        ),
                        Iris,
                    );
                }
                if avail && p["updateAvailable"] != true {
                    add(
                        Install,
                        self.t("에디션 변경 · 다시 연결", "Change edition or relink"),
                        "",
                        Dim,
                    );
                }
                add(
                    Remove,
                    self.t("프로젝트에서 제거", "Remove from project"),
                    self.t("미리보기", "Preview"),
                    Rose,
                );
            }
            if ready && closed && (local || state == "external") {
                add(
                    Health,
                    self.t("연결 진단", "Connection diagnostics"),
                    "health",
                    Dim,
                );
            }
            add(Refresh, self.t("새로고침", "Refresh"), "R", Dim);
            s.footer(self.t(
                "↑↓ 이동   Enter 선택   R 새로고침   Esc 뒤로",
                "↑↓ Move   Enter Select   R Refresh   Esc Back",
            ));
            let index = loop {
                self.draw(&s, &mut cur);
                match term::key() {
                    Key::Back | Key::Left => return Ok(()),
                    Key::Char('r' | 'R') => break actions.len() - 1,
                    Key::Enter | Key::Right | Key::Char(' ') => break cur.at,
                    k => cur.step(k, actions.len()),
                }
            };
            let result = match actions[index] {
                Setup => self.setup(exe, bundle, sys).map(|_| ()),
                Update => self.install_project(root, p, sys, true, None),
                Install => self.install_project(root, p, sys, false, None),
                Reinstall(id) => self.install_project(root, p, sys, false, Some(id)),
                Forget => self.forget_record(root, p),
                Details => {
                    self.show(&format!("{}\n{} {}\n\n{}",root.display(),
                        kind(&p["recordedEdition"]),text(&p["recordedVersion"]),
                        self.t("Packages/manifest.json에 dev.unitypilot.bridge 항목이 없습니다. 이전 로컬 설치 기록만 남았습니다.\n\nUnity를 닫은 뒤 Core 또는 Extended를 다시 설치할 수 있습니다. 팀 Git 설치는 기록 정리 후 브리지 설치에서 선택하세요.",
                        "Packages/manifest.json has no dev.unitypilot.bridge entry. Only the old local registration remains.\n\nClose Unity before reinstalling Core or Extended. For a team Git install, archive the record first, then choose Install bridge.")));
                    Ok(())
                }
                Register => self.register(root, p),
                Restore => self.uninstall(root, true),
                Remove => self.uninstall(root, false),
                Verify => self.verify_removal(root),
                Health => self.test(root, false),
                Open => unity(root).and_then(|_| self.test(root, true)),
                Refresh => Ok(()),
            };
            if let Err(e) = result {
                self.error(&e)
            }
            cur = Cursor::default();
        }
    }

    fn options(&mut self) -> Result<bool> {
        loop {
            let mut s = Screen::new(self.t("설정 및 도움말", "Settings and help"));
            s.push(Row::new("Language · 언어").tag(self.t("한국어", "English"), Iris));
            s.push(Row::new(self.t("시작 가이드", "Quick guide")));
            s.push(
                Row::new(self.t("사용자 설치 제거", "Remove user installation"))
                    .tag(self.t("미리보기", "Preview"), Rose),
            );
            match self.choose(&s,&mut Cursor::default()){
                Some(0)=>{self.ko = !self.ko; preferences::remember(self.ko,None);}
                Some(1)=>self.show(self.t(
                    "1  글로벌 설치에서 CLI와 Codex 스킬을 설정합니다.\n2  Unity에서 저장 후 닫고, 목록에서 프로젝트를 선택하세요. 없으면 폴더 경로를 추가하세요.\n3  설치 또는 업데이트 후 Unity를 열고 연결을 확인하세요.\n4  프로젝트에서 새 Codex 세션을 열고 요청해 보세요.\n\n$rave 현재 상태를 확인해 줘.\n\n버전은 로컬 파일 기준입니다. 새 버전은 최신 Setup으로 설치하세요.",
                    "1  Install the user CLI and Codex skill.\n2  Save and close Unity. Select your project or add its folder.\n3  Install or update the bridge, reopen Unity and run a connection check.\n4  Open a new Codex session in this project and try\n\n$rave check this project's status.\n\nVersions come from local files. Download a newer Setup for new releases.")),
                Some(2)=>return self.remove_user(&self.probe),
                _=>return Ok(false)
            }
        }
    }

    pub(super) fn run_menu(
        &mut self,
        exe: &Path,
        bundle: Option<&Bundle>,
        selected: Option<PathBuf>,
    ) -> Result<()> {
        if let Some(lang) = preferences::language() {
            self.ko = lang;
        } else {
            let mut lang = Screen::new("언어 선택   /   Language");
            lang.push(Row::new("한국어").tag("KO", Mint));
            lang.push(Row::new("English").tag("EN", Iris));
            lang.footer("↑↓  Move    Enter  Select    Esc  Exit");
            let Some(index) = self.choose(&lang, &mut Cursor::default()) else {
                return Ok(());
            };
            self.ko = index == 0;
        }
        self.page(
            "RAVE",
            self.t("프로젝트를 찾고 있습니다…", "Finding projects…"),
        );
        let mut inventory = self.scan(None)?;
        if inventory["system"]["cliPresent"] != true {
            match self.setup(exe, bundle, &inventory["system"]) {
                Ok(false) => return Ok(()),
                Ok(true) => inventory = self.scan(None)?,
                Err(e) => {
                    self.error(&e);
                    return Ok(());
                }
            }
        }
        if let Some(path) = selected {
            let Some(root) = pick(&path) else {
                return Err("Select a Unity project folder".into());
            };
            if let Err(e) = self.project(&root, exe, bundle) {
                self.error(&e);
            }
            inventory = self.scan(None)?;
        }
        let mut cur = Cursor::default();
        let mut filter = String::new();
        let mut searching = false;
        loop {
            let sys = &inventory["system"];
            let needs_setup = sys["cliVersion"] != VERSION
                || matches!(
                    text(&sys["skill"]["state"]),
                    "outdated" | "other_cli" | "broken"
                );
            let needle = filter.to_lowercase();
            let mut projects: Vec<&Value> = rows(&inventory)
                .iter()
                .filter(|p| text(&p["path"]).to_lowercase().contains(&needle))
                .collect();
            projects.sort_by_key(|p| {
                (
                    p["online"] != true,
                    p["updateAvailable"] != true,
                    p["source"] != "local",
                    p["open"] != true,
                )
            });
            let title = if searching || !filter.is_empty() {
                format!("/ {filter}{}", if searching { "▏" } else { "" })
            } else {
                format!("{}  ·  {}", self.t("프로젝트", "Projects"), projects.len())
            };
            let mut s = Screen::new(title);
            self.status(&mut s, sys, false);
            if let Some(problems) = inventory["warnings"].as_array().filter(|v| !v.is_empty()) {
                s.row(
                    Row::new(self.t("설치 기록 확인 필요", "Review installation records"))
                        .tag(format!("{}  ·  W", problems.len()), Rose),
                );
            }
            let setup = Row::new(if needs_setup {
                self.t("글로벌 업데이트 · 설정", "Update user setup")
            } else {
                self.t("글로벌 설정 · 복구", "User setup · repair")
            })
            .tag(if needs_setup { VERSION } else { "" }, Iris)
            .hint(self.t(
                "CLI · Codex Skill · 시작 메뉴 바로가기",
                "CLI · Codex Skill · Start menu shortcut",
            ));
            let start = usize::from(needs_setup && !searching && filter.is_empty());
            let setup_index = if start == 1 { 0 } else { projects.len() + 1 };
            let mut setup = Some(setup);
            if start == 1 {
                s.push(setup.take().unwrap())
            }
            for p in &projects {
                let path = Path::new(text(&p["path"]));
                let (tag, tone) = self.version(p);
                let label = format!(
                    "{}  {}   ·  {}",
                    if p["online"] == true { "●" } else { "○" },
                    name(path),
                    self.connection(p)
                );
                s.push(
                    Row::new(label)
                        .tag(tag, tone)
                        .hint(path.display().to_string()),
                );
            }
            if !projects.is_empty() {
                s.break_before = Some(s.choices.len());
            }
            if projects.is_empty() && !filter.is_empty() {
                s.body = self
                    .t("일치하는 프로젝트가 없습니다.", "No matching projects.")
                    .into();
            }
            s.push(
                Row::new(self.t("+  프로젝트 추가", "+  Add project")).hint(self.t(
                    "폴더 끌어놓기 또는 경로 붙여넣기",
                    "Drop a project folder or paste its path",
                )),
            );
            if let Some(row) = setup {
                s.push(row)
            }
            s.push(
                Row::new(self.t("설정 및 도움말", "Settings and help"))
                    .tag("KO / EN", Dim)
                    .hint(self.t(
                        "언어 · 가이드 · 사용자 설치 제거",
                        "Language · guide · remove user installation",
                    )),
            );
            s.push(Row::new(self.t("종료", "Exit")).tag("Esc", Dim));
            let narrow = term::size().0 < 65;
            s.footer(if searching {
                self.t(
                    "Enter 열기   ↑↓ 이동   Esc 검색 취소",
                    "Enter Open   ↑↓ Move   Esc Clear",
                )
            } else if narrow {
                self.t(
                    "↑↓ 이동  Enter 선택  / 검색  R 갱신  Esc",
                    "↑↓ Move  Enter Open  / Find  R Reload  Esc",
                )
            } else {
                self.t(
                    "↑↓ 이동    Enter 선택    / 검색    R 새로고침    Esc 종료",
                    "↑↓ Move    Enter Open    / Search    R Refresh    Esc Exit",
                )
            });
            self.draw(&s, &mut cur);
            let key = term::key();
            let count = s.choices.len();
            let result = match key {
                Key::Back | Key::Left if searching || !filter.is_empty() => {
                    searching = false;
                    filter.clear();
                    cur = Cursor::default();
                    continue;
                }
                Key::Back | Key::Left => break,
                Key::Char(ch) if searching => {
                    filter.push(ch);
                    cur = Cursor::default();
                    continue;
                }
                Key::Delete if searching => {
                    filter.pop();
                    cur = Cursor::default();
                    continue;
                }
                Key::Char('/') => {
                    searching = true;
                    cur = Cursor::default();
                    continue;
                }
                Key::Char('w' | 'W')
                    if inventory["warnings"]
                        .as_array()
                        .is_some_and(|v| !v.is_empty()) =>
                {
                    let warnings = inventory["warnings"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|item| {
                            item["file"]
                                .as_str()
                                .or_else(|| item["error"]["message"].as_str())
                                .unwrap_or("-")
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    self.show(&format!(
                        "{}\n\n{warnings}",
                        self.t(
                            "기록을 확인한 뒤 R로 새로고침하세요.",
                            "Review these files, then refresh with R."
                        )
                    ));
                    continue;
                }
                Key::Char('r' | 'R') => {
                    self.page("RAVE", self.t("다시 확인 중…", "Refreshing…"));
                    Ok(false)
                }
                Key::Enter | Key::Right | Key::Char(' ') => {
                    searching = false;
                    let i = cur.at;
                    if i == count - 1 {
                        break;
                    }
                    if i == count - 2 {
                        self.options()
                    } else if i == setup_index {
                        let result = self.setup(exe, bundle, sys);
                        result.map(|_| false)
                    } else {
                        let root = if i == start + projects.len() {
                            let Some(path) = self.path_input() else {
                                continue;
                            };
                            filter.clear();
                            Some(path)
                        } else {
                            projects
                                .get(i - start)
                                .map(|p| PathBuf::from(text(&p["path"])))
                        };
                        if let Some(path) = root {
                            self.project(&path, exe, bundle).map(|_| false)
                        } else {
                            continue;
                        }
                    }
                }
                k => {
                    cur.step(k, count);
                    continue;
                }
            };
            match result {
                Ok(true) => break,
                Err(e) => self.error(&e),
                _ => (),
            }
            inventory = self.scan(None)?;
        }
        Ok(())
    }
}
