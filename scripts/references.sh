#!/usr/bin/env bash
# Fetches the PSD files that Photogon's drawing is measured against, each
# collection at a fixed version, into ../references or $PHOTOGON_REFERENCES.
# They stay outside the project and are never shipped. Where they come from and
# their licences: crates/compare/SOURCES.md.
set -euo pipefail
cd "$(dirname "$0")/.."
into="${PHOTOGON_REFERENCES:-../references}"
mkdir -p "$into"

fetch() {
    local name="$1" from="$2" version="$3"
    if [ -d "$into/$name/.git" ] && [ "$(git -C "$into/$name" rev-parse HEAD)" = "$version" ]; then
        echo "$name is there"
        return
    fi
    git init -q "$into/$name"
    git -C "$into/$name" fetch -q --depth 1 "$from" "$version"
    git -C "$into/$name" checkout -q FETCH_HEAD
    echo "$name fetched"
}

fetch photocraft-corpus https://github.com/storytold/photocraft-corpus \
    c08e9b5af6d2d222d8c76582e9549b434fd5932c
fetch psd-tools https://github.com/psd-tools/psd-tools \
    5a57810a5df6402c7c5a60828069acf75cf2a617
fetch ag-psd https://github.com/Agamnentzar/ag-psd \
    2fb6ea811587bf2f3674936f293c0bdafc751fff

# The one font in their type that is free: Source Serif, as Photoshop has it.
fetch source-serif https://github.com/adobe-fonts/source-serif \
    c811345609ee81ddb83ac707c15f7defd6269963
mkdir -p "$into/fonts"
cp "$into"/source-serif/VAR/*Roman.ttf "$into/fonts/"
