//! Loading the source list and resolving app directories.

use crate::model::Source;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The repo (and file within it) that serves the curated "official" list.
pub const OFFICIAL_REPO: &str = "PortableDiag/LinuxAppManager";
pub const OFFICIAL_PATH: &str = "official-config.json";

/// ~/.config/linux-app-manager
pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("linux-app-manager")
}

/// ~/.cache/linux-app-manager (downloads land here).
pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("linux-app-manager")
}

/// ~/Applications — where AppImages are kept.
pub fn appimage_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Applications")
}

/// ~/.local/share/linux-app-manager/app — the extracted self-contained bundle
/// (AppRun + all shared libraries) that self-install unpacks the AppImage
/// into. Launching it is a plain exec — no AppImage runtime, no FUSE.
pub fn self_bundle_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("linux-app-manager")
        .join("app")
}

/// ~/.local/share/linux-app-manager/apps/<id> — installed AppImages, unpacked.
/// Launching an installed app execs its AppRun directly, so it can't break on
/// a machine where FUSE or the AppImage runtime misbehaves.
pub fn apps_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("linux-app-manager")
        .join("apps")
}

/// ~/.local/bin — where single-executable (`bin`) apps live.
pub fn localbin_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".local")
        .join("bin")
}

/// Make sure ~/.local/bin is on the user's PATH for future login shells, so a
/// terminal app installed there is runnable by name (`riptide …`) instead of
/// "command not found". Idempotent: appends a marked block to ~/.profile only
/// if that dir isn't already on PATH and the block isn't already there.
/// Returns Ok(true) if it added the line (takes effect on next login).
pub fn ensure_localbin_on_path() -> std::io::Result<bool> {
    let bin = localbin_dir();
    // Already active in this session's PATH? Nothing to do.
    if let Some(paths) = std::env::var_os("PATH") {
        if std::env::split_paths(&paths).any(|p| p == bin) {
            return Ok(false);
        }
    }
    let Some(home) = dirs::home_dir() else {
        return Ok(false);
    };
    let profile = home.join(".profile");
    let marker = "# added by Linux App Manager";
    let existing = std::fs::read_to_string(&profile).unwrap_or_default();
    if existing.contains(marker) {
        return Ok(false);
    }
    let block = format!(
        "\n{marker}\nif [ -d \"$HOME/.local/bin\" ] ; then PATH=\"$HOME/.local/bin:$PATH\" ; fi\n"
    );
    let mut merged = existing;
    merged.push_str(&block);
    std::fs::write(&profile, merged)?;
    Ok(true)
}

/// Where `bin`-kind installed-version sidecars are recorded (config dir, so we
/// don't clutter ~/.local/bin with dotfiles).
pub fn versions_dir() -> PathBuf {
    config_dir().join("versions")
}

/// ~/.local/share/applications — .desktop entries.
pub fn desktop_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("applications")
}

/// ~/.local/share/icons/hicolor/scalable/apps — scalable app icons.
pub fn data_dir_icons() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("icons/hicolor/scalable/apps")
}

fn sources_path() -> PathBuf {
    config_dir().join("sources.json")
}

/// Followed GitHub usernames, re-scanned on startup/refresh for new repos.
fn follows_path() -> PathBuf {
    config_dir().join("follows.json")
}

/// The GitHub accounts the user has "followed" (subscribed to for discovery).
pub fn load_follows() -> Vec<String> {
    std::fs::read_to_string(follows_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Remember a followed account so future repos of theirs get auto-discovered.
/// No-op if already followed (case-insensitive).
pub fn add_follow(user: &str) -> Result<()> {
    let user = user.trim();
    if user.is_empty() {
        return Ok(());
    }
    let mut list = load_follows();
    if list.iter().any(|u| u.eq_ignore_ascii_case(user)) {
        return Ok(());
    }
    list.push(user.to_string());
    std::fs::create_dir_all(config_dir())?;
    std::fs::write(follows_path(), serde_json::to_string_pretty(&list)?)?;
    Ok(())
}

/// Load the source list, seeding a default file on first run.
pub fn load_sources() -> Result<Vec<Source>> {
    let path = sources_path();
    if !path.exists() {
        std::fs::create_dir_all(config_dir())?;
        std::fs::write(&path, DEFAULT_SOURCES)?;
    }
    let data = std::fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&data)?)
}

/// Seed a complete list in an isolated test home.
#[cfg(test)]
pub fn save_sources(srcs: &[Source]) -> Result<()> {
    update_sources(|current| {
        *current = srcs.to_vec();
        Ok(())
    })
}

/// Serialize read/modify/write across the GUI, API and timer processes.
pub fn update_sources<T>(edit: impl FnOnce(&mut Vec<Source>) -> Result<T>) -> Result<T> {
    std::fs::create_dir_all(config_dir())?;
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(config_dir().join("sources.lock"))?;
    lock.lock()?;
    let mut srcs = load_sources()?;
    let result = edit(&mut srcs)?;
    for src in &srcs {
        src.validate()?;
    }
    atomic_write(&sources_path(), &serde_json::to_vec_pretty(&srcs)?)?;
    Ok(result)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let staged = path.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&staged, bytes)?;
    std::fs::rename(staged, path)?;
    Ok(())
}

pub fn merge_sources(incoming: Vec<Source>) -> Result<(usize, usize, usize)> {
    update_sources(|existing| {
        let (merged, added, updated) = merge(existing, incoming);
        *existing = merged;
        Ok((added, updated, existing.len()))
    })
}

/// Editing a dialog opened earlier must not resurrect or overwrite a changed source.
pub fn replace_source(original: &Source, edited: Source) -> Result<()> {
    anyhow::ensure!(edited.id == original.id, "An edit cannot change the app ID");
    update_sources(|sources| {
        let current = sources
            .iter_mut()
            .find(|s| s.id == original.id)
            .ok_or_else(|| anyhow::anyhow!("This source was removed; reopen the list"))?;
        anyhow::ensure!(
            serde_json::to_value(&*current)? == serde_json::to_value(original)?,
            "This source changed while editing; reopen the editor"
        );
        *current = edited;
        Ok(())
    })
}

/// Apply only heals whose source was not edited/deleted during the lookup.
pub fn heal_kinds(before: &[Source], after: &[Source]) -> Result<()> {
    update_sources(|current| {
        for (old, new) in before.iter().zip(after) {
            if old.kind != new.kind {
                if let Some(src) = current.iter_mut().find(|s| s.id == old.id) {
                    if serde_json::to_value(&*src)? == serde_json::to_value(old)? {
                        src.kind = new.kind;
                    }
                }
            }
        }
        Ok(())
    })
}

/// Merge incoming sources into existing, matching on `id`, or failing that on
/// the same GitHub repo (incoming wins). The repo match keeps an official-list
/// entry from duplicating an auto-discovered one — discovery names sources
/// after the bare repo ("gapless") while the curated list uses reverse-DNS ids.
pub fn merge(existing: &[Source], incoming: Vec<Source>) -> (Vec<Source>, usize, usize) {
    fn repo(s: &Source) -> Option<String> {
        match &s.origin {
            crate::model::Origin::Github { repo } => Some(repo.to_lowercase()),
            _ => None,
        }
    }
    let mut out = existing.to_vec();
    let (mut added, mut updated) = (0, 0);
    for s in incoming {
        let pos = out.iter().position(|e| e.id == s.id).or_else(|| {
            out.iter()
                .position(|e| repo(e).is_some() && repo(e) == repo(&s))
        });
        match pos {
            Some(pos) => {
                out[pos] = s;
                updated += 1;
            }
            None => {
                out.push(s);
                added += 1;
            }
        }
    }
    (out, added, updated)
}

/// Write a shareable config file: the same `{version, sources}` envelope the
/// official list uses, so an export can be dropped straight into the repo.
pub fn export_config(srcs: &[Source], dest: &Path) -> Result<()> {
    std::fs::write(dest, serde_json::to_string_pretty(&config_doc(srcs))?)?;
    Ok(())
}

/// The export document itself, for writing to a file or serving over the API.
pub fn config_doc(srcs: &[Source]) -> serde_json::Value {
    serde_json::json!({
        "_comment": "Linux App Manager config. Import via the header ▾ menu. Only 'sources' is read.",
        "version": 1,
        "sources": srcs,
    })
}

/// The manager ships in its own list, exactly like the Android App Manager.
/// Releases ship an AppImage; self-updates refresh the installed bundle.
const DEFAULT_SOURCES: &str = r#"[
  {
    "id": "com.procomputation.LinuxAppManager",
    "name": "App Manager",
    "description": "This app. Manages itself.",
    "kind": "appimage",
    "package": "linux-app-manager",
    "auto_update": true,
    "origin": { "type": "github", "repo": "PortableDiag/LinuxAppManager" }
  }
]
"#;

/// Remove a source from the list by id.
pub fn remove_source(id: &str) -> Result<()> {
    update_sources(|srcs| {
        srcs.retain(|s| s.id != id);
        Ok(())
    })
}

/// Flip a single source's auto-update flag and save.
pub fn set_auto_update(id: &str, on: bool) -> Result<()> {
    update_sources(|srcs| {
        if let Some(s) = srcs.iter_mut().find(|s| s.id == id) {
            s.auto_update = on;
        }
        Ok(())
    })
}

/// App-level settings (not the source list). Today that is only the local API,
/// which is off until the user turns it on.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub api_enabled: bool,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default = "default_api_port")]
    pub api_port: u16,
}

fn default_api_port() -> u16 {
    crate::api::DEFAULT_PORT
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            api_enabled: false,
            api_port: default_api_port(),
            theme: Theme::System,
        }
    }
}

fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load_settings() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(s: &Settings) -> Result<()> {
    std::fs::create_dir_all(config_dir())?;
    atomic_write(&settings_path(), &serde_json::to_vec_pretty(s)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_heal_preserves_concurrent_edits_and_additions() {
        if !crate::test_support::sandbox(
            "config::tests::background_heal_preserves_concurrent_edits_and_additions",
        ) {
            return;
        }
        let original = crate::test_support::source();
        save_sources(std::slice::from_ref(&original)).unwrap();
        let mut healed = original.clone();
        healed.kind = crate::model::Kind::Tar;
        let mut edited = original.clone();
        edited.name = "Renamed during refresh".into();
        let mut added = original.clone();
        added.id = "another-app".into();
        merge_sources(vec![edited.clone(), added]).unwrap();
        heal_kinds(
            std::slice::from_ref(&original),
            std::slice::from_ref(&healed),
        )
        .unwrap();
        let current = load_sources().unwrap();
        assert_eq!(current.len(), 2);
        assert_eq!(current[0].name, edited.name);
        assert_eq!(current[0].kind, original.kind);
        save_sources(std::slice::from_ref(&original)).unwrap();
        heal_kinds(&[original], &[healed]).unwrap();
        assert_eq!(load_sources().unwrap()[0].kind, crate::model::Kind::Tar);
    }
    #[test]
    fn theme_roundtrips_without_changing_api_settings() {
        let mut settings: Settings =
            serde_json::from_str(r#"{"api_enabled":true,"api_port":8432}"#).unwrap();
        assert!(matches!(settings.theme, Theme::System));
        settings.theme = Theme::Dark;
        let decoded: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(matches!(decoded.theme, Theme::Dark));
        assert!(decoded.api_enabled);
        assert_eq!(decoded.api_port, 8432);
    }
}
