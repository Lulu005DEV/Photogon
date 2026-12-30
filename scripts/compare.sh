#!/usr/bin/env bash
# Measures Photogon's drawing against the pictures Photoshop stored in PSD
# files (see crates/compare/SOURCES.md). The files are not part of the project:
# scripts/references.sh fetches them. Without them this does nothing.
#
#   scripts/compare.sh --out FOLDER       a table of all files, and pictures
#   scripts/compare.sh --only bevel       just some of them
#   scripts/compare.sh --keep crates/compare/known.tsv    record the grades
#   scripts/compare.sh --known crates/compare/known.tsv   fail if one is lost
set -euo pipefail
cd "$(dirname "$0")/.."
files="${PHOTOGON_REFERENCES:-../references}"
if [ ! -d "$files" ]; then
    echo "comparison with Photoshop SKIPPED: no reference files in $files"
    exit 0
fi
cargo run -q -p photogon-compare -- "$files" "$@"
