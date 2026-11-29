//! Flatpak owns installation, dependencies, launchers and updates. We only delegate.
use crate::model::{Latest, Origin, Source};
use anyhow::{anyhow, Context, Result};
use std::process::Command;

fn origin(src: &Source) -> Result<(&str, &str, &str)> {
    match &src.origin {
        Origin::Flatpak {
            remote,
            app,
            system,
        } if !remote.is_empty()
            && !app.is_empty()
            && !remote.starts_with('-')
            && !app.starts_with('-') =>
        {
            Ok((if *system { "--system" } else { "--user" }, remote, app))
        }
        _ => Err(anyhow!("Flatpak needs a remote and app ID/ref")),
    }
}
fn output(args: &[&str]) -> Result<String> {
    let out = Command::new("flatpak")
        .args(args)
        .output()
        .context("Flatpak is not available; install flatpak and configure the remote first")?;
    if !out.status.success() {
        return Err(anyhow!(
            "Flatpak: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
pub fn installed(src: &Source) -> Option<String> {
    let (scope, _, app) = origin(src).ok()?;
    output(&["info", scope, "--show-commit", app])
        .ok()
        .filter(|s| !s.is_empty())
}
pub fn latest(src: &Source) -> Result<Latest> {
    let (scope, remote, app) = origin(src)?;
    let commit = output(&["remote-info", scope, "--show-commit", remote, app])?;
    if commit.is_empty() {
        return Err(anyhow!("Flatpak returned no commit"));
    }
    Ok(Latest {
        version: commit,
        download_url: format!("flatpak:{remote}/{app}"),
        size: None,
        notes: None,
        sha256: None,
    })
}
pub fn install(src: &Source, latest: &Latest) -> Result<()> {
    let (scope, remote, app) = origin(src)?;
    // Updates use the resolved commit; fresh installs use the remote tip. Flatpak verifies signatures.
    let commit = format!("--commit={}", latest.version);
    if installed(src).is_some() {
        output(&["update", scope, "--noninteractive", "-y", &commit, app])?;
    } else {
        output(&["install", scope, "--noninteractive", "-y", remote, app])?;
    }
    Ok(())
}
pub fn remove(src: &Source) -> Result<()> {
    let (scope, _, app) = origin(src)?;
    output(&["uninstall", scope, "--noninteractive", "-y", app])?;
    Ok(())
}
pub fn open(src: &Source) -> Result<()> {
    let (scope, _, app) = origin(src)?;
    Command::new("flatpak")
        .args(["run", scope, app])
        .env_remove("APPDIR")
        .env_remove("APPIMAGE")
        .env_remove("ARGV0")
        .spawn()
        .context("launching Flatpak")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delegates_commands_to_selected_installation() {
        if !crate::test_support::sandbox(
            "flatpak::tests::delegates_commands_to_selected_installation",
        ) {
            return;
        }
        use std::os::unix::fs::PermissionsExt;
        let home = std::path::PathBuf::from(std::env::var("HOME").unwrap());
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let script = bin.join("flatpak");
        std::fs::write(
            &script,
            r##"#!/bin/sh
printf '%s\n' "$*" >> "$HOME/commands"
case "$1" in
  remote-info) echo bbbb ;;
  info) if [ -f "$HOME/installed" ]; then cat "$HOME/installed"; else exit 1; fi ;;
  install|update) echo bbbb > "$HOME/installed" ;;
  uninstall) rm "$HOME/installed" ;;
  run) : ;;
  *) exit 2 ;;
esac
"##,
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("PATH", format!("{}:/usr/bin:/bin", bin.display()));
        let mut src = crate::test_support::source();
        src.kind = crate::model::Kind::Flatpak;
        src.origin = Origin::Flatpak {
            remote: "flathub".into(),
            app: "org.example.App".into(),
            system: false,
        };
        assert!(installed(&src).is_none());
        let release = latest(&src).unwrap();
        install(&src, &release).unwrap();
        assert_eq!(installed(&src).as_deref(), Some("bbbb"));
        install(&src, &release).unwrap();
        remove(&src).unwrap();
        assert!(installed(&src).is_none());
        src.origin = Origin::Flatpak {
            remote: "flathub".into(),
            app: "org.example.App".into(),
            system: true,
        };
        latest(&src).unwrap();
        let commands = std::fs::read_to_string(home.join("commands")).unwrap();
        assert!(commands.contains("install --user --noninteractive -y flathub org.example.App\n"));
        assert!(
            commands.contains("update --user --noninteractive -y --commit=bbbb org.example.App\n")
        );
        assert!(commands.contains("remote-info --system --show-commit flathub org.example.App\n"));
    }
}
