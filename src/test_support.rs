//! Run filesystem tests in child processes: HOME/XDG variables are process-wide.
use std::{path::PathBuf, process::Command};
pub fn sandbox(test: &str) -> bool {
    if std::env::var("LAM_SANDBOX_TEST").as_deref() == Ok(test) {
        return true;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-homes")
        .join(format!("{}-{}", test.replace(':', "_"), std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("LAM_SANDBOX_TEST", test)
        .env("HOME", &root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env_remove("GITHUB_TOKEN")
        .env_remove("GH_TOKEN")
        .env_remove("APPIMAGE")
        .env_remove("APPDIR")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "sandbox {test}:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::remove_dir_all(root).unwrap();
    false
}
pub fn source() -> crate::model::Source {
    serde_json::from_value(
        serde_json::json!({"id":"lam-test-app", "name":"Test App", "kind":"bin", "cli":true,
        "origin":{"type":"local","path":"/unused"}}),
    )
    .unwrap()
}
