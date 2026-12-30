#!/bin/bash
# Makes the Linux downloads from the program of build-linux.sh: a .deb for
# Debian, Ubuntu, Mint and their like, an .rpm for Fedora, openSUSE and theirs,
# and an AppImage that runs on nearly all others without installing.
#
# Needs dpkg-deb, rpmbuild, mksquashfs, rsvg-convert, and APPIMAGE_RUNTIME: the
# file runtime-x86_64 from https://github.com/AppImage/type2-runtime/releases
#
# usage: scripts/package-linux.sh PROGRAM
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
program=$(realpath "$1")
: "${APPIMAGE_RUNTIME:?the runtime of AppImages}"
runtime=$(realpath "$APPIMAGE_RUNTIME")
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
from=$root/scripts/linux
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
umask 022
mkdir -p "$root/dist"

# What is the same in all three.
tree=$work/tree
share=$tree/usr/share
install -Dm755 "$program" "$tree/usr/bin/photogon"
install -Dm644 "$from/photogon.desktop" "$share/applications/photogon.desktop"
install -Dm644 "$from/photogon.xml" "$share/mime/packages/photogon.xml"
mkdir -p "$share/metainfo"
sed "s/@VERSION@/$version/; s/@DATE@/$(date +%F)/" "$from/org.photogon.editor.metainfo.xml" \
  > "$share/metainfo/org.photogon.editor.metainfo.xml"
for size in 16 24 32 48 64 128 256 512; do
  mkdir -p "$share/icons/hicolor/${size}x$size/apps"
  rsvg-convert -w $size -h $size "$root/assets/icon.svg" \
    -o "$share/icons/hicolor/${size}x$size/apps/photogon.png"
done
install -Dm644 "$root/assets/icon.svg" "$share/icons/hicolor/scalable/apps/photogon.svg"
doc=$share/doc/photogon
install -Dm644 "$root/THIRD-PARTY.txt" "$doc/THIRD-PARTY.txt"
install -Dm644 "$root/NOTICE.md" "$doc/NOTICE.md"
install -Dm644 "$root/LICENSE" "$doc/LICENSE"

# .deb
deb=$work/deb
cp -a "$tree" "$deb"
sed "s/@VERSION@/$version/; s/@SIZE@/$(du -sk "$deb/usr" | cut -f1)/" "$from/control" \
  | install -Dm644 /dev/stdin "$deb/DEBIAN/control"
rm "$deb/usr/share/doc/photogon/LICENSE"
install -Dm644 "$from/copyright" "$deb/usr/share/doc/photogon/copyright"
gzip -9n "$deb/usr/share/doc/photogon/THIRD-PARTY.txt"
gzip -9n < "$root/CHANGELOG.md" > "$deb/usr/share/doc/photogon/changelog.gz"
dpkg-deb --root-owner-group -Zxz --build "$deb" "$root/dist/photogon_${version}_amd64.deb"

# .rpm
spec=$work/photogon.spec
sed "s/@VERSION@/$version/; s#@TREE@#$tree#" "$from/photogon.spec" > "$spec"
rpmbuild -bb --quiet --target x86_64 --define "_topdir $work/rpm" "$spec"
cp "$work"/rpm/RPMS/x86_64/*.rpm "$root/dist/photogon_${version}_x86_64.rpm"

# AppImage: a small program that unfolds the folder packed behind it.
app=$work/app
cp -a "$tree" "$app"
ln -s usr/bin/photogon "$app/AppRun"
ln -s usr/share/applications/photogon.desktop "$app/photogon.desktop"
cp "$share/icons/hicolor/256x256/apps/photogon.png" "$app/photogon.png"
ln -s photogon.png "$app/.DirIcon"
mksquashfs "$app" "$work/app.squashfs" -root-owned -noappend -comp zstd -quiet -no-progress
image=$root/dist/photogon_${version}_x86_64.AppImage
cat "$runtime" "$work/app.squashfs" > "$image"
chmod 755 "$image"
ls -la "$root/dist" | grep "_${version}_.*\(deb\|rpm\|AppImage\)"
