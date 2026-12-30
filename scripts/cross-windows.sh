#!/bin/bash
# Builds photogon.exe on Ubuntu with its own Rust packages, for machines that
# cannot add the Windows target through rustup. Needs:
#   apt install rustc-1.97 cargo-1.97 rust-1.97-src gcc-mingw-w64-x86-64
# The standard library is compiled from source (-Z build-std). On Windows use
# scripts/build-windows.ps1 instead.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
toolchain=/usr/lib/rust-1.97
target=x86_64-pc-windows-gnu
out=${CARGO_TARGET_DIR:-$root/target}
export PATH="$toolchain/bin:$PATH"
export RUSTC_BOOTSTRAP=1

# Everything below goes in a private sysroot; the installed toolchain is left
# untouched. It needs two things the Ubuntu packages leave out:
#  - the small startup objects that normally ship with the Windows target,
#  - std's dependency on its own `windows_link` crate, removed from the packaged
#    manifest.
sysroot="$out/cross-sysroot"
# Kept between runs, so the standard library is only built once.
if [ ! -x "$sysroot/bin/rustc" ]; then
  rm -rf "$sysroot"
  lib="$sysroot/lib/rustlib/$target/lib"
  mkdir -p "$lib" "$sysroot/bin" "$sysroot/lib/rustlib/src/rust"
  host=x86_64-unknown-linux-gnu
  ln -s "$toolchain/lib/rustlib/$host" "$sysroot/lib/rustlib/$host"
  cp -r "$toolchain/lib/rustlib/src/rust/library" "$sysroot/lib/rustlib/src/rust/"
  printf "\n[target.'cfg(windows)'.dependencies]\nwindows-link = { path = \"../windows_link\" }\n" \
    >> "$sysroot/lib/rustlib/src/rust/library/std/Cargo.toml"
  for name in rsbegin rsend; do
    rustc --edition 2024 --target "$target" --emit=obj -C panic=abort \
      -o "$lib/$name.o" "$toolchain/lib/rustlib/src/rust/library/rtstartup/$name.rs"
  done
  printf '#!/bin/sh\nexec %s --sysroot %s "$@"\n' "$toolchain/bin/rustc" "$sysroot" \
    > "$sysroot/bin/rustc"
  chmod +x "$sysroot/bin/rustc"
fi
export RUSTC="$sysroot/bin/rustc"

export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-Clink-self-contained=no"
cd "$root"
CARGO_TARGET_DIR="$out" cargo build --release --target "$target" \
  -Z build-std=std,panic_unwind -p photogon
echo "built $out/$target/release/photogon.exe"
