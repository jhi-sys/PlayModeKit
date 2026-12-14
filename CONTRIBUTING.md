# Contributing to RAVE

[한국어 설치 안내](docs/setup.md) · [Setup](docs/setup.en.md) · [Security reports](SECURITY.md)

Use a small, disposable Unity project to reproduce an issue. Include Windows, Unity, CLI and bridge versions, edition, installation source, expected result and the shortest failing sequence. Redact paths, tokens and customer data. 한국어로도 이슈와 PR을 작성할 수 있습니다.

## Local checks

Use Windows x64, Git, Python 3.11+, stable Rust MSVC with rustfmt and Clippy, and Visual Studio C++ build tools. In PowerShell at the repository root run the following.

```powershell
.\build.ps1
python tests/package.py
python tests/cleanup.py
python tests/install.py
python tests/updates.py
python tests/lifecycle.py
python -m pip install pywinpty==3.1.2
python tests/terminal.py
```

- Keep CLI output usable by automation. Let the menu call the same validated CLI operations. Preserve cancellation and project selection safeguards.
- Add a regression test. Test terminal changes at a small size, in both languages, and with `NO_COLOR`. Update the relevant guides. Add any new distributed file to `scripts/package-files.txt` and version control.
- Keep `dev.unitypilot.bridge`, existing assembly identifiers and serialized project data compatible. Do not include real projects, credentials or raw logs in a PR.
- The public workflow runs without an Editor. Maintainers run the [Unity checks](docs/verification.md#소스에서-재현) on reviewed code in an isolated environment with a licensed Editor. Test fixtures can replace their own scene.

## Test workspaces

Lifecycle, terminal and fresh Editor runs use isolated directories under `.build/runs/`. A successful run removes its own workspace. The Editor suite saves small reports under `.build/reports/`. Use `--keep-artifacts` to retain a fixture for manual inspection. Attaching to an existing Editor never schedules its directory for removal.

The next test run or cleanup discards marked failures after seven days. Unmarked folders, deliberately retained runs, reports, tools and releases are left alone. Close Cargo and test processes before deep cleanup.

```powershell
.\scripts\clean.ps1 -DryRun        # Preview expired workspaces
.\scripts\clean.ps1                # Remove expired workspaces
.\scripts\clean.ps1 -Deep -DryRun  # Also preview target/debug
.\scripts\clean.ps1 -Deep          # Also remove Cargo debug output
```

## Releases

Build both editions from a clean checkout of the reviewed commit. Verify the CLI, skill, package versions and public links. Run local and live checks, then compare the draft release assets with `SHA256SUMS` before publishing. Confirm the team URL resolves to the release commit from a fresh project.
