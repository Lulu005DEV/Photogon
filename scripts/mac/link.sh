#!/bin/bash
# The linker for build-macos.sh: LLVM's, with an empty stand-in for each
# framework and library that is asked for. What they offer is looked up by the
# Mac itself when the program starts ("dynamic_lookup").
set -euo pipefail
sdk=${MAC_SDK:?}
stub() { # file, where the real one is on a Mac
  [ -e "$1" ] && return
  mkdir -p "$(dirname "$1")"
  printf -- "--- !tapi-tbd\ntbd-version: 4\ntargets: [ x86_64-macos, arm64-macos ]\ninstall-name: '%s'\n...\n" \
    "$2" > "$1"
}
library() {
  case $1 in
    System | c | m | pthread | dl) ;;
    objc) stub "$sdk/usr/lib/libobjc.tbd" /usr/lib/libobjc.A.dylib ;;
    iconv) stub "$sdk/usr/lib/libiconv.tbd" /usr/lib/libiconv.2.dylib ;;
    *) echo "unknown library: $1" >&2 ;;
  esac
}
framework() {
  local version=A
  case $1 in AppKit | Foundation) version=C ;; esac
  stub "$sdk/System/Library/Frameworks/$1.framework/$1.tbd" \
    "/System/Library/Frameworks/$1.framework/Versions/$version/$1"
}
scan() {
  local before=""
  while IFS= read -r a; do
    a=${a%\"}; a=${a#\"}
    case $before in -framework | -weak_framework) framework "$a" ;; esac
    case $a in -l*) library "${a#-l}" ;; @*) scan < "${a#@}" ;; esac
    before=$a
  done
}
scan < <(printf '%s\n' "$@")
lld=/usr/lib/rust-1.97/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld
# rustc's own words come first: "-flavor darwin".
exec "$lld" "$@" -undefined dynamic_lookup ${MAC_MAP:+-map "$MAC_MAP"}
