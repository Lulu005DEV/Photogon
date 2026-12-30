#!/bin/bash
# Puts the two programs of build-macos.sh together into one Photogon.app that
# runs on Apple silicon and Intel, and packs it into dist/.
#
# Needs llvm-lipo, rsvg-convert, Pillow and rcodesign (`cargo install
# apple-codesign`). The signature is "ad hoc": it says that nothing was changed
# since it was made, and not who made it. Apple silicon starts nothing without
# one. A Mac still asks before the first start, because Apple has not checked it
# (that needs a paid developer account).
#
# usage: scripts/package-macos.sh ARM64_PROGRAM X86_64_PROGRAM
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
lipo=$(command -v llvm-lipo || command -v llvm-lipo-18)
"$lipo" -create "$1" "$2" -output "$work/Photogon"
mkdir -p "$work/out"
python3 "$root/scripts/mac/bundle.py" "$work/Photogon" "$version" "$work/out"
"${RCODESIGN:-rcodesign}" sign "$work/out/Photogon.app"
zip="$root/dist/photogon_${version}_macos.zip"
mkdir -p "$root/dist"
rm -f "$zip"
(cd "$work/out" && zip -q -r -9 -X "$zip" Photogon.app)
ls -la "$zip"
