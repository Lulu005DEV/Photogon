#!/bin/bash
# Builds Photogon for Macs (Apple silicon and Intel) on Ubuntu. UNTESTED on a
# Mac: it can be linked here, but not started.
#
# Needs the Ubuntu packages rustc-1.97, cargo-1.97, rust-1.97-src and clang (see
# cross-windows.sh), and ZIG_LIB: the `lib` folder of Zig (`pip install ziglang`),
# which has the open C headers of macOS and the list of what its C library offers.
#
# Apple's SDK is not used. The program names the frameworks it needs (AppKit,
# Metal and so on) and the Mac looks their functions up when it starts.
#
# usage: scripts/build-macos.sh [aarch64|x86_64 ...]    (default: both)
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
toolchain=/usr/lib/rust-1.97
out=${CARGO_TARGET_DIR:-$root/target-mac}
: "${ZIG_LIB:?the lib folder of Zig}"
export PATH="$toolchain/bin:$PATH" RUSTC_BOOTSTRAP=1
export MACOSX_DEPLOYMENT_TARGET=11.0
mkdir -p "$out"

# The compiler with the source of the standard library beside it.
sysroot="$out/mac-sysroot"
if [ ! -x "$sysroot/bin/rustc" ]; then
  host=x86_64-unknown-linux-gnu
  mkdir -p "$sysroot/bin" "$sysroot/lib/rustlib/src/rust"
  ln -sfn "$toolchain/lib/rustlib/$host" "$sysroot/lib/rustlib/$host"
  cp -r "$toolchain/lib/rustlib/src/rust/library" "$sysroot/lib/rustlib/src/rust/"
  printf '#!/bin/sh\nexec %s --sysroot %s "$@"\n' "$toolchain/bin/rustc" "$sysroot" \
    > "$sysroot/bin/rustc"
  chmod +x "$sysroot/bin/rustc"
fi
export RUSTC="$sysroot/bin/rustc"

# A folder laid out like an SDK: C headers, the C library, empty frameworks.
sdk="$out/mac-sdk"
mkdir -p "$sdk/usr/lib" "$sdk/System/Library/Frameworks"
ln -sfn "$ZIG_LIB/libc/include/any-darwin-any" "$sdk/usr/include"
# Zig lists Apple silicon as arm64e, which offers the same functions.
sed -E 's/arm64e(\.[a-z0-9]+)?-/arm64-/g' "$ZIG_LIB/libc/darwin/libSystem.tbd" \
  | python3 "$root/scripts/mac/tidy_tbd.py" > "$sdk/usr/lib/libSystem.tbd"
for l in c m pthread dl; do ln -sfn libSystem.tbd "$sdk/usr/lib/lib$l.tbd"; done
export SDKROOT="$sdk" MAC_SDK="$sdk"

for arch in "${@:-aarch64 x86_64}"; do for a in $arch; do
  target=$a-apple-darwin
  t=${target//-/_}; T=${t^^}
  export "CC_$t=clang" "CFLAGS_$t=-isystem $sdk/usr/include -Wno-nullability-completeness"
  export "AR_$t=llvm-ar" "RANLIB_$t=llvm-ranlib"
  export "CARGO_TARGET_${T}_LINKER=${MAC_LINKER:-$root/scripts/mac/link.sh}"
  export "CARGO_TARGET_${T}_RUSTFLAGS=-Clinker-flavor=ld64.lld"
  # Names of functions stay in: a crash report from a Mac can then be read.
  (cd "$root" && CARGO_PROFILE_RELEASE_STRIP=debuginfo CARGO_TARGET_DIR="$out" \
    cargo build --release -p photogon --bin photogon --target "$target" -Z build-std=std,panic_unwind)
  echo "built $out/$target/release/photogon"
done; done
