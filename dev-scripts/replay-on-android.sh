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
# While it runs, any other apps in touchHLE_apps on the device are moved to
# touchHLE_apps_held, so that the app picker shows exactly one icon. They are
# moved back at the end.

set -eu

if [ $# -lt 2 ]; then
    sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'
    exit 64
fi

IPA=$1
RECORDING=$2
LIMIT=${3:-180}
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

restore() {
    adb shell "rm -f '$DIR/touchHLE_apps/replay-app.ipa' '$DIR/replay-input.txt'
        if [ -d '$DIR/touchHLE_apps_held' ]; then mv '$DIR'/touchHLE_apps_held/* '$DIR/touchHLE_apps/' 2>/dev/null; rmdir '$DIR/touchHLE_apps_held'; fi
        if [ -f '$DIR/touchHLE_options.held' ]; then mv '$DIR/touchHLE_options.held' '$DIR/touchHLE_options.txt'; fi" >/dev/null 2>&1 || true
}
trap restore EXIT

adb shell am force-stop "$PACKAGE"
adb shell "mkdir -p '$DIR/touchHLE_apps_held'
    for f in '$DIR'/touchHLE_apps/*.ipa '$DIR'/touchHLE_apps/*.app; do [ -e \"\$f\" ] && mv \"\$f\" '$DIR/touchHLE_apps_held/'; done
    rm -rf '$DIR/touchHLE_sandbox/$SANDBOX'
    cp '$DIR/touchHLE_options.txt' '$DIR/touchHLE_options.held'
    grep -v '^$BUNDLE_ID:' '$DIR/touchHLE_options.held' > '$DIR/touchHLE_options.txt'
    echo '$BUNDLE_ID: --replay-input=replay-input.txt --exit-after-replay' >> '$DIR/touchHLE_options.txt'" >/dev/null
adb push "$IPA" "$DIR/touchHLE_apps/replay-app.ipa" >/dev/null
adb push "$RECORDING" "$DIR/replay-input.txt" >/dev/null

# Start touchHLE and tap the first icon of the app picker. The picker draws a
# 320-point-wide screen scaled to the device's width and centred vertically;
# the first icon's centre is at (46, 60.5) points.
adb shell monkey -p "$PACKAGE" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
adb shell sleep 4
SIZE=$(adb shell wm size | sed -n 's/.*: *\([0-9]*\)x\([0-9]*\).*/\1 \2/p' | tail -1)
WIDTH=${SIZE% *}
HEIGHT=${SIZE#* }
TAP_X=$((WIDTH * 46 / 320))
TAP_Y=$(((HEIGHT - 480 * WIDTH / 320) / 2 + WIDTH * 605 / 3200))
adb shell input tap "$TAP_X" "$TAP_Y"

WAITED=0
while [ -n "$(adb shell pidof "$PACKAGE")" ] && [ "$WAITED" -lt "$LIMIT" ]; do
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
