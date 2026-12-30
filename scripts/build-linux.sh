#!/bin/bash
# Builds Photogon for Linux on Intel and AMD processors, so that it starts on
# older systems too: any with glibc 2.28 (2018) or later. Debian 10, Ubuntu
# 18.10, Fedora 29 and Red Hat Enterprise Linux 8 have that.
#
# Needs Rust and `pip install ziglang cargo-zigbuild`: Zig links against the
# chosen glibc, whatever the building machine has.
#
# usage: scripts/build-linux.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out=${CARGO_TARGET_DIR:-$root/target}
glibc=2.28
cd "$root"
CARGO_TARGET_DIR="$out" cargo zigbuild --release -p photogon \
  --target "x86_64-unknown-linux-gnu.$glibc"
echo "built $out/x86_64-unknown-linux-gnu/release/photogon"
