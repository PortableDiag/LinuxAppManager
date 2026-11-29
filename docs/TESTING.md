# Verification

All build output and test homes live in the project’s `target/` directory.
The installed OS-disk release is not replaced by these checks.

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo fmt --check
cargo build --offline
python3 scripts/smoke-test.py
scripts/build-appimage.sh
LAM_SMOKE_BINARY="$PWD/dist/LinuxAppManager-x86_64.AppImage" \
  APPIMAGE_EXTRACT_AND_RUN=1 python3 scripts/smoke-test.py
python3 scripts/self-bundle-smoke-test.py
```

The regular suite has 36 passing tests and one display-dependent GTK test.
`scripts/smoke-test.py` explicitly runs that GTK test under `gtk4-broadwayd`,
then exercises the running app’s API and CLI. It checks all origin editors,
stable IDs and flags, sorted/filtered row identity, appearance, batch updates,
busy responses, responsive status calls, and desktop notification dispatch.
It uses a temporary home and a loopback Broadway display, not the active desktop.
Test artifacts/logs stay under `target/smoke-*` for inspection.

The self-bundle check installs the built AppImage into a temporary home, hides
the original artifact, checks launch, then updates through the catalog using
that same artifact under a newer fixture version. It verifies the launcher and
bundled libadwaita survive. It never changes the real installed copy.

With `flatpak` available on PATH:

```sh
python3 scripts/flatpak-smoke-test.py
```

This exports a tiny local runtime/application, adds an unsigned **test-only**
remote inside its temporary home, installs via App Manager, publishes another
commit, checks update detection, updates via App Manager, and uninstalls the
fixture with Flatpak. No host remote is modified. The fixture is not intended
to launch a desktop application; real system-scope polkit interaction remains
outside these automated checks. The unit suite also checks the delegated
user/system command arguments.

Validated on 2026-11-29 with Flatpak 1.14.6 unpacked locally (no system package
installation), and with the v0.1.21 AppImage. AppImage SHA-256:
`2b378e6b84cd8d9975134c3f1990b2191fea0e9a354f3aaaedd58c4db4497d33`.

The atlas freeze is not investigated by these tests.
