#!/bin/bash
# Type-checks Photogon for macOS (aarch64-apple-darwin) on a Linux machine.
#
# This is NOT a Mac build. Nothing is linked and nothing can be run: it only
# proves that the Rust code, and the Rust code of the libraries, compile with
# the macOS settings turned on, so that nothing in Photogon needs Windows (or
# Linux). The few libraries with C code (libwebp and the like) are not
# compiled: a stand-in compiler writes empty object files, which is enough for
# `cargo check`, which never links. A real Mac build, and a run on a real Mac,
# have not been done.
#
# Needs the Ubuntu packages rustc-1.97, cargo-1.97 and rust-1.97-src (the same
# ones scripts/cross-windows.sh uses). The standard library for the Mac target
# is built from source (-Z build-std) in a private sysroot.
#
# Setting TARGET=wasm32-unknown-unknown runs the same kind of type-check for the
# browser target. It proves nothing about running there.
#
# usage: scripts/check-macos.sh [crate ...]     (default: photogon-core photogon)
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
toolchain=/usr/lib/rust-1.97
target=${TARGET:-aarch64-apple-darwin}
target_var=${target//-/_}
out=${CARGO_TARGET_DIR:-$root/target-$target}
export PATH="$toolchain/bin:$PATH"
export RUSTC_BOOTSTRAP=1

sysroot="$out/check-sysroot"
if [ ! -x "$sysroot/bin/rustc" ]; then
  rm -rf "$sysroot"
  mkdir -p "$sysroot/bin" "$sysroot/lib/rustlib/src/rust"
  host=x86_64-unknown-linux-gnu
  ln -s "$toolchain/lib/rustlib/$host" "$sysroot/lib/rustlib/$host"
  cp -r "$toolchain/lib/rustlib/src/rust/library" "$sysroot/lib/rustlib/src/rust/"
  printf '#!/bin/sh\nexec %s --sysroot %s "$@"\n' "$toolchain/bin/rustc" "$sysroot" \
    > "$sysroot/bin/rustc"
  chmod +x "$sysroot/bin/rustc"
fi
export RUSTC="$sysroot/bin/rustc"

# A compiler that only makes the files the build script asks for.
stub="$out/stub-cc.sh"
mkdir -p "$out"
cat > "$stub" <<'STUB'
#!/bin/bash
# Writes an empty file for each -o, and answers version questions.
case "$1" in --version|-v|-dumpmachine) echo "clang version 17.0.0 (stub)"; exit 0;; esac
prev=""
for a in "$@"; do
  if [ "$prev" = "-o" ]; then : > "$a"; fi
  # The build scripts cannot tell what the stub is, and may speak either dialect.
  case "$a" in -o?*) : > "${a#-o}";; -Fo?*) : > "${a#-Fo}";; esac
  prev="$a"
done
exit 0
STUB
chmod +x "$stub"
export "CC_$target_var=$stub"
export "CXX_$target_var=$stub"
export "AR_$target_var=/usr/bin/ar"
export SDKROOT=/nonexistent

crates=("$@")
[ ${#crates[@]} -eq 0 ] && crates=(photogon-core photogon)
args=()
for c in "${crates[@]}"; do args+=(-p "$c"); done
cd "$root"
CARGO_TARGET_DIR="$out" cargo check --target "$target" -Z build-std=std,panic_abort "${args[@]}"
echo "checked for $target (type-check only, nothing linked or run)"
