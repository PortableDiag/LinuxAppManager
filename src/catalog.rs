//! Building the catalog: for each source, what's installed vs what's latest.

use crate::model::{compare, Kind, Latest, Source, UNKNOWN_VERSION};
use crate::{backends, config, sources};
use std::cmp::Ordering;

/// One row in the app list.
#[derive(Clone)]
pub struct Entry {
    pub source: Source,
    pub installed: Option<String>,
    pub latest: Option<Latest>,
    pub error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    UpToDate,
    UpdateAvailable,
    /// Installed but we couldn't resolve a latest version to compare against.
    Unknown,
}

impl Entry {
    pub fn status(&self) -> Status {
        match (&self.installed, &self.latest) {
            (None, _) => Status::NotInstalled,
            // Binary present but its version is indeterminate (a build of your
            // own that App Manager didn't install) — don't imply an update.
            (Some(i), _) if i == UNKNOWN_VERSION => Status::Unknown,
            (Some(_), None) => Status::Unknown,
            (Some(i), Some(l)) if self.source.kind == Kind::Flatpak => {
                if i == &l.version {
                    Status::UpToDate
                } else {
                    Status::UpdateAvailable
                }
            }
            (Some(i), Some(l)) => match compare(&l.version, i) {
                Ordering::Greater => Status::UpdateAvailable,
                _ => Status::UpToDate,
            },
        }
    }

    /// Whether we actually have something to download (a resolved asset URL).
    /// A `bin` app can know its latest tag yet have no downloadable artifact.
    pub fn installable(&self) -> bool {
        self.latest
            .as_ref()
            .map(|l| !l.download_url.is_empty())
            .unwrap_or(false)
    }

    /// Subtitle line, mirroring the Android app's phrasing.
    pub fn subtitle(&self) -> String {
        if let Some(error) = &self.error {
            return format!(
                "{} · {error}",
                if self.installed.is_some() {
                    "Installed"
                } else {
                    "Not installed"
                }
            );
        }
        match self.status() {
            Status::NotInstalled => match &self.latest {
                Some(l) => format!("Not installed · Latest {}", l.version),
                None => "Not installed".to_string(),
            },
            Status::UpToDate => {
                format!("Up to date · {}", self.installed.as_deref().unwrap_or("?"))
            }
            Status::UpdateAvailable => {
                let base = format!(
                    "Installed {} → {}",
                    self.installed.as_deref().unwrap_or("?"),
                    self.latest
                        .as_ref()
                        .map(|l| l.version.as_str())
                        .unwrap_or("?")
                );
                // Tag exists but there's nothing to download (source-only release).
                if self.installable() {
                    base
                } else {
                    format!("{base} · source only")
                }
            }
            Status::Unknown => {
                let inst = self.installed.as_deref().unwrap_or("?");
                if inst == UNKNOWN_VERSION {
                    match &self.latest {
                        Some(l) => format!("Installed · version unknown · latest {}", l.version),
                        None => "Installed · version unknown".to_string(),
                    }
                } else {
                    format!("Installed {inst} · latest unknown")
                }
            }
        }
    }
}

/// Query every source. Blocking (network + dpkg) — call off the UI thread.
/// If a source's stored `kind` no longer matches its release (the author
/// changed the packaging), it's re-detected here and the corrected list is
/// persisted so the entry self-heals — both the returned Entry and the saved
/// source carry the new kind, so a follow-up Install uses the right backend.
pub fn build(srcs: &[Source]) -> Vec<Entry> {
    let mut list = srcs.to_vec();
    let mut healed = false;
    let entries = list
        .iter_mut()
        .map(|s| {
            let (latest, corrected, error) = match sources::resolve_latest_checked(s) {
                Ok((l, k)) => (l, k, None),
                Err(e) => (None, None, Some(e.to_string())),
            };
            if let Some(kind) = corrected {
                s.kind = kind;
                healed = true;
            }
            Entry {
                source: s.clone(),
                installed: backends::detect_installed(s),
                latest,
                error,
            }
        })
        .collect();
    if healed {
        let _ = config::heal_kinds(srcs, &list);
    }
    entries
}

/// Outcome of an auto-update pass.
#[derive(Default)]
pub struct AutoUpdate {
    pub updated: Vec<String>,
    pub failed: Vec<(String, String)>,
}

/// Install pending updates for every `auto_update` source that actually has a
/// downloadable one waiting. Blocking — run off the UI thread.
pub fn auto_update(srcs: &[Source]) -> AutoUpdate {
    let mut out = AutoUpdate::default();
    for entry in build(srcs) {
        if entry.source.auto_update && entry.installed.is_some() && entry.latest.is_none() {
            out.failed.push((
                entry.source.name.clone(),
                entry
                    .error
                    .clone()
                    .unwrap_or_else(|| "Could not resolve an update".into()),
            ));
            continue;
        }
        if !entry.source.auto_update
            || entry.status() != Status::UpdateAvailable
            || !entry.installable()
        {
            continue;
        }
        let Some(latest) = &entry.latest else {
            continue;
        };
        match backends::install(&entry.source, latest) {
            Ok(()) => out.updated.push(entry.source.name.clone()),
            Err(e) => out.failed.push((entry.source.name.clone(), e.to_string())),
        }
    }
    out
}

/// Pure list projection, shared by rendering and regression tests.
pub fn matches_view(e: &Entry, query: &str, filter: u32) -> bool {
    let text = format!(
        "{} {} {}",
        e.source.name,
        e.source.id,
        e.source.description.as_deref().unwrap_or("")
    )
    .to_lowercase();
    text.contains(&query.to_lowercase())
        && match filter {
            1 => e.status() == Status::UpdateAvailable,
            2 => e.installed.is_some(),
            3 => e.installed.is_none(),
            _ => true,
        }
}
pub fn sort_key(e: &Entry, sort: u32) -> (bool, String, String) {
    let after = match sort {
        1 => e.status() != Status::UpdateAvailable,
        2 => e.installed.is_none(),
        _ => false,
    };
    (after, e.source.name.to_lowercase(), e.source.id.clone())
}

/// The timer's stderr goes to the journal; report failures on the desktop too.
pub fn notify_failures(result: &AutoUpdate) {
    if result.failed.is_empty() {
        return;
    }
    let body = result
        .failed
        .iter()
        .map(|(name, error)| format!("{name}: {error}"))
        .collect::<Vec<_>>()
        .join("\n");
    match std::process::Command::new("notify-send")
        .args([
            "--app-name=App Manager",
            "--urgency=critical",
            "--",
            "App updates failed",
            &body,
        ])
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("Desktop notification failed: {status}"),
        Err(e) => eprintln!("Could not send desktop notification: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(installed: Option<&str>, latest: &str) -> Entry {
        Entry {
            source: crate::test_support::source(),
            installed: installed.map(str::to_owned),
            latest: Some(Latest {
                version: latest.into(),
                download_url: "file:///test".into(),
                size: None,
                notes: None,
                sha256: None,
            }),
            error: None,
        }
    }
    #[test]
    fn search_filter_and_sort_keep_the_expected_apps() {
        let update = entry(Some("1"), "2");
        let absent = entry(None, "2");
        assert!(matches_view(&update, "TEST APP", 1));
        assert!(!matches_view(&update, "missing", 0));
        assert!(!matches_view(&absent, "", 2));
        assert!(matches_view(&absent, "lam-test", 3));
        assert!(sort_key(&update, 1) < sort_key(&absent, 1));
        assert!(sort_key(&update, 2) < sort_key(&absent, 2));
    }
    #[test]
    fn flatpak_commits_compare_by_identity_not_version_order() {
        let mut e = entry(Some("ffff"), "aaaa");
        e.source.kind = Kind::Flatpak;
        assert!(e.status() == Status::UpdateAvailable);
        e.installed = Some("aaaa".into());
        assert!(e.status() == Status::UpToDate);
    }
}
