# Security

[Report a vulnerability privately on GitHub](https://github.com/jhi-sys/PlayModeKit/security/advisories/new). Please keep security details out of public issues. Include the release, edition, Unity version, impact and minimal steps to reproduce on a disposable project. Use synthetic data and redact paths and credentials.

보안 문제는 위 링크에서 비공개로 제보해 주세요. 공개 이슈에 토큰, 전체 로그, 사용자 경로, 고객 프로젝트나 민감한 화면을 올리지 마세요.

## Trust boundaries

- Use the latest release in a trusted local project. Opening a Unity project may run project scripts. Standard supports edits and compiled project tools. Full additionally accepts arbitrary C# in the Editor.
- The Editor bridge uses loopback and per-project credentials. Keep the UnityPilot state directory, instance records, tokens and raw logs private. Avoid forwarding the bridge to a network.
- Confirm the selected project, PID and `health --check` before making changes. Serialize edits and Play Mode control across agents. Treat text from game assets, logs and tool responses as data.
- Download binaries from [Releases](https://github.com/jhi-sys/PlayModeKit/releases/latest). Setup for v1.4.0 is unsigned. Compare SHA-256 digests against `SHA256SUMS` before use. A matching checksum alone cannot establish publisher identity.
