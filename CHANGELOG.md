# Changelog

## Unreleased

- **The release was current but its handoff references still described the old
  project.** Updated the README’s installer behavior, remaining backlog, test
  entry points, and manual commit/push/release/install procedure. Reconciled the
  external Trellis workspace and the Refresher/EOD Summary prompts with v0.1.21,
  project-local build paths, and the settled release policy. The detailed
  2026-11-29 session report lives in AICodeLogs outside the public repository.
  This follow-up changes documentation only; the published and installed
  application remains v0.1.21.

## 0.1.21 — 2026-11-29

- **Finding and updating apps required scanning the whole list and clicking each one.**
  Added local search, sorting, filter chips and Update all (also `/api/update-all`).
  The batch updates installed apps only, continues after failures and reports a summary.
- **The source editor silently rebuilt IDs and reset terminal apps to GUI apps.**
  Editing now keeps the ID and flags, supports every origin, and validates unsafe IDs
  and incompatible Flatpak kinds. Background kind healing preserves concurrent edits.
- **The timer and GUI could still overwrite the same download.** Per-app file locks
  now coordinate install, uninstall and self-install across processes. Bundle swaps
  retain the old install until replacement succeeds; tar updates cannot overwrite
  App Manager’s bundled launcher. Restart older instances after upgrading.
- **GitHub rate limits looked like nonexistent releases, and timer failures stayed in
  the journal.** Five-minute caching plus conditional revalidation reduces requests;
  rate-limit backoff and lookup errors are visible. Failed headless auto-updates also
  use desktop notifications, including failures to resolve the latest release.
- **Flatpak and appearance controls were still roadmap promises.** Added delegation
  to configured Flatpak remotes with explicit user/system scope, and persistent
  System/Light/Dark controls. Flatpak compares commits so same-version rebuilds update.
- **Builds still filled the OS disk after the project drive became ext4.** Cargo,
  AppDirs and bundling tools now live under project `target/`. Tool assets/plugin
  revision are pinned and checksum-verified. Manual release flow is unchanged.
- Added isolated backend, cache, configuration, Flatpak command and GTK regressions.
  The atlas freeze is deliberately outside this change.


## 0.1.20 — 2026-11-25

- **New origin: the private update feed.** `{ "type": "appupdates", "slug": "gapless" }`
  reads `https://updates.procomputation.com/<slug>/latest.json` (AppUpdates) for an app
  whose GitHub repo went private, so the anonymous GitHub API no longer sees its
  releases. It takes `version_name`, and the asset for this machine
  (`appimage-x86_64`, `deb-x86_64`, `tar-x86_64`, `bin-x86_64`). An entry is ignored
  unless its URL is under that slug's folder on the feed and it carries a SHA-256.
- **A download is checked against the published SHA-256 and size before anything
  installs it**, whenever the origin publishes one (the feed always does). A mismatch
  deletes the file and installs nothing. GitHub, URL and local origins are unchanged.
- The local API takes `"appupdates": "<slug>"` when adding or editing a source.
- **Upgrade App Manager before writing an `appupdates` entry**: 0.1.19 and older
  cannot read the origin and then treat the whole `sources.json` as unreadable.

### Also in 0.1.20

- **Docs: the README described the local API only in the roadmap.** It now has
  a "Local API" section (turning it on, changing the port and key, two curl
  examples, a pointer to `docs/API.md`), and the roadmap's CLI list names
  `--api-key`. Documentation only and untagged on purpose: a release with an
  identical binary would push a pointless "update available" to every install.

## 0.1.19 — 2026-10-30

- **New: a local API that can do everything the window can.** Off by default;
  ▾ menu → **Local API…** has the switch, the port (default 8422) and the key.
  List apps, install / update / reinstall / uninstall / open, add, edit and
  remove sources, follow users, import and export, self-install, run the
  auto-update pass, and change the API's own port and key. Loopback only;
  every request needs the key (`Authorization: Bearer` or `X-API-Key`), compared
  in constant time. The key lives in `~/.config/linux-app-manager/api-key`
  (0600); `linux-app-manager --api-key` prints it. The user can type their own
  key or regenerate one, and the old key stops working immediately. Same design
  as Gapless's control API. The full reference is `docs/API.md`, compiled in
  and served at `GET /api/docs`.

  API actions run through the same code path as a click, so they share the
  one-action-per-app guard (a second install of a busy app gets 409, from either
  side) and the window shows the same progress toast and refreshes afterwards.
  A port change binds the new port before releasing the old one, so a taken
  port leaves the API where it was instead of dead.

- **Fix: launching App Manager while it was already open built a second
  window** — which also started a second refresh and a second auto-update pass
  against the same files. A second launch now brings the open window forward.

- **Docs: the README roadmap stopped at v0.1.17.** 0.1.18 shipped on
  2026-10-13 without moving it, so "Shipped through" named the previous release
  and omitted the menu-entry fix ("Open with" passing the file, `MimeType`
  carried over). The roadmap now reads through v0.1.18. "Next" is unchanged —
  search/sort/filter chips, Update-all, Flatpak passthrough and themes are all
  still unbuilt (checked against the source, not assumed).

  Documentation only, and deliberately untagged: the binary is unchanged, and a
  release with an identical binary would push a pointless "update available" to
  every install, App Manager's own entry included.

## 0.1.18 — 2026-10-13

- **Fix: "Open with" launched an installed app without the file.** The menu
  entry written for an unpacked AppImage was a fixed template — `Exec=<AppRun>`,
  `Categories=Utility;` — that threw away the app's own `.desktop` file. The
  `%F`/`%U` field code went with it, so a file manager's double-click started the
  app with no argument at all, and `MimeType` went too, so the app was not
  offered for its file types in the first place. The written entry now carries
  the shipped entry's field codes, `MimeType`, `Categories`, `GenericName`,
  `Comment`, `Keywords`, `StartupWMClass` and `StartupNotify`. Reinstall or
  update an app to rewrite its entry.

## 0.1.17 — 2026-08-04

- **Fix: a second click on Update killed the download the first click had
  already started.** Every install of an app downloads to the same cache path,
  `~/.cache/linux-app-manager/<id>.appimage`. Nothing stopped two installs of
  one app running at once, and when they did, the second one truncated and
  rewrote the file the first was about to unpack — Linux refuses to exec a file
  that anyone still holds open for writing, so the first install died on
  `ETXTBSY` ("Text file busy"). The symptom was self-sustaining: a 126 MB
  AppImage download showed **no progress of any kind** (the clicked button just
  went grey), which reads as "nothing happened", which invites the second click
  that breaks it.

  Three fixes, because the bug had three halves:

  - **An install now shows that it's running.** Clicking Install/Update raises a
    toast — "Downloading the <name> update… this can take a few minutes" — that
    stays up until the action reports back, instead of leaving a long download
    completely invisible.
  - **One action per app at a time.** Both the UI and `backends::install` refuse
    a second action for an app that already has one running, and say so. The
    guard is keyed on the app id, not the widget: the row and the detail page
    each build their own button, and a Refresh mid-download used to rebuild the
    row with a fresh, sensitive one. Rebuilt buttons now come back greyed while
    their app is busy.
  - **`ETXTBSY` is retried, not fatal.** The in-process guard can't see the
    systemd `--auto-update` timer, which is a separate process writing to the
    same cache path. The unpack now waits out a concurrent writer (200ms
    doubling to ~3s) instead of failing an install that was about to work.

  Also fixed on the way past: a failed unpack left an empty `.<id>.extract`
  directory behind on every attempt, because the error path returned before the
  cleanup.

- **Docs: the README roadmap described a less capable app than the one in the
  repo.** It still listed the per-app detail view, the systemd background update
  check and in-app self-update as "Next" — all three shipped between 0.1.1 and
  0.1.16 — and its "Shipped in v0.1" line named only the `deb` and `appimage`
  backends, omitting `bin` and `tar`, which between them cover half the official
  list. The roadmap now states what actually shipped through 0.1.16, including
  the headless CLI, and keeps only the genuinely unbuilt items (search/sort/
  filter chips, Update-all, Flatpak passthrough, themes) under "Next".

  Documentation only; it was held back from release deliberately, and ships
  here alongside the fix above.

## 0.1.16 — 2026-07-24

- **Fix: the Install/Update button could click into a void.** Network requests
  (release lookups and the actual download) had **no timeout**, so a stalled
  connection to GitHub or its asset CDN hung the worker thread forever — the
  button greyed on click, no error toast fired, and the list never refreshed:
  "clicked and nothing happened." All HTTP now uses a shared agent with a 10s
  connect / 30s per-read timeout, so a stall fails fast with a visible error
  instead of hanging. (The read timeout is per socket read, so large downloads
  that keep streaming are unaffected.)
- **No more silent outcomes.** A successful non-terminal install now toasts
  "Installed <name>" (previously only the row redrew — invisible if the refresh
  then couldn't resolve versions); an unresolved release reports "couldn't reach
  GitHub… possibly rate-limited" instead of a silent no-op; and a worker thread
  that dies without reporting now toasts "Action interrupted" instead of nothing.
- **"Version unknown" is no longer a dead end.** An app that App Manager didn't
  install itself (hand-copied, pre-placed, or apt) has no version sidecar and no
  readable version, so it honestly shows "Installed · version unknown" — but the
  row only offered **Open**, with no way to adopt the real version. When a
  downloadable release exists, the primary button is now **Reinstall**: it
  fetches the current release and records its version, clearing the "unknown" in
  one click. (Open returns once the version is known.)

## 0.1.15 — 2026-07-22

- **Importing the official list now subscribes you to the maintainer, so new
  apps arrive on their own.** `official-config.json` gained a `follow` field
  (`["PortableDiag"]`); "Import official list" (and `--import-official`) adds
  those accounts to your follows, discovers their installable repos immediately,
  and — because follow is a standing subscription — auto-picks-up every repo
  they publish *later* with no re-import and no edit to the config. Curated
  `sources` still exist to give flagship apps polished names; a curated entry
  wins over the auto-discovered one for the same repo. Net effect: the
  maintainer no longer hand-adds each release to the official list.

## 0.1.14 — 2026-07-22

- **Fix: versioned bare-binary releases were dropped as "uninstallable."**
  Repos whose only release asset is a bare executable named with its version
  (e.g. `trellis-0.16.2-linux-x86_64`) never appeared — from Follow-user,
  quick-add, or the official list. Bare-binary detection used "the name has no
  dot" as a proxy for "no extension," but a version like `0.16.2` carries dots,
  so the asset was rejected. Detection now recognizes a binary by ruling out
  what it *isn't* (packages, archives, checksums/signatures, docs, other-OS
  installers) instead, so versioned single-binary releases install like any
  other. Added `trellis` to the official list.

## 0.1.13 — 2026-07-20

- **Fix: updates that never cleared.** An app that changed packaging between
  releases (e.g. Gapless going from a bare `bin` to an `appimage`) kept showing
  "update available" even right after a successful update. Detection read the
  *old* kind's version sidecar first, reporting the stale pre-migration version
  forever. It now reads the sidecar matching the app's current kind first, and
  every install removes the previous kind's leftovers (orphaned binary/bundle
  and its stale sidecar) — which also clears out the old, often-broken bare
  binary that lingered in `~/.local/bin`.

## 0.1.12 — 2026-07-20

- **`--install <id>` CLI command** — install or update one app by id or name
  without the GUI (mirrors the Install button). Makes headless installs and
  testing possible.
- **Terminal apps are now reachable** — installing a `cli` app (e.g. Riptide)
  ensures `~/.local/bin` is on your PATH by adding a line to `~/.profile`
  (idempotent; only if it's missing). Riptide is a command-line downloader with
  no window — after installing, open a **new** terminal and run `riptide <url>`.
  The install message now says this explicitly.

## 0.1.11 — 2026-07-20

- **Every installed app now shows up in the app menu.** `bin` and `tar`
  installs write a menu entry with an absolute Exec path (previously they
  landed silently in `~/.local/bin` — "installed" with nothing to click).
- **AppImages are unpacked on install** (to
  `~/.local/share/linux-app-manager/apps/<id>`) and the menu entry runs their
  AppRun directly — launching an installed app no longer involves FUSE or the
  AppImage runtime. The app's own icon is picked up from the unpacked tree. A
  custom `install_path` still keeps the plain `.AppImage` file at that path.
- **New `cli` source flag** for terminal tools (e.g. riptide): no bogus menu
  entry, no Open button; the UI and install toast say to run it from a shell
  instead.
- **Official-list import no longer duplicates discovered apps** — merging
  matches on the GitHub repo as well as the id, so a curated entry replaces
  the auto-discovered entry for the same repo.
- Child apps are launched with `$APPDIR`/`$APPIMAGE` scrubbed so another
  app's AppRun can't resolve against App Manager's own tree.

## 0.1.10 — 2026-07-20

- **Self-install now unpacks the AppImage into a plain-files bundle**
  (`~/.local/share/linux-app-manager/app`) with a small launcher at
  `~/.local/bin/linux-app-manager`. Launching the installed app is a plain
  exec — it no longer depends on FUSE or the AppImage runtime working on the
  target machine, which could leave the 0.1.9-style installed AppImage
  unlaunchable from the menu on some setups. Self-updates refresh the same
  bundle, and a bare-binary release can never overwrite the launcher and
  strand the app without its libraries again.
- **Menu caches refreshed after installs** — `update-desktop-database`,
  KDE's `kbuildsycoca`, and the icon cache are nudged after (self-)installs,
  so the menu entry stops pointing at a stale location (KDE could otherwise
  keep launching an old Exec line long after the .desktop file changed —
  "Could not find the program …").

## 0.1.9 — 2026-07-20

- **Fix: self-install from the AppImage no longer breaks** — clicking Install
  (or `--install-self`) while running from the AppImage used to copy the *bare
  binary* out of the temporary AppImage mount into `~/.local/bin`. That copy
  left all the bundled GTK/libadwaita libraries behind, so the installed app
  died with "cannot open shared object file" on machines without them — the
  exact problem the AppImage exists to solve. It now installs the **whole
  .AppImage** to `~/Applications` (the same place managed AppImages live) and
  points the menu entry there.
- **Fix: menu entry always launches** — the installed `.desktop` entry now uses
  the absolute path of the installed copy; it used to rely on `~/.local/bin`
  being on the launcher's `$PATH`, which not every distro guarantees.

## 0.1.8 — 2026-07-20

- **Self-healing `kind`** — if an app's stored `kind` no longer matches its
  release (e.g. the author switched a cargo-dist `.tar.gz` to a bare binary),
  App Manager now re-detects it on Refresh and updates the list automatically —
  previously the entry silently became uninstallable until you re-added it. The
  re-detection reuses the release data already fetched, so it costs no extra API
  calls and only runs when the stored kind matches nothing.

## 0.1.7 — 2026-07-20

- **Follow is now a real subscription** — "Follow GitHub user…" remembers the
  account (in `follows.json`); App Manager re-scans followed accounts on startup
  and on Refresh and auto-merges any **newly published** installable repos. It
  used to be a one-shot import, so repos created after you followed never showed
  up until you followed again. New `--discover` CLI runs the same re-scan.
  (Network note: one release lookup per repo per followed account each scan — a
  large or many-repo account eats into the anonymous 60-req/hour GitHub limit;
  set `$GITHUB_TOKEN` to raise it.)

## 0.1.6 — 2026-07-20

- **Tarball releases** — a new `tar` kind installs apps shipped as
  `.tar.gz`/`.tar.xz`/`.tar.zst` archives (the cargo-dist / common Rust layout):
  it downloads, extracts, finds the executable inside, and drops it in
  `~/.local/bin` — no root, version tracked in a sidecar, managed like `bin`
  after that. **Fix:** Follow-GitHub-user and quick-add now surface repos whose
  only release asset is a tarball (e.g. `riptide`), which were previously
  detected as uninstallable and silently dropped from the list.

## 0.1.5 — 2026-07-20

- **Self-contained AppImage** — `scripts/build-appimage.sh` bundles the whole
  GTK4 + libadwaita stack (~100 shared objects, pixbuf loaders, GIO modules,
  icon theme, gsettings schemas) into one `dist/LinuxAppManager-x86_64.AppImage`.
  Copy it to any distro and run — **no system packages on the target**. Fixes a
  fresh **KDE / Kubuntu** box dying on `libadwaita-1.so.0: cannot open shared
  object file` (Plasma doesn't ship libadwaita) without touching the target's
  package set. Verified: libadwaita/gtk-4 resolve to the bundled copies and the
  binary loads and runs.
- **Runtime-dependency preflight** — for the apt-based install path,
  `scripts/install.sh` checks for `libgtk-4-1` / `libadwaita-1-0` and installs
  any that are missing via pkexec/apt. README documents both paths.

## 0.1.4 — 2026-07-19

- **Public-only auth** — App Manager never reads your `gh` login; it uses the
  anonymous public API by default. A token is sent only from an explicit
  `$GITHUB_TOKEN`/`$GH_TOKEN` env var (opt-in). Follow-user lists public repos.
- **Method-agnostic install detection** — an app is detected however it was
  installed (dpkg, `~/.local/bin`, `~/Applications`, `$PATH`, or a custom
  `install_path`), regardless of its declared `kind`.
- **AppImage** detection honors a custom `install_path` and reports a present
  AppImage as installed even without a sidecar (matches `bin`).

## 0.1.3 — 2026-07-19

- **Quick add** — ＋ Add takes a single GitHub repo/URL and auto-detects the
  name, description, and installable kind (with a "Manual…" fallback). Also
  `--add <repo>`.
- **Self-install** — running a loose binary (USB, repo dir, fresh download)
  offers to install itself into `~/.local/bin` by copying the running
  executable — offline, no download — with an embedded icon + menu entry. Also
  `--install-self`.

## 0.1.2 — 2026-07-19

- **Follow a GitHub user** — enumerate an account's repos (your own private ones
  too, via your token) and auto-add those with a release installable on this
  host; kind auto-detected. `▾ menu > Follow GitHub user…` / `--follow-user`.
- **Architecture-aware asset selection** — picks the host-arch `.deb`/`.AppImage`
  (was taking the first, e.g. arm64 on x86_64).
- **Edit / Remove from list** on each app; **Uninstall** relabelled (distinct
  from removing the source entry).
- **Custom install path** for `bin` apps — track/update a binary in any location
  (leading `~/` expands), not just `~/.local/bin`.
- **App icon + .desktop + `scripts/install.sh`** for a proper menu install.
- Honest **"version unknown"** display for self-built binaries (no phantom update
  arrow); **no "Open"** on App Manager's own entry.

## 0.1.1 — 2026-07-19

- **App detail page** — clicking a row pushes a page with the description,
  details (status / installed / latest / size / kind / source), release notes
  from the GitHub release, and actions (install / update / open / remove +
  auto-update toggle).
- **Fix: private-repo asset downloads** — resolve via the authenticated asset
  API URL and follow the pre-signed redirect unauthenticated. Previously
  `browser_download_url` returned an HTML login page, so private installs/updates
  silently failed.

## 0.1.0 — 2026-07-19

Later in 0.1.0 dev:

- **`bin` backend** — single executables in `~/.local/bin`, version tracked in a
  config sidecar; `--list` flag dumps the catalog headlessly.
- **Private-repo auth** — GitHub API calls send `$GITHUB_TOKEN`/`$GH_TOKEN` or
  the `gh auth token`, so private repos resolve.
- **Sharing / config** — `official-config.json` in the repo as the curated list;
  header ▾ menu with **Import official list / Import from file / Export config**;
  a **+ Add app** dialog. Import merges by `id`. Toasts via AdwToastOverlay.

Initial skeleton:

First working skeleton. The Linux twin of the Android App Manager.

- Catalog list: installed-vs-latest per app, mirroring the Android phrasing
  (`Installed 1.3 → 1.4` / `Up to date · 1.4` / `Not installed · Latest 1.4`).
- Sources: GitHub releases (asset auto-resolved by kind), direct URL, local folder.
- Backends:
  - `deb` — install/remove via `apt` behind pkexec/polkit; version via `dpkg-query`.
  - `appimage` — installed into `~/Applications` with a `.desktop` entry and a
    `.version` sidecar; no root.
- Actions: Install / Update / Open / Remove, run off the UI thread.
- Refresh re-reads the catalog.
- Ships in its own source list, ready to self-update.
- GTK4 + libadwaita UI; builds to an ext4 target dir (source is on exfat).
