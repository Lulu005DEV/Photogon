#!/usr/bin/env bash
# The gate every feature must pass: format, lints, tests, file-size rule and a
# clean launch. On Linux without a display it uses xvfb-run.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings

# Every UI test program links the whole application and is about 270 MB, so a
# hundred of them do not fit on a small disk at once. The tests run in batches
# and each batch's programs are deleted before the next one is built.
drop_test_programs() {
    find target/debug/deps -maxdepth 1 -type f -perm -u+x \
        ! -name '*.so' ! -name 'lib*' ! -name 'build_script*' -delete
}
cargo test -p photogon-core
drop_test_programs
cargo test -p photogon-ai
drop_test_programs
cargo test -p photogon-compare
drop_test_programs
cargo test -p photogon --lib
drop_test_programs
args=""
count=0
for file in crates/app/tests/*.rs; do
    args="$args --test $(basename "$file" .rs)"
    count=$((count + 1))
    if [ "$count" -ge 17 ]; then
        # shellcheck disable=SC2086
        cargo test -p photogon $args
        drop_test_programs
        args=""
        count=0
    fi
done
if [ -n "$args" ]; then
    # shellcheck disable=SC2086
    cargo test -p photogon $args
    drop_test_programs
fi
cargo test --workspace --doc

too_long=$(find crates -name '*.rs' -exec awk 'END { if (NR > 250) print FILENAME ": " NR }' {} \;)
if [ -n "$too_long" ]; then
    echo "files over 250 lines:"
    echo "$too_long"
    exit 1
fi

# All targets were already compiled by clippy and the tests above.
cargo build --workspace
if [ -z "${DISPLAY:-}" ] && command -v xvfb-run >/dev/null; then
    xvfb-run -a timeout 120 target/debug/photogon --smoke-test
else
    timeout 120 target/debug/photogon --smoke-test
fi

# Photogon's drawing against Photoshop's, where the reference files are there.
scripts/compare.sh --known crates/compare/known.tsv
echo "ALL CHECKS PASSED"
