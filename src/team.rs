//! Both Setup and the CLI use exactly the same pinned, credential-free URL.
pub fn url() -> String {
    format!(
        "https://github.com/jhi-sys/PlayModeKit.git?path=/Packages/dev.unitypilot.bridge#v{}",
        env!("CARGO_PKG_VERSION")
    )
}
