#!/usr/bin/env bash
# Build a fully self-contained AppImage of App Manager.
#
# The binary dynamically links the whole GTK4 + libadwaita stack (~100 shared
# objects). GNOME desktops have them; a fresh KDE/Kubuntu box does not ship
# libadwaita, so a bare binary dies on "libadwaita-1.so.0: cannot open shared
# object file". This bundles GTK4, libadwaita, their transitive libs, the
# gdk-pixbuf loaders, GIO modules, icon theme and gsettings schemas into one
# file you copy to any distro and run — no system packages on the target.
#
# Output: dist/LinuxAppManager-x86_64.AppImage
set -euo pipefail

APP_ID=com.procomputation.LinuxAppManager
REPO="$(cd "$(dirname "$0")/.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO/target}"
TARGET_DIR="$CARGO_TARGET_DIR"
BIN="$TARGET_DIR/release/linux-app-manager"
TOOLS="$REPO/target/appimage-tools"
WORK="$REPO/target/appimage-build"
APPDIR="$WORK/AppDir"
DIST="$REPO/dist"
export TMPDIR="${TMPDIR:-$REPO/target/tmp}"
mkdir -p "$TMPDIR"

# AppImage tools are themselves AppImages — extract-and-run avoids needing FUSE.
export APPIMAGE_EXTRACT_AND_RUN=1
# Tell the GTK plugin we are a GTK4 app (it otherwise guesses).
export DEPLOY_GTK_VERSION=4

fetch() {  # fetch URL DEST SHA256; verify cached tools too
  local url="$1" dest="$2" sha="$3"
  if [ ! -f "$dest" ]; then
    echo "  ↓ $(basename "$dest")"
    curl -f#L --retry 3 -H 'Accept: application/octet-stream' -o "$dest.part" "$url"
    mv "$dest.part" "$dest"
  fi
  if ! printf '%s  %s\n' "$sha" "$dest" | sha256sum --check --status; then
    echo "error: tool checksum mismatch: $dest" >&2
    return 1
  fi
  chmod +x "$dest"
}

echo "==> Building release binary"
cargo build --release --manifest-path "$REPO/Cargo.toml"
[ -x "$BIN" ] || { echo "error: release binary not found at $BIN" >&2; exit 1; }

echo "==> Fetching bundling tools into $TOOLS"
mkdir -p "$TOOLS"
# Immutable release-asset IDs + checksums, and a pinned GTK plugin commit.
fetch "https://api.github.com/repos/linuxdeploy/linuxdeploy/releases/assets/699514588" \
      "$TOOLS/linuxdeploy-x86_64.AppImage" "df908b19f1ed1cdafa79508d415aa12d6c56ce4d56d4149aa8c09286718706e5"
fetch "https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/7a3fbc31a9e5075073ff8790f26effbac5f84453/linuxdeploy-plugin-gtk.sh" \
      "$TOOLS/linuxdeploy-plugin-gtk.sh" "b0f4cbc684a0103a9651f0955b635eaea0096b3a66c0f5a2c2aa337960375171"
fetch "https://api.github.com/repos/AppImage/appimagetool/releases/assets/715388534" \
      "$TOOLS/appimagetool-x86_64.AppImage" "e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03"

echo "==> Assembling AppDir"
rm -rf "$WORK"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/scalable/apps"
install -m755 "$BIN" "$APPDIR/usr/bin/linux-app-manager"
install -m644 "$REPO/data/$APP_ID.desktop" "$APPDIR/usr/share/applications/$APP_ID.desktop"
install -m644 "$REPO/data/$APP_ID.svg" \
        "$APPDIR/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg"

echo "==> Running linuxdeploy + gtk plugin"
PATH="$TOOLS:$PATH" "$TOOLS/linuxdeploy-x86_64.AppImage" \
  --appdir "$APPDIR" \
  --plugin gtk \
  --desktop-file "$APPDIR/usr/share/applications/$APP_ID.desktop" \
  --icon-file "$APPDIR/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg" \
  --executable "$APPDIR/usr/bin/linux-app-manager"

echo "==> Packing AppImage"
( cd "$WORK" && PATH="$TOOLS:$PATH" ARCH=x86_64 \
    "$TOOLS/appimagetool-x86_64.AppImage" AppDir "LinuxAppManager-x86_64.AppImage" )

mkdir -p "$DIST"
OUT="$DIST/LinuxAppManager-x86_64.AppImage"
# Keep the distributable in dist/.
cp -f "$WORK/LinuxAppManager-x86_64.AppImage" "$OUT"
chmod +x "$OUT"
echo
echo "Built: $OUT ($(du -h "$OUT" | cut -f1))"
echo "Copy that single file to the other box and run it — no apt install needed."
