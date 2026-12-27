#!/usr/bin/env bash
# Packs a release build of Stiva as an AppImage: stiva-<version>-linux-x86_64.AppImage.
#
#   packaging/linux/build-appimage.sh <version> [binary] [output folder]
#
# The binary is target/release/stiva and the output folder is dist/ unless said otherwise. Nothing is bundled
# but the program: what it needs (libxcb, libxkbcommon and libxkbcommon-x11, the driver for Vulkan or OpenGL, D-Bus) is
# part of a desktop, and a copy of the keyboard library older than the system's could not read its layouts. ffmpeg is
# not shipped either, Stiva asks for it on the first run.
#
# The AppImage carries its update information, so Gear Lever, AppImageUpdate and the like can tell that a newer
# release exists and fetch only what changed: "gh-releases-zsync" names the GitHub releases of this repository and
# the file that holds the checksums of the blocks, stiva-<version>-linux-x86_64.AppImage.zsync. That file is written
# next to the AppImage and has to be attached to the release together with it. It needs zsyncmake (package zsync);
# NO_UPDATE_INFO=1 packs an AppImage without any of this.
#
# appimagetool is taken from $APPIMAGETOOL when that is set, and downloaded otherwise.
set -euo pipefail

version=${1:?usage: build-appimage.sh <version> [binary] [output folder]}
binary=${2:-target/release/stiva}
out=${3:-dist}

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(cd "$here/../.." && pwd)
mkdir -p "$out"
out=$(cd "$out" && pwd)
binary=$(cd "$(dirname "$binary")" && pwd)/$(basename "$binary")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
appdir=$work/Stiva.AppDir

# The folders as a Linux desktop expects them, and the same files at the top for the AppImage itself.
install -Dm755 "$binary" "$appdir/usr/bin/stiva"
install -Dm644 "$root/assets/icon-256.png" "$appdir/usr/share/icons/hicolor/256x256/apps/stiva.png"
sed "s/^Type=Application$/Type=Application\nX-AppImage-Version=$version/" "$here/stiva.desktop" >"$work/stiva.desktop"
install -Dm644 "$work/stiva.desktop" "$appdir/usr/share/applications/stiva.desktop"
install -m644 "$work/stiva.desktop" "$appdir/stiva.desktop"
install -m644 "$root/assets/icon-256.png" "$appdir/stiva.png"
ln -s stiva.png "$appdir/.DirIcon"
ln -s usr/bin/stiva "$appdir/AppRun"

tool=${APPIMAGETOOL:-}
if [ -z "$tool" ]; then
  tool=$work/appimagetool
  curl -fsSL --retry 3 -o "$tool" \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$tool"
fi

update=()
if [ -z "${NO_UPDATE_INFO:-}" ]; then
  command -v zsyncmake >/dev/null || { echo "zsyncmake is missing (package zsync); install it, or set NO_UPDATE_INFO=1" >&2; exit 1; }
  update=(-u "gh-releases-zsync|echidistanti|stiva|latest|stiva-*-linux-x86_64.AppImage.zsync")
fi

# Runs appimagetool without FUSE, which a build machine or a container may not have. It writes the .zsync into the
# folder it runs in, so it runs in the output folder.
(cd "$out" && ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" --no-appstream "${update[@]}" "$appdir" "stiva-$version-linux-x86_64.AppImage")
echo "$out/stiva-$version-linux-x86_64.AppImage"
if [ ${#update[@]} -gt 0 ]; then
  test -f "$out/stiva-$version-linux-x86_64.AppImage.zsync" || { echo "no .zsync was written next to the AppImage" >&2; exit 1; }
  echo "$out/stiva-$version-linux-x86_64.AppImage.zsync"
fi
