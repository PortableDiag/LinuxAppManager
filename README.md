# Linux App Manager

A small, private **sideload/catalog manager for your own Linux apps** — the Linux
twin of the [Android App Manager](https://github.com/PortableDiag/AppManager). It shows
each app's **installed version** next to the **latest version** you've published, and
gives you one-click **Install / Update / Open / Remove** for every app in your catalog —
no app store, no accounts, no analytics.

> App id `com.procomputation.LinuxAppManager` · GTK4 + libadwaita · Rust ·
> targets Ubuntu / Debian / Kubuntu (GTK 4.12+, libadwaita 1.5+)

Like the Android version, **App Manager shows up in its own list and updates itself.**

---

## What it does

- **One list, two versions per app.** Each card shows `Installed 1.3 → 1.4` when an update
  is waiting, `Up to date · 1.4` when it isn't, or `Not installed · Latest 1.4` for apps
  you haven't put on this machine yet.
- **One-click actions** per app: **Install / Update** (download + install), **Open**
  (launch), **Remove** (uninstall).
- **Multiple install methods, one catalog.** A source declares its `kind`, and the right
  backend handles it:
  - **`deb`** — installed through `apt` behind **pkexec/polkit** (the system auth dialog
    is the Linux equivalent of Android's per-app install confirmation). Version read via
    `dpkg-query`.
  - **`appimage`** — unpacked into `~/.local/share/linux-app-manager/apps/<id>`
    and launched through AppRun, with its bundled libraries and desktop metadata.
    No FUSE needed. A custom install path keeps the original AppImage file.
  - **`bin`** — a single executable in `~/.local/bin`, replaced atomically.
  - **`flatpak`** — delegates to a configured Flatpak remote, user or system scope.
    Flatpak owns its files, signatures, dependencies and launchers.
  - **`tar`** — a `.tar.gz`/`.tar.xz`/`.tar.zst` release archive (the cargo-dist /
    common Rust layout). The executable is extracted out of it into `~/.local/bin`,
    no root, version tracked in a sidecar — managed like `bin` from there on.
- **Refresh** re-reads the catalog and re-checks what's installed.

It never phones home. The only network it touches is the source URLs **you** give it.

---

## Where it gets apps

The catalog is built from a list of **sources** in `~/.config/linux-app-manager/sources.json`.
Each source is one app:

```json
[
  {
    "id": "com.procomputation.Gapless",
    "name": "Gapless",
    "kind": "appimage",
    "origin": { "type": "github", "repo": "PortableDiag/gapless" }
  },
  {
    "id": "myapp",
    "name": "My App",
    "kind": "deb",
    "package": "myapp",
    "origin": { "type": "github", "repo": "you/myapp" }
  }
]
```

**Origin types:**

- **`github`** — `{ "type": "github", "repo": "owner/repo" }`. The latest release's asset
  matching the app's `kind` (`.deb` / `.AppImage`) is found automatically via the GitHub
  API — no asset URL to construct.
- **`url`** — `{ "type": "url", "url": "http://host/app.deb" }`. A direct download.
- **`local`** — `{ "type": "local", "path": "/media/.../apks" }`. Highest-versioned
  matching file in a folder wins.
- **`appupdates`** — `{ "type": "appupdates", "slug": "gapless" }`. The private update
  feed at `updates.procomputation.com/<slug>/latest.json`, for apps whose GitHub repo is
  private. The download must match the feed's SHA-256 and size before it is installed.
  Needs App Manager 0.1.20 or later: older ones cannot read this origin and then see no
  sources at all.

On first run a default `sources.json` is written that contains **only App Manager itself**,
so it can update itself out of the box.

### Adding apps & sharing the list

- **＋ (header)** — add one app from a dialog: name, GitHub `owner/repo`,
  executable/package name, and kind.
- **▾ menu (header):**
  - **Follow GitHub user…** — subscribe to an account: adds every repo of theirs
    with a release installable on this machine. It's remembered, so **new repos
    they publish are picked up automatically** on later startups and on Refresh
    (not a one-time import). Followed accounts live in `follows.json`; a manual
    re-scan is `--discover`.
  - **Import official list** — pulls the curated `official-config.json` from this
    repo and merges it in. It also **subscribes you to the maintainer's GitHub
    account** (the list's `follow` field), so every app they publish afterwards
    is auto-discovered on later startups — you import once and stay current
    without re-importing. Curated entries just give flagship apps polished names;
    everything else arrives automatically via the follow.
  - **Import from file…** — load a `sources.json` or exported config someone shared.
  - **Export config…** — write your list as a shareable `{version, sources}` file
    (drop it straight into a repo as an official list).

Imports **merge by `id` or GitHub repository** — incoming entries add or replace, existing ones stay.
`kind` is one of `bin` / `appimage` / `deb` / `tar` / `flatpak`.

### Flatpak apps

Install Flatpak and configure the desired remote first. Add via **＋ → Manual…**:
choose the Flatpak origin and kind, enter the app ID (or full ref), remote name,
and optionally select system installation. Default is per-user. No remote is added
automatically. A source document can also contain:

```json
{"id":"org.gnome.Calculator", "name":"Calculator", "kind":"flatpak",
 "origin":{"type":"flatpak", "remote":"flathub", "app":"org.gnome.Calculator", "system":false}}
```

Flatpak updates compare commit IDs, including rebuilds with an unchanged version.
Install/update/uninstall delegate to noninteractive `flatpak` commands; system-scope
operations may need the system’s authorization agent. App data is preserved on uninstall.

### Reliability and appearance

Search and filter the loaded list without network requests. **▾ → Appearance…**
sets System, Light or Dark and persists the choice. Source edits keep stable IDs,
origin types and terminal flags.

GitHub results are cached for five minutes, then conditionally revalidated using
ETag/Last-Modified. Lookup and rate-limit errors appear in the list and API, and
failed timer updates also send a desktop notification (requires `notify-send` and
a desktop notification service). Per-app file locks prevent GUI/timer/CLI installs
or removals from overlapping; older running versions must be restarted after upgrading.

### Local API

Off by default. **▾ menu → Local API…** switches it on and sets the port
(default **8422**) and the key. You can type your own key (16+ characters, then
✓) or regenerate a random one; either way the old key stops working at once.

It listens on `127.0.0.1` only and can do everything the window can: list apps,
install / update / reinstall / uninstall / open, add / edit / remove sources,
follow users, import / export, self-install, and change its own port and key.

```sh
KEY=$(linux-app-manager --api-key)
curl -s -H "Authorization: Bearer $KEY" http://127.0.0.1:8422/api/apps
curl -s -X POST -H "Authorization: Bearer $KEY" http://127.0.0.1:8422/api/apps/Gapless/update
```

Full reference: [`docs/API.md`](docs/API.md), also served by the running app at
`GET /api/docs`. The API lives in the window's process — it is up while App
Manager is open.

---

## Build

Rust + the GTK4 / libadwaita development packages:

```bash
sudo apt install libgtk-4-dev libadwaita-1-dev build-essential
cargo build --release
```

Builds go to the project’s `target/` directory. The project drive is ext4.
`CARGO_TARGET_DIR` can override this when needed.

### Runtime dependencies

The binary is dynamically linked against the GTK4 and libadwaita **runtime** libraries
(`libgtk-4-1`, `libadwaita-1-0`) — distinct from the `-dev` packages above. GNOME
desktops already have them; a fresh **KDE / Kubuntu (Plasma)** box usually does **not**
ship libadwaita, so the app dies on launch with:

```
libadwaita-1.so.0: cannot open shared object file: No such file or directory
```

`scripts/install.sh` prefers the built AppImage and its bundled installer. Only a
fresh loose-binary installation checks and installs missing runtime libraries via
pkexec/apt; it refuses to overwrite an existing bundled installation with a bare
binary. To install runtime libraries by hand:

```bash
sudo apt install libgtk-4-1 libadwaita-1-0
```

### Self-contained build (no system libraries)

To run on a machine where you **won't** install GTK/libadwaita — e.g. a KDE box you
don't want to pollute — build a single-file AppImage that carries the entire GTK4 +
libadwaita stack with it:

```bash
scripts/build-appimage.sh          # → dist/LinuxAppManager-x86_64.AppImage
```

Copy that one file to the other machine, `chmod +x`, and run it. Nothing is installed
system-wide; it uses its own bundled libraries. Tools and AppDirs are assembled
under `target/`; tool downloads are pinned and checksum-verified. The installed
release at `~/.local/bin/linux-app-manager` uses a complete bundle on the OS disk,
so it works with the project drive unmounted. Releases are still built and published
by hand; there is no CI release workflow.

---

## Roadmap

Shipped through **v0.1.21**: GitHub / URL / local / AppUpdates / Flatpak sources; all five backends
(`deb`, `appimage`, `bin`, `tar`, `flatpak`); installed-vs-latest list; install / update /
open / remove / reinstall; refresh; per-app detail view (release notes, download
size, source, kind); follow-a-GitHub-user as a standing subscription;
import/export and the curated official list; background update checks via a
systemd user timer; in-app self-update; a headless CLI (`--list`, `--install`,
`--install-self`, `--auto-update`, `--follow-user`, `--discover`,
`--import-official`, `--import`, `--export`, `--api-key`); and a visible, non-overlapping
install — a download shows progress, and one app runs one action at a time; and
menu entries that keep an unpacked AppImage's own `Exec` field codes and
`MimeType`, so "Open with" passes the file; and a local HTTP API (off by
default) that can do everything the window can — see `docs/API.md`.

The former “Next” items are implemented: search, name/update/installed sorting,
All/Updates/Installed/Not-installed filters, Update all, Flatpak passthrough, and
System/Light/Dark appearance. Update all updates installed apps with available
updates regardless of their auto-update flag; it never installs absent apps.

Remaining work: the atlas freeze is unresolved and explicitly deferred; catalog
lookups are still sequential, and a last-checked indicator and version pinning/
downgrades remain backlog ideas. Real system-scope Flatpak authorization and
launching a full Flatpak desktop application are not covered by the fixture tests.
The manual release process is settled; lack of CI is not an unfinished feature.


## Verification and completing work

See [docs/TESTING.md](docs/TESTING.md) for the regular suite and isolated GTK/API,
Flatpak and packaged self-install/self-update checks. At v0.1.21: 36 regular tests
pass, and the display-dependent GTK test is run explicitly by the smoke script.

Completed application changes must be committed, pushed, released and installed
locally, without attribution trailers or signatures; see [AGENTS.md](AGENTS.md).
The manual sequence is:

```sh
scripts/build-appimage.sh
# Run the checks in docs/TESTING.md, then commit all intended source/docs changes.
git tag vX.Y.Z
git push --atomic origin main refs/tags/vX.Y.Z
gh release create vX.Y.Z dist/LinuxAppManager-x86_64.AppImage \
  --repo PortableDiag/LinuxAppManager --verify-tag --latest \
  --title "vX.Y.Z" --notes-file target/release-notes.md
APPIMAGE_EXTRACT_AND_RUN=1 TMPDIR="$PWD/target/tmp" \
  dist/LinuxAppManager-x86_64.AppImage --install-self
```

Verify the published asset SHA-256 against `dist/`, check the installed version
sidecar at `~/.config/linux-app-manager/versions/com.procomputation.LinuxAppManager`,
and run `~/.local/bin/linux-app-manager --help`. The launcher must resolve to the
OS-disk bundle, not project `target/`. Restart any older running GUI after updating.
Partial local tag history is normal; compare the current release and remote refs.

Session reports are saved outside this public repository in
`/media/veracrypt1/AICodeLogs/linuxappmanager-SESSION-YYYY-MM-DD.md`. Read the newest
report alongside the changelog and Trellis workspace; fixes made in another
project's session may be recorded in that project's report.

## License

MIT.
