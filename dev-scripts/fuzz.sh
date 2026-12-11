#!/bin/sh
# Runs each fuzz target in fuzz/ for a while, built with AddressSanitizer, and
# prints one line per target. Needs a nightly Rust toolchain and cargo-fuzz.
# See dev-docs/fuzzing.md.
#
# Usage: dev-scripts/fuzz.sh [seconds per target] [target ...]
#
# Inputs that crash a target are saved in fuzz/artifacts/<target>/. Seed files
# can be put in fuzz/corpus/<target>/; the corpus grows there as the fuzzer
# finds new paths.

set -u

SECONDS_EACH=${1:-60}
[ $# -gt 0 ] && shift
TARGETS=${*:-mach_o plist ipa image audio}
cd "$(dirname "$0")/.." || exit 1
export CMAKE_POLICY_VERSION_MINIMUM=3.5
# C code (stb_image among it) is built with AddressSanitizer and coverage too.
# Apple's clang marks its objects with a version check that Rust's
# AddressSanitizer runtime does not provide, so that check is turned off.
export CFLAGS="-fsanitize=address -mllvm -asan-guard-against-version-mismatch=0 -fsanitize-coverage=inline-8bit-counters,pc-table,trace-cmp"
TARGET_DIR=target/fuzz
FAILED=0
for TARGET in $TARGETS; do
    mkdir -p "fuzz/corpus/$TARGET"
    LOG="fuzz/$TARGET.log"
    if cargo +nightly fuzz run -O --target-dir "$TARGET_DIR" "$TARGET" "fuzz/corpus/$TARGET" -- \
        -max_total_time="$SECONDS_EACH" -rss_limit_mb=4096 -timeout=20 >"$LOG" 2>&1; then
        echo "CLEAN $TARGET: $(grep -E '^Done [0-9]+ runs' "$LOG" | tail -1)"
    else
        FAILED=1
        echo "FAIL $TARGET: $(grep -m1 -E 'panicked at|ERROR: AddressSanitizer|ERROR: libFuzzer' "$LOG") ($(grep -m1 -o 'fuzz/artifacts/[^ ]*' "$LOG"))"
    fi
done
exit $FAILED
