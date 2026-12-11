#!/bin/sh
# Replays an input recording against an app in touchHLE on a connected Android
# device, starting from a fresh save, and reports whether the replay ran to
# its end. See dev-docs/replays.md.
#
# Usage: dev-scripts/replay-on-android.sh <app.ipa> <recording.txt> [timeout in seconds]
#
# Environment:
#   TOUCHHLE_PACKAGE  Android package of the touchHLE build to use
#                     (default: org.touchhle.android.unofficial)
#   REPLAY_LOG        Where to save touchHLE's log (default: ./replay.log)
#
# The app is copied to touchHLE_apps on the device as replay-app.ipa for the
# duration and removed afterwards.

set -eu

if [ $# -lt 2 ]; then
    sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'
    exit 64
fi

IPA=$1
RECORDING=$2
LIMIT=${3:-300}
PACKAGE=${TOUCHHLE_PACKAGE:-org.touchhle.android.unofficial}
LOG=${REPLAY_LOG:-replay.log}
DIR=/sdcard/Android/data/$PACKAGE/files

# Bundle identifier and version, to find the app's options line and sandbox.
INFO=$(python3 - "$IPA" <<'EOF'
import plistlib, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as ipa:
    name = next(n for n in ipa.namelist() if n.count('/') == 2 and n.endswith('.app/Info.plist'))
    info = plistlib.loads(ipa.read(name))
version = info.get('CFBundleShortVersionString') or info.get('CFBundleVersion') or ''
print(info['CFBundleIdentifier'], ''.join(c if c.isalnum() or c in '.-' else '_' for c in version))
EOF
)
BUNDLE_ID=${INFO% *}
VERSION=${INFO#* }
if [ -n "$VERSION" ]; then SANDBOX=${BUNDLE_ID}_$VERSION; else SANDBOX=$BUNDLE_ID; fi

if adb shell dumpsys trust | grep -q 'deviceLocked=1'; then
    echo "FAIL: the device is locked"
    exit 2
fi

cleanup() {
    adb shell "rm -f '$DIR/touchHLE_apps/replay-app.ipa' '$DIR/replay-input.txt'" >/dev/null 2>&1 || true
}
trap cleanup EXIT

adb shell am force-stop "$PACKAGE"
adb shell "mkdir -p '$DIR/touchHLE_apps'; rm -rf '$DIR/touchHLE_sandbox/$SANDBOX'" >/dev/null
adb push "$IPA" "$DIR/touchHLE_apps/replay-app.ipa" >/dev/null
adb push "$RECORDING" "$DIR/replay-input.txt" >/dev/null
adb shell "am start -n $PACKAGE/org.touchhle.android.MainActivity --es app replay-app.ipa --es options '--replay-input=replay-input.txt --exit-after-replay'" >/dev/null
adb shell sleep 3

running() {
    adb shell "ps -A" | grep -q "$PACKAGE:emulator"
}

WAITED=0
while running && [ "$WAITED" -lt "$LIMIT" ]; do
    adb shell sleep 5
    WAITED=$((WAITED + 5))
done
adb pull "$DIR/touchHLE_log.txt" "$LOG" >/dev/null 2>&1 || true
adb shell am force-stop "$PACKAGE"

PANIC=$(grep -m1 '^Panic' "$LOG" || true)
SUMMARY=$(grep -m1 'Replay finished' "$LOG" || true)
if [ -n "$PANIC" ]; then
    echo "FAIL $BUNDLE_ID $VERSION: $PANIC"
    exit 1
elif [ -z "$SUMMARY" ]; then
    echo "FAIL $BUNDLE_ID $VERSION: the replay did not finish within $WAITED s (log saved to $LOG)"
    exit 1
fi
echo "PASS $BUNDLE_ID $VERSION: $SUMMARY"
