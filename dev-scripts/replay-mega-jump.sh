#!/bin/sh
# Replays every recording in tests/mega-jump-recordings against the matching
# Mega Jump build on a connected Android device and prints one PASS or FAIL
# line per build. See dev-docs/replays.md.
#
# Usage: dev-scripts/replay-mega-jump.sh <directory>
#
# <directory> holds one sub-directory per game version, named after the
# version, with that build's .ipa file inside, for example 16.0.3/game.ipa.
# Recordings without a matching build are skipped.

set -u

if [ $# -lt 1 ]; then
    sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'
    exit 64
fi

BUILDS=$1
HERE=$(dirname "$0")
FAILED=0
for RECORDING in "$HERE"/../tests/mega-jump-recordings/*.txt; do
    VERSION=$(basename "$RECORDING" .txt)
    IPA=$(ls "$BUILDS/$VERSION"/*.ipa 2>/dev/null | head -1)
    if [ -z "$IPA" ]; then
        echo "SKIP $VERSION: no .ipa in $BUILDS/$VERSION"
        continue
    fi
    REPLAY_LOG="replay-$VERSION.log" "$HERE/replay-on-android.sh" "$IPA" "$RECORDING" | grep -E '^(PASS|FAIL)' || FAILED=1
    grep -q '^Panic' "replay-$VERSION.log" 2>/dev/null && FAILED=1
done
exit $FAILED
