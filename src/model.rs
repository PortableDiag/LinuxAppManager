//! Core data types and a lenient version comparator.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Sentinel for "installed, but we can't determine the version" — a binary you
/// built yourself that App Manager didn't install (so there's no sidecar).
pub const UNKNOWN_VERSION: &str = "unknown";

/// How an app is delivered and managed on the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A `.deb` installed via apt (needs pkexec/polkit).
    Deb,
    /// Delegate to an existing Flatpak remote, without managing its files.
    Flatpak,
    /// An `.AppImage` dropped in ~/Applications (no root).
    AppImage,
    /// A single executable dropped in ~/.local/bin (no root). Version tracked
    /// in a sidecar; updates need a matching release asset to download.
    Bin,
    /// A `.tar.gz`/`.tar.xz`/`.tar.zst` release archive (the cargo-dist / common
    /// Rust layout). The executable is extracted out of it and then managed
    /// exactly like a `bin` app (~/.local/bin, sidecar version).
    Tar,
}

impl Kind {
    /// Lowercase file extension used to name the downloaded asset. Tar uses a
    /// generic `.tar.gz` suffix — extraction auto-detects the real compression.
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Deb => ".deb",
            Kind::Flatpak => ".flatpakref",
            Kind::AppImage => ".appimage",
            Kind::Bin => "",
            Kind::Tar => ".tar.gz",
        }
    }
}

/// Where a source's latest release comes from.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Origin {
    /// "owner/repo" on github.com — latest release asset resolved via the API.
    Github { repo: String },
    /// A direct download URL to a .deb/.AppImage.
    Url { url: String },
    /// A local folder holding release files.
    Local { path: String },
    /// A slug on the private update feed (AppUpdates): `<feed>/<slug>/latest.json`
    /// names the version, the asset URL and its SHA-256, checked before install.
    Appupdates { slug: String },
    /// An app/ref in a configured Flatpak remote. Per-user unless system is true.
    Flatpak {
        remote: String,
        app: String,
        #[serde(default)]
        system: bool,
    },
}

/// One app the manager knows about.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    /// Stable id (also the default dpkg package name / AppImage basename).
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    pub kind: Kind,
    pub origin: Origin,
    /// For `deb`: the dpkg package to query, if different from `id`.
    #[serde(default)]
    pub package: Option<String>,
    /// For `bin`: where the executable lives / installs. Overrides the default
    /// `~/.local/bin/<package>`. A leading `~/` expands to the home dir. Lets
    /// App Manager track a binary you keep in a custom location.
    #[serde(default)]
    pub install_path: Option<String>,
    /// Install updates automatically (on startup / on the background pass).
    /// Off by default; the manager enables it for itself.
    #[serde(default)]
    pub auto_update: bool,
    /// A terminal program: no menu entry is created and the UI says to run it
    /// from a shell instead of offering to open it.
    #[serde(default)]
    pub cli: bool,
}

impl Source {
    pub fn validate(&self) -> anyhow::Result<()> {
        let safe = |s: &str| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && !s.starts_with('-')
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
        };
        anyhow::ensure!(safe(&self.id), "App ID must be a safe, nonempty filename");
        anyhow::ensure!(safe(self.package_name()), "Invalid executable/package name");
        anyhow::ensure!(!self.name.trim().is_empty(), "Name is required");
        anyhow::ensure!(
            (self.kind == Kind::Flatpak) == matches!(self.origin, Origin::Flatpak { .. }),
            "Flatpak kind and Flatpak origin must be used together"
        );
        match &self.origin {
            Origin::Appupdates { slug } => anyhow::ensure!(safe(slug), "Invalid update-feed slug"),
            Origin::Flatpak { remote, app, .. } => {
                anyhow::ensure!(
                    safe(remote) && app.split('/').all(safe),
                    "Invalid Flatpak remote or app ref"
                );
            }
            _ => {}
        }
        if self.id == "com.procomputation.LinuxAppManager" {
            anyhow::ensure!(
                self.kind == Kind::AppImage && self.package_name() == "linux-app-manager",
                "App Manager must keep its AppImage kind and linux-app-manager executable"
            );
        }
        Ok(())
    }
    /// dpkg package name for deb sources (falls back to `id`).
    pub fn package_name(&self) -> &str {
        self.package.as_deref().unwrap_or(&self.id)
    }
}

/// The latest available release for a source.
#[derive(Debug, Clone)]
pub struct Latest {
    pub version: String,
    pub download_url: String,
    // Surfaced in the per-app detail view (roadmap); resolved now so the data
    // is already there when that lands.
    #[allow(dead_code)]
    pub size: Option<u64>,
    #[allow(dead_code)]
    pub notes: Option<String>,
    /// SHA-256 (hex) the download must match, when the origin publishes one.
    pub sha256: Option<String>,
}

/// Compare two version strings leniently: numeric runs compared as numbers,
/// a leading `v` ignored, separators skipped. Good enough for deb tags and
/// AppImage release names alike (it is not full dpkg version semantics).
pub fn compare(a: &str, b: &str) -> Ordering {
    let ta = tokenize(a);
    let tb = tokenize(b);
    for i in 0..ta.len().max(tb.len()) {
        match (ta.get(i), tb.get(i)) {
            (Some(Tok::Num(x)), Some(Tok::Num(y))) => match x.cmp(y) {
                Ordering::Equal => {}
                o => return o,
            },
            (Some(Tok::Word(x)), Some(Tok::Word(y))) => match x.cmp(y) {
                Ordering::Equal => {}
                o => return o,
            },
            // A numeric segment outranks an alpha one at the same position
            // (1.0 > 1.0beta once we compare the extra tail below).
            (Some(Tok::Num(_)), Some(Tok::Word(_))) => return Ordering::Greater,
            (Some(Tok::Word(_)), Some(Tok::Num(_))) => return Ordering::Less,
            // One version has extra trailing tokens: judge them against "nothing".
            (Some(_), None) => return tail_sign(&ta[i..]),
            (None, Some(_)) => return tail_sign(&tb[i..]).reverse(),
            (None, None) => {}
        }
    }
    Ordering::Equal
}

/// Compare a leftover token run against an absent tail: trailing `.0`s are
/// equal (1.4.0 == 1.4), a further number is greater (1.4.1 > 1.4), a word is
/// a pre-release and thus lesser (1.0beta < 1.0).
fn tail_sign(rest: &[Tok]) -> Ordering {
    for t in rest {
        match t {
            Tok::Num(0) => continue,
            Tok::Num(_) => return Ordering::Greater,
            Tok::Word(_) => return Ordering::Less,
        }
    }
    Ordering::Equal
}

enum Tok {
    Num(u64),
    Word(String),
}

fn tokenize(s: &str) -> Vec<Tok> {
    let s = s.trim().trim_start_matches('v');
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut n = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() {
                    n.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(n.parse().unwrap_or(0)));
        } else if c.is_alphabetic() {
            let mut w = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_alphabetic() {
                    w.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Word(w.to_lowercase()));
        } else {
            chars.next(); // skip separators (. - _ + etc.)
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    #[test]
    fn versions() {
        assert_eq!(compare("1.4", "1.3"), Greater);
        assert_eq!(compare("v1.4.0", "1.4"), Equal);
        assert_eq!(compare("1.10", "1.9"), Greater);
        assert_eq!(compare("1.0", "1.0beta"), Greater);
        assert_eq!(compare("2.0.1", "2.0.1"), Equal);
    }
}
